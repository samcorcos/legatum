//! Tests for the map's marks and taps (`marks`, `map_tap`), which the web's Rust map draws and follows.

use crate::PointerIntent;
use crate::intent::{TapMode, TapOrder};
use crate::map_tap::{MapTap, confirmed_order, map_tap};
use crate::marks::{
    OrderMark, PendingLine, Picked, Pointer, TurnMarks, UnitMark, preview_destination,
    strength_marks, turn_marks_with,
};
use crate::tests::{city, game_with, hex, terrain, unit, unit_view, view_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::*;

/// The marks when none of the orders fails.
fn turn_marks(
    view: &PlayerView,
    orders: &[Order],
    pointer: &Pointer,
    other: impl Fn(&Order) -> Option<PendingLine>,
) -> TurnMarks {
    turn_marks_with(view, orders, &[], pointer, other)
}

/// You (team 0) with a Spearman at (5, 5) and a Settler at (2, 2); an enemy Spearman beside the Spearman; a team at
/// Peace with a Spearman on its other side; your city at (8, 2).
struct Board {
    view: PlayerView,
    soldier: UnitId,
    settler: UnitId,
    foe: Hex,
    calm: Hex,
    town: CityId,
}

fn board() -> Board {
    let mut s = game_with(&[0, 1, 2], &[], RelationState::War);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = RelationState::Peace;
        }
    }
    let at = hex(5, 5);
    let soldier = unit(&mut s, 0, UnitKind::Spearman, at);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(2, 2));
    unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
    unit(&mut s, 2, UnitKind::Spearman, at.neighbor(3));
    let town = city(&mut s, 0, hex(8, 2));
    Board {
        view: view_of(s, 0),
        soldier,
        settler,
        foe: at.neighbor(0),
        calm: at.neighbor(3),
        town,
    }
}

fn pointer(selected: Option<Picked>) -> Pointer {
    Pointer {
        selected,
        ..Pointer::default()
    }
}

#[test]
fn the_route_preview_follows_a_tap_then_the_hover_then_the_order() {
    let (hover, tap, pending) = (Some(hex(1, 1)), Some(hex(2, 2)), Some(hex(3, 3)));
    use PointerIntent as I;
    assert_eq!(preview_destination(I::Move, hover, tap, pending), tap);
    assert_eq!(preview_destination(I::Attack, hover, None, pending), hover);
    assert_eq!(preview_destination(I::Select, hover, None, pending), None);
    assert_eq!(preview_destination(I::Select, hover, tap, pending), tap);
    assert_eq!(
        preview_destination(I::Peaceful, hover, None, pending),
        pending
    );
    assert_eq!(preview_destination(I::None, hover, None, pending), pending);
}

#[test]
fn a_selected_unit_shows_its_reach_and_the_route_to_the_hovered_tile() {
    let b = board();
    let v = &b.view;
    let at = unit_view(v, b.soldier).pos;
    let none = turn_marks(v, &[], &pointer(Some(Picked::Unit(b.soldier))), |_| None);
    assert_eq!(none.selected, Some(at));
    assert_eq!(none.reach_from, Some(at));
    assert!(!none.reach.is_empty() && !none.reach.contains(&at));
    assert_eq!(none.route, None);

    let to = hex(5, 8);
    let hovered = Pointer {
        hover: Some(to),
        ..pointer(Some(Picked::Unit(b.soldier)))
    };
    let route = turn_marks(v, &[], &hovered, |_| None)
        .route
        .expect("a route");
    assert_eq!(route.from, at);
    assert_eq!(route.steps.last().unwrap().hex, to);
    assert!(!route.attack && !route.confirm);

    // Over the enemy: an attack. Over your own Settler: it would select, so no route.
    let attack = Pointer {
        hover: Some(b.foe),
        ..hovered
    };
    assert!(turn_marks(v, &[], &attack, |_| None).route.unwrap().attack);
    let own = Pointer {
        hover: Some(unit_view(v, b.settler).pos),
        ..hovered
    };
    assert_eq!(turn_marks(v, &[], &own, |_| None).route, None);
    // A touch screen has no hover; a waiting tap is drawn to be confirmed.
    let tapped = Pointer {
        tap: Some(TapOrder {
            unit: b.soldier,
            seat: 0,
            turn: v.turn,
            mode: TapMode::Normal,
            target: to,
        }),
        ..pointer(Some(Picked::Unit(b.soldier)))
    };
    assert!(turn_marks(v, &[], &tapped, |_| None).route.unwrap().confirm);
}

#[test]
fn orders_are_lines_except_the_selected_units_own_route() {
    let b = board();
    let v = &b.view;
    let to = hex(5, 8);
    let orders = vec![
        Order::MoveUnit {
            unit: b.soldier,
            to,
        },
        Order::MoveUnit {
            unit: b.settler,
            to: hex(2, 4),
        },
        Order::FoundCity { unit: b.settler },
    ];
    let settler_line = PendingLine {
        from: unit_view(v, b.settler).pos,
        to: hex(2, 4),
        attack: false,
    };
    // The Spearman selected: its move is its route; the Settler's is a line. Orders with no line draw none.
    let marks = turn_marks(v, &orders, &pointer(Some(Picked::Unit(b.soldier))), |_| {
        None
    });
    assert_eq!(marks.route.unwrap().steps.last().unwrap().hex, to);
    assert_eq!(marks.pending, vec![settler_line]);
    // The city selected: its tile is marked, no reach, every move a line; `other` draws what it is given.
    let marks = turn_marks(v, &orders, &pointer(Some(Picked::City(b.town))), |o| {
        matches!(o, Order::FoundCity { .. }).then_some(settler_line)
    });
    assert_eq!(marks.selected, Some(hex(8, 2)));
    assert!(marks.reach.is_empty() && marks.route.is_none());
    assert_eq!(marks.pending.len(), 3);
}

#[test]
fn a_tap_previews_and_the_second_orders_the_previewed_route() {
    let b = board();
    let v = &b.view;
    let sv = unit_view(v, b.soldier);
    let to = hex(5, 8);
    let tap = |prev: Option<&TapOrder>, hex, now| {
        map_tap(v, &[], Some(sv), prev, 0, TapMode::Normal, hex, now)
    };
    assert_eq!(
        map_tap(v, &[], None, None, 0, TapMode::Normal, to, false),
        MapTap::Select
    );
    let MapTap::Preview { order } = tap(None, to, false) else {
        panic!("a preview")
    };
    assert_eq!((order.unit, order.target), (b.soldier, to));
    let MapTap::Order { order: given } = tap(Some(&order), to, false) else {
        panic!("an order")
    };
    // What was previewed is what is ordered.
    assert_eq!(Some(given.clone()), confirmed_order(v, &[], &order));
    let Order::MoveUnitPath { path, .. } = &given else {
        panic!("a route of several steps")
    };
    let drawn = turn_marks(
        v,
        &[],
        &Pointer {
            tap: Some(order),
            ..pointer(Some(Picked::Unit(b.soldier)))
        },
        |_| None,
    );
    let steps: Vec<Hex> = drawn.route.unwrap().steps.iter().map(|s| s.hex).collect();
    assert_eq!(&steps, path);
    // Another tile starts again; one step away is a plain move.
    assert!(matches!(
        tap(Some(&order), hex(4, 8), false),
        MapTap::Preview { .. }
    ));
    let next = sv.pos.neighbor(1);
    assert_eq!(
        tap(None, next, true),
        MapTap::Order {
            order: Order::MoveUnit {
                unit: b.soldier,
                to: next
            }
        }
    );
}

#[test]
fn taps_select_ask_for_war_refuse_or_clear() {
    let mut b = board();
    let sv = unit_view(&b.view, b.soldier).clone();
    let v = &b.view;
    let tap = |hex, now| map_tap(v, &[], Some(&sv), None, 0, TapMode::Normal, hex, now);
    // Your own Settler is selected; the unit's own tile cycles; a team at Peace asks first.
    assert_eq!(tap(unit_view(v, b.settler).pos, false), MapTap::Select);
    assert_eq!(tap(sv.pos, false), MapTap::Select);
    assert_eq!(tap(b.calm, false), MapTap::Peaceful);
    // At once (a right-click): your Settler's tile is a place to go; the unit's own tile drops its order.
    assert!(matches!(
        tap(unit_view(v, b.settler).pos, true),
        MapTap::Order { .. }
    ));
    assert_eq!(tap(sv.pos, true), MapTap::Clear);
    // The attack is an order like a move.
    assert!(matches!(tap(b.foe, true), MapTap::Order { .. }));
    // Coast without the means to embark: no route.
    let mut s = game_with(&[0], &[], RelationState::War);
    let sea = hex(5, 8);
    terrain(&mut s, sea, Terrain::Coast);
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    b.view = view_of(s, 0);
    let uv = unit_view(&b.view, u);
    assert_eq!(
        map_tap(&b.view, &[], Some(uv), None, 0, TapMode::Normal, sea, false),
        MapTap::Unreachable
    );
}

#[test]
fn an_archer_shoots_what_it_can_hit() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let at = hex(5, 5);
    let archer = unit(&mut s, 0, UnitKind::Archer, at);
    let target = at.neighbor(0).neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, target);
    let v = view_of(s, 0);
    let av = unit_view(&v, archer);
    let first = map_tap(&v, &[], Some(av), None, 0, TapMode::Normal, target, false);
    let MapTap::Preview { order } = first else {
        panic!("a shot to confirm")
    };
    assert_eq!(order.mode, TapMode::Ranged);
    let shot = Order::RangedAttack {
        unit: archer,
        target,
    };
    assert_eq!(
        map_tap(
            &v,
            &[],
            Some(av),
            Some(&order),
            0,
            TapMode::Normal,
            target,
            false
        ),
        MapTap::Order {
            order: shot.clone()
        }
    );
    // In ranged mode a click shoots at once; a shot draws no route.
    assert_eq!(
        map_tap(&v, &[], Some(av), None, 0, TapMode::Ranged, target, true),
        MapTap::Order { order: shot }
    );
    let aiming = Pointer {
        hover: Some(target),
        ..pointer(Some(Picked::Unit(archer)))
    };
    assert_eq!(turn_marks(&v, &[], &aiming, |_| None).route, None);
}

/// A click walks an Archer into an empty camp (it earns the Gold); only Ranged Attack shoots it. A guarded camp is shot.
#[test]
fn an_archer_walks_into_an_empty_camp_and_shoots_a_guarded_one() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let at = hex(5, 5);
    let archer = unit(&mut s, 0, UnitKind::Archer, at);
    let camp = at.neighbor(0).neighbor(0);
    let mut guarded = s.clone();
    unit(&mut guarded, 1, UnitKind::Spearman, camp);
    let shot = MapTap::Order {
        order: Order::RangedAttack {
            unit: archer,
            target: camp,
        },
    };
    for (state, empty) in [(s, true), (guarded, false)] {
        let mut v = view_of(state, 0);
        v.barbarian_camps = vec![legatum_core::view::BarbarianCampView {
            pos: camp,
            visible: true,
        }];
        let av = unit_view(&v, archer);
        let tap = |mode| map_tap(&v, &[], Some(av), None, 0, mode, camp, true);
        assert_eq!(tap(TapMode::Ranged), shot);
        let hover = Pointer {
            hover: Some(camp),
            ..pointer(Some(Picked::Unit(archer)))
        };
        let route = turn_marks(&v, &[], &hover, |_| None).route;
        if empty {
            let MapTap::Order { order } = tap(TapMode::Normal) else {
                panic!("a move to order")
            };
            assert!(
                matches!(order, Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } if to == camp)
            );
            assert!(route.is_some_and(|r| !r.attack));
        } else {
            assert_eq!(tap(TapMode::Normal), shot);
            assert!(route.is_none());
        }
    }
}

#[test]
fn a_failing_order_draws_no_line_and_its_unit_says_so() {
    let b = board();
    let v = &b.view;
    let orders = vec![
        Order::MoveUnit {
            unit: b.settler,
            to: hex(2, 4),
        },
        Order::SkipUnit { unit: b.soldier },
    ];
    let marks = turn_marks_with(v, &orders, &[0], &pointer(None), |_| None);
    assert!(marks.pending.is_empty());
    assert_eq!(
        marks.badges,
        vec![
            UnitMark {
                unit: b.settler,
                mark: OrderMark::Invalid
            },
            UnitMark {
                unit: b.soldier,
                mark: OrderMark::Skip
            },
        ]
    );
    // Accepted, the move is a line and a move badge.
    let marks = turn_marks_with(v, &orders, &[], &pointer(None), |_| None);
    assert_eq!(marks.pending.len(), 1);
    assert_eq!(marks.badges[0].mark, OrderMark::Move);
}

#[test]
fn a_standing_destination_draws_a_line_until_the_unit_is_given_an_order() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(2, 2));
    let to = hex(2, 6);
    s.units.get_mut(&settler).unwrap().goto = Some(to);
    let v = view_of(s, 0);
    let line = PendingLine {
        from: hex(2, 2),
        to,
        attack: false,
    };
    assert_eq!(
        turn_marks(&v, &[], &pointer(None), |_| None).pending,
        vec![line]
    );
    // Selected, its destination is its route, not a line.
    let picked = turn_marks(&v, &[], &pointer(Some(Picked::Unit(settler))), |_| None);
    assert!(picked.pending.is_empty() && picked.route.is_some());
    // Told to skip, it goes nowhere this turn.
    let skip = [Order::SkipUnit { unit: settler }];
    assert!(
        turn_marks(&v, &skip, &pointer(None), |_| None)
            .pending
            .is_empty()
    );
}

#[test]
fn a_selected_archers_queued_shot_outlines_its_target_and_wears_its_bow() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let at = hex(5, 5);
    let archer = unit(&mut s, 0, UnitKind::Archer, at);
    let target = at.neighbor(0).neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, target);
    let v = view_of(s, 0);
    let shot = [Order::RangedAttack {
        unit: archer,
        target,
    }];
    let picked = turn_marks(&v, &shot, &pointer(Some(Picked::Unit(archer))), |_| None);
    assert_eq!(picked.shot, Some(target));
    assert!(picked.pending.is_empty() && picked.route.is_none());
    assert_eq!(picked.badges[0].mark, OrderMark::Ranged);
    // Not selected, the shot is a line in attack ink; one that will fail draws nothing.
    let other = turn_marks(&v, &shot, &pointer(None), |_| None);
    assert_eq!((other.shot, other.pending.len()), (None, 1));
    assert!(other.pending[0].attack);
    let failing = turn_marks_with(
        &v,
        &shot,
        &[0],
        &pointer(Some(Picked::Unit(archer))),
        |_| None,
    );
    assert_eq!(failing.shot, None);
}

#[test]
fn the_strength_cue_marks_the_enemies_the_selected_unit_can_attack() {
    let b = board();
    let v = &b.view;
    let soldier = unit_view(v, b.soldier);
    let marks = strength_marks(v, soldier);
    // The enemy beside it, not the unit of the team at Peace.
    assert_eq!(marks.len(), 1);
    let m = marks[0];
    assert_eq!(unit_view(v, m.unit).pos, b.foe);
    // Two Spearmen at full health: as strong as each other.
    assert_eq!(m.theirs, m.yours);
    assert!(!m.neutral);
    // A civilian has no cue; nor does the selection's marks when target tags take its place.
    assert!(strength_marks(v, unit_view(v, b.settler)).is_empty());
    let marks = turn_marks(v, &[], &pointer(Some(Picked::Unit(b.soldier))), |_| None);
    assert_eq!(marks.strength.len(), 1);
}

#[test]
fn the_hover_is_marked_and_rings_what_a_click_would_select() {
    let b = board();
    let v = &b.view;
    let settler = unit_view(v, b.settler).pos;
    // Nothing in hand: your own Settler selects; an empty tile is only outlined.
    let over = |selected, hover, ping| {
        turn_marks(
            v,
            &[],
            &Pointer {
                hover: Some(hover),
                ping,
                ..pointer(selected)
            },
            |_| None,
        )
    };
    let own = over(None, settler, false);
    assert_eq!((own.hover, own.hover_select), (Some(settler), true));
    let empty = over(None, hex(5, 8), false);
    assert_eq!((empty.hover, empty.hover_select), (Some(hex(5, 8)), false));
    // With the Spearman in hand the enemy is an attack, not a select; armed Ping rings nothing and draws no route.
    let foe = over(Some(Picked::Unit(b.soldier)), b.foe, false);
    assert!(!foe.hover_select && foe.route.is_some());
    let ping = over(Some(Picked::Unit(b.soldier)), b.foe, true);
    assert!(!ping.hover_select && ping.route.is_none());
    // Off the map: no hover.
    assert_eq!(over(None, hex(5, -3), false).hover, None);
}

#[test]
fn a_route_dragged_from_the_unit_is_drawn_without_the_tap_again_mark() {
    let b = board();
    let v = &b.view;
    let to = hex(5, 8);
    let dragging = Pointer {
        drag: Some(to),
        hover: Some(b.foe),
        ..pointer(Some(Picked::Unit(b.soldier)))
    };
    let route = turn_marks(v, &[], &dragging, |_| None).route.unwrap();
    assert_eq!(route.steps.last().unwrap().hex, to);
    assert!(!route.confirm);
}

#[test]
fn shift_plans_the_next_stop_from_the_end_of_the_queued_route() {
    let b = board();
    let v = &b.view;
    let u = unit_view(v, b.soldier);
    let path = vec![u.pos.neighbor(2), u.pos.neighbor(2).neighbor(2)];
    let end = *path.last().unwrap();
    let orders = vec![Order::MoveUnitPath {
        unit: b.soldier,
        to: end,
        path: path.clone(),
        stop_on_block: true,
    }];
    let next = end.neighbor(2);
    let held = Pointer {
        hover: Some(next),
        stops: true,
        ..pointer(Some(Picked::Unit(b.soldier)))
    };
    let marks = turn_marks(v, &orders, &held, |_| None);
    let route = marks.route.unwrap();
    let tiles: Vec<Hex> = route.steps.iter().map(|s| s.hex).collect();
    assert_eq!(tiles, [path.clone(), vec![next]].concat());
    // The reach starts at the route's end, with the moves it leaves (none for a Spearman two tiles on).
    assert_eq!(marks.reach_from, Some(end));
    assert_eq!(
        crate::marks::route_moves_left(v, u, &path),
        (u.max_moves - 2).max(0)
    );
    // Without Shift the route is planned from the unit as usual.
    let loose = turn_marks(
        v,
        &orders,
        &Pointer {
            stops: false,
            ..held
        },
        |_| None,
    );
    assert_eq!(loose.reach_from, Some(u.pos));
    assert_eq!(loose.route.unwrap().steps.last().map(|s| s.hex), Some(next));
}

/// A one-tile move is queued as `MoveUnit`; a stop added to it keeps that tile. Shift draws the route
/// through it, and `route_leg` joined on it queues both tiles in order.
#[test]
fn a_stop_added_to_a_one_tile_move_keeps_that_tile() {
    let b = board();
    let v = &b.view;
    let u = unit_view(v, b.soldier);
    let first = u.pos.neighbor(2);
    let orders = vec![Order::MoveUnit {
        unit: b.soldier,
        to: first,
    }];
    assert_eq!(
        crate::unit_orders::waypoint_route(&orders, u),
        Some(vec![first])
    );
    let next = first.neighbor(2).neighbor(2);
    let held = Pointer {
        hover: Some(next),
        stops: true,
        ..pointer(Some(Picked::Unit(b.soldier)))
    };
    let marks = turn_marks(v, &orders, &held, |_| None);
    let tiles: Vec<Hex> = marks.route.unwrap().steps.iter().map(|s| s.hex).collect();
    assert_eq!(tiles.first(), Some(&first));
    assert_eq!(tiles.last(), Some(&next));
    assert_eq!(marks.reach_from, Some(first));
    // What is queued is what is drawn.
    let base = vec![first];
    let leg = crate::unit_orders::route_leg(v, &orders, u, &base, next).unwrap();
    assert_eq!(crate::unit_orders::join_route(u.pos, &base, &leg), tiles);
    // A move to a farther tile is no route to extend.
    let far = vec![Order::MoveUnit {
        unit: b.soldier,
        to: next,
    }];
    assert_eq!(crate::unit_orders::waypoint_route(&far, u), None);
}

/// A one-tile attack on a team you declared War on this turn is queued as `MoveUnit` while the view still says Peace:
/// a stop is refused on it (it ends in an attack), and Shift draws no route on from it. A unit or a city counts. A
/// one-tile move onto a teammate's tile still takes a stop.
#[test]
fn a_one_tile_attack_on_a_war_declared_this_turn_takes_no_stop() {
    use crate::intent::enemy_at;
    use crate::unit_orders::{route_ends_in_attack, waypoint_route};
    for city_target in [false, true] {
        let mut s = game_with(&[0, 1, 0], &[], RelationState::Peace);
        let at = hex(4, 5);
        let me = unit(&mut s, 0, UnitKind::Spearman, at);
        let theirs = at.neighbor(0);
        if city_target {
            city(&mut s, 1, theirs);
        } else {
            unit(&mut s, 1, UnitKind::Spearman, theirs);
        }
        let mate = at.neighbor(3);
        let settler = unit(&mut s, 2, UnitKind::Settler, mate);
        // The city's border grew over both, so neither holds up the War (#4136).
        (s.diplomacy.as_mut().unwrap().grown_over).extend([(me, at), (settler, mate)]);
        let view = view_of(s, 0);
        let u = unit_view(&view, me);
        let orders = vec![
            Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            },
            Order::MoveUnit {
                unit: me,
                to: theirs,
            },
        ];
        assert_eq!(waypoint_route(&orders, u), Some(vec![theirs]));
        // The old check missed it: the War is only queued.
        assert!(!enemy_at(&view, theirs));
        assert!(
            route_ends_in_attack(&view, &orders, theirs),
            "city {city_target}"
        );
        let held = Pointer {
            hover: Some(at.neighbor(2)),
            stops: true,
            ..pointer(Some(Picked::Unit(me)))
        };
        let marks = turn_marks(&view, &orders, &held, |_| None);
        assert_eq!(marks.reach_from, Some(at));
        // The click would be refused, so the queued attack stays drawn, never a route to the hovered tile (the Rust
        // preview does not yet open the way for a War declared this turn, so it may draw none).
        assert!(
            marks
                .route
                .is_none_or(|r| r.steps.last().map(|s| s.hex) == Some(theirs)),
            "no route on from the attack"
        );
        // A teammate's tile is no attack: a stop joins on it.
        let onto_mate = vec![Order::MoveUnit { unit: me, to: mate }];
        assert!(!route_ends_in_attack(&view, &onto_mate, mate));
        assert_eq!(waypoint_route(&onto_mate, u), Some(vec![mate]));
        let marks = turn_marks(
            &view,
            &onto_mate,
            &Pointer {
                hover: Some(mate.neighbor(3)),
                ..held
            },
            |_| None,
        );
        assert_eq!(marks.reach_from, Some(mate));
    }
}

/// Shift over a longer route that ends in an attack: a stop is refused, so the queued route stays drawn (in attack
/// ink, to the enemy), not a route to the hovered tile, and the reach is the unit's own.
#[test]
fn shift_over_a_longer_route_that_ends_in_an_attack_keeps_it_drawn() {
    use crate::unit_orders::route_ends_in_attack;
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let at = hex(4, 5);
    let me = unit(&mut s, 0, UnitKind::Horseman, at);
    let mid = at.neighbor(0);
    let enemy = mid.neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, enemy);
    let view = view_of(s, 0);
    let orders = vec![Order::MoveUnitPath {
        unit: me,
        to: enemy,
        path: vec![mid, enemy],
        stop_on_block: false,
    }];
    assert!(route_ends_in_attack(&view, &orders, enemy));
    let away = at.neighbor(3);
    let held = Pointer {
        hover: Some(away),
        stops: true,
        ..pointer(Some(Picked::Unit(me)))
    };
    let marks = turn_marks(&view, &orders, &held, |_| None);
    let route = marks.route.expect("the queued route stays drawn");
    assert_eq!(route.steps.last().map(|s| s.hex), Some(enemy));
    assert!(route.attack);
    assert_eq!(marks.reach_from, Some(at));
    // Without Shift the hover previews a move there as before.
    let plain = turn_marks(
        &view,
        &orders,
        &Pointer {
            stops: false,
            ..held
        },
        |_| None,
    );
    assert_eq!(
        plain.route.and_then(|r| r.steps.last().map(|s| s.hex)),
        Some(away)
    );
}

/// A Settler's one-tile move onto a unit of a team at Peace is no attack (a civilian never attacks, and no War is
/// queued): a stop joins on it and the Shift route starts from that tile, as on the web.
#[test]
fn a_settlers_one_tile_move_onto_a_unit_at_peace_takes_a_stop() {
    use crate::unit_orders::{route_ends_in_attack, waypoint_route};
    let mut s = game_with(&[0, 1], &[], RelationState::Peace);
    let at = hex(4, 5);
    let me = unit(&mut s, 0, UnitKind::Settler, at);
    let theirs = at.neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, theirs);
    let view = view_of(s, 0);
    let u = unit_view(&view, me);
    let orders = vec![Order::MoveUnit {
        unit: me,
        to: theirs,
    }];
    assert_eq!(waypoint_route(&orders, u), Some(vec![theirs]));
    assert!(!route_ends_in_attack(&view, &orders, theirs));
    let held = Pointer {
        hover: Some(theirs.neighbor(0)),
        stops: true,
        ..pointer(Some(Picked::Unit(me)))
    };
    let marks = turn_marks(&view, &orders, &held, |_| None);
    assert_eq!(marks.reach_from, Some(theirs));
    assert_eq!(
        marks.route.and_then(|r| r.steps.first().map(|s| s.hex)),
        Some(theirs),
        "the Shift route starts from the queued tile"
    );
}

/// The queued orders for an attack on team 1, declared this turn: War, then a move onto `to`.
fn declared_attack(me: UnitId, to: Hex) -> Vec<Order> {
    vec![
        Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        },
        Order::MoveUnit { unit: me, to },
    ]
}

/// A unit two tiles off with an attack queued on a War declared this turn: the move is a plain `MoveUnit` that
/// `waypoint_route` does not see, so Shift used to plan a new route that replaced the attack. A stop is refused on it
/// (`queued_attack`), and Shift keeps the attack drawn (#2779).
#[test]
fn a_longer_attack_on_a_war_declared_this_turn_takes_no_stop() {
    use crate::unit_orders::{queued_attack, waypoint_route};
    let mut s = game_with(&[0, 1], &[], RelationState::Peace);
    let at = hex(4, 5);
    let me = unit(&mut s, 0, UnitKind::Horseman, at);
    let theirs = at.neighbor(0).neighbor(0);
    unit(&mut s, 1, UnitKind::Spearman, theirs);
    let view = view_of(s, 0);
    let orders = declared_attack(me, theirs);
    assert_eq!(waypoint_route(&orders, unit_view(&view, me)), None);
    assert_eq!(queued_attack(&view, &orders, me), Some(theirs));
    let held = Pointer {
        hover: Some(at.neighbor(3)),
        stops: true,
        ..pointer(Some(Picked::Unit(me)))
    };
    let marks = turn_marks(&view, &orders, &held, |_| None);
    assert_eq!(marks.reach_from, Some(at));
    let route = marks.route.expect("the attack stays drawn");
    assert_eq!(route.steps.last().map(|s| s.hex), Some(theirs));
    assert!(route.attack);
}

/// The Rust map draws a queued attack on a War declared this turn as the ordinary map does, planned with the War in
/// force: into a city, onto a unit inside their closed borders, and onto a unit in open ground, each with its attack
/// end (#2779).
#[test]
fn a_queued_attack_on_a_war_declared_this_turn_is_drawn() {
    for target in ["city", "borders", "open"] {
        let mut s = game_with(&[0, 1], &[], RelationState::Peace);
        let at = hex(4, 5);
        let me = unit(&mut s, 0, UnitKind::Horseman, at);
        let theirs = at.neighbor(0).neighbor(0);
        match target {
            "city" => {
                city(&mut s, 1, theirs);
            }
            "borders" => {
                city(&mut s, 1, theirs.neighbor(0));
                unit(&mut s, 1, UnitKind::Spearman, theirs);
            }
            _ => {
                unit(&mut s, 1, UnitKind::Spearman, theirs);
            }
        }
        let view = view_of(s, 0);
        let marks = turn_marks(
            &view,
            &declared_attack(me, theirs),
            &pointer(Some(Picked::Unit(me))),
            |_| None,
        );
        let route = marks
            .route
            .unwrap_or_else(|| panic!("{target}: the attack is drawn"));
        assert_eq!(route.steps.last().map(|s| s.hex), Some(theirs), "{target}");
        assert!(route.attack, "{target}: in attack ink");
    }
}

/// A Settler's right-click on a unit of a team at Peace queues the move there, as the ordinary map's `moveSelected`
/// does (a civilian never attacks); a tap still selects that unit (#2779).
#[test]
fn a_settlers_right_click_on_a_unit_at_peace_moves_there() {
    let b = board();
    let v = &b.view;
    let settler = unit_view(v, b.settler).clone();
    let tap = |hex, now| map_tap(v, &[], Some(&settler), None, 0, TapMode::Normal, hex, now);
    assert_eq!(tap(b.calm, false), MapTap::Select);
    assert!(
        matches!(tap(b.calm, true), MapTap::Order { order: Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } } if to == b.calm),
        "{:?}",
        tap(b.calm, true)
    );
}

/// Your Bomber in its hangar at (3, 5), another city of yours at (9, 5), an enemy Spearman at War at (5, 5) and one of
/// a team at Peace at (3, 7).
fn airbase() -> (PlayerView, UnitId, CityId, CityId) {
    let mut s = game_with(&[0, 1, 2], &[], RelationState::War);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = RelationState::Peace;
        }
    }
    let (home, other) = (city(&mut s, 0, hex(3, 5)), city(&mut s, 0, hex(9, 5)));
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 2, UnitKind::Spearman, hex(3, 7));
    let plane = s.alloc_unit_id();
    s.aircraft.push(legatum_core::state::Aircraft {
        id: plane,
        kind: UnitKind::Bomber,
        city: home,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    (view_of(s, 0), plane, home, other)
}

#[test]
fn a_base_shows_its_rings_and_the_open_pickers_tiles() {
    use crate::air::{AirPick, air_order_line, air_overlay, recon_targets};
    let (v, plane, home, other) = airbase();
    let base = hex(3, 5);
    // Selected with no picker open: the Bomber's ring, nothing to pick.
    let o = air_overlay(&v, home, None, None, None, &[]).expect("a base with an aircraft");
    assert_eq!(o.center, base);
    assert_eq!(o.rings.len(), 1);
    assert!(!o.rings[0].guard && o.rings[0].label.starts_with("Bomber strikes"));
    assert!(o.candidates.is_empty() && o.pick.is_none());
    // A city with no aircraft shows nothing.
    assert!(air_overlay(&v, other, None, None, None, &[]).is_none());
    let open = |what| air_overlay(&v, home, Some(plane), Some(what), None, &[]).unwrap();
    // A strike offers the enemy at War and the team at Peace (a tap asks about War first).
    let strike = open(AirPick::Strike);
    assert_eq!(strike.pick, Some(AirPick::Strike));
    assert!(strike.candidates.contains(&hex(5, 5)) && strike.candidates.contains(&hex(3, 7)));
    assert!(!strike.candidates.contains(&base));
    // A rebase offers your other city; a recon every tile in reach.
    assert_eq!(open(AirPick::Rebase).candidates, vec![hex(9, 5)]);
    assert_eq!(
        open(AirPick::Recon).candidates,
        recon_targets(&v, base, UnitKind::Bomber)
    );
    // A strike ordered: a line from the base in attack ink; the aircraft selected marks its base.
    let order = Order::AirStrike {
        plane,
        target: hex(5, 5),
    };
    let line = PendingLine {
        from: base,
        to: hex(5, 5),
        attack: true,
    };
    assert_eq!(air_order_line(&v, &order), Some(line));
    let marks = turn_marks(&v, &[order], &pointer(Some(Picked::Air(plane))), |o| {
        air_order_line(&v, o)
    });
    assert_eq!(marks.selected, Some(base));
    assert_eq!(marks.pending, vec![line]);
    let rebase = Order::Rebase { plane, to: other };
    assert_eq!(
        air_order_line(&v, &rebase).map(|l| (l.to, l.attack)),
        Some((hex(9, 5), false))
    );
}

/// The selected aircraft stands on its base as a unit, for the map to paint it there.
#[test]
fn a_selected_aircraft_stands_on_its_base() {
    let (v, plane, _, _) = airbase();
    let a = v.aircraft.iter().find(|a| a.id == plane).unwrap();
    let u = crate::air::aircraft_as_unit(&v, a).expect("its base is in view");
    assert_eq!(
        (u.id, u.kind, u.pos, u.owner),
        (plane, a.kind, hex(3, 5), a.owner)
    );
    assert!(u.military);
}

/// A right-click by `mine`, a Pikeman of player 0, on the city of `owner` that player 2 guards (#4590).
/// `with_guard`: how player 0 stands with player 2. Player 1 is player 0's enemy. The guard's empire is allied
/// with `owner`, never with both sides of a War (`diplomacy::end_warring_alliances`).
fn click_on_a_guarded_city(
    owner: u8,
    with_guard: RelationState,
    far: bool,
) -> (GameState, CityId, UnitId, UnitId, MapTap) {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Rome, Faction::Switzerland, Faction::Athens],
        RelationState::War,
    );
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = with_guard;
        } else if owner == 1 && r.between(TeamId(1), TeamId(2)) {
            r.state = RelationState::Alliance;
        }
    }
    for owner in 0..3 {
        city(&mut s, owner, hex(1 + 4 * i32::from(owner), 1));
    }
    let at = hex(5, 6);
    let town = city(&mut s, owner, at);
    s.cities.get_mut(&town).unwrap().hp = 0;
    let guard = unit(&mut s, 2, UnitKind::Spearman, at);
    let from = if far { hex(5, 9) } else { at.neighbor(0) };
    let mine = unit(&mut s, 0, UnitKind::Pikeman, from);
    legatum_core::visibility::reveal_all_to_team(&mut s, PlayerId(0));
    let v = player_view(&s, PlayerId(0));
    let u = unit_view(&v, mine);
    let tap = map_tap(&v, &[], Some(u), None, 0, TapMode::Normal, at, true);
    (s, town, guard, mine, tap)
}

#[test]
fn a_guard_that_gives_way_never_asks_for_war() {
    use RelationState::{Alliance, Peace};
    // Your enemy's city, guarded by an empire you are at Peace with; and your own, guarded by your ally.
    for (owner, relation) in [(1, Peace), (0, Alliance)] {
        for far in [false, true] {
            let case = format!("{owner} {relation:?} {far}");
            let (mut s, town, guard, mine, tap) = click_on_a_guarded_city(owner, relation, far);
            let MapTap::Order { order } = tap else {
                panic!("{case}: {tap:?}")
            };
            let at = s.cities[&town].pos;
            let me = PlayerId(0);
            let v = player_view(&s, me);
            assert_eq!(
                crate::route::player_route(&v, &[], mine, at).risk,
                None,
                "{case}"
            );
            assert_eq!(
                validate_orders(&s, me, std::slice::from_ref(&order)),
                vec![],
                "{case}"
            );
            // The engine does what the click promised, with no War on the guard's empire.
            let mut orders = std::collections::BTreeMap::from([(me, vec![order])]);
            for _ in 0..4 {
                (s, _) = resolve_turn(&s, &orders);
                orders.clear();
            }
            assert_eq!(
                (s.cities[&town].owner, s.units[&mine].pos),
                (me, at),
                "{case}"
            );
            assert_ne!(s.units[&guard].pos, at, "{case}");
            let relations = &s.diplomacy.as_ref().unwrap().relations;
            let kept = relations.iter().find(|r| r.between(TeamId(0), TeamId(2)));
            assert_eq!(kept.unwrap().state, relation, "{case}");
        }
    }
}

#[test]
fn a_guarded_city_at_peace_still_asks_for_war() {
    // Its guard at Peace with you, or your enemy: a move asks about the city either way.
    for with_guard in [RelationState::Peace, RelationState::War] {
        let (mut s, _, _, mine, _) = click_on_a_guarded_city(1, with_guard, false);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Peace;
            }
        }
        let tap = |s: &GameState| {
            let v = player_view(s, PlayerId(0));
            let u = unit_view(&v, mine);
            map_tap(&v, &[], Some(u), None, 0, TapMode::Normal, hex(5, 6), true)
        };
        assert_eq!(tap(&s), MapTap::Peaceful, "{with_guard:?}");
        // A shot at a guard at War, from outside the city's closed land, needs no War on the city.
        let archer = s.units.get_mut(&mine).unwrap();
        archer.kind = UnitKind::Archer;
        archer.pos = archer.pos.neighbor(0);
        let shoots = matches!(
            tap(&s),
            MapTap::Order {
                order: Order::RangedAttack { .. }
            }
        );
        assert_eq!(shoots, with_guard == RelationState::War, "{with_guard:?}");
    }
}

#[test]
fn a_guard_that_cannot_take_the_units_tile_keeps_the_city_out_of_reach() {
    let (mut s, town, _, mine, _) = click_on_a_guarded_city(0, RelationState::Alliance, false);
    let at = s.cities[&town].pos;
    let reaches = |s: &GameState| {
        let v = player_view(s, PlayerId(0));
        crate::reach::reach_tiles(&v, unit_view(&v, mine), None).contains(&v.index(at).unwrap())
    };
    assert!(reaches(&s));
    let from = s.units[&mine].pos;
    terrain(&mut s, from, Terrain::Mountains);
    assert!(!reaches(&s));
    let order = Order::MoveUnit { unit: mine, to: at };
    let errors = validate_orders(&s, PlayerId(0), &[order]);
    assert!(
        errors[0].message.contains("can't change places"),
        "{errors:?}"
    );
}
