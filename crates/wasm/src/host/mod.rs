//! The authoritative online host (plans/online-play.md, plans/game-protocol.md): one game, its
//! staging room, seat credentials and every connected player. It has no transport and does no
//! I/O: the browser host (`app/src/browserHost.ts`) feeds it messages through [`net::NetHost`]
//! and writes what it queues to the relay tunnel or to the host's own UI. Saves and game
//! histories are handed to JavaScript, which keeps them in the browser.

mod credentials;
mod events;
pub mod net;
mod outbox;
mod protocol;
mod staging;

pub use protocol::{SeatStatus, Status};
pub use staging::{
    FactionChoice, Occupant, SeatKind, StagingConfig, StagingSeat, StagingSettings, StagingState,
};

use crate::session::{BrainKind, Session};
use events::visible_events;
use legatum_core::{
    GameSetup, GameState, Order, PlayerId, TeamId, forecast_attack_mode,
    forecast_city_assault_with_movement, forecast_combined_attack_with_departing,
    hide_unmet_for_guest, hide_unmet_in_errors, hide_unmet_in_events, player_view, validate_orders,
};
use protocol::{ClientMessage, ServerMessage, TurnReport};
use serde::Serialize;
use staging::{Room, RoomError, clean_name};
use std::{collections::BTreeMap, sync::Arc};

pub(crate) type ConnectionId = u64;

/// Wall-clock nanoseconds, for unique game and room ids (never for game rules).
fn now_nanos() -> u128 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() * 1_000_000.0) as u128
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    }
}

/// The relay's lobby row for this host (the tunnel's `summary` frame).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub players: usize,
    pub humans: usize,
    pub open_seats: usize,
    pub phase: &'static str,
    pub turn: u32,
}

struct Connection {
    sender: outbox::Sender,
    local: bool,
    watching: bool,
    show_seed: bool,
    /// Wrong join codes this connection has sent; the connection is closed at [`MAX_WRONG_CODES`].
    wrong_codes: u8,
    /// The seat this guest claimed with `game_take` and its credential: a claimed seat counts as
    /// held until the host opens or removes it, even before the guest joins it.
    claim: Option<(usize, String)>,
}

/// Wrong join codes one connection may send before the host closes it.
const MAX_WRONG_CODES: u8 = 5;
/// Longest join code a guest may send, and the limits of a code the host may set.
const MAX_CODE_SENT: usize = 32;
const CODE_LEN: std::ops::RangeInclusive<usize> = 4..=12;
/// Wrong join codes the whole game accepts per [`CODE_WINDOW_MS`], from every connection
/// together. A guest who is closed after five wrong codes can simply connect again, so the
/// per-connection limit alone lets a stranger try codes without end; this one bounds the rate.
const MAX_CODE_STRIKES: usize = 10;
const CODE_WINDOW_MS: f64 = 60_000.0;

/// The game-wide record of recent wrong join codes, and the transport's clock.
#[derive(Default)]
struct CodeGuard {
    now: f64,
    strikes: std::collections::VecDeque<f64>,
}

impl CodeGuard {
    fn set_clock(&mut self, now: f64) {
        if now.is_finite() && now >= self.now {
            self.now = now;
        }
    }

    /// Too many wrong codes lately: no code is checked until the window passes.
    fn busy(&mut self) -> bool {
        while self
            .strikes
            .front()
            .is_some_and(|t| self.now - t >= CODE_WINDOW_MS)
        {
            self.strikes.pop_front();
        }
        self.strikes.len() >= MAX_CODE_STRIKES
    }

    fn strike(&mut self) {
        self.strikes.push_back(self.now);
    }
}

/// What a claim on a seat of a locked game gets.
enum Gate {
    Open,
    NeedCode,
    Wrong,
    /// The game has had too many wrong codes lately; this one was not checked.
    Busy,
    /// The fifth wrong code: refuse and close the connection.
    Lockout,
}

impl Gate {
    /// Checks the code a connection presents. A game with no code, or the host's own
    /// connection, needs none. Compared in time that depends only on length.
    fn check(
        join_code: &Option<String>,
        guard: &mut CodeGuard,
        conn: &mut Connection,
        presented: Option<&str>,
    ) -> Self {
        let Some(code) = join_code else {
            return Self::Open;
        };
        if conn.local {
            return Self::Open;
        }
        let Some(presented) = presented.filter(|p| !p.is_empty()) else {
            return Self::NeedCode;
        };
        conn.wrong_codes = conn.wrong_codes.saturating_add(1);
        if guard.busy() {
            return if conn.wrong_codes >= MAX_WRONG_CODES {
                Self::Lockout
            } else {
                Self::Busy
            };
        }
        let normal = presented.to_ascii_uppercase();
        if presented.chars().count() <= MAX_CODE_SENT
            && credentials::matches(Some(code), Some(&normal))
        {
            conn.wrong_codes -= 1;
            return Self::Open;
        }
        guard.strike();
        if conn.wrong_codes >= MAX_WRONG_CODES {
            Self::Lockout
        } else {
            Self::Wrong
        }
    }

    fn error(&self) -> Option<ServerMessage> {
        let (code, message) = match self {
            Self::Open => return None,
            Self::NeedCode => ("join_code_needed", "This game needs a private code."),
            Self::Wrong | Self::Lockout => ("wrong_join_code", "That private code is not right."),
            Self::Busy => (
                "join_code_busy",
                "Too many wrong private codes were tried in this game. Wait a minute, then try again.",
            ),
        };
        Some(ServerMessage::Error {
            code: Some(code),
            message: message.into(),
        })
    }
}

/// Explicit lifecycle of one human seat in an active online game.
///
/// Makes invalid combinations (`connection: Some` + `away: true`, `ready: true` +
/// `connection: None`, `connection: Some` + `token: None`, stale `joined_turn` or
/// `observer_perspective` while disconnected) unrepresentable at compile time.
enum SeatState {
    /// Unassigned seat open for `GameTake`. `ever_joined` is `false` on a fresh game or
    /// `open_guest_seats` (blocks turns until first join) and `true` after `GameRelease` on a
    /// previously joined or resumed seat (stays non-blocking).
    Open { ever_joined: bool },
    /// Locked without a live client credential (resumed save, `GameRemove`, or an absent host
    /// slot from `start_staging`): guests cannot `GameTake` or `Join` until the host opens or
    /// reassigns it.
    Closed { ever_joined: bool },
    /// Credentialed seat without an active connection (pre-join `GameTake` or `start_staging`).
    /// No stand-in plays for it.
    Reserved { token: String, ever_joined: bool },
    /// Actively connected player. Always counts as joined and never away; the only state that
    /// can be ready, deduplicate same-turn repeat joins, or hold an observer perspective.
    Connected {
        connection: ConnectionId,
        token: String,
        ready: bool,
        joined_turn: u32,
        /// Host-authorized observer perspective once this seat's entire team (human and AI) is
        /// eliminated: `None` for full-map omniscient view (default), `Some(p)` for empire `p`'s
        /// fog-of-war view. Never grants vision while any teammate is alive.
        observer_perspective: Option<PlayerId>,
    },
    /// Previously connected player who dropped out, and nobody has taken, released, or removed
    /// the seat since: a Normal AI plays for the player (`Game::stand_in`) while living with no
    /// staged orders.
    Away { token: String },
}

struct Seat {
    player: PlayerId,
    name: String,
    state: SeatState,
    orders: Vec<Order>,
    /// Latest filtered report for this credential, including turns played while away.
    last_turn: Option<TurnReport>,
    /// The planning turn and how many map pings this seat has sent in it.
    pings: (u32, u32),
    /// Staged guest workload `(active_seconds, workload)` from `Ready`, flushed on resolution.
    pending_workload: Option<(u32, crate::history::TurnWorkload)>,
}

impl Seat {
    fn connection(&self) -> Option<ConnectionId> {
        match self.state {
            SeatState::Connected { connection, .. } => Some(connection),
            _ => None,
        }
    }

    fn is_connected(&self) -> bool {
        self.connection().is_some()
    }

    fn is_reserved(&self) -> bool {
        !matches!(self.state, SeatState::Open { .. })
    }

    fn is_ready(&self) -> bool {
        matches!(self.state, SeatState::Connected { ready: true, .. })
    }

    fn is_away(&self) -> bool {
        matches!(self.state, SeatState::Away { .. })
    }

    fn ever_joined(&self) -> bool {
        match self.state {
            SeatState::Open { ever_joined }
            | SeatState::Closed { ever_joined }
            | SeatState::Reserved { ever_joined, .. } => ever_joined,
            SeatState::Connected { .. } | SeatState::Away { .. } => true,
        }
    }

    fn token(&self) -> Option<&str> {
        match &self.state {
            SeatState::Reserved { token, .. }
            | SeatState::Connected { token, .. }
            | SeatState::Away { token } => Some(token.as_str()),
            SeatState::Open { .. } | SeatState::Closed { .. } => None,
        }
    }

    fn matches_token(&self, presented: &str) -> bool {
        self.token()
            .is_some_and(|t| credentials::matches(Some(t), Some(presented)))
    }

    fn observer_perspective(&self) -> Option<PlayerId> {
        match self.state {
            SeatState::Connected {
                observer_perspective,
                ..
            } => observer_perspective,
            _ => None,
        }
    }

    fn set_ready(&mut self, value: bool) {
        if let SeatState::Connected { ready, .. } = &mut self.state {
            *ready = value;
        }
    }

    fn set_observer_perspective(&mut self, perspective: Option<PlayerId>) {
        if let SeatState::Connected {
            observer_perspective,
            ..
        } = &mut self.state
        {
            *observer_perspective = perspective;
        }
    }

    fn disconnect(&mut self) {
        self.pending_workload = None;
        if matches!(self.state, SeatState::Connected { .. }) {
            let SeatState::Connected { token, .. } =
                std::mem::replace(&mut self.state, SeatState::Closed { ever_joined: true })
            else {
                unreachable!()
            };
            self.state = SeatState::Away { token };
        }
    }

    /// Loopback host opens a disconnected seat (`GameRelease`), preserving its joined history
    /// while clearing credentials, away state, and staged orders.
    fn release(&mut self) -> Result<(), &'static str> {
        if self.is_connected() {
            return Err("That player is connected. Only disconnected seats can be opened.");
        }
        let ever_joined = self.ever_joined();
        self.state = SeatState::Open { ever_joined };
        self.last_turn = None;
        self.orders.clear();
        self.pending_workload = None;
        Ok(())
    }

    /// Opens a guest seat for a freshly hosted save (`open_guest_seats`), resetting first-join
    /// gating and clearing any credential, away state, connection, and staged orders.
    fn reset_open(&mut self) -> Option<ConnectionId> {
        let previous = self.connection();
        self.state = SeatState::Open { ever_joined: false };
        self.last_turn = None;
        self.orders.clear();
        self.pending_workload = None;
        previous
    }

    /// Loopback host removes a player (`GameRemove`), closing the seat without blocking turns.
    fn remove(&mut self) -> Option<ConnectionId> {
        let previous = self.connection();
        self.state = SeatState::Closed { ever_joined: true };
        self.last_turn = None;
        self.orders.clear();
        self.pending_workload = None;
        previous
    }

    /// Assigns a fresh credential (`GameTake`), clearing any away state, connection, and staged
    /// orders while preserving whether this seat has ever joined.
    fn take(&mut self, token: String) -> Option<ConnectionId> {
        let previous = self.connection();
        let ever_joined = self.ever_joined();
        self.state = SeatState::Reserved { token, ever_joined };
        self.last_turn = None;
        self.orders.clear();
        self.pending_workload = None;
        previous
    }
}

/// Explicit lifecycle of the online game's per-turn countdown timer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TurnTimer {
    /// No per-turn time limit (`online_turn_timer_seconds == 0`).
    Unlimited,
    /// Timer is configured for `seconds` (30–600) but paused (waiting for initial joins, nobody
    /// eligible connected, between turns, or finished).
    Paused { seconds: u32 },
    /// A player paused the game with exactly `left_ms` to go; the countdown resumes from there.
    Held { seconds: u32, left_ms: f64 },
    /// Actively counting down toward `deadline_ms`, with `left` whole seconds last broadcast.
    Countdown {
        seconds: u32,
        deadline_ms: f64,
        left: u32,
    },
}

enum TimerTick {
    Unchanged,
    Changed,
    Expired,
}

impl TurnTimer {
    fn from_seconds(seconds: u32) -> Self {
        if seconds == 0 {
            Self::Unlimited
        } else {
            Self::Paused { seconds }
        }
    }

    fn configured_seconds(&self) -> u32 {
        match *self {
            Self::Unlimited => 0,
            Self::Paused { seconds }
            | Self::Held { seconds, .. }
            | Self::Countdown { seconds, .. } => seconds,
        }
    }

    fn seconds_left(&self) -> Option<u32> {
        match *self {
            Self::Unlimited | Self::Paused { .. } => None,
            Self::Held { left_ms, .. } => Some((left_ms / 1000.0).ceil() as u32),
            Self::Countdown { left, .. } => Some(left),
        }
    }

    fn pause(&mut self) {
        if let Self::Countdown { seconds, .. } | Self::Held { seconds, .. } = *self {
            *self = Self::Paused { seconds };
        }
    }

    /// Stops a running countdown at `now` and keeps its exact remaining time (a player paused the
    /// game). Whole seconds would hand the rest of a second back on every pause.
    fn hold(&mut self, now: f64) {
        if let Self::Countdown {
            seconds,
            deadline_ms,
            ..
        } = *self
        {
            let left_ms = (deadline_ms - now).clamp(0.0, f64::from(seconds) * 1000.0);
            *self = Self::Held { seconds, left_ms };
        }
    }

    /// Runs a held countdown again from `now`, the moment a player resumed.
    fn resume(&mut self, now: f64) {
        if let Self::Held { seconds, left_ms } = *self {
            *self = Self::Countdown {
                seconds,
                deadline_ms: now + left_ms,
                left: (left_ms / 1000.0).ceil() as u32,
            };
        }
    }

    fn tick(&mut self, now: f64, active: bool) -> TimerTick {
        if !now.is_finite() {
            return TimerTick::Unchanged;
        }
        match *self {
            Self::Unlimited | Self::Held { .. } => TimerTick::Unchanged,
            Self::Paused { seconds } => {
                if !active {
                    return TimerTick::Unchanged;
                }
                let deadline_ms = now + f64::from(seconds) * 1000.0;
                if !deadline_ms.is_finite() {
                    return TimerTick::Unchanged;
                }
                let left = ((deadline_ms - now).max(0.0) / 1000.0)
                    .ceil()
                    .min(f64::from(seconds)) as u32;
                *self = Self::Countdown {
                    seconds,
                    deadline_ms,
                    left,
                };
                if left == 0 {
                    TimerTick::Expired
                } else {
                    TimerTick::Changed
                }
            }
            Self::Countdown {
                seconds,
                deadline_ms,
                left,
            } => {
                if !active {
                    *self = Self::Paused { seconds };
                    return TimerTick::Changed;
                }
                let next_left = ((deadline_ms - now).max(0.0) / 1000.0)
                    .ceil()
                    .min(f64::from(seconds)) as u32;
                *self = Self::Countdown {
                    seconds,
                    deadline_ms,
                    left: next_left,
                };
                if next_left == 0 {
                    TimerTick::Expired
                } else if next_left != left {
                    TimerTick::Changed
                } else {
                    TimerTick::Unchanged
                }
            }
        }
    }
}

/// Most orders one seat may stage per turn. A real turn stages a few hundred at most.
const MAX_STAGED_ORDERS: usize = 2000;
/// Most map pings one seat may send per planning turn; later ones are dropped without an error.
const MAX_PINGS_PER_TURN: u32 = 24;
/// Most validation errors sent back in one reply.
const MAX_VALIDATION_ERRORS: usize = 100;
/// Most top-level keys accepted in a guest's optional `Ready` workload object.
const MAX_GUEST_WORKLOAD_KEYS: usize = 32;

/// Validates and bounds an untrusted guest's optional `Ready` workload payload.
/// Malformed or out-of-range telemetry is silently dropped so it can never block `Ready`.
fn parse_guest_workload(
    workload: Option<serde_json::Value>,
    active_seconds: Option<serde_json::Value>,
) -> Option<(u32, crate::history::TurnWorkload)> {
    let serde_json::Value::Object(map) = workload? else {
        return None;
    };
    if map.len() > MAX_GUEST_WORKLOAD_KEYS {
        return None;
    }
    let seconds = active_seconds?
        .as_u64()
        .filter(|&s| s <= u64::from(crate::history::MAX_TURN_ACTIVE_SECONDS))?
        as u32;
    let parsed: crate::history::TurnWorkload =
        serde_json::from_value(serde_json::Value::Object(map)).ok()?;
    parsed.valid().then_some((seconds, parsed))
}

struct Game {
    session: Session,
    /// Random, so it reveals nothing about the state (a state-derived id let a guest test guesses
    /// at a short map seed offline).
    id: String,
    /// Secret key for the hash sent with each turn report; see `credentials::masked_hash`.
    hash_key: (u64, u64),
    seats: Vec<Seat>,
    turn_timer: TurnTimer,
    /// The name, when they paused, of the player who paused the game: their seat can pass to someone
    /// else. While set, no turn resolves and the timer holds. Host-session state: never in the core
    /// state, its hash or the recording.
    paused_by: Option<String>,
}

impl Game {
    fn from_session(mut session: Session) -> Result<Self, String> {
        let state = &session.state;
        check_state(state)?;
        let seats = state
            .players
            .iter()
            .filter(|p| p.is_human)
            .map(|p| Seat {
                player: p.id,
                name: session
                    .history
                    .as_ref()
                    .and_then(|h| h.metadata.seats.iter().find(|s| s.player == p.id.0))
                    .map_or_else(|| p.name.clone(), |s| s.name.clone()),
                state: SeatState::Open { ever_joined: false },
                orders: Vec::new(),
                last_turn: None,
                pings: (0, 0),
                pending_workload: None,
            })
            .collect();
        Ok(Self {
            id: credentials::game_id()?,
            hash_key: credentials::hash_key()?,
            session: {
                if let Some(h) = &mut session.history {
                    // A networked game (the archive's name for it predates online play).
                    h.metadata.source = crate::history::Source::Lan;
                }
                session
            },
            seats,
            turn_timer: TurnTimer::Unlimited,
            paused_by: None,
        })
    }

    fn saved_timer(save: &str) -> Result<TurnTimer, String> {
        let value: serde_json::Value = serde_json::from_str(save).map_err(|e| e.to_string())?;
        let seconds = match value.get("online_turn_timer_seconds") {
            None => 0,
            Some(v) => v
                .as_u64()
                .filter(|s| *s == 0 || (30..=600).contains(s))
                .map(|s| s as u32)
                .ok_or_else(|| "Invalid saved turn timer".to_string())?,
        };
        Ok(TurnTimer::from_seconds(seconds))
    }

    /// Who had the game paused when it was saved, so a host's reload keeps the pause.
    fn saved_pause(&self, save: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(save).ok()?;
        let name = value.get("online_paused_by")?.as_str()?;
        (!self.session.state.finished).then(|| clean_name(name))
    }

    fn save_json(&self) -> String {
        let save = self.session.save_json();
        let seconds = self.turn_timer.configured_seconds();
        if seconds == 0 && self.paused_by.is_none() {
            return save;
        }
        let mut value: serde_json::Value = serde_json::from_str(&save).expect("session save JSON");
        if seconds != 0 {
            value["online_turn_timer_seconds"] = seconds.into();
        }
        if let Some(name) = &self.paused_by {
            value["online_paused_by"] = name.as_str().into();
        }
        value.to_string()
    }

    fn view(&self, player: PlayerId) -> legatum_core::PlayerView {
        let mut view = player_view(&self.session.state, player);
        legatum_core::diplomacy::with_pending(
            &mut view,
            self.seats.iter().map(|s| (s.player, s.orders.as_slice())),
        );
        view
    }

    /// True once every member of `player`'s team (human and AI alike) is eliminated.
    /// While any teammate still lives, the seat stays on team fog and filtered events.
    fn can_observe(&self, player: PlayerId) -> bool {
        let state = &self.session.state;
        !state.team_alive(state.team_of(player))
    }

    /// The teams `seat` has a valid War declaration queued on, as its screens count them
    /// (`app/src/empires.ts::declaredWarTeams`).
    fn declared_wars(&self, seat: &Seat) -> Vec<TeamId> {
        if !(seat.orders.iter()).any(|o| matches!(o, Order::DeclareWar { .. })) {
            return Vec::new();
        }
        let errors = validate_orders(&self.session.state, seat.player, &seat.orders);
        (seat.orders.iter().enumerate())
            .filter(|(i, _)| !errors.iter().any(|e| e.index == *i))
            .filter_map(|(_, o)| match o {
                Order::DeclareWar { against, .. } => Some(*against),
                _ => None,
            })
            .collect()
    }

    /// Authoritative view for `seat`, plus `(observer, perspective)` wire metadata.
    fn seat_view(&self, seat: &Seat) -> (legatum_core::PlayerView, bool, Option<PlayerId>) {
        if self.can_observe(seat.player) {
            let perspective = seat.observer_perspective();
            let view = match perspective {
                None => legatum_core::view::observer_view_for(&self.session.state, seat.player),
                Some(target) => legatum_core::view::watched_view(&self.session.state, target),
            };
            (view, true, perspective)
        } else {
            (self.view(seat.player), false, None)
        }
    }

    /// The view to send `seat`. The host's own player gets the full one: that browser runs the whole game.
    fn seat_view_message(&self, seat: &Seat, local: bool) -> ServerMessage {
        let (mut view, observer, perspective) = self.seat_view(seat);
        if !local && !observer {
            hide_unmet_for_guest(&mut view, &self.declared_wars(seat));
        }
        ServerMessage::View {
            view: Box::new(view),
            observer,
            perspective,
        }
    }

    fn seat_status(&self) -> Vec<SeatStatus> {
        self.seats
            .iter()
            .enumerate()
            .map(|(i, s)| SeatStatus {
                seat: i,
                player: s.player,
                name: s.name.clone(),
                faction: Some(self.session.state.player(s.player).faction),
                connected: s.is_connected(),
                reserved: s.is_reserved(),
                ready: s.is_ready(),
                orders: s.orders.len(),
                stand_in: self.stand_in(s),
            })
            .collect()
    }

    /// `all` for the guest in seat `reader`: the people of an empire it has not met stay hidden.
    fn seat_status_for(&self, reader: &Seat, all: &[SeatStatus]) -> Vec<SeatStatus> {
        let state = &self.session.state;
        let mut seats = all.to_vec();
        if state.finished || self.can_observe(reader.player) {
            return seats;
        }
        let team = state.team_of(reader.player);
        for s in &mut seats {
            let other = state.team_of(s.player);
            if (state.diplomacy.as_ref()).is_some_and(|d| !d.knows(team, other)) {
                s.faction = None;
            }
        }
        seats
    }

    /// A living seat whose player dropped out, with nothing staged for this turn: a Normal AI
    /// plays its turn. Orders staged before leaving are played as they are.
    fn stand_in(&self, seat: &Seat) -> bool {
        let state = &self.session.state;
        seat.is_away()
            && seat.orders.is_empty()
            && !state.finished
            && state.player(seat.player).alive
    }

    /// Expiry supplies readiness, but never bypasses seat participation or game-over checks.
    fn can_resolve(&self, ignore_ready: bool) -> bool {
        let mut living_seats = self
            .seats
            .iter()
            .filter(|s| self.session.state.player(s.player).alive);
        if self.session.state.finished || self.paused_by.is_some() {
            return false;
        }
        if living_seats.clone().next().is_none() {
            // Every human is eliminated: connected observers pace the remaining AI turns.
            let mut observers = self.seats.iter().filter(|s| s.is_connected());
            return observers.clone().next().is_some()
                && observers.all(|s| ignore_ready || s.is_ready());
        }
        living_seats.clone().any(Seat::is_connected)
            && living_seats
                .all(|s| s.ever_joined() && (!s.is_connected() || ignore_ready || s.is_ready()))
    }
}

pub(crate) struct Host {
    game: Option<Game>,
    room: Option<Room>,
    connections: BTreeMap<ConnectionId, Connection>,
    next_connection: ConnectionId,
    checkpoint_turns: u32,
    /// The latest save of the live game, waiting for the browser to keep it (`take_save`).
    save: Option<String>,
    /// Game histories (archive recordings, JSON) waiting for the browser to keep them.
    recordings: Vec<String>,
    /// The turn that just resolved, until the browser takes it to add the host's play time (`take_resolved_turn`).
    resolved_turn: Option<u32>,
    /// The host's join code, upper-cased. Lives only here: never in a status, summary, view, save,
    /// history or message, and never sent to the relay.
    join_code: Option<String>,
    /// Wrong join codes from every connection, to bound how fast codes can be guessed.
    code_guard: CodeGuard,
    /// The transport's clock at its latest tick, which runs just before each message.
    clock_ms: f64,
}

/// Whether this is the host's own player: that browser runs the whole game.
fn is_local(connections: &BTreeMap<ConnectionId, Connection>, id: ConnectionId) -> bool {
    connections.get(&id).is_some_and(|c| c.local)
}

impl Host {
    /// A host with no game, or one resuming `save` (the browser's copy of an earlier online
    /// game). Credentials are session-only: a resumed game's seats are locked until the host
    /// explicitly opens or reassigns them, so a restart never opens private empires to guests.
    pub(crate) fn new(save: Option<&str>, checkpoint_turns: u32) -> Result<Self, String> {
        if checkpoint_turns == 0 {
            return Err("checkpoint turns must be positive".into());
        }
        let mut game = save
            .map(|save| {
                check_state(&crate::json::parse_state(save)?)?;
                Game::from_session(Session::from_save_json(save, |_| BrainKind::Scripted)?)
                    .and_then(|mut game| {
                        game.turn_timer = Game::saved_timer(save)?;
                        game.paused_by = game.saved_pause(save);
                        Ok(game)
                    })
            })
            .transpose()
            .map_err(|e| format!("cannot resume the saved online game: {e}"))?;
        if let Some(game) = &mut game {
            for seat in &mut game.seats {
                // Resuming must not re-arm the first-join barrier for absent players, and locks
                // every seat until the host explicitly opens or reassigns it.
                seat.state = SeatState::Closed { ever_joined: true };
            }
        }
        let mut host = Self {
            game,
            room: None,
            connections: BTreeMap::new(),
            next_connection: 0,
            checkpoint_turns,
            save: None,
            recordings: Vec::new(),
            resolved_turn: None,
            join_code: None,
            code_guard: CodeGuard::default(),
            clock_ms: 0.0,
        };
        host.checkpoint();
        Ok(host)
    }

    /// The transport's clock (`performance.now()` in ms), for the join-code rate limit.
    pub(crate) fn set_clock(&mut self, now: f64) {
        self.code_guard.set_clock(now);
    }

    /// Sets or clears (`None` or empty) the join code: 4 to 12 letters or digits, not case sensitive.
    pub(crate) fn set_join_code(&mut self, code: Option<&str>) -> Result<(), String> {
        let code = code.map(str::trim).filter(|c| !c.is_empty());
        self.join_code = match code {
            None => None,
            Some(c)
                if CODE_LEN.contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric()) =>
            {
                Some(c.to_ascii_uppercase())
            }
            Some(_) => return Err("A private code is 4 to 12 letters or digits.".into()),
        };
        Ok(())
    }

    /// Closes a connection from the host's side, with a code and a reason the guest can show.
    fn close_connection(&mut self, connection: ConnectionId, code: &'static str, message: &str) {
        if let Some(c) = self.connections.remove(&connection) {
            c.sender.close(Some(code), message);
        }
        self.detach(connection);
    }

    pub(crate) fn status(&self, is_local: bool) -> Status {
        Status {
            mode: "server",
            has_game: self.game.is_some(),
            turn: self.game.as_ref().map_or(0, |g| g.session.state.turn),
            seats: self.game.as_ref().map_or_else(Vec::new, Game::seat_status),
            is_local,
            staging: self.room.as_ref().map(|room| room.state(false)),
            peoples_test: (self.game.as_ref())
                .is_some_and(|g| g.session.state.setup.rule_experiments.peoples_test),
        }
    }

    /// The relay's lobby row. An open room is shown as staging even while an older game runs.
    pub(crate) fn summary(&self) -> Summary {
        if let Some(room) = &self.room {
            let seats = &room.config.seats;
            return Summary {
                players: seats.iter().filter(|s| s.kind != SeatKind::Closed).count(),
                humans: seats
                    .iter()
                    .filter(|s| matches!(s.kind, SeatKind::Host | SeatKind::Open))
                    .count(),
                open_seats: seats
                    .iter()
                    .zip(&room.occupants)
                    .filter(|(s, o)| s.kind == SeatKind::Open && o.is_none())
                    .count(),
                phase: "staging",
                turn: 0,
            };
        }
        match &self.game {
            Some(game) => Summary {
                players: game.session.state.players.len(),
                humans: game.seats.len(),
                // Unassigned seats a guest can claim with `game_take`: never the host's own seat 0.
                open_seats: game
                    .seats
                    .iter()
                    .skip(1)
                    .filter(|s| !s.is_reserved())
                    .count(),
                phase: "playing",
                turn: game.session.state.turn,
            },
            None => Summary {
                players: 0,
                humans: 0,
                open_seats: 0,
                phase: "staging",
                turn: 0,
            },
        }
    }

    pub(crate) fn new_game(&mut self, setup: GameSetup) -> Result<(), String> {
        check_setup(&setup)?;
        let session = Session::try_new(&setup, |_| BrainKind::Scripted)?;
        self.replace_game(session)
    }

    pub(crate) fn load_game(&mut self, save: &str) -> Result<(), String> {
        check_state(&crate::json::parse_state(save)?)?;
        let timer = Game::saved_timer(save)?;
        let mut session = Session::from_save_json(save, |_| BrainKind::Scripted)?;
        if let Some(h) = &mut session.history {
            h.fork();
        }
        self.replace_game(session)?;
        let game = self.game.as_mut().expect("replaced game");
        game.turn_timer = timer;
        self.save = Some(game.save_json());
        Ok(())
    }

    fn replace_game(&mut self, session: Session) -> Result<(), String> {
        // Validate before replacing the live game or disconnecting anyone.
        let game = Game::from_session(session)?;
        let previous = self.preserve_current_history();
        self.resolved_turn = None;
        for (_, connection) in std::mem::take(&mut self.connections) {
            connection
                .sender
                .close(None, "The host replaced the game. Please rejoin.");
        }
        if let Some(room) = &mut self.room {
            let connections: Vec<_> = room
                .occupants
                .iter()
                .flatten()
                .filter_map(staging::Reservation::connection)
                .collect();
            for connection in connections {
                room.detach(connection);
            }
        }
        self.save = Some(game.save_json());
        self.game = Some(game);
        self.finish_replaced_history(previous);
        self.checkpoint();
        Ok(())
    }

    pub(crate) fn save_game(&self) -> Result<String, String> {
        let game = self.game.as_ref().ok_or("No game in progress")?;
        Ok(game.save_json())
    }

    /// Plan one more AI seat's orders for this turn ahead of resolution, returning how many
    /// alive AI seats still need planning. Safe during simultaneous turns: AI seats read only
    /// the frozen start-of-turn state and never staged human orders.
    pub(crate) fn plan_ahead(&mut self) -> usize {
        self.game
            .as_mut()
            .map_or(0, |game| game.session.plan_ahead())
    }

    /// Opens every seat but the first for guests to take, as in a game just hosted from a save file
    /// (a guest sees its saved name and takes the seat; the host's own seat 0 stays its own).
    /// Hosting a file starts a new game: the recording forks (a new game id, the file's as parent)
    /// and each opened seat waits for its player's first join before a turn resolves.
    pub(crate) fn open_guest_seats(&mut self) {
        let Some(game) = &mut self.game else {
            return;
        };
        // A file saved during a pause starts unpaused: this is a new sitting.
        game.paused_by = None;
        if let Some(history) = &mut game.session.history {
            let file_id = history.metadata.game_id.clone();
            history.fork();
            // `new` kept the file's history under the file's game id; keeping it would replace
            // that game's own, possibly longer, history in the archive.
            self.recordings.retain(|r| {
                serde_json::from_str::<serde_json::Value>(r)
                    .map_or(true, |v| v["metadata"]["game_id"] != file_id.as_str())
            });
        }
        let mut displaced = Vec::new();
        for seat in game.seats.iter_mut().skip(1) {
            // `new` marks a resumed game's seats joined; a guest of a new game has not joined
            // yet. `GameRemove` still closes the seat (it marks it joined).
            if let Some(conn) = seat.reset_open() {
                displaced.push(conn);
            }
            game.session.end_stand_in(seat.player);
        }
        self.save = Some(game.save_json());
        for conn in displaced {
            if let Some(c) = self.connections.remove(&conn) {
                c.sender.close(None, "The host opened your seat.");
            }
            if let Some(room) = &mut self.room {
                room.detach(conn);
            }
        }
        self.checkpoint();
        self.broadcast_seats();
    }

    /// The live game's save, once per change, for the browser to keep.
    pub(crate) fn take_save(&mut self) -> Option<String> {
        self.save.take()
    }

    /// Game histories to keep in the browser's archive, oldest first.
    pub(crate) fn take_recordings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.recordings)
    }

    /// The turn that resolved since the last call, once.
    pub(crate) fn take_resolved_turn(&mut self) -> Option<u32> {
        self.resolved_turn.take()
    }

    /// Adds the host's own play time and counts to the turn that just resolved. A history of that turn still
    /// waiting for the browser gets them too, so the last turn of a game is not lost. The waiting save does
    /// not (writing it twice a turn would slow the turn): the next turn's save has them.
    pub(crate) fn record_turn_time(
        &mut self,
        time: crate::history::TurnPlayTime,
    ) -> Result<(), String> {
        let history = self
            .game
            .as_mut()
            .and_then(|g| g.session.history.as_mut())
            .ok_or("No recorded history")?;
        history.record_turn_time(time)?;
        if let Some(waiting) = self.recordings.last_mut() {
            *waiting = serde_json::to_string(history).expect("recordings serialize");
        }
        Ok(())
    }

    fn checkpoint(&mut self) {
        if let Some(history) = self.game.as_ref().and_then(|g| g.session.history.as_ref()) {
            let json = serde_json::to_string(history).expect("recordings serialize");
            self.recordings.push(json);
        }
    }

    fn preserve_current_history(&mut self) -> Option<crate::history::Recording> {
        let previous = self
            .game
            .as_ref()
            .and_then(|g| g.session.history.as_ref())
            .filter(|h| h.metadata.finished_at.is_none())
            .cloned();
        if let Some(history) = &previous {
            self.record(history);
        }
        previous
    }

    fn finish_replaced_history(&mut self, previous: Option<crate::history::Recording>) {
        if let Some(mut history) = previous {
            history.stop("abandoned");
            self.record(&history);
        }
    }

    fn record(&mut self, recording: &crate::history::Recording) {
        self.recordings
            .push(serde_json::to_string(recording).expect("recordings serialize"));
    }

    pub(crate) fn connect(
        &mut self,
        sender: outbox::Sender,
        local: bool,
    ) -> Result<ConnectionId, String> {
        if self.connections.len() >= outbox::MAX_CONNECTIONS {
            return Err("The server has reached its connection limit".into());
        }
        self.next_connection += 1;
        self.connections.insert(
            self.next_connection,
            Connection {
                sender,
                local,
                watching: false,
                show_seed: false,
                wrong_codes: 0,
                claim: None,
            },
        );
        Ok(self.next_connection)
    }

    fn send(&mut self, connection: ConnectionId, message: &ServerMessage) {
        self.send_batch(connection, std::slice::from_ref(message));
    }

    fn send_batch(&mut self, connection: ConnectionId, messages: &[ServerMessage]) {
        if let Some(sender) = self.connections.get(&connection)
            && sender.sender.send(messages).is_err()
        {
            if let Some(sender) = self.connections.remove(&connection) {
                sender.sender.close(
                    Some("slow_consumer"),
                    "Outbound queue exceeded its limit. Please rejoin.",
                );
            }
            self.detach(connection);
        }
    }

    fn broadcast_seats(&self) {
        let text = |seats: Vec<SeatStatus>| -> Arc<str> {
            serde_json::to_string(&ServerMessage::Seats {
                seats,
                turn_seconds_left: self.game.as_ref().and_then(|g| g.turn_timer.seconds_left()),
                paused_by: self.game.as_ref().and_then(|g| g.paused_by.clone()),
            })
            .expect("protocol serializes")
            .into()
        };
        let all = self.game.as_ref().map_or_else(Vec::new, Game::seat_status);
        let snapshot = text(all.clone());
        for (id, sender) in &self.connections {
            // A guest in a seat gets a list of its own, without the people of empires it has not met.
            let own = (self.game.as_ref().filter(|_| !sender.local)).and_then(|g| {
                let seat = g.seats.iter().find(|s| s.connection() == Some(*id))?;
                Some(text(g.seat_status_for(seat, &all)))
            });
            sender.sender.seats(own.as_ref().unwrap_or(&snapshot));
        }
    }

    pub(crate) fn disconnect(&mut self, connection: ConnectionId) {
        self.connections.remove(&connection);
        self.detach(connection);
        // A previously joined, disconnected seat does not hold up a ready teammate.
        self.resolve_if_ready();
        self.broadcast_seats();
        self.broadcast_staging();
    }

    fn detach(&mut self, connection: ConnectionId) {
        if let Some(room) = &mut self.room {
            room.detach(connection);
        }
        if let Some(game) = &mut self.game
            && let Some(seat) = game
                .seats
                .iter_mut()
                .find(|s| s.connection() == Some(connection))
        {
            seat.disconnect();
        }
    }

    pub(crate) fn message(
        &mut self,
        connection: ConnectionId,
        message: ClientMessage,
    ) -> Result<(), String> {
        let result = self.handle_message(connection, message);
        // Account for queue evictions only after completing the current operation; never
        // recursively resolve a turn from inside send_batch.
        self.resolve_if_ready();
        self.broadcast_seats();
        self.broadcast_staging();
        result
    }

    fn handle_message(
        &mut self,
        connection: ConnectionId,
        message: ClientMessage,
    ) -> Result<(), String> {
        // Taking over a seat removes the old id under the same lock used for orders. A
        // queued message or late disconnect from the old socket cannot affect its successor.
        if !self.connections.contains_key(&connection) {
            return Err("This connection has been replaced. Please rejoin.".into());
        }
        if matches!(message, ClientMessage::Ping) {
            self.send(connection, &ServerMessage::Pong);
            return Ok(());
        }
        if matches!(
            message,
            ClientMessage::StagingWatch { .. }
                | ClientMessage::StagingTake { .. }
                | ClientMessage::StagingRelease { .. }
                | ClientMessage::StagingRemove { .. }
                | ClientMessage::StagingUpdate { .. }
                | ClientMessage::StagingReady { .. }
                | ClientMessage::StagingLeave
        ) {
            self.staging_message(connection, message);
            return Ok(());
        }
        let game = self.game.as_mut().ok_or("No game in progress")?;
        if let ClientMessage::Orders { game_id, turn, .. }
        | ClientMessage::Ready { game_id, turn, .. } = &message
        {
            // Sent for a turn that resolved before it arrived (a turn timer, a teammate's Ready):
            // the guest already has the new turn's view, so there is nothing to tell it.
            if game_id == &game.id && *turn < game.session.state.turn {
                return Ok(());
            }
            if game_id != &game.id || *turn != game.session.state.turn {
                return Err(
                    "This frame is for a different game or planning turn. Refresh your view."
                        .into(),
                );
            }
        }
        if let ClientMessage::GameRelease { seat } = message {
            if !self.connections[&connection].local {
                return Err("Only the loopback host can open a seat.".into());
            }
            let s = game.seats.get_mut(seat).ok_or("Choose a human seat")?;
            // Check under the game mutex: a reconnect can win the race with confirmation.
            s.release()?;
            let player = s.player;
            game.session.end_stand_in(player);
            return Ok(());
        }
        if let ClientMessage::ContinueAfterVictory { game_id }
        | ClientMessage::EndGame { game_id } = &message
        {
            let ending = matches!(message, ClientMessage::EndGame { .. });
            if !self.connections[&connection].local {
                let what = if ending { "end" } else { "continue" };
                return Err(format!("Only the host can {what} the game."));
            }
            if game_id != &game.id {
                return Err("This frame is for a different game. Refresh your view.".into());
            }
            let state = &game.session.state;
            // A repeat (a double click, a resent frame) finds it already done.
            if ending && state.finished
                || !ending && state.continued_after_victory && !state.finished
            {
                return Ok(());
            }
            if ending {
                game.session.end_early()?;
                if let Some(history) = &game.session.history {
                    self.recordings
                        .push(serde_json::to_string(history).expect("recordings serialize"));
                }
            } else {
                game.session
                    .continue_after_victory()
                    .map_err(|e| format!("This game cannot continue: {e}"))?;
            }
            for seat in &mut game.seats {
                seat.set_ready(false);
                seat.orders.clear();
                seat.pending_workload = None;
            }
            game.turn_timer.pause();
            self.save = Some(game.save_json());
            // Every connected seat gets its fresh view at once: guests go on, or see the report,
            // without a click.
            let views: Vec<_> = game
                .seats
                .iter()
                .filter_map(|s| {
                    s.connection()
                        .map(|c| (c, game.seat_view_message(s, is_local(&self.connections, c))))
                })
                .collect();
            for (connection, view) in views {
                self.send(connection, &view);
            }
            return Ok(());
        }
        if let ClientMessage::GameRemove { seat } = message {
            if !self.connections[&connection].local {
                return Err("Only the host can remove a player.".into());
            }
            let s = game.seats.get_mut(seat).ok_or("Choose a human seat")?;
            let held_by_host = s
                .connection()
                .and_then(|c| self.connections.get(&c))
                .is_some_and(|c| c.local);
            if seat == 0 || held_by_host {
                return Err("There is no other player in that seat.".into());
            }
            // Closing the seat invalidates any previous credential and keeps strangers out until
            // the host opens or reassigns it. The seat counts as joined, so it never blocks the
            // turn (an unconnected seat is skipped when everyone else is ready). An open seat no
            // guest has taken yet closes the same way.
            let player = s.player;
            let old = s.remove();
            game.session.end_stand_in(player);
            if let Some(old) = old {
                self.close_connection(old, "removed", "The host removed you from this game.");
            }
            return Ok(());
        }
        if let ClientMessage::GameTake { seat, code } = message {
            let local = self.connections[&connection].local;
            let s = game.seats.get_mut(seat).ok_or("Choose a human seat")?;
            if !local && (s.is_reserved() || seat == 0) {
                return Err("This seat is reserved. Use its reconnect credential or ask the host to open this seat.".into());
            }
            if !local {
                let holds_staging = self.room.as_ref().is_some_and(|r| r.holds(connection));
                let claimed =
                    self.connections[&connection]
                        .claim
                        .as_ref()
                        .is_some_and(|(seat, token)| {
                            game.seats
                                .get(*seat)
                                .is_some_and(|s| s.matches_token(token))
                        });
                if holds_staging
                    || claimed
                    || game
                        .seats
                        .iter()
                        .any(|x| x.connection() == Some(connection))
                {
                    return Err("You already have a seat in this game.".into());
                }
                let conn = self
                    .connections
                    .get_mut(&connection)
                    .expect("live connection");
                let gate =
                    Gate::check(&self.join_code, &mut self.code_guard, conn, code.as_deref());
                if let Some(error) = gate.error() {
                    self.send(connection, &error);
                    if matches!(gate, Gate::Lockout) {
                        self.close_connection(
                            connection,
                            "too_many_codes",
                            "Too many wrong private codes. Check the code with the host, then join again.",
                        );
                    }
                    return Ok(());
                }
            }
            let game = self.game.as_mut().expect("game checked above");
            let s = &mut game.seats[seat];
            let token = crate::host::credentials::token()?;
            let player = s.player;
            let previous = s.take(token.clone());
            game.session.end_stand_in(player);
            if let Some(old) = previous
                && old != connection
                && let Some(old) = self.connections.remove(&old)
            {
                old.sender.close(
                    Some("seat_taken"),
                    "Your seat was claimed by another connection.",
                );
            }
            let game_id = game.id.clone();
            if let Some(old) = previous.filter(|old| *old != connection) {
                self.detach(old);
            }
            if let Some(c) = self.connections.get_mut(&connection)
                && !c.local
            {
                c.claim = Some((seat, token.clone()));
            }
            self.send(
                connection,
                &ServerMessage::SeatToken {
                    seat,
                    game_id,
                    token,
                },
            );
            return Ok(());
        }
        if let ClientMessage::Join { seat, name, token } = message {
            if seat >= game.seats.len() {
                return Err(format!(
                    "Choose a human seat from 0 to {}",
                    game.seats.len() - 1
                ));
            }
            if game
                .seats
                .iter()
                .enumerate()
                .any(|(i, s)| i != seat && s.connection() == Some(connection))
            {
                return Err("This browser already owns a seat; reconnect to change seats".into());
            }
            let s = &mut game.seats[seat];
            if !s.matches_token(&token) {
                self.send(
                    connection,
                    &ServerMessage::Error {
                        code: Some("invalid_seat_credential"),
                        message: "Invalid seat credential. Ask the host to open this seat if it was lost.".into(),
                    },
                );
                return Ok(());
            }
            let cleaned = clean_name(&name);
            let turn = game.session.state.turn;
            // A repeat join on the connection that already holds this seat this turn changes
            // nothing, so it is not worth a full view and a save.
            if matches!(
                s.state,
                SeatState::Connected {
                    connection: cur,
                    joined_turn,
                    ..
                } if cur == connection && joined_turn == turn
            ) && (cleaned.is_empty() || cleaned == s.name)
            {
                return Ok(());
            }
            if let Some(old) = s.connection()
                && old != connection
                && let Some(sender) = self.connections.remove(&old)
            {
                sender.sender.close(
                    Some("seat_taken"),
                    "Your seat was claimed by another connection.",
                );
            }
            let mut renamed = false;
            if !cleaned.is_empty() {
                renamed = s.name != cleaned;
                s.name = cleaned.clone();
                if !game.session.state.finished
                    && let Some(history) = &mut game.session.history
                    && let Some(seat_meta) = history.metadata.seats.get_mut(s.player.0 as usize)
                {
                    // Display names are metadata; changing them must not change replay hashes.
                    if seat_meta.name != cleaned {
                        seat_meta.name = cleaned;
                        renamed = true;
                    }
                }
            }
            let stored_token = s.token().expect("matched credential").to_owned();
            s.state = SeatState::Connected {
                connection,
                token: stored_token,
                ready: false,
                joined_turn: turn,
                observer_perspective: None,
            };
            s.pending_workload = None;
            game.session.end_stand_in(s.player);
            let welcome = ServerMessage::Welcome {
                last_turn: s.last_turn.clone(),
                seat,
                game_id: game.id.clone(),
                orders: s.orders.clone(),
                map_pings: true,
                deal_quotes: true,
                deal_quote_gpt: true,
                deal_quote_trade: true,
                deal_quote_teammates: true,
                observer_perspectives: true,
                combined_forecast: true,
                raze_aircraft: true,
                pause: true,
                settlement_quotes: true,
            };
            let view =
                game.seat_view_message(&game.seats[seat], is_local(&self.connections, connection));
            // The joined name is part of the saved history; save only when it changed.
            if renamed {
                self.save = Some(game.save_json());
            }
            self.send_batch(connection, &[welcome, view]);
            // A game takeover may also displace a staging watcher/occupant.
            if let Some(room) = &mut self.room {
                let gone: Vec<_> = room
                    .occupants
                    .iter()
                    .flatten()
                    .filter_map(staging::Reservation::connection)
                    .filter(|c| !self.connections.contains_key(c))
                    .collect();
                for c in gone {
                    room.detach(c);
                }
            }
            return Ok(());
        }
        let seat_index = game
            .seats
            .iter()
            .position(|s| s.connection() == Some(connection))
            .ok_or("Join a human seat first")?;
        let local = is_local(&self.connections, connection);
        match message {
            ClientMessage::Orders {
                revision, orders, ..
            } => {
                if game.session.state.finished {
                    return Err("The game is finished".into());
                }
                if orders.len() > MAX_STAGED_ORDERS {
                    let errors = vec![legatum_core::OrderError {
                        index: MAX_STAGED_ORDERS,
                        message: format!("Too many orders (at most {MAX_STAGED_ORDERS})"),
                    }];
                    self.send(connection, &ServerMessage::Validation { revision, errors });
                    return Ok(());
                }
                let seat = &mut game.seats[seat_index];
                let mut errors = validate_orders(&game.session.state, seat.player, &orders);
                errors.truncate(MAX_VALIDATION_ERRORS);
                let old_diplomacy: Vec<_> = seat
                    .orders
                    .iter()
                    .filter(|o| legatum_core::diplomacy::is_diplomatic(o))
                    .collect();
                let new_diplomacy: Vec<_> = orders
                    .iter()
                    .filter(|o| legatum_core::diplomacy::is_diplomatic(o))
                    .collect();
                let changed = old_diplomacy != new_diplomacy;
                let before = game.declared_wars(&game.seats[seat_index]);
                let seat = &mut game.seats[seat_index];
                seat.orders = orders;
                seat.set_ready(false);
                seat.pending_workload = None;
                let player = seat.player;
                // A War queued on an unmet empire shows its landmarks, and cancelling it hides them again.
                let seat = &game.seats[seat_index];
                let own = (!local && before != game.declared_wars(seat))
                    .then(|| game.seat_view_message(seat, local));
                if !local && !errors.is_empty() {
                    hide_unmet_in_errors(&mut errors, &game.view(player));
                }
                let team = game.session.state.team_of(player);
                let updates: Vec<_> = game
                    .seats
                    .iter()
                    .filter(|s| {
                        changed
                            && s.connection() != Some(connection)
                            && game.session.state.team_of(s.player) == team
                    })
                    .filter_map(|s| {
                        s.connection()
                            .map(|c| (c, game.seat_view_message(s, is_local(&self.connections, c))))
                    })
                    .collect();
                self.send(connection, &ServerMessage::Validation { revision, errors });
                if let Some(view) = own {
                    self.send(connection, &view);
                }
                for (connection, view) in updates {
                    self.send(connection, &view);
                }
            }
            ClientMessage::Ready {
                ready,
                active_seconds,
                workload,
                ..
            } => {
                if game.session.state.finished {
                    return Err("The game is finished".into());
                }
                let player = game.seats[seat_index].player;
                let alive = game.session.state.player(player).alive;
                let continued = game.session.state.continued_after_victory;
                let seat = &mut game.seats[seat_index];
                seat.set_ready(ready);
                seat.pending_workload = if ready && !local && alive && !continued {
                    parse_guest_workload(workload, active_seconds)
                } else {
                    None
                };
            }
            ClientMessage::Pause { game_id, paused } => {
                if game_id != game.id {
                    return Err("This frame is for a different game. Refresh your view.".into());
                }
                if game.session.state.finished {
                    return Err("The game is finished".into());
                }
                // A repeat changes nothing: the first player to pause stays named.
                if paused == game.paused_by.is_some() {
                    return Ok(());
                }
                game.paused_by = paused.then(|| game.seats[seat_index].name.clone());
                if paused {
                    game.turn_timer.hold(self.clock_ms);
                } else {
                    game.turn_timer.resume(self.clock_ms);
                }
                self.save = Some(game.save_json());
            }
            ClientMessage::Forecast {
                req_id,
                unit,
                target,
                mode,
                pending_promotions,
                pending_wars,
            } => {
                let mut view = player_view(&game.session.state, game.seats[seat_index].player);
                legatum_core::project_wars_on_view(&mut view, &pending_wars);
                legatum_core::project_promotions_on_view(&mut view, &pending_promotions);
                let forecast = forecast_attack_mode(&view, unit, target, mode);
                self.send(connection, &ServerMessage::Forecast { req_id, forecast });
            }
            ClientMessage::Assault {
                req_id,
                unit,
                target,
                mode,
                alongside,
                movement,
                pending_promotions,
                pending_wars,
            } => {
                let mut view = player_view(&game.session.state, game.seats[seat_index].player);
                legatum_core::project_wars_on_view(&mut view, &pending_wars);
                legatum_core::project_promotions_on_view(&mut view, &pending_promotions);
                let assault = forecast_city_assault_with_movement(
                    &view,
                    unit,
                    target,
                    mode,
                    &alongside,
                    movement.as_ref(),
                );
                self.send(connection, &ServerMessage::Assault { req_id, assault });
            }
            ClientMessage::CombinedForecast {
                req_id,
                turn,
                queue_revision,
                target,
                attacks,
                departing,
                pending_promotions,
                pending_wars,
            } => {
                let forecast = if turn == game.session.state.turn {
                    let mut view = player_view(&game.session.state, game.seats[seat_index].player);
                    legatum_core::project_wars_on_view(&mut view, &pending_wars);
                    legatum_core::project_promotions_on_view(&mut view, &pending_promotions);
                    forecast_combined_attack_with_departing(&view, target, &attacks, &departing)
                } else {
                    None
                };
                self.send(
                    connection,
                    &ServerMessage::CombinedForecast {
                        req_id,
                        turn,
                        queue_revision,
                        forecast,
                    },
                );
            }
            ClientMessage::RazeAircraft {
                req_id,
                city,
                orders,
            } => {
                if orders.len() > MAX_STAGED_ORDERS {
                    return Err(format!("Too many orders (at most {MAX_STAGED_ORDERS})"));
                }
                let player = game.seats[seat_index].player;
                let lost = if legatum_client::plan::orders_may_make_raze_uncertain(&orders)
                    && legatum_client::plan::prospective_raze_is_uncertain(
                        &game.view(player),
                        &orders,
                        city,
                    ) {
                    None
                } else {
                    Some(legatum_core::rules::cities::projected_raze_lost_aircraft(
                        &game.session.state,
                        player,
                        city,
                        &orders,
                    ))
                };
                self.send(connection, &ServerMessage::RazeAircraft { req_id, lost });
            }
            ClientMessage::DealQuote {
                req_id,
                to,
                kind,
                gold_per_turn,
                resources,
                food_per_turn,
            } => {
                // Bind the offer to this connection's seat. Use that seat's view to check
                // contact and allow any living AI seat on a met AI-only team.
                let from = game.seats[seat_index].player;
                let view = game.view(from);
                let eligible = !view.finished
                    && view.players.iter().any(|p| p.id == from && p.alive)
                    && view.players.iter().find(|p| p.id == to).is_some_and(|p| {
                        p.alive
                            && !p.is_human
                            && p.team != view.team
                            && view.diplomacy.met.contains(&p.team)
                            && view
                                .players
                                .iter()
                                .filter(|q| q.team == p.team && q.alive)
                                .all(|q| {
                                    !q.is_human && !game.seats.iter().any(|s| s.player == q.id)
                                })
                    });
                let quote = if eligible {
                    crate::suggest_deal_with_resources(
                        &game.session,
                        from,
                        to,
                        kind,
                        gold_per_turn,
                        &resources,
                        food_per_turn,
                    )
                } else {
                    // Identical to an ordinary refusal, including for unknown player IDs.
                    crate::DealSuggestionJson {
                        acceptable: false,
                        gold: 0,
                        affordable: false,
                        no_answer: false,
                        unavailable: false,
                        reason: None,
                    }
                };
                self.send(connection, &ServerMessage::DealQuote { req_id, quote });
            }
            ClientMessage::SettlementAnswer {
                req_id,
                to,
                cities,
                concession,
            } => {
                // Bind the offer to this connection's seat; validate every player id before
                // touching `team_of` so a malformed guest frame can never panic the host.
                let from = game.seats[seat_index].player;
                let state = &game.session.state;
                let valid_player = |p: PlayerId| (p.0 as usize) < state.players.len();
                let view = game.view(from);
                let eligible = !view.finished
                    && valid_player(from)
                    && state.player(from).alive
                    && valid_player(to)
                    && concession
                        .as_ref()
                        .is_none_or(|c| valid_player(c.payer) && valid_player(c.recipient))
                    && {
                        let target = state.player(to);
                        target.alive
                            && !target.is_human
                            && !game.seats.iter().any(|s| s.player == to)
                            && view.diplomacy.met.contains(&state.team_of(to))
                    };
                let answer = if eligible {
                    crate::settlement_answer(&game.session, from, to, &cities, concession)
                } else {
                    None
                };
                self.send(
                    connection,
                    &ServerMessage::SettlementAnswer { req_id, answer },
                );
            }
            ClientMessage::SettlementFill { req_id, request } => {
                let from = game.seats[seat_index].player;
                let state = &game.session.state;
                let valid_player = |p: PlayerId| (p.0 as usize) < state.players.len();
                let view = game.view(from);
                let eligible = !view.finished
                    && valid_player(from)
                    && state.player(from).alive
                    && valid_player(request.payer)
                    && valid_player(request.recipient)
                    && {
                        let payer = state.player(request.payer);
                        payer.alive
                            && view.diplomacy.met.contains(&state.team_of(request.payer))
                            && (request.impose
                                || (!payer.is_human
                                    && !game.seats.iter().any(|s| s.player == request.payer)))
                    };
                let fill = if eligible {
                    crate::settlement_fill(&game.session, from, &request)
                } else {
                    None
                };
                self.send(connection, &ServerMessage::SettlementFill { req_id, fill });
            }
            ClientMessage::MapPing { hex } => {
                // Team talk only: never stored, never sent to another team, off the queue of
                // guaranteed deliveries (a slow reader loses old pings, not its connection).
                if game.session.state.finished {
                    return Ok(());
                }
                if game.session.state.map.index(hex).is_none() {
                    return Err("That tile is off the map".into());
                }
                let turn = game.session.state.turn;
                let seat = &mut game.seats[seat_index];
                if seat.pings.0 != turn {
                    seat.pings = (turn, 0);
                }
                if seat.pings.1 >= MAX_PINGS_PER_TURN {
                    return Ok(());
                }
                seat.pings.1 += 1;
                let from = seat.player;
                let team = game.session.state.team_of(from);
                let text: Arc<str> =
                    serde_json::to_string(&ServerMessage::MapPing { from, hex, turn })
                        .expect("protocol serializes")
                        .into();
                let state = &game.session.state;
                for mate in game.seats.iter().filter(|s| {
                    s.player != from && s.is_connected() && state.team_of(s.player) == team
                }) {
                    if let Some(sender) = mate.connection().and_then(|c| self.connections.get(&c)) {
                        sender.sender.ping(&text);
                    }
                }
            }
            ClientMessage::ObserverPerspective { perspective } => {
                let player = game.seats[seat_index].player;
                if !game.can_observe(player) {
                    return Err(
                        "Observer mode is only available once your entire team is eliminated."
                            .into(),
                    );
                }
                if let Some(target) = perspective
                    && usize::from(target.0) >= game.session.state.players.len()
                {
                    return Err("Unknown player.".into());
                }
                game.seats[seat_index].set_observer_perspective(perspective);
                let view = game.seat_view_message(&game.seats[seat_index], local);
                self.send(connection, &view);
            }
            _ => unreachable!("join, ping and staging handled above"),
        }
        Ok(())
    }

    /// The transport supplies the clock. Never advance more than one turn per tick,
    /// including after a suspended browser wakes up. Wait for initial seat joins.
    pub(crate) fn tick_turn_timer(&mut self, now: f64) {
        if !now.is_finite() {
            return;
        }
        self.clock_ms = now;
        let Some(game) = &mut self.game else {
            return;
        };
        if game.session.state.finished || game.paused_by.is_some() {
            return;
        }
        let active = game.can_resolve(true);
        match game.turn_timer.tick(now, active) {
            TimerTick::Unchanged => {}
            TimerTick::Changed => self.broadcast_seats(),
            TimerTick::Expired => {
                for seat in &mut game.seats {
                    seat.set_ready(true);
                }
                self.resolve_if_ready();
                self.broadcast_seats();
            }
        }
    }

    fn resolve_if_ready(&mut self) {
        let Some(game) = &mut self.game else { return };
        if !game.can_resolve(false) {
            return;
        }
        let before: Vec<Option<legatum_core::PlayerView>> = game
            .seats
            .iter()
            .map(|s| {
                if !s.is_connected() && !s.is_away() {
                    return None;
                }
                if game.can_observe(s.player) {
                    s.observer_perspective()
                        .map(|target| player_view(&game.session.state, target))
                } else {
                    Some(player_view(&game.session.state, s.player))
                }
            })
            .collect();
        let mut orders = game.session.take_ai_orders();
        let mut stood_in = Vec::new();
        let mut guest_workloads = Vec::new();
        let turn = game.session.state.turn;
        let continued = game.session.state.continued_after_victory;
        for i in 0..game.seats.len() {
            let stood_in_seat = game.stand_in(&game.seats[i]);
            let pending_workload = game.seats[i].pending_workload.take();
            if !stood_in_seat
                && !continued
                && game.seats[i].is_connected()
                && game.session.state.player(game.seats[i].player).alive
                && let Some((active_seconds, workload)) = pending_workload
            {
                let era = (legatum_core::eras::era_of(&game.session.state, game.seats[i].player)
                    + 1)
                .clamp(1, legatum_core::eras::ERA_COUNT as u8);
                guest_workloads.push(crate::history::GuestTurnWorkload {
                    turn,
                    player: game.seats[i].player.0,
                    active_seconds,
                    era,
                    workload,
                });
            }
            let staged = if stood_in_seat {
                stood_in.push(game.seats[i].player.0);
                game.session.stand_in_orders(game.seats[i].player)
            } else {
                std::mem::take(&mut game.seats[i].orders)
            };
            orders.insert(game.seats[i].player, staged);
            game.seats[i].set_ready(false);
        }
        game.turn_timer.pause();
        let events = game.session.step(&orders);
        if let Some(history) = &mut game.session.history {
            history.record_stand_ins(turn, stood_in);
            for entry in guest_workloads {
                let _ = history.record_guest_workload(entry);
            }
        }
        self.resolved_turn = Some(turn);
        let state = &game.session.state;
        self.save = Some(game.save_json());
        if let Some(history) = game.session.history.as_ref().filter(|h| {
            state.finished || h.metadata.turn_count.is_multiple_of(self.checkpoint_turns)
        }) {
            self.recordings
                .push(serde_json::to_string(history).expect("recordings serialize"));
        }
        // Guests never get the real state hash: it would let them test guesses at hidden state.
        let hash = credentials::masked_hash(game.hash_key, state.hash()).to_string();
        let mut messages = Vec::new();
        for (i, before) in before.iter().enumerate() {
            let seat = &game.seats[i];
            if !seat.is_connected() && !seat.is_away() {
                continue;
            }
            let (mut view, observer, perspective) = game.seat_view(seat);
            let mut told = if observer && perspective.is_none() {
                events
                    .iter()
                    .cloned()
                    .map(events::VisibleEvent::Complete)
                    .collect()
            } else {
                visible_events(&events, before.as_ref().expect("pre-turn view"), &view)
            };
            // Last, once the full views have chosen the events. The host's own player sits in seat 0.
            let local = match seat.connection() {
                Some(c) => is_local(&self.connections, c),
                None => i == 0,
            };
            if !local && !observer {
                hide_unmet_in_events(&mut told, &view);
                hide_unmet_for_guest(&mut view, &[]);
            }
            let report = TurnReport {
                turn: state.turn,
                events: told,
                hash: hash.clone(),
                finished: state.finished,
                winner: state.winner,
            };
            if let Some(connection) = seat.connection() {
                messages.push((
                    connection,
                    [
                        ServerMessage::Turn(report.clone()),
                        ServerMessage::View {
                            view: Box::new(view),
                            observer,
                            perspective,
                        },
                    ],
                ));
            }
            game.seats[i].last_turn = Some(report);
        }
        for (connection, message) in messages {
            self.send_batch(connection, &message);
        }
    }

    pub(crate) fn configure_staging(&mut self, config: StagingConfig) -> Result<(), String> {
        config.validate()?;
        let lost = if let Some(room) = &mut self.room {
            room.configure(config)
        } else {
            let id = format!("room-{}", now_nanos());
            self.room = Some(Room::new(id, config));
            vec![]
        };
        for connection in lost {
            self.send(
                connection,
                &ServerMessage::StagingSeatLost {
                    message: "The host changed your seat.".into(),
                },
            );
        }
        self.broadcast_staging();
        Ok(())
    }

    fn broadcast_staging(&self) {
        let snapshot = |host| -> Option<Arc<str>> {
            self.room.as_ref().map(|room| {
                serde_json::to_string(&ServerMessage::Staging {
                    state: room.state(host),
                })
                .expect("protocol serializes")
                .into()
            })
        };
        let public = snapshot(false);
        let private = snapshot(true);
        for connection in self.connections.values().filter(|c| c.watching) {
            connection.sender.staging(if connection.show_seed {
                private.as_ref()
            } else {
                public.as_ref()
            });
        }
        self.broadcast_admission();
    }

    fn broadcast_admission(&self) {
        for (&id, connection) in &self.connections {
            let admitted = self
                .game
                .as_ref()
                .is_some_and(|g| g.seats.iter().any(|s| s.connection() == Some(id)))
                || self.room.as_ref().is_some_and(|r| {
                    r.occupants
                        .iter()
                        .flatten()
                        .any(|o| o.connection() == Some(id))
                });
            connection.sender.admitted(admitted);
        }
    }

    pub(crate) fn close_staging(&mut self) {
        self.room = None;
        self.broadcast_staging(); // Clear obsolete snapshots before the terminal delivery.
        let watchers: Vec<_> = self
            .connections
            .iter()
            .filter(|(_, c)| c.watching)
            .map(|(&id, _)| id)
            .collect();
        for id in watchers {
            self.send(id, &ServerMessage::StagingClosed);
        }
    }

    pub(crate) fn staging_can_start(&self) -> Result<(), RoomError> {
        self.room.as_ref().ok_or(RoomError::NO_ROOM)?.can_start()
    }

    pub(crate) fn start_staging(&mut self) -> Result<(), String> {
        let room = self.room.as_ref().ok_or("No game room is open")?;
        room.can_start().map_err(|e| e.message)?;
        let setup = room.setup();
        check_setup(&setup)?;
        let mut game = Game::from_session(Session::try_new(&setup, |_| BrainKind::Scripted)?)?;
        game.turn_timer = TurnTimer::from_seconds(room.config.turn_timer_seconds);
        // Bind every human seat before committing or notifying any socket. Even an absent
        // host stays closed/reserved; only an explicit loopback reassignment can recover that seat.
        for (seat, slot) in game.seats.iter_mut().zip(room.player_slots()) {
            seat.state = match room.occupants[slot]
                .as_ref()
                .and_then(staging::Reservation::token)
            {
                Some(token) => SeatState::Reserved {
                    token: token.to_owned(),
                    ever_joined: false,
                },
                None => SeatState::Closed { ever_joined: false },
            };
        }
        let previous = self.preserve_current_history();
        self.resolved_turn = None;
        self.save = Some(game.save_json());
        let room = self.room.take().expect("room exists");
        let started: Vec<_> = room
            .player_slots()
            .into_iter()
            .enumerate()
            .filter_map(|(seat, slot)| {
                room.occupants[slot]
                    .as_ref()?
                    .connection()
                    .map(|c| (c, seat))
            })
            .collect();
        let game_id = game.id.clone();
        self.game = Some(game);
        self.finish_replaced_history(previous);
        self.checkpoint();
        // Watchers must survive the game replacement to receive their handoff. Existing
        // game-only connections retain the established replacement/reconnect behavior.
        let old: Vec<_> = self
            .connections
            .iter()
            .filter(|(_, c)| !c.watching)
            .map(|(&id, _)| id)
            .collect();
        for id in old {
            if let Some(c) = self.connections.remove(&id) {
                c.sender
                    .close(None, "The host replaced the game. Please rejoin.");
            }
        }
        self.broadcast_staging();
        for (connection, seat) in started {
            self.send(
                connection,
                &ServerMessage::StagingStarted {
                    game_id: game_id.clone(),
                    seat,
                    token: self.game.as_ref().expect("committed game").seats[seat]
                        .token()
                        .expect("reserved seat")
                        .to_owned(),
                },
            );
        }
        self.broadcast_seats();
        Ok(())
    }

    fn staging_message(&mut self, connection: ConnectionId, message: ClientMessage) {
        // Recover a handoff missed during reload; the secret identifies the compacted seat.
        if self.room.is_none()
            && let ClientMessage::StagingTake {
                token: Some(token), ..
            } = &message
            && let Some(game) = &self.game
            && let Some(seat) = game.seats.iter().position(|s| s.matches_token(token))
        {
            let message = ServerMessage::StagingStarted {
                game_id: game.id.clone(),
                seat,
                token: token.clone(),
            };
            self.send(connection, &message);
            return;
        }
        let client = self
            .connections
            .get_mut(&connection)
            .expect("live connection");
        if let ClientMessage::StagingWatch { host } = message {
            // Privileged room data is opt-in and requires the TCP loopback identity.
            client.show_seed = host && client.local;
            client.watching = true;
            // A repeated watch still gets a snapshot, even if nothing has changed.
            client.sender.staging(None);
            return;
        }
        let result = if let Some(room) = &mut self.room {
            match message {
                ClientMessage::StagingTake {
                    seat,
                    name,
                    token,
                    code,
                } => {
                    // A rejoin with the seat's own credential needs no join code.
                    let gate = if room.owns(seat, token.as_deref()) {
                        Gate::Open
                    } else {
                        Gate::check(
                            &self.join_code,
                            &mut self.code_guard,
                            client,
                            code.as_deref(),
                        )
                    };
                    if let Some(error) = gate.error() {
                        let lockout = matches!(gate, Gate::Lockout);
                        self.send(connection, &error);
                        if lockout {
                            self.close_connection(
                                connection,
                                "too_many_codes",
                                "Too many wrong private codes. Check the code with the host, then join again.",
                            );
                        }
                        return;
                    }
                    match room.take(connection, client.local, seat, &name, token.as_deref()) {
                        Ok((token, old)) => {
                            client.watching = true;
                            client.sender.staging(None);
                            let room_id = room.id.clone();
                            if let Some(old) = old {
                                if let Some(client) = self.connections.remove(&old) {
                                    client.sender.close(
                                        Some("seat_taken"),
                                        "Your seat was claimed by another connection.",
                                    );
                                }
                                self.detach(old);
                            }
                            self.send(
                                connection,
                                &ServerMessage::StagingTaken {
                                    room_id,
                                    seat,
                                    token,
                                },
                            );
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
                ClientMessage::StagingUpdate { name, faction } => {
                    room.update(connection, name, faction);
                    Ok(())
                }
                ClientMessage::StagingRelease { seat } => room.release(client.local, seat),
                ClientMessage::StagingRemove { seat } => {
                    let local = client.local;
                    let holder = room
                        .occupants
                        .get(seat)
                        .and_then(|o| o.as_ref()?.connection());
                    let holder_is_host = holder
                        .and_then(|c| self.connections.get(&c))
                        .is_some_and(|c| c.local);
                    if !local {
                        Err(RoomError {
                            code: "host_only",
                            message: "Only the host can remove a player.",
                        })
                    } else if holder_is_host {
                        Err(RoomError {
                            code: "not_removable",
                            message: "That seat is yours.",
                        })
                    } else {
                        room.remove(seat).map(|old| {
                            if let Some(old) = old {
                                self.close_connection(
                                    old,
                                    "removed",
                                    "The host removed you from this game.",
                                );
                            }
                        })
                    }
                }
                ClientMessage::StagingReady { ready } => {
                    room.ready(connection, ready);
                    Ok(())
                }
                ClientMessage::StagingLeave => {
                    room.leave(connection);
                    let room_id = room.id.clone();
                    self.send(connection, &ServerMessage::StagingLeft { room_id });
                    Ok(())
                }
                _ => unreachable!("staging messages only"),
            }
        } else {
            Err(RoomError::NO_ROOM)
        };
        if let Err(e) = result {
            self.send(
                connection,
                &ServerMessage::Error {
                    code: Some(e.code),
                    message: e.message.into(),
                },
            );
        }
    }
}

fn check_setup(setup: &GameSetup) -> Result<(), String> {
    legatum_core::validation::check_setup(setup)?;
    let humans = setup.players.iter().take_while(|p| p.is_human).count();
    if !(2..=8).contains(&setup.players.len())
        || humans == 0
        || setup.players[humans..].iter().any(|p| p.is_human)
    {
        return Err("Online games require 2-8 players with 1-8 humans in the first seats".into());
    }
    check_dimensions(setup.width, setup.height, setup.turn_limit)
}

pub(crate) fn check_dimensions(
    width: i32,
    height: i32,
    turn_limit: Option<u32>,
) -> Result<(), String> {
    if !(8..=128).contains(&width)
        || !(8..=128).contains(&height)
        || turn_limit.is_some_and(|limit| limit == 0 || limit == u32::MAX)
    {
        return Err("Invalid map dimensions or turn limit".into());
    }
    Ok(())
}

pub(crate) fn check_state(state: &GameState) -> Result<(), String> {
    legatum_core::validation::check_state(state)?;
    check_setup(&state.setup)?;
    // Exercise the same read path before accepting the save (also catches malformed bitsets).
    for p in &state.players {
        player_view(state, p.id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    use legatum_core::Faction;
    use serde_json::Value;

    /// Everything a connection would write now, parsed.
    fn drain(receiver: &outbox::Receiver) -> Vec<Value> {
        receiver
            .drain()
            .texts
            .iter()
            .map(|t| serde_json::from_str(t).unwrap())
            .collect()
    }

    /// As `drain`, without the seat snapshots every connection also gets.
    fn drain_room(receiver: &outbox::Receiver) -> Vec<Value> {
        let mut written = drain(receiver);
        written.retain(|m| m["type"] != "seats");
        written
    }

    #[test]
    fn online_history_is_handed_over_with_orders_names_and_hashes_across_restart() {
        let mut setup = GameSetup::standard(72, [Faction::India, Faction::Byzantium]);
        setup.turn_limit = Some(4);
        let mut host = Host::new(None, 2).unwrap();
        host.new_game(setup).unwrap();
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.take_recordings();
        for _ in 0..2 {
            host.message(a, ready(&host, true)).unwrap();
            host.message(b, ready(&host, true)).unwrap();
        }
        // A checkpoint every second turn: none after turn 1, one after turn 2.
        let checkpoints = host.take_recordings();
        assert_eq!(checkpoints.len(), 1);
        let checkpoint: crate::history::Recording = serde_json::from_str(&checkpoints[0]).unwrap();
        assert_eq!(checkpoint.tape.turns.len(), 2);
        assert_eq!(checkpoint.metadata.source, crate::history::Source::Lan);
        let save = host.take_save().expect("the turn was saved");
        assert!(host.take_save().is_none(), "a save is handed over once");
        drop(host);

        let mut host = Host::new(Some(&save), 2).unwrap();
        // Resuming hands the history over again, unchanged.
        assert_eq!(host.take_recordings(), checkpoints);
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        for _ in 0..2 {
            host.message(a, ready(&host, true)).unwrap();
            host.message(b, ready(&host, true)).unwrap();
        }
        let session = &host.game.as_ref().unwrap().session;
        let last = host.recordings.last().unwrap();
        let stored: crate::history::Recording = serde_json::from_str(last).unwrap();
        assert_eq!(stored.metadata.game_id, checkpoint.metadata.game_id);
        assert_eq!(stored.metadata.seats[0].name, "Human 0");
        assert!(stored.metadata.finished_at.is_some());
        assert_eq!(stored.tape.turns.len(), 4);
        assert_eq!(stored.replay().unwrap().hash(), session.state.hash());
    }

    #[test]
    fn the_hosts_turn_time_reaches_the_checkpoint_and_the_last_turn() {
        use crate::history::{Recording, TurnPlayTime};
        let mut setup = GameSetup::standard(72, [Faction::India, Faction::Byzantium]);
        setup.turn_limit = Some(3);
        let mut host = Host::new(None, 2).unwrap();
        host.new_game(setup).unwrap();
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.take_recordings();
        let time = |turn| {
            TurnPlayTime::from_client(turn, "2026-12-31T12:00:00Z", 9, 1, "s", Some("broken"))
        };
        assert_eq!(host.take_resolved_turn(), None);
        assert!(
            host.record_turn_time(time(1)).is_err(),
            "turn 1 is not over"
        );
        for turn in 1..=3 {
            host.message(a, ready(&host, true)).unwrap();
            assert_eq!(host.take_resolved_turn(), None);
            host.message(b, ready(&host, true)).unwrap();
            assert_eq!(host.take_resolved_turn(), Some(turn));
            assert_eq!(host.take_resolved_turn(), None);
            host.record_turn_time(time(turn)).unwrap();
            // A checkpoint after turn 2, and the finished game after turn 3.
            let handed = host.take_recordings();
            assert_eq!(handed.len(), usize::from(turn > 1));
            for json in handed {
                let recording: Recording = serde_json::from_str(&json).unwrap();
                let expected: Vec<_> = (1..=turn).map(time).collect();
                assert_eq!(recording.turn_times, expected);
                recording.replay().unwrap();
            }
        }
    }

    #[test]
    fn replacing_an_unfinished_game_hands_over_its_history_as_abandoned() {
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(GameSetup::standard(7, [Faction::India, Faction::Byzantium]))
            .unwrap();
        host.take_recordings();
        host.new_game(GameSetup::standard(8, [Faction::India, Faction::Byzantium]))
            .unwrap();
        let outcomes: Vec<String> = host
            .take_recordings()
            .iter()
            .map(|r| {
                serde_json::from_str::<crate::history::Recording>(r)
                    .unwrap()
                    .metadata
                    .outcome
            })
            .collect();
        // The old game as it stood, then stopped, then the new game's first checkpoint.
        assert_eq!(outcomes.len(), 3);
        assert_eq!(outcomes[1], "abandoned");
    }

    fn room_config() -> StagingConfig {
        serde_json::from_value(serde_json::json!({
            "seed": "5", "width": 24, "height": 20, "turn_limit": 100,
            "seats": [
                {"kind":"host", "name":"Host", "faction":"Random", "team":0},
                {"kind":"open", "name":"Guest", "faction":"Random", "team":1}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn staging_always_plays_industry_even_with_legacy_settings() {
        let mut payload = serde_json::to_value(room_config()).unwrap();
        assert!(payload.get("industry").is_none());
        for value in [None, Some(false), Some(true)] {
            if let Some(on) = value {
                payload["industry"] = on.into();
            }
            let config = serde_json::from_value(payload.clone()).unwrap();
            let setup = Room::new("legacy".into(), config).setup();
            assert!(setup.industry);
        }
    }

    #[test]
    fn staging_deals_default_off_and_reach_the_setup_when_the_host_turns_them_on() {
        let legacy = room_config();
        assert!(!legacy.deals);
        assert!(!Room::new("deals-off".into(), legacy.clone()).setup().deals);
        // Off is omitted, so rooms from older clients keep their config shape.
        assert!(
            serde_json::to_value(&legacy)
                .unwrap()
                .get("deals")
                .is_none()
        );
        let mut on = legacy;
        on.deals = true;
        let room = Room::new("deals-on".into(), on);
        assert!(room.setup().deals);
        let public = serde_json::to_value(room.state(false)).unwrap();
        assert_eq!(public["config"]["deals"], serde_json::json!(true));
    }

    #[test]
    fn staging_accepts_optional_limits_rejects_invalid_values_and_ignores_a_legacy_speed() {
        let legacy = room_config();
        assert_eq!(legacy.turn_limit, Some(100));
        for limit in [None, Some(1), Some(900), Some(u32::MAX - 1)] {
            let mut config = legacy.clone();
            config.turn_limit = limit;
            assert!(config.validate().is_ok());
            let room = Room::new("limit-test".into(), config);
            assert_eq!(room.setup().turn_limit, limit);
        }
        for limit in [Some(0), Some(u32::MAX)] {
            let mut config = legacy.clone();
            config.turn_limit = limit;
            assert!(config.validate().is_err());
        }
        // A lobby config saved before the game speed was removed still loads and drops the key.
        for speed in ["Standard", "Quick"] {
            let mut json = serde_json::to_value(&legacy).unwrap();
            assert!(json.get("speed").is_none());
            json["speed"] = serde_json::json!(speed);
            let loaded: StagingConfig = serde_json::from_value(json).unwrap();
            assert_eq!(loaded, legacy, "{speed}");
            assert!(
                serde_json::to_value(&loaded)
                    .unwrap()
                    .get("speed")
                    .is_none()
            );
        }
    }

    #[test]
    fn staging_leave_acknowledgment_survives_a_coalesced_seat_reclaim() {
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(room_config()).unwrap();
        let (guest, messages) = peer(&mut host);
        host.message(
            guest,
            ClientMessage::StagingTake {
                seat: 1,
                name: "Alice".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        host.message(guest, ClientMessage::StagingLeave).unwrap();
        assert!(host.status(true).staging.unwrap().occupants[1].is_none());
        let (next, _next_messages) = peer(&mut host);
        host.message(
            next,
            ClientMessage::StagingTake {
                seat: 1,
                name: "Bob".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        // Drained only now: the room snapshots in between coalesced into the latest one.
        let written = drain_room(&messages);
        assert_eq!(written[0]["type"], "staging_taken");
        assert_eq!(
            written[1],
            serde_json::json!({
                "type": "staging_left", "room_id": written[0]["room_id"],
            })
        );
        assert_eq!(written[2]["type"], "staging");
        assert_eq!(written[2]["state"]["occupants"][1]["name"], "Bob");
        assert_eq!(written.len(), 3);
    }

    #[test]
    fn staging_is_coalesced_and_eviction_disconnects_the_reservation() {
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(room_config()).unwrap();
        let (watcher, watching) = peer(&mut host);
        host.message(watcher, ClientMessage::StagingWatch { host: false })
            .unwrap();
        let (guest, guest_messages) = peer(&mut host);
        host.message(
            guest,
            ClientMessage::StagingTake {
                seat: 1,
                name: "Guest".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        for i in 0..128 {
            host.message(guest, ClientMessage::StagingReady { ready: i % 2 != 0 })
                .unwrap();
        }
        let written = drain_room(&watching);
        assert_eq!(written.len(), 1, "only the latest room snapshot");
        assert_eq!(written[0]["state"]["occupants"][1]["ready"], true);
        host.message(guest, ClientMessage::StagingReady { ready: true })
            .unwrap();
        assert!(
            drain_room(&watching).is_empty(),
            "an identical snapshot is not rewritten"
        );
        // The private credential acknowledgment is the guest's one reliable delivery so far;
        // seventeen pongs nobody reads overflow the queue.
        for _ in 0..17 {
            let _ = host.message(guest, ClientMessage::Ping);
        }
        let state = host.status(true).staging.unwrap();
        let occupant = state.occupants[1].as_ref().unwrap();
        assert!(!occupant.connected);
        assert!(!occupant.ready);
        assert!(host.staging_can_start().is_err());
        let evicted = guest_messages.drain();
        assert!(evicted.closed);
        assert!(evicted.texts[0].contains("slow_consumer"));
        drain_room(&watching);
        host.close_staging();
        let written = drain_room(&watching);
        assert_eq!(written.len(), 1, "a closed room leaves no stale snapshot");
        assert_eq!(written[0]["type"], "staging_closed");
    }

    #[test]
    fn only_the_hosts_own_connection_can_take_the_host_slot() {
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(room_config()).unwrap();
        let (sender, remote_messages) = outbox::channel();
        let remote = host.connect(sender, false).unwrap();
        host.message(
            remote,
            ClientMessage::StagingTake {
                seat: 0,
                name: "Imposter".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        assert_eq!(drain_room(&remote_messages)[0]["code"], "not_open");
        assert!(host.status(true).staging.unwrap().occupants[0].is_none());
        host.message(
            remote,
            ClientMessage::StagingTake {
                seat: 1,
                name: "Guest".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        host.message(remote, ClientMessage::StagingReady { ready: true })
            .unwrap();
        let (local, local_messages) = peer(&mut host);
        host.message(
            local,
            ClientMessage::StagingTake {
                seat: 0,
                name: "Host".into(),
                token: None,
                code: None,
            },
        )
        .unwrap();
        assert_eq!(drain_room(&local_messages)[0]["type"], "staging_taken");
        host.start_staging().unwrap();
        let written = drain_room(&local_messages);
        assert_eq!(written.len(), 1, "no room snapshot after the start");
        assert_eq!(written[0]["type"], "staging_started");
        assert_eq!(written[0]["seat"], 0);
    }

    fn peer(host: &mut Host) -> (ConnectionId, outbox::Receiver) {
        let (sender, receiver) = outbox::channel();
        (host.connect(sender, true).unwrap(), receiver)
    }

    fn ready(host: &Host, ready: bool) -> ClientMessage {
        let game = host.game.as_ref().unwrap();
        ClientMessage::Ready {
            game_id: game.id.clone(),
            turn: game.session.state.turn,
            ready,
            active_seconds: None,
            workload: None,
        }
    }

    fn join(host: &mut Host, id: ConnectionId, seat: usize) {
        join_as(host, id, seat, &format!("Human {seat}"));
    }

    #[test]
    fn oversized_saved_collections_preserve_live_game_and_autosave() {
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(GameSetup::standard(7, [Faction::India, Faction::Byzantium]))
            .unwrap();
        let saved = host.save_game().unwrap();
        assert_eq!(host.take_save().as_ref(), Some(&saved));
        let original: Value = serde_json::from_str(&saved).unwrap();
        let tiles = original["map"]["tiles"].as_array().unwrap().len();
        let history_limit = legatum_core::data::SCIENCE_HISTORY_TURNS;
        for (field, replacement) in [
            (
                "science_history",
                serde_json::json!(vec![0; history_limit + 1]),
            ),
            (
                "tile_memory",
                serde_json::json!(vec![None::<u8>; tiles + 1]),
            ),
            (
                "explored",
                serde_json::json!({"len": tiles, "words": vec![0; tiles.div_ceil(64) + 1]}),
            ),
            (
                "explored",
                serde_json::json!({"len": tiles, "words": vec![0; tiles.div_ceil(64) - 1]}),
            ),
        ] {
            let mut invalid = original.clone();
            invalid["players"][0][field] = replacement;
            let result = host.load_game(&invalid.to_string());
            assert!(result.is_err(), "accepted invalid {field}");
            assert_eq!(host.save_game().unwrap(), saved);
            assert!(host.take_save().is_none(), "a refused load saved nothing");
            // Resuming must enforce the same bounds as loading.
            assert!(Host::new(Some(&invalid.to_string()), 5).is_err());
        }
        // Legacy saves may omit observations; shorter histories/memory remain supported.
        let mut legacy = original;
        // A pre-archive save has no recorded hashes for its edited legacy fields.
        legacy.as_object_mut().unwrap().remove("archive");
        legacy["players"][0]
            .as_object_mut()
            .unwrap()
            .remove("tile_memory");
        legacy["players"][0]["science_history"] = serde_json::json!(vec![0; history_limit]);
        host.load_game(&legacy.to_string()).unwrap();
    }

    #[test]
    fn slow_observers_keep_only_the_latest_seat_snapshot() {
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(GameSetup::standard(7, [Faction::India, Faction::Byzantium]))
            .unwrap();
        let (observer, messages) = peer(&mut host);
        let (human, _human_messages) = peer(&mut host);
        join(&mut host, human, 0);
        for i in 0..128 {
            host.message(human, ready(&host, i % 2 == 0)).unwrap();
        }
        assert!(host.connections.contains_key(&observer));
        let written = drain(&messages);
        assert_eq!(written.len(), 1, "seat updates entered the reliable queue");
        assert_eq!(written[0]["seats"][0]["ready"], false);
    }

    #[test]
    fn reliable_queue_overflow_evicts_without_waiting_for_the_reader() {
        let mut host = Host::new(None, 5).unwrap();
        let (slow, messages) = peer(&mut host);
        for _ in 0..17 {
            let _ = host.message(slow, ClientMessage::Ping);
        }
        assert!(
            !host.connections.contains_key(&slow),
            "full queue kept the connection"
        );
        let evicted = messages.drain();
        assert!(evicted.closed);
        assert_eq!(
            drain_texts_code(&evicted.texts),
            Some("slow_consumer".into())
        );
    }

    fn drain_texts_code(texts: &[String]) -> Option<String> {
        let value: Value = serde_json::from_str(texts.first()?).ok()?;
        value["code"].as_str().map(str::to_owned)
    }

    #[test]
    fn connections_have_a_fixed_cap() {
        let mut host = Host::new(None, 5).unwrap();
        let mut readers = Vec::new();
        for _ in 0..outbox::MAX_CONNECTIONS {
            let (_, receiver) = peer(&mut host);
            readers.push(receiver);
        }
        let (sender, _receiver) = outbox::channel();
        assert!(host.connect(sender, true).is_err());
        host.disconnect(1);
        let (sender, _receiver) = outbox::channel();
        assert!(host.connect(sender, true).is_ok());
    }

    #[test]
    fn turn_timer_waits_for_joins_then_expires_once_and_keeps_orders() {
        let mut host = two_seat_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        host.tick_turn_timer(0.0);
        host.tick_turn_timer(60_000.0);
        assert_eq!(host.status(true).turn, 1);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer,
            TurnTimer::Paused { seconds: 30 }
        );
        join(&mut host, b, 1);
        host.tick_turn_timer(60_000.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        host.tick_turn_timer(89_999.0);
        assert_eq!(host.status(true).turn, 1);
        // An expired turn follows the same resolution path as both players pressing Ready.
        let queued = vec![Order::SetResearch {
            tech: legatum_core::TechId::Masonry,
        }];
        host.game.as_mut().unwrap().seats[0].orders = queued.clone();
        let stale_ready = ready(&host, true);
        let save = host.save_game().unwrap();
        let mut expected = Host::new(Some(&save), 5).unwrap();
        let (ea, _ea) = peer(&mut expected);
        let (eb, _eb) = peer(&mut expected);
        join(&mut expected, ea, 0);
        join(&mut expected, eb, 1);
        expected.game.as_mut().unwrap().seats[0].orders = queued;
        expected.message(ea, ready(&expected, true)).unwrap();
        expected.message(eb, ready(&expected, true)).unwrap();
        host.tick_turn_timer(900_000.0);
        assert_eq!(host.status(true).turn, 2);
        // Sent for the turn that expired: dropped quietly, changing nothing.
        assert!(host.message(a, stale_ready).is_ok());
        assert_eq!(
            host.game.as_ref().unwrap().session.state.hash(),
            expected.game.as_ref().unwrap().session.state.hash()
        );
        host.tick_turn_timer(900_000.0);
        assert_eq!(
            host.status(true).turn,
            2,
            "no catch-up burst after suspension"
        );
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        assert_eq!(
            Host::new(Some(&host.save_game().unwrap()), 5)
                .unwrap()
                .game
                .unwrap()
                .turn_timer
                .configured_seconds(),
            30
        );
    }

    fn pause(host: &Host, paused: bool) -> ClientMessage {
        ClientMessage::Pause {
            game_id: host.game.as_ref().unwrap().id.clone(),
            paused,
        }
    }

    #[test]
    fn a_pause_holds_the_timer_and_the_turn_until_any_player_resumes() {
        let mut host = two_seat_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.tick_turn_timer(0.0);
        host.tick_turn_timer(10_000.0);
        let hash = host.game.as_ref().unwrap().session.state.hash();
        // A guest can pause.
        let name = host.game.as_ref().unwrap().seats[1].name.clone();
        host.message(b, pause(&host, true)).unwrap();
        for receiver in [&ra, &rb] {
            let seats = drain(receiver)
                .into_iter()
                .rfind(|m| m["type"] == "seats")
                .unwrap();
            assert_eq!(seats["paused_by"], name);
            assert_eq!(seats["turn_seconds_left"], 20);
        }
        // Pausing again does not rename the pause.
        host.message(a, pause(&host, true)).unwrap();
        assert_eq!(host.game.as_ref().unwrap().paused_by, Some(name));
        // Neither the clock, everyone's Ready nor a dropped player ends the turn.
        host.tick_turn_timer(900_000.0);
        host.message(a, ready(&host, true)).unwrap();
        host.message(b, ready(&host, true)).unwrap();
        host.disconnect(b);
        assert_eq!(host.status(true).turn, 1);
        assert_eq!(host.game.as_ref().unwrap().session.state.hash(), hash);
        // Another player resumes, and the turn everyone was ready for ends.
        host.message(a, pause(&host, false)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        let seats = drain(&ra)
            .into_iter()
            .rfind(|m| m["type"] == "seats")
            .unwrap();
        assert!(seats.get("paused_by").is_none());
    }

    #[test]
    fn a_resumed_timer_continues_from_the_time_that_was_left() {
        let mut host = two_seat_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.tick_turn_timer(0.0);
        host.tick_turn_timer(10_000.0);
        host.message(a, pause(&host, true)).unwrap();
        host.tick_turn_timer(500_000.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(20)
        );
        host.message(a, pause(&host, false)).unwrap();
        host.tick_turn_timer(500_001.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(20)
        );
        host.tick_turn_timer(519_999.0);
        assert_eq!(host.status(true).turn, 1);
        host.tick_turn_timer(520_000.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn a_late_tick_after_resuming_still_counts_from_the_resume() {
        let mut host = two_seat_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.tick_turn_timer(0.0);
        host.tick_turn_timer(29_000.0);
        host.message(a, pause(&host, true)).unwrap();
        host.tick_turn_timer(50_000.0);
        host.message(a, pause(&host, false)).unwrap();
        host.tick_turn_timer(55_000.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn pausing_again_and_again_does_not_stretch_the_timer() {
        let mut host = two_seat_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        let mut now = 0.0;
        host.tick_turn_timer(now);
        // The transport ticks with the current time before it hands over each message.
        for _ in 0..33 {
            now += 900.0;
            host.tick_turn_timer(now);
            host.message(a, pause(&host, true)).unwrap();
            now += 5_000.0;
            host.tick_turn_timer(now);
            host.message(b, pause(&host, false)).unwrap();
        }
        // 29.7 seconds played.
        assert_eq!(host.status(true).turn, 1);
        host.tick_turn_timer(now + 299.0);
        assert_eq!(host.status(true).turn, 1);
        host.tick_turn_timer(now + 300.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn a_pause_survives_the_hosts_reload_but_not_hosting_the_file_again() {
        let mut host = two_seat_host();
        let (a, _a) = peer(&mut host);
        join(&mut host, a, 0);
        host.take_save();
        host.message(a, pause(&host, true)).unwrap();
        let save = host.take_save().expect("a pause is saved");
        let name = host.game.as_ref().unwrap().seats[0].name.clone();
        let mut reloaded = Host::new(Some(&save), 5).unwrap();
        assert_eq!(reloaded.game.as_ref().unwrap().paused_by, Some(name));
        reloaded.open_guest_seats();
        assert_eq!(reloaded.game.as_ref().unwrap().paused_by, None);
        let mut bad: Value = serde_json::from_str(&save).unwrap();
        bad["online_paused_by"] = 1.into();
        let host = Host::new(Some(&bad.to_string()), 5).unwrap();
        assert_eq!(host.game.unwrap().paused_by, None);
    }

    #[test]
    fn a_pause_keeps_the_name_of_who_paused_when_their_seat_passes_on() {
        let mut host = two_seat_host();
        let (local, seen) = peer(&mut host);
        host.connections.get_mut(&local).unwrap().local = true;
        join_as(&mut host, local, 0, "Ada");
        let (alice, _alice) = peer(&mut host);
        join_as(&mut host, alice, 1, "Alice");
        host.message(alice, pause(&host, true)).unwrap();
        host.disconnect(alice);
        host.message(local, ClientMessage::GameRelease { seat: 1 })
            .unwrap();
        let (bob, bobs) = peer(&mut host);
        join_as(&mut host, bob, 1, "Bob");
        for receiver in [&seen, &bobs] {
            let seats = drain(receiver)
                .into_iter()
                .rfind(|m| m["type"] == "seats")
                .unwrap();
            assert_eq!(seats["seats"][1]["name"], "Bob");
            assert_eq!(seats["paused_by"], "Alice");
        }
        // The name also survives the host's reload, and the newcomer can resume.
        let save = host.game.as_ref().unwrap().save_json();
        let reloaded = Host::new(Some(&save), 5).unwrap();
        assert_eq!(reloaded.game.unwrap().paused_by.as_deref(), Some("Alice"));
        host.message(bob, pause(&host, false)).unwrap();
        assert_eq!(host.game.as_ref().unwrap().paused_by, None);
    }

    #[test]
    fn only_a_seated_player_of_this_game_can_pause() {
        let mut host = two_seat_host();
        let (a, _a) = peer(&mut host);
        let (stranger, _s) = peer(&mut host);
        join(&mut host, a, 0);
        assert!(host.message(stranger, pause(&host, true)).is_err());
        let other = ClientMessage::Pause {
            game_id: "another".into(),
            paused: true,
        };
        assert!(host.message(a, other).is_err());
        assert_eq!(host.game.as_ref().unwrap().paused_by, None);
    }

    #[test]
    fn turn_timer_unlimited_early_ready_and_offline_lifecycle() {
        let mut host = two_seat_host();
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        host.tick_turn_timer(0.0);
        host.tick_turn_timer(900_000.0);
        assert_eq!(host.status(true).turn, 1);
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        host.tick_turn_timer(900_000.0);
        host.message(a, ready(&host, true)).unwrap();
        host.message(b, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer,
            TurnTimer::Paused { seconds: 30 }
        );
        host.tick_turn_timer(901_000.0);
        host.disconnect(a);
        host.disconnect(b);
        host.tick_turn_timer(999_000.0);
        assert_eq!(host.status(true).turn, 2);
        assert_eq!(host.game.as_ref().unwrap().turn_timer.seconds_left(), None);
    }

    #[test]
    fn turn_timer_pauses_when_only_an_eliminated_observer_is_connected() {
        let mut host = two_seat_host();
        let (a, _a) = peer(&mut host);
        let (b, _b) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        let game = host.game.as_mut().unwrap();
        game.turn_timer = TurnTimer::from_seconds(30);
        // Synthetic eliminated state has no matching recorded archive.
        game.session.history = None;
        game.session.state.player_mut(game.seats[1].player).alive = false;
        host.tick_turn_timer(0.0);
        host.disconnect(a);
        host.tick_turn_timer(60_000.0);
        let game = host.game.as_ref().unwrap();
        assert_eq!(game.session.state.turn, 1);
        assert_eq!(game.turn_timer, TurnTimer::Paused { seconds: 30 });
        assert!(
            !game.seats[0].is_ready(),
            "timeout cannot ready an absent living player"
        );
        let (reconnected, _messages) = peer(&mut host);
        join(&mut host, reconnected, 0);
        assert_eq!(
            host.status(true).turn,
            1,
            "reconnection does not resolve immediately"
        );
        host.tick_turn_timer(60_000.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        host.tick_turn_timer(89_999.0);
        assert_eq!(host.status(true).turn, 1);
        host.tick_turn_timer(90_000.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn turn_timer_rehost_preserves_joined_status_for_an_eliminated_seat() {
        let mut original = two_seat_host();
        let game = original.game.as_mut().unwrap();
        game.turn_timer = TurnTimer::from_seconds(30);
        // Synthetic eliminated state has no matching recorded archive.
        game.session.history = None;
        game.session.state.player_mut(game.seats[1].player).alive = false;
        let mut host = Host::new(Some(&original.save_game().unwrap()), 5).unwrap();
        let (a, _messages) = peer(&mut host);
        join(&mut host, a, 0);
        assert!(host.game.as_ref().unwrap().seats[1].ever_joined());
        host.tick_turn_timer(0.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        host.tick_turn_timer(30_000.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn turn_timer_all_eliminated_observers_can_pace_ai_turns() {
        let mut host = two_seat_host();
        let game = host.game.as_mut().unwrap();
        game.turn_timer = TurnTimer::from_seconds(30);
        // Synthetic eliminated state has no matching recorded archive.
        game.session.history = None;
        for seat in &game.seats {
            game.session.state.player_mut(seat.player).alive = false;
        }
        let (a, _messages) = peer(&mut host);
        join(&mut host, a, 0);
        host.tick_turn_timer(0.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        host.tick_turn_timer(30_000.0);
        assert_eq!(host.status(true).turn, 2);
    }

    #[test]
    fn staging_timer_validates_and_reaches_the_started_game() {
        let mut config = room_config();
        config.turn_timer_seconds = 29;
        assert!(config.validate().is_err());
        config.turn_timer_seconds = 601;
        assert!(config.validate().is_err());
        config.turn_timer_seconds = 60;
        config.seats[1].kind = staging::SeatKind::Ai;
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(config).unwrap();
        assert_eq!(
            host.status(true).staging.unwrap().config.turn_timer_seconds,
            60
        );
        host.start_staging().unwrap();
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.configured_seconds(),
            60
        );
        let save = host.save_game().unwrap();
        host.load_game(&save).unwrap();
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.configured_seconds(),
            60
        );
    }

    /// "Host a saved game": a new game from the file. Guest seats wait for their players' first
    /// join, the turn timer included, and the recording gets its own game id with the file's as
    /// parent, so the file's own history is never replaced.
    #[test]
    fn hosting_a_save_file_waits_for_every_guest_and_starts_a_new_game_id() {
        let mut first = two_seat_host();
        first.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let file = first.save_game().unwrap();
        let file_id = first
            .game
            .as_ref()
            .unwrap()
            .session
            .history
            .as_ref()
            .unwrap()
            .metadata
            .game_id
            .clone();
        let mut host = Host::new(Some(&file), 5).unwrap();
        host.open_guest_seats();
        let history = &host
            .game
            .as_ref()
            .unwrap()
            .session
            .history
            .as_ref()
            .unwrap()
            .metadata;
        assert_ne!(history.game_id, file_id);
        assert_eq!(history.parent_game_id.as_ref(), Some(&file_id));
        for recording in host.take_recordings() {
            let v: Value = serde_json::from_str(&recording).unwrap();
            assert_ne!(v["metadata"]["game_id"], Value::from(file_id.clone()));
        }
        let (a, _a) = peer(&mut host);
        join(&mut host, a, 0);
        for step in 0..4 {
            host.tick_turn_timer(f64::from(step) * 31_000.0);
        }
        assert_eq!(
            host.status(true).turn,
            1,
            "the timer waits for seat 1's first join"
        );
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(
            host.status(true).turn,
            1,
            "the host's Ready waits for seat 1 too"
        );
        // A guest who never comes: the host removes the open seat, and the turn goes on.
        let mut no_show = Host::new(Some(&file), 5).unwrap();
        no_show.open_guest_seats();
        let (h, _h) = peer(&mut no_show);
        join(&mut no_show, h, 0);
        no_show.message(h, ready(&no_show, true)).unwrap();
        assert_eq!(no_show.status(true).turn, 1);
        no_show
            .message(h, ClientMessage::GameRemove { seat: 1 })
            .unwrap();
        assert_eq!(no_show.status(true).turn, 2);
        let (b, _b) = peer(&mut host);
        join(&mut host, b, 1);
        host.message(b, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
    }

    /// Orders or Ready sent for a turn that resolved before the host read them (a turn timer, a
    /// teammate's Ready) are dropped quietly: the guest already has the new turn's view, and an
    /// error would stay on its screen through the new turn.
    #[test]
    fn a_frame_for_a_turn_that_has_resolved_is_dropped_without_an_error() {
        let decode = |v: Value| serde_json::from_value::<ClientMessage>(v).unwrap();
        let mut host = two_seat_host();
        let (a, a_messages) = peer(&mut host);
        join(&mut host, a, 0);
        let (b, _b) = peer(&mut host);
        join(&mut host, b, 1);
        let stale_ready = ready(&host, true);
        let game_id = host.game.as_ref().unwrap().id.clone();
        host.message(a, ready(&host, true)).unwrap();
        host.message(b, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        drain(&a_messages);
        host.message(
            a,
            decode(
                serde_json::json!({"type": "orders", "game_id": game_id, "turn": 1, "orders": []}),
            ),
        )
        .unwrap();
        host.message(a, stale_ready).unwrap();
        assert!(drain(&a_messages).iter().all(|m| m["type"] != "error"));
        assert_eq!(host.status(true).turn, 2);
        // A frame for another game, or for a turn not yet reached, is still refused.
        let ahead =
            serde_json::json!({"type": "orders", "game_id": game_id, "turn": 3, "orders": []});
        assert!(host.message(a, decode(ahead)).is_err());
        let other =
            serde_json::json!({"type": "orders", "game_id": "other", "turn": 2, "orders": []});
        assert!(host.message(a, decode(other)).is_err());
    }

    fn two_seat_host() -> Host {
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(GameSetup::standard(7, [Faction::India, Faction::Byzantium]))
            .unwrap();
        host
    }

    fn join_as(host: &mut Host, id: ConnectionId, seat: usize, name: &str) {
        let s = &mut host.game.as_mut().unwrap().seats[seat];
        let token = match s.token() {
            Some(token) => token.to_owned(),
            None => {
                let token = credentials::token().unwrap();
                let ever_joined = s.ever_joined();
                s.state = SeatState::Reserved {
                    token: token.clone(),
                    ever_joined,
                };
                token
            }
        };
        host.message(
            id,
            ClientMessage::Join {
                seat,
                name: name.into(),
                token,
            },
        )
        .unwrap();
    }

    #[test]
    fn only_the_host_continues_a_won_game_and_every_seat_resumes() {
        let mut host = two_seat_host();
        let (h, hr) = peer(&mut host);
        let (g, gr) = guest(&mut host);
        join_as(&mut host, h, 0, "Host");
        join_as(&mut host, g, 1, "Guest");
        let game_id = host.game.as_ref().unwrap().id.clone();
        let continue_msg = |id: &str| ClientMessage::ContinueAfterVictory {
            game_id: id.to_string(),
        };
        // Not finished yet: nothing to continue.
        assert!(host.message(h, continue_msg(&game_id)).is_err());
        // The guest's seat wins.
        {
            let state = &mut host.game.as_mut().unwrap().session.state;
            let guest_team = state.team_of(state.players[1].id);
            state.finished = true;
            state.winner = Some(guest_team);
        }
        host.take_save();
        drain(&hr);
        drain(&gr);
        assert!(
            host.message(g, continue_msg(&game_id)).is_err(),
            "guests cannot"
        );
        assert!(
            host.message(h, continue_msg("other")).is_err(),
            "stale game id"
        );
        assert!(
            !host
                .game
                .as_ref()
                .unwrap()
                .session
                .state
                .continued_after_victory
        );

        host.message(h, continue_msg(&game_id)).unwrap();
        let state = &host.game.as_ref().unwrap().session.state;
        assert!(state.continued_after_victory && !state.finished);
        let save = host.take_save().expect("a fresh checkpoint");
        assert!(save.contains("\"continued_after_victory\":true"));
        for receiver in [&hr, &gr] {
            let views: Vec<_> = drain(receiver)
                .into_iter()
                .filter(|m| m["type"] == "view")
                .collect();
            assert_eq!(views.len(), 1);
            assert_eq!(views[0]["view"]["finished"], false);
            assert_eq!(views[0]["view"]["continued_after_victory"], true);
        }
        // A repeat (double click, resent frame) changes nothing.
        host.message(h, continue_msg(&game_id)).unwrap();
        assert!(host.take_save().is_none());
        assert!(drain(&gr).iter().all(|m| m["type"] != "view"));
        // Play goes on: both seats ready resolves the next turn.
        let turn = host.game.as_ref().unwrap().session.state.turn;
        host.message(h, ready(&host, true)).unwrap();
        host.message(g, ready(&host, true)).unwrap();
        assert_eq!(host.game.as_ref().unwrap().session.state.turn, turn + 1);
    }

    #[test]
    fn only_the_host_ends_the_game_and_every_seat_gets_the_report() {
        let mut host = two_seat_host();
        let (h, hr) = peer(&mut host);
        let (g, gr) = guest(&mut host);
        join_as(&mut host, h, 0, "Host");
        join_as(&mut host, g, 1, "Guest");
        host.message(h, ready(&host, true)).unwrap();
        host.message(g, ready(&host, true)).unwrap();
        let game_id = host.game.as_ref().unwrap().id.clone();
        let end = |id: &str| ClientMessage::EndGame { game_id: id.into() };
        assert!(host.message(g, end(&game_id)).is_err(), "guests cannot");
        assert!(host.message(h, end("other")).is_err(), "stale game id");
        assert!(!host.game.as_ref().unwrap().session.state.finished);
        host.take_save();
        drain(&hr);
        drain(&gr);

        host.message(h, end(&game_id)).unwrap();
        assert!(host.take_save().is_some(), "a fresh checkpoint");
        for receiver in [&hr, &gr] {
            let view = last_of_type(&drain(receiver), "view");
            assert_eq!(view["view"]["finished"], true);
            assert_eq!(view["view"]["ended_early"], true);
            assert!(view["view"]["history"]["empires"].is_array());
        }
        // A repeat (double click, resent frame) changes nothing.
        host.message(h, end(&game_id)).unwrap();
        assert!(host.take_save().is_none());
        assert!(drain(&gr).iter().all(|m| m["type"] != "view"));
    }

    #[test]
    fn a_game_an_ai_won_cannot_continue() {
        let mut host = two_seat_host();
        let (h, _hr) = peer(&mut host);
        join_as(&mut host, h, 0, "Host");
        let game_id = host.game.as_ref().unwrap().id.clone();
        {
            let state = &mut host.game.as_mut().unwrap().session.state;
            let ai = state.players.iter().find(|p| !p.is_human).unwrap().id;
            state.finished = true;
            state.winner = Some(state.team_of(ai));
        }
        let refused = host
            .message(h, ClientMessage::ContinueAfterVictory { game_id })
            .unwrap_err();
        assert!(refused.contains("living victor"), "{refused}");
        assert!(host.game.as_ref().unwrap().session.state.finished);
    }

    /// Three human seats: 0 and 1 are teammates, 2 plays for itself. All three are joined.
    fn ping_host() -> (Host, [(ConnectionId, outbox::Receiver); 3]) {
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        for p in setup.players.iter_mut().take(3) {
            p.is_human = true;
        }
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        let peers = [0, 1, 2].map(|seat| {
            let (id, receiver) = peer(&mut host);
            join_as(&mut host, id, seat, &format!("P{seat}"));
            (id, receiver)
        });
        (host, peers)
    }

    fn pings(receiver: &outbox::Receiver) -> Vec<Value> {
        drain(receiver)
            .into_iter()
            .filter(|m| m["type"] == "map_ping")
            .collect()
    }

    fn ping_at(q: i32, r: i32) -> ClientMessage {
        ClientMessage::MapPing {
            hex: legatum_core::Hex { q, r },
        }
    }

    #[test]
    fn a_map_ping_reaches_the_teammate_only_and_is_never_stored() {
        let (mut host, [(a, ra), (_b, rb), (_c, rc)]) = ping_host();
        let hash = host.game.as_ref().unwrap().session.state.hash();
        let save = host.game.as_ref().unwrap().session.save_json();
        host.message(a, ping_at(3, 4)).unwrap();
        let got = pings(&rb);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["from"], 0);
        assert_eq!(got[0]["hex"], serde_json::json!({"q": 3, "r": 4}));
        assert_eq!(got[0]["turn"], 1);
        assert!(pings(&ra).is_empty(), "the sender is not echoed");
        assert!(pings(&rc).is_empty(), "another team never sees it");
        let game = host.game.as_ref().unwrap();
        assert_eq!(game.session.state.hash(), hash);
        assert_eq!(game.session.save_json(), save);
    }

    #[test]
    fn the_welcome_says_the_host_relays_map_pings() {
        let mut host = two_seat_host();
        let (a, receiver) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        let welcome = drain(&receiver)
            .into_iter()
            .find(|m| m["type"] == "welcome")
            .unwrap();
        assert_eq!(welcome["map_pings"], true);
    }

    #[test]
    fn a_deal_quote_answers_with_the_local_engine_quote_and_changes_nothing() {
        use legatum_core::{TeamId, diplomacy::TreatyKind};
        let mut host = two_seat_host();
        let game = host.game.as_mut().unwrap();
        let ai = PlayerId(2);
        let team = game.session.state.team_of(ai);
        game.session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), team);
        let (a, receiver) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        let welcome = drain(&receiver)
            .into_iter()
            .find(|m| m["type"] == "welcome")
            .unwrap();
        assert_eq!(welcome["deal_quotes"], true);
        assert_eq!(welcome["deal_quote_trade"], true);
        assert_eq!(welcome["deal_quote_teammates"], true);
        let (hash, save) = {
            let game = host.game.as_ref().unwrap();
            (game.session.state.hash(), game.session.save_json())
        };
        for kind in [
            TreatyKind::Peace,
            TreatyKind::Alliance,
            TreatyKind::OpenBorders,
        ] {
            host.message(
                a,
                ClientMessage::DealQuote {
                    req_id: serde_json::json!(7),
                    to: ai,
                    kind,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: vec![],
                },
            )
            .unwrap();
            let got: Vec<Value> = drain(&receiver)
                .into_iter()
                .filter(|m| m["type"] == "deal_quote")
                .collect();
            assert_eq!(got.len(), 1);
            assert_eq!(got[0]["req_id"], 7);
            let game = host.game.as_ref().unwrap();
            let local =
                crate::suggest_deal_with_resources(&game.session, PlayerId(0), ai, kind, 0, &[], 0);
            assert_eq!(got[0]["quote"], serde_json::to_value(&local).unwrap());
        }
        let game = host.game.as_ref().unwrap();
        assert_eq!(game.session.state.hash(), hash);
        assert_eq!(game.session.save_json(), save);
    }

    #[test]
    fn deal_quotes_use_the_requesting_seats_contact_and_ai_representative() {
        use legatum_core::{PlayerView, TeamId, diplomacy::TreatyKind};

        struct Quote;
        impl legatum_ai::Brain for Quote {
            fn plan(&mut self, _: &PlayerView) -> Vec<Order> {
                Vec::new()
            }

            fn suggest_deal_gold_with_food(
                &self,
                view: &PlayerView,
                from: TeamId,
                _: TreatyKind,
                gold_per_turn: i32,
                _: &[legatum_core::diplomacy::ResourceTerm],
                food_per_turn: i32,
                _: i32,
                _: i32,
            ) -> legatum_ai::DealSuggestion {
                legatum_ai::DealSuggestion::Accepted {
                    gold: 100 * i32::from(view.me.0)
                        + 10 * i32::from(from.0)
                        + gold_per_turn
                        + food_per_turn,
                    affordable: true,
                }
            }
        }

        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        setup.deals = true;
        setup.players[1].team = TeamId(6);
        setup.players[3].team = TeamId(1);
        setup.players[4].team = TeamId(0);
        setup.players.pop();
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        let game = host.game.as_mut().unwrap();
        let diplomacy = game.session.state.diplomacy.as_mut().unwrap();
        diplomacy.contacts.as_mut().unwrap().clear();
        diplomacy.meet(TeamId(6), TeamId(0));
        diplomacy.meet(TeamId(6), TeamId(1));
        crate::tests::connect_trade_partners(&mut game.session.state);
        // Also connect the second AI teammate (Player 3) to Player 1 by road and explore it so
        // Player 3 can legally price food/GPT terms too.
        let hub3 = game
            .session
            .state
            .cities_of(PlayerId(3))
            .next()
            .unwrap()
            .pos;
        let p1_city = game
            .session
            .state
            .cities_of(PlayerId(1))
            .next()
            .unwrap()
            .pos;
        legatum_core::roads::connect(&mut game.session.state.map, hub3, &[p1_city]);
        for p in &mut game.session.state.players {
            for i in 0..p.explored.len() {
                if game.session.state.map.tiles[i].is_road() {
                    p.explored.set(i);
                }
            }
        }
        // Ensure Player 1 (Grace) has enough spare GPT to legally offer 3 GPT on an Alliance.
        if let Some(city) = game
            .session
            .state
            .cities
            .values_mut()
            .find(|c| c.owner == PlayerId(1))
        {
            city.buildings.insert(legatum_core::BuildingKind::Market);
        }
        for id in [2, 3, 4] {
            game.session.replace_brain(PlayerId(id), Box::new(Quote));
        }

        let (local, local_messages) = peer(&mut host);
        let (sender, guest_messages) = outbox::channel();
        let guest = host.connect(sender, false).unwrap();
        join_as(&mut host, local, 0, "Ada");
        join_as(&mut host, guest, 1, "Grace");
        drain(&local_messages);
        drain(&guest_messages);

        let ask = |host: &mut Host, connection, inbox: &outbox::Receiver, to| {
            host.message(
                connection,
                ClientMessage::DealQuote {
                    req_id: serde_json::json!(9),
                    to: PlayerId(to),
                    kind: TreatyKind::Alliance,
                    gold_per_turn: 3,
                    food_per_turn: 1,
                    resources: vec![],
                },
            )
            .unwrap();
            let answer = drain(inbox)
                .into_iter()
                .find(|m| m["type"] == "deal_quote")
                .unwrap();
            assert_eq!(answer["req_id"], 9);
            answer["quote"].clone()
        };
        assert_eq!(
            ask(&mut host, guest, &guest_messages, 2),
            serde_json::json!({"acceptable": true, "gold": 264, "affordable": true}),
            "first living AI teammate"
        );
        assert_eq!(
            ask(&mut host, guest, &guest_messages, 3),
            serde_json::json!({"acceptable": true, "gold": 364, "affordable": true}),
            "second living AI teammate on met AI-only team"
        );
        let refused = serde_json::json!({"acceptable": false, "gold": 0, "affordable": false});
        assert_eq!(
            ask(&mut host, local, &local_messages, 2),
            refused,
            "unmet by caller"
        );
        assert_eq!(
            ask(&mut host, local, &local_messages, 3),
            refused,
            "second AI teammate unmet by caller"
        );
        for (target, reason) in [
            (0, "human"),
            (1, "own human seat"),
            (4, "mixed team"),
            (200, "unknown"),
        ] {
            assert_eq!(
                ask(&mut host, guest, &guest_messages, target),
                refused,
                "{reason}"
            );
        }
        // Eliminating the second AI teammate must reject quotes targeting it while keeping the
        // surviving AI teammate quotable.
        host.game
            .as_mut()
            .unwrap()
            .session
            .state
            .player_mut(PlayerId(3))
            .alive = false;
        assert_eq!(
            ask(&mut host, guest, &guest_messages, 3),
            refused,
            "dead AI teammate"
        );
        assert_eq!(
            ask(&mut host, guest, &guest_messages, 2),
            serde_json::json!({"acceptable": true, "gold": 264, "affordable": true}),
            "surviving AI teammate remains quotable"
        );
        // Eliminating the requesting player rejects all deal quotes.
        host.game
            .as_mut()
            .unwrap()
            .session
            .state
            .player_mut(PlayerId(1))
            .alive = false;
        assert_eq!(
            ask(&mut host, guest, &guest_messages, 2),
            refused,
            "eliminated requester"
        );
    }

    #[test]
    fn deal_quote_prices_second_ai_teammate_holding_strategic_resource_and_rejects_away_stand_in() {
        use legatum_core::{
            PlayerView, TeamId, TechId,
            diplomacy::{ResourceTerm, TreatyKind},
            industry::SupplyKind,
        };

        struct ResourceQuote;
        impl legatum_ai::Brain for ResourceQuote {
            fn plan(&mut self, _: &PlayerView) -> Vec<Order> {
                Vec::new()
            }

            fn suggest_deal_gold_with_food(
                &self,
                view: &PlayerView,
                _: TeamId,
                kind: TreatyKind,
                _: i32,
                resources: &[ResourceTerm],
                _: i32,
                _: i32,
                _: i32,
            ) -> legatum_ai::DealSuggestion {
                assert_eq!(kind, TreatyKind::Trade);
                let qty = resources.first().map_or(0, |r| r.amount.abs());
                legatum_ai::DealSuggestion::Accepted {
                    gold: 100 * i32::from(view.me.0) + qty,
                    affordable: true,
                }
            }
        }

        let mut setup = GameSetup::standard(11, [Faction::India, Faction::Byzantium]);
        setup.deals = true;
        // Two human seats on Team 0 (0, 1) and two AI teammates on Team 1 (2, 3).
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(0);
        setup.players[2].team = TeamId(1);
        setup.players[3].team = TeamId(1);
        setup.players.truncate(4);
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        {
            let game = host.game.as_mut().unwrap();
            let diplomacy = game.session.state.diplomacy.as_mut().unwrap();
            diplomacy.meet(TeamId(0), TeamId(1));
            // Give Iron technology to everyone and put Iron stockpile ONLY on the second AI seat (Player 3).
            for id in 0..4u8 {
                game.session
                    .state
                    .player_mut(PlayerId(id))
                    .techs
                    .insert(TechId::IronWorking);
            }
            game.session
                .state
                .player_mut(PlayerId(3))
                .stock
                .insert(SupplyKind::Iron, 40);
            // Connect Player 1 (guest) by road ONLY to Player 3 (second AI teammate).
            let p1_city = game
                .session
                .state
                .cities_of(PlayerId(1))
                .next()
                .unwrap()
                .pos;
            let p3_city = game
                .session
                .state
                .cities_of(PlayerId(3))
                .next()
                .unwrap()
                .pos;
            legatum_core::roads::connect(&mut game.session.state.map, p3_city, &[p1_city]);
            for p in &mut game.session.state.players {
                for i in 0..p.explored.len() {
                    if game.session.state.map.tiles[i].is_road() {
                        p.explored.set(i);
                    }
                }
            }
            for id in [2, 3] {
                game.session
                    .replace_brain(PlayerId(id), Box::new(ResourceQuote));
            }
        }

        let (local, _local_messages) = peer(&mut host);
        let (sender, guest_messages) = outbox::channel();
        let guest = host.connect(sender, false).unwrap();
        join_as(&mut host, local, 0, "Ada");
        join_as(&mut host, guest, 1, "Grace");
        drain(&guest_messages);

        // Disconnect seat 0 so a stand-in AI can cover it while away; it must still be rejected.
        host.disconnect(local);
        let _ = host
            .game
            .as_mut()
            .unwrap()
            .session
            .stand_in_orders(PlayerId(0));

        host.message(
            guest,
            ClientMessage::DealQuote {
                req_id: serde_json::json!(12),
                to: PlayerId(3),
                kind: TreatyKind::Trade,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -10,
                }],
            },
        )
        .unwrap();
        let quote = drain(&guest_messages)
            .into_iter()
            .find(|m| m["type"] == "deal_quote")
            .unwrap();
        assert_eq!(quote["req_id"], 12);
        assert_eq!(
            quote["quote"],
            serde_json::json!({"acceptable": true, "gold": 310, "affordable": true})
        );

        // Away human seat with an active stand-in AI must still be rejected with an ordinary refusal.
        host.message(
            guest,
            ClientMessage::DealQuote {
                req_id: serde_json::json!(13),
                to: PlayerId(0),
                kind: TreatyKind::Trade,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -10,
                }],
            },
        )
        .unwrap();
        let refused = drain(&guest_messages)
            .into_iter()
            .find(|m| m["type"] == "deal_quote")
            .unwrap();
        assert_eq!(refused["req_id"], 13);
        assert_eq!(
            refused["quote"],
            serde_json::json!({"acceptable": false, "gold": 0, "affordable": false})
        );
    }

    #[test]
    fn a_map_ping_off_the_map_is_refused_and_a_seat_has_a_turn_budget() {
        let (mut host, [(a, _ra), (_b, rb), (_c, _rc)]) = ping_host();
        assert!(host.message(a, ping_at(-5, -5)).is_err());
        assert!(host.message(a, ping_at(10_000, 3)).is_err());
        assert!(pings(&rb).is_empty());
        for i in 0..MAX_PINGS_PER_TURN + 10 {
            host.message(a, ping_at(2, (i % 5) as i32)).unwrap();
            // Draining keeps the receiver's own pending limit out of the way.
            if i % 4 == 3 {
                let _ = rb.drain();
            }
        }
        let _ = rb.drain();
        // After the budget a further ping is dropped, not an error and not delivered.
        host.message(a, ping_at(2, 2)).unwrap();
        assert!(pings(&rb).is_empty());
        // A new planning turn restores the budget.
        for id in [0usize, 1, 2] {
            host.game.as_mut().unwrap().seats[id].set_ready(true);
        }
        host.resolve_if_ready();
        host.message(a, ping_at(2, 2)).unwrap();
        assert_eq!(pings(&rb).len(), 1);
    }

    #[test]
    fn a_connection_without_a_seat_cannot_ping() {
        let (mut host, _peers) = ping_host();
        let (stranger, _r) = peer(&mut host);
        assert!(host.message(stranger, ping_at(2, 2)).is_err());
    }

    #[test]
    fn a_repeat_join_on_the_same_connection_is_answered_with_nothing_but_a_new_connection_still_joins()
     {
        let mut host = two_seat_host();
        let (a, receiver) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        assert!(drain(&receiver).iter().any(|m| m["type"] == "view"));
        assert!(host.take_save().is_some());
        for _ in 0..3 {
            join_as(&mut host, a, 0, "Ada");
        }
        let again = drain(&receiver);
        assert!(
            again
                .iter()
                .all(|m| m["type"] != "view" && m["type"] != "welcome")
        );
        assert!(host.take_save().is_none(), "a repeat join must not save");
        // A reconnect on a new connection works as before.
        let (b, receiver_b) = peer(&mut host);
        join_as(&mut host, b, 0, "Ada");
        let joined = drain(&receiver_b);
        assert!(joined.iter().any(|m| m["type"] == "welcome"));
        assert!(joined.iter().any(|m| m["type"] == "view"));
        assert!(
            host.take_save().is_none(),
            "an unchanged name needs no save"
        );
        // A new name on the same connection is still applied.
        join_as(&mut host, b, 0, "Grace");
        assert_eq!(host.game.as_ref().unwrap().seats[0].name, "Grace");
        assert!(host.take_save().is_some());
    }

    #[test]
    fn rejoin_recovers_only_the_latest_report_for_the_same_credential() {
        let mut host = two_seat_host();
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        join_as(&mut host, b, 1, "Bo");
        assert!(
            last_of_type(&drain(&rb), "welcome")
                .get("last_turn")
                .is_none()
        );
        host.disconnect(b);
        for _ in 0..2 {
            let m = ready(&host, true);
            host.message(a, m).unwrap();
        }
        let live = last_of_type(&drain(&ra), "turn");
        let (b, rb) = peer(&mut host);
        join_as(&mut host, b, 1, "Bo");
        let frames = drain(&rb);
        let report = &last_of_type(&frames, "welcome")["last_turn"];
        assert_eq!(report["turn"], 3);
        assert_eq!(
            report["turn"],
            last_of_type(&frames, "view")["view"]["turn"]
        );
        assert_eq!(report["hash"], live["hash"]);
        assert!(!report["events"].as_array().unwrap().is_empty());

        // Reload after an ordinary connected turn restores exactly the live payload.
        for id in [a, b] {
            let m = ready(&host, true);
            host.message(id, m).unwrap();
        }
        let mut live = last_of_type(&drain(&rb), "turn");
        live.as_object_mut().unwrap().remove("type");
        host.disconnect(b);
        let (b, rb) = peer(&mut host);
        join_as(&mut host, b, 1, "Bo");
        assert_eq!(last_of_type(&drain(&rb), "welcome")["last_turn"], live);
        host.disconnect(b);
        host.game.as_mut().unwrap().seats[1].release().unwrap();
        let (b, rb) = peer(&mut host);
        join_as(&mut host, b, 1, "New");
        assert!(
            last_of_type(&drain(&rb), "welcome")
                .get("last_turn")
                .is_none()
        );
    }

    #[test]
    fn the_stand_in_plans_only_while_the_player_is_away() {
        let mut host = two_seat_host();
        let (a, _ra) = peer(&mut host);
        let (b, _rb) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        join_as(&mut host, b, 1, "Bo");
        let away = PlayerId(1);
        let resolved =
            |host: &Host| host.game.as_ref().unwrap().session.last_orders()[&away].clone();
        host.disconnect(b);
        for _ in 0..3 {
            let m = ready(&host, true);
            host.message(a, m).unwrap();
            assert!(
                !resolved(&host).is_empty(),
                "Normal gave the away seat orders"
            );
        }
        assert!(host.game.as_ref().unwrap().seats[1].orders.is_empty());
        fn session(host: &Host) -> &Session {
            &host.game.as_ref().unwrap().session
        }
        assert!(session(&host).has_stand_in(away));
        let (b, _rb) = peer(&mut host);
        join_as(&mut host, b, 1, "Bo");
        assert!(!session(&host).has_stand_in(away));
        for id in [a, b] {
            let m = ready(&host, true);
            host.message(id, m).unwrap();
        }
        assert_eq!(host.game.as_ref().unwrap().session.state.turn, 5);
        assert!(
            resolved(&host).is_empty(),
            "back in the seat, the player's empty turn is the player's own"
        );
        // The recording marks the three turns Normal played, and only those.
        let marked: Vec<(u32, Vec<u8>)> = session(&host)
            .history
            .as_ref()
            .unwrap()
            .stand_ins
            .iter()
            .map(|s| (s.turn, s.seats.clone()))
            .collect();
        assert_eq!(marked, [(1, vec![1]), (2, vec![1]), (3, vec![1])]);
        session(&host).history.as_ref().unwrap().validate().unwrap();
        // Removing an away player drops the brain too.
        host.disconnect(b);
        let m = ready(&host, true);
        host.message(a, m).unwrap();
        assert!(session(&host).has_stand_in(away));
        host.message(a, ClientMessage::GameRemove { seat: 1 })
            .unwrap();
        assert!(!session(&host).has_stand_in(away));
    }

    #[test]
    fn guest_names_are_cleaned_the_same_in_the_seat_history_and_staging() {
        assert_eq!(
            clean_name("  Ada \u{202E}Lovelace\u{200B}\n\t Byron "),
            "Ada Lovelace Byron"
        );
        assert_eq!(clean_name("\u{FEFF}\u{AD}\u{2066}\u{61C}"), "");
        assert_eq!(clean_name(&"é".repeat(500)).chars().count(), 80);
        let mut host = two_seat_host();
        let (a, _a) = peer(&mut host);
        let dirty = format!("\u{202E}  Eve\u{200B}   Hacker  {}", "x".repeat(70_000));
        join_as(&mut host, a, 0, &dirty);
        let game = host.game.as_ref().unwrap();
        let history = game.session.history.as_ref().unwrap();
        assert_eq!(game.seats[0].name, history.metadata.seats[0].name);
        assert_eq!(game.seats[0].name.chars().count(), 80);
        assert!(game.seats[0].name.starts_with("Eve Hacker xxx"));
        // A name that cleans to nothing keeps the seat's name.
        join_as(&mut host, a, 0, "\u{200B}\u{202E}");
        assert_eq!(
            host.game.as_ref().unwrap().seats[0].name.chars().count(),
            80
        );
        // Staging uses the same cleaning and its own empty-name fallback.
        let mut room = Room::new("names".into(), room_config());
        assert!(
            room.take(7, false, 1, "\u{200B}  Zed\u{202E} ", None)
                .is_ok()
        );
        assert_eq!(room.state(false).occupants[1].as_ref().unwrap().name, "Zed");
        room.update(7, Some("\u{200B}".into()), None);
        assert_eq!(
            room.state(false).occupants[1].as_ref().unwrap().name,
            "Player"
        );
    }

    #[test]
    fn staged_orders_are_capped_per_turn_and_validation_errors_are_capped() {
        let mut host = two_seat_host();
        let (a, receiver) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        drain(&receiver);
        let game_id = host.game.as_ref().unwrap().id.clone();
        let turn = host.game.as_ref().unwrap().session.state.turn;
        let bogus = |n: usize| {
            let orders: Vec<Value> = (0..n)
                .map(|_| serde_json::json!({"type": "DisbandUnit", "unit": 4_000_000}))
                .collect();
            serde_json::from_value::<ClientMessage>(serde_json::json!({
                "type": "orders", "game_id": game_id, "turn": turn, "orders": orders
            }))
            .unwrap()
        };
        host.message(a, bogus(MAX_STAGED_ORDERS + 1)).unwrap();
        let reply = drain(&receiver);
        let validation = reply.iter().find(|m| m["type"] == "validation").unwrap();
        assert_eq!(validation["errors"].as_array().unwrap().len(), 1);
        assert!(host.game.as_ref().unwrap().seats[0].orders.is_empty());
        // Within the limit the orders are kept as before, with the error list capped.
        host.message(a, bogus(500)).unwrap();
        let reply = drain(&receiver);
        let validation = reply.iter().find(|m| m["type"] == "validation").unwrap();
        assert_eq!(
            validation["errors"].as_array().unwrap().len(),
            MAX_VALIDATION_ERRORS
        );
        assert_eq!(host.game.as_ref().unwrap().seats[0].orders.len(), 500);
    }

    #[test]
    fn orders_and_ready_require_the_current_game_and_planning_turn() {
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(GameSetup::standard(7, [Faction::India, Faction::Byzantium]))
            .unwrap();
        let (a, _a_messages) = peer(&mut host);
        let (b, _b_messages) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        let game_id = host.game.as_ref().unwrap().id.clone();
        let unit = host
            .game
            .as_ref()
            .unwrap()
            .session
            .state
            .units_of(PlayerId(0))
            .next()
            .unwrap()
            .id;
        let decode = |v: Value| serde_json::from_value::<ClientMessage>(v).unwrap();
        for connection in [a, b] {
            host.message(connection, decode(serde_json::json!({"type": "ready", "game_id": game_id, "turn": 1, "ready": true}))).unwrap();
        }
        assert_eq!(host.status(true).turn, 2);
        let pending = vec![Order::SkipUnit { unit }];
        host.message(a, decode(serde_json::json!({"type": "orders", "game_id": game_id, "turn": 2, "orders": pending}))).unwrap();
        host.message(a, ready(&host, true)).unwrap();
        let saved = host.save_game().unwrap();
        for (game, turn) in [(&game_id, 1), (&game_id, 3), (&"other-game".to_string(), 2)] {
            for frame in [
                serde_json::json!({"type": "orders", "game_id": game, "turn": turn, "orders": [{"type": "DisbandUnit", "unit": unit}]}),
                serde_json::json!({"type": "ready", "game_id": game, "turn": turn, "ready": true}),
                serde_json::json!({"type": "ready", "game_id": game, "turn": turn, "ready": false}),
            ] {
                // A past turn's frame is dropped quietly; another game's or a later turn's is
                // refused. Neither changes anything.
                let result = host.message(a, decode(frame));
                if *game == game_id && turn < 2 {
                    assert!(result.is_ok(), "past turn's frame is dropped quietly");
                } else {
                    assert!(result.is_err(), "accepted wrong game/turn");
                }
                assert_eq!(host.game.as_ref().unwrap().seats[0].orders, pending);
                assert!(host.status(true).seats[0].ready);
                assert_eq!(host.save_game().unwrap(), saved);
            }
        }
        for frame in [
            serde_json::json!({"type": "orders", "orders": []}),
            serde_json::json!({"type": "ready", "ready": true}),
            serde_json::json!({"type": "ready", "game_id": game_id, "ready": true}),
            serde_json::json!({"type": "ready", "turn": 2, "ready": true}),
        ] {
            assert!(serde_json::from_value::<ClientMessage>(frame).is_err());
        }
        host.message(a, decode(serde_json::json!({"type": "orders", "game_id": game_id, "turn": 2, "orders": [{"type": "SkipUnit", "unit": unit}]}))).unwrap();
        assert_eq!(host.status(true).seats[0].orders, 1);
    }

    #[test]
    fn stale_connection_cannot_submit_or_disconnect_replacement_and_save_resumes_identically() {
        let setup = GameSetup::standard(u64::MAX - 7, [Faction::India, Faction::Byzantium]);
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup.clone()).unwrap();
        let (a, a_messages) = peer(&mut host);
        join(&mut host, a, 0);
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 1, "seat 1 has never joined");
        let (b, _b_messages) = peer(&mut host);
        join(&mut host, b, 1);
        let (replacement, messages) = peer(&mut host);
        join(&mut host, replacement, 0);
        let displaced = a_messages.drain();
        assert!(displaced.closed);
        assert_eq!(
            serde_json::from_str::<Value>(&displaced.texts[0]).unwrap(),
            serde_json::json!({
                "type": "error",
                "code": "seat_taken",
                "message": "Your seat was claimed by another connection."
            })
        );
        assert!(host.message(a, ready(&host, true)).is_err());
        host.disconnect(a);
        assert!(host.status(true).seats[0].connected);
        assert!(!host.status(true).seats[0].ready);
        host.message(b, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 1);
        host.message(replacement, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        let mut native = Session::new(&setup, |_| BrainKind::Scripted);
        let orders = native.ai_orders();
        native.step(&orders);
        assert_eq!(
            json::parse_state(&host.save_game().unwrap()).unwrap(),
            native.state
        );
        let written = drain(&messages);
        let at = written
            .iter()
            .position(|m| m["type"] == "turn")
            .expect("a turn report");
        assert_eq!(written[at]["turn"], 2);
        // The turn report carries a masked value, never the state hash itself.
        let sent: u64 = written[at]["hash"].as_str().unwrap().parse().unwrap();
        assert_ne!(sent, native.state.hash());
        assert_eq!(written[at + 1]["type"], "view");
        assert_eq!(written[at + 1]["view"]["me"], 0);
        assert_eq!(written[at + 1]["view"]["turn"], 2);
        let save = host.take_save().unwrap();
        assert_eq!(save, host.save_game().unwrap());
        let mut restored = Host::new(Some(&save), 5).unwrap();
        assert_eq!(restored.save_game().unwrap(), save);
        let (a, _a_messages) = peer(&mut restored);
        let (b, _b_messages) = peer(&mut restored);
        join(&mut restored, a, 0);
        join(&mut restored, b, 1);
        restored.message(a, ready(&restored, true)).unwrap();
        // Both stay connected: a seat left empty would be played by the Normal stand-in.
        restored.message(b, ready(&restored, true)).unwrap();
        assert_eq!(restored.status(true).turn, 3);
        let orders = native.ai_orders();
        native.step(&orders);
        assert_eq!(
            json::parse_state(&restored.save_game().unwrap()).unwrap(),
            native.state
        );
    }

    // ---- join code, one seat per connection, remove player ----

    fn guest(host: &mut Host) -> (ConnectionId, outbox::Receiver) {
        let (sender, receiver) = outbox::channel();
        (host.connect(sender, false).unwrap(), receiver)
    }

    /// Two or three human seats: seat 0 is the host's, the rest are open for guests.
    fn open_game(humans: usize) -> Host {
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        for p in setup.players.iter_mut().take(humans) {
            p.is_human = true;
        }
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        host.game.as_mut().unwrap().seats[0].state = SeatState::Reserved {
            token: credentials::token().unwrap(),
            ever_joined: false,
        };
        host
    }

    #[test]
    fn the_game_list_never_counts_the_hosts_own_seat_as_open() {
        let mut host = open_game(2);
        host.game.as_mut().unwrap().seats[0].state = SeatState::Open { ever_joined: false };
        let (g, _) = guest(&mut host);
        assert!(host.message(g, take(0, None)).is_err());
        assert_eq!(host.summary().open_seats, 1);
        host.message(g, take(1, None)).unwrap();
        assert_eq!(host.summary().open_seats, 0);
    }

    fn take(seat: usize, code: Option<&str>) -> ClientMessage {
        ClientMessage::GameTake {
            seat,
            code: code.map(str::to_owned),
        }
    }

    fn staging_take(seat: usize, token: Option<String>, code: Option<&str>) -> ClientMessage {
        ClientMessage::StagingTake {
            seat,
            name: "Eve".into(),
            token,
            code: code.map(str::to_owned),
        }
    }

    fn error_code(messages: &[Value]) -> Option<String> {
        messages
            .iter()
            .find(|m| m["type"] == "error")
            .and_then(|m| m["code"].as_str().map(str::to_owned))
    }

    fn got_token(messages: &[Value]) -> Option<String> {
        messages
            .iter()
            .find(|m| m["type"] == "seat_token")
            .map(|m| m["token"].as_str().unwrap().to_owned())
    }

    fn staging_token(messages: &[Value]) -> Option<String> {
        messages
            .iter()
            .find(|m| m["type"] == "staging_taken")
            .map(|m| m["token"].as_str().unwrap().to_owned())
    }

    #[test]
    fn a_join_code_must_be_four_to_twelve_letters_or_digits() {
        let mut host = Host::new(None, 5).unwrap();
        for bad in ["abc", "abcdefghijklm", "ab cd", "ab-cd", "héllo1"] {
            assert!(host.set_join_code(Some(bad)).is_err(), "{bad}");
            assert!(host.join_code.is_none());
        }
        host.set_join_code(Some("Wolf42")).unwrap();
        assert_eq!(host.join_code.as_deref(), Some("WOLF42"));
        host.set_join_code(Some("")).unwrap();
        assert!(host.join_code.is_none());
        host.set_join_code(Some("abcd")).unwrap();
        host.set_join_code(None).unwrap();
        assert!(host.join_code.is_none());
    }

    #[test]
    fn a_locked_game_seat_needs_the_right_code_and_an_open_game_needs_none() {
        let mut host = open_game(3);
        host.set_join_code(Some("Wolf42")).unwrap();
        let (a, ra) = guest(&mut host);
        host.message(a, take(1, None)).unwrap();
        assert_eq!(error_code(&drain(&ra)).as_deref(), Some("join_code_needed"));
        host.message(a, take(1, Some("nope99"))).unwrap();
        let wrong = drain(&ra);
        assert_eq!(error_code(&wrong).as_deref(), Some("wrong_join_code"));
        assert_eq!(
            wrong.iter().find(|m| m["type"] == "error").unwrap()["message"],
            "That private code is not right."
        );
        assert!(host.game.as_ref().unwrap().seats[1].token().is_none());
        // A code that is far too long is wrong, not a crash.
        host.message(a, take(1, Some(&"W".repeat(500)))).unwrap();
        assert_eq!(error_code(&drain(&ra)).as_deref(), Some("wrong_join_code"));
        // Not case sensitive.
        host.message(a, take(1, Some("wolf42"))).unwrap();
        assert!(got_token(&drain(&ra)).is_some());
        assert!(host.game.as_ref().unwrap().seats[1].token().is_some());
        // The host's own connection never needs the code.
        let (local, rl) = peer(&mut host);
        host.message(local, take(2, None)).unwrap();
        assert!(got_token(&drain(&rl)).is_some());
        // An open game needs none.
        let mut open = open_game(2);
        let (b, rb) = guest(&mut open);
        open.message(b, take(1, None)).unwrap();
        assert!(got_token(&drain(&rb)).is_some());
    }

    #[test]
    fn a_guest_with_its_seat_credential_rejoins_a_locked_game_without_the_code() {
        let mut host = open_game(2);
        host.set_join_code(Some("Wolf42")).unwrap();
        let (a, ra) = guest(&mut host);
        host.message(a, take(1, Some("WOLF42"))).unwrap();
        let token = got_token(&drain(&ra)).unwrap();
        host.disconnect(a);
        let (b, rb) = guest(&mut host);
        host.message(
            b,
            ClientMessage::Join {
                seat: 1,
                name: "Back".into(),
                token,
            },
        )
        .unwrap();
        let written = drain(&rb);
        assert!(written.iter().any(|m| m["type"] == "welcome"));
        assert!(error_code(&written).is_none());
    }

    #[test]
    fn five_wrong_codes_close_the_connection_in_a_game_and_in_a_room() {
        let mut host = open_game(2);
        host.set_join_code(Some("Wolf42")).unwrap();
        let (a, ra) = guest(&mut host);
        for _ in 0..4 {
            host.message(a, take(1, Some("WRONG1"))).unwrap();
            assert!(host.connections.contains_key(&a));
        }
        host.message(a, take(1, Some("WRONG1"))).unwrap();
        assert!(!host.connections.contains_key(&a), "closed at the fifth");
        let closed = ra.drain();
        assert!(closed.closed);
        assert!(closed.texts[0].contains("too_many_codes"));
        // A missing code is not a strike.
        let (b, _rb) = guest(&mut host);
        for _ in 0..10 {
            host.message(b, take(1, None)).unwrap();
        }
        assert!(host.connections.contains_key(&b));
        // The same in the staging room.
        let mut host = Host::new(None, 5).unwrap();
        host.set_join_code(Some("Wolf42")).unwrap();
        host.configure_staging(room_config()).unwrap();
        let (c, rc) = guest(&mut host);
        for _ in 0..5 {
            host.message(c, staging_take(1, None, Some("nope")))
                .unwrap();
        }
        assert!(!host.connections.contains_key(&c));
        assert!(rc.drain().closed);
        assert!(host.room.as_ref().unwrap().occupants[1].is_none());
    }

    #[test]
    fn reconnecting_does_not_reset_the_games_limit_on_wrong_codes() {
        let mut host = open_game(2);
        host.set_join_code(Some("Wolf42")).unwrap();
        host.set_clock(1_000.0);
        // Two fresh connections use up the game's budget of wrong codes for the minute.
        for _ in 0..2 {
            let (a, _ra) = guest(&mut host);
            for _ in 0..5 {
                host.message(a, take(1, Some("WRONG1"))).unwrap();
            }
            assert!(!host.connections.contains_key(&a));
        }
        // Now even the right code is not checked from a new connection until the minute passes.
        let (b, rb) = guest(&mut host);
        host.message(b, take(1, Some("Wolf42"))).unwrap();
        assert_eq!(error_code(&drain(&rb)).as_deref(), Some("join_code_busy"));
        assert!(host.game.as_ref().unwrap().seats[1].token().is_none());
        host.set_clock(1_000.0 + CODE_WINDOW_MS);
        host.message(b, take(1, Some("Wolf42"))).unwrap();
        assert!(
            error_code(&drain(&rb)).is_none(),
            "the right code works after the wait"
        );
        assert!(host.game.as_ref().unwrap().seats[1].token().is_some());
        // The clock never runs backwards.
        host.set_clock(f64::NAN);
        host.set_clock(0.0);
        assert_eq!(host.code_guard.now, 1_000.0 + CODE_WINDOW_MS);
    }

    #[test]
    fn a_staging_seat_of_a_locked_room_needs_the_code_but_a_rejoin_does_not() {
        let mut host = Host::new(None, 5).unwrap();
        host.set_join_code(Some("Wolf42")).unwrap();
        host.configure_staging(room_config()).unwrap();
        let (a, ra) = guest(&mut host);
        host.message(a, staging_take(1, None, None)).unwrap();
        assert_eq!(error_code(&drain(&ra)).as_deref(), Some("join_code_needed"));
        host.message(a, staging_take(1, None, Some("bad"))).unwrap();
        assert_eq!(error_code(&drain(&ra)).as_deref(), Some("wrong_join_code"));
        host.message(a, staging_take(1, None, Some("Wolf42")))
            .unwrap();
        let token = staging_token(&drain(&ra)).expect("seat taken with the right code");
        host.disconnect(a);
        let (b, rb) = guest(&mut host);
        host.message(b, staging_take(1, Some(token), None)).unwrap();
        assert!(staging_token(&drain(&rb)).is_some());
    }

    #[test]
    fn the_join_code_is_in_no_status_summary_staging_view_save_or_history() {
        let secret = "ZEBRA77Q";
        let mut host = open_game(2);
        host.set_join_code(Some(secret)).unwrap();
        let (a, ra) = guest(&mut host);
        host.message(a, take(1, Some(secret))).unwrap();
        let (l, rl) = peer(&mut host);
        join_as(&mut host, l, 0, "Host");
        host.message(l, ClientMessage::StagingWatch { host: true })
            .unwrap();
        host.configure_staging(room_config()).unwrap();
        let mut everything = vec![
            serde_json::to_string(&host.status(true)).unwrap(),
            serde_json::to_string(&host.status(false)).unwrap(),
            serde_json::to_string(&host.summary()).unwrap(),
            host.save_game().unwrap(),
            host.take_save().unwrap_or_default(),
        ];
        everything.extend(host.take_recordings());
        everything.extend(ra.drain().texts);
        everything.extend(rl.drain().texts);
        assert!(everything.len() > 8);
        for text in &everything {
            assert!(
                !text.to_ascii_uppercase().contains(secret),
                "the join code leaked: {}",
                &text[..text.len().min(120)]
            );
        }
    }

    #[test]
    fn a_remote_connection_holds_one_seat_in_a_game_and_in_a_room() {
        let mut host = open_game(3);
        let (a, ra) = guest(&mut host);
        host.message(a, take(1, None)).unwrap();
        assert!(got_token(&drain(&ra)).is_some());
        assert!(host.message(a, take(2, None)).is_err());
        assert!(host.game.as_ref().unwrap().seats[2].token().is_none());
        // The host's own connection can still do what it did before.
        let (l, rl) = peer(&mut host);
        host.message(l, take(2, None)).unwrap();
        assert!(got_token(&drain(&rl)).is_some());
        // In a room, taking a second seat gives up the first one.
        let mut config = room_config();
        config.seats.push(config.seats[1].clone());
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(config).unwrap();
        let (b, _rb) = guest(&mut host);
        for seat in [1, 2] {
            host.message(b, staging_take(seat, None, None)).unwrap();
        }
        let occupants = &host.room.as_ref().unwrap().occupants;
        assert!(occupants[1].is_none());
        assert_eq!(occupants[2].as_ref().unwrap().connection(), Some(b));
    }

    #[test]
    fn removing_a_player_closes_the_seat_kills_the_credential_and_does_not_block_the_turn() {
        let mut host = open_game(2);
        let (l, rl) = peer(&mut host);
        join_as(&mut host, l, 0, "Host");
        let (g, rg) = guest(&mut host);
        host.message(g, take(1, None)).unwrap();
        let token = got_token(&drain(&rg)).unwrap();
        let join = ClientMessage::Join {
            seat: 1,
            name: "Eve".into(),
            token: token.clone(),
        };
        host.message(g, join).unwrap();
        drain(&rl);
        // A guest cannot remove anyone; the host cannot remove itself.
        assert!(
            host.message(g, ClientMessage::GameRemove { seat: 1 })
                .is_err()
        );
        assert!(
            host.message(g, ClientMessage::GameRemove { seat: 0 })
                .is_err()
        );
        assert!(
            host.message(l, ClientMessage::GameRemove { seat: 0 })
                .is_err()
        );
        assert!(host.game.as_ref().unwrap().seats[1].is_connected());
        host.message(l, ClientMessage::GameRemove { seat: 1 })
            .unwrap();
        assert!(!host.connections.contains_key(&g));
        assert!(rg.drain().closed);
        let seat = &host.game.as_ref().unwrap().seats[1];
        assert!(!seat.is_connected());
        assert!(seat.is_reserved(), "closed, not open");
        assert!(matches!(
            seat.state,
            SeatState::Closed { ever_joined: true }
        ));
        assert!(!seat.matches_token(&token));
        assert_eq!(host.summary().open_seats, 0);
        // The old credential is dead, and the same stranger cannot take the seat again.
        let (g2, rg2) = guest(&mut host);
        let rejoin = ClientMessage::Join {
            seat: 1,
            name: "Eve".into(),
            token,
        };
        host.message(g2, rejoin).unwrap();
        assert_eq!(
            error_code(&drain(&rg2)).as_deref(),
            Some("invalid_seat_credential")
        );
        assert!(host.message(g2, take(1, None)).is_err());
        // The removed seat does not hold up the host's turn.
        let turn = host.status(true).turn;
        host.message(l, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, turn + 1);
        // The host can open it again with the existing control.
        host.message(l, ClientMessage::GameRelease { seat: 1 })
            .unwrap();
        assert!(!host.game.as_ref().unwrap().seats[1].is_reserved());
        assert_eq!(host.summary().open_seats, 1);
    }

    #[test]
    fn removing_a_player_from_a_room_closes_the_seat_until_the_host_opens_it() {
        let mut config = room_config();
        config.seats.push(config.seats[1].clone());
        let mut host = Host::new(None, 5).unwrap();
        host.configure_staging(config).unwrap();
        let (l, rl) = peer(&mut host);
        let (g, rg) = guest(&mut host);
        host.message(g, staging_take(1, None, None)).unwrap();
        let token = staging_token(&drain(&rg)).unwrap();
        drain(&rl);
        // Not by a guest.
        let (other, ro) = guest(&mut host);
        host.message(other, ClientMessage::StagingRemove { seat: 1 })
            .unwrap();
        assert_eq!(error_code(&drain(&ro)).as_deref(), Some("host_only"));
        assert!(host.connections.contains_key(&g));
        // Not an empty seat, not the host's own.
        host.message(l, ClientMessage::StagingRemove { seat: 2 })
            .unwrap();
        host.message(l, ClientMessage::StagingRemove { seat: 0 })
            .unwrap();
        assert_eq!(
            drain(&rl).iter().filter(|m| m["type"] == "error").count(),
            2
        );
        assert!(host.connections.contains_key(&g));
        host.message(l, ClientMessage::StagingRemove { seat: 1 })
            .unwrap();
        assert!(!host.connections.contains_key(&g));
        assert!(rg.drain().closed);
        let room = host.room.as_ref().unwrap();
        let occupant = room.occupants[1].as_ref().expect("seat stays reserved");
        assert!(occupant.connection().is_none());
        assert_eq!(occupant.state, staging::ReservationState::Removed);
        assert!(!room.owns(1, Some(&token)), "the old credential is dead");
        // A stranger cannot take it, with or without the old credential.
        let (g2, rg2) = guest(&mut host);
        for t in [None, Some(token)] {
            host.message(g2, staging_take(1, t, None)).unwrap();
        }
        assert!(staging_token(&drain(&rg2)).is_none());
        // Opening it is the host's existing control.
        host.message(l, ClientMessage::StagingRelease { seat: 1 })
            .unwrap();
        assert!(host.room.as_ref().unwrap().occupants[1].is_none());
    }

    fn all_tiles_visible(view: &Value) -> bool {
        let tiles = view["tiles"].as_array().unwrap();
        !tiles.is_empty()
            && tiles
                .iter()
                .all(|t| t["explored"] == true && t["visible"] == true)
    }

    fn last_of_type(messages: &[Value], ty: &str) -> Value {
        messages
            .iter()
            .rev()
            .find(|m| m["type"] == ty)
            .cloned()
            .unwrap_or_else(|| panic!("expected {ty} message in {messages:?}"))
    }

    fn ffa_two_human_host() -> Host {
        let mut setup = GameSetup::standard(17, [Faction::India, Faction::Byzantium]);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = legatum_core::TeamId(i as u8);
        }
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        host
    }

    fn eliminate_player(host: &mut Host, player: PlayerId) {
        let game = host.game.as_mut().unwrap();
        // Synthetic elimination has no matching recorded archive.
        game.session.history = None;
        game.session.state.player_mut(player).alive = false;
        game.session.state.units.retain(|_, u| u.owner != player);
        game.session.state.cities.retain(|_, c| c.owner != player);
    }

    #[test]
    fn an_eliminated_player_sees_no_scholars_through_others() {
        let mut host = ffa_two_human_host();
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        eliminate_player(&mut host, PlayerId(1));
        for _ in 0..3 {
            host.message(a, ready(&host, true)).unwrap();
        }
        let learner = crate::tests::teach(&mut host.game.as_mut().unwrap().session.state);
        for perspective in [Some(learner), None] {
            host.message(b, ClientMessage::ObserverPerspective { perspective })
                .unwrap();
            let view = last_of_type(&drain(&rb), "view");
            assert_eq!(view["observer"], true);
            assert!(view["view"].get("scholars").is_none());
        }
        drain(&ra);
    }

    #[test]
    fn ffa_elimination_unlocks_full_map_unfiltered_events_and_perspective_switching() {
        let mut host = ffa_two_human_host();
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);

        let initial_b = drain(&rb);
        let welcome_b = last_of_type(&initial_b, "welcome");
        assert_eq!(welcome_b["seat"], 1);
        assert_eq!(welcome_b["observer_perspectives"], true);
        let view_b = last_of_type(&initial_b, "view");
        assert!(view_b.get("observer").is_none());
        assert_eq!(view_b["view"]["me"], 1);
        assert!(!all_tiles_visible(&view_b["view"]));

        // Living seat cannot switch observer perspective.
        assert!(
            host.message(
                b,
                ClientMessage::ObserverPerspective {
                    perspective: Some(PlayerId(0)),
                },
            )
            .is_err()
        );
        drain(&ra);
        drain(&rb);

        // Eliminate seat 1 in FFA: entire team (TeamId(1)) is out.
        eliminate_player(&mut host, PlayerId(1));

        // Seat 0 readies alone: eliminated seat 1 must not block turn resolution in an untimed room.
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2, "eliminated seat must not block");

        let msgs_a = drain(&ra);
        let turn_a = last_of_type(&msgs_a, "turn");
        let msgs_b = drain(&rb);
        let turn_b = last_of_type(&msgs_b, "turn");
        let view_b = last_of_type(&msgs_b, "view");
        assert_eq!(view_b["observer"], true);
        assert!(view_b.get("perspective").is_none());
        // Original nonzero seat identity is preserved (not confused with seat 0).
        assert_eq!(view_b["view"]["me"], 1);
        assert_eq!(view_b["view"]["team"], 1);
        assert!(all_tiles_visible(&view_b["view"]));
        let state = &host.game.as_ref().unwrap().session.state;
        assert_eq!(
            view_b["view"]["units"].as_array().unwrap().len(),
            state.units.len()
        );
        assert_eq!(
            view_b["view"]["cities"].as_array().unwrap().len(),
            state.cities.len()
        );
        // Unfiltered turn events include distant AI movements that living seat 0 cannot see.
        let events_a = turn_a["events"].as_array().unwrap();
        let events_b = turn_b["events"].as_array().unwrap();
        assert!(
            events_b.len() > events_a.len(),
            "eliminated FFA observer should receive unfiltered events ({} vs {})",
            events_b.len(),
            events_a.len()
        );
        let moved_owners_b: std::collections::BTreeSet<u64> = events_b
            .iter()
            .filter(|e| e["type"] == "UnitMoved")
            .filter_map(|e| e["owner"].as_u64())
            .collect();
        assert!(
            moved_owners_b.len() >= 4,
            "unfiltered observer should see movements across distant AI empires, got {moved_owners_b:?}"
        );

        // Invalid perspective player id is rejected.
        assert!(
            host.message(
                b,
                ClientMessage::ObserverPerspective {
                    perspective: Some(PlayerId(99)),
                },
            )
            .is_err()
        );

        // Switch perspective to AI player 2's fogged view -> immediate out-of-turn refresh.
        host.message(
            b,
            ClientMessage::ObserverPerspective {
                perspective: Some(PlayerId(2)),
            },
        )
        .unwrap();
        let switched = last_of_type(&drain(&rb), "view");
        assert_eq!(switched["observer"], true);
        assert_eq!(switched["perspective"], 2);
        assert_eq!(switched["view"]["me"], 2);
        assert!(!all_tiles_visible(&switched["view"]));

        // Next turn while viewing player 2 delivers player 2's fogged view and filtered events
        // (distant AI movements in fog are hidden from player 2).
        host.message(a, ready(&host, true)).unwrap();
        let msgs_b = drain(&rb);
        let turn_b = last_of_type(&msgs_b, "turn");
        let view_b = last_of_type(&msgs_b, "view");
        assert_eq!(view_b["observer"], true);
        assert_eq!(view_b["perspective"], 2);
        assert_eq!(view_b["view"]["me"], 2);
        assert!(!all_tiles_visible(&view_b["view"]));
        let moved_owners_p2: std::collections::BTreeSet<u64> = turn_b["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "UnitMoved")
            .filter_map(|e| e["owner"].as_u64())
            .collect();
        assert!(
            moved_owners_p2.len() < moved_owners_b.len(),
            "empire perspective should filter distant rival movements ({moved_owners_p2:?} vs {moved_owners_b:?})"
        );

        // Switch back to full-map omniscient observer -> restores seat 1 identity and full vision.
        host.message(b, ClientMessage::ObserverPerspective { perspective: None })
            .unwrap();
        let full = last_of_type(&drain(&rb), "view");
        assert_eq!(full["observer"], true);
        assert!(full.get("perspective").is_none());
        assert_eq!(full["view"]["me"], 1);
        assert_eq!(full["view"]["team"], 1);
        assert!(all_tiles_visible(&full["view"]));
    }

    #[test]
    fn team_game_with_surviving_human_teammate_keeps_fog_until_final_teammate_eliminated() {
        // GameSetup::standard puts human seat 0 and human seat 1 together on TeamId(0).
        let mut host = two_seat_host();
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        drain(&ra);
        drain(&rb);

        // Eliminate seat 1 while human teammate seat 0 is still alive.
        eliminate_player(&mut host, PlayerId(1));

        // Anti-ghosting: perspective switching is refused while seat 0 lives.
        assert!(
            host.message(b, ClientMessage::ObserverPerspective { perspective: None })
                .is_err()
        );

        // Out-of-turn teammate diplomacy refresh keeps seat 1 on team fog.
        let game_id = host.game.as_ref().unwrap().id.clone();
        host.message(
            a,
            ClientMessage::Orders {
                game_id,
                turn: 1,
                revision: None,
                orders: vec![Order::DeclareWar {
                    against: legatum_core::TeamId(1),
                    breach: false,
                }],
            },
        )
        .unwrap();
        let refresh_b = last_of_type(&drain(&rb), "view");
        assert!(refresh_b.get("observer").is_none());
        assert_eq!(refresh_b["view"]["me"], 1);
        assert!(!all_tiles_visible(&refresh_b["view"]));

        // Rejoining while teammate seat 0 is alive still delivers team fog.
        host.disconnect(b);
        let (b2, rb2) = peer(&mut host);
        join(&mut host, b2, 1);
        let rejoin_b = last_of_type(&drain(&rb2), "view");
        assert!(rejoin_b.get("observer").is_none());
        assert_eq!(rejoin_b["view"]["me"], 1);
        assert!(!all_tiles_visible(&rejoin_b["view"]));

        // Advancing a turn (seat 0 readies alone) keeps seat 1 on team fog and filtered events.
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        let msgs_b = drain(&rb2);
        let turn_b = last_of_type(&msgs_b, "turn");
        let view_b = last_of_type(&msgs_b, "view");
        assert!(view_b.get("observer").is_none());
        assert!(!all_tiles_visible(&view_b["view"]));
        let fogged_moved_owners: std::collections::BTreeSet<u64> = turn_b["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "UnitMoved")
            .filter_map(|e| e["owner"].as_u64())
            .collect();
        assert!(
            fogged_moved_owners.len() < 4,
            "team fog should hide distant rival movements while teammate lives, got {fogged_moved_owners:?}"
        );

        // Now eliminate the final teammate (seat 0): entire Team 0 is out!
        eliminate_player(&mut host, PlayerId(0));
        host.disconnect(a);

        // All humans are eliminated: actively watching seat 1 can advance the untimed game.
        host.message(b2, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 3);
        let msgs_b = drain(&rb2);
        let turn_b = last_of_type(&msgs_b, "turn");
        let view_b = last_of_type(&msgs_b, "view");
        assert_eq!(view_b["observer"], true);
        assert_eq!(view_b["view"]["me"], 1);
        assert_eq!(view_b["view"]["team"], 0);
        assert!(all_tiles_visible(&view_b["view"]));
        let full_moved_owners: std::collections::BTreeSet<u64> = turn_b["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "UnitMoved")
            .filter_map(|e| e["owner"].as_u64())
            .collect();
        assert!(
            full_moved_owners.len() >= 4,
            "final teammate elimination should unlock unfiltered rival events, got {full_moved_owners:?}"
        );
        assert!(
            host.message(
                b2,
                ClientMessage::ObserverPerspective {
                    perspective: Some(PlayerId(2)),
                },
            )
            .is_ok()
        );
    }

    #[test]
    fn team_game_with_surviving_ai_teammate_keeps_fog_until_ai_teammate_eliminated() {
        // Team 0 = human seat 0 + AI player 1; Teams 1+ = enemy AIs.
        let mut setup = GameSetup::standard(23, [Faction::India, Faction::Byzantium]);
        setup.players[0].is_human = true;
        setup.players[0].team = legatum_core::TeamId(0);
        setup.players[1].is_human = false;
        setup.players[1].team = legatum_core::TeamId(0);
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();

        let (a, ra) = peer(&mut host);
        join(&mut host, a, 0);
        drain(&ra);

        // Eliminate the human player while AI teammate PlayerId(1) is still alive.
        eliminate_player(&mut host, PlayerId(0));

        // Anti-ghosting: AI teammate is still alive, so observer mode stays locked.
        assert!(
            host.message(a, ClientMessage::ObserverPerspective { perspective: None })
                .is_err()
        );

        // Rejoining while AI teammate lives still delivers team fog.
        host.disconnect(a);
        let (a2, ra2) = peer(&mut host);
        join(&mut host, a2, 0);
        let rejoin_a = last_of_type(&drain(&ra2), "view");
        assert!(rejoin_a.get("observer").is_none());
        assert_eq!(rejoin_a["view"]["me"], 0);
        assert!(!all_tiles_visible(&rejoin_a["view"]));

        // All humans are eliminated so seat 0 can pace AI turns, but stays on team fog.
        host.message(a2, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        let view_a = last_of_type(&drain(&ra2), "view");
        assert!(view_a.get("observer").is_none());
        assert!(!all_tiles_visible(&view_a["view"]));

        // Eliminate AI teammate PlayerId(1): entire Team 0 is now eliminated.
        eliminate_player(&mut host, PlayerId(1));

        host.message(a2, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 3);
        let view_a = last_of_type(&drain(&ra2), "view");
        assert_eq!(view_a["observer"], true);
        assert_eq!(view_a["view"]["me"], 0);
        assert!(all_tiles_visible(&view_a["view"]));
        assert!(
            host.message(
                a2,
                ClientMessage::ObserverPerspective {
                    perspective: Some(PlayerId(2)),
                },
            )
            .is_ok()
        );
    }

    #[test]
    fn nonzero_seat_rejoin_and_continue_after_victory_preserve_identity_and_observer_vision() {
        let mut host = ffa_two_human_host();
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        drain(&ra);
        drain(&rb);

        eliminate_player(&mut host, PlayerId(1));
        // Switch seat 1 to player 0's perspective before disconnecting.
        host.message(
            b,
            ClientMessage::ObserverPerspective {
                perspective: Some(PlayerId(0)),
            },
        )
        .unwrap();
        let switched = last_of_type(&drain(&rb), "view");
        assert_eq!(switched["perspective"], 0);
        assert_eq!(switched["view"]["me"], 0);

        // Disconnect and rejoin seat 1: perspective resets to full-map omniscient view anchored on
        // seat 1 (`view.me == 1`, `Welcome.seat == 1`), never confused with seat 0.
        host.disconnect(b);
        let (b2, rb2) = peer(&mut host);
        join(&mut host, b2, 1);
        let rejoined = drain(&rb2);
        let welcome = last_of_type(&rejoined, "welcome");
        let view = last_of_type(&rejoined, "view");
        assert_eq!(welcome["seat"], 1);
        assert_eq!(welcome["observer_perspectives"], true);
        assert_eq!(view["observer"], true);
        assert!(view.get("perspective").is_none());
        assert_eq!(view["view"]["me"], 1);
        assert_eq!(view["view"]["team"], 1);
        assert!(all_tiles_visible(&view["view"]));

        // Out-of-turn ContinueAfterVictory refresh also preserves seat 1's observer view.
        {
            let state = &mut host.game.as_mut().unwrap().session.state;
            state.finished = true;
            state.winner = Some(legatum_core::TeamId(0));
        }
        let game_id = host.game.as_ref().unwrap().id.clone();
        host.message(a, ClientMessage::ContinueAfterVictory { game_id })
            .unwrap();
        let resumed_b = last_of_type(&drain(&rb2), "view");
        assert_eq!(resumed_b["observer"], true);
        assert_eq!(resumed_b["view"]["me"], 1);
        assert!(all_tiles_visible(&resumed_b["view"]));
    }

    #[test]
    fn timed_room_pacing_with_eliminated_observer_and_all_humans_eliminated() {
        let mut host = ffa_two_human_host();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, ra) = peer(&mut host);
        let (b, rb) = peer(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        drain(&ra);
        drain(&rb);

        eliminate_player(&mut host, PlayerId(1));

        // Timed room: living seat 0 pressing Ready resolves early without waiting on seat 1.
        host.tick_turn_timer(0.0);
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 2);
        let view_b = last_of_type(&drain(&rb), "view");
        assert_eq!(view_b["observer"], true);
        assert_eq!(view_b["view"]["me"], 1);
        assert!(all_tiles_visible(&view_b["view"]));

        // Timed room: timer expiry resolves turn and delivers full-map observer view to seat 1.
        host.tick_turn_timer(1_000.0);
        host.tick_turn_timer(31_000.0);
        assert_eq!(host.status(true).turn, 3);
        let view_b = last_of_type(&drain(&rb), "view");
        assert_eq!(view_b["observer"], true);
        assert!(all_tiles_visible(&view_b["view"]));

        // Now eliminate seat 0 as well and disconnect seat 0: all humans are eliminated.
        eliminate_player(&mut host, PlayerId(0));
        host.disconnect(a);
        drain(&rb);

        // Actively watching seat 1 advances via timer expiry...
        host.tick_turn_timer(32_000.0);
        assert_eq!(
            host.game.as_ref().unwrap().turn_timer.seconds_left(),
            Some(30)
        );
        host.tick_turn_timer(62_000.0);
        assert_eq!(host.status(true).turn, 4);
        let view_b = last_of_type(&drain(&rb), "view");
        assert_eq!(view_b["observer"], true);
        assert_eq!(view_b["view"]["me"], 1);
        assert!(all_tiles_visible(&view_b["view"]));

        // ...and can also advance immediately by pressing Ready.
        host.message(b, ready(&host, true)).unwrap();
        assert_eq!(host.status(true).turn, 5);
        let view_b = last_of_type(&drain(&rb), "view");
        assert_eq!(view_b["observer"], true);
        assert!(all_tiles_visible(&view_b["view"]));
    }

    #[test]
    fn host_incremental_preplanning_is_fog_safe_and_matches_sync() {
        let mut sync_host = ffa_two_human_host();
        let initial_save = sync_host.save_game().unwrap();
        let mut preplan_host = Host::new(Some(&initial_save), 5).unwrap();
        preplan_host.open_guest_seats();

        // Sync host starts with two humans + multiple AI seats.
        let ai_ids: Vec<PlayerId> = sync_host
            .game
            .as_ref()
            .unwrap()
            .session
            .state
            .players
            .iter()
            .filter(|p| !p.is_human)
            .map(|p| p.id)
            .collect();
        let ai_count = ai_ids.len();
        assert!(ai_count >= 2, "need multiple AI seats in online host");

        let (sa, rsa) = peer(&mut sync_host);
        let (sb, rsb) = peer(&mut sync_host);
        join(&mut sync_host, sa, 0);
        join(&mut sync_host, sb, 1);
        drain(&rsa);
        drain(&rsb);

        let (pa, rpa) = peer(&mut preplan_host);
        let (pb, rpb) = peer(&mut preplan_host);
        join(&mut preplan_host, pa, 0);
        join(&mut preplan_host, pb, 1);
        drain(&rpa);
        drain(&rpb);

        let valid_research_order = |host: &Host| -> Order {
            let state = &host.game.as_ref().unwrap().session.state;
            let tech = legatum_core::TechId::ALL
                .iter()
                .copied()
                .find(|&t| legatum_core::economy::tech_available(state, PlayerId(0), t))
                .expect("at least one researchable tech for human seat 0");
            let order = Order::SetResearch { tech };
            assert!(
                legatum_core::validate_orders(state, PlayerId(0), std::slice::from_ref(&order))
                    .is_empty(),
                "staged human order must validate cleanly"
            );
            order
        };

        for turn in 0..8 {
            match turn % 3 {
                0 => {
                    // Full incremental preplanning across all AI seats.
                    let mut left = ai_count;
                    while left > 0 {
                        let next = preplan_host.plan_ahead();
                        assert!(next < left);
                        left = next;
                    }
                    assert_eq!(preplan_host.plan_ahead(), 0);
                }
                1 => {
                    // Partial preplanning interleaved with a REAL valid human order staged mid-turn:
                    // some AI seats plan before staging, the rest plan after staging.
                    let left = preplan_host.plan_ahead();
                    assert_eq!(left, ai_count - 1);
                    let human_order = valid_research_order(&preplan_host);
                    let p_game_id = preplan_host.game.as_ref().unwrap().id.clone();
                    let s_game_id = sync_host.game.as_ref().unwrap().id.clone();
                    let cur_turn = preplan_host.status(true).turn;
                    preplan_host
                        .message(
                            pa,
                            ClientMessage::Orders {
                                game_id: p_game_id,
                                turn: cur_turn,
                                revision: None,
                                orders: vec![human_order.clone()],
                            },
                        )
                        .unwrap();
                    assert_eq!(
                        preplan_host.game.as_ref().unwrap().seats[0].orders,
                        vec![human_order.clone()]
                    );
                    // Plan another AI seat AFTER the real human order is staged.
                    assert_eq!(preplan_host.plan_ahead(), ai_count - 2);
                    // Stage the same human order on sync_host so both hosts resolve identically.
                    sync_host
                        .message(
                            sa,
                            ClientMessage::Orders {
                                game_id: s_game_id,
                                turn: cur_turn,
                                revision: None,
                                orders: vec![human_order],
                            },
                        )
                        .unwrap();
                }
                _ => {
                    // Zero preplanning: resolve_if_ready falls back to planning synchronously.
                }
            }

            // Both hosts resolve the turn when humans ready up.
            sync_host.message(sa, ready(&sync_host, true)).unwrap();
            sync_host.message(sb, ready(&sync_host, true)).unwrap();
            preplan_host
                .message(pa, ready(&preplan_host, true))
                .unwrap();
            preplan_host
                .message(pb, ready(&preplan_host, true))
                .unwrap();

            assert_eq!(
                preplan_host.game.as_ref().unwrap().session.state_hash(),
                sync_host.game.as_ref().unwrap().session.state_hash(),
                "host state hash mismatch on turn {turn}"
            );
            assert_eq!(
                preplan_host.game.as_ref().unwrap().session.last_orders(),
                sync_host.game.as_ref().unwrap().session.last_orders(),
                "host resolved orders mismatch on turn {turn}"
            );
            drain(&rsa);
            drain(&rsb);
            drain(&rpa);
            drain(&rpb);
        }

        // Fog-safety check: stage a REAL valid human order ONLY on `preplan_host` (leaving
        // `sync_host` with no human orders), run `plan_ahead()` across all AI seats AFTER
        // staging, resolve both hosts, and verify every AI seat's orders are identical.
        let fog_order = valid_research_order(&preplan_host);
        let p_game_id = preplan_host.game.as_ref().unwrap().id.clone();
        let cur_turn = preplan_host.status(true).turn;
        preplan_host
            .message(
                pa,
                ClientMessage::Orders {
                    game_id: p_game_id,
                    turn: cur_turn,
                    revision: None,
                    orders: vec![fog_order.clone()],
                },
            )
            .unwrap();
        assert_eq!(
            preplan_host.game.as_ref().unwrap().seats[0].orders,
            vec![fog_order]
        );
        while preplan_host.plan_ahead() > 0 {}
        sync_host.message(sa, ready(&sync_host, true)).unwrap();
        sync_host.message(sb, ready(&sync_host, true)).unwrap();
        preplan_host
            .message(pa, ready(&preplan_host, true))
            .unwrap();
        preplan_host
            .message(pb, ready(&preplan_host, true))
            .unwrap();
        let sync_orders = sync_host.game.as_ref().unwrap().session.last_orders();
        let preplan_orders = preplan_host.game.as_ref().unwrap().session.last_orders();
        assert_ne!(
            preplan_orders.get(&PlayerId(0)),
            sync_orders.get(&PlayerId(0)),
            "human seat 0 must have actually staged a different order on preplan_host"
        );
        for id in &ai_ids {
            assert_eq!(
                preplan_orders.get(id),
                sync_orders.get(id),
                "AI seat {id:?} orders must not depend on staged human orders"
            );
        }

        // Empty host returns 0 cleanly for plan_ahead.
        let mut empty = Host::new(None, 5).unwrap();
        assert_eq!(empty.plan_ahead(), 0);
    }

    #[test]
    fn host_live_normal_incremental_preplanning_is_fog_safe_and_matches_sync() {
        // Path 5 determinism check: online `Host::plan_ahead()` with Normal AI seats defaulting to
        // `SearchConfig::live_normal()` (`jtd=3 + jta`) on a warmed-up mid-war position with active
        // tactical theaters must match synchronous resolution bit-for-bit.
        assert_eq!(
            legatum_ai::search::SearchConfig::live_normal().joint_tactics_depth,
            3
        );
        assert!(legatum_ai::search::SearchConfig::live_normal().joint_tactics_air);
        let mut warmup = crate::session::live_normal_battle();
        // Convert seat 0 to human so Host runs 1 live human seat + 3 active mid-war Normal AI seats.
        warmup.state.setup.players[0].is_human = true;
        warmup.state.players[0].is_human = true;
        warmup.invalidate_state_hash();
        let initial_save = warmup.save_json();

        let mut sync_host = Host::new(Some(&initial_save), 5).unwrap();
        let mut preplan_host = Host::new(Some(&initial_save), 5).unwrap();
        sync_host.open_guest_seats();
        preplan_host.open_guest_seats();

        let ai_ids: Vec<PlayerId> = sync_host
            .game
            .as_ref()
            .unwrap()
            .session
            .state
            .players
            .iter()
            .filter(|p| !p.is_human)
            .map(|p| p.id)
            .collect();
        assert_eq!(ai_ids.len(), 3);
        for &id in &ai_ids {
            assert_eq!(
                sync_host
                    .game
                    .as_ref()
                    .unwrap()
                    .session
                    .brain(id)
                    .unwrap()
                    .plan_profile()
                    .unwrap()
                    .search,
                Some(legatum_ai::search::SearchConfig::live_normal())
            );
            assert_eq!(
                preplan_host
                    .game
                    .as_ref()
                    .unwrap()
                    .session
                    .brain(id)
                    .unwrap()
                    .plan_profile()
                    .unwrap()
                    .search,
                Some(legatum_ai::search::SearchConfig::live_normal())
            );
        }

        let (sa, rsa) = peer(&mut sync_host);
        join(&mut sync_host, sa, 0);
        drain(&rsa);

        let (pa, rpa) = peer(&mut preplan_host);
        join(&mut preplan_host, pa, 0);
        drain(&rpa);

        for turn in 0..6 {
            match turn % 3 {
                0 => while preplan_host.plan_ahead() > 0 {},
                1 => {
                    let left = preplan_host.plan_ahead();
                    let state = &preplan_host.game.as_ref().unwrap().session.state;
                    let alive = ai_ids.iter().filter(|&&id| state.player(id).alive);
                    assert_eq!(left, alive.count() - 1);
                }
                _ => {}
            }
            sync_host.message(sa, ready(&sync_host, true)).unwrap();
            preplan_host
                .message(pa, ready(&preplan_host, true))
                .unwrap();
            assert_eq!(
                preplan_host.game.as_ref().unwrap().session.state_hash(),
                sync_host.game.as_ref().unwrap().session.state_hash(),
                "live Normal host state hash mismatch on turn {turn}"
            );
            assert_eq!(
                preplan_host.game.as_ref().unwrap().session.last_orders(),
                sync_host.game.as_ref().unwrap().session.last_orders(),
                "live Normal host resolved orders mismatch on turn {turn}"
            );
            drain(&rsa);
            drain(&rpa);
        }

        // Non-vacuity lock: verify Live Normal (`jtd=3 + jta`, 4-turn horizon) actually ran
        // `joint_tactics` across active mid-war theaters on both hosts.
        let sync_jt: usize = ai_ids
            .iter()
            .map(|&id| {
                sync_host
                    .game
                    .as_ref()
                    .unwrap()
                    .session
                    .brain(id)
                    .unwrap()
                    .search_events()
                    .iter()
                    .filter(|e| e.trigger == "joint_tactics" && e.horizon == 4)
                    .count()
            })
            .sum();
        let preplan_jt: usize = ai_ids
            .iter()
            .map(|&id| {
                preplan_host
                    .game
                    .as_ref()
                    .unwrap()
                    .session
                    .brain(id)
                    .unwrap()
                    .search_events()
                    .iter()
                    .filter(|e| e.trigger == "joint_tactics" && e.horizon == 4)
                    .count()
            })
            .sum();
        assert!(
            sync_jt > 0 && sync_jt == preplan_jt,
            "Live Normal host test must exercise active jtd=3+jta joint_tactics theaters identically (sync={sync_jt}, preplan={preplan_jt})"
        );
        eprintln!(
            "live_normal host active jtd=3+jta joint_tactics events: sync={sync_jt}, preplan={preplan_jt}"
        );
    }

    #[test]
    fn seat_state_open_guest_seats_and_game_release_clear_away_stand_in_and_join_history() {
        let mut host = two_seat_host();
        let (a, _ra) = peer(&mut host);
        let (b, _rb) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        join_as(&mut host, b, 1, "Bo");
        let away_player = PlayerId(1);

        // Disconnect seat 1 and resolve one turn so Normal stand-in is active.
        host.disconnect(b);
        assert!(matches!(
            host.game.as_ref().unwrap().seats[1].state,
            SeatState::Away { .. }
        ));
        let m = ready(&host, true);
        host.message(a, m).unwrap();
        assert!(
            host.game
                .as_ref()
                .unwrap()
                .session
                .has_stand_in(away_player)
        );
        assert!(host.status(true).seats[1].stand_in);

        // open_guest_seats must clear away, stand-in, orders, and reset first-join gating.
        host.open_guest_seats();
        let game = host.game.as_ref().unwrap();
        assert!(matches!(
            game.seats[1].state,
            SeatState::Open { ever_joined: false }
        ));
        assert!(!game.seats[1].is_away());
        assert!(!game.seats[1].is_ready());
        assert!(!game.session.has_stand_in(away_player));
        assert!(!host.status(true).seats[1].stand_in);

        // Now connect seat 1, disconnect it into Away again, and test GameRelease + GameTake.
        let (b2, rb2) = guest(&mut host);
        host.message(b2, take(1, None)).unwrap();
        let tok1 = got_token(&drain(&rb2)).unwrap();
        host.message(
            b2,
            ClientMessage::Join {
                seat: 1,
                name: "Bo".into(),
                token: tok1,
            },
        )
        .unwrap();
        drain(&rb2);
        host.disconnect(b2);
        let m = ready(&host, true);
        host.message(a, m).unwrap();
        assert!(
            host.game
                .as_ref()
                .unwrap()
                .session
                .has_stand_in(away_player)
        );

        // GameRelease preserves ever_joined=true while clearing away, stand-in, and join history.
        host.message(a, ClientMessage::GameRelease { seat: 1 })
            .unwrap();
        let game = host.game.as_ref().unwrap();
        assert!(matches!(
            game.seats[1].state,
            SeatState::Open { ever_joined: true }
        ));
        assert!(!game.seats[1].is_away());
        assert!(!game.session.has_stand_in(away_player));

        // Reassigning an Away seat directly with GameTake also clears away and stand-in.
        let (b3, rb3) = guest(&mut host);
        host.message(b3, take(1, None)).unwrap();
        let tok2 = got_token(&drain(&rb3)).unwrap();
        host.message(
            b3,
            ClientMessage::Join {
                seat: 1,
                name: "Bo".into(),
                token: tok2,
            },
        )
        .unwrap();
        host.disconnect(b3);
        let m = ready(&host, true);
        host.message(a, m).unwrap();
        assert!(
            host.game
                .as_ref()
                .unwrap()
                .session
                .has_stand_in(away_player)
        );
        host.message(a, take(1, None)).unwrap();
        let game = host.game.as_ref().unwrap();
        assert!(matches!(
            game.seats[1].state,
            SeatState::Reserved {
                ever_joined: true,
                ..
            }
        ));
        assert!(!game.seats[1].is_away());
        assert!(!game.session.has_stand_in(away_player));
    }

    #[test]
    fn turn_timer_enum_transitions_cover_unlimited_paused_and_countdown() {
        let mut unlimited = TurnTimer::from_seconds(0);
        assert_eq!(unlimited, TurnTimer::Unlimited);
        assert_eq!(unlimited.configured_seconds(), 0);
        assert_eq!(unlimited.seconds_left(), None);
        assert!(matches!(
            unlimited.tick(1_000.0, true),
            TimerTick::Unchanged
        ));
        unlimited.pause();
        assert_eq!(unlimited, TurnTimer::Unlimited);

        let mut timer = TurnTimer::from_seconds(30);
        assert_eq!(timer, TurnTimer::Paused { seconds: 30 });
        assert_eq!(timer.configured_seconds(), 30);
        assert_eq!(timer.seconds_left(), None);
        // Inactive while paused stays paused with no change.
        assert!(matches!(timer.tick(1_000.0, false), TimerTick::Unchanged));
        assert_eq!(timer, TurnTimer::Paused { seconds: 30 });
        // Becoming active starts the countdown.
        assert!(matches!(timer.tick(1_000.0, true), TimerTick::Changed));
        assert_eq!(
            timer,
            TurnTimer::Countdown {
                seconds: 30,
                deadline_ms: 31_000.0,
                left: 30,
            }
        );
        // Sub-second tick inside the same ceiling second does not broadcast.
        assert!(matches!(timer.tick(1_500.0, true), TimerTick::Unchanged));
        assert_eq!(timer.seconds_left(), Some(30));
        // Crossing into the next second reports Changed.
        assert!(matches!(timer.tick(2_001.0, true), TimerTick::Changed));
        assert_eq!(timer.seconds_left(), Some(29));
        // Becoming inactive pauses and signals Changed so clients clear the countdown.
        assert!(matches!(timer.tick(3_000.0, false), TimerTick::Changed));
        assert_eq!(timer, TurnTimer::Paused { seconds: 30 });
        assert_eq!(timer.seconds_left(), None);
        // Resuming starts a fresh countdown and expires at deadline.
        assert!(matches!(timer.tick(10_000.0, true), TimerTick::Changed));
        assert!(matches!(timer.tick(40_000.0, true), TimerTick::Expired));
        timer.pause();
        assert_eq!(timer, TurnTimer::Paused { seconds: 30 });
    }

    /// A free-for-all between two people and AI empires, with the host in seat 0 and a guest in seat 1. Nobody has met.
    /// `change` edits the game before anyone joins.
    fn guest_room(
        change: impl FnOnce(&mut GameState),
    ) -> (Host, [ConnectionId; 2], [outbox::Receiver; 2]) {
        let mut host = ffa_two_human_host();
        let game = host.game.as_mut().unwrap();
        // An edited position has no matching recorded archive.
        game.session.history = None;
        change(&mut game.session.state);
        let (a, ra) = peer(&mut host);
        let (sender, rb) = outbox::channel();
        let b = host.connect(sender, false).unwrap();
        join(&mut host, a, 0);
        join(&mut host, b, 1);
        (host, [a, b], [ra, rb])
    }

    fn orders(host: &Host, orders: Vec<Order>) -> ClientMessage {
        let game = host.game.as_ref().unwrap();
        ClientMessage::Orders {
            game_id: game.id.clone(),
            turn: game.session.state.turn,
            revision: None,
            orders,
        }
    }

    /// The people, name and Gold of `player` in a view message.
    fn row(message: &Value, player: u64) -> (Value, Value, Value) {
        let players = message["view"]["players"].as_array().unwrap();
        let p = players.iter().find(|p| p["id"] == player).unwrap();
        (p["faction"].clone(), p["name"].clone(), p["gold"].clone())
    }

    /// Seat 3 as two different empires: what a guest who has not met it must not be able to tell apart.
    fn secret_empire(s: &mut GameState, faction: Faction, gold: i32) {
        let p = s.player_mut(PlayerId(3));
        p.faction = faction;
        p.gold = gold;
        p.name = format!("Secret {gold}");
    }

    #[test]
    fn a_guest_is_sent_nothing_that_tells_two_unmet_empires_apart() {
        let seen = |faction, gold| {
            let (mut host, [a, b], [ra, rb]) = guest_room(|s| secret_empire(s, faction, gold));
            let strip = |mut m: Value| {
                // Random for each room and each game state.
                for key in ["game_id", "hash"] {
                    m.as_object_mut().unwrap().remove(key);
                }
                m
            };
            let mut sent = drain(&rb);
            host.message(b, orders(&host, Vec::new())).unwrap();
            sent.extend(drain(&rb));
            let to_host = drain(&ra);
            host.message(a, ready(&host, false)).unwrap();
            (sent.into_iter().map(strip).collect::<Vec<_>>(), to_host)
        };
        let (rome, for_host) = seen(Faction::Rome, 70);
        let (inca, _) = seen(Faction::Inca, 900);
        assert_eq!(rome, inca);
        let text = serde_json::to_string(&rome).unwrap();
        assert!(!text.contains("Secret") && !text.contains("Rome"));
        // The host's own browser runs the whole game and is sent everything.
        let view = last_of_type(&for_host, "view");
        assert_eq!(row(&view, 3).1, "Secret 70");
        assert_eq!(row(&view, 3).2, 70);
    }

    #[test]
    fn only_a_seated_guest_gets_a_seat_list_without_unmet_peoples() {
        let (mut host, _, [ra, rb]) = guest_room(|_| ());
        let peoples = |r: &outbox::Receiver| -> Vec<bool> {
            let seats = last_of_type(&drain(r), "seats");
            let seats = seats["seats"].as_array().unwrap().clone();
            seats.iter().map(|s| s.get("faction").is_some()).collect()
        };
        assert_eq!(peoples(&ra), [true, true]);
        assert_eq!(peoples(&rb), [false, true]);
        let game = host.game.as_mut().unwrap();
        let d = game.session.state.diplomacy.as_mut().unwrap();
        d.meet(TeamId(0), TeamId(1));
        host.broadcast_seats();
        assert_eq!(peoples(&rb), [true, true]);
    }

    /// A queued War shows the empire's own landmarks until it is cancelled, and still names nobody.
    #[test]
    fn a_queued_war_sends_the_empires_landmarks_until_it_is_cancelled() {
        let (mut host, [_, b], [_ra, rb]) = guest_room(|s| {
            secret_empire(s, Faction::Mongols, 70);
            s.map.tiles[0].landmark = Some(legatum_core::landmarks::Landmark {
                building: legatum_core::BuildingKind::YamRelayStation,
                city: legatum_core::CityId(99),
                of: PlayerId(3),
            });
        });
        let before = last_of_type(&drain(&rb), "view");
        let hidden = ("India".into(), "".into(), 0.into());
        assert_eq!(before["view"]["players"][3]["unmet"], true);
        assert_eq!(row(&before, 3), hidden);
        let station = |m: &Value| !m["view"]["tiles"][0]["landmark"].is_null();
        assert!(!station(&before));
        let war = Order::DeclareWar {
            against: TeamId(3),
            breach: false,
        };
        host.message(b, orders(&host, vec![war])).unwrap();
        let sent = drain(&rb);
        assert_eq!(
            last_of_type(&sent, "validation")["errors"],
            serde_json::json!([])
        );
        let queued = last_of_type(&sent, "view");
        assert!(station(&queued));
        assert_eq!(queued["view"]["players"], before["view"]["players"]);
        host.message(b, orders(&host, Vec::new())).unwrap();
        assert_eq!(last_of_type(&drain(&rb), "view")["view"], before["view"]);
        // Orders that change no declaration send no view.
        host.message(b, orders(&host, Vec::new())).unwrap();
        assert!(!drain(&rb).iter().any(|m| m["type"] == "view"));
    }

    #[test]
    fn an_answer_names_the_order_list_it_is_about() {
        let (mut host, [_, b], [_ra, rb]) = guest_room(|_| {});
        drain(&rb);
        let game = host.game.as_ref().unwrap();
        let (game_id, turn) = (game.id.clone(), game.session.state.turn);
        let skip = Order::SkipUnit {
            unit: legatum_core::UnitId(0),
        };
        let too_many = vec![skip; MAX_STAGED_ORDERS + 1];
        // A client from before revisions sends none, and gets none back.
        for (revision, orders) in [(Some(7), vec![]), (Some(8), too_many), (None, vec![])] {
            let mut sent = serde_json::json!({
                "type": "orders", "game_id": game_id, "turn": turn, "orders": orders,
            });
            if let Some(revision) = revision {
                sent["revision"] = revision.into();
            }
            host.message(b, serde_json::from_value(sent).unwrap())
                .unwrap();
            let answer = last_of_type(&drain(&rb), "validation");
            assert_eq!(answer.get("revision"), revision.map(Value::from).as_ref());
        }
    }

    #[test]
    fn settlement_quotes_match_local_engine_and_change_nothing() {
        use legatum_core::diplomacy::{RelationState, pair};
        use legatum_core::game::spawn_unit;
        use legatum_core::limited_wars::WarToll;
        use legatum_core::rules::{battle::capture_city, cities::found_city};
        use legatum_core::{CityId, TeamId, UnitKind};

        let mut host = two_seat_host();
        let ai = PlayerId(2);
        let occupied_city = {
            let s = &mut host.game.as_mut().unwrap().session.state;
            let ai_team = s.team_of(ai);
            let d = s.diplomacy.as_mut().unwrap();
            d.meet(TeamId(0), ai_team);
            let teams = pair(TeamId(0), ai_team);
            if let Some(rel) = d.relations.iter_mut().find(|r| pair(r.a, r.b) == teams) {
                rel.state = RelationState::War;
                rel.effective_turn = 1;
            }
            d.limited.tolls.push(WarToll {
                a: teams.0,
                b: teams.1,
                since: 1,
                units_lost: [0; 2],
                cities_destroyed: [0; 2],
            });
            // Found a second city for the AI and have player 0 occupy it.
            let cap_pos = s.cities.values().find(|c| c.owner == ai).unwrap().pos;
            let second_pos = cap_pos
                .ring(4)
                .into_iter()
                .find(|h| {
                    s.map.get(*h).is_some_and(|t| {
                        !matches!(
                            t.terrain,
                            legatum_core::Terrain::Mountains
                                | legatum_core::Terrain::Coast
                                | legatum_core::Terrain::Ocean
                        )
                    }) && s.cities.values().all(|c| c.pos.distance(*h) >= 4)
                })
                .unwrap();
            let settler = spawn_unit(s, ai, UnitKind::Settler, second_pos);
            let id: CityId = found_city(s, settler, &mut Vec::new()).unwrap();
            capture_city(s, id, PlayerId(0), &mut Vec::new());
            // Explore both AI cities for seat 0.
            for pos in [cap_pos, second_pos] {
                if let Some(i) = s.map.index(pos) {
                    s.player_mut(PlayerId(0)).explored.set(i);
                }
            }
            s.setup.deals = true;
            s.player_mut(ai).faction = legatum_core::Faction::Athens;
            s.player_mut(ai).gold = 250;
            id
        };
        let (a, receiver) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        let welcome = drain(&receiver)
            .into_iter()
            .find(|m| m["type"] == "welcome")
            .unwrap();
        assert_eq!(welcome["settlement_quotes"], true);
        let (hash, save) = {
            let game = host.game.as_ref().unwrap();
            (game.session.state.hash(), game.session.save_json())
        };

        // SettlementAnswer for keeping the occupied city and for returning it.
        for (req, cities) in [(11, vec![occupied_city]), (12, vec![])] {
            host.message(
                a,
                ClientMessage::SettlementAnswer {
                    req_id: serde_json::json!(req),
                    to: ai,
                    cities: cities.clone(),
                    concession: None,
                },
            )
            .unwrap();
            let got: Vec<Value> = drain(&receiver)
                .into_iter()
                .filter(|m| m["type"] == "settlement_answer")
                .collect();
            assert_eq!(got.len(), 1);
            assert_eq!(got[0]["req_id"], req);
            let game = host.game.as_ref().unwrap();
            let local = crate::settlement_answer(&game.session, PlayerId(0), ai, &cities, None);
            assert!(local.is_some(), "expected a real AI settlement answer");
            assert_eq!(got[0]["answer"], serde_json::to_value(local).unwrap());
        }

        // SettlementFill for returning the occupied city in exchange for payment.
        let fill_req = crate::FillRequest {
            cities: vec![],
            payer: ai,
            recipient: PlayerId(0),
            impose: false,
            locks: legatum_ai::payment::Locks::default(),
        };
        let expected_fill = {
            let game = host.game.as_ref().unwrap();
            crate::settlement_fill(&game.session, PlayerId(0), &fill_req)
        };
        assert!(expected_fill.is_some(), "expected a real settlement fill");
        host.message(
            a,
            ClientMessage::SettlementFill {
                req_id: serde_json::json!(13),
                request: fill_req,
            },
        )
        .unwrap();
        let got: Vec<Value> = drain(&receiver)
            .into_iter()
            .filter(|m| m["type"] == "settlement_fill")
            .collect();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["req_id"], 13);
        assert_eq!(
            got[0]["fill"],
            serde_json::to_value(&expected_fill).unwrap()
        );

        let game = host.game.as_ref().unwrap();
        assert_eq!(game.session.state.hash(), hash);
        assert_eq!(game.session.save_json(), save);
    }

    #[test]
    fn settlement_quotes_return_none_for_hidden_human_stand_in_or_bad_ids() {
        use legatum_core::diplomacy::{RelationState, pair};
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::cities::found_city;
        use legatum_core::{CityId, TeamId, UnitKind};

        let mut host = two_seat_host();
        // Put seat 1 (human) on its own team so seat 0 can be at war with it, and add an unexplored AI city.
        let (unseen_ai_city, unmet_ai) = {
            let s = &mut host.game.as_mut().unwrap().session.state;
            s.players[1].team = TeamId(1);
            let ai_met = PlayerId(2);
            let ai_unmet = PlayerId(3);
            let met_team = s.team_of(ai_met);
            let d = s.diplomacy.as_mut().unwrap();
            d.meet(TeamId(0), TeamId(1));
            d.meet(TeamId(0), met_team);
            for other in [TeamId(1), met_team] {
                let teams = pair(TeamId(0), other);
                if let Some(rel) = d.relations.iter_mut().find(|r| pair(r.a, r.b) == teams) {
                    rel.state = RelationState::War;
                    rel.effective_turn = 1;
                }
            }
            let ai_pos = s.cities.values().find(|c| c.owner == ai_met).unwrap().pos;
            let hidden_pos = ai_pos
                .ring(4)
                .into_iter()
                .find(|h| {
                    s.map.get(*h).is_some_and(|t| {
                        !matches!(
                            t.terrain,
                            legatum_core::Terrain::Mountains
                                | legatum_core::Terrain::Coast
                                | legatum_core::Terrain::Ocean
                        )
                    }) && s.cities.values().all(|c| c.pos.distance(*h) >= 4)
                        && s.map
                            .index(*h)
                            .is_some_and(|i| !s.player(PlayerId(0)).explored.get(i))
                })
                .unwrap();
            let settler = spawn_unit(s, ai_met, UnitKind::Settler, hidden_pos);
            let hidden_id = found_city(s, settler, &mut Vec::new()).unwrap();
            (hidden_id, ai_unmet)
        };
        let (a, ra) = peer(&mut host);
        let (b, _rb) = peer(&mut host);
        join_as(&mut host, a, 0, "Ada");
        join_as(&mut host, b, 1, "Bo");
        drain(&ra);

        let ask_answer = |host: &mut Host, to: PlayerId, cities: Vec<CityId>, concession| {
            host.message(
                a,
                ClientMessage::SettlementAnswer {
                    req_id: serde_json::json!(1),
                    to,
                    cities,
                    concession,
                },
            )
            .unwrap();
            last_of_type(&drain(&ra), "settlement_answer")["answer"].clone()
        };
        let ask_fill =
            |host: &mut Host, payer: PlayerId, recipient: PlayerId, cities: Vec<CityId>| {
                host.message(
                    a,
                    ClientMessage::SettlementFill {
                        req_id: serde_json::json!(2),
                        request: crate::FillRequest {
                            cities,
                            payer,
                            recipient,
                            impose: false,
                            locks: legatum_ai::payment::Locks::default(),
                        },
                    },
                )
                .unwrap();
                last_of_type(&drain(&ra), "settlement_fill")["fill"].clone()
            };

        // 1. Unknown city id and unseen city both yield null.
        assert_eq!(
            ask_answer(&mut host, PlayerId(2), vec![CityId(9999)], None),
            Value::Null
        );
        assert_eq!(
            ask_answer(&mut host, PlayerId(2), vec![unseen_ai_city], None),
            Value::Null
        );
        // 2. Unmet AI empire yields null.
        assert_eq!(ask_answer(&mut host, unmet_ai, vec![], None), Value::Null);
        assert_eq!(
            ask_fill(&mut host, unmet_ai, PlayerId(0), vec![]),
            Value::Null
        );
        // 3. Connected human player yields null.
        assert_eq!(
            ask_answer(&mut host, PlayerId(1), vec![], None),
            Value::Null
        );
        assert_eq!(
            ask_fill(&mut host, PlayerId(1), PlayerId(0), vec![]),
            Value::Null
        );
        // 4. Out-of-range player ids (to, payer, recipient, concession) yield null and never panic.
        assert_eq!(
            ask_answer(&mut host, PlayerId(99), vec![], None),
            Value::Null
        );
        assert_eq!(
            ask_answer(
                &mut host,
                PlayerId(2),
                vec![],
                Some(legatum_core::concessions::Concession {
                    payer: PlayerId(99),
                    recipient: PlayerId(0),
                    gold: 10,
                    gold_per_turn: 0,
                    resource: None,
                    at_once: false,
                })
            ),
            Value::Null
        );
        assert_eq!(
            ask_fill(&mut host, PlayerId(99), PlayerId(0), vec![]),
            Value::Null
        );
        assert_eq!(
            ask_fill(&mut host, PlayerId(2), PlayerId(99), vec![]),
            Value::Null
        );

        // 5. Absent human seat covered by a stand-in AI still yields null (identical to a human).
        host.disconnect(b);
        let ready_msg = ready(&host, true);
        host.message(a, ready_msg).unwrap();
        drain(&ra);
        assert!(
            host.game
                .as_ref()
                .unwrap()
                .session
                .has_stand_in(PlayerId(1))
        );
        assert_eq!(
            ask_answer(&mut host, PlayerId(1), vec![], None),
            Value::Null
        );
        assert_eq!(
            ask_fill(&mut host, PlayerId(1), PlayerId(0), vec![]),
            Value::Null
        );
    }

    #[test]
    fn guest_ready_workload_records_overwrites_on_reready_and_drops_malformed_or_disconnected() {
        use crate::history::{
            GuestTurnWorkload, MAX_TURN_ACTIVE_SECONDS, MAX_WORKLOAD_COUNT, Recording,
            TurnDecisions, TurnWorkload,
        };
        let mut setup = GameSetup::standard(73, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(2);
        setup.players[0].is_human = true;
        setup.players[1].is_human = true;
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        let (a, _ra) = peer(&mut host); // local host, seat 0
        let (b, _rb) = guest(&mut host); // remote guest, seat 1
        join(&mut host, a, 0);
        join(&mut host, b, 1);

        let wl_json = |clicks: u32, edits: u32| {
            serde_json::to_value(TurnWorkload {
                cities: 1,
                units: 2,
                clicks,
                order_edits: edits,
                decisions: Some(TurnDecisions {
                    units: edits,
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap()
        };
        let ready_with = |host: &Host,
                          is_ready: bool,
                          active_seconds: Option<Value>,
                          workload: Option<Value>| {
            let game = host.game.as_ref().unwrap();
            ClientMessage::Ready {
                game_id: game.id.clone(),
                turn: game.session.state.turn,
                ready: is_ready,
                active_seconds,
                workload,
            }
        };

        // Turn 1: guest readies with W1, un-readies, then re-readies with W2; host sends workload on local
        // connection (ignored so host is never duplicated into guest_workloads).
        host.message(
            b,
            ready_with(
                &host,
                true,
                Some(serde_json::json!(12)),
                Some(wl_json(4, 1)),
            ),
        )
        .unwrap();
        host.message(b, ready_with(&host, false, None, None))
            .unwrap();
        host.message(
            b,
            ready_with(
                &host,
                true,
                Some(serde_json::json!(25)),
                Some(wl_json(9, 2)),
            ),
        )
        .unwrap();
        host.message(
            a,
            ready_with(
                &host,
                true,
                Some(serde_json::json!(10)),
                Some(wl_json(3, 1)),
            ),
        )
        .unwrap();
        assert_eq!(host.take_resolved_turn(), Some(1));

        // Turn 2: malformed / missing / out-of-bounds guest payloads must NOT break Ready and must NOT record a row.
        for (bad_sec, bad_wl) in [
            (None, Some(wl_json(2, 1))),
            (Some(serde_json::json!(-1)), Some(wl_json(2, 1))),
            (
                Some(serde_json::json!(MAX_TURN_ACTIVE_SECONDS + 1)),
                Some(wl_json(2, 1)),
            ),
            (
                Some(serde_json::json!(5)),
                Some(wl_json(MAX_WORKLOAD_COUNT + 1, 1)),
            ),
            (Some(serde_json::json!(5)), Some(serde_json::json!("bad"))),
            (
                Some(serde_json::json!(5)),
                Some(serde_json::json!({"clicks": 1, "unknown_key": 99})),
            ),
        ] {
            host.message(b, ready_with(&host, true, bad_sec, bad_wl))
                .unwrap();
            host.message(b, ready_with(&host, false, None, None))
                .unwrap();
        }
        // Final Ready on turn 2 with huge object (>32 keys) also succeeds without recording.
        let mut oversized = serde_json::Map::new();
        for i in 0..40 {
            oversized.insert(format!("k{i}"), serde_json::json!(1));
        }
        host.message(
            b,
            ready_with(
                &host,
                true,
                Some(serde_json::json!(7)),
                Some(Value::Object(oversized)),
            ),
        )
        .unwrap();
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.take_resolved_turn(), Some(2));

        // Turn 3: guest submits valid workload on Ready, then disconnects before host readies (AI stand-in).
        // Disconnected/AI-taken-over turn must NOT record stale guest data.
        host.message(
            b,
            ready_with(
                &host,
                true,
                Some(serde_json::json!(15)),
                Some(wl_json(7, 2)),
            ),
        )
        .unwrap();
        host.disconnect(b);
        host.message(a, ready(&host, true)).unwrap();
        assert_eq!(host.take_resolved_turn(), Some(3));

        // Inspect saved archive: only turn 1's overwritten W2 for guest player 1 is recorded.
        let saved: Value = serde_json::from_str(&host.save_game().unwrap()).unwrap();
        let rec: Recording = serde_json::from_value(saved["archive"].clone()).unwrap();
        rec.validate().unwrap();
        rec.replay().unwrap();
        assert_eq!(
            rec.guest_workloads,
            vec![GuestTurnWorkload {
                turn: 1,
                player: 1,
                active_seconds: 25,
                era: 1,
                workload: TurnWorkload {
                    cities: 1,
                    units: 2,
                    clicks: 9,
                    order_edits: 2,
                    decisions: Some(TurnDecisions {
                        units: 2,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            }]
        );
        assert!(
            rec.stand_ins
                .iter()
                .any(|s| s.turn == 3 && s.seats == vec![1])
        );
    }

    #[test]
    fn same_seat_rejoin_clears_pending_guest_workload_before_timer_expiry() {
        use crate::history::{Recording, TurnWorkload};
        let mut setup = GameSetup::standard(74, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(2);
        setup.players[0].is_human = true;
        setup.players[1].is_human = true;
        let mut host = Host::new(None, 5).unwrap();
        host.new_game(setup).unwrap();
        host.game.as_mut().unwrap().turn_timer = TurnTimer::from_seconds(30);
        let (a, _ra) = peer(&mut host);
        let (b1, _rb1) = guest(&mut host);
        join(&mut host, a, 0);
        join(&mut host, b1, 1);
        let token = host.game.as_ref().unwrap().seats[1]
            .token()
            .expect("guest token")
            .to_owned();
        let game_id = host.game.as_ref().unwrap().id.clone();

        // Start turn timer and have guest Ready with a valid workload.
        host.tick_turn_timer(0.0);
        host.message(
            b1,
            ClientMessage::Ready {
                game_id,
                turn: 1,
                ready: true,
                active_seconds: Some(serde_json::json!(14)),
                workload: Some(
                    serde_json::to_value(TurnWorkload {
                        cities: 1,
                        units: 2,
                        clicks: 6,
                        order_edits: 1,
                        ..Default::default()
                    })
                    .unwrap(),
                ),
            },
        )
        .unwrap();

        // Second connection rejoins seat 1 with the same credential before b1 disconnects.
        let (b2, _rb2) = guest(&mut host);
        host.message(
            b2,
            ClientMessage::Join {
                seat: 1,
                name: "Human 1".into(),
                token,
            },
        )
        .unwrap();

        // Turn timer expires before b2 readies: stale workload from b1 must NOT be recorded.
        host.tick_turn_timer(30_000.0);
        assert_eq!(host.take_resolved_turn(), Some(1));
        let saved: Value = serde_json::from_str(&host.save_game().unwrap()).unwrap();
        let rec: Recording = serde_json::from_value(saved["archive"].clone()).unwrap();
        rec.validate().unwrap();
        assert!(rec.guest_workloads.is_empty());
    }
}
