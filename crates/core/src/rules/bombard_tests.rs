//! Rules 141: bombarding a fallen, empty city kills its population one hit at a time, and the
//! hit that kills its last population destroys it. Nothing is carried off and no XP is earned.
use super::*;
use crate::events::Defender;
use crate::rules::test_support::*;
use crate::{Order, UnitKind};

fn two(p0: Vec<Order>, p1: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(PlayerId(0), p0), (PlayerId(1), p1)])
}

fn shoot(unit: UnitId, target: Hex) -> Order {
    Order::RangedAttack { unit, target }
}

/// P1's city at (5,4) with `pop` population and 0 HP; P0 has three Archers around it.
fn fallen(pop: i32) -> (GameState, CityId, Hex, [UnitId; 3]) {
    let mut s = game(&[0, 1]);
    // Home cities far away keep both empires alive.
    city(&mut s, 0, hex(0, 9), 1);
    city(&mut s, 1, hex(11, 0), 1);
    let at = hex(5, 4);
    let c = city(&mut s, 1, at, pop);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let archers = [2, 3, 4].map(|d| unit(&mut s, 0, UnitKind::Archer, at.neighbor(d)));
    (s, c, at, archers)
}

#[test]
fn a_shot_at_an_empty_fallen_city_kills_one_population_and_earns_no_xp() {
    let (s, c, at, archers) = fallen(3);
    let (next, events) = resolve_units(&s, &two(vec![shoot(archers[0], at)], vec![]));
    assert_eq!(next.cities[&c].population, 2, "{events:#?}");
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert!(events.iter().any(|e| matches!(e,
        Event::CityBombarded { city, population_lost: 1, population_left: 2, by: PlayerId(0), .. }
            if *city == c)));
    assert_eq!(next.units[&archers[0]].xp, s.units[&archers[0]].xp, "no XP");
    assert_eq!(
        next.cities[&c].last_attacked_turn,
        Some(s.turn),
        "it does not heal"
    );
    let r = &next.units[&archers[0]];
    assert!(
        r.acted && r.moves_left == 0,
        "the shot used the unit's turn"
    );
}

#[test]
fn the_hit_that_kills_the_last_population_destroys_the_city_with_no_loot() {
    let (s, c, at, archers) = fallen(2);
    let gold = s.players[0].gold;
    let orders = archers.iter().map(|a| shoot(*a, at)).collect();
    let (next, events) = resolve_units(&s, &two(orders, vec![]));
    assert!(!next.cities.contains_key(&c), "{events:#?}");
    assert!(events.iter().any(|e| matches!(e,
        Event::CityRazed { city, bombed: true, sack_gold: None, ordered: false, by: PlayerId(0), .. }
            if *city == c)));
    assert_eq!(next.players[0].gold, gold, "nothing carried off");
    assert!(next.map.tiles.iter().all(|t| t.city != Some(c)));
    assert!(archers.iter().all(|a| next.units[a].xp == s.units[a].xp));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityCaptured { .. }))
    );
}

#[test]
fn a_garrison_shields_the_population() {
    let (mut s, c, at, archers) = fallen(3);
    let g = unit(&mut s, 1, UnitKind::Spearman, at);
    let (next, events) = resolve_units(&s, &two(vec![shoot(archers[0], at)], vec![]));
    assert_eq!(next.cities[&c].population, 3, "{events:#?}");
    assert!(next.units[&g].hp < 100, "the garrison took the shot");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { .. }))
    );
}

#[test]
fn a_unit_walking_in_the_same_turn_captures_the_city_whole() {
    let (mut s, c, at, archers) = fallen(3);
    let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
    let walk = Order::MoveUnit {
        unit: spear,
        to: at,
    };
    let (alone, _) = resolve_units(&s, &two(vec![walk.clone()], vec![]));
    let (next, events) = resolve_units(
        &s,
        &two(
            vec![shoot(archers[0], at), shoot(archers[1], at), walk],
            vec![],
        ),
    );
    assert_eq!(next.cities[&c].owner, PlayerId(0), "{events:#?}");
    assert_eq!(next.cities[&c].population, alone.cities[&c].population);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { .. }))
    );
}

#[test]
fn a_city_emptied_by_an_earlier_shot_of_the_same_volley_loses_population() {
    let (mut s, c, at, archers) = fallen(3);
    s.cities.get_mut(&c).unwrap().hp = 5;
    let orders = vec![shoot(archers[0], at), shoot(archers[1], at)];
    let (next, events) = resolve_units(&s, &two(orders, vec![]));
    assert_eq!(next.cities[&c].hp, 0);
    assert_eq!(next.cities[&c].population, 2, "{events:#?}");
    // The shot that emptied the city earns the defeat award; the one that killed population
    // earns nothing.
    let gained = |u| next.units[&u].xp - s.units[&u].xp;
    assert_eq!(gained(archers[0]), crate::data::XP_CITY_DEFEATED as u32);
    assert_eq!(gained(archers[1]), 0);
}

#[test]
fn the_forecast_says_what_the_shot_will_do() {
    let (s, _, at, archers) = fallen(1);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_attack_mode(
        &view,
        archers[0],
        at,
        crate::forecast::AttackMode::Ranged,
    )
    .expect("a forecast");
    let b = f.bombard.expect("a bombard line");
    assert_eq!(
        (b.population, b.population_lost, b.destroys, b.camp),
        (1, 1, true, false)
    );
    let (s, _, at, archers) = fallen(4);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_attack_mode(
        &view,
        archers[0],
        at,
        crate::forecast::AttackMode::Ranged,
    )
    .unwrap();
    assert!(!f.bombard.unwrap().destroys);
    let melee = crate::forecast::forecast_attack_mode(
        &view,
        archers[0],
        at,
        crate::forecast::AttackMode::Melee,
    );
    assert!(melee.is_none_or(|f| f.bombard.is_none()));
}

#[test]
fn no_battle_event_names_a_city_that_is_gone() {
    // The Battle events of the destroying stage are pushed before the city is removed.
    let (s, c, at, archers) = fallen(1);
    let (_, events) = resolve_units(&s, &two(vec![shoot(archers[0], at)], vec![]));
    let battle = events.iter().position(|e| {
        matches!(e,
        Event::Battle { defender: Defender::City { city, .. }, .. } if *city == c)
    });
    let razed = events
        .iter()
        .position(|e| matches!(e, Event::CityRazed { city, .. } if *city == c));
    assert!(battle.unwrap() < razed.unwrap());
}

#[test]
fn an_archer_destroys_an_empty_camp_for_no_gold_and_a_guarded_one_shields_it() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(0, 9), 1);
    city(&mut s, 1, hex(11, 0), 1);
    s.setup.barbarians = true;
    let at = hex(5, 4);
    let mut barb = super::super::barbarians::BarbarianState::default();
    barb.camps.push(super::super::barbarians::Camp {
        id: 3,
        pos: at,
        founded_turn: 0,
        guard: None,
        scout: None,
        raiders: Vec::new(),
        scout_report: None,
        raid: None,
        next_raid_turn: 0,
        next_spawn_turn: 100,
        rite: None,
        plunder: 0,
    });
    s.barbarians = Some(barb);
    let archer = unit(&mut s, 0, UnitKind::Archer, at.neighbor(2));
    crate::visibility::update_explored(&mut s);
    let gold = s.players[0].gold;
    let order = BTreeMap::from([(PlayerId(0), vec![shoot(archer, at)])]);
    assert!(crate::rules::validate_orders(&s, PlayerId(0), &order[&PlayerId(0)]).is_empty());
    let (next, events) = resolve_units(&s, &order);
    assert!(
        next.barbarians.as_ref().unwrap().camps.is_empty(),
        "{events:#?}"
    );
    assert!(events.iter().any(|e| matches!(e,
        Event::BarbarianCampCleared { camp: 3, gold: 0, bombed: true, unit: Some(u), .. } if *u == archer)));
    assert_eq!(next.players[0].gold, gold);
    assert!(next.units[&archer].acted);

    // A unit on the camp takes the shot instead.
    let mut guarded = s.clone();
    let guard = super::super::barbarians::spawn(&mut guarded, UnitKind::Spearman, at);
    let (next, _) = resolve_units(&guarded, &order);
    assert_eq!(next.barbarians.as_ref().unwrap().camps.len(), 1);
    assert!(next.units.get(&guard).is_none_or(|g| g.hp < 100));
}

#[test]
fn bombarding_a_city_to_nothing_is_no_kill_and_no_city_taken_on_the_battle_record() {
    let (s, c, at, archers) = fallen(2);
    let orders = archers.iter().map(|a| shoot(*a, at)).collect();
    let (mut next, events) = resolve_units(&s, &two(orders, vec![]));
    assert!(!next.cities.contains_key(&c), "{events:#?}");
    crate::rules::battle_record::record(&mut next, &events);
    for a in &archers {
        let r = &next.units[a].record;
        assert_eq!((r.kills, r.cities), (0, 0), "{r:?}");
    }
}

// Rules 147: overkill carries over. An air strike that outlasts a fallen city's garrison kills
// population as if the city had stood empty.

/// `fallen(pop)` with a Tank garrison at `garrison_hp` and `n` Bombers based in a P0 city two tiles away
/// (the Archers beside the city give sight of it).
fn guarded(pop: i32, garrison_hp: i32, n: usize) -> (GameState, CityId, Hex, UnitId, Vec<UnitId>) {
    let (mut s, c, at, _) = fallen(pop);
    let g = unit(&mut s, 1, UnitKind::Tank, at);
    s.units.get_mut(&g).unwrap().hp = garrison_hp;
    let base = city(&mut s, 0, hex(2, 6), 1);
    for _ in 0..n {
        crate::rules::air::base_new(&mut s, base, UnitKind::Bomber);
    }
    let planes = s.aircraft.iter().map(|a| a.id).collect();
    (s, c, at, g, planes)
}

fn strikes(planes: &[UnitId], target: Hex) -> Vec<Order> {
    planes
        .iter()
        .map(|&plane| Order::AirStrike { plane, target })
        .collect()
}

#[test]
fn air_strikes_that_outlast_the_garrison_kill_population() {
    let (s, c, at, g, planes) = guarded(5, 1, 3);
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert!(!next.units.contains_key(&g), "{events:#?}");
    // The strike that killed the 1 HP garrison had damage to spare, and the two after it found
    // nobody: one population each.
    assert_eq!(next.cities[&c].population, 2, "{events:#?}");
    assert!(events.iter().any(|e| matches!(e,
        Event::CityBombarded { city, population_lost: 3, population_left: 2, overkill: 3, by: PlayerId(0), .. }
            if *city == c)));
    // The kill still earns its XP.
    assert!(next.aircraft.iter().any(|a| a.xp > 0));
}

#[test]
fn overkill_on_the_last_population_destroys_the_city() {
    let (s, c, at, _, planes) = guarded(2, 1, 3);
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert!(!next.cities.contains_key(&c), "{events:#?}");
    assert!(events.iter().any(|e| matches!(e,
        Event::CityRazed { city, bombed: true, sack_gold: None, .. } if *city == c)));
}

#[test]
fn a_strike_the_garrison_survives_kills_no_population() {
    let (s, c, at, g, planes) = guarded(3, 100, 1);
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert!(next.units[&g].hp > 0, "{events:#?}");
    assert_eq!(next.cities[&c].population, 3);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { .. }))
    );
}

#[test]
fn a_ground_shot_that_overkills_the_garrison_kills_no_population() {
    // A gun aims at a unit, and a city a melee unit can walk into must not shrink under its own
    // side's fire: only aircraft carry overkill into the city.
    let (mut s, c, at, archers) = fallen(3);
    let g = unit(&mut s, 1, UnitKind::Spearman, at);
    s.units.get_mut(&g).unwrap().hp = 1;
    let orders = archers.iter().map(|a| shoot(*a, at)).collect();
    let (next, events) = resolve_units(&s, &two(orders, vec![]));
    assert!(!next.units.contains_key(&g), "{events:#?}");
    assert_eq!(next.cities[&c].population, 3, "{events:#?}");
}

#[test]
fn a_city_with_health_left_takes_strikes_on_its_health_not_its_people() {
    let (mut s, c, at, g, planes) = guarded(3, 1, 1);
    // More health than one strike takes (a Bomber's siege bonus empties a plain 200 HP city).
    s.cities.get_mut(&c).unwrap().hp = 1000;
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert!(
        next.cities[&c].hp > 0 && next.cities[&c].hp < 1000,
        "{events:#?}"
    );
    assert!(
        next.units.contains_key(&g),
        "the city's health shields its garrison"
    );
    assert_eq!(next.cities[&c].population, 3);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { .. }))
    );
}

#[test]
fn the_strike_forecast_names_the_overkill() {
    let (s, _, at, _, planes) = guarded(1, 1, 1);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_air_strike(&view, planes[0], at).expect("a forecast");
    assert!(f.bombard.is_none(), "the garrison is the target");
    let spill = f.spill.expect("a spill line");
    assert_eq!(
        (spill.population, spill.population_lost, spill.destroys),
        (1, 1, true)
    );
    // A garrison the strike cannot kill: no spill.
    let (s, _, at, _, planes) = guarded(4, 100, 1);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_air_strike(&view, planes[0], at).unwrap();
    assert!(f.spill.is_none());
}

#[test]
fn the_strike_that_empties_a_citys_health_does_not_reach_its_people() {
    // An empty city with 1 health left: the strike takes it to 0 with damage to spare, but the
    // city had not fallen before the strike, so its people are untouched.
    let (mut s, c, at, _, planes) = guarded(1, 1, 1);
    let g = s
        .units
        .iter()
        .find(|(_, u)| u.pos == at)
        .map(|(id, _)| *id)
        .unwrap();
    s.units.remove(&g);
    s.cities.get_mut(&c).unwrap().hp = 1;
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_air_strike(&view, planes[0], at).expect("a forecast");
    assert!(f.bombard.is_none() && f.spill.is_none(), "{f:?}");
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert_eq!(next.cities[&c].hp, 0, "{events:#?}");
    assert_eq!(next.cities[&c].population, 1, "{events:#?}");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { .. } | Event::CityRazed { .. })),
        "{events:#?}"
    );
}

// Compare the same accepted queue from every land unit's point of view with actual resolution.
fn check_sack(
    mut s: GameState,
    c: CityId,
    mut orders: Vec<Order>,
    expected: Option<i32>,
    falls: bool,
) {
    let me = PlayerId(0);
    s.player_mut(me).faction = crate::Faction::Celts;
    let to = s.cities[&c].pos;
    let spear = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(5));
    orders.push(Order::MoveUnit { unit: spear, to });
    check_assault(s, c, orders, expected, falls);
}

/// Returns whether the city was bombed out, independently of capture or a Celtic sack.
fn check_assault(
    s: GameState,
    c: CityId,
    orders: Vec<Order>,
    expected: Option<i32>,
    falls: bool,
) -> bool {
    use crate::forecast::{
        AlongsideAttack, AttackMode, CityAssaultForecast, forecast_city_assault,
    };
    let me = PlayerId(0);
    let to = s.cities[&c].pos;
    let (next, events) = crate::resolve_turn(&s, &two(orders.clone(), vec![]));
    let bombed = events
        .iter()
        .any(|e| matches!(e, Event::CityRazed {city, bombed: true, ..} if *city == c));
    let lost: i32 = events
        .iter()
        .filter_map(|e| match e {
            Event::CityBombarded {
                city,
                population_lost,
                ..
            } if *city == c => Some(*population_lost),
            _ => None,
        })
        .sum();
    let melee = orders.iter().any(|o| matches!(o, Order::MoveUnit { .. }));
    let queue: Vec<_> = orders
        .iter()
        .map(|o| match *o {
            Order::RangedAttack { unit, .. } | Order::AirStrike { plane: unit, .. } => {
                AlongsideAttack {
                    unit,
                    mode: AttackMode::Ranged,
                }
            }
            Order::MoveUnit { unit, .. } => AlongsideAttack {
                unit,
                mode: AttackMode::Melee,
            },
            _ => unreachable!(),
        })
        .collect();
    let view = crate::view::player_view(&s, me);
    for a in queue.iter().filter(|a| s.units.contains_key(&a.unit)) {
        let f = forecast_city_assault(&view, a.unit, to, a.mode, &queue).unwrap();
        assert_eq!(f.sack_gold, expected, "{orders:?} selected {a:?}: {f:?}");
        assert_eq!(f.shares[0].unit, a.unit);
        assert_eq!(f.can_capture, melee);
        assert_eq!(
            f.shares.iter().map(|x| x.population).sum::<u32>(),
            lost as u32
        );
        assert!(
            f.shares
                .iter()
                .all(|x| x.population == 0 || (x.ranged && !x.intercepted))
        );
        assert_eq!(f.city_destroyed, bombed, "{orders:?} selected {a:?}: {f:?}");
        assert_eq!(
            f.capture_chance,
            if falls && !bombed { 100 } else { 0 },
            "{orders:?}: {f:?}"
        );
        let json = serde_json::to_value(&f).unwrap();
        assert_eq!(json.get("city_destroyed").is_some(), bombed);
        assert_eq!(json.get("sack_gold").is_some(), expected.is_some());
        assert_eq!(
            serde_json::from_value::<CityAssaultForecast>(json).unwrap(),
            f
        );
    }
    if falls {
        if next.cities.contains_key(&c) {
            assert_eq!(next.cities[&c].owner, me, "{events:?}");
            assert_eq!(expected, None);
        } else {
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::CityRazed {city, sack_gold, ..}
                if *city == c && *sack_gold == expected)),
                "{events:?}"
            );
        }
    } else {
        assert_eq!(next.cities[&c].owner, PlayerId(1));
    }
    bombed
}

#[test]
fn pooled_sack_after_ground_fire_and_held_shots() {
    for (pop, hp, n, gold) in [
        (4, 5, 0, Some(240)),
        (4, 5, 1, Some(240)),
        (4, 5, 2, Some(180)),
        (4, 5, 3, Some(120)),
        (2, 5, 3, None),
        (4, 0, 2, Some(240)),
        (4, 200, 1, Some(240)),
    ] {
        let (mut s, c, at, archers) = fallen(pop);
        s.cities.get_mut(&c).unwrap().hp = hp;
        check_sack(
            s,
            c,
            archers[..n].iter().map(|a| shoot(*a, at)).collect(),
            gold,
            hp < 200,
        );
    }
    for reverse in [false, true] {
        let (mut s, c, at, archers) = fallen(1);
        s.cities.get_mut(&c).unwrap().hp = 60;
        let gun = unit(&mut s, 0, UnitKind::Artillery, at.neighbor(1));
        let mut orders = vec![shoot(archers[0], at), shoot(gun, at)];
        if reverse {
            orders.reverse();
        }
        check_sack(s, c, orders, (!reverse).then_some(60), true);
    }
}

#[test]
fn pooled_sack_after_air_overkill_interception_and_surviving_garrison() {
    for (pop, hp, n, defence, gold) in [
        (5, 1, 1, false, Some(240)),
        (5, 1, 3, false, Some(120)),
        (2, 1, 3, false, None),
        (5, 1, 2, true, Some(240)),
        (5, 100, 1, false, Some(300)),
    ] {
        let (mut s, c, at, _, planes) = guarded(pop, hp, n);
        if defence {
            s.cities
                .get_mut(&c)
                .unwrap()
                .buildings
                .insert(crate::BuildingKind::AirDefence);
        }
        check_sack(s, c, strikes(&planes, at), gold, hp == 1);
    }
}

#[test]
fn pooled_sack_switches_and_omitted_reward() {
    use crate::experiments::FactionRule::{CeltsNoKeep, CeltsSack};
    for (off, gold) in [
        (vec![CeltsSack], Some(0)),
        (vec![CeltsNoKeep], None),
        (vec![CeltsNoKeep, CeltsSack], None),
    ] {
        let (mut s, c, at, archers) = fallen(4);
        s.cities.get_mut(&c).unwrap().hp = 5;
        for rule in off {
            s.setup.rule_experiments.faction_rules_off.insert(rule);
        }
        check_sack(s, c, vec![shoot(archers[0], at)], gold, true);
    }
}

#[test]
fn pooled_destruction_matches_full_turn_for_every_selected_land_unit() {
    for (pop, hp, n, guard, melee, destroyed) in [
        (2, 5, 3, None, true, true),
        (1, 5, 2, None, true, true),
        (2, 5, 2, None, true, false),
        (2, 0, 3, None, true, false),
        (2, 5, 3, Some(1), true, false),
        (2, 5, 3, Some(100), true, false),
        (2, 5, 3, None, false, true),
        (2, 0, 3, None, false, true),
        (2, 0, 1, None, false, false),
    ] {
        let (mut s, c, at, archers) = fallen(pop);
        s.cities.get_mut(&c).unwrap().hp = hp;
        if let Some(hp) = guard {
            let g = unit(&mut s, 1, UnitKind::Spearman, at);
            s.units.get_mut(&g).unwrap().hp = hp;
        }
        let mut orders: Vec<_> = archers[..n].iter().map(|a| shoot(*a, at)).collect();
        if melee {
            let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
            orders.push(Order::MoveUnit {
                unit: spear,
                to: at,
            });
        }
        assert_eq!(
            check_assault(s, c, orders, None, destroyed || melee),
            destroyed
        );
    }
    for hp in [50, 60, 70, 80, 90] {
        for reverse in [false, true] {
            let (mut s, c, at, archers) = fallen(1);
            s.cities.get_mut(&c).unwrap().hp = hp;
            let gun = unit(&mut s, 0, UnitKind::Artillery, at.neighbor(1));
            let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
            let mut orders = vec![shoot(archers[0], at), shoot(gun, at)];
            if reverse {
                orders.reverse();
            }
            orders.push(Order::MoveUnit {
                unit: spear,
                to: at,
            });
            assert_eq!(check_assault(s, c, orders, None, true), reverse, "HP {hp}");
        }
    }
}

#[test]
fn pooled_destruction_air_overkill_held_fire_and_interception() {
    for (pop, n, guard, ground, defence) in [
        (2, 3, true, false, false),
        (1, 1, false, false, false),
        (2, 1, false, true, false),
        (1, 1, false, false, true),
    ] {
        let (mut s, c, at, g, planes) = guarded(pop, 1, n);
        if !guard {
            s.units.remove(&g);
        }
        if defence {
            s.cities
                .get_mut(&c)
                .unwrap()
                .buildings
                .insert(crate::BuildingKind::AirDefence);
        }
        let mut orders = strikes(&planes, at);
        if ground {
            orders.extend(
                s.units
                    .values()
                    .filter(|u| u.kind == UnitKind::Archer)
                    .take(2)
                    .map(|u| shoot(u.id, at)),
            );
        }
        let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
        orders.push(Order::MoveUnit {
            unit: spear,
            to: at,
        });
        assert_eq!(check_assault(s, c, orders, None, true), !ground && !defence);
    }
}

#[test]
fn pooled_destruction_ignores_hidden_fighters_reinforcements_and_orders() {
    use crate::forecast::{AlongsideAttack, AttackMode, forecast_city_assault};
    let (mut s, c, at, g, planes) = guarded(1, 1, 1);
    s.units.remove(&g);
    let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
    let forecast = |s: &GameState| {
        let view = crate::view::player_view(s, PlayerId(0));
        let f = forecast_city_assault(
            &view,
            spear,
            at,
            AttackMode::Melee,
            &[AlongsideAttack {
                unit: planes[0],
                mode: AttackMode::Ranged,
            }],
        )
        .unwrap();
        assert!(f.city_destroyed);
        serde_json::to_string(&f).unwrap()
    };
    // Keep even the rival's army size fixed. Only its hidden positions and orders differ.
    let rear = s
        .cities
        .values()
        .find(|city| city.pos == hex(11, 0))
        .unwrap()
        .id;
    crate::rules::air::base_new(&mut s, rear, UnitKind::Fighter);
    let reserve = unit(&mut s, 1, UnitKind::Horseman, hex(11, 4));
    let forward = city(&mut s, 1, hex(9, 4), 1);
    let before = forecast(&s);
    let orders = two(strikes(&planes, at), vec![]);
    assert!(!crate::resolve_turn(&s, &orders).0.cities.contains_key(&c));
    let public = crate::view::player_view(&s, PlayerId(0));
    assert!(public.air_sightings.is_empty());
    s.aircraft.last_mut().unwrap().city = forward;
    s.units.get_mut(&reserve).unwrap().pos = hex(10, 4);
    goto(&mut s, reserve, at);
    assert!(
        !crate::view::player_view(&s, PlayerId(0))
            .units
            .iter()
            .any(|u| u.id == reserve)
    );
    assert!(
        serde_json::to_string(&public).unwrap()
            == serde_json::to_string(&crate::view::player_view(&s, PlayerId(0))).unwrap()
    );
    assert_eq!(before, forecast(&s));
    assert!(crate::resolve_turn(&s, &orders).0.cities.contains_key(&c));
}

#[test]
fn pooled_strikes_destroy_the_city_before_it_can_go_home() {
    use crate::forecast::{
        AlongsideAttack, AttackMode, forecast_air_strike, forecast_city_assault,
    };
    for pop in [2, 3] {
        let (mut s, id, at, _, planes) = guarded(pop, 1, 2);
        s.setup.rule_experiments.limited_wars = true;
        s.cities.get_mut(&id).unwrap().occupied_from = Some(PlayerId(0));
        let v = crate::player_view(&s, PlayerId(0));
        let strike = forecast_air_strike(&v, planes[0], at).unwrap();
        assert_eq!(strike.liberated_to, Some(PlayerId(0)));
        let alongside = [AlongsideAttack {
            unit: planes[0],
            mode: AttackMode::Ranged,
        }];
        let f = forecast_city_assault(&v, planes[1], at, AttackMode::Ranged, &alongside).unwrap();
        assert_eq!(f.city_destroyed, pop == 2);
        assert_eq!(f.liberated_to, (pop > 2).then_some(PlayerId(0)));
        let (next, events) =
            crate::rules::resolve_tactical_turn(&s, &two(strikes(&planes, at), vec![]));
        assert_eq!(
            next.cities.get(&id).map(|c| c.owner),
            f.liberated_to,
            "{events:?}"
        );
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityLiberated { .. })),
            pop > 2
        );
        let mut defended = v.clone();
        defended
            .cities
            .iter_mut()
            .find(|c| c.id == id)
            .unwrap()
            .has_air_defence = true;
        assert_eq!(
            forecast_air_strike(&defended, planes[0], at)
                .unwrap()
                .liberated_to,
            None
        );
        let f = forecast_city_assault(&defended, planes[1], at, AttackMode::Ranged, &alongside)
            .unwrap();
        assert_eq!(f.liberated_to, Some(PlayerId(0)));
        assert_eq!(f.shares.iter().filter(|s| s.intercepted).count(), 1);
    }
}
