use legatum_core::combat;
use legatum_core::data;
use legatum_core::diplomacy::{ResourceTerm, TreatyKind};
use legatum_core::economy;
use legatum_core::experiments::{FactionRule, FactionRuleSet};
use legatum_core::forecast::{AttackMode, forecast_attack_mode};
use legatum_core::goals;
use legatum_core::hex::Hex;
use legatum_core::objectives::{self, Objective};
use legatum_core::orders::{Action, Order};
use legatum_core::resources::Resource;
use legatum_core::rules;
use legatum_core::scoring;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::types::*;
use legatum_core::view::player_view;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn flat_game(f0: Faction, f1: Faction) -> GameState {
    let mut setup = GameSetup::all_ai(42);
    setup.players.truncate(2);
    setup.players[0].faction = f0;
    setup.players[1].faction = f1;
    setup.deals = true;
    let map = Map::new(24, 24, Terrain::Grassland);
    let mut s = legatum_core::game::blank_game(&setup, map);
    for p in &mut s.players {
        let no_gold = data::no_gold_rules(setup.rule_experiments.faction_rules_off, p.faction);
        p.gold = if no_gold { 0 } else { data::START_GOLD };
        p.techs
            .extend(data::skipped_techs(setup.rule_experiments, p.faction));
    }
    s
}

fn add_city(state: &mut GameState, owner: PlayerId, pos: Hex, pop: i32) -> CityId {
    let settler = legatum_core::game::spawn_unit(state, owner, UnitKind::Settler, pos);
    let id = rules::cities::found_city(state, settler, &mut vec![]).unwrap();
    state.cities.get_mut(&id).unwrap().population = pop;
    id
}

#[test]
fn mita_removes_gold_and_gold_items_and_skips_dead_techs() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    assert_eq!(s.player(P0).gold, 0);

    // Put Coast/Desert tiles around Cusco so base city would otherwise make Gold.
    let pos = Hex::new(6, 6);
    for h in pos.neighbors() {
        s.map.get_mut(h).unwrap().terrain = Terrain::Desert;
    }
    let c = add_city(&mut s, P0, pos, 2);
    let y = economy::city_yields(&s, &s.cities[&c]);
    assert_eq!(y.total.gold, 0);
    assert!(
        y.sources
            .iter()
            .any(|src| src.label == "Mit'a: Inca use no Gold" && src.yields.gold < 0),
        "expected Mit'a no-gold breakdown line: {:?}",
        y.sources
    );

    // Gold buildings, Suez Canal, and Gold project are unavailable.
    for b in [
        BuildingKind::Market,
        BuildingKind::Bank,
        BuildingKind::StockExchange,
        BuildingKind::SuezCanal,
    ] {
        assert!(
            !data::available_to_faction(Faction::Inca, ProductionItem::Building { building: b }),
            "{b:?} must be unavailable to Inca"
        );
    }
    assert!(!data::available_to_faction(
        Faction::Inca,
        ProductionItem::Project {
            project: IndustryProject::Gold
        }
    ));
    assert!(data::available_to_faction(
        Faction::Inca,
        ProductionItem::Project {
            project: IndustryProject::Food
        }
    ));
    assert!(data::available_to_faction(
        Faction::Inca,
        ProductionItem::Project {
            project: IndustryProject::Science
        }
    ));

    // Currency and Banking are skipped; Electricity and SteamPower are NOT skipped.
    let rules = s.setup.rule_experiments;
    assert!(data::tech_skipped(rules, Faction::Inca, TechId::Currency));
    assert!(data::tech_skipped(rules, Faction::Inca, TechId::Banking));
    assert!(!data::tech_skipped(
        rules,
        Faction::Inca,
        TechId::Electricity
    ));
    assert!(!data::tech_skipped(
        rules,
        Faction::Inca,
        TechId::SteamPower
    ));
    assert!(s.player(P0).techs.contains(&TechId::Currency));
    assert!(s.player(P0).techs.contains(&TechId::Banking));
}

#[test]
fn mita_refuses_gold_orders_but_allows_zero_gold_resource_leases() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 2);
    let _c1 = add_city(&mut s, P1, Hex::new(14, 14), 2);
    let ring2 = Hex::new(8, 6);
    if let Some(i) = s.map.index(ring2) {
        s.player_mut(P0).explored.set(i);
    }

    // BuyItem refused.
    let errs = rules::validate_orders(
        &s,
        P0,
        &[Order::BuyItem {
            city: c0,
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        }],
    );
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("The Inca use no Gold"));

    // BuyTile refused.
    let errs = rules::validate_orders(
        &s,
        P0,
        &[Order::BuyTile {
            city: c0,
            tile: ring2,
        }],
    );
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("The Inca use no Gold"));

    // GiveGold refused (both from Inca and to Inca).
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
    let errs = rules::validate_orders(&s, P0, &[Order::GiveGold { to: P1, amount: 10 }]);
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("The Inca use no Gold"));

    let errs = rules::validate_orders(&s, P1, &[Order::GiveGold { to: P0, amount: 10 }]);
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("The Inca use no Gold"));

    legatum_core::roads::connect(&mut s.map, Hex::new(6, 6), &[Hex::new(14, 14)]);
    for (i, tile) in s.map.tiles.iter().enumerate() {
        if tile.is_road() {
            s.players[0].explored.set(i);
        }
    }
    // Trade with Gold or GPT refused.
    let errs = rules::validate_orders(
        &s,
        P0,
        &[Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: -5,
            food_per_turn: 0,
            resources: vec![],
        }],
    );
    assert_eq!(errs.len(), 1);
    assert!(errs[0].message.contains("The Inca use no Gold"));

    // Zero-Gold, zero-GPT strategic resource lease IS allowed!
    for p in &mut s.players {
        p.techs.insert(TechId::BronzeWorking);
        p.techs.insert(TechId::IronWorking);
    }
    let iron_hex = Hex::new(6, 7);
    let t = s.map.get_mut(iron_hex).unwrap();
    t.resource = Some(Resource::Iron);
    t.improved = true;
    let errs = rules::validate_orders(
        &s,
        P0,
        &[Order::ProposeTreaty {
            to: s.team_of(P1),
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![ResourceTerm {
                resource: Resource::Iron,
                amount: 1,
            }],
        }],
    );
    assert!(errs.is_empty(), "resource lease should be valid: {errs:?}");

    // The Tribute World Age card is paid in Food by the Inca (rules 136), so it is not refused.
    let tribute_seed = (1u64..500)
        .find(|&seed| {
            let mut setup = GameSetup::standard(seed, [Faction::Inca, Faction::Rome]);
            setup.deals = true;
            objectives::card_of(&setup, 2) == Some(Objective::Tribute)
        })
        .expect("seed with Tribute in era 2");
    s.setup.seed = tribute_seed;
    s.player_mut(P0).eras.insert(
        2,
        objectives::EraRecord {
            entered: 1,
            scored: None,
            base: Default::default(),
        },
    );
    assert_eq!(
        objectives::price_for(&s, P0, 2).map(|(_, p)| p),
        Some(objectives::Price::Food { amount: 320 })
    );
    assert_eq!(objectives::pay_blocker(&s, P0, 2, &[]), None);
    let errs = rules::validate_orders(
        &s,
        P0,
        &[Order::Action {
            action: Action::PayAgeCard {
                era: 2,
                units: vec![],
            },
        }],
    );
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn mita_production_bonus_free_upgrades_and_army_food_upkeep() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let pos1 = Hex::new(6, 6);
    for h in pos1.neighbors() {
        s.map.get_mut(h).unwrap().terrain = Terrain::Hills;
    }
    let c1 = add_city(&mut s, P0, pos1, 4);
    let c2 = add_city(&mut s, P0, Hex::new(14, 6), 2);

    // Mit'a keeps ordinary Production (0% bonus) while removing Gold and granting free upgrades/upkeep.
    let y1 = economy::city_yields(&s, &s.cities[&c1]);
    assert_eq!(y1.total.gold, 0);
    assert!(y1.total.production > 0);

    // Free unit upgrades (0 Gold) and zero Gold upkeep.
    assert_eq!(
        rules::units::upgrade_cost_for(Faction::Inca, UnitKind::Archer),
        Some(0)
    );
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    let iron_tile = s.map.get_mut(Hex::new(6, 7)).unwrap();
    iron_tile.resource = Some(Resource::Iron);
    iron_tile.improved = true;
    let u1 = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, pos1);
    let price = rules::units::upgrade_price(&s, P0, UnitKind::Archer, false).unwrap();
    assert_eq!(price.total, 0);
    // Still requires own territory / tech / turn, succeeds with 0 Gold!
    let errs = rules::validate_orders(&s, P0, &[Order::UpgradeUnit { unit: u1 }]);
    assert!(errs.is_empty(), "free upgrade should validate: {errs:?}");

    // 2 military units + 1 Scout = 0 Food upkeep, 0 Gold upkeep.
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(6, 7));
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Scout, Hex::new(7, 6));
    assert_eq!(economy::upkeep(&s, P0), 0);
    assert_eq!(economy::inca_army_food_upkeep_total(&s, P0), 0);

    // Add 3 more military units (5 total -> 3 paid -> 9 Food upkeep: 5 on larger city c1, 4 on c2).
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, Hex::new(5, 6));
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, Hex::new(5, 7));
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, Hex::new(6, 5));
    assert_eq!(economy::upkeep(&s, P0), 0);
    assert_eq!(economy::inca_army_food_upkeep_total(&s, P0), 9);
    assert_eq!(economy::inca_city_food_upkeep(&s, c1), 5);
    assert_eq!(economy::inca_city_food_upkeep(&s, c2), 4);

    let y1_after = economy::city_yields(&s, &s.cities[&c1]);
    assert!(
        y1_after
            .sources
            .iter()
            .any(|src| src.label == "Mit'a army upkeep (−5 Food)" && src.yields.food == -5),
        "expected army food upkeep line: {:?}",
        y1_after.sources
    );
}

#[test]
fn warakaq_ignores_hills_forest_move_penalty_and_gains_high_ground_bonus() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    assert_eq!(data::special_unit(Faction::Inca), UnitKind::Archer);
    assert_eq!(
        data::unit_name_for(Faction::Inca, UnitKind::Archer),
        "Warak'aq"
    );
    assert_eq!(
        data::unit_name_for(Faction::Inca, UnitKind::CompositeArcher),
        "Composite Archer"
    );

    let hills = Hex::new(6, 6);
    let forest = Hex::new(7, 6);
    let enemy_hex = Hex::new(8, 6);
    s.map.get_mut(hills).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(forest).unwrap().terrain = Terrain::Forest;
    s.map.get_mut(enemy_hex).unwrap().terrain = Terrain::Grassland;

    let w = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, hills);
    let r = legatum_core::game::spawn_unit(&mut s, P1, UnitKind::Archer, hills);
    // Warak'aq pays 1 move into Forest/Hills; Rome's Archer pays 2.
    assert_eq!(s.unit_step_cost(&s.units[&w], forest), Some(1));
    assert_eq!(s.unit_step_cost(&s.units[&r], forest), Some(2));
    s.units.get_mut(&w).unwrap().pos = Hex::new(5, 6);
    assert_eq!(s.unit_step_cost(&s.units[&w], hills), Some(1));

    // Move Warak'aq back to Hills, clear LOS to enemy_hex, and check +20% ranged forecast vs enemy.
    s.units.get_mut(&w).unwrap().pos = hills;
    s.units.remove(&r);
    s.map.get_mut(forest).unwrap().terrain = Terrain::Grassland;
    let _target = legatum_core::game::spawn_unit(&mut s, P1, UnitKind::Spearman, enemy_hex);
    for relation in &mut s.diplomacy.as_mut().unwrap().relations {
        relation.state = legatum_core::diplomacy::RelationState::War;
    }
    legatum_core::visibility::update_explored(&mut s);

    let view = player_view(&s, P0);
    let fc =
        forecast_attack_mode(&view, w, enemy_hex, AttackMode::Ranged).expect("ranged forecast");
    let expected_bonus = data::unit_stats_for(Faction::Inca, UnitKind::Archer).ranged * 20 / 100;
    assert!(
        fc.attacker_strength
            .parts
            .iter()
            .any(|(label, val)| label == combat::WARAKAQ_HILLS_LABEL && *val == expected_bonus),
        "expected Warak'aq high ground bonus (+{expected_bonus}): {:?}",
        fc.attacker_strength.parts
    );

    // Off Hills (Grassland): no high ground bonus.
    s.map.get_mut(hills).unwrap().terrain = Terrain::Grassland;
    let view_flat = player_view(&s, P0);
    let fc_flat = forecast_attack_mode(&view_flat, w, enemy_hex, AttackMode::Ranged).unwrap();
    assert!(
        !fc_flat
            .attacker_strength
            .parts
            .iter()
            .any(|(label, _)| label == combat::WARAKAQ_HILLS_LABEL)
    );
}

#[test]
fn tambos_cost_yield_range_and_healing() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    assert_eq!(
        data::building_name_for(Faction::Inca, BuildingKind::Roadworks),
        "Tambos"
    );
    let stats = data::building_stats_for(Faction::Inca, BuildingKind::Roadworks);
    assert_eq!(stats.cost, 70);
    assert_eq!(stats.yields, Yields::new(1, 0, 0, 0));

    // Tambos links within 10 hexes (beyond normal 8), and 14 after Railways.
    let c1 = add_city(&mut s, P0, Hex::new(2, 6), 2);
    let _c2 = add_city(&mut s, P0, Hex::new(12, 6), 2); // distance 10
    let _c3 = add_city(&mut s, P0, Hex::new(16, 6), 2); // distance 14
    s.cities
        .get_mut(&c1)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    legatum_core::roads::extend_roadworks(&mut s);
    assert!(s.map.get(Hex::new(12, 6)).unwrap().is_road());
    assert!(!s.map.get(Hex::new(16, 6)).unwrap().is_road());

    s.player_mut(P0).techs.insert(TechId::Railways);
    legatum_core::roads::extend_roadworks(&mut s);
    assert!(s.map.get(Hex::new(16, 6)).unwrap().is_road());

    // Friendly unit resting in a Tambos city heals +10 HP faster (+30 instead of +20).
    let u = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(2, 6));
    let heal = rules::units::resting_heal(&s, &s.units[&u]);
    assert_eq!(heal.total, data::HEAL_TERRITORY + data::TAMBOS_HEAL_BONUS);
    assert!(
        heal.parts
            .iter()
            .any(|(l, v)| l == "Tambos" && *v == data::TAMBOS_HEAL_BONUS)
    );
}

#[test]
fn mita_buildings_give_their_gold_as_food() {
    // The Grand Canal still scores its VP for the Inca, so its +2 Gold becomes +2 Food.
    assert_eq!(
        data::building_stats_for(Faction::Inca, BuildingKind::GrandCanal).yields,
        Yields::new(2, 0, 0, 0)
    );
    assert_eq!(
        data::building_stats_for(Faction::Rome, BuildingKind::GrandCanal).yields,
        Yields::new(0, 0, 2, 0)
    );
    // The Gold-only Market line is not swapped: it stays unavailable, and a captured one gives nothing.
    assert_eq!(
        data::building_stats_for(Faction::Inca, BuildingKind::Market).yields,
        Yields::new(0, 0, 3, 0)
    );
    // With Mit'a switched off (ablation), the Grand Canal gives Gold again.
    let mut off = FactionRuleSet::EMPTY;
    off.insert(FactionRule::IncaMita);
    assert_eq!(
        data::building_stats_for_rules(off, Faction::Inca, BuildingKind::GrandCanal).yields,
        Yields::new(0, 0, 2, 0)
    );

    // In a city, the Canal's Food shows as its own line and no Gold is left over.
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let c = add_city(&mut s, P0, Hex::new(4, 4), 3);
    let before = economy::city_yields(&s, &s.cities[&c]).total;
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::GrandCanal);
    let y = economy::city_yields(&s, &s.cities[&c]);
    assert_eq!(y.total.food, before.food + 2);
    assert_eq!(y.total.gold, 0);
    assert!(
        y.sources
            .iter()
            .any(|src| src.label == "Grand Canal" && src.yields == Yields::new(2, 0, 0, 0)),
        "{:?}",
        y.sources
    );
}

#[test]
fn imperial_granaries_live_goal_gained_lost_and_regained() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    for (q, r) in [(2, 2), (7, 2), (12, 2), (2, 7), (7, 7)] {
        let c = add_city(&mut s, P0, Hex::new(q, r), 1);
        s.cities.get_mut(&c).unwrap().buildings = [
            BuildingKind::Granary,
            BuildingKind::Mill,
            BuildingKind::Supermarket,
            BuildingKind::Roadworks,
        ]
        .into_iter()
        .collect();
    }
    assert!(goals::inca_net_food(&s, P0) >= goals::INCA_GRANARIES_NET_FOOD);
    assert!(goals::reached(&s, P0));

    let mut events = Vec::new();
    scoring::update(&mut s, &mut events);
    assert!(s.player(P0).faction_goal_done);
    assert!(events.iter().any(|e| matches!(
        e,
        legatum_core::Event::FactionGoalCompleted {
            player: P0,
            again: false,
            ..
        }
    )));

    // Spawn a huge army so Mit'a Food upkeep drags net Food below 100 -> goal lost!
    let drop_needed = goals::inca_net_food(&s, P0) - goals::INCA_GRANARIES_NET_FOOD + 5;
    for i in 0..(drop_needed + data::FREE_MILITARY_UNITS) {
        legatum_core::game::spawn_unit(
            &mut s,
            P0,
            UnitKind::Spearman,
            Hex::new(1 + (i % 20), 12 + (i / 20)),
        );
    }
    assert!(goals::inca_net_food(&s, P0) < goals::INCA_GRANARIES_NET_FOOD);
    events.clear();
    scoring::update(&mut s, &mut events);
    assert!(!s.player(P0).faction_goal_done);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, legatum_core::Event::FactionGoalLost { player: P0, .. }))
    );

    // Disband army -> goal regained with again = true!
    s.units.clear();
    events.clear();
    scoring::update(&mut s, &mut events);
    assert!(s.player(P0).faction_goal_done);
    assert!(events.iter().any(|e| matches!(
        e,
        legatum_core::Event::FactionGoalCompleted {
            player: P0,
            again: true,
            ..
        }
    )));
}

#[test]
fn inca_ablation_switches_disable_each_rule() {
    let mut off = FactionRuleSet::EMPTY;
    off.insert(FactionRule::IncaMita);
    off.insert(FactionRule::IncaWarakaq);
    off.insert(FactionRule::IncaTambos);
    off.insert(FactionRule::IncaGoal);

    assert!(!data::no_gold_rules(off, Faction::Inca));
    assert!(data::available_to_faction_rules(
        off,
        Faction::Inca,
        ProductionItem::Building {
            building: BuildingKind::Market
        }
    ));
    assert!(!data::is_warakaq_rules(
        off,
        Faction::Inca,
        UnitKind::Archer
    ));
    assert_eq!(
        data::building_stats_for_rules(off, Faction::Inca, BuildingKind::Roadworks).cost,
        data::ROADWORKS_COST
    );
    assert_eq!(data::roadworks_range_rules(off, Faction::Inca, false), 8);

    let mut s = flat_game(Faction::Inca, Faction::Rome);
    s.setup.rule_experiments.faction_rules_off = off;
    assert!(goals::switched_off(&s, P0));
}

#[test]
fn inca_ruin_that_would_give_gold_gives_science_instead() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    add_city(&mut s, P0, Hex::new(6, 6), 2);
    // Find a tile whose deterministic ruin_roll is in 0..=8 (Gold slot).
    let ruin_hex = (2..20)
        .map(|q| Hex::new(q, 10))
        .find(|&h| rules::units::ruin_roll(s.setup.seed, h) <= 8)
        .expect("gold ruin roll");
    s.map.get_mut(ruin_hex).unwrap().ruin = true;
    let scout =
        legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Scout, Hex::new(ruin_hex.q - 1, 10));
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: scout,
            to: ruin_hex,
        }],
    );
    let (next, events) = rules::resolve_turn(&s, &orders);
    assert_eq!(next.player(P0).gold, 0);
    assert!(next.player(P0).science_stored > 0);
    assert!(
        events.iter().any(|e| matches!(
            e,
            legatum_core::Event::RuinExplored {
                reward: legatum_core::events::RuinReward::Science { .. },
                ..
            }
        )),
        "expected Science ruin reward for Inca instead of Gold: {events:?}"
    );
}

#[test]
fn inca_no_gold_from_raze_wonder_consolation_or_swiss_bounty() {
    // 1. Ordered Raze: Inca gets 0 Gold and Event::CityRazed carries sack_gold: None.
    {
        let mut s = flat_game(Faction::Inca, Faction::Rome);
        let _own = add_city(&mut s, P0, Hex::new(3, 3), 2);
        let _p1 = add_city(&mut s, P1, Hex::new(16, 10), 2);
        let captured = add_city(&mut s, P0, Hex::new(10, 6), 3);
        {
            let c = s.cities.get_mut(&captured).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.is_capital = false;
            c.occupied_from = Some(P1);
            c.resistance = 0;
        }
        s.turn = 3;
        s.player_mut(P0).gold = 0;
        let mut orders = BTreeMap::new();
        orders.insert(
            P0,
            vec![Order::Raze {
                city: captured,
                razing: true,
            }],
        );
        let (mut cur, events) = rules::resolve_turn(&s, &orders);
        assert_eq!(cur.player(P0).gold, 0);
        assert!(
            events.iter().any(|e| matches!(
                e,
                legatum_core::Event::CityRazeTick {
                    city,
                    owner: P0,
                    population_left: 2,
                    gold: 0,
                    ..
                } if *city == captured
            )),
            "expected CityRazeTick with gold: 0 for Inca: {events:?}"
        );
        // Resolve remaining 2 ticks to complete destruction with 0 Gold.
        let mut last_events = Vec::new();
        for _ in 0..2 {
            let (next, ev) = rules::resolve_turn(&cur, &BTreeMap::new());
            cur = next;
            last_events = ev;
        }
        assert_eq!(cur.player(P0).gold, 0);
        assert!(
            last_events.iter().any(|e| matches!(
                e,
                legatum_core::Event::CityRazed {
                    city,
                    by: P0,
                    sack_gold: None,
                    ordered: true,
                    ..
                } if *city == captured
            )),
            "expected CityRazed with sack_gold: None for Inca: {last_events:?}"
        );
    }

    // 2. Great Work race consolation: Inca receives 0 Gold when losing a Wonder race.
    {
        let mut s = flat_game(Faction::Inca, Faction::Rome);
        s.player_mut(P0).techs.insert(TechId::Philosophy);
        s.player_mut(P1).techs.insert(TechId::Philosophy);
        let inca_city = add_city(&mut s, P0, Hex::new(3, 3), 2);
        let rome_city = add_city(&mut s, P1, Hex::new(14, 6), 2);
        let wonder = ProductionItem::Wonder {
            building: BuildingKind::GreatLibrary,
            tile: Hex::new(4, 3),
        };
        let rome_wonder = ProductionItem::Wonder {
            building: BuildingKind::GreatLibrary,
            tile: Hex::new(15, 6),
        };
        let cost = economy::production_cost(&s, P1, rome_wonder);
        {
            let ic = s.cities.get_mut(&inca_city).unwrap();
            ic.buildings.insert(BuildingKind::Library);
            ic.producing = Some(wonder);
            ic.production_stored = 100;
        }
        {
            let rc = s.cities.get_mut(&rome_city).unwrap();
            rc.buildings.insert(BuildingKind::Library);
            rc.producing = Some(rome_wonder);
            rc.production_stored = cost;
        }
        s.player_mut(P0).gold = 0;
        let (next, events) = rules::resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.player(P0).gold, 0);
        assert!(
            events.iter().any(|e| matches!(
                e,
                legatum_core::Event::WonderRaceLost {
                    owner: P0,
                    gold: 0,
                    ..
                }
            )),
            "expected WonderRaceLost with gold: 0 for Inca: {events:?}"
        );
        assert_eq!(
            next.cities[&inca_city].wonder_lost.as_ref().map(|w| w.gold),
            Some(0)
        );
    }

    // 3. Swiss capture bounty: Inca gets 0 Gold and Event::CityCaptured carries bounty: None.
    {
        let mut s = flat_game(Faction::Inca, Faction::Switzerland);
        let _inca_cap = add_city(&mut s, P0, Hex::new(3, 3), 2);
        let _swiss_cap = add_city(&mut s, P1, Hex::new(16, 8), 2);
        let swiss_city_pos = Hex::new(10, 6);
        let swiss_city = add_city(&mut s, P1, swiss_city_pos, 3);
        s.cities.get_mut(&swiss_city).unwrap().hp = 1;
        s.player_mut(P1).gold = 1000;
        s.player_mut(P0).gold = 0;
        for relation in &mut s.diplomacy.as_mut().unwrap().relations {
            relation.state = legatum_core::diplomacy::RelationState::War;
        }
        let attacker =
            legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(9, 6));
        let mut orders = BTreeMap::new();
        orders.insert(
            P0,
            vec![Order::MoveUnit {
                unit: attacker,
                to: swiss_city_pos,
            }],
        );
        let (next, events) = rules::resolve_turn(&s, &orders);
        assert_eq!(next.player(P0).gold, 0);
        assert!(
            events.iter().any(|e| matches!(
                e,
                legatum_core::Event::CityCaptured {
                    city,
                    to: P0,
                    bounty: None,
                    ..
                } if *city == swiss_city
            )),
            "expected CityCaptured with bounty: None for Inca: {events:?}"
        );
    }
}

#[test]
fn inca_free_upgrade_requires_own_city() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let city_pos = Hex::new(6, 6);
    let _c = add_city(&mut s, P0, city_pos, 2);
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    let iron_tile = s.map.get_mut(Hex::new(7, 6)).unwrap();
    iron_tile.resource = Some(Resource::Iron);
    iron_tile.improved = true;

    // Standing inside an own city: free 0-Gold upgrade is allowed and exposed in view.
    let in_city = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, city_pos);
    assert_eq!(
        rules::units::check_upgrade(&s, P0, in_city, 0),
        Ok((UnitKind::CompositeArcher, 0))
    );
    let view_in = player_view(&s, P0);
    assert_eq!(
        view_in
            .units
            .iter()
            .find(|u| u.id == in_city)
            .unwrap()
            .upgrade_cost,
        Some(0)
    );

    // Standing on an owned non-city tile: refused with clear blocker and omitted from view.
    let owned_outside = Hex::new(6, 7);
    assert_eq!(s.map.get(owned_outside).unwrap().owner, Some(P0));
    let outside = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, owned_outside);
    let err = rules::units::check_upgrade(&s, P0, outside, 0).unwrap_err();
    assert!(
        err.contains("own cities"),
        "expected own-city blocker for Inca upgrade, got: {err}"
    );
    let view_out = player_view(&s, P0);
    assert_eq!(
        view_out
            .units
            .iter()
            .find(|u| u.id == outside)
            .unwrap()
            .upgrade_cost,
        None
    );
}

#[test]
fn inca_army_food_upkeep_skips_resisting_cities_and_keeps_granaries_consistent() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let c1 = add_city(&mut s, P0, Hex::new(4, 4), 2);
    for i in 0..5 {
        legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(4 + i, 5));
    }
    let expected_upkeep = 3 * data::INCA_MITA_ARMY_FOOD_UPKEEP;
    assert_eq!(
        economy::inca_army_food_upkeep_total(&s, P0),
        expected_upkeep
    );
    assert_eq!(economy::inca_city_food_upkeep(&s, c1), expected_upkeep);
    let net_before = goals::inca_net_food(&s, P0);

    // Capturing a resisting city must not dilute upkeep on active cities or raise net Food.
    let c_res = add_city(&mut s, P0, Hex::new(12, 6), 4);
    s.cities.get_mut(&c_res).unwrap().resistance = 3;
    assert_eq!(economy::inca_city_food_upkeep(&s, c_res), 0);
    assert_eq!(economy::inca_city_food_upkeep(&s, c1), expected_upkeep);
    assert_eq!(goals::inca_net_food(&s, P0), net_before);
}

#[test]
fn inca_research_unlocks_omit_buy_cost_under_mita_and_keep_when_ablated() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    add_city(&mut s, P0, Hex::new(6, 6), 2);

    // With Mit'a active, research unlocks omit Gold buy quotes.
    let view_mita = player_view(&s, P0);
    assert!(
        !view_mita.research.unlocks.is_empty(),
        "expected research unlocks"
    );
    assert!(
        view_mita
            .research
            .unlocks
            .iter()
            .all(|u| u.buy_cost.is_none()),
        "expected no buy_cost under Mit'a"
    );

    // With Mit'a ablated (--rule-off inca_mita), buyable unlocks keep their ordinary Gold buy quote.
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::IncaMita);
    let view_ablated = player_view(&s, P0);
    assert!(
        view_ablated
            .research
            .unlocks
            .iter()
            .any(|u| u.buy_cost.is_some()),
        "expected ordinary buy_cost when Mit'a is ablated"
    );
}

#[test]
fn inca_starts_with_scout_and_warakaq_and_ablation_restores_spearman() {
    let default_rules = legatum_core::experiments::RuleExperiments::default();
    assert_eq!(
        legatum_core::game::starting_units(default_rules, Faction::Inca),
        [UnitKind::Scout, UnitKind::Archer]
    );
    assert_eq!(
        legatum_core::game::starting_units(default_rules, Faction::Rome),
        [UnitKind::Scout, UnitKind::Spearman]
    );
    assert_eq!(
        legatum_core::game::starting_units(default_rules, Faction::Mongols),
        [UnitKind::Scout, UnitKind::Horseman]
    );

    let mut setup = GameSetup::standard(77, [Faction::Inca, Faction::Rome]);
    let s = legatum_core::game::new_game(&setup);
    let mut inca_kinds: Vec<UnitKind> = s
        .units
        .values()
        .filter(|u| u.owner == P0)
        .map(|u| u.kind)
        .collect();
    inca_kinds.sort();
    assert_eq!(inca_kinds, vec![UnitKind::Scout, UnitKind::Archer]);

    // Ablating IncaStartWarakaq restores the ordinary Spearman start.
    setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::IncaStartWarakaq);
    assert_eq!(
        legatum_core::game::starting_units(setup.rule_experiments, Faction::Inca),
        [UnitKind::Scout, UnitKind::Spearman]
    );
    let s_off = legatum_core::game::new_game(&setup);
    let mut inca_kinds_off: Vec<UnitKind> = s_off
        .units
        .values()
        .filter(|u| u.owner == P0)
        .map(|u| u.kind)
        .collect();
    inca_kinds_off.sort();
    assert_eq!(inca_kinds_off, vec![UnitKind::Scout, UnitKind::Spearman]);
}

#[test]
fn inca_all_units_ignore_hills_forest_penalty_while_preserving_rivers_and_non_inca() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    add_city(&mut s, P0, Hex::new(2, 2), 2);
    add_city(&mut s, P1, Hex::new(12, 10), 2);
    let start = Hex::new(5, 6);
    let hills = Hex::new(6, 6);
    let forest = Hex::new(7, 6);
    s.map.get_mut(hills).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(forest).unwrap().terrain = Terrain::Forest;
    for h in [start, hills, forest] {
        let idx = s.map.index(h).unwrap();
        s.players[0].explored.set(idx);
    }

    let kinds = [
        UnitKind::Settler,
        UnitKind::Scout,
        UnitKind::Spearman,
        UnitKind::Horseman,
        UnitKind::Archer,
        UnitKind::CompositeArcher,
    ];
    for kind in kinds {
        let uid = legatum_core::game::spawn_unit(&mut s, P0, kind, start);
        assert_eq!(
            s.unit_step_cost_from(&s.units[&uid], start, hills),
            Some(1),
            "Inca {kind:?} should spend 1 move to enter Hills"
        );
        assert_eq!(
            s.unit_step_cost_from(&s.units[&uid], hills, forest),
            Some(1),
            "Inca {kind:?} should spend 1 move to enter Forest"
        );
        let view = player_view(&s, P0);
        let uv = view.units.iter().find(|u| u.id == uid).unwrap();
        assert_eq!(
            view.unit_step_cost_from(uv, start, hills),
            Some(1),
            "PlayerView should agree for Inca {kind:?} into Hills"
        );
        assert_eq!(
            view.unit_step_cost_from(uv, hills, forest),
            Some(1),
            "PlayerView should agree for Inca {kind:?} into Forest"
        );
        s.units.remove(&uid);
    }

    // Non-Inca (Rome) and Barbarian units still pay 2 moves for Hills and Forest.
    let rome_spear = legatum_core::game::spawn_unit(&mut s, P1, UnitKind::Spearman, start);
    assert_eq!(
        s.unit_step_cost_from(&s.units[&rome_spear], start, hills),
        Some(2)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&rome_spear], hills, forest),
        Some(2)
    );
    let barb_spear =
        legatum_core::game::spawn_unit(&mut s, PlayerId::BARBARIAN, UnitKind::Spearman, start);
    assert_eq!(
        s.unit_step_cost_from(&s.units[&barb_spear], start, hills),
        Some(2)
    );
    s.units.remove(&rome_spear);
    s.units.remove(&barb_spear);

    // River crossing cost is preserved (+1 move across an unbridged river edge), waived by bridge.
    let dir = start.direction_to(hills).unwrap();
    s.map.set_river_edge(start, dir);
    let settler = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Settler, start);
    assert_eq!(
        s.unit_step_cost_from(&s.units[&settler], start, hills),
        Some(2),
        "Inca unit should pay 1 (Hills) + 1 (unbridged river) = 2"
    );
    let view_river = player_view(&s, P0);
    let uv_river = view_river.units.iter().find(|u| u.id == settler).unwrap();
    assert_eq!(
        view_river.unit_step_cost_from(uv_river, start, hills),
        Some(2)
    );

    // Bridging both sides removes the river penalty (cost 1).
    s.map.get_mut(start).unwrap().road = 1;
    s.map.get_mut(hills).unwrap().road = 1;
    assert_eq!(
        s.unit_step_cost_from(&s.units[&settler], start, hills),
        Some(1)
    );

    // Actual turn resolution: an Inca Settler (2 moves) walks across unroaded Hills -> Forest in 1 turn.
    s.map.get_mut(start).unwrap().road = 0;
    s.map.get_mut(hills).unwrap().road = 0;
    s.map.get_mut(start).unwrap().river = 0;
    s.map.get_mut(hills).unwrap().river = 0;
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: settler,
            to: forest,
        }],
    );
    let (next, _events) = legatum_core::resolve_turn(&s, &orders);
    assert_eq!(
        next.units[&settler].pos, forest,
        "Inca Settler with 2 moves should cross Hills then Forest in a single turn"
    );
}

#[test]
fn inca_terrain_mobility_ablation_restores_warakaq_only_and_double_ablation_disables_all() {
    let mut s = flat_game(Faction::Inca, Faction::Rome);
    let start = Hex::new(5, 6);
    let hills = Hex::new(6, 6);
    let forest = Hex::new(7, 6);
    s.map.get_mut(hills).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(forest).unwrap().terrain = Terrain::Forest;

    let warakaq = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Archer, start);
    let spear = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, start);
    let settler = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Settler, start);

    // Ablate IncaTerrainMobility only: Warak'aq keeps 1-move Hills/Forest; other Inca units pay 2.
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::IncaTerrainMobility);
    assert_eq!(
        s.unit_step_cost_from(&s.units[&warakaq], start, hills),
        Some(1)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&warakaq], hills, forest),
        Some(1)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&spear], start, hills),
        Some(2)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&settler], hills, forest),
        Some(2)
    );

    // Ablate IncaWarakaq as well: even Archer pays 2.
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::IncaWarakaq);
    assert_eq!(
        s.unit_step_cost_from(&s.units[&warakaq], start, hills),
        Some(2)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&warakaq], hills, forest),
        Some(2)
    );

    // With IncaWarakaq off but IncaTerrainMobility on: all Inca units still pay 1 on Hills/Forest.
    s.setup.rule_experiments.faction_rules_off = FactionRuleSet::EMPTY;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::IncaWarakaq);
    assert!(!s.is_warakaq(&s.units[&warakaq]));
    assert_eq!(
        s.unit_step_cost_from(&s.units[&warakaq], start, hills),
        Some(1)
    );
    assert_eq!(
        s.unit_step_cost_from(&s.units[&spear], start, hills),
        Some(1)
    );
}
