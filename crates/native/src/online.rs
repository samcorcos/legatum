//! Online games on the native screens (`plans/native-client.md`, Phase 2b; the contracts are `plans/online-play.md`
//! and `plans/lan-protocol.md`): the list of hosted games, hosting one on this phone, the game room with its seats and
//! Ready, then the game itself with simultaneous turns, the seats' Ready marks, reconnects and players who leave.
//!
//! Rust holds all of it; Swift only moves bytes and draws. An `Online` answers each request with an `OnlineView`
//! (JSON) that says what to draw and which connection and web requests should exist: `socket` is the one WebSocket
//! wanted now (a new `gen` means close the old one and open this), `http` the requests to make. Swift reports back
//! (`opened`, `closed`, `http_done`), hands over each message (`legatum_online_receive`) and takes what to send
//! (`legatum_online_take_out`). Times are milliseconds on a clock Swift chooses.
//!
//! A guest's seat speaks the protocol over the relay (`seat::SeatLink`). Hosting runs the engine's online host here
//! (`host::HostSide`, the website's own host logic) with one tunnel to the relay, and the host's seat talks to it in
//! process. Once the game starts, the game screen is the ordinary native session (`crate::session::ClientSession`)
//! in online mode: its view comes from the host, its orders go to the host as they change, End turn is Ready, and
//! the map draws the view from `VIEWS` (`crate::map`).

pub mod host;
pub mod seat;
pub mod wire;

use crate::session::ClientSession;
use host::{HostSide, Pumped};
use legatum_client::lobby::{self, LobbyMode, MapSizeId};
use legatum_client::observer;
use legatum_core::forecast::BattleForecast;
use legatum_core::{AiDifficulty, Faction, Hex, Order, OrderError, PlayerId, PlayerView, UnitId};
use seat::{Conn, GameEvent, SeatLink, SeatStatus, Watch};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString, c_char};
use wire::{Refusal, RoomInfo, Version};

/// The lobby list refreshes this often while it is on screen.
pub const LOBBY_POLL_MS: f64 = 3000.0;
/// The host's engine is ticked this often (its timeouts and turn timer).
const HOST_TICK_MS: f64 = 1000.0;

/// Shown while a relayed game's host is away.
pub const HOST_AWAY: &str = "The host is not connected right now.";
/// Shown to the host while its game cannot be reached.
pub const HOST_OFFLINE: &str = "Other players cannot reach your game right now. Reconnecting…";

thread_local! {
    /// The online games' views by session handle, with a count bumped on each new view: the map draws them as it
    /// draws a local game (`crate::map`).
    static VIEWS: RefCell<HashMap<u32, (u64, PlayerView)>> = RefCell::new(HashMap::new());
}

pub(crate) fn publish_view(handle: u32, view: &PlayerView) {
    VIEWS.with(|v| {
        let mut views = v.borrow_mut();
        let count = views.get(&handle).map_or(1, |(c, _)| c + 1);
        views.insert(handle, (count, view.clone()));
    });
}

pub(crate) fn forget_view(handle: u32) {
    VIEWS.with(|v| {
        if let Ok(mut views) = v.try_borrow_mut() {
            views.remove(&handle);
        }
    });
}

/// The view of online game `handle` if it changed since `built` (or `force`): `None` when the game is gone,
/// `Some(None)` when nothing changed.
pub(crate) fn shown_view(
    handle: u32,
    built: u64,
    force: bool,
) -> Option<Option<(u64, PlayerView)>> {
    VIEWS.with(|v| {
        let views = v.borrow();
        let (count, view) = views.get(&handle)?;
        Some((*count != built || force).then(|| (*count, view.clone())))
    })
}

/// The newest online game's handle and seat, if one is being played.
pub(crate) fn newest_view() -> Option<(u32, u8)> {
    VIEWS.with(|v| {
        v.borrow()
            .iter()
            .max_by_key(|(h, _)| **h)
            .map(|(h, (_, view))| (*h, view.me.0))
    })
}

// ---- The game screen's side: what an online session keeps ----

/// A forecast asked of the host: the attack, melee or ranged, with this turn's queued War declarations counted as made.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ForecastAsk {
    pub unit: UnitId,
    pub target: Hex,
    pub ranged: bool,
    pub wars: Vec<legatum_core::TeamId>,
}

/// Forecast questions a guest may send at once, and each second after. The relay closes a guest that passes 300
/// messages at once, refilled at 5 a second (`GUEST_RATE` in `infra/relay/src/shared.ts`), and a Stealth Bomber's
/// page alone asks one for every enemy in sight; orders and Ready need room too.
const FORECAST_BURST: f64 = 60.0;
const FORECAST_PER_SEC: f64 = 3.0;

/// What a native session in online mode keeps besides its view and plan: the seats, Ready, what was sent to the
/// host and what it answered.
pub struct RemoteTurn {
    pub game_id: String,
    pub seat: usize,
    /// This phone hosts the game.
    pub host: bool,
    pub conn: Conn,
    pub seats: Vec<SeatStatus>,
    pub seconds_left: Option<u32>,
    /// This seat is Ready (as the host last said, or as just asked).
    pub ready: bool,
    /// Ready (or not) to send to the host.
    pub want_ready: Option<bool>,
    /// The orders last sent for this turn, and the lists the host has not validated yet, in order.
    pub sent: Option<Vec<Order>>,
    /// At Ready: the plan then, and what goes to the host while it stands (with the automated cities' builds, the
    /// exploring units' steps and the campaigns' orders, as the web's Ready adds them). The core never picks for an automated city.
    pub submit: Option<(Vec<Order>, Vec<Order>)>,
    validating: VecDeque<Vec<Order>>,
    /// The host's errors for a list of orders.
    errors: Option<(Vec<Order>, Vec<OrderError>)>,
    forecasts: HashMap<ForecastAsk, Option<BattleForecast>>,
    /// Forecasts the last snapshot wanted and the host has not been asked for yet, first to go first.
    asked: RefCell<Vec<ForecastAsk>>,
    forecast_req: HashMap<u64, ForecastAsk>,
    /// How many forecast questions may still go, and when that was counted (ms).
    forecast_room: (f64, f64),
    /// What the host last said about watching: whether it unlocked the whole map for this seat, and whose view it sent.
    pub watch: Watch,
    /// The host lets a seat whose whole team is out choose whose view it sees.
    pub perspectives: bool,
    /// Whose view to ask the host for (inside, `None`: the whole map), until it goes.
    pub want_perspective: Option<Option<u8>>,
    /// Watching while this phone moves the game on: Ready by itself once each turn has had its time.
    pub playing: bool,
    /// How long the fights of the turn on screen play, in ms (0 when none do).
    pub fights_ms: f64,
}

impl RemoteTurn {
    pub(crate) fn new(game_id: String, seat: usize, host: bool) -> RemoteTurn {
        RemoteTurn {
            game_id,
            seat,
            host,
            conn: Conn::Open,
            seats: Vec::new(),
            seconds_left: None,
            ready: false,
            want_ready: None,
            sent: None,
            submit: None,
            validating: VecDeque::new(),
            errors: None,
            forecasts: HashMap::new(),
            asked: RefCell::new(Vec::new()),
            forecast_req: HashMap::new(),
            forecast_room: (FORECAST_BURST, 0.0),
            watch: Watch::default(),
            perspectives: false,
            want_perspective: None,
            playing: false,
            fights_ms: 0.0,
        }
    }

    /// The host's errors for exactly these orders (none known for any other list).
    pub fn errors_for(&self, orders: &[Order]) -> Vec<OrderError> {
        match &self.errors {
            Some((list, errors)) if list == orders => errors.clone(),
            _ => Vec::new(),
        }
    }

    /// The host's forecast for this attack, asking for it the first time (TS `RemoteGame.forecast`).
    pub fn forecast(&self, ask: ForecastAsk) -> Option<BattleForecast> {
        match self.forecasts.get(&ask) {
            Some(f) => f.clone(),
            None => {
                let mut asked = self.asked.borrow_mut();
                if !asked.contains(&ask) && !self.forecast_req.values().any(|k| *k == ask) {
                    asked.push(ask);
                }
                None
            }
        }
    }

    /// A snapshot starts: only what it asks for waits, so a page that closed leaves no questions behind.
    pub fn new_asks(&self) {
        self.asked.borrow_mut().clear();
    }

    /// This question goes before the others waiting: the target the player chose.
    pub fn ask_first(&self, ask: &ForecastAsk) {
        let mut asked = self.asked.borrow_mut();
        if let Some(i) = asked.iter().position(|a| a == ask) {
            asked[..=i].rotate_right(1);
        }
    }

    /// The waiting questions that may go to the host now; the rest wait for room (`FORECAST_BURST`).
    fn asks_due(&mut self, now: f64) -> Vec<ForecastAsk> {
        let (room, at) = self.forecast_room;
        let room = (room + (now - at).max(0.0) / 1000.0 * FORECAST_PER_SEC).min(FORECAST_BURST);
        let mut asked = self.asked.borrow_mut();
        let n = asked.len().min(room as usize);
        self.forecast_room = (room - n as f64, now);
        asked.drain(..n).collect()
    }

    /// The host has not answered this forecast yet (an answer can also be that there is none).
    pub fn forecast_pending(&self, ask: &ForecastAsk) -> bool {
        !self.forecasts.contains_key(ask)
    }

    /// A new turn, or a new game: nothing sent, validated or forecast for it yet.
    pub fn new_turn(&mut self) {
        self.ready = false;
        self.want_ready = None;
        self.sent = Some(Vec::new());
        self.submit = None;
        self.validating.clear();
        self.errors = None;
        self.forecasts.clear();
        self.asked.borrow_mut().clear();
        self.forecast_req.clear();
    }

    /// The host's answer for the oldest list sent, kept; when that list is the one on screen now and the host refused
    /// part of it, the notice line and the refused orders, for the plan to drop.
    pub fn validated(
        &mut self,
        errors: Vec<OrderError>,
        current: &[Order],
    ) -> Option<(String, Vec<Order>)> {
        let list = self.validating.pop_front()?;
        let answer = (list == current)
            .then(|| {
                let line = errors.first()?.message.clone();
                let refused = errors
                    .iter()
                    .filter_map(|e| list.get(e.index).cloned())
                    .collect();
                Some((line, refused))
            })
            .flatten();
        self.errors = Some((list, errors));
        answer
    }

    /// The connection dropped: answers still owed for lists and forecasts sent before it are lost, so nothing waits for
    /// them (a late answer would pair with the wrong list, and an unanswered forecast would never be asked again).
    pub fn reconnected(&mut self) {
        self.validating.clear();
        self.errors = None;
        self.forecast_req.clear();
        self.asked.borrow_mut().clear();
    }

    /// Ready, or back to planning (the turn button).
    pub fn set_ready(&mut self, ready: bool) {
        self.ready = ready;
        self.want_ready = Some(ready);
    }

    /// The seats and Ready as the game screen shows them.
    pub fn status(&self, view: &PlayerView) -> TurnStatus {
        let alive = |player: u8| {
            view.players
                .iter()
                .find(|p| p.id.0 == player)
                .is_none_or(|p| p.alive)
        };
        let player_of = |s: &SeatStatus| view.players.iter().find(|p| p.id.0 == s.player);
        let unmet = |s: &SeatStatus| {
            player_of(s).is_some_and(|p| legatum_client::diplomacy::unmet_team(view, p.team))
        };
        let people = |s: &SeatStatus| {
            if unmet(s) {
                return "Not met yet".into();
            }
            player_of(s)
                .map(|p| legatum_core::data::faction_name(p.faction).to_string())
                .unwrap_or_else(|| people_name(&s.faction))
        };
        let adjective = |s: &SeatStatus| {
            if unmet(s) {
                return None;
            }
            Some(
                player_of(s)
                    .map(|p| legatum_core::data::faction_adjective(p.faction).to_string())
                    .unwrap_or_else(|| people_adjective(&s.faction)),
            )
        };
        let face = |s: &SeatStatus| {
            if unmet(s) {
                return None;
            }
            player_of(s)
                .map(|p| format!("{:?}", p.faction))
                .or_else(|| portrait_of(&s.faction))
        };
        let others = || self.others_alive(view);
        let away: Vec<&SeatStatus> = if self.conn == Conn::Open {
            others().filter(|s| !s.connected).collect()
        } else {
            Vec::new()
        };
        let seats = self
            .seats
            .iter()
            .map(|s| {
                let me = s.seat == self.seat;
                let ready = if me { self.ready } else { s.ready };
                let connected = me || s.connected;
                let status = if !alive(s.player) {
                    "Out of the game"
                } else if !connected {
                    if s.stand_in {
                        "Away · AI plays"
                    } else {
                        "Away"
                    }
                } else if ready {
                    "Ready"
                } else {
                    "Planning"
                };
                SeatLine {
                    seat: s.seat,
                    name: shown_name(s),
                    people: people(s),
                    people_adjective: adjective(s),
                    faction: face(s),
                    me,
                    ready,
                    connected,
                    status: status.into(),
                    can_open: self.host && !me && !s.connected && s.reserved,
                    can_remove: self.host && !me && s.connected,
                }
            })
            .collect();
        TurnStatus {
            seats,
            ready: self.ready,
            waiting_for: others().filter(|s| !s.ready).map(shown_name).collect(),
            away: away_line(view, &away),
            away_names: away.iter().map(|s| shown_name(s)).collect(),
            connection: self.conn,
            host: self.host,
            seconds_left: self.seconds_left,
            watch: None,
        }
    }

    /// The other seats whose empires are still in the game.
    fn others_alive<'a>(
        &'a self,
        view: &'a PlayerView,
    ) -> impl Iterator<Item = &'a SeatStatus> + 'a {
        self.seats.iter().filter(move |s| {
            s.seat != self.seat
                && view
                    .players
                    .iter()
                    .find(|p| p.id.0 == s.player)
                    .is_none_or(|p| p.alive)
        })
    }

    /// The connected seat that moves the game on once every human empire has fallen: the first (the web's
    /// `observerController`). This phone counts as connected.
    fn pacer(&self) -> Option<&SeatStatus> {
        self.seats
            .iter()
            .filter(|s| s.seat == self.seat || s.connected)
            .min_by_key(|s| s.seat)
    }

    /// Watching, this phone moves the game on: every human empire has fallen and it is the first connected seat
    /// (the web's `canResolveToEnd`). With no seats known yet, it is. The host takes seat 0 and its leaving ends the
    /// game, so the seat that moves the game on is always the host's. Not in a game played on past its victory: as on
    /// the web, every seat is then Ready by itself.
    pub fn paces(&self, view: &PlayerView) -> bool {
        !view.finished
            && !view.continued_after_victory
            && !view.players.iter().any(|p| p.is_human && p.alive)
            && self.pacer().is_none_or(|s| s.seat == self.seat)
    }

    /// Watching, Ready goes by itself (the web's `readyObserver`): the turn never waits for a seat that is out of the
    /// game, unless this phone moves the game on.
    pub(crate) fn auto_ready(&self, view: &PlayerView, seat: PlayerId) -> bool {
        seat_out(view, seat)
            && !view.finished
            && self.conn == Conn::Open
            && !self.ready
            && self.want_ready.is_none()
            && !self.paces(view)
    }

    /// What the watch screen draws once this seat's empire is out of the game (`seat` is its player, `map` the
    /// handle the map draws the view under); none while it plays.
    pub fn watch_status(&self, view: &PlayerView, seat: PlayerId, map: u32) -> Option<OnlineWatch> {
        if !seat_out(view, seat) {
            return None;
        }
        let current = self.watch.perspective.map(PlayerId);
        let rows = if self.watch.observer && self.perspectives {
            observer::perspective_rows(view, current)
        } else {
            Vec::new()
        };
        let paces = self.paces(view);
        let line = if view.finished || paces {
            None
        } else if view.players.iter().any(|p| p.is_human && p.alive) {
            let waiting: Vec<String> = self
                .others_alive(view)
                .filter(|s| !s.ready)
                .map(shown_name)
                .collect();
            (!waiting.is_empty()).then(|| format!("Waiting for {}", names_list(waiting)))
        } else if view.continued_after_victory {
            None
        } else {
            self.pacer()
                .map(|s| format!("{} controls the remaining turns.", shown_name(s)))
        };
        Some(OnlineWatch {
            turn: observer::end_turn(view),
            end_line: observer::end_line(view),
            leaders: observer::leaders(view),
            perspective: rows.iter().find(|r| r.on).cloned(),
            perspectives: rows,
            paces,
            playing: paces && self.playing,
            ready: self.ready,
            line,
            next_in_ms: (paces && self.playing && !self.ready && self.conn == Conn::Open)
                .then(|| observer::step_delay_ms(observer::Speed::One, self.fights_ms)),
            map,
        })
    }
}

/// This seat's empire is out of the game.
pub(crate) fn seat_out(view: &PlayerView, seat: PlayerId) -> bool {
    view.players.iter().any(|p| p.id == seat && !p.alive)
}

/// An online game this seat's empire is out of, as the watch screen draws it (the web's spectator mode: `ObserverBar`,
/// `SeatBar`'s Observing): the turn, the leaders, whose eyes the map is seen through, and who moves the game on.
#[derive(Debug, Serialize)]
pub struct OnlineWatch {
    /// The turn the map shows (a finished game's: the one it ended on).
    pub turn: u32,
    /// How the game ended, once it has.
    pub end_line: Option<String>,
    pub leaders: Vec<observer::Leader>,
    /// Whose eyes the map is seen through, and every choice: none until the host lets this seat choose (its whole
    /// team, AI teammates included, is out).
    pub perspective: Option<observer::PerspectiveRow>,
    pub perspectives: Vec<observer::PerspectiveRow>,
    /// This phone moves the game on: every human empire has fallen and it is the first connected seat.
    pub paces: bool,
    /// Moving the game on by itself (Play).
    pub playing: bool,
    /// This seat is Ready (one that does not move the game on is Ready by itself, and waits).
    pub ready: bool,
    /// Who the turn waits for, or who moves the game on.
    pub line: Option<String>,
    /// While playing: how long this turn stays before Ready goes by itself.
    pub next_in_ms: Option<u32>,
    /// The map's handle for this view: the map is shown again when it changes.
    pub map: u32,
}

/// A seat's player as the screens name them: "A player" when they gave no name.
fn shown_name(s: &SeatStatus) -> String {
    if s.name.is_empty() {
        "A player".into()
    } else {
        s.name.clone()
    }
}

/// One line on who is away and what that means for their empires this turn (`awayLine(…, 'turn')`).
fn away_line(view: &PlayerView, away: &[&SeatStatus]) -> Option<String> {
    let empire = |s: &SeatStatus| {
        if let Some(p) = view.players.iter().find(|p| p.id.0 == s.player) {
            if legatum_client::diplomacy::unmet_team(view, p.team) {
                format!("{}'s empire", shown_name(s))
            } else {
                legatum_client::founding::empire_of_player(view, p.id)
            }
        } else {
            s.faction.clone()
        }
    };
    let line = |group: Vec<&&SeatStatus>, stand_in: bool| -> Option<String> {
        if group.is_empty() {
            return None;
        }
        let one = group.len() == 1;
        let who = names_list(group.iter().map(|s| shown_name(s)).collect());
        let empires = names_list(group.iter().map(|s| empire(s)).collect());
        let verb = if one { "is" } else { "are" };
        Some(if stand_in {
            format!("{who} {verb} not connected, so a Hard AI plays {empires} this turn.")
        } else {
            format!(
                "{who} {verb} not connected, so {empires} get{} no orders this turn.",
                if one { "s" } else { "" }
            )
        })
    };
    let lines: Vec<String> = [
        line(away.iter().filter(|s| s.stand_in).collect(), true),
        line(away.iter().filter(|s| !s.stand_in).collect(), false),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// "Alice", "Alice and Bo", "Alice, Bo and Cy".
pub fn names_list(names: Vec<String>) -> String {
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// The seats and Ready on the game screen (`online` in the session's snapshot).
#[derive(Debug, Serialize)]
pub struct TurnStatus {
    pub seats: Vec<SeatLine>,
    pub ready: bool,
    /// The other living players not Ready yet.
    pub waiting_for: Vec<String>,
    /// Who is not connected and what that means this turn.
    pub away: Option<String>,
    pub away_names: Vec<String>,
    pub connection: Conn,
    pub host: bool,
    pub seconds_left: Option<u32>,
    /// This seat's empire is out of the game: the watch screen (`OnlineWatch`).
    pub watch: Option<OnlineWatch>,
}

#[derive(Debug, Serialize)]
pub struct SeatLine {
    pub seat: usize,
    pub name: String,
    pub people: String,
    /// "Mongol", "Swiss": names the empire ("the Mongol empire"); `people` is plural. None while unmet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people_adjective: Option<String>,
    /// Whose portrait the row shows: the people it plays in this game. None for an empire not met, and for a seat this
    /// view doesn't list whose choice is Random.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faction: Option<String>,
    pub me: bool,
    pub ready: bool,
    pub connected: bool,
    /// "Ready", "Planning", "Away", "Away · AI plays" or "Out of the game".
    pub status: String,
    /// The host can open this seat for another player, or remove its player.
    pub can_open: bool,
    pub can_remove: bool,
}

// ---- The online object ----

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct KeptSeat {
    pub room: String,
    pub seat: usize,
    pub name: String,
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub relay: String,
    #[serde(flatten)]
    pub version: Version,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kept: Option<KeptSeat>,
}

/// The WebSocket wanted now.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SocketWant {
    pub r#gen: u32,
    pub url: String,
    /// The host's tunnel speaks binary frames; a guest's socket speaks text.
    pub binary: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct HttpWant {
    pub id: u32,
    pub method: &'static str,
    pub url: String,
    pub body: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Purpose {
    Lobby,
    Announce,
    /// Whether the relay still knows the host's room (after a tunnel that never opened).
    RoomCheck,
    /// The seats of a game under way, for a guest without a seat in it.
    GameSeats,
}

enum Games {
    Loading,
    Ready(Vec<RoomInfo>),
    Failed,
}

enum Hosting {
    Idle,
    Starting,
    /// Refused, with the relay's wait in seconds and when Host a game works again (ms on the clock).
    Failed(Refusal, Option<u32>, f64),
}

enum Role {
    Guest { room: String, locked: bool },
    Host(Box<HostSide>),
}

pub struct Online {
    relay: String,
    version: Version,
    name: String,
    /// The private code being typed: the host's for its game, or the one a guest types for a locked game.
    code: String,
    now: f64,
    listing: bool,
    games: Games,
    next_poll: f64,
    hosting: Hosting,
    role: Option<Role>,
    link: Option<SeatLink>,
    session: Option<ClientSession>,
    /// Seats of a game under way that a guest without a seat can take.
    game_seats: Option<Vec<SeatStatus>>,
    socket: Option<SocketWant>,
    socket_gen: u32,
    socket_open: bool,
    /// The host's tunnel attempt opened (else the relay may have forgotten the room).
    attempt_opened: bool,
    /// When the host's tunnel tries again.
    tunnel_retry_at: Option<f64>,
    out: VecDeque<Vec<u8>>,
    http: Vec<HttpWant>,
    http_purpose: HashMap<u32, Purpose>,
    next_http: u32,
    kept: Option<KeptSeat>,
    /// Bumped whenever the game screen has something new to draw.
    game_version: u64,
    /// Why the online game is over for this phone (its seat lost, the room closed), until the player goes back.
    ended: Option<String>,
    problem: Option<String>,
    joining: Option<String>,
    /// A status line, not a refusal (the relay will not list the host's game again yet; trying again).
    note: Option<String>,
    /// The seats of a game under way could not be read: its host is away.
    seats_host_away: bool,
    /// A saved game chosen to host (Multiplayer's Host a saved game): Host hosts it, until it opens.
    chosen_save: Option<ChosenSave>,
}

/// A saved game chosen to host: the engine save inside the file, and the line that names it.
struct ChosenSave {
    game: String,
    playtest: Option<String>,
    /// "Switzerland & Byzantium · Turn 40": the human players' peoples, as the title names a game.
    line: String,
}

impl ChosenSave {
    /// A save file's text (the `legatum-save` envelope: a chosen file, a synced game, an autosave), checked as
    /// the web's `hostOnlineFromSave` checks it, or the player's line saying why it cannot be hosted.
    fn read(text: &str) -> Result<ChosenSave, String> {
        use legatum_client::savefile;
        let envelope = savefile::parse_save_file(text)?;
        if envelope.client != "wasm" {
            return Err(CANNOT_HOST_SAVE.into());
        }
        legatum_wasm::Game::from_save_json(&envelope.game)
            .map_err(|e| savefile::load_error_message(&e, envelope.playtest.as_deref()))?;
        // Named as the title and Account name a game: its human players' peoples, then the turn.
        let peoples: Vec<String> = serde_json::from_str::<Value>(&envelope.game)
            .ok()
            .and_then(|g| g.get("players")?.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter(|p| p.get("is_human").and_then(Value::as_bool) == Some(true))
            .filter_map(|p| p.get("faction")?.as_str().map(people_name))
            .collect();
        let who = if !peoples.is_empty() {
            peoples.join(" & ")
        } else if !envelope.names.is_empty() {
            envelope.names.join(" & ")
        } else {
            "Saved game".to_string()
        };
        let turn = envelope.turn.max(1);
        Ok(ChosenSave {
            line: format!("{who} · Turn {turn}"),
            game: envelope.game,
            playtest: envelope.playtest,
        })
    }
}

/// The web's words for a save its host cannot read (`hostOnlineFromSave`).
pub const CANNOT_HOST_SAVE: &str =
    "This save cannot be hosted. Choose another file, or host a new game.";
/// The title's saved game went from the phone before it could be hosted.
pub const SAVE_GONE: &str = "This saved game is no longer on this phone. Choose Host a saved game to open a file, or host a new game.";
/// The web's words for Save to file before the hosted game has a turn (`saveHostedGameToFile`).
pub const NO_GAME_YET: &str = "There is no game to save yet.";

/// One request (`{"m": "host", "name": "Ada", "code": ""}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum OnlineRequest {
    /// Nothing but the answer.
    View,
    /// The clock moved: reconnects, keepalives, the list's refresh and the host's timers.
    Tick,
    /// Send what the game screen queued (after a session call).
    Pump,
    /// The list of hosted games is on screen (refreshed every 3 s) or not.
    List {
        on: bool,
    },
    Name {
        name: String,
    },
    /// The private code being typed.
    Code {
        code: String,
    },
    /// Host a new game on this phone, or a saved game: the one chosen (`ChooseAutosave`,
    /// `legatum_online_choose_save`), or `save`, an engine save (the tests' way in). The host takes seat 0 and guests
    /// take the others from the list (TS `startHosting` with `fromSave`).
    Host {
        #[serde(default)]
        save: Option<String>,
    },
    /// Choose one of the phone's autosaves to host (the title's game with other players): `dir` is the store's folder.
    ChooseAutosave {
        dir: String,
        campaign: String,
        turn: u32,
    },
    /// Host a new game instead of the chosen save.
    DropSave,
    /// Join a listed game.
    Join {
        room: String,
        #[serde(default)]
        playing: bool,
        #[serde(default)]
        locked: bool,
    },
    /// Room: take a seat, leave it, Ready, your name and people.
    RoomTake {
        seat: usize,
    },
    RoomLeave,
    RoomReady {
        ready: bool,
    },
    RoomPeople {
        faction: String,
    },
    /// Host: one change to the room's settings (`legatum_client::lobby::Change`).
    RoomChange {
        change: Value,
    },
    /// Host: take a player out of a seat, or open a disconnected seat (room or game). `name` is the player the host
    /// saw there: refused when someone else has the seat by now.
    Remove {
        seat: usize,
        name: String,
    },
    OpenSeat {
        seat: usize,
        name: String,
    },
    /// Host: start the game.
    Start,
    /// Take an open seat of a game under way.
    GameTake {
        seat: usize,
    },
    /// Take the seat back after another window took it, or try again after a stop.
    Rejoin,
    /// Leave: a guest keeps its seat's credential; the host ends the game for everyone.
    Leave,
    /// The wanted socket opened, or closed (`code` and `reason` as the WebSocket gave them).
    Opened {
        r#gen: u32,
    },
    Closed {
        r#gen: u32,
        #[serde(default)]
        code: u16,
        #[serde(default)]
        reason: String,
    },
    /// A web request finished (`status` 0: no answer).
    HttpDone {
        id: u32,
        status: u16,
        #[serde(default)]
        body: String,
        #[serde(default)]
        retry_after: Option<String>,
    },
}

/// What the online screens draw, and what Swift should do.
#[derive(Debug, Serialize)]
pub struct OnlineView {
    /// "home", "room", "joining" or "game".
    pub screen: &'static str,
    pub name: String,
    pub code: String,
    pub code_problem: Option<String>,
    pub games: GamesView,
    pub host_line: String,
    pub host_busy: bool,
    /// Hosting again would be refused the same way (the relay's limit): Host a game waits.
    pub host_blocked: bool,
    /// A muted status line for the dock (not a refusal).
    pub note: Option<String>,
    /// Host a game is the page's call to action (no game to join leads it).
    pub host_leads: bool,
    /// The saved game chosen to host ("Switzerland & Byzantium · Turn 40"): the dock says Host this save.
    pub host_save: Option<String>,
    pub room: Option<RoomView>,
    pub connection: Option<Conn>,
    pub notice: Option<String>,
    pub ended: Option<String>,
    pub socket: Option<SocketWant>,
    pub http: Vec<HttpWant>,
    pub game_version: u64,
    pub kept: Option<KeptSeat>,
}

#[derive(Debug, Serialize)]
pub struct GamesView {
    /// "loading", "ready" or "failed".
    pub state: &'static str,
    pub rows: Vec<GameRow>,
}

#[derive(Debug, Serialize)]
pub struct GameRow {
    pub room: String,
    pub name: String,
    pub line: String,
    pub note: Option<String>,
    pub locked: bool,
    pub playing: bool,
    pub full: bool,
    pub can_join: bool,
    pub verb: &'static str,
    pub joining: bool,
}

#[derive(Debug, Serialize)]
pub struct RoomView {
    pub title: String,
    pub host: bool,
    /// The host's private code, shown so friends can be told it.
    pub invite_code: Option<String>,
    pub seats: Vec<RoomSeat>,
    pub settings_line: String,
    /// Host: the room's map size and AI level, for its settings menus.
    pub map_size: Option<String>,
    pub level: Option<String>,
    pub can_add: bool,
    pub start_problem: Option<String>,
    pub start_line: String,
    pub my_seat: Option<usize>,
    pub my_ready: bool,
    pub my_people: Option<String>,
    pub ready_sub: String,
    pub leave_note: Option<String>,
    pub need_code: bool,
    pub code_wrong: bool,
    pub code_hint: String,
    /// A game under way: the seats this player can take.
    pub game_seats: Option<Vec<GameSeat>>,
    pub waiting: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RoomSeat {
    pub index: usize,
    pub title: String,
    pub who: String,
    pub team: String,
    /// The team's number in the room's settings (what a team change sends).
    pub team_id: i64,
    /// "you", "human", "ai" or "closed".
    pub kind: &'static str,
    /// Whose portrait the row shows; none for a random people, or an open or closed seat.
    pub faction: Option<String>,
    pub ready: bool,
    pub mine: bool,
    pub open: bool,
    pub can_take: bool,
    pub can_remove: bool,
    pub can_open: bool,
    pub occupant: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GameSeat {
    pub seat: usize,
    pub name: String,
    pub people: String,
    /// "Mongol", "Swiss": for "Take the Mongol seat".
    pub people_adjective: String,
    /// Whose portrait the row shows; none for a random people.
    pub faction: Option<String>,
}

/// The people whose portrait a seat shows: a random one has none yet.
fn portrait_of(faction: &str) -> Option<String> {
    (faction != "Random").then(|| faction.to_string())
}

fn people_name(faction: &str) -> String {
    if faction == "Random" {
        return "Random people".into();
    }
    serde_json::from_value::<Faction>(Value::String(faction.into()))
        .map(|f| legatum_core::data::faction_name(f).to_string())
        .unwrap_or_else(|_| faction.to_string())
}

/// The singular word for a people's empire or seat ("Mongol", "Swiss"): a faction name is plural.
fn people_adjective(faction: &str) -> String {
    if faction == "Random" {
        return "random".into();
    }
    serde_json::from_value::<Faction>(Value::String(faction.into()))
        .map(|f| legatum_core::data::faction_adjective(f).to_string())
        .unwrap_or_else(|_| faction.to_string())
}

fn level_label(level: AiDifficulty) -> &'static str {
    match level {
        AiDifficulty::Easy => "Easy",
        AiDifficulty::Normal => "Normal",
        AiDifficulty::Hard => "Hard",
    }
}

fn map_label(width: i64, height: i64) -> String {
    MapSizeId::ALL
        .into_iter()
        .find(|id| {
            let s = id.spec();
            s.0 as i64 == width && s.1 as i64 == height
        })
        .map(|id| format!("{id:?}"))
        .unwrap_or_else(|| format!("Custom {width}×{height}"))
}

impl Online {
    pub fn new(config: Config) -> Online {
        Online {
            relay: config.relay.trim_end_matches('/').to_string(),
            version: config.version,
            name: wire::player_name(&config.name),
            code: String::new(),
            now: 0.0,
            listing: false,
            games: Games::Loading,
            next_poll: 0.0,
            hosting: Hosting::Idle,
            role: None,
            link: None,
            session: None,
            game_seats: None,
            socket: None,
            socket_gen: 0,
            socket_open: false,
            attempt_opened: false,
            tunnel_retry_at: None,
            out: VecDeque::new(),
            http: Vec::new(),
            http_purpose: HashMap::new(),
            next_http: 1,
            kept: config.kept,
            game_version: 0,
            ended: None,
            problem: None,
            joining: None,
            note: None,
            seats_host_away: false,
            chosen_save: None,
        }
    }

    /// The game screen's session, once the game has started.
    pub fn session(&mut self) -> Option<&mut ClientSession> {
        self.session.as_mut()
    }

    /// The next bytes to send on the wanted socket.
    pub fn take_out(&mut self) -> Option<Vec<u8>> {
        self.pump();
        self.out.pop_front()
    }

    fn request(
        &mut self,
        purpose: Purpose,
        method: &'static str,
        url: String,
        body: Option<String>,
    ) {
        let id = self.next_http;
        self.next_http += 1;
        self.http_purpose.insert(id, purpose);
        self.http.push(HttpWant {
            id,
            method,
            url,
            body,
        });
    }

    fn in_flight(&self, purpose: Purpose) -> bool {
        self.http_purpose.values().any(|p| *p == purpose)
    }

    fn connect(&mut self, url: String, binary: bool) {
        self.socket_gen += 1;
        self.socket_open = false;
        self.attempt_opened = false;
        self.out.clear();
        self.socket = Some(SocketWant {
            r#gen: self.socket_gen,
            url,
            binary,
        });
    }

    fn disconnect(&mut self) {
        self.socket = None;
        self.socket_open = false;
        self.out.clear();
    }

    fn guest_url(&self, room: &str) -> String {
        format!(
            "{}/rooms/{}/ws",
            wire::ws_base(&self.relay),
            wire::url_part(room)
        )
    }

    fn advance_now(&mut self, now: f64) {
        if now.is_finite() {
            self.now = self.now.max(now);
        }
    }

    /// Answer one request with the view after it.
    pub fn call(&mut self, request: &str, now: f64) -> Result<OnlineView, String> {
        let request: OnlineRequest =
            serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
        self.advance_now(now);
        self.handle(request);
        self.pump();
        Ok(self.view())
    }

    fn handle(&mut self, request: OnlineRequest) {
        let now = self.now;
        match request {
            OnlineRequest::View | OnlineRequest::Pump => {}
            OnlineRequest::Tick => self.tick(),
            OnlineRequest::List { on } => {
                self.listing = on;
                if on {
                    self.next_poll = now;
                    self.tick();
                }
            }
            OnlineRequest::Name { name } => {
                self.name = wire::player_name(&name);
                if let Some(link) = &mut self.link
                    && link.room_seat.is_some()
                {
                    link.room_update(Some(&self.name), None);
                } else if let Some(link) = &mut self.link {
                    link.name = self.name.clone();
                }
            }
            OnlineRequest::Code { code } => {
                self.code = wire::typed_join_code(&code);
                if let Some(link) = &mut self.link {
                    link.code = self.code.clone();
                }
            }
            OnlineRequest::Host { save } => self.host(save),
            OnlineRequest::ChooseAutosave {
                dir,
                campaign,
                turn,
            } => {
                let dir = std::path::Path::new(&dir);
                let meta = crate::saves::game_turns(dir, &campaign)
                    .into_iter()
                    .find(|m| m.turn == turn);
                let text = meta.map(|m| crate::saves::read(dir, &m));
                match text {
                    Some(Ok(text)) => self.choose_save(&text),
                    _ => self.problem = Some(SAVE_GONE.into()),
                }
            }
            OnlineRequest::DropSave => {
                if !matches!(self.hosting, Hosting::Starting) && self.role.is_none() {
                    self.chosen_save = None;
                    self.problem = None;
                }
            }
            OnlineRequest::Join {
                room,
                playing,
                locked,
            } => self.join(room, playing, locked),
            OnlineRequest::RoomTake { seat } => {
                let reopen = self.link.as_ref().is_some_and(|l| l.stopped);
                if let Some(link) = &mut self.link {
                    link.code = self.code.clone();
                    link.name = self.name.clone();
                    if reopen {
                        link.restart();
                    }
                    link.take_room_seat(seat);
                }
                if reopen && let Some(Role::Guest { room, .. }) = &self.role {
                    let url = self.guest_url(room);
                    self.connect(url, false);
                }
            }
            OnlineRequest::RoomLeave => {
                if let Some(link) = &mut self.link {
                    link.leave_room_seat();
                }
            }
            OnlineRequest::RoomReady { ready } => {
                if let Some(link) = &mut self.link {
                    link.room_ready(ready);
                }
            }
            OnlineRequest::RoomPeople { faction } => {
                if let Some(Role::Host(host)) = &mut self.role
                    && let Ok(patch) = serde_json::from_value(json!({ "faction": faction }))
                {
                    let next = lobby::apply(&host.lobby, lobby::Change::SetSlot { seat: 0, patch });
                    if let Err(e) = host.set_lobby(next) {
                        self.problem = Some(e);
                    }
                }
                if let Some(link) = &mut self.link {
                    link.room_update(None, Some(&faction));
                }
            }
            OnlineRequest::RoomChange { change } => {
                if let Some(Role::Host(host)) = &mut self.role {
                    match serde_json::from_value::<lobby::Change>(change) {
                        Ok(change) => {
                            let next = lobby::apply(&host.lobby, change);
                            if let Err(e) = host.set_lobby(next) {
                                self.problem = Some(e);
                            } else {
                                self.problem = None;
                            }
                        }
                        Err(e) => {
                            // The reason is for the log; the player gets the plain line.
                            eprintln!("online room change refused: {e}");
                            self.problem = Some("That change could not be made.".into());
                        }
                    }
                }
            }
            OnlineRequest::Remove { seat, name } => self.admin(seat, &name, true),
            OnlineRequest::OpenSeat { seat, name } => self.admin(seat, &name, false),
            OnlineRequest::Start => {
                if let Some(Role::Host(host)) = &mut self.role {
                    match host.start(now) {
                        Ok(pumped) => {
                            self.problem = None;
                            self.take_pumped(pumped);
                        }
                        Err(e) => self.problem = Some(e),
                    }
                }
            }
            OnlineRequest::GameTake { seat } => {
                if let Some(Role::Guest { room, .. }) = &self.role {
                    let url = self.guest_url(room);
                    if let Some(link) = &mut self.link {
                        link.code = self.code.clone();
                        link.name = self.name.clone();
                        link.restart();
                        link.take_game_seat(seat);
                    }
                    self.game_seats = None;
                    self.connect(url, false);
                }
            }
            OnlineRequest::Rejoin => {
                if let (Some(Role::Guest { room, .. }), Some(link)) = (&self.role, &mut self.link) {
                    link.restart();
                    let url = self.guest_url(room);
                    self.connect(url, false);
                }
            }
            OnlineRequest::Leave => self.leave(),
            OnlineRequest::Opened { r#gen } => {
                if self.socket.as_ref().map(|s| s.r#gen) != Some(r#gen) {
                    return;
                }
                self.socket_open = true;
                self.attempt_opened = true;
                match &mut self.role {
                    Some(Role::Host(host)) => {
                        let pumped = host.tunnel_up(now);
                        self.take_pumped(pumped);
                    }
                    Some(Role::Guest { .. }) => {
                        if let Some(link) = &mut self.link {
                            link.opened(now);
                        }
                    }
                    None => {}
                }
            }
            OnlineRequest::Closed {
                r#gen,
                code,
                reason,
            } => {
                if self.socket.as_ref().map(|s| s.r#gen) != Some(r#gen) {
                    return;
                }
                self.socket = None;
                self.socket_open = false;
                self.out.clear();
                match &mut self.role {
                    Some(Role::Host(host)) => {
                        let (delay, pumped) = host.tunnel_down(now);
                        self.tunnel_retry_at = Some(now + delay);
                        self.take_pumped(pumped);
                    }
                    Some(Role::Guest { .. }) => {
                        if let Some(link) = &mut self.link {
                            link.closed(code, &reason, now);
                        }
                    }
                    None => {}
                }
            }
            OnlineRequest::HttpDone {
                id,
                status,
                body,
                retry_after,
            } => self.http_done(id, status, &body, retry_after.as_deref()),
        }
    }

    /// The player in `seat` now, as the host's screen names it (OnlineScreens.swift).
    fn player_in(&mut self, seat: usize) -> Option<String> {
        if let Some(session) = &mut self.session {
            let seats = &session.remote_mut()?.seats;
            return seats.iter().find(|s| s.seat == seat).map(shown_name);
        }
        let room = self.room_view()?;
        room.seats
            .into_iter()
            .find(|s| s.index == seat)
            .map(|s| s.occupant.unwrap_or_else(|| "this player".into()))
    }

    fn admin(&mut self, seat: usize, name: &str, remove: bool) {
        let in_game = self.session.is_some();
        if self.player_in(seat).as_deref() != Some(name) {
            // In a game the players page already shows who has the seat.
            if !in_game {
                self.problem = Some("That player is no longer in that seat.".into());
            }
            return;
        }
        self.problem = None;
        if let Some(link) = &mut self.link
            && matches!(self.role, Some(Role::Host(_)))
        {
            match (in_game, remove) {
                (true, true) => {
                    link.game_admin("game_remove", seat);
                }
                (true, false) => {
                    link.game_admin("game_release", seat);
                }
                (false, true) => link.room_admin("staging_remove", seat),
                (false, false) => link.room_admin("staging_release", seat),
            }
        }
    }

    fn host(&mut self, save: Option<String>) {
        if matches!(self.hosting, Hosting::Starting) || self.role.is_some() {
            return;
        }
        if let Some(problem) = wire::join_code_problem(&self.code) {
            self.problem = Some(problem);
            return;
        }
        let seed = {
            // A new map each time: the seed from the clock and a counter, as the setup page's random seed.
            use std::sync::atomic::{AtomicU64, Ordering};
            static COUNT: AtomicU64 = AtomicU64::new(0);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            (nanos
                ^ COUNT
                    .fetch_add(1, Ordering::Relaxed)
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15))
            .max(1)
        };
        let mut lobby = lobby::new_lobby(LobbyMode::Host, seed.to_string(), AiDifficulty::Hard);
        lobby.slots[0].name = self.name.clone();
        // The tests hand an engine save; the screens host the save the player chose.
        let chosen = self.chosen_save.as_ref();
        let save = save.or_else(|| chosen.map(|c| c.game.clone()));
        let playtest = chosen.and_then(|c| c.playtest.clone());
        let made = match &save {
            Some(save) => HostSide::from_save(save, lobby, &self.code, self.now)
                .map_err(|e| legatum_client::savefile::load_error_message(&e, playtest.as_deref())),
            None => HostSide::new(lobby, &self.code, self.now),
        };
        let host = match made {
            Ok(h) => h,
            Err(e) => {
                self.problem = Some(e);
                return;
            }
        };
        self.problem = None;
        self.ended = None;
        self.hosting = Hosting::Starting;
        self.role = Some(Role::Host(Box::new(host)));
        let mut link = SeatLink::new(&self.name, true);
        if save.is_some() {
            // A game under way: the host's own seat is the first.
            link.take_game_seat(0);
        }
        link.opened(self.now);
        self.link = Some(link);
        self.announce();
    }

    /// A save file chosen to host (Multiplayer's Host a saved game): it stays chosen, and Host hosts it, until its game
    /// opens or the player hosts a new game instead. A file that cannot be hosted is refused in the web's words.
    pub fn choose_save(&mut self, text: &str) {
        if matches!(self.hosting, Hosting::Starting) || self.role.is_some() {
            return;
        }
        match ChosenSave::read(text) {
            Ok(chosen) => {
                self.chosen_save = Some(chosen);
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// The hosted game as a save file (the web's `onlineSaveFile`: the host engine's save in a `legatum-save` envelope
    /// marked `online`), so it can be hosted again later. Only the host has it.
    pub fn hosted_save(&mut self, saved_at_ms: i64) -> Result<String, String> {
        let Some(Role::Host(host)) = &self.role else {
            return Err("Only the host keeps this game.".into());
        };
        let game = host.net.save_game()?;
        let view = self
            .session
            .as_ref()
            .map(|s| s.player_view())
            .ok_or(NO_GAME_YET)?;
        let mut envelope = legatum_client::envelope::build_envelope(
            game,
            legatum_client::envelope::EnvelopeInfo {
                turn: view.turn,
                names: view
                    .players
                    .iter()
                    .filter(|p| p.is_human)
                    .map(|p| p.name.clone())
                    .collect(),
                saved_at_ms,
                playtest: None,
                build: None,
                pending_orders: None,
            },
        );
        envelope.extra.insert("online".into(), Value::Bool(true));
        Ok(envelope.to_text())
    }

    fn announce(&mut self) {
        let locked = matches!(&self.role, Some(Role::Host(h)) if !h.code.is_empty());
        let body = json!({
            // The list names the room from its id: the host's name stays in the room.
            "name": "",
            "build": self.version.build.chars().take(40).collect::<String>(),
            "rules_version": self.version.rules_version,
            "protocol": self.version.protocol,
            "locked": locked,
        });
        let url = format!("{}/rooms", self.relay);
        self.request(Purpose::Announce, "POST", url, Some(body.to_string()));
    }

    fn join(&mut self, room: String, playing: bool, locked: bool) {
        if self.role.is_some() {
            return;
        }
        self.problem = None;
        self.ended = None;
        self.joining = Some(room.clone());
        let mut link = SeatLink::new(&self.name, false);
        link.code = self.code.clone();
        let kept = self.kept.clone().filter(|k| k.room == room);
        if playing {
            match kept {
                Some(k) => link = link.with_kept_seat(k.seat, &k.token),
                None => {
                    // Which seats are open is in the room's status.
                    let url = format!("{}/rooms/{}/api/status", self.relay, wire::url_part(&room));
                    self.request(Purpose::GameSeats, "GET", url, None);
                    self.role = Some(Role::Guest { room, locked });
                    self.link = Some(link);
                    return;
                }
            }
        }
        if !playing && !locked {
            link.auto_take_open_seat();
        }
        let url = self.guest_url(&room);
        self.role = Some(Role::Guest { room, locked });
        self.link = Some(link);
        self.connect(url, false);
    }

    fn leave(&mut self) {
        match &self.role {
            Some(Role::Host(_)) => {
                if self.socket_open {
                    self.out.push_back(HostSide::bye());
                }
            }
            Some(Role::Guest { .. }) => {
                if let Some(link) = &mut self.link
                    && link.room_seat.is_some()
                    && self.socket_open
                {
                    link.leave_room_seat();
                }
                // What the guest said last goes out before the socket closes.
                self.flush_link();
            }
            None => {}
        }
        self.role = None;
        self.end_game();
        self.socket = None;
        self.socket_open = false;
        self.hosting = Hosting::Idle;
        self.game_seats = None;
        self.seats_host_away = false;
        self.note = None;
        self.joining = None;
        self.ended = None;
    }

    fn end_game(&mut self) {
        self.link = None;
        self.session = None;
        self.game_version += 1;
    }

    fn tick(&mut self) {
        let now = self.now;
        // A refused Host a game works again once the relay's wait has passed.
        if let Hosting::Failed(refusal, secs, until) = self.hosting
            && now >= until
        {
            self.hosting = Hosting::Idle;
            if self.problem.as_deref() == Some(refusal.message(secs).as_str()) {
                self.problem = None;
            }
        }
        if self.listing
            && self.role.is_none()
            && now >= self.next_poll
            && !self.in_flight(Purpose::Lobby)
        {
            self.next_poll = now + LOBBY_POLL_MS;
            let url = format!("{}/lobby", self.relay);
            self.request(Purpose::Lobby, "GET", url, None);
        }
        match &mut self.role {
            Some(Role::Guest { room, .. }) => {
                let url = format!(
                    "{}/rooms/{}/ws",
                    wire::ws_base(&self.relay),
                    wire::url_part(room)
                );
                let mut due = false;
                if let Some(link) = &mut self.link {
                    link.tick(now, self.socket_open);
                    due = self.socket.is_none() && link.reconnect_due(now);
                }
                if due {
                    self.connect(url, false);
                }
            }
            Some(Role::Host(host)) => {
                if now - host.last_tick >= HOST_TICK_MS {
                    let pumped = host.tick(now);
                    self.take_pumped(pumped);
                }
                if let Some(at) = self.tunnel_retry_at
                    && now >= at
                {
                    self.tunnel_retry_at = None;
                    if self.attempt_opened || self.in_flight(Purpose::RoomCheck) {
                        self.open_tunnel();
                    } else if let Some(Role::Host(host)) = &self.role
                        && let Some(room) = host.room.clone()
                    {
                        // A tunnel that never opened: ask whether the relay still knows the room.
                        let url =
                            format!("{}/rooms/{}/api/status", self.relay, wire::url_part(&room));
                        self.request(Purpose::RoomCheck, "GET", url, None);
                    }
                }
            }
            None => {}
        }
    }

    fn open_tunnel(&mut self) {
        let base = wire::ws_base(&self.relay);
        if let Some(Role::Host(host)) = &self.role
            && let Some(url) = host.tunnel_url(&base)
        {
            self.connect(url, true);
        }
    }

    fn http_done(&mut self, id: u32, status: u16, body: &str, retry_after: Option<&str>) {
        self.http.retain(|h| h.id != id);
        let Some(purpose) = self.http_purpose.remove(&id) else {
            return;
        };
        let ok = (200..300).contains(&status);
        match purpose {
            Purpose::Lobby => {
                self.games = match (ok, wire::parse_lobby(body)) {
                    (true, Some(rooms)) => Games::Ready(rooms),
                    _ => Games::Failed,
                };
            }
            Purpose::Announce => {
                let key: Option<(String, String)> = ok
                    .then(|| serde_json::from_str::<Value>(body).ok())
                    .flatten()
                    .and_then(|v| {
                        Some((
                            v["room"].as_str()?.to_string(),
                            v["host_key"].as_str()?.to_string(),
                        ))
                    });
                match key {
                    Some((room, key)) => {
                        if let Some(Role::Host(host)) = &mut self.role {
                            host.room = Some(room);
                            host.key = Some(key);
                        }
                        self.hosting = Hosting::Idle;
                        self.note = None;
                        // The saved game is hosted: back on the list, Host a game starts a new one.
                        self.chosen_save = None;
                        self.open_tunnel();
                    }
                    None => {
                        let error = serde_json::from_str::<Value>(body)
                            .ok()
                            .and_then(|v| v["error"].as_str().map(str::to_string));
                        let (refusal, secs) = Refusal::of(status, error.as_deref(), retry_after);
                        let first = matches!(&self.role, Some(Role::Host(h)) if h.room.is_none() || matches!(self.hosting, Hosting::Starting));
                        if first {
                            // The game never opened: back to the list, saying why.
                            self.role = None;
                            self.link = None;
                            // Without the relay's wait, a minute: Host a game never stays refused for good.
                            let wait_ms = f64::from(secs.unwrap_or(60)) * 1000.0;
                            self.hosting = Hosting::Failed(refusal, secs, self.now + wait_ms);
                            self.problem = Some(refusal.message(secs));
                        } else {
                            // The relay forgot a running room and will not list it again yet: keep trying.
                            self.note = Some(Refusal::relisting_line(secs));
                            // The line says when the next try is, in whole minutes, so the next try is then.
                            let m = wire::minutes(Some(secs.unwrap_or(30))).unwrap_or(1);
                            let wait_ms = f64::from(m) * 60_000.0;
                            self.tunnel_retry_at =
                                Some(self.now + wait_ms.max(host::MAX_BACKOFF_MS));
                        }
                    }
                }
            }
            Purpose::RoomCheck => {
                if status == 404 {
                    self.announce();
                } else {
                    self.open_tunnel();
                }
            }
            Purpose::GameSeats => {
                let seats: Option<Vec<SeatStatus>> = ok
                    .then(|| serde_json::from_str::<Value>(body).ok())
                    .flatten()
                    .and_then(|v| serde_json::from_value(v["seats"].clone()).ok());
                match seats {
                    Some(seats) => {
                        self.seats_host_away = false;
                        self.game_seats = Some(seats);
                    }
                    None => {
                        // Not a refusal: a status line with a spinner in the room.
                        self.seats_host_away = true;
                        self.game_seats = Some(Vec::new());
                    }
                }
            }
        }
    }

    /// One message on the wanted socket (`gen`): text for a guest, a binary frame for the host's tunnel.
    pub fn receive(&mut self, r#gen: u32, bytes: &[u8], now: f64) {
        self.advance_now(now);
        if self.socket.as_ref().map(|s| s.r#gen) != Some(r#gen) {
            return;
        }
        match &mut self.role {
            Some(Role::Host(host)) => {
                let pumped = host.frame(bytes, self.now);
                self.take_pumped(pumped);
            }
            Some(Role::Guest { .. }) => {
                if let (Some(link), Ok(text)) = (&mut self.link, std::str::from_utf8(bytes)) {
                    link.receive(text);
                }
            }
            None => {}
        }
        self.pump();
    }

    /// What the host's engine produced: frames out, texts to the host's own seat.
    fn take_pumped(&mut self, pumped: Pumped) {
        if self.socket_open {
            self.out.extend(pumped.frames);
        }
        if let Some(link) = &mut self.link {
            for text in &pumped.local {
                link.receive(text);
            }
            if pumped.local_closed {
                link.closed(1000, "", self.now);
            }
        }
    }

    /// Move everything along: the game screen's orders and Ready to its seat, the seat's texts to the host, the
    /// host's answers back, and what the seat learned to the game screen. Repeats until nothing moves.
    fn pump(&mut self) {
        for _ in 0..64 {
            // What the host's engine has to send (a settings change, its timers) goes first.
            if let Some(Role::Host(host)) = &mut self.role {
                let pumped = host.pump(self.now);
                self.take_pumped(pumped);
            }
            self.feed_session();
            self.drain_session();
            if !self.flush_link() {
                break;
            }
        }
        self.check_ended();
    }

    /// Send the link's texts: to the relay for a guest, into the engine for the host. True if any went.
    fn flush_link(&mut self) -> bool {
        let Some(link) = &mut self.link else {
            return false;
        };
        if link.outbox.is_empty() {
            return false;
        }
        let texts = std::mem::take(&mut link.outbox);
        match &mut self.role {
            Some(Role::Host(host)) => {
                let now = self.now;
                let mut all = Pumped::default();
                for text in texts {
                    let mut p = host.local_text(&text, now);
                    all.frames.append(&mut p.frames);
                    all.local.append(&mut p.local);
                    all.local_closed |= p.local_closed;
                }
                self.take_pumped(all);
            }
            Some(Role::Guest { .. }) if self.socket_open => {
                self.out.extend(texts.into_iter().map(String::into_bytes));
            }
            Some(Role::Guest { .. }) | None => {}
        }
        true
    }

    /// Give the game screen what its seat learned.
    fn feed_session(&mut self) {
        let host = matches!(self.role, Some(Role::Host(_)));
        let Some(link) = &mut self.link else {
            return;
        };
        let mut changed = false;
        while let Some(event) = link.events.pop_front() {
            changed = true;
            match event {
                GameEvent::View {
                    view,
                    game_id,
                    turn,
                    resync,
                    watch,
                } => match &mut self.session {
                    Some(session) => {
                        if let Some(r) = session.remote_mut() {
                            r.perspectives = link.perspectives;
                        }
                        session.remote_view(*view, &game_id, turn, resync, watch)
                    }
                    None => {
                        let mut remote = RemoteTurn::new(game_id, link.seat.unwrap_or(0), host);
                        remote.watch = watch;
                        remote.perspectives = link.perspectives;
                        match ClientSession::remote(*view, resync.unwrap_or_default(), remote) {
                            Ok(mut session) => {
                                if let Some(r) = session.remote_mut() {
                                    r.seats = link.seats.clone();
                                    r.seconds_left = link.seconds_left;
                                }
                                self.session = Some(session);
                            }
                            Err(e) => self.problem = Some(e),
                        }
                    }
                },
                GameEvent::Seats {
                    seats,
                    seconds_left,
                } => {
                    if let Some(r) = self.session.as_mut().and_then(ClientSession::remote_mut) {
                        if let Some(mine) = seats.iter().find(|s| s.seat == r.seat)
                            && r.want_ready.is_none()
                        {
                            r.ready = mine.ready;
                        }
                        r.seats = seats;
                        r.seconds_left = seconds_left;
                    }
                }
                GameEvent::Validation(errors) => {
                    if let Some(session) = &mut self.session {
                        session.remote_validation(errors);
                    }
                }
                GameEvent::Forecast { req_id, forecast } => {
                    if let Some(r) = self.session.as_mut().and_then(ClientSession::remote_mut)
                        && let Some(key) = r.forecast_req.remove(&req_id)
                    {
                        r.forecasts
                            .insert(key, serde_json::from_value(forecast).ok().flatten());
                    }
                }
            }
        }
        let conn = link.conn;
        if let Some(r) = self.session.as_mut().and_then(ClientSession::remote_mut)
            && r.conn != conn
        {
            if r.conn == Conn::Open {
                r.reconnected();
            }
            r.conn = conn;
            changed = true;
        }
        if let Some((seat, token)) = link.kept()
            && let Some(Role::Guest { room, .. }) = &self.role
        {
            let kept = KeptSeat {
                room: room.clone(),
                seat,
                name: link.name.clone(),
                token,
            };
            if self.kept.as_ref() != Some(&kept) {
                self.kept = Some(kept);
            }
        }
        if changed {
            self.game_version += 1;
        }
    }

    /// Send the game screen's new orders, Ready and forecast questions.
    fn drain_session(&mut self) {
        let now = self.now;
        let (Some(session), Some(link)) = (&mut self.session, &mut self.link) else {
            return;
        };
        session.remote_watch_ready();
        let (turn, orders) = session.remote_plan();
        let Some(r) = session.remote_mut() else {
            return;
        };
        if let Some(who) = r.want_perspective.take() {
            link.set_perspective(who);
        }
        if r.sent.as_ref() != Some(&orders) && link.send_orders(turn, &orders) {
            r.sent = Some(orders.clone());
            r.validating.push_back(orders);
            // The host clears Ready when the orders change; the picks made at that Ready go with it, so editing the
            // plan back does not send them again without a Ready.
            if r.want_ready.is_none() {
                r.ready = false;
                r.submit = None;
            }
        }
        if let Some(ready) = r.want_ready.take()
            && !link.send_ready(turn, ready)
        {
            r.ready = false;
        }
        // This phone's own host is not behind the relay.
        let asked: Vec<ForecastAsk> = if link.local {
            r.asked.borrow_mut().drain(..).collect()
        } else {
            r.asks_due(now)
        };
        for ask in asked {
            if let Some(id) = link.ask_forecast(&ask) {
                r.forecast_req.insert(id, ask);
            }
        }
    }

    /// The seat is no longer ours, or the host closed its room: the online game is over for this phone.
    fn check_ended(&mut self) {
        let Some(link) = &self.link else {
            return;
        };
        let closed = link.room_closed && !link.local;
        let why = link
            .seat_lost
            .or(closed.then_some("The host closed the game room."));
        if let Some(why) = why {
            if link.seat_lost.is_some()
                && let Some(Role::Guest { room, .. }) = &self.role
                && self.kept.as_ref().is_some_and(|k| &k.room == room)
            {
                self.kept = None;
            }
            self.role = None;
            self.disconnect();
            self.end_game();
            self.joining = None;
            self.ended = Some(why.into());
        }
    }

    // ---- What to draw ----

    pub fn view(&mut self) -> OnlineView {
        let http = std::mem::take(&mut self.http);
        let screen = match (&self.role, &self.link, &self.session) {
            (None, _, _) => "home",
            (Some(_), _, Some(_)) => "game",
            (Some(_), Some(link), None) if link.in_game && self.game_seats.is_none() => "joining",
            _ => "room",
        };
        let notice = self
            .problem
            .clone()
            .or_else(|| self.link.as_ref().and_then(|l| l.notice.clone()));
        let host_problem = match &self.hosting {
            Hosting::Failed(r, s, _) => Some((r.retry_line(*s), r.retry_would_fail())),
            _ => None,
        };
        let rows = self.game_rows();
        // A chosen save is why the player came: hosting it leads (the web's `leadRoom` is null with `hostSave`).
        let host_leads = host_problem.as_ref().is_none_or(|(_, fails)| !fails)
            && (self.chosen_save.is_some() || !rows.iter().any(|r| r.can_join))
            || host_problem.as_ref().is_some_and(|(_, fails)| !fails);
        let saved_line = self.chosen_save.as_ref().map(|c| c.line.clone());
        OnlineView {
            screen,
            name: self.name.clone(),
            code: self.code.clone(),
            code_problem: wire::join_code_problem(&self.code),
            games: GamesView {
                state: match self.games {
                    Games::Loading => "loading",
                    Games::Ready(_) => "ready",
                    Games::Failed => "failed",
                },
                rows,
            },
            host_line: match (&self.hosting, &host_problem) {
                (Hosting::Starting, _) => "Opening your game…".into(),
                (_, Some((line, _))) => line.clone(),
                _ => saved_line
                    .clone()
                    .unwrap_or_else(|| "Friends join you".into()),
            },
            host_save: saved_line,
            host_busy: matches!(self.hosting, Hosting::Starting),
            host_blocked: host_problem.as_ref().is_some_and(|(_, fails)| *fails),
            note: self.note.clone(),
            host_leads,
            room: (screen == "room" || screen == "joining")
                .then(|| self.room_view())
                .flatten(),
            connection: self.link.as_ref().map(|l| l.conn),
            notice,
            ended: self.ended.clone(),
            socket: self.socket.clone(),
            http,
            game_version: self.game_version,
            kept: self.kept.clone(),
        }
    }

    fn game_rows(&self) -> Vec<GameRow> {
        let Games::Ready(rooms) = &self.games else {
            return Vec::new();
        };
        rooms
            .iter()
            .map(|room| {
                let mismatch = wire::version_problem(room, &self.version);
                let yours = self.kept.as_ref().is_some_and(|k| k.room == room.room);
                let full = room.open_seats == 0 && !yours;
                let status = if yours {
                    "You have a seat here".to_string()
                } else {
                    wire::phase_text(room)
                };
                GameRow {
                    room: room.room.clone(),
                    name: room.name.clone(),
                    line: format!("{} · {status}", wire::seats_text(room)),
                    note: mismatch.clone(),
                    locked: room.locked,
                    playing: room.playing,
                    full,
                    can_join: mismatch.is_none() && !full && self.role.is_none(),
                    verb: if yours && room.playing {
                        "Rejoin"
                    } else {
                        "Join"
                    },
                    joining: self.joining.as_deref() == Some(room.room.as_str()),
                }
            })
            .collect()
    }

    fn room_view(&self) -> Option<RoomView> {
        let link = self.link.as_ref()?;
        let host = match &self.role {
            Some(Role::Host(h)) => Some(h.as_ref()),
            _ => None,
        };
        let title = match &self.role {
            Some(Role::Host(h)) => h
                .room
                .as_deref()
                .map_or("Game room".into(), wire::listed_room_name),
            Some(Role::Guest { room, .. }) => wire::listed_room_name(room),
            None => return None,
        };
        let locked =
            matches!(&self.role, Some(Role::Guest { locked: true, .. })) || link.code_needed;
        let code_wrong = link.code_refused.as_deref().is_some_and(|c| c == self.code);
        let code_hint = if code_wrong {
            link.notice
                .clone()
                .filter(|n| n.contains("Wait a minute"))
                .unwrap_or_else(|| "Wrong code. Check it with the host and try again.".into())
        } else if !self.code.is_empty() {
            "Now take a seat.".into()
        } else {
            "Type the code the host gave you, then take a seat.".into()
        };
        if let Some(seats) = &self.game_seats {
            // A game under way: the seats nobody holds.
            let open: Vec<GameSeat> = seats
                .iter()
                .filter(|s| !s.reserved)
                .map(|s| GameSeat {
                    seat: s.seat,
                    name: s.name.clone(),
                    people: people_name(&s.faction),
                    people_adjective: people_adjective(&s.faction),
                    faction: portrait_of(&s.faction),
                })
                .collect();
            return Some(RoomView {
                title,
                host: false,
                invite_code: None,
                waiting: self.seats_host_away.then(|| HOST_AWAY.to_string()),
                game_seats: Some(open),
                seats: Vec::new(),
                settings_line: String::new(),
                map_size: None,
                level: None,
                can_add: false,
                start_problem: None,
                start_line: String::new(),
                my_seat: None,
                my_ready: false,
                my_people: None,
                ready_sub: String::new(),
                leave_note: None,
                need_code: locked,
                code_wrong,
                code_hint,
            });
        }
        let Some(state) = &link.staging else {
            return Some(RoomView {
                title,
                host: host.is_some(),
                invite_code: None,
                seats: Vec::new(),
                settings_line: String::new(),
                map_size: None,
                level: None,
                can_add: false,
                start_problem: None,
                start_line: String::new(),
                my_seat: None,
                my_ready: false,
                my_people: None,
                ready_sub: String::new(),
                leave_note: None,
                need_code: false,
                code_wrong: false,
                code_hint: String::new(),
                game_seats: None,
                waiting: Some(if link.in_game {
                    "Joining the game…".into()
                } else if link.conn == Conn::Open || link.local {
                    "Waiting for the host to open a game room…".into()
                } else {
                    HOST_AWAY.into()
                }),
            });
        };
        let config = &state["config"];
        let empty = Vec::new();
        let seats_cfg = config["seats"].as_array().unwrap_or(&empty);
        let occupants = state["occupants"].as_array().unwrap_or(&empty);
        let my_seat = if link.local { Some(0) } else { link.room_seat };
        // Team labels in order of first appearance, as the web numbers them.
        let mut team_order: Vec<i64> = Vec::new();
        for s in seats_cfg {
            let t = s["team"].as_i64().unwrap_or(0);
            if s["kind"] != "closed" && !team_order.contains(&t) {
                team_order.push(t);
            }
        }
        let mut seats = Vec::new();
        for (i, s) in seats_cfg.iter().enumerate() {
            let kind = s["kind"].as_str().unwrap_or("closed");
            let o = occupants.get(i).filter(|o| !o.is_null());
            let mine = my_seat == Some(i);
            let slot_kind = match kind {
                "host" => {
                    if host.is_some() {
                        "you"
                    } else {
                        "human"
                    }
                }
                "open" => {
                    if mine {
                        "you"
                    } else {
                        "human"
                    }
                }
                "ai" => "ai",
                _ => "closed",
            };
            if kind == "closed" && host.is_none() {
                continue;
            }
            let faction = o
                .and_then(|o| o["faction"].as_str())
                .or(s["faction"].as_str())
                .unwrap_or("Random")
                .to_string();
            let occupant_name = o.and_then(|o| o["name"].as_str()).map(str::to_string);
            let connected = o.is_some_and(|o| o["connected"] == true);
            let ready = o.is_some_and(|o| o["ready"] == true) && connected;
            let open = kind == "open" && o.is_none() && !mine;
            let (title, who) = if kind == "closed" {
                ("Closed seat".to_string(), "Closed".to_string())
            } else {
                let who = if mine {
                    if i == 0 {
                        "You · host".into()
                    } else {
                        "You".into()
                    }
                } else if i == 0 {
                    format!(
                        "{} · host",
                        occupant_name.clone().unwrap_or_else(|| "The host".into())
                    )
                } else if kind == "ai" {
                    "AI".into()
                } else {
                    match (&occupant_name, connected) {
                        (Some(n), true) => n.clone(),
                        (Some(n), false) => format!("{n} · not connected"),
                        (None, _) => "Waiting for a player".into(),
                    }
                };
                (
                    if open {
                        "Open seat".into()
                    } else {
                        people_name(&faction)
                    },
                    who,
                )
            };
            let team = s["team"].as_i64().unwrap_or(0);
            let label = team_order
                .iter()
                .position(|t| *t == team)
                .map_or(1, |p| p + 1);
            seats.push(RoomSeat {
                index: i,
                title,
                who,
                team: format!("Team {label}"),
                team_id: team,
                kind: slot_kind,
                faction: portrait_of(&faction).filter(|_| kind != "closed" && !open),
                ready: ready || (i == 0 && connected),
                mine,
                open,
                can_take: !link.local && link.room_seat.is_none() && open,
                can_remove: host.is_some() && i != 0 && o.is_some() && connected,
                can_open: host.is_some() && i != 0 && o.is_some() && !connected,
                occupant: occupant_name,
            });
        }
        let width = config["width"].as_i64().unwrap_or(0);
        let height = config["height"].as_i64().unwrap_or(0);
        let ais: Vec<&Value> = seats_cfg.iter().filter(|s| s["kind"] == "ai").collect();
        let level = ais
            .iter()
            .filter_map(|s| s["difficulty"].as_str())
            .max_by_key(|d| match *d {
                "Easy" => 0,
                "Normal" => 1,
                _ => 2,
            })
            .unwrap_or("Hard");
        let timer = config["turn_timer_seconds"].as_u64().unwrap_or(0);
        let timer_text = match timer {
            0 => "no turn timer".to_string(),
            s if s < 60 => format!("{s} s turns"),
            s => format!("{} min turns", s / 60),
        };
        let settings_line = format!(
            "{} map · {level} AI · {timer_text}",
            map_label(width, height)
        );
        let opens: Vec<usize> = seats_cfg
            .iter()
            .enumerate()
            .filter(|(_, s)| s["kind"] == "open")
            .map(|(i, _)| i)
            .collect();
        let everyone_ready = opens.iter().all(|i| {
            occupants
                .get(*i)
                .is_some_and(|o| o["connected"] == true && o["ready"] == true)
        });
        let me = my_seat
            .and_then(|i| occupants.get(i))
            .filter(|o| !o.is_null());
        let my_ready = me.is_some_and(|o| o["ready"] == true);
        let (start_problem, start_line, map_size, level_now, can_add) = match host {
            Some(h) => {
                let problem = lobby::problems(&h.lobby).into_iter().next().or_else(|| {
                    (!everyone_ready)
                        .then(|| "Waiting for every online seat to be taken and Ready.".to_string())
                });
                let empires = h
                    .lobby
                    .slots
                    .iter()
                    .filter(|s| s.kind != lobby::SlotKind::Closed)
                    .count();
                (
                    problem,
                    format!(
                        "{empires} empires · {} map",
                        map_label(width, height).to_lowercase()
                    ),
                    Some(map_label(width, height)),
                    Some(level_label(h.lobby.difficulty).to_string()),
                    h.lobby.slots.len() < lobby::MAX_PLAYERS,
                )
            }
            None => (None, String::new(), None, None, false),
        };
        Some(RoomView {
            title,
            host: host.is_some(),
            invite_code: host
                .filter(|h| !h.code.is_empty())
                .map(|h| h.code.to_uppercase()),
            seats,
            settings_line,
            map_size,
            level: level_now,
            can_add,
            start_problem,
            start_line,
            my_seat: link.room_seat.or(if link.local { Some(0) } else { None }),
            my_ready,
            my_people: me.and_then(|o| o["faction"].as_str()).map(str::to_string),
            ready_sub: if !my_ready {
                "Lock in your seat and people".into()
            } else if everyone_ready {
                "Everyone is ready. Waiting for the host".into()
            } else {
                "Waiting for the others. Tap to change your mind".into()
            },
            leave_note: if link.conn != Conn::Open {
                Some("You can leave once the host is back.".into())
            } else if link.leaving {
                Some("Leaving your seat…".into())
            } else {
                None
            },
            need_code: locked && link.room_seat.is_none() && host.is_none(),
            code_wrong,
            code_hint,
            game_seats: None,
            waiting: None,
        })
    }
}

// ---- C entry points (`include/legatum_engine.h`), on the engine thread like every other call ----

fn c_text(text: String) -> *mut c_char {
    CString::new(text).unwrap_or_default().into_raw()
}

fn answer(result: Result<OnlineView, String>) -> *mut c_char {
    c_text(
        match result.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())) {
            Ok(v) => json!({ "ok": true, "v": v }),
            Err(e) => json!({ "ok": false, "e": e }),
        }
        .to_string(),
    )
}

fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        Err(format!(
            "internal error: {}",
            legatum_wasm::panic_message(&*payload)
        ))
    })
}

/// Start online play from its config (`{"relay": "https://…", "build": "…", "rules_version": 90, "protocol": 1,
/// "name": "Ada", "kept": null}`). Null if the config cannot be read.
///
/// # Safety
/// `config` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_new(config: *const c_char) -> *mut Online {
    if config.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller passes a valid NUL-terminated string.
    let Ok(text) = unsafe { CStr::from_ptr(config) }.to_str() else {
        return std::ptr::null_mut();
    };
    match guarded(|| {
        let config: Config = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Ok(Online::new(config))
    }) {
        Ok(online) => Box::into_raw(Box::new(online)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Answer one request with `{"ok": true, "v": OnlineView}`. Free the answer with `legatum_engine_free`.
///
/// # Safety
/// `online` must come from `legatum_online_new` and not be freed; `request` a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_call(
    online: *mut Online,
    request: *const c_char,
    now_ms: f64,
) -> *mut c_char {
    answer(guarded(|| {
        if online.is_null() || request.is_null() {
            return Err("no online game or request".into());
        }
        // SAFETY: the caller passes a live object and a valid string.
        let (online, text) = unsafe { (&mut *online, CStr::from_ptr(request)) };
        online.call(
            text.to_str()
                .map_err(|_| "bad request: not UTF-8".to_string())?,
            now_ms,
        )
    }))
}

/// One message on the socket of generation `gen` (`len` bytes: UTF-8 text for a guest, a frame for the host), answered
/// as `legatum_online_call`.
///
/// # Safety
/// `online` must be live; `bytes` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_receive(
    online: *mut Online,
    r#gen: u32,
    bytes: *const u8,
    len: usize,
    now_ms: f64,
) -> *mut c_char {
    answer(guarded(|| {
        if online.is_null() || (bytes.is_null() && len > 0) {
            return Err("no online game".into());
        }
        // SAFETY: as the caller promised.
        let (online, bytes) = unsafe {
            (
                &mut *online,
                if len == 0 {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(bytes, len)
                },
            )
        };
        online.receive(r#gen, bytes, now_ms);
        Ok(online.view())
    }))
}

/// Choose a save file to host (`len` bytes of a `legatum-save` envelope: a file the player picked, or a synced game
/// just downloaded), answered as `legatum_online_call`; a save that cannot be hosted is the view's `notice`.
///
/// # Safety
/// `online` must be live; `text` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_choose_save(
    online: *mut Online,
    text: *const u8,
    len: usize,
    now_ms: f64,
) -> *mut c_char {
    answer(guarded(|| {
        if online.is_null() || text.is_null() {
            return Err("no online game or save".into());
        }
        // SAFETY: as the caller promised.
        let (online, bytes) = unsafe { (&mut *online, std::slice::from_raw_parts(text, len)) };
        online.advance_now(now_ms);
        match std::str::from_utf8(bytes) {
            Ok(text) => online.choose_save(text),
            Err(_) => online.problem = Some(legatum_client::savefile::NOT_A_SAVE_MESSAGE.into()),
        }
        online.pump();
        Ok(online.view())
    }))
}

/// The hosted game as a save file's text (Save to file), stamped `saved_at_ms`; null with the reason in `*error`
/// (free both with `legatum_engine_free`) when this phone does not host a game under way.
///
/// # Safety
/// `online` must be live; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_save(
    online: *mut Online,
    saved_at_ms: i64,
    error: *mut *mut c_char,
) -> *mut c_char {
    let saved = guarded(|| {
        if online.is_null() {
            return Err("no online game".into());
        }
        // SAFETY: as the caller promised.
        unsafe { &mut *online }.hosted_save(saved_at_ms)
    });
    match saved {
        Ok(text) => c_text(text),
        Err(e) => {
            if !error.is_null() {
                // SAFETY: the caller passes a writable pointer.
                unsafe { *error = c_text(e) };
            }
            std::ptr::null_mut()
        }
    }
}

/// The next message to send on the wanted socket, `*len` bytes (text for a guest, a frame for the host), or null when
/// there is none. Free it with `legatum_online_free_bytes`.
///
/// # Safety
/// `online` must be live; `len` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_take_out(online: *mut Online, len: *mut usize) -> *mut u8 {
    if online.is_null() || len.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: as the caller promised.
    let online = unsafe { &mut *online };
    match guarded(|| Ok(online.take_out())).ok().flatten() {
        Some(bytes) => {
            let boxed = bytes.into_boxed_slice();
            // SAFETY: `len` is writable.
            unsafe { *len = boxed.len() };
            Box::into_raw(boxed) as *mut u8
        }
        None => std::ptr::null_mut(),
    }
}

/// Free bytes from `legatum_online_take_out`.
///
/// # Safety
/// `bytes` and `len` must be exactly what `legatum_online_take_out` gave, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_free_bytes(bytes: *mut u8, len: usize) {
    if !bytes.is_null() {
        // SAFETY: made by `Box::into_raw` of a boxed slice of this length.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes, len)) });
    }
}

/// The game screen's session once the game started, else null. It belongs to the online object: use it with
/// `legatum_client_call` and the other session calls, never `legatum_client_free`.
///
/// # Safety
/// `online` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_client(online: *mut Online) -> *mut ClientSession {
    if online.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: as the caller promised.
    match unsafe { &mut *online }.session() {
        Some(session) => session as *mut ClientSession,
        None => std::ptr::null_mut(),
    }
}

/// Free the online object (and its game). The socket should be closed first (a host's game ends with it).
///
/// # Safety
/// `online` must come from `legatum_online_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_online_free(online: *mut Online) {
    if !online.is_null() {
        // SAFETY: made by `Box::into_raw`.
        drop(unsafe { Box::from_raw(online) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `drain_session` does when it sends a list.
    fn send(r: &mut RemoteTurn, list: &[Order]) {
        r.sent = Some(list.to_vec());
        r.validating.push_back(list.to_vec());
    }

    #[test]
    fn a_dropped_connection_forgets_the_answers_it_owed() {
        let skip = |u: u32| Order::SkipUnit { unit: UnitId(u) };
        let l = vec![skip(1), skip(2)];
        let l2 = vec![skip(3), skip(2)];
        let mut r = RemoteTurn::new("g".into(), 1, false);
        // L goes, and the connection drops before its answer.
        send(&mut r, &l);
        let ask = ForecastAsk {
            unit: UnitId(1),
            target: Hex { q: 2, r: 3 },
            ranged: true,
            wars: Vec::new(),
        };
        assert!(r.forecast(ask.clone()).is_none());
        let asked = r.asked.borrow_mut().drain(..).collect::<Vec<_>>();
        r.forecast_req.insert(7, asked[0].clone());
        r.reconnected();
        // The rejoin sends L again; then L2, then back to L, before any answer.
        send(&mut r, &l);
        send(&mut r, &l2);
        send(&mut r, &l);
        let fine = r.validated(Vec::new(), &l);
        assert!(fine.is_none());
        // L2's answer refuses its first order: it pairs with L2, not with an L, so L keeps both orders.
        let refused = vec![OrderError {
            index: 0,
            message: "No.".into(),
        }];
        assert!(r.validated(refused, &l).is_none());
        assert!(r.validated(Vec::new(), &l).is_none());
        assert!(r.errors_for(&l).is_empty());
        // The forecast lost in the drop is asked again.
        assert!(r.forecast(ask.clone()).is_none());
        assert_eq!(*r.asked.borrow(), vec![ask]);
    }

    #[test]
    fn forecast_questions_go_a_few_at_a_time_and_the_chosen_one_first() {
        let ask = |q: i32| ForecastAsk {
            unit: UnitId(1),
            target: Hex { q, r: 0 },
            ranged: true,
            wars: Vec::new(),
        };
        let mut r = RemoteTurn::new("g".into(), 1, false);
        // A Stealth Bomber's page: 200 targets, and the player picks the last.
        for q in 0..200 {
            assert!(r.forecast(ask(q)).is_none());
        }
        r.ask_first(&ask(199));
        let first = r.asks_due(1000.0);
        assert_eq!(first.len(), FORECAST_BURST as usize);
        assert_eq!(first[..2], [ask(199), ask(0)]);
        // Nothing more in the same moment; three more a second later.
        assert!(r.asks_due(1000.0).is_empty());
        assert_eq!(r.asks_due(2000.0).len(), 3);
        // The page closes: the next snapshot asks for one forecast, and the old questions are gone.
        r.new_asks();
        assert!(r.forecast(ask(500)).is_none());
        assert_eq!(r.asks_due(3000.0), vec![ask(500)]);
        assert!(r.asks_due(60_000.0).is_empty());
    }

    #[test]
    fn an_empire_is_named_in_the_singular() {
        assert_eq!(people_adjective("Mongols"), "Mongol");
        assert_eq!(people_adjective("Switzerland"), "Swiss");
        assert_eq!(people_name("Mongols"), "Mongols");
    }

    #[test]
    fn a_player_without_a_name_is_a_player() {
        let seat = |name: &str| SeatStatus {
            seat: 1,
            player: 1,
            name: name.into(),
            faction: "Sparta".into(),
            connected: false,
            reserved: true,
            ready: false,
            orders: 0,
            stand_in: false,
        };
        assert_eq!(shown_name(&seat("")), "A player");
        assert_eq!(shown_name(&seat("Ada")), "Ada");
        assert_eq!(
            names_list(vec!["Ada".into(), shown_name(&seat("")), "Cy".into()]),
            "Ada, A player and Cy"
        );
    }

    #[test]
    fn online_players_status_hides_unmet_and_random_seats() {
        let mut view = legatum_core::player_view(
            &legatum_core::new_game(&crate::session::solo_setup(7, Faction::Switzerland)),
            PlayerId(0),
        );
        // Only seat 0 (self) and seat 1 are met; seats 2 and 3 are unmet (seat 3 picked Random in lobby).
        view.diplomacy.met = vec![view.players[0].team, view.players[1].team];
        let mut r = RemoteTurn::new("g".into(), 0, true);
        let mk = |seat: usize, name: &str, faction: &str| SeatStatus {
            seat,
            player: seat as u8,
            name: name.into(),
            faction: faction.into(),
            connected: true,
            reserved: true,
            ready: false,
            orders: 0,
            stand_in: false,
        };
        r.seats = vec![
            mk(0, "Host", "Switzerland"),
            mk(
                1,
                "Met",
                legatum_core::data::faction_name(view.players[1].faction),
            ),
            mk(
                2,
                "Unmet",
                legatum_core::data::faction_name(view.players[2].faction),
            ),
            mk(3, "Mystery", "Random"),
        ];
        let status = r.status(&view);
        assert_eq!(status.seats[0].people, "Switzerland");
        assert_eq!(status.seats[0].people_adjective.as_deref(), Some("Swiss"));
        assert_eq!(
            status.seats[1].people,
            legatum_core::data::faction_name(view.players[1].faction)
        );
        assert_eq!(
            status.seats[1].people_adjective.as_deref(),
            Some(legatum_core::data::faction_adjective(
                view.players[1].faction
            ))
        );
        let face = |i: usize| Some(format!("{:?}", view.players[i].faction));
        assert_eq!(status.seats[0].faction, face(0));
        assert_eq!(status.seats[1].faction, face(1));
        for idx in [2, 3] {
            assert_eq!(status.seats[idx].people, "Not met yet");
            assert_eq!(status.seats[idx].faction, None);
            assert_eq!(status.seats[idx].people_adjective, None);
            let encoded = serde_json::to_value(&status.seats[idx]).unwrap();
            assert!(encoded.get("people_adjective").is_none());
            assert!(encoded.get("faction").is_none());
        }
        // An unmet disconnected seat's away line never names its empire, with or without AI stand-in.
        r.conn = Conn::Open;
        r.seats[2].connected = false;
        r.seats[2].stand_in = false;
        assert_eq!(
            r.status(&view).away.as_deref(),
            Some("Unmet is not connected, so Unmet's empire gets no orders this turn.")
        );
        r.seats[2].stand_in = true;
        assert_eq!(
            r.status(&view).away.as_deref(),
            Some("Unmet is not connected, so a Hard AI plays Unmet's empire this turn.")
        );
    }
}
