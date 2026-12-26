//! An attack never walks away from its target to go round the enemies in front of it.
use super::*;
use crate::Order;
use crate::rules::test_support::*;

/// A Spearman two tiles from an enemy city. The tiles closer to the city hold blockers or Mountains, the
/// tiles beside the attacker at the same distance are Mountains, so the only other way in
/// starts with a step away from the city.
fn boxed_in(blocker: Option<u8>) -> (GameState, UnitId, Hex) {
    let mut s = game_with_mountain_walls(&[0, 1, 2]);
    let neutral = s
        .diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|relation| relation.between(TeamId(0), TeamId(2)))
        .unwrap();
    neutral.state = crate::diplomacy::RelationState::Peace;
    let target = hex(6, 5);
    city(&mut s, 1, target, 1);
    let from = target.neighbor(0).neighbor(0);
    for nb in from.neighbors() {
        match nb.distance(target) {
            1 => {
                if let Some(owner) = blocker {
                    unit(&mut s, owner, UnitKind::Spearman, nb);
                } else {
                    set_terrain(&mut s, nb, Terrain::Mountains);
                }
            }
            2 => set_terrain(&mut s, nb, Terrain::Mountains),
            _ => {}
        }
    }
    let a = unit(&mut s, 0, UnitKind::Spearman, from);
    (s, a, target)
}

fn attack(a: UnitId, to: Hex) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(PlayerId(0), vec![Order::MoveUnit { unit: a, to }])])
}

#[test]
fn attacker_holds_rather_than_walk_away_round_enemies() {
    let (s, a, target) = boxed_in(Some(1));
    let from = s.units[&a].pos;
    let (next, events) = resolve_units(&s, &attack(a, target));
    let u = &next.units[&a];
    assert_eq!(u.pos, from, "the attacker stays where it is");
    assert_eq!(u.goto, Some(target), "and keeps its order");
    assert!(u.needs_orders);
    assert!(events.iter().any(|e| matches!(e,
        Event::MoveBlocked { unit, reason, .. } if *unit == a && reason == ENEMIES_IN_THE_WAY)));
}

#[test]
fn a_detour_round_terrain_still_walks_away() {
    let (s, a, target) = boxed_in(None);
    let from = s.units[&a].pos;
    let (next, _) = resolve_units(&s, &attack(a, target));
    let u = &next.units[&a];
    assert!(
        u.pos.distance(target) > from.distance(target),
        "mountains, not enemies: the route goes round"
    );
    assert_eq!(u.goto, Some(target));
}

#[test]
fn a_detour_round_a_neutral_unit_still_walks_away() {
    let (s, a, target) = boxed_in(Some(2));
    let from = s.units[&a].pos;
    let (next, events) = resolve_units(&s, &attack(a, target));
    let u = &next.units[&a];
    assert!(u.pos.distance(target) > from.distance(target));
    assert_eq!(u.goto, Some(target));
    assert!(!events.iter().any(|e| matches!(e,
        Event::MoveBlocked { unit, reason, .. } if *unit == a && reason == ENEMIES_IN_THE_WAY)));
}
