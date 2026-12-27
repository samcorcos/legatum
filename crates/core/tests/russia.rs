use legatum_core::experiments::{FactionRule, FactionRuleSet};
use legatum_core::orders::Action;
use legatum_core::*;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn test_game(factions: &[(Faction, u8)]) -> GameState {
    let setup = GameSetup {
        seed: 42,
        width: 18,
        height: 14,
        players: factions
            .iter()
            .enumerate()
            .map(|(i, &(faction, team))| PlayerSetup {
                name: format!("P{i}"),
                faction,
                team: TeamId(team),
                is_human: true,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            })
            .collect(),
        rule_experiments: Default::default(),
        turn_limit: None,
        legacy_all_war: true,
        barbarians: false,
        ai_alliances: false,
        deals: false,
        blitz: false,
        industry: false,
    };
    let mut s = new_game(&setup);
    s.units.clear();
    s.cities.clear();
    for t in &mut s.map.tiles {
        t.terrain = Terrain::Grassland;
        t.resource = None;
        t.owner = None;
        t.city = None;
        t.improved = false;
        t.terrain_improvement = None;
        t.pillaged = false;
        t.road = 0;
        t.ruin = false;
        t.river = 0;
    }
    s
}

fn found(s: &mut GameState, owner: PlayerId, pos: Hex, pop: i32) -> CityId {
    let settler = game::spawn_unit(s, owner, UnitKind::Settler, pos);
    let mut ev = Vec::new();
    let id = rules::cities::found_city(s, settler, &mut ev).expect("found city");
    s.cities.get_mut(&id).unwrap().population = pop;
    id
}

fn step(s: GameState, orders: BTreeMap<PlayerId, Vec<Order>>) -> (GameState, Vec<Event>) {
    resolve_turn(&s, &orders)
}

#[test]
fn mass_conscription_halves_land_military_cost_and_leaves_scouts_and_aircraft_alone() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c_ru = found(&mut s, P0, Hex::from_offset(4, 4), 3);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 3);

    // Check Ancient land military before unlocking later eras (obsolete units aren't buyable).
    for kind in [UnitKind::Spearman, UnitKind::Archer, UnitKind::Horseman] {
        let item = ProductionItem::Unit { unit: kind };
        let base = data::unit_stats(kind).cost;
        let ru_prod = economy::production_cost(&s, P0, item);
        assert_eq!(ru_prod, base / 2, "{kind:?} should cost 50% Prod");
        let ru_buy = economy::buy_cost_for(&s, &s.cities[&c_ru], item).unwrap();
        assert_eq!(ru_buy, (base / 2) * 2, "{kind:?} should cost 50% Gold");
        assert!(economy::consumes_population(&s, P0, item));
    }

    // Check Cossack (Cavalry, Industrial) and modern units with all techs except discounts.
    for tech in TechId::ALL {
        s.player_mut(P0).techs.insert(tech);
        s.player_mut(P1).techs.insert(tech);
    }
    s.player_mut(P0).techs.remove(&TechId::MilitaryScience);
    s.player_mut(P1).techs.remove(&TechId::MilitaryScience);
    s.player_mut(P0).techs.remove(&TechId::Banking);
    s.player_mut(P1).techs.remove(&TechId::Banking);

    let cav = ProductionItem::Unit {
        unit: UnitKind::Cavalry,
    };
    assert_eq!(
        economy::production_cost(&s, P0, cav),
        data::unit_stats(UnitKind::Cavalry).cost / 2
    );
    assert!(economy::consumes_population(&s, P0, cav));

    for kind in [UnitKind::Scout, UnitKind::Biplane, UnitKind::Fighter] {
        let item = ProductionItem::Unit { unit: kind };
        let base = data::unit_stats(kind).cost;
        assert_eq!(
            economy::production_cost(&s, P0, item),
            base,
            "{kind:?} Prod unchanged"
        );
        assert!(!economy::consumes_population(&s, P0, item));
    }
}

#[test]
fn mass_conscription_requires_pop_2_consumes_pop_on_train_and_buy_and_banks_on_pop_1() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c = found(&mut s, P0, Hex::from_offset(4, 4), 1);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 2);
    s.player_mut(P0).gold = 500;

    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let scout = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };

    // At pop 1: Spearman blocked for both production and purchase; Scout allowed.
    assert!(economy::production_blocker(&s, &s.cities[&c], spear, true).is_some());
    assert!(economy::buy_blocker(&s, &s.cities[&c], spear).is_some());
    assert!(economy::production_blocker(&s, &s.cities[&c], scout, true).is_none());
    assert!(economy::buy_blocker(&s, &s.cities[&c], scout).is_none());

    // Set pop 3 and advance one quiet turn so territory claims its 2 grown tiles.
    s.cities.get_mut(&c).unwrap().population = 3;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let mut empty = BTreeMap::new();
    empty.insert(P0, vec![]);
    empty.insert(P1, vec![]);
    let (mut s, _) = step(s, empty.clone());
    assert_eq!(s.cities[&c].population, 3);
    assert_eq!(s.cities[&c].grown_tiles.len(), 2);

    // Buying a Spearman consumes 1 pop (3 -> 2) and releases 1 grown tile via settle_territory.
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::BuyItem {
            city: c,
            item: spear,
        }],
    );
    orders.insert(P1, vec![]);
    let (mut s, _) = step(s, orders);
    assert_eq!(s.cities[&c].population, 2);
    assert_eq!(s.cities[&c].grown_tiles.len(), 1);
    assert_eq!(
        s.units_of(P0)
            .filter(|u| u.kind == UnitKind::Spearman)
            .count(),
        1
    );

    // Training a Spearman to completion consumes 1 pop (2 -> 1) and releases the last grown tile.
    let cost = economy::production_cost(&s, P0, spear);
    s.cities.get_mut(&c).unwrap().producing = Some(spear);
    s.cities.get_mut(&c).unwrap().production_stored = cost;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let (mut s, _) = step(s, empty.clone());
    assert_eq!(s.cities[&c].population, 1);
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);
    assert_eq!(
        s.units_of(P0)
            .filter(|u| u.kind == UnitKind::Spearman)
            .count(),
        2
    );

    // If a city falls to pop 1 while training a land military unit, its progress is banked and
    // production clears so the city asks for a new build.
    s.cities.get_mut(&c).unwrap().population = 1;
    s.cities.get_mut(&c).unwrap().producing = Some(spear);
    s.cities.get_mut(&c).unwrap().production_stored = 10;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let (s, events) = step(s, empty);
    assert_eq!(s.cities[&c].producing, None);
    assert_eq!(s.cities[&c].banked(spear), 10);
    assert!(
        events.iter().any(
            |e| matches!(e, Event::OrderFailed { player, reason } if *player == P0 && reason.contains("stays banked"))
        ),
        "expected banked notice, got {events:?}"
    );
}

#[test]
fn cossack_gets_homeland_bonus_in_and_adjacent_to_own_territory() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c_ru = found(&mut s, P0, Hex::from_offset(4, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    let center = s.cities[&c_ru].pos;

    let in_own = center;
    let adj_own = center.neighbors()[0].neighbors()[0];
    assert_eq!(s.map.get(adj_own).unwrap().owner, None);
    assert!(combat::in_or_adjacent_own_territory(&s, P0, in_own));
    assert!(combat::in_or_adjacent_own_territory(&s, P0, adj_own));

    let far = Hex::from_offset(11, 8);
    assert!(!combat::in_or_adjacent_own_territory(&s, P0, far));

    let target_hex = adj_own
        .neighbors()
        .into_iter()
        .find(|h| *h != center && s.map.get(*h).is_some_and(|t| t.owner.is_none()))
        .unwrap();
    let ru_cossack = game::spawn_unit(&mut s, P0, UnitKind::Cavalry, adj_own);
    let de_cav = game::spawn_unit(&mut s, P1, UnitKind::Cavalry, target_hex);

    let view = player_view(&s, P0);
    let fc = forecast_attack(&view, ru_cossack, target_hex).expect("forecast");
    let expected_bonus =
        data::unit_stats(UnitKind::Cavalry).strength * data::COSSACK_HOMELAND_PERCENT / 100;
    assert!(
        fc.attacker_strength
            .parts
            .iter()
            .any(|(label, val)| label == combat::COSSACK_HOMELAND_LABEL && *val == expected_bonus),
        "expected Cossack homeland line, got {:?}",
        fc.attacker_strength.parts
    );

    // Move Cossack far from own territory: bonus disappears.
    s.units.get_mut(&ru_cossack).unwrap().pos = far;
    let far_target = far.neighbors()[0];
    s.units.get_mut(&de_cav).unwrap().pos = far_target;
    let view_far = player_view(&s, P0);
    let fc_far = forecast_attack(&view_far, ru_cossack, far_target).expect("forecast far");
    assert!(
        !fc_far
            .attacker_strength
            .parts
            .iter()
            .any(|(label, _)| label == combat::COSSACK_HOMELAND_LABEL),
        "Cossack bonus should not apply far from own territory"
    );

    // Ablation switch disables Cossack bonus.
    s.units.get_mut(&ru_cossack).unwrap().pos = adj_own;
    s.units.get_mut(&de_cav).unwrap().pos = target_hex;
    s.setup.rule_experiments.faction_rules_off =
        FactionRuleSet::from_iter([FactionRule::RussiaCossack]);
    let view_off = player_view(&s, P0);
    let fc_off = forecast_attack(&view_off, ru_cossack, target_hex).expect("forecast off");
    assert!(
        !fc_off
            .attacker_strength
            .parts
            .iter()
            .any(|(label, _)| label == combat::COSSACK_HOMELAND_LABEL)
    );
}

#[test]
fn zemstvo_replaces_mill_with_4_food_and_1_prod_and_respects_ablation() {
    assert_eq!(
        data::building_name_for(Faction::Russia, BuildingKind::Mill),
        "Zemstvo"
    );
    let stats = data::building_stats_for(Faction::Russia, BuildingKind::Mill);
    assert_eq!(stats.cost, data::building_stats(BuildingKind::Mill).cost);
    assert_eq!(stats.yields, Yields::new(4, 1, 0, 0));

    let off = FactionRuleSet::from_iter([FactionRule::RussiaZemstvo]);
    let ablated = data::building_stats_for_rules(off, Faction::Russia, BuildingKind::Mill);
    assert_eq!(ablated.yields, Yields::new(3, 0, 0, 0));
}

#[test]
fn scorched_earth_requires_20_improvements_destroys_all_grants_2_permanent_vp_once() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c1 = found(&mut s, P0, Hex::from_offset(4, 4), 2);
    let c2 = found(&mut s, P0, Hex::from_offset(10, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    s.player_mut(P0).techs.insert(TechId::IronWorking);

    let c1_pos = s.cities[&c1].pos;
    let c2_pos = s.cities[&c2].pos;
    let mut owned_tiles: Vec<Hex> = Vec::new();
    for idx in 0..s.map.tiles.len() {
        let h = s.map.hex_at(idx);
        if h == c1_pos || h == c2_pos {
            continue;
        }
        if owned_tiles.len() < 20 && h.distance(c1_pos) <= 4 {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(P0);
            t.city = Some(c1);
            owned_tiles.push(h);
        }
    }
    assert_eq!(owned_tiles.len(), 20);
    for (i, &h) in owned_tiles.iter().take(19).enumerate() {
        let t = s.map.get_mut(h).unwrap();
        t.improved = true;
        if i < 2 {
            t.resource = Some(Resource::Iron);
            t.terrain_improvement = None;
        } else {
            t.terrain_improvement = Some(ImprovementKind::Farm);
        }
    }
    assert!(rules::actions::scorched_earth_blocker(&s, P0).is_some());

    {
        let t = s.map.get_mut(owned_tiles[19]).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Mine);
    }
    assert!(rules::actions::scorched_earth_blocker(&s, P0).is_none());

    let view = player_view(&s, P0);
    let se = view.actions.scorched_earth.expect("ScorchedEarthView");
    assert_eq!(se.required, goals::RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS);
    assert_eq!(se.improvements, 20);
    assert_eq!(se.strategic_deposits, 2);
    assert!(se.blocker.is_none());

    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::Action {
            action: Action::ScorchedEarth,
        }],
    );
    orders.insert(P1, vec![]);
    let (s, events) = step(s, orders);

    assert_eq!(
        s.map
            .tiles
            .iter()
            .filter(|t| t.owner == Some(P0) && (t.improved || t.terrain_improvement.is_some()))
            .count(),
        0
    );
    assert!(s.player(P0).scorched_earth_used);
    assert!(s.player(P0).faction_goal_done);
    assert!(goals::reached(&s, P0));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ScorchedEarth {
            player,
            improvements_destroyed: 20,
            strategic_destroyed: 2
        } if *player == P0
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::FactionGoalCompleted { player, faction: Faction::Russia, vp: 2, again: false }
            if *player == P0
    )));
    let goal_vp: u32 = scoring::vp(&s, P0)
        .iter()
        .filter(|(src, _)| matches!(src, VpSource::FactionGoal { .. }))
        .map(|(_, n)| *n)
        .sum();
    assert_eq!(goal_vp, 2);

    assert!(rules::actions::scorched_earth_blocker(&s, P0).is_some());
}

#[test]
fn russia_ablation_switches_work() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c = found(&mut s, P0, Hex::from_offset(4, 4), 1);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 2);
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };

    s.setup.rule_experiments.faction_rules_off =
        FactionRuleSet::from_iter([FactionRule::RussiaConscription, FactionRule::RussiaGoal]);
    assert_eq!(
        economy::production_cost(&s, P0, spear),
        data::unit_stats(UnitKind::Spearman).cost
    );
    assert!(economy::production_blocker(&s, &s.cities[&c], spear, true).is_none());
    assert_eq!(
        rules::actions::scorched_earth_blocker(&s, P0).as_deref(),
        Some(goals::SWITCHED_OFF)
    );
}

#[test]
fn cossack_grouped_city_assault_matches_resolution_as_attacker_and_defender() {
    // Part A: Russian Cossack attacking a German city from adjacent to Russian territory.
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c_ru = found(&mut s, P0, Hex::from_offset(4, 4), 2);
    let c_de = found(&mut s, P1, Hex::from_offset(8, 4), 2);
    let bridge = Hex::from_offset(6, 4);
    s.map.get_mut(bridge).unwrap().owner = Some(P0);
    s.map.get_mut(bridge).unwrap().city = Some(c_ru);
    let de_pos = s.cities[&c_de].pos;
    // Pick a tile adjacent to de_pos that is also adjacent to Russian territory.
    let atk_pos = de_pos
        .neighbors()
        .into_iter()
        .find(|&h| combat::in_or_adjacent_own_territory(&s, P0, h) && s.city_at(h).is_none())
        .expect("homeland attack hex");
    let cossack = game::spawn_unit(&mut s, P0, UnitKind::Cavalry, atk_pos);
    let view = player_view(&s, P0);
    let fc = forecast_city_assault(&view, cossack, de_pos, AttackMode::Melee, &[])
        .expect("assault forecast");
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: cossack,
            to: de_pos,
        }],
    );
    orders.insert(P1, vec![]);
    let (after, _) = step(s, orders);
    assert_eq!(
        fc.city_hp_after, after.cities[&c_de].hp,
        "grouped assault forecast must match resolution for Cossack attacker"
    );
    let _ = c_ru;

    // Part B: German attackers assaulting a Russian city defended by a Cossack garrison + Cossack supporter.
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c_ru = found(&mut s, P0, Hex::from_offset(6, 5), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(13, 9), 2);
    let ru_pos = s.cities[&c_ru].pos;
    let neighbors = ru_pos.neighbors();
    let ru_garrison = game::spawn_unit(&mut s, P0, UnitKind::Cavalry, ru_pos);
    let ru_support = game::spawn_unit(&mut s, P0, UnitKind::Cavalry, neighbors[0]);
    let de_a1 = game::spawn_unit(&mut s, P1, UnitKind::Rifleman, neighbors[2]);
    // Put Russian city at 1 HP so a single hit overflows cleanly into both Cossack defenders.
    s.cities.get_mut(&c_ru).unwrap().hp = 1;

    let view = player_view(&s, P1);
    let fc = forecast::forecast_city_assault_supported(
        &view,
        de_a1,
        ru_pos,
        AttackMode::Melee,
        &[],
        &[ru_support],
    )
    .expect("assault forecast vs Cossack defenders");
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: ru_support,
            to: ru_pos,
        }],
    );
    orders.insert(
        P1,
        vec![Order::MoveUnit {
            unit: de_a1,
            to: ru_pos,
        }],
    );
    let (after, _) = step(s, orders);
    let gar_hp_after = after.units.get(&ru_garrison).map_or(0, |u| u.hp);
    let sup_hp_after = after.units.get(&ru_support).map_or(0, |u| u.hp);
    assert_eq!(
        fc.garrison.as_ref().unwrap().hp_after,
        gar_hp_after,
        "Cossack garrison HP in grouped assault forecast must not double-count homeland bonus"
    );
    assert_eq!(
        fc.supporters[0].hp_after, sup_hp_after,
        "Cossack supporter HP in grouped assault forecast must not double-count homeland bonus"
    );
}

#[test]
fn scorched_earth_preview_and_execution_match_with_pillaged_tiles_and_mismatched_strategic_improvements()
 {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c1 = found(&mut s, P0, Hex::from_offset(4, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    s.player_mut(P0).techs.insert(TechId::Combustion);

    let c1_pos = s.cities[&c1].pos;
    let mut owned_tiles: Vec<Hex> = Vec::new();
    for idx in 0..s.map.tiles.len() {
        let h = s.map.hex_at(idx);
        if h == c1_pos {
            continue;
        }
        if owned_tiles.len() < 21 && h.distance(c1_pos) <= 4 {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(P0);
            t.city = Some(c1);
            owned_tiles.push(h);
        }
    }
    assert_eq!(owned_tiles.len(), 21);

    // Tile 0: intact Iron Mine (counts as standing, total, AND strategic supply lost).
    {
        let t = s.map.get_mut(owned_tiles[0]).unwrap();
        t.resource = Some(Resource::Iron);
        t.improved = true;
        t.terrain_improvement = None;
    }
    // Tile 1: Farm over revealed Oil (mismatched terrain improvement: counts as standing & total,
    // does NOT supply Oil so must NOT count as strategic supply lost).
    {
        let t = s.map.get_mut(owned_tiles[1]).unwrap();
        t.resource = Some(Resource::Oil);
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
    }
    // Tile 2: pillaged Iron Mine (does NOT count as standing or strategic supply lost,
    // DOES count in total improvements destroyed on execution).
    {
        let t = s.map.get_mut(owned_tiles[2]).unwrap();
        t.resource = Some(Resource::Iron);
        t.improved = true;
        t.pillaged = true;
        t.terrain_improvement = None;
    }
    // Tiles 3..=19 (17 tiles): standing Farms -> 19 standing total (blocked), 20 total improved.
    for &h in &owned_tiles[3..20] {
        let t = s.map.get_mut(h).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
    }
    assert!(rules::actions::scorched_earth_blocker(&s, P0).is_some());
    let view_blocked = player_view(&s, P0);
    let se_blocked = view_blocked.actions.scorched_earth.expect("view");
    assert_eq!(se_blocked.standing, 19);
    assert_eq!(se_blocked.improvements, 20);
    assert_eq!(se_blocked.strategic_deposits, 1);

    // Tile 20: 20th standing Farm -> now 20 standing, 21 total (including pillaged), 1 strategic supply.
    {
        let t = s.map.get_mut(owned_tiles[20]).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
    }
    let view_ok = player_view(&s, P0);
    let se_ok = view_ok.actions.scorched_earth.expect("view");
    assert_eq!(se_ok.standing, 20);
    assert_eq!(se_ok.improvements, 21);
    assert_eq!(se_ok.strategic_deposits, 1);
    assert!(se_ok.blocker.is_none());

    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::Action {
            action: Action::ScorchedEarth,
        }],
    );
    orders.insert(P1, vec![]);
    let (after, events) = step(s, orders);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ScorchedEarth {
            player,
            improvements_destroyed: 21,
            strategic_destroyed: 1
        } if *player == P0
    )));
    assert_eq!(
        after
            .map
            .tiles
            .iter()
            .filter(|t| t.owner == Some(P0) && (t.improved || t.pillaged))
            .count(),
        0
    );
}

#[test]
fn conscription_purchase_only_shrinks_and_never_claims_new_tiles_on_underclaimed_city() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    // Pop 4 city with 0 grown tiles (under-claimed, e.g. boxed in earlier and now surrounded by free land).
    let c = found(&mut s, P0, Hex::from_offset(5, 5), 4);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    s.player_mut(P0).gold = 500;
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);

    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let mut events = Vec::new();
    rules::cities::apply_city_orders(
        &mut s,
        P0,
        &[Order::BuyItem {
            city: c,
            item: spear,
        }],
        &mut events,
    );
    // Population dropped 4 -> 3, and NO new tile was claimed early during purchase resolution.
    assert_eq!(s.cities[&c].population, 3);
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);
}

#[test]
fn scorched_earth_validation_checks_post_city_projected_state_after_conscript_purchase() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c1 = found(&mut s, P0, Hex::from_offset(4, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    s.player_mut(P0).gold = 500;

    // Advance one turn so c1 claims its 1 grown tile at pop 2.
    s.cities.get_mut(&c1).unwrap().food_stored = 0;
    let mut empty = BTreeMap::new();
    empty.insert(P0, vec![]);
    empty.insert(P1, vec![]);
    let (mut s, _) = step(s, empty);
    assert_eq!(s.cities[&c1].population, 2);
    assert_eq!(s.cities[&c1].grown_tiles.len(), 1);
    let grown_hex = s.cities[&c1].grown_tiles[0];

    // Give Russia exactly 20 standing owned improvements, INCLUDING `grown_hex`.
    let c1_pos = s.cities[&c1].pos;
    let mut count = 0;
    {
        let t = s.map.get_mut(grown_hex).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
        count += 1;
    }
    for idx in 0..s.map.tiles.len() {
        if count >= 20 {
            break;
        }
        let h = s.map.hex_at(idx);
        if h == c1_pos || h == grown_hex {
            continue;
        }
        if h.distance(c1_pos) <= 4 {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(P0);
            t.city = Some(c1);
            t.improved = true;
            t.terrain_improvement = Some(ImprovementKind::Farm);
            count += 1;
        }
    }
    assert_eq!(count, 20);
    // Standalone Scorched Earth is valid at turn start.
    assert!(
        validate_orders(
            &s,
            P0,
            &[Order::Action {
                action: Action::ScorchedEarth
            }]
        )
        .is_empty()
    );

    // Combined with buying a conscript Spearman in c1 (drops pop 2 -> 1, releasing `grown_hex`),
    // only 19 standing improvements remain post-purchase, so validation MUST reject Scorched Earth!
    let combined = vec![
        Order::BuyItem {
            city: c1,
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        },
        Order::Action {
            action: Action::ScorchedEarth,
        },
    ];
    let errs = validate_orders(&s, P0, &combined);
    assert!(
        errs.iter()
            .any(|e| e.index == 1 && e.message.contains("19")),
        "expected Scorched Earth validation error after conscript purchase releases 20th tile, got {errs:?}"
    );
}

#[test]
fn research_unlock_preview_reflects_mass_conscription_cost_and_pop_gate() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    // City 1: pop 1 (cannot train land military conscripts).
    let pop1 = found(&mut s, P0, Hex::from_offset(3, 3), 1);
    // City 2: pop 2 (can train land military conscripts).
    let pop2 = found(&mut s, P0, Hex::from_offset(9, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);

    let unlocks = legatum_core::research::tech_unlocks(&s, P0);
    let comp = unlocks
        .iter()
        .find(|u| {
            u.tech == TechId::Engineering
                && u.item
                    == ProductionItem::Unit {
                        unit: UnitKind::CompositeArcher,
                    }
        })
        .expect("Engineering should unlock Composite Archer");

    // Mass Conscription halves Composite Archer's listed cost (90 -> 45) and appears in breakdown.
    let expected_cost = economy::production_cost(
        &s,
        P0,
        ProductionItem::Unit {
            unit: UnitKind::CompositeArcher,
        },
    );
    assert_eq!(comp.cost, expected_cost);
    assert_eq!(comp.cost_breakdown.total, expected_cost);
    assert!(
        comp.cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Mass Conscription") && *amount < 0),
        "expected Mass Conscription discount line in breakdown, got {:?}",
        comp.cost_breakdown
    );
    assert_eq!(comp.min_population, 2);

    // Pop-1 Russian city is blocked and has no build_turns ETA; pop-2 Russian city is eligible.
    let c1 = comp.cities.iter().find(|c| c.city == pop1).unwrap();
    assert_eq!(c1.blocker.as_deref(), Some("Needs population 2"));
    assert_eq!(c1.build_turns, None);

    let c2 = comp.cities.iter().find(|c| c.city == pop2).unwrap();
    assert_eq!(c2.blocker, None);
    assert!(c2.build_turns.is_some());

    // With Military Science researched and Rifling pending, stacked -50% + -10% discounts
    // in `cost_breakdown` must sum to the exact headline cost (290 -> 145 -> 130).
    s.player_mut(P0).techs.insert(TechId::MilitaryScience);
    let unlocks_ms = legatum_core::research::tech_unlocks(&s, P0);
    let rifle = unlocks_ms
        .iter()
        .find(|u| {
            u.tech == TechId::Rifling
                && u.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Rifleman,
                    }
        })
        .expect("Rifling should unlock Rifleman");
    let expected_rifle = economy::production_cost(
        &s,
        P0,
        ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        },
    );
    assert_eq!(rifle.cost, expected_rifle);
    assert_eq!(rifle.cost_breakdown.total, expected_rifle);
    assert!(
        rifle
            .cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Mass Conscription") && *amount < 0),
        "expected Mass Conscription line in Rifleman breakdown, got {:?}",
        rifle.cost_breakdown
    );
    assert!(
        rifle
            .cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Military Science") && *amount < 0),
        "expected Military Science line in Rifleman breakdown, got {:?}",
        rifle.cost_breakdown
    );
}

#[test]
fn russia_capital_starts_at_population_2_and_can_queue_a_spearman_on_turn_1() {
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let mut setup = GameSetup::standard(77, [Faction::Russia, Faction::Rome]);
    let s = new_game(&setup);
    let capital = |s: &GameState, p: PlayerId| s.capital_of(p).expect("capital").id;
    let ru = capital(&s, P0);
    let ro = capital(&s, P1);
    // Russia's capital is population 2 with its second tile claimed, as if it had grown.
    assert_eq!(s.cities[&ru].population, 2);
    assert_eq!(s.cities[&ru].grown_tiles.len(), 1);
    assert_eq!(s.cities[&ru].food_stored, 0);
    // Other factions still start at 1.
    assert_eq!(s.cities[&ro].population, 1);
    assert!(s.cities[&ro].grown_tiles.is_empty());
    // Mass Conscription's population gate is met on turn 1: a Spearman can be queued.
    assert!(economy::production_blocker(&s, &s.cities[&ru], spear, true).is_none());
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::SetProduction {
            city: ru,
            item: spear,
        }],
    );
    orders.insert(P1, vec![]);
    let (next, events) = step(s, orders);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == P0)),
        "{events:?}"
    );
    assert_eq!(next.cities[&ru].producing, Some(spear));

    // Ablated: the ordinary population-1 start, and the Spearman is blocked.
    setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::RussiaStartPopulation);
    let off = new_game(&setup);
    let ru = capital(&off, P0);
    assert_eq!(off.cities[&ru].population, 1);
    assert!(off.cities[&ru].grown_tiles.is_empty());
    assert!(economy::production_blocker(&off, &off.cities[&ru], spear, true).is_some());
}
