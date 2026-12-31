//! Movement reach for the planning overlay. Mirrors `app/src/map/reach.ts::reachTiles`.
//!
//! Orders are planned for the coming turn, when the unit has its full movement again, so reach
//! starts from `max_moves` plus the road or Coast start-of-turn bonus (`rules::units::reset_turn`),
//! not from the view's `moves_left` (what last turn left over).
//!
//! One deliberate difference from the TS: each step is priced by the core's
//! `PlayerView::unit_step_cost_from` (the same cost the route preview and the resolver use), so
//! an Egyptian Chariot Archer's reach stops on the first Forest or Hills without a road. The TS
//! reach prices terrain without the Chariot Archer rule and shows it reaching past rough ground.

use crate::path::{TurnStart, ViewCost};
use crate::rel::{
    BorderSteps, allied_owner, at_war, can_enter, guard_gives_way, relation_with, team_of,
};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::{PlayerView, UnitView};
use std::collections::{BTreeSet, VecDeque};

/// Tile indices `unit` can enter this turn (its own tile excluded). `moves_left`: start part-way
/// through a turn (the end of a route being built) instead of at full moves, with no
/// start-of-turn bonus.
pub fn reach_tiles(view: &PlayerView, unit: &UnitView, moves_left: Option<i32>) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    let Some(start) = view.index(unit.pos) else {
        return out;
    };
    // A garrison held in a captured city cannot leave it until Peace.
    if unit.max_moves <= 0 || moves_left == Some(0) || unit.occupation_lock.is_some() {
        return out;
    }
    let border = BorderSteps::new(view, unit.kind);
    let cost = ViewCost::new(view, unit);
    let bonus = TurnStart::new(view, unit.owner).bonus(unit.pos);
    let city_at = city_index(view);
    let allied_unit_at = allied_unit_tiles(view, unit.military);
    let mut best = vec![-1i32; view.tiles.len()];
    best[start] = moves_left.unwrap_or(unit.max_moves + bonus);
    let mut queue = VecDeque::from([start]);
    while let Some(i) = queue.pop_front() {
        let mv = best[i];
        if mv <= 0 {
            continue;
        }
        let here = hex_at(view, i);
        for nb in here.neighbors() {
            let Some(n) = view.index(nb) else {
                continue;
            };
            if !border.step(unit.pos, here, nb) {
                continue;
            }
            let Some(step) = cost.cost(nb, Some(here)) else {
                if view.can_attack_peak(unit.owner, unit.kind, nb)
                    && let Some(step) = view.mountain_attack_cost(unit, here, nb)
                    && legatum_core::rules::movement::can_step(mv, unit.max_moves, step)
                {
                    out.insert(n);
                }
                continue;
            };
            // The core's rule: one step is always allowed at full moves; otherwise moves >= cost.
            if !legatum_core::rules::movement::can_step(mv, unit.max_moves, step) {
                continue;
            }
            let left = (mv - step).max(0);
            if best[n] >= left {
                continue;
            }
            let foreign_city = city_at[n].and_then(|c| {
                let city = &view.cities[c];
                (team_of(view, city.owner) != Some(view.team)).then_some(city)
            });
            if let Some(city) = foreign_city
                && !at_war(view, city.owner)
                && team_of(view, city.owner).and_then(|t| relation_with(view, t))
                    != Some(RelationState::Alliance)
            {
                continue;
            }
            best[n] = left;
            let may_stop =
                foreign_city.is_none() || can_enter(view, unit.kind, view.tiles[n].owner, true);
            if may_stop && !allied_unit_at[n] {
                out.insert(n);
            }
            queue.push_back(n);
        }
    }
    out.remove(&start);
    // Beside your own side's city, an ally's guard that can't stand on this unit's tile won't change places
    // with it (core `relief_blocker`).
    let land = view.tiles[start].terrain.is_some_and(|t| t.is_land());
    for g in view
        .units
        .iter()
        .filter(|g| unit.military && land && g.military)
    {
        if g.pos.distance(unit.pos) == 1
            && allied_owner(view, g.owner)
            && guard_gives_way(view, g.pos)
            && view.tile_move_cost_for(g.owner, unit.pos).is_none()
            && let Some(i) = view.index(g.pos)
        {
            out.remove(&i);
        }
    }
    out
}

/// Every own unit's reach, by unit id.
pub fn own_reach(view: &PlayerView) -> Vec<(legatum_core::UnitId, BTreeSet<usize>)> {
    view.units
        .iter()
        .filter(|u| u.owner == view.me)
        .map(|u| (u.id, reach_tiles(view, u, None)))
        .collect()
}

pub(crate) fn hex_at(view: &PlayerView, i: usize) -> legatum_core::Hex {
    let w = view.width as usize;
    legatum_core::Hex::from_offset((i % w) as i32, (i / w) as i32)
}

/// The index into `view.cities` of the city on each tile (the first, as TS `find` takes it).
pub(crate) fn city_index(view: &PlayerView) -> Vec<Option<usize>> {
    let mut out = vec![None; view.tiles.len()];
    for (c, city) in view.cities.iter().enumerate() {
        if let Some(i) = view.index(city.pos)
            && out[i].is_none()
        {
            out[i] = Some(c);
        }
    }
    out
}

/// Tiles holding a unit of a team the viewer is allied with: no unit ends a move there, except a
/// soldier where the ally's guard gives way.
fn allied_unit_tiles(view: &PlayerView, soldier: bool) -> Vec<bool> {
    let mut out = vec![false; view.tiles.len()];
    for u in view.units.iter() {
        if allied_owner(view, u.owner)
            && !(soldier && u.military && guard_gives_way(view, u.pos))
            && let Some(i) = view.index(u.pos)
        {
            out[i] = true;
        }
    }
    out
}
