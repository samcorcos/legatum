//! Map resources (G11) and what deposits pay (user, 2026-10-19: resources are a core reason for war).
//!
//! Wheat, Cattle, Stone and Copper are *bonus* resources (always visible, a tile bonus once improved).
//! Strategic resources begin in the Classical era (`ERA_RESOURCES`): Iron (Classical and Medieval),
//! Niter, Coal, Oil (Machine Age, Electronic Age and Modern) and Silicon, each hidden until its owner knows its revealing technology.
//!
//! **Stockpiles** (maintainer, 2026-12-30, #4200). Each known strategic deposit inside an empire's
//! borders pays `SUPPLY_PER_MINE` of its resource a turn once it has its improvement (a Mine, an Oil
//! Well), and nothing before (maintainer, 2026-12-31, #4641). What things cost (`unit_need`, `building_need`) and how it is saved, spent and traded are in
//! `stockpile`.
//!
//! **Deposits run out** (maintainer, 2026-12-31, #4768). Each holds what its `DepositSize` says. What
//! its Mine digs comes out of it, and when nothing is left the resource leaves the tile ([`dig`]).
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
/// Medieval Iron, Renaissance Niter, Industrial Coal, Machine Age, Electronic Age and Modern Oil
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

/// What an improved strategic deposit (or one a city is built on) pays a turn. One without its
/// improvement pays nothing.
pub const SUPPLY_PER_MINE: i32 = 1;
/// The turn report warns when a deposit has this many turns left.
pub const LOW_DEPOSIT_TURNS: i32 = 10;
/// Reserves added to each matching deposit inside an empire's borders when it finishes a
/// replenishment technology in Industry mode (`replenish_resources`; maintainer, 2027-01-02, #5398).
pub const REPLENISH_AMOUNT: i32 = 50;

/// How much a strategic deposit holds when the game starts.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum DepositSize {
    Small,
    #[default]
    Medium,
    Large,
    Vast,
}

impl DepositSize {
    pub const ALL: [DepositSize; 4] = [
        DepositSize::Small,
        DepositSize::Medium,
        DepositSize::Large,
        DepositSize::Vast,
    ];

    /// What it holds before anyone digs.
    pub const fn holds(self) -> i32 {
        match self {
            DepositSize::Small => 50,
            DepositSize::Medium => 100,
            DepositSize::Large => 200,
            DepositSize::Vast => 400,
        }
    }

    pub(crate) fn is_medium(&self) -> bool {
        *self == DepositSize::Medium
    }
}

/// How much a deposit held at first and holds now. Public on explored land, like the deposit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ground {
    pub size: DepositSize,
    pub left: i32,
}

/// What is in the ground under a strategic resource.
pub fn ground(tile: &Tile) -> Option<Ground> {
    tile.resource.filter(|r| is_strategic(*r))?;
    let size = tile.deposit_size;
    Some(Ground {
        size,
        left: (size.holds() - tile.dug).max(0),
    })
}

/// Strategic resources whose owned deposits (active and emptied) gain [`REPLENISH_AMOUNT`]
/// when an empire finishes `tech` in Industry mode (maintainer, 2027-01-02, #5398).
pub fn replenish_resources(tech: TechId) -> &'static [Resource] {
    match tech {
        TechId::Metallurgy => &[Resource::Iron],
        TechId::SteamPower | TechId::Electricity => &[Resource::Iron, Resource::Coal],
        _ => &[],
    }
}

/// Technologies that add [`REPLENISH_AMOUNT`] to owned deposits of `resource` in Industry mode.
pub fn replenish_techs(resource: Resource) -> &'static [TechId] {
    match resource {
        Resource::Iron => &[TechId::Metallurgy, TechId::SteamPower, TechId::Electricity],
        Resource::Coal => &[TechId::SteamPower, TechId::Electricity],
        _ => &[],
    }
}

/// Lowest `tile.dug` a game with `players` empires can reach for `resource`: each empire may
/// refill a deposit once per technology in [`replenish_techs`], and a captured deposit can be
/// refilled again by its new owner's research.
pub(crate) fn min_dug(resource: Resource, players: usize) -> i32 {
    -REPLENISH_AMOUNT * replenish_techs(resource).len() as i32 * players as i32
}

/// Whether the tile's record of its deposit agrees with itself: something is left in a strategic
/// deposit (negative `dug` allowed down to [`min_dug`] from replenishment technologies), and land
/// without one, or worked out, holds nothing.
pub(crate) fn ground_holds(tile: &Tile, players: usize) -> bool {
    if let Some(r) = tile.resource.filter(|r| is_strategic(*r)) {
        (min_dug(r, players)..tile.deposit_size.holds()).contains(&tile.dug)
            && tile.emptied.is_none()
    } else {
        tile.dug == 0
            && tile.deposit_size.is_medium()
            && tile.low_warned.is_none()
            && tile
                .emptied
                .is_none_or(|r| is_strategic(r) && tile.resource.is_none())
    }
}

/// Settle scoring: what a known strategic deposit within the work radius is worth, by what is left
/// in it. A full Medium one is worth 12.
pub fn site_value(left: i32) -> i32 {
    6 + left.clamp(0, 240) / 10
}
/// Border growth leans toward known strategic deposits, as Civ's does toward resources:
/// the deposit tile scores this much extra...
pub const BORDER_PULL_DEPOSIT: i32 = 3;
/// ...and an unowned tile next to an unclaimed known deposit in the city's reach this much.
pub const BORDER_PULL_NEXT: i32 = 2;

/// The technology that reveals the resource under this game's rules. Industry reveals each one no
/// later than the technology that opens the first building to use it: Iron with Mining, Coal with
/// Iron Working (the Forge, #4768) and Silicon with Semiconductors (#3784).
pub fn revealed_by(
    rules: crate::experiments::RuleExperiments,
    resource: Resource,
) -> Option<TechId> {
    match resource {
        Resource::Iron if rules.industry => Some(TechId::Mining),
        Resource::Coal if rules.industry => Some(TechId::IronWorking),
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

/// Extra border-growth score for `h` claimed by `city` (see `BORDER_PULL_*`).
pub fn border_pull(state: &GameState, city: &crate::state::City, h: Hex) -> i32 {
    let techs = &state.player(city.owner).techs;
    let reach = crate::capital_supply::reach_of(state, city);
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
        .any(|n| n.distance(city.pos) <= reach && deposit(n))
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
    pub ground: Ground,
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
        if self.blocked || self.unguarded_outpost || !self.mined {
            0
        } else {
            SUPPLY_PER_MINE
        }
    }
}

/// Supply from one deposit after the owner's faction rules are applied.
pub fn deposit_supply(
    faction: Faction,
    off: crate::experiments::FactionRuleSet,
    mined: bool,
) -> i32 {
    let base = if mined { SUPPLY_PER_MINE } else { 0 };
    if faction == Faction::Germany
        && !off.contains(crate::experiments::FactionRule::GermanyDoubleSupply)
    {
        2 * base
    } else {
        base
    }
}

/// Rule- and tech-aware supply from one deposit with plenty left: [`dig_rate`], doubled for Germany.
pub fn deposit_supply_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    techs: &KindSet<TechId>,
    resource: Resource,
    mined: bool,
) -> i32 {
    paid_for(rules, faction, dig_rate(rules, techs, resource, mined))
}

/// The technologies that let the works on `resource` dig 1 more a turn each: Steam Power pumps and
/// lifts for Iron and Coal, Electricity for everything.
pub fn faster_digging(resource: Resource) -> &'static [TechId] {
    match resource {
        Resource::Iron | Resource::Coal => &[TechId::SteamPower, TechId::Electricity],
        _ => &[TechId::Electricity],
    }
}

/// What a working Mine takes out of the ground a turn. In Industry each of [`faster_digging`]
/// adds 1.
pub fn dig_rate(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    resource: Resource,
    mined: bool,
) -> i32 {
    if !mined {
        return 0;
    }
    let faster = faster_digging(resource)
        .iter()
        .filter(|t| rules.industry && techs.contains(t));
    SUPPLY_PER_MINE + faster.count() as i32
}

/// What an empire is paid for `dug` from one deposit. Germany gets twice what leaves the ground.
fn paid_for(rules: crate::experiments::RuleExperiments, faction: Faction, dug: i32) -> i32 {
    if faction == Faction::Germany
        && !rules
            .faction_rules_off
            .contains(crate::experiments::FactionRule::GermanyDoubleSupply)
    {
        2 * dug
    } else {
        dug
    }
}

/// What leaves `deposit` this turn as things stand.
fn digs(state: &GameState, p: PlayerId, deposit: &Deposit) -> i32 {
    if deposit.supply() == 0 {
        return 0;
    }
    let rules = state.setup.rule_experiments;
    dig_rate(rules, &state.player(p).techs, deposit.resource, true).min(deposit.ground.left)
}

/// How many turns `deposit` lasts at this turn's rate. None while nothing is dug.
fn turns_left(state: &GameState, p: PlayerId, deposit: &Deposit) -> Option<i32> {
    let rate = digs(state, p, deposit);
    (rate > 0).then(|| turns_at(deposit.ground.left, rate))
}

fn turns_at(left: i32, rate: i32) -> i32 {
    (left + rate - 1) / rate
}

/// End of turn: what each empire was paid for leaves the ground (`stockpile::collect`). An emptied
/// deposit is gone: the land counts as ordinary land again, and keeps its Mine only where one could
/// stand anyway.
pub(crate) fn dig(
    state: &mut GameState,
    dug: &[(PlayerId, Vec<Deposit>)],
    events: &mut Vec<Event>,
) {
    for (player, deposits) in dug {
        for d in deposits {
            let amount = digs(state, *player, d);
            if amount == 0 {
                continue;
            }
            let tile = state.map.get_mut(d.at).expect("on map");
            tile.dug += amount;
            let left = d.ground.left - amount;
            if left == 0 {
                exhaust(tile, d.resource);
                events.push(Event::DepositEmpty {
                    player: *player,
                    resource: d.resource,
                    city: d.city,
                    at: d.at,
                });
                continue;
            }
            let turns = turns_at(left, amount);
            if turns <= LOW_DEPOSIT_TURNS && tile.low_warned != Some(*player) {
                tile.low_warned = Some(*player);
                events.push(Event::DepositLow {
                    player: *player,
                    resource: d.resource,
                    city: d.city,
                    at: d.at,
                    left,
                    turns,
                });
            }
        }
    }
}

fn exhaust(tile: &mut Tile, resource: Resource) {
    let kind = crate::improvements::kind_for(resource);
    if crate::improvements::has_resource_improvement(tile, resource) {
        if crate::improvements::terrain_kind(tile.terrain) == Some(kind) {
            tile.terrain_improvement = Some(kind);
        } else {
            tile.improved = false;
            tile.pillaged = false;
            tile.terrain_improvement = None;
        }
    }
    tile.resource = None;
    tile.dug = 0;
    tile.deposit_size = DepositSize::default();
    tile.low_warned = None;
    tile.emptied = Some(resource);
}

/// One-time deposit replenishment when `player` finishes `tech` for the first time in Industry
/// mode: every active or emptied deposit of each resource in [`replenish_resources`] inside
/// `player`'s borders gains [`REPLENISH_AMOUNT`]. Emits one [`Event::DepositsReplenished`] per
/// resource that changed at least one deposit.
pub(crate) fn replenish_on_tech(
    state: &mut GameState,
    player: PlayerId,
    tech: TechId,
    events: &mut Vec<Event>,
) {
    let rules = state.setup.rule_experiments;
    if !rules.industry {
        return;
    }
    let resources = replenish_resources(tech);
    if resources.is_empty() {
        return;
    }
    let techs = state.player(player).techs.clone();
    for &resource in resources {
        if !known_to(rules, resource, &techs) {
            continue;
        }
        let mut deposits = 0u32;
        let mut revived = 0u32;
        for tile in &mut state.map.tiles {
            if tile.owner != Some(player) {
                continue;
            }
            if tile.resource == Some(resource) {
                tile.dug -= REPLENISH_AMOUNT;
                tile.low_warned = None;
                deposits += 1;
            } else if tile.resource.is_none() && tile.emptied == Some(resource) {
                tile.resource = Some(resource);
                tile.emptied = None;
                tile.deposit_size = DepositSize::Small;
                tile.dug = 0;
                tile.low_warned = None;
                deposits += 1;
                revived += 1;
            }
        }
        if deposits > 0 {
            events.push(Event::DepositsReplenished {
                player,
                tech,
                resource,
                deposits,
                revived,
                amount: REPLENISH_AMOUNT,
            });
        }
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
                        ground: ground(t).expect("strategic"),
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
        format!(" (needs {})", improvement())
    } else if let Some(tech) = faster_digging(resource)
        .iter()
        .rfind(|t| rules.industry && player.techs.contains(t))
    {
        format!(
            ", with {} and {}",
            improvement(),
            crate::data::tech_name(*tech)
        )
    } else {
        format!(", with {}", improvement())
    };
    (
        format!("{place}{suffix}"),
        paid_for(rules, player.faction, digs(state, p, deposit)),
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
            to_come: paid_for(
                state.setup.rule_experiments,
                state.player(p).faction,
                d.ground.left,
            ),
            ground: d.ground,
            turns_left: turns_left(state, p, d),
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
    let costs = crate::industry::building_costs(building);
    costs.iter().find_map(|cost| cost.kind.as_resource())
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

/// The strategic resource a building costs, the first of them with `industry` on
/// (`industry::item_costs` has them all).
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

/// No Industry unit has an era resource: `industry::unit_costs` lists what each costs.
pub fn unit_need_in(
    rules: crate::experiments::RuleExperiments,
    unit: UnitKind,
) -> Option<Resource> {
    if rules.industry {
        return None;
    }
    unit_need(unit)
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
            "Bring {} deposit inside your borders and build {} on it.",
            with_article(resource),
            with_article_name(improvement_name(resource))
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
    source_counts_with(state, |_, _, _| false)
}

fn source_counts_with(
    state: &GameState,
    skip: impl Fn(usize, PlayerId, Resource) -> bool,
) -> SourceCounts {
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
        if !alive[owner.0 as usize] || skip(i, owner, r) {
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
        let left = ground(t).map_or(0, |g| g.left);
        let dug = dig_rate(rules, &player.techs, r, mined).min(left);
        e.1 += paid_for(rules, player.faction, dug);
    }
    counts
}

/// Team-private report lines: "Iron found near Brasslock: +2 Iron a turn", and a reveal
/// with no deposit inside your borders yet. Deposits revived by replenishment this turn are
/// skipped so they are reported once through [`Event::DepositsReplenished`].
pub fn announce(
    before: &SourceCounts,
    start: &GameState,
    state: &GameState,
    events: &mut Vec<Event>,
) {
    let replenished: Vec<(PlayerId, Resource)> = events
        .iter()
        .filter_map(|e| match e {
            Event::DepositsReplenished {
                player, resource, ..
            } => Some((*player, *resource)),
            _ => None,
        })
        .collect();
    let after = source_counts_with(state, |i, owner, r| {
        let before_tile = &start.map.tiles[i];
        before_tile.resource.is_none()
            && before_tile.emptied == Some(r)
            && replenished.contains(&(owner, r))
    });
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
    /// What its owner is paid for all that is left in it.
    pub to_come: i32,
    /// What it held at first and holds now.
    pub ground: Ground,
    /// Turns until it is empty at this turn's rate. None while nothing is dug.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns_left: Option<i32>,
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
