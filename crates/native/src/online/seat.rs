//! One player's side of the game protocol (`plans/lan-protocol.md`), as the web's `RemoteClient` (`app/src/remote.ts`)
//! and `StagingClient` (`app/src/staging.ts`) speak it: the game room (watch, take a seat, Ready, leave), then the
//! game (join with the seat's credential, the view and turn reports, seats, validation and forecasts), with automatic
//! reconnects. It does no I/O: texts to send collect in `outbox`, and the caller says when the connection opened,
//! closed or carried a message. The host's own seat uses it too, over its in-process connection.

use super::wire::Reassembly;
use legatum_core::{Order, OrderError, PlayerView};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;

/// Error codes after which the connection must not retry by itself: the player acts first.
const GIVE_UP_CODES: [&str; 5] = [
    "join_code_needed",
    "wrong_join_code",
    "join_code_busy",
    "too_many_codes",
    "removed",
];
/// The relay's close codes: too many connections from one address (1013, with that reason), sending too fast (4029).
const CLOSE_TOO_MANY_FROM_ADDRESS: u16 = 1013;
const CLOSE_TOO_FAST: u16 = 4029;
const TOO_FAST_PAUSE_MS: f64 = 30_000.0;
pub const PING_MS: f64 = 20_000.0;

pub const MSG_TOO_MANY_WINDOWS: &str = "Too many people on your internet connection have joined this game. Close the game on your other devices, then pick your seat again.";
pub const MSG_TOO_FAST: &str =
    "You are sending too much, too fast. Pausing for 30 seconds, then reconnecting.";
pub const MSG_STILL_TOO_FAST: &str =
    "You are still sending too much, too fast. Wait a minute, then pick your seat again.";

/// The connection, as the player sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Conn {
    Connecting,
    Open,
    Reconnecting,
    Closed,
    /// Another window joined this seat: no reconnects until the player rejoins.
    Taken,
}

/// One human seat as the host reports it (`SeatStatus`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatStatus {
    pub seat: usize,
    pub player: u8,
    pub name: String,
    pub faction: String,
    pub connected: bool,
    #[serde(default)]
    pub reserved: bool,
    pub ready: bool,
    #[serde(default)]
    pub orders: usize,
    /// A Hard AI plays this absent seat's turn.
    #[serde(default)]
    pub stand_in: bool,
}

/// What the game screen learns from the host, in order.
#[derive(Debug)]
pub enum GameEvent {
    /// A view. `turn`: the report of the turn that just resolved (its `turn` is the resolved one). `resync`: the
    /// first view after (re)joining, with the orders the host holds for this seat.
    View {
        view: Box<PlayerView>,
        game_id: String,
        turn: Option<Value>,
        resync: Option<Vec<Order>>,
        /// How the host shows this seat the game once its whole team is out (`observer`, `perspective`).
        watch: Watch,
    },
    Seats {
        seats: Vec<SeatStatus>,
        seconds_left: Option<u32>,
    },
    Validation(Vec<OrderError>),
    Forecast {
        req_id: u64,
        forecast: Value,
    },
}

/// The host's word on a view for a seat whose whole team is out: the whole map, or one empire's view (`perspective`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// The host unlocked watching for this seat: its whole team, AI teammates included, is out.
    pub observer: bool,
    /// Whose view the host sent: none for the whole map (the seat's own anchor).
    pub perspective: Option<u8>,
}

/// What to do once the connection opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    /// The game room: watch it, and take back the seat this phone holds there.
    Room,
    /// The game: join the seat with its credential.
    Join,
    /// The game: claim an open seat (`game_take`).
    Take(usize),
}

pub struct SeatLink {
    /// The host's own seat (its in-process connection): it watches the room as the host.
    pub local: bool,
    pub name: String,
    /// The private code the player typed for a locked game (kept in memory only).
    pub code: String,
    pub conn: Conn,
    opening: Opening,
    /// The room as the host last described it (`StagingState`).
    pub staging: Option<Value>,
    pub room_seat: Option<usize>,
    room_token: Option<String>,
    pub room_id: Option<String>,
    /// A Leave seat is waiting for the host's answer.
    pub leaving: bool,
    /// A room seat to take once the connection opens (after a stop the player acted on).
    pending_take: Option<usize>,
    /// Automatically claim the first open seat on initial arrival in an unlocked room.
    auto_seat_armed: bool,
    /// An automatic seat claim is currently awaiting the host's answer.
    auto_seat_in_flight: bool,
    /// Room seat indices already rejected during automatic seat-claim races.
    tried_auto_seats: Vec<usize>,
    /// The room was closed by the host.
    pub room_closed: bool,
    /// In the game (after the room started, or when joining a game under way).
    pub in_game: bool,
    pub seat: Option<usize>,
    pub token: Option<String>,
    pub game_id: Option<String>,
    pub seats: Vec<SeatStatus>,
    pub seconds_left: Option<u32>,
    awaiting_view: bool,
    welcome_orders: Option<Vec<Order>>,
    pending_turn: Option<Value>,
    /// The host said it lets a seat whose team is out choose whose view it sees (`observer_perspectives`).
    pub perspectives: bool,
    /// The game has at least one view.
    pub has_view: bool,
    /// What the game screen has not taken yet.
    pub events: VecDeque<GameEvent>,
    /// Texts for the host, in order.
    pub outbox: Vec<String>,
    /// One line for the player: why something failed or what the connection is doing.
    pub notice: Option<String>,
    /// The code the host refused, as it was typed (shown on the code box until the player changes it).
    pub code_refused: Option<String>,
    /// The host asks for a code this player has not typed.
    pub code_needed: bool,
    /// Why the seat is no longer this guest's: the host removed them, or opened the seat to someone else.
    pub seat_lost: Option<&'static str>,
    /// No more reconnects until the player acts.
    pub stopped: bool,
    /// The connection that got `seat_taken`: its close means another window has the seat.
    taken: bool,
    rate_retried: bool,
    attempts: u32,
    /// When to connect again (ms), while reconnecting.
    pub reconnect_at: Option<f64>,
    last_ping: f64,
    next_req: u64,
    reassembly: Reassembly,
}

impl SeatLink {
    pub fn new(name: &str, local: bool) -> SeatLink {
        SeatLink {
            local,
            name: name.to_string(),
            code: String::new(),
            conn: Conn::Connecting,
            opening: Opening::Room,
            staging: None,
            room_seat: None,
            room_token: None,
            room_id: None,
            leaving: false,
            pending_take: None,
            auto_seat_armed: false,
            auto_seat_in_flight: false,
            tried_auto_seats: Vec::new(),
            room_closed: false,
            in_game: false,
            seat: None,
            token: None,
            game_id: None,
            seats: Vec::new(),
            seconds_left: None,
            awaiting_view: true,
            welcome_orders: None,
            pending_turn: None,
            perspectives: false,
            has_view: false,
            events: VecDeque::new(),
            outbox: Vec::new(),
            notice: None,
            code_refused: None,
            code_needed: false,
            seat_lost: None,
            stopped: false,
            taken: false,
            rate_retried: false,
            attempts: 0,
            reconnect_at: None,
            last_ping: 0.0,
            next_req: 1,
            reassembly: Reassembly::default(),
        }
    }

    /// A seat this phone kept from an earlier session of the game (`keptSeat`): joining takes it straight back.
    pub fn with_kept_seat(mut self, seat: usize, token: &str) -> SeatLink {
        self.in_game = true;
        self.seat = Some(seat);
        self.token = Some(token.to_string());
        self.opening = Opening::Join;
        self.disarm_auto_seat();
        self
    }

    /// Arm automatic seat claiming on initial arrival into an unlocked room.
    pub fn auto_take_open_seat(&mut self) {
        if !self.local && self.room_seat.is_none() && self.room_token.is_none() {
            self.auto_seat_armed = true;
        }
    }

    fn disarm_auto_seat(&mut self) {
        self.auto_seat_armed = false;
        self.auto_seat_in_flight = false;
        self.tried_auto_seats.clear();
    }

    fn try_auto_take_room_seat(&mut self) -> bool {
        if !self.auto_seat_armed
            || self.auto_seat_in_flight
            || self.local
            || self.room_seat.is_some()
            || self.leaving
            || self.code_needed
            || self.conn != Conn::Open
        {
            return false;
        }
        let next = self.staging.as_ref().and_then(|state| {
            let seats = state["config"]["seats"].as_array()?;
            let occupants = state["occupants"].as_array()?;
            seats.iter().enumerate().find_map(|(i, s)| {
                let open = s["kind"].as_str() == Some("open");
                let empty = occupants.get(i).is_none_or(Value::is_null);
                (open && empty && !self.tried_auto_seats.contains(&i)).then_some(i)
            })
        });
        let Some(seat) = next else {
            return false;
        };
        self.tried_auto_seats.push(seat);
        self.auto_seat_in_flight = true;
        self.send_take_room_seat(seat);
        true
    }

    fn send(&mut self, message: Value) {
        self.outbox.push(message.to_string());
    }

    fn code_to_send(&self) -> Option<String> {
        let code = self.code.trim();
        (!code.is_empty()).then(|| code.chars().take(32).collect())
    }

    /// The connection is open: say who we are.
    pub fn opened(&mut self, now: f64) {
        self.reassembly.reset();
        self.taken = false;
        self.last_ping = now;
        self.awaiting_view = true;
        self.welcome_orders = None;
        self.pending_turn = None;
        match self.opening {
            Opening::Room => {
                // The room is shown at once; a game's screen waits for its view.
                self.conn = Conn::Open;
                self.send(json!({ "type": "staging_watch", "host": self.local }));
                if let (Some(seat), Some(token)) = (self.room_seat, self.room_token.clone()) {
                    self.send(json!({ "type": "staging_take", "seat": seat, "name": self.name, "token": token }));
                } else if self.local {
                    // The host's seat is always the room's first.
                    self.send(json!({ "type": "staging_take", "seat": 0, "name": self.name }));
                } else if let Some(seat) = self.pending_take.take() {
                    self.take_room_seat(seat);
                }
            }
            Opening::Join => match (self.seat, self.token.clone()) {
                (Some(seat), Some(token)) => self.send(
                    json!({ "type": "join", "seat": seat, "name": self.name, "token": token }),
                ),
                _ => {
                    self.notice = Some("Taking your seat was cut off. Join again.".into());
                }
            },
            Opening::Take(seat) => {
                let mut take = json!({ "type": "game_take", "seat": seat });
                if let Some(code) = self.code_to_send() {
                    take["code"] = code.into();
                }
                self.send(take);
            }
        }
    }

    /// The connection closed with this WebSocket code and reason (0 and "" when unknown).
    pub fn closed(&mut self, code: u16, reason: &str, now: f64) {
        self.reassembly.reset();
        self.auto_seat_in_flight = false;
        self.tried_auto_seats.clear();
        if self.taken {
            self.stopped = true;
            self.conn = Conn::Taken;
            self.reconnect_at = None;
            return;
        }
        if self.stopped {
            self.conn = Conn::Closed;
            self.reconnect_at = None;
            return;
        }
        if code == CLOSE_TOO_MANY_FROM_ADDRESS
            && reason.to_lowercase().contains("too many connections")
        {
            self.stop(MSG_TOO_MANY_WINDOWS);
            return;
        }
        let mut delay = None;
        if code == CLOSE_TOO_FAST {
            if self.rate_retried {
                self.stop(MSG_STILL_TOO_FAST);
                return;
            }
            self.rate_retried = true;
            self.notice = Some(MSG_TOO_FAST.into());
            delay = Some(TOO_FAST_PAUSE_MS);
        }
        self.attempts = self.attempts.saturating_add(1);
        self.conn = Conn::Reconnecting;
        self.reconnect_at = Some(now + delay.unwrap_or_else(|| backoff_ms(self.attempts)));
    }

    fn stop(&mut self, why: &str) {
        self.stopped = true;
        self.conn = Conn::Closed;
        self.reconnect_at = None;
        self.notice = Some(why.into());
    }

    /// Connect again now, after a stop the player acted on (a typed code, Rejoin).
    pub fn restart(&mut self) {
        self.stopped = false;
        self.taken = false;
        self.attempts = 0;
        self.conn = Conn::Connecting;
        self.reconnect_at = None;
        self.notice = None;
        self.seat_lost = None;
    }

    /// Whether a reconnect is due at `now`.
    pub fn reconnect_due(&mut self, now: f64) -> bool {
        match self.reconnect_at {
            Some(at) if now >= at && !self.stopped => {
                self.reconnect_at = None;
                true
            }
            _ => false,
        }
    }

    /// The keepalive: a ping every 20 s while connected.
    pub fn tick(&mut self, now: f64, open: bool) {
        if open && !self.local && now - self.last_ping >= PING_MS {
            self.last_ping = now;
            self.send(json!({ "type": "ping" }));
        }
    }

    /// One text from the host.
    pub fn receive(&mut self, raw: &str) {
        let Some(text) = self.reassembly.take(raw) else {
            return;
        };
        let Ok(msg) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let kind = msg["type"].as_str().unwrap_or_default().to_string();
        let str_of = |k: &str| msg[k].as_str().map(str::to_string);
        let seat_of = |k: &str| msg[k].as_u64().map(|s| s as usize);
        match kind.as_str() {
            "staging" => {
                self.staging = Some(msg["state"].clone());
                self.room_closed = false;
                self.try_auto_take_room_seat();
            }
            "staging_taken" => {
                self.disarm_auto_seat();
                self.room_seat = seat_of("seat");
                self.room_token = str_of("token");
                self.room_id = str_of("room_id");
                self.code_refused = None;
                self.code_needed = false;
                self.notice = None;
            }
            "staging_left" => {
                self.disarm_auto_seat();
                self.room_seat = None;
                self.room_token = None;
                self.leaving = false;
            }
            "staging_started" => {
                self.disarm_auto_seat();
                self.seat = seat_of("seat");
                self.token = str_of("token");
                self.game_id = str_of("game_id");
                self.in_game = true;
                self.opening = Opening::Join;
                self.room_seat = None;
                self.room_token = None;
                self.staging = None;
                self.awaiting_view = true;
                self.welcome_orders = None;
                self.conn = Conn::Connecting;
                if let (Some(seat), Some(token)) = (self.seat, self.token.clone()) {
                    self.send(
                        json!({ "type": "join", "seat": seat, "name": self.name, "token": token }),
                    );
                }
            }
            "staging_seat_lost" => {
                self.disarm_auto_seat();
                self.room_seat = None;
                self.room_token = None;
                self.leaving = false;
                self.notice = str_of("message");
            }
            "staging_closed" => {
                self.disarm_auto_seat();
                self.staging = None;
                self.room_seat = None;
                self.room_token = None;
                self.leaving = false;
                self.room_closed = true;
            }
            "seat_token" => {
                self.seat = seat_of("seat");
                self.token = str_of("token");
                self.game_id = str_of("game_id");
                self.opening = Opening::Join;
                self.code_refused = None;
                self.code_needed = false;
                if let (Some(seat), Some(token)) = (self.seat, self.token.clone()) {
                    self.send(
                        json!({ "type": "join", "seat": seat, "name": self.name, "token": token }),
                    );
                }
            }
            "welcome" => {
                self.seat = seat_of("seat");
                self.game_id = str_of("game_id");
                self.in_game = true;
                self.attempts = 0;
                self.opening = Opening::Join;
                self.welcome_orders =
                    Some(serde_json::from_value(msg["orders"].clone()).unwrap_or_default());
                self.perspectives = msg["observer_perspectives"] == true;
                self.pending_turn = None;
                self.notice = None;
            }
            "view" => {
                self.rate_retried = false;
                if self.awaiting_view && self.welcome_orders.is_none() {
                    return;
                }
                let Ok(view) = serde_json::from_value::<PlayerView>(msg["view"].clone()) else {
                    self.notice = Some("This game needs a newer version of Legatum. Update the app, then join again.".into());
                    return;
                };
                let resync = self
                    .awaiting_view
                    .then(|| self.welcome_orders.take().unwrap_or_default());
                if resync.is_some() {
                    self.conn = Conn::Open;
                }
                self.awaiting_view = false;
                self.has_view = true;
                let watch = Watch {
                    observer: msg["observer"] == true,
                    perspective: msg["perspective"]
                        .as_u64()
                        .and_then(|p| u8::try_from(p).ok()),
                };
                self.events.push_back(GameEvent::View {
                    view: Box::new(view),
                    game_id: self.game_id.clone().unwrap_or_default(),
                    turn: self.pending_turn.take(),
                    resync,
                    watch,
                });
            }
            "turn" => {
                // The wire names the new planning turn; the report names the turn just resolved.
                let mut report = msg.clone();
                report["turn"] = json!(msg["turn"].as_u64().unwrap_or(1).saturating_sub(1));
                self.pending_turn = Some(report);
            }
            "seats" => {
                self.seats = serde_json::from_value(msg["seats"].clone()).unwrap_or_default();
                self.seconds_left = msg["turn_seconds_left"]
                    .as_u64()
                    .and_then(|s| u32::try_from(s).ok());
                self.events.push_back(GameEvent::Seats {
                    seats: self.seats.clone(),
                    seconds_left: self.seconds_left,
                });
            }
            "validation" => {
                let errors = serde_json::from_value(msg["errors"].clone()).unwrap_or_default();
                self.events.push_back(GameEvent::Validation(errors));
            }
            "forecast" => {
                if let Some(req_id) = msg["req_id"].as_u64() {
                    self.events.push_back(GameEvent::Forecast {
                        req_id,
                        forecast: msg["forecast"].clone(),
                    });
                }
            }
            "error" => self.error(
                msg["code"].as_str(),
                msg["message"].as_str().unwrap_or_default(),
            ),
            _ => {}
        }
    }

    fn error(&mut self, code: Option<&str>, message: &str) {
        let was_auto = self.auto_seat_in_flight;
        self.auto_seat_in_flight = false;
        if was_auto && matches!(code, Some("seat_occupied" | "not_open" | "seat_reserved")) {
            if self.try_auto_take_room_seat() {
                return;
            }
        } else {
            self.disarm_auto_seat();
        }
        match code {
            Some("seat_taken") => {
                self.taken = true;
                self.notice = Some(
                    "Your seat is open on another device. Leave and rejoin to play here.".into(),
                );
            }
            Some("wrong_join_code") => {
                self.code_refused = Some(self.code.clone());
                self.notice = None;
            }
            Some("join_code_needed") => {
                self.code_needed = true;
                // The code field's hint says it: no notice as well.
                self.notice = None;
            }
            Some("join_code_busy") => {
                self.code_refused = Some(self.code.clone());
                self.notice = Some(message.into());
            }
            Some("removed") => self.lose_seat("The host removed you from this game."),
            // A guest cannot reclaim a seat the host has taken back; the host's own seat can be claimed again.
            Some("invalid_seat_credential") if !self.local => {
                self.lose_seat("You no longer hold your seat.");
            }
            Some("invalid_seat_credential") | Some("seat_expired") => {
                // The credential is dead: the seat must be claimed again.
                self.token = None;
                self.room_token = None;
                self.room_seat = None;
                self.opening = Opening::Room;
                self.in_game = false;
                self.notice = Some(message.into());
            }
            Some("staging_left") => {}
            _ => self.notice = Some(message.into()),
        }
        if code.is_some_and(|c| GIVE_UP_CODES.contains(&c)) {
            self.stopped = true;
            self.conn = Conn::Closed;
            self.reconnect_at = None;
        }
    }

    fn lose_seat(&mut self, why: &'static str) {
        self.seat_lost = Some(why);
        self.token = None;
        self.seat = None;
        self.room_seat = None;
        self.room_token = None;
        self.notice = Some(why.into());
    }

    // ---- The room ----

    pub fn take_room_seat(&mut self, seat: usize) {
        self.disarm_auto_seat();
        self.send_take_room_seat(seat);
    }

    fn send_take_room_seat(&mut self, seat: usize) {
        if self.conn != Conn::Open {
            self.pending_take = Some(seat);
            return;
        }
        let mut take = json!({ "type": "staging_take", "seat": seat, "name": self.name });
        if let Some(code) = self.code_to_send() {
            take["code"] = code.into();
        }
        self.send(take);
    }

    pub fn leave_room_seat(&mut self) {
        self.disarm_auto_seat();
        if self.room_seat.is_some() && self.conn == Conn::Open && !self.leaving {
            self.leaving = true;
            self.send(json!({ "type": "staging_leave" }));
        }
    }

    pub fn room_ready(&mut self, ready: bool) {
        self.send(json!({ "type": "staging_ready", "ready": ready }));
    }

    /// Change this seat's name or people in the room.
    pub fn room_update(&mut self, name: Option<&str>, faction: Option<&str>) {
        let mut update = json!({ "type": "staging_update" });
        if let Some(name) = name {
            self.name = name.to_string();
            update["name"] = name.into();
        }
        if let Some(faction) = faction {
            update["faction"] = faction.into();
        }
        self.send(update);
    }

    /// Host only: a seat's player out (`staging_remove`), or a disconnected reservation opened (`staging_release`).
    pub fn room_admin(&mut self, kind: &str, seat: usize) {
        self.send(json!({ "type": kind, "seat": seat }));
    }

    // ---- The game ----

    /// Claim an open seat of a game under way (on the next connection).
    pub fn take_game_seat(&mut self, seat: usize) {
        self.in_game = true;
        self.opening = Opening::Take(seat);
    }

    /// The orders for this planning turn (`orders`), if the game can take them now.
    pub fn send_orders(&mut self, turn: u32, orders: &[Order]) -> bool {
        let Some(game_id) = self.game_ready() else {
            return false;
        };
        self.send(json!({ "type": "orders", "game_id": game_id, "turn": turn, "orders": orders }));
        true
    }

    pub fn send_ready(&mut self, turn: u32, ready: bool) -> bool {
        let Some(game_id) = self.game_ready() else {
            return false;
        };
        self.send(json!({ "type": "ready", "game_id": game_id, "turn": turn, "ready": ready }));
        true
    }

    /// Ask the host for a forecast (TS `RemoteGame.forecast`); the answer comes back as a `Forecast` event with the
    /// id returned.
    pub fn ask_forecast(&mut self, ask: &crate::online::ForecastAsk) -> Option<u64> {
        self.game_ready()?;
        let req_id = self.next_req;
        self.next_req += 1;
        let mode = if ask.ranged { "Ranged" } else { "Melee" };
        let mut msg = json!({ "type": "forecast", "req_id": req_id, "unit": ask.unit, "target": ask.target, "mode": mode });
        if !ask.wars.is_empty() {
            msg["pending_wars"] = json!(ask.wars);
        }
        self.send(msg);
        Some(req_id)
    }

    /// Watching: see the game as the whole map (`None`) or as one empire, if the host lets this seat choose. The host
    /// answers with a view.
    pub fn set_perspective(&mut self, who: Option<u8>) -> bool {
        if !(self.in_game && self.perspectives && self.conn == Conn::Open && !self.awaiting_view) {
            return false;
        }
        self.send(json!({ "type": "observer_perspective", "perspective": who }));
        true
    }

    /// Host only: open a disconnected seat (`game_release`) or remove a player (`game_remove`).
    pub fn game_admin(&mut self, kind: &str, seat: usize) -> bool {
        if self.conn != Conn::Open {
            return false;
        }
        self.send(json!({ "type": kind, "seat": seat }));
        true
    }

    /// The game id, when orders and Ready can be sent: connected, the view in, no turn report waiting for its view.
    fn game_ready(&self) -> Option<String> {
        (self.in_game
            && self.conn == Conn::Open
            && !self.awaiting_view
            && self.pending_turn.is_none())
        .then(|| self.game_id.clone())
        .flatten()
    }

    /// The credential to keep on this phone, so the seat can be taken back after a restart.
    pub fn kept(&self) -> Option<(usize, String)> {
        match (self.in_game, self.seat, &self.token) {
            (true, Some(seat), Some(token)) => Some((seat, token.clone())),
            _ => None,
        }
    }
}

/// Reconnects back off: 0.5 s, 1 s, 2 s… at most 8 s.
pub fn backoff_ms(attempt: u32) -> f64 {
    (500.0 * 2f64.powi(attempt.saturating_sub(1).min(16) as i32)).min(8000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnects_back_off_and_a_taken_seat_stops_them() {
        assert_eq!(backoff_ms(1), 500.0);
        assert_eq!(backoff_ms(5), 8000.0);
        let mut link = SeatLink::new("Alice", false);
        link.opened(0.0);
        assert_eq!(link.conn, Conn::Open);
        assert!(link.outbox[0].contains("staging_watch"));
        link.closed(1006, "", 100.0);
        assert_eq!(link.conn, Conn::Reconnecting);
        assert!(!link.reconnect_due(500.0));
        assert!(link.reconnect_due(600.0));
        link.opened(700.0);
        link.receive(r#"{"type":"error","code":"seat_taken","message":"x"}"#);
        link.closed(1000, "", 800.0);
        assert_eq!(link.conn, Conn::Taken);
        assert!(!link.reconnect_due(1e9));
    }

    #[test]
    fn the_relays_limits_are_said_plainly() {
        let mut link = SeatLink::new("Alice", false);
        link.closed(4029, "too many messages", 0.0);
        assert_eq!(link.notice.as_deref(), Some(MSG_TOO_FAST));
        assert!(!link.reconnect_due(29_000.0));
        assert!(link.reconnect_due(30_000.0));
        link.closed(4029, "too many messages", 31_000.0);
        assert_eq!(link.notice.as_deref(), Some(MSG_STILL_TOO_FAST));
        assert!(link.stopped);
        let mut other = SeatLink::new("Bo", false);
        other.closed(1013, "too many connections from one address", 0.0);
        assert_eq!(other.notice.as_deref(), Some(MSG_TOO_MANY_WINDOWS));
        // "No host" reconnects as usual.
        let mut third = SeatLink::new("Cy", false);
        third.closed(1013, "no host", 0.0);
        assert_eq!(third.conn, Conn::Reconnecting);
    }

    #[test]
    fn a_wrong_code_is_kept_for_the_box_and_stops_retrying() {
        let mut link = SeatLink::new("Alice", false);
        link.code = "abcd".into();
        link.opened(0.0);
        link.take_room_seat(1);
        assert!(link.outbox.last().unwrap().contains("\"code\":\"abcd\""));
        link.receive(r#"{"type":"error","code":"wrong_join_code","message":"That private code is not right."}"#);
        assert_eq!(link.code_refused.as_deref(), Some("abcd"));
        assert!(link.stopped);
    }

    #[test]
    fn auto_take_claims_first_open_seat_retries_races_and_stops_after_leaving() {
        let mut link = SeatLink::new("Alice", false);
        link.auto_take_open_seat();
        link.opened(0.0);
        link.outbox.clear();

        let room = json!({
            "type": "staging",
            "state": {
                "room_id": "r1",
                "config": {
                    "seats": [
                        { "kind": "host" },
                        { "kind": "open" },
                        { "kind": "open" }
                    ]
                },
                "occupants": [
                    { "name": "Host", "connected": true, "ready": false, "is_host": true },
                    null,
                    null
                ]
            }
        })
        .to_string();
        link.receive(&room);
        assert_eq!(link.outbox.len(), 1);
        assert!(link.outbox[0].contains("\"type\":\"staging_take\""));
        assert!(link.outbox[0].contains("\"seat\":1"));

        // Seat 1 taken in a race: immediately falls back to seat 2 without setting an error notice.
        link.outbox.clear();
        link.receive(r#"{"type":"error","code":"seat_occupied","message":"Already taken"}"#);
        assert!(link.notice.is_none());
        assert_eq!(link.outbox.len(), 1);
        assert!(link.outbox[0].contains("\"seat\":2"));

        // Seat confirmed, then left: future room snapshots must not auto-reclaim.
        link.receive(r#"{"type":"staging_taken","room_id":"r1","seat":2,"token":"tok"}"#);
        assert_eq!(link.room_seat, Some(2));
        link.outbox.clear();
        link.leave_room_seat();
        link.receive(r#"{"type":"staging_left","room_id":"r1"}"#);
        assert_eq!(link.room_seat, None);
        link.outbox.clear();
        link.receive(&room);
        assert!(link.outbox.is_empty());
    }
}
