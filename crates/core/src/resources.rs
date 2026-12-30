//! Map resources (G11) and strategic supply (user, 2026-10-19: resources are a core reason for war).
//!
//! Wheat, Cattle, Stone and Copper are *bonus* resources (always visible, a tile bonus once improved).
//! Strategic resources begin in the Classical era (`ERA_RESOURCES`): Iron (Classical and Medieval),
//! Niter, Coal, Oil (Machine Age, World War and Modern) and Silicon, each hidden until its owner knows its revealing technology.
//!
//! **Supply, not a stockpile.** Each known strategic deposit inside an empire's borders supplies
//! `SUPPLY_PER_DEPOSIT` of its resource, plus `SUPPLY_PER_MINE` with a Mine on it. An era's new
//! units and its key building use 1 of that era's resource for as long as they exist
//! (`unit_need`, `building_need`): the units from the Classical era on (turn-1 units are free; an
//! upgrade switches to the new era's resource), and Forge, University, Bank, Factory, Stock Exchange
//! and Research Lab (a higher tier keeps its lower tiers' needs). A new
//! user can start, be bought or be upgraded to only while supply is spare, counting builds in
//! progress that hold supply for when they finish. Supply is counted at the end of every turn
//! (`update_supply`): when an empire uses more than it has (a deposit lost, a city captured), the
//! newest users go idle until supply returns. An idle building yields nothing; an idle unit
//! fights with `UNSUPPLIED_STRENGTH_PERCENT` less strength.
//!
//! Placement (`placement`) is a separate, seeded mapgen layer run after starts are chosen.

use crate::data;
use crate::events::{Event, ShortageReason};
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

/// Building tiers that can use supply, including Industry-only Fertilizer Works.
/// Food buildings (Mill, Supermarket) and Air Defence remain free of strategic supply.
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

/// Supply of a known strategic deposit inside your borders.
pub const SUPPLY_PER_DEPOSIT: i32 = 2;
/// Extra supply from a Mine on the deposit (or a city built on it).
pub const SUPPLY_PER_MINE: i32 = 1;
/// An unsupplied unit loses this percent of its base strength in every fight.
pub const UNSUPPLIED_STRENGTH_PERCENT: i32 = 25;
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
                || (crate::rules::is_military(u.kind)
                    && crate::rules::hostile(state, owner, u.owner)))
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
    /// This deposit belongs to an ungarrisoned `Occupied` or `Pending` outpost, cutting its supply to 0.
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

/// Supply from one deposit after the owner's faction rules are applied (Standard / Blitz).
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
                    let blocked = !centre && tile_occupied_by_enemy(state, p, at);
                    let unguarded_outpost =
                        crate::provinces::deposit_suppressed_by_occupation(state, t.city);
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

/// Total strategic supply delivered across a supplier's active outgoing leases for one resource,
/// capped at the supplier's own deposit supply (imports and synthetic supply are never
/// exportable). Shared by [`effective_resource_transfers`] (where per-deal sequential caps sum to
/// the same total) and client-side forecasts (`crates/client/src/plan.rs`).
#[inline]
pub fn capped_outgoing_exports(exportable_deposits: i32, committed_exports: i32) -> i32 {
    committed_exports.max(0).min(exportable_deposits.max(0))
}

/// Effective strategic resource supply transfers across active 30-turn leases in deterministic
/// insertion order: `(from, to, resource, delivered, turns_left)`. Each supplier's total exports
/// are capped at its own deposit supply so supply is never minted out of thin air and
/// imported supply cannot be re-exported.
pub fn effective_resource_transfers(
    state: &GameState,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    resource_transfers(state, None)
}

pub(crate) fn effective_resource_transfers_visible(
    state: &GameState,
    viewer: PlayerId,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    resource_transfers(state, Some(viewer))
}

fn resource_transfers(
    state: &GameState,
    viewer: Option<PlayerId>,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    resource_transfers_with_visible(state, viewer, None)
}

pub(crate) fn effective_resource_transfers_min_turns(
    state: &GameState,
    min_turns_left: u32,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    resource_transfers_with_visible_min_turns(state, None, None, min_turns_left)
}

fn resource_transfers_with_visible(
    state: &GameState,
    viewer: Option<PlayerId>,
    visible: Option<&crate::bitset::BitSet>,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    resource_transfers_with_visible_min_turns(state, viewer, visible, 1)
}

fn resource_transfers_with_visible_min_turns(
    state: &GameState,
    viewer: Option<PlayerId>,
    visible: Option<&crate::bitset::BitSet>,
    min_turns_left: u32,
) -> Vec<(PlayerId, PlayerId, Resource, i32, u32)> {
    let Some(d) = state.diplomacy.as_ref() else {
        return Vec::new();
    };
    if d.resource_deals.is_empty() {
        return Vec::new();
    }
    // The viewer's own deals go by what arrives at the start of the turn (`deal_start`).
    let start = crate::deal_start::DealStart::of(state, viewer);
    let mut arriving: BTreeMap<(PlayerId, Resource), i32> = BTreeMap::new();
    let mut active_indices = Vec::with_capacity(d.resource_deals.len());
    let mut remaining: BTreeMap<(PlayerId, Resource), i32> = BTreeMap::new();
    for (idx, deal) in d.resource_deals.iter().enumerate() {
        if deal.turns_left < min_turns_left || deal.amount <= 0 || !is_strategic(deal.resource) {
            continue;
        }
        let from = state.player(deal.from);
        let to = state.player(deal.to);
        let connected = match (viewer, visible) {
            (Some(v), Some(vis)) => {
                crate::roads::commercial_connected_with_visible(state, deal.from, deal.to, v, vis)
            }
            _ => crate::roads::commercial_connected_inner(state, deal.from, deal.to, viewer),
        };
        let connected = match (start, viewer) {
            (Some(start), Some(v)) if deal.to == v || deal.from == v => {
                let partner = if deal.to == v { deal.from } else { deal.to };
                start.passes(state, partner, connected)
            }
            _ => connected,
        };
        if !from.alive
            || !to.alive
            || d.at_war(from.team, to.team)
            || !known_to(state.setup.rule_experiments, deal.resource, &from.techs)
            || !known_to(state.setup.rule_experiments, deal.resource, &to.techs)
            || !connected
        {
            continue;
        }
        active_indices.push(idx);
        remaining.entry((deal.from, deal.resource)).or_insert(0);
    }
    if active_indices.is_empty() {
        return Vec::new();
    }
    // Single pass over map tiles for every active deal sender/resource pair.
    let rules = state.setup.rule_experiments;
    for (i, t) in state.map.tiles.iter().enumerate() {
        let Some(resource) = t.resource else {
            continue;
        };
        let Some(owner) = t.owner else {
            continue;
        };
        let Some(avail) = remaining.get_mut(&(owner, resource)) else {
            continue;
        };
        let at = state.map.hex_at(i);
        let centre = t
            .city
            .and_then(|c| state.cities.get(&c))
            .is_some_and(|c| c.pos == at);
        if (!centre && tile_occupied_by_enemy(state, owner, at))
            || crate::provinces::deposit_suppressed_by_occupation(state, t.city)
        {
            continue;
        }
        let res_imp = crate::improvements::has_resource_improvement(t, resource);
        let owner_player = state.player(owner);
        *avail += deposit_supply_for(
            rules,
            owner_player.faction,
            &owner_player.techs,
            resource,
            (res_imp && !t.pillaged) || centre,
        );
    }
    let mut out = Vec::with_capacity(active_indices.len());
    for idx in active_indices {
        let deal = &d.resource_deals[idx];
        let avail = remaining
            .get_mut(&(deal.from, deal.resource))
            .expect("active deal sender");
        let mut delivered = capped_outgoing_exports(*avail, deal.amount);
        *avail -= delivered;
        if viewer == Some(deal.to)
            && let Some(goods) = start.and_then(|s| s.goods(deal.from, deal.resource))
        {
            let left = arriving.entry((deal.from, deal.resource)).or_insert(goods);
            delivered = deal.amount.min(*left);
            *left -= delivered;
        }
        if delivered > 0 {
            out.push((
                deal.from,
                deal.to,
                deal.resource,
                delivered,
                deal.turns_left,
            ));
        }
    }
    out
}

/// Strategic supply a deal promises the viewer this turn that does not arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndeliveredImport {
    pub from: PlayerId,
    pub amount: i32,
    /// No open road reaches the seller. False: the road is open and the seller can't supply it.
    /// Never says what closed the road, whose it is or where.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub road_blocked: bool,
}

/// The imports of `resource` that `p`'s live deals promise and that do not arrive, one entry per
/// seller in deal order. `viewer` is `p` for a view or a plan, `None` for turn resolution.
pub(crate) fn undelivered_imports(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> Vec<UndeliveredImport> {
    let mut out: Vec<UndeliveredImport> = Vec::new();
    if !known_to(
        state.setup.rule_experiments,
        resource,
        &state.player(p).techs,
    ) {
        return out;
    }
    for deal in committed_leases(state).filter(|d| d.to == p && d.resource == resource) {
        match out.iter_mut().find(|u| u.from == deal.from) {
            Some(u) => u.amount += deal.amount,
            None => out.push(UndeliveredImport {
                from: deal.from,
                amount: deal.amount,
                road_blocked: false,
            }),
        }
    }
    if out.is_empty() {
        return out;
    }
    for (from, to, r, delivered, _) in resource_transfers(state, viewer) {
        if to == p
            && r == resource
            && let Some(u) = out.iter_mut().find(|u| u.from == from)
        {
            u.amount -= delivered;
        }
    }
    out.retain(|u| u.amount > 0);
    let start = crate::deal_start::DealStart::of(state, viewer);
    for u in &mut out {
        let known = crate::roads::commercial_connected_inner(state, u.from, p, viewer);
        u.road_blocked = !start.map_or(known, |s| s.passes(state, u.from, known));
    }
    out
}

/// "4 Coal from Byzantium isn't arriving because the road is blocked", for a shortage's reason.
pub(crate) fn undelivered_clause(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    supply: Option<&ViewSupply>,
) -> Option<String> {
    let all = undelivered_imports(state, p, resource, supply.and_then(|s| s.viewer));
    let blocked = all.iter().any(|u| u.road_blocked);
    let cut: Vec<_> = all.iter().filter(|u| u.road_blocked == blocked).collect();
    if cut.is_empty() {
        return None;
    }
    let names: Vec<String> = cut
        .iter()
        .map(|u| {
            let n = data::faction_name(state.player(u.from).faction);
            if crate::diplomacy::plural_people(n) {
                format!("the {n}")
            } else {
                n.to_string()
            }
        })
        .collect();
    let amount: i32 = cut.iter().map(|u| u.amount).sum();
    let why = match (blocked, names.len()) {
        (true, 1) => "because the road is blocked",
        (true, _) => "because the roads are blocked",
        (false, _) => "because they can't supply it now",
    };
    Some(format!(
        "{amount} {} from {} isn't arriving {why}",
        name(resource),
        names.join(" and ")
    ))
}

/// Net strategic supply gained (positive) or exported (negative) by `p` from active resource
/// supply leases.
pub fn net_resource_transfer(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    net_transfer(state, p, resource, None)
}

fn net_transfer(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> i32 {
    resource_transfers(state, viewer)
        .into_iter()
        .filter(|(_, _, r, _, _)| *r == resource)
        .fold(0, |acc, (from, to, _, amount, _)| {
            acc + if to == p { amount } else { 0 } - if from == p { amount } else { 0 }
        })
}

fn committed_leases(
    state: &GameState,
) -> impl Iterator<Item = &crate::diplomacy::ActiveResourceDeal> {
    state.diplomacy.iter().flat_map(move |d| {
        d.resource_deals
            .iter()
            .filter(move |deal| d.contract_live(state, deal.from, deal.to, deal.turns_left))
    })
}

/// Own deposit supply of `resource` not yet committed to active outgoing leases.
pub fn remaining_deposit_supply(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    // Suspended contracts still claim their deposits on reconnection.
    let exported: i32 = committed_leases(state)
        .filter(|deal| deal.from == p && deal.resource == resource)
        .map(|deal| deal.amount)
        .sum();
    (deposits_only(state, p, resource) - exported).max(0)
}

/// Spare strategic supply `p` can commit to a new outgoing lease: must be both spare after own
/// users/builds and backed by `p`'s own unexported deposits (imported supply cannot be re-exported).
pub fn exportable_spare(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    exportable_spare_inner(state, p, resource, None)
}

pub(crate) fn exportable_spare_visible(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: PlayerId,
) -> i32 {
    exportable_spare_inner(state, p, resource, Some(viewer))
}

fn exportable_spare_inner(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> i32 {
    let own = remaining_deposit_supply(state, p, resource);
    if own == 0 {
        return 0;
    }
    let imported: i32 = resource_transfers(state, viewer)
        .into_iter()
        .filter(|(_, to, r, _, _)| *to == p && *r == resource)
        .map(|(_, _, _, amount, _)| amount)
        .sum();
    let used = in_use(state, p, resource) + reserved(state, p, resource, None).len() as i32;
    (own + imported + synthetic_supply(state, p, resource, &state.player(p).supply) - used)
        .clamp(0, own)
}

/// Exportable supply `supplier` can commit to `receiver` for `resource` when atomically
/// replacing live expiring leases (`turns_left <= diplomacy::LEASE_RENEWAL_WINDOW`) between the
/// exact same `(supplier, receiver, resource)` pair. Never exceeds what `supplier`'s own
/// deposits and domestic usage actually support if those expiring leases are replaced.
pub fn renewable_exportable_spare(
    state: &GameState,
    supplier: PlayerId,
    receiver: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> i32 {
    renewable_exportable_spare_with_window(
        state,
        supplier,
        receiver,
        resource,
        viewer,
        crate::diplomacy::LEASE_RENEWAL_WINDOW,
    )
}

/// Same as [`renewable_exportable_spare`] with an explicit upper bound on `turns_left`
/// (at turn boundary resolution after `turns_left` decrements by 1, callers pass
/// `LEASE_RENEWAL_WINDOW - 1` so leases that had 6 turns left during planning are not treated as
/// renewable).
pub(crate) fn renewable_exportable_spare_with_window(
    state: &GameState,
    supplier: PlayerId,
    receiver: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
    max_turns_left: u32,
) -> i32 {
    let mut all_exported = 0i32;
    let mut expiring_to_receiver = 0i32;
    for deal in committed_leases(state) {
        if deal.from == supplier && deal.resource == resource {
            all_exported += deal.amount;
            if deal.to == receiver && deal.turns_left <= max_turns_left {
                expiring_to_receiver += deal.amount;
            }
        }
    }
    if expiring_to_receiver == 0 {
        return exportable_spare_inner(state, supplier, resource, viewer);
    }
    let other_exported = all_exported - expiring_to_receiver;
    let own_if_replaced = (deposits_only(state, supplier, resource) - other_exported).max(0);
    if own_if_replaced == 0 {
        return 0;
    }
    let imported: i32 = resource_transfers(state, viewer)
        .into_iter()
        .filter(|(_, to, r, _, _)| *to == supplier && *r == resource)
        .map(|(_, _, _, amount, _)| amount)
        .sum();
    let used =
        in_use(state, supplier, resource) + reserved(state, supplier, resource, None).len() as i32;
    (own_if_replaced
        + imported
        + synthetic_supply(state, supplier, resource, &state.player(supplier).supply)
        - used)
        .clamp(0, own_if_replaced)
}

/// Extra export capacity `supplier` unlocks specifically when renewing expiring leases to
/// `receiver` for `resource`, over and above ordinary `exportable_spare`.
pub(crate) fn renewal_credit(
    state: &GameState,
    supplier: PlayerId,
    receiver: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> i32 {
    (renewable_exportable_spare(state, supplier, receiver, resource, viewer)
        - exportable_spare_inner(state, supplier, resource, viewer))
    .max(0)
}

/// Whether losing `amount` units of `resource` would leave `buyer` short of current demand
/// (active users plus builds in progress, including Industry Munitions and Machines demand).
pub(crate) fn losing_lease_causes_shortage(
    state: &GameState,
    buyer: PlayerId,
    resource: Resource,
    amount: i32,
) -> bool {
    if amount <= 0 {
        return false;
    }
    let demand =
        in_use(state, buyer, resource) + reserved(state, buyer, resource, None).len() as i32;
    demand > 0 && supplied(state, buyer, resource) - amount < demand
}

/// [`exportable_spare`] for every alive player and strategic resource in one pass over the map,
/// cities, units, and aircraft (using precomputed `effective_resource_transfers`).
pub(crate) fn exportable_spare_all(
    state: &GameState,
    transfers: &[(PlayerId, PlayerId, Resource, i32, u32)],
) -> BTreeMap<PlayerId, [i32; Resource::ALL.len()]> {
    let n_players = state.players.len();
    let mut alive = vec![false; n_players];
    let mut known_strategic = vec![[false; Resource::ALL.len()]; n_players];
    for p in &state.players {
        let idx = p.id.0 as usize;
        if idx < n_players && p.alive {
            alive[idx] = true;
            for r in Resource::STRATEGIC {
                known_strategic[idx][r as usize] =
                    known_to(state.setup.rule_experiments, r, &p.techs);
            }
        }
    }
    let mut deposit_totals = vec![[0i32; Resource::ALL.len()]; n_players];
    let rules = state.setup.rule_experiments;
    for (i, t) in state.map.tiles.iter().enumerate() {
        let Some(resource) = t.resource else {
            continue;
        };
        let Some(owner) = t.owner else {
            continue;
        };
        let idx = owner.0 as usize;
        if idx >= n_players || !alive[idx] || !known_strategic[idx][resource as usize] {
            continue;
        }
        let at = state.map.hex_at(i);
        let centre = t
            .city
            .and_then(|c| state.cities.get(&c))
            .is_some_and(|c| c.pos == at);
        if (!centre && tile_occupied_by_enemy(state, owner, at))
            || crate::provinces::deposit_suppressed_by_occupation(state, t.city)
        {
            continue;
        }
        let res_imp = crate::improvements::has_resource_improvement(t, resource);
        deposit_totals[idx][resource as usize] += deposit_supply_for(
            rules,
            state.players[idx].faction,
            &state.players[idx].techs,
            resource,
            (res_imp && !t.pillaged) || centre,
        );
    }
    let mut imported = vec![[0i32; Resource::ALL.len()]; n_players];
    let mut exported = vec![[0i32; Resource::ALL.len()]; n_players];
    for deal in committed_leases(state) {
        exported[deal.from.0 as usize][deal.resource as usize] += deal.amount;
    }
    for &(_, to, resource, amount, _) in transfers {
        let ti = to.0 as usize;
        if ti < n_players && alive[ti] {
            imported[ti][resource as usize] += amount;
        }
    }
    let mut used = vec![[0i32; Resource::ALL.len()]; n_players];
    let mut reserved_counts = vec![[0i32; Resource::ALL.len()]; n_players];
    let rules = state.setup.rule_experiments;
    for c in state.cities.values() {
        let idx = c.owner.0 as usize;
        if idx >= n_players || !alive[idx] {
            continue;
        }
        let p = &state.players[idx];
        if !crate::provinces::buildings_dormant(state, c) {
            for tier in SUPPLY_TIERS {
                if c.buildings.has_building(tier)
                    && let Some(r) = building_need_in(rules, p, tier)
                {
                    used[idx][r as usize] += 1;
                }
            }
        }
        if let Some(item) = c.producing {
            for r in Resource::STRATEGIC {
                if item_uses_resource_in(rules, p, item, r) {
                    reserved_counts[idx][r as usize] += 1;
                }
            }
        }
    }
    for u in state.units.values() {
        let idx = u.owner.0 as usize;
        if idx >= n_players || !alive[idx] {
            continue;
        }
        for r in Resource::STRATEGIC {
            if unit_uses_resource_in(rules, u.kind, r) {
                used[idx][r as usize] += 1;
            }
        }
        if u.siege
            && let Some(r) = siege_need_in(rules)
        {
            used[idx][r as usize] += 1;
        }
    }
    for a in &state.aircraft {
        let Some(c) = state.cities.get(&a.city) else {
            continue;
        };
        let idx = c.owner.0 as usize;
        if idx < n_players && alive[idx] {
            for r in Resource::STRATEGIC {
                if unit_uses_resource_in(rules, a.kind, r) {
                    used[idx][r as usize] += 1;
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    for p in &state.players {
        let idx = p.id.0 as usize;
        if idx >= n_players || !alive[idx] {
            continue;
        }
        add_fab_inputs(state, p.id, &mut used[idx], &mut reserved_counts[idx]);
        let mut counts = [0i32; Resource::ALL.len()];
        for r in Resource::STRATEGIC {
            if !known_strategic[idx][r as usize] {
                continue;
            }
            let dep = deposit_totals[idx][r as usize];
            let rem_dep = (dep - exported[idx][r as usize]).max(0);
            let sp =
                rem_dep + imported[idx][r as usize] + synthetic_supply(state, p.id, r, &p.supply)
                    - used[idx][r as usize]
                    - reserved_counts[idx][r as usize];
            counts[r as usize] = sp.clamp(0, rem_dep);
            // A visible transfer snapshot may differ from omniscient settlement.
            if state
                .diplomacy
                .as_ref()
                .is_none_or(|d| d.resource_deals.is_empty())
            {
                debug_assert_eq!(counts[r as usize], exportable_spare(state, p.id, r));
            }
        }
        out.insert(p.id, counts);
    }
    out
}

/// Public spare strategic supply of `target` as seen by `viewer`: populated only when deals are on,
/// `target` is alive, the two teams have met (or are the same team), and both empires have
/// revealed the resource.
pub fn public_spare_supply(
    state: &GameState,
    viewer: PlayerId,
    target: PlayerId,
) -> BTreeMap<Resource, i32> {
    let mut out = BTreeMap::new();
    if !state.setup.deals || !state.player(target).alive {
        return out;
    }
    let viewer_team = state.team_of(viewer);
    let target_team = state.team_of(target);
    if viewer_team != target_team
        && !state
            .diplomacy
            .as_ref()
            .is_some_and(|d| d.met(viewer_team, target_team))
    {
        return out;
    }
    let viewer_techs = &state.player(viewer).techs;
    let target_techs = &state.player(target).techs;
    for r in Resource::STRATEGIC {
        if known_to(state.setup.rule_experiments, r, viewer_techs)
            && known_to(state.setup.rule_experiments, r, target_techs)
        {
            out.insert(r, exportable_spare_visible(state, target, r, viewer));
        }
    }
    out
}

/// Total supply of `resource` this empire has (own deposits plus active trade leases).
pub fn supplied(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    supply_for(state, p, resource, None)
}

pub(crate) fn supply_for(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> i32 {
    (domestic_supply(state, p, resource) + net_transfer(state, p, resource, viewer)).max(0)
}

/// Compute Forge status from the selected supply snapshot. During turn resolution this must
/// see this turn's Iron assignments, not the previous turn's idle flags.
fn forge_online(state: &GameState, c: &City, records: &[SupplyRecord]) -> bool {
    c.resistance == 0
        && !crate::provinces::buildings_dormant(state, c)
        && c.buildings.has_building(BuildingKind::Forge)
        && {
            let target = SupplyUser::Building {
                city: c.id,
                building: BuildingKind::Forge,
            };
            !records
                .binary_search_by_key(&target, |r| r.user)
                .ok()
                .is_some_and(|i| records[i].idle)
        }
}

/// Compute Factory status from the selected supply snapshot. In Industry (Beta), Factory has no
/// direct Coal requirement, so it is online whenever its city has a Factory and its underlying
/// Forge tier is supplied with Iron.
fn factory_online(state: &GameState, c: &City, records: &[SupplyRecord]) -> bool {
    c.buildings.has_building(BuildingKind::Factory) && forge_online(state, c, records)
}

fn synthetic_supply(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    records: &[SupplyRecord],
) -> i32 {
    if resource != Resource::Niter || !state.setup.rule_experiments.industry {
        return 0;
    }
    state
        .cities_of(p)
        .filter(|c| {
            c.buildings.has_building(BuildingKind::HaberBoschPlant)
                && factory_online(state, c, records)
        })
        .count() as i32
        * crate::industry::NITER_PER_PLANT
}

/// Supply from the empire's own land and plants. Only the deposit component is exportable.
pub fn domestic_supply(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    deposits_only(state, p, resource)
        + synthetic_supply(state, p, resource, &state.player(p).supply)
}

fn deposits_only(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    if !is_strategic(resource)
        || !known_to(
            state.setup.rule_experiments,
            resource,
            &state.player(p).techs,
        )
    {
        return 0;
    }
    state.map.tiles.iter().enumerate().fold(0, |total, (i, t)| {
        if t.resource != Some(resource) || t.owner != Some(p) {
            return total;
        }
        let at = state.map.hex_at(i);
        let centre = t
            .city
            .and_then(|c| state.cities.get(&c))
            .is_some_and(|c| c.pos == at);
        if (!centre && tile_occupied_by_enemy(state, p, at))
            || crate::provinces::deposit_suppressed_by_occupation(state, t.city)
        {
            return total;
        }
        let res_imp = crate::improvements::has_resource_improvement(t, resource);
        let player = state.player(p);
        total
            + deposit_supply_for(
                state.setup.rule_experiments,
                player.faction,
                &player.techs,
                resource,
                (res_imp && !t.pillaged) || centre,
            )
    })
}

/// The building tier's own need, its era's resource (`SUPPLY_TIERS`): Forge and
/// University Iron, Bank Niter, Factory Coal, Stock Exchange and Research Lab Oil. A higher tier keeps its lower
/// tiers' needs (a Factory city holds the Forge tier below it, so it uses Iron and Coal; a Stock Exchange
/// city uses Niter and Oil). Walls, food buildings, Air Defence, Roadworks, Great Works and faction landmarks need nothing.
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

/// Whether Fusion Power waives a building tier's own fossil-fuel (Coal/Oil) supply.
pub fn fusion_waives(building: BuildingKind) -> bool {
    matches!(
        building,
        BuildingKind::Factory | BuildingKind::StockExchange | BuildingKind::ResearchLab
    )
}

/// Rule-aware building strategic supply need given only `rules` and whether `FusionPower` is
/// known (shared by core and `PlayerView`-based AI callers so building supply rules have one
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

/// Rule-aware building strategic supply need given `rules` and `techs` (shared by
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

/// Rule-aware building strategic supply need: in `industry` mode, `University`, `Bank`,
/// `StockExchange`, and `ResearchLab` consume no strategic supply, while `Forge` (Iron) and
/// `Factory` (Coal, waived by Fusion Power) remain the industrial foundation.
pub fn building_need_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    building: BuildingKind,
) -> Option<Resource> {
    building_need_with(rules, &player.techs, building)
}

/// Rule-aware primary strategic supply need for `item` given `rules` and `techs` (shared by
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

/// Rule-aware primary strategic supply need for `item`.
pub fn item_need_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    item: ProductionItem,
) -> Option<Resource> {
    item_need_with(rules, &player.techs, item)
}

/// The supply each Siege unit uses (`data::SIEGE_USES_IRON`), or none (Standard / Blitz).
pub fn siege_need() -> Option<Resource> {
    data::SIEGE_USES_IRON.then_some(Resource::Iron)
}

/// Rule-aware raw strategic resource each Siege unit directly uses: `Iron` in Standard / Blitz,
/// `None` in Industry (Beta) where pre-Industrial Siege uses `1 Steel` instead.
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
/// [`Niter` + `Coal`] or Machines [`Oil`] in `industry` mode). Used for raw supply accounting,
/// `in_use` and `exportable_spare`.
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

/// Per-unit raw inputs. Shared Fab inputs are counted once per batch in the empire totals.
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

/// Whether `item` consumes `resource` under `rules`.
pub(crate) fn item_uses_resource_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    item: ProductionItem,
    resource: Resource,
) -> bool {
    item_uses_resource_with(rules, &player.techs, item, resource)
}

/// The supply an item adds when it exists (one of the resource, for as long as it stands).
pub fn item_need(item: ProductionItem) -> Option<Resource> {
    match item {
        ProductionItem::Unit { unit } => unit_need(unit),
        ProductionItem::Building { building } => building_need(building),
        _ => None,
    }
}

/// The supply an upgrade from `from` adds (the target's need, when `from` lacks it).
pub fn upgrade_need(from: UnitKind) -> Option<Resource> {
    let to = data::unit_stats(from).upgrades_to?;
    unit_need(to).filter(|r| unit_need(from) != Some(*r))
}

/// One thing that uses a supply while it exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SupplyUser {
    /// A building tier in a city (`Forge` for a Forge's Iron, `Factory` for a
    /// Factory's Coal).
    Building {
        city: CityId,
        building: BuildingKind,
    },
    Unit {
        unit: UnitId,
    },
    /// The Siege bought for a unit, which uses its own supply on top of the unit's.
    Siege {
        unit: UnitId,
    },
    /// Legacy dual-supply user retained for decoding historical recordings.
    Machines {
        unit: UnitId,
    },
}

/// An empire's record of one supply user: since when it has used the supply (newest go idle
/// first) and whether it is idle now. Kept sorted by `user`; rewritten by `update_supply`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyRecord {
    pub user: SupplyUser,
    pub resource: Resource,
    /// The turn this empire first had this user (built, upgraded or captured).
    pub since: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub idle: bool,
}

/// What uses supply in this empire now, in `SupplyUser` order.
pub fn current_users(state: &GameState, p: PlayerId) -> Vec<(SupplyUser, Resource)> {
    let rules = state.setup.rule_experiments;
    let mut out = Vec::new();
    for c in state.cities_of(p) {
        if crate::provinces::buildings_dormant(state, c) {
            continue;
        }
        for tier in SUPPLY_TIERS {
            if c.buildings.has_building(tier)
                && let Some(r) = building_need_in(rules, state.player(p), tier)
            {
                out.push((
                    SupplyUser::Building {
                        city: c.id,
                        building: tier,
                    },
                    r,
                ));
            }
        }
    }
    for u in state.units_of(p) {
        if let Some(r) = unit_need_in(rules, u.kind) {
            out.push((SupplyUser::Unit { unit: u.id }, r));
        }
        if u.siege
            && let Some(r) = siege_need_in(rules)
        {
            out.push((SupplyUser::Siege { unit: u.id }, r));
        }
    }
    // Aircraft live in hangars, not on the map; they share the unit id space.
    for a in state.aircraft.iter() {
        if state.cities.get(&a.city).is_some_and(|c| c.owner == p)
            && let Some(r) = unit_need_in(rules, a.kind)
        {
            out.push((SupplyUser::Unit { unit: a.id }, r));
        }
    }
    out.sort();
    out
}

/// Manufactured supply users (`Steel`, `Munitions`, `Machines`, `Microchips`) in this empire now, in
/// `(SupplyUser, ManufacturedGood)` order. Empty outside `industry` mode.
pub(crate) fn current_industry_users(
    state: &GameState,
    p: PlayerId,
) -> Vec<(SupplyUser, crate::industry::ManufacturedGood)> {
    if !state.setup.rule_experiments.industry {
        return Vec::new();
    }
    let mut out = Vec::new();
    for u in state.units_of(p) {
        for m in crate::industry::unit_manufactured_needs(u.kind) {
            out.push((SupplyUser::Unit { unit: u.id }, m));
        }
        if u.siege && data::SIEGE_USES_IRON {
            out.push((
                SupplyUser::Siege { unit: u.id },
                crate::industry::ManufacturedGood::Steel,
            ));
        }
    }
    for a in &state.aircraft {
        if state.cities.get(&a.city).is_some_and(|c| c.owner == p) {
            for m in crate::industry::unit_manufactured_needs(a.kind) {
                out.push((SupplyUser::Unit { unit: a.id }, m));
            }
        }
    }
    out.sort();
    out
}

/// Shared Fab inputs cannot be counted once per unit. The first demand in each
/// pair reserves the full recipe, including Oil for the Machines.
fn batch_input(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    if !state.setup.rule_experiments.industry {
        return 0;
    }
    match resource {
        Resource::Silicon => 1,
        Resource::Oil => {
            crate::industry::oil_per_batch(state.player(p).techs.contains(&TechId::NuclearFission))
        }
        _ => 0,
    }
}

fn chips_in_use(state: &GameState, p: PlayerId) -> i32 {
    state
        .units_of(p)
        .filter(|u| crate::industry::unit_microchips_need(u.kind))
        .count() as i32
        + state
            .aircraft
            .iter()
            .filter(|a| {
                crate::industry::unit_microchips_need(a.kind)
                    && state.cities.get(&a.city).is_some_and(|c| c.owner == p)
            })
            .count() as i32
}

fn fab_use(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    let input = batch_input(state, p, resource);
    if input == 0 {
        return 0;
    }
    input * crate::industry::chip_batches(chips_in_use(state, p))
}

/// Add shared inputs to the two caches that otherwise count only per-unit needs.
fn add_fab_inputs(state: &GameState, p: PlayerId, used: &mut [i32], held: &mut [i32]) {
    if !state.setup.rule_experiments.industry {
        return;
    }
    let current = chips_in_use(state, p);
    let reserved = state
        .cities_of(p)
        .filter(|c| {
            c.producing
                .is_some_and(crate::industry::item_microchips_need)
        })
        .count() as i32;
    let active = crate::industry::chip_batches(current);
    let extra = crate::industry::chip_batches(current + reserved) - active;
    for r in [Resource::Oil, Resource::Silicon] {
        let input = batch_input(state, p, r);
        used[r as usize] += active * input;
        held[r as usize] += extra * input;
    }
}

/// How many of this empire's buildings and units use `resource` now.
pub fn in_use(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    let rules = state.setup.rule_experiments;
    let buildings: i32 = state
        .cities_of(p)
        .filter(|c| !crate::provinces::buildings_dormant(state, c))
        .map(|c| {
            SUPPLY_TIERS
                .into_iter()
                .filter(|&tier| {
                    c.buildings.has_building(tier)
                        && building_need_in(rules, state.player(p), tier) == Some(resource)
                })
                .count() as i32
        })
        .sum();
    // Siege is an additional user of the same unit (raw Iron outside industry mode).
    let units: i32 = state
        .units_of(p)
        .map(|u| {
            i32::from(unit_uses_resource_in(rules, u.kind, resource))
                + i32::from(u.siege && siege_need_in(rules) == Some(resource))
        })
        .sum();
    let aircraft = state
        .aircraft
        .iter()
        .filter(|a| state.cities.get(&a.city).is_some_and(|c| c.owner == p))
        .filter(|a| unit_uses_resource_in(rules, a.kind, resource))
        .count() as i32;
    buildings + units + aircraft + fab_use(state, p, resource)
}

/// Builds in progress that will use `resource` when they finish, outside `except` (a city
/// whose own build is being replaced or bought). They hold their supply while they are built.
pub fn reserved(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    except: Option<CityId>,
) -> Vec<(CityId, ProductionItem)> {
    let rules = state.setup.rule_experiments;
    let input = batch_input(state, p, resource);
    let mut chips = if input > 0 { chips_in_use(state, p) } else { 0 };
    let mut out = Vec::new();
    for c in state.cities_of(p).filter(|c| Some(c.id) != except) {
        let Some(item) = c.producing else { continue };
        if item_uses_resource_in(rules, state.player(p), item, resource) {
            out.push((c.id, item));
        }
        if input > 0 && crate::industry::item_microchips_need(item) {
            if chips % crate::industry::MICROCHIPS_PER_FAB == 0 {
                out.extend(std::iter::repeat_n((c.id, item), input as usize));
            }
            chips += 1;
        }
    }
    out
}

/// Supply left for a new user: supplied, minus what is in use and what builds hold.
pub fn spare(state: &GameState, p: PlayerId, resource: Resource, except: Option<CityId>) -> i32 {
    supplied(state, p, resource)
        - in_use(state, p, resource)
        - reserved(state, p, resource, except).len() as i32
}

/// Counts for one player's view of one fixed state. City options ask about the same resources
/// repeatedly. Planning orders use the viewer’s road access, resolution uses the true map.
pub(crate) struct ViewSupply {
    viewer: Option<PlayerId>,
    player: PlayerId,
    supplied: [i32; Resource::ALL.len()],
    in_use: [i32; Resource::ALL.len()],
    reserved: [i32; Resource::ALL.len()],
    deposits: Vec<Deposit>,
}

impl ViewSupply {
    /// Rebuild against each successive order projection so earlier purchases,
    /// upgrades and released reservations are reflected. Resolution passes None.
    pub(crate) fn planning(state: &GameState, player: PlayerId) -> Option<Self> {
        Self::planning_inner(state, player, None)
    }

    /// Like [`planning`], pinned to a start-of-turn visibility mask so newly bought units
    /// during order projection never reveal fogged road blockers.
    pub(crate) fn planning_with_visible(
        state: &GameState,
        player: PlayerId,
        visible: &crate::bitset::BitSet,
    ) -> Option<Self> {
        Self::planning_inner(state, player, Some(visible))
    }

    fn planning_inner(
        state: &GameState,
        player: PlayerId,
        visible: Option<&crate::bitset::BitSet>,
    ) -> Option<Self> {
        state
            .diplomacy
            .as_ref()
            .is_some_and(|d| {
                d.resource_deals
                    .iter()
                    .any(|deal| deal.from == player || deal.to == player)
            })
            .then(|| Self::build(state, player, Some(player), visible))
    }

    pub(crate) fn new(state: &GameState, player: PlayerId) -> Self {
        Self::build(state, player, None, None)
    }

    pub(crate) fn visible(state: &GameState, player: PlayerId) -> Self {
        Self::build(state, player, Some(player), None)
    }

    fn build(
        state: &GameState,
        player: PlayerId,
        viewer: Option<PlayerId>,
        visible: Option<&crate::bitset::BitSet>,
    ) -> Self {
        let mut supply = Self::without_plants_with_visible(state, player, viewer, visible);
        supply.supplied[Resource::Niter as usize] +=
            synthetic_supply(state, player, Resource::Niter, &state.player(player).supply);
        supply
    }

    fn without_plants(state: &GameState, player: PlayerId, viewer: Option<PlayerId>) -> Self {
        Self::without_plants_with_visible(state, player, viewer, None)
    }

    fn without_plants_with_visible(
        state: &GameState,
        player: PlayerId,
        viewer: Option<PlayerId>,
        visible: Option<&crate::bitset::BitSet>,
    ) -> Self {
        let mut supplied_counts = [0; Resource::ALL.len()];
        let mut used_counts = [0; Resource::ALL.len()];
        let mut reserved_counts = [0; Resource::ALL.len()];
        let mut deposits_list = Vec::new();
        let p = state.player(player);
        let rules = state.setup.rule_experiments;
        let mut known_strategic = [false; Resource::ALL.len()];
        for r in Resource::ALL {
            known_strategic[r as usize] =
                is_strategic(r) && known_to(state.setup.rule_experiments, r, &p.techs);
        }
        // Single pass over tiles for all strategic resources.
        for (i, t) in state.map.tiles.iter().enumerate() {
            let Some(resource) = t.resource else {
                continue;
            };
            if t.owner != Some(player) || !known_strategic[resource as usize] {
                continue;
            }
            let at = state.map.hex_at(i);
            let centre = t
                .city
                .and_then(|c| state.cities.get(&c))
                .is_some_and(|c| c.pos == at);
            let blocked = !centre && tile_occupied_by_enemy(state, player, at);
            let unguarded_outpost =
                crate::provinces::deposit_suppressed_by_occupation(state, t.city);
            let res_imp = crate::improvements::has_resource_improvement(t, resource);
            let mined = (res_imp && !t.pillaged) || centre;
            deposits_list.push(Deposit {
                resource,
                at,
                city: t.city,
                mined,
                pillaged: !centre && res_imp && t.pillaged,
                blocked,
                unguarded_outpost,
            });
            if !blocked && !unguarded_outpost {
                supplied_counts[resource as usize] +=
                    deposit_supply_for(rules, p.faction, &p.techs, resource, mined);
            }
        }
        // Active strategic resource leases (exports capped at own deposit supply).
        for (from, to, resource, amount, _) in
            resource_transfers_with_visible(state, viewer, visible)
        {
            if to == player {
                supplied_counts[resource as usize] += amount;
            }
            if from == player {
                supplied_counts[resource as usize] -= amount;
            }
        }
        for count in &mut supplied_counts {
            *count = (*count).max(0);
        }
        // Single pass over cities for building in_use and producing reservations.
        let rules = state.setup.rule_experiments;
        for city in state.cities_of(player) {
            if !crate::provinces::buildings_dormant(state, city) {
                for tier in SUPPLY_TIERS {
                    if city.buildings.has_building(tier)
                        && let Some(r) = building_need_in(rules, p, tier)
                    {
                        used_counts[r as usize] += 1;
                    }
                }
            }
            if let Some(item) = city.producing {
                for r in Resource::STRATEGIC {
                    if item_uses_resource_in(rules, p, item, r) {
                        reserved_counts[r as usize] += 1;
                    }
                }
            }
        }
        // Single pass over units and aircraft for in_use.
        for u in state.units_of(player) {
            for r in Resource::STRATEGIC {
                if unit_uses_resource_in(rules, u.kind, r) {
                    used_counts[r as usize] += 1;
                }
            }
            if u.siege
                && let Some(r) = siege_need_in(rules)
            {
                used_counts[r as usize] += 1;
            }
        }
        for a in &state.aircraft {
            if state.cities.get(&a.city).is_some_and(|c| c.owner == player) {
                for r in Resource::STRATEGIC {
                    if unit_uses_resource_in(rules, a.kind, r) {
                        used_counts[r as usize] += 1;
                    }
                }
            }
        }
        add_fab_inputs(state, player, &mut used_counts, &mut reserved_counts);
        Self {
            player,
            viewer,
            supplied: supplied_counts,
            in_use: used_counts,
            reserved: reserved_counts,
            deposits: deposits_list,
        }
    }

    pub(crate) fn supplied(&self, player: PlayerId, resource: Resource) -> i32 {
        debug_assert_eq!(self.player, player);
        self.supplied[resource as usize]
    }

    fn spare(
        &self,
        state: &GameState,
        player: PlayerId,
        resource: Resource,
        except: Option<CityId>,
    ) -> i32 {
        debug_assert_eq!(self.player, player);
        // Releasing either member of a pair may leave the other holding the batch.
        if batch_input(state, player, resource) > 0
            && except
                .and_then(|id| state.cities.get(&id))
                .and_then(|c| c.producing)
                .is_some_and(crate::industry::item_microchips_need)
        {
            return self.supplied(player, resource)
                - self.in_use[resource as usize]
                - reserved(state, player, resource, except).len() as i32;
        }
        let returned = except
            .and_then(|id| state.cities.get(&id))
            .filter(|city| city.owner == player)
            .and_then(|city| {
                let item = city.producing?;
                item_uses_resource_in(
                    state.setup.rule_experiments,
                    state.player(player),
                    item,
                    resource,
                )
                .then_some(1)
            })
            .unwrap_or(0);
        let cached = self.supplied[resource as usize]
            - self.in_use[resource as usize]
            - self.reserved[resource as usize]
            + returned;
        if state
            .diplomacy
            .as_ref()
            .is_none_or(|d| d.resource_deals.is_empty())
        {
            debug_assert_eq!(cached, spare(state, player, resource, except));
        }
        cached
    }
}

fn record(player: &Player, user: SupplyUser) -> Option<&SupplyRecord> {
    player
        .supply
        .binary_search_by(|r| r.user.cmp(&user))
        .ok()
        .map(|i| &player.supply[i])
}

pub(crate) fn is_idle(player: &Player, user: SupplyUser) -> bool {
    record(player, user).is_some_and(|r| r.idle)
}

/// Why `tier` yields nothing under `rules` and `techs`, given whether each tier's own supply
/// record is idle. A tier works only while every supplied tier below it does too (a Factory needs
/// its Forge). Shared by [`idle_tier_in`] and client-side projections so Fusion Power tier
/// waivers, Industry building supply simplification, and lower-tier requirements stay identical.
pub fn idle_tier_with(
    rules: crate::experiments::RuleExperiments,
    techs: &KindSet<TechId>,
    tier: BuildingKind,
    mut tier_is_idle: impl FnMut(BuildingKind) -> bool,
) -> Option<Resource> {
    let mut at = Some(tier);
    while let Some(building) = at {
        if let Some(r) = building_need_with(rules, techs, building)
            && tier_is_idle(building)
        {
            return Some(r);
        }
        at = data::building_predecessor(building);
    }
    None
}

/// Why this building tier in `city` yields nothing this turn: the resource it is short of.
/// A tier works only while every supplied tier below it does too (a Factory needs its Forge).
pub fn idle_tier(player: &Player, city: CityId, tier: BuildingKind) -> Option<Resource> {
    idle_tier_in(Default::default(), player, city, tier)
}

/// Rule-aware `idle_tier` (respects `industry` building supply simplification).
pub fn idle_tier_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    city: CityId,
    tier: BuildingKind,
) -> Option<Resource> {
    idle_tier_with(rules, &player.techs, tier, |building| {
        is_idle(player, SupplyUser::Building { city, building })
    })
}

/// The idle building tiers of a city, lowest tier first.
pub fn idle_tiers(player: &Player, city: &City) -> Vec<(BuildingKind, Resource)> {
    idle_tiers_in(Default::default(), player, city)
}

/// Rule-aware `idle_tiers`.
pub fn idle_tiers_in(
    rules: crate::experiments::RuleExperiments,
    player: &Player,
    city: &City,
) -> Vec<(BuildingKind, Resource)> {
    if player.supply.is_empty() {
        return Vec::new();
    }
    SUPPLY_TIERS
        .into_iter()
        .filter(|t| city.buildings.has_building(*t))
        .filter_map(|t| idle_tier_in(rules, player, city.id, t).map(|r| (t, r)))
        .collect()
}

/// Whether `building` in `city` is currently working: the city is not in resistance, has
/// `building`, and neither `building` nor any supplied tier below it (`idle_tier_in`) is idle.
/// Single canonical check shared by `industry` and supply accounting.
pub fn building_is_working(state: &GameState, city: &City, building: BuildingKind) -> bool {
    city.resistance == 0
        && !crate::provinces::buildings_dormant(state, city)
        && city.buildings.has_building(building)
        && idle_tier_in(
            state.setup.rule_experiments,
            state.player(city.owner),
            city.id,
            building,
        )
        .is_none()
}

/// The raw strategic resource this unit is short of, if its owner's supply can't cover it.
pub fn unit_unsupplied(state: &GameState, unit: &Unit) -> Option<Resource> {
    let rules = state.setup.rule_experiments;
    let player = state.player(unit.owner);
    unit_need_in(rules, unit.kind)
        .filter(|_| is_idle(player, SupplyUser::Unit { unit: unit.id }))
        .or_else(|| {
            siege_need_in(rules)
                .filter(|_| unit.siege)
                .filter(|_| is_idle(player, SupplyUser::Siege { unit: unit.id }))
        })
}

/// The raw strategic resource this based aircraft is short of, if its owner's supply can't cover it.
pub fn aircraft_unsupplied(
    state: &GameState,
    aircraft: &crate::state::Aircraft,
) -> Option<Resource> {
    let owner = state.cities.get(&aircraft.city)?.owner;
    let rules = state.setup.rule_experiments;
    let player = state.player(owner);
    unit_need_in(rules, aircraft.kind)
        .filter(|_| is_idle(player, SupplyUser::Unit { unit: aircraft.id }))
}

/// The manufactured good (`Steel`, `Munitions`, `Machines`, `Microchips`) and bottleneck this unit's own body
/// is short of in `industry` mode (excluding any separate Siege Steel shortage).
pub fn unit_body_unsupplied_manufactured(
    state: &GameState,
    unit: &Unit,
) -> Option<(
    crate::industry::ManufacturedGood,
    Option<crate::industry::SupplyBottleneck>,
)> {
    if !state.setup.rule_experiments.industry {
        return None;
    }
    // Air strikes also pass through this path as temporary units.
    material_shortages(state.player(unit.owner), unit.id, unit.kind).next()
}

/// Whether this unit's equipped pre-Industrial Siege is short of `Steel` in `industry` mode.
pub fn unit_siege_unsupplied_steel(state: &GameState, unit: &Unit) -> bool {
    if !state.setup.rule_experiments.industry || !unit.siege || !data::SIEGE_USES_IRON {
        return false;
    }
    let player = state.player(unit.owner);
    crate::industry::industry_record(
        player,
        SupplyUser::Siege { unit: unit.id },
        crate::industry::ManufacturedGood::Steel,
    )
    .is_some_and(|r| r.idle)
}

/// The manufactured good (`Steel`, `Munitions`, `Machines`, `Microchips`) and bottleneck this unit is short of
/// in `industry` mode (including an idle pre-Industrial Siege Steel record).
pub fn unit_unsupplied_manufactured(
    state: &GameState,
    unit: &Unit,
) -> Option<(
    crate::industry::ManufacturedGood,
    Option<crate::industry::SupplyBottleneck>,
)> {
    if let Some(body) = unit_body_unsupplied_manufactured(state, unit) {
        return Some(body);
    }
    if unit_siege_unsupplied_steel(state, unit) {
        let player = state.player(unit.owner);
        let bn = crate::industry::industry_record(
            player,
            SupplyUser::Siege { unit: unit.id },
            crate::industry::ManufacturedGood::Steel,
        )
        .and_then(|r| r.bottleneck);
        return Some((crate::industry::ManufacturedGood::Steel, bn));
    }
    None
}

/// The manufactured good and bottleneck this based aircraft is short of in `industry` mode.
pub fn aircraft_unsupplied_manufactured(
    state: &GameState,
    aircraft: &crate::state::Aircraft,
) -> Option<(
    crate::industry::ManufacturedGood,
    Option<crate::industry::SupplyBottleneck>,
)> {
    aircraft_shortages(state, aircraft).next()
}

/// Each material is allocated separately, even when both are short.
pub(crate) fn aircraft_shortages<'a>(
    state: &'a GameState,
    aircraft: &'a crate::state::Aircraft,
) -> impl Iterator<
    Item = (
        crate::industry::ManufacturedGood,
        Option<crate::industry::SupplyBottleneck>,
    ),
> + 'a {
    state
        .cities
        .get(&aircraft.city)
        .filter(|_| state.setup.rule_experiments.industry)
        .into_iter()
        .flat_map(move |city| {
            material_shortages(state.player(city.owner), aircraft.id, aircraft.kind)
        })
}

pub(crate) fn material_shortages(
    player: &Player,
    unit: UnitId,
    kind: UnitKind,
) -> impl Iterator<
    Item = (
        crate::industry::ManufacturedGood,
        Option<crate::industry::SupplyBottleneck>,
    ),
> + '_ {
    crate::industry::unit_manufactured_needs(kind).filter_map(move |m| {
        let r = crate::industry::industry_record(player, SupplyUser::Unit { unit }, m)?;
        r.idle.then_some((m, r.bottleneck))
    })
}

/// Whether `unit` is short of a manufactured supply (`Steel`, `Munitions`, `Machines`, or `Microchips`) in
/// `industry` mode.
pub fn unit_unsupplied_steel(state: &GameState, unit: &Unit) -> bool {
    unit_unsupplied_manufactured(state, unit).is_some()
}

/// Whether `aircraft` is short of a manufactured supply (`Machines`, `Microchips`, or `Munitions`) in `industry` mode.
pub fn aircraft_unsupplied_steel(state: &GameState, aircraft: &crate::state::Aircraft) -> bool {
    aircraft_unsupplied_manufactured(state, aircraft).is_some()
}

/// Whether `unit` suffers the unsupplied combat penalty for any reason (missing raw resource or
/// missing manufactured supply in `industry` mode).
pub fn unit_is_unsupplied(state: &GameState, unit: &Unit) -> bool {
    unit_unsupplied(state, unit).is_some() || unit_unsupplied_manufactured(state, unit).is_some()
}

/// Whether `aircraft` suffers the unsupplied combat penalty for any reason.
pub fn aircraft_is_unsupplied(state: &GameState, aircraft: &crate::state::Aircraft) -> bool {
    aircraft_unsupplied(state, aircraft).is_some()
        || aircraft_unsupplied_manufactured(state, aircraft).is_some()
}

/// Strength lost by an unsupplied unit: `UNSUPPLIED_STRENGTH_PERCENT` of its base strength.
pub fn unsupplied_penalty(base: i32) -> i32 {
    base * UNSUPPLIED_STRENGTH_PERCENT / 100
}

/// The strength line of an unsupplied unit: "No Iron supply −8" (`UNSUPPLIED_STRENGTH_PERCENT`
/// of its base strength, or of its ranged strength when it shoots).
pub fn add_unsupplied(
    b: &mut Breakdown,
    faction: Faction,
    kind: UnitKind,
    shooting: bool,
    missing: Option<Resource>,
) {
    add_unsupplied_with_industry(b, faction, kind, shooting, missing, None);
}

/// Like [`add_unsupplied`], handling manufactured shortages (`Steel`, `Munitions`, `Machines`, `Microchips`)
/// alongside raw resource shortages while applying the −25% penalty once.
pub fn add_unsupplied_with_industry(
    b: &mut Breakdown,
    faction: Faction,
    kind: UnitKind,
    shooting: bool,
    missing: Option<Resource>,
    missing_mfg: Option<(
        crate::industry::ManufacturedGood,
        Option<crate::industry::SupplyBottleneck>,
    )>,
) {
    use crate::industry::{ManufacturedGood as MG, SupplyBottleneck as SB};
    let label = match (missing, missing_mfg) {
        (Some(r), None) => format!("No {} supply", name(r)),
        (None, Some((MG::Steel, _))) => "No Steel supply".into(),
        (None, Some((MG::Munitions, Some(SB::MunitionsWorks)))) => {
            "No Munitions supply (needs a Munitions Works)".into()
        }
        (None, Some((MG::Munitions, Some(SB::Niter)))) => {
            "No Munitions supply (needs Niter)".into()
        }
        (None, Some((MG::Munitions, Some(SB::Coal)))) => "No Munitions supply (needs Coal)".into(),
        (None, Some((MG::Munitions, _))) => "No Munitions supply".into(),
        (None, Some((MG::Microchips, why))) => match why {
            Some(SB::ChipFab) => "No Microchips (needs a Chip Fab)",
            Some(SB::Silicon) => "No Microchips (needs Silicon)",
            Some(SB::Oil) => "No Microchips (needs Oil)",
            Some(SB::Steel) => "No Microchips (needs Steel)",
            Some(SB::Factory) => "No Microchips (needs Machines from a working Factory)",
            _ => "No Microchips supply",
        }
        .into(),
        (None, Some((MG::Machines, Some(SB::Factory)))) => {
            "No Machines supply (needs a working Factory)".into()
        }
        (None, Some((MG::Machines, Some(SB::Steel)))) => "No Machines supply (needs Steel)".into(),
        (None, Some((MG::Machines, Some(SB::Oil)))) => "No Machines supply (needs Oil)".into(),
        (None, Some((MG::Machines, _))) => "No Machines supply".into(),
        (Some(r), Some((m, _))) => format!("No {} or {} supply", name(r), m.name()),
        (None, None) => return,
    };
    let stats = data::unit_stats_for(faction, kind);
    let base = if shooting {
        stats.ranged
    } else {
        stats.strength
    };
    b.add(label, -unsupplied_penalty(base));
}

/// Backwards-compatible wrapper for callers that only hold a boolean manufactured-shortage flag.
pub fn add_unsupplied_with_steel(
    b: &mut Breakdown,
    faction: Faction,
    kind: UnitKind,
    shooting: bool,
    missing: Option<Resource>,
    missing_steel: bool,
) {
    let mfg = missing_steel.then(|| {
        (
            crate::industry::unit_manufactured_need(kind)
                .unwrap_or(crate::industry::ManufacturedGood::Steel),
            None,
        )
    });
    add_unsupplied_with_industry(b, faction, kind, shooting, missing, mfg);
}

/// Stable priority order within one resource (and for `Steel` in `industry` mode):
/// Buildings first, then units in ID order, then Siege.
fn supply_priority_key(user: SupplyUser) -> (u8, u32, Option<BuildingKind>) {
    match user {
        SupplyUser::Building { city, building } => (0, city.0, Some(building)),
        SupplyUser::Unit { unit } | SupplyUser::Machines { unit } => (1, unit.0, None),
        SupplyUser::Siege { unit } => (2, unit.0, None),
    }
}

/// Count supply at the end of a turn: every user keeps its `since`, new ones start now, and
/// for each resource the newest users beyond the supply go idle until it returns.
pub fn update_supply(state: &mut GameState, events: &mut Vec<Event>) {
    let ids: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.id)
        .collect();
    for p in ids {
        update_player_supply(state, p, events);
    }
}

/// Count supply again for each living empire that a mission in `events` handed a unit or building:
/// prizes come with scoring, after the turn's count. What was paid counts, not what the mission
/// lists, so Gold, Food and a second go change nothing.
pub(crate) fn update_supply_after_prizes(state: &mut GameState, events: &mut Vec<Event>) {
    use crate::missions::Prize;
    let winners: std::collections::BTreeSet<PlayerId> = events
        .iter()
        .filter_map(|e| match e {
            Event::MissionCompleted {
                player,
                prize: Some(Prize::Units { .. } | Prize::Building { .. }),
                ..
            } => Some(*player),
            _ => None,
        })
        .filter(|p| state.player(*p).alive)
        .collect();
    for p in winners {
        update_player_supply(state, p, events);
    }
}

/// `update_supply` for one empire. Reads and writes no other empire's records.
fn update_player_supply(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let industry = state.setup.rule_experiments.industry;
    let users = current_users(state, p);
    let ind_users = current_industry_users(state, p);
    let player = state.player(p);
    if users.is_empty()
        && ind_users.is_empty()
        && player.supply.is_empty()
        && player.industry_supply.is_empty()
    {
        return;
    }
    let turn = state.turn;
    let mut records: Vec<SupplyRecord> = users
        .iter()
        .map(|&(user, resource)| SupplyRecord {
            user,
            resource,
            since: record(player, user)
                .filter(|r| r.resource == resource)
                .map_or(turn, |r| r.since),
            idle: false,
        })
        .collect();
    let reason = |resource, idle, supplied| {
        (idle > 0 && supplied == 0).then(|| zero_supply_reason(state, p, resource, None))
    };
    let mut changes = Vec::new();
    let mut cached_supply: Option<ViewSupply> = None;

    if !industry {
        for resource in Resource::STRATEGIC {
            let mut order: Vec<usize> = (0..records.len())
                .filter(|i| records[*i].resource == resource)
                .collect();
            let was = player
                .supply
                .iter()
                .filter(|r| r.resource == resource && r.idle)
                .count() as u32;
            if order.is_empty() && was == 0 {
                continue;
            }
            let supply = cached_supply
                .get_or_insert_with(|| ViewSupply::without_plants(state, p, None))
                .supplied(p, resource);
            debug_assert_eq!(supply, supplied(state, p, resource));
            order.sort_by_key(|i| (records[*i].since, supply_priority_key(records[*i].user)));
            for (rank, i) in order.iter().enumerate() {
                records[*i].idle = rank as i32 >= supply;
            }
            let idle = order.iter().filter(|i| records[**i].idle).count() as u32;
            if idle != was {
                changes.push(Event::SupplyShortage {
                    player: p,
                    resource,
                    idle,
                    reason: reason(resource, idle, supply),
                    supplied: supply,
                    used: order.len() as u32,
                });
            }
        }
        let player_mut = state.player_mut(p);
        player_mut.supply = records;
        player_mut.industry_supply.clear();
        events.extend(changes);
        return;
    }

    // Industry (Beta) 3-layer acyclic resolver:
    // Layer 1: Raw Iron (Forges) -> determines working Forges, Factories, Steel, synthetic Niter.
    // Layer 2: Raw Niter + Munitions jointly oldest-first (Coal-starved Rifleman never strands Niter).
    // Layer 3: Steel, Machines and shared Chip Fab batches jointly oldest-first.
    use crate::industry::{IndustrySupplyRecord, ManufacturedGood as MG, SupplyBottleneck as SB};

    let mut ind_records: Vec<IndustrySupplyRecord> = ind_users
        .iter()
        .map(|&(user, material)| IndustrySupplyRecord {
            user,
            material,
            since: crate::industry::industry_record(player, user, material)
                .map_or(turn, |r| r.since),
            idle: false,
            bottleneck: None,
        })
        .collect();

    let vs = cached_supply.get_or_insert_with(|| ViewSupply::without_plants(state, p, None));
    let iron_supply = vs.supplied(p, Resource::Iron);
    let coal_supply = if known_to(state.setup.rule_experiments, Resource::Coal, &player.techs) {
        vs.supplied(p, Resource::Coal)
    } else {
        0
    };
    let oil_supply = if known_to(state.setup.rule_experiments, Resource::Oil, &player.techs) {
        vs.supplied(p, Resource::Oil)
    } else {
        0
    };
    let silicon_supply = if known_to(
        state.setup.rule_experiments,
        Resource::Silicon,
        &player.techs,
    ) {
        vs.supplied(p, Resource::Silicon)
    } else {
        0
    };
    let base_niter_supply = vs.supplied(p, Resource::Niter);

    // Layer 1: Raw Iron (Forges only in industry mode).
    {
        let mut order: Vec<usize> = (0..records.len())
            .filter(|i| records[*i].resource == Resource::Iron)
            .collect();
        let was = player
            .supply
            .iter()
            .filter(|r| r.resource == Resource::Iron && r.idle)
            .count() as u32;
        if !order.is_empty() || was > 0 {
            order.sort_by_key(|i| (records[*i].since, supply_priority_key(records[*i].user)));
            for (rank, i) in order.iter().enumerate() {
                records[*i].idle = rank as i32 >= iron_supply;
            }
            let idle = order.iter().filter(|i| records[**i].idle).count() as u32;
            if idle != was {
                changes.push(Event::SupplyShortage {
                    player: p,
                    resource: Resource::Iron,
                    idle,
                    reason: reason(Resource::Iron, idle, iron_supply),
                    supplied: iron_supply,
                    used: order.len() as u32,
                });
            }
        }
    }

    // Now working Forges, working Factories, Steel supply, and synthetic Niter are exact.
    let working_forges = state
        .cities_of(p)
        .filter(|c| forge_online(state, c, &records))
        .count() as i32;
    let diverted_forges = state
        .cities_of(p)
        .filter(|c| factory_online(state, c, &records) && crate::industry::steel_diverted(c))
        .count() as i32;
    let steel_supply = (working_forges - diverted_forges).max(0) * crate::industry::STEEL_PER_FORGE;
    let working_factories = state
        .cities_of(p)
        .filter(|c| factory_online(state, c, &records))
        .count() as i32
        * crate::industry::MACHINES_PER_FACTORY;
    let working_mw = state
        .cities_of(p)
        .filter(|c| crate::industry::city_has_working_munitions_works(state, c))
        .count() as i32
        * crate::industry::MUNITIONS_PER_WORKS;

    let niter_supply = base_niter_supply + synthetic_supply(state, p, Resource::Niter, &records);

    // Layer 2: Joint Niter + Munitions oldest-first allocation.
    {
        #[derive(Clone, Copy)]
        enum NiterSlot {
            Raw(usize),
            Munitions(usize),
        }
        let mut order = Vec::new();
        for (i, r) in records.iter().enumerate() {
            if r.resource == Resource::Niter {
                order.push((r.since, supply_priority_key(r.user), NiterSlot::Raw(i)));
            }
        }
        for (i, r) in ind_records.iter().enumerate() {
            if r.material == MG::Munitions {
                order.push((
                    r.since,
                    supply_priority_key(r.user),
                    NiterSlot::Munitions(i),
                ));
            }
        }
        order.sort_by_key(|&(since, key, _)| (since, key));

        let mut niter_rem = niter_supply;
        let mut coal_rem = coal_supply;
        let mut mw_rem = working_mw;
        let mut raw_niter_used = 0u32;
        let mut raw_niter_idle = 0u32;
        let mut mun_used = 0u32;
        let mut mun_idle = 0u32;

        for &(_, _, slot) in &order {
            match slot {
                NiterSlot::Raw(i) => {
                    raw_niter_used += 1;
                    if niter_rem >= 1 {
                        niter_rem -= 1;
                        records[i].idle = false;
                    } else {
                        records[i].idle = true;
                        raw_niter_idle += 1;
                    }
                }
                NiterSlot::Munitions(i) => {
                    mun_used += 1;
                    if mw_rem >= 1 && niter_rem >= 1 && coal_rem >= 1 {
                        mw_rem -= 1;
                        niter_rem -= 1;
                        coal_rem -= 1;
                        ind_records[i].idle = false;
                        ind_records[i].bottleneck = None;
                    } else {
                        ind_records[i].idle = true;
                        ind_records[i].bottleneck = Some(if mw_rem == 0 {
                            SB::MunitionsWorks
                        } else if niter_rem == 0 {
                            SB::Niter
                        } else {
                            SB::Coal
                        });
                        mun_idle += 1;
                    }
                }
            }
        }

        let was_niter = player
            .supply
            .iter()
            .filter(|r| r.resource == Resource::Niter && r.idle)
            .count() as u32;
        if raw_niter_idle != was_niter {
            changes.push(Event::SupplyShortage {
                player: p,
                resource: Resource::Niter,
                idle: raw_niter_idle,
                reason: reason(Resource::Niter, raw_niter_idle, niter_supply),
                supplied: niter_supply,
                used: raw_niter_used + mun_used,
            });
        }
        let was_mun = player
            .industry_supply
            .iter()
            .filter(|r| r.material == MG::Munitions && r.idle)
            .count() as u32;
        let mun_covered = (mun_used - mun_idle) as i32;
        let mun_cap = mun_covered + mw_rem.min(niter_rem).min(coal_rem);
        if mun_idle != was_mun {
            changes.push(Event::MunitionsShortage {
                player: p,
                idle: mun_idle,
                supplied: mun_cap,
                used: mun_used,
            });
        }
    }

    // Layer 3: a batch runs only when it can take all inputs together.
    {
        let mut order: Vec<_> = ind_records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.material != MG::Munitions)
            .map(|(i, r)| (r.since, supply_priority_key(r.user), i))
            .collect();
        order.sort_by_key(|&(since, key, _)| (since, key));

        let mut steel_rem = steel_supply;
        let mut oil_rem = oil_supply;
        let mut factory_rem = working_factories;
        let mut steel_used = 0u32;
        let mut steel_idle = 0u32;
        let mut mach_used = 0u32;
        let mut mach_idle = 0u32;
        let oil_per_batch =
            crate::industry::oil_per_batch(player.techs.contains(&TechId::NuclearFission));
        let mut fabs = state
            .cities_of(p)
            .filter(|c| crate::industry::city_has_working_chip_fab(state, c))
            .count() as i32;
        let mut silicon = silicon_supply;
        let mut chips_left = 0;
        let mut chip_used = 0u32;
        let mut chip_idle = 0u32;

        for &(_, _, i) in &order {
            match ind_records[i].material {
                MG::Steel => {
                    steel_used += 1;
                    if steel_rem >= 1 {
                        steel_rem -= 1;
                        ind_records[i].idle = false;
                        ind_records[i].bottleneck = None;
                    } else {
                        ind_records[i].idle = true;
                        ind_records[i].bottleneck = Some(SB::Forge);
                        steel_idle += 1;
                    }
                }
                MG::Machines => {
                    mach_used += 1;
                    if factory_rem >= 1 && steel_rem >= 1 && oil_rem >= 1 {
                        factory_rem -= 1;
                        steel_rem -= 1;
                        oil_rem -= 1;
                        ind_records[i].idle = false;
                        ind_records[i].bottleneck = None;
                    } else {
                        ind_records[i].idle = true;
                        ind_records[i].bottleneck = Some(if factory_rem == 0 {
                            SB::Factory
                        } else if steel_rem == 0 {
                            SB::Steel
                        } else {
                            SB::Oil
                        });
                        mach_idle += 1;
                    }
                }
                MG::Microchips => {
                    chip_used += 1;
                    if chips_left == 0 {
                        let missing = if fabs == 0 {
                            Some(SB::ChipFab)
                        } else if silicon == 0 {
                            Some(SB::Silicon)
                        } else if factory_rem == 0 {
                            Some(SB::Factory)
                        } else if steel_rem == 0 {
                            Some(SB::Steel)
                        } else if oil_rem < oil_per_batch {
                            Some(SB::Oil)
                        } else {
                            None
                        };
                        if missing.is_some() {
                            ind_records[i].idle = true;
                            ind_records[i].bottleneck = missing;
                            chip_idle += 1;
                            continue;
                        }
                        fabs -= 1;
                        silicon -= 1;
                        factory_rem -= 1;
                        steel_rem -= 1;
                        oil_rem -= oil_per_batch;
                        mach_used += 1;
                        chips_left = crate::industry::MICROCHIPS_PER_FAB;
                    }
                    chips_left -= 1;
                }
                MG::Munitions => unreachable!(),
            }
        }

        let was_steel = player
            .industry_supply
            .iter()
            .filter(|r| r.material == MG::Steel && r.idle)
            .count() as u32;
        if steel_idle != was_steel {
            changes.push(Event::SteelShortage {
                player: p,
                idle: steel_idle,
                supplied: steel_supply,
                used: steel_used + mach_used,
            });
        }
        let was_mach = player
            .industry_supply
            .iter()
            .filter(|r| r.material == MG::Machines && r.idle)
            .count() as u32;
        let mach_covered = (mach_used - mach_idle) as i32;
        let mach_cap = mach_covered + factory_rem.min(steel_rem).min(oil_rem);
        if mach_idle != was_mach {
            changes.push(Event::MachinesShortage {
                player: p,
                idle: mach_idle,
                supplied: mach_cap,
                used: mach_used,
            });
        }
        let was_chip = player
            .industry_supply
            .iter()
            .filter(|r| r.material == MG::Microchips && r.idle)
            .count() as u32;
        if chip_idle != was_chip {
            let more = fabs
                .min(silicon)
                .min(factory_rem)
                .min(steel_rem)
                .min(oil_rem / oil_per_batch);
            changes.push(Event::MicrochipsShortage {
                player: p,
                idle: chip_idle,
                used: chip_used,
                supplied: (chip_used - chip_idle) as i32
                    + chips_left
                    + more * crate::industry::MICROCHIPS_PER_FAB,
            });
        }
    }

    ind_records.sort_by_key(|r| (r.user, r.material));
    let player_mut = state.player_mut(p);
    player_mut.supply = records;
    player_mut.industry_supply = ind_records;
    events.extend(changes);
}

/// What starting `item` in `city` would need that the owner lacks (pillar 5). The city's own
/// build in progress gives its supply back when it is replaced, so it doesn't count.
pub fn start_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    start_check(state, city, item)
}

/// `start_blocker`, worded or not (`economy::Reason`).
pub fn start_check<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
) -> Option<R> {
    start_check_with_supply(state, city, item, None)
}

pub(crate) fn start_check_with_supply<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    supply: Option<&ViewSupply>,
) -> Option<R> {
    let rules = state.setup.rule_experiments;
    if rules.industry {
        if crate::industry::is_processor(item) {
            return crate::industry::processor_blocker(state, city, item, Some(city.id), supply)
                .map(|reason| R::word(|| reason.into()));
        }
        if item == crate::industry::PLANT {
            return crate::industry::plant_blocker(state, city)
                .map(|reason| R::word(|| reason.into()));
        }
        if crate::industry::item_steel_need(item) {
            return crate::industry::steel_shortage::<R>(
                state,
                city.owner,
                Some(city.id),
                0,
                supply,
            );
        }
        if crate::industry::item_munitions_need(item)
            && let Some(reason) = crate::industry::munitions_shortage::<R>(
                state,
                city.owner,
                Some(city.id),
                0,
                supply,
            )
        {
            return Some(reason);
        }
        if crate::industry::item_microchips_need(item) {
            return crate::industry::microchips_shortage::<R>(
                state,
                city.owner,
                Some(city.id),
                0,
                0,
                0,
                supply,
            );
        }
        if crate::industry::item_machines_need(item) {
            return crate::industry::machines_shortage::<R>(
                state,
                city.owner,
                Some(city.id),
                0,
                0,
                supply,
            );
        }
    }
    if let Some(reason) = idle_lower_tier(state, city, item) {
        return Some(reason);
    }
    let need = item_need_in(rules, state.player(city.owner), item)?;
    shortage_after_with_supply(state, city.owner, need, Some(city.id), 0, supply)
}

/// Why `item` would stand idle in `city`: a tier below it is idle. Nobody builds or buys capacity
/// ahead of its supply (maintainer, 2026-12-29, #3967).
fn idle_lower_tier<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
) -> Option<R> {
    let ProductionItem::Building { building } = item else {
        return None;
    };
    let rules = state.setup.rule_experiments;
    let player = state.player(city.owner);
    let below = data::building_predecessor(building)?;
    let r = idle_tier_in(rules, player, city.id, below)?;
    Some(R::word(|| {
        let mut lower = below;
        while building_need_in(rules, player, lower) != Some(r)
            || !is_idle(
                player,
                SupplyUser::Building {
                    city: city.id,
                    building: lower,
                },
            )
        {
            lower = data::building_predecessor(lower).expect("an idle tier below");
        }
        let lower = data::building_name_for(player.faction, lower);
        let item = with_article_name(data::building_name_for(player.faction, building));
        let mut item = item.chars();
        let first = item.next().map(|c| c.to_ascii_uppercase()).unwrap_or('A');
        format!(
            "This city's {lower} is idle (no {}). {first}{} needs a working {lower}",
            name(r),
            item.as_str()
        )
    }))
}

/// A purchase is a new user too. Buying the build in progress takes over its held supply.
pub fn buy_blocker(state: &GameState, city: &City, item: ProductionItem) -> Option<String> {
    buy_check(state, city, item)
}

/// `buy_blocker`, worded or not (`economy::Reason`).
pub fn buy_check<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
) -> Option<R> {
    buy_check_with_supply(state, city, item, None)
}

pub(crate) fn buy_check_with_supply<R: crate::economy::Reason>(
    state: &GameState,
    city: &City,
    item: ProductionItem,
    supply: Option<&ViewSupply>,
) -> Option<R> {
    let rules = state.setup.rule_experiments;
    if rules.industry {
        if crate::industry::is_processor(item) {
            return crate::industry::processor_blocker(state, city, item, None, supply)
                .map(|reason| R::word(|| reason.into()));
        }
        if item == crate::industry::PLANT {
            return crate::industry::plant_check(state, city, false)
                .map(|reason| R::word(|| reason.into()));
        }
        // Buying a unit does NOT cancel `city.producing` (`rules/cities.rs`), so preserve any
        // active training reservation on `city` (`except = None`).
        if crate::industry::item_steel_need(item) {
            return crate::industry::steel_shortage::<R>(state, city.owner, None, 0, supply);
        }
        if crate::industry::item_munitions_need(item)
            && let Some(reason) =
                crate::industry::munitions_shortage::<R>(state, city.owner, None, 0, supply)
        {
            return Some(reason);
        }
        if crate::industry::item_microchips_need(item) {
            return crate::industry::microchips_shortage::<R>(
                state, city.owner, None, 0, 0, 0, supply,
            );
        }
        if crate::industry::item_machines_need(item) {
            return crate::industry::machines_shortage::<R>(state, city.owner, None, 0, 0, supply);
        }
    }
    // A build already in progress runs on with an idle tier below it, so it can be bought too.
    if city.producing != Some(item)
        && let Some(reason) = idle_lower_tier(state, city, item)
    {
        return Some(reason);
    }
    // In Industry mode, buying a unit does NOT cancel `city.producing`, so only buying a building
    // that matches `city.producing` releases its reservation.
    let except = if rules.industry {
        (matches!(item, ProductionItem::Building { .. }) && city.producing == Some(item))
            .then_some(city.id)
    } else {
        (city.producing == Some(item)).then_some(city.id)
    };
    let need = item_need_in(rules, state.player(city.owner), item)?;
    shortage_after_with_supply(state, city.owner, need, except, 0, supply)
}

/// Why an upgrade can't be supplied, with the same wording as production. `earlier` counts
/// upgrades earlier in the same order list that use the same resource.
pub fn upgrade_blocker(
    state: &GameState,
    p: PlayerId,
    unit: &Unit,
    to: UnitKind,
    earlier: i32,
) -> Option<String> {
    upgrade_blocker_with_supply(state, p, unit, to, earlier, None)
}

pub(crate) fn upgrade_blocker_with_supply(
    state: &GameState,
    p: PlayerId,
    unit: &Unit,
    to: UnitKind,
    earlier: i32,
    supply: Option<&ViewSupply>,
) -> Option<String> {
    upgrade_blocker_with_fn(state, p, unit, to, |_| earlier, supply)
}

/// Like [`upgrade_blocker_with_supply`], taking a per-resource `earlier` counter so dual-need
/// `industry` upgrades track each required material independently.
pub(crate) fn upgrade_blocker_with_fn(
    state: &GameState,
    p: PlayerId,
    unit: &Unit,
    to: UnitKind,
    earlier: impl Fn(Resource) -> i32,
    supply: Option<&ViewSupply>,
) -> Option<String> {
    let rules = state.setup.rule_experiments;
    if rules.industry {
        return crate::industry::upgrade_supply_check::<String>(
            state, p, unit.id, unit.kind, unit.siege, to, earlier, supply,
        );
    }
    let need = unit_upgrade_need_to_in(rules, unit, to)?;
    shortage_after_with_supply(state, p, need, None, earlier(need), supply)
}

/// Whether `unit` upgrading to `to` has enough supply, without formatting a reason string.
pub(crate) fn upgrade_has_supply_with(
    state: &GameState,
    p: PlayerId,
    unit: &Unit,
    to: UnitKind,
    earlier: impl Fn(Resource) -> i32,
    supply: Option<&ViewSupply>,
) -> bool {
    let rules = state.setup.rule_experiments;
    if rules.industry {
        return crate::industry::upgrade_supply_check::<crate::economy::Blocked>(
            state, p, unit.id, unit.kind, unit.siege, to, earlier, supply,
        )
        .is_none();
    }
    let Some(need) = unit_upgrade_need_to_in(rules, unit, to) else {
        return true;
    };
    if !known_to(state.setup.rule_experiments, need, &state.player(p).techs) {
        return false;
    }
    let avail = supply.map_or_else(
        || spare(state, p, need, None),
        |s| s.spare(state, p, need, None),
    );
    avail - earlier(need) >= 1
}

/// Additional rule-aware supply for the final form of a multi-step upgrade from `from` to `to`.
pub fn unit_upgrade_need_for(
    rules: crate::experiments::RuleExperiments,
    from: UnitKind,
    to: UnitKind,
) -> Option<Resource> {
    unit_need_in(rules, to).filter(|need| unit_need_in(rules, from) != Some(*need))
}

/// Additional supply for the final form of a multi-step upgrade.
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

/// "No Iron to spare: …" when no supply is left for one more user.
pub fn shortage<R: crate::economy::Reason>(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    except: Option<CityId>,
) -> Option<R> {
    shortage_after(state, p, resource, except, 0)
}

fn shortage_after<R: crate::economy::Reason>(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    except: Option<CityId>,
    earlier: i32,
) -> Option<R> {
    shortage_after_with_supply(state, p, resource, except, earlier, None)
}

pub(crate) fn shortage_after_with_supply<R: crate::economy::Reason>(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    except: Option<CityId>,
    earlier: i32,
    supply: Option<&ViewSupply>,
) -> Option<R> {
    let player = state.player(p);
    if !known_to(state.setup.rule_experiments, resource, &player.techs) {
        return Some(R::word(|| {
            let r = name(resource);
            let tech =
                revealed_by(state.setup.rule_experiments, resource).map_or("", data::tech_name);
            format!("Needs {r}: {tech} reveals {r} on the map")
        }));
    }
    if supply.map_or_else(
        || spare(state, p, resource, except),
        |s| s.spare(state, p, resource, except),
    ) - earlier
        >= 1
    {
        return None;
    }
    Some(R::word(|| {
        shortage_text(state, p, resource, except, earlier, supply)
    }))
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
/// build a Mine on one for +1 Iron." (each resource's own improvement: "an Oil Well" for Oil). With none yet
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
        "Bring another {r} deposit inside your borders, or build {} on one for +{mine_gain} {r}.",
        with_article_name(improvement_name(resource))
    )
}

fn zero_supply_reason(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    viewer: Option<PlayerId>,
) -> ShortageReason {
    let deposits = deposits_only(state, p, resource);
    let player = state.player(p);
    if !undelivered_imports(state, p, resource, viewer).is_empty() {
        ShortageReason::Undelivered
    } else if deposits > 0 {
        ShortageReason::LeasedOut
    } else if known_to(state.setup.rule_experiments, resource, &player.techs)
        && state
            .map
            .tiles
            .iter()
            .any(|t| t.owner == Some(p) && t.resource == Some(resource))
    {
        ShortageReason::InactiveDeposits
    } else {
        ShortageReason::NoDeposit
    }
}

fn shortage_text(
    state: &GameState,
    p: PlayerId,
    resource: Resource,
    except: Option<CityId>,
    _earlier: i32,
    view_supply: Option<&ViewSupply>,
) -> String {
    let r = name(resource);
    let supply =
        view_supply.map_or_else(|| supplied(state, p, resource), |s| s.supplied(p, resource));
    if supply == 0 {
        let leased =
            match zero_supply_reason(state, p, resource, view_supply.and_then(|s| s.viewer)) {
                ShortageReason::Undelivered => {
                    let text = undelivered_clause(state, p, resource, view_supply)
                        .expect("missing delivery");
                    return format!("Needs 1 {r}: {text}.");
                }
                ShortageReason::InactiveDeposits => {
                    return format!("Needs 1 {r}: your {r} deposits give no supply now.");
                }
                ShortageReason::LeasedOut => true,
                ShortageReason::NoDeposit => false,
            };
        let why = if leased {
            format!("all your {r} is leased out")
        } else {
            "you have none yet".into()
        };
        let player = state.player(p);
        return format!(
            "Needs 1 {r}: {why}. {}",
            fix_clause(
                resource,
                leased,
                mine_supply_gain_for(
                    state.setup.rule_experiments,
                    player.faction,
                    &player.techs,
                    resource,
                )
            )
        );
    }
    if let Some(text) = undelivered_clause(state, p, resource, view_supply) {
        return format!("No {r} to spare: {text}.");
    }
    let held = reserved(state, p, resource, except);
    let mut text = format!("No {r} to spare: all {supply} of your {r} are in use.");
    if !held.is_empty() {
        let names: Vec<String> = held
            .chunk_by(|a, b| a == b)
            .map(|pair| &pair[0])
            .map(|(c, item)| {
                format!(
                    "the {} being built in {}",
                    crate::rules::cities::item_name_for(state.player(p).faction, *item),
                    state.cities[c].name
                )
            })
            .collect();
        text.push_str(&format!(
            " {} {} held for {}.",
            held.len(),
            if held.len() == 1 { "is" } else { "are" },
            names.join(" and ")
        ));
    }
    text.push(' ');
    let player = state.player(p);
    text.push_str(&fix_clause(
        resource,
        true,
        mine_supply_gain_for(
            state.setup.rule_experiments,
            player.faction,
            &player.techs,
            resource,
        ),
    ));
    text
}

/// Supply per (player, resource, city), used to announce newly supplying deposits.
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

/// Team-private report lines: "Iron found near Brasslock: +2 Iron supply", and a reveal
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

/// One strategic supply as its owner sees it (the top bar chip "Iron 5 / 6" and its tooltip).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyView {
    pub resource: Resource,
    pub revealed_by: Option<TechId>,
    /// The viewer knows the revealing technology.
    pub revealed: bool,
    /// What the deposits give, one line per deposit ("Iron near Lugano, with a Mine": 3).
    pub supplied: Breakdown,
    /// The same deposits as data, in map order, so the UI can name each by its tile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deposits: Vec<DepositView>,
    /// What uses it, one line per building or group of units ("Forge in Lugano": 1).
    pub used: Breakdown,
    /// Users short of supply, newest first: they yield nothing (buildings) or fight weaker
    /// (units) until supply returns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub idle: Vec<String>,
    /// Imports the viewer's deals promise that don't arrive this turn, by seller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undelivered: Vec<UndeliveredImport>,
    /// Builds in progress holding supply for when they finish ("Forge in Bern").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<String>,
    /// Supply left for one more user: supplied − used − held.
    pub spare: i32,
}

fn user_label(state: &GameState, user: SupplyUser) -> String {
    match user {
        SupplyUser::Building { city, building } => {
            let faction = state
                .cities
                .get(&city)
                .map_or(Faction::Byzantium, |c| state.player(c.owner).faction);
            format!(
                "{} in {}",
                data::building_name_for(faction, building),
                city_name(state, Some(city))
            )
        }
        SupplyUser::Unit { unit } | SupplyUser::Machines { unit } => {
            state.units.get(&unit).map_or_else(
                || {
                    state.aircraft.iter().find(|a| a.id == unit).map_or_else(
                        || "Unit".into(),
                        |a| {
                            let owner = state.cities[&a.city].owner;
                            data::unit_name_for(state.player(owner).faction, a.kind).to_string()
                        },
                    )
                },
                |u| data::unit_name_for(state.made_by(u), u.kind).to_string(),
            )
        }
        SupplyUser::Siege { unit } => state.units.get(&unit).map_or_else(
            || "Siege".into(),
            |u| {
                format!(
                    "{} with Siege",
                    data::unit_name_for(state.made_by(u), u.kind)
                )
            },
        ),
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
    /// The deposit's owning city is an ungarrisoned `Occupied` or `Pending` outpost, cutting its supply to 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unguarded_outpost: bool,
    pub supply: i32,
}

pub fn supply_views(state: &GameState, p: PlayerId) -> Vec<SupplyView> {
    let state = &*crate::deal_start::DealStart::carried(state, p);
    supply_views_detail(state, p, None, true)
}

pub(crate) fn supply_views_detail(
    state: &GameState,
    p: PlayerId,
    view_supply: Option<&ViewSupply>,
    full: bool,
) -> Vec<SupplyView> {
    let player = state.player(p);
    let rules = state.setup.rule_experiments;
    let map_deposits = |list: &[Deposit], resource: Resource| -> Vec<DepositView> {
        list.iter()
            .filter(|d| d.resource == resource)
            .map(|d| DepositView {
                hex: d.at,
                city: d.city,
                mined: d.mined,
                pillaged: d.pillaged,
                blocked: d.blocked,
                unguarded_outpost: d.unguarded_outpost,
                supply: if d.blocked || d.unguarded_outpost {
                    0
                } else {
                    deposit_supply_for(rules, player.faction, &player.techs, resource, d.mined)
                },
            })
            .collect()
    };
    if !full {
        let owned_supply;
        let vs = match view_supply {
            Some(vs) => {
                debug_assert_eq!(vs.player, p);
                vs
            }
            None => {
                owned_supply = ViewSupply::visible(state, p);
                &owned_supply
            }
        };
        return Resource::STRATEGIC
            .into_iter()
            .map(|resource| {
                let supplied_total = vs.supplied[resource as usize];
                let used_total = vs.in_use[resource as usize];
                let reserved_total = vs.reserved[resource as usize];
                let idle_count = player
                    .supply
                    .iter()
                    .filter(|x| x.resource == resource && x.idle)
                    .count();
                SupplyView {
                    deposits: map_deposits(&vs.deposits, resource),
                    resource,
                    revealed_by: revealed_by(state.setup.rule_experiments, resource),
                    revealed: known_to(state.setup.rule_experiments, resource, &player.techs),
                    spare: supplied_total - used_total - reserved_total,
                    supplied: Breakdown {
                        total: supplied_total,
                        parts: Vec::new(),
                    },
                    used: Breakdown {
                        total: used_total,
                        parts: Vec::new(),
                    },
                    idle: vec![String::new(); idle_count],
                    held: Vec::new(),
                    undelivered: undelivered_imports(state, p, resource, Some(p)),
                }
            })
            .collect();
    }
    let owned_deposits;
    let deposits: &[Deposit] = match view_supply {
        Some(vs) => {
            debug_assert_eq!(vs.player, p);
            &vs.deposits
        }
        None => {
            owned_deposits = deposits(state, p);
            &owned_deposits
        }
    };
    let users = current_users(state, p);
    let transfers = effective_resource_transfers_visible(state, p);
    Resource::STRATEGIC
        .into_iter()
        .map(|resource| {
            let r = name(resource);
            let mut supplied = Breakdown::default();
            for d in deposits.iter().filter(|d| d.resource == resource) {
                if d.blocked {
                    supplied.parts.push((
                        format!("{r} near {} (enemy on tile)", city_name(state, d.city)),
                        0,
                    ));
                } else if d.unguarded_outpost {
                    supplied.parts.push((
                        format!(
                            "{r} near {} (outpost needs garrison)",
                            city_name(state, d.city)
                        ),
                        0,
                    ));
                } else {
                    let suffix = if d.pillaged {
                        format!(" ({} pillaged)", improvement_name(resource))
                    } else if d.mined {
                        if rules.industry
                            && resource == Resource::Iron
                            && player.techs.contains(&TechId::SteamPower)
                        {
                            format!(
                                ", with {} (Steam Power)",
                                with_article_name(improvement_name(resource))
                            )
                        } else {
                            format!(", with {}", with_article_name(improvement_name(resource)))
                        }
                    } else {
                        String::new()
                    };
                    supplied.add(
                        format!("{r} near {}{suffix}", city_name(state, d.city)),
                        deposit_supply_for(rules, player.faction, &player.techs, resource, d.mined),
                    );
                }
            }
            let synthetic = synthetic_supply(state, p, resource, &player.supply);
            if synthetic > 0 {
                supplied.add("Synthetic ammonia (Haber–Bosch)".to_string(), synthetic);
            }
            for &(from, to, res, amount, turns_left) in &transfers {
                if res != resource {
                    continue;
                }
                let turns_word = if turns_left == 1 { "turn" } else { "turns" };
                if to == p {
                    supplied.add(
                        format!(
                            "Imported from {} ({turns_left} {turns_word})",
                            data::faction_name(state.player(from).faction)
                        ),
                        amount,
                    );
                } else if from == p {
                    supplied.add(
                        format!(
                            "Exported to {} ({turns_left} {turns_word})",
                            data::faction_name(state.player(to).faction)
                        ),
                        -amount,
                    );
                }
            }
            let mut used = Breakdown::default();
            let fabs = fab_use(state, p, resource);
            if fabs > 0 {
                used.add("Chip Fabs", fabs);
            }
            let mut units: BTreeMap<String, i32> = BTreeMap::new();
            for (user, res) in users.iter() {
                if *res != resource {
                    continue;
                }
                match user {
                    SupplyUser::Building { .. } => used.add(user_label(state, *user), 1),
                    SupplyUser::Unit { .. }
                    | SupplyUser::Siege { .. }
                    | SupplyUser::Machines { .. } => {
                        *units.entry(user_label(state, *user)).or_default() += 1
                    }
                }
            }
            if rules.industry {
                for u in state.units_of(p) {
                    if unit_uses_resource_in(rules, u.kind, resource) {
                        *units
                            .entry(data::unit_name_for(state.made_by(u), u.kind).to_string())
                            .or_default() += 1;
                    }
                }
                if matches!(resource, Resource::Niter | Resource::Coal | Resource::Oil) {
                    for a in &state.aircraft {
                        if state.cities.get(&a.city).is_some_and(|c| c.owner == p)
                            && unit_uses_resource_in(rules, a.kind, resource)
                        {
                            *units
                                .entry(data::unit_name_for(player.faction, a.kind).to_string())
                                .or_default() += 1;
                        }
                    }
                }
            }
            for (label, n) in units {
                used.add(
                    if n == 1 {
                        label
                    } else {
                        format!("{label} ×{n}")
                    },
                    n,
                );
            }
            let mut idle: Vec<&SupplyRecord> = player
                .supply
                .iter()
                .filter(|x| x.resource == resource && x.idle)
                .collect();
            idle.sort_by_key(|x| std::cmp::Reverse((x.since, supply_priority_key(x.user))));
            let reserved_items = reserved(state, p, resource, None);
            let reserved_len = reserved_items.len() as i32;
            let held: Vec<String> = reserved_items
                .into_iter()
                .map(|(c, item)| {
                    if rules.industry && crate::industry::item_microchips_need(item) {
                        return format!("Chip Fab batch for {}", state.cities[&c].name);
                    }
                    format!(
                        "{} in {}",
                        crate::rules::cities::item_name_for(state.player(p).faction, item),
                        state.cities[&c].name
                    )
                })
                .collect();
            SupplyView {
                deposits: map_deposits(deposits, resource),
                resource,
                revealed_by: revealed_by(state.setup.rule_experiments, resource),
                revealed: known_to(state.setup.rule_experiments, resource, &player.techs),
                spare: supplied.total - used.total - reserved_len,
                supplied,
                used,
                idle: idle.iter().map(|x| user_label(state, x.user)).collect(),
                held,
                undelivered: undelivered_imports(state, p, resource, Some(p)),
            }
        })
        .collect()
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
