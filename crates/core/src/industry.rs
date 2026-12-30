//! Industry (Beta) (#3333, #3691): opt-in composable industrial material chains.
//!
//! Strictly gated behind `GameSetup::industry` / `RuleExperiments::industry` (default `false`;
//! all new setup/save/view fields are omitted when off).
//!
//! Core mechanics when `industry` is enabled:
//! - Uneven contested borderland Coal & Oil fields (`resources::placement`).
//! - Building supply simplification: `University`, `Bank`, `StockExchange`, `ResearchLab`, and
//!   `Factory` consume no direct raw strategic supply; `Forge` (`180` Prod, Pop 3) uses `1 Iron`
//!   and supplies `1 Steel`; `FertilizerWorks` uses `1 Niter`.
//! - Four composable manufacturing chains (continuous supply, zero stockpiles):
//!   1. **Forge / Ruhr Foundry** (`IronWorking`): `1 Iron → 1 Steel` (retained when upgraded to
//!      `Factory`).
//!   2. **Munitions Works** (`Gunpowder`, independent): `1 Niter + 1 Coal → 1 Munitions`
//!      on demand (up to 2 per working Munitions Works).
//!   3. **Factory** (`Industrialization`, assembly active from `Combustion`): `1 Steel + 1 Oil → 1
//!      Machines` on demand (1 per working Factory).
//!   4. **Chip Fab**: 1 Machines, 1 Silicon and (until Nuclear Fission) 1 extra Oil supply two chips.
//!   - **Haber–Bosch Plant** (`MassMobilisation`, at a working Factory): permanently diverts that
//!     city's `1 Steel` to `2` domestic `Niter`.
//!   - **Steam Power**: improved Iron deposits supply `+2` extra `Iron` (`+4` for Germany).
//! - Military supply by era:
//!   - Ancient & Classical units are free; pre-Industrial `Siege` uses `1 Steel`.
//!   - Medieval: `Pikeman` free; `Crossbowman` & `Knight` use `1 Steel`.
//!   - Renaissance through World War: gunpowder infantry and guns use `1 Munitions`,
//!     mounted units through Cavalry use `1 Steel`, armour and aircraft use `1 Machines`.
//!   - Armour through Main Battle Tank, Mechanised Infantry and Hunter-Killers use Machines.
//!   - Jets, stealth aircraft, Combat Drone, Autonomous Armour and Rocket Artillery need a Microchip.
//!     Rocket Artillery keeps its Munitions too.
//!   - Every bomber also needs `1 Munitions`. Its two manufactured supplies are allocated independently.
//!   - Training or buying a `Machines` unit requires a working `Factory` in that city.
//! - Egypt (`EgyptNile`) may build `Workshop`, `Forge`, `Factory` (and `HighlandParkFordPlant`)
//!   with stripped 0 Production yield for their strategic industrial utility, and does not skip
//!   `BronzeWorking` or `AssemblyLine`.
//! - Contestable road corridors: an idle or project-running working `Factory` city with genuinely
//!   uncommitted `Steel` capacity projects its local Production along an unblocked road to
//!   accelerate a connected friendly city building `Workshop`, `Forge`, or `Factory`.

use crate::economy::{self, Reason};
use crate::experiments::RuleExperiments;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::resources::{self, Resource, SupplyUser};
use crate::roads::{self, RoadLinkStatus};
use crate::state::{City, GameSetup, GameState};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Industry (Beta) Forge / Ruhr Foundry Production cost (down from 320 so Classical/Medieval
/// Steel arrives on time).
pub const INDUSTRY_FORGE_COST: i32 = 180;

/// Steel output of a working Forge (retained beneath a Factory unless diverted to ammonia).
pub const STEEL_PER_FORGE: i32 = 1;

/// Backwards-compatible alias for Steel per working Forge/Factory tier.
pub const STEEL_PER_FACTORY: i32 = STEEL_PER_FORGE;

/// Munitions output capacity per working Munitions Works.
pub const MUNITIONS_PER_WORKS: i32 = 2;

/// Machines output capacity per working Factory once Combustion is known.
pub const MACHINES_PER_FACTORY: i32 = 1;

/// A Fab draws a whole batch even for a single user.
pub const MICROCHIPS_PER_FAB: i32 = 2;

pub fn chip_batches(chips: i32) -> i32 {
    (chips.max(0) + MICROCHIPS_PER_FAB - 1) / MICROCHIPS_PER_FAB
}

pub fn oil_per_batch(nuclear_fission: bool) -> i32 {
    1 + i32::from(!nuclear_fission)
}

/// Ammonia from one specialized Factory, measured in domestic Niter supply.
pub const NITER_PER_PLANT: i32 = 2;

/// Extra Iron supply per improved Iron deposit once `SteamPower` is known in Industry mode.
pub const STEAM_POWER_IRON_MINE_BONUS: i32 = 2;

pub const PLANT: ProductionItem = ProductionItem::Building {
    building: BuildingKind::HaberBoschPlant,
};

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

/// Unified direct strategic supply kind shown on build, unit, upgrade, and aircraft cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SupplyKind {
    Iron,
    Niter,
    Coal,
    Oil,
    Silicon,
    Steel,
    Munitions,
    Machines,
    Microchips,
}

impl SupplyKind {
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

/// First limiting input behind a manufactured shortage or capacity cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SupplyBottleneck {
    Forge,
    MunitionsWorks,
    Niter,
    Coal,
    Factory,
    Steel,
    Oil,
    ChipFab,
    Silicon,
}

/// One manufactured supply user stored on `Player`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct IndustrySupplyRecord {
    pub user: SupplyUser,
    pub material: ManufacturedGood,
    pub since: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub idle: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottleneck: Option<SupplyBottleneck>,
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

/// Dropping a chip build returns its Steel only when it closes a whole batch.
pub fn releases_steel(item: ProductionItem, chips: i32) -> bool {
    item_steel_need(item)
        || item_machines_need(item)
        || (item_microchips_need(item) && chip_batches(chips) > chip_batches(chips - 1))
}

/// Pure Steel-availability check for starting or buying a Haber–Bosch Plant. Shared by
/// [`plant_check`] and client-side forecasts (`crates/client/src/plan.rs`).
pub fn plant_steel_blocked(
    steel_supply: i32,
    steel_committed: i32,
    already_diverted: bool,
    releases_steel: bool,
) -> bool {
    let released = i32::from(releases_steel);
    let diverted = if already_diverted { 0 } else { STEEL_PER_FORGE };
    steel_supply - diverted < steel_committed - released
}

/// The proposed conversion replaces the current production order.
pub fn plant_blocker(state: &GameState, city: &City) -> Option<&'static str> {
    plant_check(state, city, true)
}

pub(crate) fn plant_check(state: &GameState, city: &City, replacing: bool) -> Option<&'static str> {
    if !city_has_working_factory(state, city) {
        return Some(NEEDS_WORKING_FACTORY);
    }
    let summary = supply_summary(state, city.owner);
    let replacing_steel_user = replacing
        && city.producing.is_some_and(|item| {
            releases_steel(item, summary.microchips_used + summary.microchips_reserved)
        });
    plant_steel_blocked(
        summary.steel_supply,
        summary.steel_committed(),
        steel_diverted(city),
        replacing_steel_user,
    )
    .then_some("This city’s Steel is needed for existing or reserved Steel or Machines users")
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

/// Units that directly require `1 Steel` supply under `industry` mode.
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

/// Units that require `1 Munitions` supply (`1 Niter + 1 Coal` at a Munitions Works) under
/// `industry` mode.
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

/// Units that require `1 Machines` supply (`1 Steel + 1 Oil` at a Factory) and a local working
/// `Factory` to train or buy under `industry` mode: tanks through Main Battle Tank, propeller aircraft, Mechanised Infantry and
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

/// Direct manufactured supplies, in the order shown on unit cards and checked for upgrades.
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

/// All direct strategic supply kinds consumed by `unit` under `rules`.
pub fn unit_supply_kinds(rules: RuleExperiments, unit: UnitKind) -> Vec<SupplyKind> {
    if !rules.industry {
        return resources::unit_need(unit)
            .and_then(SupplyKind::from_resource)
            .into_iter()
            .collect();
    }
    unit_manufactured_needs(unit)
        .map(SupplyKind::from_manufactured)
        .collect()
}

/// All direct strategic supply kinds consumed by `item` under `rules` given known `techs`.
pub fn item_supply_kinds(
    rules: RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> Vec<SupplyKind> {
    match item {
        ProductionItem::Unit { unit } => unit_supply_kinds(rules, unit),
        ProductionItem::Building { building } => {
            resources::building_need_with(rules, techs, building)
                .and_then(SupplyKind::from_resource)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Direct strategic supply kinds newly required when upgrading from `from` to `to`.
pub fn upgrade_supply_needs(
    rules: RuleExperiments,
    from: UnitKind,
    to: UnitKind,
) -> Vec<SupplyKind> {
    let have = unit_supply_kinds(rules, from);
    unit_supply_kinds(rules, to)
        .into_iter()
        .filter(|k| !have.contains(k))
        .collect()
}

/// Direct strategic supply kind required by optional pre-Industrial Siege under `rules`.
pub fn siege_supply_kind(rules: RuleExperiments) -> Option<SupplyKind> {
    if !crate::data::SIEGE_USES_IRON {
        return None;
    }
    Some(if rules.industry {
        SupplyKind::Steel
    } else {
        SupplyKind::Iron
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
        && !crate::provinces::buildings_dormant(state, city)
        && city.buildings.has_building(BuildingKind::MunitionsWorks)
}

pub fn city_has_working_chip_fab(state: &GameState, city: &City) -> bool {
    city.resistance == 0
        && !crate::provinces::buildings_dormant(state, city)
        && city.buildings.has_building(BuildingKind::ChipFab)
}

/// Whether `city` currently operates a working `Factory` (owned, non-resisting, non-dormant,
/// has a Factory, and its underlying Forge tier is supplied with Iron).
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

/// Continuous manufactured supply accounting for one empire.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndustrySupply {
    pub microchips_supply: i32,
    pub microchips_used: i32,
    pub microchips_reserved: i32,
    pub silicon_available: i32,
    pub nuclear_fission: bool,
    pub chip_fab_cities: Vec<CityId>,
    pub steel_supply: i32,
    /// Direct Steel users (Steel units + Siege) plus Machines users drawing Steel.
    pub steel_used: i32,
    pub steel_direct_used: i32,
    pub steel_reserved: i32,
    pub munitions_supply: i32,
    pub munitions_used: i32,
    pub munitions_reserved: i32,
    pub munitions_capacity: i32,
    /// Raw Niter supplied (0 before Gunpowder is known).
    pub niter_supply: i32,
    pub direct_niter_used: i32,
    pub direct_niter_reserved: i32,
    pub niter_for_munitions: i32,
    pub coal_available: i32,
    pub machines_supply: i32,
    pub machines_used: i32,
    pub machines_reserved: i32,
    pub factory_count: i32,
    pub steel_for_machines: i32,
    pub oil_available: i32,
    /// Signed spare capacity for NEW orders/reservations (conservative: counts all direct demand).
    pub munitions_spare_for_new: i32,
    pub machines_spare_for_new: i32,
    pub forge_cities: Vec<CityId>,
    pub munitions_cities: Vec<CityId>,
    pub factory_cities: Vec<CityId>,
}

/// Inputs left after single-unit orders. Only whole batches can be started.
#[derive(Clone, Copy)]
pub struct FabInputs {
    /// A younger, idle Machines user cannot take back a batch that is already running.
    pub covered_chips: i32,
    pub fabs: i32,
    pub silicon: i32,
    pub factories: i32,
    pub steel: i32,
    pub oil: i32,
    pub nuclear: bool,
}

pub fn is_processor(item: ProductionItem) -> bool {
    matches!(
        item,
        ProductionItem::Building {
            building: BuildingKind::MunitionsWorks | BuildingKind::ChipFab
        }
    )
}

/// Existing Works get first call on pairs of inputs, even when their slots are empty.
pub fn works_blocker(niter: i32, coal: i32, capacity: i32) -> Option<&'static str> {
    match (niter <= capacity, coal <= capacity) {
        (true, true) => Some("Needs 1 spare Niter and 1 spare Coal"),
        (true, false) => Some("Needs 1 spare Niter"),
        (false, true) => Some("Needs 1 spare Coal"),
        _ => None,
    }
}

pub(crate) fn processor_blocker(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    except: Option<CityId>,
    supply: Option<&resources::ViewSupply>,
) -> Option<&'static str> {
    let s = supply_summary_with_supply(state, city.owner, except, supply);
    // Construction counts against future capacity, never against current unit supply.
    let pending = state
        .cities_of(city.owner)
        .filter(|c| c.id != city.id && c.producing == Some(item))
        .count() as i32;
    if matches!(
        item,
        ProductionItem::Building {
            building: BuildingKind::MunitionsWorks
        }
    ) {
        works_blocker(
            s.niter_supply - s.direct_niter_used - s.direct_niter_reserved,
            s.coal_available,
            s.munitions_capacity + pending * MUNITIONS_PER_WORKS,
        )
    } else {
        s.fab_inputs(0).new_fab_blocker(pending)
    }
}

impl FabInputs {
    /// Test a whole additional batch without reserving it or displacing a direct user.
    pub fn new_fab_blocker(mut self, pending: i32) -> Option<&'static str> {
        self.fabs += pending;
        if self.silicon <= self.fabs {
            Some("Needs 1 spare Silicon")
        } else if self.factories.min(self.steel) <= self.fabs {
            Some("Needs spare Machines from a working Factory with Steel")
        } else if self.oil < (self.fabs + 1) * oil_per_batch(self.nuclear) {
            Some(if self.nuclear {
                "Needs 1 spare Oil for Machines"
            } else {
                "Needs 2 spare Oil, 1 for Machines and 1 for the Chip Fab"
            })
        } else {
            None
        }
    }

    /// Undo existing batch costs, then protect direct Machines users. These
    /// inputs cover the whole projected chip demand, including existing users.
    fn for_chips(mut self, chips: i32, machines: i32) -> Self {
        let batches = chip_batches(chips);
        let direct = (machines - batches).max(0);
        self.factories -= direct;
        self.steel -= direct;
        self.oil += batches * i32::from(!self.nuclear) - direct;
        self
    }

    /// Explain the limiting input when capacity falls short of total chip demand.
    pub fn shortage_reason(self, needed: i32) -> String {
        let batches = chip_batches(needed);
        let reason = if self.fabs < batches {
            "build a Chip Fab"
        } else if self.silicon < batches {
            "each Chip Fab needs 1 Silicon"
        } else if self.factories < batches {
            "a working Factory must supply Machines"
        } else if self.steel < batches {
            "Machines need Steel from a working Forge"
        } else if self.nuclear {
            "Machines need 1 Oil"
        } else {
            "each batch needs 1 Oil for Machines and 1 extra Oil until Nuclear Fission"
        };
        format!("Needs 1 Microchip: {reason}.")
    }

    pub fn capacity(self) -> i32 {
        let batches = self
            .factories
            .min(self.steel)
            .min(self.oil / oil_per_batch(self.nuclear));
        batches
            .max(chip_batches(self.covered_chips))
            .min(self.fabs)
            .min(self.silicon)
            .max(0)
            * MICROCHIPS_PER_FAB
    }
}

impl IndustrySupply {
    pub fn microchips_spare(&self) -> i32 {
        self.microchips_supply - self.microchips_used - self.microchips_reserved
    }

    fn fab_inputs(&self, release_machines: i32) -> FabInputs {
        FabInputs {
            covered_chips: self.microchips_supply.min(self.microchips_used),
            fabs: self.chip_fab_cities.len() as i32,
            silicon: self.silicon_available,
            factories: self.factory_count,
            steel: self.steel_supply - self.steel_direct_used - self.steel_reserved,
            oil: self.oil_available,
            nuclear: self.nuclear_fission,
        }
        .for_chips(
            self.microchips_used + self.microchips_reserved,
            self.machines_used + self.machines_reserved - release_machines,
        )
    }

    /// Total Steel committed across direct Steel users/builds and Machines users/builds.
    pub fn steel_committed(&self) -> i32 {
        self.steel_direct_used + self.steel_reserved + self.machines_used + self.machines_reserved
    }

    pub fn steel_spare(&self) -> i32 {
        self.steel_supply - self.steel_committed()
    }

    /// Spare Steel genuinely free for road corridors (clamped at 0).
    pub fn steel_corridor_spare(&self) -> i32 {
        self.steel_spare().max(0)
    }

    pub fn munitions_spare(&self) -> i32 {
        self.munitions_spare_for_new
    }

    pub fn machines_spare(&self) -> i32 {
        self.machines_spare_for_new
    }
}

/// Compute continuous manufactured supply for `player`.
pub fn supply_summary(state: &GameState, player: PlayerId) -> IndustrySupply {
    supply_summary_with_raw(
        state,
        player,
        None,
        resources::supplied(state, player, Resource::Niter),
        resources::supplied(state, player, Resource::Coal),
        resources::supplied(state, player, Resource::Oil),
        resources::supplied(state, player, Resource::Silicon),
    )
}

pub(crate) fn supply_summary_with_supply(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    supply: Option<&resources::ViewSupply>,
) -> IndustrySupply {
    let raw = |r: Resource| {
        supply.map_or_else(
            || resources::supplied(state, player, r),
            |s| s.supplied(player, r),
        )
    };
    supply_summary_with_raw(
        state,
        player,
        except,
        raw(Resource::Niter),
        raw(Resource::Coal),
        raw(Resource::Oil),
        raw(Resource::Silicon),
    )
}

pub(crate) fn supply_summary_with_raw(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    niter_supply: i32,
    coal_supply: i32,
    oil_supply: i32,
    silicon_supply: i32,
) -> IndustrySupply {
    let p = state.player(player);
    let mut forge_cities: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| city_has_working_forge(state, c))
        .map(|c| c.id)
        .collect();
    forge_cities.sort();

    let mut munitions_cities: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| city_has_working_munitions_works(state, c))
        .map(|c| c.id)
        .collect();
    munitions_cities.sort();

    let mut factory_cities: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| city_has_working_factory(state, c))
        .map(|c| c.id)
        .collect();
    factory_cities.sort();

    let steel_supply = forge_cities
        .iter()
        .filter(|&&id| {
            let city = &state.cities[&id];
            !steel_diverted(city) || (Some(id) == except && city.producing == Some(PLANT))
        })
        .count() as i32
        * STEEL_PER_FORGE;

    let mut steel_direct_used = 0i32;
    let mut munitions_used = 0i32;
    let mut machines_used = 0i32;
    let mut direct_niter_used = 0i32;

    for c in state.cities_of(player) {
        if !crate::provinces::buildings_dormant(state, c)
            && c.buildings.has_building(BuildingKind::FertilizerWorks)
        {
            direct_niter_used += 1;
        }
    }
    let mut microchips_used = 0;
    let mut count_unit = |kind| {
        steel_direct_used += i32::from(unit_steel_need(kind));
        munitions_used += i32::from(unit_munitions_need(kind));
        microchips_used += i32::from(unit_microchips_need(kind));
        machines_used += i32::from(unit_machines_need(kind));
    };
    for a in &state.aircraft {
        if state.cities.get(&a.city).is_some_and(|c| c.owner == player) {
            count_unit(a.kind);
        }
    }
    let mut siege_used = 0;
    for u in state.units_of(player) {
        count_unit(u.kind);
        siege_used += i32::from(u.siege && crate::data::SIEGE_USES_IRON);
    }
    steel_direct_used += siege_used;

    let mut steel_reserved = 0i32;
    let mut munitions_reserved = 0i32;
    let mut microchips_reserved = 0;
    let mut machines_reserved = 0i32;
    let mut direct_niter_reserved = 0i32;
    for c in state.cities_of(player) {
        if Some(c.id) == except {
            continue;
        }
        let Some(item) = c.producing else {
            continue;
        };
        steel_reserved += i32::from(item_steel_need(item));
        munitions_reserved += i32::from(item_munitions_need(item));
        microchips_reserved += i32::from(item_microchips_need(item));
        machines_reserved += i32::from(item_machines_need(item));
        if matches!(
            item,
            ProductionItem::Building {
                building: BuildingKind::FertilizerWorks
            }
        ) {
            direct_niter_reserved += 1;
        }
    }

    let munitions_capacity = munitions_cities.len() as i32 * MUNITIONS_PER_WORKS;
    let niter_supply_known =
        if resources::known_to(state.setup.rule_experiments, Resource::Niter, &p.techs) {
            niter_supply
        } else {
            0
        };
    let coal_available =
        if resources::known_to(state.setup.rule_experiments, Resource::Coal, &p.techs) {
            coal_supply
        } else {
            0
        };
    // Conservative headroom for NEW builds/orders: subtract ALL direct demand (including idle).
    let niter_new_avail = (niter_supply_known - direct_niter_used - direct_niter_reserved).max(0);
    let munitions_new_cap = munitions_capacity.min(niter_new_avail).min(coal_available);
    let munitions_spare_for_new = munitions_new_cap - munitions_used - munitions_reserved;

    // Actual active coverage (under contested seniority an older Munitions user can be covered
    // while a younger direct Niter user is idle; HUD/events must match real allocations).
    let munitions_covered = (p
        .industry_supply
        .iter()
        .filter(|r| r.material == ManufacturedGood::Munitions && !r.idle)
        .count() as i32)
        .min(munitions_used)
        .min(munitions_capacity)
        .min(niter_supply_known)
        .min(coal_available);
    let direct_niter_idle = p
        .supply
        .iter()
        .filter(|r| r.resource == Resource::Niter && r.idle)
        .count() as i32;
    let direct_niter_covered = (direct_niter_used - direct_niter_idle).max(0);
    let niter_for_munitions =
        (niter_supply_known - direct_niter_covered - direct_niter_reserved).max(munitions_covered);
    let munitions_supply =
        munitions_new_cap.max(munitions_covered + munitions_spare_for_new.max(0));

    let factory_count = factory_cities.len() as i32 * MACHINES_PER_FACTORY;
    let oil_available =
        if resources::known_to(state.setup.rule_experiments, Resource::Oil, &p.techs) {
            oil_supply
        } else {
            0
        };
    let mut chip_fab_cities: Vec<_> = state
        .cities_of(player)
        .filter(|c| city_has_working_chip_fab(state, c))
        .map(|c| c.id)
        .collect();
    chip_fab_cities.sort();
    let nuclear_fission = p.techs.contains(&TechId::NuclearFission);
    let silicon_available =
        if resources::known_to(state.setup.rule_experiments, Resource::Silicon, &p.techs) {
            silicon_supply
        } else {
            0
        };
    let used_batches = chip_batches(microchips_used);
    let batches = chip_batches(microchips_used + microchips_reserved);
    machines_used += used_batches;
    machines_reserved += batches - used_batches;
    // Coverage follows seniority. Spare capacity for new orders also respects
    // younger, idle users and queued builds, which can compete for the same Oil.
    let chip_covered = (p
        .industry_supply
        .iter()
        .filter(|r| r.material == ManufacturedGood::Microchips && !r.idle)
        .count() as i32)
        .min(microchips_used);
    let covered_batches = chip_batches(chip_covered)
        .min(chip_fab_cities.len() as i32)
        .min(silicon_available)
        .min(factory_count)
        .min(steel_supply)
        .min(oil_available / oil_per_batch(nuclear_fission));
    let oil_for_active = oil_available - covered_batches * i32::from(!nuclear_fission);
    let oil_available = oil_available - batches * i32::from(!nuclear_fission);
    let steel_new_avail = (steel_supply - steel_direct_used - steel_reserved).max(0);
    let machines_new_cap = factory_count.min(steel_new_avail).min(oil_available);
    let machines_spare_for_new = machines_new_cap - machines_used - machines_reserved;

    let machines_covered = (covered_batches
        + p.industry_supply
            .iter()
            .filter(|r| r.material == ManufacturedGood::Machines && !r.idle)
            .count() as i32)
        .min(machines_used)
        .min(factory_count)
        .min(steel_supply)
        .min(oil_for_active);
    let steel_direct_idle = p
        .industry_supply
        .iter()
        .filter(|r| r.material == ManufacturedGood::Steel && r.idle)
        .count() as i32;
    let steel_direct_covered = (steel_direct_used - steel_direct_idle).max(0);
    let steel_for_machines =
        (steel_supply - steel_direct_covered - steel_reserved).max(machines_covered);
    let machines_supply = machines_new_cap.max(machines_covered + machines_spare_for_new.max(0));

    let mut summary = IndustrySupply {
        microchips_supply: covered_batches * MICROCHIPS_PER_FAB,
        microchips_used,
        microchips_reserved,
        silicon_available,
        nuclear_fission,
        chip_fab_cities,
        steel_supply,
        steel_used: steel_direct_used + machines_used,
        steel_direct_used,
        steel_reserved,
        munitions_supply,
        munitions_used,
        munitions_reserved,
        munitions_capacity,
        niter_supply: niter_supply_known,
        direct_niter_used,
        direct_niter_reserved,
        niter_for_munitions,
        coal_available,
        machines_supply,
        machines_used,
        machines_reserved,
        factory_count,
        steel_for_machines,
        oil_available,
        munitions_spare_for_new,
        machines_spare_for_new,
        forge_cities,
        munitions_cities,
        factory_cities,
    };
    summary.microchips_supply = summary.fab_inputs(0).capacity();
    summary
}

pub fn microchips_spare(state: &GameState, player: PlayerId, except: Option<CityId>) -> i32 {
    supply_summary_with_supply(state, player, except, None).microchips_spare()
}

pub(crate) fn microchips_shortage<R: Reason>(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    earlier: i32,
    release_machines: i32,
    release_steel: i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let summary = supply_summary_with_supply(state, player, except, supply);
    let mut inputs = summary.fab_inputs(release_machines);
    inputs.steel += release_steel;
    let needed = summary.microchips_used + summary.microchips_reserved + earlier + 1;
    if inputs.capacity() >= needed {
        return None;
    }
    Some(R::word(|| inputs.shortage_reason(needed)))
}

/// Spare `Steel` supply for `player`, returning the reservation held by `except` if replaced.
pub fn steel_spare(state: &GameState, player: PlayerId, except: Option<CityId>) -> i32 {
    supply_summary_with_supply(state, player, except, None).steel_spare()
}

/// Spare `Munitions` supply for `player`, returning the reservation held by `except` if replaced.
pub fn munitions_spare(state: &GameState, player: PlayerId, except: Option<CityId>) -> i32 {
    supply_summary_with_supply(state, player, except, None).munitions_spare()
}

/// Spare `Machines` supply for `player`, returning the reservation held by `except` if replaced.
pub fn machines_spare(state: &GameState, player: PlayerId, except: Option<CityId>) -> i32 {
    supply_summary_with_supply(state, player, except, None).machines_spare()
}

/// Lookup an existing `IndustrySupplyRecord` for `(user, material)`.
pub(crate) fn industry_record(
    player: &crate::state::Player,
    user: SupplyUser,
    material: ManufacturedGood,
) -> Option<&IndustrySupplyRecord> {
    player
        .industry_supply
        .binary_search_by(|r| (r.user, r.material).cmp(&(user, material)))
        .ok()
        .map(|i| &player.industry_supply[i])
}

/// Whether `unit_id` currently holds a covered allocation for `material` (not idle, and empire
/// has at least 1 supply of that material).
pub(crate) fn existing_material_covered(
    state: &GameState,
    player: PlayerId,
    unit_id: UnitId,
    material: ManufacturedGood,
    supply: Option<&resources::ViewSupply>,
) -> bool {
    let p = state.player(player);
    let summary = supply_summary_with_supply(state, player, None, supply);
    let has_supply = match material {
        ManufacturedGood::Microchips => summary.microchips_supply > 0,
        ManufacturedGood::Steel => summary.steel_supply >= 1,
        ManufacturedGood::Munitions => {
            resources::known_to(state.setup.rule_experiments, Resource::Niter, &p.techs)
                && resources::known_to(state.setup.rule_experiments, Resource::Coal, &p.techs)
                && summary.munitions_capacity >= 1
                && summary.coal_available >= 1
                && summary.niter_supply >= 1
        }
        ManufacturedGood::Machines => {
            resources::known_to(state.setup.rule_experiments, Resource::Oil, &p.techs)
                && summary.factory_count >= 1
                && summary.machines_supply >= 1
                && summary.steel_supply >= 1
        }
    };
    if !has_supply {
        return false;
    }
    !industry_record(p, SupplyUser::Unit { unit: unit_id }, material).is_some_and(|r| r.idle)
}

/// Supply refusal when `player` cannot spare `1 + earlier` `Steel` supply.
pub(crate) fn steel_shortage<R: Reason>(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    earlier: i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let p = state.player(player);
    if !resources::known_to(state.setup.rule_experiments, Resource::Iron, &p.techs) {
        return Some(R::word(|| {
            "Needs Steel: Iron Working reveals Iron and unlocks the Forge.".into()
        }));
    }
    let summary = supply_summary_with_supply(state, player, except, supply);
    if summary.steel_spare() - earlier >= 1 {
        return None;
    }
    let forge = crate::data::building_name_for(p.faction, BuildingKind::Forge);
    Some(R::word(|| {
        if summary.steel_supply == 0 {
            format!("Needs 1 Steel: build a working {forge} (1 Iron → 1 Steel).")
        } else {
            format!(
                "No Steel to spare: all {} Steel in use. Build another working {forge}.",
                summary.steel_supply
            )
        }
    }))
}

/// Supply refusal when `player` cannot spare `1 + earlier` `Munitions` supply.
pub(crate) fn munitions_shortage<R: Reason>(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    earlier: i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let p = state.player(player);
    if !resources::known_to(state.setup.rule_experiments, Resource::Niter, &p.techs) {
        return Some(R::word(|| {
            "Needs Munitions: Gunpowder reveals Niter and unlocks the Munitions Works.".into()
        }));
    }
    if !resources::known_to(state.setup.rule_experiments, Resource::Coal, &p.techs) {
        return Some(R::word(|| {
            "Needs Munitions: Machinery reveals Coal on the map.".into()
        }));
    }
    let summary = supply_summary_with_supply(state, player, except, supply);
    if summary.munitions_spare() > earlier {
        return None;
    }
    Some(R::word(|| {
        let niter_avail =
            (summary.niter_supply - summary.direct_niter_used - summary.direct_niter_reserved)
                .max(0);
        let needed = summary.munitions_used + summary.munitions_reserved + earlier + 1;
        if summary.munitions_capacity < needed {
            if summary.munitions_capacity == 0 {
                "Needs 1 Munitions: build a Munitions Works.".into()
            } else {
                "No Munitions to spare: build another Munitions Works.".into()
            }
        } else if niter_avail < needed {
            if let Some(text) =
                resources::undelivered_clause(state, player, Resource::Niter, supply)
            {
                if niter_avail == 0 {
                    format!("Needs 1 Munitions: {text}.")
                } else {
                    format!("No Munitions to spare: {text}.")
                }
            } else if niter_avail == 0 {
                format!(
                    "Needs 1 Munitions: you have no spare Niter. {}",
                    resources::fix_clause(
                        Resource::Niter,
                        resources::domestic_supply(state, player, Resource::Niter) > 0,
                        resources::mine_supply_gain_for(
                            state.setup.rule_experiments,
                            p.faction,
                            &p.techs,
                            Resource::Niter,
                        ),
                    )
                )
            } else {
                format!(
                    "No Munitions to spare: all Niter in use. {}",
                    resources::fix_clause(
                        Resource::Niter,
                        true,
                        resources::mine_supply_gain_for(
                            state.setup.rule_experiments,
                            p.faction,
                            &p.techs,
                            Resource::Niter,
                        ),
                    )
                )
            }
        } else if let Some(text) =
            resources::undelivered_clause(state, player, Resource::Coal, supply)
        {
            if summary.coal_available == 0 {
                format!("Needs 1 Munitions: {text}.")
            } else {
                format!("No Munitions to spare: {text}.")
            }
        } else if summary.coal_available == 0 {
            format!(
                "Needs 1 Munitions: you have no Coal yet. {}",
                resources::fix_clause(
                    Resource::Coal,
                    resources::domestic_supply(state, player, Resource::Coal) > 0,
                    resources::mine_supply_gain_for(
                        state.setup.rule_experiments,
                        p.faction,
                        &p.techs,
                        Resource::Coal,
                    ),
                )
            )
        } else {
            format!(
                "No Munitions to spare: all {} Coal in use. {}",
                summary.coal_available,
                resources::fix_clause(
                    Resource::Coal,
                    true,
                    resources::mine_supply_gain_for(
                        state.setup.rule_experiments,
                        p.faction,
                        &p.techs,
                        Resource::Coal,
                    ),
                )
            )
        }
    }))
}

/// Supply refusal when `player` cannot spare `1 + earlier` `Machines` supply (`release_steel`
/// credits direct Steel atomically released by an upgrading Steel unit such as Cavalry → Early
/// Tank, or dropped Siege).
pub(crate) fn machines_shortage<R: Reason>(
    state: &GameState,
    player: PlayerId,
    except: Option<CityId>,
    earlier: i32,
    release_steel: i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let p = state.player(player);
    if !resources::known_to(state.setup.rule_experiments, Resource::Oil, &p.techs) {
        return Some(R::word(|| {
            "Needs Machines: Combustion reveals Oil on the map.".into()
        }));
    }
    let summary = supply_summary_with_supply(state, player, except, supply);
    let steel_avail = (summary.steel_supply - summary.steel_direct_used - summary.steel_reserved
        + release_steel)
        .max(0);
    let eff_supply = summary
        .factory_count
        .min(steel_avail)
        .min(summary.oil_available);
    let eff_spare = eff_supply - summary.machines_used - summary.machines_reserved;
    if eff_spare - earlier >= 1 {
        return None;
    }
    let forge = crate::data::building_name_for(p.faction, BuildingKind::Forge);
    Some(R::word(|| {
        let needed = summary.machines_used + summary.machines_reserved + earlier + 1;
        if summary.factory_count < needed {
            if summary.factory_count == 0 {
                "Needs 1 Machines: build a working Factory (1 Steel + 1 Oil → 1 Machines).".into()
            } else {
                "No Machines to spare: build another working Factory.".into()
            }
        } else if steel_avail < needed {
            if summary.steel_supply == 0 {
                format!("Needs 1 Machines: build a working {forge} for Steel.")
            } else {
                format!("No Machines to spare: all Steel in use. Build another working {forge}.")
            }
        } else if let Some(text) =
            resources::undelivered_clause(state, player, Resource::Oil, supply)
        {
            if summary.oil_available <= 0 {
                format!("Needs 1 Machines: {text}.")
            } else {
                format!("No Machines to spare: {text}.")
            }
        } else if summary.oil_available <= 0 {
            format!(
                "Needs 1 Machines: you have no Oil yet. {}",
                resources::fix_clause(
                    Resource::Oil,
                    resources::domestic_supply(state, player, Resource::Oil) > 0,
                    resources::mine_supply_gain_for(
                        state.setup.rule_experiments,
                        p.faction,
                        &p.techs,
                        Resource::Oil,
                    ),
                )
            )
        } else {
            format!(
                "No Machines to spare: all {} Oil in use. {}",
                summary.oil_available,
                resources::fix_clause(
                    Resource::Oil,
                    true,
                    resources::mine_supply_gain_for(
                        state.setup.rule_experiments,
                        p.faction,
                        &p.techs,
                        Resource::Oil,
                    ),
                )
            )
        }
    }))
}

/// Refusal when an existing unit (`unit_id`) cannot keep its manufactured supply (`material`) for
/// a same-material upgrade because its current allocation is idle/uncovered.
pub(crate) fn existing_material_blocker(
    state: &GameState,
    player: PlayerId,
    unit_id: UnitId,
    material: ManufacturedGood,
    supply: Option<&resources::ViewSupply>,
) -> Option<String> {
    if existing_material_covered(state, player, unit_id, material, supply) {
        return None;
    }
    let p = state.player(player);
    let rec = industry_record(p, SupplyUser::Unit { unit: unit_id }, material);
    let forge = crate::data::building_name_for(p.faction, BuildingKind::Forge);
    Some(match material {
        ManufacturedGood::Microchips => {
            "Needs 1 Microchip: this unit has no supply from a Chip Fab.".into()
        }
        ManufacturedGood::Steel => {
            format!("Needs 1 Steel: this unit is unsupplied. Build another working {forge}.")
        }
        ManufacturedGood::Munitions => match rec.and_then(|r| r.bottleneck) {
            Some(SupplyBottleneck::MunitionsWorks) => {
                "Needs 1 Munitions: build a Munitions Works.".into()
            }
            Some(SupplyBottleneck::Niter) => {
                if let Some(text) =
                    resources::undelivered_clause(state, player, Resource::Niter, supply)
                {
                    format!("Needs 1 Munitions: {text}.")
                } else {
                    "Needs 1 Munitions: this unit has no Niter.".into()
                }
            }
            Some(SupplyBottleneck::Coal) => {
                if let Some(text) =
                    resources::undelivered_clause(state, player, Resource::Coal, supply)
                {
                    format!("Needs 1 Munitions: {text}.")
                } else {
                    "Needs 1 Munitions: this unit has no Coal.".into()
                }
            }
            _ => "Needs 1 Munitions: this unit is unsupplied.".into(),
        },
        ManufacturedGood::Machines => {
            if !resources::known_to(state.setup.rule_experiments, Resource::Oil, &p.techs) {
                "Needs Machines: Combustion reveals Oil on the map.".into()
            } else {
                match rec.and_then(|r| r.bottleneck) {
                    Some(SupplyBottleneck::Factory) => {
                        "Needs 1 Machines: build a working Factory.".into()
                    }
                    Some(SupplyBottleneck::Steel) => {
                        format!("Needs 1 Machines: build a working {forge} for Steel.")
                    }
                    Some(SupplyBottleneck::Oil) => {
                        if let Some(text) =
                            resources::undelivered_clause(state, player, Resource::Oil, supply)
                        {
                            format!("Needs 1 Machines: {text}.")
                        } else {
                            format!(
                                "Needs 1 Machines: this unit has no Oil. {}",
                                resources::fix_clause(
                                    Resource::Oil,
                                    resources::domestic_supply(state, player, Resource::Oil) > 0,
                                    resources::mine_supply_gain_for(
                                        state.setup.rule_experiments,
                                        p.faction,
                                        &p.techs,
                                        Resource::Oil,
                                    ),
                                )
                            )
                        }
                    }
                    _ => {
                        if let Some(text) =
                            resources::undelivered_clause(state, player, Resource::Oil, supply)
                        {
                            format!("Needs 1 Machines: {text}.")
                        } else {
                            "Needs 1 Machines: this unit is unsupplied.".into()
                        }
                    }
                }
            }
        }
    })
}

/// Unified Industry upgrade supply check handling atomic transitions (`Cavalry → EarlyTank`
/// reusing Steel, `Musketman → Rifleman` reusing Munitions, built-in Siege releasing Steel, and
/// same-material upgrades retaining their covered allocation).
#[allow(clippy::too_many_arguments)]
pub(crate) fn upgrade_supply_check<R: Reason>(
    state: &GameState,
    player: PlayerId,
    unit_id: UnitId,
    from: UnitKind,
    had_siege: bool,
    to: UnitKind,
    earlier: impl Fn(Resource) -> i32,
    supply: Option<&resources::ViewSupply>,
) -> Option<R> {
    let siege_released_steel =
        i32::from(had_siege && crate::data::SIEGE_USES_IRON && crate::data::built_in_siege(to));

    for mat in unit_manufactured_needs(to) {
        if unit_manufactured_needs(from).any(|old| old == mat) {
            if let Some(reason) = existing_material_blocker(state, player, unit_id, mat, supply) {
                return Some(R::word(|| reason));
            }
        } else {
            match mat {
                ManufacturedGood::Microchips => {
                    let release = i32::from(unit_machines_need(from));
                    if let Some(reason) = microchips_shortage::<R>(
                        state,
                        player,
                        None,
                        earlier(Resource::Silicon),
                        release,
                        i32::from(unit_steel_need(from)) + siege_released_steel,
                        supply,
                    ) {
                        return Some(reason);
                    }
                }
                ManufacturedGood::Steel => {
                    // Note: no unit transitions into Steel while already holding Machines or
                    // direct Steel; siege release covers e.g. Cataphract+Siege -> Cavalry.
                    if siege_released_steel == 0 {
                        if let Some(r) = steel_shortage::<R>(
                            state,
                            player,
                            None,
                            earlier(Resource::Iron),
                            supply,
                        ) {
                            return Some(r);
                        }
                    } else {
                        let summary = supply_summary_with_supply(state, player, None, supply);
                        if summary.steel_spare() + siege_released_steel - earlier(Resource::Iron)
                            < 1
                        {
                            return steel_shortage::<R>(
                                state,
                                player,
                                None,
                                earlier(Resource::Iron),
                                supply,
                            );
                        }
                    }
                }
                ManufacturedGood::Munitions => {
                    if let Some(r) = munitions_shortage::<R>(
                        state,
                        player,
                        None,
                        earlier(Resource::Coal),
                        supply,
                    ) {
                        return Some(r);
                    }
                }
                ManufacturedGood::Machines => {
                    let release_steel = i32::from(unit_steel_need(from)) + siege_released_steel;
                    if let Some(r) = machines_shortage::<R>(
                        state,
                        player,
                        None,
                        earlier(Resource::Oil),
                        release_steel,
                        supply,
                    ) {
                        return Some(r);
                    }
                }
            }
        }
    }

    None
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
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

/// Viewer's own Industry (Beta) supply & corridor state (`PlayerView::industry`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndustryView {
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub microchips_supply: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub microchips_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub microchips_reserved: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub silicon_available: i32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub nuclear_fission: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chip_fab_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub microchips_idle: i32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub building_chip_fab: bool,
    pub steel_supply: i32,
    pub steel_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub steel_direct_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub steel_reserved: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub steel_idle: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub munitions_supply: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub munitions_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub munitions_reserved: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub munitions_idle: i32,
    #[serde(default)]
    pub niter_for_munitions: i32,
    #[serde(default)]
    pub coal_available: i32,
    pub machines_supply: i32,
    pub machines_used: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub machines_reserved: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub machines_idle: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub steel_for_machines: i32,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub oil_available: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forge_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub munitions_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factory_cities: Vec<CityId>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub building_forge: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub building_munitions_works: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub building_factory: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_corridors: Vec<CorridorView>,
}

impl IndustryView {
    pub fn covered_chips(&self) -> i32 {
        self.microchips_supply
            .min(self.microchips_used - self.microchips_idle)
    }

    pub fn microchips_spare(&self) -> i32 {
        self.microchips_supply - self.microchips_used - self.microchips_reserved
    }

    pub fn fab_inputs(&self, release_machines: i32) -> FabInputs {
        FabInputs {
            covered_chips: self.covered_chips(),
            fabs: self.chip_fab_cities.len() as i32,
            silicon: self.silicon_available,
            factories: self.factory_cities.len() as i32 * MACHINES_PER_FACTORY,
            steel: self.steel_supply - self.steel_direct_used - self.steel_reserved,
            oil: self.oil_available,
            nuclear: self.nuclear_fission,
        }
        .for_chips(
            self.microchips_used + self.microchips_reserved,
            self.machines_used + self.machines_reserved - release_machines,
        )
    }

    pub fn steel_spare(&self) -> i32 {
        self.steel_supply
            - self.steel_direct_used
            - self.steel_reserved
            - self.machines_used
            - self.machines_reserved
    }

    pub fn munitions_spare(&self) -> i32 {
        self.munitions_supply - self.munitions_used - self.munitions_reserved
    }

    pub fn machines_spare(&self) -> i32 {
        self.machines_supply - self.machines_used - self.machines_reserved
    }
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
    let summary = supply_summary(state, player);
    let max_donors = summary.steel_corridor_spare() as usize;
    if max_donors == 0 {
        return Vec::new();
    }

    let donors: Vec<(CityId, Hex, i32)> = summary
        .factory_cities
        .iter()
        .filter_map(|&cid| {
            let c = state.cities.get(&cid)?;
            if steel_diverted(c) || crate::rules::occupation::city_freeze(state, c).is_some() {
                return None;
            }
            let eligible_build = matches!(c.producing, None | Some(ProductionItem::Project { .. }));
            if !eligible_build {
                return None;
            }
            let local_prod = yields.get(&cid).map_or(0, |y| y.production).max(0);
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
            let local_prod = yields.get(&c.id).map_or(0, |y| y.production).max(0);
            let needed = cost.saturating_sub(c.production_stored.saturating_add(local_prod));
            (needed > 0).then_some((c.id, c.pos, building, needed))
        })
        .collect();
    match_corridors(max_donors, donors, recipients, link_fn)
}

/// Pure Factory-to-Factory road-corridor matcher shared by [`corridors_for_player`],
/// [`corridors_for_player_visible`], and client-side forecasts (`crates/client/src/plan.rs`).
pub fn match_corridors(
    max_donors: usize,
    mut donors: Vec<(CityId, Hex, i32)>,
    mut recipients: Vec<(CityId, Hex, BuildingKind, i32)>,
    link_fn: impl Fn(Hex, Hex) -> RoadLinkStatus,
) -> Vec<CorridorView> {
    if max_donors == 0 || donors.is_empty() || recipients.is_empty() {
        return Vec::new();
    }
    donors.sort_by_key(|&(cid, _, prod)| (Reverse(prod), cid));
    recipients.sort_by_key(|&(cid, _, b, _)| (corridor_building_priority(b), cid));

    let mut matched_recipients: BTreeSet<CityId> = BTreeSet::new();
    let mut active_count = 0usize;
    let mut out = Vec::new();

    for (donor_id, donor_pos, donor_prod) in donors {
        if active_count >= max_donors {
            break;
        }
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
            active_count += 1;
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

/// Net per-city Production adjustments from all active unblocked road corridors this turn.
pub(crate) fn corridor_transfers(
    state: &GameState,
    yields: &BTreeMap<CityId, Yields>,
) -> (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) {
    let mut incoming: BTreeMap<CityId, i32> = BTreeMap::new();
    let mut outgoing: BTreeMap<CityId, i32> = BTreeMap::new();
    if !state.setup.rule_experiments.industry || !state.map.has_roads() {
        return (incoming, outgoing);
    }
    for p in &state.players {
        if !p.alive {
            continue;
        }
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

/// Build the viewer's fog-of-war-safe `IndustryView` for `PlayerView::industry`.
pub fn view(state: &GameState, player: PlayerId) -> IndustryView {
    let visible = crate::visibility::visible_tiles(state, state.team_of(player));
    view_with_vision(state, player, &visible, None)
}

/// Fog-of-war-safe `IndustryView` reusing precomputed team visibility and map wonders.
pub(crate) fn view_with_vision(
    state: &GameState,
    player: PlayerId,
    visible: &crate::bitset::BitSet,
    wonders: Option<&[(usize, crate::wonders::Wonder)]>,
) -> IndustryView {
    let summary = supply_summary_with_raw(
        state,
        player,
        None,
        resources::supply_for(state, player, Resource::Niter, Some(player)),
        resources::supply_for(state, player, Resource::Coal, Some(player)),
        resources::supply_for(state, player, Resource::Oil, Some(player)),
        resources::supply_for(state, player, Resource::Silicon, Some(player)),
    );
    let active_corridors = if state.map.has_roads() && summary.steel_corridor_spare() > 0 {
        let owned_wonders;
        let wonders = match wonders {
            Some(w) => w,
            None => {
                owned_wonders = economy::map_wonders(state);
                &owned_wonders
            }
        };
        let denials = economy::denial_sources(state, player);
        let yields: BTreeMap<CityId, Yields> = state
            .cities_of(player)
            .map(|c| {
                (
                    c.id,
                    economy::city_totals_with_wonders_and_denials(state, c, wonders, &denials),
                )
            })
            .collect();
        corridors_for_player_visible(state, player, &yields, visible)
    } else {
        Vec::new()
    };
    let p = state.player(player);
    let idle_of = |m: ManufacturedGood| -> i32 {
        p.industry_supply
            .iter()
            .filter(|r| r.material == m && r.idle)
            .count() as i32
    };
    let building_kind = |kind: BuildingKind| -> bool {
        state
            .cities_of(player)
            .any(|c| c.producing == Some(ProductionItem::Building { building: kind }))
    };
    IndustryView {
        steel_supply: summary.steel_supply,
        steel_used: summary.steel_used,
        steel_direct_used: summary.steel_direct_used,
        steel_reserved: summary.steel_reserved,
        steel_idle: idle_of(ManufacturedGood::Steel),
        microchips_supply: summary.microchips_supply,
        microchips_used: summary.microchips_used,
        microchips_reserved: summary.microchips_reserved,
        silicon_available: summary.silicon_available,
        nuclear_fission: summary.nuclear_fission,
        chip_fab_cities: summary.chip_fab_cities,
        microchips_idle: idle_of(ManufacturedGood::Microchips),
        building_chip_fab: building_kind(BuildingKind::ChipFab),
        munitions_supply: summary.munitions_supply,
        munitions_used: summary.munitions_used,
        munitions_reserved: summary.munitions_reserved,
        munitions_idle: idle_of(ManufacturedGood::Munitions),
        niter_for_munitions: summary.niter_for_munitions,
        coal_available: summary.coal_available,
        machines_supply: summary.machines_supply,
        machines_used: summary.machines_used,
        machines_reserved: summary.machines_reserved,
        machines_idle: idle_of(ManufacturedGood::Machines),
        steel_for_machines: summary.steel_for_machines,
        oil_available: summary.oil_available,
        forge_cities: summary.forge_cities,
        munitions_cities: summary.munitions_cities,
        factory_cities: summary.factory_cities,
        building_forge: building_kind(BuildingKind::Forge),
        building_munitions_works: building_kind(BuildingKind::MunitionsWorks),
        building_factory: building_kind(BuildingKind::Factory),
        active_corridors,
    }
}
