//! Tests for the map's marks and taps (`marks`, `map_tap`), which the iPhone and the web's Rust map share.

use crate::PointerIntent;
use crate::intent::{TapMode, TapOrder};
use crate::map_tap::{MapTap, confirmed_order, map_tap};
use crate::marks::{
    OrderMark, PendingLine, Picked, Pointer, TagTone, UnitMark, preview_destination,
    strength_marks, target_tag, turn_marks, turn_marks_with,
};
use crate::tests::{city, game_with, hex, terrain, unit, unit_view, view_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::*;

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
    let tag = tag_on(b.foe);
    assert!(marks.with_tags(vec![tag]).strength.is_empty());
}

fn tag_on(hex: Hex) -> crate::marks::TargetTag {
    crate::marks::TargetTag {
        hex,
        text: "−12".into(),
        tone: TagTone::Hit,
    }
}

#[test]
fn a_target_tag_reads_like_the_forecast_strip() {
    let f: legatum_core::forecast::BattleForecast = serde_json::from_value(serde_json::json!({
        "attacker_strength": {"total": 20, "parts": []},
        "defender_strength": {"total": 20, "parts": []},
        "win_chance": 0, "loss_chance": 0,
        "expected_damage_to_attacker": 10, "expected_damage_to_defender": 24,
        "attacker_hp": 100, "defender_hp": 100, "ranged": false
    }))
    .expect("a forecast");
    let at = hex(1, 1);
    let text = |win, loss, dealt, walls| {
        let t = target_tag(at, &f, win, loss, dealt, walls);
        (t.text, t.tone)
    };
    assert_eq!(text(0, 0, 24, 0), ("−24".into(), TagTone::Hit));
    assert_eq!(text(100, 0, 40, 0), ("−40 ✕".into(), TagTone::Kill));
    assert_eq!(text(0, 100, 8, 0), ("−8".into(), TagTone::Loss));
    assert_eq!(text(0, 0, 10, 12), ("Walls −12".into(), TagTone::Hit));
    assert_eq!(text(0, 0, 30, 12), ("−18".into(), TagTone::Hit));
}
