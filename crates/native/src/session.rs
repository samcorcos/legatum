//! The native game screens' session (`plans/native-client.md` Phase 2a): one local game, the player's
//! UI state (selection, the tap preview, the open picker) and this turn's pending orders. Swift sends one
//! JSON request per tap or button and draws the JSON snapshot it gets back; the `PlayerView` stays here.
//!
//! The rules are the web's: the game is a `legatum_wasm::Game` (the same setup, AI and turn resolution as
//! the website's), and the turn logic is `legatum-client` (reach, routes, taps, the order plan, founding,
//! pickers, the save envelope). The game sits in the engine's `GAMES` table under `CLIENT_OWNER`, so
//! `legatum_map_show(map, CLIENT_OWNER)` draws it like any other.
//!
//! While the player plans, the AI's orders for the turn are planned on a background thread from a copy
//! of the state and the AI's saved memory (`legatum_wasm::PlannedTurn`, what a save holds) and adopted at
//! End turn, with the brains that planned them; a reloaded brain plans exactly what the original would, so the game is the one End turn would have
//! played without it (`crates/native/tests/client_turn_loop.rs` checks the saves match byte for byte).

use crate::GAMES;
use crate::playback::{self, Playback};
use crate::sound;
use legatum_client::advisor::{
    AdvisorInput, AdvisorMemory, AdvisorTarget, Control, Screen, Suggestion, advisor_suggestion,
};
use legatum_client::cycle::{CycleEntry, next_in_cycle};
/// The supply coins and each supply's page (`crates/native/src/supply.rs`).
#[path = "supply.rs"]
pub mod supply;
#[path = "unit_orders.rs"]
pub mod unit_orders;

#[path = "air.rs"]
mod air;
pub use air::Aim;
/// Buying, automation, the faction goal's actions, research extras and Buy a city (`crates/native/src/economy.rs`): a
/// child module, so it reads the session's state without widening it.
#[path = "economy.rs"]
pub mod economy;
#[path = "fight.rs"]
mod fight;
/// The tile card, a rival's city and another player's unit (`crates/native/src/look.rs`).
#[path = "look.rs"]
pub mod look;
pub use fight::ForecastSummary;
/// The Production page and its queue (`crates/native/src/production_page.rs`).
#[path = "production_page.rs"]
pub mod production_page;
/// The Research page and its queue (`crates/native/src/research_page.rs`).
#[path = "research_page.rs"]
pub mod research_page;
#[path = "team.rs"]
pub mod team;
/// The top bar's figures and the turn button's picture (`crates/native/src/this_turn.rs`).
#[path = "this_turn.rs"]
pub mod this_turn;
/// This turn's list and Undo (`crates/native/src/turn_list.rs`).
#[path = "turn_list.rs"]
pub mod turn_list;
use legatum_client::envelope::{EnvelopeInfo, SaveEnvelope, build_envelope, parse_envelope};
use legatum_client::founding::{found_blocker_text, is_founder_candidate};
use legatum_client::intent::{TapAction, TapMode, TapOrder, tap_order};
use legatum_client::map_tap::{MapTap, confirmed_order, map_tap};
use legatum_client::marks::Picked;
use legatum_client::pickers::{item_name, unit_name};
use legatum_client::plan::{Decision, next_unit_needing_orders, unit_action};
use legatum_client::route::{RouteDanger, RoutePreview, RouteRisk};
use legatum_client::{
    Plan, PointerIntent, found_city_blocker, pending_decisions, player_route, pointer_intent,
    reach_tiles, units_needing_orders,
};
use legatum_core::diplomacy::{Agreement, ProposalId, TreatyKind};
use legatum_core::forecast::BattleForecast;
use legatum_core::rules::units::shelter_notice;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{
    AiDifficulty, CityId, Faction, GameSetup, Hex, Order, OrderError, PlayerId, PlayerSetup,
    ProductionItem, TeamId, TechId, UnitId,
};
use legatum_render::overlay::Marks;
use legatum_render::pieces::Focus;
use legatum_wasm::{Game, PlannedTurn};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ffi::{CStr, CString, c_char};
use std::thread::JoinHandle;
use std::time::Instant;

/// The `GAMES` owner of games the native screens play (never a web view's number).
pub const CLIENT_OWNER: u32 = u32::MAX;

/// What the map reads of a session: a version, the marks, the selection, the tiles to keep in sight, and the previewed
/// tile that waits for its second tap.
type Published = (u64, Marks, Focus, Vec<Hex>, Option<Hex>);

thread_local! {
    /// What each session's map overlay shows, by game handle, with a version bumped on every change: the map reads it
    /// each frame for the game it shows (`map.rs`), so a tap needs no call of its own to redraw the marks.
    /// The selection goes with them, for the city banners' fade, and the tiles the map keeps in sight (`subject`).
    static MARKS: RefCell<HashMap<u32, Published>> = RefCell::new(HashMap::new());
}

/// The version of the marks for game `handle`, if a session plays it.
pub fn marks_version(handle: u32) -> Option<u64> {
    MARKS.with(|m| m.borrow().get(&handle).map(|(v, ..)| *v))
}

/// The marks for game `handle` and their version, if a session plays it.
pub fn marks(handle: u32) -> Option<(u64, Marks)> {
    MARKS.with(|m| m.borrow().get(&handle).map(|(v, m, ..)| (*v, m.clone())))
}

/// What the player has in hand in game `handle`, with the marks drawn on its units, if a session plays it: its version is the marks'.
pub fn focus(handle: u32) -> Option<Focus> {
    MARKS.with(|m| m.borrow().get(&handle).map(|(_, _, f, ..)| f.clone()))
}

/// The tiles game `handle`'s player is being asked about, for the map to keep in sight; their version is the marks'.
pub fn subject(handle: u32) -> Vec<Hex> {
    MARKS
        .with(|m| m.borrow().get(&handle).map(|(.., s, _)| s.clone()))
        .unwrap_or_default()
}

/// The previewed tile that a second tap confirms in game `handle`, if one waits for it.
pub fn waiting_tile(handle: u32) -> Option<Hex> {
    MARKS.with(|m| m.borrow().get(&handle).and_then(|(.., w)| *w))
}

fn yes() -> bool {
    true
}

/// One request from the native screens (`{"m": "tap", "hex": {"q": 3, "r": 4}}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum Request {
    /// Just the snapshot.
    Snapshot,
    /// A tap on a tile: select what is there, preview a move or attack, or confirm it on a second tap.
    Tap {
        hex: Hex,
        /// The buttons under the finger just changed (`place`): the tap may select or preview, never give an order.
        #[serde(default)]
        settling: bool,
    },
    SelectUnit {
        unit: UnitId,
    },
    SelectCity {
        city: CityId,
    },
    Deselect,
    /// Select the next unit waiting for orders (after the selected one).
    NextUnit,
    /// The turn button while decisions are left: go to the first of them (the web's Next).
    NextDecision,
    /// Queue the previewed move or attack (the Move or Attack button): the one on screen, or nothing happens.
    Confirm {
        unit: UnitId,
        target: Hex,
        ranged: bool,
    },
    /// The selected unit founds a city where it stands, or no longer does (`on`). This and the orders below name
    /// their unit and the state they want: for another unit, or sent again, they do nothing.
    Found {
        unit: UnitId,
        on: bool,
    },
    /// The unit waits this turn.
    Skip {
        unit: UnitId,
        on: bool,
    },
    /// The unit rests until woken (fortify).
    Sleep {
        unit: UnitId,
        on: bool,
    },
    /// Drop this turn's order of `unit` (the selected unit when absent).
    CancelOrder {
        #[serde(default)]
        unit: Option<UnitId>,
    },
    /// Open the Production page of a city, or the Research page.
    OpenProduction {
        city: CityId,
    },
    OpenResearch,
    ClosePicker,
    /// Build `item` first in `city`, keeping the rest of its plan.
    Build {
        city: CityId,
        item: ProductionItem,
    },
    /// Replace the city's production plan.
    SetProductionQueue {
        city: CityId,
        queue: Vec<ProductionItem>,
    },
    SetResearchQueue {
        techs: Vec<TechId>,
    },
    /// Resolve the turn with the pending orders. Online: be Ready, or with `ready` false go back to planning (the
    /// state wanted, so a second tap changes nothing).
    EndTurn {
        #[serde(default = "yes")]
        ready: bool,
    },
    /// Watching an online game this seat is out of: see it as the whole map (`who` null) or as one empire.
    WatchPerspective {
        who: Option<u8>,
    },
    /// Watching an online game this phone moves on: Ready by itself after each turn (Play), or not (Pause).
    WatchPlay {
        on: bool,
    },
    /// Plan the AI's orders on a background thread while the player plans (on by default).
    PlanAhead {
        on: bool,
    },
    /// The victory race and diplomacy (`crate::rivals`): open the Rivals page, a met rival's page, or put
    /// them away.
    OpenRivals,
    OpenEmpire {
        team: TeamId,
    },
    CloseRivals,
    /// Offer `kind` to `team` at the price its AI would accept now (free to a human empire).
    Offer {
        team: TeamId,
        kind: TreatyKind,
    },
    /// Answer an offer or a call to arms.
    Answer {
        proposal: ProposalId,
        accept: bool,
    },
    DeclareWar {
        team: TeamId,
    },
    /// Leave an Alliance or close the borders.
    EndTreaty {
        team: TeamId,
        agreement: Agreement,
    },
    GiveGold {
        team: TeamId,
        amount: i32,
    },
    /// Drop this turn's diplomatic order toward `team` (an offer, a War, an answer to their offer, an ending).
    CancelDiplomacy {
        team: TeamId,
    },
    /// Drop this turn's answer to a call to arms.
    CancelAnswer {
        proposal: ProposalId,
    },
    CancelGift {
        team: TeamId,
    },
    /// Open your city's page (`city_page` in the snapshot); selecting the city opens it too.
    OpenCity {
        city: CityId,
    },
    /// Open the last turn's report (`report` in the snapshot).
    OpenReport,
    /// Open the list of your cities, or of your units (`crate::lists`).
    OpenCities,
    OpenArmy,
    /// Put the open page away (a city page puts its city down, and goes back to the list of cities when it was opened
    /// from there). With `city`, only while that city's page is open: a second tap on Back must not close the list too.
    ClosePage {
        #[serde(default)]
        city: Option<CityId>,
    },
    /// Buy `tile` for `city` at the end of this turn, or cancel it (`on` false).
    BuyTile {
        city: CityId,
        tile: Hex,
        on: bool,
    },
    /// What the advisor remembers, as the phone kept it (`advisor_memory` in the snapshot).
    AdvisorMemory {
        memory: AdvisorMemory,
    },
    /// The advisor's lesson `id` is acknowledged (Got it).
    AdvisorSeen {
        id: String,
    },
    /// Not now: the advisor leaves suggestion `id` for this turn.
    AdvisorSkip {
        id: String,
    },
    /// Turn the advisor on or off.
    AdvisorOn {
        on: bool,
    },
    /// Show every step again: forget the routines practised.
    AdvisorReset,
    // Aircraft and campaigns (`air.rs`).
    /// Open the air wing page for an aircraft (its base's hangar with it).
    OpenAir {
        plane: UnitId,
    },
    /// Put the page away and aim the aircraft's strike or recon on the map.
    AimAir {
        plane: UnitId,
        aim: Aim,
    },
    /// Stop aiming: back to the air wing page.
    StopAim,
    AirStrike {
        plane: UnitId,
        target: Hex,
    },
    AirHeal {
        plane: UnitId,
    },
    AirRecon {
        plane: UnitId,
        target: Hex,
    },
    Rebase {
        plane: UnitId,
        to: CityId,
    },
    UpgradeAircraft {
        plane: UnitId,
        #[serde(default)]
        to: Option<legatum_core::UnitKind>,
    },
    /// Keep the aircraft as it is this turn (Air Superiority, Wait), or undo that (`on` false).
    HoldAir {
        plane: UnitId,
        on: bool,
    },
    CancelAirOrder {
        plane: UnitId,
    },
    /// Choose one of an aircraft's two air perks (free: it still flies).
    PromoteAircraft {
        plane: UnitId,
        perk: legatum_core::VeteranPerk,
    },
    /// Disband an aircraft at the end of the turn (its one order), or take that back (`on` false).
    DisbandAircraft {
        plane: UnitId,
        on: bool,
    },
    /// Join units to the campaign against `city`, or take them out (None).
    SetCampaign {
        units: Vec<UnitId>,
        city: Option<CityId>,
    },
    /// Accept the campaign offer (`campaign_offer`).
    LaunchCampaign,
    /// Not now: the offer asks again only when another unit is sent there.
    DeclineCampaign,
    /// Show the map through `lens` (the lens sheet, `crate::lens`).
    SetLens {
        lens: legatum_client::lens::Lens,
    },
    /// The deal table with `team` (`crate::deal`), on `kind` (else the first that can be offered) at `gold`.
    OpenDeal {
        team: TeamId,
        #[serde(default)]
        kind: Option<TreatyKind>,
        #[serde(default)]
        gold: i32,
    },
    DealKind {
        kind: TreatyKind,
    },
    /// Set a term from its side: `key` "gold", "gpt", "food" or a resource; `mine` the side you give; 0 removes it.
    DealTerm {
        key: String,
        mine: bool,
        amount: i32,
    },
    /// What would it take? or Use their price: the Gold set to their price.
    DealTakeIt,
    /// Queue the drafted offer, replacing the order queued toward them.
    OfferDeal,
    /// Back to the empire's page.
    CloseDeal,
    /// The Score ledger (back returns to the race).
    OpenLedger,
    /// Join the coalition against the race's runaway (`legatum_client::coalition`): the pledge alone, or War with
    /// Alliance offers to its enemies and the pledge when it is open.
    PledgeCoalition,
    JoinCoalition,
    /// Drop one queued part of it: "war", "alliance" (to `team`) or "pledge".
    CancelCoalition {
        part: String,
        team: TeamId,
    },
    /// Put the moment on screen away (`moment` in the snapshot). With `act`, also do what its filled button says:
    /// open the Research page, or the Production page of its city. With `later`, what its quiet button says.
    /// `id` names the plate that was read: once it is gone, a second tap does nothing to the next one. With `rest`,
    /// the ones behind it go too, except those that must be read (`Moment::must_be_read`).
    DismissMoment {
        #[serde(default)]
        id: Option<u32>,
        #[serde(default)]
        rest: bool,
        #[serde(default)]
        act: bool,
        #[serde(default)]
        later: bool,
    },
    /// Show the end of a finished game again (the dock's Final standings button).
    ShowEnd,
    /// Take back this turn's payment of an Age card (its row in This turn, `economy::queued_traces`).
    CancelAgePayment,
    /// The unit orders beyond moving (`unit_orders.rs`): `{"m": "unit_order", "unit": 7, "do": "upgrade", "on": true}`.
    UnitOrder(unit_orders::UnitCall),
    /// Name a veteran of yours at level 3, a unit or an aircraft (free: its order is kept).
    Rename {
        unit: UnitId,
        name: String,
    },
    /// Take back this turn's name for the unit or aircraft (its row in This turn).
    CancelRename {
        unit: UnitId,
    },
    /// Take back this turn's promotion of the unit or aircraft (its row in This turn).
    CancelPromotion {
        unit: UnitId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection {
    Unit(UnitId),
    City(CityId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picker {
    Production(CityId),
    Research,
}

/// A page over the map: a city's, a unit's, the turn report, the race or a rival's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    City(CityId),
    /// The selected unit's (`unit_page.rs`).
    Unit(UnitId),
    Report,
    /// An aircraft's air wing page (`air.rs`).
    Air,
    /// The victory race (`crate::rivals`).
    Rivals,
    /// A met rival's page.
    Empire(TeamId),
    /// Your cities, and your units (`crate::lists`).
    Cities,
    Army,
    /// The deal table with a met rival (its draft is `ClientSession::deal`).
    Deal(TeamId),
    /// The Score ledger.
    Ledger,
    /// Where the Gold comes from (`this_turn.rs`).
    Gold,
    /// What needs you and the orders given (`turn_list.rs`).
    ThisTurn,
    /// The finished game's report, from the end's filled button.
    GameReport,
    /// A teammate's page, and an Age card's Pay page (`team.rs`).
    Teammate(PlayerId),
    AgePay(u8),
}

/// The Hard plan the advisor explains, for this seat and turn (the web's `advisor_orders`), worked out on a
/// background thread by a brain kept across turns.
enum Advice {
    Idle,
    Running(JoinHandle<(Box<dyn legatum_ai::Brain>, Vec<Order>)>),
    Ready(Vec<Order>),
}

enum Planner {
    Off,
    /// On, nothing planned for this turn yet (or the plan was refused).
    Idle,
    Running(JoinHandle<PlannedTurn>),
}

/// What the native screens draw: everything SwiftUI needs for this moment of the turn.
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub turn: u32,
    /// The turn the map names: a finished game's is the one it ended on (`moments::end_turn`).
    pub shown_turn: u32,
    pub me: PlayerId,
    pub faction: String,
    pub finished: bool,
    pub winner: Option<Value>,
    pub gold: i32,
    pub gold_per_turn: i32,
    pub science_per_turn: i32,
    pub research: ResearchSummary,
    /// The player's cities, by id.
    pub cities: Vec<CitySummary>,
    pub selected: Option<Selected>,
    /// The tiles the selected unit can reach this turn.
    pub reach: Vec<Hex>,
    /// The previewed move or attack, waiting for a second tap or Confirm.
    pub preview: Option<Preview>,
    /// Own units still waiting for orders, in id order.
    pub units_needing_orders: Vec<UnitId>,
    /// What still needs a decision before End turn ("Next" while any are left).
    pub decisions: Vec<Decision>,
    pub can_end_turn: bool,
    /// The Production page, when open.
    pub production_page: Option<production_page::ProductionPage>,
    /// The Research page, when open.
    pub research_page: Option<research_page::ResearchPage>,
    /// This turn's pending orders, as they will be submitted.
    pub orders: Vec<Order>,
    /// Why the last request did nothing (a refused order, an unreachable tile), in the web's words.
    pub notice: Option<String>,
    /// The last turn resolved this session.
    pub last_turn: Option<Value>,
    /// "off", "idle", "running" or "ready": the AI's orders for this turn, planned in the background.
    pub plan_ahead: &'static str,
    /// The Rivals page, when open.
    pub rivals: Option<crate::rivals::RivalsPage>,
    /// A met rival's page, when open.
    pub empire: Option<crate::rivals::EmpirePage>,
    /// The deal table, when open.
    pub deal: Option<crate::deal::DealPage>,
    /// The Score ledger, when open.
    pub ledger: Option<legatum_client::ledger::Ledger>,
    /// The open city page.
    pub city_page: Option<crate::city::CityPage>,
    /// The open turn report.
    pub report: Option<crate::report::Report>,
    /// The advisor's next step, if it has one (`legatum_client::advisor`).
    pub advisor: Option<AdvisorCard>,
    /// The advisor's plan for this turn is still being worked out: ask again shortly for its advice.
    pub advisor_pending: bool,
    /// What the advisor remembers, for the phone to keep. None in an online game, where the advisor is off, so the
    /// phone's memory is never overwritten by the session's blank one.
    pub advisor_memory: Option<AdvisorMemory>,
    /// The finished game's report, when open.
    pub game_report: Option<legatum_client::postgame::GameReport>,
    /// The open list of your cities, or of your units.
    pub cities_page: Option<crate::lists::CitiesPage>,
    pub army_page: Option<crate::lists::ArmyPage>,
    /// The open air wing page.
    pub air_page: Option<air::AirPage>,
    /// Aiming an aircraft on the map.
    pub air_aim: Option<air::AirAimSnapshot>,
    /// The selected unit's campaign, or the offer to start one at the city it is sent at.
    pub campaign: Option<air::CampaignCard>,
    /// Units sent at one enemy city: start (or join) a campaign?
    pub campaign_offer: Option<air::CampaignOfferSnapshot>,
    pub campaigns: Vec<air::CampaignRow>,
    /// Your aircraft, by base: the city page lists its own and opens their page.
    pub aircraft: Vec<air::AircraftLine>,
    /// The map's lens and what the lens sheet says (`crate::lens`).
    pub lens: crate::lens::LensSnapshot,
    /// The world map's alarms and your capital (`crate::worldmap`).
    pub world: crate::worldmap::WorldSnapshot,
    /// An online game's seats and Ready (`crate::online`); None in a game on this phone alone.
    pub online: Option<crate::online::TurnStatus>,
    /// The Declare War prompt and a captured city's raze toggle (`unit_orders.rs`).
    #[serde(flatten)]
    pub unit_orders: unit_orders::UnitOrderSnapshot,
    /// Buying, automation, the faction goal, research extras and Buy a city (`economy.rs`).
    pub economy: economy::EconomySnapshot,
    /// A teammate's page and an Age card's Pay page (`team.rs`).
    pub team: team::TeamSnapshot,
    /// The game moment on screen (an era, a score check, a wonder, a loss, the end), over everything else.
    pub moment: Option<crate::moments::Moment>,
    /// Moments waiting behind it, shown one at a time.
    pub moments_waiting: usize,
    /// The feedback for what the request just did to the plan (`sound::order_feel`): "commit", "queue", "purchase"...
    pub feel: Option<&'static str>,
    /// What the music is for: War or Peace, your people, your era.
    pub music: legatum_client::music::MusicChoice,
    /// The supply coins and the open supply's page (`supply.rs`).
    pub supply: supply::SupplySnapshot,
    /// What a tap or a long press on the map shows of a place that is not yours to order (`look.rs`).
    pub look: look::LookSnapshot,
    /// Names the page, the foot (its buttons, and whether the turn button ends the turn) and the selected unit. When
    /// it changes, the screens ignore taps that give an order for a moment (`NativeGame.settle`): the button under a
    /// quick second tap is no longer the one the player meant.
    pub place: String,
    /// The top bar's figures and what the turn button is about (`this_turn.rs`).
    pub top: this_turn::TopSnapshot,
    /// This turn's list, when open, and the last order while it can be undone (`turn_list.rs`).
    pub turn_list: turn_list::TurnListSnapshot,
}

/// The advisor's suggestion, with the picker row its current step rings when that picker is open.
#[derive(Debug, Serialize)]
pub struct AdvisorCard {
    #[serde(flatten)]
    pub suggestion: Suggestion,
    pub row: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct CitySummary {
    pub id: CityId,
    pub name: String,
    pub pos: Hex,
    pub population: i32,
    /// What it builds after this turn's edits.
    pub producing: Option<Named<ProductionItem>>,
}

#[derive(Debug, Serialize)]
pub struct ResearchSummary {
    pub queue: Vec<Named<TechId>>,
    pub turns_left: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct Named<T> {
    pub item: T,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Selected {
    Unit {
        id: UnitId,
        name: String,
        unit: legatum_core::UnitKind,
        /// Its painting ("units/spearman-256.png"), under the app's `terrain/` folder.
        art: Option<String>,
        pos: Hex,
        hp: i32,
        moves_left: i32,
        max_moves: i32,
        military: bool,
        /// This turn's order for the unit, if it has one.
        order: Option<Order>,
        /// Found city: None for a unit that never founds; else whether it can here, and why not.
        found: Option<FoundState>,
        /// Its other orders, its promotion and what it was told (`unit_orders.rs`).
        #[serde(flatten)]
        orders: Box<unit_orders::UnitOrders>,
    },
    City {
        id: CityId,
        name: String,
        pos: Hex,
        population: i32,
        /// The city's plan after this turn's edits, the current build first.
        queue: Vec<Named<ProductionItem>>,
        turns_to_complete: Option<i32>,
    },
}

#[derive(Debug, Serialize)]
pub struct FoundState {
    pub ok: bool,
    pub blocker: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub unit: UnitId,
    pub to: Hex,
    #[serde(flatten)]
    pub route: RoutePreview,
    /// The fight, when the move is an attack.
    pub forecast: Option<ForecastSummary>,
    /// What may stop the route this turn, in the web's words (`path.ts::routeRiskText`).
    pub risk_text: Option<String>,
    /// The risk is only a note (following a friend through a tile), not a warning.
    pub risk_calm: bool,
    /// A ranged shot: the unit stays and fires.
    pub ranged: bool,
    /// Online, the host is still working out the fight: the attack waits for its forecast.
    pub working: bool,
}

/// A local game played on the native screens.
pub struct ClientSession {
    /// The supply whose page is open (`supply.rs`).
    supply: supply::SupplyUi,
    /// The last order, while it can be undone (`turn_list.rs`).
    turn_list: turn_list::TurnListUi,
    /// The game's handle in `GAMES` (owner `CLIENT_OWNER`).
    handle: u32,
    me: u8,
    view: PlayerView,
    plan: Plan,
    selected: Option<Selection>,
    tap: Option<TapOrder>,
    /// The map tap being handled may not give an order (`Request::Tap`).
    settling: bool,
    picker: Option<Picker>,
    /// The technology whose details the Research page shows.
    tech_open: Vec<TechId>,
    /// The build whose details the Production page shows.
    build_open: Option<ProductionItem>,
    notice: Option<String>,
    last_turn: Option<Value>,
    /// The last resolved turn's report, for the report page.
    report: Option<crate::report::Report>,
    page: Option<Page>,
    /// The open city page was opened from the list of cities, so closing it goes back there; true when the city was
    /// waiting for a decision.
    city_from_list: Option<bool>,
    /// The city the list of cities came back from: the list shows its row.
    list_at: Option<CityId>,
    planner: Planner,
    /// The game's save at the start of this turn (nothing changes the game until End turn).
    turn_save: Option<String>,
    /// The game's autosaves share this id (`crate::saves`): a new one for a new or loaded game, the save's own
    /// on Continue.
    campaign: String,
    advisor: AdvisorMemory,
    /// Suggestions put off with Not now this turn.
    advisor_skipped: Vec<String>,
    advice: Advice,
    advisor_brain: Option<Box<dyn legatum_ai::Brain>>,
    /// How this game came to be, until its first `cloud_note` tells the synced games (`crate::cloud`).
    cloud_note: crate::cloud::Note,
    /// The game moments still to show (`crate::moments`), the one on screen first.
    moments: std::collections::VecDeque<crate::moments::Moment>,
    /// The films already queued this session: each plays once (`momentFilms.ts`, `eraCinematic.ts`).
    films: std::collections::HashSet<String>,
    /// What this game has introduced once already (`moments::Seen`).
    seen: crate::moments::Seen,
    /// Online: the last turn whose moments were queued.
    told_turn: Option<u64>,
    /// The id the next queued moment gets.
    next_moment: u32,
    /// What the save this game came from carried that the session does not use (rewinds, unit intros,
    /// newer fields), written back into every save so a game moving between the web and the phone keeps it.
    carried: Carried,
    /// The AI's prices for offers this turn, by the AI asked and the kind (the game does not change until End turn).
    quotes: RefCell<BTreeMap<(PlayerId, TreatyKind), Option<crate::rivals::Quote>>>,
    /// The deal being drafted and the AI's answers to its terms this turn.
    deal: RefCell<crate::deal::DealState>,
    /// The player's spoken notes for this game (`crate::feedback`), kept in its saves and uploads.
    notes: Vec<Value>,
    /// Live game feedback is on for this game: Continue turns it back on.
    feedback_on: bool,
    /// The turn whose record was last queued for upload, so one moment is queued once.
    uploaded_turn: Option<u32>,
    /// Aircraft and campaigns (`air.rs`).
    air: air::AirUi,
    /// The map's lens (`crate::lens`).
    lens: crate::lens::LensState,
    /// An online game (`crate::online`): the view comes from the host, End turn is Ready. None for a game played
    /// on this phone alone.
    online: Option<crate::online::RemoteTurn>,
    /// The unit orders' state for this turn (`unit_orders.rs`).
    unit_orders: unit_orders::UnitOrderState,
    /// The economy's open page (`economy.rs`).
    economy: economy::Economy,
    /// A Triumph's chosen veterans (`team.rs`).
    team: team::TeamUi,
    /// The open tile card, rival city or other player's unit (`look.rs`).
    look: look::LookUi,
    /// The sheet last shown on screen (`sheet_of`), so opening a new sheet plays `sheet` once and never on redraws.
    last_sheet: Option<OpenSheet>,
}

/// A sheet or decision plate whose presentation plays `sheet` when no order feedback owns the action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenSheet {
    Deal,
    War(TeamId),
    Waiting(TeamId, legatum_core::diplomacy::ProposalId),
    Campaign(CityId, bool),
}

/// The envelope fields a save carries through the native screens untouched (TS `SaveFile`'s extras).
#[derive(Clone, Debug, Default)]
struct Carried {
    /// Every "Load an earlier turn" (TS `Rewind[]`), oldest first.
    rewinds: Vec<Value>,
    unit_intros: Option<Vec<String>>,
    /// The raid film has played (the web keeps this in the browser; only this app reads it from a save).
    raid_film: bool,
    extra: serde_json::Map<String, Value>,
}

/// The save's own note that the raid film has played.
const RAID_FILM: &str = "raidFilmSeen";

/// The most rewinds a game keeps (TS `MAX_REWINDS`): the oldest go first.
const MAX_REWINDS: usize = 1000;

/// End turn refused while the connection is down; a reconnect takes it back.
const READY_WHEN_CONNECTED: &str = "You can be Ready once you are connected again.";
/// Whose view is chosen only once the whole team is out (the host refuses it before).
const WATCH_LOCKED: &str = "You can choose whose view you see once your whole team is out.";

impl Carried {
    fn from_envelope(envelope: &SaveEnvelope) -> Carried {
        let rewinds = envelope
            .rewinds
            .as_ref()
            .and_then(Value::as_array)
            .map(|list| {
                // TS `saveRewinds`: only entries that read as rewinds.
                list.iter()
                    .filter(|r| {
                        r.get("at").is_some_and(Value::is_string)
                            && r.get("from_turn").is_some_and(Value::is_u64)
                            && r.get("to_turn").is_some_and(Value::is_u64)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let skip = rewinds.len().saturating_sub(MAX_REWINDS);
        Carried {
            rewinds: rewinds.into_iter().skip(skip).collect(),
            unit_intros: envelope.unit_intros.clone(),
            raid_film: envelope.extra.get(RAID_FILM) == Some(&Value::Bool(true)),
            extra: envelope.extra.clone(),
        }
    }
}

/// One turn "Load an earlier turn" can go back to, in the words the page shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EarlierTurn {
    pub turn: u32,
    /// "3690 BC · 12 min ago".
    pub detail: String,
    /// "Turn 11 is played again. What you did in it is lost."
    pub forecast: String,
}

/// The "Load an earlier turn" page: the turn being left and the kept turns before it, newest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EarlierTurns {
    /// The turn being left and where choosing one leads (TS `leavingTurn`).
    pub leaving: String,
    pub turns: Vec<EarlierTurn>,
    /// What the page says when the list is empty.
    pub empty: String,
}

/// What a save carries besides the game and its orders: the spoken notes, and whether they were being taken.
#[derive(Default)]
struct Extras {
    notes: Vec<Value>,
    feedback_on: bool,
}

/// The turn being left, and where choosing an earlier one leads (TS `leavingTurn`). A finished game names the turn it
/// ended on, as its end plate does.
fn leaving_turn(view: &PlayerView) -> String {
    let turn = crate::moments::end_turn(view);
    if view.finished && !view.continued_after_victory {
        format!("This game ended on turn {turn}. It opens at the start of the turn you choose.")
    } else {
        format!("You are on turn {turn}. The game opens at the start of the turn you choose.")
    }
}

/// The player's empire (`seat`) is still in the game. Watching an online game, the view can be another empire's.
fn in_play(view: &PlayerView, seat: PlayerId) -> bool {
    view.players.iter().any(|p| p.id == seat && p.alive)
}

/// The view as the seat would read it (`me` and `team` its own), for what speaks to the player: the end of the game
/// seen while watching another empire.
fn as_seat(view: &PlayerView, seat: PlayerId) -> PlayerView {
    let mut view = view.clone();
    if let Some(team) = view.players.iter().find(|p| p.id == seat).map(|p| p.team) {
        view.me = seat;
        view.team = team;
    }
    view
}

/// Whether a request opens a page or a picker over the map.
fn opens_a_page(request: &str) -> bool {
    serde_json::from_str::<Value>(request).is_ok_and(|r| {
        r["m"].as_str().is_some_and(|m| {
            m.starts_with("open_")
                || matches!(m, "select_city" | "next_decision")
                || (m == "unit_order" && r["do"] == "page")
        })
    })
}

/// A new campaign id for the autosave store: `native-` and hex, unique on this phone.
fn new_campaign() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!(
        "native-{nanos:x}-{:x}",
        COUNT.fetch_add(1, Ordering::Relaxed)
    )
}

impl ClientSession {
    /// The player's view now (an online game's, as the host last sent it).
    pub(crate) fn player_view(&self) -> &PlayerView {
        &self.view
    }

    /// Start a game from GameSetup JSON (`Game::new`'s, e.g. from the engine's `standard_setup` with the
    /// second seat made AI). The player is the first human seat.
    pub fn new(setup_json: &str) -> Result<ClientSession, String> {
        Self::start(
            Game::from_setup_json(setup_json)?,
            Vec::new(),
            Extras::default(),
        )
    }

    /// Continue a saved game: a `legatum-save` envelope (the web's file and autosave format) or a bare
    /// engine save. The envelope's pending orders for the player come back if they are still valid.
    pub fn load(save: &str) -> Result<ClientSession, String> {
        match parse_envelope(save) {
            Ok(envelope) => Self::from_envelope(&envelope),
            Err(envelope_error) => match Game::from_save_json(save) {
                Ok(game) => Self::start(game, Vec::new(), Extras::default()),
                Err(_) if save.trim_start().starts_with("{\"format\"") => Err(envelope_error),
                Err(e) => Err(e),
            },
        }
    }

    fn from_envelope(envelope: &SaveEnvelope) -> Result<ClientSession, String> {
        let game = Game::from_save_json(&envelope.game)?;
        let seat = game.first_human().unwrap_or(0) as usize;
        let orders = envelope
            .pending_orders()
            .and_then(|mut seats| (seat < seats.len()).then(|| seats.swap_remove(seat)))
            .unwrap_or_default();
        // The web's save keeps the notes under the same names (app/src/store.ts `saveFile`).
        let extras = Extras {
            notes: crate::feedback::sanitize(envelope.extra.get("liveFeedback")),
            feedback_on: envelope.extra.get("liveFeedbackEnabled") == Some(&Value::Bool(true)),
        };
        let mut session = Self::start(game, orders, extras)?;
        session.carried = Carried::from_envelope(envelope);
        let shown = session.carried.unit_intros.take().unwrap_or_default();
        session.seen =
            crate::moments::Seen::opened(&session.view, &shown, session.carried.raid_film);
        Ok(session)
    }

    /// Open a save file the player chose (the web's Save to file, from any device): a new game on this
    /// phone, under a new campaign id. Refused with the player's line (the web's words, `savefile.rs`)
    /// when it is not a save, is broken, was saved under other rules, or has other human players or none.
    pub fn open_file(text: &str) -> Result<ClientSession, String> {
        use legatum_client::savefile;
        let envelope = savefile::parse_save_file(text)?;
        if savefile::human_seats(&envelope.game) > 1 {
            return Err(savefile::OTHER_PLAYERS_MESSAGE.into());
        }
        Self::from_envelope(&envelope)
            .map_err(|e| savefile::load_error_message(&e, envelope.playtest.as_deref()))
    }

    /// Open a synced game (`crate::cloud`): checked as a chosen file is, under the campaign it is synced as.
    pub fn open_synced(text: &str, campaign: &str) -> Result<ClientSession, String> {
        if !legatum_client::account::is_id(campaign) {
            return Err(crate::cloud::open_error(""));
        }
        let mut session = Self::open_file(text).map_err(|e| crate::cloud::open_error(&e))?;
        session.campaign = campaign.into();
        session.cloud_note = crate::cloud::Note::Same;
        Ok(session)
    }

    /// The `mark` request (`crate::cloud`) for this game, once it is kept in the autosaves. How the game came to be
    /// is said once: one started signed out is not claimed by signing in later.
    pub fn cloud_note(&mut self) -> String {
        let note = std::mem::take(&mut self.cloud_note);
        json!({ "m": "mark", "campaign": self.campaign, "note": note }).to_string()
    }

    /// The kept turns of this game before the one being played (`crate::saves`), newest first, in the
    /// page's words (`saved_ago` at `now_ms`, in the phone's time zone `utc_offset_s` east of UTC).
    pub fn earlier_turns(
        &self,
        dir: &std::path::Path,
        now_ms: i64,
        utc_offset_s: i32,
    ) -> EarlierTurns {
        use legatum_client::savefile::{NO_EARLIER_TURN, earlier_turn_forecast, saved_ago};
        let current = self.view.turn;
        let orders = !self.plan.orders.is_empty();
        let turns = crate::saves::game_turns(dir, &self.campaign)
            .into_iter()
            .filter(|m| m.turn < current)
            .map(|m| {
                let ago = saved_ago(&m.saved_at, now_ms, utc_offset_s);
                let year = legatum_core::calendar::calendar_label(m.turn);
                EarlierTurn {
                    turn: m.turn,
                    detail: if ago.is_empty() {
                        year
                    } else {
                        format!("{year} · {ago}")
                    },
                    forecast: earlier_turn_forecast(m.turn, current, orders),
                }
            })
            .collect();
        EarlierTurns {
            leaving: leaving_turn(&self.view),
            turns,
            empty: NO_EARLIER_TURN.into(),
        }
    }

    /// Go back to the start of an earlier kept turn of this game (TS `rewindTo`): a new session on the
    /// same campaign, so its next autosave discards the turns after it, with this rewind recorded
    /// (`rewinds`, sent with the game's record). This session is left as it was on failure.
    pub fn load_earlier(
        &self,
        dir: &std::path::Path,
        turn: u32,
        now_ms: i64,
    ) -> Result<ClientSession, String> {
        let problem = || format!("Turn {turn} could not be opened. Choose another turn.");
        let meta = crate::saves::game_turns(dir, &self.campaign)
            .into_iter()
            .find(|m| m.turn == turn && turn < self.view.turn)
            .ok_or_else(problem)?;
        let text = crate::saves::read(dir, &meta).map_err(|_| problem())?;
        let mut envelope = parse_envelope(&text).map_err(|_| problem())?;
        // The turn opens at its start: the orders kept with it are lost, as the page says and as the web does.
        envelope.pending_orders = None;
        let mut session = Self::from_envelope(&envelope).map_err(|_| problem())?;
        session.campaign = self.campaign.clone();
        session.cloud_note = crate::cloud::Note::Rewound;
        let mut rewinds = self.carried.rewinds.clone();
        rewinds.push(json!({
            "at": legatum_client::envelope::iso_timestamp(now_ms),
            "from_turn": self.view.turn,
            "to_turn": session.view.turn,
        }));
        let skip = rewinds.len().saturating_sub(MAX_REWINDS);
        session.carried.rewinds = rewinds.into_iter().skip(skip).collect();
        // The spoken notes are the game's, not the turn's: going back keeps them, as the web's rewind does.
        session.notes = self.notes.clone();
        session.feedback_on = self.feedback_on;
        // Nor does it show the raid film again.
        session.seen.raid |= self.seen.raid;
        Ok(session)
    }

    fn start(game: Game, orders: Vec<Order>, extras: Extras) -> Result<ClientSession, String> {
        let me = game
            .first_human()
            .ok_or(legatum_client::savefile::NO_HUMAN_SEAT)?;
        let view = game.player_view(me)?;
        let handle = crate::adopt(CLIENT_OWNER, game)
            .as_u64()
            .and_then(|h| u32::try_from(h).ok())
            .expect("a handle");
        let seen = crate::moments::Seen::opened(&view, &[], false);
        let mut session = ClientSession {
            supply: Default::default(),
            turn_list: Default::default(),
            handle,
            me,
            view,
            plan: Plan::default(),
            selected: None,
            tap: None,
            settling: false,
            picker: None,
            tech_open: Vec::new(),
            build_open: None,
            notice: None,
            last_turn: None,
            report: None,
            page: None,
            city_from_list: None,
            list_at: None,
            planner: Planner::Idle,
            turn_save: None,
            campaign: new_campaign(),
            advisor: AdvisorMemory::default(),
            advisor_skipped: Vec::new(),
            advice: Advice::Idle,
            advisor_brain: None,
            cloud_note: crate::cloud::Note::New,
            moments: std::collections::VecDeque::new(),
            films: std::collections::HashSet::new(),
            seen,
            told_turn: None,
            next_moment: 1,
            carried: Carried::default(),
            quotes: RefCell::new(BTreeMap::new()),
            deal: RefCell::default(),
            notes: extras.notes,
            feedback_on: extras.feedback_on,
            uploaded_turn: None,
            air: air::AirUi::default(),
            lens: Default::default(),
            online: None,
            unit_orders: Default::default(),
            look: Default::default(),
            last_sheet: None,
            economy: economy::Economy::default(),
            team: team::TeamUi::default(),
        };
        // A finished game opens on its end, as the web's end plate does.
        if session.view.finished {
            let end = crate::moments::end_moment(&session.view, None);
            session.queue_moments(vec![end]);
        }
        if !orders.is_empty() {
            // Keep the saved orders that are still valid, in order.
            let errors = session.validate(&orders)?;
            session.plan.orders = orders
                .into_iter()
                .enumerate()
                .filter(|(i, _)| !errors.iter().any(|e| e.index == *i))
                .map(|(_, o)| o)
                .collect();
        }
        session.start_planner()?;
        session.start_advice();
        session.publish_marks();
        session.last_sheet = Self::sheet_of(&session.snapshot()?);
        Ok(session)
    }

    /// A seat of an online game, from its first view and the orders the host holds for it (`crate::online`). Its
    /// handle names the view the map draws (`crate::online::publish_view`), not a game in `GAMES`.
    pub(crate) fn remote(
        view: PlayerView,
        orders: Vec<Order>,
        mut remote: crate::online::RemoteTurn,
    ) -> Result<ClientSession, String> {
        remote.sent = Some(orders.clone());
        // The host sends a (re)joined seat its own view first: its anchor is the seat.
        let view_me = view.me;
        let seen = crate::moments::Seen::opened(&view, &[], false);
        let mut session = ClientSession {
            supply: Default::default(),
            turn_list: Default::default(),
            handle: crate::next_handle(),
            me: view.me.0,
            view,
            plan: Plan::new(orders),
            selected: None,
            tap: None,
            settling: false,
            picker: None,
            tech_open: Vec::new(),
            build_open: None,
            notice: None,
            last_turn: None,
            report: None,
            page: None,
            city_from_list: None,
            list_at: None,
            planner: Planner::Off,
            turn_save: None,
            campaign: new_campaign(),
            // The host's game is never this account's to sync.
            cloud_note: crate::cloud::Note::Same,
            // Deal prices come from the host's game, which this phone does not hold: none are asked here.
            quotes: RefCell::new(BTreeMap::new()),
            deal: RefCell::default(),
            notes: Vec::new(),
            feedback_on: false,
            uploaded_turn: None,
            // Nothing is saved on this phone for an online game: the host keeps it.
            carried: Carried::default(),
            economy: economy::Economy::default(),
            air: air::AirUi::default(),
            unit_orders: Default::default(),
            look: Default::default(),
            last_sheet: None,
            moments: std::collections::VecDeque::new(),
            films: std::collections::HashSet::new(),
            seen,
            told_turn: None,
            next_moment: 1,
            // The advisor is off in online games for now (`advice_now`).
            advisor: AdvisorMemory::default(),
            advisor_skipped: Vec::new(),
            advice: Advice::Idle,
            advisor_brain: None,
            lens: Default::default(),
            online: Some(remote),
            team: team::TeamUi::default(),
        };
        // Coming back to a game that is over opens on its end, as a finished save does; to one that goes on without
        // you, on your empire's fall.
        if session.view.finished {
            let end = crate::moments::end_moment(&session.view, None);
            session.queue_moments(vec![end]);
        } else if !in_play(&session.view, view_me) {
            let fallen = crate::moments::fallen_moment(&session.view);
            session.queue_moments(vec![fallen]);
        }
        crate::online::publish_view(session.handle, &session.view);
        session.drop_campaign_orders();
        // A finished game has no orders to give, nor an empire out of it.
        if !session.view.finished && in_play(&session.view, view_me) {
            let first = next_unit_needing_orders(&session.view, &session.plan.orders, None);
            session.select(first.map(Selection::Unit));
        }
        session.publish_marks();
        session.last_sheet = Self::sheet_of(&session.snapshot()?);
        Ok(session)
    }

    /// The plan, when it is the list the host held for this seat, back to the player's own orders. A list sent at
    /// Ready also carries the campaigns' orders for their members, and left in the plan they would read as the
    /// player's: each member would leave its campaign at the next Ready. They are taken out, with the leave orders
    /// Ready adds, only when Ready on what is left gives the held list again; any other list is the plan as it was
    /// (a member's order there is the player's). Automated builds and exploring steps stay: Ready replaces them.
    fn drop_campaign_orders(&mut self) {
        let held = self.plan.orders.clone();
        let acts = |unit: UnitId| held.iter().any(|o| unit_action(o) == Some(unit));
        let member = |unit: UnitId| {
            let set = held.iter().rev().find_map(|o| match o {
                Order::SetCampaign { unit: u, city } if *u == unit => Some(*city),
                _ => None,
            });
            let before = || self.view.units.iter().find(|u| u.id == unit)?.campaign;
            set.unwrap_or_else(before).is_some()
        };
        let own: Vec<Order> = held
            .iter()
            .filter(|o| match o {
                Order::SetCampaign { unit, city: None } => !acts(*unit),
                o => !unit_action(o).is_some_and(member),
            })
            .cloned()
            .collect();
        if own.len() == held.len() {
            return;
        }
        self.plan.orders = own;
        let ready = self.orders_to_submit();
        if ready.len() != held.len() || !held.iter().all(|o| ready.contains(o)) {
            self.plan.orders = held;
        }
    }

    /// An online game's next view from the host: a new turn (with the report of the one that ended), or the same turn
    /// again after a reconnect (`resync`: the orders the host holds for this seat).
    pub(crate) fn remote_view(
        &mut self,
        view: PlayerView,
        game_id: &str,
        turn: Option<Value>,
        resync: Option<Vec<Order>>,
        watch: crate::online::seat::Watch,
    ) {
        let seat = PlayerId(self.me);
        let Some(remote) = self.online.as_mut() else {
            return;
        };
        let same_game = remote.game_id == game_id;
        if !same_game {
            self.air = air::AirUi::default();
            // Another game: the last one's plates are not its news.
            self.moments.clear();
        }
        let new_turn = !same_game || self.view.turn != view.turn;
        remote.game_id = game_id.to_string();
        // Another empire's eyes (or the whole map again): the map opens on the new view under a handle of its own,
        // with no fights carried over from the last (the observer's `set_perspective`).
        let switched = remote.watch.perspective != watch.perspective;
        remote.watch = watch;
        if switched {
            remote.fights_ms = 0.0;
        }
        if new_turn {
            remote.new_turn();
        }
        // A reconnect can skip turns: only a turn told as it ends is played on the map.
        let live = new_turn && resync.is_none();
        let mut held = false;
        match resync {
            Some(orders) if new_turn => {
                remote.sent = Some(orders.clone());
                self.plan = Plan::new(orders);
                held = true;
            }
            // The same turn after a reconnect: this phone's plan stands, and goes to the host again. Joining clears Ready.
            Some(_) => {
                remote.sent = None;
                remote.ready = false;
                remote.submit = None;
                remote.reconnected();
                if self.notice.as_deref() == Some(READY_WHEN_CONNECTED) {
                    self.notice = None;
                }
            }
            None => {}
        }
        let before = std::mem::replace(&mut self.view, view);
        if live {
            self.plan = if same_game && in_play(&self.view, seat) {
                self.next_air_plan(&before)
            } else {
                Plan::default()
            };
        } else if new_turn {
            // A reconnect may skip turns. Trust the host's orders and forget old patrols.
            self.air = air::AirUi::default();
        }
        // Out of the game before this view: only the game's end still speaks to the player.
        let was_out = same_game && !in_play(&before, seat);
        if !in_play(&self.view, seat) {
            // An empire out of the game gives no orders.
            self.plan = Plan::default();
        }
        if switched {
            let old = self.handle;
            MARKS.with(|m| m.borrow_mut().remove(&old));
            playback::forget(old);
            crate::online::forget_view(old);
            self.handle = crate::next_handle();
        }
        if held {
            self.drop_campaign_orders();
        }
        if new_turn {
            self.notice = None;
            self.quotes.borrow_mut().clear();
            self.deal.borrow_mut().new_turn();
            self.tap = None;
            self.picker = None;
            self.page = None;
            // Last turn's goal, free-technology or buy page, its aircraft aim, and its unit orders, go with it (as End turn's).
            self.economy.page = None;
            self.close_air();
            self.reset_unit_orders();
            self.selected = None;
            self.look = Default::default();
            // A finished game has no orders to give, nor an empire out of it.
            if !self.view.finished && in_play(&self.view, seat) {
                let first = next_unit_needing_orders(&self.view, &self.plan.orders, None);
                self.select(first.map(Selection::Unit));
            }
        }
        if let Some(result) = turn {
            let events = result["events"].clone();
            if live {
                let first = self.selected_unit().map(|u| u.pos);
                let fights = Playback::of(&events, &before, &self.view).then_go_to(first);
                if let Some(r) = self.online.as_mut() {
                    r.fights_ms = fights.length_ms();
                }
                playback::publish(self.handle, fights);
            }
            // The seat's own view as it planned the turn that ended; none if this phone missed that turn.
            let planned = Some(&before).filter(|b| same_game && result["turn"] == b.turn);
            let report = turn_report(planned, &self.view, &result, &events);
            // Another game's turn says nothing of what is new in this one: everyone would look newly met.
            let known = if same_game { &before } else { &self.view };
            if !same_game {
                self.seen = crate::moments::Seen::opened(&self.view, &[], false);
            }
            let moments = if was_out {
                // Watching: the view can be any empire's, and only the end is the player's.
                let won = parse_events::<legatum_core::Event>(&events)
                    .into_iter()
                    .find_map(|e| match e {
                        legatum_core::Event::GameWon { reason, .. } => Some(reason),
                        _ => None,
                    });
                (self.view.finished && !before.finished)
                    .then(|| crate::moments::end_moment(&as_seat(&self.view, seat), won.as_deref()))
                    .into_iter()
                    .collect()
            } else {
                {
                    let events = parse_events(&events);
                    crate::moments::moments(known, &self.view, &events, &mut self.seen)
                }
            };
            let feel = if was_out {
                sound::watched_turn(&parse_events(&events), &as_seat(&self.view, seat))
            } else {
                let before = same_game.then_some(&before);
                sound::turn_sounds(&parse_events(&events), before, &self.view, &moments)
            };
            // Should a turn's result arrive twice, its plates and strips are told once.
            let told = result["turn"].as_u64();
            let again = same_game && told.is_some() && self.told_turn == told;
            self.told_turn = told;
            // Whoever watches has no city of their own to hear from.
            let strips = match was_out || again {
                true => Default::default(),
                false => {
                    crate::moments::strips(known, &self.view, &parse_events(&events), &moments)
                }
            };
            if !again {
                self.queue_moments(moments);
            }
            let lines = crate::report::summary_beside(&report, TURN_LINES, &strips.told());
            self.report = Some(report);
            self.last_turn = Some(json!({
                "lines": lines,
                "strips": strips.shown,
                "strips_more": strips.more,
                "turn": result["turn"],
                "hash": result["hash"],
                "finished": result["finished"],
                "winner": result["winner"],
                "events": events,
                "feel": feel,
            }));
        } else if self.view.finished && !before.finished {
            // The game ended while this phone was away: its last turn's events are gone, but not its end.
            let end = crate::moments::end_moment(&as_seat(&self.view, seat), None);
            self.queue_moments(vec![end]);
        } else if same_game && !was_out && self.view.turn > before.turn {
            // The turn resolved while this phone was away: a War on you still raises its alarm.
            let missed = crate::moments::moments(&before, &self.view, &[], &mut self.seen);
            self.queue_moments(missed);
        }
        // Eliminated on a turn this phone was away for: that turn's events never come, so the view tells it.
        if in_play(&before, seat)
            && !in_play(&self.view, seat)
            && !self.view.finished
            && !self.moments.iter().any(|m| m.kind == "fallen")
        {
            let fallen = crate::moments::fallen_moment(&self.view);
            self.queue_moments(vec![fallen]);
        }
        crate::online::publish_view(self.handle, &self.view);
        self.publish_marks();
    }

    /// The host's answer to the orders sent: a refusal of this turn's orders is said in the notice line.
    /// The refused orders leave the plan, as a local edit refused by the core never enters it: online the check comes
    /// after the edit, so Upgrade without the Gold is queued, refused, then dropped, with the host's reason.
    pub(crate) fn remote_validation(&mut self, errors: Vec<OrderError>) {
        let orders = self.remote_plan().1;
        if let Some((line, refused)) = self
            .online
            .as_mut()
            .and_then(|r| r.validated(errors, &orders))
        {
            self.notice = Some(line);
            if !refused.is_empty() {
                self.plan.orders.retain(|o| !refused.contains(o));
                self.publish_marks();
            }
        }
    }

    pub(crate) fn remote_mut(&mut self) -> Option<&mut crate::online::RemoteTurn> {
        self.online.as_mut()
    }

    /// Watching an online game: Ready goes by itself unless this phone moves the game on (the web's `readyObserver`).
    pub(crate) fn remote_watch_ready(&mut self) {
        let seat = PlayerId(self.me);
        let Some(r) = self.online.as_mut() else {
            return;
        };
        if r.auto_ready(&self.view, seat) {
            self.plan = Plan::default();
            r.ready = true;
            r.want_ready = Some(true);
            r.submit = None;
        }
    }

    /// Watching an online game this seat is out of.
    fn watching(&self) -> bool {
        self.online.is_some() && !in_play(&self.view, PlayerId(self.me))
    }

    /// The planning turn and its orders, as they go to the host: while Ready stands on an unchanged plan, with the
    /// automated cities' builds, exploring units' steps and campaigns' orders added at Ready (the web's `toggleReady`).
    pub(crate) fn remote_plan(&self) -> (u32, Vec<Order>) {
        let submit = self.online.as_ref().and_then(|r| r.submit.as_ref());
        let orders = match submit {
            Some((base, with)) if *base == self.plan.orders => with.clone(),
            _ => self.plan.orders.clone(),
        };
        (self.view.turn, orders)
    }

    /// End turn in an online game: Ready, or back to planning.
    fn online_ready(&mut self, ready: bool) {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return;
        }
        if self.online.as_ref().is_some_and(|r| r.ready == ready) {
            return;
        }
        if self.watching() {
            // Out of the game: Ready moves the turn on, with no orders.
            self.plan = Plan::default();
            if let Some(remote) = self.online.as_mut() {
                if remote.conn == crate::online::seat::Conn::Open {
                    remote.set_ready(ready);
                    remote.submit = None;
                } else {
                    self.notice = Some(READY_WHEN_CONNECTED.into());
                }
            }
            return;
        }
        let picks = self.orders_to_submit();
        let base = self.plan.orders.clone();
        let Some(remote) = self.online.as_mut() else {
            return;
        };
        if remote.conn == crate::online::seat::Conn::Open {
            remote.set_ready(ready);
            remote.submit = ready.then_some((base, picks));
        } else {
            self.notice = Some(READY_WHEN_CONNECTED.into());
        }
    }

    /// Watching an online game: ask the host for the whole map (`who` none) or one empire's view. The host lets a
    /// seat choose once its whole team, AI teammates included, is out; its answer is a view (`remote_view`).
    fn watch_perspective(&mut self, who: Option<u8>) -> Result<(), String> {
        if let Some(p) = who
            && !self.view.players.iter().any(|q| q.id.0 == p)
        {
            return Err(format!("there is no empire {p}"));
        }
        let watching = self.watching();
        let Some(r) = self.online.as_mut() else {
            return Err("this is not an online game".into());
        };
        if !(watching && r.watch.observer && r.perspectives) {
            self.notice = Some(WATCH_LOCKED.into());
        } else if r.conn != crate::online::seat::Conn::Open {
            self.notice = Some("You can change the view once you are connected again.".into());
        } else if r.watch.perspective != who {
            r.want_perspective = Some(who);
        }
        Ok(())
    }

    /// What End turn and an online Ready submit: the plan, with automated cities choosing their builds now, as the
    /// web's Ready does; exploring units take their next step; campaigns then add their members' orders
    /// (`orders_with_campaigns` only appends to the plan), for units without an order of their own.
    fn orders_to_submit(&self) -> Vec<Order> {
        let mut submitted = self.explore_orders(self.orders_with_automation());
        let extra: Vec<Order> = self
            .orders_with_campaigns()
            .into_iter()
            .skip(self.plan.orders.len())
            .filter(|o| {
                unit_action(o).is_none_or(|u| !submitted.iter().any(|p| unit_action(p) == Some(u)))
            })
            .collect();
        submitted.extend(extra);
        submitted
    }

    /// The game's handle in `GAMES`, owner `CLIENT_OWNER`.
    pub fn handle(&self) -> u32 {
        self.handle
    }

    fn with_game<R>(&self, f: impl FnOnce(&mut Game) -> Result<R, String>) -> Result<R, String> {
        GAMES.with(|g| match g.borrow_mut().get_mut(&self.handle) {
            Some((owner, game)) if *owner == CLIENT_OWNER => f(game),
            _ => Err("this game was closed".into()),
        })
    }

    fn validate(&self, orders: &[Order]) -> Result<Vec<OrderError>, String> {
        if let Some(remote) = &self.online {
            // Online, the host validates: what it said about exactly these orders, else nothing yet.
            return Ok(remote.errors_for(orders));
        }
        let text = serde_json::to_string(orders).map_err(|e| e.to_string())?;
        let answer = self.with_game(|g| g.validate_json(self.me, &text))?;
        serde_json::from_str(&answer).map_err(|e| e.to_string())
    }

    /// The game's save as it stands (the same all turn: only End turn changes the game).
    pub fn game_save(&mut self) -> Result<String, String> {
        if let Some(save) = &self.turn_save {
            return Ok(save.clone());
        }
        if self.online.is_some() {
            return Err("The host keeps this game.".into());
        }
        let save = self.with_game(|g| Ok(g.save_json()))?;
        self.turn_save = Some(save.clone());
        Ok(save)
    }

    /// The `legatum-save` envelope for this moment, pending orders included, stamped `saved_at_ms`.
    pub fn save(&mut self, saved_at_ms: i64) -> Result<String, String> {
        let game = self.game_save()?;
        let names = self
            .view
            .players
            .iter()
            .filter(|p| p.is_human)
            .map(|p| p.name.clone())
            .collect();
        let mut pending = vec![Vec::new(); self.me as usize + 1];
        pending[self.me as usize] = self.plan.orders.clone();
        let mut envelope = build_envelope(
            game,
            EnvelopeInfo {
                turn: self.view.turn,
                names,
                saved_at_ms,
                playtest: None,
                build: None,
                pending_orders: Some(pending),
            },
        );
        let carried = &self.carried;
        envelope.rewinds =
            (!carried.rewinds.is_empty()).then(|| Value::Array(carried.rewinds.clone()));
        envelope.unit_intros = Some(self.seen.units.iter().cloned().collect());
        // Fields this build writes itself are never taken from the old save.
        envelope.extra = carried
            .extra
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    k.as_str(),
                    "playtest" | "build" | "online" | "liveFeedback" | "liveFeedbackEnabled"
                )
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if self.seen.raid {
            envelope.extra.insert(RAID_FILM.into(), Value::Bool(true));
        }
        if self.feedback_on {
            envelope
                .extra
                .insert("liveFeedbackEnabled".into(), Value::Bool(true));
        }
        if !self.notes.is_empty() {
            envelope
                .extra
                .insert("liveFeedback".into(), Value::Array(self.notes.clone()));
        }
        Ok(envelope.to_text())
    }

    /// Live game feedback is on for this game.
    pub fn feedback_on(&self) -> bool {
        self.feedback_on
    }

    pub fn set_feedback_on(&mut self, on: bool) {
        self.feedback_on = on;
    }

    /// The player's spoken notes so far.
    pub fn notes(&self) -> &[Value] {
        &self.notes
    }

    /// Keep one spoken note, stamped with this turn, `now_ms` and what the player is looking at. False when
    /// nothing is left of it once cleaned.
    pub fn add_note(&mut self, text: &str, now_ms: i64) -> bool {
        let Some(note) = crate::feedback::entry(self.view.turn, text, &self.focus(), now_ms) else {
            return false;
        };
        self.notes.push(note);
        let excess = self
            .notes
            .len()
            .saturating_sub(crate::feedback::MAX_LIVE_FEEDBACK);
        self.notes.drain(..excess);
        true
    }

    /// Take back the last note (the player said something they did not mean to keep). False if there is none.
    pub fn drop_last_note(&mut self) -> bool {
        self.notes.pop().is_some()
    }

    /// What the player is looking at (`currentFocus` in app/src/useLiveFeedback.ts): the open picker, else the
    /// selected unit or city and its tile.
    fn focus(&self) -> crate::feedback::Focus {
        use crate::feedback::Focus;
        match (self.picker, self.selected) {
            (Some(Picker::Research), _) => Focus {
                panel: Some("tech".into()),
                ..Focus::default()
            },
            (Some(Picker::Production(city)), _) => Focus {
                hex: self
                    .view
                    .cities
                    .iter()
                    .find(|c| c.id == city)
                    .map(|c| (c.pos.q, c.pos.r)),
                selection: Some(format!("city:{}", city.0)),
                panel: Some("production".into()),
            },
            (None, Some(Selection::Unit(id))) => Focus {
                hex: self
                    .view
                    .units
                    .iter()
                    .find(|u| u.id == id)
                    .map(|u| (u.pos.q, u.pos.r)),
                selection: Some(format!("unit:{}", id.0)),
                panel: Some("unit".into()),
            },
            (None, Some(Selection::City(id))) => Focus {
                hex: self
                    .view
                    .cities
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.pos.q, c.pos.r)),
                selection: Some(format!("city:{}", id.0)),
                panel: Some("city".into()),
            },
            (None, None) => Focus::default(),
        }
    }

    /// Queue this moment's record for upload in folder `dir` (`crate::feedback::queue`) when it is one of the web's
    /// checkpoints: the game's start, each of its first five ended turns, every fifth after, and its end. Returns
    /// whether a record was queued. A game with no record (a save from another version of the game) has none.
    pub fn queue_upload(&mut self, dir: &std::path::Path) -> Result<bool, String> {
        if self.online.is_some() {
            return Ok(false);
        }
        let turn = self.view.turn;
        let due = !self.view.continued_after_victory
            && (self.view.finished || crate::feedback::is_checkpoint(turn.saturating_sub(1)))
            && self.uploaded_turn != Some(turn);
        if !due {
            return Ok(false);
        }
        let Ok(archive) = self.with_game(|g| g.public_archive()) else {
            return Ok(false);
        };
        self.uploaded_turn = Some(turn);
        match crate::feedback::upload_record(&archive, &self.notes, &self.carried.rewinds)? {
            Some((id, record)) => crate::feedback::queue(dir, &id, &record).map(|_| true),
            None => Ok(false),
        }
    }

    /// The game's autosave id (`crate::saves`).
    pub fn campaign(&self) -> &str {
        &self.campaign
    }

    /// Keep this moment (this turn's orders included) in the autosave store at `dir`, stamped `saved_at_ms`.
    pub fn autosave(&mut self, dir: &std::path::Path, saved_at_ms: i64) -> Result<(), String> {
        if self.online.is_some() {
            // The host keeps an online game; a guest's phone has nothing to save.
            return Ok(());
        }
        let text = self.save(saved_at_ms)?;
        let humans: Vec<_> = self.view.players.iter().filter(|p| p.is_human).collect();
        let faction = humans
            .iter()
            .filter_map(|p| {
                serde_json::to_value(p.faction)
                    .ok()?
                    .as_str()
                    .map(str::to_string)
            })
            .collect::<Vec<_>>()
            .join(" & ");
        let meta = crate::saves::SaveMeta {
            campaign: self.campaign.clone(),
            turn: self.view.turn.max(1),
            saved_at: legatum_client::envelope::iso_timestamp(saved_at_ms),
            label: humans
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(" & "),
            faction: (!faction.is_empty()).then_some(faction),
            humans: None,
            orders: false,
            finished: self.view.finished,
        };
        crate::saves::keep(dir, &meta, &text)
    }

    /// Continue the newest game in the autosave store at `dir`: its newest turn that loads, under its own
    /// campaign id, so its next autosaves go on from it.
    pub fn continue_newest(dir: &std::path::Path) -> Result<ClientSession, String> {
        let mut why = "There is no saved game.".to_string();
        for meta in crate::saves::newest_game(dir) {
            match crate::saves::read(dir, &meta).and_then(|text| Self::load(&text)) {
                Ok(mut session) => {
                    session.campaign = meta.campaign;
                    session.cloud_note = crate::cloud::Note::Same;
                    return Ok(session);
                }
                Err(e) => why = e,
            }
        }
        Err(why)
    }

    /// Start planning this turn's AI orders on a background thread, if plan-ahead is on.
    fn start_planner(&mut self) -> Result<(), String> {
        if !matches!(self.planner, Planner::Idle) || self.view.finished || self.online.is_some() {
            return Ok(());
        }
        let source = self.with_game(|g| Ok(g.plan_source()))?;
        let thread = std::thread::Builder::new()
            .name("legatum-plan-ahead".into())
            .spawn(move || PlannedTurn::plan(source))
            .map_err(|e| e.to_string())?;
        self.planner = Planner::Running(thread);
        Ok(())
    }

    fn plan_ahead_state(&self) -> &'static str {
        match &self.planner {
            Planner::Off => "off",
            Planner::Idle => "idle",
            Planner::Running(t) if t.is_finished() => "ready",
            Planner::Running(_) => "running",
        }
    }

    /// Answer one request with the snapshot after it. A refused action is not an error: the snapshot's
    /// `notice` says why. Errors are for requests that make no sense (a closed game, bad JSON).
    pub fn call(&mut self, request: &str) -> Result<Snapshot, String> {
        let (turn, orders, sheet) = (self.view.turn, self.plan.orders.clone(), self.last_sheet);
        let mut answer = self.answer(request)?;
        let after_sheet = Self::sheet_of(&answer);
        self.last_sheet = after_sheet;
        // A new turn clears the plan: that is no order.
        if self.view.turn == turn {
            answer.feel = sound::order_feel(&orders, &self.plan.orders)
                .or((after_sheet.is_some() && after_sheet != sheet).then_some("sheet"));
        }
        Ok(answer)
    }

    /// The decision sheet currently visible on screen, matching `GameView.swift` and `TurnFoot.swift`.
    fn sheet_of(s: &Snapshot) -> Option<OpenSheet> {
        if s.moment.is_some() {
            return None;
        }
        if s.deal.is_some() {
            return Some(OpenSheet::Deal);
        }
        if let Some(prompt) = &s.unit_orders.war_prompt {
            return Some(OpenSheet::War(prompt.team));
        }
        if let Some(empire) = &s.empire
            && let Some(id) = empire.waiting_id()
        {
            return Some(OpenSheet::Waiting(empire.team, id));
        }
        let page_open = s.city_page.is_some()
            || s.research_page.is_some()
            || s.production_page.is_some()
            || s.unit_orders.unit_page.is_some()
            || s.air_page.is_some()
            || s.report.is_some()
            || s.game_report.is_some()
            || s.rivals.is_some()
            || s.empire.is_some()
            || s.ledger.is_some()
            || s.cities_page.is_some()
            || s.army_page.is_some()
            || s.turn_list.page.is_some()
            || s.supply.page.is_some()
            || s.top.gold_page.is_some()
            || s.economy.goal_plate.is_some()
            || s.economy.free_techs.is_some()
            || s.economy.goal_techs.is_some()
            || s.economy.city_buy.is_some()
            || s.team.teammate.is_some()
            || s.team.age_pay.is_some();
        let look_open = s.look.tile.is_some() || s.look.city.is_some() || s.look.unit.is_some();
        if !page_open
            && !look_open
            && s.preview.is_none()
            && s.air_aim.is_none()
            && let Some(offer) = &s.campaign_offer
        {
            return Some(OpenSheet::Campaign(offer.city, offer.joining));
        }
        None
    }

    fn answer(&mut self, request: &str) -> Result<Snapshot, String> {
        // A moment covers everything: a page tapped just as the turn resolved never opens under it.
        if !self.moments.is_empty() && opens_a_page(request) {
            return self.snapshot();
        }
        let (turn, orders) = (self.view.turn, self.plan.orders.clone());
        let done = self.dispatch(request);
        self.note_orders(turn, orders, request);
        self.keep_list();
        done?;
        self.snapshot()
    }

    /// Hand a request to the part of the session it is for.
    fn dispatch(&mut self, request: &str) -> Result<(), String> {
        if self.supply_call(request) || self.this_turn_call(request) {
            return Ok(());
        }
        let mut handled = self.production_call(request);
        if handled == Ok(false) {
            handled = self.research_call(request);
        }
        if handled == Ok(false) {
            handled = self.turn_list_call(request);
        }
        if handled == Ok(false) {
            handled = self.economy_call(request);
        }
        if handled == Ok(false) {
            handled = self.team_call(request);
        }
        if handled != Ok(false) {
            self.publish_marks();
            return handled.map(|_| ());
        }
        if self.look_call(request)? {
            self.publish_marks();
            return Ok(());
        }
        let request: Request =
            serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
        let done = self.handle_request(request);
        self.collect_advice();
        self.publish_marks();
        done
    }

    pub fn handle_request(&mut self, request: Request) -> Result<(), String> {
        // A snapshot is a poll (the advisor's, while its plan is worked out) or a redraw, not the player's act: what
        // they were told, a refusal from the host included, stays said until they do something.
        if !matches!(request, Request::Snapshot) {
            self.notice = None;
        }
        match request {
            Request::Snapshot => {}
            // A tap on the map while a picker covers the tray only puts the picker away: no order is
            // ever given with its forecast hidden.
            Request::Tap { hex, settling } => {
                // A moment covers everything: a tap that reaches the map under it does nothing. Watching, the map is
                // only looked at.
                if !self.moments.is_empty() || self.watching() {
                    // Nothing.
                } else if self.economy.page.take().is_some() {
                    // A page covers the map: a tap that reaches it only puts the page away.
                } else if self.page.is_some() {
                    self.close_page();
                } else if self.picker.take().is_some() {
                    // Only puts the picker away, over an aim too: the aim's forecast was hidden.
                } else {
                    self.settling = settling;
                    let done = if self.air_aiming() {
                        self.air_tap(hex)
                    } else {
                        self.tap(hex)
                    };
                    self.settling = false;
                    done?;
                }
            }
            Request::SelectUnit { unit } => {
                if self.own_unit(unit).is_some() {
                    self.economy.page = None;
                    self.select(Some(Selection::Unit(unit)));
                } else if !self.view.finished {
                    self.notice = Some("That unit is not yours.".into());
                }
            }
            Request::SelectCity { city } => {
                if self
                    .view
                    .cities
                    .iter()
                    .any(|c| c.id == city && c.owner == self.view.me)
                {
                    self.select(Some(Selection::City(city)));
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            Request::Deselect => self.select(None),
            Request::NextUnit => self.next_unit(),
            Request::NextDecision => self.next_decision(),
            Request::Confirm {
                unit,
                target,
                ranged,
            } => {
                let shown = (unit, target, ranged);
                if self
                    .tap
                    .is_some_and(|t| (t.unit, t.target, t.mode == TapMode::Ranged) == shown)
                {
                    self.confirm()?;
                }
            }
            Request::Found { unit, on } => self.want(Order::FoundCity { unit }, on, true)?,
            Request::Skip { unit, on } => self.want(Order::SkipUnit { unit }, on, true)?,
            Request::Sleep { unit, on } => {
                let order = Order::SleepUnit {
                    unit,
                    until_healed: false,
                };
                self.want(order, on, true)?;
            }
            Request::CancelOrder { unit } => {
                let selected = match self.selected {
                    Some(Selection::Unit(u)) => Some(u),
                    _ => None,
                };
                if let Some(u) = unit.or(selected) {
                    self.plan.clear_unit_order(u);
                }
            }
            Request::OpenProduction { city } => {
                if self
                    .view
                    .cities
                    .iter()
                    .any(|c| c.id == city && c.owner == self.view.me)
                {
                    // From the list of cities, the choice opens over its city's page.
                    if self.page == Some(Page::Cities) {
                        self.select(Some(Selection::City(city)));
                    }
                    self.picker = Some(Picker::Production(city));
                    self.build_open = None;
                    self.tap = None;
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            Request::OpenResearch => {
                self.picker = Some(Picker::Research);
                self.tap = None;
            }
            Request::ClosePicker => self.picker = None,
            Request::Build { city, item } => {
                self.edit_plan(|plan, view| plan.build(view, city, item))?;
                if self.notice.is_none() {
                    self.picker = None;
                }
            }
            Request::SetProductionQueue { city, queue } => {
                self.edit_plan(|plan, _| plan.set_production_queue(city, queue))?;
            }
            Request::SetResearchQueue { techs } => {
                self.edit_plan(|plan, view| plan.set_research_queue(techs, &view.research))?;
            }
            Request::EndTurn { ready } if self.online.is_some() => self.online_ready(ready),
            Request::WatchPerspective { who } => self.watch_perspective(who)?,
            Request::WatchPlay { on } => {
                if let Some(r) = self.online.as_mut() {
                    r.playing = on;
                }
            }
            Request::EndTurn { .. } => self.end_turn()?,
            Request::OpenRivals => {
                self.close_page();
                self.page = Some(Page::Rivals);
                self.picker = None;
                self.tap = None;
            }
            Request::OpenEmpire { team } => {
                if legatum_client::diplomacy::living_rival(&self.view, team)
                    && !legatum_client::diplomacy::unmet_team(&self.view, team)
                {
                    self.close_page();
                    self.page = Some(Page::Empire(team));
                    self.picker = None;
                    self.tap = None;
                } else {
                    self.notice = Some("You haven't met this empire yet.".into());
                }
            }
            Request::CloseRivals => self.close_page(),
            Request::Offer { team, kind } => self.offer(team, kind)?,
            Request::Answer { proposal, accept } => {
                self.diplomacy(Order::RespondToProposal {
                    proposal,
                    accept,
                    explanation: None,
                })?;
            }
            Request::DeclareWar { team } => {
                match legatum_client::diplomacy::war_declaration(&self.view, team) {
                    Ok(action) => self.diplomacy(action.order.clone())?,
                    Err(why) => self.notice = Some(why),
                }
            }
            Request::EndTreaty { team, agreement } => self.diplomacy(Order::BreakTreaty {
                with: team,
                agreement,
            })?,
            Request::GiveGold { team, amount } => {
                match legatum_client::diplomacy::gift_recipient(&self.view, team)
                    .filter(|_| legatum_client::diplomacy::can_gift_to(&self.view, team))
                {
                    // Purchases are paid first (`diplomacy::free_gold`), as on a teammate's page.
                    Some(_)
                        if amount
                            > legatum_client::diplomacy::free_gold(
                                &self.view,
                                &self.plan.orders,
                            ) =>
                    {
                        self.notice = Some("You don't have that much Gold to give.".into());
                    }
                    Some(to) if amount > 0 => {
                        self.edit_plan(|plan, _| team::add_gift(&mut plan.orders, to, amount))?;
                    }
                    Some(_) => self.notice = Some("Choose how much Gold to give.".into()),
                    None => self.notice = Some(crate::rivals::gift_refusal(&self.view, team)),
                }
            }
            Request::CancelDiplomacy { team } => {
                let view = &self.view;
                self.plan.orders.retain(|o| {
                    legatum_client::diplomacy::diplomacy_slot(view, o)
                        != Some(legatum_client::diplomacy::Slot::Team(team))
                });
            }
            Request::CancelAnswer { proposal } => self.plan.orders.retain(
                |o| !matches!(o, Order::RespondToProposal { proposal: p, .. } if *p == proposal),
            ),
            Request::CancelGift { team } => {
                let to = legatum_client::diplomacy::gift_recipient(&self.view, team);
                self.plan
                    .orders
                    .retain(|o| !matches!(o, Order::GiveGold { to: t, .. } if Some(*t) == to));
            }
            Request::OpenCity { city } => {
                self.economy.page = None;
                if self.own_city(city) {
                    self.select(Some(Selection::City(city)));
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            Request::OpenReport => {
                if self.report.is_some() {
                    self.economy.page = None;
                    // The report takes the city page's place: its city is put down.
                    if matches!(self.selected, Some(Selection::City(_))) {
                        self.select(None);
                    }
                    self.picker = None;
                    self.tap = None;
                    self.page = Some(Page::Report);
                    self.advisor.mark_seen("report");
                } else {
                    self.notice = Some("No turn has ended yet.".into());
                }
            }
            Request::OpenCities => self.open_list(Page::Cities),
            Request::OpenArmy => self.open_list(Page::Army),
            Request::ClosePage { city: Some(city) } if self.page != Some(Page::City(city)) => {}
            Request::ClosePage { .. } => match (self.page, self.city_from_list) {
                (Some(Page::City(city)), Some(waited)) if self.economy.page.is_none() => {
                    self.open_list(Page::Cities);
                    // From a city that was waiting, the list opens at its top, on the next one waiting.
                    self.list_at = (!waited).then_some(city);
                }
                _ => self.close_page(),
            },
            Request::BuyTile { city, tile, on } => {
                if self.own_city(city) {
                    self.edit_plan(|plan, _| plan.set_buy_tile(city, tile, on))?;
                } else {
                    self.notice = Some("That city is not yours.".into());
                }
            }
            Request::AdvisorMemory { memory } => {
                self.advisor = memory;
                self.start_advice();
            }
            Request::AdvisorSeen { id } => self.advisor.mark_seen(&id),
            Request::AdvisorSkip { id } => {
                if !self.advisor_skipped.contains(&id) {
                    self.advisor_skipped.push(id);
                }
            }
            Request::AdvisorOn { on } => {
                self.advisor.enabled = on;
                self.start_advice();
            }
            Request::AdvisorReset => self.advisor.practice.clear(),
            request @ (Request::OpenAir { .. }
            | Request::AimAir { .. }
            | Request::StopAim
            | Request::AirStrike { .. }
            | Request::AirHeal { .. }
            | Request::AirRecon { .. }
            | Request::Rebase { .. }
            | Request::UpgradeAircraft { .. }
            | Request::HoldAir { .. }
            | Request::CancelAirOrder { .. }
            | Request::PromoteAircraft { .. }
            | Request::DisbandAircraft { .. }
            | Request::SetCampaign { .. }
            | Request::LaunchCampaign
            | Request::DeclineCampaign) => self.air_request(request)?,
            Request::SetLens { lens } => {
                let unit = self.selected_unit().map(|u| u.id);
                self.lens.set(&self.view, unit, lens);
            }
            Request::OpenDeal { team, kind, gold } => {
                if legatum_client::diplomacy::living_rival(&self.view, team)
                    && !legatum_client::diplomacy::unmet_team(&self.view, team)
                {
                    self.deal.borrow_mut().draft =
                        Some(crate::deal::Draft::open(&self.view, team, kind, gold));
                    self.page = Some(Page::Deal(team));
                } else {
                    self.notice = Some("You haven't met this empire yet.".into());
                }
            }
            Request::DealKind { kind } => {
                if let Some(d) = self.deal.borrow_mut().draft.as_mut() {
                    d.kind = Some(kind);
                }
            }
            Request::DealTerm { key, mine, amount } => {
                let sign = if mine { 1 } else { -1 };
                if let Some(d) = self.deal.borrow_mut().draft.as_mut() {
                    match key.as_str() {
                        "gold" => d.gold = legatum_client::deals::clamp_gold(amount * sign),
                        "gpt" => d.gpt = legatum_client::deals::clamp_gpt(amount * sign),
                        "food" => {
                            d.food = legatum_client::deals::clamp_food(amount.saturating_mul(sign))
                        }
                        name => {
                            if let Ok(r) = serde_json::from_value(Value::String(name.into())) {
                                d.set_resource(r, amount * sign);
                            }
                        }
                    }
                }
            }
            Request::DealTakeIt => {
                let page = self.deal_page();
                let price = page
                    .as_ref()
                    .filter(|p| p.ask || p.use_price)
                    .and_then(|_| self.deal_price());
                match (price, self.deal.borrow_mut().draft.as_mut()) {
                    (Some(gold), Some(d)) => d.gold = legatum_client::deals::clamp_gold(gold),
                    _ => self.notice = Some("They have no price for these terms.".into()),
                }
            }
            Request::OfferDeal => {
                let draft = self.deal.borrow().draft.clone();
                if let Some(d) = draft {
                    match crate::deal::offer_order(&self.view, &self.plan.orders, &d) {
                        Ok(order) => {
                            self.diplomacy(order)?;
                            if self.notice.is_none() {
                                self.deal.borrow_mut().draft = None;
                                self.page = Some(Page::Empire(d.team));
                            }
                        }
                        Err(why) => self.notice = Some(why),
                    }
                }
            }
            Request::CloseDeal => {
                let draft = self.deal.borrow_mut().draft.take();
                self.page = draft.map(|d| Page::Empire(d.team));
            }
            Request::OpenLedger => {
                self.close_page();
                self.page = Some(Page::Ledger);
                self.picker = None;
                self.tap = None;
            }
            Request::PledgeCoalition | Request::JoinCoalition => {
                let pledge = matches!(request, Request::PledgeCoalition);
                let view = &self.view;
                let next = legatum_client::coalition::coalition_target(view).and_then(|r| {
                    let allies =
                        legatum_client::coalition::coalition_allies(view, &self.plan.orders, &r);
                    if pledge {
                        Some(legatum_client::coalition::pledge_orders(
                            &self.plan.orders,
                            r.team,
                        ))
                    } else {
                        legatum_client::coalition::join_orders(view, &self.plan.orders, &r, &allies)
                    }
                });
                match next {
                    Some(orders) => self.edit_plan(|plan, _| plan.orders = orders)?,
                    None => {
                        self.notice = Some("No empire is running away with the race now.".into())
                    }
                }
            }
            Request::CancelCoalition { part, team } => {
                crate::deal::cancel_part(&mut self.plan.orders, &part, team);
            }
            Request::DismissMoment {
                id,
                rest,
                act,
                later,
            } => {
                if id.is_none() || id == self.moments.front().map(|m| m.id) {
                    self.dismiss_moment(act, later)?;
                    if rest {
                        self.moments.retain(|m| m.must_be_read());
                    }
                }
            }
            Request::ShowEnd => {
                if self.page == Some(Page::GameReport) {
                    self.page = None;
                }
                if self.view.finished
                    && !self
                        .moments
                        .iter()
                        .any(|m| matches!(m.kind, "victory" | "defeat" | "draw"))
                {
                    let mut end = crate::moments::end_moment(&self.view, None);
                    end.replay = true;
                    end.film = None;
                    self.queue_moments(vec![end]);
                }
            }
            Request::CancelAgePayment => self
                .plan
                .orders
                .retain(|o| Self::age_payment_era(o).is_none()),
            Request::UnitOrder(request) => self.unit_order(request)?,
            Request::Rename { unit, name } => self.rename(unit, &name)?,
            Request::CancelRename { unit } => {
                legatum_client::unit_orders::clear_rename(&mut self.plan.orders, unit);
            }
            Request::CancelPromotion { unit } => {
                legatum_client::unit_orders::clear_promotion(&mut self.plan.orders, unit);
            }
            Request::PlanAhead { on } => {
                if !on {
                    // A plan still running is let go: End turn plans as usual, the same orders.
                    self.planner = Planner::Off;
                } else if matches!(self.planner, Planner::Off) {
                    self.planner = Planner::Idle;
                    self.start_planner()?;
                }
            }
        }
        Ok(())
    }

    /// Queue a diplomatic order in its slot (one per empire per turn: it replaces the one queued there), kept
    /// only if the core accepts it.
    fn diplomacy(&mut self, order: Order) -> Result<(), String> {
        self.edit_plan(|plan, view| {
            plan.orders = legatum_client::diplomacy::queue_diplomacy(view, &plan.orders, order);
        })
    }

    /// Offer `kind` to `team` at the AI's price now; refused with its reason when it would not agree.
    fn offer(&mut self, team: TeamId, kind: TreatyKind) -> Result<(), String> {
        let row =
            crate::rivals::offer_row(&self.view, &self.plan.orders, team, kind, &mut |ai, k| {
                self.quote(ai, k)
            });
        match row {
            Some((_, Some(order))) => self.diplomacy(order),
            Some((row, None)) => {
                self.notice = Some(row.note.unwrap_or_else(|| crate::rivals::REFUSED.into()));
                Ok(())
            }
            None => {
                self.notice = Some(
                    legatum_client::diplomacy::relation_misfit(&self.view, team, kind).map_or_else(
                        || {
                            format!(
                                "{} can't be offered to them now.",
                                legatum_client::diplomacy::treaty_name(kind)
                            )
                        },
                        str::to_string,
                    ),
                );
                Ok(())
            }
        }
    }

    /// The open deal table.
    fn deal_page(&self) -> Option<crate::deal::DealPage> {
        let Some(Page::Deal(_)) = self.page else {
            return None;
        };
        let draft = self.deal.borrow().draft.clone()?;
        Some(crate::deal::deal_page(
            &self.view,
            &self.plan.orders,
            &draft,
            &mut |ai, kind, gpt, food, res| self.deal_quote(ai, kind, gpt, food, res),
        ))
    }

    /// Their price for the draft's terms (positive: you pay), when they would agree.
    fn deal_price(&self) -> Option<i32> {
        let d = self.deal.borrow().draft.clone()?;
        let ai = legatum_client::deals::ai_deal_target_for_terms(&self.view, d.team, &d.resources)?;
        let q = self.deal_quote(ai, d.kind?, d.gpt, d.food, &d.resources)?;
        (q.acceptable && !q.no_answer && !q.unavailable).then_some(q.gold)
    }

    /// The AI `ai`'s answer to an offer of `kind` with these Gold a turn and leases (asked once per terms a turn).
    fn deal_quote(
        &self,
        ai: PlayerId,
        kind: TreatyKind,
        gpt: i32,
        food: i32,
        resources: &[legatum_core::diplomacy::ResourceTerm],
    ) -> Option<legatum_client::deals::DealQuote> {
        if self.online.is_some() {
            // As `quote` below: the phone cannot ask the host, and the table says so.
            return Some(legatum_client::deals::DealQuote {
                unavailable: true,
                ..Default::default()
            });
        }
        self.deal
            .borrow_mut()
            .quote(ai, kind, gpt, food, resources, |kind_json, res_json| {
                self.with_game(|g| {
                    g.suggest_trade_gold_json(self.me, ai.0, kind_json, gpt, res_json, food)
                })
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
            })
    }

    /// The AI `ai`'s price for our offer of `kind` (asked once a turn).
    fn quote(&self, ai: PlayerId, kind: TreatyKind) -> Option<crate::rivals::Quote> {
        if let Some(q) = self.quotes.borrow().get(&(ai, kind)) {
            return q.clone();
        }
        if self.online.is_some() {
            // The host holds the AI empires' minds, and the phone does not ask it for prices yet
            // (plans/native-client.md: deal quotes): say so rather than "Would not accept".
            return Some(crate::rivals::Quote {
                acceptable: false,
                gold: 0,
                affordable: false,
                no_answer: false,
                unavailable: false,
                reason: Some(crate::rivals::NO_LIVE_PRICE.into()),
                blocked: true,
            });
        }
        let kind_json = serde_json::to_string(&kind).ok()?;
        let q = self
            .with_game(|g| g.suggest_deal_gold_json(self.me, ai.0, &kind_json, 0))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        self.quotes.borrow_mut().insert((ai, kind), q.clone());
        q
    }

    /// Your unit `id`, while the game goes on: a finished game selects no unit, so it offers no order or forecast.
    fn own_unit(&self, id: UnitId) -> Option<&UnitView> {
        self.view
            .units
            .iter()
            .find(|u| u.id == id && u.owner == self.view.me && !self.view.finished)
    }

    fn selected_unit(&self) -> Option<&UnitView> {
        match self.selected {
            Some(Selection::Unit(id)) => self.own_unit(id),
            _ => None,
        }
    }

    fn own_city(&self, city: CityId) -> bool {
        self.view
            .cities
            .iter()
            .any(|c| c.id == city && c.owner == self.view.me)
    }

    /// Open the list of your cities or of your units, in place of any other page.
    fn open_list(&mut self, page: Page) {
        self.economy.page = None;
        self.close_page();
        self.page = Some(page);
        self.list_at = None;
        self.picker = None;
        self.tap = None;
    }

    /// Selecting your city opens its page; selecting anything else closes it, or the list it was chosen from.
    fn select(&mut self, selection: Option<Selection>) {
        self.look = Default::default();
        if self.selected != selection {
            self.tap = None;
        }
        self.selected = selection;
        if selection.is_some() {
            self.close_air();
            if self.page == Some(Page::Air) {
                self.page = None;
            }
        }
        match selection {
            Some(Selection::City(c)) => {
                self.city_from_list = match self.page {
                    Some(Page::Cities) => Some(crate::lists::city_waits(&self.view, &self.plan, c)),
                    Some(Page::City(open)) if open == c => self.city_from_list,
                    _ => None,
                };
                self.page = Some(Page::City(c));
            }
            _ if matches!(
                self.page,
                Some(Page::City(_) | Page::Unit(_) | Page::Cities | Page::Army | Page::ThisTurn)
            ) =>
            {
                self.page = None;
            }
            _ => {}
        }
    }

    /// The Age an order pays the card of, if it is a payment.
    pub(super) fn age_payment_era(order: &Order) -> Option<u8> {
        match order {
            Order::Action {
                action: legatum_core::orders::Action::PayAgeCard { era, .. },
            } => Some(*era),
            _ => None,
        }
    }

    /// Queue moments behind any still waiting, a new alarm ahead of all but the one on screen; a film already queued
    /// this session is left out.
    fn queue_moments(&mut self, moments: Vec<crate::moments::Moment>) {
        let waiting = self.moments.len() > 1;
        let mut next = 1;
        for mut m in moments {
            if let Some(film) = m.film.take()
                && self.films.insert(film.clone())
            {
                m.film = Some(film);
            }
            // Online, the way out leads to the list of games, not the title (the web's plate says the same).
            if self.online.is_some() && m.later_action == Some("title") {
                m.later = Some("Leave game");
            }
            // Your empire's fall online: the map is watched from here on (the web's "Watch the rest of the game").
            if self.online.is_some() && m.kind == "fallen" {
                m.primary = "Watch the rest of the game".into();
            }
            m.id = self.next_moment;
            self.next_moment += 1;
            if waiting && m.alarm() {
                self.moments.insert(next, m);
                next += 1;
            } else {
                self.moments.push_back(m);
            }
        }
        // An alarm leaves the map on the danger: meeting an empire behind it does not take the map away again.
        if self.moments.iter().any(|m| m.alarm() && m.at.is_some()) {
            for m in self.moments.iter_mut().filter(|m| m.kind == "meeting") {
                (m.at, m.action) = (None, None);
            }
        }
    }

    fn dismiss_moment(&mut self, act: bool, later: bool) -> Result<(), String> {
        let Some(mut m) = self.moments.pop_front() else {
            return Ok(());
        };
        if !self.moments.is_empty() {
            m = m.with_more_behind();
        }
        if let (true, Some("diplomacy"), Some(team)) = (later, m.later_action, m.team) {
            self.close_page();
            self.page = Some(Page::Empire(team));
            self.picker = None;
            self.tap = None;
        }
        if !act {
            return Ok(());
        }
        if let (Some("pay"), Some(era)) = (m.action, m.era) {
            // Paid when the turn ends, like any order; one payment a turn, so it replaces any other queued (a
            // moment reopened from the dock pays the same way); a card the rules refuse says why.
            return self.edit_plan(|plan, _| {
                plan.orders =
                    legatum_client::age_cards::pay_age_card(&plan.orders, era, Vec::new());
            });
        }
        // A Triumph chooses its veterans on the card's Pay page.
        if let (Some("choose_veterans"), Some(era)) = (m.action, m.era) {
            return self
                .team_call(&json!({ "m": "open_age_pay", "era": era }).to_string())
                .map(|_| ());
        }
        match (m.action, m.city) {
            (Some("race"), _) => {
                self.close_page();
                self.page = Some(Page::Rivals);
                self.picker = None;
                self.tap = None;
            }
            (Some("research"), _) => {
                self.close_page();
                self.page = None;
                self.picker = Some(Picker::Research);
                self.tap = None;
            }
            (Some("production"), Some(city)) if self.own_city(city) => {
                self.close_page();
                self.page = None;
                self.picker = Some(Picker::Production(city));
                self.tap = None;
            }
            (Some("game_report"), _) => {
                self.close_page();
                self.picker = None;
                self.tap = None;
                self.page = Some(Page::GameReport);
            }
            _ => {}
        }
        Ok(())
    }

    /// Put the open page away; a city page puts its city (and its open picker) down too.
    fn close_page(&mut self) {
        if self.economy.page.take().is_some() || self.supply.page.take().is_some() {
            return;
        }
        match self.page.take() {
            Some(Page::City(_)) => {
                self.picker = None;
                self.select(None);
            }
            Some(Page::Air) => self.close_air(),
            Some(Page::AgePay(_)) => self.close_age_pay(),
            _ => {}
        }
    }

    /// Select what stands on `hex`: a repeat tap goes round your units (military first), then the city, then other
    /// players' units, and wraps (`legatum_client::cycle`, the web's `tileCycle`); a lone unit stays selected. What is
    /// not yours opens its look (`look.rs`).
    fn select_at(&mut self, hex: Hex) {
        let current = match self.selected {
            Some(Selection::Unit(u)) => Some(CycleEntry::Unit(u)),
            Some(Selection::City(c)) => Some(CycleEntry::City(c)),
            None => None,
        };
        // A look open over a Settler still in hand goes on from the look.
        let current = self.look.entry().or(current);
        // A finished game selects no unit (`own_unit`): only the city on the tile, whoever holds it.
        let next = if self.view.finished {
            self.view
                .cities
                .iter()
                .find(|c| c.pos == hex)
                .map(|c| CycleEntry::City(c.id))
        } else {
            next_in_cycle(&self.view, hex, current)
        };
        // A running campaign's target city (its ring on the map) selects the campaign's first unit.
        let campaign = self.campaign_first_unit_at(hex);
        if campaign.is_none() && next.is_some_and(|e| self.open_look(e)) {
            return;
        }
        // Yours, or the campaign's city.
        let next = next.filter(|_| campaign.is_none());
        self.select(match next {
            Some(CycleEntry::Unit(u)) => Some(Selection::Unit(u)),
            Some(CycleEntry::City(c)) => Some(Selection::City(c)),
            None => campaign.map(Selection::Unit),
        });
    }

    fn tap(&mut self, hex: Hex) -> Result<(), String> {
        self.look.close_tile();
        let asked = self.unit_orders.war_prompt_open();
        if self.unit_order_tap(hex)? {
            // A tap that only puts the Declare War page away leaves the tray it came from.
            if !asked {
                self.look = Default::default();
            }
            return Ok(());
        }
        let Some(unit) = self.selected_unit() else {
            self.select_at(hex);
            return Ok(());
        };
        let view = self.planning_view();
        let intent = pointer_intent(&view, Some(unit), hex, TapMode::Normal);
        let tap = map_tap(
            &view,
            &self.plan.orders,
            Some(unit),
            self.tap.as_ref(),
            self.me,
            TapMode::Normal,
            hex,
            false,
        );
        match tap {
            // Another tap on the unit's own tile goes on to what else is there (its city).
            MapTap::Select => {
                if intent == PointerIntent::None {
                    self.tap = None;
                }
                self.select_at(hex);
            }
            MapTap::Preview { order } => {
                self.look = Default::default();
                self.tap = Some(order);
            }
            // The second tap on the previewed tile.
            MapTap::Order { .. } => self.confirm()?,
            MapTap::Unreachable => {
                let reason = shelter_notice(&view, hex).unwrap_or("It can't get there.");
                self.tap = None;
                self.notice = Some(reason.into());
            }
            MapTap::Peaceful => {
                self.tap = None;
                self.notice = Some("You are at Peace with them: declare War first.".into());
            }
            // Shots are the unit orders' (`unit_order_tap`); nothing here clears an order.
            MapTap::NoShot | MapTap::Clear => {}
        }
        Ok(())
    }

    /// The route `unit` would take to `to`, with this turn's other orders (its own order is replaced), planned as the
    /// web orders it: round known enemy reach and through friends sure to clear their tile (`player_route`).
    fn route(&self, unit: UnitId, to: Hex) -> RoutePreview {
        let others: Vec<Order> = self
            .plan
            .orders
            .iter()
            .filter(|o| unit_action(o) != Some(unit))
            .cloned()
            .collect();
        player_route(&self.planning_view(), &others, unit, to)
    }

    /// Whether the previewed tap is an attack: a shot, or a move onto an enemy, one of a War declared this turn too.
    fn is_attack(&self, tap: &TapOrder) -> bool {
        tap.mode == TapMode::Ranged
            || legatum_client::unit_orders::route_ends_in_attack(
                &self.view,
                &self.plan.orders,
                tap.target,
            )
    }

    /// The tiles the player is being asked about, which the map keeps in sight (`map.rs` `show_subject`): a previewed
    /// move's destination, or an attack's unit and then its target; else the place whose card is open. The last one
    /// matters most.
    fn subject(&self) -> Vec<Hex> {
        let Some(tap) = self.tap else {
            return self.looked_at().into_iter().collect();
        };
        let unit = self.own_unit(tap.unit).filter(|_| self.is_attack(&tap));
        unit.map(|u| u.pos)
            .into_iter()
            .chain([tap.target])
            .collect()
    }

    fn confirm(&mut self) -> Result<(), String> {
        let Some(tap) = self.tap else {
            self.notice = Some("Tap where it should go first.".into());
            return Ok(());
        };
        let ranged = tap.mode == TapMode::Ranged;
        // The strip says "Working out the fight…": no attack goes in before its forecast has been seen.
        if self.is_attack(&tap)
            && self.working_out(tap.unit, tap.target, ranged, None)
            && (ranged || self.route(tap.unit, tap.target).turns <= 1)
        {
            return Ok(());
        }
        let order = confirmed_order(&self.planning_view(), &self.plan.orders, &tap);
        let Some(order) = order else {
            self.tap = None;
            let reason =
                shelter_notice(&self.planning_view(), tap.target).unwrap_or("It can't get there.");
            self.notice = Some(reason.into());
            return Ok(());
        };
        self.give(tap.unit, order)
    }

    /// Queue a unit's order; on success the next unit waiting for orders is selected.
    fn give(&mut self, unit: UnitId, order: Order) -> Result<(), String> {
        if self.settling {
            return Ok(());
        }
        self.edit_plan(|plan, _| {
            plan.set_unit_order(order).expect("a unit action");
        })?;
        if self.notice.is_none() {
            self.tap = None;
            let next = next_unit_needing_orders(&self.view, &self.plan.orders, Some(unit));
            self.select(next.map(Selection::Unit));
        }
        Ok(())
    }

    /// Apply an edit to the plan, kept only if the core accepts the orders it adds or changes. Once the game is over
    /// none is, whichever page asks: no turn would carry it out.
    fn edit_plan(&mut self, edit: impl FnOnce(&mut Plan, &PlayerView)) -> Result<(), String> {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return Ok(());
        }
        let mut next = self.plan.clone();
        edit(&mut next, &self.view);
        let before = self.validate(&self.plan.orders)?;
        let refused_before: Vec<&Order> = before
            .iter()
            .filter_map(|e| self.plan.orders.get(e.index))
            .collect();
        let after = self.validate(&next.orders)?;
        let new_error = after.iter().find(|e| {
            next.orders
                .get(e.index)
                .is_none_or(|order| !refused_before.contains(&order))
        });
        match new_error {
            Some(e) => self.notice = Some(e.message.clone()),
            None => self.plan = next,
        }
        Ok(())
    }

    /// The first decision left, as the web's Next: a city's build or the research opens its
    /// picker; for units, the first waiting one unless a waiting unit is already in hand, then the
    /// sweep goes on from it (so Next reaches every waiting unit, not two in turn). With the only
    /// waiting unit in hand nothing changes; the screens re-centre on it.
    fn next_decision(&mut self) {
        // From This turn, the list goes first: what Next opens would stay under it.
        if self.page == Some(Page::ThisTurn) {
            self.page = None;
        }
        let decisions = self.decisions();
        let Some(first) = decisions.first() else {
            return;
        };
        if matches!(first, Decision::Unit { .. })
            && self.selected_unit().is_some_and(|u| {
                decisions
                    .iter()
                    .any(|d| matches!(d, Decision::Unit { id, .. } if *id == u.id))
            })
        {
            self.next_unit();
        } else {
            self.open_decision(first);
        }
    }

    /// Go to one decision: its page or picker, or the unit in hand.
    fn open_decision(&mut self, decision: &Decision) {
        self.look = Default::default();
        match decision {
            // An offer or a call to answer opens the page of the empire it is from.
            Decision::Diplomacy { team, .. } => {
                self.close_page();
                self.page = Some(Page::Empire(*team));
                self.tap = None;
            }
            Decision::City { id, .. } => {
                self.picker = Some(Picker::Production(*id));
                self.tap = None;
            }
            Decision::Research { .. } => {
                self.picker = Some(Picker::Research);
                self.tap = None;
            }
            Decision::Air { id, .. } => {
                let id = *id;
                self.open_air(id);
            }
            Decision::FreeTechs { .. } => {
                let chosen = legatum_client::goals::ordered_free_techs(&self.plan.orders)
                    .unwrap_or_default();
                self.picker = None;
                self.tap = None;
                self.economy.page = Some(economy::EconomyPage::FreeTechs { chosen });
            }
            Decision::Unit { id, .. } => self.select(Some(Selection::Unit(*id))),
            // The unit's tray is the choice, put off this turn or not. It is the only way from the map to a unit held in
            // a captured city, which taps skip (`cycle.rs`).
            Decision::Promotion { id, .. } => {
                self.unit_orders.show_promotion(*id);
                self.select(Some(Selection::Unit(*id)));
            }
        }
    }

    fn next_unit(&mut self) {
        let current = self.selected_unit().map(|u| u.id);
        match next_unit_needing_orders(&self.view, &self.plan.orders, current) {
            Some(u) => self.select(Some(Selection::Unit(u))),
            None => self.notice = Some("Every unit has its orders.".into()),
        }
    }

    fn end_turn(&mut self) -> Result<(), String> {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return Ok(());
        }
        // Wall times in ms for the readout and the measurements (never fed back into the game).
        let ms = |since: Instant| since.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let planner = std::mem::replace(&mut self.planner, Planner::Idle);
        let mut planned_ahead = false;
        match planner {
            Planner::Running(thread) => {
                // Waits only if the player ended the turn before the plan was ready.
                if let Ok(planned) = thread.join() {
                    planned_ahead = self.with_game(|g| Ok(g.adopt_planned_turn(planned)))?;
                }
            }
            Planner::Off => self.planner = Planner::Off,
            Planner::Idle => {}
        }
        let wait_ms = ms(start);
        let step = Instant::now();
        let orders = json!({ self.me.to_string(): self.orders_to_submit() }).to_string();
        let result = self.with_game(|g| g.end_turn_json(&orders))?;
        let mut result: Value = serde_json::from_str(&result).map_err(|e| e.to_string())?;
        let resolve_ms = ms(step);
        let step = Instant::now();
        let after = self.with_game(|g| g.player_view(self.me))?;
        let before = std::mem::replace(&mut self.view, after);
        let view_ms = ms(step);
        // The routines this turn practised (TS `practise`), then the new turn's advice.
        let practised = legatum_client::advisor::practised(&before, &self.plan.orders);
        self.advisor.practise(&practised);
        // Once a unit is promoted, the lesson is learned (TS `discoveriesUsed`).
        let promoted = |o: &Order| matches!(o, Order::PromoteUnit { .. });
        if self.plan.orders.iter().any(promoted) {
            self.advisor.mark_seen("promotion");
        }
        self.advisor_skipped.clear();
        if let Advice::Running(_) = std::mem::replace(&mut self.advice, Advice::Idle) {
            // A plan still running is let go (its brain with it): End turn never waits for advice.
        }
        self.plan = self.next_air_plan(&before);
        self.reset_unit_orders();
        self.selected = None;
        self.look = Default::default();
        self.tap = None;
        self.picker = None;
        self.page = None;
        self.close_air();
        self.economy.page = None;
        self.quotes.borrow_mut().clear();
        self.deal.borrow_mut().new_turn();
        self.turn_save = None;
        let step = Instant::now();
        self.start_planner()?;
        let plan_start_ms = ms(step);
        self.start_advice();
        let events = result["events_by_player"][self.me.to_string()].take();
        let step = Instant::now();
        playback::publish(self.handle, Playback::of(&events, &before, &self.view));
        let playback_ms = ms(step);
        let report = turn_report(Some(&before), &self.view, &result, &events);
        let seen = parse_events(&events);
        let moments = crate::moments::moments(&before, &self.view, &seen, &mut self.seen);
        let feel = sound::turn_sounds(&seen, Some(&before), &self.view, &moments);
        let strips = crate::moments::strips(&before, &self.view, &parse_events(&events), &moments);
        self.queue_moments(moments);
        let lines = crate::report::summary_beside(&report, TURN_LINES, &strips.told());
        self.report = Some(report);
        self.last_turn = Some(json!({
            "lines": lines,
            "strips": strips.shown,
            "strips_more": strips.more,
            "turn": result["turn"],
            "hash": result["hash"],
            "finished": result["finished"],
            "winner": result["winner"],
            "events": events,
            "feel": feel,
            "planned_ahead": planned_ahead,
            "ms": {
                "total": ms(start),
                "wait": wait_ms,
                "resolve": resolve_ms,
                "view": view_ms,
                // Handing the state to the background plan.
                "plan_start": plan_start_ms,
                // Working out what the map plays of the fights.
                "playback": playback_ms,
            },
        }));
        Ok(())
    }

    /// The overlay's marks for this moment: the selection, the selected unit's reach and its previewed (or ordered)
    /// route, or standing destination, and lines to where the other units' pending orders go (`map/MapCards.tsx`
    /// `pathInfo`, `MapCanvas.tsx` `pendingLines`).
    pub fn marks(&self) -> Marks {
        let pointer = legatum_client::marks::Pointer {
            selected: self
                .selected
                .map(|s| match s {
                    Selection::Unit(id) => Picked::Unit(id),
                    Selection::City(id) => Picked::City(id),
                })
                .or(self.look.city().map(Picked::City)),
            tap: self.tap,
            hover: self.look_ring(),
            mode: TapMode::Normal,
            ..Default::default()
        };
        // An aircraft's order is drawn from its base (`air.rs`).
        // An order that will fail draws no line, and its unit's badge says so.
        let errors: Vec<usize> = self
            .validate(&self.plan.orders)
            .unwrap_or_default()
            .iter()
            .map(|e| e.index)
            .collect();
        let turn = legatum_client::marks::turn_marks_with(
            &self.planning_view(),
            &self.plan.orders,
            &errors,
            &pointer,
            |o| legatum_client::air::air_order_line(&self.view, o),
        );
        let unit = self.selected_unit();
        let advisor = self
            .advice_now()
            .and_then(|s| match s.steps.get(s.current)?.target {
                Some(AdvisorTarget::Tile { hex }) => Some(hex),
                _ => None,
            });
        Marks {
            advisor,
            air: self.air_marks(),
            coverage: self
                .lens
                .coverage(&self.view, unit.map(|u| u.id), &self.plan.orders),
            campaigns: legatum_client::campaigns::campaign_targets(&self.view, &self.plan.orders),
            camps: legatum_render::overlay::camp_marks(&self.view),
            // Aiming an aircraft is its own question: a Settle badge could cover a target's ring, and the aim bar has no
            // room for the lens's key.
            settle: if self.air_aiming() {
                Vec::new()
            } else {
                self.lens
                    .marks(&self.view, unit.map(|u| u.id), &self.plan.orders)
            },
            ..Marks::of_turn(turn.with_tags(self.target_tags()))
        }
    }

    /// The phone's target tags (`map/targetTags.ts` `unitTags`): on each target the selected unit can hit, nearest
    /// first, the expected result of the attack as the forecast strip counts it. A game played online asks its host
    /// for each forecast, so it shows none yet.
    fn target_tags(&self) -> Vec<legatum_client::marks::TargetTag> {
        let Some(u) = self.selected_unit().filter(|_| self.online.is_none()) else {
            return Vec::new();
        };
        let view = self.planning_view();
        let wars = legatum_client::diplomacy::queued_war_teams(&self.view, &self.plan.orders);
        let Ok(wars) = serde_json::to_string(&wars) else {
            return Vec::new();
        };
        legatum_client::marks::land_targets(&view, u)
            .into_iter()
            .filter_map(|(to, ranged)| {
                let mode = if ranged { "Ranged" } else { "Melee" };
                let answer = self
                    .with_game(|g| {
                        g.forecast_json_with_promotions(
                            self.me,
                            u.id.0,
                            to.q,
                            to.r,
                            mode,
                            None,
                            Some(&wars),
                        )
                    })
                    .ok()?;
                let f = serde_json::from_str::<Option<BattleForecast>>(&answer)
                    .ok()
                    .flatten()?;
                let n = legatum_client::fight::fight_card(&view, u, to, &f, None, 0).numbers;
                Some(legatum_client::marks::target_tag(
                    to, &f, n.win, n.loss, n.dealt, n.walls,
                ))
            })
            .collect()
    }

    /// Publish the marks for the map, bumping their version if they changed.
    fn publish_marks(&self) {
        let marks = self.marks();
        let subject = self.subject();
        let focus = Focus {
            selected_unit: match self.selected {
                Some(Selection::Unit(id)) => Some(id),
                _ => None,
            },
            selected_city: match self.selected {
                Some(Selection::City(id)) => Some(id),
                _ => None,
            },
            // The orders' badges, the strength cue and the target tags are drawn on the units.
            touch: true,
            ..Focus::of_marks(&marks)
        };
        let waiting = self.tap.map(|t| t.target);
        MARKS.with(|m| {
            let mut all = m.borrow_mut();
            match all.get_mut(&self.handle) {
                Some((_, old, held, about, wait))
                    if *old == marks && *held == focus && *about == subject && *wait == waiting => {
                }
                Some((v, old, held, about, wait)) => {
                    *v += 1;
                    *old = marks;
                    *held = focus;
                    *about = subject;
                    *wait = waiting;
                }
                None => {
                    all.insert(self.handle, (1, marks, focus, subject, waiting));
                }
            }
        });
    }

    /// What the screens draw now.
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        if let Some(remote) = &self.online {
            remote.new_asks();
        }
        let view = &self.view;
        let orders = &self.plan.orders;
        let faction = view.faction_of(view.me);
        let selected = match self.selected {
            Some(Selection::Unit(id)) => self.own_unit(id).map(|u| Selected::Unit {
                id: u.id,
                name: unit_name(view, u.owner, u.kind).into(),
                unit: u.kind,
                art: unit_orders::unit_art(view, u.owner, u.kind),
                pos: u.pos,
                hp: u.hp,
                moves_left: u.moves_left,
                max_moves: u.max_moves,
                military: u.military,
                order: self.plan.pending_unit_order(u.id).cloned(),
                orders: Box::new(self.unit_orders_of(u)),
                found: is_founder_candidate(view, u).then(|| {
                    let blocker = found_city_blocker(view, u);
                    FoundState {
                        ok: blocker.is_none(),
                        blocker: blocker.map(|b| found_blocker_text(view, &b, true)),
                    }
                }),
            }),
            Some(Selection::City(id)) => {
                view.cities
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| Selected::City {
                        id: c.id,
                        name: c.name.clone(),
                        pos: c.pos,
                        population: c.population,
                        queue: self
                            .plan
                            .production_queue(view, c.id)
                            .into_iter()
                            .map(|item| Named {
                                name: item_name(&item, Some(faction)),
                                item,
                            })
                            .collect(),
                        turns_to_complete: self
                            .plan
                            .production_queue(view, c.id)
                            .first()
                            .and_then(|head| head_turns(c, *head)),
                    })
            }
            None => None,
        };
        let reach = self
            .selected_unit()
            .map(|u| {
                reach_tiles(view, u, None)
                    .into_iter()
                    .map(|i| {
                        let w = view.width as usize;
                        Hex::from_offset((i % w) as i32, (i / w) as i32)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let preview = self.tap.map(|tap| {
            if tap.mode == TapMode::Ranged {
                return Preview {
                    unit: tap.unit,
                    to: tap.target,
                    route: RoutePreview {
                        path: Some(Vec::new()),
                        steps: Vec::new(),
                        turns: 1,
                        attack: true,
                        attack_in_place: true,
                        risk: None,
                        crossed: Vec::new(),
                        danger: None,
                    },
                    forecast: self.fight(tap.unit, tap.target, true, None),
                    risk_text: None,
                    risk_calm: false,
                    ranged: true,
                    working: self.working_out(tap.unit, tap.target, true, None),
                };
            }
            let route = self.route(tap.unit, tap.target);
            let forecast = route
                .attack
                .then(|| self.charge(tap.unit, tap.target, route.turns))
                .flatten();
            let risk = route.risk.as_ref().map(|r| risk_text(view, r));
            // Known enemy reach on this turn's route, in the web's words (`path.ts::routeDangerText`), after the risk.
            let danger = route.danger.map(|d| match d {
                RouteDanger::Leaving => "Enemies can catch this unit leaving.",
                RouteDanger::Way => "Enemies can catch this unit on the way.",
            });
            let risk = match (risk, danger) {
                (Some((text, _)), Some(d)) => Some((format!("{text} {d}"), false)),
                (None, Some(d)) => Some((d.to_string(), false)),
                (risk, None) => risk,
            };
            Preview {
                unit: tap.unit,
                to: tap.target,
                working: route.attack
                    && route.turns <= 1
                    && self.working_out(tap.unit, tap.target, false, None),
                route,
                forecast,
                risk_calm: risk.as_ref().is_some_and(|(_, calm)| *calm),
                risk_text: risk.map(|(text, _)| text),
                ranged: false,
            }
        });
        let decisions = self.decisions();
        let advice = self.advice_now();
        // The picker item the advisor's current step says to tap.
        let advised = advice
            .as_ref()
            .and_then(|a| match &a.steps.get(a.current)?.target {
                Some(AdvisorTarget::Control {
                    name: Control::Build | Control::Tech,
                    value: Some(value),
                }) => Some(value.clone()),
                _ => None,
            });
        let production = self.production_snapshot(
            advised
                .clone()
                .and_then(|v| serde_json::from_value::<ProductionItem>(v).ok()),
        );
        let campaign_offer = self.campaign_offer();
        let tray = match &selected {
            Some(Selected::Unit { orders, .. }) => Some(orders),
            _ => None,
        };
        let look = self.look_snapshot();
        let place = format!(
            "{:?}",
            (
                (view.turn, view.finished, decisions.is_empty()),
                // Ready turns the same button into Keep planning.
                self.online.as_ref().is_some_and(|r| r.ready),
                (self.page, self.economy.place(), self.supply.page),
                // The offers and calls still to answer: the answer buttons stay put and go on to the next one.
                decisions
                    .iter()
                    .filter_map(|d| match d {
                        Decision::Diplomacy { id, .. } => Some(*id),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                // An order queued with another empire, a gift or an Age payment: its × can stand where its button was.
                self.plan
                    .orders
                    .iter()
                    .filter(|o| {
                        matches!(o, Order::GiveGold { .. } | Order::Coalition { .. })
                            || Self::age_payment_era(o).is_some()
                            || legatum_client::diplomacy::diplomacy_slot(view, o).is_some()
                    })
                    .collect::<Vec<_>>(),
                (self.moments.front().map(|m| m.id), self.picker),
                // A technology's or a build's details, over its page. Choosing another tile there moves no button.
                (self.tech_open.last(), self.build_open.is_some()),
                (self.tap, self.unit_orders.war_place(), self.air_place()),
                (self.selected, tray.map(|t| t.place())),
                self.look.place(&look),
                campaign_offer.as_ref().map(|o| o.city),
            )
        );
        Ok(Snapshot {
            place,
            turn: view.turn,
            shown_turn: crate::moments::end_turn(view),
            me: view.me,
            faction: format!("{faction:?}"),
            finished: view.finished,
            winner: self
                .last_turn
                .as_ref()
                .map(|t| t["winner"].clone())
                .filter(|w| !w.is_null()),
            gold: view.economy.gold,
            gold_per_turn: view.economy.gold_per_turn.total,
            science_per_turn: view.economy.science_per_turn.total,
            research: ResearchSummary {
                queue: self
                    .plan
                    .research_queue(&view.research)
                    .into_iter()
                    .map(|t| Named {
                        item: t,
                        name: legatum_core::data::tech_name(t).into(),
                    })
                    .collect(),
                turns_left: self.research_turns_left(),
            },
            cities: {
                let mut cities: Vec<CitySummary> = view
                    .cities
                    .iter()
                    .filter(|c| c.owner == view.me)
                    .map(|c| CitySummary {
                        id: c.id,
                        name: c.name.clone(),
                        pos: c.pos,
                        population: c.population,
                        producing: self.plan.production_queue(view, c.id).first().map(|item| {
                            Named {
                                name: item_name(item, Some(faction)),
                                item: *item,
                            }
                        }),
                    })
                    .collect();
                cities.sort_by_key(|c| c.id);
                cities
            },
            selected,
            reach,
            preview,
            units_needing_orders: units_needing_orders(view, orders)
                .iter()
                .map(|u| u.id)
                .collect(),
            can_end_turn: decisions.is_empty() && !view.finished,
            top: self.top_snapshot(&decisions),
            turn_list: self.turn_list_snapshot(&decisions),
            decisions,
            research_page: self.research_snapshot(
                advised
                    .clone()
                    .and_then(|v| serde_json::from_value::<TechId>(v).ok()),
            ),
            orders: orders.clone(),
            notice: self.notice.clone(),
            last_turn: self.last_turn.clone(),
            plan_ahead: self.plan_ahead_state(),
            rivals: (self.page == Some(Page::Rivals))
                .then(|| crate::rivals::rivals_page(view, orders)),
            empire: match self.page {
                Some(Page::Empire(team)) => {
                    crate::rivals::empire_page(view, orders, team, &mut |ai, k| self.quote(ai, k))
                }
                _ => None,
            },
            deal: self.deal_page(),
            ledger: (self.page == Some(Page::Ledger)).then(|| legatum_client::ledger::ledger(view)),
            city_page: match self.page {
                Some(Page::City(id)) => {
                    crate::city::city_page(view, &self.plan, id).map(|page| crate::city::CityPage {
                        from_list: self.city_from_list.is_some(),
                        ..page
                    })
                }
                _ => None,
            },
            report: match self.page {
                Some(Page::Report) => self.report.clone(),
                _ => None,
            },
            advisor: advice.map(|suggestion| AdvisorCard {
                row: production.as_ref().and_then(|p| {
                    p.rows
                        .iter()
                        .position(|r| serde_json::to_value(r.item).ok() == advised)
                }),
                suggestion,
            }),
            production_page: production,
            advisor_pending: matches!(self.advice, Advice::Running(_)),
            advisor_memory: self.online.is_none().then(|| self.advisor.clone()),
            game_report: match self.page {
                Some(Page::GameReport) => {
                    let seats = legatum_render::pieces::Seats::of(view);
                    legatum_client::postgame::game_report(view, |p| {
                        let [r, g, b] = seats.ink(p).rgb;
                        format!("#{r:02x}{g:02x}{b:02x}")
                    })
                }
                _ => None,
            },
            cities_page: (self.page == Some(Page::Cities))
                .then(|| crate::lists::cities_page(view, &self.plan, self.list_at)),
            army_page: (self.page == Some(Page::Army))
                .then(|| crate::lists::army_page(view, orders)),
            air_page: self.air_page(),
            air_aim: self.air_aim(),
            campaign: self.campaign_card(),
            campaign_offer,
            campaigns: self.campaign_rows(),
            aircraft: self.aircraft_lines(),
            lens: self
                .lens
                .snapshot(view, self.selected_unit().map(|u| u.id), orders),
            world: crate::worldmap::world_snapshot(view),
            online: self.online.as_ref().map(|r| {
                let mut status = r.status(view);
                status.watch = r.watch_status(view, PlayerId(self.me), self.handle);
                status
            }),
            moment: self.moments.front().cloned().map(|mut m| {
                if self.moments.len() > 1 {
                    m = m.with_more_behind();
                }
                // A score check whose Pay would replace this turn's other payment says so on its card.
                if let (Some("pay"), Some(era), Some(card)) = (m.action, m.era, m.card.as_mut()) {
                    card.replaces = team::replaces_line(view, orders, era);
                }
                m
            }),
            moments_waiting: self.moments.len().saturating_sub(1),
            feel: None,
            unit_orders: self.unit_order_snapshot(),
            economy: self.economy_snapshot(),
            team: self.team_snapshot(),
            music: legatum_client::music::music_for_view(view),
            supply: self.supply_snapshot(),
            look,
        })
    }

    /// Turns until the technology researched after this turn's edits is known.
    fn research_turns_left(&self) -> Option<i32> {
        let research = &self.view.research;
        let head = *self.plan.research_queue(research).first()?;
        if research.current == Some(head) {
            return research.turns_left;
        }
        research
            .available
            .iter()
            .find(|t| t.tech == head)
            .and_then(|t| t.turns)
    }

    /// What is in the player's hand, for the advisor.
    fn advisor_screen(&self) -> Screen {
        Screen {
            selected_unit: match self.selected {
                Some(Selection::Unit(u)) => Some(u),
                _ => None,
            },
            city_page: match self.page {
                Some(Page::City(c)) => Some(c),
                _ => None,
            },
            production_picker: match self.picker {
                Some(Picker::Production(c)) => Some(c),
                _ => None,
            },
            research_picker: self.picker == Some(Picker::Research),
            tech_open: self.tech_open.last().copied(),
            build_open: self.build_open,
            report_open: self.page == Some(Page::Report),
            rivals_open: matches!(self.page, Some(Page::Rivals | Page::Empire(_))),
            war_prompt: self.unit_orders.war_prompt_open(),
            preview: self.tap.map(|t| (t.unit, t.target)),
        }
    }

    /// Whether the selected unit's promotion chooser currently holds the tray.
    fn promotion_open(&self) -> bool {
        self.selected_unit().is_some_and(|u| {
            u.promotion_choices.is_some()
                && legatum_client::unit_orders::pending_promotion(&self.plan.orders, u.id).is_none()
                && !self.unit_orders.is_put_off(u.id)
        })
    }

    /// The advisor's suggestion for this moment.
    fn advice_now(&self) -> Option<Suggestion> {
        // The advisor is off in online games for now, and silent while a moment, look card, aircraft aim, campaign
        // offer, or promotion chooser holds the screen so the tip and both rings hide together.
        if self.online.is_some()
            || !self.moments.is_empty()
            || self.air_aiming()
            || self.campaign_offer().is_some()
            || self.look_snapshot().is_open()
            || self.promotion_open()
        {
            return None;
        }
        let plan = match &self.advice {
            Advice::Ready(orders) => Some(orders.as_slice()),
            _ => None,
        };
        advisor_suggestion(&AdvisorInput {
            view: &self.view,
            orders: &self.plan.orders,
            plan,
            screen: self.advisor_screen(),
            memory: &self.advisor,
            skipped: &self.advisor_skipped,
            extra: &self.air_decisions(),
        })
        .map(|suggestion| self.advice_in_tray(suggestion))
    }

    /// A unit step whose orb the tray has no room for is under More (`unit_orders::split_actions`): it says so
    /// ("Tap More, then Explore."), and the More orb carries the ring.
    fn advice_in_tray(&self, mut suggestion: Suggestion) -> Suggestion {
        let Some(id) = suggestion
            .id
            .strip_prefix("unit:")
            .and_then(|n| n.parse().ok())
            .map(UnitId)
        else {
            return suggestion;
        };
        let Some(unit) = self.own_unit(id) else {
            return suggestion;
        };
        let tray = self.unit_orders_of(unit);
        name_orbs_under_more(&mut suggestion.steps, &tray.more);
        suggestion
    }

    /// Ask the advisor's Hard brain for this turn's plan on a background thread, while the advisor is on.
    fn start_advice(&mut self) {
        if !self.advisor.enabled
            || self.view.finished
            || self.online.is_some()
            || !matches!(self.advice, Advice::Idle)
        {
            return;
        }
        let view = self.view.clone();
        let faction = view.faction_of(view.me);
        let brain = self
            .advisor_brain
            .take()
            .unwrap_or_else(|| legatum_wasm::advisor_brain(&view, faction));
        let spawned = std::thread::Builder::new()
            .name("legatum-advisor".into())
            .spawn(move || {
                let mut brain = brain;
                let orders = brain.orders(&view);
                (brain, orders)
            });
        // No thread, no plan: the advisor still teaches the decisions, without the Hard choice.
        self.advice = match spawned {
            Ok(thread) => Advice::Running(thread),
            Err(_) => Advice::Ready(Vec::new()),
        };
    }

    /// Take the advisor's plan once it is ready.
    fn collect_advice(&mut self) {
        if !matches!(&self.advice, Advice::Running(t) if t.is_finished()) {
            return;
        }
        if let Advice::Running(thread) = std::mem::replace(&mut self.advice, Advice::Idle) {
            self.advice = match thread.join() {
                Ok((brain, orders)) => {
                    self.advisor_brain = Some(brain);
                    Advice::Ready(orders)
                }
                Err(_) => Advice::Ready(Vec::new()),
            };
        }
    }

    /// Block until the advisor's plan for this turn is ready (tests).
    pub fn wait_for_advice(&mut self) {
        while matches!(&self.advice, Advice::Running(t) if !t.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        self.collect_advice();
        self.publish_marks();
    }

    /// What still needs a decision: the web's 2a subset, then aircraft with a target in reach. A unit with a promotion
    /// to choose that also needs orders counts once, by its promotion (TS `decisionRows`).
    fn decisions(&self) -> Vec<Decision> {
        let mut out = pending_decisions(&self.view, &self.plan.orders);
        let promoting: Vec<UnitId> = out
            .iter()
            .filter_map(|d| match d {
                Decision::Promotion { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        out.retain(|d| !matches!(d, Decision::Unit { id, .. } if promoting.contains(id)));
        let at = out
            .iter()
            .rposition(|d| matches!(d, Decision::Unit { .. }))
            .map_or_else(
                || {
                    out.iter()
                        .position(|d| matches!(d, Decision::Research { .. }))
                        .unwrap_or(out.len())
                },
                |i| i + 1,
            );
        out.splice(at..at, self.air_decisions());
        out
    }

    /// Block until the background plan for this turn is ready (tests and measurements).
    pub fn wait_for_plan(&self) {
        while self.plan_ahead_state() == "running" {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

impl Drop for ClientSession {
    fn drop(&mut self) {
        // A plan still running finishes on its own and is dropped.
        MARKS.with(|m| m.borrow_mut().remove(&self.handle));
        playback::forget(self.handle);
        crate::online::forget_view(self.handle);
        GAMES.with(|g| {
            if let Ok(mut games) = g.try_borrow_mut() {
                games.remove(&self.handle);
            }
        });
    }
}

/// The factions a native game's AI seats are drawn from: every faction but the beta ones, as the web's
/// Random seats (`app/src/lobby.ts::resolveFactions`, `factionSheets.ts` `beta`).
const AI_POOL_EXCLUDES: [Faction; 2] = [Faction::Russia, Faction::Inca];

/// A quick one-player game for tests (headless and integration): the Standard map, you and five Hard AI empires,
/// each on its own team, barbarians and deals on, the AI factions chosen by the seed. The app starts games from the
/// New game page's lobby instead (`legatum_client::lobby`).
pub fn solo_setup(seed: u64, faction: Faction) -> GameSetup {
    let mut setup = GameSetup::standard(seed, [faction, Faction::Switzerland]);
    let pool: Vec<Faction> = Faction::ALL
        .into_iter()
        .filter(|f| *f != faction && !AI_POOL_EXCLUDES.contains(f))
        .collect();
    let start = (seed % pool.len() as u64) as usize;
    let you = PlayerSetup {
        name: "Player 1".into(),
        faction,
        team: TeamId(0),
        is_human: true,
        difficulty: AiDifficulty::Normal,
        search: false,
        experimental: false,
    };
    setup.players = std::iter::once(you)
        .chain((1..6u8).map(|i| PlayerSetup {
            name: format!("AI {}", i + 1),
            faction: pool[(start + i as usize - 1) % pool.len()],
            team: TeamId(i),
            is_human: false,
            difficulty: AiDifficulty::Hard,
            search: false,
            experimental: false,
        }))
        .collect();
    setup.deals = true;
    setup.barbarians = true;
    setup
}

/// "Your", "Sparta's", "the Mongols'": whose unit it is, as `path.ts::routeRiskText` says it.
fn whose(view: &PlayerView, owner: PlayerId) -> String {
    if owner == view.me {
        return "your".into();
    }
    if !view.players.iter().any(|p| p.id == owner) {
        return "an ally's".into();
    }
    let empire = legatum_core::data::faction_name(view.faction_of(owner));
    if empire.ends_with('s') {
        format!("{empire}'")
    } else {
        format!("{empire}'s")
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What may stop a previewed route this turn, and whether it is only a note (TS `path.ts::routeRiskText`,
/// `isCalmRouteNote`).
fn risk_text(view: &PlayerView, risk: &RouteRisk) -> (String, bool) {
    let friend = view.units.iter().find(|u| u.id == risk.unit);
    let (name, whose_lower, military) = match friend {
        Some(u) => (
            unit_name(view, u.owner, u.kind),
            whose(view, u.owner),
            u.military,
        ),
        None => ("unit", "a friendly".into(), true),
    };
    let whose_upper = capitalised(&whose_lower);
    let kind = if military {
        "military units"
    } else {
        "civilians"
    };
    let text = if risk.destination {
        format!(
            "{whose_upper} {name} is already on that tile. Two {kind} can't share a tile, so this unit stops next to it."
        )
    } else if risk.reserved && risk.persistent && !risk.detour {
        format!(
            "{whose_upper} {name} is stopping on this tile this turn, so this unit waits behind it."
        )
    } else if risk.reserved && risk.detour {
        format!(
            "{whose_upper} {name} is using the direct path this turn, so this unit takes another route."
        )
    } else if risk.reserved {
        return (
            format!("Moves through this tile right behind {whose_lower} {name}."),
            true,
        );
    } else if risk.detour {
        format!(
            "{whose_upper} {name} is in the way and stays there this turn, so this unit takes a longer route."
        )
    } else if risk.stays {
        format!(
            "{whose_upper} {name} is in the way and stays there this turn, so this unit waits behind it."
        )
    } else {
        format!(
            "{whose_upper} {name} is in the way. This unit gets through only if it moves away first."
        )
    };
    (text, false)
}

/// The most the end-of-turn summary says, but for the lines that always show; the report page has the rest.
const TURN_LINES: usize = 4;

/// The report of the turn `result` resolved, from the events the player saw.
fn turn_report(
    before: Option<&PlayerView>,
    view: &PlayerView,
    result: &Value,
    events: &Value,
) -> crate::report::Report {
    let events = parse_events(events);
    let turn = result["turn"]
        .as_u64()
        .map_or(view.turn.saturating_sub(1), |t| t as u32);
    crate::report::report(before, view, turn, &events)
}

/// The events the player saw, as the engine sent them (one that does not parse as a `T` is left out).
fn parse_events<T: serde::de::DeserializeOwned>(events: &Value) -> Vec<T> {
    events
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|e| serde_json::from_value(e.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

// ---- C entry points (`include/legatum_engine.h`). One thread, like the engine calls: the native screens' engine
// thread. ----

/// Run `f`, turning a panic into an error.
pub(crate) fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        Err(format!(
            "internal error: {}",
            legatum_wasm::panic_message(&*payload)
        ))
    })
}

pub(crate) fn c_text(text: String) -> *mut c_char {
    // JSON escapes control characters, so the text holds no NUL byte.
    CString::new(text).unwrap_or_default().into_raw()
}

/// A new session, or null with the reason in `*error` (when `error` is not null; free it with
/// `legatum_engine_free`).
unsafe fn c_session(
    made: Result<ClientSession, String>,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    match made {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(e) => {
            if !error.is_null() {
                // SAFETY: the caller passes a writable pointer or null.
                unsafe { *error = c_text(e) };
            }
            std::ptr::null_mut()
        }
    }
}

/// Start a game for the native screens from GameSetup JSON. Null on failure, with the reason in `*error`.
///
/// # Safety
/// `setup_json` must be a valid NUL-terminated string; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_new(
    setup_json: *const c_char,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    let made = guarded(|| {
        if setup_json.is_null() {
            return Err("no setup".into());
        }
        // SAFETY: the caller passes a valid NUL-terminated string.
        let text = unsafe { CStr::from_ptr(setup_json) }
            .to_str()
            .map_err(|_| "setup is not UTF-8".to_string())?;
        ClientSession::new(text)
    });
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// Continue a saved game (a `legatum-save` envelope or an engine save, `len` bytes of UTF-8). Null on
/// failure, with the reason in `*error`.
///
/// # Safety
/// `save` must point to `len` readable bytes; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_load(
    save: *const u8,
    len: usize,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    let made = guarded(|| {
        if save.is_null() {
            return Err("no save".into());
        }
        // SAFETY: the caller passes `len` readable bytes.
        let bytes = unsafe { std::slice::from_raw_parts(save, len) };
        let text = std::str::from_utf8(bytes).map_err(|_| "the save is not UTF-8".to_string())?;
        ClientSession::load(text)
    });
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// Answer one request (`{"m": "tap", "hex": {"q": 3, "r": 4}}`) with `{"ok": true, "v": snapshot}` or
/// `{"ok": false, "e": message}`. Free the answer with `legatum_engine_free`.
///
/// # Safety
/// `client` must come from `legatum_client_new` or `_load` and not be freed; `request` a valid
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_call(
    client: *mut ClientSession,
    request: *const c_char,
) -> *mut c_char {
    let answer = guarded(|| {
        if client.is_null() || request.is_null() {
            return Err("no session or request".into());
        }
        // SAFETY: the caller passes a live session and a valid NUL-terminated string.
        let (session, text) = unsafe { (&mut *client, CStr::from_ptr(request)) };
        let text = text
            .to_str()
            .map_err(|_| "bad request: not UTF-8".to_string())?;
        session
            .call(text)
            .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
    });
    c_text(
        match answer {
            Ok(v) => json!({ "ok": true, "v": v }),
            Err(e) => json!({ "ok": false, "e": e }),
        }
        .to_string(),
    )
}

/// The game as a `legatum-save` envelope (the web's format, this turn's orders included), stamped
/// `saved_at_ms` (milliseconds since 1970, UTC). Null on failure. Free it with `legatum_engine_free`.
///
/// # Safety
/// `client` must come from `legatum_client_new` or `_load` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_save(
    client: *mut ClientSession,
    saved_at_ms: i64,
) -> *mut c_char {
    if client.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &mut *client };
    guarded(|| session.save(saved_at_ms))
        .map(c_text)
        .unwrap_or(std::ptr::null_mut())
}

/// A NUL-terminated UTF-8 path, or why not.
///
/// # Safety
/// `dir` null or a valid NUL-terminated string.
pub(crate) unsafe fn c_dir(dir: *const c_char) -> Result<std::path::PathBuf, String> {
    if dir.is_null() {
        return Err("no folder".into());
    }
    // SAFETY: the caller passes a valid NUL-terminated string.
    let text = unsafe { CStr::from_ptr(dir) }
        .to_str()
        .map_err(|_| "the folder is not UTF-8".to_string())?;
    Ok(std::path::PathBuf::from(text))
}

/// Keep this moment as an autosave in the store at `dir` (`crate::saves`), stamped `saved_at_ms`. 1 if
/// kept, else 0.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed; `dir` a valid
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_autosave(
    client: *mut ClientSession,
    dir: *const c_char,
    saved_at_ms: i64,
) -> i32 {
    if client.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a live session and a valid string.
    let (session, dir) = (unsafe { &mut *client }, unsafe { c_dir(dir) });
    i32::from(guarded(|| session.autosave(&dir?, saved_at_ms)).is_ok())
}

/// Continue the newest game in the autosave store at `dir`. Null on failure, with the reason in `*error`.
///
/// # Safety
/// `dir` must be a valid NUL-terminated string; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_continue(
    dir: *const c_char,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    // SAFETY: as the caller promised.
    let dir = unsafe { c_dir(dir) };
    let made = guarded(|| ClientSession::continue_newest(&dir?));
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// What the title shows about the newest save in the store at `dir` (`SaveMeta` as JSON), or null if there
/// is none. Touches no game: any thread. Free it with `legatum_engine_free`.
///
/// # Safety
/// `dir` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_saves_latest(dir: *const c_char) -> *mut c_char {
    // SAFETY: as the caller promised.
    let dir = unsafe { c_dir(dir) };
    guarded(|| {
        let meta = crate::saves::latest(&dir?).ok_or("none")?;
        serde_json::to_string(&meta).map_err(|e| e.to_string())
    })
    .map(c_text)
    .unwrap_or(std::ptr::null_mut())
}

/// Keep a save the classic screens made (their autosave record: `meta_json` is its fields less the text,
/// `text` its `len` bytes) in the store at `dir`. 1 if kept, else 0. Touches no game: any thread.
///
/// # Safety
/// `dir` and `meta_json` must be valid NUL-terminated strings; `text` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_saves_keep(
    dir: *const c_char,
    meta_json: *const c_char,
    text: *const u8,
    len: usize,
) -> i32 {
    let kept = guarded(|| {
        // SAFETY: as the caller promised.
        let dir = unsafe { c_dir(dir) }?;
        if meta_json.is_null() || text.is_null() {
            return Err("no save".into());
        }
        // SAFETY: as the caller promised.
        let meta = unsafe { CStr::from_ptr(meta_json) }
            .to_str()
            .map_err(|_| "not UTF-8".to_string())?;
        let meta: crate::saves::SaveMeta =
            serde_json::from_str(meta).map_err(|e| format!("not a save record: {e}"))?;
        // SAFETY: the caller passes `len` readable bytes.
        let bytes = unsafe { std::slice::from_raw_parts(text, len) };
        let text = std::str::from_utf8(bytes).map_err(|_| "the save is not UTF-8".to_string())?;
        crate::saves::keep(&dir, &meta, text)
    });
    i32::from(kept.is_ok())
}

/// Open a save file the player chose (`len` bytes): a new game, or null with the player's line saying why
/// not in `*error` (the web's words: not a save, damaged, older rules, other players).
///
/// # Safety
/// `text` must point to `len` readable bytes; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_open_file(
    text: *const u8,
    len: usize,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    let made = guarded(|| {
        if text.is_null() {
            return Err(legatum_client::savefile::NOT_A_SAVE_MESSAGE.into());
        }
        // SAFETY: the caller passes `len` readable bytes.
        let bytes = unsafe { std::slice::from_raw_parts(text, len) };
        let text = std::str::from_utf8(bytes)
            .map_err(|_| legatum_client::savefile::NOT_A_SAVE_MESSAGE.to_string())?;
        ClientSession::open_file(text)
    });
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// The human seats in a save file's `len` bytes (0 when it is not a save): a file with more than one is hosted
/// online (Multiplayer's Host a saved game), not opened. Touches no game: any thread.
///
/// # Safety
/// `text` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_save_humans(text: *const u8, len: usize) -> u32 {
    if text.is_null() {
        return 0;
    }
    // SAFETY: the caller passes `len` readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    guarded(|| Ok(save_humans(std::str::from_utf8(bytes).unwrap_or(""))))
        .ok()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

/// The human seats in a save file's text, 0 when it is not a save.
pub fn save_humans(text: &str) -> usize {
    legatum_client::savefile::parse_save_file(text)
        .map(|envelope| legatum_client::savefile::human_seats(&envelope.game))
        .unwrap_or(0)
}

/// Open a synced game's `len` bytes under its campaign id: checked as `legatum_client_open_file` checks a file, or
/// null with the player's line in `*error`.
///
/// # Safety
/// `text` must point to `len` readable bytes; `campaign` a valid NUL-terminated string; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_open_synced(
    text: *const u8,
    len: usize,
    campaign: *const c_char,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    let made = guarded(|| {
        if text.is_null() || campaign.is_null() {
            return Err(crate::cloud::open_error(""));
        }
        // SAFETY: the caller passes `len` readable bytes and a valid string.
        let (bytes, campaign) = unsafe {
            (
                std::slice::from_raw_parts(text, len),
                CStr::from_ptr(campaign),
            )
        };
        ClientSession::open_synced(
            std::str::from_utf8(bytes).unwrap_or(""),
            campaign.to_str().unwrap_or(""),
        )
    });
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// The request that tells `legatum_cloud_call` this game was just kept (`ClientSession::cloud_note`). Free it with
/// `legatum_engine_free`.
///
/// # Safety
/// `client` must be a live session.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_cloud_note(client: *mut ClientSession) -> *mut c_char {
    if client.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &mut *client };
    guarded(|| Ok(session.cloud_note()))
        .map(c_text)
        .unwrap_or(std::ptr::null_mut())
}

/// The "Load an earlier turn" page for this game (`EarlierTurns` as JSON): the kept turns before this
/// one, newest first, timed against `now_ms` in a time zone `utc_offset_s` east of UTC. Null on
/// failure. Free it with `legatum_engine_free`.
///
/// # Safety
/// `client` must be a live session; `dir` a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_earlier_turns(
    client: *mut ClientSession,
    dir: *const c_char,
    now_ms: i64,
    utc_offset_s: i32,
) -> *mut c_char {
    if client.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller passes a live session and a valid string.
    let (session, dir) = (unsafe { &*client }, unsafe { c_dir(dir) });
    guarded(|| {
        let page = session.earlier_turns(&dir?, now_ms, utc_offset_s);
        serde_json::to_string(&page).map_err(|e| e.to_string())
    })
    .map(c_text)
    .unwrap_or(std::ptr::null_mut())
}

/// Go back to the start of this game's kept turn `turn`: a new session (the caller frees the old one),
/// or null with the player's line in `*error`, the old session untouched.
///
/// # Safety
/// `client` must be a live session; `dir` a valid NUL-terminated string; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_load_earlier(
    client: *mut ClientSession,
    dir: *const c_char,
    turn: u32,
    now_ms: i64,
    error: *mut *mut c_char,
) -> *mut ClientSession {
    let made = guarded(|| {
        if client.is_null() {
            return Err("There is no game open.".into());
        }
        // SAFETY: the caller passes a live session and a valid string.
        let (session, dir) = (unsafe { &*client }, unsafe { c_dir(dir) });
        session.load_earlier(&dir?, turn, now_ms)
    });
    // SAFETY: as the caller promised.
    unsafe { c_session(made, error) }
}

/// Queue this moment's game record for upload in folder `dir` if it is a checkpoint
/// (`ClientSession::queue_upload`). 1 if a record was queued, 0 if none is due, -1 if it could not be written.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed; `dir` a valid
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_queue_upload(
    client: *mut ClientSession,
    dir: *const c_char,
) -> i32 {
    if client.is_null() {
        return -1;
    }
    // SAFETY: the caller passes a live session and a valid string.
    let (session, dir) = (unsafe { &mut *client }, unsafe { c_dir(dir) });
    match guarded(|| session.queue_upload(&dir?)) {
        Ok(true) => 1,
        Ok(false) => 0,
        Err(_) => -1,
    }
}

/// Live game feedback for this game: `set` 1 turns it on, 0 off, -1 only asks. Returns 1 if it is on, else 0.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_feedback(client: *mut ClientSession, set: i32) -> i32 {
    if client.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &mut *client };
    if set >= 0 {
        session.set_feedback_on(set != 0);
    }
    i32::from(session.feedback_on())
}

/// Keep one spoken note (`text`, UTF-8), stamped with this turn, `now_ms` (ms since 1970, UTC) and what the
/// player is looking at. Returns how many notes the game has; the same count as before when nothing was kept.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed; `text` a valid
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_add_note(
    client: *mut ClientSession,
    text: *const c_char,
    now_ms: i64,
) -> i32 {
    if client.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &mut *client };
    if !text.is_null() {
        // SAFETY: the caller passes a valid NUL-terminated string.
        if let Ok(text) = unsafe { CStr::from_ptr(text) }.to_str() {
            let _ = guarded(|| Ok(session.add_note(text, now_ms)));
        }
    }
    i32::try_from(session.notes().len()).unwrap_or(i32::MAX)
}

/// Take back the last spoken note. Returns how many notes are left.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_drop_last_note(client: *mut ClientSession) -> i32 {
    if client.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &mut *client };
    session.drop_last_note();
    i32::try_from(session.notes().len()).unwrap_or(i32::MAX)
}

/// The text of the game's last spoken note, or null if it has none. Free it with `legatum_engine_free`.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_last_note(client: *mut ClientSession) -> *mut c_char {
    if client.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller passes a live session.
    let session = unsafe { &*client };
    match session.notes().last().and_then(|n| n["text"].as_str()) {
        Some(text) => c_text(text.to_string()),
        None => std::ptr::null_mut(),
    }
}

/// Write your people's seal as a PNG of `px` device pixels to `out_path` (white, its shape in the alpha, for the
/// advisor's tip line to tint), from the art beside `terrain_dir` (the web build's `terrain/` folder). 1 if
/// written, else 0.
///
/// # Safety
/// `client` must come from `legatum_client_new`, `_load` or `_continue` and not be freed; `terrain_dir` and
/// `out_path` must be NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_seal(
    client: *mut ClientSession,
    terrain_dir: *const c_char,
    px: u32,
    out_path: *const c_char,
) -> i32 {
    if client.is_null() || terrain_dir.is_null() || out_path.is_null() || !(1..=1024).contains(&px)
    {
        return 0;
    }
    // SAFETY: the caller passes a live session and NUL-terminated strings.
    let (session, terrain, out) = unsafe {
        (
            &*client,
            std::ffi::CStr::from_ptr(terrain_dir),
            std::ffi::CStr::from_ptr(out_path),
        )
    };
    let (Ok(terrain), Ok(out)) = (terrain.to_str(), out.to_str()) else {
        return 0;
    };
    let written = guarded(|| {
        let Some(faction) = session
            .view
            .players
            .iter()
            .find(|p| p.id == session.view.me)
            .map(|p| p.faction)
        else {
            return Ok(false);
        };
        Ok(
            legatum_render::pieces::art::seal_png(std::path::Path::new(terrain), faction, px)
                .is_some_and(|png| std::fs::write(out, png).is_ok()),
        )
    })
    .unwrap_or(false);
    i32::from(written)
}

/// End the session and close its game.
///
/// # Safety
/// `client` must come from `legatum_client_new` or `_load`, and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_client_free(client: *mut ClientSession) {
    if !client.is_null() {
        // SAFETY: the pointer came from `Box::into_raw` in `c_session`.
        drop(unsafe { Box::from_raw(client) });
    }
}

/// Turns to finish `head` in `city`: the city's own count while it is what the city was already
/// making (stored progress counts), else the picker's figure for it; None when neither knows.
pub(crate) fn head_turns(city: &legatum_core::view::CityView, head: ProductionItem) -> Option<i32> {
    let d = city.detail.as_ref()?;
    if d.producing == Some(head) {
        return d.turns_to_complete;
    }
    d.options
        .iter()
        .find(|o| o.item == head)
        .and_then(|o| (o.turns > 0).then_some(o.turns))
}

/// A step whose orb the tray has no room for says so: "Tap More, then Ranged Attack.", by the orb's own label.
fn name_orbs_under_more(
    steps: &mut [legatum_client::advisor::AdvisorStep],
    more: &[unit_orders::UnitAction],
) {
    for step in steps {
        let key = match &step.target {
            Some(AdvisorTarget::Control { name, .. }) => match name {
                Control::Explore => "explore",
                Control::Heal => "heal",
                Control::Upgrade => "upgrade",
                Control::Aim => "aim",
                Control::Found => "found",
                _ => continue,
            },
            _ => continue,
        };
        if let Some(action) = more.iter().find(|a| a.key == key) {
            step.instruction = format!("Tap More, then {}.", action.label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::production_page::ProductionPage;
    use super::*;

    /// A wonder is one row for all its tiles (#2538): the advisor's ring finds that row, and tapping it builds on
    /// the tile the plan chose, not the row's own suggestion.
    #[test]
    fn the_advised_wonder_row_shows_the_planned_tile() {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        let city = s.view.cities[0].id;
        let open = json!({ "m": "open_production", "city": city }).to_string();
        let rows = |snap: &Snapshot| match &snap.production_page {
            Some(ProductionPage { rows, .. }) => rows.clone(),
            _ => panic!("the city's picker opens"),
        };
        let mut planned = None;
        for _ in 0..60 {
            s.call(r#"{"m":"research","tech":"Masonry"}"#).unwrap();
            s.call(r#"{"m":"end_turn"}"#).unwrap();
            s.moments.clear();
            let snap = s.call(&open).unwrap();
            let dam = rows(&snap)
                .into_iter()
                .find(|r| r.name.contains("Marib") && r.blocked.is_none() && r.sites.len() > 1);
            if let Some(dam) = dam {
                planned = dam.sites.last().map(|site| (dam.item, site.item));
                break;
            }
        }
        let (suggested, planned) = planned.expect("Masonry opens the Marib Dam");
        assert_ne!(suggested, planned);
        s.advice = Advice::Ready(vec![Order::SetProduction {
            city,
            item: planned,
        }]);
        s.advisor.enabled = true;
        let snap = s.call(&open).unwrap();
        let row = snap
            .advisor
            .as_ref()
            .and_then(|a| a.row)
            .expect("the row has the ring");
        assert_eq!(rows(&snap)[row].item, planned);
    }

    /// Every advised orb under More is named through More by its label, a shot's Ranged Attack included.
    #[test]
    fn an_orb_under_more_is_reached_through_more() {
        use legatum_client::advisor::AdvisorStep;
        let orb = |key: &'static str, label: &str| unit_orders::UnitAction {
            key,
            icon: "ui-cross",
            label: label.into(),
            sub: None,
            why: None,
            why_full: None,
            on: false,
            confirm: None,
            primary: false,
        };
        let more = [
            orb("aim", "Ranged Attack"),
            orb("explore", "Explore"),
            orb("heal", "Heal"),
            orb("upgrade", "Upgrade"),
            // A Roman melee unit's full tray puts Found city under More.
            orb("found", "Found city"),
        ];
        for (control, said) in [
            (Control::Aim, "Tap More, then Ranged Attack."),
            (Control::Explore, "Tap More, then Explore."),
            (Control::Heal, "Tap More, then Heal."),
            (Control::Upgrade, "Tap More, then Upgrade."),
            (Control::Found, "Tap More, then Found city."),
            (Control::Sleep, "Tap it."),
        ] {
            let mut steps = vec![AdvisorStep {
                instruction: "Tap it.".into(),
                target: Some(AdvisorTarget::Control {
                    name: control,
                    value: None,
                }),
            }];
            name_orbs_under_more(&mut steps, &more);
            assert_eq!(steps[0].instruction, said);
        }
        // An orb on the tray keeps its plain step.
        let mut steps = vec![AdvisorStep {
            instruction: "Tap Ranged Attack.".into(),
            target: Some(AdvisorTarget::Control {
                name: Control::Aim,
                value: None,
            }),
        }];
        name_orbs_under_more(&mut steps, &more[1..]);
        assert_eq!(steps[0].instruction, "Tap Ranged Attack.");
    }

    /// A camp's dashed hex reaches the map: seen ones and remembered ones.
    #[test]
    fn the_camps_a_player_knows_are_marked() {
        let save =
            include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");
        let mut s = ClientSession::load(save).unwrap();
        assert!(!s.marks().camps.is_empty(), "the save knows a camp");
        s.view.barbarian_camps.clear();
        assert!(s.marks().camps.is_empty());
        for (q, visible) in [(4, true), (6, false)] {
            let pos = Hex { q, r: 4 };
            let camp = legatum_core::view::BarbarianCampView { pos, visible };
            s.view.barbarian_camps.push(camp);
        }
        let marked: Vec<_> = s
            .marks()
            .camps
            .iter()
            .map(|c| (c.hex.q, c.visible))
            .collect();
        assert_eq!(marked, [(4, true), (6, false)]);
    }

    /// What the map plays of a turn comes from the player's own report of it, never from the whole turn: fights in a
    /// late game's fog are not in it, and every one that plays was in sight before or after the turn.
    #[test]
    fn the_map_plays_only_the_fights_the_player_saw() {
        let save =
            include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum");
        let mut s = ClientSession::load(save).unwrap();
        // The same seat of the same game, as an online guest is told of it.
        let remote = crate::online::RemoteTurn::new("g".into(), 0, false);
        let mut guest = ClientSession::remote(s.view.clone(), Vec::new(), remote).unwrap();
        let mut played = 0;
        for _ in 0..4 {
            let before = s.view.clone();
            s.end_turn().unwrap();
            let told = s.last_turn.clone().unwrap();
            guest.remote_view(
                s.view.clone(),
                "g",
                Some(told.clone()),
                None,
                Default::default(),
            );
            assert_eq!(
                sorted(playback::fights(guest.handle)),
                sorted(playback::fights(s.handle))
            );
            assert_eq!(guest.last_turn.as_ref().unwrap()["feel"], told["feel"]);
            let seen = |h: Hex| {
                let on = |v: &PlayerView| v.tile(h).is_some_and(|t| t.visible);
                on(&before) || on(&s.view)
            };
            for at in playback::fights(s.handle) {
                assert!(seen(at), "a fight at {at:?} played out of sight");
                played += 1;
            }
        }
        assert!(played > 0, "the save has fights to play");
        // A guest back after missing turns is shown the game as it stands: nothing old plays.
        let last = sorted(playback::fights(guest.handle));
        let mut later = s.view.clone();
        later.turn += 3;
        let told = json!({ "turn": later.turn - 1, "events": [] });
        guest.remote_view(later, "g", Some(told), Some(Vec::new()), Default::default());
        assert_eq!(sorted(playback::fights(guest.handle)), last);
    }

    /// Should a turn's result arrive twice, its plates are told once; the next turn's show as they should, and another
    /// game begins with none of them.
    #[test]
    fn a_repeated_turn_result_shows_its_plates_once() {
        let save =
            include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum");
        let s = ClientSession::load(save).unwrap();
        let remote = crate::online::RemoteTurn::new("g".into(), 0, false);
        let mut guest = ClientSession::remote(s.view.clone(), Vec::new(), remote).unwrap();
        let turn = s.view.turn;
        let mut send = |game: &str, planning: u32, resync: Option<Vec<Order>>, new: bool| {
            let mut view = s.view.clone();
            view.turn = planning;
            let found = legatum_core::Event::TechResearched {
                player: view.me,
                tech: TechId::Writing,
            };
            let events = if new { vec![found] } else { Vec::new() };
            let told = json!({ "turn": planning - 1, "events": events });
            guest.remote_view(view, game, Some(told), resync, Default::default());
            guest.moments.iter().map(|m| m.id).collect::<Vec<_>>()
        };
        let first = send("g", turn + 1, None, true);
        assert_eq!(first.len(), 1);
        assert_eq!(send("g", turn + 1, Some(Vec::new()), true), first);
        assert_eq!(send("g", turn + 1, None, true), first);
        assert_eq!(send("g", turn + 2, None, true).len(), 2, "a later turn's");
        assert!(send("h", turn + 1, None, false).is_empty(), "another game");
    }

    /// A war leaves the map on the danger, and meeting an empire behind it leaves it there. A meeting alone shows
    /// where you met.
    #[test]
    fn a_meeting_behind_a_war_does_not_move_the_map() {
        use crate::moments::Moment;
        let mut s = session();
        let at = Some(Hex { q: 3, r: 3 });
        let plate = |kind| {
            let mut m = Moment::new(kind, "K".into(), kind.into(), "neutral");
            (m.at, m.action) = (at, Some("show"));
            m
        };
        s.queue_moments(vec![plate("war"), plate("meeting")]);
        s.call(r#"{"m":"dismiss_moment","id":1}"#).unwrap();
        let met = s.snapshot().unwrap().moment.unwrap();
        assert_eq!((met.kind, met.at, met.action), ("meeting", None, None));
        s.call(r#"{"m":"dismiss_moment","id":2}"#).unwrap();
        s.queue_moments(vec![plate("meeting")]);
        assert_eq!(s.snapshot().unwrap().moment.unwrap().at, at);
    }

    fn sorted(mut hexes: Vec<Hex>) -> Vec<Hex> {
        hexes.sort_by_key(|h| (h.q, h.r));
        hexes
    }

    fn session() -> ClientSession {
        let setup =
            legatum_wasm::standard_setup_json("11", "Egypt", "Rome", "Player", "B").unwrap();
        let mut setup: Value = serde_json::from_str(&setup).unwrap();
        setup["players"][1]["is_human"] = json!(false);
        let mut s = ClientSession::new(&setup.to_string()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    /// Continue picks up the newest autosave exactly: the same game, this turn's orders, and its own
    /// campaign, so the next autosave goes on from it; a classic-screens save in the store continues too.
    #[test]
    fn continue_picks_up_the_newest_autosave_with_its_orders() {
        let dir = std::env::temp_dir().join(format!("legatum-continue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ClientSession::continue_newest(&dir).is_err());

        let mut s = session();
        s.call(r#"{"m":"end_turn"}"#).unwrap();
        s.call(r#"{"m":"next_unit"}"#).unwrap();
        let unit = s.selected_unit().unwrap().id;
        s.call(&json!({ "m": "skip", "unit": unit, "on": true }).to_string())
            .unwrap();
        assert!(!s.plan.orders.is_empty());
        s.autosave(&dir, 2_000).unwrap();
        let game = s.game_save().unwrap();
        let orders = s.plan.orders.clone();
        let campaign = s.campaign().to_string();
        let meta = crate::saves::latest(&dir).unwrap();
        assert_eq!((meta.turn, meta.faction.as_deref()), (2, Some("Egypt")));
        // New game asks before it takes this one's place; once the game is over it does not (`NativeGame.newGame`).
        assert!(!meta.finished);
        let mut over = session();
        over.view.finished = true;
        let ended = dir.join("ended");
        over.autosave(&ended, 2_000).unwrap();
        let record = serde_json::to_value(crate::saves::latest(&ended).unwrap()).unwrap();
        assert_eq!(record["finished"], true);
        drop(s);

        let mut c = ClientSession::continue_newest(&dir).unwrap();
        assert_eq!(c.game_save().unwrap(), game);
        assert_eq!(c.plan.orders, orders);
        assert_eq!(c.campaign(), campaign);
        c.call(r#"{"m":"end_turn"}"#).unwrap();
        c.autosave(&dir, 3_000).unwrap();
        assert_eq!(crate::saves::newest_game(&dir).len(), 2);

        // A game the classic screens saved later (the web's record and text) is the one Continue opens.
        let mut web = session();
        let text = web.save(4_000).unwrap();
        let record = crate::saves::SaveMeta {
            campaign: "0b1c2d3e-4f50-4a6b-8c7d-9e0f1a2b3c4d".into(),
            turn: 1,
            saved_at: legatum_client::envelope::iso_timestamp(4_000),
            label: "Player".into(),
            faction: Some("Egypt".into()),
            humans: None,
            orders: false,
            finished: false,
        };
        crate::saves::keep(&dir, &record, &text).unwrap();
        let w = ClientSession::continue_newest(&dir).unwrap();
        assert_eq!((w.campaign(), w.view.turn), (record.campaign.as_str(), 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Load an earlier turn lists this game's kept turns before this one, goes back to one on the same
    /// campaign (the next autosave drops the turns after it), and records the rewind in the save.
    #[test]
    fn an_earlier_turn_opens_on_the_same_game_and_is_recorded() {
        let dir = std::env::temp_dir().join(format!("legatum-earlier-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = session();
        let start = s.game_save().unwrap();
        s.autosave(&dir, 1_000).unwrap();
        let page = s.earlier_turns(&dir, 1_000, 0);
        assert_eq!(page.turns.len(), 0);
        assert!(page.empty.starts_with("No earlier turn is saved yet."));
        for (turn, ms) in [(2, 2_000), (3, 3_000)] {
            s.call(r#"{"m":"end_turn"}"#).unwrap();
            assert_eq!(s.view.turn, turn);
            s.autosave(&dir, ms).unwrap();
        }
        let page = s.earlier_turns(&dir, 3_000 + 12 * 60_000, 0);
        let turns: Vec<u32> = page.turns.iter().map(|t| t.turn).collect();
        assert_eq!(turns, vec![2, 1]);
        assert_eq!(
            page.leaving,
            "You are on turn 3. The game opens at the start of the turn you choose."
        );
        // The view of a finished game has moved on to the turn after the last.
        let mut over = s.view.clone();
        (over.finished, over.turn_limit) = (true, Some(2));
        assert_eq!(
            leaving_turn(&over),
            "This game ended on turn 2. It opens at the start of the turn you choose."
        );
        over.continued_after_victory = true;
        assert_eq!(leaving_turn(&over), page.leaving);
        assert_eq!(
            page.turns[1].forecast,
            "Turns 1 and 2 are played again. What you did in them is lost."
        );
        assert!(
            page.turns[1].detail.ends_with("4000 BC · 12 min ago"),
            "{}",
            page.turns[1].detail
        );
        // Orders given this turn are lost as well, and the page says so.
        s.call(r#"{"m":"next_unit"}"#).unwrap();
        let unit = s.selected_unit().unwrap().id;
        s.call(&json!({ "m": "skip", "unit": unit, "on": true }).to_string())
            .unwrap();
        assert!(!s.plan.orders.is_empty());
        assert!(
            s.earlier_turns(&dir, 3_000, 0).turns[0]
                .forecast
                .ends_with(", and your orders this turn, are lost.")
        );
        // Only a kept, earlier turn opens; the session it came from is untouched by a refusal.
        assert_eq!(
            s.load_earlier(&dir, 3, 4_000).err().as_deref(),
            Some("Turn 3 could not be opened. Choose another turn.")
        );
        let mut back = s.load_earlier(&dir, 1, 5_000).unwrap();
        assert_eq!(back.view.turn, 1);
        assert_eq!(back.game_save().unwrap(), start);
        assert_eq!(back.campaign(), s.campaign());
        drop(s);
        back.autosave(&dir, 6_000).unwrap();
        let kept: Vec<u32> = crate::saves::game_turns(&dir, back.campaign())
            .iter()
            .map(|m| m.turn)
            .collect();
        assert_eq!(kept, vec![1]);
        let saved = parse_envelope(&back.save(7_000).unwrap()).unwrap();
        assert_eq!(
            saved.rewinds,
            Some(json!([{"at": "1970-01-01T00:00:05.000Z", "from_turn": 3, "to_turn": 1}]))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Orders kept with the turn gone back to are lost, as the page says: it opens at its start. Continue keeps them.
    #[test]
    fn an_earlier_turn_opens_without_the_orders_kept_with_it() {
        let dir =
            std::env::temp_dir().join(format!("legatum-earlier-orders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = session();
        s.call(r#"{"m":"next_unit"}"#).unwrap();
        let unit = s.selected_unit().unwrap().id;
        s.call(&json!({ "m": "skip", "unit": unit, "on": true }).to_string())
            .unwrap();
        s.autosave(&dir, 1_000).unwrap();
        let kept = crate::saves::game_turns(&dir, s.campaign()).remove(0);
        let text = crate::saves::read(&dir, &kept).unwrap();
        assert_eq!(
            ClientSession::load(&text).unwrap().plan.orders,
            s.plan.orders
        );
        s.call(r#"{"m":"end_turn"}"#).unwrap();
        s.autosave(&dir, 2_000).unwrap();
        let back = s.load_earlier(&dir, 1, 3_000).unwrap();
        assert_eq!(back.view.turn, 1);
        assert!(back.plan.orders.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A game saved to file opens again from that file exactly (and the web's extra fields ride
    /// along); a file that is not a save, a broken one or one with older rules is refused in words.
    #[test]
    fn a_saved_file_round_trips_and_a_bad_file_is_refused_plainly() {
        use legatum_client::savefile::{
            DAMAGED_SAVE_MESSAGE, NOT_A_SAVE_MESSAGE, OTHER_PLAYERS_MESSAGE, WATCHED_GAME_MESSAGE,
        };
        let mut s = session();
        s.call(r#"{"m":"end_turn"}"#).unwrap();
        s.call(r#"{"m":"next_unit"}"#).unwrap();
        let unit = s.selected_unit().unwrap().id;
        s.call(&json!({ "m": "skip", "unit": unit, "on": true }).to_string())
            .unwrap();
        let text = s.save(9_000).unwrap();
        let mut opened = ClientSession::open_file(&text).unwrap();
        assert_eq!(opened.game_save().unwrap(), s.game_save().unwrap());
        assert_eq!(opened.plan.orders, s.plan.orders);
        assert_ne!(opened.campaign(), s.campaign());
        assert_eq!(opened.save(9_000).unwrap(), text);

        // A web save's fields the phone does not use come back in its saves.
        let mut web: Value = serde_json::from_str(&text).unwrap();
        web["liveFeedbackEnabled"] = json!(true);
        web["unitIntros"] = json!(["0:archer", "Warrior"]);
        web["rewinds"] =
            json!([{"at": "2026-12-01T00:00:00.000Z", "from_turn": 5, "to_turn": 3}, {"bad": 1}]);
        web["playtest"] = json!("Playtest 500");
        let mut opened = ClientSession::open_file(&web.to_string()).unwrap();
        let again: Value = serde_json::from_str(&opened.save(9_000).unwrap()).unwrap();
        assert_eq!(again["liveFeedbackEnabled"], json!(true));
        // What it has introduced, and every kind of unit it has: never a name that is not a unit's.
        let shown = again["unitIntros"].as_array().unwrap();
        assert!(
            shown.contains(&json!("0:archer")) && shown.len() > 1,
            "{shown:?}"
        );
        assert!(!shown.contains(&json!("Warrior")));
        assert_eq!(again["rewinds"].as_array().unwrap().len(), 1);

        assert_eq!(
            ClientSession::open_file("hello").err().as_deref(),
            Some(NOT_A_SAVE_MESSAGE)
        );
        let mut older = web.clone();
        let mut game: Value = serde_json::from_str(older["game"].as_str().unwrap()).unwrap();
        game["save_version"] = json!(1);
        older["game"] = json!(game.to_string());
        assert_eq!(
            ClientSession::open_file(&older.to_string())
                .err()
                .as_deref(),
            Some(
                "This game was saved by Playtest 500 with older rules and can't continue. The file is not changed."
            )
        );
        let mut broken = web.clone();
        broken["game"] =
            json!(r#"{"save_version":0}"#.replace('0', &legatum_core::RULES_VERSION.to_string()));
        assert_eq!(
            ClientSession::open_file(&broken.to_string())
                .err()
                .as_deref(),
            Some(DAMAGED_SAVE_MESSAGE)
        );
        let mut two = web;
        let mut game: Value = serde_json::from_str(two["game"].as_str().unwrap()).unwrap();
        game["players"][1]["is_human"] = json!(true);
        two["game"] = json!(game.to_string());
        assert_eq!(
            ClientSession::open_file(&two.to_string()).err().as_deref(),
            Some(OTHER_PLAYERS_MESSAGE)
        );
        // The website's file of a watched AI vs AI game: nobody to play as, and not a broken file.
        let setup =
            legatum_wasm::standard_setup_json("11", "Egypt", "Rome", "Player", "B").unwrap();
        let mut setup: Value = serde_json::from_str(&setup).unwrap();
        for player in setup["players"].as_array_mut().unwrap() {
            player["is_human"] = json!(false);
        }
        let mut watched = two;
        watched["game"] = json!(
            Game::from_setup_json(&setup.to_string())
                .unwrap()
                .save_json()
        );
        assert_eq!(
            ClientSession::open_file(&watched.to_string())
                .err()
                .as_deref(),
            Some(WATCHED_GAME_MESSAGE)
        );
    }

    /// Uploads (`crate::feedback`) follow the web's checkpoints, carry the spoken notes, and are named as the
    /// upload server requires; the notes and the feedback switch survive a save and Continue.
    #[test]
    fn uploads_follow_the_checkpoints_and_carry_spoken_notes() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("legatum-uploads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let read = |dir: &std::path::Path| -> Vec<Value> {
            let mut out = Vec::new();
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                assert!(path.to_str().unwrap().ends_with(".json.gz"), "{path:?}");
                let mut text = String::new();
                flate2::read::GzDecoder::new(std::fs::File::open(&path).unwrap())
                    .read_to_string(&mut text)
                    .unwrap();
                out.push(serde_json::from_str(&text).unwrap());
            }
            out
        };

        // The app's own setup: every seat under its default name, as the upload needs.
        let setup = serde_json::to_string(&solo_setup(11, Faction::Egypt)).unwrap();
        let mut s = ClientSession::new(&setup).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        // The game's start is a checkpoint, queued once.
        assert!(s.queue_upload(&dir).unwrap());
        assert!(!s.queue_upload(&dir).unwrap());
        let records = read(&dir);
        assert_eq!(records.len(), 1);
        let id = records[0]["metadata"]["game_id"]
            .as_str()
            .unwrap()
            .to_string();
        // infra/games GAME_ID_RE: web-<13 digits>-<16 hex>-<16 hex>.
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.len(), 4, "{id}");
        assert_eq!(
            (parts[0], parts[1].len(), parts[2].len(), parts[3].len()),
            ("web", 13, 16, 16)
        );
        assert!(parts[2..].iter().all(|p| {
            p.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }));
        // Every seat under its default name.
        for seat in records[0]["metadata"]["seats"].as_array().unwrap() {
            let name = seat["name"].as_str().unwrap();
            assert!(
                name.starts_with("Player ") || name.starts_with("AI "),
                "{name}"
            );
        }
        assert!(records[0].get("live_feedback").is_none());

        // A note, stamped with the turn and the selected unit.
        assert!(!s.feedback_on());
        s.set_feedback_on(true);
        s.call(r#"{"m":"next_unit"}"#).unwrap();
        assert!(s.add_note("  the settler   should go north ", 1_795_000_000_000));
        assert!(!s.add_note("   ", 1_795_000_000_000));
        assert!(s.add_note("oops", 1_795_000_000_000));
        assert!(s.drop_last_note());
        assert_eq!(s.notes().len(), 1);
        // SAFETY: a live session; the answer is a string the engine made, freed once.
        unsafe {
            let last = legatum_client_last_note(&mut s);
            assert_eq!(
                CStr::from_ptr(last).to_str().unwrap(),
                "the settler should go north"
            );
            crate::legatum_engine_free(last);
        }
        let note = s.notes()[0].clone();
        assert_eq!(
            (note["turn"].as_u64(), note["text"].as_str()),
            (Some(1), Some("the settler should go north"))
        );
        assert_eq!(note["focus"]["panel"], "unit");
        assert!(
            note["focus"]["selection"]
                .as_str()
                .unwrap()
                .starts_with("unit:")
        );
        assert!(note["focus"]["hex"].is_array());

        // Turns 1 to 5 each upload, 6 to 9 do not, 10 does; each replaces the game's file waiting to be sent.
        let mut queued = Vec::new();
        for _ in 0..10 {
            s.call(r#"{"m":"end_turn"}"#).unwrap();
            if s.queue_upload(&dir).unwrap() {
                queued.push(s.view.turn - 1);
            }
        }
        assert_eq!(queued, vec![1, 2, 3, 4, 5, 10]);
        let records = read(&dir);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["metadata"]["game_id"], id.as_str());
        assert_eq!(records[0]["metadata"]["turn_count"], 10);
        assert_eq!(records[0]["live_feedback"], json!([&note]));

        // The save keeps the notes and the switch as the web's does, and Continue brings both back.
        let text = s.save(5_000).unwrap();
        let envelope: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(envelope["liveFeedbackEnabled"], true);
        assert_eq!(envelope["liveFeedback"], json!([&note]));
        let back = ClientSession::load(&text).unwrap();
        assert!(back.feedback_on());
        assert_eq!(back.notes(), s.notes());
        s.set_feedback_on(false);
        let off: Value = serde_json::from_str(&s.save(6_000).unwrap()).unwrap();
        assert!(off.get("liveFeedbackEnabled").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A map tap with a picker open only puts it away (no order behind a hidden forecast); the
    /// Research page shows the current choice; the top bar's turns follow the chosen technology.
    #[test]
    fn a_picker_absorbs_map_taps_and_turns_follow_the_choice() {
        let mut s = session();
        let snap = s.call(r#"{"m":"next_unit"}"#).unwrap();
        let orders = snap.orders.len();
        let snap = s.call(r#"{"m":"open_research"}"#).unwrap();
        let page = snap.research_page.expect("the Research page is open");
        let unit = s.selected_unit().expect("a unit is selected").pos;
        let tap = json!({ "m": "tap", "hex": { "q": unit.q + 1, "r": unit.r } }).to_string();
        let snap = s.call(&tap).unwrap();
        assert!(snap.research_page.is_none(), "the tap put the page away");
        assert!(snap.preview.is_none(), "and previewed nothing");
        assert_eq!(snap.orders.len(), orders, "and gave no order");

        let pick = page.choices().next().expect("a technology to research");
        let snap = s
            .call(&json!({ "m": "research", "tech": pick.tech }).to_string())
            .unwrap();
        assert_eq!(snap.research.queue[0].item, pick.tech);
        let turns = snap.research.turns_left.unwrap();
        assert_eq!(pick.when.as_deref(), Some(&*format!("{turns} turns")));
        let snap = s.call(r#"{"m":"open_research"}"#).unwrap();
        let now = snap.research_page.unwrap().now.unwrap();
        assert_eq!(now.tech, pick.tech);
    }

    /// The turn button reaches every waiting unit: with three waiting and none given orders,
    /// pressing it from the first goes round all three, never two in turn.
    #[test]
    fn next_decision_goes_round_every_waiting_unit() {
        let mut s = session();
        // Settle the cities and research so only units are left to decide, ending turns until
        // three units or more wait for orders.
        for _ in 0..30 {
            // Found a city with any unit that can, so the cities train more units.
            let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
            for d in &snap.decisions {
                if let Decision::Unit { id, .. } = d {
                    let picked = s
                        .call(&json!({ "m": "select_unit", "unit": id }).to_string())
                        .unwrap();
                    if let Some(Selected::Unit {
                        found: Some(FoundState { ok: true, .. }),
                        ..
                    }) = picked.selected
                    {
                        s.call(&json!({ "m": "found", "unit": id, "on": true }).to_string())
                            .unwrap();
                    }
                }
            }
            for _ in 0..8 {
                let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
                match snap.decisions.first() {
                    Some(Decision::City { id, .. }) => {
                        let id = *id;
                        let snap = s.call(r#"{"m":"next_decision"}"#).unwrap();
                        let Some(ProductionPage { rows, .. }) = snap.production_page else {
                            panic!("the city's picker opens");
                        };
                        let row = rows.iter().find(|r| r.blocked.is_none()).unwrap();
                        s.call(&json!({ "m": "build", "city": id, "item": row.item }).to_string())
                            .unwrap();
                    }
                    Some(Decision::Research { .. }) => {
                        let snap = s.call(r#"{"m":"next_decision"}"#).unwrap();
                        let page = snap.research_page.expect("the Research page opens");
                        let tech = page.choices().next().unwrap().tech;
                        s.call(&json!({ "m": "research", "tech": tech }).to_string())
                            .unwrap();
                    }
                    _ => break,
                }
            }
            let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
            let units = snap
                .decisions
                .iter()
                .filter(|d| matches!(d, Decision::Unit { .. }))
                .count();
            if units >= 3 {
                break;
            }
            s.call(r#"{"m":"end_turn"}"#).unwrap();
            s.moments.clear();
        }
        let snap = s.call(r#"{"m":"deselect"}"#).unwrap();
        let waiting: Vec<UnitId> = snap
            .decisions
            .iter()
            .filter_map(|d| match d {
                Decision::Unit { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert!(
            waiting.len() >= 3,
            "the start has three units or more waiting: {waiting:?}"
        );
        let mut seen = Vec::new();
        for _ in 0..waiting.len() {
            s.call(r#"{"m":"next_decision"}"#).unwrap();
            seen.push(s.selected_unit().expect("a unit in hand").id);
        }
        seen.sort();
        seen.dedup();
        assert_eq!(
            seen.len(),
            waiting.len(),
            "Next reached every waiting unit: {seen:?}"
        );
    }

    fn changes(s: &ClientSession) -> u64 {
        s.with_game(|g| Ok(g.change_count())).unwrap()
    }

    /// Selecting, previewing and ordering change the map's marks (and their version) but never the game, so the map
    /// redraws its overlay without taking in a new view or repainting land.
    #[test]
    fn taps_move_the_marks_and_never_the_game() {
        let mut s = session();
        let h = s.handle();
        let game_changes = changes(&s);
        let v0 = marks_version(h).expect("published at the start");
        assert_eq!(
            marks(h).unwrap().1,
            Marks::default(),
            "nothing selected yet"
        );

        // The advisor's plan comes from its own thread, and its tile is a mark: not between the calls below.
        s.wait_for_advice();
        let snap = s.call(r#"{"m":"next_unit"}"#).unwrap();
        let Some(Selected::Unit { id, pos, .. }) = snap.selected else {
            panic!("a unit is selected");
        };
        let v1 = marks_version(h).unwrap();
        assert!(v1 > v0);
        let m = marks(h).unwrap().1;
        assert_eq!(m.selected, Some(pos));
        assert_eq!(m.reach.len(), snap.reach.len());
        assert!(!m.reach.is_empty(), "a unit with moves reaches somewhere");
        assert_eq!(m.reach_from, Some(pos));
        assert!(m.route.is_none());

        // A request that changes nothing leaves the version alone.
        s.call(r#"{"m":"snapshot"}"#).unwrap();
        assert_eq!(marks_version(h), Some(v1));

        // Preview the farthest reachable tile: a route waiting for its second tap.
        let far = *snap
            .reach
            .iter()
            .max_by_key(|t| (t.distance(pos), t.q, t.r))
            .unwrap();
        let tap = json!({ "m": "tap", "hex": far }).to_string();
        s.call(&tap).unwrap();
        let m = marks(h).unwrap().1;
        let route = m.route.expect("a previewed route");
        assert!(route.confirm);
        assert_eq!(route.from, pos);
        assert_eq!(route.steps.last().unwrap().hex, far);
        assert!(route.steps.last().unwrap().ends_turn);
        assert_eq!(waiting_tile(h), Some(far));

        // The second tap orders it; the next unit is selected and the order shows as a pending line.
        s.call(&tap).unwrap();
        assert_eq!(waiting_tile(h), None);
        let m = marks(h).unwrap().1;
        assert!(m.selected != Some(pos) || m.route.is_none());
        let line = m
            .pending
            .iter()
            .find(|l| l.from == pos)
            .expect("a pending line");
        assert_eq!(line.to, far);
        assert!(!line.attack);
        // Selecting the ordered unit again shows its route (no longer waiting for a tap) and no line of its own.
        s.call(&json!({ "m": "select_unit", "unit": id }).to_string())
            .unwrap();
        let m = marks(h).unwrap().1;
        assert!(!m.route.expect("its ordered route").confirm);
        assert!(m.pending.iter().all(|l| l.from != pos));

        s.call(r#"{"m":"deselect"}"#).unwrap();
        let m = marks(h).unwrap().1;
        assert_eq!((m.selected, m.reach.len(), m.route), (None, 0, None));
        assert_eq!(m.pending.len(), 1);
        assert_eq!(changes(&s), game_changes, "no tap changed the game");
        drop(s);
        assert_eq!(marks_version(h), None, "a closed session's marks go");
    }

    /// A finger never hovers, so a city's banner stays whole over a unit that is merely behind it, and fades only when
    /// that unit is selected.
    #[test]
    fn a_banner_fades_only_over_the_selected_unit() {
        use legatum_render::pieces::layout::{
            BANNER_FOCUS_ALPHA, UnitBox, banner_unit_overlap_alpha,
        };
        let mut s = session();
        // The advisor's ring depends on whether its background plan was ready, which would make the marks below vary.
        s.advisor.enabled = false;
        let h = s.handle();
        let unit = s.view.units.iter().find(|u| u.owner == s.view.me);
        let (id, pos) = unit.map(|u| (u.id, u.pos)).expect("a unit of ours");
        let alpha = || {
            let behind = [UnitBox {
                id,
                pos,
                rect: (10.0, 10.0, 20.0, 20.0),
            }];
            let city = Hex::new(pos.q, pos.r + 1);
            let focus = focus(h).expect("published");
            banner_unit_overlap_alpha((0.0, 0.0, 60.0, 20.0), city, false, &behind, &focus)
        };
        assert_eq!(alpha(), 1.0, "nothing selected");
        let select = json!({ "m": "select_unit", "unit": id }).to_string();
        s.call(&select).unwrap();
        assert_eq!(alpha(), BANNER_FOCUS_ALPHA);

        // Its twin on the same tile changes no mark, but the map must still hear of it.
        let (before, marked) = marks(h).unwrap();
        let mut twin = s.view.units.iter().find(|u| u.id == id).unwrap().clone();
        twin.id = UnitId(9_999);
        s.view.units.push(twin);
        s.selected = Some(Selection::Unit(UnitId(9_999)));
        s.publish_marks();
        let (after, still) = marks(h).unwrap();
        assert_eq!(still, marked);
        assert!(after > before);
        assert_eq!(alpha(), 1.0, "the unit behind is no longer in hand");
        s.call(r#"{"m":"deselect"}"#).unwrap();
        assert_eq!(alpha(), 1.0, "let go again");
    }

    /// End turn's summary names what happened to the player in the web report's words ("Bern grew to 3
    /// population"), a few lines at most. Growth that unlocks something is a strip instead ("Bern grew to 2").
    #[test]
    fn the_turn_summary_says_what_happened() {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        let capital = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .name
            .clone();
        let mut seen = Vec::new();
        let mut strips = Vec::new();
        for _ in 0..15 {
            let snap = s.call(r#"{"m":"end_turn"}"#).unwrap();
            let turn = snap.last_turn.expect("a resolved turn");
            strips.extend(turn["strips"].as_array().unwrap().clone());
            let lines = turn["lines"].as_array().unwrap();
            assert!(lines.len() <= TURN_LINES);
            seen.extend(
                lines
                    .iter()
                    .map(|l| l["text"].as_str().unwrap().to_string()),
            );
        }
        assert!(
            seen.iter()
                .any(|l| l.starts_with(&format!("{capital} grew to 3 population"))),
            "{seen:?}"
        );
        assert!(
            strips
                .iter()
                .any(|s| s["title"] == format!("{capital} grew to 2")),
            "{strips:?}"
        );
    }

    /// A new alarm goes ahead of what still waits from an earlier turn, behind the plate on screen; putting the rest
    /// away at once keeps the alarms and the end.
    #[test]
    fn an_alarm_is_never_skipped() {
        use crate::moments::Moment;
        let mut s = session();
        let plate = |kind| Moment::new(kind, "K".into(), kind.into(), "neutral");
        s.queue_moments(vec![plate("tech"), plate("wonder")]);
        s.queue_moments(vec![
            plate("war"),
            plate("hold"),
            plate("era"),
            plate("defeat"),
        ]);
        let kinds = |s: &ClientSession| s.moments.iter().map(|m| m.kind).collect::<Vec<_>>();
        assert_eq!(
            kinds(&s),
            ["tech", "war", "hold", "wonder", "era", "defeat"]
        );
        s.call(r#"{"m":"dismiss_moment","id":1,"rest":true}"#)
            .unwrap();
        assert_eq!(kinds(&s), ["war", "hold", "defeat"]);
        s.call(r#"{"m":"dismiss_moment","id":1,"rest":true}"#)
            .unwrap();
        assert_eq!(kinds(&s).len(), 3, "that plate is gone already");
    }

    /// Moments show one at a time, the first queued first, over everything: a map tap under one does nothing, its
    /// quiet button puts it away, and Choose research opens the Research page. A film plays once a session.
    #[test]
    fn moments_queue_and_go_away_one_at_a_time() {
        use crate::moments::Moment;
        let mut s = session();
        let mut era = Moment::new("era", "Era II".into(), "The Classical Era".into(), "good");
        era.film = crate::moments::film("classical");
        era.primary = "Choose research".into();
        era.action = Some("research");
        let again = era.clone();
        let lost = Moment::new("city_lost", "A city is lost".into(), "Thebes".into(), "bad");
        s.queue_moments(vec![era, lost, again]);
        let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
        let first = snap.moment.expect("the first moment is on screen");
        assert_eq!((first.kind, first.id, snap.moments_waiting), ("era", 1, 2));
        assert!(first.film.is_some());

        let unit = s
            .view
            .units
            .iter()
            .find(|u| u.owner == s.view.me)
            .unwrap()
            .pos;
        let tap = json!({ "m": "tap", "hex": unit }).to_string();
        let snap = s.call(&tap).unwrap();
        assert!(snap.selected.is_none() || snap.moment.is_some());
        assert_eq!(
            snap.moment.map(|m| m.id),
            Some(1),
            "a tap under the moment does nothing"
        );
        // Nor does a page tapped just as the turn resolved.
        let city = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .id;
        let unit = s
            .view
            .units
            .iter()
            .find(|u| u.owner == s.view.me)
            .unwrap()
            .id;
        s.call(&json!({ "m": "select_unit", "unit": unit }).to_string())
            .unwrap();
        assert!(s.selected_unit().is_some());
        for request in [
            json!({ "m": "unit_order", "unit": unit, "do": "page" }),
            json!({ "m": "open_research" }),
            json!({ "m": "open_rivals" }),
            json!({ "m": "open_city", "city": city }),
            json!({ "m": "open_this_turn" }),
            json!({ "m": "next_decision" }),
        ] {
            let snap = s.call(&request.to_string()).unwrap();
            assert!(
                snap.production_page.is_none()
                    && snap.research_page.is_none()
                    && s.page.is_none()
                    && s.economy.page.is_none(),
                "{request} opened under the moment"
            );
        }

        // With more behind it, Choose research reads Continue and opens nothing under the next plate.
        assert_eq!(
            (first.primary.as_str(), first.action, first.later),
            ("Continue", None, None)
        );
        let read = json!({ "m": "dismiss_moment", "id": first.id, "act": true }).to_string();
        s.call(&read).unwrap();
        // A double tap names the plate it was meant for: the next one stays.
        let snap = s.call(&read).unwrap();
        assert!(snap.research_page.is_none());
        let next = snap.moment.expect("the next moment");
        assert_eq!((next.kind, snap.moments_waiting), ("city_lost", 1));
        let snap = s.call(r#"{"m":"dismiss_moment"}"#).unwrap();
        let last = snap.moment.expect("the last moment");
        assert_eq!(last.kind, "era");
        assert!(last.film.is_none(), "its film already played this session");
        assert_eq!(last.primary, "Choose research");
        let snap = s.call(r#"{"m":"dismiss_moment","act":true}"#).unwrap();
        assert!(snap.research_page.is_some());
        assert!(snap.moment.is_none() && snap.moments_waiting == 0);
        // See the race opens the race page.
        let mut hold = Moment::new(
            "hold",
            "A rival reached the VP target".into(),
            "Rome".into(),
            "bad",
        );
        hold.action = Some("race");
        s.queue_moments(vec![hold]);
        let snap = s.call(r#"{"m":"dismiss_moment","act":true}"#).unwrap();
        assert!(snap.moment.is_none() && snap.rivals.is_some());
        // A war's Diplomacy opens the declarer's page; a plain dismissal opens nothing.
        let rival = s.view.players.iter().find(|p| p.team != s.view.team);
        let rival = rival.unwrap().team;
        s.view.diplomacy.met.push(rival);
        let mut war = Moment::new("war", "Declaration of war".into(), "Rome".into(), "bad");
        war.team = Some(rival);
        war.later_action = Some("diplomacy");
        s.page = None;
        s.queue_moments(vec![war.clone(), war]);
        let snap = s.call(r#"{"m":"dismiss_moment"}"#).unwrap();
        assert!(snap.empire.is_none());
        let snap = s.call(r#"{"m":"dismiss_moment","later":true}"#).unwrap();
        assert_eq!(snap.empire.map(|e| e.team), Some(rival));
        // Nothing to put away: nothing happens.
        assert!(
            s.call(r#"{"m":"dismiss_moment","act":true}"#)
                .unwrap()
                .moment
                .is_none()
        );
    }

    /// An offer and a call from one empire: answering the first puts the second under the same buttons, so the screen has
    /// changed and a quick second tap must wait.
    #[test]
    fn answering_an_offer_with_a_call_behind_it_changes_the_place() {
        let mut s = ClientSession::load(include_str!(
            "../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum"
        ))
        .unwrap();
        let ally = s.view.diplomacy.proposals[0].from;
        let target = s.view.players.iter().map(|p| p.team);
        let mut target = target.filter(|t| *t != ally && *t != s.view.team);
        let call_to_arms = legatum_core::diplomacy::WarCall {
            id: ProposalId(901),
            team: s.view.team,
            ally,
            target: target.next_back().unwrap(),
            created_turn: 1,
            respond_by: 99,
            alliance_version: 0,
            war_version: 0,
        };
        s.view.diplomacy.calls.push(call_to_arms);
        let shown = |s: &mut ClientSession, request: Value| {
            let snap = s.call(&request.to_string()).unwrap();
            let waiting = snap.empire.as_ref();
            let waiting = waiting.and_then(|e| e.answers.iter().find(|a| a.answered.is_none()));
            (snap.place.clone(), waiting.map(|w| w.id))
        };
        let (place, first) = shown(&mut s, json!({ "m": "open_empire", "team": ally }));
        let first = first.expect("one waits");
        let answer = json!({ "m": "answer", "proposal": first, "accept": false });
        let (after, second) = shown(&mut s, answer);
        assert!(second.is_some_and(|w| w != first), "{second:?}");
        assert_ne!(after, place);
        // A War on the call's target comes first: nothing is left to answer.
        let target = s.view.diplomacy.calls[0].target;
        let war = |against| Order::DeclareWar {
            against,
            breach: false,
        };
        let ended = |s: &mut ClientSession| {
            let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
            let asked = snap.decisions.iter().any(|d| match d {
                Decision::Diplomacy { id, .. } => *id == ProposalId(901),
                _ => false,
            });
            let cards = snap.empire.unwrap().answers;
            let call = cards.into_iter().find(|a| a.call).unwrap();
            assert_eq!(
                call.ended, !asked,
                "the page and the turn's decisions agree"
            );
            call.ended.then(|| call.lines[0].clone())
        };
        assert_eq!(ended(&mut s), None);
        s.plan.orders.push(war(target));
        let line = ended(&mut s).unwrap();
        assert!(line.starts_with("Your declaration starts the war with "));
        // So does a War on another empire that the target defends, and only that one.
        s.plan.orders.pop();
        let me = s.view.team;
        let mut others = s.view.players.iter().map(|p| p.team);
        let third = others
            .find(|t| ![me, ally, target].contains(t))
            .expect("a third empire");
        s.plan.orders.push(war(third));
        s.view.diplomacy.actions.retain(|a| a.order != war(third));
        assert_eq!(ended(&mut s), None);
        s.view
            .diplomacy
            .actions
            .push(legatum_core::diplomacy::DiplomaticAction {
                order: war(third),
                effective_turn: s.view.turn,
                cost: 0,
                upkeep: 0,
                betrayal: false,
                new_wars: vec![legatum_core::diplomacy::NewWar {
                    team: target,
                    enemy: me,
                }],
                calls: vec![],
                also_agree: vec![],
                blocked_reason: None,
            });
        let line = ended(&mut s).unwrap();
        assert!(line.starts_with("Your declaration puts you at War with "));
        // A Join queued before that War says it won't happen, and why; without the War it stands, and a Decline always does.
        let answered = |s: &mut ClientSession, accept, war: Option<Order>| {
            s.plan.orders = vec![Order::RespondToProposal {
                proposal: ProposalId(901),
                accept,
                explanation: None,
            }];
            s.plan.orders.extend(war);
            let page = s.call(r#"{"m":"snapshot"}"#).unwrap().empire.unwrap();
            let call = page.answers.into_iter().find(|a| a.call).unwrap();
            assert!(!call.ended);
            call.answered_line.unwrap()
        };
        let enemy = crate::moments::the_teams_named(&s.view, &[target]);
        let joining = format!("Join the war on {enemy}: when you end the turn");
        assert_eq!(answered(&mut s, true, None), joining);
        let line = answered(&mut s, true, Some(war(third)));
        assert!(
            line.starts_with(&format!(
                "Join the war on {enemy}: won't happen. Your declaration puts you at War with "
            )),
            "{line}"
        );
        let line = answered(&mut s, false, Some(war(third)));
        assert_eq!(
            line,
            format!("Decline the war on {enemy}: when you end the turn")
        );
        // Two Joins that bring the same War: the first by id stands, and the later one says it won't happen, and why.
        let mut second = s.view.diplomacy.calls[0].clone();
        second.id = ProposalId(902);
        s.view.diplomacy.calls.push(second);
        let both = |s: &mut ClientSession, first, war: Option<Order>| {
            let reply = |id, accept| Order::RespondToProposal {
                proposal: ProposalId(id),
                accept,
                explanation: None,
            };
            s.plan.orders = vec![reply(902, true), reply(901, first)];
            s.plan.orders.extend(war);
            let page = s.call(r#"{"m":"snapshot"}"#).unwrap().empire.unwrap();
            let calls = page.answers.into_iter().filter(|a| a.call);
            let lines: Vec<_> = calls
                .map(|a| (a.lapses, a.answered_line.unwrap()))
                .collect();
            (lines[0].clone(), lines[1].clone())
        };
        let (first, later) = both(&mut s, true, None);
        assert_eq!(first, (false, joining.clone()));
        assert!(later.0);
        let said = &later.1;
        assert!(
            said.starts_with(&format!(
                "Join the war on {enemy}: won't happen. You already plan to join "
            )),
            "{said}"
        );
        // This turn's row names the Join that comes first (here the same ally's, so the war it is on too).
        let call = &s.view.diplomacy.calls[1];
        let (short, _) = crate::rivals::join_lapse(&s.view, &s.plan.orders, call).unwrap();
        assert!(
            short.starts_with("you join ")
                && short.contains(" war on ")
                && short.ends_with(" first"),
            "{short}"
        );
        // Left unanswered, the later call asks for nothing, on the page or in the turn's decisions.
        for (accept, asks) in [(true, false), (false, true)] {
            s.plan.orders = vec![Order::RespondToProposal {
                proposal: ProposalId(901),
                accept,
                explanation: None,
            }];
            let snap = s.call(r#"{"m":"snapshot"}"#).unwrap();
            let asked = snap
                .decisions
                .iter()
                .any(|d| matches!(d, Decision::Diplomacy { id, .. } if *id == ProposalId(902)));
            let cards = snap.empire.unwrap().answers;
            let later = cards.iter().find(|a| a.id == ProposalId(902)).unwrap();
            assert_eq!((asked, later.ended), (asks, !asks));
            if !asks {
                assert!(later.lines[0].starts_with("You already plan to join "));
                assert!(later.lines[0].ends_with(". You don't need to reply."));
            }
        }
        // Declining the first leaves the later one standing.
        let (_, later) = both(&mut s, false, None);
        assert_eq!(later, (false, joining.to_string()));
        // On another target, it lapses only when the first Join brings that target in too.
        s.view.diplomacy.calls[1].target = third;
        let other = crate::moments::the_teams_named(&s.view, &[third]);
        let (_, later) = both(&mut s, true, None);
        assert_eq!(
            later,
            (
                false,
                format!("Join the war on {other}: when you end the turn")
            )
        );
        let joins_first = Order::RespondToProposal {
            proposal: ProposalId(901),
            accept: true,
            explanation: None,
        };
        let mut brings = s.view.diplomacy.actions.last().unwrap().clone();
        brings.order = joins_first.clone();
        brings.new_wars[0].team = third;
        let actions = &mut s.view.diplomacy.actions;
        actions.retain(|a| a.order != joins_first);
        actions.push(brings);
        let (_, later) = both(&mut s, true, None);
        assert!(later.0 && later.1.contains(" also puts you at War with "));
    }

    /// A route's risk is told in the web's words (`path.ts::routeRiskText`), naming whose unit is in the way.
    #[test]
    fn route_risks_are_told_as_the_web_tells_them() {
        let s = session();
        let unit = s.view.units.iter().find(|u| u.owner == s.view.me).unwrap();
        let name = unit_name(&s.view, unit.owner, unit.kind);
        let kind = if unit.military {
            "military units"
        } else {
            "civilians"
        };
        let mut risk = RouteRisk {
            hex: unit.pos,
            unit: unit.id,
            stays: true,
            detour: false,
            reserved: false,
            persistent: false,
            destination: true,
        };
        assert_eq!(
            risk_text(&s.view, &risk),
            (
                format!(
                    "Your {name} is already on that tile. Two {kind} can't share a tile, so this unit stops next to it."
                ),
                false
            )
        );
        risk.destination = false;
        risk.reserved = true;
        assert_eq!(
            risk_text(&s.view, &risk),
            (
                format!("Moves through this tile right behind your {name}."),
                true
            )
        );
        risk.reserved = false;
        assert_eq!(
            risk_text(&s.view, &risk).0,
            format!(
                "Your {name} is in the way and stays there this turn, so this unit waits behind it."
            )
        );
    }
}
