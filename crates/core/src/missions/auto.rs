//! A human's city works on its mission by itself: it builds what the mission asks for, raises the
//! troops, then runs the project, ahead of its own queue. The queue resumes when the city has
//! nothing left to build for the mission. A build the player picks by hand comes first and
//! finishes. What needs a decision or a march (which world wonder and where, Gold, gifts, treaties,
//! fighting) stays the player's.

use super::*;
use crate::rules::cities::{advance_queue_with_planning, announce_start, egypt_building};
use crate::{economy, resources};

/// Whether the city could start `item` now. An imported resource arrives by road, so `sight`
/// matters here too. A city always sees its own land and the tiles beside it.
fn can_start(state: &GameState, c: &City, item: ProductionItem, sight: Option<&BitSet>) -> bool {
    let supply =
        sight.and_then(|v| resources::ViewSupply::planning_with_visible(state, c.owner, v));
    economy::production_blocker(state, c, item, true).is_none()
        && economy::placement_blocker(state, c, item).is_none()
        && resources::start_check_with_supply::<String>(state, c, item, supply.as_ref()).is_none()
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
fn step(state: &GameState, c: &City, deed: Deed, sight: Option<&BitSet>) -> Option<ProductionItem> {
    let faction = state.player(c.owner).faction;
    let building = |building| ProductionItem::Building { building };
    let ok = |item: &ProductionItem| can_start(state, c, *item, sight);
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
            .filter(|u| qualifies_for_muster(*u, class, state.era_of(c.owner)))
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
/// Projects come last, because they hold up everything else. `sight` is what the empire sees, for
/// advice and planning; None is the true board, for turn resolution only. `news` are this turn's
/// events that `count` has not read yet: a unit just trained is not trained again.
pub(super) fn next_item(
    state: &GameState,
    p: PlayerId,
    r: &MissionRecord,
    mission: &Mission,
    sight: Option<&BitSet>,
    news: &[Event],
) -> Option<ProductionItem> {
    let c = state
        .cities
        .get(&r.city)
        .filter(|c| crate::limited_wars::owns(state, p, c) && c.resistance == 0 && !c.razing)?;
    let owed = |project: bool| {
        mission.deeds.iter().enumerate().filter(move |(i, d)| {
            by_project(state.player(p).faction, **d) == project
                && !match **d {
                    Deed::Muster { class, units } => {
                        r.counts.get(*i).copied().unwrap_or(0)
                            + trained(news, p, r.city, class, state.era_of(p))
                            >= units as u32
                    }
                    _ => progress(state, p, r, *i, **d, sight).done,
                }
        })
    };
    owed(false)
        .chain(owed(true))
        .find_map(|(_, d)| step(state, c, *d, sight))
}

/// The mission `city` works on by itself, and what it should make next.
fn wanted(
    state: &GameState,
    p: PlayerId,
    city: CityId,
    sight: Option<&BitSet>,
    news: &[Event],
) -> Option<ProductionItem> {
    let player = state.player(p);
    Slot::all().find_map(|slot| {
        let r = player.missions.get(&slot.key())?;
        (r.active && r.auto && r.city == city)
            .then(|| next_item(state, p, r, slot.mission(player.faction), sight, news))
            .flatten()
    })
}

/// What `city`'s mission would have it make next, for the governor to leave room for.
pub(crate) fn wants(
    state: &GameState,
    city: CityId,
    planning: Option<(PlayerId, &BitSet)>,
) -> Option<ProductionItem> {
    before_queue(state, city, planning.map(|(_, sight)| sight), &[])
}

/// What the city's mission wants now, if one is under way there.
fn before_queue(
    state: &GameState,
    city: CityId,
    sight: Option<&BitSet>,
    news: &[Event],
) -> Option<ProductionItem> {
    let c = state.cities.get(&city)?;
    if c.owner.is_barbarian() {
        return None;
    }
    wanted(state, c.owner, city, sight, news)
}

/// A city with nothing under construction starts what its mission wants, ahead of its queue.
/// `events` are this turn's that `count` has not read yet. `planning` limits a projection to what
/// that empire sees.
pub(crate) fn fill(
    state: &mut GameState,
    city: CityId,
    planning: Option<(PlayerId, &BitSet)>,
    events: &mut Vec<Event>,
) {
    let c = &state.cities[&city];
    let sight = planning.filter(|(p, _)| *p == c.owner).map(|(_, v)| v);
    if c.producing.is_none()
        && let Some(item) = before_queue(state, city, sight, events)
    {
        start(state, city, item, events);
    }
}

fn start(state: &mut GameState, city: CityId, item: ProductionItem, events: &mut Vec<Event>) {
    let c = &state.cities[&city];
    let egypt = egypt_building(state, c, item);
    announce_start(city, c.owner, Some(item), events);
    let c = state.cities.get_mut(&city).expect("the mission's city");
    // One queued copy is the one made now; the rest are the player's. A project is only borrowed:
    // the player's own waits for the mission to end.
    if !matches!(item, ProductionItem::Project { .. })
        && let Some(i) = c.production_queue.iter().position(|queued| *queued == item)
    {
        c.production_queue.remove(i);
        if c.auto_queued == Some(item) && !c.production_queue.contains(&item) {
            c.auto_queued = None;
        }
    }
    c.switch_production_for(Some(item), egypt);
}

/// The mission has just begun: its first item starts now, and what the city was making waits at
/// the head of its queue.
pub(super) fn take_up(
    state: &mut GameState,
    p: PlayerId,
    slot: Slot,
    sight: Option<&BitSet>,
    events: &mut Vec<Event>,
) {
    let r = &state.player(p).missions[&slot.key()];
    let city = r.city;
    let mission = slot.mission(state.player(p).faction);
    let Some(item) = next_item(state, p, r, mission, sight, events) else {
        return;
    };
    let c = state.cities.get_mut(&city).expect("the mission's city");
    if c.producing == Some(item) {
        // Provinces: the player's choice now, so it loses the governor's boost.
        c.governor_pick = None;
        return;
    }
    if let Some(old) = c.producing
        && !matches!(old, ProductionItem::Project { .. })
    {
        c.production_queue.insert(0, old);
    }
    start(state, city, item, events);
}

/// The city running a project for `slot`'s mission by itself. When the mission ends or moves,
/// `release` frees it: a project never finishes, so the city would run it for good. Once the deed
/// was reached on an earlier turn, a project there is the player's own.
pub(super) fn project_city(state: &GameState, p: PlayerId, slot: Slot) -> Option<CityId> {
    let r = record(state, p, slot).filter(|r| r.active && r.auto)?;
    let c = state
        .cities
        .get(&r.city)
        .filter(|c| crate::limited_wars::owns(state, p, c))?;
    let faction = state.player(p).faction;
    slot.mission(faction)
        .deeds
        .iter()
        .enumerate()
        .any(|(i, d)| {
            let owed = match *d {
                Deed::Work(_, turns) => turns,
                Deed::Grow(n) => n as u32,
                _ => 0,
            };
            by_project(faction, *d)
                && r.counts.get(i).copied().unwrap_or(0) < owed
                && c.producing.is_some()
                && step(state, c, *d, None) == c.producing
        })
        .then_some(r.city)
}

/// The city drops the project it ran for a mission and goes back to its own queue.
pub(super) fn release(
    state: &mut GameState,
    city: Option<CityId>,
    planning: Option<(PlayerId, &BitSet)>,
    events: &mut Vec<Event>,
) {
    if let Some(city) = city {
        let c = state.cities.get_mut(&city).expect("a standing city");
        c.switch_production_for(None, false);
        advance_queue_with_planning(state, city, planning, events);
    }
}

/// End of turn, after `count`: a mission's project stops when it has run long enough, or when
/// something the mission needs can be built instead; an idle city takes up what its mission wants.
/// `running` are the cities that ran a project for their mission (`project_city`).
pub(super) fn tend(state: &mut GameState, running: &BTreeSet<CityId>, events: &mut Vec<Event>) {
    let cities: Vec<(CityId, bool)> = state
        .players
        .iter()
        .flat_map(|p| Slot::all().filter_map(move |s| Some((p, s, p.missions.get(&s.key())?))))
        .filter(|(_, _, r)| r.active && r.auto)
        .filter_map(|(p, _, r)| {
            let c = state
                .cities
                .get(&r.city)
                .filter(|c| crate::limited_wars::owns(state, p.id, c))?;
            let project = running.contains(&c.id);
            (project || c.producing.is_none()).then_some((r.city, project))
        })
        .collect();
    for (city, project) in cities {
        let next = before_queue(state, city, None, events);
        if project && next != state.cities[&city].producing {
            let c = state.cities.get_mut(&city).expect("listed");
            c.switch_production_for(None, false);
        }
        if state.cities[&city].producing.is_none() {
            advance_queue_with_planning(state, city, None, events);
        }
    }
}
