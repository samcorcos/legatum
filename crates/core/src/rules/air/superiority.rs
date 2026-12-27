//! Allocate all mobile fighters from the same pre-combat snapshot. A duel occupies both
//! aircraft even if one is destroyed. No aircraft gets a second engagement at another target.
use super::{GameState, Hex, PlayerId, UnitId, UnitKind, data, find, hostile};
use std::collections::BTreeSet;

pub(super) type Strike = (UnitId, PlayerId, Hex);

/// Pair fighters over actual raids, then let surviving uncommitted guards intercept.
/// A valid Fighter strike is itself a sortie and can draw one guard. Batteries have already
/// taken their strikes in aircraft-ID order, matching the public forecast.
pub(super) fn allocate(
    state: &GameState,
    mut raids: Vec<Strike>,
    mut spent: BTreeSet<UnitId>,
    duels: &mut Vec<(UnitId, UnitId, Hex)>,
    ranged: &mut Vec<(PlayerId, UnitId, Hex)>,
) {
    // All players together: prioritize cities, then aircraft ID. Within each priority send
    // explicit Fighter strikes before automatically assigning escorts.
    raids.sort_by_key(|&(plane, _, target)| {
        let kind = find(state, plane).expect("validated strike").kind;
        (
            state.city_at(target).is_none(),
            data::is_bomber(kind),
            plane,
        )
    });
    let first_air = ranged.len();
    let mut bombers = Vec::new();
    for (plane, player, target) in raids {
        let kind = find(state, plane).expect("validated strike").kind;
        let guards = covering(state, &spent, player, target, kind, true);
        if data::is_fighter(kind) {
            if let Some(&guard) = guards.first() {
                spent.insert(guard);
                duels.push((plane, guard, target));
            } else {
                ranged.push((player, plane, target));
            }
            continue;
        }
        if !guards.is_empty() {
            let escorts = covering(state, &spent, player, target, kind, false);
            for (escort, guard) in escorts.into_iter().zip(guards) {
                spent.extend([escort, guard]);
                duels.push((escort, guard, target));
            }
        }
        bombers.push((plane, player, target, kind));
    }
    for (plane, player, target, kind) in bombers {
        if let Some(&guard) = covering(state, &spent, player, target, kind, true).first() {
            spent.insert(guard);
            duels.push((plane, guard, target));
        } else {
            ranged.push((player, plane, target));
        }
    }
    // Preserve the ranged stage’s existing ID order for damage sharing and overkill.
    ranged[first_air..].sort_unstable_by_key(|&(_, plane, _)| plane);
}

fn covering(
    state: &GameState,
    spent: &BTreeSet<UnitId>,
    player: PlayerId,
    target: Hex,
    striker: UnitKind,
    defending: bool,
) -> Vec<UnitId> {
    let mut ids = Vec::new();
    for f in &state.aircraft {
        if !data::is_fighter(f.kind) || spent.contains(&f.id) {
            continue;
        }
        let Some(city) = state.cities.get(&f.city) else {
            continue;
        };
        if city.pos.distance(target) > data::fighter_guard_radius(f.kind) {
            continue;
        }
        let eligible = if defending {
            hostile(state, player, city.owner)
                && (striker != UnitKind::StealthBomber || f.kind == UnitKind::StealthFighter)
        } else {
            state.team_of(city.owner) == state.team_of(player)
        };
        if eligible {
            ids.push(f.id);
        }
    }
    ids.sort_unstable();
    ids
}
