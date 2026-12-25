use crate::game::spawn_unit;
use crate::rules::cities::tests::{P0, P1, at, found, test_game};
use crate::rules::cities::{check_found_city, found_city};
use crate::{BuildingKind, Faction, GameState, Order, ProductionItem, TechId, UnitKind, data};

fn rome() -> GameState {
    let mut state = test_game(&[(Faction::Rome, 0), (Faction::Athens, 1)]);
    state.player_mut(P0).gold = 1_000;
    state
}

fn promoted(state: &mut GameState, kind: UnitKind, pos: crate::Hex) -> crate::UnitId {
    let id = spawn_unit(state, P0, kind, pos);
    state.units.get_mut(&id).unwrap().xp = crate::rules::promotion::threshold(1).unwrap();
    id
}

#[test]
fn roman_veterans_found_without_gold_or_price_escalation() {
    let mut state = rome();
    assert!(!data::available_to_faction(
        Faction::Rome,
        ProductionItem::Unit {
            unit: UnitKind::Settler
        }
    ));
    let capital = found(&mut state, P0, at(5, 5));
    state.cities.get_mut(&capital).unwrap().production_stored = 49;
    assert_eq!(
        state.player(P0).settlers_trained,
        0,
        "founding a capital does not count as training a Settler"
    );
    state.player_mut(P0).gold = 0;
    let id = promoted(&mut state, UnitKind::Spearman, at(11, 5));
    let city = found_city(&mut state, id, &mut Vec::new()).unwrap();
    assert_eq!(state.cities[&city].population, 1);
    assert!(!state.units.contains_key(&id));
    assert_eq!(state.player(P0).gold, 0);
    assert_eq!(
        state.cities[&capital].production_stored, 49,
        "veteran founding does not spend a city's banked Production"
    );
    assert_eq!(state.player(P0).settlers_trained, 0);
    let legionary = promoted(&mut state, UnitKind::Phalangite, at(17, 5));
    let second_city = found_city(&mut state, legionary, &mut Vec::new()).unwrap();
    assert_eq!(state.cities[&second_city].population, 2);
    assert_eq!(state.player(P0).gold, 0);
    assert_eq!(state.player(P0).settlers_trained, 0);
    let restored: GameState =
        serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
    assert_eq!(restored.player(P0).faction, Faction::Rome);
    assert_eq!(restored.player(P0).settlers_trained, 0);
    assert_eq!(restored.cities[&second_city].population, 2);
}

#[test]
fn failed_foundation_spends_nothing_and_captured_settlers_still_work() {
    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    let veteran = promoted(&mut state, UnitKind::Spearman, at(11, 5));
    state.player_mut(P0).gold = 0;
    state.units.get_mut(&veteran).unwrap().hp = 99;
    assert!(
        check_found_city(&state, veteran)
            .unwrap_err()
            .contains("full health")
    );
    state.units.get_mut(&veteran).unwrap().hp = 100;
    state.units.get_mut(&veteran).unwrap().xp = 0;
    assert!(
        check_found_city(&state, veteran)
            .unwrap_err()
            .contains("promotion")
    );
    state.units.get_mut(&veteran).unwrap().xp = crate::rules::promotion::threshold(1).unwrap();
    state.units.get_mut(&veteran).unwrap().pos = at(6, 5);
    assert!(
        check_found_city(&state, veteran)
            .unwrap_err()
            .contains("Too close")
    );
    assert!(state.units.contains_key(&veteran));
    assert_eq!(state.player(P0).gold, 0);
    assert_eq!(state.player(P0).settlers_trained, 0);
    let captured = spawn_unit(&mut state, P0, UnitKind::Settler, at(12, 5));
    found_city(&mut state, captured, &mut Vec::new()).unwrap();
    assert_eq!(state.player(P0).gold, 0);
    assert_eq!(state.player(P0).settlers_trained, 0);
}

#[test]
fn castrum_restores_fifty_hp_on_one_melee_upgrade_order() {
    let mut state = rome();
    let city = found(&mut state, P0, at(5, 5));
    state
        .cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    state.player_mut(P0).techs.extend([
        TechId::Mathematics,
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Feudalism,
    ]);
    state.map.get_mut(at(5, 5).neighbors()[0]).unwrap().resource = Some(crate::Resource::Iron);
    let id = spawn_unit(&mut state, P0, UnitKind::Spearman, at(5, 5));
    state.units.get_mut(&id).unwrap().hp = 40;
    assert!(crate::rules::units::check_upgrade(&state, P0, id, state.player(P0).gold).is_ok());
    let mut no_castrum = state.clone();
    no_castrum
        .cities
        .get_mut(&city)
        .unwrap()
        .buildings
        .remove(&BuildingKind::Walls);
    let order = [Order::UpgradeUnit { unit: id }];
    let mut events = Vec::new();
    crate::rules::units::apply_unit_orders(
        &mut state,
        &std::collections::BTreeMap::from([(P0, order.as_slice())]),
        &mut events,
    );
    assert_eq!(state.units[&id].kind, UnitKind::Pikeman, "{events:?}");
    assert_eq!(state.units[&id].hp, 90);
    let mut capped = state.clone();
    capped.units.get_mut(&id).unwrap().kind = UnitKind::Spearman;
    capped.units.get_mut(&id).unwrap().hp = 80;
    crate::rules::units::apply_unit_orders(
        &mut capped,
        &std::collections::BTreeMap::from([(P0, order.as_slice())]),
        &mut Vec::new(),
    );
    assert_eq!(
        capped.units[&id].hp, 100,
        "a single upgrade heals at most to full health"
    );
    crate::rules::units::apply_unit_orders(
        &mut no_castrum,
        &std::collections::BTreeMap::from([(P0, order.as_slice())]),
        &mut Vec::new(),
    );
    assert_eq!(
        no_castrum.units[&id].hp, 40,
        "ordinary Walls do not heal an upgrade"
    );
}

#[test]
fn simultaneous_roman_founders_in_conflicting_sites_both_keep_their_units_and_gold() {
    let mut state = test_game(&[(Faction::Rome, 0), (Faction::Rome, 1)]);
    state.player_mut(P0).gold = 200;
    state.player_mut(P1).gold = 200;
    let a = promoted(&mut state, UnitKind::Spearman, at(9, 9));
    let b = spawn_unit(&mut state, P1, UnitKind::Spearman, at(10, 9));
    state.units.get_mut(&b).unwrap().xp = crate::rules::promotion::threshold(1).unwrap();
    let mut events = Vec::new();
    let candidates =
        crate::rules::units::found_city_candidates(&state, &[(P0, a), (P1, b)], &mut events);
    assert!(candidates.is_empty());
    assert!(state.units.contains_key(&a) && state.units.contains_key(&b));
    assert_eq!(state.player(P0).gold, 200);
    assert_eq!(state.player(P1).gold, 200);
}

#[test]
fn nonconflicting_same_turn_foundations_do_not_spend_gold() {
    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    let a = promoted(&mut state, UnitKind::Spearman, at(11, 5));
    let b = promoted(&mut state, UnitKind::Spearman, at(17, 5));
    let gold = state.player(P0).gold;
    let candidates =
        crate::rules::units::found_city_candidates(&state, &[(P0, a), (P0, b)], &mut Vec::new());
    assert_eq!(candidates.len(), 2);
    found_city(&mut state, a, &mut Vec::new()).unwrap();
    found_city(&mut state, b, &mut Vec::new()).unwrap();
    assert_eq!(state.player(P0).gold, gold);
    assert_eq!(state.player(P0).settlers_trained, 0);
}

#[test]
fn founding_rechecks_health_after_the_order_and_before_healing() {
    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    let veteran = promoted(&mut state, UnitKind::Spearman, at(11, 5));
    let gold = state.player(P0).gold;
    let order = [Order::FoundCity { unit: veteran }];
    let plan = crate::rules::units::apply_unit_orders(
        &mut state,
        &std::collections::BTreeMap::from([(P0, order.as_slice())]),
        &mut Vec::new(),
    );
    assert_eq!(plan.found, [(P0, veteran)]);
    state.units.get_mut(&veteran).unwrap().hp = 99; // Phase 2-4 combat left a wound.
    let mut events = Vec::new();
    assert!(
        crate::rules::units::found_city_candidates(&state, &plan.found, &mut events).is_empty()
    );
    assert!(events.iter().any(
        |e| matches!(e, crate::Event::OrderFailed { reason, .. } if reason.contains("full health"))
    ));
    assert!(state.units.contains_key(&veteran));
    assert_eq!(state.player(P0).gold, gold);
    assert_eq!(state.player(P0).settlers_trained, 0);
}

/// A level-3 Roman melee veteran standing on a legal site beside Athens's border (Athens holds
/// a city at 5,5), and that site.
fn colonia_setup() -> (GameState, crate::UnitId, crate::Hex) {
    let mut state = rome();
    let athens = found(&mut state, P1, at(5, 5));
    // A new city's land is one ring, and no city may be founded within three tiles of another,
    // so a site beside the border exists once the rival city has grown a second ring.
    for h in at(5, 5).within(2) {
        if let Some(t) = state.map.get_mut(h) {
            t.owner = Some(P1);
        }
    }
    let _ = athens;
    found(&mut state, P0, at(15, 15));
    let id = spawn_unit(&mut state, P0, UnitKind::Spearman, at(0, 0));
    state.units.get_mut(&id).unwrap().xp =
        crate::rules::promotion::threshold(crate::goals::COLONIA_LEVEL).unwrap();
    let site = (0..20)
        .flat_map(|c| (0..20).map(move |r| at(c, r)))
        .find(|&h| {
            state.units.get_mut(&id).unwrap().pos = h;
            crate::goals::colonia_site(&state, P0, h) && check_found_city(&state, id).is_ok()
        })
        .expect("a legal site beside the rival border");
    state.units.get_mut(&id).unwrap().pos = site;
    (state, id, site)
}

#[test]
fn level_three_veteran_founds_the_colonia_beside_a_rival_border_and_it_scores() {
    let (mut state, id, _) = colonia_setup();
    assert!(crate::goals::founds_colonia(&state, &state.units[&id]));
    let city = found_city(&mut state, id, &mut Vec::new()).unwrap();
    assert_eq!(state.player(P0).colonia_city, Some(city));
    assert_eq!(crate::goals::colonia_holder(&state, P0), Some(P0));
    let mut events = Vec::new();
    crate::scoring::update(&mut state, &mut events);
    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::FactionGoalCompleted { player, .. } if *player == P0
    )));
    assert!(crate::goals::holders(&state).contains(&(P0, P0)));
    // Public: every empire's view lists the colony with its place.
    let view = crate::view::player_view(&state, P1);
    assert_eq!(view.colonias.len(), 1);
    assert_eq!(view.colonias[0].city, city);
    assert_eq!(view.colonias[0].holder, P0);
    // One Colonia at a time: a second level-3 veteran founds an ordinary city.
    assert!(!crate::goals::colonia_open(&state, P0));
}

#[test]
fn the_colonia_goal_label_calls_only_a_healthy_veteran_ready() {
    let (mut state, id, site) = colonia_setup();
    let label = |s: &GameState| crate::view::player_view(s, P0).faction_goal.unwrap().label;
    let ready = "A level 3 melee veteran is ready to found it";
    assert_eq!(label(&state), ready);
    state.units.get_mut(&id).unwrap().hp = data::UNIT_HP - 1;
    assert!(check_found_city(&state, id).is_err());
    assert_eq!(
        label(&state),
        "Your level 3 melee veteran must heal to full health first"
    );
    // A second, healthy veteran makes it ready, but only at level 3.
    let other = promoted(&mut state, UnitKind::Spearman, site.neighbors()[0]);
    assert_eq!(
        label(&state),
        "Your level 3 melee veteran must heal to full health first"
    );
    state.units.get_mut(&other).unwrap().xp = state.units[&id].xp;
    assert_eq!(label(&state), ready);
}

#[test]
fn the_colonia_needs_level_three_a_melee_founder_and_a_rival_border() {
    // Level 2 is not enough.
    let (mut state, id, _) = colonia_setup();
    state.units.get_mut(&id).unwrap().xp =
        crate::rules::promotion::threshold(crate::goals::COLONIA_LEVEL - 1).unwrap();
    assert!(!crate::goals::founds_colonia(&state, &state.units[&id]));
    let city = found_city(&mut state, id, &mut Vec::new()).unwrap();
    assert_eq!(state.player(P0).colonia_city, None);
    assert!(state.cities.contains_key(&city));

    // Away from every rival border, a level-3 veteran founds an ordinary city.
    let (mut state, id, _) = colonia_setup();
    let far = (0..20)
        .flat_map(|c| (0..20).map(move |r| at(c, r)))
        .find(|&h| {
            state.units.get_mut(&id).unwrap().pos = h;
            !crate::goals::colonia_site(&state, P0, h) && check_found_city(&state, id).is_ok()
        })
        .expect("a legal site away from the rival border");
    state.units.get_mut(&id).unwrap().pos = far;
    found_city(&mut state, id, &mut Vec::new()).unwrap();
    assert_eq!(state.player(P0).colonia_city, None);

    // Rome's own border does not count as a rival's.
    let (state, _, site) = colonia_setup();
    assert!(!crate::goals::beside_rival_border(
        site,
        |h| state.map.get(h).and_then(|t| t.owner),
        |o| o != P1 && !state.same_team(P0, o),
    ));
}

#[test]
fn a_captured_colonia_scores_for_its_captor_and_a_razed_one_can_be_refounded() {
    let (mut state, id, _) = colonia_setup();
    let city = found_city(&mut state, id, &mut Vec::new()).unwrap();
    crate::scoring::update(&mut state, &mut Vec::new());
    crate::rules::battle::capture_city(&mut state, city, P1, &mut Vec::new());
    assert_eq!(crate::goals::colonia_holder(&state, P0), Some(P1));
    let mut events = Vec::new();
    crate::scoring::update(&mut state, &mut events);
    assert!(crate::goals::holders(&state).contains(&(P0, P1)));
    assert!(!crate::goals::colonia_open(&state, P0));
    // Gone from the map: Rome may found another.
    state.cities.remove(&city);
    assert_eq!(crate::goals::colonia_holder(&state, P0), None);
    assert!(crate::goals::colonia_open(&state, P0));
    crate::scoring::update(&mut state, &mut Vec::new());
    assert!(
        !crate::goals::holders(&state)
            .iter()
            .any(|(of, _)| *of == P0)
    );
}

#[test]
fn the_rome_goal_switch_turns_the_colonia_off() {
    let (mut state, id, _) = colonia_setup();
    state
        .setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::RomeGoal);
    assert!(!crate::goals::founds_colonia(&state, &state.units[&id]));
}

#[test]
fn a_colonia_founder_is_recommended_only_colonia_sites() {
    let (state, id, _) = colonia_setup();
    let view = crate::view::player_view(&state, P0);
    let unit = view.units.iter().find(|u| u.id == id).unwrap();
    let scores = crate::settlement::settlement_scores(&view, unit, &[]);
    assert!(
        scores.iter().any(|s| s.colonia),
        "the veteran knows a Colonia site"
    );
    let ranked: Vec<_> = scores.iter().filter(|s| s.rank.is_some()).collect();
    assert!(
        !ranked.is_empty(),
        "at least one Colonia site is recommended"
    );
    assert!(
        ranked.iter().all(|s| s.colonia),
        "every marker sits on a Colonia site"
    );
    // An ordinary founder (a level-1 veteran) is ranked as before: no Colonia flags, no border-risk sites.
    let mut low = state.clone();
    low.units.get_mut(&id).unwrap().xp = crate::rules::promotion::threshold(1).unwrap();
    let view = crate::view::player_view(&low, P0);
    let unit = view.units.iter().find(|u| u.id == id).unwrap();
    let scores = crate::settlement::settlement_scores(&view, unit, &[]);
    assert!(scores.iter().all(|s| !s.colonia));
    assert!(
        scores
            .iter()
            .filter(|s| s.rank.is_some())
            .all(|s| !s.border_risk)
    );
}

#[test]
fn roman_units_get_50_percent_bonus_attacking_barbarians_melee_and_ranged() {
    use crate::combat::{ROME_VS_BARBARIANS_LABEL, base_damage};
    use crate::forecast::{
        AttackMode, CombinedAttackInput, CombinedAttackKind, forecast_attack_mode,
        forecast_combined_attack,
    };
    use crate::rules::battle::{FightKind, Target, plan_fight};
    use crate::types::PlayerId;
    use std::collections::BTreeMap;

    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    // Place Roman Spearman (base 20 -> +10 = 30) and Roman Archer (ranged 18 -> +9 = 27)
    // near a Barbarian Spearman (base 20) on flat Grassland so terrain is 0.
    let spear_pos = at(7, 5);
    let archer_pos = at(6, 5);
    let barb_pos = at(8, 5);
    for h in [spear_pos, archer_pos, barb_pos] {
        if let Some(t) = state.map.get_mut(h) {
            t.terrain = crate::Terrain::Grassland;
        }
    }
    let roman_spear = spawn_unit(&mut state, P0, UnitKind::Spearman, spear_pos);
    let roman_archer = spawn_unit(&mut state, P0, UnitKind::Archer, archer_pos);
    let barb = spawn_unit(
        &mut state,
        PlayerId::BARBARIAN,
        UnitKind::Spearman,
        barb_pos,
    );

    // 1. Melee attack: plan_fight vs forecast_attack_mode
    let melee_fight = plan_fight(&state, 1, roman_spear, Target::Unit(barb), FightKind::Melee);
    assert_eq!(melee_fight.attacker_strength.total, 30);
    assert!(
        melee_fight
            .attacker_strength
            .parts
            .iter()
            .any(|(label, delta)| label == ROME_VS_BARBARIANS_LABEL && *delta == 10),
        "expected Rome vs Barbarians breakdown line in melee fight: {:?}",
        melee_fight.attacker_strength.parts
    );
    assert_eq!(melee_fight.defender_strength.total, 20);
    assert_eq!(melee_fight.damage_to_defender, base_damage(30, 20));
    assert_eq!(melee_fight.damage_to_attacker, base_damage(20, 30));

    let view = crate::view::player_view(&state, P0);
    let melee_forecast =
        forecast_attack_mode(&view, roman_spear, barb_pos, AttackMode::Melee).unwrap();
    assert_eq!(
        melee_forecast.attacker_strength,
        melee_fight.attacker_strength
    );
    assert_eq!(
        melee_forecast.defender_strength,
        melee_fight.defender_strength
    );
    assert_eq!(
        melee_forecast.expected_damage_to_defender,
        melee_fight.damage_to_defender
    );
    assert_eq!(
        melee_forecast.expected_damage_to_attacker,
        melee_fight.damage_to_attacker
    );

    // 2. Ranged attack: plan_fight vs forecast_attack_mode
    let archer_base = data::unit_stats(UnitKind::Archer).ranged;
    let archer_bonus = archer_base * data::ROME_BARBARIAN_BONUS_PERCENT / 100;
    let ranged_fight = plan_fight(
        &state,
        1,
        roman_archer,
        Target::Unit(barb),
        FightKind::Ranged,
    );
    assert_eq!(
        ranged_fight.attacker_strength.total,
        archer_base + archer_bonus
    );
    assert!(
        ranged_fight
            .attacker_strength
            .parts
            .iter()
            .any(|(label, delta)| label == ROME_VS_BARBARIANS_LABEL && *delta == archer_bonus),
        "expected Rome vs Barbarians breakdown line in ranged fight: {:?}",
        ranged_fight.attacker_strength.parts
    );
    let ranged_forecast =
        forecast_attack_mode(&view, roman_archer, barb_pos, AttackMode::Ranged).unwrap();
    assert_eq!(
        ranged_forecast.attacker_strength,
        ranged_fight.attacker_strength
    );
    assert_eq!(
        ranged_forecast.expected_damage_to_defender,
        ranged_fight.damage_to_defender
    );

    // 3. Combined forecast stays consistent with individual +50% strengths
    let combined = forecast_combined_attack(
        &view,
        barb_pos,
        &[
            CombinedAttackInput {
                unit: roman_archer,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
            },
            CombinedAttackInput {
                unit: roman_spear,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
            },
        ],
    )
    .unwrap();
    assert_eq!(combined.ranged_damage, ranged_fight.damage_to_defender);
    assert!(
        combined.melee_damage >= melee_fight.damage_to_defender,
        "combined melee damage against wounded barbarian should be at least full-HP melee damage: {combined:?}"
    );

    // 4. Live resolve_turn matches melee forecast damage exactly
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: roman_spear,
            to: barb_pos,
        }],
    );
    let (next, _) = crate::resolve_turn(&state, &orders);
    let expected_barb_hp = 100 - melee_forecast.expected_damage_to_defender;
    assert_eq!(
        next.units.get(&barb).map_or(0, |u| u.hp),
        expected_barb_hp.max(0),
        "live resolution must match forecast damage"
    );
}

#[test]
fn roman_units_get_50_percent_bonus_defending_against_barbarians() {
    use crate::combat::{ROME_VS_BARBARIANS_LABEL, base_damage};
    use crate::rules::battle::{FightKind, Target, plan_fight};
    use crate::types::PlayerId;

    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    let roman_pos = at(7, 5);
    let barb_pos = at(8, 5);
    for h in [roman_pos, barb_pos] {
        if let Some(t) = state.map.get_mut(h) {
            t.terrain = crate::Terrain::Grassland;
        }
    }
    let roman_spear = spawn_unit(&mut state, P0, UnitKind::Spearman, roman_pos);
    let barb = spawn_unit(
        &mut state,
        PlayerId::BARBARIAN,
        UnitKind::Spearman,
        barb_pos,
    );

    let fight = plan_fight(&state, 1, barb, Target::Unit(roman_spear), FightKind::Melee);
    assert_eq!(fight.attacker_strength.total, 20);
    assert_eq!(fight.defender_strength.total, 30);
    assert!(
        fight
            .defender_strength
            .parts
            .iter()
            .any(|(label, delta)| label == ROME_VS_BARBARIANS_LABEL && *delta == 10),
        "expected Rome vs Barbarians breakdown line when defending: {:?}",
        fight.defender_strength.parts
    );
    assert_eq!(fight.damage_to_defender, base_damage(20, 30));
    assert_eq!(fight.damage_to_attacker, base_damage(30, 20));
}

#[test]
fn rome_barbarian_bonus_does_not_leak_and_respects_ablation_switch() {
    use crate::combat::ROME_VS_BARBARIANS_LABEL;
    use crate::experiments::FactionRule;
    use crate::rules::battle::{FightKind, Target, plan_fight};
    use crate::types::PlayerId;

    let mut state = rome();
    found(&mut state, P0, at(5, 5));
    found(&mut state, P1, at(15, 5));
    for h in [at(7, 5), at(8, 5), at(9, 5)] {
        if let Some(t) = state.map.get_mut(h) {
            t.terrain = crate::Terrain::Grassland;
        }
    }
    let roman_spear = spawn_unit(&mut state, P0, UnitKind::Spearman, at(7, 5));
    let athens_spear = spawn_unit(&mut state, P1, UnitKind::Spearman, at(8, 5));
    let barb = spawn_unit(
        &mut state,
        PlayerId::BARBARIAN,
        UnitKind::Spearman,
        at(9, 5),
    );

    // Roman vs non-Barbarian empire: +0% (no leak)
    let vs_empire = plan_fight(
        &state,
        1,
        roman_spear,
        Target::Unit(athens_spear),
        FightKind::Melee,
    );
    assert_eq!(vs_empire.attacker_strength.total, 20);
    assert!(
        vs_empire
            .attacker_strength
            .parts
            .iter()
            .all(|(l, _)| l != ROME_VS_BARBARIANS_LABEL)
    );

    // Non-Roman vs Barbarian: +0% (no leak)
    let non_rome_vs_barb = plan_fight(
        &state,
        1,
        athens_spear,
        Target::Unit(barb),
        FightKind::Melee,
    );
    assert_eq!(non_rome_vs_barb.attacker_strength.total, 20);
    assert!(
        non_rome_vs_barb
            .attacker_strength
            .parts
            .iter()
            .all(|(l, _)| l != ROME_VS_BARBARIANS_LABEL)
    );
    let barb_vs_non_rome = plan_fight(
        &state,
        1,
        barb,
        Target::Unit(athens_spear),
        FightKind::Melee,
    );
    assert_eq!(barb_vs_non_rome.defender_strength.total, 20);

    // Ablation switch disables the bonus for Rome vs Barbarian
    state
        .setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::RomeBarbarianBonus);
    let ablated = plan_fight(&state, 1, roman_spear, Target::Unit(barb), FightKind::Melee);
    assert_eq!(ablated.attacker_strength.total, 20);
    assert!(
        ablated
            .attacker_strength
            .parts
            .iter()
            .all(|(l, _)| l != ROME_VS_BARBARIANS_LABEL)
    );
}
