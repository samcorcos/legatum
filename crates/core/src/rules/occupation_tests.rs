//! Occupation lock (`rules::occupation`): the rules, one test each.
use super::battle::capture_city;
use super::*;
use crate::diplomacy::RelationState;
use crate::rules::test_support::*;
use crate::state::GameState;
use crate::types::{CityId, StandingOrder};

const AT: (i32, i32) = (5, 5);

/// Player 0 captures player 1's city; a Spearman of player 0 holds it.
fn occupied() -> (GameState, CityId, UnitId) {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 1, hex(AT.0, AT.1), 3);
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
fn a_city_captured_onward_is_keyed_to_the_civ_just_taken_from() {
    let mut s = game(&[0, 1, 2]);
    let c = city(&mut s, 1, hex(AT.0, AT.1), 3);
    capture_city(&mut s, c, PlayerId(0), &mut Vec::new());
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(1)));
    capture_city(&mut s, c, PlayerId(2), &mut Vec::new());
    assert_eq!(s.cities[&c].occupied_from, Some(PlayerId(0)));
    // Peace with the founder frees nobody: player 2's unit is locked against player 0.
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
fn a_frozen_city_makes_no_progress_while_at_war_but_keeps_its_food() {
    let (mut s, c, _) = occupied();
    building(&mut s, c);
    let food = s.cities[&c].food_stored;
    tick(&mut s);
    assert_eq!(stored(&s, c), 0);
    assert!(s.cities[&c].food_stored > food, "Food still accrues");
    let y = crate::economy::city_totals(&s, &s.cities[&c]);
    assert_eq!(y.production, 0);
    assert!(y.food > 0);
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
fn peace_or_elimination_resumes_production_and_buying() {
    for release in [0, 1] {
        let (mut s, c, _) = occupied();
        building(&mut s, c);
        if release == 0 {
            make_peace(&mut s);
        } else {
            s.players[1].alive = false;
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
    // The civ it was taken from stays alive, or the elimination releases the lock.
    s.player_mut(PlayerId(0)).gold = 500;
    city(&mut s, 1, hex(AT.0 + 8, AT.1 + 8), 3);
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
fn peace_clears_the_record_so_a_new_war_neither_locks_nor_freezes() {
    let (mut s, c, u) = occupied();
    building(&mut s, c);
    city(&mut s, 1, hex(12, 12), 3); // keeps the civ alive, so only Peace clears the record
    make_peace(&mut s);
    let (mut s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.cities[&c].occupied_from, None);
    set_war(&mut s);
    assert!(validate_orders(&s, PlayerId(0), &step(u)).is_empty());
    assert_eq!(occupation::city_freeze(&s, &s.cities[&c]), None);
    assert!(validate_orders(&s, PlayerId(0), &buy(c)).is_empty());
}

#[test]
fn a_record_at_war_is_kept_across_turns() {
    let (mut s, c, _) = occupied();
    city(&mut s, 1, hex(12, 12), 3); // keeps the civ alive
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
fn only_limited_wars_returns_the_city_after_a_ranged_kill_in_both_turn_paths() {
    for (limited, provinces) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut s = game(&[0, 1]);
        s.setup.rule_experiments.limited_wars = limited;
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
            if !limited {
                assert_eq!(c.owner, PlayerId(0));
                assert!(!log.iter().any(|e| matches!(e, Event::CityLiberated { .. })));
                continue;
            }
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
        if !limited {
            continue;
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
        s.setup.rule_experiments.limited_wars = true;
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
    s.setup.rule_experiments.limited_wars = true;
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
    s.setup.rule_experiments.limited_wars = true;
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
    s.setup.rule_experiments.limited_wars = true;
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
    s.setup.rule_experiments.limited_wars = true;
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
fn only_limited_wars_forecasts_a_return_after_a_visible_garrison_dies() {
    use crate::forecast::{AttackMode, forecast_attack_mode};
    let mut s = game(&[0, 1, 2, 3]);
    s.setup.rule_experiments.limited_wars = true;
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
    let mut standard = v.clone();
    standard.rule_experiments.limited_wars = false;
    assert_eq!(
        forecast_attack_mode(&standard, archer, at, AttackMode::Ranged)
            .unwrap()
            .liberated_to,
        None
    );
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
fn returning_a_city_does_not_reset_the_limited_war_first_storm() {
    let mut s = game(&[0, 1]);
    s.setup.rule_experiments.limited_wars = true;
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
fn capture_risk_depends_only_on_visible_shooters_and_a_live_lock() {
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
    assert!(!risk(&crate::player_view(&s, PlayerId(0))));
    city(&mut s, 1, hex(10, 8), 3);
    assert!(!risk(&crate::player_view(&s, PlayerId(0))));
    s.setup.rule_experiments.limited_wars = true;
    let mut v = crate::player_view(&s, PlayerId(0));
    assert!(risk(&v));
    v.units.retain(|u| u.id != shooter);
    assert!(!risk(&v));
}
