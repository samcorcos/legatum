use crate::fixture::{ENEMY, ME, ViewBuilder, off};
use crate::{Brain, ScriptedBrain};
use legatum_core::*;
use std::collections::BTreeMap;

#[test]
#[ignore = "Two full games for the Colonies playtest"]
fn colonies_race_under_fog() {
    let mut colonies = 0;
    for seed in [42, 4035] {
        let mut setup = GameSetup::all_ai(seed);
        setup.width = legatum_core::colonies::map_width(setup.width, true);
        setup.industry = true;
        setup.rule_experiments.colonies = true;
        setup.barbarians = true;
        let mut state = new_game(&setup);
        let mut brains: Vec<_> = setup
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                ScriptedBrain::with_difficulty(
                    p.faction,
                    seed + i as u64,
                    PlayerId(i as u8),
                    AiDifficulty::Normal,
                )
            })
            .collect();
        let mut opened = None;
        let mut landed = None;
        while !state.finished && state.turn <= 180 {
            let mut orders = BTreeMap::new();
            for (i, b) in brains.iter_mut().enumerate() {
                let p = PlayerId(i as u8);
                if !state.player(p).alive {
                    continue;
                }
                if state.can_cross_ocean(p) {
                    opened.get_or_insert(state.turn);
                }
                if state.units.values().any(|u| {
                    u.owner == p
                        && state.overseas(u.pos)
                        && state.map.get(u.pos).unwrap().terrain.is_land()
                }) {
                    landed.get_or_insert(state.turn);
                }
                orders.insert(p, b.plan(&player_view(&state, p)));
            }
            (state, _) = resolve_turn(&state, &orders);
            if state.cities.values().any(|c| state.overseas(c.pos)) {
                break;
            }
        }
        eprintln!(
            "seed {seed} opened {opened:?} landed {landed:?} end {}",
            state.turn
        );
        colonies += usize::from(state.cities.values().any(|c| state.overseas(c.pos)));
    }
    assert_eq!(colonies, 2);
}

/// The other seat of `eight_cities`.
const RIVAL: PlayerId = PlayerId(1);

/// Our empire of eight cities on open ground: five by hand and three in one province.
fn eight_cities() -> GameState {
    let mut setup = GameSetup::all_ai(19);
    setup.width = 40;
    setup.height = 26;
    setup.barbarians = false;
    setup.players.truncate(2);
    setup.players[0].faction = Faction::Switzerland;
    setup.players[1].faction = Faction::Germany;
    let map = legatum_core::state::Map::new(40, 26, Terrain::Grassland);
    let mut s = legatum_core::game::blank_game(&setup, map);
    for tech in [TechId::BronzeWorking, TechId::Currency, TechId::Writing] {
        s.player_mut(ME).techs.insert(tech);
    }
    s.player_mut(ME).gold = 2000;
    let mut found = |owner, col, row| {
        let settler =
            legatum_core::game::spawn_unit(&mut s, owner, UnitKind::Settler, off(col, row));
        legatum_core::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
    };
    for i in 0..8 {
        found(ME, 4 + 5 * (i % 4), 5 + 5 * (i / 4));
    }
    found(RIVAL, 34, 20);
    for i in 0..12 {
        let at = off(4 + 5 * (i % 4), 6 + 5 * (i / 4));
        legatum_core::game::spawn_unit(&mut s, ME, UnitKind::Spearman, at);
    }
    resolve_turn(&s, &BTreeMap::new()).0
}

fn province_view() -> PlayerView {
    let mut v = ViewBuilder::new(24, 18)
        .known_techs(&[TechId::BronzeWorking, TechId::Currency, TechId::Writing])
        .city(1, ME, off(5, 8), 4)
        .city(2, ME, off(12, 8), 3)
        .build();
    let d = v.cities[1].detail.as_mut().unwrap();
    d.province = Some(0);
    d.governed = true;
    d.producing = Some(LIBRARY);
    v.provinces.hand_run = vec![CityId(1)];
    v.provinces.provinces = vec![Province {
        id: 0,
        name: "Aargau".into(),
        focus: ProvinceFocus::Balanced,
        cities: vec![CityId(2)],
    }];
    v
}

const LIBRARY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Library,
};
const MARKET: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Market,
};
const SPEARMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Spearman,
};
const GOLD: ProductionItem = ProductionItem::Project {
    project: IndustryProject::Gold,
};

/// What is left of `item` ordered in city 2 while it makes `producing`.
fn left(producing: ProductionItem, governed: bool, item: Option<ProductionItem>) -> Vec<Order> {
    let mut v = province_view();
    let d = v.cities[1].detail.as_mut().unwrap();
    d.producing = Some(producing);
    d.governed = governed;
    let mut p = crate::fixture::planner(&v, 7);
    p.orders.extend(item.map(set));
    p.leave_to_governors();
    p.orders
}

fn set(item: ProductionItem) -> Order {
    Order::SetProduction {
        city: CityId(2),
        item,
    }
}

fn hand_back() -> Vec<Order> {
    vec![Order::SetProductionQueue {
        city: CityId(2),
        queue: Vec::new(),
    }]
}

#[test]
fn normal_ai_leaves_province_cities_to_their_governor() {
    let mut s = eight_cities();
    assert_eq!(s.player(ME).provinces.hand_run.len(), 5);
    assert_eq!(s.player(ME).provinces.provinces.len(), 1);
    let mut brain =
        ScriptedBrain::with_difficulty(Faction::Switzerland, 3, ME, AiDifficulty::Normal);
    let mut developed = 0;
    for _ in 0..40 {
        let v = player_view(&s, ME);
        let orders = brain.orders(&v);
        for o in &orders {
            let (Order::SetProduction { city, item } | Order::BuyItem { city, item }) = o else {
                continue;
            };
            let c = v.cities.iter().find(|c| c.id == *city).unwrap();
            assert!(
                !super::governor_decides(&v, c, *item),
                "turn {}: {o:?}",
                s.turn
            );
            if matches!(o, Order::SetProduction { .. }) {
                let d = c.detail.as_ref().unwrap();
                assert!(
                    d.province.is_none() || d.governed || d.producing != Some(*item),
                    "{o:?}"
                );
            }
        }
        let (next, events) = resolve_turn(&s, &BTreeMap::from([(ME, orders)]));
        let refused: Vec<_> = (events.iter())
            .filter(|e| matches!(e, Event::OrderFailed { player, .. } if *player == ME))
            .collect();
        assert!(refused.is_empty(), "{refused:?}");
        developed += (events.iter())
            .filter(|e| {
                matches!(e, Event::ProductionCompleted { city, item, .. }
                    if v.cities.iter().any(|c| c.id == *city && super::governor_decides(&v, c, *item)))
            })
            .count();
        s = next;
    }
    assert!(developed >= 3, "the governor finished {developed} builds");
}

#[test]
fn normal_ai_trains_a_defender_in_a_threatened_province_city() {
    let mut v = province_view();
    v.economy.gold = 0;
    let at = off(12, 8).neighbors()[0];
    let raiders = ViewBuilder::new(24, 18)
        .unit(90, ENEMY, UnitKind::Horseman, at)
        .unit(91, ENEMY, UnitKind::Horseman, at.neighbors()[0])
        .build();
    v.units = raiders.units.clone();
    let orders =
        ScriptedBrain::with_difficulty(v.faction_of(ME), 7, ME, AiDifficulty::Normal).orders(&v);
    assert!(
        orders.iter().any(|o| matches!(o,
            Order::SetProduction { city: CityId(2), item: ProductionItem::Unit { unit } }
                if data::unit_stats(*unit).military)),
        "{orders:?}"
    );
}

#[test]
fn ai_takes_the_first_replacement_only_when_asked() {
    let mut v = province_view();
    v.provinces.replacements = vec![CityId(2)];
    for offer in [true, false] {
        v.provinces.offer = offer;
        let mut p = crate::fixture::planner(&v, 7);
        p.plan_provinces();
        let run = Order::RunByHand {
            city: Some(CityId(2)),
        };
        assert_eq!(p.orders.contains(&run), offer);
    }
}

/// Taking a province's only city ends the province, so its new focus must come first.
#[test]
fn a_focus_goes_before_the_replacement_that_ends_its_province() {
    let mut v = province_view();
    v.provinces.replacements = vec![CityId(2)];
    v.provinces.offer = true;
    v.economy.gold_per_turn.total = -1;
    let mut p = crate::fixture::planner(&v, 7);
    p.plan_provinces();
    let focus = Order::SetProvinceFocus {
        province: 0,
        focus: ProvinceFocus::Gold,
    };
    let city = Some(CityId(2));
    assert_eq!(p.orders, [focus, Order::RunByHand { city }]);
}

#[test]
fn a_province_earns_gold_until_there_is_some_to_spare() {
    let mut v = province_view();
    for (income, now, want) in [
        (-1, ProvinceFocus::Balanced, ProvinceFocus::Gold),
        (5, ProvinceFocus::Balanced, ProvinceFocus::Balanced),
        (5, ProvinceFocus::Gold, ProvinceFocus::Gold),
        (10, ProvinceFocus::Gold, ProvinceFocus::Balanced),
    ] {
        v.economy.gold_per_turn.total = income;
        v.provinces.provinces[0].focus = now;
        let mut p = crate::fixture::planner(&v, 7);
        p.plan_provinces();
        let order = Order::SetProvinceFocus {
            province: 0,
            focus: want,
        };
        assert_eq!(p.orders, if want == now { vec![] } else { vec![order] });
    }
}

#[test]
fn orders_in_a_province_city_keep_to_what_is_the_ais() {
    // The governor's own build goes on, with its boost.
    assert_eq!(left(LIBRARY, true, Some(LIBRARY)), []);
    assert_eq!(left(LIBRARY, true, Some(MARKET)), []);
    assert_eq!(left(GOLD, true, None), []);
    // Units are the AI's to order, once.
    assert_eq!(left(LIBRARY, true, Some(SPEARMAN)), [set(SPEARMAN)]);
    assert_eq!(left(SPEARMAN, false, Some(SPEARMAN)), []);
    assert_eq!(left(SPEARMAN, false, None), []);
    // Stopping its own unit, or a project nobody needs, hands the city back.
    assert_eq!(left(SPEARMAN, false, Some(MARKET)), hand_back());
    assert_eq!(left(GOLD, false, None), hand_back());
}

#[test]
fn a_missions_work_is_the_ais_to_order_and_keep() {
    let mut v = province_view();
    for (producing, governed, want) in [
        (LIBRARY, true, vec![set(GOLD)]),
        (GOLD, false, vec![]),
        // Its order takes over what the governor was already making.
        (GOLD, true, vec![set(GOLD)]),
    ] {
        let d = v.cities[1].detail.as_mut().unwrap();
        d.producing = Some(producing);
        d.governed = governed;
        let mut p = crate::fixture::planner(&v, 7);
        p.mission_work.insert((CityId(2), GOLD));
        p.orders.push(set(GOLD));
        p.leave_to_governors();
        assert_eq!(p.orders, want);
    }
}

#[test]
fn a_rollout_keeps_our_provinces_and_the_governors_pick() {
    let s = eight_cities();
    let v = player_view(&s, ME);
    let sim = crate::search::determinize(&v, &crate::search::prior_map(&v, 5), 5);
    assert_eq!(sim.player(ME).provinces, s.player(ME).provinces);
    assert!(sim.player(RIVAL).provinces.is_empty());
    let mut picks = 0;
    for c in s.cities.values().filter(|c| c.owner == ME) {
        assert_eq!(sim.cities[&c.id].governor_pick, c.governor_pick);
        picks += usize::from(c.governor_pick.is_some());
    }
    assert_eq!(picks, 3);
}

#[test]
fn the_ai_steps_in_only_as_the_governor_starts_something() {
    let mut v = province_view();
    v.cities[1].detail.as_mut().unwrap().yields.total.production = 5;
    for (stored, open) in [(0, true), (4, true), (5, false)] {
        v.cities[1].detail.as_mut().unwrap().production_stored = stored;
        assert_eq!(super::open_to_orders(&v.cities[1]), open);
    }
    // Unfinished Walls spend Production into the bar instead of `production_stored`, so a started
    // bar counts as work under way and the AI does not replace it without an emergency.
    let walls = ProductionItem::Building {
        building: BuildingKind::Walls,
    };
    let c = &mut v.cities[1];
    c.detail.as_mut().unwrap().producing = Some(walls);
    c.detail.as_mut().unwrap().production_stored = 0;
    c.walls = false;
    c.walls_level = 0;
    c.walls_hp = 0;
    assert!(super::open_to_orders(c), "brand-new Walls can still yield");
    c.walls_level = 1;
    c.walls_hp = 12;
    assert!(
        !super::open_to_orders(c),
        "half-built governor Walls stay under way"
    );
}
