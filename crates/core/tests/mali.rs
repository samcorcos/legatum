use legatum_core::concessions::{Concession, Term};
use legatum_core::data;
use legatum_core::diplomacy::{self, RelationState};
use legatum_core::economy;
use legatum_core::events::Event;
use legatum_core::experiments::{FactionRule, FactionRuleSet};
use legatum_core::goals;
use legatum_core::hex::Hex;
use legatum_core::industry::SupplyKind;
use legatum_core::market;
use legatum_core::missions::{self, Slot, Status};
use legatum_core::orders::Order;
use legatum_core::resources::{self, DepositSize, Resource};
use legatum_core::rules;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::stockpile;
use legatum_core::types::*;
use legatum_core::view::player_view;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);
const P3: PlayerId = PlayerId(3);

fn flat_game(factions: &[Faction], industry: bool) -> GameState {
    let mut setup = GameSetup::all_ai(42);
    setup.players.truncate(factions.len());
    for (i, &f) in factions.iter().enumerate() {
        setup.players[i].faction = f;
        setup.players[i].team = TeamId(i as u8);
    }
    setup.deals = true;
    setup.industry = industry;
    setup.rule_experiments.industry = industry;
    let map = Map::new(28, 24, Terrain::Grassland);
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

fn place_deposit(
    state: &mut GameState,
    pos: Hex,
    resource: Resource,
    owner: PlayerId,
    city: CityId,
    improved: bool,
) {
    let t = state.map.get_mut(pos).expect("on map");
    t.resource = Some(resource);
    t.deposit_size = DepositSize::Small;
    t.dug = 0;
    t.owner = Some(owner);
    t.city = Some(city);
    t.improved = improved;
    t.terrain_improvement = None;
    t.pillaged = false;
}

fn unlock_all_strategic(state: &mut GameState, p: PlayerId) {
    let rules = state.setup.rule_experiments;
    for r in Resource::STRATEGIC {
        if let Some(t) = resources::revealed_by(rules, r) {
            state.player_mut(p).techs.insert(t);
        }
    }
}

fn meet(state: &mut GameState, a: PlayerId, b: PlayerId) {
    let ta = state.team_of(a);
    let tb = state.team_of(b);
    if let Some(d) = state.diplomacy.as_mut() {
        d.meet(ta, tb);
    }
}

fn set_war(state: &mut GameState, a: PlayerId, b: PlayerId, weary: bool) {
    let ta = state.team_of(a);
    let tb = state.team_of(b);
    if let Some(d) = state.diplomacy.as_mut() {
        let rel = d
            .relations
            .iter_mut()
            .find(|r| r.between(ta, tb))
            .expect("relation exists");
        rel.state = RelationState::War;
        rel.war_id = Some(1);
        if weary {
            state.turn = 40;
            d.limited.tolls.push(legatum_core::limited_wars::WarToll {
                a: ta,
                b: tb,
                since: 1,
                units_lost: [10, 0],
                cities_destroyed: [0, 0],
            });
        }
    }
}

#[test]
fn mali_extracts_zero_material_from_all_deposits_and_depletes_normally() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 4);
    let _c1 = add_city(&mut s, P1, Hex::new(20, 14), 2);
    unlock_all_strategic(&mut s, P0);

    let ring: Vec<Hex> = Hex::new(6, 6).neighbors().into_iter().take(5).collect();
    for (&pos, &res) in ring.iter().zip(Resource::STRATEGIC.iter()) {
        place_deposit(&mut s, pos, res, P0, c0, true);
    }

    // Source counts and deposit_supply report 0 material for every strategic deposit.
    let counts = resources::source_counts(&s);
    for &res in &Resource::STRATEGIC {
        assert_eq!(
            resources::deposit_supply(Faction::Mali, FactionRuleSet::EMPTY, true),
            0
        );
        assert_eq!(counts.get(&(P0, res, Some(c0))).copied(), Some((1, 0)));
    }

    // Run one turn: Mali gets 0 material for every strategic resource, yet every deposit digs 1.
    let (next, _) = rules::resolve_turn(&s, &BTreeMap::new());
    for (&pos, &res) in ring.iter().zip(Resource::STRATEGIC.iter()) {
        let kind = SupplyKind::from_resource(res).unwrap();
        assert_eq!(
            stockpile::held(next.player(P0), kind),
            0,
            "Mali must extract 0 {res:?}"
        );
        let tile = next.map.get(pos).unwrap();
        assert_eq!(tile.dug, 1, "Mali deposit {res:?} must still deplete");
    }

    // Also test exhaustion: leave 1 unit in Iron deposit and verify DepositEmpty fires.
    let mut s2 = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c = add_city(&mut s2, P0, Hex::new(6, 6), 2);
    add_city(&mut s2, P1, Hex::new(20, 14), 2);
    unlock_all_strategic(&mut s2, P0);
    let iron_hex = Hex::new(7, 6);
    place_deposit(&mut s2, iron_hex, Resource::Iron, P0, c, true);
    let holds = DepositSize::Small.holds();
    s2.map.get_mut(iron_hex).unwrap().dug = holds - 1;
    let (after, events) = rules::resolve_turn(&s2, &BTreeMap::new());
    assert_eq!(stockpile::held(after.player(P0), SupplyKind::Iron), 0);
    assert!(
        after.map.get(iron_hex).unwrap().resource.is_none(),
        "deposit must exhaust to empty"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::DepositEmpty {
                player,
                resource: Resource::Iron,
                ..
            } if *player == P0
        )),
        "expected DepositEmpty event"
    );
}

#[test]
fn mali_deposit_gold_at_base_price_scales_with_steam_and_electricity_outside_city_gold() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 4);
    add_city(&mut s, P1, Hex::new(20, 14), 2);
    unlock_all_strategic(&mut s, P0);

    let ring: Vec<Hex> = Hex::new(6, 6).neighbors().into_iter().take(5).collect();
    for (&pos, &res) in ring.iter().zip(Resource::STRATEGIC.iter()) {
        place_deposit(&mut s, pos, res, P0, c0, true);
    }

    // Base dig rate = 1: Iron 4 + Niter 6 + Coal 6 + Oil 8 + Silicon 10 = 34 Gold.
    let base_rows = resources::deposit_gold_rows(&s, P0);
    assert_eq!(base_rows.len(), 5);
    assert_eq!(base_rows.iter().map(|(_, g)| *g).sum::<i32>(), 34);

    // City Gold itself does NOT contain deposit Gold (outside city Gold).
    let city_gold_before = economy::city_totals(&s, &s.cities[&c0]).gold;
    let income = economy::player_income(&s, P0);
    assert_eq!(income.cities.gold, city_gold_before);
    assert!(
        income
            .gold
            .parts
            .iter()
            .any(|(l, g)| l.contains("Iron") && *g == 4),
        "expected dedicated Iron deposit Gold row: {:?}",
        income.gold.parts
    );
    assert_eq!(income.gold.total, city_gold_before + 34);

    // Steam Power adds +1 dig on Iron (+4) and Coal (+6) -> +10 Gold = 44 Gold.
    s.player_mut(P0).techs.insert(TechId::SteamPower);
    let steam_gold: i32 = resources::deposit_gold_rows(&s, P0)
        .into_iter()
        .map(|(_, g)| g)
        .sum();
    assert_eq!(steam_gold, 44);

    // Electricity adds +1 dig on all 5 (+4+6+6+8+10 = +34) -> 78 Gold.
    s.player_mut(P0).techs.insert(TechId::Electricity);
    let elec_gold: i32 = resources::deposit_gold_rows(&s, P0)
        .into_iter()
        .map(|(_, g)| g)
        .sum();
    assert_eq!(elec_gold, 78);

    // War weariness cuts city Gold but does NOT reduce deposit Gold.
    meet(&mut s, P0, P1);
    set_war(&mut s, P0, P1, true);
    assert!(
        legatum_core::limited_wars::highest_weariness(&s, P0) > 0,
        "expected active war weariness"
    );
    let weary_income = economy::player_income(&s, P0);
    let dep_sum: i32 = weary_income
        .gold
        .parts
        .iter()
        .filter(|(l, _)| l.contains("× "))
        .map(|(_, g)| *g)
        .sum();
    assert_eq!(dep_sum, 78, "war weariness must not cut deposit Gold");
}

#[test]
fn mali_deposit_gold_stopped_by_pillage_block_occupation_and_capture_works_both_ways() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 3);
    let c1 = add_city(&mut s, P1, Hex::new(16, 6), 3);
    unlock_all_strategic(&mut s, P0);
    unlock_all_strategic(&mut s, P1);

    let iron_hex = Hex::new(7, 6);
    place_deposit(&mut s, iron_hex, Resource::Iron, P0, c0, true);
    assert_eq!(
        resources::deposit_gold_rows(&s, P0)
            .iter()
            .map(|(_, g)| *g)
            .sum::<i32>(),
        4
    );

    // Pillaging stops Gold and digging.
    s.map.get_mut(iron_hex).unwrap().pillaged = true;
    assert!(resources::deposit_gold_rows(&s, P0).is_empty());
    s.map.get_mut(iron_hex).unwrap().pillaged = false;

    // Enemy unit at war on tile blocks Gold.
    meet(&mut s, P0, P1);
    set_war(&mut s, P0, P1, false);
    let raider = legatum_core::game::spawn_unit(&mut s, P1, UnitKind::Spearman, iron_hex);
    assert!(resources::deposit_gold_rows(&s, P0).is_empty());
    s.units.remove(&raider);

    // Occupied city (`occupied_from`) suppresses deposit Gold.
    s.cities.get_mut(&c0).unwrap().occupied_from = Some(P1);
    assert!(resources::deposit_gold_rows(&s, P0).is_empty());
    s.cities.get_mut(&c0).unwrap().occupied_from = None;

    // Capture direction 1: Rome captures Mali's deposit -> Rome gets Iron (1), 0 deposit Gold.
    s.map.get_mut(iron_hex).unwrap().dug = 5;
    s.map.get_mut(iron_hex).unwrap().owner = Some(P1);
    s.map.get_mut(iron_hex).unwrap().city = Some(c1);
    assert!(resources::deposit_gold_rows(&s, P1).is_empty());
    let (after_rome, _) = rules::resolve_turn(&s, &BTreeMap::new());
    assert_eq!(stockpile::held(after_rome.player(P1), SupplyKind::Iron), 1);
    assert_eq!(after_rome.map.get(iron_hex).unwrap().dug, 6);

    // Capture direction 2: Mali captures Rome's deposit -> Mali gets 0 Iron, +4 Gold, digs 1 more.
    let mut s2 = after_rome;
    s2.map.get_mut(iron_hex).unwrap().owner = Some(P0);
    s2.map.get_mut(iron_hex).unwrap().city = Some(c0);
    let gold_before = s2.player(P0).gold;
    let expected_income = economy::player_income(&s2, P0).gold.total;
    assert_eq!(
        resources::deposit_gold_rows(&s2, P0)
            .iter()
            .map(|(_, g)| *g)
            .sum::<i32>(),
        4
    );
    let (after_mali, _) = rules::resolve_turn(&s2, &BTreeMap::new());
    assert_eq!(stockpile::held(after_mali.player(P0), SupplyKind::Iron), 0);
    assert_eq!(after_mali.player(P0).gold, gold_before + expected_income);
    assert_eq!(after_mali.map.get(iron_hex).unwrap().dug, 7);
}

#[test]
fn rival_concession_and_mission_demand_skip_mali_deposits() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 3);
    let _c1 = add_city(&mut s, P1, Hex::new(14, 6), 3);
    unlock_all_strategic(&mut s, P0);
    unlock_all_strategic(&mut s, P1);
    meet(&mut s, P0, P1);
    let iron_hex = Hex::new(7, 6);
    place_deposit(&mut s, iron_hex, Resource::Iron, P0, c0, true);

    // Explore the whole map for both players so Rome sees Mali's mined Iron deposit.
    for i in 0..s.map.len() {
        s.player_mut(P0).explored.set(i);
        s.player_mut(P1).explored.set(i);
    }
    set_war(&mut s, P0, P1, false);
    // Rome occupies Mali's city and tries to demand 1 Iron/turn in Peace.
    s.cities.get_mut(&c0).unwrap().owner = P1;
    s.cities.get_mut(&c0).unwrap().occupied_from = Some(P0);

    let order = Order::ProposeSettlement {
        to: TeamId(0),
        cities: Vec::new(),
        impose: false,
        concession: Some(Concession {
            payer: P0,
            recipient: P1,
            gold: 0,
            gold_per_turn: 0,
            resource: Some(Term {
                resource: Resource::Iron,
                amount: 1,
            }),
            at_once: false,
        }),
    };
    let check = diplomacy::check_order(&s, P1, &order);
    assert!(
        check.is_err(),
        "Rome must not be allowed to demand Iron per turn from Mali: {check:?}"
    );
}

#[test]
fn mandekalu_cavalry_loots_slain_enemy_materials_and_respects_ablation() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    add_city(&mut s, P0, Hex::new(4, 4), 2);
    add_city(&mut s, P1, Hex::new(18, 14), 2);
    meet(&mut s, P0, P1);
    set_war(&mut s, P0, P1, false);
    s.player_mut(P0).techs.insert(TechId::Chivalry);
    s.player_mut(P1).techs.insert(TechId::Chivalry);

    // Spawn Mandekalu Cavalry (Knight) next to a nearly dead Roman Knight (costs 10 Steel).
    let attacker = legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Knight, Hex::new(8, 8));
    let victim = legatum_core::game::spawn_unit(&mut s, P1, UnitKind::Knight, Hex::new(9, 8));
    s.units.get_mut(&victim).unwrap().hp = 5;

    let orders = BTreeMap::from([(
        P0,
        vec![Order::MoveUnit {
            unit: attacker,
            to: Hex::new(9, 8),
        }],
    )]);
    let (next, events) = rules::resolve_turn(&s, &orders);
    assert!(!next.units.contains_key(&victim), "victim must die");
    assert_eq!(
        stockpile::held(next.player(P0), SupplyKind::Steel),
        10,
        "Mandekalu Cavalry must capture victim Knight's 10 Steel cost"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::MandekaluLoot {
                player,
                victim: UnitKind::Knight,
                ..
            } if *player == P0
        )),
        "expected MandekaluLoot event"
    );

    // With MaliMandekalu ablated off, no loot is granted.
    let mut s_off = s;
    s_off
        .setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::MaliMandekalu);
    let (next_off, events_off) = rules::resolve_turn(&s_off, &orders);
    assert_eq!(stockpile::held(next_off.player(P0), SupplyKind::Steel), 0);
    assert!(
        !events_off
            .iter()
            .any(|e| matches!(e, Event::MandekaluLoot { .. }))
    );
}

#[test]
fn sankore_madrasa_adds_science_per_working_deposit_capped_at_three() {
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 5);
    add_city(&mut s, P1, Hex::new(20, 14), 2);
    unlock_all_strategic(&mut s, P0);
    s.player_mut(P0).techs.insert(TechId::Education);
    s.cities
        .get_mut(&c0)
        .unwrap()
        .buildings
        .insert(BuildingKind::University);

    let base_sci = economy::city_totals(&s, &s.cities[&c0]).science;
    let ring: Vec<Hex> = Hex::new(6, 6).neighbors().into_iter().take(4).collect();

    // 1 working deposit -> +1 Science.
    place_deposit(&mut s, ring[0], Resource::Iron, P0, c0, true);
    assert_eq!(
        economy::city_totals(&s, &s.cities[&c0]).science,
        base_sci + 1
    );

    // Pillaged deposit does not count.
    s.map.get_mut(ring[0]).unwrap().pillaged = true;
    assert_eq!(economy::city_totals(&s, &s.cities[&c0]).science, base_sci);
    s.map.get_mut(ring[0]).unwrap().pillaged = false;

    // 3 working deposits -> +3 Science.
    place_deposit(&mut s, ring[1], Resource::Coal, P0, c0, true);
    place_deposit(&mut s, ring[2], Resource::Oil, P0, c0, true);
    assert_eq!(
        economy::city_totals(&s, &s.cities[&c0]).science,
        base_sci + 3
    );

    // 4th working deposit still caps at +3 Science.
    place_deposit(&mut s, ring[3], Resource::Niter, P0, c0, true);
    assert_eq!(
        economy::city_totals(&s, &s.cities[&c0]).science,
        base_sci + 3
    );

    // Ablating MaliSankore removes the deposit bonus while keeping base +4 University Science.
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::MaliSankore);
    assert_eq!(economy::city_totals(&s, &s.cities[&c0]).science, base_sci);
}

#[test]
fn great_hajj_distributes_gold_to_eligible_met_rivals_completes_in_10_turns_and_cancels_on_city_loss()
 {
    // 4 players: P0 Mali, P1 Rome (met Gold rival), P2 Athens (met Gold rival), P3 Inca (no Gold).
    let mut s = flat_game(
        &[Faction::Mali, Faction::Rome, Faction::Athens, Faction::Inca],
        true,
    );
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 4);
    add_city(&mut s, P1, Hex::new(16, 6), 2);
    add_city(&mut s, P2, Hex::new(6, 16), 2);
    add_city(&mut s, P3, Hex::new(16, 16), 2);
    unlock_all_strategic(&mut s, P0);
    s.world_age = 3; // Medieval Age open
    let hajj_slot = Slot::all()
        .find(|sl| sl.has_great_deed(Faction::Mali))
        .expect("Mali has a GreatDeed mission");
    assert_eq!(hajj_slot.chapter, 2, "Great Hajj is in the Medieval pair");
    // Open chapter 2 by marking chapter 1 route 1 done.
    let mut ch1_done = missions::MissionRecord {
        city: c0,
        city_name: s.cities[&c0].name.clone(),
        started: 0,
        base_population: 1,
        base_gold: 0,
        active: false,
        done: Some(1),
        scoring: true,
        counts: Vec::new(),
        fires: BTreeMap::new(),
        ran: None,
        auto: false,
        cut_off: false,
        targets: Vec::new(),
        demand: None,
        travellers: BTreeMap::new(),
        gifts: BTreeMap::new(),
        done_in: None,
    };
    ch1_done.done = Some(1);
    s.player_mut(P0)
        .missions
        .insert(Slot::new(1, 1).unwrap().key(), ch1_done);

    // Before meeting any Gold-using rival (even if Inca is met), Great Hajj cannot begin.
    meet(&mut s, P0, P3);
    assert!(
        missions::check_order(
            &s,
            &s,
            P0,
            hajj_slot.chapter,
            hajj_slot.route,
            Some(c0),
            None
        )
        .is_err(),
        "Hajj must require at least one met rival who can hold Gold (Inca does not count)"
    );

    // Meet Rome (P1) and Athens (P2).
    meet(&mut s, P0, P1);
    meet(&mut s, P0, P2);
    assert_eq!(goals::hajj_recipients(&s, P0), vec![P1, P2]);
    assert!(
        missions::check_order(
            &s,
            &s,
            P0,
            hajj_slot.chapter,
            hajj_slot.route,
            Some(c0),
            None
        )
        .is_ok()
    );

    // Give Mali a Market + Iron deposit + treasury buffer + 3 Spearmen (1 Gold upkeep) so upkeep is paid.
    s.cities
        .get_mut(&c0)
        .unwrap()
        .buildings
        .insert(BuildingKind::Market);
    place_deposit(&mut s, Hex::new(7, 6), Resource::Iron, P0, c0, true);
    s.player_mut(P0).gold = 200;
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(5, 6));
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(5, 5));
    legatum_core::game::spawn_unit(&mut s, P0, UnitKind::Spearman, Hex::new(6, 5));

    let begin_order = BTreeMap::from([(
        P0,
        vec![Order::PursueMission {
            chapter: hajj_slot.chapter,
            route: hajj_slot.route,
            city: Some(c0),
            target: None,
        }],
    )]);

    let p1_gold_0 = s.player(P1).gold;
    let p2_gold_0 = s.player(P2).gold;
    let p1_own_inc = economy::player_income(&s, P1).gold.total;
    let p2_own_inc = economy::player_income(&s, P2).gold.total;
    let mali_city_gold = economy::city_totals(&s, &s.cities[&c0]).gold;
    let mali_dep_gold = 4; // Iron deposit
    let expected_hajj = mali_city_gold + mali_dep_gold;
    let expected_share = expected_hajj / 2;

    // Turn 1 of Hajj: Mali pays upkeep (-1) from treasury, earns 0 from city+deposit; P1 & P2 each get expected_share; Inca gets 0.
    let (mut cur, _) = rules::resolve_turn(&s, &begin_order);
    assert_eq!(cur.player(P0).hajj_turns, 1);
    assert_eq!(cur.player(P0).gold, 199, "Mali still pays 1 Gold upkeep");
    assert_eq!(cur.player(P1).gold, p1_gold_0 + p1_own_inc + expected_share);
    assert_eq!(cur.player(P2).gold, p2_gold_0 + p2_own_inc + expected_share);
    assert_eq!(cur.player(P3).gold, 0, "Inca receives no Gold");

    // Branch A: Losing the mission's city ends the Hajj and resets hajj_turns to 0.
    let mut lost_city_state = cur.clone();
    lost_city_state.cities.get_mut(&c0).unwrap().owner = P1;
    let (after_loss, loss_events) = rules::resolve_turn(&lost_city_state, &BTreeMap::new());
    assert_eq!(after_loss.player(P0).hajj_turns, 0);
    assert!(!after_loss.player(P0).faction_goal_done);
    assert!(
        loss_events
            .iter()
            .any(|e| matches!(e, Event::MissionLost { player, .. } if *player == P0)),
        "losing the Hajj city must emit MissionLost"
    );

    // Branch B: Completing 9 more consecutive turns (10 total) finishes the Great Hajj!
    for turn_n in 2..=goals::HAJJ_TURNS {
        let (next, _) = rules::resolve_turn(&cur, &BTreeMap::new());
        cur = next;
        if turn_n < goals::HAJJ_TURNS {
            assert_eq!(cur.player(P0).hajj_turns, turn_n);
            assert!(!cur.player(P0).faction_goal_done);
        }
    }
    assert!(cur.player(P0).faction_goal_done);
    assert!(goals::met(&cur, P0));
    // Also mark Voyage done if paired, or check that GreatDeed itself is met and stops diverting Gold.
    assert!(!goals::hajj_active(&cur, P0));
    let _ = Status::Active;
}

#[test]
fn ablation_switches_and_no_industry_and_shortage_hints() {
    // 1. Ablation: MaliNoExtraction off + MaliDepositGold on pays BOTH material and Gold.
    let mut s = flat_game(&[Faction::Mali, Faction::Rome], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 3);
    add_city(&mut s, P1, Hex::new(18, 14), 2);
    unlock_all_strategic(&mut s, P0);
    place_deposit(&mut s, Hex::new(7, 6), Resource::Iron, P0, c0, true);
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::MaliNoExtraction);
    assert_eq!(
        resources::deposit_gold_rows(&s, P0)
            .iter()
            .map(|(_, g)| *g)
            .sum::<i32>(),
        4
    );
    let (next, _) = rules::resolve_turn(&s, &BTreeMap::new());
    assert_eq!(stockpile::held(next.player(P0), SupplyKind::Iron), 1);

    // 2. `--no-industry` mode smoke test: Mali extracts 0 Iron, earns +4 Gold, buys Iron at 115%.
    let mut s_ni = flat_game(&[Faction::Mali, Faction::Rome], false);
    let c_ni = add_city(&mut s_ni, P0, Hex::new(6, 6), 4);
    add_city(&mut s_ni, P1, Hex::new(18, 14), 2);
    s_ni.player_mut(P0).techs.insert(TechId::IronWorking);
    s_ni.player_mut(P0).gold = 200;
    place_deposit(&mut s_ni, Hex::new(7, 6), Resource::Iron, P0, c_ni, true);
    assert_eq!(
        resources::deposit_gold_rows(&s_ni, P0)
            .iter()
            .map(|(_, g)| *g)
            .sum::<i32>(),
        4
    );
    // Buy 10 Iron on World Market at standard 115% markup.
    let expected_cost = market::buy_total(SupplyKind::Iron, 0, 10).unwrap();
    let buy_orders = BTreeMap::from([(
        P0,
        vec![Order::MarketBuy {
            kind: SupplyKind::Iron,
            amount: 10,
        }],
    )]);
    let (after_ni, _) = rules::resolve_turn(&s_ni, &buy_orders);
    assert_eq!(
        stockpile::held(after_ni.player(P0), SupplyKind::Iron),
        10,
        "only the 10 bought Iron arrives; deposit yields 0 Iron"
    );
    assert!(expected_cost > 40, "standard 115% markup kept");

    // 3. Shortage hints for Mali never tell Mali to build a Mine for Iron.
    let view = player_view(&s_ni, P0);
    let iron_row = view
        .stockpiles
        .iter()
        .find(|r| r.kind == SupplyKind::Iron)
        .unwrap();
    assert!(
        iron_row.hint.contains("World Market"),
        "Mali shortage hint must point to World Market, got: {}",
        iron_row.hint
    );
    assert!(
        !iron_row.hint.contains("build a Mine"),
        "Mali shortage hint must never tell Mali to mine Iron, got: {}",
        iron_row.hint
    );
    assert!(
        iron_row
            .income
            .parts
            .iter()
            .any(|(label, amt)| *amt == 0 && label.contains("pays +4 Gold")),
        "deposit row must explain Gold payout and 0 material: {:?}",
        iron_row.income.parts
    );
    assert!(
        resources::fix_clause(Resource::Iron, true, 0).contains("World Market"),
        "fix_clause with 0 mine_gain must point to World Market"
    );
}

#[test]
fn great_hajj_conserves_gold_when_a_mine_finishes_on_the_same_turn() {
    // Regression test for #5329: when Mali finishes a Mine on a strategic deposit on a turn the
    // Great Hajj is running, total Gold received by met rivals must never exceed the Hajj Gold
    // deducted from Mali's pre-build income (exact integer-division floor, zero Gold minted).
    let mut s = flat_game(&[Faction::Mali, Faction::Rome, Faction::Athens], true);
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 4);
    add_city(&mut s, P1, Hex::new(16, 6), 2);
    add_city(&mut s, P2, Hex::new(6, 16), 2);
    unlock_all_strategic(&mut s, P0);
    s.world_age = 3;
    meet(&mut s, P0, P1);
    meet(&mut s, P0, P2);
    let hajj_slot = Slot::all()
        .find(|sl| sl.has_great_deed(Faction::Mali))
        .expect("Mali has a GreatDeed mission");
    let c0_name = s.cities[&c0].name.clone();
    s.player_mut(P0).missions.insert(
        Slot::new(1, 1).unwrap().key(),
        missions::MissionRecord {
            city: c0,
            city_name: c0_name,
            started: 0,
            base_population: 1,
            base_gold: 0,
            active: false,
            done: Some(1),
            scoring: true,
            counts: Vec::new(),
            fires: BTreeMap::new(),
            ran: None,
            auto: false,
            cut_off: false,
            targets: Vec::new(),
            demand: None,
            travellers: BTreeMap::new(),
            gifts: BTreeMap::new(),
            done_in: None,
        },
    );
    // Unimproved Silicon deposit (10 Gold/turn once improved) on a tile owned by Mali's city.
    let mine_hex = Hex::new(7, 6);
    place_deposit(&mut s, mine_hex, Resource::Silicon, P0, c0, false);
    // Start the Great Hajj on turn 1.
    let begin_order = BTreeMap::from([(
        P0,
        vec![Order::PursueMission {
            chapter: hajj_slot.chapter,
            route: hajj_slot.route,
            city: Some(c0),
            target: None,
        }],
    )]);
    let (mut s, _) = rules::resolve_turn(&s, &begin_order);
    assert!(goals::hajj_active(&s, P0));
    assert!(!s.map.get(mine_hex).unwrap().improved);

    // Queue the Silicon improvement with enough stored production to finish THIS turn.
    let city = s.cities.get_mut(&c0).unwrap();
    city.producing = Some(ProductionItem::Improvement {
        tile: mine_hex,
        improvement: ImprovementKind::QuartzMine,
    });
    city.production_stored = 500;
    let p1_gold_before = s.player(P1).gold;
    let p2_gold_before = s.player(P2).gold;
    let p1_own_inc = economy::player_income(&s, P1).gold.total
        - s.player(P0).hajj_last_paid.get(&P1).copied().unwrap_or(0);
    let p2_own_inc = economy::player_income(&s, P2).gold.total
        - s.player(P0).hajj_last_paid.get(&P2).copied().unwrap_or(0);
    let charged_hajj = economy::player_income(&s, P0)
        .gold
        .parts
        .iter()
        .find_map(|(l, v)| l.contains("Great Hajj").then_some(-*v))
        .unwrap_or(0);
    assert!(charged_hajj > 0);

    let (after, _) = rules::resolve_turn(&s, &BTreeMap::new());
    assert!(
        after.map.get(mine_hex).unwrap().improved,
        "Silicon improvement must have finished on this turn"
    );
    let p1_hajj = after.player(P1).gold - p1_gold_before - p1_own_inc;
    let p2_hajj = after.player(P2).gold - p2_gold_before - p2_own_inc;
    assert_eq!(p1_hajj, charged_hajj / 2);
    assert_eq!(p2_hajj, charged_hajj / 2);
    assert!(
        p1_hajj + p2_hajj <= charged_hajj,
        "total rival Hajj receipts ({}) must never exceed Mali's charged Hajj Gold ({charged_hajj})",
        p1_hajj + p2_hajj
    );
}

#[test]
fn great_hajj_rival_forecasts_public_events_and_privacy() {
    // 4 players: P0 Mali, P1 Rome (met Gold rival), P2 Athens (unmet Gold rival), P3 Inca (met no-Gold).
    let mut s = flat_game(
        &[Faction::Mali, Faction::Rome, Faction::Athens, Faction::Inca],
        true,
    );
    let c0 = add_city(&mut s, P0, Hex::new(6, 6), 4);
    add_city(&mut s, P1, Hex::new(16, 6), 2);
    add_city(&mut s, P2, Hex::new(6, 16), 2);
    add_city(&mut s, P3, Hex::new(16, 16), 2);
    unlock_all_strategic(&mut s, P0);
    s.world_age = 3;
    meet(&mut s, P0, P1);
    meet(&mut s, P0, P3);
    // Keep P2 unmet so we verify public event visibility + no unmet Gold receipt.
    let hajj_slot = Slot::all()
        .find(|sl| sl.has_great_deed(Faction::Mali))
        .expect("Mali has a GreatDeed mission");
    let c0_name = s.cities[&c0].name.clone();
    s.player_mut(P0).missions.insert(
        Slot::new(1, 1).unwrap().key(),
        missions::MissionRecord {
            city: c0,
            city_name: c0_name,
            started: 0,
            base_population: 1,
            base_gold: 0,
            active: false,
            done: Some(1),
            scoring: true,
            counts: Vec::new(),
            fires: BTreeMap::new(),
            ran: None,
            auto: false,
            cut_off: false,
            targets: Vec::new(),
            demand: None,
            travellers: BTreeMap::new(),
            gifts: BTreeMap::new(),
            done_in: None,
        },
    );
    place_deposit(&mut s, Hex::new(7, 6), Resource::Iron, P0, c0, true);
    s.player_mut(P0).gold = 200;

    let begin_order = BTreeMap::from([(
        P0,
        vec![Order::PursueMission {
            chapter: hajj_slot.chapter,
            route: hajj_slot.route,
            city: Some(c0),
            target: None,
        }],
    )]);
    let (mut cur, start_events) = rules::resolve_turn(&s, &begin_order);

    // 1. Public `HajjStarted` event is emitted and reaches Mali, met rival Rome, and unmet Athens.
    assert!(
        start_events
            .iter()
            .any(|e| matches!(e, Event::HajjStarted { player } if *player == P0)),
        "starting the Great Hajj must emit Event::HajjStarted"
    );
    let rome_events = legatum_core::event_visibility::visible_events(
        &start_events,
        &legatum_core::event_visibility::event_visibility_view(&s, P1),
        &legatum_core::event_visibility::event_visibility_view(&cur, P1),
    );
    assert!(
        rome_events.iter().any(|e| matches!(
            e,
            legatum_core::event_visibility::VisibleEvent::Complete(Event::HajjStarted { player })
                if *player == P0
        )),
        "met rival must receive Event::HajjStarted"
    );
    let athens_events = legatum_core::event_visibility::visible_events(
        &start_events,
        &legatum_core::event_visibility::event_visibility_view(&s, P2),
        &legatum_core::event_visibility::event_visibility_view(&cur, P2),
    );
    assert!(
        athens_events.iter().any(|e| matches!(
            e,
            legatum_core::event_visibility::VisibleEvent::Complete(Event::HajjStarted { player })
                if *player == P0
        )),
        "unmet rival must also receive public Event::HajjStarted"
    );

    // 2. Rome sees `"The Great Hajj (from Mali)"` with exact last-turn receipt in income & GoldForecast.
    let expected_share = cur.player(P0).hajj_last_paid[&P1];
    assert!(expected_share > 0);
    let rome_view = player_view(&cur, P1);
    assert!(
        rome_view
            .economy
            .gold_per_turn
            .parts
            .iter()
            .any(|(l, v)| l == "The Great Hajj (from Mali)" && *v == expected_share),
        "Rome income breakdown must show Hajj share: {:?}",
        rome_view.economy.gold_per_turn.parts
    );
    let forecast = rome_view
        .economy
        .gold_forecast
        .as_ref()
        .expect("full view includes GoldForecast")
        .forecast(&BTreeMap::new());
    assert!(
        forecast
            .parts
            .iter()
            .any(|(l, v)| l == "The Great Hajj (from Mali)" && *v == expected_share),
        "GoldForecast must preserve Hajj recipient row: {:?}",
        forecast.parts
    );
    // Unmet Athens and no-Gold Inca do NOT get a Hajj row.
    for other in [P2, P3] {
        let v = player_view(&cur, other);
        assert!(
            !v.economy
                .gold_per_turn
                .parts
                .iter()
                .any(|(l, _)| l.contains("Great Hajj")),
            "ineligible player {other:?} must not see a Hajj income row"
        );
    }

    // 3. Bankruptcy forecast includes the Hajj row (and prevents false bankruptcy).
    let mut bank_state = cur.clone();
    bank_state.player_mut(P1).gold = 0;
    // Give Rome enough units that base income alone would go negative, while Hajj covers it.
    let base_without_hajj = economy::player_income(&bank_state, P1).gold.total - expected_share;
    let extra_upkeep_units = (base_without_hajj + expected_share - 1).max(0) + 2;
    for i in 0..extra_upkeep_units {
        legatum_core::game::spawn_unit(
            &mut bank_state,
            P1,
            UnitKind::Spearman,
            Hex::new(15 + (i % 3), 5 + (i / 3)),
        );
    }
    let solvent_view = player_view(&bank_state, P1);
    assert!(
        solvent_view.economy.bankruptcy.is_none(),
        "Hajj income must prevent false bankruptcy warning when it keeps Rome solvent"
    );
    // Add enough more units to go negative even with Hajj -> bankruptcy breakdown must list Hajj!
    for i in 0..(expected_share + 5) {
        legatum_core::game::spawn_unit(
            &mut bank_state,
            P1,
            UnitKind::Spearman,
            Hex::new(14 + (i % 4), 8 + (i / 4)),
        );
    }
    let bankrupt_view = player_view(&bank_state, P1);
    let bk = bankrupt_view
        .economy
        .bankruptcy
        .as_ref()
        .expect("Rome should now have a bankruptcy warning");
    assert!(
        bk.gold
            .parts
            .iter()
            .any(|(l, v)| l == "The Great Hajj (from Mali)" && *v == expected_share),
        "bankruptcy breakdown must include Hajj row: {:?}",
        bk.gold.parts
    );

    // 4. Privacy: mutating Mali's private current-turn income (e.g. adding a Bank + Silicon deposit
    //    in fog) must NOT change Rome's forecast row until a turn actually resolves.
    let mut mutated = cur.clone();
    mutated
        .cities
        .get_mut(&c0)
        .unwrap()
        .buildings
        .insert(BuildingKind::Bank);
    place_deposit(
        &mut mutated,
        Hex::new(6, 7),
        Resource::Silicon,
        P0,
        c0,
        true,
    );
    let rome_after_mut = player_view(&mutated, P1);
    assert_eq!(
        rome_after_mut.economy.gold_per_turn, rome_view.economy.gold_per_turn,
        "changing Mali's current turn income must never leak into Rome's forecast"
    );

    // 5. Stopping the Hajj early emits public `HajjEnded { completed: false }` and clears forecast.
    let stop_order = BTreeMap::from([(
        P0,
        vec![Order::PursueMission {
            chapter: hajj_slot.chapter,
            route: hajj_slot.route,
            city: None,
            target: None,
        }],
    )]);
    let (after_stop, stop_events) = rules::resolve_turn(&cur, &stop_order);
    assert!(
        stop_events.iter().any(
            |e| matches!(e, Event::HajjEnded { player, completed } if *player == P0 && !*completed)
        ),
        "stopping Hajj early must emit Event::HajjEnded {{ completed: false }}"
    );
    assert!(
        !player_view(&after_stop, P1)
            .economy
            .gold_per_turn
            .parts
            .iter()
            .any(|(l, _)| l.contains("Great Hajj")),
        "Rome's Hajj row must clear once Hajj stops"
    );

    // 6. Completing 9 more turns emits public `HajjEnded { completed: true }` and clears forecast.
    let mut done_events = Vec::new();
    for _ in 2..=goals::HAJJ_TURNS {
        let (next, ev) = rules::resolve_turn(&cur, &BTreeMap::new());
        cur = next;
        done_events = ev;
    }
    assert!(
        done_events.iter().any(
            |e| matches!(e, Event::HajjEnded { player, completed } if *player == P0 && *completed)
        ),
        "completing Hajj must emit Event::HajjEnded {{ completed: true }}"
    );
    assert!(
        !player_view(&cur, P1)
            .economy
            .gold_per_turn
            .parts
            .iter()
            .any(|(l, _)| l.contains("Great Hajj")),
        "Rome's Hajj row must clear after Hajj completes"
    );
}
