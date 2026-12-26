//! The route planner's options, ported from `app/src/pathDanger.test.ts` and the clears and
//! waypoint cases of `app/src/pathFriends.test.ts`. `app/src/client.wasm.test.ts` checks the
//! two planners agree on real saves.

use crate::enemy_reach::EnemyReach;
use crate::route::{
    RouteDanger, RouteOptions, player_route, preview_route, preview_route_with, sure_to_clear,
};
use crate::tests::{game_with, hex, terrain, unit, unit_view, view_of};
use crate::unit_orders::{join_route, route_leg};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::*;

/// `view_of`, with every unit in sight (TS `arenaView`: every tile visible), each as its owner sees it.
fn seen(s: GameState, me: u8) -> PlayerView {
    let mut view = view_of(s.clone(), me);
    for owner in s.players.iter().map(|p| p.id) {
        let theirs = legatum_core::view::player_view(&s, owner);
        for u in theirs.units.into_iter().filter(|u| u.owner == owner) {
            if !view.units.iter().any(|v| v.id == u.id) {
                view.units.push(u);
            }
        }
    }
    view
}

fn avoid() -> RouteOptions {
    RouteOptions {
        avoid_enemy_reach: true,
        ..RouteOptions::default()
    }
}

/// TS `pathDanger.test.ts` `scene`: my Horseman on (10, 5) heading for (4, 5), and an enemy
/// Spearman (at War) where given.
fn scene(enemy: Option<Hex>) -> (PlayerView, UnitId) {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let me = unit(&mut s, 0, UnitKind::Horseman, FROM());
    if let Some(at) = enemy {
        unit(&mut s, 1, UnitKind::Spearman, at);
    }
    (seen(s, 0), me)
}

#[allow(non_snake_case)]
fn FROM() -> Hex {
    hex(10, 5)
}

#[allow(non_snake_case)]
fn TO() -> Hex {
    hex(4, 5)
}

fn turns(view: &PlayerView, me: UnitId, path: &[Hex]) -> i32 {
    preview_route_with(
        view,
        &[],
        me,
        *path.last().unwrap(),
        &RouteOptions {
            exact: Some(path.to_vec()),
            ..RouteOptions::default()
        },
    )
    .turns
}

#[test]
fn takes_a_clear_first_step_when_a_same_length_route_has_one() {
    let (view, me) = scene(Some(hex(7, 5)));
    let plain = preview_route(&view, &[], me, TO());
    let plain_path = plain.path.clone().unwrap();
    let safe = preview_route_with(&view, &[], me, TO(), &avoid());
    let safe_path = safe.path.clone().unwrap();
    assert_ne!(safe_path[0], plain_path[0], "{plain_path:?} {safe_path:?}");
    assert_eq!(safe.danger, None);
    assert_eq!(safe_path.len(), plain_path.len());
    assert_eq!(turns(&view, me, &safe_path), turns(&view, me, &plain_path));
    assert_eq!(safe_path.last(), Some(&TO()));
}

#[test]
fn warns_caught_leaving_when_every_first_step_is_in_reach() {
    let (view, me) = scene(Some(hex(11, 5)));
    let plain = preview_route(&view, &[], me, TO());
    let r = preview_route_with(&view, &[], me, TO(), &avoid());
    assert_eq!(r.danger, Some(RouteDanger::Leaving));
    assert_eq!(r.path.unwrap()[0], plain.path.unwrap()[0]);
}

#[test]
fn keeps_the_plain_route_with_no_warning_when_nothing_threatens_it() {
    let (view, me) = scene(Some(hex(10, 0)));
    let plain = preview_route(&view, &[], me, TO());
    let safe = preview_route_with(&view, &[], me, TO(), &avoid());
    assert_eq!(safe.path, plain.path);
    assert_eq!(safe.danger, None);
    let (quiet, _) = scene(None);
    assert!(
        !EnemyReach::new(&quiet).any(),
        "counts only units in the view"
    );
}

#[test]
fn leaves_the_default_routing_alone() {
    let (view, me) = scene(Some(hex(7, 5)));
    let plain = preview_route(&view, &[], me, TO());
    let default = preview_route_with(&view, &[], me, TO(), &RouteOptions::default());
    assert_eq!(plain, default);
    assert_eq!(plain.danger, None);
}

#[test]
fn never_reroutes_an_attack_and_does_not_count_the_destination() {
    let (view, me) = scene(Some(hex(7, 5)));
    let attack = preview_route_with(&view, &[], me, hex(7, 5), &avoid());
    assert_eq!(attack.danger, None);
    assert_eq!(attack.path, preview_route(&view, &[], me, hex(7, 5)).path);
    let next_to = preview_route_with(&view, &[], me, hex(8, 5), &avoid());
    assert_eq!(next_to.danger, None);
    assert_eq!(next_to.path.unwrap().last(), Some(&hex(8, 5)));
}

#[test]
fn keeps_the_route_and_reports_the_danger_when_the_only_way_is_exposed() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let me = unit(&mut s, 0, UnitKind::Horseman, FROM());
    unit(&mut s, 1, UnitKind::Spearman, hex(11, 5));
    // A one-tile corridor: every row but the route's is Mountains.
    for col in 0..12 {
        for row in [3, 4, 6, 7] {
            terrain(&mut s, hex(col, row), Terrain::Mountains);
        }
    }
    let view = seen(s, 0);
    let r = preview_route_with(&view, &[], me, TO(), &avoid());
    assert_eq!(r.path.unwrap()[0], hex(9, 5));
    assert_eq!(r.danger, Some(RouteDanger::Leaving));
}

#[test]
fn enemy_reach_counts_moves_and_rounds() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    unit(&mut s, 0, UnitKind::Horseman, FROM());
    let foe = unit(&mut s, 1, UnitKind::Spearman, hex(8, 5));
    let mut view = seen(s, 0);
    let set_moves = |view: &mut PlayerView, m: i32| {
        view.units
            .iter_mut()
            .find(|u| u.id == foe)
            .unwrap()
            .max_moves = m;
    };
    set_moves(&mut view, 1);
    assert!(!EnemyReach::new(&view).threatened(hex(9, 5), 1, false));
    set_moves(&mut view, 2);
    assert!(EnemyReach::new(&view).threatened(hex(9, 5), 1, false));
    // Round 2 needs a third move: a 2-move enemy cannot strike a unit already two steps on.
    assert!(!EnemyReach::new(&view).threatened(hex(6, 5), 2, false));
}

#[test]
fn barbarians_are_no_threat_to_the_celts() {
    let mut s = game_with(&[0], &[Faction::Celts], RelationState::War);
    unit(&mut s, 0, UnitKind::Horseman, FROM());
    legatum_core::game::spawn_unit(&mut s, PlayerId::BARBARIAN, UnitKind::Spearman, hex(9, 5));
    let view = seen(s, 0);
    assert!(!EnemyReach::new(&view).any());
}

/// TS `pathFriends.test.ts` "following a friend sure to clear its tile (#892)": a friend ordered
/// to attack the enemy next to it is a free tile only when the attack is sure.
#[test]
fn goes_straight_through_a_friend_only_when_its_attack_is_sure() {
    let a = hex(5, 5);
    let ring = |d: usize| a.neighbor(d % 6);
    for d in 0..6 {
        for sure in [true, false] {
            let mut s = game_with(&[0, 1], &[], RelationState::War);
            let cav1 = unit(&mut s, 0, UnitKind::Horseman, a);
            let cav2 = unit(&mut s, 0, UnitKind::Horseman, ring(d));
            unit(&mut s, 0, UnitKind::Spearman, ring(d + 1));
            let target = unit(&mut s, 1, UnitKind::Archer, ring(d + 3));
            unit(&mut s, 1, UnitKind::Archer, ring(d + 2));
            if sure {
                // A target at 1 health dies for certain; the Horseman at full health cannot lose.
                s.units.get_mut(&target).unwrap().hp = 1;
            }
            let view = seen(s, 0);
            let orders = [Order::MoveUnit {
                unit: cav1,
                to: ring(d + 3),
            }];
            let clears = RouteOptions {
                clears: true,
                ..RouteOptions::default()
            };
            let r = preview_route_with(&view, &orders, cav2, ring(d + 2), &clears);
            if sure {
                assert_eq!(r.path, Some(vec![a, ring(d + 2)]), "rotation {d}");
                assert_eq!(r.risk, None);
            } else {
                assert!(!r.path.unwrap().contains(&a), "rotation {d}");
            }
            // Without the option every attacking friend stays put.
            let plain = preview_route(&view, &orders, cav2, ring(d + 2));
            assert!(!plain.path.unwrap().contains(&a), "rotation {d}");
        }
    }
}

#[test]
fn sure_to_clear_needs_a_certain_kill_with_no_loss_against_a_unit() {
    let a = hex(5, 5);
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let cav = unit(&mut s, 0, UnitKind::Horseman, a);
    let weak = unit(&mut s, 1, UnitKind::Archer, a.neighbor(3));
    unit(&mut s, 1, UnitKind::Archer, a.neighbor(0));
    s.units.get_mut(&weak).unwrap().hp = 1;
    let view = seen(s, 0);
    let friend = unit_view(&view, cav);
    assert!(sure_to_clear(&view, &view, friend, a.neighbor(3)));
    // A fair fight is not sure.
    assert!(!sure_to_clear(&view, &view, friend, a.neighbor(0)));
    // Nothing there, or not adjacent.
    assert!(!sure_to_clear(&view, &view, friend, a.neighbor(4)));
    assert!(!sure_to_clear(&view, &view, friend, hex(9, 9)));
}

/// A Shift stop's leg goes round units, as `commands.ts::addWaypointSelected` plans it.
#[test]
fn a_stop_leg_is_planned_from_the_end_of_the_route_round_units() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let at = hex(2, 5);
    let me = unit(&mut s, 0, UnitKind::Spearman, at);
    let end = hex(4, 5);
    let foe = hex(6, 5);
    unit(&mut s, 1, UnitKind::Spearman, foe);
    let view = seen(s, 0);
    let u = unit_view(&view, me);
    let to = hex(8, 5);
    let base = preview_route(&view, &[], me, end).path.unwrap();
    assert_eq!(base.last(), Some(&end));
    let leg = route_leg(&view, &[], u, &base, to).expect("a way round");
    assert!(!leg.contains(&foe), "{leg:?}");
    assert_eq!(leg.last(), Some(&to));
    assert_eq!(
        leg,
        preview_route_with(&view, &[], me, to, &RouteOptions::leg(end))
            .path
            .unwrap()
    );
    // The joined route starts at the unit and runs through the stop.
    let joined = join_route(at, &base, &leg);
    assert_eq!(joined.first(), base.first());
    assert!(joined.contains(&end));
}

/// The first stop (no route so far) is planned as a move is, round known enemy reach (TS `addWaypointSelected` falls
/// to `moveSelected(to, true)`), so the iPhone orders the route the Rust map shows.
#[test]
fn the_first_stop_is_planned_as_a_move_round_enemy_reach() {
    let (view, me) = scene(Some(hex(7, 5)));
    let u = unit_view(&view, me);
    let plain = preview_route(&view, &[], me, TO()).path.unwrap();
    let first = route_leg(&view, &[], u, &[], TO()).unwrap();
    assert_eq!(Some(first.clone()), player_route(&view, &[], me, TO()).path);
    assert_ne!(
        first[0], plain[0],
        "the enemy reaches the plain route's first step"
    );
}

/// A leg from another tile never takes the unit's standing route or confirmed order to the same tile: those start
/// beside the unit, so the joined route would not connect (core `check_known_path`).
#[test]
fn a_leg_to_the_units_own_destination_starts_at_the_leg() {
    let mut s = game_with(&[0], &[], RelationState::War);
    let at = hex(2, 5);
    let me = unit(&mut s, 0, UnitKind::Spearman, at);
    let mut view = seen(s, 0);
    let to = hex(6, 5);
    let standing = preview_route(&view, &[], me, to).path.unwrap();
    {
        let u = view.units.iter_mut().find(|u| u.id == me).unwrap();
        u.goto = Some(to);
        u.path = standing.clone();
    }
    let end = hex(3, 7);
    let confirmed = [Order::MoveUnitPath {
        unit: me,
        to,
        path: standing.clone(),
        stop_on_block: true,
    }];
    for orders in [&[][..], &confirmed[..]] {
        let leg = preview_route_with(&view, orders, me, to, &RouteOptions::leg(end))
            .path
            .unwrap();
        assert_eq!(leg[0].distance(end), 1, "{leg:?}");
        assert_eq!(leg.last(), Some(&to));
    }
    // From the unit's own tile the standing route is still shown as it is.
    assert_eq!(preview_route(&view, &[], me, to).path, Some(standing));
}

/// An exact route is checked, never replaced; the player's options still warn about it.
#[test]
fn an_exact_route_is_kept_and_checked() {
    let (view, me) = scene(Some(hex(11, 5)));
    let plain = preview_route(&view, &[], me, TO()).path.unwrap();
    let exact = RouteOptions {
        exact: Some(plain.clone()),
        ..RouteOptions::player()
    };
    let r = preview_route_with(&view, &[], me, TO(), &exact);
    assert_eq!(r.path, Some(plain));
    assert_eq!(r.danger, Some(RouteDanger::Leaving));
    // The player's route is the guarded one.
    assert_eq!(
        player_route(&view, &[], me, TO()),
        preview_route_with(&view, &[], me, TO(), &RouteOptions::player())
    );
}

#[test]
fn peak_melee_is_a_destination_only_and_never_promises_a_free_tile() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Germany, Faction::Switzerland],
        RelationState::War,
    );
    let at = hex(4, 5);
    let peak = hex(5, 5);
    let me = unit(&mut s, 0, UnitKind::Horseman, at);
    for row in 0..10 {
        terrain(&mut s, hex(5, row), Terrain::Mountains);
    }
    unit(&mut s, 1, UnitKind::Settler, peak);
    let mut v = seen(s.clone(), 0);
    assert!(preview_route(&v, &[], me, peak).path.is_none());
    let look = crate::look::tile_look(&v, peak, false).unwrap();
    assert_eq!(
        look.lines[0].text,
        rules::units::shelter_notice(&v, peak).unwrap()
    );
    v.rule_experiments
        .faction_rules_off
        .insert(legatum_core::experiments::FactionRule::SwissAlpinePasses);
    let look = crate::look::tile_look(&v, peak, false).unwrap();
    assert_eq!(look.lines[0].text, "Land units can't enter");
    let archer = unit(&mut s, 1, UnitKind::Archer, peak);
    s.units.get_mut(&archer).unwrap().hp = 1;
    let v = seen(s, 0);
    assert!(rules::units::shelter_notice(&v, peak).is_none());
    let attacker = unit_view(&v, me);
    assert!(preview_route(&v, &[], me, peak).attack_in_place);
    assert!(!sure_to_clear(&v, &v, attacker, peak));
    assert!(preview_route(&v, &[], me, hex(6, 5)).path.is_none());
    let reach = crate::reach::reach_tiles(&v, attacker, None);
    assert!(reach.contains(&v.index(peak).unwrap()));
    assert!(!reach.contains(&v.index(hex(6, 5)).unwrap()));
}

#[test]
fn peak_attack_reach_prices_the_final_step_like_hills() {
    let at = hex(4, 5);
    let peak = hex(5, 5);
    for (faction, origin, moves, reachable) in [
        (Faction::Germany, Terrain::Grassland, 1, false),
        (Faction::Inca, Terrain::Grassland, 1, true),
        (Faction::Egypt, Terrain::Grassland, 2, false),
        (Faction::Egypt, Terrain::Coast, 1, true),
    ] {
        let mut s = game_with(
            &[0, 1],
            &[faction, Faction::Switzerland],
            RelationState::War,
        );
        terrain(&mut s, at, origin);
        terrain(&mut s, peak, Terrain::Mountains);
        let me = unit(&mut s, 0, UnitKind::Archer, at);
        unit(&mut s, 1, UnitKind::Spearman, peak);
        let v = seen(s, 0);
        let attacker = unit_view(&v, me);
        let reach = crate::reach::reach_tiles(&v, attacker, Some(moves));
        assert_eq!(
            reach.contains(&v.index(peak).unwrap()),
            reachable,
            "{faction:?} from {origin:?}"
        );
    }
}
