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
//! - Non-resource terrain improvements (rules 82): Farm on bare Grassland/Plains (Irrigation ->
//!   Crop Rotation), Mine on bare Hills (Bronze Working -> Iron Working, plus +1 Production with
//!   Railways; `Tile::terrain_improvement` records the built terrain kind so on hidden-resource
//!   reveal or ownership transfer, a matching kind carries over — bare-Hill Mine -> Iron/Coal Mine
//!   — while a mismatched terrain improvement keeps paying its terrain yield without granting free
//!   resource yields or supply until replaced by building the resource works), Lumber Mill on
//!   Forest (Machinery -> Railways), and Aquaculture on Coast (Green Revolution, +2 Food,
//!   un-pillageable).
//! - The target tile belongs to the building city and lies within `CITY_WORK_RADIUS` of it (only
//!   worked tiles can be improved; tiles claimed beyond that block rivals and yield nothing).
//! - An improved tile yields its improvement/resource bonus, plus its upgrade bonus once the owner
//!   knows the improvement's upgrade technology (`upgrade_tech`).
//! - Supply: a known strategic deposit inside the borders supplies 2, and a Mine on it adds 1
//!   (`resources::SUPPLY_PER_MINE`, or +2 for Germany).
//! - Razing a city or founding a city on an improved tile clears `Tile::improved`; a captured
//!   city's improved land passes to the captor.

use crate::data;
use crate::economy;
use crate::hex::Hex;
use crate::resources::{self, Resource};
use crate::state::{City, GameState, Tile};
use crate::types::*;

impl ImprovementKind {
    pub const ALL: [ImprovementKind; 9] = [
        ImprovementKind::Farm,
        ImprovementKind::Pasture,
        ImprovementKind::Quarry,
        ImprovementKind::Mine,
        ImprovementKind::LumberMill,
        ImprovementKind::Aquaculture,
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
        | ImprovementKind::SaltpetreWorks
        | ImprovementKind::OilWell
        | ImprovementKind::QuartzMine => None,
    }
}

/// The improvement kind applicable to `tile` given `knows`: the known resource's improvement,
/// or the terrain's non-resource improvement when no known resource sits on the tile.
pub fn kind_for_tile(tile: &Tile, knows: impl Fn(TechId) -> bool) -> Option<ImprovementKind> {
    if let Some(r) = tile.resource.filter(|r| resources::known(*r, &knows)) {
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
    if let Some(owner) = tile.owner {
        let techs = &state.player(owner).techs;
        kind_for_tile(tile, |tech| techs.contains(&tech))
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
        (ImprovementKind::LumberMill, false) => "Lumber Mill",
        (ImprovementKind::LumberMill, true) => "Rail Lumber Mill",
        (ImprovementKind::Aquaculture, _) => "Aquaculture",
        // The later eras' improvements come after Iron Working, so their upgrade is built in.
        (ImprovementKind::SaltpetreWorks, _) => "Saltpetre Works",
        (ImprovementKind::OilWell, _) => "Oil Well",
        (ImprovementKind::QuartzMine, _) => "Quartz Mine",
    }
}

/// Production cost, before faction premiums (flat cost; no anti-spam scaling).
pub fn base_cost(kind: ImprovementKind) -> i32 {
    match kind {
        ImprovementKind::Farm | ImprovementKind::Pasture | ImprovementKind::Quarry => 30,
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
        ImprovementKind::OilWell => Some(TechId::Combustion),
        ImprovementKind::Mine | ImprovementKind::SaltpetreWorks | ImprovementKind::QuartzMine => {
            Some(TechId::IronWorking)
        }
        ImprovementKind::LumberMill => Some(TechId::Railways),
        ImprovementKind::Aquaculture => None,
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

/// Base yield added by a non-resource terrain improvement before its auto-upgrade.
pub fn terrain_base_yields(kind: ImprovementKind) -> Yields {
    match kind {
        ImprovementKind::Farm => Yields::new(1, 0, 0, 0),
        ImprovementKind::Mine | ImprovementKind::LumberMill => Yields::new(0, 1, 0, 0),
        ImprovementKind::Aquaculture => Yields::new(2, 0, 0, 0),
        _ => Yields::ZERO,
    }
}

/// Extra yield added to a non-resource terrain improvement when its `upgrade_tech` is known.
pub fn terrain_upgrade_yields(kind: ImprovementKind) -> Yields {
    match kind {
        ImprovementKind::Farm => Yields::new(1, 0, 0, 0),
        ImprovementKind::Mine | ImprovementKind::LumberMill => Yields::new(0, 1, 0, 0),
        _ => Yields::ZERO,
    }
}

/// Total yield added by an improved non-resource terrain tile for an owner with `knows`.
pub fn terrain_yields(kind: ImprovementKind, knows: impl Fn(TechId) -> bool) -> Yields {
    let mut y = terrain_base_yields(kind);
    if upgraded(kind, &knows) {
        y += terrain_upgrade_yields(kind);
    }
    if kind == ImprovementKind::Mine && knows(TechId::Railways) {
        y.production += 1;
    }
    y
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

/// What an improved resource adds to its tile for an owner with this knowledge.
pub fn resource_yields(resource: Resource, knows: impl Fn(TechId) -> bool) -> Yields {
    if !resources::known(resource, &knows) {
        return Yields::ZERO;
    }
    let mut y = resources::stats(resource).bonus;
    if upgraded(kind_for(resource), &knows) {
        y += upgrade_yields(resource);
    }
    if railways_boosts_resource(resource) && knows(TechId::Railways) {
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
        ImprovementKind::Aquaculture => (0, 0),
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

/// Whether building the tile's current improvement on `tile` is repairing a pillaged improvement.
pub fn is_repair(state: &GameState, tile: Hex) -> bool {
    state
        .map
        .get(tile)
        .is_some_and(|t| t.improved && t.pillaged)
}

/// Extra yields from a tile's improvement (resource or non-resource terrain).
/// A city centre counts as improving its own resource, but never counts as a terrain improvement.
/// When a mismatched terrain improvement sits on a revealed resource (e.g. a Farm on Oil), the
/// tile keeps paying its terrain improvement yield until the resource improvement is built over it.
pub fn tile_improvement_yields(
    tile: &Tile,
    centre: bool,
    knows: impl Fn(TechId) -> bool,
) -> Yields {
    if let Some(r) = tile.resource.filter(|r| resources::known(*r, &knows)) {
        if centre || (has_resource_improvement(tile, r) && !tile.pillaged) {
            return resource_yields(r, knows);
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
    if tile == city.pos || tile.distance(city.pos) > data::CITY_WORK_RADIUS {
        return Some(R::word(|| {
            format!(
                "Only worked tiles can be improved: within {} tiles of {}",
                data::CITY_WORK_RADIUS,
                city.name
            )
        }));
    }
    if t.landmark.is_some() {
        return Some(R::word(|| "A wonder occupies that tile".into()));
    }
    let player = state.player(city.owner);
    if let Some(resource) = t
        .resource
        .filter(|r| resources::known_to(*r, &player.techs))
    {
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
        if has_resource_improvement(t, resource) && !t.pillaged {
            return Some(R::word(|| {
                format!("{} is already improved", resources::name(resource))
            }));
        }
        return None;
    }
    let Some(expected) = terrain_kind(t.terrain) else {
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
        && !player.techs.contains(&tech)
    {
        return Some(R::word(|| {
            format!(
                "Requires {} to build {}",
                data::tech_name(tech),
                name(kind, false)
            )
        }));
    }
    if t.improved && !t.pillaged {
        return Some(R::word(|| "That tile is already improved".into()));
    }
    None
}

/// Every improvement this city could build or repair now, nearest ring first then hex order:
/// its worked tiles (known resource or eligible non-resource terrain) that are unoccupied and
/// either unimproved, pillaged, or holding a mismatched terrain improvement under a newly revealed
/// resource.
pub fn candidates(state: &GameState, city: &City) -> Vec<ProductionItem> {
    let techs = &state.player(city.owner).techs;
    let knows = |t: TechId| techs.contains(&t);
    let mut hexes: Vec<Hex> = city.pos.within(data::CITY_WORK_RADIUS);
    hexes.sort_by_key(|h| (h.distance(city.pos), *h));
    let mut out = Vec::new();
    for h in hexes {
        let Some(tile) = state.map.get(h) else {
            continue;
        };
        let Some(kind) = kind_for_tile(tile, knows) else {
            continue;
        };
        if check::<economy::Blocked>(state, city, kind, h).is_none() {
            out.push(ProductionItem::Improvement {
                improvement: kind,
                tile: h,
            });
        }
    }
    out
}

/// Mark `tile` improved with `kind` and clear any pillaged state (the completed item).
/// Records `terrain_improvement` when built as a non-resource terrain improvement, and clears it
/// when built as a resource improvement.
pub fn complete_kind(state: &mut GameState, tile: Hex, kind: ImprovementKind) {
    let is_resource = state.map.get(tile).is_some_and(|t| {
        t.resource.is_some_and(|r| {
            let known = t
                .owner
                .is_none_or(|o| resources::known_to(r, &state.player(o).techs));
            known && kind_for(r) == kind
        })
    });
    if let Some(t) = state.map.get_mut(tile) {
        t.improved = true;
        t.pillaged = false;
        t.terrain_improvement = if is_resource { None } else { Some(kind) };
    }
}

/// Mark the tile improved using its owner's applicable improvement kind (convenience for tests).
pub fn complete(state: &mut GameState, tile: Hex) {
    let kind = state.map.get(tile).and_then(|t| {
        if let Some(owner) = t.owner {
            let techs = &state.player(owner).techs;
            kind_for_tile(t, |tech| techs.contains(&tech))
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
