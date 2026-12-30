//! Occupation lock (`rules::occupation`): the rules, one test each.
use super::battle::capture_city;
use super::*;
use crate::diplomacy::RelationState;
use crate::rules::test_support::*;
use crate::state::GameState;
use crate::types::{CityId, StandingOrder, Terrain};

const AT: (i32, i32) = (5, 5);

/// Player 0, with a city of its own, captures player 1's; a Spearman of player 0 holds it.
fn occupied() -> (GameState, CityId, UnitId) {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(AT.0, AT.1), 3);
    city(&mut s, 0, hex(1, 1), 3);
    capture_city(&mut s, c, PlayerId(0), &mut Vec::new());
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(AT.0, AT.1));
    (s, c, u)
}

fn step(u: UnitId) -> Vec<Order> {
    vec![Order::MoveUnit {
        unit: u,
        to: hex(AT.0 + 1, AT.1),
    }]
}

fn make_peace(s: &mut GameState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Peace;
    }
}

#[test]
fn a_move_out_is_refused_with_the_reason_and_the_unit_stays() {
    let (s, c, u) = occupied();
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
    let errors = validate_orders(&s, PlayerId(0), &step(u));
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Spearman is garrisoning City 1 and cannot leave until Peace with Switzerland"
    );
    let mut burning = s.clone();
    burning.cities.get_mut(&c).unwrap().razing = true;
    let refusal = &validate_orders(&burning, PlayerId(0), &step(u))[0].message;
    assert!(refusal.ends_with("until Peace with Switzerland, or until City 1 is destroyed"));
    let (next, _) = resolve_units(&s, &orders(0, step(u)));
    assert_eq!(next.units[&u].pos, hex(AT.0, AT.1));
    // A standing route is dropped too.
    let mut routed = s.clone();
    goto(&mut routed, u, hex(AT.0 + 2, AT.1));
    let (next, _) = resolve_units(&routed, &no_orders());
    assert_eq!(next.units[&u].pos, hex(AT.0, AT.1));
    assert_eq!(next.units[&u].goto, None);
}

#[test]
fn disband_is_refused_so_it_cannot_dodge_the_lock() {
    let (s, _, u) = occupied();
    let errors = validate_orders(&s, PlayerId(0), &[Order::DisbandUnit { unit: u }]);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("is garrisoning City 1"));
}

#[test]
fn fortify_and_heal_are_allowed_but_ranged_attack_and_autofire_are_refused() {
    let (mut s, _, spearman) = occupied();
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(AT.0, AT.1));
    s.units.get_mut(&spearman).unwrap().hp = 60;
    let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(AT.0 + 2, AT.1));
    let ok = |os: Vec<Order>| validate_orders(&s, PlayerId(0), &os).is_empty();
    assert!(ok(vec![Order::SkipUnit { unit: spearman }]));
    assert!(ok(vec![Order::SleepUnit {
        unit: spearman,
        until_healed: true
    }]));
    assert!(ok(vec![Order::MoveUnit {
        unit: spearman,
        to: hex(AT.0, AT.1)
    }]));

    // Ranged attack from an occupied city is refused at validation and resolution.
    let shot = vec![Order::RangedAttack {
        unit: archer,
        target: hex(AT.0 + 2, AT.1),
    }];
    let shot_errors = validate_orders(&s, PlayerId(0), &shot);
    assert_eq!(shot_errors.len(), 1, "{shot_errors:?}");
    assert_eq!(
        shot_errors[0].message,
        "Archer is garrisoning City 1: no shooting until Peace with Switzerland"
    );
    assert!(
        super::battle::ranged_target(&s, PlayerId(0), archer, hex(AT.0 + 2, AT.1), &mut None,)
            .is_err()
    );
    let (next, events) = resolve_units(&s, &orders(0, shot));
    assert_eq!(next.units[&enemy].hp, s.units[&enemy].hp, "{events:?}");
    assert_eq!(next.units[&archer].pos, hex(AT.0, AT.1));

    // SetAutoFire { enabled: true } is refused too.
    let autofire = vec![Order::SetAutoFire {
        unit: archer,
        enabled: true,
        target: None,
    }];
    let af_errors = validate_orders(&s, PlayerId(0), &autofire);
    assert_eq!(af_errors.len(), 1, "{af_errors:?}");
    assert_eq!(
        af_errors[0].message,
        "Archer is garrisoning City 1: no shooting until Peace with Switzerland"
    );
    let (next, _) = resolve_units(&s, &orders(0, autofire));
    assert_ne!(
        next.units[&archer].standing_order,
        Some(StandingOrder::AutoFire)
    );
}

#[test]
fn non_occupied_city_autofire_and_ranged_attack_still_work() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(AT.0, AT.1), 3);
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(AT.0, AT.1));
    let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(AT.0 + 2, AT.1));
    let autofire = vec![Order::SetAutoFire {
        unit: archer,
        enabled: true,
        target: None,
    }];
    assert!(validate_orders(&s, PlayerId(0), &autofire).is_empty());
    let (next, _) = resolve_units(&s, &orders(0, autofire));
    assert_eq!(
        next.units[&archer].standing_order,
        Some(StandingOrder::AutoFire)
    );
    let shot = vec![Order::RangedAttack {
        unit: archer,
        target: hex(AT.0 + 2, AT.1),
    }];
    assert!(validate_orders(&s, PlayerId(0), &shot).is_empty());
    let (next, events) = resolve_units(&s, &orders(0, shot));
    assert!(next.units[&enemy].hp < s.units[&enemy].hp, "{events:?}");
}

#[test]
fn peace_releases_the_unit() {
    let (mut s, _, u) = occupied();
    make_peace(&mut s);
    assert!(validate_orders(&s, PlayerId(0), &step(u)).is_empty());
    let (next, _) = resolve_units(&s, &orders(0, step(u)));
    assert_eq!(next.units[&u].pos, hex(AT.0 + 1, AT.1));
}

#[test]
fn elimination_of_the_civ_releases_the_unit() {
    let (mut s, _, u) = occupied();
    s.players[1].alive = false;
    assert!(validate_orders(&s, PlayerId(0), &step(u)).is_empty());
    let (next, _) = resolve_units(&s, &orders(0, step(u)));
    assert_eq!(next.units[&u].pos, hex(AT.0 + 1, AT.1));
}

#[test]
fn a_replacement_unit_that_moves_in_is_locked_too() {
    let (mut s, _, u) = occupied();
    s.units.remove(&u);
    let relief = unit(&mut s, 0, UnitKind::Spearman, hex(AT.0 - 1, AT.1));
    goto(&mut s, relief, hex(AT.0, AT.1));
    let (next, _) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&relief].pos, hex(AT.0, AT.1));
    let errors = validate_orders(&next, PlayerId(0), &step(relief));
    assert_eq!(errors.len(), 1, "{errors:?}");
}

#[test]
fn a_city_the_civ_retakes_carries_no_record() {
    let (mut s, c, _) = occupied();
    capture_city(&mut s, c, PlayerId(1), &mut Vec::new());
    assert_eq!(s.cities[&c].owner, PlayerId(1));
    assert_eq!(s.cities[&c].occupied_from, None);
    let again = unit(&mut s, 1, UnitKind::Spearman, hex(AT.0, AT.1));
    assert!(validate_orders(&s, PlayerId(1), &step(again)).is_empty());
}

#[test]
fn a_city_captured_onward_is_still_its_legal_owners() {
    let mut s = game(&[0, 1, 2]);
    let c = city(&mut s, 1, hex(AT.0, AT.1), 3);
    capture_city(&mut s, c, PlayerId(0), &mut Vec::new());
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
    capture_city(&mut s, c, PlayerId(2), &mut Vec::new());
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
    let u = unit(&mut s, 2, UnitKind::Spearman, hex(AT.0, AT.1));
    make_peace(&mut s);
    assert!(validate_orders(&s, PlayerId(2), &step(u)).is_empty());
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    assert_eq!(validate_orders(&s, PlayerId(2), &step(u)).len(), 1);
}

#[test]
fn the_views_warn_before_a_unit_enters_or_captures() {
    let (mut s, c, u) = occupied();
    let view = crate::view::player_view(&s, PlayerId(0));
    let mine = view.cities.iter().find(|v| v.id == c).unwrap();
    assert_eq!(mine.occupation_lock, Some(PlayerId(1)));
    let held = view.units.iter().find(|v| v.id == u).unwrap();
    assert_eq!(held.occupation_lock, Some(PlayerId(1)));
    // A rival city the viewer could capture would lock the capturer.
    let rival = city(&mut s, 1, hex(2, 2), 3);
    unit(&mut s, 0, UnitKind::Spearman, hex(2, 3));
    let view = crate::view::player_view(&s, PlayerId(0));
    let target = view.cities.iter().find(|v| v.id == rival).unwrap();
    assert_eq!(target.occupation_lock, Some(PlayerId(1)));
}

#[test]
fn rivals_who_see_a_held_unit_see_its_lock() {
    // Player 0 holds player 1's city; player 1 has a Spearman beside it, player 2 sees nothing.
    let mut s = game(&[0, 1, 2]);
    let c = city(&mut s, 1, hex(AT.0, AT.1), 3);
    capture_city(&mut s, c, PlayerId(0), &mut Vec::new());
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(AT.0, AT.1));
    unit(&mut s, 1, UnitKind::Spearman, hex(AT.0 + 1, AT.1));
    let lock_seen_by = |s: &GameState, p: u8| {
        crate::view::player_view(s, PlayerId(p))
            .units
            .iter()
            .find(|v| v.id == u)
            .map(|v| v.occupation_lock)
    };
    assert_eq!(lock_seen_by(&s, 1), Some(Some(PlayerId(1))));
    assert_eq!(lock_seen_by(&s, 2), None, "out of sight: not in the view");
    make_peace(&mut s);
    assert_eq!(lock_seen_by(&s, 1), Some(None), "Peace: no lock");
}

#[test]
fn the_same_seed_and_orders_give_the_same_state_hash() {
    let (s, _, u) = occupied();
    let (a, _) = resolve_units(&s, &orders(0, step(u)));
    let (b, _) = resolve_units(&s, &orders(0, step(u)));
    assert_eq!(a.hash(), b.hash());
}

fn building(s: &mut GameState, c: CityId) {
    let city = s.cities.get_mut(&c).unwrap();
    city.resistance = 0;
    city.producing = Some(crate::ProductionItem::Unit {
        unit: UnitKind::Spearman,
    });
    city.production_stored = 0;
    s.player_mut(PlayerId(0)).gold = 5000;
}

fn stored(s: &GameState, c: CityId) -> i32 {
    s.cities[&c].production_stored
}

fn tick(s: &mut GameState) {
    crate::rules::cities::process_cities(s, &mut Vec::new());
}

fn buy(c: CityId) -> Vec<Order> {
    vec![Order::BuyItem {
        city: c,
        item: crate::ProductionItem::Unit {
            unit: UnitKind::Spearman,
        },
    }]
}

#[test]
fn an_occupied_city_builds_nothing_and_pays_nothing() {
    let (mut s, c, _) = occupied();
    building(&mut s, c);
    let food = s.cities[&c].food_stored;
    tick(&mut s);
    assert_eq!(stored(&s, c), 0);
    assert_eq!(s.cities[&c].food_stored, food);
    let y = crate::economy::city_totals(&s, &s.cities[&c]);
    assert_eq!(y, crate::types::Yields::ZERO);
}

#[test]
fn a_frozen_city_refuses_purchases_with_the_reason() {
    let (mut s, c, _) = occupied();
    building(&mut s, c);
    let errors = validate_orders(&s, PlayerId(0), &buy(c));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Occupied: City 1 builds and buys nothing until Peace with Switzerland"
    );
    // Resolution refuses it too.
    let (next, _) = crate::resolve_turn(&s, &orders(0, buy(c)));
    assert!(next.cities[&c].bought.is_none());
    let view = crate::view::player_view(&s, PlayerId(0));
    assert_eq!(
        view.cities
            .iter()
            .find(|v| v.id == c)
            .unwrap()
            .occupation_lock,
        Some(PlayerId(1))
    );
}

#[test]
fn a_frozen_city_still_resisting_gives_the_occupied_reason_not_the_resistance_one() {
    let (mut s, c, _) = occupied();
    building(&mut s, c);
    s.cities.get_mut(&c).unwrap().resistance = 3;
    let errors = validate_orders(&s, PlayerId(0), &buy(c));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Occupied: City 1 builds and buys nothing until Peace with Switzerland"
    );
}

#[test]
fn a_city_kept_in_a_peace_or_left_by_a_fallen_empire_builds_and_buys() {
    for release in [0, 1] {
        let (mut s, c, _) = occupied();
        building(&mut s, c);
        if release == 0 {
            s.cities.get_mut(&c).unwrap().occupied_from = None;
        } else {
            s.players[1].alive = false;
            occupation::clear_released(&mut s);
        }
        tick(&mut s);
        assert!(stored(&s, c) > 0, "release {release}");
        assert!(
            validate_orders(&s, PlayerId(0), &buy(c)).is_empty(),
            "release {release}"
        );
    }
}

/// The relief chain meets the lock (rules 27): a relief unit that takes over an assaulted occupied
/// city as its garrison is locked there from then on, and the city keeps its record when it holds.
#[test]
fn a_relief_unit_that_becomes_the_garrison_of_an_occupied_city_is_locked() {
    let (mut s, c, garrison) = occupied();
    let at = hex(AT.0, AT.1);
    s.cities.get_mut(&c).unwrap().hp = 0;
    s.units.get_mut(&garrison).unwrap().hp = 4;
    let relief = unit(&mut s, 0, UnitKind::Phalangite, at.neighbor(1));
    goto(&mut s, relief, at);
    for dir in [3, 4, 5] {
        let a = unit(&mut s, 1, UnitKind::Phalangite, at.neighbor(dir));
        goto(&mut s, a, at);
    }
    let (next, events) = resolve_units(&s, &no_orders());
    assert!(
        events.iter().any(|e| matches!(e,
            Event::CityReinforced { unit, city, .. } if *unit == relief && *city == c)),
        "the relief takes over: {events:#?}"
    );
    assert_eq!(next.cities[&c].owner, PlayerId(0), "the city holds");
    assert_eq!(next.cities[&c].occupied_from, Some(PlayerId(1)));
    assert_eq!(next.units[&relief].pos, at);
    let errors = validate_orders(&next, PlayerId(0), &step(relief));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("is garrisoning City 1"));
}

#[test]
fn a_locked_garrison_is_never_a_relief_for_another_city() {
    let (mut s, _, locked) = occupied();
    let other = city(&mut s, 0, hex(AT.0 + 3, AT.1), 3);
    let a = unit(&mut s, 1, UnitKind::Phalangite, hex(AT.0 + 4, AT.1 + 1));
    goto(&mut s, a, hex(AT.0 + 3, AT.1));
    goto(&mut s, locked, hex(AT.0 + 3, AT.1));
    let (next, _) = resolve_units(&s, &no_orders());
    assert_eq!(next.units[&locked].pos, hex(AT.0, AT.1));
    assert_eq!(next.cities[&other].owner, PlayerId(0));
}

#[test]
fn a_locked_unit_is_held_by_the_turn_and_never_asks_for_orders() {
    let (mut s, _, spearman) = occupied();
    s.player_mut(PlayerId(0)).gold = 500;
    let archer = unit(&mut s, 0, UnitKind::CompositeArcher, hex(AT.0, AT.1));
    let autofire_archer = unit(&mut s, 0, UnitKind::Archer, hex(AT.0, AT.1));
    s.units.get_mut(&autofire_archer).unwrap().standing_order = Some(StandingOrder::AutoFire);
    let far = unit(&mut s, 0, UnitKind::Spearman, hex(AT.0 + 3, AT.1));
    for id in [spearman, archer, autofire_archer] {
        let u = s.units.get_mut(&id).unwrap();
        u.needs_orders = true;
        u.goto = Some(hex(AT.0 + 2, AT.1));
    }
    let (next, _) = resolve_turn(&s, &BTreeMap::new());
    let held = &next.units[&spearman];
    assert_eq!(held.standing_order, Some(StandingOrder::Sleep));
    assert_eq!((held.needs_orders, held.goto), (false, None));
    // Locked ranged units also fortify (Sleep) — never AutoFire — and any prior AutoFire is downgraded.
    assert_eq!(
        next.units[&archer].standing_order,
        Some(StandingOrder::Sleep)
    );
    assert!(!next.units[&archer].needs_orders);
    assert_eq!(
        next.units[&autofire_archer].standing_order,
        Some(StandingOrder::Sleep)
    );
    assert!(!next.units[&autofire_archer].needs_orders);
    // A unit outside the city is untouched.
    assert_eq!(next.units[&far].standing_order, None);
}

fn set_war(s: &mut GameState) {
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
}

#[test]
fn a_peace_that_keeps_nothing_sends_the_city_home_so_a_new_war_locks_nobody() {
    let (mut s, c, u) = occupied();
    make_peace(&mut s);
    let (mut s, _) = resolve_turn(&s, &BTreeMap::new());
    let home = &s.cities[&c];
    assert_eq!((home.owner, home.occupied_from), (PlayerId(1), None));
    set_war(&mut s);
    assert!(occupation::lock(&s, &s.units[&u]).is_none());
    assert_eq!(occupation::city_freeze(&s, &s.cities[&c]), None);
}

#[test]
fn a_record_at_war_is_kept_across_turns() {
    let (s, c, _) = occupied();
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
}

#[test]
fn the_civ_being_eliminated_clears_the_record() {
    let (mut s, c, u) = occupied();
    s.players[1].alive = false;
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.cities[&c].occupied_from, None);
    assert!(validate_orders(&s, PlayerId(0), &step(u)).is_empty());
}

#[test]
fn the_reasons_say_the_mongols() {
    let (mut s, c, u) = occupied();
    s.players[1].faction = crate::types::Faction::Mongols;
    let end = "until Peace with the Mongols";
    let (city, unit) = (&s.cities[&c], &s.units[&u]);
    assert!(occupation::city_refusal(&s, city).unwrap().ends_with(end));
    assert!(occupation::refusal(&s, unit).unwrap().ends_with(end));
    assert!(occupation::ranged_refusal(&s, unit).unwrap().ends_with(end));
}

#[test]
fn a_ranged_kill_returns_the_city_in_both_turn_paths() {
    for provinces in [false, true] {
        let mut s = game(&[0, 1]);
        s.setup.rule_experiments.provinces = provinces;
        let at = hex(5, 5);
        let id = city(&mut s, 1, at, 6);
        capture_city(&mut s, id, PlayerId(0), &mut vec![]);
        s.cities.get_mut(&id).unwrap().hp = 0;
        let guard = unit(&mut s, 0, UnitKind::Archer, at);
        s.units.get_mut(&guard).unwrap().hp = 1;
        let archer = unit(&mut s, 1, UnitKind::Archer, at.neighbor(2));
        assert!(occupation::lock(&s, &s.units[&guard]).is_some());
        let shots = orders(
            1,
            vec![Order::RangedAttack {
                unit: archer,
                target: at,
            }],
        );
        let (next, events) = resolve_turn(&s, &shots);
        let (tactical, battle) = resolve_tactical_turn(&s, &shots);
        for (after, log) in [(&next, &events), (&tactical, &battle)] {
            let c = &after.cities[&id];
            assert!(!after.units.contains_key(&guard));
            assert_eq!(c.owner, PlayerId(1), "{log:#?}");
            assert!(c.is_capital && !c.razing && c.occupied_from.is_none());
            assert_eq!((c.population, c.resistance), (s.cities[&id].population, 0));
            assert_eq!(after.map.get(at).unwrap().owner, Some(PlayerId(1)));
            assert_eq!(
                log.iter()
                    .filter(|e| matches!(e,Event::CityLiberated{city,..} if *city==id))
                    .count(),
                1
            );
            assert!(!log.iter().any(|e| matches!(e, Event::CityCaptured { .. })));
        }
        assert!(next.player(PlayerId(1)).alive);
        assert!(!next.player(PlayerId(0)).alive);
        assert!(next.history.chronicle.iter().any(|e| matches!(
            e,
            crate::history::Chronicle::Liberated {
                by: PlayerId(1),
                ..
            }
        )));
    }
}

#[test]
fn a_replacement_must_belong_to_the_occupier() {
    for relief_owner in [0, 2] {
        let mut s = game(&[0, 1, 0]);
        let at = hex(5, 5);
        let id = city(&mut s, 1, at, 4);
        capture_city(&mut s, id, PlayerId(0), &mut vec![]);
        s.cities.get_mut(&id).unwrap().hp = 0;
        let guard = unit(&mut s, 0, UnitKind::Spearman, at);
        s.units.get_mut(&guard).unwrap().hp = 1;
        let settler = unit(&mut s, 0, UnitKind::Settler, at);
        let relief = unit(&mut s, relief_owner, UnitKind::Scout, at.neighbor(0));
        let shooter = unit(&mut s, 1, UnitKind::Archer, at.neighbor(3));
        let mut os = orders(
            1,
            vec![Order::RangedAttack {
                unit: shooter,
                target: at,
            }],
        );
        os.insert(
            PlayerId(relief_owner),
            vec![Order::MoveUnit {
                unit: relief,
                to: at,
            }],
        );
        let (after, events) = resolve_tactical_turn(&s, &os);
        if relief_owner == 0 {
            assert!(
                occupation::lock(&after, &after.units[&relief]).is_some(),
                "{events:#?}"
            );
            assert_eq!(after.cities[&id].owner, PlayerId(0));
        } else {
            assert_eq!(after.cities[&id].owner, PlayerId(1), "{events:#?}");
            assert_ne!(after.units[&relief].pos, at);
            assert_ne!(after.units[&settler].pos, at);
        }
    }
}

#[test]
fn only_active_occupations_with_a_combat_death_return() {
    let (mut s, id, guard) = occupied();
    let mut events = vec![];
    battle::destroy_unit(&mut s, guard, &mut events);
    let mut lost = s.clone();
    lost.player_mut(PlayerId(1)).alive = false;
    occupation::return_unrelieved(&mut lost, &mut events);
    assert_eq!(lost.cities[&id].owner, PlayerId(0));
    let (empty, _) = resolve_tactical_turn(&s, &no_orders());
    assert_eq!(empty.cities[&id].owner, PlayerId(0));
    make_peace(&mut s);
    occupation::return_unrelieved(&mut s, &mut events);
    assert_eq!(s.cities[&id].owner, PlayerId(0));
}

#[test]
fn a_third_party_kills_the_new_captor_with_a_held_shot() {
    let mut s = game(&[0, 1, 2]);
    let at = hex(5, 5);
    let id = city(&mut s, 0, at, 8);
    capture_city(&mut s, id, PlayerId(1), &mut vec![]);
    s.cities.get_mut(&id).unwrap().hp = 0;
    let captor = unit(&mut s, 2, UnitKind::Spearman, at.neighbor(1));
    s.units.get_mut(&captor).unwrap().hp = 1;
    let shooter = unit(&mut s, 0, UnitKind::Archer, at.neighbor(4));
    let mut os = orders(
        0,
        vec![Order::RangedAttack {
            unit: shooter,
            target: at,
        }],
    );
    os.insert(
        PlayerId(2),
        vec![Order::MoveUnit {
            unit: captor,
            to: at,
        }],
    );
    let (next, events) = resolve_tactical_turn(&s, &os);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CityCaptured {
                to: PlayerId(2),
                ..
            }
        )),
        "{events:#?}"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CityLiberated {
                from: PlayerId(2),
                to: PlayerId(0),
                ..
            }
        )),
        "{events:#?}"
    );
    assert_eq!(next.cities[&id].owner, PlayerId(0));
    assert_eq!(next.cities[&id].occupied_from, None);
    assert_eq!(next.cities[&id].population, 4);
}

#[test]
fn the_hangar_is_lost_unless_the_planes_already_rebased() {
    let (mut s, id, guard) = occupied();
    let at = s.cities[&id].pos;
    s.cities.get_mut(&id).unwrap().hp = 0;
    let base = city(&mut s, 0, hex(1, 1), 2);
    air::base_new(&mut s, id, UnitKind::Bomber);
    air::base_new(&mut s, id, UnitKind::Bomber);
    let (escape, lost) = (s.aircraft[0].id, s.aircraft[1].id);
    s.units.get_mut(&guard).unwrap().hp = 1;
    let shooter = unit(&mut s, 1, UnitKind::Archer, at.neighbor(2));
    let mut os = orders(
        1,
        vec![Order::RangedAttack {
            unit: shooter,
            target: at,
        }],
    );
    os.insert(
        PlayerId(0),
        vec![Order::Rebase {
            plane: escape,
            to: base,
        }],
    );
    let (next, events) = resolve_tactical_turn(&s, &os);
    assert_eq!(next.cities[&id].owner, PlayerId(1), "{events:?}");
    assert_eq!(
        air::find(&next, escape).map(|a| a.city),
        Some(base),
        "{events:?}"
    );
    assert!(air::find(&next, lost).is_none());
}

#[test]
fn returns_resolve_in_city_order_and_preserve_the_surviving_city() {
    let (mut s, id, first) = occupied();
    let other = city(&mut s, 1, hex(9, 8), 4);
    capture_city(&mut s, other, PlayerId(0), &mut vec![]);
    let second = unit(&mut s, 0, UnitKind::Scout, hex(9, 8));
    let c = s.cities.get_mut(&id).unwrap();
    c.razing = true;
    c.hp = 8;
    c.walls_level = 2;
    c.walls_damage = 50;
    c.walls_breached_by = Some(PlayerId(0));
    let mut events = vec![];
    for u in [second, first] {
        battle::destroy_unit(&mut s, u, &mut events);
    }
    occupation::return_unrelieved(&mut s, &mut events);
    let returned: Vec<_> = events
        .iter()
        .filter_map(|e| {
            if let Event::CityLiberated { city, .. } = e {
                Some(*city)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(returned, vec![id, other]);
    let c = &s.cities[&id];
    assert_eq!((c.hp, c.walls_level, c.walls_damage), (8, 2, 50));
    assert!(!c.razing && c.walls_breached_by.is_none());
}

#[test]
fn the_forecast_shows_a_return_after_a_visible_garrison_dies() {
    use crate::forecast::{AttackMode, forecast_attack_mode};
    let mut s = game(&[0, 1, 2, 3]);
    let at = hex(5, 5);
    let id = city(&mut s, 1, at, 4);
    capture_city(&mut s, id, PlayerId(0), &mut vec![]);
    s.cities.get_mut(&id).unwrap().hp = 0;
    let guard = unit(&mut s, 0, UnitKind::Scout, at);
    s.units.get_mut(&guard).unwrap().hp = 1;
    let archer = unit(&mut s, 2, UnitKind::Archer, at.neighbor(0));
    let v = crate::player_view(&s, PlayerId(2));
    assert_eq!(
        v.cities.iter().find(|c| c.id == id).unwrap().occupied_from,
        Some(PlayerId(1))
    );
    let f = forecast_attack_mode(&v, archer, at, AttackMode::Ranged).unwrap();
    assert_eq!(f.liberated_to, Some(PlayerId(1)));
    let (next, events) = resolve_tactical_turn(
        &s,
        &orders(
            2,
            vec![Order::RangedAttack {
                unit: archer,
                target: at,
            }],
        ),
    );
    for p in [0, 1, 2, 3] {
        let log = crate::event_visibility::visible_events(
            &events,
            &crate::player_view(&s, PlayerId(p)),
            &crate::player_view(&next, PlayerId(p)),
        );
        assert_eq!(
            log.iter()
                .any(|e| matches!(e.as_event(), Some(Event::CityLiberated { .. }))),
            p != 3
        );
    }
}

#[test]
fn returning_a_city_does_not_reset_the_first_storm() {
    let mut s = game(&[0, 1]);
    let at = hex(5, 5);
    let id = city(&mut s, 1, at, 8);
    capture_city(&mut s, id, PlayerId(0), &mut vec![]);
    assert_eq!(s.cities[&id].population, 4);
    let guard = unit(&mut s, 0, UnitKind::Spearman, at);
    let mut events = vec![];
    battle::destroy_unit(&mut s, guard, &mut events);
    occupation::return_unrelieved(&mut s, &mut events);
    assert_eq!(s.cities[&id].population, 4);
    capture_city(&mut s, id, PlayerId(0), &mut vec![]);
    assert_eq!(s.cities[&id].population, 4);
}

#[test]
fn capture_risk_depends_only_on_visible_shooters() {
    use crate::forecast::{AttackMode, forecast_attack_mode};
    let mut s = game(&[0, 1]);
    let at = hex(5, 5);
    let id = city(&mut s, 1, at, 4);
    s.cities.get_mut(&id).unwrap().hp = 0;
    let attacker = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(2));
    s.units.get_mut(&attacker).unwrap().hp = 1;
    let shooter = unit(&mut s, 1, UnitKind::Archer, at.neighbor(3));
    let risk = |v: &crate::PlayerView| {
        forecast_attack_mode(v, attacker, at, AttackMode::Melee)
            .unwrap()
            .garrison_at_risk
    };
    let mut v = crate::player_view(&s, PlayerId(0));
    assert!(risk(&v));
    v.units.retain(|u| u.id != shooter);
    assert!(!risk(&v));
}

// ---- A friend's city, freed (#4135): `freed_for`, `give_back`, `make_way` ----

fn relate(s: &mut GameState, a: u8, b: u8, state: RelationState) {
    let (a, b) = (s.team_of(PlayerId(a)), s.team_of(PlayerId(b)));
    let r = (s.diplomacy.as_mut().unwrap().relations.iter_mut())
        .find(|r| (r.a, r.b) == crate::diplomacy::pair(a, b))
        .unwrap();
    r.state = state;
}

/// Player 0 holds player 1's city (8 people once, 4 now; its first capital) at 0 health with a dying
/// garrison, a Settler, a plane and a raze under way. Player 2, player 1's ally (or teammate),
/// has a Pikeman beside it.
struct Freeing {
    s: GameState,
    city: CityId,
    friend: UnitId,
}

fn held(teams: &[u8]) -> Freeing {
    let mut s = game(teams);
    if s.team_of(PlayerId(1)) != s.team_of(PlayerId(2)) {
        relate(&mut s, 1, 2, RelationState::Alliance);
    }
    let at = hex(5, 5);
    let id = city(&mut s, 1, at, 8);
    city(&mut s, 0, hex(1, 1), 2);
    city(&mut s, 2, hex(1, 9), 2);
    capture_city(&mut s, id, PlayerId(0), &mut vec![]);
    let c = s.cities.get_mut(&id).unwrap();
    c.hp = 0;
    c.razing = true;
    c.resistance = 0;
    let guard = unit(&mut s, 0, UnitKind::Spearman, at);
    s.units.get_mut(&guard).unwrap().hp = 1;
    unit(&mut s, 0, UnitKind::Settler, at);
    air::base_new(&mut s, id, UnitKind::Bomber);
    let friend = unit(&mut s, 2, UnitKind::Pikeman, at.neighbor(2));
    Freeing {
        s,
        city: id,
        friend,
    }
}

fn walk_in(f: &Freeing) -> std::collections::BTreeMap<PlayerId, Vec<Order>> {
    orders(
        2,
        vec![Order::MoveUnit {
            unit: f.friend,
            to: f.s.cities[&f.city].pos,
        }],
    )
}

fn liberations(events: &[Event]) -> Vec<(PlayerId, PlayerId, Option<PlayerId>)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::CityLiberated { from, to, by, .. } => Some((*from, *to, *by)),
            _ => None,
        })
        .collect()
}

fn captures(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::CityCaptured { .. } | Event::CityRazed { .. }))
        .count()
}

#[test]
fn a_friend_frees_the_city_whole() {
    for provinces in [false, true] {
        for teams in [&[0u8, 1, 2][..], &[0, 1, 1]] {
            for faction in [Faction::Celts, Faction::Sparta, Faction::Mongols] {
                let mut f = held(teams);
                f.s.setup.rule_experiments.provinces = provinces;
                f.s.players[2].faction = faction;
                let hurt = unit(&mut f.s, 2, UnitKind::Pikeman, hex(5, 7));
                f.s.units.get_mut(&hurt).unwrap().hp = 40;
                let gold = f.s.player(PlayerId(2)).gold;
                let at = f.s.cities[&f.city].pos;
                let (next, events) = resolve_tactical_turn(&f.s, &walk_in(&f));
                let c = &next.cities[&f.city];
                assert_eq!(c.owner, PlayerId(1), "{events:#?}");
                assert_eq!((c.occupied_from, c.resistance, c.razing), (None, 0, false));
                assert_eq!(c.population, 4, "only the first capture costs people");
                assert!(c.is_capital, "its first capital again");
                assert_eq!(next.map.get(at).unwrap().owner, Some(PlayerId(1)));
                assert_eq!(
                    liberations(&events),
                    vec![(PlayerId(0), PlayerId(1), Some(PlayerId(2)))]
                );
                assert_eq!(captures(&events), 0);
                // No reward: no sack Gold, no Spartan healing.
                assert_eq!(next.player(PlayerId(2)).gold, gold);
                assert!(next.units[&hurt].hp < 100);
                assert!(
                    !events
                        .iter()
                        .any(|e| matches!(e, Event::SpartaConquest { .. }))
                );
                // The freeing unit stands guard, unlocked; the Settler is its prize; the plane is lost.
                assert_eq!(next.units[&f.friend].pos, at);
                assert!(occupation::lock(&next, &next.units[&f.friend]).is_none());
                assert!(
                    next.units
                        .values()
                        .all(|u| u.pos != at || u.owner == PlayerId(2))
                );
                assert!(next.aircraft.is_empty());
            }
        }
    }
}

#[test]
fn a_full_turn_frees_it_once_and_tells_the_friend() {
    let f = held(&[0, 1, 2]);
    let (next, events) = resolve_turn(&f.s, &walk_in(&f));
    assert_eq!(next.cities[&f.city].owner, PlayerId(1));
    assert!(next.player(PlayerId(1)).alive, "its only city is back");
    assert_eq!(liberations(&events).len(), 1);
    assert_eq!(next.units[&f.friend].pos, f.s.cities[&f.city].pos);
    assert!(next.history.chronicle.iter().any(|e| matches!(
        e,
        crate::history::Chronicle::Liberated {
            by: PlayerId(1),
            from: PlayerId(0),
            freed_by: Some(PlayerId(2)),
            ..
        }
    )));
    let log = crate::event_visibility::visible_events(
        &events,
        &crate::player_view(&f.s, PlayerId(2)),
        &crate::player_view(&next, PlayerId(2)),
    );
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e.as_event(), Some(Event::CityLiberated { .. })))
            .count(),
        1
    );
}

#[test]
fn a_friend_who_frees_a_burning_city_saves_the_people_left() {
    // (people left, whether the raze is only ordered this turn)
    for (people, ordered_now) in [(3, false), (3, true), (1, false), (1, true)] {
        let why = format!("{people} people, ordered now: {ordered_now}");
        let mut f = held(&[0, 1, 2]);
        let c = f.s.cities.get_mut(&f.city).unwrap();
        (c.population, c.razing) = (people, !ordered_now);
        (c.is_capital, c.original_capital) = (false, false);
        let raze = Order::Raze {
            city: f.city,
            razing: true,
        };
        let burn = if ordered_now { vec![raze] } else { vec![] };
        assert_eq!(validate_orders(&f.s, PlayerId(0), &burn), vec![], "{why}");
        // Left alone it burns.
        let (burned, _) = resolve_turn(&f.s, &orders(0, burn.clone()));
        let left = burned.cities.get(&f.city).map_or(0, |c| c.population);
        assert_eq!(left, people - 1, "{why}");
        // The friend walks in: nobody dies, nothing burns, and it is no conquest.
        let mut both = walk_in(&f);
        both.insert(PlayerId(0), burn);
        let (next, events) = resolve_turn(&f.s, &both);
        let c = &next.cities[&f.city];
        assert_eq!((c.owner, c.occupied_from), (PlayerId(1), None), "{why}");
        assert_eq!((c.population, c.razing), (people, false), "{why}");
        assert_eq!(liberations(&events).len(), 1, "{why}");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::CityRazeTick { .. } | Event::CityRazed { .. })),
            "{why}: {events:#?}"
        );
        for p in [0, 2] {
            let team = next.team_of(PlayerId(p));
            let points = crate::limited_wars::conquest_points(&next, team);
            assert_eq!(points, 0, "{why}");
        }
        // It stays out for good, with the guard inside.
        let (later, _) = resolve_turn(&next, &no_orders());
        let c = &later.cities[&f.city];
        assert!(!c.razing && c.population >= people, "{why}");
        assert_eq!(later.units[&f.friend].pos, c.pos, "{why}");
    }
}

#[test]
fn the_peace_table_lists_a_guarded_city_as_its_owners_own() {
    let mut f = held(&[0, 1, 2]);
    // Its owner has another capital, so this one could be asked for in a Peace.
    city(&mut f.s, 1, hex(9, 8), 3);
    let c = f.s.cities.get_mut(&f.city).unwrap();
    (c.is_capital, c.original_capital) = (false, false);
    (f.s, _) = resolve_turn(&f.s, &no_orders());
    // (who holds it, whose it is) in `me`'s War with `enemy`.
    let listed = |s: &GameState, me: u8, enemy: u8| {
        let view = crate::player_view(s, PlayerId(me));
        let limited = view.diplomacy.limited.as_ref().unwrap();
        let enemy = s.team_of(PlayerId(enemy));
        let front = limited.wars.iter().find(|w| w.enemy == enemy).unwrap();
        let claim = front.cities.iter().find(|c| c.city == f.city);
        claim.map(|c| (c.holder, c.legal))
    };
    let (home, foe) = (PlayerId(1), PlayerId(0));
    assert_eq!(listed(&f.s, 0, 1), Some((foe, home)));
    assert_eq!(listed(&f.s, 1, 0), Some((foe, home)));
    let (next, _) = resolve_turn(&f.s, &walk_in(&f));
    assert_eq!(next.units[&f.friend].pos, next.cities[&f.city].pos);
    // The enemy may ask for it like any free city. Nobody has it to give back, and the guard's
    // empire has no say over it.
    assert_eq!(listed(&next, 0, 1), Some((home, home)));
    assert_eq!(listed(&next, 1, 0), None);
    assert_eq!((listed(&next, 0, 2), listed(&next, 2, 0)), (None, None));
}

#[test]
fn a_shot_followed_by_a_friends_entry_returns_the_city_once() {
    let mut f = held(&[0, 1, 2]);
    let at = f.s.cities[&f.city].pos;
    let archer = unit(&mut f.s, 1, UnitKind::Archer, at.neighbor(5));
    let mut os = walk_in(&f);
    os.insert(
        PlayerId(1),
        vec![Order::RangedAttack {
            unit: archer,
            target: at,
        }],
    );
    let (next, events) = resolve_tactical_turn(&f.s, &os);
    assert_eq!(next.cities[&f.city].owner, PlayerId(1));
    assert_eq!(next.cities[&f.city].population, 4);
    assert_eq!(liberations(&events).len(), 1, "{events:#?}");
    assert_eq!(captures(&events), 0);
}

#[test]
fn only_an_ally_of_the_living_owner_frees_it() {
    // (what changes, still freed)
    type Change = fn(&mut GameState);
    let cases: [(Change, bool); 5] = [
        (|_| {}, true),
        (|s| relate(s, 1, 2, RelationState::Peace), false),
        (|s| relate(s, 1, 2, RelationState::War), false),
        (|s| s.player_mut(PlayerId(1)).alive = false, false),
        // Signed: the record is cleared at the end of that turn, and the city is the holder's.
        (
            |s| {
                relate(s, 0, 1, RelationState::Peace);
                occupation::clear_released(s);
            },
            false,
        ),
    ];
    for (i, (change, freed)) in cases.into_iter().enumerate() {
        let mut f = held(&[0, 1, 2]);
        change(&mut f.s);
        let v = crate::player_view(&f.s, PlayerId(2));
        let c = v.cities.iter().find(|c| c.id == f.city).unwrap();
        assert_eq!(c.freed_for, freed.then_some(PlayerId(1)), "case {i}");
        assert!(!freed || c.occupation_lock.is_none(), "case {i}");
        let mut events = vec![];
        capture_city(&mut f.s, f.city, PlayerId(2), &mut events);
        let owner = if freed { PlayerId(1) } else { PlayerId(2) };
        assert_eq!(f.s.cities[&f.city].owner, owner, "case {i}");
        assert_eq!(captures(&events), usize::from(!freed), "case {i}");
        // The owner taking back its own city is an ordinary capture still.
        let own = held(&[0, 1, 2]).s;
        let c = &own.cities[&f.city];
        assert_eq!(occupation::freed_for(&own, c, PlayerId(1)), None);
    }
}

#[test]
fn a_city_freed_the_turn_peace_is_accepted_goes_home_and_the_offer_lapses() {
    let mut f = held(&[0, 1, 2]);
    city(&mut f.s, 1, hex(9, 1), 2);
    let (a, b) = (f.s.team_of(PlayerId(0)), f.s.team_of(PlayerId(1)));
    let propose = Order::ProposeTreaty {
        to: a,
        kind: crate::diplomacy::TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![],
    };
    assert_eq!(
        validate_orders(&f.s, PlayerId(1), std::slice::from_ref(&propose)),
        vec![]
    );
    (f.s, _) = resolve_turn(&f.s, &orders(1, vec![propose]));
    let id = f.s.diplomacy.as_ref().unwrap().proposals[0].id;
    let mut os = walk_in(&f);
    os.insert(
        PlayerId(0),
        vec![Order::RespondToProposal {
            proposal: id,
            accept: true,
            explanation: None,
        }],
    );
    // The first turn healed nothing that matters: the garrison is still dying at 0 city health.
    f.s.cities.get_mut(&f.city).unwrap().hp = 0;
    let (next, events) = resolve_turn(&f.s, &os);
    assert_eq!(next.cities[&f.city].owner, PlayerId(1), "{events:#?}");
    // The offer's terms named the city (`limited_wars::WAR_MOVED_ON`), so the War goes on and the
    // guard stays.
    assert!(next.diplomacy.as_ref().unwrap().at_war(a, b));
    assert_eq!(next.units[&f.friend].pos, next.cities[&f.city].pos);
}

#[test]
fn a_foreign_capital_comes_back_as_an_ordinary_city() {
    let mut f = held(&[0, 1, 2, 3]);
    // Player 3 founded it; player 1 had taken it before player 0 did.
    f.s.cities.get_mut(&f.city).unwrap().founder = PlayerId(3);
    let (next, _) = resolve_tactical_turn(&f.s, &walk_in(&f));
    let c = &next.cities[&f.city];
    assert_eq!((c.owner, c.is_capital), (PlayerId(1), false));
}

#[test]
fn lost_and_freed_again_pays_nobody_twice() {
    let mut f = held(&[0, 1, 2]);
    f.s.players[0].faction = Faction::Athens;
    f.s.players[1].faction = Faction::Switzerland;
    f.s.player_mut(PlayerId(1)).gold = 500;
    f.s.player_mut(PlayerId(0))
        .techs
        .insert(crate::TechId::Masonry);
    for _ in 0..2 {
        let v = crate::player_view(&f.s, PlayerId(2));
        let c = v.cities.iter().find(|c| c.id == f.city).unwrap();
        assert!(!c.greece_captive_tech && c.capture_bounty.is_none());
        let before = f.s.player(PlayerId(2)).clone();
        let people = f.s.cities[&f.city].population;
        let mut events = vec![];
        capture_city(&mut f.s, f.city, PlayerId(2), &mut events);
        assert_eq!((liberations(&events).len(), captures(&events)), (1, 0));
        assert_eq!(f.s.cities[&f.city].population, people);
        assert_eq!(f.s.player(PlayerId(2)), &before, "no technology, no Gold");
        capture_city(&mut f.s, f.city, PlayerId(0), &mut vec![]);
    }
}

#[test]
fn the_guard_defends_the_city_and_leaves_when_told() {
    let f = held(&[0, 1, 2]);
    let at = f.s.cities[&f.city].pos;
    let (mut s, _) = resolve_tactical_turn(&f.s, &walk_in(&f));
    let foe = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
    let strike = orders(0, vec![Order::MoveUnit { unit: foe, to: at }]);
    let (hit, events) = resolve_tactical_turn(&s, &strike);
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert_eq!(hit.cities[&f.city].owner, PlayerId(1), "{events:#?}");
    // If it dies, the enemy walks in.
    s.units.get_mut(&f.friend).unwrap().hp = 1;
    let (lost, _) = resolve_tactical_turn(&s, &strike);
    assert_eq!(lost.cities[&f.city].owner, PlayerId(0));
    // It may hold, or leave like any unit in an allied city.
    let hold = Order::SleepUnit {
        unit: f.friend,
        until_healed: false,
    };
    assert_eq!(validate_orders(&s, PlayerId(2), &[hold]), vec![]);
    let away = Order::MoveUnit {
        unit: f.friend,
        to: at.neighbor(1),
    };
    assert!(validate_orders(&s, PlayerId(2), std::slice::from_ref(&away)).is_empty());
    let (out, _) = resolve_tactical_turn(&s, &orders(2, vec![away]));
    assert_eq!(out.units[&f.friend].pos, at.neighbor(1));
}

/// The city freed, its 0-health bar full again, with only the guard standing in it.
fn guarded(teams: &[u8]) -> (Freeing, Hex) {
    let mut f = held(teams);
    let at = f.s.cities[&f.city].pos;
    (f.s, _) = resolve_turn(&f.s, &walk_in(&f));
    assert_eq!(f.s.units[&f.friend].pos, at);
    // The Settler taken with the city never stays in it.
    assert!(f.s.units.values().all(|u| u.pos != at || u.id == f.friend));
    (f, at)
}

#[test]
fn a_guard_stays_whoever_its_ally_fights_while_nobody_attacks() {
    let changes: [&[(u8, u8, RelationState)]; 4] = [
        &[],
        &[(0, 2, RelationState::Peace)],
        &[(2, 3, RelationState::Peace)],
        &[(0, 1, RelationState::Peace), (1, 3, RelationState::Peace)],
    ];
    for (i, change) in changes.into_iter().enumerate() {
        let (mut f, at) = guarded(&[0, 1, 2, 3]);
        for (a, b, r) in change {
            relate(&mut f.s, *a, *b, *r);
        }
        // An enemy beside the city that does not attack moves nobody.
        unit(&mut f.s, 0, UnitKind::Spearman, at.neighbor(5));
        for _ in 0..3 {
            (f.s, _) = resolve_turn(&f.s, &no_orders());
            assert_eq!(f.s.units[&f.friend].pos, at, "case {i}");
        }
    }
}

#[test]
fn a_guard_at_peace_with_the_attacker_steps_aside_and_the_city_can_fall() {
    for shot in [false, true] {
        for crowded in [false, true] {
            let (mut f, at) = guarded(&[0, 1, 2, 3]);
            relate(&mut f.s, 0, 2, RelationState::Peace);
            let health = f.s.units[&f.friend].hp;
            f.s.cities.get_mut(&f.city).unwrap().hp = 1;
            let kind = if shot {
                UnitKind::Archer
            } else {
                UnitKind::Horseman
            };
            let foe = unit(&mut f.s, 0, kind, at.neighbor(5));
            if crowded {
                // No free tile anywhere: the city still falls, and the guard is lost.
                // Not even beside the Settler it took with the city, which it could join.
                f.s.units
                    .retain(|id, u| u.owner != PlayerId(2) || *id == f.friend);
                let tiles: Vec<Hex> = f.s.map.hexes().collect();
                for h in tiles {
                    if f.s.units_at(h).next().is_none() && f.s.city_at(h).is_none() {
                        unit(&mut f.s, 0, UnitKind::Settler, h);
                    }
                }
            }
            let order = if shot {
                Order::RangedAttack {
                    unit: foe,
                    target: at,
                }
            } else {
                Order::MoveUnit { unit: foe, to: at }
            };
            assert_eq!(
                validate_orders(&f.s, PlayerId(0), std::slice::from_ref(&order)),
                vec![]
            );
            let (next, events) = resolve_tactical_turn(&f.s, &orders(0, vec![order]));
            assert_eq!(next.cities[&f.city].hp, 0, "{events:#?}");
            let owner = PlayerId(if shot { 1 } else { 0 });
            assert_eq!(next.cities[&f.city].owner, owner, "{events:#?}");
            match next.units.get(&f.friend) {
                None => assert!(crowded),
                Some(u) => {
                    assert_eq!((crowded, u.pos.distance(at)), (false, 1));
                    assert!(u.hp >= health, "the attack never touches it");
                }
            }
        }
    }
}

/// The attacker's War is with the city's owner. The guard's empire, its ally until lately, steps
/// aside, so attacking the city betrays nobody; only declaring War on that empire does.
#[test]
fn attacking_a_city_a_former_ally_guards_betrays_nobody() {
    let (mut f, at) = guarded(&[0, 1, 2, 3]);
    relate(&mut f.s, 0, 2, RelationState::Peace);
    f.s.fought.clear();
    let (leaver, former) = (TeamId(0), TeamId(2));
    let mut d = serde_json::to_value(f.s.diplomacy.as_ref().unwrap()).unwrap();
    d["recent_exits"] =
        serde_json::json!([{ "leaver": leaver, "former": former, "until": f.s.turn + 10 }]);
    f.s.diplomacy = Some(serde_json::from_value(d).unwrap());
    let foe = unit(&mut f.s, 0, UnitKind::Horseman, at.neighbor(5));
    let attack = Order::MoveUnit { unit: foe, to: at };
    let (next, _) = resolve_turn(&f.s, &orders(0, vec![attack.clone()]));
    assert_ne!(next.units[&f.friend].pos, at, "it stepped aside");
    assert_eq!(next.fought, [TeamId(0), TeamId(1)].into());
    assert!(next.diplomacy.as_ref().unwrap().betrayals.is_empty());
    let declare = Order::DeclareWar {
        against: former,
        breach: false,
    };
    let (next, _) = resolve_turn(&f.s, &orders(0, vec![declare, attack]));
    let b = &next.diplomacy.as_ref().unwrap().betrayals;
    assert_eq!(b.len(), 1);
    assert_eq!((b[0].by, b[0].against), (leaver, former));
}

#[test]
fn a_guard_defends_with_the_city_exactly_as_the_forecast_says() {
    use crate::forecast::{AttackMode, forecast_city_assault};
    // (city health, guard health)
    for (city_hp, guard_hp) in [(1, 1), (1, 100), (200, 100), (0, 1), (0, 100)] {
        let (mut f, at) = guarded(&[0, 1, 2]);
        f.s.cities.get_mut(&f.city).unwrap().hp = city_hp;
        let guard = f.s.units.get_mut(&f.friend).unwrap();
        // A unit that needs no resource, which only one of the two empires might have.
        (guard.hp, guard.kind) = (guard_hp, UnitKind::Spearman);
        let foe = unit(&mut f.s, 0, UnitKind::Pikeman, at.neighbor(5));
        let mut own = f.s.clone();
        // The same city with the owner's own soldier in it must go the same way.
        own.units.get_mut(&f.friend).unwrap().owner = PlayerId(1);
        own.players[1].faction = Faction::Switzerland;
        own.players[2].faction = Faction::Switzerland;
        f.s.players[1].faction = Faction::Switzerland;
        f.s.players[2].faction = Faction::Switzerland;
        let charge = orders(0, vec![Order::MoveUnit { unit: foe, to: at }]);
        let (next, events) = resolve_tactical_turn(&f.s, &charge);
        let (same, _) = resolve_tactical_turn(&own, &charge);
        let v = crate::player_view(&f.s, PlayerId(0));
        let told = forecast_city_assault(&v, foe, at, AttackMode::Melee, &[]).unwrap();
        let taken = next.cities[&f.city].owner == PlayerId(0);
        assert_eq!(told.capture_chance, if taken { 100 } else { 0 });
        assert_eq!(
            told.garrison.map(|g| g.hp_after),
            Some(next.units.get(&f.friend).map_or(0, |u| u.hp))
        );
        let end = |s: &GameState| {
            (
                s.cities[&f.city].owner,
                s.cities[&f.city].hp,
                s.units.get(&f.friend).map(|u| u.hp),
                s.units.get(&foe).map(|u| u.hp),
            )
        };
        assert_eq!(end(&next), end(&same), "{city_hp}/{guard_hp}: {events:#?}");
        if city_hp <= 1 && guard_hp == 1 {
            assert_eq!(next.cities[&f.city].owner, PlayerId(0));
        }
    }
}

#[test]
fn when_the_alliance_ends_the_guard_leaves_foreign_land() {
    for open in [false, true] {
        for end in [RelationState::Peace, RelationState::War] {
            let (mut f, at) = guarded(&[0, 1, 2]);
            relate(&mut f.s, 1, 2, end);
            if open {
                let pair =
                    crate::diplomacy::pair(f.s.team_of(PlayerId(1)), f.s.team_of(PlayerId(2)));
                f.s.diplomacy.as_mut().unwrap().open_borders.insert(pair);
            }
            let (next, _) = resolve_turn(&f.s, &no_orders());
            let u = &next.units[&f.friend];
            assert_ne!(u.pos, at);
            assert!(next.unit_in_open_land(u), "{end:?}");
        }
    }
}

#[test]
fn the_owner_relieves_the_guard() {
    let (mut f, at) = guarded(&[0, 1, 2]);
    let relief = unit(&mut f.s, 1, UnitKind::Spearman, at.neighbor(5));
    let march = Order::MoveUnit {
        unit: relief,
        to: at,
    };
    assert!(validate_orders(&f.s, PlayerId(1), std::slice::from_ref(&march)).is_empty());
    let (next, events) = resolve_turn(&f.s, &orders(1, vec![march]));
    assert_eq!(next.units[&relief].pos, at, "{events:#?}");
    assert_eq!(
        next.units[&f.friend].pos,
        at.neighbor(5),
        "they change places"
    );
}

#[test]
fn a_relief_out_of_moves_beside_the_city_changes_places_next_turn() {
    let (mut f, at) = guarded(&[0, 1, 2]);
    let from = Hex::new(at.q, at.r + 3);
    let relief = unit(&mut f.s, 1, UnitKind::Spearman, from);
    let march = Order::MoveUnit {
        unit: relief,
        to: at,
    };
    let (next, events) = resolve_turn(&f.s, &orders(1, vec![march]));
    assert_eq!(next.units[&relief].pos.distance(at), 1, "{events:#?}");
    assert_eq!(next.units[&f.friend].pos, at);
    let (next, events) = resolve_turn(&next, &no_orders());
    assert_eq!(next.units[&relief].pos, at, "{events:#?}");
    assert_eq!(next.units[&f.friend].pos.distance(at), 1);
}

#[test]
fn relief_waits_when_the_guard_cannot_take_its_tile() {
    type Block = fn(&mut GameState, Hex);
    // (what is wrong, refused when ordered)
    let cases: [(Block, bool); 3] = [
        // The Swiss cross Mountains; the guard cannot.
        (
            |s, h| {
                s.players[2].faction = Faction::Rome;
                s.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
            },
            true,
        ),
        // A third empire's land, open to the city's owner (at War with it) and not to the guard's.
        (
            |s, h| {
                s.map.get_mut(h).unwrap().owner = Some(PlayerId(3));
                relate(s, 2, 3, RelationState::Peace);
            },
            true,
        ),
        (
            |s, h| {
                unit(s, 1, UnitKind::Settler, h);
            },
            false,
        ),
    ];
    for (i, (block, refused)) in cases.into_iter().enumerate() {
        let (mut f, at) = guarded(&[0, 1, 2, 3]);
        let from = at.neighbor(5);
        let relief = unit(&mut f.s, 1, UnitKind::Spearman, from);
        block(&mut f.s, from);
        let march = Order::MoveUnit {
            unit: relief,
            to: at,
        };
        let said = validate_orders(&f.s, PlayerId(1), std::slice::from_ref(&march));
        assert_eq!(!said.is_empty(), refused, "case {i}: {said:?}");
        assert!(
            said.iter().all(|s| s.message.contains("change places")),
            "case {i}: {said:?}"
        );
        f.s.units.get_mut(&relief).unwrap().goto = Some(at);
        let (next, events) = resolve_tactical_turn(&f.s, &no_orders());
        assert_eq!(next.units[&f.friend].pos, at, "case {i}");
        assert_eq!(next.units[&relief].pos, from, "case {i}");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::MoveBlocked { unit, reason, .. }
                if *unit == relief && reason.contains("change places"))),
            "case {i}: {events:#?}"
        );
    }
}

/// Every tile but the city's becomes Ocean, and nobody but the guard stands on the map.
fn only_way_out(f: &mut Freeing, at: Hex, exit: Hex, terrain: Terrain) {
    f.s.units.retain(|id, _| *id == f.friend);
    let tiles: Vec<Hex> = f.s.map.hexes().filter(|h| *h != at).collect();
    for h in tiles {
        f.s.map.get_mut(h).unwrap().terrain = Terrain::Ocean;
    }
    f.s.map.get_mut(exit).unwrap().terrain = terrain;
}

#[test]
fn a_guard_steps_aside_over_any_tile_it_may_move_to() {
    // (the guard's people, whether it knows Sailing, its one way out, whether it lives)
    let cases = [
        (Faction::Switzerland, false, Terrain::Mountains, true),
        (Faction::Rome, false, Terrain::Mountains, false),
        (Faction::Rome, true, Terrain::Coast, true),
        (Faction::Rome, false, Terrain::Coast, false),
        (Faction::Rome, true, Terrain::Ocean, false),
    ];
    for (faction, sails, terrain, lives) in cases {
        let why = format!("{faction:?} {sails} {terrain:?}");
        let (mut f, at) = guarded(&[0, 1, 2, 3]);
        relate(&mut f.s, 0, 2, RelationState::Peace);
        f.s.players[2].faction = faction;
        if sails {
            let techs = &mut f.s.player_mut(PlayerId(2)).techs;
            techs.insert(crate::data::EMBARK_TECH);
        }
        let exit = at.neighbor(1);
        only_way_out(&mut f, at, exit, terrain);
        let shore = at.neighbor(5);
        f.s.map.get_mut(shore).unwrap().terrain = Terrain::Grassland;
        let foe = unit(&mut f.s, 0, UnitKind::Archer, shore);
        // The guard may be told to walk there exactly when it can step aside there.
        let walk = Order::MoveUnit {
            unit: f.friend,
            to: exit,
        };
        let legal = validate_orders(&f.s, PlayerId(2), &[walk]).is_empty();
        assert_eq!(legal, lives, "{why}");
        let shot = Order::RangedAttack {
            unit: foe,
            target: at,
        };
        let (next, events) = resolve_tactical_turn(&f.s, &orders(0, vec![shot]));
        let now = next.units.get(&f.friend).map(|u| u.pos);
        assert_eq!(now, lives.then_some(exit), "{why}: {events:#?}");
    }
}

#[test]
fn a_guard_that_can_sail_still_leaves_for_land_as_near() {
    let (mut f, at) = guarded(&[0, 1, 2]);
    f.s.units.retain(|id, _| *id == f.friend);
    f.s.player_mut(PlayerId(2))
        .techs
        .insert(crate::data::EMBARK_TECH);
    // The guard is Swiss, so Mountains are land it may stand on.
    for terrain in [Terrain::Grassland, Terrain::Mountains] {
        for land in at.neighbors() {
            for h in at.neighbors() {
                f.s.map.get_mut(h).unwrap().terrain = Terrain::Coast;
            }
            f.s.map.get_mut(land).unwrap().terrain = terrain;
            let to = crate::buy_city::nearest_outside(&f.s, f.friend);
            assert_eq!(to, Some(land), "{terrain:?}");
        }
    }
}

#[test]
fn a_relief_from_the_coast_changes_places_when_the_guard_may_embark() {
    for sails in [false, true] {
        let (mut f, at) = guarded(&[0, 1, 2]);
        let from = at.neighbor(5);
        f.s.map.get_mut(from).unwrap().terrain = Terrain::Coast;
        for p in [Some(1), sails.then_some(2)].into_iter().flatten() {
            let techs = &mut f.s.player_mut(PlayerId(p)).techs;
            techs.insert(crate::data::EMBARK_TECH);
        }
        let relief = unit(&mut f.s, 1, UnitKind::Spearman, from);
        let march = Order::MoveUnit {
            unit: relief,
            to: at,
        };
        let said = validate_orders(&f.s, PlayerId(1), std::slice::from_ref(&march));
        assert_eq!(said.is_empty(), sails, "{said:?}");
        let (next, events) = resolve_turn(&f.s, &orders(1, vec![march]));
        let now = (next.units[&relief].pos, next.units[&f.friend].pos);
        assert_eq!(
            now,
            if sails { (at, from) } else { (from, at) },
            "{events:#?}"
        );
    }
}

/// Gives players 1 and 2's Alliance terms to break, and the order that leaves it, `with` player 1 or 2.
fn breaking(s: &mut GameState, with: u8) -> Order {
    let pair = crate::diplomacy::pair(s.team_of(PlayerId(1)), s.team_of(PlayerId(2)));
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let r = relations.iter_mut().find(|r| (r.a, r.b) == pair).unwrap();
    r.security = Some(crate::diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 0,
        protected_until: 0,
        coalition_target: None,
    });
    Order::BreakTreaty {
        with: s.team_of(PlayerId(with)),
        agreement: crate::diplomacy::Agreement::Security,
    }
}

/// An attack shows the attacked empire where the attacker ended the turn (#4204), and a guard whose
/// Alliance ends that turn ends it outside the city.
#[test]
fn a_guard_that_attacked_and_left_is_seen_where_it_went() {
    for shot in [false, true] {
        let (mut f, mut both) = if shot {
            let (mut f, at) = guarded(&[0, 1, 2]);
            f.s.units.get_mut(&f.friend).unwrap().kind = UnitKind::Archer;
            let target = Hex::new(at.q + 2, at.r);
            unit(&mut f.s, 0, UnitKind::Spearman, target);
            let shoot = Order::RangedAttack {
                unit: f.friend,
                target,
            };
            (f, orders(2, vec![shoot]))
        } else {
            let f = held(&[0, 1, 2]);
            let walk = walk_in(&f);
            (f, walk)
        };
        let end = breaking(&mut f.s, 2);
        both.insert(PlayerId(1), vec![end]);
        for (p, given) in &both {
            assert_eq!(validate_orders(&f.s, *p, given), vec![], "shot: {shot}");
        }
        let (next, events) = resolve_turn(&f.s, &both);
        let (at, now) = (next.cities[&f.city].pos, next.units[&f.friend].pos);
        assert_ne!(now, at, "it left: {events:#?}");
        let seen = crate::player_view(&next, PlayerId(0));
        let guard = seen.units.iter().find(|u| u.id == f.friend);
        assert_eq!(guard.map(|u| u.pos), Some(now), "shot: {shot}");
        // For one turn only.
        let (later, _) = resolve_turn(&next, &no_orders());
        let seen = crate::player_view(&later, PlayerId(0));
        assert!(seen.units.iter().all(|u| u.id != f.friend), "shot: {shot}");
    }
}

#[test]
fn the_report_of_a_guard_leaving_never_names_a_tile_its_reader_cannot_see() {
    for lost in [false, true] {
        let (mut f, at) = guarded(&[0, 1, 2]);
        // Four rings of Coast it can't cross, then land; or no land at all.
        f.s.units.retain(|id, _| *id == f.friend);
        let tiles: Vec<Hex> = f.s.map.hexes().filter(|h| *h != at).collect();
        for h in tiles {
            if lost || h.distance(at) <= 4 {
                f.s.map.get_mut(h).unwrap().terrain = Terrain::Coast;
            }
        }
        let end = breaking(&mut f.s, 1);
        assert_eq!(
            validate_orders(&f.s, PlayerId(2), std::slice::from_ref(&end)),
            vec![]
        );
        let (next, events) = resolve_turn(&f.s, &orders(2, vec![end]));
        let away = next.units.get(&f.friend).map(|u| u.pos);
        assert_eq!(away.is_none(), lost, "{events:#?}");
        for reader in [PlayerId(1), PlayerId(2)] {
            let before = crate::player_view(&f.s, reader);
            let after = crate::player_view(&next, reader);
            let seen = crate::event_visibility::visible_events(&events, &before, &after);
            let told: Vec<serde_json::Value> = seen
                .iter()
                .map(|e| serde_json::to_value(e).unwrap())
                .filter(|e| e["type"] == "GuardLeft")
                .collect();
            assert_eq!(told.len(), 1, "{seen:#?}");
            // Both read why it left, whether it was lost, and which city; never where it went.
            assert_eq!(told[0]["why"], "AllianceEnded");
            assert_eq!(told[0]["at"], serde_json::to_value(at).unwrap());
            assert_eq!(told[0]["lost"], lost);
            assert!(told[0].get("to").is_none(), "{told:?}");
            // The city's owner really can't see it there.
            if let Some(h) = away.filter(|_| reader == PlayerId(1)) {
                assert!(after.units.iter().all(|u| u.pos != h));
            }
        }
    }
}

#[test]
fn only_empires_that_know_the_liberator_learn_its_name() {
    for known in [false, true] {
        let mut f = held(&[0, 1, 2, 3]);
        let at = f.s.cities[&f.city].pos;
        unit(&mut f.s, 3, UnitKind::Scout, at.neighbor(5));
        let before = crate::player_view(&f.s, PlayerId(3));
        let (next, events) = resolve_turn(&f.s, &walk_in(&f));
        let mut after = crate::player_view(&next, PlayerId(3));
        let met = &mut after.diplomacy.met;
        met.retain(|t| *t != f.s.team_of(PlayerId(2)));
        if known {
            met.push(f.s.team_of(PlayerId(2)));
        }
        let told: Vec<_> = crate::event_visibility::visible_events(&events, &before, &after)
            .iter()
            .filter_map(|e| match e.as_event() {
                Some(Event::CityLiberated { by, .. }) => Some(*by),
                _ => None,
            })
            .collect();
        assert_eq!(told, vec![known.then_some(PlayerId(2))]);
    }
}

#[test]
fn the_forecast_says_whom_the_city_goes_back_to() {
    use crate::forecast::{AttackMode, forecast_attack_mode, sacks_city};
    for celts in [false, true] {
        let mut f = held(&[0, 1, 2]);
        if celts {
            f.s.players[2].faction = Faction::Celts;
        }
        let at = f.s.cities[&f.city].pos;
        let v = crate::player_view(&f.s, PlayerId(2));
        let told = forecast_attack_mode(&v, f.friend, at, AttackMode::Melee).unwrap();
        assert_eq!(told.liberated_to, Some(PlayerId(1)));
        assert!(told.sack_gold.is_none() && !told.garrison_at_risk);
        let c = v.cities.iter().find(|c| c.id == f.city).unwrap();
        assert!(!sacks_city(&v, c));
        let (next, _) = resolve_tactical_turn(&f.s, &walk_in(&f));
        assert_eq!(Some(next.cities[&f.city].owner), told.liberated_to);
        // An empire merely at Peace captures it; the Celts still never burn it.
        relate(&mut f.s, 1, 2, RelationState::Peace);
        let v = crate::player_view(&f.s, PlayerId(2));
        let told = forecast_attack_mode(&v, f.friend, at, AttackMode::Melee).unwrap();
        assert_eq!(told.liberated_to, None);
        assert!(told.sack_gold.is_none());
    }
}

#[test]
fn only_the_unit_that_freed_the_city_may_stay_and_only_until_it_leaves() {
    let f = held(&[0, 1, 2]);
    let at = f.s.cities[&f.city].pos;
    let (mut s, _) = resolve_turn(&f.s, &walk_in(&f));
    let second = unit(&mut s, 2, UnitKind::Pikeman, at.neighbor(3));
    let enter = |u| Order::MoveUnit { unit: u, to: at };
    let refused = |s: &GameState, u| {
        let said = validate_orders(s, PlayerId(2), &[enter(u)]);
        assert!(said[0].message.contains("can't stop there"), "{said:?}");
    };
    // It holds for as long as it likes, and no other unit takes its place.
    let hold = Order::SleepUnit {
        unit: f.friend,
        until_healed: false,
    };
    (s, _) = resolve_turn(&s, &orders(2, vec![hold]));
    for _ in 0..4 {
        refused(&s, second);
        s.units.get_mut(&second).unwrap().goto = Some(at);
        (s, _) = resolve_turn(&s, &Default::default());
        assert_eq!(s.units[&f.friend].pos, at);
        assert_ne!(s.units[&second].pos, at);
        assert_eq!(s.cities[&f.city].owner, PlayerId(1));
    }
    // Once out, it is any other allied unit: it may pass through and never stop.
    let away = Order::MoveUnit {
        unit: f.friend,
        to: at.neighbor(1),
    };
    (s, _) = resolve_turn(&s, &orders(2, vec![away]));
    assert_eq!(s.units[&f.friend].pos, at.neighbor(1));
    for id in [f.friend, second] {
        refused(&s, id);
        s.units.get_mut(&id).unwrap().goto = Some(at);
    }
    (s, _) = resolve_turn(&s, &Default::default());
    assert_ne!(s.units[&f.friend].pos, at);
    assert_ne!(s.units[&second].pos, at);
    // A guard that dies is not replaced either.
    let (mut s, _) = resolve_turn(&f.s, &walk_in(&f));
    let second = unit(&mut s, 2, UnitKind::Pikeman, at.neighbor(3));
    s.units.remove(&f.friend);
    refused(&s, second);
}

/// The guard walked into its ally's city, so its owner can't turn on that ally until it is out (#4136).
#[test]
fn a_guard_holds_up_a_betrayal_until_it_leaves_or_is_disbanded() {
    let betray = Order::DeclareWar {
        against: TeamId(1),
        breach: true,
    };
    let inside = "You can't declare War while you have units in their territory";
    let at_war = |s: &GameState| s.at_war(PlayerId(1), PlayerId(2));
    let (mut f, at) = guarded(&[0, 1, 2]);
    f.s.player_mut(PlayerId(2)).gold = 500;
    breaking(&mut f.s, 1);
    // The Settler taken with the city stands beside it, and would count too.
    f.s.units
        .retain(|id, u| u.owner != PlayerId(2) || *id == f.friend);
    let said = validate_orders(&f.s, PlayerId(2), std::slice::from_ref(&betray));
    assert!(said[0].message.contains(inside), "{said:?}");
    // On foot to land nobody owns, or gone: then the betrayal goes through.
    let exit =
        f.s.map
            .hexes()
            .filter(|h| f.s.map.get(*h).unwrap().owner.is_none())
            .min_by_key(|h| (h.distance(at), *h))
            .unwrap();
    for leave in [
        Order::MoveUnit {
            unit: f.friend,
            to: exit,
        },
        Order::DisbandUnit { unit: f.friend },
    ] {
        let said = validate_orders(&f.s, PlayerId(2), std::slice::from_ref(&leave));
        assert_eq!(said, vec![]);
        let (out, _) = resolve_turn(&f.s, &orders(2, vec![leave]));
        assert!(out.units.get(&f.friend).is_none_or(|u| u.pos == exit));
        let said = validate_orders(&out, PlayerId(2), std::slice::from_ref(&betray));
        assert_eq!(said, vec![]);
        assert!(at_war(
            &resolve_turn(&out, &orders(2, vec![betray.clone()])).0
        ));
    }
    // Freeing the city and betraying its owner in one turn: it is inside by then.
    let mut f = held(&[0, 1, 2]);
    f.s.player_mut(PlayerId(2)).gold = 500;
    breaking(&mut f.s, 1);
    let mut both = walk_in(&f);
    both.get_mut(&PlayerId(2)).unwrap().push(betray);
    let (next, events) = resolve_turn(&f.s, &both);
    assert_eq!(next.cities[&f.city].owner, PlayerId(1));
    assert!(!at_war(&next));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, reason }
            if *player == PlayerId(2) && reason == inside)),
        "{events:#?}"
    );
}
