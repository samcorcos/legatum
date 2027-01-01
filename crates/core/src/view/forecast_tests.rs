use super::tests::{P0, P1, P2, add_city, at, test_state};
use super::*;
use crate::events::Event;
use crate::game::spawn_unit;
use crate::orders::Order;
use crate::rules::cities::process_cities;

fn detail(state: &GameState, id: CityId) -> CityDetail {
    player_view(state, P0)
        .cities
        .into_iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .map(|d| (*d).clone())
        .unwrap()
}

fn queue(state: &mut GameState, id: CityId, unit: UnitKind) {
    let c = state.cities.get_mut(&id).unwrap();
    c.producing = Some(ProductionItem::Unit { unit });
    c.production_stored = 1_000;
    state.player_mut(P0).techs.extend(TechId::ALL);
}

#[test]
fn concurrent_settler_forecasts_use_costs_in_city_resolution_order() {
    let mut s = test_state(24, 16);
    add_city(&mut s, P2, at(20, 12), 1);
    let first = add_city(&mut s, P0, at(5, 5), 2);
    let second = add_city(&mut s, P0, at(12, 5), 2);
    s.turn = 100;
    for id in [first, second] {
        let c = s.cities.get_mut(&id).unwrap();
        c.producing = Some(ProductionItem::Unit {
            unit: UnitKind::Settler,
        });
        c.production_stored = 117;
        assert_eq!(
            detail(&s, id).yields.total.production,
            if id == first { 5 } else { 3 }
        );
    }
    assert_eq!(s.player(P0).settlers_trained, 0);
    let hash = s.hash();
    let first_forecast = detail(&s, first);
    let second_forecast = detail(&s, second);
    assert_eq!(s.hash(), hash, "forecasting must not mutate the game");
    // Two owned cities -> scale 1 (120) for the first Settler, scale 2 (170) for the second.
    assert_eq!(first_forecast.production_cost, Some(120));
    assert_eq!(first_forecast.turns_to_complete, Some(1));
    assert_eq!(second_forecast.production_cost, Some(170));
    assert_eq!(second_forecast.turns_to_complete, Some(18));
    let second_completion_turn = second_forecast.turns_to_complete.unwrap();

    let (next, events) = crate::rules::resolve_turn(&s, &BTreeMap::new());
    assert_eq!(next.player(P0).settlers_trained, 1);
    for (id, forecast) in [(first, first_forecast), (second, second_forecast)] {
        let completed = events.iter().any(|e| {
            matches!(e,
            Event::ProductionCompleted { city, .. } if *city == id)
        });
        assert_eq!(completed, forecast.turns_to_complete == Some(1));
        assert_eq!(next.cities[&id].producing.is_none(), completed);
        assert_eq!(
            next.cities[&id].production_stored,
            117 + forecast.yields.total.production
                - if completed {
                    forecast.production_cost.unwrap()
                } else {
                    0
                }
        );
    }
    assert_eq!(detail(&next, second).production_cost, Some(170));
    let mut next = next;
    for turn in 2..=second_completion_turn {
        let (resolved, events) = crate::rules::resolve_turn(&next, &BTreeMap::new());
        assert_eq!(
            events.iter().any(|e| matches!(e,
            Event::ProductionCompleted { city, .. } if *city == second)),
            turn == second_completion_turn,
            "turn {turn}"
        );
        next = resolved;
    }
    assert_eq!(next.player(P0).settlers_trained, 2);
}

#[test]
fn growth_forecast_uses_food_retained_after_settler_completion() {
    let mut s = test_state(16, 12);
    add_city(&mut s, P2, at(14, 10), 1);
    let pos = at(5, 5);
    let id = add_city(&mut s, P0, pos, 3);
    // Grassland center plus desert ring one: four food. The Settler's pop 3 to 2 loses nothing
    // here (ring one isn't grown), and the territory phase claims one grassland tile: six food.
    for h in pos.ring(1) {
        s.map.get_mut(h).unwrap().terrain = Terrain::Desert;
    }
    let c = s.cities.get_mut(&id).unwrap();
    c.food_stored = 60;
    c.producing = Some(ProductionItem::Unit {
        unit: UnitKind::Settler,
    });
    c.production_stored = 147;
    let (s, events) = crate::rules::resolve_turn(&s, &BTreeMap::new());
    assert!(events.iter().any(|e| matches!(e,
        Event::ProductionCompleted { city, .. } if *city == id)));
    assert_eq!(s.cities[&id].population, 2);
    assert_eq!(s.cities[&id].food_stored, 58);
    let forecast = detail(&s, id);
    assert_eq!(forecast.growth_threshold, 46);
    assert_eq!(forecast.yields.total.food, 6);
    assert_eq!(forecast.turns_to_grow, Some(1));

    let (next, events) = crate::rules::resolve_turn(&s, &BTreeMap::new());
    assert_eq!(next.cities[&id].population, 3);
    assert_eq!(next.cities[&id].food_stored, 14);
    assert!(events.iter().any(|e| matches!(e,
        Event::CityGrew { city, population: 3, .. } if *city == id)));
}

#[test]
fn stored_food_growth_forecast_respects_consumption_and_resistance() {
    for (food, stored, resistance, grows) in [
        (4, 45, 0, false),
        (4, 46, 0, true),
        (2, 46, 0, false),
        (2, 48, 0, true),
        (4, 58, 1, false),
    ] {
        let mut s = test_state(16, 12);
        let pos = at(5, 5);
        let id = add_city(&mut s, P0, pos, 2);
        for h in pos.within(1) {
            s.map.get_mut(h).unwrap().terrain = Terrain::Desert;
        }
        if food == 4 {
            s.map.get_mut(pos).unwrap().terrain = Terrain::Grassland;
        }
        let c = s.cities.get_mut(&id).unwrap();
        c.food_stored = stored;
        c.resistance = resistance;
        assert_eq!(
            detail(&s, id).turns_to_grow,
            grows.then_some(1),
            "food={food}, stored={stored}, resistance={resistance}"
        );
        let (next, _) = crate::rules::resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.cities[&id].population, if grows { 3 } else { 2 });
    }
}

#[test]
fn bankruptcy_forecast_matches_disband_and_report_without_mutating_state() {
    let mut s = test_state(16, 12);
    for kind in [UnitKind::Spearman, UnitKind::Pikeman, UnitKind::Pikeman] {
        spawn_unit(&mut s, P0, kind, at(2, 2));
    }
    let victim = UnitId(s.next_unit_id);
    spawn_unit(&mut s, P0, UnitKind::Settler, at(2, 2));
    spawn_unit(&mut s, P1, UnitKind::Pikeman, at(3, 2));
    spawn_unit(&mut s, P2, UnitKind::Pikeman, at(4, 2));
    s.player_mut(P0).gold = 1;
    let hash = s.hash();
    let view = player_view(&s, P0);
    assert_eq!(hash, s.hash());
    let forecast = view.economy.bankruptcy.clone().unwrap();
    assert_eq!(forecast.gold.total, -2);
    assert_eq!(
        forecast.gold.parts,
        vec![("Treasury".into(), 1), ("Unit upkeep".into(), -3)]
    );
    let disband = forecast.disband.unwrap();
    assert_eq!(
        disband.unit,
        Some(victim),
        "highest id breaks equal-cost ties"
    );
    assert_eq!(disband.kind, UnitKind::Pikeman);
    assert_eq!(disband.city, None);

    let mut events = Vec::new();
    process_cities(&mut s, &mut events);
    assert_eq!(s.player(P0).gold, 0);
    assert!(!s.units.contains_key(&victim));
    assert!(events.iter().any(
        |e| matches!(e, Event::UnitDisbanded { unit, owner, reason, .. }
        if *unit == victim && *owner == P0 && reason.contains("2 Gold short"))
    ));
}

#[test]
fn bankruptcy_requires_negative_treasury_not_just_negative_income() {
    let mut s = test_state(16, 12);
    for _ in 0..3 {
        spawn_unit(&mut s, P0, UnitKind::Spearman, at(2, 2));
    }
    for gold in [3, 4, 100] {
        s.player_mut(P0).gold = gold;
        assert!(player_view(&s, P0).economy.bankruptcy.is_none());
    }
    s.units.clear();
    s.player_mut(P0).gold = -1;
    let forecast = player_view(&s, P0).economy.bankruptcy.clone().unwrap();
    assert_eq!(forecast.gold.total, -1);
    assert!(forecast.disband.is_none());
    s.player_mut(P0).alive = false;
    assert!(player_view(&s, P0).economy.bankruptcy.is_none());
}

#[test]
fn bankruptcy_includes_completing_units_and_identifies_their_city() {
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 2);
    for _ in 0..4 {
        spawn_unit(&mut s, P0, UnitKind::Spearman, at(2, 2));
    }
    queue(&mut s, id, UnitKind::Pikeman);
    let iron = crate::industry::SupplyKind::Iron;
    crate::rules::test_support::stock(&mut s, P0, &[(iron, 10)]);
    s.player_mut(P0).gold = -economy::player_income(&s, P0).gold.total;
    assert!(s.player(P0).gold >= 0);
    let hash = s.hash();
    let view = player_view(&s, P0);
    assert_eq!(
        s.hash(),
        hash,
        "projection cannot allocate live ids or spend progress"
    );
    let forecast = view.economy.bankruptcy.clone().unwrap();
    // Five military units, two free: three Gold (no technology halves it any more).
    assert_eq!(forecast.gold.total, -3);
    assert!(
        forecast
            .gold
            .parts
            .contains(&("Upkeep of completing units".into(), -3))
    );
    let disband = forecast.disband.unwrap();
    assert_eq!(disband.unit, None, "never promise a future global id");
    assert_eq!(disband.city, Some(id));
    assert_eq!(disband.kind, UnitKind::Pikeman);
    let produced_id = UnitId(s.next_unit_id + 1);
    let mut events = Vec::new();
    process_cities(&mut s, &mut events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::UnitDisbanded { unit, .. } if *unit == produced_id))
    );
}

#[test]
fn idle_waste_uses_the_idle_cap_and_preserves_existing_overflow() {
    let mut s = test_state(16, 12);
    let pos = at(5, 5);
    let id = add_city(&mut s, P0, pos, 2);
    for h in pos.ring(1).into_iter().take(2) {
        s.map.get_mut(h).unwrap().terrain = Terrain::Forest;
    }
    let cap = crate::rules::cities::IDLE_PRODUCTION_CAP;
    for (stored, wasted) in [(cap - 7, 0), (cap - 2, 5), (cap, 7), (cap + 20, 7)] {
        s.cities.get_mut(&id).unwrap().production_stored = stored;
        let d = detail(&s, id);
        assert_eq!(d.yields.total.production, 7);
        assert_eq!(d.idle_production_cap, cap);
        assert_eq!(d.idle_production_waste, wasted);
        let mut next = s.clone();
        process_cities(&mut next, &mut Vec::new());
        assert_eq!(next.cities[&id].production_stored, stored + 7 - wasted);
    }
    s.cities.get_mut(&id).unwrap().resistance = 1;
    assert_eq!(detail(&s, id).idle_production_waste, 0);
    s.cities.get_mut(&id).unwrap().resistance = 0;
    queue(&mut s, id, UnitKind::Spearman);
    assert_eq!(detail(&s, id).idle_production_waste, 0);
}

#[test]
fn starvation_forecast_matches_the_turn_a_population_is_lost() {
    for stored in [0, 3, 7] {
        let mut s = test_state(16, 12);
        add_city(&mut s, P2, at(14, 10), 1);
        let id = add_city(&mut s, P0, at(5, 5), 3);
        for t in &mut s.map.tiles {
            t.terrain = Terrain::Desert;
        }
        s.cities.get_mut(&id).unwrap().food_stored = stored;
        let d = detail(&s, id);
        let surplus = d.yields.total.food - FOOD_PER_POP * 3;
        assert!(surplus < 0, "the fixture must starve (surplus {surplus})");
        let forecast = d
            .turns_to_starve
            .expect("a starving city forecasts its loss");
        let mut state = s.clone();
        let mut turns = 0;
        while state.cities[&id].population == 3 {
            state = crate::rules::resolve_turn(&state, &BTreeMap::new()).0;
            turns += 1;
            assert!(turns <= 50, "never starved");
        }
        assert_eq!(turns, forecast, "stored={stored}, surplus={surplus}");
    }
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 1);
    for t in &mut s.map.tiles {
        t.terrain = Terrain::Desert;
    }
    assert_eq!(
        detail(&s, id).turns_to_starve,
        None,
        "population 1 cannot shrink"
    );
    let c = s.cities.get_mut(&id).unwrap();
    c.population = 3;
    c.resistance = 2;
    assert_eq!(
        detail(&s, id).turns_to_starve,
        None,
        "resistance pauses growth"
    );
}

#[test]
fn heal_forecast_counts_turns_at_twenty_a_turn_and_flags_an_adjacent_enemy() {
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 2);
    let full = detail(&s, id);
    assert_eq!((full.turns_to_heal, full.heal_blocked), (None, false));
    for (hp, turns) in [(0, 10), (1, 10), (160, 2), (180, 1), (199, 1)] {
        s.cities.get_mut(&id).unwrap().hp = hp;
        assert_eq!(detail(&s, id).turns_to_heal, Some(turns), "{hp} HP");
    }
    s.cities.get_mut(&id).unwrap().hp = 100;
    assert!(!detail(&s, id).heal_blocked);
    spawn_unit(&mut s, P1, UnitKind::Spearman, at(6, 5));
    assert!(!detail(&s, id).heal_blocked, "a teammate is no threat");
    spawn_unit(&mut s, P2, UnitKind::Spearman, at(4, 5));
    assert!(detail(&s, id).heal_blocked);
}

#[test]
fn a_city_hit_on_the_turn_that_just_resolved_says_so() {
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 2);
    s.turn = 7;
    assert!(!detail(&s, id).attacked_last_turn, "never attacked");
    s.cities.get_mut(&id).unwrap().last_attacked_turn = Some(6);
    assert!(
        detail(&s, id).attacked_last_turn,
        "hit on turn 6, now turn 7"
    );
    s.cities.get_mut(&id).unwrap().last_attacked_turn = Some(5);
    assert!(
        !detail(&s, id).attacked_last_turn,
        "an older hit is not last turn's"
    );
    s.cities.get_mut(&id).unwrap().last_attacked_turn = Some(7);
    assert!(
        !detail(&s, id).attacked_last_turn,
        "this turn has not resolved yet"
    );
}

#[test]
fn a_city_taken_on_the_turn_that_just_resolved_is_not_under_attack() {
    // The hits that won the city were the new owner's own (issue #1645).
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 2);
    s.turn = 7;
    s.cities.get_mut(&id).unwrap().last_attacked_turn = Some(6);
    let name = s.cities[&id].name.clone();
    s.history
        .chronicle
        .push(crate::history::Chronicle::Captured {
            turn: 6,
            by: P0,
            from: P1,
            city: name.clone(),
        });
    assert!(
        !detail(&s, id).attacked_last_turn,
        "captured on turn 6: its own hits"
    );
    s.history.chronicle.pop();
    s.history
        .chronicle
        .push(crate::history::Chronicle::Captured {
            turn: 4,
            by: P0,
            from: P1,
            city: name,
        });
    assert!(
        detail(&s, id).attacked_last_turn,
        "held since turn 4, hit on turn 6"
    );
}

#[test]
fn population_unlocks_name_the_settler_and_gated_upgrades() {
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 1);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    assert_eq!(
        detail(&s, id).population_unlocks,
        vec![PopulationUnlock {
            population: data::SETTLER_MIN_POP,
            item: settler
        }]
    );
    s.player_mut(P0).techs.extend(TechId::ALL);
    s.cities
        .get_mut(&id)
        .unwrap()
        .buildings
        .insert(BuildingKind::Library);
    let unlocks = detail(&s, id).population_unlocks;
    assert!(unlocks.contains(&PopulationUnlock {
        population: 5,
        item: ProductionItem::Building {
            building: BuildingKind::University
        }
    }));
    assert!(
        unlocks
            .windows(2)
            .all(|w| w[0].population <= w[1].population)
    );
    assert!(unlocks.iter().all(|u| u.population > 1));
}

#[test]
fn settler_stall_accounts_for_growth_and_starvation_before_completion() {
    let mut s = test_state(16, 12);
    let id = add_city(&mut s, P0, at(5, 5), 1);
    // A population-1 city can't build a Settler at all: no stall forecast, no ETA; the city
    // banks it at resolution and asks for a new choice.
    queue(&mut s, id, UnitKind::Settler);
    assert_eq!(detail(&s, id).production_stall, None);
    assert_eq!(detail(&s, id).turns_to_complete, None);
    let mut next = s.clone();
    process_cities(&mut next, &mut Vec::new());
    assert!(next.cities[&id].producing.is_none());

    // A population-2 city that starves before completing stalls.
    for t in &mut s.map.tiles {
        t.terrain = Terrain::Desert;
    }
    let c = s.cities.get_mut(&id).unwrap();
    c.population = 2;
    c.food_stored = 0;
    assert_eq!(
        detail(&s, id).production_stall,
        Some(ProductionStall::Population {
            required: 2,
            available: 1
        })
    );
    s.cities.get_mut(&id).unwrap().production_stored = 0;
    assert_eq!(
        detail(&s, id).production_stall,
        None,
        "still accumulating production"
    );
}

#[test]
fn spawn_stall_matches_tile_rules_and_does_not_charge_future_upkeep() {
    let mut s = test_state(16, 12);
    let pos = at(5, 5);
    let id = add_city(&mut s, P0, pos, 2);
    queue(&mut s, id, UnitKind::Pikeman);
    let iron = crate::industry::SupplyKind::Iron;
    crate::rules::test_support::stock(&mut s, P0, &[(iron, 10)]);
    for h in pos.within(1) {
        spawn_unit(&mut s, P0, UnitKind::Spearman, h);
    }
    s.player_mut(P0).gold = -economy::player_income(&s, P0).gold.total;
    let d = detail(&s, id);
    assert_eq!(d.production_stall, Some(ProductionStall::SpawnBlocked));
    assert_eq!(d.turns_to_complete, None);
    assert!(player_view(&s, P0).economy.bankruptcy.is_none());
    let mut next = s.clone();
    process_cities(&mut next, &mut Vec::new());
    assert!(next.cities[&id].producing.is_some());

    let center = s.units.values().find(|u| u.pos == pos).unwrap().id;
    s.units.get_mut(&center).unwrap().kind = UnitKind::Settler;
    assert!(
        detail(&s, id).production_stall.is_none(),
        "military can share with a friendly civilian"
    );
    s.units.get_mut(&center).unwrap().owner = P2;
    assert_eq!(
        detail(&s, id).production_stall,
        Some(ProductionStall::SpawnBlocked),
        "enemy civilians block spawning"
    );
    s.units.remove(&center);
    s.map.get_mut(pos).unwrap().terrain = Terrain::Mountains;
    assert_eq!(
        detail(&s, id).production_stall,
        Some(ProductionStall::SpawnBlocked)
    );
    s.cities.get_mut(&id).unwrap().resistance = 1;
    assert_eq!(
        detail(&s, id).production_stall,
        None,
        "resistance is already reported separately"
    );
}

#[test]
fn forecasts_serialize_and_do_not_expose_other_empires_private_queues() {
    let mut s = test_state(16, 12);
    // A population-2 city on desert starves to 1 before its Settler can complete.
    for t in &mut s.map.tiles {
        t.terrain = Terrain::Desert;
    }
    let own = add_city(&mut s, P0, at(5, 5), 2);
    let ally = add_city(&mut s, P1, at(8, 5), 1);
    queue(&mut s, own, UnitKind::Settler);
    let before = player_view(&s, P0);
    s.cities.get_mut(&ally).unwrap().producing = Some(ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    });
    s.cities.get_mut(&ally).unwrap().production_stored = 1_000;
    let after = player_view(&s, P0);
    assert_eq!(
        before, after,
        "an ally's hidden build cannot change our forecast"
    );
    assert!(
        after
            .cities
            .iter()
            .find(|c| c.id == ally)
            .unwrap()
            .detail
            .is_none()
    );
    let json = serde_json::to_value(&after).unwrap();
    assert_eq!(
        json["cities"][0]["detail"]["production_stall"]["kind"],
        "Population"
    );
    assert_eq!(serde_json::from_value::<PlayerView>(json).unwrap(), after);
}

#[test]
fn switching_to_egyptian_construction_cannot_spend_the_network_harvest() {
    use crate::experiments::FactionRule;
    let mut s = test_state(24, 16);
    s.player_mut(P0).faction = Faction::Egypt;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::EgyptNile);
    let valley = add_city(&mut s, P0, at(5, 5), 1);
    let town = add_city(&mut s, P0, at(12, 5), 7);
    crate::roads::connect(&mut s.map, s.cities[&valley].pos, &[s.cities[&town].pos]);
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
    }
    let city = detail(&s, town);
    assert!(city.shared_food > 0);
    let mut isolated = s.clone();
    for tile in &mut isolated.map.tiles {
        tile.road = 0;
    }
    assert_eq!(city.building_rate, detail(&isolated, town).building_rate);
    let granary = ProductionItem::Building {
        building: BuildingKind::Granary,
    };
    let preview = city.options.iter().find(|o| o.item == granary).unwrap();
    let local = economy::city_yields_for(&s, &s.cities[&town], Some(granary));
    assert_eq!(preview.yields.total.food, local.total.food);
    s.cities.get_mut(&town).unwrap().producing = Some(granary);
    assert_eq!(detail(&s, town).shared_food, 0);
}

#[test]
fn the_food_breakdown_shows_what_a_city_sends_and_what_comes_back() {
    let mut s = test_state(24, 16);
    let a = add_city(&mut s, P0, at(5, 5), 1);
    let b = add_city(&mut s, P0, at(12, 5), 1);
    crate::roads::connect(&mut s.map, s.cities[&a].pos, &[s.cities[&b].pos]);
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
    }
    let flows = crate::food::forecast_flows(&s, P0, None);
    assert!(flows.values().any(|f| f.sent > 0 && f.received > 0));
    for id in [a, b] {
        let d = detail(&s, id);
        let row = |label: &str| {
            let mut rows = d.yields.sources.iter().filter(|s| s.label == label);
            rows.next().map_or(0, |s| s.yields.food)
        };
        assert_eq!(row("Sent by road"), -flows[&id].sent);
        assert_eq!(row("Received by road"), flows[&id].received);
        assert_eq!(d.shared_food, flows[&id].net());
        let sum: i32 = d.yields.sources.iter().map(|s| s.yields.food).sum();
        assert_eq!(sum, d.yields.total.food);
    }
}

/// The city's yields with nothing being built, before its empire's cities share Food by road.
fn local(d: &CityDetail) -> Yields {
    d.idle_yields.as_ref().unwrap().total - Yields::new(d.shared_food, 0, 0, 0)
}

#[test]
fn a_bought_building_gives_exactly_the_gain_its_row_showed() {
    use BuildingKind::*;
    let mut won_back = 0;
    let (mut nothing, mut shared, mut fertilized) = (false, false, false);
    let capital = at(2, 5);
    for (distance, population, late, wonder, road, item_running) in [
        (3, 5, false, false, false, None),
        (5, 1, false, false, false, None),
        (6, 5, false, false, true, Some(IndustryProject::Gold)),
        (8, 7, true, false, false, Some(IndustryProject::Science)),
        (9, 8, true, true, true, None),
        (12, 8, false, true, false, Some(IndustryProject::Gold)),
        (14, 6, true, false, true, None),
        (16, 6, false, false, false, None),
    ] {
        let mut s = test_state(24, 16);
        s.players[0].faction = Faction::India;
        s.setup.players[0].faction = Faction::India;
        s.setup.industry = late;
        s.setup.rule_experiments.industry = late;
        let center = at(2 + distance, 5);
        add_city(&mut s, P2, at(20, 14), 1);
        add_city(&mut s, P0, capital, 3);
        let id = add_city(&mut s, P0, center, population);
        let p = s.player_mut(P0);
        p.gold = 5_000;
        p.techs.insert(TechId::Currency);
        p.techs.insert(TechId::BronzeWorking);
        if late {
            p.techs.extend(TechId::ALL);
            p.stock.insert(crate::industry::SupplyKind::Niter, 50);
            p.stock.insert(crate::industry::SupplyKind::Coal, 50);
            economy::install_building(s.cities.get_mut(&id).unwrap(), Mill);
            for h in &center.neighbors()[..2] {
                s.map.get_mut(*h).unwrap().improved = true;
            }
            s.map.get_mut(center).unwrap().resource = Some(crate::Resource::Niter);
        }
        if road {
            crate::roads::connect(&mut s.map, capital, &[center]);
            for i in 0..s.map.len() {
                s.player_mut(P0).explored.set(i);
            }
        }
        if wonder {
            let i = s.map.index(center.within(1)[1]).unwrap();
            s.map.tiles[i].wonder = Some(crate::wonders::Wonder::ALL[0]);
        }
        s.cities.get_mut(&id).unwrap().producing =
            item_running.map(|project| ProductionItem::Project { project });
        // Let the new cities claim the land their people are owed, with enough Food stored that they
        // neither grow nor starve.
        let settle = |s: &mut GameState| {
            for c in s.cities.values_mut() {
                c.food_stored = data::growth_threshold(c.population) / 2;
            }
        };
        for _ in 0..3 {
            s = crate::resolve_turn(&s, &BTreeMap::new()).0;
            settle(&mut s);
        }
        let now = detail(&s, id);
        let gain_of = |building| {
            let item = ProductionItem::Building { building };
            now.options.iter().find(|o| o.item == item)?.gain.clone()
        };
        let Some(corruption) = &now.corruption else {
            assert!(distance <= 4, "{distance} tiles");
            continue;
        };
        assert_eq!(corruption.shares_food, road);
        assert_eq!(corruption.at_limit, distance > 14);
        let play = |orders: Vec<Order>| {
            let orders = [(P0, orders)].into_iter().collect();
            detail(&crate::resolve_turn(&s, &orders).0, id)
        };
        let without = play(Vec::new());
        // Nothing else changes in the city that turn, so the building explains the difference.
        assert_eq!(local(&without), local(&now), "{distance} tiles");
        let early = [Market, Workshop, Granary];
        let buildings: &[_] = if late {
            &[Market, Workshop, Roadworks, FertilizerWorks]
        } else {
            &early
        };
        for &building in buildings {
            let gain = gain_of(building).expect("a building's gain");
            let item = ProductionItem::Building { building };
            let with = play(vec![Order::BuyItem { city: id, item }]);
            assert!(with.buildings.contains(&building), "{building:?}");
            assert_eq!(
                local(&with) - local(&without),
                gain.total,
                "{building:?} at {distance} tiles"
            );
            // Its breakdown is the one the city will show, and adds up.
            let after = gain.after.as_ref().unwrap();
            let sum = (after.sources.iter()).fold(Yields::ZERO, |sum, s| sum + s.yields);
            assert_eq!((sum, after.total), (local(&with), local(&with)));
            // What it wins back is the fall in what the city loses. A running project changes that loss too.
            if item_running.is_none() {
                let lost = |d: &CityDetail| d.corruption.as_ref().map_or(Yields::ZERO, |c| c.lost);
                assert_eq!(lost(&without) - lost(&with), gain.won_back);
            }
            if building == Market {
                won_back += gain.won_back.food + gain.won_back.gold;
            }
            nothing |= gain.total == Yields::ZERO && building == Workshop;
            fertilized |= gain.total.food > 0 && building == FertilizerWorks;
            shared |= gain.total.food > 0 && corruption.shares_food;
        }
    }
    assert!(won_back > 0 && nothing && shared && fertilized);
}

#[test]
fn corruption_includes_what_later_bonuses_lose() {
    let mut s = test_state(24, 16);
    s.players[0].faction = Faction::India;
    add_city(&mut s, P0, at(2, 5), 3);
    let center = at(7, 5);
    let id = add_city(&mut s, P0, center, 2);
    // Delhi starts with 2 Gold and 4 Production before corruption.
    let tiles = center.neighbors();
    let uluru = tiles[0];
    s.map.get_mut(uluru).unwrap().terrain = Terrain::Desert;
    s.map.get_mut(tiles[1]).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(tiles[2]).unwrap().terrain = Terrain::Plains;
    let check = |s: &GameState, total: i32, lost: i32, expected: &[(&str, i32)]| {
        let d = detail(s, id);
        let hit = d.corruption.unwrap();
        let direct = d
            .yields
            .sources
            .iter()
            .find(|r| r.label.starts_with("Corruption:"))
            .unwrap();
        assert_eq!(
            (d.yields.total.gold, direct.yields.gold, hit.lost.gold),
            (total, -1, lost)
        );
        assert!(!hit.at_minimum);
        let extra = hit
            .reduced
            .iter()
            .fold(Yields::ZERO, |sum, r| sum + r.yields);
        assert_eq!(extra - direct.yields, hit.lost);
        let rows: Vec<_> = hit
            .reduced
            .iter()
            .map(|r| (r.label.as_str(), r.yields.gold))
            .collect();
        assert_eq!(rows, expected);
    };
    check(&s, 1, 1, &[]);
    s.map.get_mut(uluru).unwrap().wonder = Some(crate::wonders::Wonder::Uluru);
    check(&s, 2, 1, &[]);
    economy::install_building(s.cities.get_mut(&id).unwrap(), BuildingKind::Market);
    check(&s, 5, 2, &[("Uluru (+25%)", 1)]);
    // The project makes nothing from 3 Production. Its row disappears from the breakdown.
    s.cities.get_mut(&id).unwrap().producing = Some(ProductionItem::Project {
        project: IndustryProject::Gold,
    });
    check(
        &s,
        5,
        3,
        &[("Uluru (+25%)", 1), ("Gold project (25% of Production)", 1)],
    );
}

#[test]
fn only_a_human_view_of_an_indian_city_far_from_its_capital_shows_corruption() {
    let mut s = test_state(24, 16);
    s.players[0].faction = Faction::India;
    add_city(&mut s, P2, at(20, 14), 1);
    let capital = add_city(&mut s, P0, at(2, 5), 3);
    let near = add_city(&mut s, P0, at(6, 5), 3);
    let far = add_city(&mut s, P0, at(12, 5), 6);
    let furthest = add_city(&mut s, P0, at(19, 5), 6);
    assert_eq!(detail(&s, capital).corruption, None);
    assert_eq!(detail(&s, near).corruption, None);
    let hit = detail(&s, far).corruption.unwrap();
    assert_eq!(
        (hit.distance, hit.at_limit, hit.shares_food),
        (10, false, false)
    );
    assert!(hit.lost.food > 0 && hit.lost.gold >= 0);
    // At 17 tiles everything is lost but the minimum Production.
    let hit = detail(&s, furthest);
    let corruption = hit.corruption.unwrap();
    assert!(corruption.at_limit && corruption.at_minimum);
    assert!(corruption.reduced.is_empty());
    assert_eq!(hit.yields.total.production, 3);
    // Without the rule there is nothing to show.
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::IndiaCorruption);
    let far = detail(&s, far);
    assert_eq!(far.corruption, None);
    assert!((far.options.iter()).all(|o| o.gain.as_ref().is_none_or(|g| g.after.is_none())));
}
