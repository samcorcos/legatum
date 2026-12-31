//! Rules 141 and #4380: bombarding a fallen, empty city kills its population one hit at a time and
//! stops at 1. Nothing is carried off and no XP is earned.
use super::*;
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
fn a_volley_stops_at_one_population() {
    let (s, c, at, archers) = fallen(2);
    let gold = s.players[0].gold;
    let orders = two(archers.iter().map(|a| shoot(*a, at)).collect(), vec![]);
    let (mut next, events) = resolve_units(&s, &orders);
    assert_eq!(next.cities[&c].population, 1, "{events:#?}");
    assert_eq!(next.cities[&c].owner, PlayerId(1));
    assert!(events.iter().any(|e| matches!(e,
        Event::CityBombarded { city, population_lost: 1, population_left: 1, .. } if *city == c)));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityRazed { .. } | Event::CityCaptured { .. }))
    );
    assert_eq!(next.players[0].gold, gold, "nothing carried off");
    assert!(archers.iter().all(|a| next.units[a].xp == s.units[a].xp));
    // No kill and no city taken on the shooters' records either.
    crate::rules::battle_record::record(&mut next, &events);
    for a in &archers {
        let r = &next.units[a].record;
        assert_eq!((r.kills, r.cities), (0, 0), "{r:?}");
    }

    // At the floor a ground shot is still legal (it waits for a defender). It kills nobody, and the
    // event tells the report so.
    let (s, c, at, archers) = fallen(1);
    let orders = two(vec![shoot(archers[0], at)], vec![]);
    assert!(crate::rules::validate_orders(&s, PlayerId(0), &orders[&PlayerId(0)]).is_empty());
    let (next, events) = resolve_units(&s, &orders);
    assert_eq!(next.cities[&c].population, 1);
    assert!(events.iter().any(|e| matches!(e,
        Event::CityBombarded { city, population_lost: 0, population_left: 1, .. } if *city == c)));
    assert_ne!(next.cities[&c].last_attacked_turn, Some(s.turn));
}

/// A shot that can't hurt the city doesn't keep it at 0 health either.
#[test]
fn a_shot_at_the_last_population_does_not_stop_the_city_healing() {
    let healed = |pop: i32| {
        let (mut s, c, at, _) = fallen(pop);
        s.units.clear();
        let archer = unit(&mut s, 0, UnitKind::Archer, at.neighbor(0).neighbor(0));
        let orders = two(vec![shoot(archer, at)], vec![]);
        assert!(crate::rules::validate_orders(&s, PlayerId(0), &orders[&PlayerId(0)]).is_empty());
        crate::resolve_turn(&s, &orders).0.cities[&c].hp
    };
    assert_eq!(healed(1), crate::data::CITY_HEAL);
    assert_eq!(healed(3), 0, "a shot that kills population still does");
}

/// Shooting an empty city that can lose nothing more is no fight, so it opens no win (#4191). The hits of the same
/// volley that did something are.
#[test]
fn a_shot_that_does_nothing_is_not_a_fight() {
    let fought = |pop: i32, hp: i32, shots: usize| {
        let (mut s, c, at, archers) = fallen(pop);
        s.cities.get_mut(&c).unwrap().hp = hp;
        let orders = archers[..shots].iter().map(|a| shoot(*a, at)).collect();
        let (next, events) = crate::resolve_turn(&s, &two(orders, vec![]));
        let harmless = events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::Battle {
                        damage_to_defender: 0,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(next.cities[&c].population, 1, "{events:#?}");
        (!next.fought.is_empty(), harmless)
    };
    assert_eq!(fought(1, 0, 3), (false, 3), "nothing left to hit");
    assert_eq!(fought(2, 0, 3), (true, 2), "the first kills 1 population");
    assert_eq!(fought(1, 1, 3), (true, 2), "the first takes its health");
}

/// Every weapon in the game that fires at range, one kind at a time: three hits on a city of 2.
#[test]
fn no_ranged_weapon_takes_the_last_population_even_of_a_capital() {
    let mut land = 0;
    let mut air = 0;
    for kind in UnitKind::ALL {
        if crate::data::unit_stats(kind).ranged <= 0 {
            continue;
        }
        for capital in [false, true] {
            let (mut s, c, at, archers) = fallen(2);
            s.cities.get_mut(&c).unwrap().original_capital = capital;
            let orders = if crate::data::is_aircraft(kind) {
                air += 1;
                let base = city(&mut s, 0, hex(3, 5), 1);
                for _ in 0..3 {
                    crate::rules::air::base_new(&mut s, base, kind);
                }
                let planes: Vec<UnitId> = s.aircraft.iter().map(|a| a.id).collect();
                strikes(&planes, at)
            } else {
                land += 1;
                for a in archers {
                    s.units.get_mut(&a).unwrap().kind = kind;
                }
                archers.iter().map(|a| shoot(*a, at)).collect()
            };
            let (next, events) = resolve_units(&s, &two(orders, vec![]));
            assert_eq!(next.cities[&c].population, 1, "{kind:?}: {events:#?}");
            assert_eq!(next.cities[&c].owner, PlayerId(1), "{kind:?}");
        }
    }
    assert!(land >= 10 && air >= 6, "{land} land, {air} air");
}

#[test]
fn shots_and_strikes_together_stop_at_one_population() {
    // Two Bombers kill the garrison and carry on, then three Archers' held shots land.
    let (s, c, at, g, planes) = guarded(3, 1, 3);
    let mut orders = strikes(&planes, at);
    orders.extend(
        s.units
            .values()
            .filter(|u| u.kind == UnitKind::Archer)
            .map(|u| shoot(u.id, at)),
    );
    let (next, events) = resolve_units(&s, &two(orders, vec![]));
    assert!(!next.units.contains_key(&g), "{events:#?}");
    assert_eq!(next.cities[&c].population, 1, "{events:#?}");
}

#[test]
fn a_strike_that_could_do_nothing_is_refused_with_the_reason() {
    let refusal = |pop: i32, guard: bool, hp: i32| {
        let (mut s, c, at, g, planes) = guarded(pop, 100, 1);
        if !guard {
            s.units.remove(&g);
        }
        s.cities.get_mut(&c).unwrap().hp = hp;
        let refused = crate::rules::validate_orders(&s, PlayerId(0), &strikes(&planes, at));
        refused.into_iter().map(|e| e.message).next()
    };
    let reason = refusal(1, false, 0).expect("refused");
    assert!(
        reason.starts_with("Air strikes can't kill the last population of ")
            && reason.ends_with(". Move a melee unit in to take it."),
        "{reason}"
    );
    // Anything the strike can still hurt keeps it legal.
    for (pop, guard, hp) in [(2, false, 0), (1, true, 0), (1, false, 50)] {
        assert_eq!(refusal(pop, guard, hp), None, "{pop} {guard} {hp}");
    }
}

#[test]
fn a_ground_unit_takes_a_city_at_the_floor_and_can_raze_it() {
    let (mut s, c, at, archers) = fallen(1);
    let spear = unit(&mut s, 0, UnitKind::Spearman, at.neighbor(5));
    let walk = Order::MoveUnit {
        unit: spear,
        to: at,
    };
    // A shot fired the same turn does not spoil the capture.
    let (mut s, events) = crate::resolve_turn(&s, &two(vec![shoot(archers[0], at), walk], vec![]));
    assert_eq!(s.cities[&c].owner, PlayerId(0), "{events:#?}");
    let raze = Order::Raze {
        city: c,
        razing: true,
    };
    let mut razed = false;
    for _ in 0..crate::data::CAPTURE_RESISTANCE_TURNS + 3 {
        let legal = crate::rules::validate_orders(&s, PlayerId(0), std::slice::from_ref(&raze));
        let orders = if legal.is_empty() && !s.cities[&c].razing {
            vec![raze.clone()]
        } else {
            vec![]
        };
        let (next, events) = crate::resolve_turn(&s, &two(orders, vec![]));
        razed |= events
            .iter()
            .any(|e| matches!(e, Event::CityRazed { city, ordered: true, .. } if *city == c));
        s = next;
        if razed {
            break;
        }
    }
    assert!(razed && !s.cities.contains_key(&c));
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
    let (mut s, c, at, archers) = fallen(1);
    for (pop, lost) in [(1, 0), (2, 1), (4, 1)] {
        s.cities.get_mut(&c).unwrap().population = pop;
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
            (b.population, b.population_lost, b.camp),
            (pop, lost, false)
        );
    }
    let view = crate::view::player_view(&s, PlayerId(0));
    let melee = crate::forecast::forecast_attack_mode(
        &view,
        archers[0],
        at,
        crate::forecast::AttackMode::Melee,
    );
    assert!(melee.is_none_or(|f| f.bombard.is_none()));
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
fn overkill_stops_at_one_population() {
    let (s, c, at, _, planes) = guarded(2, 1, 3);
    let (next, events) = resolve_units(&s, &two(strikes(&planes, at), vec![]));
    assert_eq!(next.cities[&c].population, 1, "{events:#?}");
    assert!(events.iter().any(|e| matches!(e,
        Event::CityBombarded { city, population_lost: 1, population_left: 1, overkill: 1, .. }
            if *city == c)));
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
    let (s, _, at, _, planes) = guarded(2, 1, 1);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_air_strike(&view, planes[0], at).expect("a forecast");
    assert!(f.bombard.is_none(), "the garrison is the target");
    let spill = f.spill.expect("a spill line");
    assert_eq!((spill.population, spill.population_lost), (2, 1));
    // Nobody left to lose: no spill.
    let (s, _, at, _, planes) = guarded(1, 1, 1);
    let view = crate::view::player_view(&s, PlayerId(0));
    let f = crate::forecast::forecast_air_strike(&view, planes[0], at).unwrap();
    assert!(f.spill.is_none());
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

fn check_assault(s: GameState, c: CityId, orders: Vec<Order>, expected: Option<i32>, falls: bool) {
    use crate::forecast::{
        AlongsideAttack, AttackMode, CityAssaultForecast, forecast_city_assault,
    };
    let me = PlayerId(0);
    let to = s.cities[&c].pos;
    let (next, events) = crate::resolve_turn(&s, &two(orders.clone(), vec![]));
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
        assert_eq!(
            f.capture_chance,
            if falls { 100 } else { 0 },
            "{orders:?}: {f:?}"
        );
        let json = serde_json::to_value(&f).unwrap();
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
}

#[test]
fn pooled_sack_after_ground_fire_and_held_shots() {
    for (pop, hp, n, gold) in [
        (4, 5, 0, Some(240)),
        (4, 5, 1, Some(240)),
        (4, 5, 2, Some(180)),
        (4, 5, 3, Some(120)),
        (2, 5, 3, Some(60)),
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
        check_sack(s, c, orders, Some(60), true);
    }
}

#[test]
fn pooled_sack_after_air_overkill_interception_and_surviving_garrison() {
    for (pop, hp, n, defence, gold) in [
        (5, 1, 1, false, Some(240)),
        (5, 1, 3, false, Some(120)),
        (2, 1, 3, false, Some(60)),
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
fn a_pooled_volley_leaves_a_city_to_capture() {
    for (pop, hp, n, guard, melee) in [
        (2, 5, 3, None, true),
        (1, 5, 2, None, true),
        (2, 5, 2, None, true),
        (2, 0, 3, None, true),
        (2, 5, 3, Some(1), true),
        (2, 5, 3, Some(100), true),
        (2, 5, 3, None, false),
        (2, 0, 3, None, false),
        (1, 0, 2, None, false),
        (2, 0, 1, None, false),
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
        check_assault(s, c, orders, None, melee);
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
            check_assault(s, c, orders, None, true);
        }
    }
}

#[test]
fn a_pooled_air_volley_leaves_a_city_to_capture() {
    for (pop, n, guard, ground, defence) in [
        (2, 3, true, false, false),
        (3, 1, false, false, false),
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
        check_assault(s, c, orders, None, true);
    }
}

#[test]
fn pooled_population_loss_ignores_hidden_fighters_reinforcements_and_orders() {
    use crate::forecast::{AlongsideAttack, AttackMode, forecast_city_assault};
    let (mut s, c, at, g, planes) = guarded(2, 1, 1);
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
        assert_eq!(f.shares.iter().map(|s| s.population).sum::<u32>(), 1);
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
    let bombarded = |s: &GameState| {
        let (_, events) = crate::resolve_turn(s, &orders);
        events
            .iter()
            .any(|e| matches!(e, Event::CityBombarded { city, .. } if *city == c))
    };
    assert!(bombarded(&s));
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
    assert!(!bombarded(&s));
}

#[test]
fn pooled_strikes_always_leave_a_city_to_go_home() {
    use crate::forecast::{
        AlongsideAttack, AttackMode, forecast_air_strike, forecast_city_assault,
    };
    for pop in [1, 2, 3] {
        let (mut s, id, at, _, planes) = guarded(pop, 1, 2);
        s.cities.get_mut(&id).unwrap().occupied_from = Some(PlayerId(0));
        let v = crate::player_view(&s, PlayerId(0));
        let strike = forecast_air_strike(&v, planes[0], at).unwrap();
        assert_eq!(strike.liberated_to, Some(PlayerId(0)));
        let alongside = [AlongsideAttack {
            unit: planes[0],
            mode: AttackMode::Ranged,
        }];
        let f = forecast_city_assault(&v, planes[1], at, AttackMode::Ranged, &alongside).unwrap();
        assert_eq!(f.liberated_to, Some(PlayerId(0)));
        let (next, events) =
            crate::rules::resolve_tactical_turn(&s, &two(strikes(&planes, at), vec![]));
        assert_eq!(
            next.cities.get(&id).map(|c| c.owner),
            f.liberated_to,
            "{events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityLiberated { .. }))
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
