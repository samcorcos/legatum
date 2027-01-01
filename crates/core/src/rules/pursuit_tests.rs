//! Regressions for playtest G2: a melee attack targets the unit, not its tile, and a move
//! onto a unit of a team at Peace is never a silent bounce.
use super::*;
use crate::diplomacy::RelationState;
use crate::rules::test_support::*;
use crate::{Order, resolve_turn};

fn move_to(unit: UnitId, to: Hex) -> Order {
    Order::MoveUnit { unit, to }
}

fn two(p0: Vec<Order>, p1: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(PlayerId(0), p0), (PlayerId(1), p1)])
}

fn battles_on(events: &[Event], target: UnitId) -> Vec<Hex> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Battle {
                defender: crate::events::Defender::Unit { unit, .. },
                at,
                ..
            } if *unit == target => Some(*at),
            _ => None,
        })
        .collect()
}

fn pursuit(events: &[Event], attacker: UnitId) -> Option<(PursuitOutcome, Option<Hex>)> {
    events.iter().find_map(|e| match e {
        Event::AttackPursuit {
            unit,
            outcome,
            target_at,
            ..
        } if *unit == attacker => Some((*outcome, *target_at)),
        _ => None,
    })
}

fn at_peace(s: &mut GameState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Peace;
    }
}

/// Straight line a -> m -> b, so the attacker's first step toward b is always m.
fn line(start: Hex, dir: usize) -> (Hex, Hex, Hex) {
    let m = start.neighbor(dir);
    (start, m, m.neighbor(dir))
}

#[test]
fn outrider_stationary_horse_is_hit_but_moving_horse_escapes() {
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let away = b.neighbor(0);
    let spear = unit(&mut s, 0, UnitKind::Spearman, a);
    let horse = unit(&mut s, 1, UnitKind::Horseman, b);
    s.units.get_mut(&horse).unwrap().fortify = 6;
    let (stationary, hits) = resolve_units(&s, &two(vec![move_to(spear, b)], vec![]));
    assert_eq!(battles_on(&hits, horse), vec![b]);
    assert_eq!(stationary.units[&spear].pos, m);

    let (escaped, events) = resolve_units(
        &s,
        &two(vec![move_to(spear, b)], vec![move_to(horse, away)]),
    );
    assert!(battles_on(&events, horse).is_empty(), "{events:?}");
    assert_eq!(escaped.units[&spear].pos, m);
    assert_eq!(escaped.units[&horse].pos, away);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { unit, reason, .. }
        if *unit == spear && reason == "The Swiss Horseman rode away before your Spearman reached it.")),
        "{events:?}"
    );
    assert_eq!(escaped.units[&spear].attack_target, None);
}

#[test]
fn outrider_adjacent_spear_still_hits_a_leaving_horse() {
    let mut s = game(&[0, 1]);
    let (_, b, away) = line(hex(3, 5), 0);
    let spear = unit(&mut s, 0, UnitKind::Spearman, b);
    let horse = unit(&mut s, 1, UnitKind::Horseman, away);
    let further = away.neighbor(0);
    let (_, events) = resolve_units(
        &s,
        &two(vec![move_to(spear, away)], vec![move_to(horse, further)]),
    );
    assert!(!battles_on(&events, horse).is_empty(), "{events:?}");
}

#[test]
fn outrider_horse_escapes_when_spear_detours_around_a_friend() {
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let spear = unit(&mut s, 0, UnitKind::Spearman, a);
    unit(&mut s, 0, UnitKind::Spearman, m);
    let horse = unit(&mut s, 1, UnitKind::Horseman, b);
    let away = b.neighbor(0);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spear, b)], vec![move_to(horse, away)]),
    );
    assert!(battles_on(&events, horse).is_empty(), "{events:?}");
    assert_eq!(next.units[&horse].pos, away);
    assert_eq!(next.units[&spear].pos.distance(a), 1);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { unit, reason, .. }
        if *unit == spear && reason.contains("rode away"))),
        "{events:?}"
    );
}

#[test]
fn g2_target_that_sidesteps_within_reach_is_attacked_where_it_ends() {
    // Before G2 the Spearman walked into the vacated tile and no battle happened.
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    assert_eq!((b.distance(c), m.distance(c)), (1, 1));
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let scout = unit(&mut s, 1, UnitKind::Scout, b);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(scout, c)]),
    );
    assert_eq!(battles_on(&events, scout), vec![c], "{events:?}");
    assert_eq!(
        pursuit(&events, spearman),
        Some((PursuitOutcome::Attacked, Some(c)))
    );
    assert_eq!(next.units[&spearman].pos, m, "attacking ends movement");
    if next.units.contains_key(&scout) {
        // One attack per order (G18): it stays where it fought and needs orders.
        let u = &next.units[&spearman];
        assert_eq!((u.goto, u.attack_target), (None, None));
        assert!(u.path.is_empty());
    }
}

#[test]
fn g2_pursuit_is_the_same_from_either_seat() {
    // Pillar 7: swapping who attacks (seat and unit ids) gives the mirror result.
    for (atk, def) in [(0u8, 1u8), (1, 0)] {
        let mut s = game(&[0, 1]);
        let (a, m, b) = line(hex(3, 5), 0);
        let c = m.neighbor(1);
        let (target, spearman) = if atk == 1 {
            let t = unit(&mut s, def, UnitKind::Scout, b);
            (t, unit(&mut s, atk, UnitKind::Spearman, a))
        } else {
            let so = unit(&mut s, atk, UnitKind::Spearman, a);
            (unit(&mut s, def, UnitKind::Scout, b), so)
        };
        let mut orders = BTreeMap::new();
        orders.insert(PlayerId(atk), vec![move_to(spearman, b)]);
        orders.insert(PlayerId(def), vec![move_to(target, c)]);
        let (_, events) = resolve_units(&s, &orders);
        assert_eq!(battles_on(&events, target), vec![c], "attacker seat {atk}");
    }
}

#[test]
fn g18_target_that_outruns_the_attacker_is_followed_then_the_order_ends() {
    let mut s = game(&[0, 1]);
    let (a, _, b) = line(hex(2, 5), 0);
    let far = b.neighbor(0).neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let scout = unit(&mut s, 1, UnitKind::Scout, b);
    let (s1, e1) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(scout, far)]),
    );
    assert!(battles_on(&e1, scout).is_empty());
    assert_eq!(s1.units[&scout].pos, far);
    assert_eq!(
        pursuit(&e1, spearman),
        Some((PursuitOutcome::Followed, Some(far)))
    );
    let u = &s1.units[&spearman];
    assert_eq!(u.pos, b, "followed into the vacated tile");
    assert_eq!(
        (u.goto, u.attack_target),
        (None, None),
        "an attack lasts one turn: the unit needs orders (G18)"
    );
    // Next turn, with no new order, it does not attack.
    let (s2, e2) = resolve_units(&s1, &no_orders());
    assert!(battles_on(&e2, scout).is_empty());
    assert_eq!(s2.units[&spearman].pos, b);
}

#[test]
fn g2_target_that_leaves_sight_ends_the_order_and_says_so() {
    let mut s = game(&[0, 1]);
    let (a, _, b) = line(hex(1, 5), 0);
    let gone = b.neighbor(0).neighbor(0).neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let scout = unit(&mut s, 1, UnitKind::Scout, b);
    let (s1, e1) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(scout, gone)]),
    );
    assert_eq!(s1.units[&scout].pos, gone);
    assert_eq!(
        pursuit(&e1, spearman),
        Some((PursuitOutcome::LostSight, None))
    );
    let u = &s1.units[&spearman];
    assert_eq!((u.goto, u.attack_target), (None, None), "no dangling route");
    assert!(battles_on(&e1, scout).is_empty());
}

#[test]
fn g2_pursuit_fights_the_escort_that_screens_a_fleeing_civilian() {
    // The playtest case: a Settler stepped under its escort; the pursuer fights the escort
    // under the ordinary combat rules instead of stopping beside it. A surviving escort keeps
    // the Settler, and the pursuer's order ends after that one attack (G18).
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Spearman, c);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(settler, c)]),
    );
    assert_eq!(battles_on(&events, escort), vec![c], "{events:?}");
    assert!(next.units[&escort].hp < 100);
    assert_eq!(next.units[&settler].owner, PlayerId(1));
    assert_eq!(next.units[&settler].pos, c);
    assert_eq!(next.units[&spearman].pos, m);
    let u = &next.units[&spearman];
    assert_eq!(
        (u.goto, u.attack_target),
        (None, None),
        "one attack per order"
    );
    assert!(
        pursuit(&events, spearman).is_none(),
        "the battle explains the stop, not a 'couldn't reach it' line: {events:?}"
    );
}

#[test]
fn g2_pursuit_that_beats_the_escort_moves_in_and_takes_the_civilian() {
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Scout, c);
    s.units.get_mut(&escort).unwrap().hp = 1;
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(settler, c)]),
    );
    assert_eq!(battles_on(&events, escort), vec![c], "{events:?}");
    assert!(!next.units.contains_key(&escort));
    assert_eq!(next.units[&spearman].pos, c);
    assert_eq!(
        next.units[&settler].owner,
        PlayerId(0),
        "captured: {events:?}"
    );
}

fn move_blocked(events: &[Event], attacker: UnitId) -> Option<&str> {
    events.iter().find_map(|e| match e {
        Event::MoveBlocked { unit, reason, .. } if *unit == attacker => Some(reason.as_str()),
        _ => None,
    })
}

#[test]
fn g2_escorted_civilian_that_steps_into_its_city_is_sheltered_and_the_report_says_so() {
    // The city shields what stands in it: no attack, and the report names the shelter rather
    // than a generic "couldn't reach it".
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    city(&mut s, 1, c, 1);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Spearman, c);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(settler, c)]),
    );
    assert!(battles_on(&events, escort).is_empty(), "{events:?}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Battle { .. })),
        "{events:?}"
    );
    assert_eq!(next.units[&settler].owner, PlayerId(1));
    assert_eq!(next.units[&spearman].pos, m);
    assert_eq!(pursuit(&events, spearman), None, "{events:?}");
    assert_eq!(
        move_blocked(&events, spearman),
        Some("The Swiss Settler took shelter in a city before your Spearman reached it.")
    );
    let u = &next.units[&spearman];
    assert_eq!((u.goto, u.attack_target), (None, None));
}

#[test]
fn g2_escort_beyond_this_turns_moves_is_approached_not_fought() {
    let mut s = game(&[0, 1]);
    let (a, _, b) = line(hex(2, 5), 0);
    let c = b.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Spearman, c);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(settler, c)]),
    );
    assert!(battles_on(&events, escort).is_empty(), "{events:?}");
    assert_eq!(next.units[&settler].pos, c);
    assert_eq!(
        next.units[&spearman].pos, b,
        "followed into the vacated tile"
    );
    assert_eq!(
        pursuit(&events, spearman),
        Some((PursuitOutcome::Followed, Some(c)))
    );
    let u = &next.units[&spearman];
    assert_eq!(
        (u.goto, u.attack_target),
        (None, None),
        "one turn only (G18)"
    );
}

#[test]
fn g2_escorted_civilian_that_leaves_sight_ends_the_order_and_says_so() {
    let mut s = game(&[0, 1]);
    let (a, _, b) = line(hex(1, 5), 0);
    // The Settler takes a road through a Forest to its escort; the trees hide it from the
    // pursuer, which follows into the tile it left.
    lay_road(&mut s, b, 0, 2);
    set_terrain(&mut s, b.neighbor(0), Terrain::Forest);
    let gone = b.neighbor(0).neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Spearman, gone);
    let (next, events) = resolve_units(
        &s,
        &two(vec![move_to(spearman, b)], vec![move_to(settler, gone)]),
    );
    assert_eq!(next.units[&settler].pos, gone, "{events:?}");
    assert!(battles_on(&events, escort).is_empty(), "{events:?}");
    assert_eq!(
        pursuit(&events, spearman),
        Some((PursuitOutcome::LostSight, None)),
        "{events:?}"
    );
    let u = &next.units[&spearman];
    assert_eq!((u.goto, u.attack_target), (None, None), "no dangling route");
}

#[test]
fn g2_escort_of_a_team_at_peace_is_never_fought() {
    // Only a hostile escort screens: a unit of a team at Peace is never attacked by a pursuit.
    let mut s = game(&[0, 1, 2]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.a == TeamId(2) || r.b == TeamId(2) {
            r.state = RelationState::Peace;
        }
    }
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let neutral = unit(&mut s, 2, UnitKind::Spearman, c);
    let orders = BTreeMap::from([
        (PlayerId(0), vec![move_to(spearman, b)]),
        (PlayerId(1), vec![move_to(settler, c)]),
    ]);
    let (next, events) = resolve_units(&s, &orders);
    assert!(battles_on(&events, neutral).is_empty(), "{events:?}");
    assert_eq!(next.units[&neutral].hp, 100);
}

#[test]
fn g2_pursuit_that_kills_the_escort_but_cannot_move_in_reports_only_the_battle() {
    // The escort falls, but a third side's attacker contests the tile, so the pursuer does not
    // enter: no capture, and the battle (not a "couldn't reach it" line) explains the stop.
    let mut s = game(&[0, 1, 2]);
    let (a, m, b) = line(hex(3, 5), 0);
    let c = m.neighbor(1);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let settler = unit(&mut s, 1, UnitKind::Settler, b);
    let escort = unit(&mut s, 1, UnitKind::Scout, c);
    s.units.get_mut(&escort).unwrap().hp = 1;
    let rival = unit(&mut s, 2, UnitKind::Spearman, c.neighbor(1).neighbor(1));
    let orders = BTreeMap::from([
        (PlayerId(0), vec![move_to(spearman, b)]),
        (PlayerId(1), vec![move_to(settler, c)]),
        (PlayerId(2), vec![move_to(rival, c)]),
    ]);
    let (next, events) = resolve_units(&s, &orders);
    assert_eq!(battles_on(&events, escort), vec![c, c], "{events:?}");
    assert!(!next.units.contains_key(&escort));
    assert_eq!(
        next.units[&spearman].pos, m,
        "the contested tile stays empty"
    );
    assert_eq!(
        (next.units[&settler].owner, next.units[&settler].pos),
        (PlayerId(1), c),
        "no capture without moving in"
    );
    assert_eq!(
        pursuit(&events, spearman),
        None,
        "the battle explains the stop: {events:?}"
    );
    let u = &next.units[&spearman];
    assert_eq!(
        (u.goto, u.attack_target),
        (None, None),
        "one attack per order"
    );
}

#[test]
fn g2_plain_move_never_pursues() {
    // An empty destination is a move, not an attack order: no target to follow.
    let mut s = game(&[0, 1]);
    let (a, m, b) = line(hex(3, 5), 0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, a);
    let scout = unit(&mut s, 1, UnitKind::Scout, m.neighbor(1).neighbor(1));
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(spearman, b)],
            vec![move_to(scout, m.neighbor(1))],
        ),
    );
    assert_eq!(next.units[&spearman].attack_target, None);
    assert!(pursuit(&events, spearman).is_none());
}

#[test]
fn g2_ranged_fire_resolves_before_the_target_can_move() {
    // Ranged attacks resolve from the turn-start snapshot (phase 2), so a target cannot slip
    // out of range before the shot.
    let mut s = game(&[0, 1]);
    let (a, _, b) = line(hex(3, 5), 0);
    let archer = unit(&mut s, 0, UnitKind::Archer, a);
    let scout = unit(&mut s, 1, UnitKind::Scout, b);
    let away = b.neighbor(0).neighbor(0);
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![Order::RangedAttack {
                unit: archer,
                target: b,
            }],
            vec![move_to(scout, away)],
        ),
    );
    assert_eq!(battles_on(&events, scout), vec![b]);
    if let Some(sc) = next.units.get(&scout) {
        assert!(sc.hp < 100);
    }
}

#[test]
fn g2_move_onto_a_peaceful_unit_names_it_in_the_report() {
    // The playtest case: the Spearman was ordered onto an adjacent Scout of a team at Peace.
    // The report identifies the peaceful unit that blocks the move.
    let mut s = game(&[0, 1]);
    at_peace(&mut s);
    let here = hex(3, 5);
    let there = here.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let scout = unit(&mut s, 1, UnitKind::Scout, there);
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(spearman, there)],
            vec![move_to(scout, there.neighbor(1))],
        ),
    );
    assert_eq!(
        next.units[&spearman].attack_target, None,
        "no War: no attack"
    );
    let want = format!("{PEACE_BLOCK_PREFIX}P1's Scout");
    assert!(
        events.iter().any(|e| matches!(e, Event::MoveBlocked { unit, reason, .. } if *unit == spearman && *reason == want)),
        "{events:?}"
    );
    assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })));
}

/// A full-turn fixture (diplomacy resolves at the turn boundary), with a city per empire.
fn peace_game() -> GameState {
    let mut s = game(&[0, 1]);
    at_peace(&mut s);
    city(&mut s, 0, hex(1, 1), 1);
    city(&mut s, 1, hex(10, 8), 1);
    s
}

#[test]
fn g20_ranged_attack_on_city_validates_and_fires_with_same_turn_surprise_war() {
    let mut s = peace_game();
    let target = hex(10, 8);
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(8, 8));
    crate::visibility::update_explored(&mut s);
    let shot = Order::RangedAttack {
        unit: archer,
        target,
    };
    let war = Order::DeclareWar {
        against: TeamId(1),
        breach: false,
    };
    // Without the declaration the error says why (Peace), not that nothing is there.
    let errors = crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&shot));
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].message.contains("not at War"),
        "{:?}",
        errors[0].message
    );
    let empty = Order::RangedAttack {
        unit: archer,
        target: hex(9, 9),
    };
    let errors = crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&empty));
    assert_eq!(
        errors.first().map(|e| e.message.as_str()),
        Some("no enemy unit or city to attack there")
    );
    let orders = orders(0, vec![war, shot]);
    assert!(crate::validate_orders(&s, PlayerId(0), &orders[&PlayerId(0)]).is_empty());
    let (_, events) = resolve_turn(&s, &orders);
    assert!(
        events.iter().any(|e| matches!(e, Event::Battle {
        attacker, defender: crate::events::Defender::City { .. }, ..
    } if *attacker == archer)),
        "{events:?}"
    );
}

fn war_declared(events: &[Event]) -> Option<u32> {
    events.iter().find_map(|e| match e {
        Event::WarDeclared { relation } => Some(relation.effective_turn),
        _ => None,
    })
}

#[test]
fn g20_declaring_war_at_plain_peace_attacks_this_turn() {
    // Civ 6 surprise war: no treaty, so the War starts now and the attack resolves now.
    let mut s = peace_game();
    let here = hex(4, 5);
    let there = here.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let scout = unit(&mut s, 1, UnitKind::Scout, there);
    let step = there.neighbor(1);
    let orders = two(
        vec![
            Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            },
            move_to(spearman, there),
        ],
        vec![move_to(scout, step)],
    );
    let (s1, e1) = resolve_turn(&s, &orders);
    assert!(
        !e1.iter().any(|e| matches!(e, Event::OrderFailed { .. })
            || matches!(e, Event::MoveBlocked { unit, .. } if *unit == spearman)),
        "{e1:?}"
    );
    assert_eq!(war_declared(&e1), Some(s.turn), "War starts this turn");
    let declared_at = e1
        .iter()
        .position(|e| matches!(e, Event::WarDeclared { .. }))
        .unwrap();
    let battle_at = e1
        .iter()
        .position(|e| matches!(e, Event::Battle { .. }))
        .expect("the attack resolves this turn");
    assert!(declared_at < battle_at, "declared before the battle");
    assert!(!battles_on(&e1, scout).is_empty(), "{e1:?}");
    assert_ne!(
        pursuit(&e1, spearman).map(|p| p.0),
        Some(PursuitOutcome::AwaitingWar)
    );
    assert!(s1.at_war(PlayerId(0), PlayerId(1)));
    if s1.units.contains_key(&scout) {
        let u = &s1.units[&spearman];
        assert_eq!((u.goto, u.attack_target), (None, None), "one attack (G18)");
    }
}

fn sign_alliance(s: &mut GameState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Alliance;
        r.security = Some(crate::diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 0,
            protected_until: 0,
            coalition_target: None,
        });
    }
}

#[test]
fn g20_war_on_an_ally_still_holds_the_attack_for_the_first_turn_of_war() {
    let mut s = peace_game();
    sign_alliance(&mut s);
    let here = hex(4, 5);
    let there = here.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let scout = unit(&mut s, 1, UnitKind::Scout, there);
    let step = there.neighbor(1);
    let orders = two(
        vec![
            Order::DeclareWar {
                against: TeamId(1),
                breach: true,
            },
            move_to(spearman, there),
        ],
        vec![move_to(scout, step)],
    );
    let (s1, e1) = resolve_turn(&s, &orders);
    assert_eq!(
        war_declared(&e1),
        Some(s.turn + 1),
        "war on an ally takes effect next turn"
    );
    assert!(battles_on(&e1, scout).is_empty());
    assert_eq!(s1.units[&spearman].pos, here, "holds until War starts");
    assert_eq!(
        pursuit(&e1, spearman),
        Some((PursuitOutcome::AwaitingWar, Some(step)))
    );
    let u = &s1.units[&spearman];
    assert_eq!((u.goto, u.attack_target), (Some(step), Some(scout)));
    // War has begun: the held attack fires once at the Scout's new tile.
    let (s2, e2) = resolve_turn(&s1, &no_orders());
    assert_eq!(battles_on(&e2, scout), vec![step], "{e2:?}");
    let (_, e3) = resolve_turn(&s2, &no_orders());
    assert!(battles_on(&e3, scout).is_empty(), "one attack (G18)");
}

/// Rules 94 turns an attack whose target died this turn into a move onto its tile. A held attack
/// whose Settler target founded a city before War began must not become an attack on that city.
#[test]
fn g20_held_attack_on_a_settler_that_founds_a_city_is_voided() {
    let mut s = peace_game();
    sign_alliance(&mut s);
    let here = hex(4, 5);
    let there = here.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let settler = unit(&mut s, 1, UnitKind::Settler, there);
    let orders = two(
        vec![
            Order::DeclareWar {
                against: TeamId(1),
                breach: true,
            },
            move_to(spearman, there),
        ],
        vec![Order::FoundCity { unit: settler }],
    );
    let (s1, e1) = resolve_turn(&s, &orders);
    assert!(
        s1.cities.values().any(|c| c.pos == there),
        "the Settler founded a city: {e1:?}"
    );
    assert_eq!(s1.units[&spearman].pos, here);
    let (s2, e2) = resolve_turn(&s1, &no_orders());
    assert!(
        !e2.iter().any(|e| matches!(e, Event::Battle { .. })),
        "the held charge does not attack the new city: {e2:?}"
    );
    let u = &s2.units[&spearman];
    assert_eq!(u.pos, here);
    assert_eq!((u.goto, u.attack_target), (None, None));
    assert!(u.needs_orders);
}

#[test]
fn g2_attack_on_a_peaceful_unit_without_declaring_war_does_not_wait() {
    let mut s = peace_game();
    let here = hex(4, 5);
    let there = here.neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let _scout = unit(&mut s, 1, UnitKind::Scout, there);
    let (s1, e1) = resolve_turn(&s, &orders(0, vec![move_to(spearman, there)]));
    assert_eq!(s1.units[&spearman].attack_target, None);
    assert!(pursuit(&e1, spearman).is_none());
    assert!(e1.iter().any(
        |e| matches!(e, Event::MoveBlocked { reason, .. } if reason.starts_with(PEACE_BLOCK_PREFIX))
    ));
}

#[test]
fn g2_an_attack_declared_this_turn_may_target_a_unit_inside_closed_borders() {
    let mut s = peace_game();
    let their_land = hex(9, 8);
    let here = their_land.neighbor(3).neighbor(3);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let _guard = unit(&mut s, 1, UnitKind::Spearman, their_land);
    for h in their_land.within(1) {
        if let Some(t) = s.map.get_mut(h) {
            t.owner = Some(PlayerId(1));
        }
    }
    crate::visibility::update_explored(&mut s);
    let attack = move_to(spearman, their_land);
    assert_eq!(
        crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&attack)).len(),
        1,
        "at Peace the borders are closed"
    );
    let declare = Order::DeclareWar {
        against: TeamId(1),
        breach: false,
    };
    assert_eq!(
        crate::validate_orders(&s, PlayerId(0), &[declare, attack]),
        vec![]
    );
}

#[test]
fn g20_declaring_war_with_a_move_onto_their_city_marches_now_and_attacks_once() {
    let mut s = peace_game();
    let their_city = hex(10, 8);
    let here = their_city.neighbor(3).neighbor(3);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    crate::visibility::update_explored(&mut s);
    let orders = orders(
        0,
        vec![
            Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            },
            move_to(spearman, their_city),
        ],
    );
    assert_eq!(
        crate::validate_orders(&s, PlayerId(0), &orders[&PlayerId(0)]),
        vec![]
    );
    let (s1, e1) = resolve_turn(&s, &orders);
    assert!(
        !e1.iter()
            .any(|e| matches!(e, Event::MoveBlocked { .. } | Event::OrderFailed { .. })),
        "{e1:?}"
    );
    assert_ne!(
        s1.units[&spearman].pos, here,
        "War opened the borders this turn"
    );
    let (s2, e2) = resolve_turn(&s1, &no_orders());
    let (s3, e3) = resolve_turn(&s2, &no_orders());
    let attacks = |events: &[Event]| {
        events
            .iter()
            .filter(|e| {
                matches!(e, Event::Battle {
                attacker,
                defender: crate::events::Defender::City { .. },
                ..
            } if *attacker == spearman)
            })
            .count()
    };
    // The march reaches the city and attacks it once (G18).
    assert_eq!(
        attacks(&e1) + attacks(&e2) + attacks(&e3),
        1,
        "{e1:?} {e2:?} {e3:?}"
    );
    // The city fires back each turn (city strike), so the Spearman may not survive.
    assert!(
        s3.units.get(&spearman).is_none_or(|u| u.goto.is_none()),
        "the attack ended the order"
    );
}

// Playtest G18: an attack order is one attack. The user's Spearman attacked a camp guard on
// turn 17, kept its goto on the guard's tile and re-attacked on turns 18 and 19 with no new
// orders until it died.

fn fought(events: &[Event], attacker: UnitId) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Battle { attacker: a, .. } if *a == attacker))
        .count()
}

#[test]
fn g18_an_attack_whose_defender_survives_ends_the_order_and_never_repeats() {
    let mut s = game(&[0, 1]);
    let here = hex(4, 5);
    let there = here.neighbor(0);
    set_terrain(&mut s, there, crate::types::Terrain::Hills);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, here);
    let guard = unit(&mut s, 1, UnitKind::Spearman, there);
    s.units.get_mut(&guard).unwrap().fortify = 6;
    let (s1, e1) = resolve_units(&s, &orders(0, vec![move_to(spearman, there)]));
    assert_eq!(fought(&e1, spearman), 1);
    assert!(s1.units.contains_key(&guard), "the guard survived");
    let u = &s1.units[&spearman];
    assert_eq!(u.pos, here, "stays where it fought");
    assert_eq!((u.goto, u.attack_target), (None, None), "needs orders");
    assert!(u.path.is_empty() && !u.path_stop_on_block);
    // No new orders: no second attack, on this turn or the next.
    let (s2, e2) = resolve_units(&s1, &no_orders());
    let (_, e3) = resolve_units(&s2, &no_orders());
    assert_eq!(fought(&e2, spearman) + fought(&e3, spearman), 0);
}

#[test]
fn g18_a_meeting_both_survive_ends_both_orders() {
    let mut s = game(&[0, 1]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
    let b = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    goto(&mut s, a, hex(8, 4));
    goto(&mut s, b, hex(0, 4));
    let (s1, e1) = resolve_units(&s, &no_orders());
    assert_eq!(fought(&e1, a) + fought(&e1, b), 1, "{e1:?}");
    for id in [a, b] {
        assert_eq!(s1.units[&id].goto, None, "the clash ended the move");
    }
}

#[test]
fn g18_an_attack_on_a_city_that_stands_ends_the_order() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(6, 5), 3);
    let at = s.cities[&c].pos;
    let spearman = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(3));
    crate::visibility::update_explored(&mut s);
    let (s1, e1) = resolve_units(&s, &orders(0, vec![move_to(spearman, at)]));
    assert_eq!(fought(&e1, spearman), 1);
    assert!(s1.cities[&c].hp > 0);
    assert_eq!(s1.units[&spearman].goto, None);
    let (_, e2) = resolve_units(&s1, &no_orders());
    assert_eq!(fought(&e2, spearman), 0);
}

#[test]
fn g18_a_target_out_of_reach_this_turn_is_approached_then_the_order_ends() {
    // An attack never carries over: the Spearman moves toward it and asks for orders.
    let mut s = game(&[0, 1]);
    let start = hex(2, 5);
    let target = start.neighbor(0).neighbor(0).neighbor(0).neighbor(0);
    let spearman = unit(&mut s, 0, UnitKind::Spearman, start);
    let guard = unit(&mut s, 1, UnitKind::Spearman, target);
    // A spotter off the route keeps the target in sight, so the order is an attack.
    unit(&mut s, 0, UnitKind::Scout, target.neighbor(2).neighbor(2));
    crate::visibility::update_explored(&mut s);
    let (s1, e1) = resolve_units(&s, &orders(0, vec![move_to(spearman, target)]));
    assert_eq!(fought(&e1, spearman), 0);
    assert_eq!(
        pursuit(&e1, spearman),
        Some((PursuitOutcome::OutOfReach, Some(target)))
    );
    let u = &s1.units[&spearman];
    assert!(
        u.pos.distance(target) < start.distance(target),
        "approached"
    );
    assert_eq!((u.goto, u.attack_target), (None, None));
    let (_, e2) = resolve_units(&s1, &no_orders());
    assert!(battles_on(&e2, guard).is_empty());
}

#[test]
fn g18_killing_a_city_garrison_replaced_by_relief_ends_the_order() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(6, 5), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let at = s.cities[&c].pos;
    let garrison = unit(&mut s, 1, UnitKind::Scout, at);
    s.units.get_mut(&garrison).unwrap().hp = 1;
    let relief = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
    let spearman = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(3));
    crate::visibility::update_explored(&mut s);

    let mut both = orders(0, vec![move_to(spearman, at)]);
    both.insert(PlayerId(1), vec![move_to(relief, at)]);
    let (s1, e1) = resolve_units(&s, &both);
    assert_eq!(fought(&e1, spearman), 1);
    assert!(!s1.units.contains_key(&garrison), "original garrison fell");
    assert_eq!(s1.units[&relief].pos, at, "relief entered as new garrison");
    let u = &s1.units[&spearman];
    assert_eq!(
        u.pos,
        at.neighbor(3),
        "could not advance into relieved city"
    );
    assert_eq!(
        (u.goto, u.attack_target),
        (None, None),
        "order ends after killing garrison (#1170)"
    );
    let (_, e2) = resolve_units(&s1, &no_orders());
    assert_eq!(
        fought(&e2, spearman),
        0,
        "never auto-attacks the relief garrison next turn"
    );
}

#[test]
fn g18_second_attacker_that_cannot_advance_after_kill_ends_its_order() {
    let mut s = game(&[0, 1]);
    let target = hex(5, 5);
    let victim = unit(&mut s, 1, UnitKind::Scout, target);
    s.units.get_mut(&victim).unwrap().hp = 1;
    let first = unit(&mut s, 0, UnitKind::Spearman, target.neighbor(3));
    let second = unit(&mut s, 0, UnitKind::Spearman, target.neighbor(4));
    crate::visibility::update_explored(&mut s);

    let (s1, e1) = resolve_units(
        &s,
        &orders(0, vec![move_to(first, target), move_to(second, target)]),
    );
    assert!(!s1.units.contains_key(&victim));
    assert_eq!(fought(&e1, first), 1);
    assert_eq!(fought(&e1, second), 1);
    assert_eq!(s1.units[&first].pos, target, "winner still advances");
    assert_eq!(s1.units[&first].goto, None);
    assert_eq!(
        s1.units[&second].pos,
        target.neighbor(4),
        "second attacker stays put"
    );
    assert_eq!(
        (s1.units[&second].goto, s1.units[&second].attack_target),
        (None, None),
        "second attacker returns to order queue (#1170)"
    );
}

#[test]
fn g18_winning_a_meeting_along_a_multiturn_route_ends_the_order() {
    let mut s = game(&[0, 1]);
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
    let b = unit(&mut s, 1, UnitKind::Scout, hex(5, 4));
    s.units.get_mut(&b).unwrap().hp = 1;
    goto(&mut s, a, hex(8, 4));
    goto(&mut s, b, hex(0, 4));

    let (s1, e1) = resolve_units(&s, &no_orders());
    assert!(!s1.units.contains_key(&b), "defender died in meeting");
    assert_eq!(fought(&e1, a), 1);
    assert_eq!(
        s1.units[&a].pos,
        hex(4, 4),
        "winner advances onto meeting tile"
    );
    assert_eq!(
        s1.units[&a].goto, None,
        "order ends after meeting win instead of continuing multi-turn goto (#1170)"
    );
}

#[test]
fn g18_ranged_unit_bounced_from_zero_hp_city_ends_its_order() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(6, 5), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let at = s.cities[&c].pos;
    let archer = unit(&mut s, 0, UnitKind::Archer, at.neighbor(3));
    crate::visibility::update_explored(&mut s);

    let (s1, _) = resolve_units(&s, &orders(0, vec![move_to(archer, at)]));
    assert_eq!(s1.units[&archer].pos, at.neighbor(3));
    assert_eq!(
        s1.units[&archer].goto, None,
        "bounced ranged assault on 0-HP city ends order (#1170)"
    );
    // Even if the city regains HP next turn, the archer does not auto-attack it.
    let mut s1_healed = s1;
    s1_healed.cities.get_mut(&c).unwrap().hp = 10;
    let (_, e2) = resolve_units(&s1_healed, &no_orders());
    assert_eq!(fought(&e2, archer), 0);
}

fn lay_road(s: &mut GameState, from: Hex, dir: usize, len: usize) -> Vec<Hex> {
    let mut cur = from;
    let mut out = vec![cur];
    if let Some(t) = s.map.get_mut(cur) {
        t.road = 1;
    }
    for _ in 0..len {
        cur = cur.neighbor(dir);
        if let Some(t) = s.map.get_mut(cur) {
            t.road = 1;
        }
        out.push(cur);
    }
    out
}

#[test]
fn harrying_mounted_charge_overtakes_enemy_fleeing_down_a_road() {
    // Horseman (4 moves) charges a reachable Scout 2 tiles away; Scout flees 4 tiles down a road
    // (6 tiles from Horseman's start, past its 4-move allowance). Harrying overtakes and strikes.
    let mut s = game(&[0, 1]);
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 6);
    let target_start = tiles[2];
    let far = tiles[6];
    let horse = unit(&mut s, 0, UnitKind::Horseman, start);
    let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
    // Scout started on a road: 3 base moves + 1 road bonus = 4 moves.
    s.units.get_mut(&scout).unwrap().moves_left = 4;
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, target_start)],
            vec![move_to(scout, far)],
        ),
    );
    assert_eq!(battles_on(&events, scout), vec![far], "{events:?}");
    assert_eq!(
        pursuit(&events, horse),
        Some((PursuitOutcome::Attacked, Some(far)))
    );
    let u = &next.units[&horse];
    assert_eq!(u.moves_left, 0);
    assert_eq!((u.goto, u.attack_target), (None, None));
}

#[test]
fn harrying_ordinary_move_never_grants_extra_moves() {
    let mut s = game(&[0, 1]);
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 6);
    // Start off-road so base moves (4) are tested directly.
    s.map.get_mut(start).unwrap().road = 0;
    let far = tiles[6];
    let horse = unit(&mut s, 0, UnitKind::Horseman, start);
    let (next, events) = resolve_units(&s, &orders(0, vec![move_to(horse, far)]));
    assert_eq!(next.units[&horse].pos, tiles[4], "stops at 4 normal moves");
    assert!(pursuit(&events, horse).is_none());
}

#[test]
fn harrying_does_not_apply_to_foot_or_armour() {
    for kind in [UnitKind::Spearman, UnitKind::Tank] {
        let mut s = game(&[0, 1]);
        let start = hex(1, 5);
        let tiles = lay_road(&mut s, start, 0, 6);
        s.map.get_mut(start).unwrap().road = 0;
        let target_start = tiles[2];
        let far = tiles[6];
        let attacker = unit(&mut s, 0, kind, start);
        let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
        unit(&mut s, 0, UnitKind::Scout, far.neighbor(2));
        s.units.get_mut(&scout).unwrap().moves_left = 4;
        let (next, events) = resolve_units(
            &s,
            &two(
                vec![move_to(attacker, target_start)],
                vec![move_to(scout, far)],
            ),
        );
        assert!(
            battles_on(&events, scout).is_empty(),
            "{kind:?} must not get Harrying: {events:?}"
        );
        let expected_moves = next.unit_moves_of(&next.units[&attacker]) as usize;
        assert_eq!(next.units[&attacker].pos, tiles[expected_moves]);
        assert_eq!(
            pursuit(&events, attacker),
            Some((PursuitOutcome::Followed, Some(far)))
        );
    }
}

#[test]
fn harrying_stops_beside_friendly_city_with_hp() {
    let mut s = game(&[0, 1]);
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 5);
    let target_start = tiles[2];
    let refuge = tiles[5];
    let c = city(&mut s, 1, refuge, 2);
    let horse = unit(&mut s, 0, UnitKind::Horseman, start);
    let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
    s.units.get_mut(&scout).unwrap().moves_left = 3;
    crate::visibility::update_explored(&mut s);
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, target_start)],
            vec![move_to(scout, refuge)],
        ),
    );
    assert!(battles_on(&events, scout).is_empty(), "{events:?}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Battle { .. })),
        "must not attack the city shielding the retreating target: {events:?}"
    );
    assert_eq!(next.cities[&c].hp, crate::data::CITY_HP);
    assert_eq!(next.units[&horse].pos, tiles[4], "stops beside the city");
    assert_eq!(pursuit(&events, horse), None);
    assert_eq!(
        move_blocked(&events, horse),
        Some("The Swiss Scout took shelter in a city before your Horseman reached it.")
    );
}

#[test]
fn harrying_stops_naturally_when_path_is_blocked() {
    let mut s = game_with_mountain_walls(&[0, 1]);
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 5);
    let target_start = tiles[2];
    let far = tiles[5];
    // Full vertical mountain range along tiles[3]'s column, with a single pass at tiles[3]
    // that an enemy Spearman steps into.
    let (pass_col, pass_row) = tiles[3].to_offset();
    for row in 0..s.map.height {
        if row != pass_row {
            set_terrain(&mut s, hex(pass_col, row), crate::types::Terrain::Mountains);
        }
    }
    let horse = unit(&mut s, 0, UnitKind::Horseman, start);
    let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
    let blocker = unit(&mut s, 1, UnitKind::Spearman, tiles[4]);
    // Spotter keeps the scout visible past the mountain pass.
    unit(&mut s, 0, UnitKind::Scout, far.neighbor(2));
    s.units.get_mut(&scout).unwrap().moves_left = 3;
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, target_start)],
            vec![move_to(scout, far), move_to(blocker, tiles[3])],
        ),
    );
    assert!(battles_on(&events, scout).is_empty(), "{events:?}");
    assert!(battles_on(&events, blocker).is_empty(), "{events:?}");
    assert_eq!(next.units[&horse].attack_target, None);
    assert_eq!(next.units[&horse].goto, None);
}

#[test]
fn harrying_requires_target_reachable_at_turn_start() {
    // Target is visible (via spotter) 5 tiles away — out of Horseman's 4-move reach at turn start.
    let mut s = game(&[0, 1]);
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 6);
    s.map.get_mut(start).unwrap().road = 0;
    let target_start = tiles[5];
    let far = tiles[6];
    let horse = unit(&mut s, 0, UnitKind::Horseman, start);
    let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
    unit(&mut s, 0, UnitKind::Scout, target_start.neighbor(2));
    crate::visibility::update_explored(&mut s);
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, target_start)],
            vec![move_to(scout, far)],
        ),
    );
    assert!(battles_on(&events, scout).is_empty(), "{events:?}");
    assert_eq!(next.units[&horse].pos, tiles[4], "normal 4 moves only");
    assert_eq!(
        pursuit(&events, horse),
        Some((PursuitOutcome::Followed, Some(far)))
    );
}

#[test]
fn harrying_keshig_charge_overtakes_but_ranged_shot_stays_put() {
    let mut s = game(&[0, 1]);
    s.players[0].faction = crate::types::Faction::Mongols;
    let start = hex(1, 5);
    let tiles = lay_road(&mut s, start, 0, 6);
    let target_start = tiles[2];
    let far = tiles[6];
    let keshig = unit(&mut s, 0, crate::data::KESHIG_KIND, start);
    let scout = unit(&mut s, 1, UnitKind::Scout, target_start);
    s.units.get_mut(&scout).unwrap().moves_left = 4;

    // Ranged shot resolves at turn-start tile and never moves/pursues.
    let (shot_state, shot_events) = resolve_units(
        &s,
        &two(
            vec![Order::RangedAttack {
                unit: keshig,
                target: target_start,
            }],
            vec![move_to(scout, far)],
        ),
    );
    assert_eq!(shot_state.units[&keshig].pos, start);
    assert_eq!(battles_on(&shot_events, scout), vec![target_start]);
    assert!(pursuit(&shot_events, keshig).is_none());

    // Melee charge triggers Harrying and overtakes the retreating Scout at `far`.
    let (_, charge_events) = resolve_units(
        &s,
        &two(
            vec![move_to(keshig, target_start)],
            vec![move_to(scout, far)],
        ),
    );
    assert_eq!(
        battles_on(&charge_events, scout),
        vec![far],
        "{charge_events:?}"
    );
    assert_eq!(
        pursuit(&charge_events, keshig),
        Some((PursuitOutcome::Attacked, Some(far)))
    );
}

// Cavalry chases a target out of sight (#4642).

/// A Horseman at `start` charges the unit it sees two tiles on; `len` road tiles run east.
fn chase(len: usize, kind: UnitKind) -> (GameState, Vec<Hex>, UnitId, UnitId) {
    let mut s = game(&[0, 1]);
    let tiles = lay_road(&mut s, hex(1, 5), 0, len);
    let horse = unit(&mut s, 0, UnitKind::Horseman, tiles[0]);
    let prey = unit(&mut s, 1, kind, tiles[2]);
    s.units.get_mut(&prey).unwrap().moves_left = 4;
    (s, tiles, horse, prey)
}

/// The team's sight after the turn does not cover `at`.
fn hidden(s: &GameState, at: Hex) -> bool {
    let seen = visibility::visible_tiles(s, TeamId(0));
    !seen.get(s.map.index(at).unwrap())
}

#[test]
fn cavalry_chases_a_target_out_of_sight_and_attacks_it() {
    // The Forest hides the Scout two tiles on: the T112 case, where the chase ended there.
    let (mut s, tiles, horse, scout) = chase(6, UnitKind::Scout);
    set_terrain(&mut s, tiles[3], Terrain::Forest);
    set_terrain(&mut s, tiles[4], Terrain::Forest);
    let mut first = s.clone();
    first.units.get_mut(&scout).unwrap().pos = tiles[6];
    first.units.get_mut(&horse).unwrap().pos = tiles[2];
    assert!(hidden(&first, tiles[6]), "the chase crosses hidden ground");
    let orders = two(
        vec![move_to(horse, tiles[2])],
        vec![move_to(scout, tiles[6])],
    );
    let (next, events) = resolve_units(&s, &orders);
    assert_eq!(battles_on(&events, scout), vec![tiles[6]], "{events:?}");
    assert_eq!(
        pursuit(&events, horse),
        Some((PursuitOutcome::Attacked, Some(tiles[6])))
    );
    let u = &next.units[&horse];
    assert_eq!((u.goto, u.attack_target), (None, None), "one attack (G18)");
    let (_, later) = resolve_units(&next, &no_orders());
    assert_eq!(fought(&later, horse), 0, "nothing carries over");
}

/// A Horseman too far away to reach its target this turn (a spotter sees it) has its ordinary
/// moves only: it ends as near as they take it.
fn long_chase() -> (GameState, Vec<Hex>, UnitId, UnitId, UnitId) {
    let mut s = game(&[0, 1]);
    let tiles = lay_road(&mut s, hex(0, 5), 0, 9);
    let horse = unit(&mut s, 0, UnitKind::Horseman, tiles[0]);
    let prey = unit(&mut s, 1, UnitKind::Scout, tiles[6]);
    s.units.get_mut(&prey).unwrap().moves_left = 4;
    let spotter = unit(&mut s, 0, UnitKind::Scout, tiles[6].neighbor(2).neighbor(2));
    crate::visibility::update_explored(&mut s);
    (s, tiles, horse, prey, spotter)
}

#[test]
fn cavalry_that_cannot_catch_a_hidden_target_ends_near_it_and_learns_no_more() {
    let (s, tiles, horse, scout, spotter) = long_chase();
    let away = s.units[&spotter].pos.neighbor(2).neighbor(3).neighbor(3);
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, tiles[6]), move_to(spotter, away)],
            vec![move_to(scout, tiles[9])],
        ),
    );
    assert_eq!(next.units[&scout].pos, tiles[9]);
    assert!(hidden(&next, tiles[9]));
    let u = &next.units[&horse];
    assert_eq!(u.moves_left, 0, "used all its moves");
    assert!(u.pos.distance(tiles[9]) <= 5, "{:?}", u.pos);
    assert_eq!((u.goto, u.attack_target), (None, None));
    assert!(u.path.is_empty());
    assert_eq!(
        pursuit(&events, horse),
        Some((PursuitOutcome::ChasedOutOfSight, None))
    );
}

#[test]
fn a_chase_with_no_way_to_a_hidden_target_does_not_name_its_tile() {
    // Only the Swiss Scout can cross the mountains that part the map.
    let mut s = game(&[0, 1]);
    s.players[0].faction = crate::types::Faction::Mongols;
    let tiles: Vec<Hex> = (1..6).map(|col| hex(col, 5)).collect();
    for row in 0..s.map.height {
        set_terrain(&mut s, hex(4, row), Terrain::Mountains);
    }
    let horse = unit(&mut s, 0, UnitKind::Horseman, tiles[0]);
    let scout = unit(&mut s, 1, UnitKind::Scout, tiles[2]);
    s.units.get_mut(&scout).unwrap().moves_left = 8;
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![move_to(horse, tiles[2])],
            vec![move_to(scout, tiles[4])],
        ),
    );
    assert_eq!(next.units[&scout].pos, tiles[4], "{events:?}");
    assert!(hidden(&next, tiles[4]));
    assert_eq!(
        pursuit(&events, horse),
        Some((PursuitOutcome::ChasedOutOfSight, None)),
        "{events:?}"
    );
    assert_eq!(move_blocked(&events, horse), None, "{events:?}");
}

#[test]
fn the_report_does_not_tell_that_a_hidden_target_died() {
    // A third empire destroys the Scout after it left the Horseman's sight.
    let run = |hp: i32| {
        let mut s = game(&[0, 1, 2]);
        let tiles = lay_road(&mut s, hex(0, 5), 0, 9);
        set_terrain(&mut s, tiles[6], Terrain::Forest);
        set_terrain(&mut s, tiles[7], Terrain::Forest);
        let horse = unit(&mut s, 0, UnitKind::Horseman, tiles[0]);
        let scout = unit(&mut s, 1, UnitKind::Scout, tiles[6]);
        s.units.get_mut(&scout).unwrap().hp = hp;
        let spotter = unit(&mut s, 0, UnitKind::Scout, tiles[6].neighbor(2).neighbor(2));
        let killer = unit(&mut s, 2, UnitKind::Horseman, tiles[9].neighbor(0));
        crate::visibility::update_explored(&mut s);
        let away = s.units[&spotter].pos.neighbor(2).neighbor(3).neighbor(3);
        let orders = BTreeMap::from([
            (
                PlayerId(0),
                vec![move_to(horse, tiles[6]), move_to(spotter, away)],
            ),
            (PlayerId(1), vec![move_to(scout, tiles[8])]),
            (PlayerId(2), vec![move_to(killer, tiles[8])]),
        ]);
        let (next, events) = resolve_units(&s, &orders);
        let u = next.units[&horse].clone();
        (
            next.units.contains_key(&scout),
            (pursuit(&events, horse), u.pos, u.needs_orders),
        )
    };
    let (alive, seen_alive) = run(100);
    let (dead, seen_dead) = run(1);
    assert!(alive && !dead);
    assert_eq!(seen_alive.0, Some((PursuitOutcome::ChasedOutOfSight, None)));
    assert_eq!(seen_alive, seen_dead);
}

#[test]
fn cavalry_stops_beside_the_city_its_hidden_target_enters() {
    for city_hp in [crate::data::CITY_HP, 0] {
        let (mut s, tiles, horse, archer) = chase(5, UnitKind::Archer);
        let refuge = tiles[5];
        set_terrain(&mut s, tiles[3], Terrain::Forest);
        set_terrain(&mut s, tiles[4], Terrain::Forest);
        let c = city(&mut s, 1, refuge, 2);
        s.cities.get_mut(&c).unwrap().hp = city_hp;
        let (next, events) = resolve_units(
            &s,
            &two(
                vec![move_to(horse, tiles[2])],
                vec![move_to(archer, refuge)],
            ),
        );
        assert_eq!(next.units[&archer].pos, refuge, "{events:?}");
        assert_eq!(fought(&events, horse), 0, "{events:?}");
        assert_eq!(next.cities[&c].owner, PlayerId(1));
        assert_eq!(next.units[&horse].pos, tiles[4], "beside the city");
        assert_eq!(pursuit(&events, horse), None);
        assert_eq!(
            move_blocked(&events, horse),
            Some("The Swiss Archer took shelter in a city before your Horseman reached it.")
        );
        let u = &next.units[&horse];
        assert_eq!((u.goto, u.attack_target), (None, None));
    }
}

#[test]
fn foot_and_armour_still_stop_when_the_target_leaves_sight() {
    for kind in [UnitKind::Spearman, UnitKind::Tank] {
        let (mut s, tiles, _, scout) = chase(6, UnitKind::Scout);
        set_terrain(&mut s, tiles[3], Terrain::Forest);
        set_terrain(&mut s, tiles[4], Terrain::Forest);
        let hunter = *s.units.keys().next().unwrap();
        s.units.get_mut(&hunter).unwrap().kind = kind;
        let (_, events) = resolve_units(
            &s,
            &two(
                vec![move_to(hunter, tiles[2])],
                vec![move_to(scout, tiles[6])],
            ),
        );
        assert_eq!(fought(&events, hunter), 0);
        assert_eq!(
            pursuit(&events, hunter),
            Some((PursuitOutcome::LostSight, None)),
            "{kind:?}"
        );
    }
}
