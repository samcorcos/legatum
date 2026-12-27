//! A human's city works on its mission by itself: it builds what the mission asks for, raises the
//! troops, then runs the project, ahead of its own queue. The queue resumes when the city has
//! nothing left to build for the mission. A build the player picks by hand comes first and
//! finishes. What needs a decision or a march (which world wonder and where, Gold, gifts, treaties,
//! fighting) stays the player's.

use super::*;
use crate::rules::cities::{advance_queue, announce_start, egypt_building};
use crate::{economy, resources};

/// Whether the city could start `item` now.
fn can_start(state: &GameState, c: &City, item: ProductionItem) -> bool {
    economy::production_blocker(state, c, item, true).is_none()
        && economy::placement_blocker(state, c, item).is_none()
        && resources::start_check::<String>(state, c, item).is_none()
}

/// The city's own tiles, nearest first.
fn tiles(state: &GameState, c: &City) -> Vec<Hex> {
    let mut out: Vec<Hex> = c
        .pos
        .within_iter(data::CITY_WORK_RADIUS)
        .filter(|h| state.map.get(*h).is_some_and(|t| t.city == Some(c.id)))
        .collect();
    out.sort_by_key(|h| (h.distance(c.pos), *h));
    out
}

/// Whether the city works at the deed with a project, which holds up all its other work. Egypt
/// stores no new Food while it builds, so its cities grow only that way.
fn by_project(faction: Faction, deed: Deed) -> bool {
    matches!(deed, Deed::Work(..)) || (faction == Faction::Egypt && matches!(deed, Deed::Grow(_)))
}

/// What the city can start for one deed that is not done.
fn step(state: &GameState, c: &City, deed: Deed) -> Option<ProductionItem> {
    let faction = state.player(c.owner).faction;
    let building = |building| ProductionItem::Building { building };
    let ok = |item: &ProductionItem| can_start(state, c, *item);
    match deed {
        Deed::Build(target) => {
            // The first step of its line that is missing.
            let mut first = target;
            while let Some(before) = data::building_predecessor(first)
                && !data::has_building(&c.buildings, before)
            {
                first = before;
            }
            Some(building(first)).filter(ok)
        }
        Deed::Fortify(_) => Some(building(if c.walls_level > 0 {
            BuildingKind::UpgradeWalls
        } else {
            BuildingKind::Walls
        }))
        .filter(ok),
        Deed::Road | Deed::Link(_) => Some(building(BuildingKind::Roadworks)).filter(ok),
        Deed::Improve(improvement, _) => tiles(state, c)
            .into_iter()
            .map(|tile| ProductionItem::Improvement { improvement, tile })
            .find(ok),
        Deed::Muster { class, .. } => UnitKind::ALL
            .into_iter()
            .filter(|u| data::unit_class(*u) == Some(class) && data::unit_stats(*u).military)
            .map(|unit| ProductionItem::Unit { unit })
            .filter(ok)
            .max_by_key(|item| match item {
                ProductionItem::Unit { unit } => data::unit_stats_for(faction, *unit).cost,
                _ => 0,
            }),
        Deed::Work(project, _) => {
            let project = if faction == Faction::Egypt && project == IndustryProject::Food {
                IndustryProject::Grow
            } else {
                project
            };
            Some(ProductionItem::Project { project }).filter(ok)
        }
        Deed::Grow(_) if by_project(faction, deed) => Some(ProductionItem::Project {
            project: IndustryProject::Grow,
        })
        .filter(ok),
        _ => None,
    }
}

/// What the mission's city should make next, or None when it has nothing to make for it now.
/// Projects come last, because they hold up everything else.
pub(super) fn next_item(
    state: &GameState,
    p: PlayerId,
    r: &MissionRecord,
    mission: &Mission,
) -> Option<ProductionItem> {
    let c = state
        .cities
        .get(&r.city)
        .filter(|c| c.owner == p && c.resistance == 0 && !c.razing)?;
    let owed = |project: bool| {
        mission.deeds.iter().enumerate().filter(move |(i, d)| {
            by_project(state.player(p).faction, **d) == project
                && !progress(state, p, r, *i, **d, None).done
        })
    };
    owed(false)
        .chain(owed(true))
        .find_map(|(_, d)| step(state, c, *d))
}

/// The mission `city` works on by itself, and what it should make next.
fn wanted(state: &GameState, p: PlayerId, city: CityId) -> Option<ProductionItem> {
    let player = state.player(p);
    Slot::all().find_map(|slot| {
        let r = player.missions.get(&slot.key())?;
        (r.active && r.auto && r.city == city)
            .then(|| next_item(state, p, r, slot.mission(player.faction)))
            .flatten()
    })
}

/// What the city's mission wants now, if one is under way there.
fn before_queue(state: &GameState, city: CityId) -> Option<ProductionItem> {
    let c = state.cities.get(&city)?;
    if !enabled(state) || c.owner.is_barbarian() {
        return None;
    }
    wanted(state, c.owner, city)
}

/// A city with nothing under construction starts what its mission wants, ahead of its queue.
pub(crate) fn fill(state: &mut GameState, city: CityId, events: &mut Vec<Event>) {
    if state.cities[&city].producing.is_none()
        && let Some(item) = before_queue(state, city)
    {
        start(state, city, item, events);
    }
}

fn start(state: &mut GameState, city: CityId, item: ProductionItem, events: &mut Vec<Event>) {
    let c = &state.cities[&city];
    let egypt = egypt_building(state, c, item);
    announce_start(city, c.owner, Some(item), events);
    let c = state.cities.get_mut(&city).expect("the mission's city");
    c.production_queue.retain(|queued| *queued != item);
    c.switch_production_for(Some(item), egypt);
}

/// The mission has just begun: its first item starts now, and what the city was making waits at
/// the head of its queue.
pub(super) fn take_up(state: &mut GameState, p: PlayerId, slot: Slot, events: &mut Vec<Event>) {
    let r = &state.player(p).missions[&slot.key()];
    let city = r.city;
    let Some(item) = next_item(state, p, r, slot.mission(state.player(p).faction)) else {
        return;
    };
    let c = state.cities.get_mut(&city).expect("the mission's city");
    if c.producing == Some(item) {
        return;
    }
    if let Some(old) = c.producing
        && !matches!(old, ProductionItem::Project { .. })
        && !c.production_queue.contains(&old)
    {
        c.production_queue.insert(0, old);
    }
    start(state, city, item, events);
}

/// The city running a project for `slot`'s mission by itself. When the mission ends or moves,
/// `release` frees it: a project never finishes, so the city would run it for good.
pub(super) fn project_city(state: &GameState, p: PlayerId, slot: Slot) -> Option<CityId> {
    let r = record(state, p, slot).filter(|r| r.active && r.auto)?;
    let c = state.cities.get(&r.city).filter(|c| c.owner == p)?;
    let faction = state.player(p).faction;
    slot.mission(faction)
        .deeds
        .iter()
        .any(|d| {
            by_project(faction, *d) && c.producing.is_some() && step(state, c, *d) == c.producing
        })
        .then_some(r.city)
}

/// The city drops the project it ran for a mission and goes back to its own queue.
pub(super) fn release(state: &mut GameState, city: Option<CityId>, events: &mut Vec<Event>) {
    if let Some(city) = city {
        let c = state.cities.get_mut(&city).expect("a standing city");
        c.switch_production_for(None, false);
        advance_queue(state, city, events);
    }
}

/// End of turn: a mission's project stops when it has run long enough, or when something the
/// mission needs can be built instead; an idle city takes up what its mission wants.
pub(super) fn tend(state: &mut GameState, events: &mut Vec<Event>) {
    let cities: Vec<(CityId, bool)> = state
        .players
        .iter()
        .flat_map(|p| Slot::all().filter_map(move |s| Some((p, s, p.missions.get(&s.key())?))))
        .filter(|(_, _, r)| r.active && r.auto)
        .filter_map(|(p, slot, r)| {
            let c = state.cities.get(&r.city).filter(|c| c.owner == p.id)?;
            let project = slot.mission(p.faction).deeds.iter().any(|d| {
                by_project(p.faction, *d)
                    && step(state, c, *d).is_some()
                    && step(state, c, *d) == c.producing
            });
            (project || c.producing.is_none()).then_some((r.city, project))
        })
        .collect();
    for (city, project) in cities {
        let next = before_queue(state, city);
        if project && next != state.cities[&city].producing {
            let c = state.cities.get_mut(&city).expect("listed");
            c.switch_production_for(None, false);
        }
        if state.cities[&city].producing.is_none() {
            advance_queue(state, city, events);
        }
    }
}
