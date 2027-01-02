//! Tile improvements (playtest 8, user decision 2026-10-04; non-resource terrain improvements
//! added in rules 82, #526): no Builder units. A city builds an improvement as a production item
//! that names one tile it owns and works. A resource tile yields its bonus only once improved,
//! eligible non-resource terrain can also be improved, and tile improvements upgrade by themselves
//! with technology (no re-building).
//!
//! The rules in one place:
//! - Resource improvements: Farm (Wheat), Pasture (Cattle), Quarry (Stone), Mine (Copper, Iron,
//!   Coal), Saltpetre Works (Niter), Oil Well (Oil), Quartz Mine (Silicon). A hidden strategic
//!   deposit cannot be targeted as a resource improvement until revealed.
//! - Non-resource terrain improvements (rules 82, updated rules 87): Farm on bare Grassland/Plains
//!   (Irrigation, +1 Food), Mine on bare Hills (Bronze Working, +1 Production;
//!   `Tile::terrain_improvement` records the built terrain kind so on hidden-resource reveal or
//!   ownership transfer, a matching kind carries over — bare-Hill Mine -> Iron/Coal Mine — while a
//!   mismatched terrain improvement keeps paying its terrain yield without granting free resource
//!   yields or income until replaced by building the resource works), Lumber Mill on Forest
//!   (Machinery, +1 Production), and Aquaculture on Coast (Green Revolution, +1 Food,
//!   un-pillageable). Non-resource terrain improvements do not auto-upgrade and do not gain the
//!   Railways Mine bonus.
//! - The target tile belongs to the building city and lies within its reach (`capital_supply::reach_of`) (only
//!   worked tiles can be improved; tiles claimed beyond that block rivals and yield nothing).
//! - An improved resource tile yields its resource bonus, plus its upgrade bonus once the owner
//!   knows the improvement's upgrade technology (`upgrade_tech`).
//! - Stockpile income: a known strategic deposit inside the borders pays 1 a turn once it has
//!   its Mine (`resources::SUPPLY_PER_MINE`; Germany gets double).
//! - Razing a city or founding a city on an improved tile clears `Tile::improved`; a captured
//!   city's improved land passes to the captor.

use crate::data;
use crate::economy;
use crate::hex::Hex;
use crate::resources::{self, Resource};
use crate::state::{City, GameState, Tile};
use crate::types::*;

impl ImprovementKind {
    pub const ALL: [ImprovementKind; 10] = [
        ImprovementKind::Farm,
        ImprovementKind::Pasture,
        ImprovementKind::Quarry,
        ImprovementKind::Mine,
        ImprovementKind::LumberMill,
        ImprovementKind::Aquaculture,
        ImprovementKind::FishingBoats,
        ImprovementKind::SaltpetreWorks,
        ImprovementKind::OilWell,
        ImprovementKind::QuartzMine,
    ];
}

/// The improvement a resource needs.
pub fn kind_for(resource: Resource) -> ImprovementKind {
    match resource {
        Resource::Wheat => ImprovementKind::Farm,
        Resource::Cattle => ImprovementKind::Pasture,
        Resource::Stone => ImprovementKind::Quarry,
        Resource::Copper | Resource::Iron | Resource::Coal => ImprovementKind::Mine,
        Resource::Fish => ImprovementKind::FishingBoats,
        Resource::Niter => ImprovementKind::SaltpetreWorks,
        Resource::Oil => ImprovementKind::OilWell,
        Resource::Silicon => ImprovementKind::QuartzMine,
    }
}

/// The non-resource improvement a terrain type supports, if any.
/// Desert, Tundra, Ocean, and Mountain remain un-improvable without a resource.
pub fn terrain_kind(terrain: Terrain) -> Option<ImprovementKind> {
    match terrain {
        Terrain::Grassland | Terrain::Plains => Some(ImprovementKind::Farm),
        Terrain::Hills => Some(ImprovementKind::Mine),
        Terrain::Forest => Some(ImprovementKind::LumberMill),
        Terrain::Coast => Some(ImprovementKind::Aquaculture),
        Terrain::Desert | Terrain::Tundra | Terrain::Ocean | Terrain::Mountains => None,
    }
}

/// The technology required to build `kind` on a non-resource tile.
/// Resource improvements do not require an extra unlock tech once the resource is known.
pub fn terrain_unlock_tech(kind: ImprovementKind) -> Option<TechId> {
    match kind {
        ImprovementKind::Farm => Some(TechId::Irrigation),
        ImprovementKind::Mine => Some(TechId::BronzeWorking),
        ImprovementKind::LumberMill => Some(TechId::Machinery),
        ImprovementKind::Aquaculture => Some(TechId::GreenRevolution),
        ImprovementKind::Pasture
        | ImprovementKind::Quarry
        | ImprovementKind::FishingBoats
        | ImprovementKind::SaltpetreWorks
        | ImprovementKind::OilWell
        | ImprovementKind::QuartzMine => None,
    }
}

/// The improvement kind applicable to `tile` given `knows`: the known resource's improvement,
/// or the terrain's non-resource improvement when no known resource sits on the tile.
pub fn kind_for_tile(
    rules: crate::experiments::RuleExperiments,
    tile: &Tile,
    knows: impl Fn(TechId) -> bool,
) -> Option<ImprovementKind> {
    if let Some(r) = tile
        .resource
        .filter(|r| resources::known(rules, *r, &knows))
    {
        Some(kind_for(r))
    } else {
        terrain_kind(tile.terrain)
    }
}

/// Whether `tile`'s improvement satisfies `resource` (either built as a resource improvement,
/// or a matching terrain improvement such as a bare-Hill Mine on Iron/Coal).
pub fn has_resource_improvement(tile: &Tile, resource: Resource) -> bool {
    tile.improved
        && tile
            .terrain_improvement
            .is_none_or(|k| k == kind_for(resource))
}

/// The improvement kind standing on `tile` in `state` given an explicit `terrain_improvement`
/// record (live tile or fogged `TileMemory`). When a mismatched terrain improvement sits on a
/// revealed resource (e.g. a Farm on Oil), returns the standing terrain improvement until the
/// resource improvement is built over it.
pub fn tile_kind_with(
    state: &GameState,
    tile: &Tile,
    terrain_improvement: Option<ImprovementKind>,
) -> Option<ImprovementKind> {
    if let Some(kind) = terrain_improvement {
        return Some(kind);
    }
    // Still remembered from before the deposit ran out.
    if let Some(r) = tile.emptied.filter(|_| tile.resource.is_none()) {
        return Some(kind_for(r));
    }
    if let Some(owner) = tile.owner {
        let techs = &state.player(owner).techs;
        kind_for_tile(state.setup.rule_experiments, tile, |tech| {
            techs.contains(&tech)
        })
    } else {
        tile.resource
            .map(kind_for)
            .or_else(|| terrain_kind(tile.terrain))
    }
}

/// The improvement kind standing on `tile` in `state`, resolved from its owner's tech knowledge
/// (so hidden strategic resources are not leaked before their owner reveals them).
pub fn tile_kind(state: &GameState, tile: &Tile) -> Option<ImprovementKind> {
    tile_kind_with(state, tile, tile.terrain_improvement)
}

/// The improvement's name before and after its upgrade.
pub fn name(kind: ImprovementKind, upgraded: bool) -> &'static str {
    match (kind, upgraded) {
        (ImprovementKind::Farm, false) => "Farm",
        (ImprovementKind::Farm, true) => "Irrigated Farm",
        (ImprovementKind::Pasture, false) => "Pasture",
        (ImprovementKind::Pasture, true) => "Ranch",
        (ImprovementKind::Quarry, false) => "Quarry",
        (ImprovementKind::Quarry, true) => "Deep Quarry",
        (ImprovementKind::Mine, false) => "Mine",
        (ImprovementKind::Mine, true) => "Deep Mine",
        (ImprovementKind::LumberMill, _) => "Lumber Mill",
        (ImprovementKind::Aquaculture, _) => "Aquaculture",
        (ImprovementKind::FishingBoats, false) => "Fishing Boats",
        (ImprovementKind::FishingBoats, true) => "Aquaculture",
        // The later eras' improvements come after Iron Working, so their upgrade is built in.
        (ImprovementKind::SaltpetreWorks, _) => "Saltpetre Works",
        (ImprovementKind::OilWell, _) => "Oil Well",
        (ImprovementKind::QuartzMine, _) => "Quartz Mine",
    }
}

/// Production cost, before faction premiums (flat cost; no anti-spam scaling).
pub fn base_cost(kind: ImprovementKind) -> i32 {
    match kind {
        ImprovementKind::Farm
        | ImprovementKind::Pasture
        | ImprovementKind::Quarry
        | ImprovementKind::FishingBoats => 30,
        ImprovementKind::Mine
        | ImprovementKind::LumberMill
        | ImprovementKind::Aquaculture
        | ImprovementKind::SaltpetreWorks
        | ImprovementKind::OilWell
        | ImprovementKind::QuartzMine => 40,
    }
}

/// The technology that upgrades this improvement in place, if any.
pub fn upgrade_tech(kind: ImprovementKind) -> Option<TechId> {
    match kind {
        ImprovementKind::Farm | ImprovementKind::Pasture => Some(TechId::CropRotation),
        ImprovementKind::Quarry => Some(TechId::Masonry),
        ImprovementKind::FishingBoats => Some(TechId::GreenRevolution),
        ImprovementKind::OilWell => Some(TechId::Combustion),
        ImprovementKind::Mine | ImprovementKind::SaltpetreWorks | ImprovementKind::QuartzMine => {
            Some(TechId::IronWorking)
        }
        ImprovementKind::LumberMill | ImprovementKind::Aquaculture => None,
    }
}

/// Whether an owner with this knowledge has the upgraded version.
pub fn upgraded(kind: ImprovementKind, knows: impl Fn(TechId) -> bool) -> bool {
    upgrade_tech(kind).is_some_and(knows)
}

/// Whether `Railways` adds +1 Production to the improved form of `resource` (Mines and Quartz Mines).
pub fn railways_boosts_resource(resource: Resource) -> bool {
    matches!(
        resource,
        Resource::Copper | Resource::Iron | Resource::Coal | Resource::Silicon
    )
}

/// Base yield added by a non-resource terrain improvement (+1 in all cases, rules 87).
pub fn terrain_base_yields(kind: ImprovementKind) -> Yields {
    match kind {
        ImprovementKind::Farm | ImprovementKind::Aquaculture => Yields::new(1, 0, 0, 0),
        ImprovementKind::Mine | ImprovementKind::LumberMill => Yields::new(0, 1, 0, 0),
        _ => Yields::ZERO,
    }
}

/// Extra yield added to a non-resource terrain improvement on tech upgrade (none in rules 87).
pub fn terrain_upgrade_yields(_kind: ImprovementKind) -> Yields {
    Yields::ZERO
}

/// Total yield added by an improved non-resource terrain tile for an owner with `knows`.
pub fn terrain_yields(kind: ImprovementKind, _knows: impl Fn(TechId) -> bool) -> Yields {
    terrain_base_yields(kind)
}

/// The upgrade's extra yield: one more of the resource's main yield.
pub fn upgrade_yields(resource: Resource) -> Yields {
    if resource == Resource::Oil {
        return Yields::new(0, 0, 1, 0);
    }
    let b = resources::stats(resource).bonus;
    if b.food > 0 {
        Yields::new(1, 0, 0, 0)
    } else if b.production > 0 {
        Yields::new(0, 1, 0, 0)
    } else {
        Yields::new(0, 0, 1, 0)
    }
}

/// The technology that adds +1 Production to the improved form of `resource`: Steam Power on
/// Mines and Quartz Mines, Horsemanship on Pastures (draught animals).
pub fn production_bonus_tech(resource: Resource) -> Option<TechId> {
    if railways_boosts_resource(resource) {
        Some(TechId::SteamPower)
    } else if kind_for(resource) == ImprovementKind::Pasture {
        Some(TechId::Horsemanship)
    } else {
        None
    }
}

/// What an improved resource adds to its tile for an owner with this knowledge.
pub fn resource_yields(
    rules: crate::experiments::RuleExperiments,
    resource: Resource,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if !resources::known(rules, resource, &knows) {
        return Yields::ZERO;
    }
    let mut y = resources::stats(resource).bonus;
    if upgraded(kind_for(resource), &knows) {
        y += upgrade_yields(resource);
    }
    if production_bonus_tech(resource).is_some_and(&knows) {
        y.production += 1;
    }
    y
}

/// Health restored when pillaging a Farm or Pasture (capped at `data::UNIT_HP`).
pub const PILLAGE_HEAL: i32 = 50;
/// Instant Gold per `(era + 1)` when pillaging a Quarry, Mine, Lumber Mill, Saltpetre Works, Oil Well, or Quartz Mine.
pub const PILLAGE_GOLD_PER_ERA: i32 = 25;

/// Payout for pillaging `kind` as a raider in 0-based `era`: `(heal, gold)`.
pub fn pillage_payout(kind: ImprovementKind, era: u8) -> (i32, i32) {
    match kind {
        ImprovementKind::Farm | ImprovementKind::Pasture => (PILLAGE_HEAL, 0),
        ImprovementKind::Quarry
        | ImprovementKind::Mine
        | ImprovementKind::LumberMill
        | ImprovementKind::SaltpetreWorks
        | ImprovementKind::OilWell
        | ImprovementKind::QuartzMine => (0, PILLAGE_GOLD_PER_ERA * (i32::from(era) + 1)),
        ImprovementKind::Aquaculture | ImprovementKind::FishingBoats => (0, 0),
    }
}

/// Whether building `kind` on `tile` is repairing a matching pillaged improvement (half cost).
/// Replacing a pillaged mismatched terrain improvement with a resource improvement is a new build.
pub fn is_repair_kind(state: &GameState, tile: Hex, kind: ImprovementKind) -> bool {
    state
        .map
        .get(tile)
        .is_some_and(|t| t.improved && t.pillaged && tile_kind(state, t) == Some(kind))
}

/// Extra yields from a tile's improvement (resource or non-resource terrain).
/// A city centre counts as improving its own resource, but never counts as a terrain improvement.
/// When a mismatched terrain improvement sits on a revealed resource (e.g. a Farm on Oil), the
/// tile keeps paying its terrain improvement yield until the resource improvement is built over it.
pub fn tile_improvement_yields(
    rules: crate::experiments::RuleExperiments,
    tile: &Tile,
    centre: bool,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if let Some(r) = tile
        .resource
        .filter(|r| resources::known(rules, *r, &knows))
    {
        if centre || (has_resource_improvement(tile, r) && !tile.pillaged) {
            return resource_yields(rules, r, knows);
        }
        if !centre
            && tile.improved
            && !tile.pillaged
            && let Some(kind) = tile.terrain_improvement
        {
            return terrain_yields(kind, knows);
        }
        return Yields::ZERO;
    }
    if !centre
        && tile.improved
        && !tile.pillaged
        && let Some(kind) = tile
            .terrain_improvement
            .or_else(|| terrain_kind(tile.terrain))
    {
        return terrain_yields(kind, knows);
    }
    Yields::ZERO
}

/// Why `city` can't build `kind` on `tile`, or `None` when it can.
pub fn blocker(state: &GameState, city: &City, kind: ImprovementKind, tile: Hex) -> Option<String> {
    check(state, city, kind, tile)
}

/// `blocker`, worded or not (`economy::Reason`).
pub fn check<R: economy::Reason>(
    state: &GameState,
    city: &City,
    kind: ImprovementKind,
    tile: Hex,
) -> Option<R> {
    let Some(t) = state.map.get(tile) else {
        return Some(R::word(|| "That tile is off the map".into()));
    };
    if t.city != Some(city.id) || t.owner != Some(city.owner) {
        return Some(R::word(|| {
            format!("That tile isn't owned by {}", city.name)
        }));
    }
    let reach = crate::capital_supply::reach_of(state, city);
    if tile == city.pos || tile.distance(city.pos) > reach {
        return Some(R::word(|| {
            format!(
                "Only worked tiles can be improved: within {reach} tiles of {}",
                city.name
            )
        }));
    }
    let player = state.player(city.owner);
    let known_resource = t
        .resource
        .filter(|r| resources::known_to(state.setup.rule_experiments, *r, &player.techs));
    tile_improvement_check(
        t.terrain,
        known_resource,
        t.landmark.is_some(),
        t.improved,
        t.pillaged,
        t.terrain_improvement,
        kind,
        |tech| player.techs.contains(&tech),
    )
}

/// Pure tile-level improvement legality check shared by [`check`] (core) and client-side
/// production forecasts (`crates/client/src/plan.rs`). Caller checks map bounds, city ownership,
/// and work radius (`tile != city.pos && tile.distance(city.pos) <= capital_supply::reach_of(..)`).
#[allow(clippy::too_many_arguments)]
pub fn tile_improvement_check<R: economy::Reason>(
    terrain: Terrain,
    known_resource: Option<Resource>,
    has_landmark: bool,
    improved: bool,
    pillaged: bool,
    terrain_improvement: Option<ImprovementKind>,
    kind: ImprovementKind,
    knows: impl Fn(TechId) -> bool,
) -> Option<R> {
    if has_landmark {
        return Some(R::word(|| "A wonder occupies that tile".into()));
    }
    if let Some(resource) = known_resource {
        if kind_for(resource) != kind {
            return Some(R::word(|| {
                format!(
                    "{} needs a {}, not a {}",
                    resources::name(resource),
                    name(kind_for(resource), false),
                    name(kind, false)
                )
            }));
        }
        if improved && terrain_improvement.is_none_or(|k| k == kind_for(resource)) && !pillaged {
            return Some(R::word(|| {
                format!("{} is already improved", resources::name(resource))
            }));
        }
        return None;
    }
    let Some(expected) = terrain_kind(terrain) else {
        return Some(R::word(|| "That terrain cannot be improved".into()));
    };
    if expected != kind {
        return Some(R::word(|| {
            format!(
                "That tile needs a {}, not a {}",
                name(expected, false),
                name(kind, false)
            )
        }));
    }
    if let Some(tech) = terrain_unlock_tech(kind)
        && !knows(tech)
    {
        return Some(R::word(|| {
            format!(
                "Requires {} to build {}",
                data::tech_name(tech),
                name(kind, false)
            )
        }));
    }
    if improved && !pillaged {
        return Some(R::word(|| "That tile is already improved".into()));
    }
    None
}

/// Whether `item` would give `owner` nothing it can use, so the city panel leaves it out. Egypt
/// (the Nile) has no Production: the Quarry, the bare-Hill Mine and the Lumber Mill give it
/// Pure yield-nothingness check for an improvement given rules, faction, tech predicate, and
/// matching known resource (if any). Shared by [`gives_nothing`] and client-side province
/// scheduling (`crates/client/src/plan.rs`).
pub fn gives_nothing_for(
    rules: crate::experiments::RuleExperiments,
    faction: Faction,
    knows: impl Fn(TechId) -> bool,
    known_resource: Option<Resource>,
    improvement: ImprovementKind,
) -> bool {
    let no_production = faction == Faction::Egypt && rules.egypt_nile();
    let no_gold = data::no_gold_rules(rules.faction_rules_off, faction);
    if !no_production && !no_gold {
        return false;
    }
    let resource = known_resource.filter(|r| kind_for(*r) == improvement);
    if resource.is_some_and(resources::is_strategic) {
        return false;
    }
    let mut y = match resource {
        Some(r) => resource_yields(rules, r, knows),
        None => terrain_yields(improvement, knows),
    };
    if no_production {
        y.production = 0;
    }
    if no_gold {
        y.gold = 0;
    }
    y == Yields::ZERO
}

/// True when `item` is an improvement that yields nothing for `owner` under faction rules: Egypt
/// (The Nile) turns Production off, so a bare-Hill Mine, Quarry or Lumber Mill adds nothing; a Mine
/// on Iron or Coal still supplies its resource. The Inca (Mit'a) have no Gold: a Copper Mine gives
/// them nothing until Steam Power adds Production to it. View-only: the order stays legal.
pub fn gives_nothing(state: &GameState, owner: PlayerId, item: ProductionItem) -> bool {
    let ProductionItem::Improvement { improvement, tile } = item else {
        return false;
    };
    let player = state.player(owner);
    let knows = |tech: TechId| player.techs.contains(&tech);
    let known_resource = state
        .map
        .get(tile)
        .and_then(|t| t.resource)
        .filter(|r| resources::known(state.setup.rule_experiments, *r, knows));
    gives_nothing_for(
        state.setup.rule_experiments,
        player.faction,
        knows,
        known_resource,
        improvement,
    )
}

/// Every improvement this city could build or repair now, nearest ring first then hex order:
/// its worked tiles (known resource or eligible non-resource terrain) that are unoccupied and
/// either unimproved, pillaged, or holding a mismatched terrain improvement under a newly revealed
/// resource.
pub fn candidates(state: &GameState, city: &City) -> Vec<ProductionItem> {
    let techs = &state.player(city.owner).techs;
    let knows = |t: TechId| techs.contains(&t);
    let mut hexes: Vec<(i32, Hex, ImprovementKind)> = Vec::new();
    for h in city
        .pos
        .within_iter(crate::capital_supply::reach_of(state, city))
    {
        let Some(tile) = state.map.get(h) else {
            continue;
        };
        if tile.owner != Some(city.owner) {
            continue;
        }
        let Some(kind) = kind_for_tile(state.setup.rule_experiments, tile, knows) else {
            continue;
        };
        if check::<economy::Blocked>(state, city, kind, h).is_none() {
            hexes.push((h.distance(city.pos), h, kind));
        }
    }
    hexes.sort_unstable_by_key(|&(d, h, _)| (d, h));
    hexes
        .into_iter()
        .map(|(_, tile, improvement)| ProductionItem::Improvement { improvement, tile })
        .collect()
}

/// The tile at `tile` as it would look once `kind` completes, without mutating `state`.
pub(crate) fn completed_tile(
    state: &GameState,
    tile: Hex,
    kind: ImprovementKind,
) -> Option<crate::state::Tile> {
    let mut t = state.map.get(tile)?.clone();
    let is_resource = t.resource.is_some_and(|r| {
        let known = t.owner.is_none_or(|o| {
            resources::known_to(state.setup.rule_experiments, r, &state.player(o).techs)
        });
        known && kind_for(r) == kind
    });
    t.improved = true;
    t.pillaged = false;
    t.terrain_improvement = if is_resource { None } else { Some(kind) };
    Some(t)
}

/// Mark `tile` improved with `kind` and clear any pillaged state (the completed item).
/// Records `terrain_improvement` when built as a non-resource terrain improvement, and clears it
/// when built as a resource improvement.
pub fn complete_kind(state: &mut GameState, tile: Hex, kind: ImprovementKind) {
    if let Some(done) = completed_tile(state, tile, kind)
        && let Some(t) = state.map.get_mut(tile)
    {
        *t = done;
    }
}

/// Mark the tile improved using its owner's applicable improvement kind (convenience for tests).
pub fn complete(state: &mut GameState, tile: Hex) {
    let kind = state.map.get(tile).and_then(|t| {
        if let Some(owner) = t.owner {
            let techs = &state.player(owner).techs;
            kind_for_tile(state.setup.rule_experiments, t, |tech| {
                techs.contains(&tech)
            })
        } else {
            t.resource.map(kind_for).or_else(|| terrain_kind(t.terrain))
        }
    });
    if let Some(kind) = kind {
        complete_kind(state, tile, kind);
    } else if let Some(t) = state.map.get_mut(tile) {
        t.improved = true;
        t.pillaged = false;
    }
}

#[cfg(test)]
mod tests;
