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
