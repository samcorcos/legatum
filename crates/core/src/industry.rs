//! Industry (Beta) (#3333, #3691): opt-in composable industrial material chains.
//!
//! Strictly gated behind `GameSetup::industry` / `RuleExperiments::industry` (default `false`;
//! all new setup/save/view fields are omitted when off).
//!
//! Core mechanics when `industry` is enabled:
//! - Four works cost materials once ([`building_costs`]), then each turn turn three materials, two
//!   of one and one of another, into three goods ([`recipe`]; maintainer, 2026-12-31, #4768):
//!   1. **Forge / Ruhr Foundry**: Iron and Coal into Steel (kept when upgraded to a `Factory`).
//!   2. **Munitions Works**: Niter and Iron into Munitions.
//!   3. **Factory**: Steel and Coal into Machines.
//!   4. **Chip Fab**: Silicon and Machines into Microchips.
//!   - **Haber–Bosch Plant** (`MassMobilisation`, at a working Factory): that city makes Niter from
//!     Coal instead of Steel, for good.
//!   - A works with too little of either stops until there is enough.
//!   - Steam Power and Electricity make Mines dig faster (`resources::faster_digging`).
//! - What each era's units cost, [`unit_amount`] of each good:
//!   - Ancient & Classical units are free; pre-Industrial `Siege` costs Steel.
//!   - Medieval: `Pikeman` free; `Crossbowman` & `Knight` cost Steel.
//!   - Renaissance through Electronic Age: gunpowder infantry and guns cost Munitions, mounted units
//!     through Cavalry cost Steel, armour and aircraft cost Machines.
//!   - Armour through Main Battle Tank, Mechanised Infantry and Hunter-Killers cost Machines.
//!   - Jets, stealth aircraft, Combat Drone, Autonomous Armour and Rocket Artillery cost
//!     Microchips. Rocket Artillery and every bomber also cost Munitions.
//!   - Tanks, motor vehicles and crewed aircraft also cost [`OIL_PER_ENGINE`] Oil.
//!   - Training or buying a Machines unit requires a working `Factory` in that city.
//! - Egypt (`EgyptNile`) may build `Workshop`, `Forge`, `Factory` (and `HighlandParkFordPlant`)
//!   with stripped 0 Production yield for their strategic industrial utility, and does not skip
//!   `BronzeWorking` or `AssemblyLine`.
//! - Contestable road corridors: an idle or project-running working `Factory` city projects its local Production along an unblocked road to
//!   accelerate a connected friendly city building `Workshop`, `Forge`, or `Factory`.

use crate::economy;
use crate::experiments::RuleExperiments;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::resources::{self, Resource};
use crate::roads::{self, RoadLinkStatus};
use crate::state::{City, GameSetup, GameState};
use crate::stockpile;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Industry (Beta) Forge / Ruhr Foundry Production cost (down from 320 so Classical/Medieval
/// Steel arrives on time).
pub const INDUSTRY_FORGE_COST: i32 = 180;

/// What one works uses up and makes in a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub uses: &'static [Cost],
    pub makes: i32,
}

/// The recipe for `made`: a good, or the Niter of a Haber–Bosch Plant. Every works turns three
/// materials into three, two of the first and one of the second.
pub const fn recipe(made: SupplyKind) -> Recipe {
    use SupplyKind as S;
    const fn cost(kind: SupplyKind, amount: i32) -> Cost {
        Cost { kind, amount }
    }
    match made {
        S::Steel => Recipe {
            uses: const { &[cost(S::Iron, 2), cost(S::Coal, 1)] },
            makes: 3,
        },
        S::Munitions => Recipe {
            uses: const { &[cost(S::Niter, 2), cost(S::Iron, 1)] },
            makes: 3,
        },
        S::Machines => Recipe {
            uses: const { &[cost(S::Steel, 2), cost(S::Coal, 1)] },
            makes: 3,
        },
        S::Microchips => Recipe {
            uses: const { &[cost(S::Silicon, 2), cost(S::Machines, 1)] },
            makes: 3,
        },
        S::Niter => Recipe {
            uses: const { &[cost(S::Coal, 2), cost(S::Iron, 1)] },
            makes: 3,
        },
        S::Iron | S::Coal | S::Oil | S::Silicon => Recipe {
            uses: &[],
            makes: 0,
        },
    }
}

/// The Oil a tank, motor vehicle or crewed aircraft costs beside its goods.
pub const OIL_PER_ENGINE: i32 = 10;

/// What a unit, Siege or a building costs of its one resource in the rules without Industry, and
/// what the first units cost with it.
pub const SMALL_COST: i32 = 10;

pub const PLANT: ProductionItem = ProductionItem::Building {
    building: BuildingKind::HaberBoschPlant,
};

/// An amount of one material, paid once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cost {
    pub kind: SupplyKind,
    pub amount: i32,
}

/// One manufactured strategic material in Industry (Beta).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ManufacturedGood {
    Steel,
    Munitions,
    Machines,
    Microchips,
}

impl ManufacturedGood {
    pub const ALL: [ManufacturedGood; 4] = [
        ManufacturedGood::Steel,
        ManufacturedGood::Munitions,
        ManufacturedGood::Machines,
        ManufacturedGood::Microchips,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Steel => "Steel",
            Self::Munitions => "Munitions",
            Self::Machines => "Machines",
            Self::Microchips => "Microchips",
        }
    }
}

/// What is stockpiled: a raw strategic resource or a good made from them. Shown on build, unit, upgrade, and aircraft cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SupplyKind {
    Iron,
    Niter,
    Coal,
    Oil,
    /// Named Lithium in old saves and recorded offers (see `Resource::Silicon`).
    #[serde(alias = "Lithium")]
    Silicon,
    Steel,
    Munitions,
    Machines,
    Microchips,
}

impl SupplyKind {
    pub const ALL: [SupplyKind; 9] = [
        Self::Iron,
        Self::Niter,
        Self::Coal,
        Self::Oil,
        Self::Silicon,
        Self::Steel,
        Self::Munitions,
        Self::Machines,
        Self::Microchips,
    ];

    pub fn from_resource(r: Resource) -> Option<Self> {
        match r {
            Resource::Iron => Some(Self::Iron),
            Resource::Niter => Some(Self::Niter),
            Resource::Coal => Some(Self::Coal),
            Resource::Oil => Some(Self::Oil),
            Resource::Silicon => Some(Self::Silicon),
            _ => None,
        }
    }

    pub fn from_manufactured(m: ManufacturedGood) -> Self {
        match m {
            ManufacturedGood::Steel => Self::Steel,
            ManufacturedGood::Munitions => Self::Munitions,
            ManufacturedGood::Machines => Self::Machines,
            ManufacturedGood::Microchips => Self::Microchips,
        }
    }

    pub fn as_resource(self) -> Option<Resource> {
        match self {
            Self::Iron => Some(Resource::Iron),
            Self::Niter => Some(Resource::Niter),
            Self::Coal => Some(Resource::Coal),
            Self::Oil => Some(Resource::Oil),
            Self::Silicon => Some(Resource::Silicon),
            Self::Steel | Self::Munitions | Self::Machines | Self::Microchips => None,
        }
    }

    pub fn as_manufactured(self) -> Option<ManufacturedGood> {
        match self {
            Self::Steel => Some(ManufacturedGood::Steel),
            Self::Munitions => Some(ManufacturedGood::Munitions),
            Self::Machines => Some(ManufacturedGood::Machines),
            Self::Microchips => Some(ManufacturedGood::Microchips),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Iron => "Iron",
            Self::Niter => "Niter",
            Self::Coal => "Coal",
            Self::Oil => "Oil",
            Self::Silicon => "Silicon",
            Self::Steel => "Steel",
            Self::Munitions => "Munitions",
            Self::Machines => "Machines",
            Self::Microchips => "Microchips",
        }
    }
}

/// Whether a city's Factory Steel is diverted to ammonia synthesis (either converting or built).
pub fn steel_diverted_for(producing: Option<ProductionItem>, has_plant: bool) -> bool {
    producing == Some(PLANT) || has_plant
}

/// Conversion holds the Factory's Steel from the start, but yields Niter only on completion.
pub(crate) fn steel_diverted(city: &City) -> bool {
    steel_diverted_for(
        city.producing,
        city.buildings.has_building(BuildingKind::HaberBoschPlant),
    )
}

/// Refusal wording when a city tries to train or buy Machines units without a working Factory.
pub const NEEDS_WORKING_FACTORY: &str = "Needs a working Factory";

/// Write the Industry (Beta) rule flag into `rules`.
pub fn rules(rules: &mut RuleExperiments) {
    rules.industry = true;
}

/// `setup` with the Industry (Beta) rules written in when `setup.industry` is set; otherwise
/// `setup` unchanged.
pub fn apply(setup: &GameSetup) -> GameSetup {
    let mut setup = setup.clone();
    if setup.industry {
        rules(&mut setup.rule_experiments);
    }
    setup
}

/// Units that cost Steel under `industry` mode.
pub fn unit_steel_need(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::Crossbowman | UnitKind::Knight | UnitKind::Cuirassier | UnitKind::Cavalry
    )
}

/// Whether `item` trains or buys a direct `Steel`-using unit.
pub fn item_steel_need(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if unit_steel_need(unit))
}

/// Units that cost Munitions under `industry` mode.
pub fn unit_munitions_need(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::Musketman
            | UnitKind::Arquebusier
            | UnitKind::FieldCannon
            | UnitKind::Howitzer
            | UnitKind::Artillery
            | UnitKind::Rifleman
            | UnitKind::TrenchInfantry
            | UnitKind::Infantry
            | UnitKind::RocketArtillery
            | UnitKind::Bomber
            | UnitKind::JetBomber
            | UnitKind::StealthBomber
    )
}

/// Whether `item` trains or buys a `Munitions`-using unit.
pub fn item_munitions_need(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if unit_munitions_need(unit))
}

/// Units that cost Machines and need a working `Factory` in the city to train or buy under `industry` mode: tanks through Main Battle Tank, propeller aircraft, Mechanised Infantry and
/// Hunter-Killers.
pub fn unit_machines_need(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::EarlyTank
            | UnitKind::Tank
            | UnitKind::MainBattleTank
            | UnitKind::MechanisedInfantry
            | UnitKind::HunterKiller
            | UnitKind::Biplane
            | UnitKind::Fighter
            | UnitKind::Bomber
    )
}

/// Advanced military units use empire-wide chips, without a local Factory requirement.
pub fn unit_microchips_need(unit: UnitKind) -> bool {
    matches!(
        unit,
        UnitKind::CombatDrone
            | UnitKind::AutonomousArmour
            | UnitKind::RocketArtillery
            | UnitKind::JetFighter
            | UnitKind::JetBomber
            | UnitKind::StealthFighter
            | UnitKind::StealthBomber
    )
}

pub fn item_microchips_need(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if unit_microchips_need(unit))
}

/// Whether `item` trains or buys a `Machines`-using unit.
pub fn item_machines_need(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if unit_machines_need(unit))
}

/// The goods a unit costs, in the order shown on unit cards and checked for upgrades.
pub fn unit_manufactured_needs(unit: UnitKind) -> impl Iterator<Item = ManufacturedGood> {
    [
        unit_steel_need(unit).then_some(ManufacturedGood::Steel),
        unit_machines_need(unit).then_some(ManufacturedGood::Machines),
        unit_microchips_need(unit).then_some(ManufacturedGood::Microchips),
        unit_munitions_need(unit).then_some(ManufacturedGood::Munitions),
    ]
    .into_iter()
    .flatten()
}

/// First material for single-shortage labels and land-unit upgrades.
pub fn unit_manufactured_need(unit: UnitKind) -> Option<ManufacturedGood> {
    unit_manufactured_needs(unit).next()
}

/// How much of each good a unit costs: more for later units (maintainer, 2026-12-31, #4641).
fn unit_amount(unit: UnitKind) -> i32 {
    match crate::data::unit_era_tier(unit) {
        // Ancient to Renaissance.
        0..=3 => SMALL_COST,
        // Industrial and Machine Age.
        4..=5 => 20,
        _ => 30,
    }
}

/// Whether `unit` has an engine that burns Oil: every Machines unit, and the crewed jets.
fn unit_oil_need(unit: UnitKind) -> bool {
    unit_machines_need(unit)
        || matches!(
            unit,
            UnitKind::JetFighter
                | UnitKind::JetBomber
                | UnitKind::StealthFighter
                | UnitKind::StealthBomber
        )
}

fn small(resource: Resource) -> Option<Cost> {
    let kind = SupplyKind::from_resource(resource)?;
    Some(Cost {
        kind,
        amount: SMALL_COST,
    })
}

/// What `unit` costs under `rules`.
pub fn unit_costs(rules: RuleExperiments, unit: UnitKind) -> Vec<Cost> {
    if !rules.industry {
        return resources::unit_need(unit)
            .and_then(small)
            .into_iter()
            .collect();
    }
    let goods = unit_manufactured_needs(unit).map(|good| Cost {
        kind: SupplyKind::from_manufactured(good),
        amount: unit_amount(unit),
    });
    let oil = unit_oil_need(unit).then_some(Cost {
        kind: SupplyKind::Oil,
        amount: OIL_PER_ENGINE,
    });
    goods.chain(oil).collect()
}

/// What `building` costs in Industry.
pub(crate) fn building_costs(building: BuildingKind) -> Vec<Cost> {
    use SupplyKind as S;
    let costs: &[(SupplyKind, i32)] = match building {
        BuildingKind::Forge => &[(S::Iron, 40), (S::Coal, 20)],
        BuildingKind::MunitionsWorks => &[(S::Niter, 40), (S::Iron, 20)],
        BuildingKind::Factory => &[(S::Steel, 50), (S::Coal, 50)],
        BuildingKind::ChipFab => &[(S::Silicon, 50), (S::Machines, 30)],
        BuildingKind::FertilizerWorks => &[(S::Niter, 20), (S::Coal, 10)],
        _ => &[],
    };
    costs
        .iter()
        .map(|&(kind, amount)| Cost { kind, amount })
        .collect()
}

/// What one build or purchase of `item` costs `faction` under `rules` given known `techs`. Each
/// unit it gives costs its own materials (`economy::units_made`).
pub fn item_costs(
    rules: RuleExperiments,
    faction: Faction,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> Vec<Cost> {
    match item {
        ProductionItem::Unit { unit } => {
            let units = crate::economy::units_made(&rules, faction, item);
            let mut costs = unit_costs(rules, unit);
            costs.iter_mut().for_each(|cost| cost.amount *= units);
            costs
        }
        ProductionItem::Building { building } if rules.industry => building_costs(building),
        ProductionItem::Building { building } => {
            resources::building_need_with(rules, techs, building)
                .and_then(small)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// What upgrading from `from` to `to` costs: what the new unit costs beyond the old one.
pub fn upgrade_costs(rules: RuleExperiments, from: UnitKind, to: UnitKind) -> Vec<Cost> {
    let had = unit_costs(rules, from);
    unit_costs(rules, to)
        .into_iter()
        .map(|cost| Cost {
            amount: cost.amount - stockpile::amount_of(&had, cost.kind),
            ..cost
        })
        .filter(|cost| cost.amount > 0)
        .collect()
}

/// What optional pre-Industrial Siege costs under `rules`.
pub fn siege_cost(rules: RuleExperiments) -> Option<Cost> {
    crate::data::SIEGE_USES_IRON.then_some(Cost {
        kind: if rules.industry {
            SupplyKind::Steel
        } else {
            SupplyKind::Iron
        },
        amount: SMALL_COST,
    })
}

/// Buildings eligible to receive Factory-to-Factory road corridor Production support.
pub fn is_corridor_building(building: BuildingKind) -> bool {
    matches!(
        building,
        BuildingKind::Workshop | BuildingKind::Forge | BuildingKind::Factory
    )
}

/// Whether `city` currently operates a working `Forge` tier (including beneath a `Factory`).
pub fn city_has_working_forge(state: &GameState, city: &City) -> bool {
    resources::building_is_working(state, city, BuildingKind::Forge)
}

/// Whether `city` currently operates a working `MunitionsWorks`.
pub fn city_has_working_munitions_works(state: &GameState, city: &City) -> bool {
    city.resistance == 0
        && !crate::limited_wars::is_occupied(state, city)
        && city.buildings.has_building(BuildingKind::MunitionsWorks)
}

pub fn city_has_working_chip_fab(state: &GameState, city: &City) -> bool {
    city.resistance == 0
        && !crate::limited_wars::is_occupied(state, city)
        && city.buildings.has_building(BuildingKind::ChipFab)
}

/// Whether `city` currently operates a working `Factory` (it isn't resisting or occupied in
/// a limited war).
pub fn city_has_working_factory(state: &GameState, city: &City) -> bool {
    resources::building_is_working(state, city, BuildingKind::Factory)
}

/// Refusal when `city` lacks a working `Factory` for training or buying a `Machines` unit in
/// `industry` mode.
pub fn factory_blocker(state: &GameState, city: &City, unit: UnitKind) -> Option<&'static str> {
    if !state.setup.rule_experiments.industry || !unit_machines_need(unit) {
        return None;
    }
    if city_has_working_factory(state, city) {
        None
    } else {
        Some(NEEDS_WORKING_FACTORY)
    }
}

/// One active or interdicted Factory-to-Factory road corridor in `IndustryView`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorridorView {
    pub from: CityId,
    pub to: CityId,
    pub production: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Hex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_at: Option<Hex>,
}

/// The viewer's own works and road corridors (`PlayerView::industry`). What they make is in
/// `PlayerView::stockpiles`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndustryView {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forge_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub munitions_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factory_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chip_fab_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_corridors: Vec<CorridorView>,
}

fn corridor_building_priority(building: BuildingKind) -> u8 {
    match building {
        BuildingKind::Factory => 0,
        BuildingKind::Forge => 1,
        BuildingKind::Workshop => 2,
        _ => 3,
    }
}

/// Compute all active (and interdicted) Factory-to-Factory road corridors for `player` from a
/// single local `yields` snapshot, using true world state (for turn resolution only).
pub fn corridors_for_player(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
) -> Vec<CorridorView> {
    corridors_for_player_with(state, player, yields, |from, to| {
        roads::connected_unblocked(state, player, from, to)
    })
}

/// Fog-of-war-safe variant of [`corridors_for_player`] for `PlayerView` and turn forecasts.
pub fn corridors_for_player_visible(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
    visible: &crate::bitset::BitSet,
) -> Vec<CorridorView> {
    corridors_for_player_with(state, player, yields, |from, to| {
        roads::connected_unblocked_visible(state, player, from, to, visible)
    })
}

fn corridors_for_player_with(
    state: &GameState,
    player: PlayerId,
    yields: &BTreeMap<CityId, Yields>,
    link_fn: impl Fn(Hex, Hex) -> RoadLinkStatus,
) -> Vec<CorridorView> {
    if !state.setup.rule_experiments.industry
        || !state.map.has_roads()
        || !state.player(player).alive
        || state.player(player).tomb_work
    {
        return Vec::new();
    }

    // A corridor lends what a city keeps of its own, and adds to what the capital has received.
    let sent = crate::capital_supply::production(state, player, yields);
    let sent = |id: &CityId| sent.get(id).copied().unwrap_or(0);
    let donors: Vec<(CityId, Hex, i32)> = state
        .cities_of(player)
        .filter_map(|c| {
            let cid = c.id;
            if !city_has_working_factory(state, c)
                || steel_diverted(c)
                || crate::rules::occupation::city_freeze(state, c).is_some()
            {
                return None;
            }
            let eligible_build = matches!(c.producing, None | Some(ProductionItem::Project { .. }));
            if !eligible_build {
                return None;
            }
            let local_prod =
                yields.get(&cid).map_or(0, |y| y.production).max(0) - sent(&cid).max(0);
            (local_prod > 0 && state.map.is_road(c.pos)).then_some((cid, c.pos, local_prod))
        })
        .collect();
    if donors.is_empty() {
        return Vec::new();
    }

    let recipients: Vec<(CityId, Hex, BuildingKind, i32)> = state
        .cities_of(player)
        .filter_map(|c| {
            if c.resistance > 0
                || !state.map.is_road(c.pos)
                || crate::rules::occupation::city_freeze(state, c).is_some()
            {
                return None;
            }
            let item = c.producing?;
            let ProductionItem::Building { building } = item else {
                return None;
            };
            if !is_corridor_building(building) {
                return None;
            }
            if economy::production_blocker(state, c, item, false).is_some() {
                return None;
            }
            let cost = economy::city_production_cost(state, c, item);
            let local_prod = yields.get(&c.id).map_or(0, |y| y.production).max(0) - sent(&c.id);
            let needed = cost.saturating_sub(c.production_stored.saturating_add(local_prod));
            (needed > 0).then_some((c.id, c.pos, building, needed))
        })
        .collect();
    match_corridors(donors, recipients, link_fn)
}

/// Pure Factory-to-Factory road-corridor matcher shared by [`corridors_for_player`],
/// [`corridors_for_player_visible`], and client-side forecasts (`crates/client/src/plan.rs`).
pub fn match_corridors(
    mut donors: Vec<(CityId, Hex, i32)>,
    mut recipients: Vec<(CityId, Hex, BuildingKind, i32)>,
    link_fn: impl Fn(Hex, Hex) -> RoadLinkStatus,
) -> Vec<CorridorView> {
    if donors.is_empty() || recipients.is_empty() {
        return Vec::new();
    }
    donors.sort_by_key(|&(cid, _, prod)| (Reverse(prod), cid));
    recipients.sort_by_key(|&(cid, _, b, _)| (corridor_building_priority(b), cid));

    let mut matched_recipients: BTreeSet<CityId> = BTreeSet::new();
    let mut out = Vec::new();

    for (donor_id, donor_pos, donor_prod) in donors {
        let mut best_connected: Option<(usize, u8, CityId, Vec<Hex>, i32)> = None;
        let mut best_blocked: Option<(i32, u8, CityId, Hex)> = None;

        for &(recip_id, recip_pos, building, needed) in &recipients {
            if recip_id == donor_id || matched_recipients.contains(&recip_id) {
                continue;
            }
            let prio = corridor_building_priority(building);
            match link_fn(donor_pos, recip_pos) {
                RoadLinkStatus::Connected { path } => {
                    let key = (path.len(), prio, recip_id);
                    if best_connected
                        .as_ref()
                        .is_none_or(|(blen, bprio, bid, _, _)| key < (*blen, *bprio, *bid))
                    {
                        best_connected = Some((path.len(), prio, recip_id, path, needed));
                    }
                }
                RoadLinkStatus::Blocked { blockers } => {
                    if let Some(&first_blocker) = blockers.first() {
                        let dist = donor_pos.distance(recip_pos);
                        let key = (dist, prio, recip_id);
                        if best_blocked
                            .as_ref()
                            .is_none_or(|(bdist, bprio, bid, _)| key < (*bdist, *bprio, *bid))
                        {
                            best_blocked = Some((dist, prio, recip_id, first_blocker));
                        }
                    }
                }
                RoadLinkStatus::Disconnected => {}
            }
        }

        if let Some((_, _, recip_id, path, needed)) = best_connected {
            let transfer = donor_prod.min(needed);
            matched_recipients.insert(recip_id);
            out.push(CorridorView {
                from: donor_id,
                to: recip_id,
                production: transfer,
                path,
                blocked_at: None,
            });
        } else if let Some((_, _, recip_id, blocker)) = best_blocked {
            out.push(CorridorView {
                from: donor_id,
                to: recip_id,
                production: 0,
                path: Vec::new(),
                blocked_at: Some(blocker),
            });
        }
    }

    out
}

/// Net per-city Production adjustments from a slice of corridors: `(recipient_bonus, donor_exported)`.
pub fn transfers_from_corridors(
    corridors: &[CorridorView],
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut incoming: BTreeMap<CityId, i32> = BTreeMap::new();
    let mut outgoing: BTreeMap<CityId, i32> = BTreeMap::new();
    for c in corridors {
        if c.blocked_at.is_none() && c.production > 0 {
            *incoming.entry(c.to).or_default() += c.production;
            *outgoing.entry(c.from).or_default() += c.production;
        }
    }
    (incoming, outgoing)
}

/// Net per-city Production adjustments this turn: every active unblocked road corridor, and what
/// Byzantium's cities send to their capital (`capital_supply`).
pub(crate) fn corridor_transfers(
    state: &GameState,
    yields: &BTreeMap<CityId, Yields>,
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut incoming: BTreeMap<CityId, i32> = BTreeMap::new();
    let mut outgoing: BTreeMap<CityId, i32> = BTreeMap::new();
    for p in &state.players {
        if !p.alive {
            continue;
        }
        crate::capital_supply::add(
            &mut outgoing,
            &crate::capital_supply::production(state, p.id, yields),
        );
        let (inc, out) = transfers_from_corridors(&corridors_for_player(state, p.id, yields));
        for (cid, amt) in inc {
            *incoming.entry(cid).or_default() += amt;
        }
        for (cid, amt) in out {
            *outgoing.entry(cid).or_default() += amt;
        }
    }
    (incoming, outgoing)
}

/// What `player`'s cities get and lend by road, as its own view has it.
pub(crate) fn seen_transfers(
    state: &GameState,
    player: PlayerId,
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut roads = if state.setup.rule_experiments.industry {
        let visible = crate::visibility::visible_tiles(state, state.team_of(player));
        transfers_from_corridors(&view_with_vision(state, player, &visible, None).active_corridors)
    } else {
        Default::default()
    };
    crate::capital_supply::add(&mut roads.1, &seen_supply(state, player));
    roads
}

/// The Production `player`'s cities send to their capital (`capital_supply::production`).
pub(crate) fn seen_supply(state: &GameState, player: PlayerId) -> BTreeMap<CityId, i32> {
    if crate::capital_supply::capital(state, player).is_none() {
        return BTreeMap::new();
    }
    crate::capital_supply::production(state, player, &own_yields(state, player, None))
}

fn own_yields(
    state: &GameState,
    player: PlayerId,
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> BTreeMap<CityId, Yields> {
    let owned_wonders;
    let wonders = match wonders {
        Some(w) => w,
        None => {
            owned_wonders = economy::map_wonders(state);
            &owned_wonders
        }
    };
    let denials = economy::denial_sources(state, player);
    let totals = |c| economy::city_totals_with_wonders_and_denials(state, c, wonders, &denials);
    state.cities_of(player).map(|c| (c.id, totals(c))).collect()
}

/// Fog-of-war-safe `IndustryView` reusing precomputed team visibility and map wonders.
pub(crate) fn view_with_vision(
    state: &GameState,
    player: PlayerId,
    visible: &crate::bitset::BitSet,
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> IndustryView {
    let active_corridors = if state.map.has_roads() {
        let yields = own_yields(state, player, wonders);
        corridors_for_player_visible(state, player, &yields, visible)
    } else {
        Vec::new()
    };
    let cities = |works: fn(&GameState, &City) -> bool| -> Vec<CityId> {
        let mut ids: Vec<CityId> = state
            .cities_of(player)
            .filter(|c| works(state, c))
            .map(|c| c.id)
            .collect();
        ids.sort();
        ids
    };
    IndustryView {
        forge_cities: cities(city_has_working_forge),
        munitions_cities: cities(city_has_working_munitions_works),
        factory_cities: cities(city_has_working_factory),
        chip_fab_cities: cities(city_has_working_chip_fab),
        active_corridors,
    }
}
