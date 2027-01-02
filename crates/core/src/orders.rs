use crate::hex::Hex;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Everything a player can tell the game in one turn. Orders are collected from every player,
/// then resolved together (see rules::resolve_turn).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Order {
    DeclareWar {
        against: TeamId,
        #[serde(default)]
        breach: bool,
    },
    /// Leave an Alliance (`Agreement::Security`); takes effect next turn. Inside its protected
    /// window it costs Gold and is a betrayal. `Agreement::OpenBorders` ends Open Borders
    /// (deals on): free, never a betrayal, next turn.
    BreakTreaty {
        with: TeamId,
        agreement: crate::diplomacy::Agreement,
    },
    ProposeTreaty {
        to: TeamId,
        kind: crate::diplomacy::TreatyKind,
        /// Deals (`GameSetup::deals`): Gold that changes hands when the treaty takes effect.
        /// Positive: the proposer pays it to the other team; negative: the proposer asks the
        /// other team to pay its absolute value. At most 999 either way. Omitted when 0.
        #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
        gold: i32,
        /// Deals (`GameSetup::deals`): Gold per turn paid for `GPT_DEAL_TURNS` (30) turns after
        /// the treaty takes effect. Positive: proposer pays recipient; negative: proposer demands
        /// from recipient. Omitted when 0.
        #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
        gold_per_turn: i32,
        /// Food supplied each turn. The proposer gives a positive amount or asks for a negative one.
        #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
        food_per_turn: i32,
        /// Deals (`GameSetup::deals`): strategic resources that change hands once, when
        /// the deal takes effect. Positive: the proposer gives them; negative: the recipient does.
        /// Omitted when empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        resources: Vec<crate::diplomacy::ResourceTerm>,
    },
    /// Offer Peace with city terms, in the Peace slot. The
    /// listed cities change legal owner: an occupied one stays with its occupier, any other goes to
    /// the proposer. Every other occupied city between the two teams goes home.
    ProposeSettlement {
        to: TeamId,
        #[serde(default)]
        cities: Vec<CityId>,
        /// Not an offer: Peace on these terms this turn, which an enemy with no free city can't
        /// refuse (`limited_wars::impose_blocker`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        impose: bool,
        /// Deals (`GameSetup::deals`): what the empire that gets cities back pays for them
        /// (`concessions`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        concession: Option<crate::concessions::Concession>,
    },
    /// Join (`join`) or leave the coalition pact against `against`, the race panel's coalition
    /// target (rules 97, `diplomacy::pact`). Takes effect at the turn boundary; one per turn.
    Coalition {
        against: TeamId,
        join: bool,
    },
    RespondToProposal {
        proposal: crate::diplomacy::ProposalId,
        accept: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        explanation: Option<crate::diplomacy::DecisionExplanation>,
    },
    WithdrawProposal {
        proposal: crate::diplomacy::ProposalId,
    },
    /// Set intent and optionally execute a client-planned route for this turn only.
    /// The route excludes the starting tile. Core validates movement, never chooses goals.
    SetAutomation {
        unit: UnitId,
        automation: Option<Automation>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<Hex>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stop_reason: Option<ExploreStopReason>,
    },
    /// A ranged unit in its own city automatically fires at the best visible hostile target.
    SetAutoFire {
        unit: UnitId,
        enabled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<Hex>,
    },
    /// Set a persistent destination. The core pathfinds every turn until the unit arrives.
    MoveUnit {
        unit: UnitId,
        to: Hex,
    },
    /// Follow the confirmed preview (excluding the starting hex), across turns if needed.
    /// The route uses explored, adjacent land tiles. Combat can interrupt it.
    MoveUnitPath {
        unit: UnitId,
        to: Hex,
        path: Vec<Hex>,
        /// Keep the route and destination when blocked; only a new order may reroute.
        /// Use for paths whose intermediate tiles satisfy planner-only constraints.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        stop_on_block: bool,
    },
    /// Stay put until woken, given another order, or a new enemy military unit comes into sight
    /// within the unit's movement range. Heals and fortifies as any resting unit does, and does
    /// not move, shoot or fight. The one standing idle order, for every unit.
    /// Recorded order tapes name it `HoldUnit` or `HealUnit`.
    ///
    /// With `until_healed` the unit rests the same way but the standing order ends by itself the
    /// turn its HP is full: it then asks for orders again (`Event::UnitHealed`). Old tapes never
    /// carry the flag, so they replay as before. Refused for a unit at full HP or one that would
    /// not heal where it stands.
    #[serde(alias = "HoldUnit", alias = "HealUnit")]
    SleepUnit {
        unit: UnitId,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        until_healed: bool,
    },
    /// Do nothing this turn. Clears destinations, automation and a standing Sleep; the unit asks
    /// for orders again next turn.
    SkipUnit {
        unit: UnitId,
    },
    FoundCity {
        unit: UnitId,
    },
    /// A unit on the map fights this turn's combat first and leaves after it if its owner still has
    /// it (`rules::units::leave_disbanded`). Until then it holds its tile. A plane
    /// leaves its hangar at once.
    DisbandUnit {
        unit: UnitId,
    },
    /// Toggle voluntary razing on or off for a captured city. While enabled, the city pauses
    /// growth and loses 1 population each turn after combat and ownership changes, paying 10 Gold
    /// per population removed (the same amount of Food for the Inca) and destroying the city at 0 population.
    Raze {
        city: CityId,
        #[serde(default = "crate::orders::default_true")]
        razing: bool,
    },
    SetProduction {
        city: CityId,
        item: ProductionItem,
    },
    /// Replace the complete plan, including its active first item. Empty means idle.
    SetProductionQueue {
        city: CityId,
        queue: Vec<ProductionItem>,
    },
    /// Buy a separate item at full price without spending the city's production.
    BuyItem {
        city: CityId,
        item: ProductionItem,
    },
    /// Buy an unowned tile next to the city's territory, within its work radius, for Gold.
    /// Shares the city's one purchase per turn with BuyItem.
    BuyTile {
        city: CityId,
        tile: Hex,
    },
    SetResearch {
        tech: TechId,
    },
    /// Replace the whole plan (including the current technology). Empty cancels
    /// research; stored science is retained. A later-era technology must come after every
    /// unknown technology of the eras before it.
    SetResearchQueue {
        techs: Vec<TechId>,
    },
    /// Head for a technology in a later era (the tech tree's goal), or clear the goal with None.
    /// Whenever the research queue runs out, the goal fills it: the current era's technologies,
    /// cheapest first, and the goal itself first once its era opens. Persists until it is known.
    SetResearchGoal {
        tech: Option<TechId>,
    },
    /// Choose the yield generated from Science after the last technology; persists across turns.
    SetScienceConversion {
        to: ScienceConversion,
    },
    /// Buy from the world market (`market`), at a price fixed for the turn. The Gold is paid with the
    /// turn's other purchases, in list order, and the materials arrive at the end of the turn. At
    /// most `market::MOST_A_TURN`, and one hand order per material a turn, to buy or to sell.
    /// Pauses the material's standing rules this turn.
    MarketBuy {
        kind: crate::industry::SupplyKind,
        amount: i32,
    },
    /// Sell free stock to the world market at the end of the turn, at a price fixed for the turn.
    /// Pauses the material's `SetStandingBuy` rule this turn.
    MarketSell {
        kind: crate::industry::SupplyKind,
        amount: i32,
    },
    /// Standing rule: at the end of every turn, from this one on, sell free stock above this amount
    /// while the market pays at least 1 Gold a unit, up to `market::MOST_A_TURN`. None clears it.
    SetSellAbove {
        kind: crate::industry::SupplyKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        above: Option<i32>,
    },
    /// Standing rule: at the end of every turn, from this one on, buy enough to have `keep` free,
    /// while the market asks at most `price` Gold a unit (`market::standing_purchase`). It spends
    /// only Gold the turn's orders leave. None clears it.
    SetStandingBuy {
        kind: crate::industry::SupplyKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<crate::market::BuyRule>,
    },
    /// Ranged units only: attack a target within range without moving. No retaliation.
    RangedAttack {
        unit: UnitId,
        target: Hex,
    },
    /// Upgrade in own territory for gold (see data::UPGRADE_COST_PERCENT). Unit acts next turn.
    UpgradeUnit {
        unit: UnitId,
    },
    /// Buy Siege for a land military unit in own territory (`rules::siege`): its attacks on a
    /// city then ignore enemy Walls until it is removed (`RemoveSiege`). Costs no Gold and 10
    /// Iron (Steel with Industry); the unit acts next turn.
    UpgradeSiege {
        unit: UnitId,
    },
    /// Take equipped Siege off a unit in own territory (`rules::siege`): no Gold, and its materials go
    /// back to the stockpile for later orders this turn; the unit acts next turn.
    RemoveSiege {
        unit: UnitId,
    },
    /// Choose one of the two A/B veteran specializations for a ground combat unit that has
    /// reached an unpicked promotion tier (1..=3). Free action (does not consume the unit's
    /// turn), heals +20 HP (capped at 100), and persists across upgrades (`rules::promotion`).
    PromoteUnit {
        unit: UnitId,
        perk: VeteranPerk,
    },
    /// Rename a level 3+ ground combat veteran (`rules::promotion`). Free action (does not
    /// consume the unit's turn), validated for owner, level >= 3, and sanitized length.
    RenameUnit {
        unit: UnitId,
        name: String,
    },
    /// Land military unit (not Scout, not occupation-locked) pillages an at-War empire's
    /// improved, non-pillaged resource tile (non-city-centre). Clears fortify; resolves after
    /// ranged fire and movement combat if the unit survives.
    Pillage {
        unit: UnitId,
    },
    /// An aircraft in a city's hangar strikes a tile: a Bomber within `data::BOMBER_RANGE` of its
    /// city, a Fighter within `data::FIGHTER_STRIKE_RANGE`, in the ranged phase with no
    /// retaliation, unless a Fighter on guard intercepts (`rules::air`). A Fighter that strikes
    /// has used its turn and does not intercept.
    AirStrike {
        plane: UnitId,
        target: Hex,
    },
    /// An aircraft moves to another own city's hangar with room, at any distance, at the end
    /// of the ranged phase; it cannot strike that turn.
    Rebase {
        plane: UnitId,
        to: CityId,
    },
    /// An aircraft in a city's hangar scouts a tile within its strike range (any tile on the map,
    /// seen or not): the tiles within `data::RECON_RADIUS` of it are in the team's sight for the
    /// next turn only, so a strike can be ordered then (`rules::air`). It uses the aircraft's one
    /// order, so it cannot strike that turn; a Fighter still guards.
    AirRecon {
        plane: UnitId,
        target: Hex,
    },
    /// Stand down for this turn, including during raids, to repair in the hangar.
    AirHeal {
        plane: UnitId,
    },
    /// Upgrade a based aircraft to its newest researched form for Gold (and a spare of the new
    /// form's resource when it changes): a Fighter or Bomber to its Stealth form, a Biplane to a
    /// Fighter or a Bomber. `to` picks the line where there is a choice (the Biplane's: Fighter
    /// or Bomber, `data::upgrade_choices`); None takes the default line.
    UpgradeAircraft {
        plane: UnitId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<UnitKind>,
    },
    /// A one-time empire or unit action (the great deeds): see [`Action`].
    Action {
        action: Action,
    },
    /// Give Gold to a living teammate (same team, never yourself), or, with deals on
    /// (`GameSetup::deals`), to any living empire your team has met and is not at War with. It moves after every empire's
    /// purchases and this turn's combat, capped at the Gold the giver has left then, so the teammate can spend
    /// it from next turn (`rules::gifts`).
    GiveGold {
        to: PlayerId,
        amount: i32,
    },
    /// Byzantium only (`buy_city`, rules 85): buy a bordering rival non-capital city at the end
    /// of the turn for its current price (`buy_city::price`). The Gold goes to the seller and
    /// each prior purchase raises future prices by `buy_city::PRIOR_PURCHASE_PERCENT`%.
    /// (`buy_city::blocker` says why an order is refused). One purchase per turn.
    BuyCity {
        city: CityId,
    },
    /// Mission trees (`missions`): begin a mission in one of your cities, move it to another
    /// (it starts over), or stop it (`city: None`). Free, and counted from this turn.
    PursueMission {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<CityId>,
        chapter: u8,
        route: u8,
        #[serde(default)]
        city: Option<CityId>,
    },
    /// Provinces: what the governor of one of your provinces puts first.
    SetProvinceFocus {
        province: u32,
        focus: crate::provinces::ProvinceFocus,
    },
    /// Provinces, from the player's Industrial era: a hand-run city joins the nearest province
    /// with room, or a new one.
    JoinProvince {
        city: CityId,
    },
    /// Provinces: fill an empty hand-run place with a province city, or turn the offer down
    /// (`city: None`). Before the Industrial era the city must border one you run. The choice
    /// stays open after a no.
    RunByHand {
        #[serde(default)]
        city: Option<CityId>,
    },
    /// Provinces: no Forge in this city. The governor never asks about it again.
    DeclineForge {
        city: CityId,
    },
    /// Named Armies (#4845): create a persistent Army from unassigned land combat units.
    FormArmy {
        units: Vec<UnitId>,
        goal: crate::formations::FormationGoal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// Named Armies (#4845): set an Army's goal (`Assault` or `Hold`) and clear any pending prompt.
    SetArmyGoal {
        formation: crate::formations::FormationId,
        goal: crate::formations::FormationGoal,
    },
    /// Named Armies (#4845): add unassigned land combat units to an existing Army.
    ReinforceArmy {
        formation: crate::formations::FormationId,
        units: Vec<UnitId>,
    },
    /// Named Armies (#4845): remove units from an Army after this turn's combat resolves.
    RemoveFromArmy {
        formation: crate::formations::FormationId,
        units: Vec<UnitId>,
    },
    /// Named Armies (#4845): dissolve an Army after this turn's combat resolves.
    DissolveArmy {
        formation: crate::formations::FormationId,
    },
    /// Host-only Named Armies report carrying the seat's updated formations into `resolve_turn`.
    /// Refused if submitted by a player.
    FormationReport {
        formations: Vec<crate::formations::Formation>,
        next_id: u32,
    },
}

/// The one-time actions an empire can order (`Order::Action`). One order variant carries them
/// all, so a new action adds a variant here, its check in `rules::actions::validate_action` and
/// its resolution in `rules::actions::apply_actions`, never a new order shape. Serialized with
/// the tag `"action"`: `{"type":"Action","action":{"action":"Broadcast"}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum Action {
    /// Egypt, the Valley of the Kings (`goals::GoalRule::Tomb`): `build: true` starts work on the
    /// royal tomb, `false` pauses it. While the work is on none of the empire's cities builds or
    /// grows; after `goals::TOMB_TURNS` turn ends of work (the count is kept across a pause) the
    /// tomb stands in the capital.
    Tomb { build: bool },
    /// Athens, Share the Signal: every living empire outside the broadcaster's team
    /// gains free technologies of its own choice. Completes Athens' great deed for good.
    Broadcast,
    /// Spend a broadcast's free technologies (`Player::free_techs_pending`): 1 to the pending
    /// count of unknown technologies, each with its prerequisites known or listed before it.
    ChooseFreeTechs { techs: Vec<TechId> },
    /// Sparta, Honour the Fallen: retire a veteran (promotion level
    /// `goals::SPARTA_RETIRE_LEVEL` or higher) standing in an own city with an Agoge. The
    /// unit leaves for good and counts toward `goals::SPARTA_RETIRE_COUNT`; the last one
    /// completes the deed for good.
    RetireVeteran { unit: UnitId },
    /// Celts, Call the warbands: raise a barbarian camp in the territory of every Celts city, once per
    /// turn. The great deed stands while every city owned has a camp in its territory.
    CallTheWild,
}

pub(crate) fn is_zero(n: &i32) -> bool {
    *n == 0
}

pub(crate) fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderError {
    /// Index into the submitted orders.
    pub index: usize,
    pub message: String,
}
