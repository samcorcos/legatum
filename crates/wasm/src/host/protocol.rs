use super::staging::{FactionChoice, StagingState};
use legatum_core::diplomacy::TreatyKind;
use legatum_core::{
    AlongsideAttack, AttackMode, BattleForecast, CityAssaultForecast, CityId, CombinedAttackInput,
    CombinedUnitForecast, Faction, Hex, Order, OrderError, PlayerId, PlayerView, TeamId, UnitId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ClientMessage {
    Join {
        seat: usize,
        name: String,
        token: String,
    },
    /// Claim an unassigned seat, or explicitly reassign it from loopback.
    GameTake {
        seat: usize,
        /// The join code of a locked game (at most 32 characters). Never stored or echoed.
        #[serde(default)]
        code: Option<String>,
    },
    /// Loopback host removes a remote player: the seat stays closed until the host opens it.
    GameRemove {
        seat: usize,
    },
    /// Loopback host opens a disconnected seat for a fresh claim.
    GameRelease {
        seat: usize,
    },
    /// Loopback host resumes a won game for every seat ("One more turn").
    ContinueAfterVictory {
        game_id: String,
    },
    /// Loopback host ends the game for every seat, which then see the report ("End game").
    EndGame {
        game_id: String,
    },
    Orders {
        game_id: String,
        turn: u32,
        /// The sender's number for this list, given back in its `validation`. Older clients send none.
        #[serde(default)]
        revision: Option<u32>,
        orders: Vec<Order>,
    },
    Ready {
        game_id: String,
        turn: u32,
        ready: bool,
        /// Optional active seconds on this planning turn, sent by a guest when `ready` is true.
        #[serde(default)]
        active_seconds: Option<Value>,
        /// Optional compact planning counts (`TurnWorkload`) sent by a guest when `ready` is true.
        #[serde(default)]
        workload: Option<Value>,
    },
    Forecast {
        req_id: Value,
        unit: UnitId,
        target: Hex,
        mode: AttackMode,
        #[serde(default)]
        pending_promotions: Vec<legatum_core::PendingPromotion>,
        /// Teams this turn's queued War declarations put at War at once (#2099).
        #[serde(default)]
        pending_wars: Vec<TeamId>,
    },
    /// The combined fight at an enemy city, with the viewer's other attacks queued on it.
    Assault {
        req_id: Value,
        unit: UnitId,
        target: Hex,
        mode: AttackMode,
        #[serde(default)]
        alongside: Vec<AlongsideAttack>,
        #[serde(default)]
        movement: Option<legatum_core::AssaultMovement>,
        #[serde(default)]
        pending_promotions: Vec<legatum_core::PendingPromotion>,
        /// Teams this turn's queued War declarations put at War at once (#2099).
        #[serde(default)]
        pending_wars: Vec<TeamId>,
    },
    /// Wave-based combined forecast against a visible hostile field unit, keyed to `(turn, queue_revision)`.
    CombinedForecast {
        req_id: Value,
        turn: u32,
        queue_revision: u32,
        target: Hex,
        #[serde(default)]
        attacks: Vec<CombinedAttackInput>,
        #[serde(default)]
        departing: Vec<UnitId>,
        #[serde(default)]
        pending_promotions: Vec<legatum_core::PendingPromotion>,
        /// Teams this turn's queued War declarations put at War at once (#2099).
        #[serde(default)]
        pending_wars: Vec<TeamId>,
    },
    /// Which of the sender's aircraft razing `city` would destroy this turn, given the sender's
    /// `orders` so far. Only sent when the host's `welcome` said `raze_aircraft`.
    RazeAircraft {
        req_id: Value,
        city: CityId,
        orders: Vec<Order>,
    },
    /// What Gold would make AI player `to` accept the sender's `kind` offer ("What would it
    /// take?"). Read-only; only sent when the host's `welcome` said `deal_quotes`.
    DealQuote {
        req_id: Value,
        to: PlayerId,
        kind: TreatyKind,
        /// The offer's 30-turn Gold a turn (positive: the sender pays). Only sent when the
        /// host's `welcome` said `deal_quote_gpt`; older clients leave it out (none).
        #[serde(default)]
        gold_per_turn: i32,
        #[serde(default)]
        resources: Vec<legatum_core::diplomacy::ResourceTerm>,
        #[serde(default)]
        food_per_turn: i32,
    },
    /// Whether AI player `to` would sign Peace with the sender on `cities` and `concession` now.
    /// Read-only; only sent when the host's `welcome` said `settlement_quotes`.
    SettlementAnswer {
        req_id: Value,
        to: PlayerId,
        #[serde(default)]
        cities: Vec<CityId>,
        #[serde(default)]
        concession: Option<legatum_core::concessions::Concession>,
    },
    /// "What else can I get in payment?": best payment the AI paying would sign keeping locked
    /// terms. Read-only; only sent when the host's `welcome` said `settlement_quotes`.
    SettlementFill {
        req_id: Value,
        request: crate::FillRequest,
    },
    Ping,
    /// Any seated player pauses or resumes the game for everyone. Names the wanted state, never a
    /// toggle, so two players pressing together agree. Only sent when `welcome` said `pause`.
    Pause {
        game_id: String,
        paused: bool,
    },
    /// A map ping for the sender's teammates (never stored in the game). Only sent when the
    /// host's `welcome` said `map_pings`.
    MapPing {
        hex: Hex,
    },
    /// Eliminated-team observer switches perspective: `None` (default) for full-map omniscient
    /// view, or `Some(player)` for that empire's fog-of-war view. Refused while any teammate
    /// (human or AI) is still alive. Only sent when `welcome` said `observer_perspectives`.
    ObserverPerspective {
        #[serde(default)]
        perspective: Option<PlayerId>,
    },
    StagingWatch {
        #[serde(default)]
        host: bool,
    },
    StagingTake {
        seat: usize,
        name: String,
        token: Option<String>,
        /// The join code of a locked game (at most 32 characters). Never stored or echoed.
        #[serde(default)]
        code: Option<String>,
    },
    StagingRelease {
        seat: usize,
    },
    /// Loopback host removes a remote player from a staging seat; the seat stays closed.
    StagingRemove {
        seat: usize,
    },
    StagingUpdate {
        name: Option<String>,
        faction: Option<FactionChoice>,
    },
    StagingReady {
        ready: bool,
    },
    StagingLeave,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeatStatus {
    pub seat: usize,
    pub player: PlayerId,
    pub name: String,
    /// None in the seat list of a guest who has not met this empire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faction: Option<Faction>,
    pub connected: bool,
    pub reserved: bool,
    pub ready: bool,
    pub orders: usize,
    /// A Normal AI plays this absent seat's turn (`Game::stand_in`).
    pub stand_in: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub mode: &'static str,
    pub has_game: bool,
    pub turn: u32,
    pub seats: Vec<SeatStatus>,
    pub is_local: bool,
    pub staging: Option<StagingState>,
    /// The game under way plays `RuleExperiments::peoples_test`, so its seats' rules say so.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub peoples_test: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TurnReport {
    /// The new planning turn, matching the following view and autosave.
    pub(crate) turn: u32,
    pub(crate) events: Vec<crate::host::events::VisibleEvent>,
    /// A decimal u64 that is the same for every seat this turn. It is the state hash masked
    /// with a key only the host holds, never the state hash itself.
    pub(crate) hash: String,
    pub(crate) finished: bool,
    pub(crate) winner: Option<TeamId>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ServerMessage {
    Welcome {
        #[serde(skip_serializing_if = "Option::is_none")]
        last_turn: Option<TurnReport>,
        seat: usize,
        game_id: String,
        orders: Vec<Order>,
        /// This host relays map pings between teammates. Omitted when false, so a host from
        /// before pings looks the same as one that has them switched off.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        map_pings: bool,
        /// This host answers `deal_quote`. Omitted when false, like `map_pings`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        deal_quotes: bool,
        /// This host's `deal_quote` counts the offer's Gold a turn (`gold_per_turn`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        deal_quote_gpt: bool,
        /// Quotes include strategic resource and Food terms.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        deal_quote_trade: bool,
        /// This host's `deal_quote` accepts any living AI seat on a met AI-only team (not only the
        /// first living seat). Omitted when false so older hosts keep the first-seat guard.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        deal_quote_teammates: bool,
        /// This host unlocks full-map observer mode and `observer_perspective` once a seat's
        /// entire team (human and AI) is eliminated.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        observer_perspectives: bool,
        /// This host answers `combined_forecast` requests. Omitted when false so older hosts
        /// without combined forecast keep the feature off on newer guests.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        combined_forecast: bool,
        /// This host answers `raze_aircraft`. Omitted when false, like `map_pings`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        raze_aircraft: bool,
        /// This host takes `pause`. Omitted when false, like `map_pings`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pause: bool,
        /// This host answers `settlement_answer` and `settlement_fill`. Omitted when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        settlement_quotes: bool,
    },
    SeatToken {
        seat: usize,
        game_id: String,
        token: String,
    },
    View {
        view: Box<PlayerView>,
        /// True when this seat's entire team is eliminated and observer mode is unlocked.
        /// Omitted when false so living-team frames are unchanged.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        observer: bool,
        /// The host-authorized observer perspective when `observer` is true: omitted (`None`) for
        /// full-map omniscient view, or `Some(player)` when viewing a specific empire's fogged view.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        perspective: Option<PlayerId>,
    },
    Seats {
        seats: Vec<SeatStatus>,
        #[serde(skip_serializing_if = "Option::is_none")]
        turn_seconds_left: Option<u32>,
        /// The name of the player who paused the game, while it is paused.
        #[serde(skip_serializing_if = "Option::is_none")]
        paused_by: Option<String>,
    },
    Validation {
        /// The `revision` of the `orders` this answers. Omitted when the sender gave none.
        #[serde(skip_serializing_if = "Option::is_none")]
        revision: Option<u32>,
        errors: Vec<OrderError>,
    },
    Turn(TurnReport),
    Forecast {
        req_id: Value,
        forecast: Option<BattleForecast>,
    },
    Assault {
        req_id: Value,
        assault: Option<CityAssaultForecast>,
    },
    CombinedForecast {
        req_id: Value,
        turn: u32,
        queue_revision: u32,
        forecast: Option<CombinedUnitForecast>,
    },
    RazeAircraft {
        req_id: Value,
        /// `None` when a queued free-technology reveal makes the outcome uncertain under fog.
        lost: Option<Vec<UnitId>>,
    },
    DealQuote {
        req_id: Value,
        quote: crate::DealSuggestionJson,
    },
    SettlementAnswer {
        req_id: Value,
        answer: Option<bool>,
    },
    SettlementFill {
        req_id: Value,
        fill: Option<crate::Fill>,
    },
    Error {
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<&'static str>,
        message: String,
    },
    Pong,
    /// A teammate pinged a tile this planning turn (`ClientMessage::MapPing`).
    MapPing {
        from: PlayerId,
        hex: Hex,
        turn: u32,
    },
    Staging {
        state: StagingState,
    },
    StagingStarted {
        game_id: String,
        seat: usize,
        token: String,
    },
    StagingTaken {
        room_id: String,
        seat: usize,
        token: String,
    },
    StagingLeft {
        room_id: String,
    },
    StagingSeatLost {
        message: String,
    },
    StagingClosed,
}
