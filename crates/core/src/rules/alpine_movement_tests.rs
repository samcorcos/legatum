//! Alpine Passes: an attack can reach the peak even when the attacker cannot stand there.
use super::*;
use crate::Order;
use crate::rules::test_support::*;

fn ridge() -> (GameState, Hex, Hex) {
    let mut s = war_game(
        7,
        12,
        10,
        &[(Faction::Germany, 0), (Faction::Switzerland, 1)],
    );
    let foot = hex(4, 4);
    let peak = foot.neighbor(0);
    set_terrain(&mut s, peak, Terrain::Mountains);
    (s, foot, peak)
}

fn step(unit: UnitId, to: Hex) -> Order {
    Order::MoveUnit { unit, to }
}

fn battles(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Battle { .. }))
        .count()
}

#[test]
fn melee_on_peak_ends_at_foot_whether_or_not_defender_survives() {
    for hp in [1, 100] {
        let (mut s, foot, peak) = ridge();
        let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
        let archer = unit(&mut s, 1, UnitKind::Archer, peak);
        s.units.get_mut(&archer).unwrap().hp = hp;
        let settler = unit(&mut s, 1, UnitKind::Settler, peak);
        let (next, events) = resolve_units(&s, &orders(0, vec![step(spear, peak)]));
        assert_eq!(battles(&events), 1, "{events:?}");
        assert_eq!(next.units.contains_key(&archer), hp > 1);
        assert_eq!(next.units[&settler].owner, PlayerId(1));
        let u = &next.units[&spear];
        assert_eq!(
            (u.pos, u.moves_left, u.goto, u.attack_target),
            (foot, 0, None, None)
        );
    }
}

#[test]
fn ranged_kill_before_melee_never_becomes_a_move_or_capture_on_peak() {
    for escort in [false, true] {
        let (mut s, foot, peak) = ridge();
        let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
        let archer = unit(&mut s, 0, UnitKind::Archer, peak.neighbor(1));
        let target = unit(&mut s, 1, UnitKind::Archer, peak);
        s.units.get_mut(&target).unwrap().hp = 1;
        let settler = escort.then(|| unit(&mut s, 1, UnitKind::Settler, peak));
        let (next, events) = resolve_units(
            &s,
            &orders(
                0,
                vec![
                    step(spear, peak),
                    Order::RangedAttack {
                        unit: archer,
                        target: peak,
                    },
                ],
            ),
        );
        assert!(!next.units.contains_key(&target));
        assert_eq!(next.units[&spear].pos, foot);
        assert_eq!(next.units[&spear].goto, None);
        if let Some(id) = settler {
            assert_eq!(next.units[&id].owner, PlayerId(1));
        }
        assert!(events.iter().any(|e| matches!(e, Event::MoveBlocked {unit, reason, ..} if *unit == spear && reason.contains("Mountains"))), "{events:?}");
    }
}

#[test]
fn swiss_unit_stops_rests_and_crosses_peak() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 1, UnitKind::Spearman, foot);
    s.units.get_mut(&spear).unwrap().hp = 75;
    let (first, _) = resolve_units(&s, &orders(1, vec![step(spear, peak)]));
    assert_eq!(
        (first.units[&spear].pos, first.units[&spear].moves_left),
        (peak, 0)
    );
    let (rest, _) = resolve_units(&first, &no_orders());
    assert!(rest.units[&spear].hp > first.units[&spear].hp);
    let beyond = peak.neighbor(0);
    let (next, _) = resolve_units(&rest, &orders(1, vec![step(spear, beyond)]));
    assert_eq!(next.units[&spear].pos, beyond);
}

#[test]
fn mounted_charge_cannot_advance_even_when_the_road_makes_a_peak_reachable() {
    let (mut s, _, peak) = ridge();
    let from = peak.neighbor(3).neighbor(3).neighbor(3).neighbor(3);
    let horse = unit(&mut s, 0, UnitKind::Horseman, from);
    let target = unit(&mut s, 1, UnitKind::Archer, peak);
    s.units.get_mut(&target).unwrap().hp = 1;
    let occ = occupancy(&s);
    assert!(!can_reach_at_turn_start(&s, &occ, horse, peak));
    s.map.get_mut(peak).unwrap().road = crate::roads::NODE;
    assert!(can_reach_at_turn_start(&s, &occ, horse, peak));
    // A forward observer sees the target from an adjacent tile.
    unit(&mut s, 0, UnitKind::Scout, peak.neighbor(1));
    let (next, events) = resolve_units(&s, &orders(0, vec![step(horse, peak)]));
    assert_eq!(battles(&events), 1, "{events:?}");
    assert!(!next.units.contains_key(&target));
    assert_eq!(next.units[&horse].pos, peak.neighbor(3));
}

#[test]
fn fleeing_settler_can_reach_safety_before_the_charge() {
    let (mut s, foot, peak) = ridge();
    let from = foot.neighbor(3).neighbor(3);
    let horse = unit(&mut s, 0, UnitKind::Horseman, from);
    let settler = unit(&mut s, 1, UnitKind::Settler, foot);
    let (next, events) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(horse, foot)]),
            (PlayerId(1), vec![step(settler, peak)]),
        ]),
    );
    assert_eq!(next.units[&settler].pos, peak);
    assert_eq!(next.units[&horse].pos, foot);
    assert!(events.iter().any(|e| matches!(e, Event::MoveBlocked {unit, reason, ..} if *unit == horse && reason.contains("shelter"))), "{events:?}");
}

#[test]
fn valley_attacker_stays_put_in_a_swap_or_parting_hit() {
    for swap in [false, true] {
        let (mut s, foot, peak) = ridge();
        let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
        let defender = unit(&mut s, 1, UnitKind::Spearman, peak);
        let destination = if swap {
            s.units.get_mut(&defender).unwrap().hp = 1;
            foot
        } else {
            peak.neighbor(0)
        };
        let (next, events) = resolve_units(
            &s,
            &BTreeMap::from([
                (PlayerId(0), vec![step(spear, peak)]),
                (PlayerId(1), vec![step(defender, destination)]),
            ]),
        );
        assert_eq!(battles(&events), 1, "{events:?}");
        assert_eq!(next.units[&spear].pos, foot);
        if swap {
            assert!(!next.units.contains_key(&defender));
        } else {
            assert_eq!(next.units[&defender].pos, destination);
            assert!(next.units[&defender].hp < 100);
        }
    }
}

#[test]
fn only_swiss_attacker_can_claim_peak_and_capture_settler() {
    let mut s = war_game(
        7,
        12,
        10,
        &[
            (Faction::Germany, 0),
            (Faction::Switzerland, 1),
            (Faction::Switzerland, 2),
        ],
    );
    let foot = hex(4, 4);
    let peak = foot.neighbor(0);
    set_terrain(&mut s, peak, Terrain::Mountains);
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
    let swiss = unit(&mut s, 1, UnitKind::Spearman, peak.neighbor(1));
    let defender = unit(&mut s, 2, UnitKind::Archer, peak);
    s.units.get_mut(&defender).unwrap().hp = 1;
    let settler = unit(&mut s, 2, UnitKind::Settler, peak);
    let (next, events) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(spear, peak)]),
            (PlayerId(1), vec![step(swiss, peak)]),
        ]),
    );
    assert_eq!(battles(&events), 2, "{events:?}");
    assert_eq!(next.units[&spear].pos, foot);
    assert_eq!(next.units[&swiss].pos, peak);
    assert_eq!(next.units[&settler].owner, PlayerId(1));
}

#[test]
fn mountain_road_crosses_a_ridge_for_swiss_units_only() {
    let (mut s, foot, peak) = ridge();
    let (col, _) = peak.to_offset();
    for row in 0..s.map.height {
        set_terrain(&mut s, hex(col, row), Terrain::Mountains);
    }
    s.map.get_mut(peak).unwrap().road = crate::roads::NODE;
    let beyond = peak.neighbor(0);
    let swiss = unit(&mut s, 1, UnitKind::Spearman, foot);
    let other = unit(&mut s, 0, UnitKind::Spearman, hex(col - 1, 7));
    goto(&mut s, swiss, beyond);
    goto(&mut s, other, hex(col + 1, 7));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&swiss].pos, beyond, "{events:?}");
    assert_eq!(next.units[&other].pos, s.units[&other].pos);
}

#[test]
fn friend_cannot_follow_a_winning_peak_attack_into_its_start_tile() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
    let behind = foot.neighbor(3);
    let friend = unit(&mut s, 0, UnitKind::Spearman, behind);
    let archer = unit(&mut s, 1, UnitKind::Archer, peak);
    s.units.get_mut(&archer).unwrap().hp = 1;
    goto(&mut s, spear, peak);
    assert!(!sure_to_clear(&s, &occupancy(&s), spear));
    let (next, _) = resolve_units(&s, &orders(0, vec![step(friend, foot)]));
    assert!(!next.units.contains_key(&archer));
    assert_eq!(next.units[&spear].pos, foot);
    assert_eq!(next.units[&friend].pos, behind);
}

#[test]
fn no_shelter_report_when_the_pursuer_spent_its_last_move() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot.neighbor(3).neighbor(3));
    let settler = unit(&mut s, 1, UnitKind::Settler, foot);
    let (next, events) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(spear, foot)]),
            (PlayerId(1), vec![step(settler, peak)]),
        ]),
    );
    assert_eq!(next.units[&settler].pos, peak);
    assert_eq!(next.units[&spear].pos, foot);
    assert_eq!(next.units[&spear].moves_left, 0);
    assert!(!events.iter().any(|e| matches!(e, Event::MoveBlocked {unit, reason, ..} if *unit == spear && reason.contains("shelter"))), "{events:?}");
}

#[test]
fn adjacent_attacker_can_catch_a_settler_before_it_leaves_the_valley() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot.neighbor(3));
    let settler = unit(&mut s, 1, UnitKind::Settler, foot);
    let (next, _) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(spear, foot)]),
            (PlayerId(1), vec![step(settler, peak)]),
        ]),
    );
    assert_eq!(next.units[&settler].pos, foot);
    assert_eq!(next.units[&settler].owner, PlayerId(0));
}

#[test]
fn killing_the_escort_does_not_pin_a_settler_leaving_the_peak() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
    let target = unit(&mut s, 1, UnitKind::Archer, peak);
    s.units.get_mut(&target).unwrap().hp = 1;
    let settler = unit(&mut s, 1, UnitKind::Settler, peak);
    let beyond = peak.neighbor(0);
    let (next, _) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(spear, peak)]),
            (PlayerId(1), vec![step(settler, beyond)]),
        ]),
    );
    assert!(!next.units.contains_key(&target));
    assert_eq!(next.units[&settler].pos, beyond);
    assert_eq!(next.units[&settler].owner, PlayerId(1));
}

#[test]
fn swiss_winner_of_a_swap_can_advance() {
    let (mut s, foot, peak) = ridge();
    let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
    s.units.get_mut(&spear).unwrap().hp = 1;
    let swiss = unit(&mut s, 1, UnitKind::Spearman, peak);
    let (next, events) = resolve_units(
        &s,
        &BTreeMap::from([
            (PlayerId(0), vec![step(spear, peak)]),
            (PlayerId(1), vec![step(swiss, foot)]),
        ]),
    );
    assert_eq!(battles(&events), 1);
    assert!(!next.units.contains_key(&spear));
    assert_eq!(next.units[&swiss].pos, foot);
}

#[test]
fn unreachable_peak_ends_the_order_without_a_stale_target() {
    let (mut s, _, peak) = ridge();
    for h in peak.neighbors() {
        set_terrain(&mut s, h, Terrain::Mountains);
    }
    let from = peak.neighbor(3).neighbor(3);
    let spear = unit(&mut s, 0, UnitKind::Spearman, from);
    let defender = unit(&mut s, 1, UnitKind::Archer, peak);
    goto(&mut s, spear, peak);
    s.units.get_mut(&spear).unwrap().attack_target = Some(defender);
    let mut events = Vec::new();
    movement_round(
        &mut s,
        0,
        &BTreeMap::new(),
        &mut BTreeSet::new(),
        &mut Pursuit::default(),
        &mut Vec::new(),
        &BTreeMap::new(),
        &mut events,
    );
    let u = &s.units[&spear];
    assert_eq!((u.pos, u.goto, u.attack_target), (from, None, None));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { unit, .. } if *unit == spear))
    );
}

#[test]
fn barbarians_can_attack_on_fuji_but_never_occupy_it_or_recruit_rebels_there() {
    let (mut s, foot, peak) = ridge();
    s.setup.barbarians = true;
    s.barbarians = Some(Default::default());
    s.map.get_mut(peak).unwrap().wonder = Some(crate::wonders::Wonder::MountFuji);
    let raider = crate::rules::barbarians::spawn(&mut s, UnitKind::Spearman, foot);
    let defender = unit(&mut s, 1, UnitKind::Archer, peak);
    goto(&mut s, raider, peak);
    let mut events = Vec::new();
    resolve_movement(&mut s, &mut events);
    assert_eq!(battles(&events), 1, "{events:?}");
    assert_eq!(s.units[&raider].pos, foot);
    assert!(s.units.contains_key(&defender));
    crate::rules::units::check_elimination(&mut s, &mut events);
    assert!(!s.units.contains_key(&defender));
}

#[test]
fn cleared_peak_can_only_retarget_visible_military_after_a_death_this_turn() {
    for died_this_turn in [false, true] {
        let (mut s, foot, peak) = ridge();
        let spear = unit(&mut s, 0, UnitKind::Spearman, foot);
        let target = unit(&mut s, 1, UnitKind::Archer, peak);
        goto(&mut s, spear, peak);
        s.units.get_mut(&spear).unwrap().attack_target = Some(target);
        s.units.remove(&target);
        let replacement = unit(&mut s, 1, UnitKind::Spearman, peak);
        let mut start = BTreeMap::from([(spear, foot), (replacement, peak)]);
        if died_this_turn {
            start.insert(target, peak);
        }
        let p = start_pursuits(
            &mut s,
            &BTreeSet::new(),
            &TurnStart::BTree(&start),
            &mut BTreeSet::new(),
            &mut Vec::new(),
        );
        assert_eq!(
            p.chasing.get(&spear).copied(),
            died_this_turn.then_some((replacement, peak))
        );
        assert_eq!(
            s.units[&spear].attack_target,
            died_this_turn.then_some(replacement)
        );
    }
}

#[test]
fn the_escort_fight_explains_the_stop_even_if_the_settler_reaches_a_peak() {
    let (mut s, foot, peak) = ridge();
    let approach = foot.neighbor(3);
    let from = approach.neighbor(2);
    let start = approach.neighbor(5);
    let spear = unit(&mut s, 0, UnitKind::Spearman, from);
    let settler = unit(&mut s, 1, UnitKind::Settler, start);
    unit(&mut s, 1, UnitKind::Spearman, foot);
    s.map.get_mut(peak).unwrap().road = crate::roads::NODE;
    goto(&mut s, settler, peak);
    s.units.get_mut(&settler).unwrap().path = vec![foot, peak];
    let (next, events) = resolve_units(&s, &orders(0, vec![step(spear, start)]));
    assert_eq!(next.units[&settler].pos, peak, "{events:?}");
    assert_eq!(battles(&events), 1, "{events:?}");
    assert!(!events.iter().any(|e| matches!(e, Event::MoveBlocked {unit, reason, ..} if *unit == spear && reason.contains("shelter"))), "{events:?}");
}
