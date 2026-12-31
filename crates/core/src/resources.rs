//! Map resources (G11) and what deposits pay (user, 2026-10-19: resources are a core reason for war).
//!
//! Wheat, Cattle, Stone and Copper are *bonus* resources (always visible, a tile bonus once improved).
//! Strategic resources begin in the Classical era (`ERA_RESOURCES`): Iron (Classical and Medieval),
//! Niter, Coal, Oil (Machine Age, World War and Modern) and Silicon, each hidden until its owner knows its revealing technology.
//!
//! **Stockpiles** (maintainer, 2026-12-30, #4200). Each known strategic deposit inside an empire's
//! borders pays `SUPPLY_PER_DEPOSIT` of its resource a turn, plus `SUPPLY_PER_MINE` with a Mine on
//! it. What things cost (`unit_need`, `building_need`) and how it is saved, spent and traded are in
//! `stockpile`.
//!
//! Placement (`placement`) is a separate, seeded mapgen layer run after starts are chosen.

use crate::data;
use crate::events::Event;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::state::{City, GameState, Player, Tile, Unit};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod placement;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Resource {
    Wheat,
    Cattle,
    Stone,
    Copper,
    Fish,
    Iron,
    Coal,
    Niter,
    Oil,
    #[serde(alias = "Lithium")]
    Silicon,
}

impl Resource {
    pub const ALL: [Resource; 10] = [
        Resource::Wheat,
        Resource::Cattle,
        Resource::Stone,
        Resource::Copper,
        Resource::Fish,
        Resource::Iron,
        Resource::Niter,
        Resource::Coal,
        Resource::Oil,
        Resource::Silicon,
    ];
    /// In era order (`ERA_RESOURCES`).
    pub const STRATEGIC: [Resource; 5] = [
        Resource::Iron,
        Resource::Niter,
        Resource::Coal,
        Resource::Oil,
        Resource::Silicon,
    ];
}

/// Each era's resource, by 0-based era (`eras::current_era`): none in Ancient, Classical and
/// Medieval Iron, Renaissance Niter, Industrial Coal, Machine Age, World War and Modern Oil
/// (user, 2026-11-14: "it's ok if oil covers 2 eras"; the Modern era, added the same day as a
/// placeholder, makes it three), Future Silicon.
pub const ERA_RESOURCES: [Option<Resource>; crate::eras::ERA_COUNT] = [
    None,
    Some(Resource::Iron),
    Some(Resource::Iron),
    Some(Resource::Niter),
    Some(Resource::Coal),
    Some(Resource::Oil),
    Some(Resource::Oil),
    Some(Resource::Oil),
    Some(Resource::Silicon),
];

/// The resource of a 0-based era.
pub fn era_resource(era: u8) -> Option<Resource> {
    ERA_RESOURCES[usize::from(era).min(ERA_RESOURCES.len() - 1)]
}

/// Building tiers that can cost a resource, including Industry-only Fertilizer Works.
/// Food buildings (Mill, Supermarket) and Air Defence never do.
pub const SUPPLY_TIERS: [BuildingKind; 7] = [
    BuildingKind::Forge,
    BuildingKind::University,
    BuildingKind::Bank,
    BuildingKind::Factory,
    BuildingKind::FertilizerWorks,
    BuildingKind::StockExchange,
    BuildingKind::ResearchLab,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResourceClass {
    Bonus,
    Strategic,
}

pub struct ResourceStats {
    pub class: ResourceClass,
    /// Terrain the resource is placed on (the guaranteed Iron may fall back to other land).
    pub terrains: &'static [Terrain],
    /// Added to the tile's yields when a citizen works it and its owner knows the resource.
    pub bonus: Yields,
    /// Strategic resources are hidden (no yield, no supply) until this is known.
    pub revealed_by: Option<TechId>,
}

pub fn stats(resource: Resource) -> ResourceStats {
    use Terrain::*;
    let (class, terrains, bonus, revealed_by): (_, &'static [Terrain], _, _) = match resource {
        Resource::Wheat => (
            ResourceClass::Bonus,
            &[Plains, Grassland],
            Yields::new(2, 0, 0, 0),
            None,
        ),
        Resource::Cattle => (
            ResourceClass::Bonus,
            &[Grassland],
            Yields::new(2, 0, 0, 0),
            None,
        ),
        Resource::Stone => (
            ResourceClass::Bonus,
            &[Grassland, Plains, Hills],
            Yields::new(0, 2, 0, 0),
            None,
        ),
        // Copper keeps its tile yield and remains visible from the start, but supplies nothing.
        Resource::Copper => (
            ResourceClass::Bonus,
            &[Hills],
            Yields::new(0, 0, 2, 0),
            None,
        ),
        Resource::Fish => (
            ResourceClass::Bonus,
            &[Coast],
            Yields::new(2, 0, 0, 0),
            None,
        ),
        Resource::Iron => (
            ResourceClass::Strategic,
            &[Hills, Tundra],
            Yields::new(0, 1, 0, 0),
            Some(TechId::IronWorking),
        ),
        Resource::Niter => (
            ResourceClass::Strategic,
            &[Plains, Desert, Grassland],
            Yields::new(1, 1, 0, 0),
            Some(TechId::Gunpowder),
        ),
        Resource::Coal => (
            ResourceClass::Strategic,
            &[Hills, Forest],
            Yields::new(0, 2, 0, 0),
            Some(TechId::Industrialization),
        ),
        Resource::Oil => (
            ResourceClass::Strategic,
            &[Desert, Tundra, Plains],
            Yields::new(0, 1, 1, 0),
            Some(TechId::Combustion),
        ),
        Resource::Silicon => (
            ResourceClass::Strategic,
            &[Desert, Hills],
            Yields::new(0, 1, 0, 1),
            Some(TechId::AutonomousSystems),
        ),
    };
    ResourceStats {
        class,
        terrains,
        bonus,
        revealed_by,
    }
}

pub fn name(resource: Resource) -> &'static str {
    match resource {
        Resource::Wheat => "Wheat",
        Resource::Cattle => "Cattle",
        Resource::Stone => "Stone",
        Resource::Copper => "Copper",
        Resource::Fish => "Fish",
        Resource::Iron => "Iron",
        Resource::Coal => "Coal",
        Resource::Niter => "Niter",
        Resource::Oil => "Oil",
        Resource::Silicon => "Silicon",
    }
}

pub fn is_strategic(resource: Resource) -> bool {
    stats(resource).class == ResourceClass::Strategic
}

/// What a known strategic deposit inside your borders pays a turn.
pub const SUPPLY_PER_DEPOSIT: i32 = 2;
/// Extra supply from a Mine on the deposit (or a city built on it).
pub const SUPPLY_PER_MINE: i32 = 1;
/// Settle scoring: each known strategic deposit within the work radius is worth this much.
pub const STRATEGIC_SITE_VALUE: i32 = 12;
/// Border growth leans toward known strategic deposits, as Civ's does toward resources:
/// the deposit tile scores this much extra...
pub const BORDER_PULL_DEPOSIT: i32 = 3;
/// ...and an unowned tile next to an unclaimed known deposit in the city's reach this much.
pub const BORDER_PULL_NEXT: i32 = 2;

/// The technology that reveals the resource under this game's rules. Industry (Beta) reveals
/// Coal with Machinery and Silicon with Semiconductors, before any unit that uses it (#3784).
pub fn revealed_by(
    rules: crate::experiments::RuleExperiments,
    resource: Resource,
) -> Option<TechId> {
    match resource {
        Resource::Coal if rules.industry => Some(TechId::Machinery),
        Resource::Silicon if rules.industry => Some(TechId::Semiconductors),
        _ => stats(resource).revealed_by,
    }
}

/// Whether an owner with these techs knows the resource (bonus resources are always known).
pub fn known(
    rules: crate::experiments::RuleExperiments,
    resource: Resource,
    knows: impl Fn(TechId) -> bool,
) -> bool {
    revealed_by(rules, resource).is_none_or(knows)
}

pub fn known_to(
    rules: crate::experiments::RuleExperiments,
    resource: Resource,
    techs: &KindSet<TechId>,
) -> bool {
    known(rules, resource, |t| techs.contains(&t))
}

/// The resource part of a tile's yield for an owner with this knowledge.
pub fn tile_bonus(
    rules: crate::experiments::RuleExperiments,
    resource: Option<Resource>,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    match resource {
        Some(r) if known(rules, r, knows) => stats(r).bonus,
        _ => Yields::ZERO,
    }
}

/// Extra Food a passable land tile gains from bordering a river.
pub fn tile_river_yields(tile: &Tile) -> Yields {
    if tile.has_river() && tile.terrain.is_land() && tile.terrain.move_cost().is_some() {
        Yields::new(crate::rivers::RIVER_TILE_FOOD, 0, 0, 0)
    } else {
        Yields::ZERO
    }
}

/// What a worked tile yields: terrain (faction-adjusted), river bonus, plus its improvement
/// (resource or non-resource terrain), which counts only once the tile is improved
/// (`improvements::tile_improvement_yields`).
pub fn tile_yields(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tile: &Tile,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if tile.landmark.is_some() {
        return Yields::ZERO;
    }
    data::terrain_yields(faction, tile.terrain)
        + tile_river_yields(tile)
        + crate::improvements::tile_improvement_yields(rules, tile, false, knows)
}

/// What a tile would yield with its known resource improved: the land's worth when choosing which
/// tiles to claim or keep, before anyone has built on it.
pub fn tile_potential_yields(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    tile: &Tile,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if tile.landmark.is_some() {
        return Yields::ZERO;
    }
    data::terrain_yields(faction, tile.terrain)
        + tile_river_yields(tile)
        + tile.resource.map_or(Yields::ZERO, |r| {
            crate::improvements::resource_yields(rules, r, knows)
        })
}

/// Extra border-growth score for `h` claimed by a city at `city_pos` (see `BORDER_PULL_*`).
pub fn border_pull(state: &GameState, owner: PlayerId, city_pos: Hex, h: Hex) -> i32 {
    let techs = &state.player(owner).techs;
    let deposit = |x: Hex| {
        state.map.get(x).is_some_and(|t| {
            t.owner.is_none()
                && t.resource.is_some_and(|r| {
                    is_strategic(r) && known_to(state.setup.rule_experiments, r, techs)
                })
        })
    };
    if deposit(h) {
        BORDER_PULL_DEPOSIT
    } else if h
        .neighbors()
        .into_iter()
        .any(|n| n.distance(city_pos) <= crate::data::CITY_WORK_RADIUS && deposit(n))
    {
        BORDER_PULL_NEXT
    } else {
        0
    }
}

/// Whether an enemy military unit (at-War rival or Barbarian) or a Barbarian camp occupies `at`,
/// denying `owner` tile yields and strategic supply from that non-city-centre tile.
pub fn tile_occupied_by_enemy(state: &GameState, owner: PlayerId, at: Hex) -> bool {
    occupied_by_enemy(state, state.diplomacy.as_ref(), owner, at)
}

/// [`tile_occupied_by_enemy`] under the treaties `d`, which a turn takes out of the state while it
/// resolves them.
fn occupied_by_enemy(
    state: &GameState,
    d: Option<&crate::diplomacy::DiplomacyState>,
    owner: PlayerId,
    at: Hex,
) -> bool {
    if state
        .cities
        .values()
        .any(|c| c.owner == owner && c.pos == at)
    {
        return false;
    }
    if state
        .barbarians
        .as_ref()
        .is_some_and(|b| b.camps.iter().any(|c| c.pos == at))
    {
        return true;
    }
    state.units.values().any(|u| {
        u.pos == at
            && (u.owner.is_barbarian()
                || (crate::rules::is_military(u.kind) && state.at_war_under(d, owner, u.owner)))
    })
}

/// Strategic deposits this empire supplies from: known deposits on tiles it owns (worked or not).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deposit {
    pub resource: Resource,
    pub at: Hex,
    pub city: Option<CityId>,
    /// A working Mine on the deposit (or a city built on it) adds `SUPPLY_PER_MINE` (false while pillaged).
    pub mined: bool,
    /// The improvement on this deposit is pillaged (needs repair for the bonus supply).
    pub pillaged: bool,
    /// An enemy military unit (or Barbarian camp) sits on this deposit, cutting its supply to 0.
    pub blocked: bool,
    /// This deposit belongs to an occupied city (Limited wars), cutting its supply to 0.
    pub unguarded_outpost: bool,
}

impl Deposit {
    pub fn supply(&self) -> i32 {
        if self.blocked || self.unguarded_outpost {
            0
        } else {
            SUPPLY_PER_DEPOSIT + if self.mined { SUPPLY_PER_MINE } else { 0 }
        }
    }
}

/// Supply from one deposit after the owner's faction rules are applied.
pub fn deposit_supply(
    faction: Faction,
    off: crate::experiments::FactionRuleSet,
    mined: bool,
) -> i32 {
    let base = SUPPLY_PER_DEPOSIT + if mined { SUPPLY_PER_MINE } else { 0 };
    if faction == Faction::Germany
        && !off.contains(crate::experiments::FactionRule::GermanyDoubleSupply)
    {
        2 * base
    } else {
        base
    }
}

/// Rule- and tech-aware supply from one deposit: in Industry (Beta), `SteamPower` adds
/// `STEAM_POWER_IRON_MINE_BONUS` (`+2`) Iron supply per improved Iron deposit (doubled for
/// Germany alongside base deposit supply).
pub fn deposit_supply_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    techs: &KindSet<TechId>,
    resource: Resource,
    mined: bool,
) -> i32 {
    let steam_bonus = if rules.industry
        && resource == Resource::Iron
        && mined
        && techs.contains(&TechId::SteamPower)
    {
        crate::industry::STEAM_POWER_IRON_MINE_BONUS
    } else {
        0
    };
    let base = SUPPLY_PER_DEPOSIT
        + if mined {
            SUPPLY_PER_MINE + steam_bonus
        } else {
            0
        };
    if faction == Faction::Germany
        && !rules
            .faction_rules_off
            .contains(crate::experiments::FactionRule::GermanyDoubleSupply)
    {
        2 * base
    } else {
        base
    }
}

pub fn mine_supply_gain(faction: Faction, off: crate::experiments::FactionRuleSet) -> i32 {
    deposit_supply(faction, off, true) - deposit_supply(faction, off, false)
}

pub fn mine_supply_gain_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    techs: &KindSet<TechId>,
    resource: Resource,
) -> i32 {
    deposit_supply_for(rules, faction, techs, resource, true)
        - deposit_supply_for(rules, faction, techs, resource, false)
}

pub fn deposits(state: &GameState, p: PlayerId) -> Vec<Deposit> {
    deposits_under(state, state.diplomacy.as_ref(), p)
}

/// [`deposits`] under the treaties `d` ([`occupied_by_enemy`]).
pub(crate) fn deposits_under(
    state: &GameState,
    d: Option<&crate::diplomacy::DiplomacyState>,
    p: PlayerId,
) -> Vec<Deposit> {
    let player = state.player(p);
    state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let r = t.resource.filter(|r| is_strategic(*r))?;
            (t.owner == Some(p) && known_to(state.setup.rule_experiments, r, &player.techs)).then(
                || {
                    let at = state.map.hex_at(i);
                    let centre = t
                        .city
                        .and_then(|c| state.cities.get(&c))
                        .is_some_and(|c| c.pos == at);
                    let blocked = !centre && occupied_by_enemy(state, d, p, at);
                    let unguarded_outpost = crate::limited_wars::deposit_suppressed(state, t.city);
                    let res_imp = crate::improvements::has_resource_improvement(t, r);
                    Deposit {
                        resource: r,
                        at,
                        city: t.city,
                        mined: (res_imp && !t.pillaged) || centre,
                        pillaged: !centre && res_imp && t.pillaged,
                        blocked,
                        unguarded_outpost,
                    }
                },
            )
        })
        .collect()
}

/// Niter a turn from the empire's Haber–Bosch Plants.
pub(crate) fn plant_supply(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    if resource != Resource::Niter || !state.setup.rule_experiments.industry {
        return 0;
    }
    state
        .cities_of(p)
        .filter(|c| {
            c.buildings.has_building(BuildingKind::HaberBoschPlant)
                && building_is_working(state, c, BuildingKind::Factory)
        })
        .count() as i32
        * crate::industry::NITER_PER_PLANT
}

/// What `deposit` pays its owner a turn, with the reason ("Iron near Lugano, with a Mine").
pub(crate) fn deposit_row(state: &GameState, p: PlayerId, deposit: &Deposit) -> (String, i32) {
    let resource = deposit.resource;
    let place = format!("{} near {}", name(resource), city_name(state, deposit.city));
    if deposit.blocked {
        return (format!("{place} (enemy on tile)"), 0);
    }
    if deposit.unguarded_outpost {
        return (format!("{place} (occupied city)"), 0);
    }
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let improvement = || with_article_name(improvement_name(resource));
    let suffix = if deposit.pillaged {
        format!(" ({} pillaged)", improvement_name(resource))
    } else if !deposit.mined {
        String::new()
    } else if rules.industry
        && resource == Resource::Iron
        && player.techs.contains(&TechId::SteamPower)
    {
        format!(", with {} (Steam Power)", improvement())
    } else {
        format!(", with {}", improvement())
    };
    (
        format!("{place}{suffix}"),
        deposit_supply_for(
            rules,
            player.faction,
            &player.techs,
            resource,
            deposit.mined,
        ),
    )
}

/// The deposits of `resource` as their owner sees them.
pub(crate) fn deposit_views(
    state: &GameState,
    p: PlayerId,
    deposits: &[Deposit],
    resource: Resource,
) -> Vec<DepositView> {
    deposits
        .iter()
        .filter(|d| d.resource == resource)
        .map(|d| DepositView {
            hex: d.at,
            city: d.city,
            mined: d.mined,
            pillaged: d.pillaged,
            blocked: d.blocked,
            unguarded_outpost: d.unguarded_outpost,
            supply: deposit_row(state, p, d).1,
        })
        .collect()
}

/// The building tier's own need, its era's resource (`SUPPLY_TIERS`): Forge and
/// University Iron, Bank Niter, Factory Coal, Stock Exchange and Research Lab Oil.
/// Each tier costs only its own. Walls, food buildings, Air Defence, Roadworks, Great Works and faction landmarks need nothing.
pub fn building_need(building: BuildingKind) -> Option<Resource> {
    if building != BuildingKind::FertilizerWorks && SUPPLY_TIERS.contains(&building) {
        era_resource(
            data::building_stats(building)
                .requires
                .map_or(crate::eras::FIRST_ERA, crate::eras::era_of_tech),
        )
    } else {
        None
    }
}

/// Whether Fusion Power waives a building tier's own Coal or Oil cost.
pub fn fusion_waives(building: BuildingKind) -> bool {
    matches!(
        building,
        BuildingKind::Factory | BuildingKind::StockExchange | BuildingKind::ResearchLab
    )
}

/// Rule-aware building strategic resource cost given only `rules` and whether `FusionPower` is
/// known (shared by core and `PlayerView`-based AI callers so the costs have one
/// canonical source).
pub fn building_need_with_techs(
    rules: crate::experiments::RuleExperiments,
    has_fusion: bool,
    building: BuildingKind,
) -> Option<Resource> {
    if !rules.industry {
        return if has_fusion && fusion_waives(building) {
            None
        } else {
            building_need(building)
        };
    }
    match building {
        BuildingKind::Forge => Some(Resource::Iron),
        BuildingKind::FertilizerWorks => Some(Resource::Niter),
        _ => None,
    }
}

/// Rule-aware building strategic resource cost given `rules` and `techs` (shared by
/// [`building_need_in`] and client-side projections).
pub fn building_need_with(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    building: BuildingKind,
) -> Option<Resource> {
    building_need_with_techs(rules, techs.contains(&TechId::FusionPower), building)
}

pub fn building_need_for(player: &Player, building: BuildingKind) -> Option<Resource> {
    building_need_with(Default::default(), &player.techs, building)
}

/// The strategic resource a building costs. With `industry` on, only a Forge (Iron) and a
/// Fertilizer Works (Niter) cost one.
pub fn building_need_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    building: BuildingKind,
) -> Option<Resource> {
    building_need_with(rules, &player.techs, building)
}

/// Rule-aware primary strategic resource cost for `item` given `rules` and `techs` (shared by
/// [`item_need_in`] and client-side projections).
pub fn item_need_with(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> Option<Resource> {
    match item {
        ProductionItem::Building { building } => building_need_with(rules, techs, building),
        ProductionItem::Unit { unit } => unit_need_in(rules, unit),
        _ => None,
    }
}

pub fn item_need_for(player: &Player, item: ProductionItem) -> Option<Resource> {
    item_need_with(Default::default(), &player.techs, item)
}

/// Rule-aware primary strategic resource cost for `item`.
pub fn item_need_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    item: ProductionItem,
) -> Option<Resource> {
    item_need_with(rules, &player.techs, item)
}

/// The resource Siege costs (`data::SIEGE_USES_IRON`), or none.
pub fn siege_need() -> Option<Resource> {
    data::SIEGE_USES_IRON.then_some(Resource::Iron)
}

/// Rule-aware raw strategic resource Siege costs: `Iron` in Standard,
/// `None` in Industry (Beta) where pre-Industrial Siege costs Steel instead.
pub fn siege_need_in(rules: crate::experiments::RuleExperiments) -> Option<Resource> {
    if rules.industry { None } else { siege_need() }
}

/// A military unit, including an aircraft in a city hangar, uses its era's resource from the
/// Classical era on. Ancient units (all on offer from turn 1) and civilians need nothing.
pub fn unit_need(unit: UnitKind) -> Option<Resource> {
    data::unit_class(unit)?;
    let era = data::unit_era_tier(unit);
    era_resource(era)
}

/// Industry units use manufactured goods. The Fab draws raw inputs per batch.
pub fn unit_need_in(
    rules: crate::experiments::RuleExperiments,
    unit: UnitKind,
) -> Option<Resource> {
    if rules.industry {
        return None;
    }
    unit_need(unit)
}

/// Whether `unit` consumes raw `resource` under `rules` (directly, or indirectly via Munitions
/// [`Niter` + `Coal`] or Machines [`Oil`] in `industry` mode). Used to tell which raw
/// resources matter to an empire.
pub fn unit_uses_resource_in(
    rules: crate::experiments::RuleExperiments,
    unit: UnitKind,
    resource: Resource,
) -> bool {
    if !rules.industry {
        return unit_need(unit) == Some(resource);
    }
    (matches!(resource, Resource::Niter | Resource::Coal)
        && crate::industry::unit_munitions_need(unit))
        || (resource == Resource::Oil && crate::industry::unit_machines_need(unit))
}

/// The raw resources a unit costs, or its goods are made from.
pub fn unit_supply_resources_in(
    rules: crate::experiments::RuleExperiments,
    unit: UnitKind,
) -> [Option<Resource>; 4] {
    if !rules.industry {
        return [unit_need(unit), None, None, None];
    }
    let munitions = crate::industry::unit_munitions_need(unit);
    [
        None,
        crate::industry::unit_machines_need(unit).then_some(Resource::Oil),
        munitions.then_some(Resource::Niter),
        munitions.then_some(Resource::Coal),
    ]
}

/// All strategic resources consumed by `item` under `rules` given known `techs`.
pub fn item_supply_resources_with(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
) -> [Option<Resource>; 4] {
    match item {
        ProductionItem::Building { building } => {
            [building_need_with(rules, techs, building), None, None, None]
        }
        ProductionItem::Unit { unit } => unit_supply_resources_in(rules, unit),
        _ => [None; 4],
    }
}

/// Whether `item` consumes `resource` under `rules` given known `techs`.
pub fn item_uses_resource_with(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    item: ProductionItem,
    resource: Resource,
) -> bool {
    match item {
        ProductionItem::Building { building } => {
            building_need_with(rules, techs, building) == Some(resource)
        }
        ProductionItem::Unit { unit } => unit_uses_resource_in(rules, unit, resource),
        _ => false,
    }
}

/// The strategic resource an item costs in the standard rules.
pub fn item_need(item: ProductionItem) -> Option<Resource> {
    match item {
        ProductionItem::Unit { unit } => unit_need(unit),
        ProductionItem::Building { building } => building_need(building),
        _ => None,
    }
}

/// The strategic resource an upgrade from `from` costs (the target's, when `from` didn't use it).
pub fn upgrade_need(from: UnitKind) -> Option<Resource> {
    let to = data::unit_stats(from).upgrades_to?;
    unit_need(to).filter(|r| unit_need(from) != Some(*r))
}

/// Whether `building` in `city` works: the city has it and is neither resisting nor occupied
/// in a limited war.
pub fn building_is_working(state: &GameState, city: &City, building: BuildingKind) -> bool {
    city.resistance == 0
        && !crate::limited_wars::is_occupied(state, city)
        && city.buildings.has_building(building)
}

/// The resource newly needed for the final form of a multi-step upgrade from `from` to `to`.
pub fn unit_upgrade_need_for(
    rules: crate::experiments::RuleExperiments,
    from: UnitKind,
    to: UnitKind,
) -> Option<Resource> {
    unit_need_in(rules, to).filter(|need| unit_need_in(rules, from) != Some(*need))
}

/// The resource newly needed for the final form of a multi-step upgrade.
pub fn unit_upgrade_need_to(unit: &Unit, to: UnitKind) -> Option<Resource> {
    unit_upgrade_need_for(Default::default(), unit.kind, to)
}

/// Rule-aware `unit_upgrade_need_to`.
pub fn unit_upgrade_need_to_in(
    rules: crate::experiments::RuleExperiments,
    unit: &Unit,
    to: UnitKind,
) -> Option<Resource> {
    unit_upgrade_need_for(rules, unit.kind, to)
}

/// The improvement a deposit of `resource` takes, by name ("Mine", "Oil Well").
pub fn improvement_name(resource: Resource) -> &'static str {
    crate::improvements::name(crate::improvements::kind_for(resource), false)
}

/// "an Iron", "a Coal".
pub fn with_article(resource: Resource) -> String {
    with_article_name(name(resource))
}

/// "an Oil", "a Factory".
pub fn with_article_name(r: &str) -> String {
    let vowel = r.starts_with(['A', 'E', 'I', 'O', 'U']);
    format!("{} {r}", if vowel { "an" } else { "a" })
}

/// The fix, said the same way everywhere: "Bring another Iron deposit inside your borders, or
/// build a Mine on one for +1 Iron a turn." (each resource's own improvement: "an Oil Well" for Oil). With none yet
/// (`any` false) only the deposit is named: a Mine adds supply only on one.
pub fn fix_clause(resource: Resource, any: bool, mine_gain: i32) -> String {
    let r = name(resource);
    if !any {
        return format!(
            "Bring {} deposit inside your borders.",
            with_article(resource)
        );
    }
    format!(
        "Bring another {r} deposit inside your borders, or build {} on one for +{mine_gain} {r} a turn.",
        with_article_name(improvement_name(resource))
    )
}

/// Why every deposit of `resource` the empire has pays nothing: an enemy it can clear first, else a
/// city it occupies, which waits for Peace. None while one pays, or with no deposit at all.
pub(crate) fn inactive_advice(
    state: &GameState,
    resource: Resource,
    deposits: &[Deposit],
) -> Option<String> {
    let own = || deposits.iter().filter(|d| d.resource == resource);
    if own().any(|d| d.supply() > 0) {
        return None;
    }
    let r = name(resource);
    if let Some(d) = own().find(|d| d.blocked && !d.unguarded_outpost) {
        return Some(format!(
            "Clear the enemy from the {r} deposit near {} to use its {r}.",
            city_name(state, d.city)
        ));
    }
    own().find(|d| d.unguarded_outpost).map(|d| {
        format!(
            "You occupy {}. Its {r} is yours only if you keep the city at Peace.",
            city_name(state, d.city)
        )
    })
}

/// Deposits and what they pay per (player, resource, city), used to announce new ones.
pub type SourceCounts = BTreeMap<(PlayerId, Resource, Option<CityId>), (u32, i32)>;

pub fn source_counts(state: &GameState) -> SourceCounts {
    let mut counts = SourceCounts::new();
    let mut alive = [false; 256];
    for p in &state.players {
        if p.alive {
            alive[p.id.0 as usize] = true;
        }
    }
    let rules = state.setup.rule_experiments;
    for (i, t) in state.map.tiles.iter().enumerate() {
        let Some(r) = t.resource.filter(|r| is_strategic(*r)) else {
            continue;
        };
        let Some(owner) = t.owner else {
            continue;
        };
        if !alive[owner.0 as usize] {
            continue;
        }
        let player = state.player(owner);
        if !known_to(state.setup.rule_experiments, r, &player.techs) {
            continue;
        }
        let at = state.map.hex_at(i);
        let centre = t
            .city
            .and_then(|c| state.cities.get(&c))
            .is_some_and(|c| c.pos == at);
        let res_imp = crate::improvements::has_resource_improvement(t, r);
        let mined = (res_imp && !t.pillaged) || centre;
        let e = counts.entry((owner, r, t.city)).or_default();
        e.0 += 1;
        e.1 += deposit_supply_for(rules, player.faction, &player.techs, r, mined);
    }
    counts
}

/// Team-private report lines: "Iron found near Brasslock: +2 Iron a turn", and a reveal
/// with no deposit inside your borders yet.
pub fn announce(before: &SourceCounts, state: &GameState, events: &mut Vec<Event>) {
    let after = source_counts(state);
    for (&(player, resource, city), &(n, supply)) in &after {
        let (old, old_supply) = before
            .get(&(player, resource, city))
            .copied()
            .unwrap_or((0, 0));
        if n > old {
            events.push(Event::ResourcesRevealed {
                player,
                resource,
                city,
                sources: n - old,
                supply: supply - old_supply,
            });
        }
    }
    let learned: Vec<(PlayerId, TechId)> = events
        .iter()
        .filter_map(|e| match e {
            Event::TechResearched { player, tech } => Some((*player, *tech)),
            _ => None,
        })
        .collect();
    for (player, tech) in learned {
        for resource in Resource::STRATEGIC {
            if revealed_by(state.setup.rule_experiments, resource) == Some(tech)
                && !after.keys().any(|(p, r, _)| *p == player && *r == resource)
            {
                events.push(Event::ResourcesRevealed {
                    player,
                    resource,
                    city: None,
                    sources: 0,
                    supply: 0,
                });
            }
        }
    }
}

fn city_name(state: &GameState, city: Option<CityId>) -> String {
    city.and_then(|c| state.cities.get(&c))
        .map_or_else(|| "your land".into(), |c| c.name.clone())
}

/// One supplying deposit as its owner sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositView {
    pub hex: Hex,
    /// The city whose land it is on (None: land no city works).
    pub city: Option<CityId>,
    pub mined: bool,
    /// The improvement on this deposit is pillaged and needs repair.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pillaged: bool,
    /// An enemy military unit (or Barbarian camp) occupies this deposit, cutting its supply to 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocked: bool,
    /// The deposit's owning city is an occupied city (Limited wars), cutting its supply to 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unguarded_outpost: bool,
    pub supply: i32,
}

/// The resource a viewer sees on a tile: bonus resources wherever the tile is explored,
/// strategic ones only once the viewer knows the revealing technology. Deposits never move,
/// so an explored tile remembers its resource exactly as it remembers its terrain.
pub fn visible_resource(
    rules: crate::experiments::RuleExperiments,
    tile: &Tile,
    explored: bool,
    techs: &KindSet<TechId>,
) -> Option<Resource> {
    tile.resource
        .filter(|r| explored && known_to(rules, *r, techs))
}

#[cfg(test)]
mod tests;
