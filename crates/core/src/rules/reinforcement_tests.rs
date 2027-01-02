//! Reinforcing your own city goes first (user, 2026-10-04, turn 107: a unit ordered into its
//! own threatened city bounced while the enemy captured it). Within a movement round a unit
//! stepping into its owner's own empty city, which an enemy attacks that round, resolves
//! before the attack and is the garrison the attack meets. The owner's further units stepping
//! in are its supporters (designer, 2026-11-15, after the relief chain of 2026-11-11, Bukhara
//! T67): they share the damage past the city's HP with the garrison, each adds its own
//! counterattack, the one that soaks most backfills a fallen garrison, and the city is captured
//! only when all of them are dead.
use super::*;
use crate::events::Defender;
use crate::rules::test_support::*;
use crate::{Order, resolve_turn};

fn reinforced(events: &[Event]) -> Vec<(UnitId, CityId)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::CityReinforced { unit, city, .. } => Some((*unit, *city)),
            _ => None,
        })
        .collect()
}

fn index_of(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events
        .iter()
        .position(f)
        .unwrap_or_else(|| panic!("event missing from {events:#?}"))
}

/// P1 owns a city at (5,4); P0's attacker stands west of it and P1's defender east.
struct Siege {
    s: GameState,
    city: CityId,
    attacker: UnitId,
    defender: UnitId,
}

fn siege(city_hp: i32) -> Siege {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = city_hp;
    let attacker = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let defender = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    goto(&mut s, attacker, hex(5, 4));
    goto(&mut s, defender, hex(5, 4));
    Siege {
        s,
        city: c,
        attacker,
        defender,
    }
}

#[test]
fn reinforcement_beats_a_same_round_capture_and_the_enemy_fights_the_garrison() {
    let Siege {
        s,
        city,
        attacker,
        defender,
    } = siege(0);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(reinforced(&events), vec![(defender, city)]);
    assert_eq!(next.cities[&city].owner, PlayerId(1), "the city holds");
    assert_eq!(next.units[&defender].pos, hex(5, 4));
    assert_eq!(
        next.units[&attacker].pos,
        hex(4, 4),
        "the attack bounced off"
    );
    // The garrison arrived first; the attack then fought it as a unit (the city is at 0 HP).
    let moved = index_of(
        &events,
        |e| matches!(e, Event::UnitMoved { unit, .. } if *unit == defender),
    );
    let fought = index_of(&events, |e| {
        matches!(e, Event::Battle { defender: Defender::Unit { unit, .. }, meeting: false, .. }
            if *unit == defender)
    });
    assert!(moved < fought, "{events:#?}");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Battle { meeting: true, .. })),
        "no meeting engagement over the ruin"
    );
    assert!(next.units[&defender].hp < 100, "the garrison took the hit");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { .. } | Event::Bounce { .. }))
    );
}

#[test]
fn a_city_with_hp_absorbs_and_overflow_wounds_the_new_garrison() {
    let Siege {
        s, city, defender, ..
    } = siege(5);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(reinforced(&events), vec![(defender, city)]);
    assert!(events.iter().any(|e| matches!(e,
        Event::Battle { defender: Defender::City { city: c, .. }, .. } if *c == city)));
    assert_eq!(next.cities[&city].hp, 0);
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    assert!(
        next.units[&defender].hp > 0 && next.units[&defender].hp < 100,
        "overflow reached the garrison"
    );
}

#[test]
fn overflow_can_still_kill_the_new_garrison_and_capture() {
    let Siege {
        mut s,
        city,
        attacker,
        defender,
    } = siege(1);
    s.units.get_mut(&defender).unwrap().hp = 1;
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(reinforced(&events), vec![(defender, city)]);
    assert!(!next.units.contains_key(&defender), "overflow killed it");
    assert_eq!(next.cities[&city].owner, PlayerId(0), "captured");
    assert_eq!(next.units[&attacker].pos, hex(5, 4));
}

#[test]
fn a_city_captured_in_an_earlier_round_means_the_reinforcement_is_too_late() {
    let Siege {
        mut s,
        city,
        attacker,
        defender,
    } = siege(0);
    // The defender starts two steps away: the attacker takes the empty ruin in round one.
    s.units.get_mut(&defender).unwrap().pos = hex(7, 4);
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(reinforced(&events).is_empty(), "{events:#?}");
    assert_eq!(next.cities[&city].owner, PlayerId(0));
    assert_eq!(next.units[&attacker].pos, hex(5, 4));
    assert_ne!(next.units[&defender].pos, hex(5, 4));
}

#[test]
fn allies_get_no_priority() {
    // P0 and P1 are one team; P2 attacks P0's city and P1's unit hurries in.
    let mut s = game(&[0, 0, 1]);
    let c = city(&mut s, 0, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let attacker = unit(&mut s, 2, UnitKind::Spearman, hex(4, 4));
    let ally = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    goto(&mut s, attacker, hex(5, 4));
    goto(&mut s, ally, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    assert!(reinforced(&events).is_empty(), "{events:#?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Battle { meeting: true, .. })),
        "the ally and the attacker contest the ruin as before"
    );
}

#[test]
fn no_siege_no_priority_and_a_ranged_unit_reinforces_too() {
    // Nobody attacks: an ordinary move, no event.
    let Siege {
        mut s,
        city,
        attacker,
        defender,
    } = siege(0);
    s.units.get_mut(&attacker).unwrap().goto = None;
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(reinforced(&events).is_empty());
    assert_eq!(next.units[&defender].pos, hex(5, 4));
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    // A ranged unit goes in first too, and the attack meets it.
    let Siege {
        mut s,
        city,
        defender,
        ..
    } = siege(0);
    s.units.get_mut(&defender).unwrap().kind = UnitKind::Archer;
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(reinforced(&events), vec![(defender, city)]);
    assert!(next.units[&defender].hp < 100, "the attack hit it");
}

#[test]
fn two_reinforcers_resolve_most_soak_then_lowest_id_first_in_any_order() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    city(&mut s, 0, hex(1, 1), 3);
    let attacker = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let r1 = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let r2 = unit(&mut s, 1, UnitKind::Spearman, hex(6, 3));
    let mv = |unit, to| Order::MoveUnit { unit, to };
    let enemy = vec![mv(attacker, hex(5, 4))];
    let mut results = Vec::new();
    for mine in [
        vec![mv(r1, hex(5, 4)), mv(r2, hex(5, 4))],
        vec![mv(r2, hex(5, 4)), mv(r1, hex(5, 4))],
    ] {
        let orders = BTreeMap::from([(PlayerId(0), enemy.clone()), (PlayerId(1), mine)]);
        results.push(resolve_turn(&s, &orders));
    }
    assert_eq!(
        results[0], results[1],
        "order of submission changes nothing"
    );
    let (next, events) = &results[0];
    assert_eq!(
        reinforced(events),
        vec![(r1, c)],
        "equally strong: the lower unit id garrisons"
    );
    assert_eq!(next.units[&r1].pos, hex(5, 4));
    assert_ne!(next.units[&r2].pos, hex(5, 4), "no stacking behind it");
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    // Both beside the city: the healthier unit goes in first, whatever its id or tile.
    let mut s = s.clone();
    s.units.get_mut(&r2).unwrap().pos = hex(5, 4).neighbor(1);
    s.units.get_mut(&r1).unwrap().hp = 60;
    let orders = BTreeMap::from([
        (PlayerId(0), enemy),
        (PlayerId(1), vec![mv(r1, hex(5, 4)), mv(r2, hex(5, 4))]),
    ]);
    let (next, events) = resolve_turn(&s, &orders);
    assert_eq!(reinforced(&events), vec![(r2, c)]);
    assert_eq!(next.units[&r2].pos, hex(5, 4));
    assert_ne!(next.units[&r1].pos, hex(5, 4), "the second waits outside");
}

#[test]
fn the_turn_107_shape_a_pikeman_beats_two_attackers_to_its_ruined_city() {
    // The user's save (turn 107): a wounded Pikeman ordered into its own 0 HP city with no
    // garrison, two enemy Spearmen ordered in from the other side; the city fell and the
    // Pikeman was bounced. The save comes from an older engine (Pacts and Influence) that
    // current code cannot load, so this rebuilds its shape.
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 2);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let a1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let a2 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
    s.units.get_mut(&a2).unwrap().hp = 46;
    let pikeman = unit(&mut s, 1, UnitKind::Pikeman, hex(6, 4));
    s.units.get_mut(&pikeman).unwrap().hp = 76;
    for u in [a1, a2, pikeman] {
        goto(&mut s, u, hex(5, 4));
    }
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(reinforced(&events), vec![(pikeman, c)]);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Bounce { .. } | Event::MoveBlocked { .. })),
        "{events:#?}"
    );
    let fought: Vec<_> = events
        .iter()
        .filter(|e| {
            matches!(e, Event::Battle { defender: Defender::Unit { unit, .. }, meeting: false, .. }
                if *unit == pikeman)
        })
        .collect();
    assert_eq!(fought.len(), 2, "both attackers fight the garrison");
    // Whoever wins, the Pikeman was there first: it holds the city unless it fell in the fight.
    let holds = next.units.contains_key(&pikeman);
    assert_eq!(
        next.cities[&c].owner,
        if holds { PlayerId(1) } else { PlayerId(0) }
    );
}

// Relief chains into an assaulted city, never bounces (user, 2026-11-11, Bukhara T67).

fn blocked_reasons(events: &[Event], unit: UnitId) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::MoveBlocked {
                unit: u, reason, ..
            } if *u == unit => Some(reason.clone()),
            _ => None,
        })
        .collect()
}

fn no_contest(events: &[Event]) {
    assert!(
        !events.iter().any(|e| matches!(e, Event::Bounce { .. })
            || matches!(e, Event::MoveBlocked { reason, .. } if reason.contains("contested"))),
        "{events:#?}"
    );
}

/// Bukhara T67: Bukhara (Mongol) at 0 HP; its 4-HP Keshig steps out while a fresh Phalangite
/// steps in; three Swiss Phalangites move onto the city.
struct Bukhara {
    s: GameState,
    city: CityId,
    keshig: UnitId,
    relief: UnitId,
    attackers: Vec<UnitId>,
}

fn bukhara() -> Bukhara {
    let mut s = game(&[0, 1]);
    s.player_mut(PlayerId(0)).faction = Faction::Switzerland;
    s.player_mut(PlayerId(1)).faction = Faction::Mongols;
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let keshig = unit(&mut s, 1, data::KESHIG_KIND, at);
    s.units.get_mut(&keshig).unwrap().hp = 4;
    goto(&mut s, keshig, at.neighbor(0));
    let relief = unit(&mut s, 1, UnitKind::Phalangite, at.neighbor(1));
    goto(&mut s, relief, at);
    let attackers = [3, 4, 5]
        .map(|dir| {
            let u = unit(&mut s, 0, UnitKind::Phalangite, at.neighbor(dir));
            goto(&mut s, u, at);
            u
        })
        .to_vec();
    Bukhara {
        s,
        city: c,
        keshig,
        relief,
        attackers,
    }
}

#[test]
fn bukhara_t67_shape_with_a_stronger_garrison_the_relief_takes_the_leftover_and_holds() {
    let Bukhara {
        mut s,
        city,
        keshig,
        relief,
        attackers,
    } = bukhara();
    s.units.get_mut(&keshig).unwrap().hp = 70;
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert!(
        !next.units.contains_key(&keshig),
        "the parting hits kill it"
    );
    assert_eq!(reinforced(&events), vec![(relief, city)]);
    let r = &next.units[&relief];
    assert_eq!(r.pos, hex(5, 4), "the relief is the garrison");
    assert!(r.hp < 100, "it took what the Keshig did not absorb");
    assert_eq!(next.cities[&city].owner, PlayerId(1), "the city holds");
    for a in &attackers {
        assert_ne!(next.units[a].pos, hex(5, 4));
        assert_eq!(
            blocked_reasons(&events, *a),
            vec![CITY_REINFORCED.to_string()]
        );
    }
    // Only the Keshig was fought: overflow into the relief adds no Battle and no counterattack.
    assert!(events.iter().all(|e| !matches!(e,
        Event::Battle { defender: Defender::Unit { unit, .. }, .. } if *unit == relief)));
}

#[test]
fn bukhara_t67_each_hit_carries_only_its_unused_share_so_the_relief_holds() {
    // The replayed shape: three Phalangite hits (51, 43, 52 against the Keshig) on a 4-HP
    // Keshig. Only the first one's unused 47/51 reaches the relief, as that share of what the
    // same Phalangite deals to a Phalangite; the next two find the Keshig dead and strike the
    // relief directly. The pooled 146 of the first rule killed it; now it survives, wounded.
    let Bukhara {
        s,
        city,
        keshig,
        relief,
        attackers,
    } = bukhara();
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert!(!next.units.contains_key(&keshig));
    assert_eq!(reinforced(&events), vec![(relief, city)]);
    let r = &next.units[&relief];
    assert_eq!(r.pos, hex(5, 4), "the relief is the garrison");
    assert!((5..=15).contains(&r.hp), "about 10 HP left, got {}", r.hp);
    assert_eq!(next.cities[&city].owner, PlayerId(1), "the city holds");
    for a in &attackers {
        assert_ne!(next.units[a].pos, hex(5, 4));
    }
}

#[test]
fn a_relief_unit_weak_to_the_attackers_class_dies_and_the_assault_captures() {
    // The same 92-HP relief, judged by what the Phalangites deal to its own type: a Phalangite
    // holds, while a same-era Cataphract (Melee line against mounted, +40% on every hit that
    // reaches it) takes a little more and dies inside the city.
    let held = {
        let Bukhara { mut s, relief, .. } = bukhara();
        s.units.get_mut(&relief).unwrap().hp = 92;
        let (next, _) = resolve_units(&s, &no_orders());
        next.units.get(&relief).map(|u| u.hp)
    };
    assert!(
        held.is_some_and(|hp| hp > 0),
        "the Phalangite relief holds: {held:?}"
    );
    let Bukhara {
        mut s,
        city,
        keshig,
        relief,
        ..
    } = bukhara();
    s.units.get_mut(&relief).unwrap().kind = UnitKind::Cataphract;
    s.units.get_mut(&relief).unwrap().hp = 92;
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert!(!next.units.contains_key(&keshig));
    assert!(
        !next.units.contains_key(&relief),
        "the mounted relief falls inside the city"
    );
    assert_eq!(next.cities[&city].owner, PlayerId(0), "captured that step");
}

/// A fallen city at (5,4) with a Spearman garrison on `garrison_hp`, P1's Spearmen beside it on
/// `supporter_hps` ordered in, and P0's Spearmen west of it ordered in.
struct Supported {
    s: GameState,
    city: CityId,
    garrison: UnitId,
    supporters: Vec<UnitId>,
    attackers: Vec<UnitId>,
}

fn supported(garrison_hp: i32, supporter_hps: &[i32], attackers: usize) -> Supported {
    let mut s = game(&[0, 1]);
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
    s.units.get_mut(&garrison).unwrap().hp = garrison_hp;
    let supporters = supporter_hps
        .iter()
        .enumerate()
        .map(|(d, hp)| {
            let u = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(d));
            s.units.get_mut(&u).unwrap().hp = *hp;
            goto(&mut s, u, at);
            u
        })
        .collect();
    let attackers = [3, 4, 5][..attackers]
        .iter()
        .map(|d| {
            let u = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(*d));
            goto(&mut s, u, at);
            u
        })
        .collect();
    Supported {
        s,
        city: c,
        garrison,
        supporters,
        attackers,
    }
}

// #5126. The final step into the garrisoned city is the first round a unit can support.
// Count steps before the hit to check who actually arrived first.
#[test]
fn support_depends_on_who_reaches_the_city_first() {
    for (attack, defence) in [(1, 1), (2, 2), (1, 2), (2, 1), (3, 2)] {
        let siege = supported(100, &[100], 1);
        let mut s = siege.s;
        let (enemy, friend) = (siege.attackers[0], siege.supporters[0]);
        let pikeman = s.units.get_mut(&enemy).unwrap();
        pikeman.kind = UnitKind::Pikeman;
        pikeman.pos = hex(5 - attack, 4);
        if attack == 3 {
            // The supporter marches, waits, then helps against the third-round hit.
            crate::roads::connect(&mut s.map, pikeman.pos, &[hex(5, 4)]);
        }
        s.units.get_mut(&friend).unwrap().pos = hex(5 + defence, 4);

        let (next, events) = resolve_units(&s, &no_orders());
        let hit = index_of(&events, |e| {
            matches!(e, Event::Battle { defender: Defender::Unit { unit, .. }, meeting: false, .. }
                if *unit == siege.garrison)
        });
        let steps = |id| {
            events[..hit]
                .iter()
                .filter(|e| matches!(e, Event::UnitMoved { unit, .. } if *unit == id))
                .count()
        };
        assert_eq!(steps(enemy), (attack - 1) as usize);
        assert_eq!(steps(friend), usize::from(defence == 2 && attack >= 2));
        assert_eq!(next.cities[&siege.city].owner, PlayerId(1));
        assert_eq!(next.units[&enemy].pos, hex(4, 4));
        assert_eq!(next.units[&siege.garrison].pos, hex(5, 4));
        assert_eq!(next.units[&friend].pos, hex(6, 4));
        let in_time = defence <= attack;
        let hp = |id| next.units[&id].hp;
        assert_eq!(
            (hp(siege.garrison), hp(friend), damage_taken(&events, enemy)),
            if in_time { (78, 79, 42) } else { (57, 100, 21) },
            "attacker {attack}, supporter {defence}"
        );
        let reports = blocked_reasons(&events, friend);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0] == CITY_HELD, in_time);
    }
}

#[test]
fn two_waiting_defenders_share_a_third_round_assault_in_either_order() {
    let siege = supported(100, &[100, 100], 1);
    let mut s = siege.s;
    let at = s.cities[&siege.city].pos;
    let enemy = siege.attackers[0];
    // The road gives the Spearman three moves. Keep both sides alive and able to pay upkeep.
    s.units.get_mut(&enemy).unwrap().pos = hex(2, 4);
    crate::roads::connect(&mut s.map, hex(2, 4), &[at]);
    city(&mut s, 0, hex(1, 1), 1);
    s.player_mut(PlayerId(1)).gold = 100;
    let mut moves = Vec::new();
    for &unit in &siege.supporters {
        s.units.get_mut(&unit).unwrap().goto = None;
        moves.push(Order::MoveUnit { unit, to: at });
    }
    let played = resolve_turn(&s, &orders(1, moves.clone()));
    moves.reverse();
    let reversed = orders(1, moves);
    assert_eq!(played, resolve_turn(&s, &reversed));
    let (next, events) = played;
    let (tactical, _) = crate::rules::resolve_tactical_turn(&s, &reversed);
    assert_eq!(next.units, tactical.units);
    assert_eq!(next.units[&enemy].pos, hex(4, 4));
    assert_eq!(damage_taken(&events, enemy), 90);
    assert_eq!(next.units[&siege.garrison].hp, 90);
    for id in siege.supporters {
        assert_eq!(next.units[&id].hp, 90);
        assert_eq!(next.units[&id].pos, s.units[&id].pos);
        assert_eq!(blocked_reasons(&events, id), [CITY_HELD]);
    }
}

// One step to the city across the river costs both moves. Compare starting at the bank
// with walking there first. Both orders use a confirmed route and the same round-two attack.
#[test]
fn only_a_supporter_that_can_pay_for_the_crossing_can_replace_the_garrison() {
    for at_bank in [false, true] {
        let siege = supported(1, &[100], 1);
        let mut s = siege.s;
        let at = s.cities[&siege.city].pos;
        let friend = siege.supporters[0];
        let enemy = siege.attackers[0];
        s.units.get_mut(&enemy).unwrap().pos = hex(3, 4);
        s.map.set_river_edge(at, 0);
        let u = s.units.get_mut(&friend).unwrap();
        u.goto = None;
        let mut path = vec![at];
        if !at_bank {
            u.pos = hex(7, 4);
            path.insert(0, hex(6, 4));
        }
        let order = Order::MoveUnitPath {
            unit: friend,
            to: at,
            path,
            stop_on_block: true,
        };
        let (next, events) = resolve_units(&s, &orders(1, vec![order]));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
        assert!(!next.units.contains_key(&siege.garrison));
        let relief = &next.units[&friend];
        if at_bank {
            assert_eq!(next.cities[&siege.city].owner, PlayerId(1));
            assert_eq!(reinforced(&events), [(friend, siege.city)]);
            assert_eq!((relief.pos, relief.moves_left), (at, 0));
            assert!(blocked_reasons(&events, friend).is_empty());
        } else {
            assert_eq!(next.cities[&siege.city].owner, PlayerId(0));
            assert_eq!(next.units[&enemy].pos, at);
            assert_eq!(
                (relief.pos, relief.moves_left, relief.hp),
                (hex(6, 4), 1, 100)
            );
        }
    }
}

#[test]
fn quiet_support_stops_as_usual_even_with_unrelated_movement() {
    for traffic in [false, true] {
        let siege = supported(100, &[100], 0);
        let mut s = siege.s;
        let friend = siege.supporters[0];
        if traffic {
            let rider = unit(&mut s, 1, UnitKind::Horseman, hex(2, 8));
            goto(&mut s, rider, hex(6, 8));
        }
        let (first, events) = resolve_units(&s, &no_orders());
        assert_eq!(first.units[&friend].goto, Some(s.cities[&siege.city].pos));
        assert_eq!(first.units[&friend].blocked_turns, 1);
        let reports = blocked_reasons(&events, friend);
        assert_eq!(reports.len(), 1);
        assert!(reports[0].starts_with(FRIEND_BLOCK_PREFIX));
        let (second, events) = resolve_units(&first, &no_orders());
        assert!(second.units[&friend].needs_orders);
        assert_eq!(second.units[&friend].goto, None);
        assert_eq!(second.units[&friend].pos, s.units[&friend].pos);
        assert!(
            blocked_reasons(&events, friend)
                .iter()
                .any(|r| r.starts_with(MOVE_STOPPED_PREFIX))
        );
    }
}

#[test]
fn an_archer_supporting_after_a_quiet_turn_gets_only_the_support_report() {
    let siege = supported(100, &[100], 0);
    let mut s = siege.s;
    let friend = siege.supporters[0];
    s.units.get_mut(&friend).unwrap().kind = UnitKind::Archer;
    let (mut second, _) = resolve_units(&s, &no_orders());
    assert_eq!(second.units[&friend].blocked_turns, 1);
    let enemy = unit(&mut second, 0, UnitKind::Spearman, hex(3, 4));
    goto(&mut second, enemy, hex(5, 4));
    let (next, events) = resolve_units(&second, &no_orders());
    assert_eq!(blocked_reasons(&events, friend), [CITY_HELD]);
    assert!(next.units[&friend].hp < 100);
}

#[test]
fn opening_fire_leaves_only_the_survivor_to_meet_a_late_attacker() {
    for kill_guard in [false, true] {
        let siege = supported(100, &[100], 1);
        let mut s = siege.s;
        let (enemy, friend) = (siege.attackers[0], siege.supporters[0]);
        let (victim, survivor) = if kill_guard {
            (siege.garrison, friend)
        } else {
            (friend, siege.garrison)
        };
        s.units.get_mut(&victim).unwrap().hp = 1;
        s.units.get_mut(&enemy).unwrap().pos = hex(3, 4);
        let target = s.units[&victim].pos;
        let archer = unit(&mut s, 0, UnitKind::Archer, target.neighbor(2));
        let shot = Order::RangedAttack {
            unit: archer,
            target,
        };
        let (next, events) = resolve_units(&s, &orders(0, vec![shot]));
        assert!(!next.units.contains_key(&victim));
        assert_eq!(next.units[&survivor].pos, hex(5, 4));
        assert_eq!(next.units[&survivor].hp, 70);
        assert_eq!(damage_taken(&events, enemy), 30);
        assert!(blocked_reasons(&events, friend).is_empty());
    }
}

#[test]
fn sharing_a_held_shot_does_not_spend_the_reply_to_a_later_assault() {
    let siege = supported(100, &[100, 100], 1);
    let mut s = siege.s;
    s.units.remove(&siege.garrison);
    let enemy = siege.attackers[0];
    s.units.get_mut(&enemy).unwrap().pos = hex(3, 4);
    let target = s.cities[&siege.city].pos;
    let archer = unit(&mut s, 0, UnitKind::Archer, target.neighbor(2));
    let shot = Order::RangedAttack {
        unit: archer,
        target,
    };
    let (next, events) = resolve_units(&s, &orders(0, vec![shot]));
    assert_eq!(reinforced(&events), [(siege.supporters[0], siege.city)]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Battle { ranged: true, .. }))
    );
    assert!(
        damage_taken(&events, enemy) > 30,
        "both defenders still reply"
    );
    for id in siege.supporters {
        assert!(next.units[&id].hp < 85);
    }
}

#[test]
fn relief_waits_behind_the_guard_left_by_a_successful_or_blocked_swap() {
    for partner in [0, 1] {
        let siege = supported(100, &[100, 100], 1);
        let mut s = siege.s;
        let (first, waiting) = (siege.supporters[0], siege.supporters[1]);
        let dest = s.units[&siege.supporters[partner]].pos;
        goto(&mut s, siege.garrison, dest);
        s.units.get_mut(&siege.attackers[0]).unwrap().pos = hex(3, 4);
        let (next, events) = resolve_units(&s, &no_orders());
        // Only the first contender can swap. Otherwise all three stay and defend.
        let guard = if partner == 0 { first } else { siege.garrison };
        assert_eq!(next.units[&guard].pos, hex(5, 4));
        assert_eq!(
            next.units[&first].pos,
            if partner == 0 { hex(5, 4) } else { hex(6, 4) }
        );
        assert_eq!(
            next.units[&siege.garrison].hp,
            if partner == 0 { 100 } else { 90 }
        );
        assert_eq!(next.units[&first].hp, if partner == 0 { 85 } else { 90 });
        assert_eq!(next.units[&waiting].hp, next.units[&first].hp);
        assert_eq!(blocked_reasons(&events, waiting), [CITY_HELD]);
        assert!(reinforced(&events).is_empty());
    }
}

#[test]
fn delayed_relief_locks_one_replacement_by_soak_then_id() {
    for stronger in [false, true] {
        let siege = supported(1, &[100, 100], 1);
        let mut s = siege.s;
        s.cities.get_mut(&siege.city).unwrap().occupied_from = Some(PlayerId(0));
        s.units.get_mut(&siege.attackers[0]).unwrap().pos = hex(3, 4);
        if stronger {
            let veteran = s.units.get_mut(&siege.supporters[1]).unwrap();
            veteran.kind = UnitKind::Rifleman;
            veteran.hp = 80;
        }
        let expected = siege.supporters[usize::from(stronger)];
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(reinforced(&events), [(expected, siege.city)]);
        assert!(crate::rules::occupation::lock(&next, &next.units[&expected]).is_some());
        assert_one_unit_per_tile(&next);
    }
}

#[test]
fn a_failed_sortie_does_not_end_relief_between_two_later_waves() {
    let siege = supported(70, &[100], 0);
    let mut s = siege.s;
    let at = s.cities[&siege.city].pos;
    let friend = siege.supporters[0];
    unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
    goto(&mut s, siege.garrison, at.neighbor(5));
    crate::roads::connect(&mut s.map, hex(2, 4), &[at]);
    for start in [at.neighbor(4).neighbor(4), hex(2, 4)] {
        let enemy = unit(&mut s, 0, UnitKind::Spearman, start);
        goto(&mut s, enemy, at);
    }

    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&siege.garrison));
    assert_eq!(next.cities[&siege.city].owner, PlayerId(1));
    assert_eq!(next.units[&friend].pos, at);
    assert!(next.units[&friend].hp < 85);
    assert_eq!(reinforced(&events), [(friend, siege.city)]);
    assert!(blocked_reasons(&events, friend).is_empty());
}

#[test]
fn a_later_cut_preserves_the_first_waves_support_and_resets_the_quiet_turn_count() {
    for (hp, guard) in [(0, 100), (150, 100), (0, 25)] {
        let (mut siege, cutter) = cut_off(2);
        let s = &mut siege.s;
        let at = s.cities[&siege.city].pos;
        let friend = siege.supporters[0];
        s.cities.get_mut(&siege.city).unwrap().hp = hp;
        s.units.get_mut(&siege.garrison).unwrap().hp = guard;
        s.units.get_mut(&siege.attackers[1]).unwrap().pos = at.neighbor(4).neighbor(4);
        s.units.get_mut(&cutter).unwrap().pos = hex(8, 4);

        let (next, events) = resolve_units(s, &no_orders());
        assert!(damage_taken(&events, siege.attackers[0]) > 30);
        assert!(next.units[&friend].hp < 100);
        if guard == 25 {
            assert_eq!(next.cities[&siege.city].owner, PlayerId(0));
            assert_eq!(blocked_reasons(&events, friend), [SUPPORT_CUT]);
            continue;
        }
        assert_eq!(blocked_reasons(&events, friend), [CITY_HELD]);
        assert_eq!(next.units[&friend].blocked_turns, 0);
        let (quiet, _) = resolve_units(&next, &no_orders());
        assert_eq!(quiet.units[&friend].blocked_turns, 1);
        assert_eq!(quiet.units[&friend].goto, Some(at));
    }
}

#[test]
fn the_second_wave_still_hurts_the_supporter_but_gets_no_second_reply() {
    let siege = supported(25, &[100], 2);
    let mut s = siege.s;
    let at = s.cities[&siege.city].pos;
    let friend = siege.supporters[0];
    let second = siege.attackers[1];
    s.units.get_mut(&second).unwrap().pos = at.neighbor(4).neighbor(4);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Battle { at: pos, .. } if *pos == at))
            .count(),
        2
    );
    assert!(damage_taken(&events, siege.attackers[0]) > 30);
    assert_eq!(damage_taken(&events, second), 0);
    assert!(!next.units.contains_key(&siege.garrison));
    assert_eq!(next.cities[&siege.city].owner, PlayerId(1));
    assert!(next.units[&friend].hp < 85);
    assert_eq!(reinforced(&events), [(friend, siege.city)]);
    assert!(blocked_reasons(&events, friend).is_empty());
}

#[test]
fn a_supporter_cannot_reply_again_on_its_own_tile_or_as_the_new_garrison() {
    let replies = [(100, hex(6, 4)), (1, hex(5, 4))].map(|(hp, target)| {
        let siege = supported(hp, &[100], 1);
        let mut s = siege.s;
        let friend = siege.supporters[0];
        let from = target.neighbor(2).neighbor(2);
        let second = unit(&mut s, 0, UnitKind::Spearman, from);
        goto(&mut s, second, target);
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(next.units[&friend].pos, target);
        assert!(damage_taken(&events, siege.attackers[0]) > 30);
        assert!(events.iter().any(|e| matches!(e, Event::Battle {
            attacker: crate::events::Attacker::Unit(a), defender: Defender::Unit { unit, .. }, ..
        } if *a == second && *unit == friend)));
        damage_taken(&events, second)
    });
    assert_eq!(replies, [0, 0]);
}

#[test]
fn supporters_share_the_hits_with_the_garrison_and_stay_on_their_tiles() {
    // Alone, the 40-HP garrison falls to two Spearmen; shared with two supporters it holds.
    let alone = supported(40, &[], 2);
    let (next, _) = resolve_units(&alone.s, &no_orders());
    assert!(!next.units.contains_key(&alone.garrison), "alone it falls");
    assert_eq!(next.cities[&alone.city].owner, PlayerId(0));
    let Supported {
        s,
        city,
        garrison,
        supporters,
        attackers,
    } = supported(40, &[30, 29], 2);
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    let g = &next.units[&garrison];
    assert!(
        g.hp > 0 && g.hp < 40,
        "the garrison took its share: {}",
        g.hp
    );
    for (u, start) in supporters.iter().zip([30, 29]) {
        let x = &next.units[u];
        assert!(x.hp < start, "each supporter took a share");
        assert_ne!(x.pos, hex(5, 4), "it stays on its own tile");
        assert_eq!(blocked_reasons(&events, *u), vec![CITY_HELD.to_string()]);
    }
    assert!(reinforced(&events).is_empty(), "nobody needed to enter");
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    for a in &attackers {
        assert_ne!(next.units[a].pos, hex(5, 4));
    }
    // Supporters fight no Battle of their own.
    assert!(events.iter().all(|e| !matches!(e,
        Event::Battle { defender: Defender::Unit { unit, .. }, .. } if supporters.contains(unit))));
}

#[test]
fn shared_damage_splits_each_hit_evenly_with_the_remainder_to_the_garrison() {
    // One Spearman hit on the garrison of a fallen city, shared by three Spearmen of equal HP
    // and the same terrain: the garrison (fortified) takes the remainder, each supporter
    // `floor(direct × (B / 3) / B)` of what that Spearman deals to it unfortified.
    let Supported {
        s,
        city,
        garrison,
        supporters,
        attackers,
    } = supported(100, &[100, 100], 1);
    let f = battle::plan_fight(&s, attackers[0], Target::Unit(garrison), FightKind::Melee);
    let b = f.damage_to_defender;
    let leaving: BTreeSet<UnitId> = supporters.iter().copied().collect();
    let reserves = BTreeMap::from([(city, supporters.clone())]);
    let carry = battle::carried_damage(&s, std::slice::from_ref(&f), &leaving, &reserves);
    assert_eq!(carry.hit.get(&0), Some(&(b / 3 + b % 3)));
    for u in &supporters {
        let share = carry.damage[u];
        assert!(
            share >= b / 3,
            "unfortified, each takes at least its part: {share} of {b}"
        );
    }
    assert_eq!(carry.relief.len(), 2);
}

#[test]
fn the_garrison_falls_and_the_healthiest_supporter_takes_its_place_in_any_order() {
    let Supported {
        s,
        city,
        garrison,
        supporters,
        attackers,
    } = supported(5, &[50, 90], 2);
    let mv = |unit, to| Order::MoveUnit { unit, to };
    let enemy: Vec<Order> = attackers.iter().map(|a| mv(*a, hex(5, 4))).collect();
    let mut results = Vec::new();
    for mine in [
        vec![mv(supporters[0], hex(5, 4)), mv(supporters[1], hex(5, 4))],
        vec![mv(supporters[1], hex(5, 4)), mv(supporters[0], hex(5, 4))],
    ] {
        let orders = BTreeMap::from([(PlayerId(0), enemy.clone()), (PlayerId(1), mine)]);
        results.push(resolve_turn(&s, &orders));
    }
    assert_eq!(
        results[0], results[1],
        "order of submission changes nothing"
    );
    let (next, events) = &results[0];
    assert!(!next.units.contains_key(&garrison));
    assert_eq!(reinforced(events), vec![(supporters[1], city)]);
    assert_eq!(next.units[&supporters[1]].pos, hex(5, 4));
    assert!(
        next.units[&supporters[1]].hp < 90,
        "it took its share first"
    );
    assert_ne!(next.units[&supporters[0]].pos, hex(5, 4));
    assert!(next.units[&supporters[0]].hp < 50);
    assert_eq!(
        blocked_reasons(events, supporters[0]),
        vec![CITY_HELD.to_string()]
    );
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    for a in &attackers {
        assert_eq!(
            blocked_reasons(events, *a),
            vec![CITY_REINFORCED.to_string()]
        );
    }
}

#[test]
fn the_city_falls_only_when_the_garrison_and_every_supporter_are_dead() {
    let Supported {
        s,
        city,
        garrison,
        supporters,
        attackers,
    } = supported(4, &[4, 4], 3);
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&garrison));
    for u in &supporters {
        assert!(!next.units.contains_key(u), "{events:#?}");
    }
    assert_eq!(next.cities[&city].owner, PlayerId(0), "captured that round");
    assert!(attackers.iter().any(|a| next.units[a].pos == hex(5, 4)));
}

fn damage_taken(events: &[Event], attacker: UnitId) -> i32 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Battle {
                attacker: crate::events::Attacker::Unit(a),
                damage_to_attacker,
                ..
            } if *a == attacker => Some(*damage_to_attacker),
            _ => None,
        })
        .sum()
}

#[test]
fn every_supporter_adds_its_own_counterattack_to_the_pooled_reply() {
    // Two attackers on a garrison with two supporters: the garrison's reply plus one reply per
    // supporter (each against the strongest attacker, same roll), split evenly with the
    // remainder to the strongest.
    let alone = supported(100, &[], 2);
    let (_, events) = resolve_units(&alone.s, &no_orders());
    let alone_total: i32 = alone
        .attackers
        .iter()
        .map(|a| damage_taken(&events, *a))
        .sum();
    let Supported { s, attackers, .. } = supported(100, &[100, 100], 2);
    let (_, events) = resolve_units(&s, &no_orders());
    let taken: Vec<i32> = attackers
        .iter()
        .map(|a| damage_taken(&events, *a))
        .collect();
    let total: i32 = taken.iter().sum();
    assert!(
        total > 2 * alone_total,
        "three defenders reply, not one: {total} vs {alone_total}"
    );
    assert!(taken[0].abs_diff(taken[1]) <= 1, "split evenly: {taken:?}");
    // Ranged attacks still draw no reply, supported or not.
    let Supported {
        mut s,
        garrison,
        attackers,
        ..
    } = supported(100, &[100, 100], 1);
    s.units.get_mut(&attackers[0]).unwrap().goto = None;
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(3, 4));
    let shot = BTreeMap::from([(
        PlayerId(0),
        vec![Order::RangedAttack {
            unit: archer,
            target: s.units[&garrison].pos,
        }],
    )]);
    let (_, events) = resolve_units(&s, &shot);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Battle { ranged: true, .. })),
        "{events:#?}"
    );
    assert_eq!(damage_taken(&events, archer), 0);
}

#[test]
fn the_backfill_is_the_supporter_that_soaks_most_not_the_one_with_most_hp() {
    // Designer, 2026-11-15: "a warrior in the late game might have the most HP, but they can't
    // absorb it". A full-HP Spearman and a wounded Rifleman support a dying garrison against
    // Riflemen; the Rifleman, which takes far less per hit, enters the city.
    let mut s = game(&[0, 1]);
    for p in [0, 1] {
        know_eras_before(&mut s, PlayerId(p), 4);
    }
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Rifleman, at);
    s.units.get_mut(&garrison).unwrap().hp = 3;
    let spearman = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
    let rifleman = unit(&mut s, 1, UnitKind::Rifleman, at.neighbor(1));
    s.units.get_mut(&rifleman).unwrap().hp = 65;
    let attackers: Vec<UnitId> = [3]
        .map(|d| unit(&mut s, 0, UnitKind::Rifleman, at.neighbor(d)))
        .to_vec();
    for u in [spearman, rifleman].iter().chain(&attackers) {
        goto(&mut s, *u, at);
    }
    let terrain = Terrain::Grassland;
    assert!(
        battle::soak(&s, rifleman, &attackers, terrain)
            > battle::soak(&s, spearman, &attackers, terrain),
        "a 65-HP Rifleman soaks more than a 100-HP Spearman"
    );
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&garrison));
    assert!(
        next.units[&spearman].hp > next.units[&rifleman].hp,
        "the Spearman still has more HP: {} vs {}",
        next.units[&spearman].hp,
        next.units[&rifleman].hp
    );
    assert_eq!(reinforced(&events), vec![(rifleman, c)]);
    assert_eq!(next.units[&rifleman].pos, at);
    assert_eq!(next.cities[&c].owner, PlayerId(1));
}

#[test]
fn a_supporter_attacked_where_it_stands_gives_no_support() {
    let Supported {
        mut s,
        garrison,
        supporters,
        ..
    } = supported(100, &[100], 1);
    let cutter = unit(
        &mut s,
        0,
        UnitKind::Spearman,
        hex(5, 4).neighbor(0).neighbor(0),
    );
    let sup_at = s.units[&supporters[0]].pos;
    goto(&mut s, cutter, sup_at);
    let supported_hp = {
        let (next, _) = resolve_units(&supported(100, &[100], 1).s, &no_orders());
        next.units[&garrison].hp
    };
    let (next, _) = resolve_units(&s, &no_orders());
    assert!(
        next.units[&garrison].hp < supported_hp,
        "the cut garrison takes the whole hit: {} vs {supported_hp}",
        next.units[&garrison].hp
    );
}

/// Sam, 2026-12-31: a ranged unit ordered into its attacked city takes the damage that gets past
/// the garrison, holds the city if it lives, and never leaves it standing empty.
#[test]
fn an_archer_supports_its_city_and_the_city_falls_only_when_it_is_dead() {
    for (hp, holds) in [(100, true), (1, false)] {
        let mut f = supported(4, &[hp], 1);
        f.s.units.get_mut(&f.supporters[0]).unwrap().kind = UnitKind::Archer;
        let (next, events) = resolve_units(&f.s, &no_orders());
        no_contest(&events);
        assert!(!next.units.contains_key(&f.garrison));
        if holds {
            assert_eq!(reinforced(&events), vec![(f.supporters[0], f.city)]);
            assert!(next.units[&f.supporters[0]].hp < hp, "it took its share");
            assert_eq!(next.cities[&f.city].owner, PlayerId(1));
        } else {
            assert!(!next.units.contains_key(&f.supporters[0]));
            assert_eq!(next.cities[&f.city].owner, PlayerId(0), "{events:#?}");
            assert_eq!(next.units[&f.attackers[0]].pos, hex(5, 4));
        }
    }
}

/// #4787, the reviewer's case: a shot kills the garrison before anyone moves, one enemy attacks the
/// unit sent in and another enters. The unit that lives through both fights doesn't keep it out.
#[test]
fn a_unit_attacked_on_its_way_into_an_emptied_city_does_not_keep_the_captor_out() {
    for kind in [UnitKind::Archer, UnitKind::Spearman] {
        let (mut s, c, garrison, entrant) = cut_in(&[0, 1]);
        s.units.get_mut(&entrant).unwrap().kind = kind;
        let shooter = unit(&mut s, 0, UnitKind::Archer, hex(5, 4).neighbor(4));
        let captor = send_in(&mut s, 0, UnitKind::Spearman, 3);
        let shot = Order::RangedAttack {
            unit: shooter,
            target: hex(5, 4),
        };
        let orders = BTreeMap::from([(PlayerId(0), vec![shot])]);
        let (next, events) = resolve_units(&s, &orders);
        assert!(!next.units.contains_key(&garrison), "{events:#?}");
        assert!(next.units.contains_key(&captor));
        assert_eq!(next.cities[&c].owner, PlayerId(0), "{kind:?}: {events:#?}");
        assert_eq!(next.units[&captor].pos, hex(5, 4));
    }
}

/// Every order of five units round a fallen city, for each class of supporter and attacker: the
/// city never ends the turn empty while an enemy that can take it was ordered in and lives.
#[test]
fn a_fallen_city_is_never_left_empty_beside_an_enemy_ordered_in() {
    use UnitKind::{Archer, Horseman, Spearman};
    let at = hex(5, 4);
    let mut captures = 0;
    for (supporter, attacker, garrison_hp, city_hp, attacker_hp) in [
        (Spearman, Spearman, 4, 0, 100),
        (Archer, Spearman, 4, 0, 100),
        (Horseman, Horseman, 4, 0, 100),
        (Archer, Horseman, 100, 0, 100),
        // No garrison: a shot can kill it before anyone moves.
        (Archer, Spearman, 0, 0, 100),
        (Spearman, Horseman, 0, 0, 100),
        // The garrison attacks out and wins.
        (Spearman, Spearman, 100, 0, 5),
        // The city falls while its garrison is out.
        (Archer, Spearman, 100, 1, 5),
    ] {
        let mut s = game(&[0, 1, 2]);
        let c = city(&mut s, 1, at, 3);
        s.cities.get_mut(&c).unwrap().hp = city_hp;
        let near = at.neighbor(0);
        let units = [
            unit(&mut s, 1, Spearman, at),
            unit(&mut s, 1, supporter, near),
            unit(&mut s, 0, Spearman, near.neighbor(0)),
            unit(&mut s, 2, attacker, at.neighbor(3)),
            unit(&mut s, 0, attacker, at.neighbor(2)),
        ];
        s.units.get_mut(&units[3]).unwrap().hp = attacker_hp;
        if garrison_hp == 0 {
            s.units.remove(&units[0]);
        } else {
            s.units.get_mut(&units[0]).unwrap().hp = garrison_hp;
        }
        for code in 0..7usize.pow(5) {
            let mut left = code;
            let to = units.map(|u| {
                let dir = left % 7;
                left /= 7;
                (dir < 6).then(|| s.units.get(&u).map_or(at, |u| u.pos).neighbor(dir))
            });
            if garrison_hp == 0 && to[0].is_some() {
                continue;
            }
            let mut t = s.clone();
            for (u, to) in units.iter().zip(to) {
                if let Some(to) = to {
                    goto(&mut t, *u, to);
                }
            }
            let (next, events) = resolve_units(&t, &no_orders());
            assert_one_unit_per_tile(&next);
            let owner = next.cities[&c].owner;
            captures += usize::from(owner != PlayerId(1));
            let ready = (3..5).any(|i| to[i] == Some(at) && next.units.contains_key(&units[i]));
            assert!(
                owner != PlayerId(1)
                    || next.cities[&c].hp > 0
                    || !ready
                    || next.units.values().any(|u| u.pos == at),
                "{supporter:?} supporter, {attacker:?} attackers, garrison {garrison_hp} HP, \
                 orders {to:?}: the city stands empty: {events:#?}"
            );
        }
    }
    assert!(captures > 1000, "the search reaches captures: {captures}");
}

/// A fallen city's garrison attacks out and kills its target, while a second enemy is ordered in.
fn sortie() -> (GameState, CityId, [UnitId; 3]) {
    let at = hex(5, 4);
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
    let prey = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(3));
    s.units.get_mut(&prey).unwrap().hp = 5;
    let captor = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(2));
    goto(&mut s, garrison, at.neighbor(3));
    goto(&mut s, captor, at);
    (s, c, [garrison, prey, captor])
}

/// Sam, 2026-12-31: "if the city is empty and has no defense left, the attacker should take the
/// city."
#[test]
fn a_garrison_that_attacks_out_of_a_fallen_city_loses_it_to_an_enemy_ordered_in() {
    let (s, c, [garrison, prey, captor]) = sortie();
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&prey));
    assert_eq!(next.units[&garrison].pos, hex(5, 4).neighbor(3));
    assert_eq!(next.units[&captor].pos, hex(5, 4));
    assert_eq!(next.cities[&c].owner, PlayerId(0), "{events:#?}");
}

#[test]
fn a_garrison_whose_attack_does_not_clear_the_tile_still_holds_its_fallen_city() {
    let (mut s, c, [garrison, prey, captor]) = sortie();
    s.units.get_mut(&prey).unwrap().hp = 100;
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&garrison].pos, hex(5, 4), "{events:#?}");
    assert_eq!(next.units[&captor].pos, hex(5, 4).neighbor(2));
    assert_eq!(next.cities[&c].owner, PlayerId(1));
}

#[test]
fn a_supporter_takes_over_when_the_garrison_attacks_out() {
    let (mut s, c, [garrison, _, captor]) = sortie();
    let supporter = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4).neighbor(0));
    goto(&mut s, supporter, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&garrison].pos, hex(5, 4).neighbor(3));
    assert_eq!(reinforced(&events), vec![(supporter, c)]);
    assert_eq!(next.units[&supporter].pos, hex(5, 4));
    assert_eq!(next.units[&captor].pos, hex(5, 4).neighbor(2));
    assert_eq!(next.cities[&c].owner, PlayerId(1));
}

/// The garrison and the enemy coming in attack each other, and the garrison dies.
#[test]
fn a_supporter_takes_over_when_the_garrison_dies_meeting_the_enemy_coming_in() {
    let (mut s, c, [garrison, prey, captor]) = sortie();
    s.units.remove(&captor);
    s.units.get_mut(&garrison).unwrap().hp = 5;
    s.units.get_mut(&prey).unwrap().hp = 100;
    goto(&mut s, prey, hex(5, 4));
    let alone = s.clone();
    let supporter = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4).neighbor(0));
    goto(&mut s, supporter, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert!(!next.units.contains_key(&garrison));
    assert_eq!(reinforced(&events), vec![(supporter, c)]);
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    // With nobody left to take over, the enemy walks in.
    let (next, events) = resolve_units(&alone, &no_orders());
    assert_eq!(next.cities[&c].owner, PlayerId(0), "{events:#?}");
}

/// The garrison and the enemy coming in fight their own fight: supporters take none of its damage,
/// whichever of the two units has the lower id.
#[test]
fn a_garrison_meeting_the_enemy_coming_in_fights_alone_whatever_the_unit_ids() {
    let at = hex(5, 4);
    for garrison_hp in [1, 30, 100] {
        let end = [false, true].map(|enemy_first| {
            let mut s = game(&[0, 1]);
            let c = city(&mut s, 1, at, 3);
            s.cities.get_mut(&c).unwrap().hp = 0;
            let add_enemy = |s: &mut GameState| unit(s, 0, UnitKind::Spearman, at.neighbor(3));
            let early = enemy_first.then(|| add_enemy(&mut s));
            let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
            let enemy = early.unwrap_or_else(|| add_enemy(&mut s));
            let supporter = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
            s.units.get_mut(&garrison).unwrap().hp = garrison_hp;
            s.units.get_mut(&supporter).unwrap().hp = 1;
            goto(&mut s, garrison, at.neighbor(3));
            goto(&mut s, enemy, at);
            goto(&mut s, supporter, at);
            let (next, events) = resolve_units(&s, &no_orders());
            assert_eq!(next.cities[&c].owner, PlayerId(1), "{events:#?}");
            [garrison, enemy, supporter].map(|u| next.units.get(&u).map(|u| (u.pos, u.hp)))
        });
        assert_eq!(end[0], end[1], "garrison at {garrison_hp} HP");
        assert!(end[0][2].is_some(), "a 1-HP supporter takes no share of it");
    }
}

/// Which supporter takes over depends on the enemy coming in, not on unit ids: against a Horseman
/// that kills the garrison in their own fight, the Spearman soaks more than the Horseman.
#[test]
fn the_relief_for_a_garrison_killed_meeting_the_enemy_is_the_same_whatever_the_unit_ids() {
    let at = hex(5, 4);
    for enemy_first in [false, true] {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, at, 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let add_enemy = |s: &mut GameState| unit(s, 0, UnitKind::Horseman, at.neighbor(3));
        let early = enemy_first.then(|| add_enemy(&mut s));
        let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
        let enemy = early.unwrap_or_else(|| add_enemy(&mut s));
        let spear = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
        let horse = unit(&mut s, 1, UnitKind::Horseman, at.neighbor(1));
        s.units.get_mut(&garrison).unwrap().hp = 1;
        goto(&mut s, garrison, at.neighbor(3));
        for u in [enemy, spear, horse] {
            goto(&mut s, u, at);
        }
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&garrison));
        assert_eq!(
            reinforced(&events),
            vec![(spear, c)],
            "enemy first: {enemy_first}"
        );
    }
}

/// A garrison attacks an enemy that tries to retreat onto a tile its own friend holds, so nobody
/// leaves and the garrison stays in its city.
fn blocked_sortie() -> (GameState, CityId, [UnitId; 2]) {
    let (mut s, c, [garrison, prey, captor]) = sortie();
    let behind = hex(5, 4).neighbor(3).neighbor(3);
    s.units.get_mut(&prey).unwrap().hp = 100;
    unit(&mut s, 0, UnitKind::Spearman, behind);
    goto(&mut s, prey, behind);
    (s, c, [garrison, captor])
}

#[test]
fn a_garrison_that_cannot_advance_is_not_reported_as_relieved() {
    let (mut s, c, [garrison, captor]) = blocked_sortie();
    let supporter = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4).neighbor(0));
    goto(&mut s, supporter, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&garrison].pos, hex(5, 4), "{events:#?}");
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert!(next.units[&supporter].hp < 100);
    assert_eq!(blocked_reasons(&events, supporter), [CITY_HELD]);
    assert_eq!(reinforced(&events), vec![]);
    assert!(
        !blocked_reasons(&events, captor).contains(&CITY_REINFORCED.to_string()),
        "{events:#?}"
    );
}

#[test]
fn barbarians_do_not_loot_a_capital_whose_garrison_could_not_leave() {
    for stays in [true, false] {
        let (mut s, c, [garrison, captor]) = if stays {
            blocked_sortie()
        } else {
            let (s, c, [garrison, _, captor]) = sortie();
            (s, c, [garrison, captor])
        };
        s.units.remove(&captor);
        s.cities.get_mut(&c).unwrap().is_capital = true;
        s.cities.get_mut(&c).unwrap().original_capital = true;
        let raider = crate::game::spawn_unit(
            &mut s,
            PlayerId::BARBARIAN,
            UnitKind::Spearman,
            hex(5, 4).neighbor(2),
        );
        goto(&mut s, raider, hex(5, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(next.units[&garrison].pos == hex(5, 4), stays, "{events:#?}");
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityLooted { city, .. } if *city == c)),
            !stays,
            "{events:#?}"
        );
    }
}

/// Munich T58 (#4604): a fallen city's garrison dies while its supporter is attacked where it
/// stands. The supporter gives no support, so it doesn't keep the captor out.
fn cut_off(attackers: usize) -> (Supported, UnitId) {
    let mut f = supported(4, &[100], attackers);
    f.s.cities.get_mut(&f.city).unwrap().hp = 0;
    let sup_at = f.s.units[&f.supporters[0]].pos;
    let cutter = unit(
        &mut f.s,
        0,
        UnitKind::Spearman,
        hex(5, 4).neighbor(0).neighbor(0),
    );
    goto(&mut f.s, cutter, sup_at);
    (f, cutter)
}

#[test]
fn only_a_cut_in_the_assault_round_prevents_delayed_relief() {
    for cutter_start in [8, 7] {
        let (mut f, cutter) = cut_off(1);
        f.s.units.get_mut(&f.attackers[0]).unwrap().pos = hex(3, 4);
        f.s.units.get_mut(&cutter).unwrap().pos = hex(cutter_start, 4);
        let friend = f.supporters[0];
        let (next, events) = resolve_units(&f.s, &no_orders());
        assert!(next.units[&friend].hp < 100);
        assert!(damage_taken(&events, cutter) > 0);
        if cutter_start == 8 {
            assert_eq!(next.cities[&f.city].owner, PlayerId(0));
            assert_eq!(blocked_reasons(&events, friend), [SUPPORT_CUT]);
        } else {
            assert_eq!(next.cities[&f.city].owner, PlayerId(1));
            assert_eq!(reinforced(&events), [(friend, f.city)]);
            assert!(blocked_reasons(&events, friend).is_empty());
        }
    }
}

#[test]
fn a_cut_off_supporter_does_not_block_the_capture() {
    let (f, _) = cut_off(1);
    let (next, events) = resolve_units(&f.s, &no_orders());
    no_contest(&events);
    assert!(!next.units.contains_key(&f.garrison));
    assert_eq!(next.cities[&f.city].owner, PlayerId(0), "{events:#?}");
    assert_eq!(next.units[&f.attackers[0]].pos, hex(5, 4));
    assert_eq!(
        blocked_reasons(&events, f.supporters[0]),
        vec![SUPPORT_CUT.to_string()]
    );
}

#[test]
fn without_the_cut_the_same_supporter_holds_the_city() {
    let (mut f, cutter) = cut_off(1);
    f.s.units.get_mut(&cutter).unwrap().goto = None;
    let (next, events) = resolve_units(&f.s, &no_orders());
    assert_eq!(next.cities[&f.city].owner, PlayerId(1));
    assert_eq!(reinforced(&events), vec![(f.supporters[0], f.city)]);
}

#[test]
fn rival_captors_settle_by_force_past_a_cut_off_supporter() {
    let mut s = game(&[0, 1, 2]);
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
    s.units.get_mut(&garrison).unwrap().hp = 4;
    let supporter = unit(&mut s, 1, UnitKind::Spearman, at.neighbor(0));
    goto(&mut s, supporter, at);
    let cutter = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(0).neighbor(0));
    goto(&mut s, cutter, at.neighbor(0));
    let strong = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(3));
    goto(&mut s, strong, at);
    let weak = unit(&mut s, 2, UnitKind::Spearman, at.neighbor(4));
    s.units.get_mut(&weak).unwrap().hp = 60;
    goto(&mut s, weak, at);
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert_eq!(next.cities[&c].owner, PlayerId(0), "{events:#?}");
    assert_eq!(next.units[&strong].pos, at);
    assert!(blocked_reasons(&events, weak)[0].contains(" took the city with force "));
    assert_eq!(
        blocked_reasons(&events, supporter),
        vec![SUPPORT_CUT.to_string()]
    );
}

#[test]
fn a_cut_off_supporter_does_not_block_a_garrison_that_holds() {
    let (mut f, _) = cut_off(1);
    f.s.units.get_mut(&f.garrison).unwrap().hp = 100;
    let (next, events) = resolve_units(&f.s, &no_orders());
    assert_eq!(next.cities[&f.city].owner, PlayerId(1));
    assert_eq!(next.units[&f.garrison].pos, hex(5, 4));
    city_not_reported_fallen(&events);
}

/// No unit is told that the city fell, that the attack kept it out, or ("blocked by") that
/// nobody attacked the city.
fn city_not_reported_fallen(events: &[Event]) {
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::MoveBlocked { reason, .. }
            if reason == SUPPORT_CUT || reason.contains("took the city") || reason.contains("draw for the city")
            || reason.starts_with(FRIEND_BLOCK_PREFIX))),
        "{events:#?}"
    );
}

fn assert_one_unit_per_tile(s: &GameState) {
    let mut seen = std::collections::BTreeSet::new();
    for u in s.units.values().filter(|u| is_military(u.kind)) {
        assert!(seen.insert(u.pos), "two military units at {:?}", u.pos);
    }
}

/// A fallen city of P1's with a 4-HP garrison, and P1's Spearman beside it ordered in while P0
/// attacks it where it stands. Nobody assaults the city yet.
fn cut_in(teams: &[u8]) -> (GameState, CityId, UnitId, UnitId) {
    let mut s = game(teams);
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
    s.units.get_mut(&garrison).unwrap().hp = 4;
    let supporter = send_in(&mut s, 1, UnitKind::Spearman, 0);
    let cutter = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(0).neighbor(0));
    goto(&mut s, cutter, at.neighbor(0));
    (s, c, garrison, supporter)
}

fn send_in(s: &mut GameState, owner: u8, kind: UnitKind, dir: usize) -> UnitId {
    let u = unit(s, owner, kind, hex(5, 4).neighbor(dir));
    goto(s, u, hex(5, 4));
    u
}

#[test]
fn a_cut_off_supporter_never_stacks_on_the_one_that_backfills() {
    // The attacker kills the garrison and dies to the reply; one supporter takes the city, and
    // the other, attacked where it stands, stays out.
    let (mut s, c, garrison, cut) = cut_in(&[0, 1]);
    let backfill = send_in(&mut s, 1, UnitKind::Spearman, 1);
    let attacker = send_in(&mut s, 0, UnitKind::Spearman, 3);
    s.units.get_mut(&attacker).unwrap().hp = 5;
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&garrison), "{events:#?}");
    assert!(!next.units.contains_key(&attacker));
    assert_eq!(next.units[&backfill].pos, hex(5, 4));
    assert_ne!(next.units[&cut].pos, hex(5, 4));
    assert_one_unit_per_tile(&next);
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert_eq!(blocked_reasons(&events, cut), vec![SUPPORT_CUT.to_string()]);
}

#[test]
fn an_own_archer_never_stacks_on_the_supporter_that_backfills() {
    let (mut s, _, _, _) = cut_in(&[0, 1]);
    let backfill = send_in(&mut s, 1, UnitKind::Spearman, 1);
    let archer = send_in(&mut s, 1, UnitKind::Archer, 2);
    let attacker = send_in(&mut s, 0, UnitKind::Spearman, 3);
    s.units.get_mut(&attacker).unwrap().hp = 5;
    let (next, _) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&backfill].pos, hex(5, 4));
    assert_ne!(next.units[&archer].pos, hex(5, 4));
    assert_one_unit_per_tile(&next);
}

#[test]
fn rivals_are_not_told_the_city_fell_while_its_garrison_holds() {
    let (mut s, c, garrison, _) = cut_in(&[0, 1, 2]);
    s.units.get_mut(&garrison).unwrap().hp = 100;
    send_in(&mut s, 0, UnitKind::Spearman, 3);
    send_in(&mut s, 2, UnitKind::Spearman, 4);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert_eq!(next.units[&garrison].pos, hex(5, 4));
    city_not_reported_fallen(&events);
}

#[test]
fn one_empire_cuts_the_supporter_and_another_takes_the_city() {
    // Munich T58 (#4604), with the two attackers at War and at Peace with each other.
    for peace in [false, true] {
        let (mut s, c, garrison, cut) = cut_in(&[0, 1, 2]);
        if peace {
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                if [r.a, r.b].contains(&TeamId(0)) && [r.a, r.b].contains(&TeamId(2)) {
                    r.state = crate::diplomacy::RelationState::Peace;
                }
            }
        }
        let captor = send_in(&mut s, 2, UnitKind::Horseman, 3);
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&garrison));
        assert_eq!(next.cities[&c].owner, PlayerId(2), "{events:#?}");
        assert_eq!(next.units[&captor].pos, hex(5, 4));
        assert_eq!(blocked_reasons(&events, cut), vec![SUPPORT_CUT.to_string()]);
    }
}

#[test]
fn several_cut_off_supporters_do_not_block_the_capture() {
    let (mut s, c, _, first) = cut_in(&[0, 1]);
    let second = send_in(&mut s, 1, UnitKind::Spearman, 1);
    let at = s.units[&second].pos;
    let cutter = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(1));
    goto(&mut s, cutter, at);
    send_in(&mut s, 0, UnitKind::Spearman, 3);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.cities[&c].owner, PlayerId(0));
    for u in [first, second] {
        assert_eq!(blocked_reasons(&events, u), vec![SUPPORT_CUT.to_string()]);
    }
}

#[test]
fn a_departing_garrison_with_a_cut_off_supporter_gives_up_the_city_only_if_it_gets_out() {
    let exit = hex(5, 4).neighbor(5);
    for blocked in [false, true] {
        let (mut s, c, garrison, cut) = cut_in(&[0, 1]);
        s.units.get_mut(&garrison).unwrap().hp = 100;
        goto(&mut s, garrison, exit);
        if blocked {
            let rival = unit(&mut s, 0, UnitKind::Spearman, exit.neighbor(5));
            goto(&mut s, rival, exit);
        }
        send_in(&mut s, 0, UnitKind::Spearman, 3);
        let (next, events) = resolve_units(&s, &no_orders());
        assert_one_unit_per_tile(&next);
        if blocked {
            assert_eq!(next.units[&garrison].pos, hex(5, 4), "{events:#?}");
            assert_eq!(next.cities[&c].owner, PlayerId(1));
            city_not_reported_fallen(&events);
        } else {
            assert_eq!(next.units[&garrison].pos, exit, "{events:#?}");
            assert_eq!(next.cities[&c].owner, PlayerId(0));
            assert_eq!(blocked_reasons(&events, cut), vec![SUPPORT_CUT.to_string()]);
        }
    }
}

#[test]
fn an_attacked_unit_entering_an_empty_city_still_meets_the_enemy_there() {
    let (mut s, _, garrison, entrant) = cut_in(&[0, 1]);
    s.units.remove(&garrison);
    send_in(&mut s, 0, UnitKind::Spearman, 3);
    let (_, events) = resolve_units(&s, &no_orders());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Battle { meeting: true, .. })),
        "{events:#?}"
    );
    assert!(!blocked_reasons(&events, entrant).contains(&SUPPORT_CUT.to_string()));
}

#[test]
fn a_teammates_unit_is_no_supporter_and_still_contests() {
    let mut s = game(&[0, 1, 1]);
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 1, UnitKind::Spearman, at);
    s.units.get_mut(&garrison).unwrap().hp = 4;
    let friend = send_in(&mut s, 2, UnitKind::Spearman, 0);
    let cutter = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(0).neighbor(0));
    goto(&mut s, cutter, at.neighbor(0));
    send_in(&mut s, 0, UnitKind::Spearman, 3);
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert_eq!(
        blocked_reasons(&events, friend),
        vec!["contested by an enemy".to_string()]
    );
}

#[test]
fn a_ranged_attacker_never_captures_past_a_cut_off_supporter() {
    let (mut s, c, _, _) = cut_in(&[0, 1]);
    send_in(&mut s, 0, UnitKind::Archer, 3);
    let (next, _) = resolve_units(&s, &no_orders());
    assert_eq!(next.cities[&c].owner, PlayerId(1));
}

#[test]
fn a_celtic_captor_sacks_the_city_past_a_cut_off_supporter() {
    let (mut s, c, _, _) = cut_in(&[0, 1]);
    s.player_mut(PlayerId(0)).faction = Faction::Celts;
    s.cities.get_mut(&c).unwrap().is_capital = false;
    s.cities.get_mut(&c).unwrap().original_capital = false;
    send_in(&mut s, 0, UnitKind::Spearman, 3);
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.cities.contains_key(&c), "{events:#?}");
}

#[test]
fn barbarians_burn_a_city_and_loot_a_capital_past_a_cut_off_supporter() {
    for capital in [false, true] {
        let (mut s, c, garrison, cut) = cut_in(&[0, 1]);
        s.cities.get_mut(&c).unwrap().is_capital = capital;
        s.cities.get_mut(&c).unwrap().original_capital = capital;
        let raider = crate::game::spawn_unit(
            &mut s,
            PlayerId::BARBARIAN,
            UnitKind::Spearman,
            hex(5, 4).neighbor(3),
        );
        goto(&mut s, raider, hex(5, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&garrison), "{events:#?}");
        assert_eq!(next.cities.contains_key(&c), capital, "{events:#?}");
        assert_eq!(blocked_reasons(&events, cut), vec![SUPPORT_CUT.to_string()]);
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityLooted { city, .. } if *city == c)),
            capital,
            "{events:#?}"
        );
    }
}

#[test]
fn a_garrison_that_survives_its_parting_hit_hands_the_city_to_the_relief_unharmed() {
    let Bukhara {
        mut s,
        city,
        keshig,
        relief,
        attackers,
    } = bukhara();
    s.units.get_mut(&keshig).unwrap().hp = 100;
    for a in &attackers[1..] {
        s.units.get_mut(a).unwrap().goto = None;
    }
    let (next, events) = resolve_units(&s, &no_orders());
    no_contest(&events);
    assert!(next.units[&keshig].hp < 100, "parting hit (G21)");
    assert_eq!(next.units[&keshig].pos, hex(5, 4).neighbor(0));
    assert_eq!(next.units[&relief].pos, hex(5, 4));
    assert_eq!(next.units[&relief].hp, 100, "nothing was left over for it");
    assert_eq!(reinforced(&events), vec![(relief, city)]);
    assert_eq!(next.cities[&city].owner, PlayerId(1));
    assert_eq!(
        blocked_reasons(&events, attackers[0]),
        vec![CITY_REINFORCED.to_string()]
    );
}

// The designer's worked example (2026-11-15): a walled Industrial city with a Rifleman garrison,
// three enemy Riflemen assaulting it in melee, three friendly Riflemen beside it on the far side
// ordered in every turn. Average rolls; run turn by turn until the city falls or the attack is
// spent.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Variant {
    NoSupport,
    Supported,
    /// Three more enemy Riflemen each attack one supporter where it stands.
    SupportCut,
}

struct Example {
    rows: Vec<String>,
    /// (turn, captured) at the end.
    end: (u32, bool),
}

fn rifleman_example(variant: Variant) -> Example {
    let mut s = game(&[0, 1]);
    for p in [0, 1] {
        know_eras_before(&mut s, PlayerId(p), 4);
    }
    let at = hex(5, 4);
    let c = walled_city(&mut s, 1, at, 5);
    let garrison = unit(&mut s, 1, UnitKind::Rifleman, at);
    s.units.get_mut(&garrison).unwrap().fortify = 0;
    let supporters: Vec<UnitId> = if variant == Variant::NoSupport {
        Vec::new()
    } else {
        [0, 1, 2]
            .map(|d| unit(&mut s, 1, UnitKind::Rifleman, at.neighbor(d)))
            .to_vec()
    };
    let attackers: Vec<UnitId> = [3, 4, 5]
        .map(|d| unit(&mut s, 0, UnitKind::Rifleman, at.neighbor(d)))
        .to_vec();
    let cutters: Vec<(UnitId, UnitId)> = if variant == Variant::SupportCut {
        supporters
            .iter()
            .enumerate()
            .map(|(d, sup)| {
                let h = at.neighbor(d).neighbor(d);
                (unit(&mut s, 0, UnitKind::Rifleman, h), *sup)
            })
            .collect()
    } else {
        Vec::new()
    };
    let hp = |s: &GameState, u: UnitId| s.units.get(&u).map_or(0, |u| u.hp);
    let mut rows = vec!["turn | city HP | garrison | supporters | attackers | owner".to_string()];
    let row = |s: &GameState, turn: u32| {
        let g = s
            .units
            .values()
            .find(|u| u.pos == at && u.owner == PlayerId(1))
            .map_or("-".to_string(), |u| format!("#{} {}", u.id.0, u.hp));
        let sup: Vec<String> = supporters
            .iter()
            .map(|u| match s.units.get(u) {
                Some(x) if x.pos == at => format!("#{} in city", u.0),
                Some(x) => format!("#{} {}", u.0, x.hp),
                None => format!("#{} dead", u.0),
            })
            .collect();
        let att: Vec<String> = attackers
            .iter()
            .chain(cutters.iter().map(|(u, _)| u))
            .map(|u| format!("{}", hp(s, *u)))
            .collect();
        format!(
            "{turn:>4} | {:>7} | {:>8} | {} | {} | P{}",
            s.cities[&c].hp,
            g,
            sup.join(", "),
            att.join(", "),
            s.cities[&c].owner.0
        )
    };
    rows.push(row(&s, 0));
    let mut end = (0, false);
    for turn in 1..=12 {
        for a in &attackers {
            if s.units.contains_key(a) {
                goto(&mut s, *a, at);
            }
        }
        for (cut, sup) in &cutters {
            if s.units.contains_key(cut) {
                let to = s
                    .units
                    .get(sup)
                    .filter(|u| u.pos != at)
                    .map_or(at, |u| u.pos);
                goto(&mut s, *cut, to);
            }
        }
        for u in &supporters {
            if s.units.get(u).is_some_and(|x| x.pos != at) {
                goto(&mut s, *u, at);
            }
        }
        s = resolve_units(&s, &no_orders()).0;
        rows.push(row(&s, turn));
        let captured = s.cities[&c].owner == PlayerId(0);
        let spent = attackers
            .iter()
            .chain(cutters.iter().map(|(u, _)| u))
            .all(|u| !s.units.contains_key(u));
        end = (turn, captured);
        if captured || spent {
            break;
        }
    }
    Example { rows, end }
}

#[test]
fn rifleman_worked_example_prints_turn_by_turn() {
    // Run with --nocapture for the table. Alone the garrison falls on turn 3; with three
    // supporters the city holds and the three attackers are spent by turn 4 (Rules 122's
    // automatic +20 HP level-up heal keeps two attackers alive at 5-8 HP through turn 3);
    // with every supporter pinned by its own attacker the city falls on turn 3, as if it had no
    // support (#4604; before, the pinned units blocked the capture until turn 4). (Breakable
    // Walls, rules 62: the Walls bar must be broken first, one turn more than half-damage Walls.)
    let mut ends = Vec::new();
    for v in [Variant::NoSupport, Variant::Supported, Variant::SupportCut] {
        let e = rifleman_example(v);
        println!("{v:?}: ends turn {} captured {}", e.end.0, e.end.1);
        for r in &e.rows {
            println!("  {r}");
        }
        ends.push(e.end);
    }
    assert_eq!(ends, vec![(3, true), (4, false), (3, true)]);
}

// =============================================================================
// #5148: Battle events report supporter sharing and supporter counterattack reply
// =============================================================================

fn battle_for(events: &[Event], attacker: UnitId) -> &Event {
    events
        .iter()
        .find(|e| matches!(e, Event::Battle { attacker: a, .. } if a.unit() == Some(attacker)))
        .unwrap_or_else(|| panic!("no Battle for attacker {attacker:?} in {events:#?}"))
}

fn battle_fields(e: &Event) -> (i32, i32, u32, i32, i32) {
    match e {
        Event::Battle {
            damage_to_defender,
            damage_to_attacker,
            support_shared,
            support_reply,
            garrison_loss,
            ..
        } => (
            *damage_to_defender,
            *damage_to_attacker,
            *support_shared,
            *support_reply,
            *garrison_loss,
        ),
        other => panic!("expected Battle, got {other:?}"),
    }
}

#[test]
fn battle_event_reports_one_supporter_sharing_and_replying() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let _g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    let ev = battle_for(&events, atk);
    let (_, to_atk, shared, reply, garrison_loss) = battle_fields(ev);
    assert_eq!(shared, 1, "one supporter shared the damage");
    assert!(
        reply > 0 && reply < to_atk,
        "reply={reply}, to_atk={to_atk}"
    );
    assert_eq!(
        garrison_loss, 0,
        "garrison was the direct target so garrison_loss stays 0"
    );
    let json = serde_json::to_value(ev).unwrap();
    assert_eq!(json["support_shared"], 1);
    assert_eq!(json["support_reply"], reply);
    assert!(json.get("garrison_loss").is_none());
}

#[test]
fn battle_event_reports_two_supporters_sharing_and_both_replies() {
    let mut s_one = game(&[0, 1]);
    let c1 = city(&mut s_one, 1, hex(5, 4), 3);
    s_one.cities.get_mut(&c1).unwrap().hp = 0;
    unit(&mut s_one, 1, UnitKind::Spearman, hex(5, 4));
    let sup1 = unit(&mut s_one, 1, UnitKind::Spearman, hex(6, 4));
    let atk1 = unit(&mut s_one, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s_one, atk1, hex(5, 4));
    goto(&mut s_one, sup1, hex(5, 4));
    let (_, ev1) = resolve_units(&s_one, &no_orders());
    let (_, _, _, reply1, _) = battle_fields(battle_for(&ev1, atk1));

    let mut s_two = game(&[0, 1]);
    let c2 = city(&mut s_two, 1, hex(5, 4), 3);
    s_two.cities.get_mut(&c2).unwrap().hp = 0;
    unit(&mut s_two, 1, UnitKind::Spearman, hex(5, 4));
    let sup_a = unit(&mut s_two, 1, UnitKind::Spearman, hex(6, 4));
    let sup_b = unit(&mut s_two, 1, UnitKind::Spearman, hex(5, 5));
    let atk2 = unit(&mut s_two, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s_two, atk2, hex(5, 4));
    goto(&mut s_two, sup_a, hex(5, 4));
    goto(&mut s_two, sup_b, hex(5, 4));
    let (_, ev2) = resolve_units(&s_two, &no_orders());
    let (_, to_atk2, shared2, reply2, _) = battle_fields(battle_for(&ev2, atk2));
    assert_eq!(shared2, 2);
    assert_eq!(
        reply2,
        reply1 * 2,
        "two identical supporters double the support reply"
    );
    assert!(reply2 < to_atk2);
}

#[test]
fn battle_event_splits_support_reply_across_two_attackers() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let a1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let a2 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
    goto(&mut s, a1, hex(5, 4));
    goto(&mut s, a2, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    let (_, to_a1, shared1, reply1, _) = battle_fields(battle_for(&events, a1));
    let (_, to_a2, shared2, reply2, _) = battle_fields(battle_for(&events, a2));
    assert_eq!(shared1, 1);
    assert_eq!(shared2, 1);
    assert!(reply1 > 0 && reply1 <= to_a1);
    assert!(reply2 > 0 && reply2 <= to_a2);
    assert!(
        (reply1 - reply2).abs() <= 1,
        "support_reply splits evenly: {reply1} vs {reply2}"
    );
    // Compare total support_reply against single-attacker case (same defender strength).
    let mut solo = game(&[0, 1]);
    let cs = city(&mut solo, 1, hex(5, 4), 3);
    solo.cities.get_mut(&cs).unwrap().hp = 0;
    unit(&mut solo, 1, UnitKind::Spearman, hex(5, 4));
    let ss = unit(&mut solo, 1, UnitKind::Spearman, hex(6, 4));
    let asolo = unit(&mut solo, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut solo, asolo, hex(5, 4));
    goto(&mut solo, ss, hex(5, 4));
    let (_, ev_solo) = resolve_units(&solo, &no_orders());
    let (_, _, _, solo_reply, _) = battle_fields(battle_for(&ev_solo, asolo));
    assert_eq!(reply1 + reply2, solo_reply);
}

#[test]
fn battle_event_reports_support_reply_without_sharing_when_city_hp_absorbs_hit() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 200;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    let ev = battle_for(&events, atk);
    let (_, to_atk, shared, reply, garrison_loss) = battle_fields(ev);
    assert_eq!(shared, 0, "city HP absorbed the whole hit");
    assert!(reply > 0 && reply < to_atk, "supporter still fought back");
    assert_eq!(garrison_loss, 0);
    let json = serde_json::to_value(ev).unwrap();
    assert!(json.get("support_shared").is_none());
    assert_eq!(json["support_reply"], reply);
}

#[test]
fn battle_event_reports_sharing_without_reply_when_supporter_already_fought_back() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    // Round 1: a1 hits the city (sup replies in round 1). Round 2: a2 arrives from 2 tiles away
    // (Horseman with 2 moves) and hits the city; sup still shares damage but cannot reply again.
    let a1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let a2 = unit(&mut s, 0, UnitKind::Horseman, hex(3, 4));
    goto(&mut s, a1, hex(5, 4));
    goto(&mut s, a2, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    let ev1 = battle_for(&events, a1);
    let ev2 = battle_for(&events, a2);
    let (_, _, shared1, reply1, _) = battle_fields(ev1);
    let (_, to_a2, shared2, reply2, _) = battle_fields(ev2);
    assert_eq!(shared1, 1);
    assert!(reply1 > 0);
    assert_eq!(shared2, 1, "supporter still shares damage in round 2");
    assert_eq!(reply2, 0, "supporter already spent its reply in round 1");
    assert_eq!(to_a2, 0, "garrison also spent its reply in round 1");
    let json2 = serde_json::to_value(ev2).unwrap();
    assert_eq!(json2["support_shared"], 1);
    assert!(json2.get("support_reply").is_none());
}

#[test]
fn battle_event_counts_dying_supporter_on_lethal_hit_only() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    s.units.get_mut(&sup).unwrap().hp = 1;
    let a1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let a2 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
    goto(&mut s, a1, hex(5, 4));
    goto(&mut s, a2, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&sup), "supporter died on hit 1");
    let (_, _, shared1, reply1, _) = battle_fields(battle_for(&events, a1));
    let (_, _, shared2, reply2, _) = battle_fields(battle_for(&events, a2));
    assert_eq!(shared1, 1, "supporter shared hit 1 before dying");
    assert_eq!(shared2, 0, "dead supporter cannot share hit 2");
    assert!(
        reply1 > 0 && reply2 > 0,
        "pooled reply still split across both attackers"
    );
}

#[test]
fn battle_event_reports_supporter_bought_this_turn() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(10, 8), 3);
    city(&mut s, 1, hex(1, 8), 3);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 0;
    s.player_mut(PlayerId(1)).gold = 1_000;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let mut o = orders(
        0,
        vec![Order::MoveUnit {
            unit: atk,
            to: hex(5, 4),
        }],
    );
    o.insert(
        PlayerId(1),
        vec![Order::BuyItem {
            city: c,
            item: crate::types::ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        }],
    );
    let (_, events) = resolve_turn(&s, &o);
    let (_, to_atk, shared, reply, _) = battle_fields(battle_for(&events, atk));
    assert_eq!(shared, 1, "bought standby unit shared the hit");
    assert!(reply > 0 && reply < to_atk, "bought standby unit replied");
}

#[test]
fn battle_event_omits_support_and_garrison_fields_when_zero() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    s.cities.get_mut(&c).unwrap().hp = 200;
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    let ev = battle_for(&events, atk);
    let (_, _, shared, reply, garrison_loss) = battle_fields(ev);
    assert_eq!((shared, reply, garrison_loss), (0, 0, 0));
    let json = serde_json::to_value(ev).unwrap();
    assert!(json.get("support_shared").is_none());
    assert!(json.get("support_reply").is_none());
    assert!(json.get("garrison_loss").is_none());
}

// =============================================================================
// #5155: Battle events report garrison_loss for hits on a city
// =============================================================================

#[test]
fn garrison_loss_records_second_of_two_hits_emptying_city() {
    // Turn 10 pattern: Scout hits city without emptying it; second attacker empties city and
    // carries damage onto the garrison.
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 3);
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(4, 4));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
    // Measure Scout's exact hit on this city so hit 1 leaves city HP > 0 and hit 2 empties it.
    let f_scout = battle::plan_fight(&s, scout, battle::Target::City(c), battle::FightKind::Melee);
    let f_spear = battle::plan_fight(&s, spear, battle::Target::City(c), battle::FightKind::Melee);
    let start_hp = f_scout.damage_to_defender + (f_spear.damage_to_defender / 2).max(1);
    s.cities.get_mut(&c).unwrap().hp = start_hp;
    goto(&mut s, scout, hex(5, 4));
    goto(&mut s, spear, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.cities[&c].hp, 0);
    let actual_loss = 100 - next.units[&g].hp;
    assert!(actual_loss > 0, "garrison must have taken overflow");
    let (_, _, _, _, loss1) = battle_fields(battle_for(&events, scout));
    let (_, _, _, _, loss2) = battle_fields(battle_for(&events, spear));
    assert_eq!(loss1, 0, "first hit did not empty the city");
    assert_eq!(loss2, actual_loss, "second hit records exact garrison loss");
    assert!(
        serde_json::to_value(battle_for(&events, scout))
            .unwrap()
            .get("garrison_loss")
            .is_none()
    );
    assert_eq!(
        serde_json::to_value(battle_for(&events, spear)).unwrap()["garrison_loss"],
        actual_loss
    );
}

#[test]
fn garrison_loss_caps_at_remaining_garrison_hp_on_overkill() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let g = unit(&mut s, 1, UnitKind::Scout, hex(5, 4));
    s.units.get_mut(&g).unwrap().hp = 5;
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(!next.units.contains_key(&g), "overkill killed garrison");
    let (_, _, _, _, loss) = battle_fields(battle_for(&events, atk));
    assert_eq!(loss, 5, "capped at the 5 HP the garrison actually had");
}

#[test]
fn garrison_loss_across_two_hits_never_sums_past_garrison_hp() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&c).unwrap().hp = 5;
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let a1 = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    let a2 = unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
    // Give the garrison enough HP to survive hit 1, then die with overkill on hit 2.
    s.units.get_mut(&g).unwrap().hp = 45;
    goto(&mut s, a1, hex(5, 4));
    goto(&mut s, a2, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(
        !next.units.contains_key(&g),
        "two hits killed the 45-HP garrison"
    );
    let (_, _, _, _, loss1) = battle_fields(battle_for(&events, a1));
    let (_, _, _, _, loss2) = battle_fields(battle_for(&events, a2));
    assert!(
        loss1 > 0 && loss2 > 0,
        "both hits reached the garrison: {loss1}, {loss2}"
    );
    assert_eq!(loss1 + loss2, 45, "losses sum to exact HP lost");
}

#[test]
fn garrison_loss_is_zero_for_empty_city_walls_stop_and_leaving_garrison() {
    // 1. Empty city
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    let (_, events) = resolve_units(&s, &no_orders());
    assert_eq!(battle_fields(battle_for(&events, atk)).4, 0);

    // 2. Hit stopped by Walls
    let mut s = game(&[0, 1]);
    let c = walled_city(&mut s, 1, hex(5, 4), 2);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&g].hp, 100, "Walls stopped the hit");
    assert_eq!(battle_fields(battle_for(&events, atk)).4, 0);

    // 3. Garrison leaving a city with HP
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, g, hex(6, 4));
    goto(&mut s, atk, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&g].hp, 100, "leaving garrison escaped unharmed");
    assert_eq!(battle_fields(battle_for(&events, atk)).4, 0);
}

#[test]
fn garrison_loss_excludes_supporter_damage() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let sup = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
    let atk = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
    goto(&mut s, atk, hex(5, 4));
    goto(&mut s, sup, hex(5, 4));
    let (next, events) = resolve_units(&s, &no_orders());
    let g_lost = 100 - next.units[&g].hp;
    let sup_lost = 100 - next.units[&sup].hp;
    assert!(g_lost > 0 && sup_lost > 0);
    let (_, _, shared, reply, garrison_loss) = battle_fields(battle_for(&events, atk));
    assert_eq!(
        garrison_loss, g_lost,
        "only the garrison's share, never the supporter's"
    );
    assert_eq!(shared, 1);
    assert!(reply > 0);
}

#[test]
fn garrison_loss_excludes_city_shot_hitting_same_garrison_in_same_volley() {
    let mut s = game(&[0, 1]);
    // P0's walled city is 2 tiles from P1's city, so its automatic CityShot hits P1's garrison
    // in the same ranged volley where P0's Archer empties P1's city and overflows to the garrison.
    let shooter_city = walled_city(&mut s, 0, hex(3, 4), 3);
    let target_city = city(&mut s, 1, hex(5, 4), 1);
    s.cities.get_mut(&target_city).unwrap().hp = 5;
    let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(4, 4));
    let o = orders(
        0,
        vec![Order::RangedAttack {
            unit: archer,
            target: hex(5, 4),
        }],
    );
    let (next, events) = resolve_turn(&s, &o);
    let city_shot = events
        .iter()
        .find(|e| matches!(e, Event::Battle { attacker: crate::events::Attacker::City { city }, .. } if *city == shooter_city))
        .expect("walled city fired at the garrison in the same volley");
    let (shot_dmg, _, _, _, shot_garrison_loss) = battle_fields(city_shot);
    assert!(shot_dmg > 0);
    assert_eq!(
        shot_garrison_loss, 0,
        "direct hit on garrison has no garrison_loss"
    );
    let (_, _, _, _, archer_garrison_loss) = battle_fields(battle_for(&events, archer));
    let total_lost = 100 - next.units[&g].hp;
    assert!(archer_garrison_loss > 0);
    assert_eq!(
        archer_garrison_loss + shot_dmg,
        total_lost,
        "archer's garrison_loss equals only its carried damage, not the city's shot"
    );
}
