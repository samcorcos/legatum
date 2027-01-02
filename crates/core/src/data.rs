//! Game data tables and tuning constants. Starting values; balance comes from simulation.

use crate::experiments::{FactionRule, FactionRuleSet};
use crate::kind_set::KindSet;
use crate::types::*;

pub fn alpine_passes(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Switzerland && !off.contains(FactionRule::SwissAlpinePasses)
}

pub fn mountain_cost(road: bool) -> i32 {
    if road {
        1
    } else {
        Terrain::Hills.move_cost().expect("Hills are passable")
    }
}

pub const UNIT_HP: i32 = 100;
pub const CITY_HP: i32 = 200;
pub const CITY_BASE_STRENGTH: i32 = 10;
pub const CITY_STRENGTH_PER_POP: i32 = 2;

/// Each era adds 20% to the unrounded melee strength of the one before it.
pub const ERA_STEP_PERCENT: [i32; CURVE_ERAS - 1] = [20; CURVE_ERAS - 1];
/// The Ancient melee line, the anchor the curve grows from.
pub const ANCIENT_MELEE_STRENGTH: i32 = 20;
/// Number of eras (`eras::ERA_COUNT`), for the curve tables.
const CURVE_ERAS: usize = crate::eras::ERA_COUNT;

/// The melee line's strength in each era: `ANCIENT_MELEE_STRENGTH` grown by `ERA_STEP_PERCENT`
/// step by step from the exact (unrounded) product, then rounded to the nearest whole number
/// (a .5 rounds down): 20, 24, 29, 35, 41, 50, 60, 72, 86.
pub const MELEE_LINE: [i32; CURVE_ERAS] = melee_line();

const fn melee_line() -> [i32; CURVE_ERAS] {
    let mut line = [0; CURVE_ERAS];
    let (mut num, mut den) = (ANCIENT_MELEE_STRENGTH as i64, 1_i64);
    let mut era = 0;
    while era < CURVE_ERAS {
        line[era] = ((2 * num + den - 1) / (2 * den)) as i32;
        if era < CURVE_ERAS - 1 {
            num *= (100 + ERA_STEP_PERCENT[era]) as i64;
            den *= 100;
        }
        era += 1;
    }
    line
}

/// The old straight-line melee table (20 + 6 per era). Every design number in the unit and
/// building tables (a Knight's 32, a Walls tier's 10) was balanced against its era's value of this
/// line, which fixes how a class compares with the melee line of its own era. `era_scaled` keeps
/// those relations and puts them on the new curve, so same-era balance is unchanged and only the
/// gap between eras grows. The Machine Age, inserted later, takes 49: between its neighbours, and
/// the one value that puts its units on the proposal's numbers (Trench Infantry 74, Howitzer
/// 62/80, EarlyTank 86, Biplane 60). The Modern era takes 50 like the Electronic Age before it, so
/// each Modern unit keeps its Electronic Age line's design number and stands one 20% step above it.
pub const DESIGN_MELEE_LINE: [i32; CURVE_ERAS] = [20, 26, 32, 38, 44, 49, 50, 50, 56];

/// Pre-Modern mounted units stand this percent of their era's melee line (user, 2026-10-31, the
/// Civ 6 way: its Horseman is 36 against the Spearman's 25, and the spear's bonus only evens the
/// fight). They were at or below the line (Horseman 18 against the Spearman's 20), so the class
/// bonus made every charge into spears a massacre and nobody built them. The Tank and the
/// Autonomous Armour, past the triangle, keep their own numbers.
pub const MOUNTED_STRENGTH_PERCENT: i32 = 130;

/// The design strength of the pre-Modern mounted unit of `era`: `MOUNTED_STRENGTH_PERCENT` of
/// that era's design melee line, rounded half up.
const fn mounted_design_strength(era: usize) -> i32 {
    (DESIGN_MELEE_LINE[era] * MOUNTED_STRENGTH_PERCENT + 50) / 100
}

/// A design strength of a unit or building in `era` (0 Ancient .. 8 Future) on the era curve:
/// `design * MELEE_LINE[era] / DESIGN_MELEE_LINE[era]`, rounded half up (half away from zero for
/// a negative penalty).
pub fn era_scaled(design: i32, era: u8) -> i32 {
    let e = usize::from(era).min(CURVE_ERAS - 1);
    let (num, den) = (i64::from(MELEE_LINE[e]), i64::from(DESIGN_MELEE_LINE[e]));
    let scaled = i64::from(design.abs()) * num;
    (((2 * scaled + den) / (2 * den)) as i32) * design.signum()
}
pub const HEAL_FIELD: i32 = 10;
pub const HEAL_TERRITORY: i32 = 20;
/// Mass Mobilisation: a resting unit in its own territory heals this much more.
pub const MASS_MOBILISATION_HOME_HEAL: i32 = 10;
/// Replaceable Parts: a resting unit outside its own territory heals this much more.
pub const REPLACEABLE_PARTS_FIELD_HEAL: i32 = 5;
/// HP a city regains at the end of a turn, unless it took damage that turn or an at-war
/// military unit is adjacent (`rules::cities::heal_cities`). Empty to full takes 10 turns.
pub const CITY_HEAL: i32 = 20;
/// Fortification: +3 defense per full idle turn, up to +6. Cleared by moving or attacking.
pub const FORTIFY_PER_TURN: i32 = 3;
pub const FORTIFY_MAX: i32 = 6;
/// A captured city produces nothing for this many turns.
pub const CAPTURE_RESISTANCE_TURNS: i32 = 6;
/// Gold paid per population removed by voluntary razing (`rules::cities::process_razing`).
pub const RAZE_GOLD_PER_POP: i32 = 10;

// Promotions (Civ 6's experience model, without promotion choices). See rules/promotion.rs.
/// Cumulative XP for promotion levels 1..=5 (Civ 6's 15/45/90/150/225).
pub const PROMOTION_XP: [i32; 5] = [16, 46, 90, 150, 226];
/// Combat strength per promotion level, as a percent of the unit's base strength.
pub const PROMOTION_STRENGTH_PERCENT: i32 = 10;
/// Unit-vs-unit XP: enemy base strength / own base strength (doubled if the enemy died),
/// plus these bonuses, rounded half up and capped (Civ 6).
pub const XP_MELEE_BONUS: i32 = 2;
pub const XP_RANGED_BONUS: i32 = 1;
/// Ballistics: extra XP for a land unit each time it shoots at a unit.
pub const BALLISTICS_XP_BONUS: i32 = 1;
pub const XP_INITIATOR_BONUS: i32 = 1;
pub const XP_UNIT_FIGHT_CAP: i32 = 8;
/// Attacking a city; the attack that drops it to 0 HP earns `XP_CITY_DEFEATED` instead.
/// A city already at 0 HP gives nothing (Civ 6).
pub const XP_CITY_ATTACK: i32 = 3;
pub const XP_CITY_DEFEATED: i32 = 10;

/// The game's expected length in turns: the horizon forecasts and AI pacing measure against.
pub const EXPECTED_GAME_TURNS: u32 = 300;
/// The first third of the expected game: Sparta's peace grace and the AI's opening phase.
pub const FIRST_THIRD_TURNS: u32 = EXPECTED_GAME_TURNS / 3;

/// A city may not be founded within this many hexes of another (distance must be >= this + 1).
pub const MIN_CITY_GAP: i32 = 3;
/// India may found cities at distance 3; other factions need distance 4.
pub const INDIA_MIN_CITY_GAP: i32 = 2;
pub const fn min_city_gap(faction: Faction) -> i32 {
    min_city_gap_rules(FactionRuleSet::EMPTY, faction)
}

/// `min_city_gap` with the faction rules in `off` switched off (ablation).
pub const fn min_city_gap_rules(off: FactionRuleSet, faction: Faction) -> i32 {
    if matches!(faction, Faction::India) && !off.contains(FactionRule::IndiaCloseCities) {
        INDIA_MIN_CITY_GAP
    } else {
        MIN_CITY_GAP
    }
}
/// Population is territory: a city works every tile it owns within this many hexes
/// (`capital_supply::reach` is the reach of a known city: one test rule lengthens it). Tiles it
/// claims farther out are owned but unworked (they only block rivals).
pub const CITY_WORK_RADIUS: i32 = 3;
/// Gold price of a tile bought for a city: base plus a step per tile the city has gained since
/// founding (grown or bought), times the ring percent below.
pub const TILE_GOLD_BASE: i32 = 40;
pub const TILE_GOLD_PER_TILE: i32 = 20;
/// A bought tile costs this much more per ring beyond the first (ring = hex distance from the
/// city, 1 to its reach), as a percent of the base price: 100%, 125%, 150%.
pub const TILE_RING_STEP_PERCENT: i32 = 25;
pub const CITY_CENTER_YIELDS: Yields = Yields::new(2, 1, 1, 0);
/// Minimum production from the center and worked tiles, before buildings and faction penalties.
pub const CITY_MIN_PRODUCTION: i32 = 3;
/// Irrigation: extra Food in every city (it does not unlock the Granary, which anyone can build
/// from turn 1).
pub const IRRIGATION_FOOD: i32 = 1;
pub const CAPITAL_BASE_SCIENCE: i32 = 2;

pub const GROWTH_BASE: i32 = 30;
pub const GROWTH_PER_POP: i32 = 16;
/// Food for the first growth (population 1 to 2); see `growth_threshold`.
/// Population is territory, so ring one is worked from the start (about +10 Food a turn): 65 Food
/// puts population 2, and the first claimed tile, around turn 7 (65 Food pairs with the full-price
/// first Settler to hold the first Settler near turn 18 at Standard).
pub const FIRST_GROWTH: i32 = 65;
pub const FOOD_PER_POP: i32 = 2;
pub const SETTLER_MIN_POP: i32 = 2;

/// Gold every empire starts with.
pub const START_GOLD: i32 = 60;
/// Fixed duration in turns for Gold-per-turn (GPT) diplomatic deal obligations.
pub const GPT_DEAL_TURNS: u32 = 30;
/// Fixed duration in turns for Food deals.
pub const FOOD_DEAL_TURNS: u32 = 30;
/// Military units per empire (not per city) with no gold upkeep. Scouts never count
/// (`pays_upkeep`).
pub const FREE_MILITARY_UNITS: i32 = 2;
pub const UPKEEP_PER_UNIT: i32 = 1;
pub const BUY_COST_PERCENT: i32 = 200;
pub const SWISS_BUY_PERCENT: i32 = 175;
/// Banking: buying a unit or building with Gold costs this much less (percent).
pub const BANKING_BUY_DISCOUNT_PERCENT: i32 = 10;
/// Upgrading costs this percent of the production cost difference, in gold, in own territory.
pub const UPGRADE_COST_PERCENT: i32 = 200;
/// Settlers cost this plus SETTLER_COST_STEP per settler the empire already trained.
pub const SETTLER_BASE_COST: i32 = 70;
/// An empire's first Settler costs this share of its price.
/// 100% since population became territory: a new city works its whole first ring, so the first
/// discount that kept the first Settler near turn 18 at Standard is no longer needed.
pub const FIRST_SETTLER_PERCENT: i32 = 100;
pub const SETTLER_COST_STEP: i32 = 50;
/// "Most Advanced" compares science generated over this many recent turns.
pub const SCIENCE_HISTORY_TURNS: usize = 10;
/// The retired Heir's old Production cost; it stays only so records from before rules 81 load
/// (`UnitKind::HeirToTheThrone`). No empire can train it.
pub const HEIR_COST: i32 = 800;
/// The Walls of Constantinople's Production cost (rules 81, #487; provisional, like the Yam Relay
/// Station's): one per Byzantium, only in its original capital, never bought.
pub const CONSTANTINOPLE_WALLS_COST: i32 = 600;
/// The Yam Relay Station's Production cost (provisional, to calibrate): pricey, one per Mongols
/// empire.
pub const YAM_RELAY_STATION_COST: i32 = 600;
/// Roadworks: Production cost, and the range in hexes of the cities its city is linked to.
pub const ROADWORKS_COST: i32 = 140;
/// Siege (user decision 2026-10-22; Iron-only rules 75 / #639, 2026-11-30): an upgrade
/// that makes one land military unit ignore enemy Walls when it attacks a city. Costs 0 Gold and
/// is gated solely by its materials (`SIEGE_USES_IRON`), Mathematics, own territory, and the unit's turn.
pub const SIEGE_BASE_GOLD: i32 = 0;
/// Siege costs Steel (Iron without Industry), once (`industry::siege_supply_kind`).
pub const SIEGE_USES_IRON: bool = true;
pub const ROADWORKS_RANGE: i32 = 8;
pub const RAILWAYS_ROADWORKS_RANGE: i32 = 12;
/// Inca Mit'a moneyless economy (#1218): 0 Gold, free upgrades, 0 Gold upkeep, -3 Food/turn per military unit past 2.
pub const INCA_MITA_PRODUCTION_PERCENT: i32 = 0;
pub const INCA_MITA_ARMY_FOOD_UPKEEP: i32 = 3;
/// Inca Warak'aq (replaces Archer): +20% ranged strength when shooting from Hills.
pub const WARAKAQ_HILLS_BONUS_PERCENT: i32 = 20;
/// Inca Tambos (replaces Roadworks): half cost, extended range, +1 Food instead of +1 Gold, +10 heal.
pub const TAMBOS_COST: i32 = 70;
pub const TAMBOS_RANGE: i32 = 10;
pub const RAILWAYS_TAMBOS_RANGE: i32 = 14;
pub const TAMBOS_HEAL_BONUS: i32 = 10;
/// Plain-language blocker whenever Inca attempts a Gold action.
pub const INCA_NO_GOLD_REASON: &str = "The Inca use no Gold.";
/// Minimum cities Germany must hold (all with a Ruhr Foundry) for its live goal.
pub const GERMANY_GOAL_CITIES: i32 = 4;

/// Each empire that knows a technology and is joined by an open trade road makes it this percent
/// cheaper (`economy::tech_teachers`).
pub const TECH_DIFFUSION_PER_EMPIRE: i32 = 20;
/// The most diffusion can take off (era overhaul: raised from 30 to 50, start value).
pub const TECH_DIFFUSION_MAX: i32 = 50;
/// Education: a technology with any diffusion discount costs this much less again
/// (percent of its listed cost, on top of diffusion).
pub const EDUCATION_DIFFUSION_PERCENT: i32 = 5;
/// Railways: extra moves for a unit that starts its turn on a road (1 without them).
pub const ROAD_MOVES: i32 = 1;
pub const RAILWAY_MOVES: i32 = 2;
/// Extra moves for an embarked unit that starts its turn on `Terrain::Coast`.
pub const COAST_MOVES: i32 = 1;

/// Extra movement for a turn starting here. A road takes precedence over embarkation.
pub fn turn_start_bonus(road: bool, embarked: bool, railways: bool) -> i32 {
    if road {
        if railways { RAILWAY_MOVES } else { ROAD_MOVES }
    } else if embarked {
        COAST_MOVES
    } else {
        0
    }
}

pub const UNIT_SIGHT: i32 = 2;
pub const CITY_SIGHT: i32 = 3;
/// Extra sight for a unit or city on Hills.
pub const HILLS_SIGHT: i32 = 1;
/// Extra sight for a unit on a Mountain. Only Swiss units can stand there.
pub const MOUNTAIN_SIGHT: i32 = 2;

/// How much farther a unit or city sees from `terrain`.
pub fn sight_bonus(terrain: Option<crate::Terrain>) -> i32 {
    match terrain {
        Some(crate::Terrain::Hills) => HILLS_SIGHT,
        Some(crate::Terrain::Mountains) => MOUNTAIN_SIGHT,
        _ => 0,
    }
}
/// Flight: every city of an empire that knows it sees this much farther (spotter aircraft).
pub const FLIGHT_CITY_SIGHT: i32 = 1;

/// Extra Food in every India city from its city network.
pub const INDIA_NETWORK_FOOD: i32 = 1;
pub const INDIA_CAPITAL_RADIUS: i32 = 4;
pub const INDIA_NETWORK_RADIUS: i32 = 5;
/// Linear loss of city yields per hex beyond `INDIA_CAPITAL_RADIUS`.
pub const INDIA_YIELD_PERCENT_PER_HEX: i32 = 10;

/// Ten percentage points per extra hex, capped at 100%.
/// Clamping before multiplication keeps even an arbitrarily large distance safe.
pub fn india_distance_loss_percent(beyond: i32) -> i32 {
    INDIA_YIELD_PERCENT_PER_HEX * beyond.clamp(0, 10)
}

/// The corruption one Indian city suffers: a Revenue Office (the Market family) halves it (#4587).
pub fn india_city_loss_percent(beyond: i32, office: bool) -> i32 {
    india_distance_loss_percent(beyond) / if office { 2 } else { 1 }
}
pub const INDIA_NETWORK_PERCENT_PER_CITY: i32 = 5;
pub const IMPERIAL_DIWAN_COST: i32 = 300;
/// Gold in the treasury that earns a Swiss city set +1 Gold a turn in interest. There is no maximum
/// (user, 2026-10-17); there is no maximum.
pub const SWISS_INTEREST_THRESHOLD: i32 = 100;
/// Population that earns a Swiss city +1 Gold a turn ("tolls"): one Gold for every this many people.
pub const SWISS_TOLL_POPULATION: i32 = 2;

/// Consecutive turn ends a team must hold its VP target to win by VP.
pub const VP_HOLD_TURNS: u32 = 10;
/// The turn a game with no configured turn limit ends on (rules 62): the team with the most VP
/// wins, a tie is a draw (`scoring::check_victory`). A backstop like Civ's score victory, so no
/// game runs forever when nobody can finish a victory.
pub const DEFAULT_TURN_LIMIT: u32 = 500;
pub const MAP_WIDTH: i32 = 48;
pub const MAP_HEIGHT: i32 = 32;

#[derive(Clone, Copy)]
pub struct UnitStats {
    pub cost: i32,
    pub moves: i32,
    /// Melee strength (attack and defense).
    pub strength: i32,
    /// Ranged attack strength; 0 = no ranged attack.
    pub ranged: i32,
    pub range: i32,
    pub military: bool,
    pub requires: Option<TechId>,
    /// The unit this one can upgrade to.
    pub upgrades_to: Option<UnitKind>,
}

/// A unit's stats on the era curve: `design_stats` with its strengths scaled to its era.
pub fn unit_stats(kind: UnitKind) -> UnitStats {
    static STATS: std::sync::LazyLock<[UnitStats; UnitKind::ALL.len()]> =
        std::sync::LazyLock::new(|| UnitKind::ALL.map(|kind| scale_to_era(design_stats(kind))));
    debug_assert_eq!(
        UnitKind::ALL[kind as usize],
        kind,
        "ALL must follow UnitKind order"
    );
    STATS[kind as usize]
}

fn scale_to_era(mut s: UnitStats) -> UnitStats {
    let era = s
        .requires
        .map_or(crate::eras::FIRST_ERA, crate::eras::era_of_tech);
    s.strength = era_scaled(s.strength, era);
    s.ranged = era_scaled(s.ranged, era);
    s
}

/// The stats as designed, before the era curve: strengths on the old straight line, which sets
/// each unit against the melee line of its own era (`DESIGN_MELEE_LINE`).
pub fn design_stats(kind: UnitKind) -> UnitStats {
    let (cost, moves, strength, ranged, range, military, requires, upgrades_to) = match kind {
        UnitKind::Scout => (60, 3, 5, 0, 0, true, None, None),
        // Settler cost here is the base; see economy::production_cost for the rising cost.
        UnitKind::Settler => (SETTLER_BASE_COST, 2, 0, 0, 0, false, None, None),
        UnitKind::HeirToTheThrone => (HEIR_COST, 2, 0, 0, 0, false, None, None),
        // One unit per class in every era (user, 2026-10-10). The melee line (the spear line):
        // Spearman, Phalangite, Pikeman, Musketman, Rifleman, Infantry, Hunter-Killer.
        UnitKind::Spearman => (80, 2, 20, 0, 0, true, None, Some(UnitKind::Phalangite)),
        UnitKind::Phalangite => (
            110,
            2,
            26,
            0,
            0,
            true,
            Some(TechId::Mathematics),
            Some(UnitKind::Pikeman),
        ),
        UnitKind::Pikeman => (
            152,
            2,
            32,
            0,
            0,
            true,
            Some(TechId::Feudalism),
            Some(UnitKind::Musketman),
        ),
        UnitKind::Musketman => (
            210,
            2,
            38,
            0,
            0,
            true,
            Some(TechId::Gunpowder),
            Some(UnitKind::Rifleman),
        ),
        UnitKind::Rifleman => (
            290,
            2,
            44,
            0,
            0,
            true,
            Some(TechId::Rifling),
            Some(UnitKind::TrenchInfantry),
        ),
        UnitKind::TrenchInfantry => (
            340,
            2,
            49,
            0,
            0,
            true,
            Some(TechId::ReplaceableParts),
            Some(UnitKind::Infantry),
        ),
        UnitKind::Infantry => (
            400,
            2,
            50,
            0,
            0,
            true,
            Some(TechId::MassMobilisation),
            Some(UnitKind::MechanisedInfantry),
        ),
        // The Modern era's Infantry: the same design strength one era step up, and the melee
        // line's only unit that keeps pace with armour (`MECHANISED_INFANTRY_MOVES`).
        UnitKind::MechanisedInfantry => (
            470,
            MECHANISED_INFANTRY_MOVES,
            50,
            0,
            0,
            true,
            Some(TechId::MechanisedWarfare),
            Some(UnitKind::HunterKiller),
        ),
        UnitKind::HunterKiller => (552, 2, 56, 0, 0, true, Some(TechId::Robotics), None),
        // The ranged line: Archer, Composite Archer, Crossbowman, Arquebusier, Field Cannon,
        // Artillery, Combat Drone.
        UnitKind::Archer => (
            132,
            2,
            8,
            15,
            2,
            true,
            None,
            Some(UnitKind::CompositeArcher),
        ),
        UnitKind::CompositeArcher => (
            168,
            2,
            15,
            23,
            2,
            true,
            Some(TechId::Engineering),
            Some(UnitKind::Crossbowman),
        ),
        UnitKind::Crossbowman => (
            214,
            2,
            22,
            31,
            2,
            true,
            Some(TechId::Machinery),
            Some(UnitKind::Arquebusier),
        ),
        UnitKind::Arquebusier => (
            272,
            2,
            29,
            39,
            2,
            true,
            Some(TechId::Gunpowder),
            Some(UnitKind::FieldCannon),
        ),
        UnitKind::FieldCannon => (
            346,
            2,
            36,
            47,
            2,
            true,
            Some(TechId::Cannonry),
            Some(UnitKind::Howitzer),
        ),
        UnitKind::Howitzer => (
            390,
            2,
            41,
            53,
            2,
            true,
            Some(TechId::Steel),
            Some(UnitKind::Artillery),
        ),
        UnitKind::Artillery => (
            440,
            2,
            43,
            55,
            ARTILLERY_RANGE,
            true,
            Some(TechId::Rocketry),
            Some(UnitKind::RocketArtillery),
        ),
        // Rocket Artillery: the Artillery's design numbers one era step up, keeping range 3
        // (`ROCKET_ARTILLERY_RANGE`). It fires indirectly like the guns before it.
        UnitKind::RocketArtillery => (
            495,
            2,
            43,
            55,
            ROCKET_ARTILLERY_RANGE,
            true,
            Some(TechId::GuidedMissiles),
            Some(UnitKind::CombatDrone),
        ),
        UnitKind::CombatDrone => (
            560,
            3,
            50,
            63,
            2,
            true,
            Some(TechId::AutonomousSystems),
            None,
        ),
        // The mounted line, four moves: Horseman, Cataphract, Knight, Cuirassier, Cavalry,
        // Tank, Autonomous Armour. Before the Modern era a rider stands well above its era's
        // melee line (`MOUNTED_STRENGTH_PERCENT`) and costs more.
        UnitKind::Horseman => (
            110,
            MOUNTED_MOVES,
            mounted_design_strength(0),
            0,
            0,
            true,
            None,
            Some(UnitKind::Cataphract),
        ),
        UnitKind::Cataphract => (
            150,
            MOUNTED_MOVES,
            mounted_design_strength(1),
            0,
            0,
            true,
            Some(TechId::Horsemanship),
            Some(UnitKind::Knight),
        ),
        UnitKind::Knight => (
            204,
            MOUNTED_MOVES,
            mounted_design_strength(2),
            0,
            0,
            true,
            Some(TechId::Chivalry),
            Some(UnitKind::Cuirassier),
        ),
        UnitKind::Cuirassier => (
            278,
            MOUNTED_MOVES,
            mounted_design_strength(3),
            0,
            0,
            true,
            Some(TechId::Metallurgy),
            Some(UnitKind::Cavalry),
        ),
        UnitKind::Cavalry => (
            378,
            MOUNTED_MOVES,
            mounted_design_strength(4),
            0,
            0,
            true,
            Some(TechId::MilitaryScience),
            Some(UnitKind::EarlyTank),
        ),
        // The EarlyTank: the first armour, slow (`EARLY_TANK_MOVES`) and below the 130% rider rule,
        // since it is a machine, not a horse.
        UnitKind::EarlyTank => (
            440,
            EARLY_TANK_MOVES,
            57,
            0,
            0,
            true,
            Some(TechId::Combustion),
            Some(UnitKind::Tank),
        ),
        UnitKind::Tank => (
            600,
            TANK_MOVES,
            53,
            0,
            0,
            true,
            Some(TechId::ArmouredWarfare),
            Some(UnitKind::MainBattleTank),
        ),
        // The Main Battle Tank: the Tank's design numbers one era step up, the same 5 moves.
        UnitKind::MainBattleTank => (
            705,
            TANK_MOVES,
            53,
            0,
            0,
            true,
            Some(TechId::CompositeArmour),
            Some(UnitKind::AutonomousArmour),
        ),
        UnitKind::AutonomousArmour => (
            830,
            AUTONOMOUS_ARMOUR_MOVES,
            60,
            0,
            0,
            true,
            Some(TechId::AutonomousSystems),
            None,
        ),
        // The air layer (Machine Age on): based in a city, never on a map tile. `range` is the
        // strike range from the city: a Biplane's is the shortest, a Fighter's short (it hits
        // units with its own strength, no city bonus), a Bomber's long. A Fighter's interception
        // radius is its strike range (`fighter_guard_radius`).
        UnitKind::Biplane => (
            340,
            1,
            40,
            40,
            BIPLANE_STRIKE_RANGE,
            true,
            Some(TechId::Flight),
            Some(UnitKind::Fighter),
        ),
        UnitKind::Fighter => (
            400,
            1,
            58,
            58,
            FIGHTER_STRIKE_RANGE,
            true,
            Some(TechId::AirPower),
            Some(UnitKind::JetFighter),
        ),
        // The jets: one era step up, with more reach (`JET_FIGHTER_STRIKE_RANGE`,
        // `JET_BOMBER_RANGE`); each strike has its own number.
        //
        // A Bomber's strike strength (61, 57 and 62 for the Bomber, Jet Bomber and Stealth
        // Bomber) is the highest at which a level-3 one does not destroy a full-health level-1
        // melee-line unit of its own era in the open with one strike, while a level-4 one does
        // (maintainer, 2026-12-20; `bomber_veteran_tests`). The numbers differ because damage
        // follows the strength gap, which the era curve widens. What the strike lost against
        // units it keeps against city health (`siege_city_bonus`).
        //
        // A Jet Fighter duels at 58 like every Fighter, but strikes at 52: at 58 a level-3 one
        // destroyed full-health level-1 Mechanised Infantry, which the Jet Bomber no longer
        // does (#2292; `bomber_veteran_tests`).
        UnitKind::JetFighter => (
            470,
            1,
            58,
            52,
            JET_FIGHTER_STRIKE_RANGE,
            true,
            Some(TechId::JetEngines),
            Some(UnitKind::StealthFighter),
        ),
        UnitKind::JetBomber => (
            540,
            1,
            36,
            57,
            JET_BOMBER_RANGE,
            true,
            Some(TechId::JetEngines),
            Some(UnitKind::StealthBomber),
        ),
        UnitKind::Bomber => (
            460,
            1,
            36,
            61,
            BOMBER_RANGE,
            true,
            Some(TechId::AirPower),
            Some(UnitKind::JetBomber),
        ),
        UnitKind::StealthFighter => (
            552,
            1,
            58,
            58,
            7,
            true,
            Some(TechId::StealthTechnology),
            None,
        ),
        UnitKind::StealthBomber => (
            636,
            1,
            36,
            62,
            STEALTH_BOMBER_RANGE,
            true,
            Some(TechId::StealthTechnology),
            None,
        ),
    };
    UnitStats {
        cost,
        moves,
        strength,
        ranged,
        range,
        military,
        requires,
        upgrades_to,
    }
}

/// The class of a combat unit; None for Scouts and civilians. The triangle (user, 2026-10-10):
/// the melee line beats mounted, ranged beats melee, mounted beats ranged; siege supports.
pub fn unit_class(kind: UnitKind) -> Option<UnitClass> {
    use UnitKind::*;
    match kind {
        Spearman | Phalangite | Pikeman | Musketman | Rifleman | TrenchInfantry | Infantry
        | MechanisedInfantry | HunterKiller => Some(UnitClass::Melee),
        Archer | CompositeArcher | Crossbowman | Arquebusier | FieldCannon | Howitzer
        | Artillery | RocketArtillery | CombatDrone => Some(UnitClass::Ranged),
        Horseman | Cataphract | Knight | Cuirassier | Cavalry | EarlyTank | Tank
        | MainBattleTank | AutonomousArmour => Some(UnitClass::Mounted),
        Biplane | Fighter | Bomber | JetFighter | JetBomber | StealthFighter | StealthBomber => {
            Some(UnitClass::Air)
        }
        Scout | Settler | HeirToTheThrone => None,
    }
}

/// Aircraft each city's hangar holds.
pub const AIR_BASE_CAP: usize = 2;
pub const STEALTH_AIR_BASE_CAP: usize = 3;
pub fn air_base_cap(techs: &KindSet<TechId>) -> usize {
    if techs.contains(&TechId::StealthTechnology) {
        STEALTH_AIR_BASE_CAP
    } else {
        AIR_BASE_CAP
    }
}
/// A Fighter (or Biplane) on guard intercepts strikes on every tile it could strike itself: its
/// guard radius is its strike range (maintainer, 2026-12-20: at a flat 4 tiles an army one front
/// out from its own cities had no cover from Bombers that reach 8).
pub fn fighter_guard_radius(kind: UnitKind) -> i32 {
    design_stats(kind).range
}
/// The forms a unit of this kind may upgrade into next: its `upgrades_to`, and for the Biplane
/// the Bomber as well (user, 2026-11-14: the player chooses Fighter or Bomber, the one branching
/// upgrade in the game). The first is the default.
pub fn upgrade_choices(kind: UnitKind) -> Vec<UnitKind> {
    let mut choices: Vec<UnitKind> = unit_stats(kind).upgrades_to.into_iter().collect();
    if kind == UnitKind::Biplane {
        choices.push(UnitKind::Bomber);
    }
    choices
}

/// Whether `later` is a newer form of `earlier` along its upgrade line (`upgrade_choices`, any
/// number of steps): Biplane -> Bomber -> Jet Bomber, Tank -> Main Battle Tank. Switching a city's
/// build from a unit to a newer form of it carries the progress over.
pub fn is_newer_form(earlier: UnitKind, later: UnitKind) -> bool {
    let mut frontier = upgrade_choices(earlier);
    let mut seen = Vec::new();
    while let Some(kind) = frontier.pop() {
        if kind == later {
            return true;
        }
        if !seen.contains(&kind) {
            seen.push(kind);
            frontier.extend(upgrade_choices(kind));
        }
    }
    false
}

/// Whether an aircraft guards: it intercepts enemy strikes near its city unless it strikes itself.
/// The Biplane guards too.
pub fn is_fighter(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::Biplane | UnitKind::Fighter | UnitKind::JetFighter | UnitKind::StealthFighter
    )
}
pub fn is_bomber(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::Bomber | UnitKind::JetBomber | UnitKind::StealthBomber
    )
}
/// Whether an aircraft can strike visible enemies and scout any tile on the map (no finite range cap).
pub fn has_unlimited_air_range(kind: UnitKind) -> bool {
    matches!(kind, UnitKind::StealthBomber)
}
/// A Bomber strikes a tile this many hexes from its base, a Fighter (shorter, user 2026-10-17)
/// this many; a Fighter on guard intercepts strikes on tiles as far from its base
/// (`fighter_guard_radius`).
pub const BOMBER_RANGE: i32 = 8;
pub const FIGHTER_STRIKE_RANGE: i32 = 5;
/// The Modern jets (Jet Engines, user, 2026-11-14; Jet Bomber range raised in #520):
/// the Jet Fighter strikes and guards one tile farther than the Fighter;
/// the Jet Bomber and Stealth Bomber have long strategic range.
pub const JET_FIGHTER_STRIKE_RANGE: i32 = 6;
pub const JET_BOMBER_RANGE: i32 = 16;
pub const STEALTH_BOMBER_RANGE: i32 = 20;
/// Artillery (Electronic Age) and Rocket Artillery (Modern) both fire 3 tiles indirectly.
pub const ARTILLERY_RANGE: i32 = 3;
pub const ROCKET_ARTILLERY_RANGE: i32 = 3;
/// Mechanised Infantry (Mechanised Warfare): the infantry that keeps up with armour.
pub const MECHANISED_INFANTRY_MOVES: i32 = 3;
/// The Biplane (Flight, Machine Age; user, 2026-11-14: "smaller radius and not overwhelming
/// damage"): it strikes this many hexes from its city, and guards as far.
pub const BIPLANE_STRIKE_RANGE: i32 = 3;
/// A Biplane's strike on a city deals this percent of its normal damage to the city's HP: its
/// light bombs did little to a city before the Second World War.
pub const BIPLANE_CITY_DAMAGE_PERCENT: i32 = 50;
/// An aircraft in a hangar lifts the fog this many tiles around its city (the Biplane's spotting
/// job, the Howitzer fires at what its team sees; user, 2026-11-15: every aircraft that succeeds
/// it sees as far, so a Bomber's strike target can be seen).
pub const AIRCRAFT_SIGHT: i32 = 4;

/// An aircraft's Recon (`Order::AirRecon`, user, 2026-11-15) shows the tiles within this many of
/// its target tile, terrain ignored, for the next turn: less than its base `AIRCRAFT_SIGHT`.
pub const RECON_RADIUS: i32 = 2;

/// Percent of its normal damage this kind deals to a city's HP, before Walls
/// (`combat::city_damage_percent`): 50 for the Biplane, 100 for everything else.
pub fn city_hp_damage_percent(kind: UnitKind) -> i32 {
    if kind == UnitKind::Biplane {
        BIPLANE_CITY_DAMAGE_PERCENT
    } else {
        100
    }
}

/// Whether a unit kind is an aircraft: it lives in a city's hangar (`GameState::aircraft`).
pub fn is_aircraft(kind: UnitKind) -> bool {
    unit_class(kind) == Some(UnitClass::Air)
}

/// Moves of every mounted unit (user, 2026-10-10: "mounted; 4 moves").
pub const MOUNTED_MOVES: i32 = 4;
/// The Tank outruns the rest of the mounted class (user, 2026-10-19: Tanks get 5 moves), and the
/// Autonomous Armour that replaces it outruns the Tank (6; the coordinator's correction of the same day).
pub const TANK_MOVES: i32 = 5;
/// The EarlyTank, the Machine Age's first armour, is slow (proposal 2026-11-14: "armour is slow").
pub const EARLY_TANK_MOVES: i32 = 3;
pub const AUTONOMOUS_ARMOUR_MOVES: i32 = 6;

/// The Mongol Keshig replaces the Medieval Knight at Chivalry (#4988). Keep the
/// bow's share of the era's melee strength (18 × 32 / 26) and the price premium
/// over the ordinary rider (164 × 204 / 150) from its former Classical slot.
pub const KESHIG_KIND: UnitKind = UnitKind::Knight;
pub const KESHIG_COST: i32 = 223;
pub const KESHIG_RANGED: i32 = 22;
pub const KESHIG_RANGE: i32 = 2;

/// Whether a unit fights by closing in (the melee line, mounted units, Scouts): it can capture a
/// city and its threat is a charge. A shooter's only move onto an enemy is a desperate one. The
/// Keshig (a mounted unit with a bow) both charges and shoots; for every other unit this is
/// "has no ranged attack". Base stats, so the answer is the same for every faction.
pub fn attacks_in_melee(kind: UnitKind) -> bool {
    unit_stats(kind).ranged == 0 || unit_class(kind) == Some(UnitClass::Mounted)
}

/// The era (0-based, `crate::eras`) a unit belongs to: the era of the technology that unlocks it,
/// or Ancient for units available from the start.
pub fn unit_era_tier(kind: UnitKind) -> u8 {
    design_stats(kind)
        .requires
        .map_or(crate::eras::FIRST_ERA, crate::eras::era_of_tech)
}

/// Air Defence: a Star Fort's price, for a city building with no yield.
pub const AIR_DEFENCE_COST: i32 = 320;

pub struct BuildingStats {
    pub cost: i32,
    pub yields: Yields,
    pub city_strength: i32,
    pub requires: Option<TechId>,
    pub war_building: bool,
}

pub fn building_stats(kind: BuildingKind) -> BuildingStats {
    use BuildingKind::*;
    let (cost, yields, city_strength, requires) = match kind {
        // The former Japan building is reserved for its future redesign.
        RiceStorehouse => (50, Yields::new(2, 0, 0, 0), 0, None),
        // Buildable from turn 1 (Irrigation does not unlock it).
        Granary => (50, Yields::new(2, 0, 0, 0), 0, None),
        Workshop => (60, Yields::new(0, 2, 0, 0), 0, Some(TechId::BronzeWorking)),
        Market => (60, Yields::new(0, 0, 3, 0), 0, Some(TechId::Currency)),
        // Library
        Library => (80, Yields::new(0, 0, 0, 3), 0, Some(TechId::Writing)),
        Walls => (100, Yields::ZERO, 10, Some(TechId::Masonry)),
        // Mill
        FertilizerWorks => (220, Yields::ZERO, 0, Some(TechId::Industrialization)),
        HaberBoschPlant => (360, Yields::ZERO, 0, Some(TechId::MassMobilisation)),
        MunitionsWorks => (200, Yields::ZERO, 0, Some(TechId::Gunpowder)),
        ChipFab => (400, Yields::ZERO, 0, Some(TechId::Semiconductors)),
        Mill => (200, Yields::new(3, 0, 0, 0), 0, Some(TechId::Feudalism)),
        // Forge
        Forge => (
            // A production ladder must leave time to punish its construction window.
            320,
            Yields::new(0, 3, 0, 0),
            0,
            Some(TechId::IronWorking),
        ),
        Agoge => (160, Yields::ZERO, 0, Some(TechId::Chivalry)),
        // University
        University => (240, Yields::new(0, 0, 0, 4), 0, Some(TechId::Education)),
        // Research Lab
        ResearchLab => (360, Yields::new(0, 0, 0, 6), 0, Some(TechId::Electronics)),
        // Stock Exchange: the Gold line's third tier (Market, Bank), priced like the Research Lab.
        StockExchange => (360, Yields::new(0, 0, 6, 0), 0, Some(TechId::Electricity)),
        // Supermarket: the Food line's third tier (Granary, Mill), priced like the Stock Exchange.
        Supermarket => (
            360,
            Yields::new(4, 0, 0, 0),
            0,
            Some(TechId::GreenRevolution),
        ),
        // Air Defence: no yields; it intercepts air strikes on its own city (`rules::air`).
        AirDefence => (
            AIR_DEFENCE_COST,
            Yields::ZERO,
            0,
            Some(TechId::GuidedMissiles),
        ),
        // Bank
        Bank => (200, Yields::new(0, 0, 4, 0), 0, Some(TechId::Banking)),
        // Factory
        Factory => (
            440,
            Yields::new(0, 5, 0, 0),
            0,
            Some(TechId::Industrialization),
        ),
        // Walls tier 2: each tier adds to the one below (`combat::city_defense_with_fort`).
        Castle => (240, Yields::new(0, 0, 0, 0), 5, Some(TechId::Chivalry)),
        // Walls tier 3. Machinery, the Medieval tech whose Siege reaches Castles, also brings the
        // answer (rules 50; was Military Engineering, one era later, when Industrial units with
        // built-in Siege followed one era after it and left the Star Fort little time to matter).
        StarFort => (320, Yields::new(0, 0, 0, 0), 5, Some(TechId::Machinery)),
        // Adds +50 to the Walls bar (`combat::WALLS_HP_PER_LEVEL`), not strength.
        UpgradeWalls => (240, Yields::ZERO, 0, None),
        // World wonders (the roster approved in #499, rules 83): one per era, each worth the same
        // 2 held VP, so prices follow one era curve (rules 50, about x1.13 an era; the slots kept
        // their prices, and the two new eras sit between the Machine Age's 720 and the Future's 900
        // so a later wonder is never cheaper). Each adds one yield that fits what it let its people
        // do, sized by era: 1 (Ancient, Classical), 2 (Medieval to Industrial), 3 (Machine Age to
        // Modern), 4 (Future).
        MaribDam => (360, Yields::new(1, 0, 0, 0), 0, Some(TechId::Masonry)),
        GreatLibrary => (400, Yields::new(0, 0, 0, 1), 0, Some(TechId::Philosophy)),
        GrandCanal => (400, Yields::new(0, 0, 2, 0), 0, Some(TechId::Guilds)),
        VenetianArsenal => (
            600,
            Yields::new(0, 2, 0, 0),
            0,
            Some(TechId::MilitaryEngineering),
        ),
        SuezCanal => (600, Yields::new(0, 0, 2, 0), 0, Some(TechId::SteamPower)),
        HighlandParkFordPlant => (720, Yields::new(0, 3, 0, 0), 0, Some(TechId::AssemblyLine)),
        BletchleyPark => (780, Yields::new(0, 0, 0, 3), 0, Some(TechId::Electronics)),
        KennedySpaceCenter => (
            840,
            Yields::new(0, 0, 0, 3),
            0,
            Some(TechId::GuidedMissiles),
        ),
        Fab18 => (900, Yields::new(0, 4, 0, 0), 0, Some(TechId::Robotics)),
        YamRelayStation => (YAM_RELAY_STATION_COST, Yields::ZERO, 0, None),
        ImperialDiwan => (IMPERIAL_DIWAN_COST, Yields::ZERO, 0, Some(TechId::Currency)),
        // The Walls of Constantinople: no yields or strength of their own; they keep the city's
        // Walls at the era's level with a larger bar (`combat::walls_max_hp_with`).
        WallsOfConstantinople => (
            CONSTANTINOPLE_WALLS_COST,
            Yields::ZERO,
            0,
            Some(TechId::Engineering),
        ),
        Roadworks => (
            ROADWORKS_COST,
            Yields::new(0, 0, 1, 0),
            0,
            Some(TechId::Engineering),
        ),
    };
    BuildingStats {
        cost,
        yields,
        city_strength,
        requires,
        war_building: matches!(kind, Walls | Castle | StarFort | UpgradeWalls | Agoge),
    }
}

pub struct TechStats {
    /// Listed Science (`economy::tech_cost` applies diffusion).
    pub cost: i32,
}

/// The technology table lives in `crate::eras`.
pub fn tech_stats(rules: crate::experiments::RuleExperiments, tech: TechId) -> TechStats {
    TechStats {
        cost: crate::eras::tech_def(rules, tech).cost,
    }
}

/// Iron Working's card line for the Deep Mine.
const DEEP_MINE_EFFECT: &str =
    "Mines upgrade: Deep Mine (+1 Gold on Copper, +1 Production on Iron and Coal)";

/// What an immediate research effect changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardEffect {
    /// Adds only ordinary city Science.
    CityScience,
    /// Upgrades a horse-mounted unit, unavailable to the Aztecs.
    HorseUpgrade,
    /// Concerns Siege (the Gold upgrade that ignores Walls).
    Siege,
    /// Adds only Production, which the Nile takes from Egypt.
    Production,
    /// Concerns only Gold, which the Inca Mit'a economy removes.
    Gold,
    Other,
}

/// Short descriptions of effects granted immediately by research. Paid unit
/// and building unlocks come from `research::tech_unlocks` instead. Kept with
/// the core rules so both clients render the same technology card metadata.
pub fn tech_card_effect_list(
    rules: crate::experiments::RuleExperiments,
    tech: TechId,
) -> &'static [(&'static str, CardEffect)] {
    use CardEffect::*;
    use TechId::*;
    if rules.industry
        && let Some(effects) = industry_card_effects(tech)
    {
        return effects;
    }
    match tech {
        Irrigation => &[
            ("+1 Food in every city", Other),
            ("Can build Farms on Grassland and Plains (+1 Food)", Other),
        ],
        CodeOfLaws => &[("Every city claims its best available ring-2 tile", Other)],
        Mathematics => &[
            ("Spearmen can upgrade to Phalangites", Other),
            ("Units can equip Siege: full damage to Walls level I", Siege),
        ],
        Engineering => &[("Archers can upgrade to Composite Archers", Other)],
        IronWorking => &[(DEEP_MINE_EFFECT, Other)],
        Horsemanship => &[
            ("Horsemen can upgrade to Cataphracts", HorseUpgrade),
            ("Pastures +1 Production", Production),
        ],
        Feudalism => &[("Phalangites can upgrade to Pikemen", Other)],
        Machinery => &[
            ("Composite Archers can upgrade to Crossbowmen", Other),
            ("Siege: full damage to Walls up to level II", Siege),
            (
                "Can build Lumber Mills on Forest (+1 Production)",
                Production,
            ),
        ],
        Guilds => &[("+1 Production per Workshop family", Production)],
        CropRotation => &[
            (
                "Wheat Farms and Pastures upgrade: Irrigated Farm, Ranch (+1 Food)",
                Other,
            ),
            ("+1 Food per Granary family", Other),
        ],
        Gunpowder => &[
            ("Pikemen can upgrade to Musketmen", Other),
            ("Crossbowmen can upgrade to Arquebusiers", Other),
        ],
        Metallurgy => &[
            ("Knights can upgrade to Cuirassiers", HorseUpgrade),
            ("Siege: full damage to Walls up to level III", Siege),
        ],
        MilitaryEngineering => &[("Upgrade Gold costs −50%", Gold)],
        PrintingPress => &[
            ("+1 Science per Library family", CityScience),
            ("+1 Gold per Market family", Gold),
            (
                "Reveals the map 5 tiles beyond your borders, then 1 more tile every 5 turns. Shows the population and improvements of empires you have met, even in fog.",
                Other,
            ),
        ],
        Chivalry => &[("Cataphracts can upgrade to Knights", HorseUpgrade)],
        Rifling => &[("Musketmen can upgrade to Riflemen: Siege built in", Other)],
        MilitaryScience => &[
            ("Cuirassiers can upgrade to Cavalry", HorseUpgrade),
            ("Land units cost 10% less Production", Other),
        ],
        Cannonry => &[
            ("Arquebusiers can upgrade to Field Cannons", Other),
            (
                "Ranged land units earn 1 more experience per shot at a unit.",
                Other,
            ),
        ],
        Railways => &[
            ("Units that start a turn on a road get +2 moves", Other),
            ("Roadworks link cities within 12 tiles", Other),
            ("Shared Food bonus rises to +20%", Other),
        ],
        Refrigeration => &[("Shared Food bonus rises to +30%", Other)],
        SteamPower => &[("Mines on a resource +1 Production", Production)],
        ReplaceableParts => &[
            ("Riflemen can upgrade to Trench Infantry", Other),
            ("Units heal 5 more outside your territory", Other),
        ],
        AssemblyLine => &[("Factories +2 Production", Production)],
        Combustion => &[
            ("Cavalry can upgrade to Early Tanks", HorseUpgrade),
            ("Oil Wells +1 Gold", Gold),
        ],
        Steel => &[(
            "Field Cannons can upgrade to Howitzers: fire over terrain at targets your team can see",
            Other,
        )],
        MassMobilisation => &[
            ("Trench Infantry can upgrade to Infantry", Other),
            ("Units heal 10 more in your territory", Other),
        ],
        Rocketry => &[("Howitzers can upgrade to Artillery: range 3", Other)],
        ArmouredWarfare => &[("Early Tanks can upgrade to Tanks", Other)],
        AirPower => &[("Each Biplane can upgrade to either one, your choice", Other)],
        MechanisedWarfare => &[(
            "Infantry can upgrade to Mechanised Infantry: 3 moves",
            Other,
        )],
        CompositeArmour => &[("Tanks can upgrade to Main Battle Tanks", Other)],
        GuidedMissiles => &[("Artillery can upgrade to Rocket Artillery", Other)],
        JetEngines => &[
            ("Fighters can upgrade to Jet Fighters", Other),
            ("Bombers can upgrade to Jet Bombers", Other),
        ],
        AutonomousSystems => &[
            ("Rocket Artillery can upgrade to Combat Drones", Other),
            ("Main Battle Tanks can upgrade to Autonomous Armour", Other),
        ],
        Robotics => &[("Mechanised Infantry can upgrade to Hunter-Killers", Other)],
        FusionPower => &[
            ("+5 Production in every city", Production),
            (
                "Factories, Stock Exchanges and Research Labs no longer need Coal or Oil",
                Other,
            ),
        ],
        StealthTechnology => &[
            (
                "Jet Fighters can upgrade to Stealth Fighters: strike up to 7 tiles away; guard 7 tiles around their city",
                Other,
            ),
            (
                "Jet Bombers can upgrade to Stealth Bombers: strike and scout anywhere on the map; only Stealth Fighters intercept them",
                Other,
            ),
            ("Stealth aircraft cost Silicon instead of Oil", Other),
            ("Hangars hold 3 aircraft", Other),
        ],
        RecursiveAi => &[
            (
                "Reveal the whole map to your team; units still need sight",
                Other,
            ),
            ("+20% Production in every city", Production),
        ],
        Masonry => &[("Quarries upgrade: Deep Quarry (+1 Production)", Production)],
        Philosophy => &[("+1 Science in every city", CityScience)],
        BronzeWorking => &[("Can build Mines on bare Hills (+1 Production)", Production)],
        GreenRevolution => &[
            ("Can build Aquaculture on Coast (+1 Food)", Other),
            ("Fishing Boats upgrade: Aquaculture (+1 Food)", Other),
        ],
        Sailing => &[("Units can embark onto Coast", Other)],
        Education => &[("Technologies from trade roads cost 5% less", Other)],
        Banking => &[("Production Gold purchases cost 10% less", Gold)],
        Flight => &[("Cities see 1 tile farther", Other)],
        Electricity => &[("+1 Science per University family", CityScience)],
        Currency | Writing | Industrialization | Electronics => &[],
        // Industry only (`industry_card_effects`).
        Mining | PikeAndShot | ScientificMethod | Automobile | Penicillin | Semiconductors => &[],
    }
}

/// The card effects of the technologies Industry (Beta) adds, changes or leaves out (#3784).
fn industry_card_effects(tech: TechId) -> Option<&'static [(&'static str, CardEffect)]> {
    use CardEffect::*;
    use TechId::*;
    Some(match tech {
        MilitaryEngineering | Rocketry | CompositeArmour => &[],
        Gunpowder => &[],
        PikeAndShot => &[
            ("Pikemen can upgrade to Musketmen", Other),
            ("Crossbowmen can upgrade to Arquebusiers", Other),
        ],
        Banking => &[
            ("Production Gold purchases cost 10% less", Gold),
            ("Upgrade Gold costs −50%", Gold),
        ],
        ScientificMethod => &[("+10% Science in cities with a University", CityScience)],
        ReplaceableParts => &[("Riflemen can upgrade to Trench Infantry", Other)],
        RecursiveAi => &[
            (
                "Reveal the whole map to your team; units still need sight",
                Other,
            ),
            ("+10% Production in every city", Production),
            (
                "After the last technology, research it again: 10% more each time for 30 Microchips",
                Other,
            ),
        ],
        Combustion => &[("Oil Wells +1 Gold", Gold)],
        Automobile => &[("Cavalry can upgrade to Early Tanks", HorseUpgrade)],
        MassMobilisation => &[
            ("Trench Infantry can upgrade to Infantry", Other),
            ("Howitzers can upgrade to Artillery: range 3", Other),
            ("Aircraft heal 10 more in their hangar", Other),
        ],
        Penicillin => &[
            ("Resting land units heal 10 more in your territory", Other),
            (
                "Resting land units heal 5 more outside your territory",
                Other,
            ),
        ],
        MechanisedWarfare => &[
            (
                "Infantry can upgrade to Mechanised Infantry: 3 moves",
                Other,
            ),
            ("Tanks can upgrade to Main Battle Tanks", Other),
        ],
        _ => return None,
    })
}

/// The technology that halves upgrade Gold: Military Engineering, or Banking in Industry (Beta),
/// which leaves Military Engineering out.
pub fn upgrade_discount_tech(rules: crate::experiments::RuleExperiments) -> TechId {
    if rules.industry {
        TechId::Banking
    } else {
        TechId::MilitaryEngineering
    }
}

/// The technology behind `REPLACEABLE_PARTS_FIELD_HEAL`: Penicillin in Industry (Beta).
pub fn field_heal_tech(rules: crate::experiments::RuleExperiments) -> TechId {
    if rules.industry {
        TechId::Penicillin
    } else {
        TechId::ReplaceableParts
    }
}

/// The technology behind a ground unit's `MASS_MOBILISATION_HOME_HEAL`: Penicillin in Industry
/// (Beta). Aircraft keep it with Mass Mobilisation in both.
pub fn home_heal_tech(rules: crate::experiments::RuleExperiments) -> TechId {
    if rules.industry {
        TechId::Penicillin
    } else {
        TechId::MassMobilisation
    }
}

/// Scientific Method (Industry (Beta)): Science in a city with the University family.
pub const SCIENTIFIC_METHOD_PERCENT: i32 = 10;

/// Technology that unlocks embarking land units onto Coast tiles (v1 Coast-only embarkation).
pub const EMBARK_TECH: TechId = TechId::Sailing;

/// Printing Press passive map expansion: starting reach beyond owned borders, in hexes.
pub const PRINTING_PRESS_INITIAL_RADIUS: u32 = 5;
/// Printing Press passive map expansion: turns per additional hex of reach.
pub const PRINTING_PRESS_RING_INTERVAL: u32 = 5;

/// Every immediate effect of a technology, for any faction, in the standard rules.
pub fn tech_card_effects(tech: TechId) -> Vec<&'static str> {
    tech_card_effect_list(crate::experiments::RuleExperiments::default(), tech)
        .iter()
        .map(|(label, _)| *label)
        .collect()
}

/// The immediate effects this faction can use: Aztecs have no horse units to upgrade, and Egypt
/// (the Nile) has no Production to add to.
pub fn tech_card_effects_for(faction: Faction, tech: TechId) -> Vec<&'static str> {
    tech_card_effects_in(
        crate::experiments::RuleExperiments::default(),
        faction,
        tech,
    )
}

/// The immediate effects this faction can use under this game's rules, before the wording
/// changes of `tech_card_effects_in`.
fn tech_card_effects_for_rules(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tech: TechId,
) -> Vec<&'static str> {
    let off = rules.faction_rules_off;
    let no_horses = faction == Faction::Aztecs && !off.contains(FactionRule::AztecsNoHorses);
    let no_production = faction == Faction::Egypt && !off.contains(FactionRule::EgyptNile);
    let no_gold = no_gold_rules(off, faction);
    let mut effects: Vec<&'static str> = tech_card_effect_list(rules, tech)
        .iter()
        .filter(|(_, effect)| !no_horses || *effect != CardEffect::HorseUpgrade)
        .filter(|(_, effect)| !no_production || *effect != CardEffect::Production)
        .filter(|(_, effect)| !no_gold || *effect != CardEffect::Gold)
        .map(|(label, _)| match *label {
            // The Deep Mine line names Copper's Gold and Iron and Coal's Production: each of
            // the Inca (no Gold) and Egypt (no Production) reads only the half it can use.
            DEEP_MINE_EFFECT if no_gold => {
                "Mines upgrade: Deep Mine (+1 Production on Iron and Coal)"
            }
            DEEP_MINE_EFFECT if no_production => "Mines upgrade: Deep Mine (+1 Gold on Copper)",
            label => label,
        })
        .collect();
    if no_production {
        match tech {
            TechId::Guilds => effects.push("+1 Gold per Market family"),
            TechId::AssemblyLine => effects.push("+1 Gold per Bank family"),
            TechId::RecursiveAi if rules.industry => {
                effects.insert(1, "Food that builds makes 10% more progress in every city")
            }
            _ => {}
        }
    }
    effects
}

/// Every unit and building, in the order research cards list them.
pub fn production_items() -> impl Iterator<Item = ProductionItem> {
    BuildingKind::ALL
        .into_iter()
        .map(|building| ProductionItem::Building { building })
        .chain(
            UnitKind::ALL
                .into_iter()
                .map(|unit| ProductionItem::Unit { unit }),
        )
}

/// Rule-aware immediate effects this faction can use, including Industry (Beta) changes
/// (`SteamPower` and `Electricity` on improved deposits, `FusionPower` dropping the obsolete Coal/Oil waiver,
/// and `StealthTechnology` retaining the jets’ supply requirements).
pub fn tech_card_effects_in(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tech: TechId,
) -> Vec<&'static str> {
    let mut effects = tech_card_effects_for_rules(rules, faction, tech);
    if rules.colonies && tech == crate::colonies::OCEAN_TECH {
        effects.push("With Sailing, cross Ocean to the east and found self-managing colonies");
    }
    if !rules.industry {
        return effects;
    }
    match tech {
        TechId::SteamPower => {
            effects.push(if faction == Faction::Germany {
                "Iron and Coal Mines give 2 more a turn"
            } else if faction == Faction::Mali {
                "Iron and Coal Mines dig 1 more a turn (+4 Gold on Iron, +6 Gold on Coal)"
            } else {
                "Iron and Coal Mines give 1 more a turn"
            });
        }
        TechId::Electricity => {
            effects.push(if faction == Faction::Germany {
                "Every Mine and Oil Well on a deposit gives 2 more a turn"
            } else if faction == Faction::Mali {
                "Every Mine and Oil Well on a deposit digs 1 more a turn for extra Gold"
            } else {
                "Every Mine and Oil Well on a deposit gives 1 more a turn"
            });
        }
        TechId::FusionPower => {
            effects.retain(|line| !line.contains("Coal or Oil"));
        }
        TechId::StealthTechnology => {
            effects.retain(|line| !line.contains("Silicon"));
        }
        _ => {}
    }
    effects
}

/// Whether researching `tech` directly gives this faction anything: an item it can build that
/// does something for it, an immediate effect, or a strategic resource reveal. A faction skips a
/// tech without a benefit (`skipped_techs`): it never researches a card that does nothing.
pub fn tech_has_benefit(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tech: TechId,
) -> bool {
    !tech_card_effects_in(rules, faction, tech).is_empty()
        || tech_reveals_resource(rules, tech)
        || production_items().any(|item| {
            item_requires_for_rules(rules, item) == Some(tech)
                && available_to_faction_for(rules, faction, item)
                && wonder_within_reach(rules, faction, item)
        })
}

/// A wonder must be possible for this people, regardless of current mission progress.
pub(crate) fn wonder_within_reach(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    let ProductionItem::Building { building } = item else {
        return true;
    };
    if is_great_work(building)
        && crate::missions::wonder_slots(faction, building)
            .next()
            .is_none()
    {
        return false;
    }
    great_work_requirement(building).is_none_or(|(needed, _)| {
        available_to_faction_for(
            rules,
            faction,
            ProductionItem::Building { building: needed },
        )
    })
}

/// Technologies that give this faction nothing (`tech_has_benefit` is false). Every empire starts
/// knowing them, so no faction ever researches a card that does nothing for it (user,
/// 2026-11-22: "there shouldn't be a tech that you get just to advance the era"). Without Industry,
/// Egypt skips Bronze Working because it cannot build a Workshop. Assembly Line still helps Banks.
pub fn skipped_techs(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
) -> impl Iterator<Item = TechId> {
    TechId::ALL
        .into_iter()
        .filter(move |&tech| !tech_has_benefit(rules, faction, tech))
}

/// Whether this faction skips `tech` (`skipped_techs`).
pub fn tech_skipped(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tech: TechId,
) -> bool {
    !tech_has_benefit(rules, faction, tech)
}

/// Whether `tech` reveals a strategic resource. Every faction's later buildings and units draw
/// on each era's resource, so a reveal is a benefit on its own (Egypt's Industrialization: Coal).
fn tech_reveals_resource(rules: crate::experiments::RuleExperiments, tech: TechId) -> bool {
    crate::resources::Resource::ALL
        .into_iter()
        .any(|r| crate::resources::revealed_by(rules, r) == Some(tech))
}

/// State-aware technology benefit test for factions with unlocks earned during play.
pub fn tech_has_player_benefit(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    era: u8,
    tech: TechId,
) -> bool {
    !tech_card_effects_in(rules, faction, tech).is_empty()
        || tech_reveals_resource(rules, tech)
        || production_items().any(|item| {
            item_requires_for_rules(rules, item) == Some(tech)
                && available_to_player_for(rules, faction, era, item)
                && wonder_within_reach(rules, faction, item)
        })
}

/// Whether `building` is in the Walls line, including repeatable upgrades and legacy variants.
pub fn is_walls_line(building: BuildingKind) -> bool {
    building == BuildingKind::UpgradeWalls || building_family(building) == BuildingKind::Walls
}

/// Feed the warbands (Celts, rules 101): Gold a turn per barbarian camp within
/// `CELTS_WARBAND_FEED_RADIUS` tiles of a Celtic city (`economy::warband_feed_camps`).
pub const CELTS_WARBAND_FEED_GOLD: i32 = 6;
pub const CELTS_WARBAND_FEED_RADIUS: i32 = 3;

/// Whether `faction` may never have the Walls line (rules 57, user 2026-11-22: "no walls ever"):
/// the Mongols, unless the ablation switch turns the rule off. Every wall level, every era.
pub fn never_walls(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Mongols && !off.contains(FactionRule::MongolsNoWalls)
}

/// Whether `item` is one of the Mongols' shut buildings: the Walls line.
fn is_mongol_gated(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Building { building } if is_walls_line(building))
}

/// Whether a player can build an item now. `era` is the player's era (no rule reads it since
/// the Mongols' Walls stopped opening in the Medieval era, rules 57; kept for callers).
pub fn available_to_player(faction: Faction, era: u8, item: ProductionItem) -> bool {
    available_to_player_rules(FactionRuleSet::EMPTY, faction, era, item)
}

/// `available_to_player` with the faction rules in `off` switched off (ablation).
pub fn available_to_player_rules(
    off: FactionRuleSet,
    faction: Faction,
    era: u8,
    item: ProductionItem,
) -> bool {
    let _ = era;
    available_to_faction_rules(off, faction, item)
}

/// `available_to_player` with full `RuleExperiments` (including `industry` mode, which unlocks
/// Egypt's stripped-yield Workshop/Forge/Factory line for strategic utility).
pub fn available_to_player_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    era: u8,
    item: ProductionItem,
) -> bool {
    let _ = era;
    available_to_faction_for(rules, faction, item)
}

/// The first era (0-based, `unit_era_tier`) whose land military units have Siege built in:
/// Industrial (designer, 2026-10-28). Rifleman, Cavalry, Field Cannon and every later land unit
/// cover Walls levels through their own 0-based era tier, whatever their owner knows.
pub const BUILT_IN_SIEGE_ERA: u8 = 4;

/// The highest Walls level (`wall_tier`): level IX.
pub const MAX_WALL_TIER: u8 = 9;
/// Maximum stackable `UpgradeWalls` fortifications on a walled city (+10% HP each, up to +50%).
pub const MAX_WALL_UPGRADES: u8 = 5;
/// Percentage bonus to a city's era-scaled Walls HP bar per `UpgradeWalls` stack.
pub const WALL_UPGRADE_BONUS_PERCENT: i32 = 10;

pub fn wall_level_label(level: u8) -> &'static str {
    ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"]
        .get(usize::from(level))
        .copied()
        .unwrap_or("IX")
}

/// What built-in Siege does, after the unit's name, in one wording for the order refusal, the
/// rules reference and the app (`rules.generated.json` `siege.builtInNote`).
pub const BUILT_IN_SIEGE_NOTE: &str = "does full damage to Walls up to level IV in the Industrial era, one more level in each later era";

/// Land military units: not Scouts, not aircraft.
fn land_military(kind: UnitKind) -> bool {
    unit_stats(kind).military && kind != UnitKind::Scout && !is_aircraft(kind)
}

/// Whether the auto-explore order (`Automation::Explore`) accepts this kind: Scouts and every
/// land military unit (designer, 2026-11-14). Civilians never explore on their own, and
/// aircraft stay in a hangar. There are no ships.
pub fn can_auto_explore(kind: UnitKind) -> bool {
    kind == UnitKind::Scout || land_military(kind)
}

/// Whether a unit of this kind has Siege built in: a land military unit of the Industrial era
/// or later (`BUILT_IN_SIEGE_ERA`). It is never bought, uses no Iron, and covers the unit’s own era tier.
pub fn built_in_siege(kind: UnitKind) -> bool {
    land_military(kind) && unit_era_tier(kind) >= BUILT_IN_SIEGE_ERA
}

/// Steel's gun line can fire over terrain when its team sees the target.
pub fn indirect_fire(kind: UnitKind, knows_steel: bool) -> bool {
    knows_steel
        && matches!(
            kind,
            UnitKind::Howitzer
                | UnitKind::Artillery
                | UnitKind::RocketArtillery
                | UnitKind::CombatDrone
        )
}

/// Units that can be given Siege: land military units (not Scouts, not aircraft) before the
/// Industrial era. Later ones have it built in (`built_in_siege`).
pub fn can_have_siege(kind: UnitKind) -> bool {
    land_military(kind) && !built_in_siege(kind)
}

/// Whether a unit fights walled cities with Siege: built in, or bought (`bought`, `Unit::siege`).
pub fn has_siege(kind: UnitKind, bought: bool) -> bool {
    built_in_siege(kind) || (bought && !is_aircraft(kind))
}

/// The Walls tier a unit's attacks on a city ignore, the one source for the rule
/// (`rules::battle::siege_cover`, `forecast::siege_cover`, the AI): the unit’s era tier for built-in
/// Siege, else the owner's siege tier (`siege_tier`) when the unit bought Siege (`bought_with`
/// holds the owner's technologies then, `None` when it has none), else 0. Aircraft get 0.
pub fn siege_cover(kind: UnitKind, bought_with: Option<&KindSet<TechId>>) -> u8 {
    if built_in_siege(kind) {
        unit_era_tier(kind)
    } else {
        bought_with
            .filter(|_| !is_aircraft(kind))
            .map_or(0, siege_tier)
    }
}

/// Gold for Siege on a unit of this kind: `SIEGE_BASE_GOLD`, scaled by the unit's era like the
/// units themselves (`era_scaled`), so Siege stays about as dear next to an army as it was in the
/// Ancient era.
pub fn siege_gold(kind: UnitKind) -> i32 {
    era_scaled(SIEGE_BASE_GOLD, unit_era_tier(kind))
}

/// The Spartan Hoplite's phalanx (user, 2026-10-17: a unique piece must differ from what it
/// replaces): strength a Hoplite gains, attacking or defending, while another Hoplite of its empire
/// stands on an adjacent tile at the fight's stage. One neighbour is enough (a line does not
/// stack). Only the Spearman kind is a Hoplite: an upgraded unit is a Phalangite and loses it.
pub const HOPLITE_PHALANX_STRENGTH: i32 = 5;

/// Whether this faction's unit of this kind is a Spartan Hoplite, with the faction rules in `off`
/// switched off: without the phalanx rule the Spartan Spearman is an ordinary Spearman (ablation).
pub fn is_hoplite_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Sparta
        && kind == UnitKind::Spearman
        && !off.contains(FactionRule::SpartaPhalanx)
}

/// The six faction special units (user, 2026-11-14: every faction fields one, as in Civ 6). Each
/// replaces one plain unit for its faction only; the numbers are design numbers, so they ride the
/// era curve (`era_scaled`) like every other faction edge. `unit_stats_made_by_rules` holds the
/// stat changes, `combat` the conditional strength lines.
///
/// Aztec Eagle Warrior (replaces the Spearman): this much stronger, this much more Production.
pub const EAGLE_WARRIOR_STRENGTH: i32 = 4;
pub const EAGLE_WARRIOR_COST: i32 = 10;
/// Celtic Gaesatae (replaces the Phalangite): strength gained attacking (and in a meeting
/// engagement), and lost defending (a negative number): naked, furious charge, no shield wall.
pub const GAESATAE_ATTACK_STRENGTH: i32 = 8;
pub const GAESATAE_DEFENSE_STRENGTH: i32 = -5;
/// Athenian Peltast (replaces the Composite Archer): moves instead of 2, the same shot.
pub const PELTAST_MOVES: i32 = 3;
/// Egyptian Chariot Archer (replaces the Archer): moves instead of 2, and percent of its own
/// ranged strength added to a shot at a melee-line unit (the triangle bonus archers lack).
pub const CHARIOT_ARCHER_MOVES: i32 = 3;
pub const CHARIOT_ARCHER_VOLLEY_PERCENT: i32 = 40;
/// Indian War Elephant (replaces the Knight): this much stronger, with these moves instead of
/// the Knight's 4, and no mounted penalty charging a city.
pub const WAR_ELEPHANT_STRENGTH: i32 = 8;
pub const WAR_ELEPHANT_MOVES: i32 = 3;
/// Swiss Reisläufer (replaces the Pikeman): percent of its strength gained against mounted
/// units, on top of the melee line's own bonus against them.
pub const REISLAUFER_MOUNTED_PERCENT: i32 = 50;
/// German Panzer (replaces the Tank): moves gained.
pub const PANZER_MOVES: i32 = 1;
/// Rome (rules 117, #1092): percent of base strength (or ranged strength when shooting) gained by
/// Roman units when fighting Barbarians, both attacking and defending.
pub const ROME_BARBARIAN_BONUS_PERCENT: i32 = 50;
/// Russia (rules 124, #1217): Mass Conscription halves Production (and therefore Gold) cost of
/// land military units (Melee, Ranged, Mounted) while requiring city pop >= 2 and consuming 1 pop.
pub const RUSSIA_CONSCRIPTION_COST_PERCENT: i32 = 50;
/// The same under `RuleExperiments::peoples_test` (#5296).
pub const RUSSIA_TEST_COST_PERCENT: i32 = 25;
/// Russia (rules 155, #1863): Mass Conscription land military units (Melee, Ranged, Mounted)
/// fight with this percent less base combat strength (attack, defence, and ranged), rounded down.
pub const RUSSIA_CONSCRIPT_PENALTY_PERCENT: i32 = 10;
/// The same under `RuleExperiments::peoples_test` (#5296).
pub const RUSSIA_TEST_PENALTY_PERCENT: i32 = 20;
/// Russian Cossack (replaces Cavalry): percent of base strength gained when fighting in or
/// adjacent to own territory.
pub const COSSACK_HOMELAND_PERCENT: i32 = 20;

/// The Conscripts that one build or purchase gives (`is_conscript_rules`), each for 1 population
/// and its own materials.
pub const CONSCRIPTS_PER_BUILD: i32 = 2;

/// Land military units subject to Russia's Mass Conscription: Melee, Ranged, and Mounted
/// (not Scouts, Settlers, or Aircraft).
pub fn is_conscript_unit(kind: UnitKind) -> bool {
    matches!(
        unit_class(kind),
        Some(UnitClass::Melee | UnitClass::Ranged | UnitClass::Mounted)
    )
}

/// The unit kind a faction's special unit replaces (`unit_name_for` names it): every faction has
/// exactly one (user, 2026-11-14).
pub fn special_unit(faction: Faction) -> UnitKind {
    match faction {
        Faction::Switzerland => UnitKind::Pikeman,
        Faction::Mongols => KESHIG_KIND,
        Faction::Sparta | Faction::Aztecs => UnitKind::Spearman,
        Faction::Germany => UnitKind::Tank,
        Faction::India => UnitKind::Knight,
        Faction::Byzantium => UnitKind::Pikeman,
        Faction::Celts => UnitKind::Phalangite,
        Faction::Athens => UnitKind::CompositeArcher,
        Faction::Egypt => UnitKind::Archer,
        Faction::Rome => UnitKind::Phalangite,
        Faction::Russia => UnitKind::Cavalry,
        Faction::Inca => UnitKind::Archer,
        Faction::Mali => UnitKind::Knight,
    }
}

/// Mali: Sankore Madrasa (replaces University) adds +1 Science per working strategic deposit
/// on the city's land, up to this cap.
pub const SANKORE_SCIENCE_PER_DEPOSIT: i32 = 1;
pub const SANKORE_DEPOSIT_SCIENCE_CAP: i32 = 3;

/// Whether this faction extracts 0 strategic materials from deposits in its land (Mali drawback).
pub fn mali_no_extraction_rules(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Mali && !off.contains(FactionRule::MaliNoExtraction)
}

/// Whether strategic deposits in this faction's land pay Gold at `market::base_price` per unit dug.
pub fn mali_deposit_gold_rules(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Mali && !off.contains(FactionRule::MaliDepositGold)
}

/// Whether this faction's unit of this kind is Malian Mandekalu Cavalry (replaces Knight).
pub fn is_mandekalu_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Mali
        && kind == UnitKind::Knight
        && !off.contains(FactionRule::MaliMandekalu)
}

/// Whether this faction's University is Mali's Sankore Madrasa.
pub fn is_sankore_rules(off: FactionRuleSet, faction: Faction, kind: BuildingKind) -> bool {
    faction == Faction::Mali
        && kind == BuildingKind::University
        && !off.contains(FactionRule::MaliSankore)
}

/// Whether this faction plays under the Inca Mit'a moneyless economy (no Gold).
pub fn no_gold_rules(off: FactionRuleSet, faction: Faction) -> bool {
    faction == Faction::Inca && !off.contains(FactionRule::IncaMita)
}

/// Whether this faction's unit of this kind is an Inca Warak'aq (replaces Archer).
pub fn is_warakaq_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Inca && kind == UnitKind::Archer && !off.contains(FactionRule::IncaWarakaq)
}

/// Whether this unit ignores Hills and Forest movement penalties (spends 1 move to enter
/// Hills or Forest, plus any river crossing cost).
///
/// By default (`IncaTerrainMobility` on), all non-barbarian Inca units have this mobility.
/// When `IncaTerrainMobility` is ablated off, falls back to Warak'aq-only (`is_warakaq_rules`).
pub fn ignores_rough_terrain_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    (faction == Faction::Inca && !off.contains(FactionRule::IncaTerrainMobility))
        || is_warakaq_rules(off, faction, kind)
}

/// Whether this faction's Roadworks is an Inca Tambos.
pub fn is_tambos_rules(off: FactionRuleSet, faction: Faction, kind: BuildingKind) -> bool {
    faction == Faction::Inca
        && kind == BuildingKind::Roadworks
        && !off.contains(FactionRule::IncaTambos)
}

/// Gold a turn each Mongol city earns while roads join it to another of theirs (`economy::silk_road`).
pub const SILK_ROAD_GOLD: i32 = 1;

/// Roadworks link range in hexes for `faction` (Tambos: 10 / 14 with Railways; standard: 8 / 12).
pub fn roadworks_range_rules(off: FactionRuleSet, faction: Faction, has_railways: bool) -> i32 {
    if faction == Faction::Inca && !off.contains(FactionRule::IncaTambos) {
        if has_railways {
            RAILWAYS_TAMBOS_RANGE
        } else {
            TAMBOS_RANGE
        }
    } else if has_railways {
        RAILWAYS_ROADWORKS_RANGE
    } else {
        ROADWORKS_RANGE
    }
}

/// Whether this faction's unit of this kind is an Aztec Eagle Warrior.
pub fn is_eagle_warrior_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Aztecs
        && kind == UnitKind::Spearman
        && !off.contains(FactionRule::AztecsEagleWarrior)
}

/// Whether this faction's unit of this kind is a Celtic Gaesatae.
pub fn is_gaesatae_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Celts
        && kind == UnitKind::Phalangite
        && !off.contains(FactionRule::CeltsGaesatae)
}

/// Whether this faction's unit of this kind is an Athenian Peltast.
pub fn is_peltast_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Athens
        && kind == UnitKind::CompositeArcher
        && !off.contains(FactionRule::AthensPeltast)
}

/// Whether this faction's unit of this kind is an Egyptian Chariot Archer (Sam, 2026-11-25; it
/// replaced the Medjay): Egypt's Archer, with `CHARIOT_ARCHER_MOVES`, a shot
/// `CHARIOT_ARCHER_VOLLEY_PERCENT` stronger against the melee line (`combat`), and Forest or Hills
/// without a road take its whole turn to enter (`chariot_step_cost`).
pub fn is_chariot_archer_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Egypt
        && kind == UnitKind::Archer
        && !off.contains(FactionRule::EgyptChariotArcher)
}

/// A Chariot Archer's cost to enter a tile whose ordinary cost is `cost` (`Map::move_cost`, so
/// a road already made it 1): rough ground (any cost above 1: Forest or Hills) costs one more
/// than its full moves. Under `rules::movement::can_step` it enters only with its moves untouched
/// (the start of a turn, a road's extra move included) and has none left after: the step takes
/// its whole turn. Mirrored by `app/src/data.ts:chariotStepCost`.
pub fn chariot_step_cost(cost: i32, max_moves: i32) -> i32 {
    if cost > 1 {
        cost.max(max_moves + 1)
    } else {
        cost
    }
}

/// Whether this faction's unit of this kind is an Indian War Elephant.
pub fn is_war_elephant_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::India
        && kind == UnitKind::Knight
        && !off.contains(FactionRule::IndiaWarElephant)
}

/// Whether this faction's unit of this kind is a Swiss Reisläufer.
pub fn is_reislaufer_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Switzerland
        && kind == UnitKind::Pikeman
        && !off.contains(FactionRule::SwissReislaufer)
}

/// Whether this faction's unit of this kind is a German Panzer.
pub fn is_panzer_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Germany
        && kind == UnitKind::Tank
        && !off.contains(FactionRule::GermanyPanzer)
}

/// Whether this faction's unit of this kind is a Russian Cossack (replaces Cavalry: +20% combat
/// strength when fighting in or adjacent to own territory).
pub fn is_cossack_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Russia
        && kind == UnitKind::Cavalry
        && !off.contains(FactionRule::RussiaCossack)
        && !off.peoples_test()
}

/// Whether this faction's unit of this kind is a Conscript: Russia's Musketman under the new rules
/// for peoples (#5308), so `off` must come from `RuleExperiments::fighting_rules`. One build or
/// purchase gives `CONSCRIPTS_PER_BUILD` of them.
pub fn is_conscript_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Russia
        && kind == UnitKind::Musketman
        && off.peoples_test()
        && !off.contains(FactionRule::RussiaConscription)
}

/// Buildings a faction can never construct, with the reason shown in choices and validation.
/// The Sparta alone can build the Agoge.
pub fn faction_excluded_building(faction: Faction, building: BuildingKind) -> Option<&'static str> {
    match (faction, building) {
        (f, BuildingKind::Agoge) if f != Faction::Sparta => Some("Only Sparta can build an Agoge"),
        (_, BuildingKind::RiceStorehouse) => Some("No people can build the Rice Storehouse yet"),
        (f, BuildingKind::YamRelayStation) if f != Faction::Mongols => {
            Some("Only Mongols can build the Yam Relay Station")
        }
        (f, BuildingKind::ImperialDiwan) if f != Faction::India => {
            Some("Only India can build the Imperial Diwan")
        }
        (f, BuildingKind::WallsOfConstantinople) if f != Faction::Byzantium => {
            Some(CONSTANTINOPLE_WALLS_REASON)
        }
        _ => None,
    }
}

/// The reason another people cannot build the Walls of Constantinople.
pub const CONSTANTINOPLE_WALLS_REASON: &str =
    "Only Byzantium can build the Walls of Constantinople";

/// The reason the Mongols cannot raise the Walls line (rules 57: never).
pub const MONGOL_WALLS_REASON: &str = "The Mongols never build Walls";

/// `faction_excluded_building`, with the Mongols' Walls line shut (every era since rules 57).
pub fn faction_excluded_building_at(
    faction: Faction,
    building: BuildingKind,
    era: u8,
) -> Option<&'static str> {
    faction_excluded_building_at_rules(FactionRuleSet::EMPTY, faction, building, era)
}

/// `faction_excluded_building_at` with the faction rules in `off` switched off (ablation).
pub fn faction_excluded_building_at_rules(
    off: FactionRuleSet,
    faction: Faction,
    building: BuildingKind,
    era: u8,
) -> Option<&'static str> {
    let _ = era;
    if never_walls(off, faction) && is_walls_line(building) {
        return Some(MONGOL_WALLS_REASON);
    }
    faction_excluded_building(faction, building)
}

/// Whether this faction can build `item` and it does something for the faction under its own
/// rules. Faction replacements (Alpine Redoubt, Tagmatic Soldier...) are the same
/// item kinds, so they count; their names come from `building_name_for` / `unit_name_for`.
pub fn available_to_faction(faction: Faction, item: ProductionItem) -> bool {
    available_to_faction_rules(FactionRuleSet::EMPTY, faction, item)
}

/// `available_to_faction` with full `RuleExperiments` (including `industry` mode, where Egypt
/// builds the stripped-yield Workshop/Forge/Factory line for Steel/Machines strategic utility).
pub fn available_to_faction_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    if matches!(
        item,
        ProductionItem::Building {
            building: BuildingKind::FertilizerWorks
                | BuildingKind::HaberBoschPlant
                | BuildingKind::MunitionsWorks
                | BuildingKind::ChipFab
        }
    ) {
        return rules.industry;
    }
    if rules.industry
        && faction == Faction::Egypt
        && matches!(item, ProductionItem::Building { building } if is_workshop_line_building(building))
    {
        return true;
    }
    available_to_faction_rules(rules.faction_rules_off, faction, item)
}

/// `available_to_faction` with the faction rules in `off` switched off (ablation).
pub fn available_to_faction_rules(
    off: FactionRuleSet,
    faction: Faction,
    item: ProductionItem,
) -> bool {
    match item {
        ProductionItem::Project {
            project: crate::IndustryProject::Grow,
        } => faction == Faction::Egypt && !off.contains(FactionRule::EgyptNile),
        // Nile Egypt grows with Grow, which turns all of its surplus Food into growth.
        ProductionItem::Project {
            project: crate::IndustryProject::Food,
        } => faction != Faction::Egypt || off.contains(FactionRule::EgyptNile),
        // Inca Mit'a uses no Gold, so the Gold project is unavailable.
        ProductionItem::Project {
            project: crate::IndustryProject::Gold,
        } => !no_gold_rules(off, faction),
        // Every empire can run a Science project; Germany's rate is better.
        ProductionItem::Project { .. } => true,
        // Retired (rules 81): no empire trains the Heir.
        ProductionItem::Unit {
            unit: UnitKind::HeirToTheThrone,
        } => false,
        ProductionItem::Unit { unit } => {
            (faction != Faction::Rome
                || unit != UnitKind::Settler
                || off.contains(FactionRule::RomeNoSettlers))
                && (faction != Faction::Aztecs
                    || off.contains(FactionRule::AztecsNoHorses)
                    || !is_horse_mounted(unit))
        }
        ProductionItem::Improvement { .. } => true,
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            if faction_excluded_building(faction, building).is_some()
                || (never_walls(off, faction) && is_walls_line(building))
            {
                return false;
            }
            // The Nile: Egypt has no Production, so the Workshop line would do nothing.
            if faction == Faction::Egypt
                && !off.contains(FactionRule::EgyptNile)
                && matches!(item, ProductionItem::Building { .. })
                && is_workshop_line_building(building)
            {
                return false;
            }
            // Mit'a: Inca uses no Gold, so Market/Bank/Stock Exchange and Suez Canal (needs Banks) are unavailable.
            if no_gold_rules(off, faction)
                && (is_market_line_building(building) || building == BuildingKind::SuezCanal)
            {
                return false;
            }
            is_great_work(building)
                || building == BuildingKind::Agoge
                || building == BuildingKind::YamRelayStation
                || building == BuildingKind::ImperialDiwan
                || building == BuildingKind::WallsOfConstantinople
                || building == BuildingKind::AirDefence
                || building == BuildingKind::UpgradeWalls
                || building_stats_for_rules(off, faction, building).city_strength > 0
                || building_stats_for_rules(off, faction, building).yields != Yields::ZERO
        }
    }
}

pub fn item_cost(item: ProductionItem) -> i32 {
    match item {
        ProductionItem::Unit { unit } => unit_stats(unit).cost,
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            building_stats(building).cost
        }
        ProductionItem::Project { .. } => 0,
        ProductionItem::Improvement { improvement, .. } => {
            crate::improvements::base_cost(improvement)
        }
    }
}

/// The technology that unlocks `unit` under this game's rules. Industry (Beta) keeps a strategic
/// resource and the units that use it on separate technologies (#3784).
pub fn unit_requires(rules: crate::experiments::RuleExperiments, unit: UnitKind) -> Option<TechId> {
    if rules.industry {
        match unit {
            UnitKind::Musketman | UnitKind::Arquebusier => return Some(TechId::PikeAndShot),
            UnitKind::EarlyTank => return Some(TechId::Automobile),
            UnitKind::Artillery => return Some(TechId::MassMobilisation),
            UnitKind::MainBattleTank => return Some(TechId::MechanisedWarfare),
            _ => {}
        }
    }
    unit_stats(unit).requires
}

/// The technology that unlocks `building` under this game's rules.
pub fn building_requires(
    rules: crate::experiments::RuleExperiments,
    building: BuildingKind,
) -> Option<TechId> {
    if rules.industry && building == BuildingKind::VenetianArsenal {
        return Some(TechId::Metallurgy);
    }
    building_stats(building).requires
}

/// Rule-aware unlock shared by legal production and public research previews.
pub fn item_requires_for_rules(
    rules: crate::experiments::RuleExperiments,
    item: ProductionItem,
) -> Option<TechId> {
    match item {
        ProductionItem::Unit { unit } => unit_requires(rules, unit),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            building_requires(rules, building)
        }
        ProductionItem::Project { .. } | ProductionItem::Improvement { .. } => None,
    }
}

/// Food to grow from population `pop` to the next. The first growth (population 1 to 2) costs
/// `FIRST_GROWTH`: a Settler needs population 2 to be chosen (as in Civ 6), so a new city
/// reaches Settler size in about four turns, keeping the opening near the G8 pacing.
pub fn growth_threshold(pop: i32) -> i32 {
    if pop <= 1 {
        FIRST_GROWTH
    } else {
        GROWTH_BASE + GROWTH_PER_POP * (pop - 1)
    }
}

/// Display names. Kept here so the UI and events agree.
pub fn tech_name(id: TechId) -> &'static str {
    crate::eras::TECHS[id as usize].name
}

/// Rule-aware technology display name: in Industry (Beta), Machine Age `Steel` is displayed as
/// `"Indirect Fire"` because Steel is already a Classical manufactured material.
pub fn tech_name_in(rules: crate::experiments::RuleExperiments, id: TechId) -> &'static str {
    if rules.industry && id == TechId::Steel {
        "Indirect Fire"
    } else {
        tech_name(id)
    }
}

pub fn unit_name(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Scout => "Scout",
        UnitKind::Settler => "Settler",
        UnitKind::Spearman => "Spearman",
        UnitKind::Archer => "Archer",
        UnitKind::Pikeman => "Pikeman",
        UnitKind::Crossbowman => "Crossbowman",
        UnitKind::Musketman => "Musketman",
        UnitKind::HeirToTheThrone => "Heir to the Throne",
        UnitKind::Horseman => "Horseman",
        UnitKind::Knight => "Knight",
        UnitKind::Cavalry => "Cavalry",
        UnitKind::Tank => "Tank",
        UnitKind::AutonomousArmour => "Autonomous Armour",
        UnitKind::Rifleman => "Rifleman",
        UnitKind::Infantry => "Infantry",
        UnitKind::HunterKiller => "Hunter-Killer",
        UnitKind::FieldCannon => "Field Cannon",
        UnitKind::Artillery => "Artillery",
        UnitKind::CombatDrone => "Combat Drone",
        UnitKind::Fighter => "Fighter",
        UnitKind::Bomber => "Bomber",
        UnitKind::StealthFighter => "Stealth Fighter",
        UnitKind::StealthBomber => "Stealth Bomber",
        UnitKind::Phalangite => "Phalangite",
        UnitKind::CompositeArcher => "Composite Archer",
        UnitKind::Cataphract => "Cataphract",
        UnitKind::Arquebusier => "Arquebusier",
        UnitKind::Cuirassier => "Cuirassier",
        UnitKind::TrenchInfantry => "Trench Infantry",
        UnitKind::Howitzer => "Howitzer",
        UnitKind::EarlyTank => "Early Tank",
        UnitKind::Biplane => "Biplane",
        UnitKind::MechanisedInfantry => "Mechanised Infantry",
        UnitKind::MainBattleTank => "Main Battle Tank",
        UnitKind::RocketArtillery => "Rocket Artillery",
        UnitKind::JetFighter => "Jet Fighter",
        UnitKind::JetBomber => "Jet Bomber",
    }
}

/// Display names. Each identifier is the PascalCase of its display name; names used before the
/// 2026-11-22 rename (`Laboratory`, `RelayUplink`, ...) still load through the serde aliases in `types.rs`.
/// Castle and StarFort remain only for rules-52 save decoding.
pub fn building_name(kind: BuildingKind) -> &'static str {
    match kind {
        BuildingKind::RiceStorehouse => "Rice Storehouse",
        BuildingKind::Granary => "Granary",
        BuildingKind::Workshop => "Workshop",
        BuildingKind::Market => "Market",
        BuildingKind::Library => "Library",
        BuildingKind::Walls => "Walls",
        BuildingKind::UpgradeWalls => "Upgrade Walls",
        BuildingKind::MaribDam => "Marib Dam",
        BuildingKind::GreatLibrary => "Library of Alexandria",
        BuildingKind::GrandCanal => "Grand Canal",
        BuildingKind::VenetianArsenal => "Venetian Arsenal",
        BuildingKind::SuezCanal => "Suez Canal",
        BuildingKind::HighlandParkFordPlant => "Highland Park Ford Plant",
        BuildingKind::BletchleyPark => "Bletchley Park",
        BuildingKind::KennedySpaceCenter => "Kennedy Space Center",
        BuildingKind::Fab18 => "Fab 18",
        BuildingKind::Mill => "Mill",
        BuildingKind::Forge => "Forge",
        BuildingKind::Agoge => "Agoge",
        BuildingKind::University => "University",
        BuildingKind::ResearchLab => "Research Lab",
        BuildingKind::Bank => "Bank",
        BuildingKind::Factory => "Factory",
        BuildingKind::Castle => "Castle",
        BuildingKind::StarFort => "Star Fort",
        BuildingKind::YamRelayStation => "Yam Relay Station",
        BuildingKind::ImperialDiwan => "Imperial Diwan",
        BuildingKind::Roadworks => "Roadworks",
        BuildingKind::StockExchange => "Stock Exchange",
        BuildingKind::FertilizerWorks => "Fertilizer Works",
        BuildingKind::HaberBoschPlant => "Haber–Bosch Plant",
        BuildingKind::MunitionsWorks => "Munitions Works",
        BuildingKind::ChipFab => "Chip Fab",
        BuildingKind::Supermarket => "Supermarket",
        BuildingKind::AirDefence => "Air Defence",
        BuildingKind::WallsOfConstantinople => "Walls of Constantinople",
    }
}

/// Replacements retain the base item IDs in orders, buildings and saves. The owner's
/// faction selects the piece; modifiers are applied exactly once, here.
pub const GERMANY_GOLD_PROJECT_PERCENT: i32 = 50;
pub const GERMANY_SCIENCE_PROJECT_PERCENT: i32 = 25;
/// Every other empire's Gold and Science projects (Sam, 2026-11-22: a finished city needs something
/// useful to do, at a much steeper loss than Germany's). Sim arms: `project-gold=N`, `project-science=N`.
pub const PROJECT_GOLD_PERCENT: u16 = 25;
pub const PROJECT_SCIENCE_PERCENT: u16 = 10;
/// Every empire's Food project (Sam, 2026-11-22: a city can run a Science, Gold or Food stream).
/// Germany has no better rate here. Sim arm: `project-food=N`.
pub const PROJECT_FOOD_PERCENT: u16 = 25;

pub fn unit_moves_for(faction: Faction, kind: UnitKind) -> i32 {
    unit_moves_for_rules(FactionRuleSet::EMPTY, faction, kind)
}

/// `unit_moves_for` with the faction rules in `off` switched off (ablation).
pub fn unit_moves_for_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> i32 {
    unit_stats_for_rules(off, faction, kind).moves
}

pub fn unit_stats_for(faction: Faction, kind: UnitKind) -> UnitStats {
    unit_stats_for_rules(FactionRuleSet::EMPTY, faction, kind)
}

/// `unit_stats_for` with the faction rules in `off` switched off (ablation).
pub fn unit_stats_for_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> UnitStats {
    unit_stats_made_by_rules(off, faction, faction, kind)
}

/// `unit_stats_for_rules` for a unit whose owner is of `faction` but which `made_by` made. The
/// unit's own stat line follows `made_by`; faction-wide rules (the Mongol move) follow the owner
/// `faction`.
#[inline]
pub fn unit_stats_made_by_rules(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
) -> UnitStats {
    if off == FactionRuleSet::EMPTY {
        static TABLE: std::sync::LazyLock<[[UnitStats; UnitKind::ALL.len()]; Faction::ALL.len()]> =
            std::sync::LazyLock::new(|| {
                Faction::ALL.map(|made| {
                    UnitKind::ALL.map(|k| {
                        compute_unit_stats_made_by(
                            FactionRuleSet::EMPTY,
                            Faction::Switzerland,
                            made,
                            k,
                        )
                    })
                })
            });
        debug_assert_eq!(
            Faction::ALL[made_by as usize],
            made_by,
            "ALL must follow Faction order"
        );
        debug_assert_eq!(
            UnitKind::ALL[kind as usize],
            kind,
            "ALL must follow UnitKind order"
        );
        let mut s = TABLE[made_by as usize][kind as usize];
        if faction == Faction::Mongols && s.military {
            s.moves += 1;
        }
        return s;
    }
    compute_unit_stats_made_by(off, faction, made_by, kind)
}

fn compute_unit_stats_made_by(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
) -> UnitStats {
    // Faction edges and penalties are design numbers too, so they ride the era curve with the unit.
    let mut s = design_stats(kind);
    match (made_by, kind) {
        (Faction::Byzantium, k)
            if is_veteran_infantry(k) && !off.contains(FactionRule::ByzantiumTagmatic) =>
        {
            s.cost += 10;
            s.strength += 4;
        }
        (Faction::Mongols, KESHIG_KIND) if !off.contains(FactionRule::MongolsKeshig) => {
            // Each turn a Keshig can charge or shoot, never both.
            s.cost = KESHIG_COST;
            s.ranged = KESHIG_RANGED;
            s.range = KESHIG_RANGE;
        }
        (f, k) if is_eagle_warrior_rules(off, f, k) => {
            s.cost += EAGLE_WARRIOR_COST;
            s.strength += EAGLE_WARRIOR_STRENGTH;
        }
        (f, k) if is_peltast_rules(off, f, k) => s.moves = PELTAST_MOVES,
        (f, k) if is_chariot_archer_rules(off, f, k) => s.moves = CHARIOT_ARCHER_MOVES,
        (f, k) if is_war_elephant_rules(off, f, k) => {
            s.strength += WAR_ELEPHANT_STRENGTH;
            s.moves = WAR_ELEPHANT_MOVES;
        }
        (f, k) if is_panzer_rules(off, f, k) => s.moves += PANZER_MOVES,
        _ => {}
    }
    apply_faction_wide_unit_stats(off, faction, &mut s);
    scale_to_era(s)
}

fn apply_faction_wide_unit_stats(off: FactionRuleSet, faction: Faction, stats: &mut UnitStats) {
    if faction == Faction::Mongols && stats.military && !off.contains(FactionRule::MongolsMoves) {
        stats.moves += 1;
    }
}

/// A generic piece under only its owner's faction-wide rules, for the UI comparison line.
pub fn standard_unit_stats_for(faction: Faction, kind: UnitKind) -> UnitStats {
    let mut stats = design_stats(kind);
    apply_faction_wide_unit_stats(FactionRuleSet::EMPTY, faction, &mut stats);
    scale_to_era(stats)
}

pub fn building_stats_for(faction: Faction, kind: BuildingKind) -> BuildingStats {
    building_stats_for_rules(FactionRuleSet::EMPTY, faction, kind)
}

/// `building_stats_for` with the faction rules in `off` switched off (ablation).
pub fn building_stats_for_rules(
    off: FactionRuleSet,
    faction: Faction,
    kind: BuildingKind,
) -> BuildingStats {
    let mut s = building_stats(kind);
    match (faction, kind) {
        (Faction::Switzerland, BuildingKind::Walls) if !off.contains(FactionRule::SwissRedoubt) => {
            s.cost += 20;
            s.city_strength = 15;
        }
        (Faction::Germany, BuildingKind::Forge) => {
            if !off.contains(FactionRule::GermanyRuhrProduction) {
                s.yields.production = 6;
            }
        }
        (Faction::Athens, BuildingKind::Library) if !off.contains(FactionRule::AthensLyceum) => {
            s.cost = 70;
            // Keep the science lead in the base family: a population-gated University
            // should not be the prerequisite for a scientist's useful research window.
            s.yields.science = 5;
        }
        (Faction::Egypt, BuildingKind::Granary)
            if !off.contains(FactionRule::EgyptRoyalGranary) =>
        {
            s.yields.food = 3;
        }
        (Faction::Russia, BuildingKind::Mill) if !off.contains(FactionRule::RussiaZemstvo) => {
            s.yields.food = 4;
            s.yields.production = 1;
        }
        (Faction::Egypt, BuildingKind::Market | BuildingKind::Bank)
            if !off.contains(FactionRule::EgyptNile) =>
        {
            s.yields.gold -= 1;
        }
        (Faction::Athens, BuildingKind::Market)
            if !off.contains(FactionRule::AthensWeakMarkets) =>
        {
            s.yields.gold = 1;
        }
        (Faction::India, BuildingKind::RiceStorehouse) => {
            // Retired Japan building in an old save: its Food bonus does not follow India.
            s.yields = Yields::ZERO;
        }
        (Faction::Inca, BuildingKind::Roadworks) if !off.contains(FactionRule::IncaTambos) => {
            s.cost = TAMBOS_COST;
            s.yields = Yields::new(1, 0, 0, 0);
        }
        _ => {}
    }
    // Mit'a: the Inca use no Gold, so a building they can still build (the Grand Canal) gives its
    // Gold as Food instead. The Gold-only Market line and the Suez Canal stay unavailable to them
    // (`can_build_rules`), and one taken in a captured city still gives them nothing.
    if no_gold_rules(off, faction)
        && s.yields.gold > 0
        && !is_market_line_building(kind)
        && kind != BuildingKind::SuezCanal
    {
        s.yields.food += s.yields.gold;
        s.yields.gold = 0;
    }
    // The Station's price is its own goal cost.
    s
}

/// A Production building is identified by its own stat line, including world wonders.
pub fn is_production_building(kind: BuildingKind) -> bool {
    building_stats(kind).yields.production > 0
}

/// A generic building under only its owner's faction-wide rules, for the UI comparison line.
pub fn standard_building_stats_for(_faction: Faction, kind: BuildingKind) -> BuildingStats {
    building_stats(kind)
}

pub fn terrain_yields(_faction: Faction, terrain: Terrain) -> Yields {
    terrain.yields()
}

pub fn ignores_wounds(faction: Faction, kind: UnitKind) -> bool {
    ignores_wounds_rules(FactionRuleSet::EMPTY, faction, kind)
}

/// `ignores_wounds` with the faction rules in `off` switched off (ablation).
pub fn ignores_wounds_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> bool {
    faction == Faction::Sparta
        && !off.contains(FactionRule::SpartaNoWounds)
        && unit_class(kind) == Some(UnitClass::Melee)
}

pub fn terrain_defense(faction: Faction, terrain: Terrain) -> i32 {
    terrain_defense_rules(FactionRuleSet::EMPTY, faction, terrain)
}

/// `terrain_defense` with the faction rules in `off` switched off (ablation).
pub fn terrain_defense_rules(off: FactionRuleSet, faction: Faction, terrain: Terrain) -> i32 {
    if faction == Faction::Mongols && !off.contains(FactionRule::MongolsNoTerrain) {
        0
    } else {
        terrain.defense_bonus()
    }
}

/// Whether this kind counts toward the empire's unit upkeep and its free allowance: armed
/// military units do; Scouts and civilians (Settlers) never do, in any faction.
pub fn pays_upkeep(kind: UnitKind) -> bool {
    kind != UnitKind::Scout && !is_aircraft(kind) && unit_stats(kind).military
}

pub fn military_upkeep(faction: Faction) -> i32 {
    military_upkeep_rules(FactionRuleSet::EMPTY, faction)
}

/// `military_upkeep` with the faction rules in `off` switched off (ablation).
pub fn military_upkeep_rules(off: FactionRuleSet, faction: Faction) -> i32 {
    if faction == Faction::Switzerland && !off.contains(FactionRule::SwissUnitUpkeep) {
        3
    } else {
        UPKEEP_PER_UNIT
    }
}

/// Total upkeep before technology discounts, after the empire's free unit allowance, with the
/// faction rules in `off` switched off (ablation).
pub fn paid_military_upkeep_rules(off: FactionRuleSet, faction: Faction, paid: i32) -> i32 {
    if no_gold_rules(off, faction) {
        return 0;
    }
    paid * military_upkeep_rules(off, faction)
}

/// `unit_name_for` under the rules in `off` (`RuleExperiments::fighting_rules`): with the new rules
/// for peoples Russia trains the Conscript for the Musketman, and ordinary Cavalry.
pub fn unit_name_rules(off: FactionRuleSet, faction: Faction, kind: UnitKind) -> &'static str {
    if is_conscript_rules(off, faction, kind) {
        "Conscript"
    } else if off.peoples_test() && faction == Faction::Russia {
        unit_name(kind)
    } else {
        unit_name_for(faction, kind)
    }
}

/// The name under the standard rules. Use `unit_name_rules` wherever a game is at hand.
pub fn unit_name_for(faction: Faction, kind: UnitKind) -> &'static str {
    match (faction, kind) {
        (Faction::Byzantium, UnitKind::Pikeman) => "Tagmatic Soldier",
        (Faction::Mongols, KESHIG_KIND) => "Keshig",
        (Faction::Sparta, UnitKind::Spearman) => "Spartan Hoplite",
        (Faction::Aztecs, UnitKind::Spearman) => "Eagle Warrior",
        (Faction::Celts, UnitKind::Phalangite) => "Gaesatae",
        (Faction::Athens, UnitKind::CompositeArcher) => "Peltast",
        (Faction::Rome, UnitKind::Phalangite) => "Legionary",
        (Faction::India, UnitKind::Knight) => "War Elephant",
        (Faction::Switzerland, UnitKind::Pikeman) => "Reisläufer",
        (Faction::Germany, UnitKind::Tank) => "Panzer",
        (Faction::Egypt, UnitKind::Archer) => "Chariot Archer",
        (Faction::Russia, UnitKind::Cavalry) => "Cossack",
        (Faction::Inca, UnitKind::Archer) => "Warak'aq",
        (Faction::Mali, UnitKind::Knight) => "Mandekalu Cavalry",
        _ => unit_name(kind),
    }
}

/// A unit's name for more than one: "Riflemen", "Legionaries", "Cavalry", "Reisläufer". The app's
/// `pluralUnit` follows the same rules, and both are tested on every unit a mission gives.
pub fn plural_unit(name: &str) -> String {
    let unchanged = ["Infantry", "Cavalry", "Artillery", "Armour", "s"];
    if ["Reisläufer", "Gaesatae"].contains(&name) || unchanged.iter().any(|end| name.ends_with(end))
    {
        name.into()
    } else if let Some(stem) = name.strip_suffix("man") {
        format!("{stem}men")
    } else if let Some(stem) = name
        .strip_suffix('y')
        .filter(|stem| !stem.ends_with(['a', 'e', 'i', 'o', 'u']))
    {
        format!("{stem}ies")
    } else {
        format!("{name}s")
    }
}

/// The people whose colour each empire wears, by player id (`colorFactions` in `app/src/theme.ts`): its own, or for a
/// people another empire already plays, the next one nobody plays. The order is that of `FACTION_PALETTE` there.
pub fn colors_worn(factions: &[Faction]) -> Vec<Faction> {
    use Faction::*;
    const PALETTE: [Faction; 14] = [
        Sparta,
        Athens,
        Byzantium,
        Celts,
        Mongols,
        India,
        Aztecs,
        Germany,
        Switzerland,
        Egypt,
        Rome,
        Russia,
        Inca,
        Mali,
    ];
    let mut free = PALETTE.iter().filter(|f| !factions.contains(f));
    (factions.iter().enumerate())
        .map(|(i, f)| {
            if factions[..i].contains(f) {
                *free.next().unwrap_or(f)
            } else {
                *f
            }
        })
        .collect()
}

/// Player-facing names; enum variants and serialized IDs remain stable.
pub fn faction_name(faction: Faction) -> &'static str {
    match faction {
        Faction::Switzerland => "Switzerland",
        Faction::Mongols => "Mongols",
        Faction::Sparta => "Sparta",
        Faction::Germany => "Germany",
        Faction::India => "India",
        Faction::Byzantium => "Byzantium",
        Faction::Celts => "Celts",
        Faction::Athens => "Athens",
        Faction::Aztecs => "Aztecs",
        Faction::Egypt => "Egypt",
        Faction::Rome => "Rome",
        Faction::Russia => "Russia",
        Faction::Inca => "Inca",
        Faction::Mali => "Mali",
    }
}

/// Adjective used when a report names a unit's people.
pub fn faction_adjective(faction: Faction) -> &'static str {
    match faction {
        Faction::Switzerland => "Swiss",
        Faction::Mongols => "Mongol",
        Faction::Sparta => "Spartan",
        Faction::Germany => "German",
        Faction::India => "Indian",
        Faction::Byzantium => "Byzantine",
        Faction::Celts => "Celtic",
        Faction::Egypt => "Egyptian",
        Faction::Athens => "Athenian",
        Faction::Aztecs => "Aztec",
        Faction::Rome => "Roman",
        Faction::Russia => "Russian",
        Faction::Inca => "Inca",
        Faction::Mali => "Malian",
    }
}

/// The reason `available_to_faction` rejects `item` for `faction`, for validation errors and
/// greyed-out text; such items are left out of production choices.
pub const AZTEC_NO_HORSES: &str =
    "The Aztecs cannot train horse-mounted units; Early Tanks, Tanks and later armour are allowed";

pub fn is_horse_mounted(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::Horseman
            | UnitKind::Cataphract
            | UnitKind::Knight
            | UnitKind::Cuirassier
            | UnitKind::Cavalry
    )
}

/// Mechanised armour of the mounted class (Machine Age onward): Early Tank, Tank, Main Battle
/// Tank, and Autonomous Armour. Disjoint from [`is_horse_mounted`].
pub fn is_armour(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::EarlyTank
            | UnitKind::Tank
            | UnitKind::MainBattleTank
            | UnitKind::AutonomousArmour
    )
}

pub fn faction_unavailable_reason(item: ProductionItem, faction: Faction) -> Option<String> {
    if faction == Faction::Rome
        && item
            == (ProductionItem::Unit {
                unit: UnitKind::Settler,
            })
    {
        return Some(
            "Rome cannot train or buy Settlers; full-health melee veterans can found cities".into(),
        );
    }
    if faction == Faction::Aztecs
        && matches!(item, ProductionItem::Unit { unit } if is_horse_mounted(unit))
    {
        return Some(AZTEC_NO_HORSES.into());
    }
    if available_to_faction(faction, item) {
        return None;
    }
    Some(match item {
        ProductionItem::Project {
            project: crate::IndustryProject::Grow,
        } => "Only Egyptian cities can choose Grow".into(),
        ProductionItem::Project {
            project: crate::IndustryProject::Food,
        } => "Egyptian cities use Grow instead".into(),
        ProductionItem::Building { building }
            if faction == Faction::Egypt && is_workshop_line_building(building) =>
        {
            "Workshops, Forges and Factories do nothing for Egypt, which has no Production".into()
        }
        ProductionItem::Project {
            project: crate::IndustryProject::Gold,
        } if faction == Faction::Inca => INCA_NO_GOLD_REASON.into(),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. }
            if faction == Faction::Inca
                && (is_market_line_building(building) || building == BuildingKind::SuezCanal) =>
        {
            INCA_NO_GOLD_REASON.into()
        }
        ProductionItem::Building { building }
            if faction == Faction::Mongols && is_walls_line(building) =>
        {
            MONGOL_WALLS_REASON.into()
        }
        ProductionItem::Building {
            building: BuildingKind::RiceStorehouse,
        } => "No people can build the Rice Storehouse yet".into(),
        ProductionItem::Building {
            building:
                BuildingKind::FertilizerWorks
                | BuildingKind::HaberBoschPlant
                | BuildingKind::MunitionsWorks
                | BuildingKind::ChipFab,
        } => "Requires Strategic Industry (Beta)".into(),
        ProductionItem::Building {
            building: BuildingKind::ImperialDiwan,
        } => "Only India can build the Imperial Diwan".into(),
        ProductionItem::Building {
            building: BuildingKind::YamRelayStation,
        }
        | ProductionItem::Wonder {
            building: BuildingKind::YamRelayStation,
            ..
        } => "Only Mongols can build the Yam Relay Station".into(),
        ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        } => CONSTANTINOPLE_WALLS_REASON.into(),
        ProductionItem::Unit {
            unit: UnitKind::HeirToTheThrone,
        } => "No people trains the Heir to the Throne".into(),
        _ => format!("Does nothing for {}", faction_name(faction)),
    })
}

/// State-aware version of `faction_unavailable_reason` for changing faction rules.
pub fn player_unavailable_reason(
    item: ProductionItem,
    faction: Faction,
    era: u8,
) -> Option<String> {
    player_unavailable_reason_rules(FactionRuleSet::EMPTY, item, faction, era)
}

/// `player_unavailable_reason` with the faction rules in `off` switched off (ablation).
pub fn player_unavailable_reason_rules(
    off: FactionRuleSet,
    item: ProductionItem,
    faction: Faction,
    era: u8,
) -> Option<String> {
    if available_to_player_rules(off, faction, era, item) {
        return None;
    }
    if faction == Faction::Mongols && is_mongol_gated(item) {
        return Some(MONGOL_WALLS_REASON.into());
    }
    faction_unavailable_reason(item, faction)
}

/// `player_unavailable_reason` with full `RuleExperiments` (including `industry` mode).
pub fn player_unavailable_reason_for(
    rules: crate::experiments::RuleExperiments,
    item: ProductionItem,
    faction: Faction,
    era: u8,
) -> Option<String> {
    if available_to_player_for(rules, faction, era, item) {
        return None;
    }
    player_unavailable_reason_rules(rules.faction_rules_off, item, faction, era)
}

pub fn building_name_for(faction: Faction, kind: BuildingKind) -> &'static str {
    match (faction, kind) {
        (Faction::Switzerland, BuildingKind::Walls) => "Alpine Redoubt",
        (Faction::Germany, BuildingKind::Forge) => "Ruhr Foundry",
        (Faction::Athens, BuildingKind::Library) => "Lyceum",
        (Faction::India, BuildingKind::Market) => "Revenue Office",
        (Faction::Egypt, BuildingKind::Granary) => "Royal Granary",
        (Faction::Rome, BuildingKind::Walls) => "Castrum",
        (Faction::Russia, BuildingKind::Mill) => "Zemstvo",
        (Faction::Inca, BuildingKind::Roadworks) => "Tambos",
        (Faction::Mali, BuildingKind::University) => "Sankore Madrasa",
        _ => building_name(kind),
    }
}

pub fn building_predecessor(kind: BuildingKind) -> Option<BuildingKind> {
    match kind {
        BuildingKind::Mill => Some(BuildingKind::Granary),
        BuildingKind::Forge => Some(BuildingKind::Workshop),
        BuildingKind::University => Some(BuildingKind::Library),
        BuildingKind::ResearchLab => Some(BuildingKind::University),
        BuildingKind::Bank => Some(BuildingKind::Market),
        BuildingKind::StockExchange => Some(BuildingKind::Bank),
        BuildingKind::Supermarket => Some(BuildingKind::Mill),
        BuildingKind::Factory => Some(BuildingKind::Forge),
        BuildingKind::Castle => Some(BuildingKind::Walls),
        BuildingKind::StarFort => Some(BuildingKind::Castle),
        _ => None,
    }
}

pub fn building_min_population(kind: BuildingKind) -> i32 {
    match kind {
        BuildingKind::Forge => 4,
        BuildingKind::MunitionsWorks => 4,
        BuildingKind::University => 5,
        BuildingKind::ResearchLab | BuildingKind::StockExchange | BuildingKind::ChipFab => 8,
        BuildingKind::Bank => 5,
        BuildingKind::Factory => 6,
        _ => 0,
    }
}

/// Rule-aware building population gate: in Industry (Beta), `Forge` unlocks at population 3 so
/// Classical Steel manufacturing arrives in time for Siege, Crossbowmen and Knights.
pub fn building_min_population_in(
    rules: crate::experiments::RuleExperiments,
    kind: BuildingKind,
) -> i32 {
    if rules.industry && kind == BuildingKind::Forge {
        3
    } else {
        building_min_population(kind)
    }
}

/// Legacy Walls upgrades used by old fixtures.
pub fn fort_tier<'a>(buildings: impl IntoIterator<Item = &'a BuildingKind> + Clone) -> u8 {
    u8::from(has_building(buildings.clone(), BuildingKind::Castle))
        + u8::from(has_building(buildings, BuildingKind::StarFort))
}

pub fn building_family(mut kind: BuildingKind) -> BuildingKind {
    while let Some(previous) = building_predecessor(kind) {
        kind = previous;
    }
    kind
}

/// A completed higher tier also satisfies requirements for its predecessors.
pub fn building_satisfies(mut built: BuildingKind, required: BuildingKind) -> bool {
    loop {
        if built == required {
            return true;
        }
        match building_predecessor(built) {
            Some(previous) => built = previous,
            None => return false,
        }
    }
}

/// Whether a building is part of the Workshop Production line.
pub fn is_workshop_line_building(building: BuildingKind) -> bool {
    building_satisfies(building, BuildingKind::Workshop)
}

/// Whether a building is part of the Market Gold line.
pub fn is_market_line_building(building: BuildingKind) -> bool {
    building_satisfies(building, BuildingKind::Market)
}

pub fn has_building<'a>(
    buildings: impl IntoIterator<Item = &'a BuildingKind>,
    required: BuildingKind,
) -> bool {
    buildings
        .into_iter()
        .any(|built| building_satisfies(*built, required))
}

/// Additional yields/cost belong to the step; the occupied family retains earlier yields.
pub fn building_family_yields(faction: Faction, kind: BuildingKind) -> Yields {
    building_stats_for(faction, kind).yields
        + building_predecessor(kind).map_or(Yields::ZERO, |p| building_family_yields(faction, p))
}

/// Era names in order (`crate::eras`). The era index in victory points (the era
/// objectives) is **1-based** into this list: 1 Ancient .. 9 Future.
pub const ERA_NAMES: [&str; crate::eras::ERA_COUNT] = crate::eras::ERA_NAMES;

/// Number of eras in the tech tree.
pub fn era_count() -> u8 {
    crate::eras::ERA_COUNT as u8
}

/// A tech's era as a 1-based index into `ERA_NAMES`.
pub fn era_index(tech: TechId) -> u8 {
    crate::eras::era_of_tech(tech) + 1
}

/// The name of era `era` (1-based).
pub fn era_name(era: u8) -> &'static str {
    ERA_NAMES
        .get(usize::from(era).wrapping_sub(1))
        .copied()
        .unwrap_or("Unknown era")
}

/// The name of the era a technology belongs to.
pub fn tech_era(tech: TechId) -> &'static str {
    crate::eras::era_name(crate::eras::era_of_tech(tech))
}

/// Production for the next stackable `UpgradeWalls` fortification (+10% Walls HP, up to
/// `MAX_WALL_UPGRADES`): upgrade `k` (0-indexed) costs `80 * (k + 3)` (240, 320, 400, 480, 560).
pub fn upgrade_walls_cost(upgrades: u8) -> i32 {
    80 * (i32::from(upgrades.min(MAX_WALL_UPGRADES.saturating_sub(1))) + 3)
}

pub fn wall_tier(city: &crate::state::City) -> u8 {
    city.walls_level.max(legacy_wall_tier(&city.buildings))
}

/// Decode the retired Castle and Star Fort building representation in old fixtures.
pub fn legacy_wall_tier<'a>(buildings: impl IntoIterator<Item = &'a BuildingKind> + Clone) -> u8 {
    u8::from(has_building(buildings.clone(), BuildingKind::Walls)) + fort_tier(buildings)
}

/// The siege tier of an empire's Siege units: the highest siege technology it knows. Mathematics
/// covers level I (the old Catapult), Machinery level II (the Trebuchet) and Metallurgy level III
/// (the Bombard). 0: none of them, so Siege cannot be bought and covers nothing.
pub fn siege_tier(techs: &KindSet<TechId>) -> u8 {
    if techs.contains(&TechId::Metallurgy) {
        3
    } else if techs.contains(&TechId::Machinery) {
        2
    } else {
        u8::from(techs.contains(&TechId::Mathematics))
    }
}

/// A Bomber's strength bonus against city health. Each is 84 less the Bomber's strike design
/// number, so a strike on a city is as strong as before the 2026-12-20 change to strikes on units.
pub fn siege_city_bonus(kind: UnitKind) -> i32 {
    let design = match kind {
        UnitKind::Bomber => 23,
        UnitKind::JetBomber => 27,
        UnitKind::StealthBomber => 22,
        _ => 0,
    };
    era_scaled(design, unit_era_tier(kind))
}

/// The nine world wonders, one unlocked in each era, in era order (the roster approved in #499);
/// each empire may complete at most one.
pub const GREAT_WORKS: [BuildingKind; 9] = [
    BuildingKind::MaribDam,
    BuildingKind::GreatLibrary,
    BuildingKind::GrandCanal,
    BuildingKind::VenetianArsenal,
    BuildingKind::SuezCanal,
    BuildingKind::HighlandParkFordPlant,
    BuildingKind::BletchleyPark,
    BuildingKind::KennedySpaceCenter,
    BuildingKind::Fab18,
];

pub fn is_great_work(building: BuildingKind) -> bool {
    GREAT_WORKS.contains(&building)
}
pub fn is_great_work_item(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } if is_great_work(building))
}
pub fn great_work_requirement(building: BuildingKind) -> Option<(BuildingKind, usize)> {
    match building {
        BuildingKind::GreatLibrary => Some((BuildingKind::Library, 1)),
        BuildingKind::SuezCanal => Some((BuildingKind::Bank, 2)),
        BuildingKind::HighlandParkFordPlant => Some((BuildingKind::Factory, 1)),
        _ => None,
    }
}
/// Infantry may defend Sparta homes; the expedition still requires a veteran.
pub fn is_infantry(kind: UnitKind) -> bool {
    unit_class(kind) == Some(UnitClass::Melee)
}

pub fn sparta_home_guard(kind: UnitKind) -> bool {
    is_infantry(kind)
}

/// Faction goals count the full veteran infantry line.
pub fn is_veteran_infantry(kind: UnitKind) -> bool {
    is_infantry(kind) && kind != UnitKind::Spearman
}
