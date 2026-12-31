//! Recursive AI again (`recursive_ai`, #3766): what a step costs, when it lands, and what the
//! Science does meanwhile.

use crate::events::Event;
use crate::industry::SupplyKind::Microchips;
use crate::orders::Order;
use crate::recursive_ai::{self, Repeats};
use crate::rules::test_support::{city, hex, stock, war_game};
use crate::state::GameState;
use crate::stockpile::{self, held};
use crate::types::*;
use crate::{economy, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const AGAIN: Order = Order::SetResearch {
    tech: TechId::RecursiveAi,
};
const DRONE: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::CombatDrone,
};

/// `faction` knows every technology, holds `chips` Microchips and has two cities.
fn done(faction: Faction, chips: i32) -> (GameState, CityId, CityId) {
    let mut s = war_game(7, 24, 20, &[(faction, 0), (Faction::Switzerland, 1)]);
    s.setup.rule_experiments.industry = true;
    let a = city(&mut s, 0, hex(4, 4), 8);
    let b = city(&mut s, 0, hex(4, 10), 6);
    city(&mut s, 1, hex(19, 15), 3);
    s.player_mut(P0).techs.extend(TechId::ALL);
    s.cities.get_mut(&a).unwrap().buildings =
        [BuildingKind::Factory, BuildingKind::ResearchLab].into();
    stock(&mut s, P0, &[(Microchips, chips)]);
    (s, a, b)
}

fn play(s: &GameState, orders: &[Order]) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::from([(P0, orders.to_vec())]))
}

fn refused(s: &GameState, orders: &[Order]) -> Vec<usize> {
    let errors = validate_orders(s, P0, orders);
    errors.iter().map(|e| e.index).collect()
}

fn chips(s: &GameState) -> i32 {
    held(s.player(P0), Microchips)
}

fn cost(s: &GameState) -> i32 {
    recursive_ai::cost(s.setup.rule_experiments)
}

/// Whether the yields or the treasury show any Science converted.
fn converts(s: &GameState) -> bool {
    economy::player_income(s, P0)
        .gold
        .parts
        .iter()
        .any(|(l, _)| l.starts_with("Research after the last technology"))
        || s.cities_of(P0).any(|c| {
            let y = economy::city_yields(s, c);
            y.sources
                .iter()
                .any(|x| x.label.starts_with("Science conversion"))
        })
}

#[test]
fn each_step_adds_ten_points_of_production_on_the_same_base() {
    let (mut s, a, _) = done(Faction::Switzerland, 0);
    let production = |s: &GameState| economy::city_yields(s, &s.cities[&a]).total.production;
    let with = production(&s);
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    let base = production(&s);
    assert_eq!(with, base + base * 10 / 100);
    s.player_mut(P0).techs.insert(TechId::RecursiveAi);
    for repeats in 1..=12 {
        s.player_mut(P0).recursive_ai.done = repeats;
        assert_eq!(production(&s), base + base * 10 * (1 + repeats) / 100);
    }
}

#[test]
fn a_step_pays_its_chips_once_and_carries_spare_science() {
    let (mut s, _, _) = done(Faction::Switzerland, 75);
    let science = economy::player_income(&s, P0).science.total;
    assert!(science > 0);
    s.player_mut(P0).science_stored = cost(&s) - 2 * science + 1;
    let (first, events) = play(&s, &[AGAIN]);
    assert_eq!(chips(&first), 45);
    assert!(first.player(P0).recursive_ai.under_way);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::RecursiveAiAgain { .. }))
    );
    // It can't be started again, nor stopped by choosing something else.
    assert_eq!(refused(&first, &[AGAIN]), [0]);
    let clear = Order::SetResearchQueue { techs: vec![] };
    let (second, events) = play(&first, &[clear]);
    assert!(events.contains(&Event::RecursiveAiAgain {
        player: P0,
        percent: 20
    }));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::TechResearched { .. }))
    );
    assert_eq!(
        second.player(P0).recursive_ai,
        Repeats {
            done: 1,
            under_way: false
        }
    );
    assert_eq!(second.player(P0).science_stored, 1);
    assert_eq!(chips(&second), 45);
    // Nothing is stored once it is done, and the next step costs the same.
    let (third, _) = play(&second, &[]);
    assert_eq!(third.player(P0).science_stored, 1);
    let again = player_view(&third, P0).research.again.clone().unwrap();
    assert_eq!((again.percent, again.cost), (20, cost(&third)));
    assert_eq!(again.blocker, None);
}

#[test]
fn thirty_chips_pay_for_a_step_or_a_weapon_but_not_both() {
    let (mut s, a, _) = done(Faction::Switzerland, 30);
    let drone = Order::SetProduction {
        city: a,
        item: DRONE,
    };
    assert_eq!(refused(&s, &[AGAIN, AGAIN]), [1]);
    for orders in [[AGAIN, drone.clone()], [drone.clone(), AGAIN]] {
        assert_eq!(refused(&s, &orders), [1]);
        let (after, _) = play(&s, &orders);
        let builds = after.cities[&a].producing == Some(DRONE);
        assert_ne!(after.player(P0).recursive_ai.under_way, builds);
        assert_eq!(chips(&after), if builds { 30 } else { 0 });
    }
    // Chips set aside for a build are not free, until the city builds something else.
    s.cities.get_mut(&a).unwrap().producing = Some(DRONE);
    assert_eq!(stockpile::free(&s, P0, Microchips, None), 0);
    let reason = recursive_ai::blocker(&s, P0).unwrap();
    assert!(reason.contains("Microchips"), "{reason}");
    assert_eq!(refused(&s, &[AGAIN]), [0]);
    let switch = Order::SetProduction {
        city: a,
        item: ProductionItem::Project {
            project: IndustryProject::Gold,
        },
    };
    assert_eq!(refused(&s, &[switch, AGAIN]), [0; 0]);
}

#[test]
fn no_science_is_converted_from_the_start_through_the_turn_it_is_done() {
    for (faction, to) in [
        (Faction::Switzerland, ScienceConversion::Gold),
        (Faction::Switzerland, ScienceConversion::Food),
        (Faction::Switzerland, ScienceConversion::Production),
        (Faction::Inca, ScienceConversion::Food),
        (Faction::Inca, ScienceConversion::Production),
    ] {
        let (mut s, _, _) = done(faction, 30);
        s.player_mut(P0).science_conversion = to;
        assert!(converts(&s), "{faction:?} {to:?}");
        // One turn is enough, so it starts and is done in the same turn.
        s.player_mut(P0).science_stored = cost(&s);
        let gold = s.player(P0).gold;
        let science = economy::player_income(&s, P0).science.total;
        let income = economy::player_income(&s, P0).gold.total;
        let (after, _) = play(&s, &[AGAIN]);
        assert_eq!(after.player(P0).recursive_ai.done, 1);
        if (faction, to) == (Faction::Switzerland, ScienceConversion::Gold) {
            let (plain, _) = play(&s, &[]);
            assert!(income > 0);
            assert_eq!(
                plain.player(P0).gold - after.player(P0).gold,
                science / 2,
                "started with {gold}"
            );
        }
        let mut under_way = s.clone();
        under_way.player_mut(P0).recursive_ai.under_way = true;
        assert!(!converts(&under_way), "{faction:?} {to:?}");
        // The choice made before applies again.
        assert_eq!(after.player(P0).science_conversion, to);
        assert!(converts(&after), "{faction:?} {to:?}");
    }
    let (s, _, _) = done(Faction::Inca, 30);
    let gold = Order::SetScienceConversion {
        to: ScienceConversion::Gold,
    };
    assert_eq!(refused(&s, &[gold]), [0]);
}

#[test]
fn egypt_builds_faster_with_its_surplus_food() {
    let (mut s, a, _) = done(Faction::Egypt, 0);
    s.cities.get_mut(&a).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Walls,
    });
    // Enough Food for a surplus.
    s.cities.get_mut(&a).unwrap().population = 2;
    let progress = |s: &GameState| economy::city_yields(s, &s.cities[&a]).total.production;
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    let base = progress(&s);
    assert!(base >= 10, "{base}");
    s.player_mut(P0).techs.insert(TechId::RecursiveAi);
    assert_eq!(progress(&s), base + base * 10 / 100);
    s.player_mut(P0).recursive_ai.done = 2;
    assert_eq!(progress(&s), base + base * 30 / 100);
    // Growing instead gets nothing.
    s.cities.get_mut(&a).unwrap().producing = Some(ProductionItem::Project {
        project: IndustryProject::Grow,
    });
    assert_eq!(progress(&s), 0);
}

#[test]
fn an_empire_without_chips_finishes_the_tree_and_converts_its_science() {
    let (mut s, _, _) = done(Faction::Switzerland, 0);
    let player = s.player_mut(P0);
    player.techs.remove(&TechId::RecursiveAi);
    player.researching = Some(TechId::RecursiveAi);
    player.science_stored = 2_000;
    let (after, events) = play(&s, &[]);
    assert!(events.contains(&Event::TechResearched {
        player: P0,
        tech: TechId::RecursiveAi
    }));
    assert_eq!(chips(&after), 0);
    assert_eq!(after.player(P0).recursive_ai, Repeats::default());
    assert!(converts(&after));
    let again = player_view(&after, P0).research.again.clone().unwrap();
    assert!(again.blocker.unwrap().contains("Microchips"));
    assert_eq!(refused(&after, &[AGAIN]), [0]);
}

#[test]
fn the_first_research_is_discounted_and_a_repeat_is_not() {
    let (mut s, _, _) = done(Faction::Switzerland, 30);
    s.player_mut(PlayerId(1)).techs.insert(TechId::RecursiveAi);
    assert_eq!(
        player_view(&s, P0).research.again.clone().unwrap().cost,
        crate::eras::tech_def(s.setup.rule_experiments, TechId::RecursiveAi).cost
    );
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    crate::rules::test_support::join_by_road(&mut s);
    assert!(economy::tech_cost(&s, P0, TechId::RecursiveAi).total < cost(&s));
    assert_eq!(player_view(&s, P0).research.again, None);
}

#[test]
fn the_older_rules_have_no_repeat() {
    let (mut s, a, _) = done(Faction::Switzerland, 30);
    s.setup.rule_experiments.industry = false;
    assert_eq!(player_view(&s, P0).research.again, None);
    assert_eq!(refused(&s, &[AGAIN]), [0]);
    let production = |s: &GameState| economy::city_yields(s, &s.cities[&a]).total.production;
    let with = production(&s);
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    let base = production(&s);
    assert_eq!(with, base + base * 20 / 100);
}

#[test]
fn the_view_forecasts_the_real_gain_and_the_turn_it_is_done() {
    let (mut s, _, _) = done(Faction::Switzerland, 30);
    let production = |s: &GameState| -> i32 {
        s.cities_of(P0)
            .map(|c| economy::city_yields(s, c).total.production)
            .sum()
    };
    let science = economy::player_income(&s, P0).science.total;
    s.player_mut(P0).science_stored = cost(&s) - 3 * science;
    let again = player_view(&s, P0).research.again.clone().unwrap();
    assert_eq!(again.turns, Some(3));
    let before = production(&s);
    let mut stepped = s.clone();
    stepped.player_mut(P0).recursive_ai.done = 1;
    assert_eq!(again.gain, production(&stepped) - before);
    let (mut now, _) = play(&s, &[AGAIN]);
    let research = player_view(&now, P0).research;
    assert_eq!(research.current, Some(TechId::RecursiveAi));
    assert_eq!(research.cost, Some(cost(&s)));
    for _ in 0..2 {
        assert!(now.player(P0).recursive_ai.under_way);
        now = play(&now, &[]).0;
    }
    assert_eq!(now.player(P0).recursive_ai.done, 1);
}

#[test]
fn a_saved_game_keeps_the_steps_and_an_unused_one_adds_nothing() {
    let (s, _, _) = done(Faction::Switzerland, 30);
    assert!(
        !serde_json::to_string(&s)
            .unwrap()
            .contains("\"recursive_ai\"")
    );
    let (started, _) = play(&s, &[AGAIN]);
    let json = serde_json::to_string(&started).unwrap();
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.hash(), started.hash());
    assert_eq!(play(&loaded, &[]).0.hash(), play(&started, &[]).0.hash());
    assert_eq!(crate::validation::check_state(&started), Ok(()));
    type Damage = fn(&mut GameState);
    let breaks: [(&str, Damage); 5] = [
        ("fewer than none", |s| {
            s.player_mut(P0).recursive_ai.done = -1
        }),
        ("too many", |s| {
            s.player_mut(P0).recursive_ai.done = recursive_ai::MAX_STEPS + 1
        }),
        ("one more than the most", |s| {
            s.player_mut(P0).recursive_ai.done = recursive_ai::MAX_STEPS
        }),
        ("older rules", |s| s.setup.rule_experiments.industry = false),
        ("a technology missing", |s| {
            s.player_mut(P0).techs.remove(&TechId::Writing);
        }),
    ];
    for (case, damage) in breaks {
        let mut broken = started.clone();
        damage(&mut broken);
        let error = crate::validation::check_state(&broken).unwrap_err();
        assert!(error.contains("Recursive AI"), "{case}: {error}");
    }
}
