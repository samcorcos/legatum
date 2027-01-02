//! Coast-only unit embarkation v1 (#967):
//! - Unlocked by Ancient `Sailing` (active starting the turn after research completes).
//! - Coast costs 1 move (no road bonus); Deep Ocean stays impassable.
//! - Land tie-break wins on equal-cost routes; Coast wins when strictly shorter.
//! - Existing `passage_allowed` border rules govern foreign-owned Coast.
//! - Full combat strength, 0% terrain defense, no fortification accrual/bonus on Coast.
//! - Settlers cannot found cities on Coast, but can embark, disembark onto land, and found.
use legatum_core::diplomacy::RelationState;
use legatum_core::game::{blank_game, new_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::*;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn h(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

fn reveal_all(s: &mut GameState) {
    let all: Vec<Hex> = s.map.hexes().collect();
    for p in 0..s.players.len() {
        for &hex in &all {
            let i = s.map.index(hex).unwrap();
            s.players[p].explored.set(i);
        }
    }
}

fn two_player_map(width: i32, height: i32, fill: Terrain) -> GameState {
    let mut setup = GameSetup::all_ai(7);
    setup.width = width;
    setup.height = height;
    setup.players.truncate(2);
    setup.players[0].faction = Faction::Germany;
    setup.players[0].team = TeamId(0);
    setup.players[1].faction = Faction::India;
    setup.players[1].team = TeamId(1);
    let mut s = blank_game(&setup, Map::new(width, height, fill));
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    // A corner city keeps each player alive (no cities = eliminated); its own tile is
    // Grassland so it can be founded on a Mountains map.
    for (p, c) in [(P0, 0), (P1, width - 1)] {
        s.map.get_mut(h(c, height - 1)).unwrap().terrain = Terrain::Grassland;
        let settler = spawn_unit(&mut s, p, UnitKind::Settler, h(c, height - 1));
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
    }
    reveal_all(&mut s);
    s
}

#[test]
fn real_seed_1_one_hex_coastal_bypass_and_sailing_timing() {
    // Design Review fixture: standard 48x32 map at seed 1, Germany & India in the two human seats,
    // neutral two-edge bypass from Grassland at axial (13, 24) through Coast at (12, 25) to Desert
    // at (12, 26), whereas the shortest passable land route takes four edges.
    let setup = GameSetup::standard(1, [Faction::Germany, Faction::India]);
    let mut s = new_game(&setup);
    let start = Hex::new(13, 24);
    let coast = Hex::new(12, 25);
    let dest = Hex::new(12, 26);

    assert_eq!(s.map.get(start).unwrap().terrain, Terrain::Grassland);
    assert_eq!(s.map.get(coast).unwrap().terrain, Terrain::Coast);
    assert_eq!(s.map.get(dest).unwrap().terrain, Terrain::Desert);
    assert_eq!(s.map.get(coast).unwrap().owner, None);

    reveal_all(&mut s);
    let u = spawn_unit(&mut s, P0, UnitKind::Spearman, start);

    // 1. Before Sailing: Coast is impassable, validation refuses Coast, land route is 4 steps.
    let v_before = player_view(&s, P0);
    assert!(!s.can_embark_coast(P0));
    assert!(!v_before.can_embark_coast(P0));
    assert!(!validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: coast }]).is_empty());
    let land_path = v_before
        .movement_path(P0, UnitKind::Spearman, start, dest)
        .expect("4-step land route exists");
    assert_eq!(land_path.len(), 4);
    assert!(!land_path.contains(&coast));

    // 2. Research Sailing: completes at end of turn, AFTER movement -> still not active during that turn.
    s.player_mut(P0).techs.insert(TechId::Irrigation);
    s.player_mut(P0).researching = Some(TechId::Sailing);
    s.player_mut(P0).science_stored =
        eras::tech_def(s.setup.rule_experiments, TechId::Sailing).cost - 1;
    assert!(
        !validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: coast }]).is_empty(),
        "Sailing not yet complete before turn resolution"
    );
    let mut orders = BTreeMap::new();
    orders.insert(P0, vec![Order::SkipUnit { unit: u }]);
    let (mut s, _) = resolve_turn(&s, &orders);
    assert!(
        s.player(P0).techs.contains(&TechId::Sailing),
        "Sailing completed during turn resolution"
    );
    reveal_all(&mut s);

    // 3. Next turn: Sailing is known -> Coast bypass is valid, view & core agree on 2-edge route!
    let v_after = player_view(&s, P0);
    assert!(s.can_embark_coast(P0));
    assert!(v_after.can_embark_coast(P0));
    assert!(validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: coast }]).is_empty());
    assert!(validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: dest }]).is_empty());
    let coast_path = v_after
        .movement_path(P0, UnitKind::Spearman, start, dest)
        .expect("2-step coast bypass");
    assert_eq!(coast_path, vec![coast, dest]);

    // Resolve turn: Spearman (2 moves) crosses Coast (1) + Desert (1) in a single turn!
    let mut orders = BTreeMap::new();
    orders.insert(P0, vec![Order::MoveUnit { unit: u, to: dest }]);
    let (s, _) = resolve_turn(&s, &orders);
    assert_eq!(s.units[&u].pos, dest);

    // 4. Deep Ocean remains impassable even with Sailing.
    if let Some(ocean) = s
        .map
        .hexes()
        .find(|&hx| s.map.get(hx).unwrap().terrain == Terrain::Ocean)
    {
        assert!(s.tile_move_cost_for(P0, ocean).is_none());
        assert!(!validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: ocean }]).is_empty());
    }
}

#[test]
fn equal_cost_land_route_beats_coast_tie_break() {
    // 2-step diamond from (2, 2) to (3, 3):
    // Both common neighbors are 1-move intermediate steps (total cost 2).
    // Land tie-break penalty on Coast must keep the route on Grassland even when Coast sorts first.
    let mut s = two_player_map(8, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    for hex in s.map.hexes().collect::<Vec<_>>() {
        if hex != h(0, 5) && hex != h(7, 5) {
            s.map.get_mut(hex).unwrap().terrain = Terrain::Mountains;
        }
    }
    let start = h(2, 2);
    let dest2 = h(3, 3);
    let mids: Vec<Hex> = start
        .neighbors()
        .into_iter()
        .filter(|n| n.distance(dest2) == 1)
        .collect();
    assert_eq!(mids.len(), 2);
    // Put Coast on the hex-order-FIRST neighbor so hex order alone would pick Coast!
    let mut sorted = mids;
    sorted.sort();
    let coast_mid = sorted[0];
    let land_mid = sorted[1];

    s.map.get_mut(start).unwrap().terrain = Terrain::Grassland;
    s.map.get_mut(dest2).unwrap().terrain = Terrain::Grassland;
    s.map.get_mut(coast_mid).unwrap().terrain = Terrain::Coast;
    s.map.get_mut(land_mid).unwrap().terrain = Terrain::Grassland;
    reveal_all(&mut s);

    let u = spawn_unit(&mut s, P0, UnitKind::Spearman, start);
    let v = player_view(&s, P0);
    let chosen = v
        .movement_path(P0, UnitKind::Spearman, start, dest2)
        .expect("path exists");
    assert_eq!(
        chosen,
        vec![land_mid, dest2],
        "equal-cost land route must beat Coast even when Coast sorts first in hex order"
    );

    // Core turn resolution agrees!
    let mut orders = BTreeMap::new();
    orders.insert(P0, vec![Order::MoveUnit { unit: u, to: dest2 }]);
    let (s2, events) = resolve_turn(&s, &orders);
    assert_eq!(s2.units[&u].pos, dest2);
    let moved_via_land = events
        .iter()
        .any(|e| matches!(e, Event::UnitMoved { unit, to, .. } if *unit == u && *to == land_mid));
    assert!(moved_via_land, "core resolution must take the land tile");
}

#[test]
fn civilian_settler_embarks_cannot_found_on_coast_then_lands_and_founds() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    // Channel of Coast along column 4 separating land columns 0..=3 from island columns 5..=9.
    for r in 0..6 {
        s.map.get_mut(h(4, r)).unwrap().terrain = Terrain::Coast;
    }
    let start = h(3, 2);
    let coast = h(4, 2);
    let island = h(5, 2);
    let settler = spawn_unit(&mut s, P0, UnitKind::Settler, start);
    reveal_all(&mut s);

    // Step 1: Embark onto Coast (1 move, stop there).
    assert!(
        validate_orders(
            &s,
            P0,
            &[Order::MoveUnit {
                unit: settler,
                to: coast
            }]
        )
        .is_empty()
    );
    let mut o1 = BTreeMap::new();
    o1.insert(
        P0,
        vec![Order::MoveUnit {
            unit: settler,
            to: coast,
        }],
    );
    let (mut s, _) = resolve_turn(&s, &o1);
    assert_eq!(s.units[&settler].pos, coast);
    reveal_all(&mut s);

    // Step 2: Settler CANNOT found a city on Coast.
    assert!(
        !validate_orders(&s, P0, &[Order::FoundCity { unit: settler }]).is_empty(),
        "Settler must not be allowed to found a city on Coast"
    );

    // Step 3: Disembark onto open land on the island.
    assert!(
        validate_orders(
            &s,
            P0,
            &[Order::MoveUnit {
                unit: settler,
                to: island
            }]
        )
        .is_empty()
    );
    let mut o2 = BTreeMap::new();
    o2.insert(
        P0,
        vec![Order::MoveUnit {
            unit: settler,
            to: island,
        }],
    );
    let (mut s, _) = resolve_turn(&s, &o2);
    assert_eq!(s.units[&settler].pos, island);
    reveal_all(&mut s);

    // Step 4: Found city on the island!
    assert!(validate_orders(&s, P0, &[Order::FoundCity { unit: settler }]).is_empty());
    let mut o3 = BTreeMap::new();
    o3.insert(P0, vec![Order::FoundCity { unit: settler }]);
    let (s, _) = resolve_turn(&s, &o3);
    assert!(
        s.city_at(island).is_some(),
        "Settler founded city after disembarking"
    );
}

#[test]
fn coast_combat_meeting_engagement_and_no_fortification_bonus_or_accrual() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    s.player_mut(P1).techs.insert(TechId::Sailing);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    let coast = h(4, 2);
    let left = h(3, 2);
    let right = h(5, 2);
    s.map.get_mut(coast).unwrap().terrain = Terrain::Coast;

    // Part A: Idle military unit resting on Coast accrues 0 fortification and gets 0 fortify/terrain in forecast.
    let defender = spawn_unit(&mut s, P1, UnitKind::Spearman, coast);
    let attacker = spawn_unit(&mut s, P0, UnitKind::Spearman, left);
    reveal_all(&mut s);

    // Rest a turn on Coast -> must NOT accrue fortification.
    let mut rest = BTreeMap::new();
    rest.insert(P0, vec![Order::SkipUnit { unit: attacker }]);
    rest.insert(
        P1,
        vec![Order::SleepUnit {
            unit: defender,
            until_healed: false,
        }],
    );
    let (mut s, _) = resolve_turn(&s, &rest);
    assert_eq!(
        s.units[&defender].fortify, 0,
        "idle military on Coast must not accrue fortification"
    );

    // Even if fortify were artificially non-zero on Coast, combat & forecast suppress it.
    s.units.get_mut(&defender).unwrap().fortify = 6;
    reveal_all(&mut s);
    let v = player_view(&s, P0);
    let fc = forecast_attack(&v, attacker, coast).expect("attack forecast onto Coast");
    assert!(
        !fc.defender_strength
            .parts
            .iter()
            .any(|(k, _)| k == "Fortified" || k.contains("terrain")),
        "Coast forecast must have no Fortified or terrain bonus: {:?}",
        fc.defender_strength.parts
    );
    assert_eq!(fc.defender_strength.total, fc.attacker_strength.total);

    // Part B: Simultaneous opposed landing / meeting engagement on Coast.
    let mut s2 = two_player_map(10, 6, Terrain::Grassland);
    s2.player_mut(P0).techs.insert(TechId::Sailing);
    s2.player_mut(P1).techs.insert(TechId::Sailing);
    for r in &mut s2.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    s2.map.get_mut(coast).unwrap().terrain = Terrain::Coast;
    let u0 = spawn_unit(&mut s2, P0, UnitKind::Spearman, left);
    let u1 = spawn_unit(&mut s2, P1, UnitKind::Spearman, right);
    reveal_all(&mut s2);

    let mut clash = BTreeMap::new();
    clash.insert(
        P0,
        vec![Order::MoveUnit {
            unit: u0,
            to: coast,
        }],
    );
    clash.insert(
        P1,
        vec![Order::MoveUnit {
            unit: u1,
            to: coast,
        }],
    );
    let (s2, events) = resolve_turn(&s2, &clash);
    assert!(
        events.iter().any(|e| matches!(e, Event::Battle { .. })),
        "opposed landings onto Coast must trigger a meeting engagement"
    );
    assert_eq!(
        s2.units[&u0].hp, s2.units[&u1].hp,
        "symmetric Spearmen meeting on Coast take equal damage at full strength"
    );
    assert!(s2.units[&u0].hp < 100);
}

#[test]
fn embarkation_respects_closed_foreign_coast_borders_at_peace() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    // Column 4 is Coast, owned by P1 (at Peace with P0).
    for r in 0..6 {
        let tile = s.map.get_mut(h(4, r)).unwrap();
        tile.terrain = Terrain::Coast;
        tile.owner = Some(P1);
    }
    let start = h(3, 2);
    let foreign_coast = h(4, 2);
    let u = spawn_unit(&mut s, P0, UnitKind::Spearman, start);
    reveal_all(&mut s);

    // Closed foreign Coast at Peace: rejected!
    let v_peace = player_view(&s, P0);
    assert!(
        !validate_orders(
            &s,
            P0,
            &[Order::MoveUnit {
                unit: u,
                to: foreign_coast
            }]
        )
        .is_empty(),
        "foreign-owned Coast at Peace must block embarkation"
    );
    assert!(
        v_peace
            .movement_path(P0, UnitKind::Spearman, start, foreign_coast)
            .is_none()
    );

    // Neutral Coast (unowned) is open to all with Sailing.
    s.map.get_mut(foreign_coast).unwrap().owner = None;
    let v_neutral = player_view(&s, P0);
    assert!(
        validate_orders(
            &s,
            P0,
            &[Order::MoveUnit {
                unit: u,
                to: foreign_coast
            }]
        )
        .is_empty()
    );
    assert_eq!(
        v_neutral.movement_path(P0, UnitKind::Spearman, start, foreign_coast),
        Some(vec![foreign_coast])
    );
}

#[test]
fn disembark_onto_rough_land_and_chariot_archer_costs_one_move() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.players[0].faction = Faction::Egypt;
    s.player_mut(P0).techs.insert(TechId::Sailing);

    let coast_a = h(3, 2);
    let hills = h(4, 2);
    let plain_after_hills = h(5, 2);
    let coast_b = h(3, 4);
    let forest = h(4, 4);
    let plain_after_forest = h(5, 4);

    s.map.get_mut(coast_a).unwrap().terrain = Terrain::Coast;
    s.map.get_mut(hills).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(coast_b).unwrap().terrain = Terrain::Coast;
    s.map.get_mut(forest).unwrap().terrain = Terrain::Forest;

    // 2-move Spearman disembarking from Coast onto Hills (normally cost 2) pays 1 move and continues onto Plains.
    let spear = spawn_unit(&mut s, P0, UnitKind::Spearman, coast_a);
    // Egyptian Chariot Archer (3 moves; normally whole turn on Forest) disembarking from Coast onto Forest pays 1 move and continues onto Plains.
    let chariot = spawn_unit(&mut s, P0, UnitKind::Archer, coast_b);
    reveal_all(&mut s);

    assert_eq!(s.unit_step_cost(&s.units[&spear], hills), Some(1));
    assert_eq!(s.unit_step_cost(&s.units[&chariot], forest), Some(1));

    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![
            Order::MoveUnit {
                unit: spear,
                to: plain_after_hills,
            },
            Order::MoveUnit {
                unit: chariot,
                to: plain_after_forest,
            },
        ],
    );
    let (s, _) = resolve_turn(&s, &orders);
    assert_eq!(
        s.units[&spear].pos, plain_after_hills,
        "Spearman should disembark onto Hills for 1 move and reach the plain behind it in 1 turn"
    );
    assert_eq!(
        s.units[&chariot].pos, plain_after_forest,
        "Egyptian Chariot Archer should disembark onto Forest for 1 move (no whole-turn surcharge) and reach the plain behind it in 1 turn"
    );
}

#[test]
fn equal_arrival_turn_prefers_land_over_shorter_mp_coast_route() {
    // Two routes from start (2, 2) to dest (3, 3):
    // - Land via Hills: 2 + 1 = 3 MP
    // - Water via Coast: 1 + 1 = 2 MP
    // A 3-move unit (Scout) arrives in 1 turn on BOTH routes, so it must stay on land.
    // A 2-move unit (Spearman) arrives in 1 turn via Coast vs 2 turns via Hills, so it embarks.
    let mut s = two_player_map(8, 8, Terrain::Mountains);
    s.player_mut(P0).techs.insert(TechId::Sailing);

    let start = h(2, 2);
    let dest = h(3, 3);
    let common: Vec<Hex> = start
        .neighbors()
        .into_iter()
        .filter(|n| n.distance(dest) == 1)
        .collect();
    assert_eq!(common.len(), 2);
    let coast_hex = common[0];
    let hills_hex = common[1];

    s.map.get_mut(start).unwrap().terrain = Terrain::Grassland;
    s.map.get_mut(dest).unwrap().terrain = Terrain::Grassland;
    s.map.get_mut(coast_hex).unwrap().terrain = Terrain::Coast;
    s.map.get_mut(hills_hex).unwrap().terrain = Terrain::Hills;

    // 3-move Scout: 3 MP via Hills = 1 turn, 2 MP via Coast = 1 turn -> stays on land.
    let mut s_scout = s.clone();
    let scout = spawn_unit(&mut s_scout, P0, UnitKind::Scout, start);
    assert_eq!(s_scout.unit_moves_of(&s_scout.units[&scout]), 3);
    reveal_all(&mut s_scout);
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: scout,
            to: dest,
        }],
    );
    let (after_scout, _) = resolve_turn(&s_scout, &orders);
    assert_eq!(after_scout.units[&scout].pos, dest);
    assert_eq!(
        after_scout.units[&scout].moves_left, 0,
        "Scout should have taken the 3-MP Hills land route (0 moves left) rather than the 2-MP Coast route (1 move left)"
    );

    // 2-move Spearman: 3 MP via Hills = 2 turns, 2 MP via Coast = 1 turn -> embarks onto Coast.
    let mut s_spear = s;
    let spear = spawn_unit(&mut s_spear, P0, UnitKind::Spearman, start);
    assert_eq!(s_spear.unit_moves_of(&s_spear.units[&spear]), 2);
    reveal_all(&mut s_spear);
    let mut orders2 = BTreeMap::new();
    orders2.insert(
        P0,
        vec![Order::MoveUnit {
            unit: spear,
            to: dest,
        }],
    );
    let (after_spear, _) = resolve_turn(&s_spear, &orders2);
    assert_eq!(
        after_spear.units[&spear].pos, dest,
        "2-move Spearman should embark onto Coast to arrive in 1 turn instead of 2"
    );
}

#[test]
fn colonies_ocean_embarkation_blocks_ranged_orders_and_forecasts() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.setup.rule_experiments.colonies = true;
    s.player_mut(P0)
        .techs
        .extend([TechId::Sailing, TechId::Banking]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    let from = h(3, 2);
    let target = h(4, 2);
    s.map.get_mut(from).unwrap().terrain = Terrain::Ocean;
    let unit = spawn_unit(&mut s, P0, UnitKind::Archer, from);
    spawn_unit(&mut s, P1, UnitKind::Spearman, target);
    reveal_all(&mut s);
    assert!(s.can_cross_ocean(P0));
    assert!(
        validate_orders(&s, P0, &[Order::RangedAttack { unit, target }])
            .iter()
            .any(|e| e.message.contains("Embarked units"))
    );
    assert!(
        legatum_core::forecast_attack_mode(
            &player_view(&s, P0),
            unit,
            target,
            legatum_core::AttackMode::Ranged
        )
        .is_none()
    );
}

#[test]
fn embarked_ranged_units_cannot_shoot_but_melee_and_disembarked_shots_work() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.players[0].faction = Faction::Mongols;
    s.player_mut(P0).techs.insert(TechId::Sailing);
    s.player_mut(P1).techs.insert(TechId::Sailing);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }

    let coast_archer = h(3, 2);
    let coast_keshig = h(3, 4);
    let land_spot = h(2, 2);
    let target_a = h(4, 2);
    let target_k = h(4, 4);
    s.map.get_mut(coast_archer).unwrap().terrain = Terrain::Coast;
    s.map.get_mut(coast_keshig).unwrap().terrain = Terrain::Coast;

    let archer = spawn_unit(&mut s, P0, UnitKind::Archer, coast_archer);
    let keshig = spawn_unit(&mut s, P0, data::KESHIG_KIND, coast_keshig);
    let foe_a = spawn_unit(&mut s, P1, UnitKind::Spearman, target_a);
    let foe_k = spawn_unit(&mut s, P1, UnitKind::Spearman, target_k);
    reveal_all(&mut s);

    // Core validation refuses ranged attacks from Coast.
    let errs = validate_orders(
        &s,
        P0,
        &[Order::RangedAttack {
            unit: archer,
            target: target_a,
        }],
    );
    assert_eq!(errs.len(), 1);
    assert!(
        errs[0]
            .message
            .contains("Embarked units cannot make ranged attacks"),
        "unexpected error: {}",
        errs[0].message
    );

    // Forecasts refuse AttackMode::Ranged from Coast; Keshig default forecast falls back to Melee.
    let v = player_view(&s, P0);
    assert!(
        legatum_core::forecast_attack_mode(&v, archer, target_a, legatum_core::AttackMode::Ranged)
            .is_none(),
        "embarked Archer must have no ranged forecast"
    );
    assert!(
        legatum_core::forecast_attack_mode(&v, keshig, target_k, legatum_core::AttackMode::Ranged)
            .is_none(),
        "embarked Keshig must have no ranged forecast"
    );
    let k_fc = forecast_attack(&v, keshig, target_k)
        .expect("embarked Keshig should still get a melee forecast");
    assert!(
        k_fc.expected_damage_to_attacker > 0,
        "embarked Keshig default forecast must be melee (attacker takes return damage)"
    );

    // Resolution emits OrderFailed and deals no damage to foe_a, while melee from Coast still works.
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![
            Order::RangedAttack {
                unit: archer,
                target: target_a,
            },
            Order::MoveUnit {
                unit: keshig,
                to: target_k,
            },
        ],
    );
    orders.insert(
        P1,
        vec![
            Order::SkipUnit { unit: foe_a },
            Order::SkipUnit { unit: foe_k },
        ],
    );
    let (s, events) = resolve_turn(&s, &orders);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { reason, .. } if reason.contains("Embarked"))),
        "resolution must emit OrderFailed for embarked ranged shot"
    );
    assert_eq!(
        s.units[&foe_a].hp, 100,
        "embarked ranged shot must deal 0 damage"
    );
    assert!(
        s.units.get(&foe_k).is_none_or(|u| u.hp < 100),
        "amphibious melee attack from Coast should still resolve"
    );

    // Disembark onto land, then shoot on the following turn.
    let mut disembark = BTreeMap::new();
    disembark.insert(
        P0,
        vec![Order::MoveUnit {
            unit: archer,
            to: land_spot,
        }],
    );
    let (s, _) = resolve_turn(&s, &disembark);
    assert_eq!(s.units[&archer].pos, land_spot);
    assert!(
        validate_orders(
            &s,
            P0,
            &[Order::RangedAttack {
                unit: archer,
                target: target_a
            }]
        )
        .is_empty(),
        "Archer should be able to shoot once disembarked onto land"
    );
}

#[test]
fn starting_turn_on_coast_grants_plus_one_move_not_on_embark_turn() {
    let mut s = two_player_map(12, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    s.player_mut(P0).techs.insert(TechId::Railways); // Railways must NOT inflate Coast beyond +1.
    for q in 3..=9 {
        s.map.get_mut(h(q, 2)).unwrap().terrain = Terrain::Coast;
    }

    let start_land = h(2, 2);
    let far_coast = h(9, 2);
    let spear = spawn_unit(&mut s, P0, UnitKind::Spearman, start_land);
    reveal_all(&mut s);

    // Turn 1: starts on land (2 moves) -> embarks to (3,2) and advances to (4,2), not (5,2).
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::MoveUnit {
            unit: spear,
            to: far_coast,
        }],
    );
    let (s, _) = resolve_turn(&s, &orders);
    assert_eq!(
        s.units[&spear].pos,
        h(4, 2),
        "boarding Coast from land should use normal 2 moves on the embarkation turn"
    );

    // Turn 2: starts on Coast -> gets +1 move (3 total, NOT +2 from Railways) -> reaches (7,2).
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(
        s.units[&spear].pos,
        h(7, 2),
        "starting a turn on Coast must grant +1 move (3 total for Spearman, unaffected by Railways)"
    );
}

#[test]
fn coast_start_friendly_hop_uses_plus_one_move_budget() {
    // A 2-move Spearman starting on Coast has 3 moves at turn start, so it can hop across
    // TWO parked friendly military units in a single turn (3 steps total) — matching `app/src/path.ts`.
    let make_state = || {
        let mut s = two_player_map(10, 6, Terrain::Mountains);
        s.player_mut(P0).techs.insert(TechId::Sailing);
        for q in 2..=5 {
            s.map.get_mut(h(q, 2)).unwrap().terrain = Terrain::Coast;
        }
        s.map.get_mut(h(5, 2)).unwrap().terrain = Terrain::Grassland;
        let mover = spawn_unit(&mut s, P0, UnitKind::Spearman, h(2, 2));
        let f1 = spawn_unit(&mut s, P0, UnitKind::Spearman, h(3, 2));
        let f2 = spawn_unit(&mut s, P0, UnitKind::Spearman, h(4, 2));
        reveal_all(&mut s);
        (s, mover, f1, f2)
    };

    // Case A: MoveUnit (exercises `path::route_around_friends_indexed` + `crossing_faults_with_bonus`).
    let (s1, mover1, f1, f2) = make_state();
    let mut o1 = BTreeMap::new();
    o1.insert(
        P0,
        vec![
            Order::MoveUnit {
                unit: mover1,
                to: h(5, 2),
            },
            Order::SkipUnit { unit: f1 },
            Order::SkipUnit { unit: f2 },
        ],
    );
    let (after1, _) = resolve_turn(&s1, &o1);
    assert_eq!(
        after1.units[&mover1].pos,
        h(5, 2),
        "2-move Spearman starting on Coast should hop across 2 parked friends in 1 turn via MoveUnit"
    );

    // Case B: Confirmed MoveUnitPath (exercises `rules/movement.rs::next_step` + `crossing_faults_with_bonus`).
    let (s2, mover2, f1b, f2b) = make_state();
    let mut o2 = BTreeMap::new();
    o2.insert(
        P0,
        vec![
            Order::MoveUnitPath {
                unit: mover2,
                to: h(5, 2),
                path: vec![h(3, 2), h(4, 2), h(5, 2)],
                stop_on_block: true,
            },
            Order::SkipUnit { unit: f1b },
            Order::SkipUnit { unit: f2b },
        ],
    );
    let (after2, _) = resolve_turn(&s2, &o2);
    assert_eq!(
        after2.units[&mover2].pos,
        h(5, 2),
        "2-move Spearman starting on Coast should complete a confirmed 3-step MoveUnitPath hop in 1 turn"
    );
}

#[test]
fn city_assault_forecast_excludes_embarked_ranged_supporter() {
    let mut s = two_player_map(10, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    s.player_mut(P1).techs.insert(TechId::Sailing);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }

    let city_hex = h(5, 2);
    let land_attacker_hex = h(4, 2);
    let coast_archer_hex = h(6, 2);
    s.map.get_mut(coast_archer_hex).unwrap().terrain = Terrain::Coast;

    // Found P1 city at (5, 2).
    let settler = spawn_unit(&mut s, P1, UnitKind::Settler, city_hex);
    let mut found = BTreeMap::new();
    found.insert(P1, vec![Order::FoundCity { unit: settler }]);
    let (mut s, _) = resolve_turn(&s, &found);
    assert!(s.city_at(city_hex).is_some());

    let primary = spawn_unit(&mut s, P0, UnitKind::Spearman, land_attacker_hex);
    let embarked_archer = spawn_unit(&mut s, P0, UnitKind::Archer, coast_archer_hex);
    reveal_all(&mut s);

    let v = player_view(&s, P0);
    let solo = legatum_core::forecast_city_assault(
        &v,
        primary,
        city_hex,
        legatum_core::AttackMode::Melee,
        &[],
    )
    .expect("solo melee city assault forecast");
    let with_embarked = legatum_core::forecast_city_assault(
        &v,
        primary,
        city_hex,
        legatum_core::AttackMode::Melee,
        &[legatum_core::AlongsideAttack {
            unit: embarked_archer,
            mode: legatum_core::AttackMode::Ranged,
        }],
    )
    .expect("melee city assault forecast with embarked ranged supporter");

    assert_eq!(
        with_embarked.attacks, 1,
        "embarked ranged supporter must be excluded from city assault forecast"
    );
    assert_eq!(
        with_embarked.city_hp_after, solo.city_hp_after,
        "embarked ranged supporter must contribute 0 damage in city assault forecast"
    );
}

#[test]
fn ocean_start_bonus_only_applies_in_colonies() {
    let mut s = two_player_map(32, 6, Terrain::Grassland);
    s.player_mut(P0).techs.insert(TechId::Sailing);
    s.player_mut(P0).techs.insert(colonies::OCEAN_TECH);
    let pos = h(4, 2);
    let unit = spawn_unit(&mut s, P0, UnitKind::Spearman, pos);
    rules::units::reset_turn(&mut s);
    let base = s.units[&unit].moves_left;

    // The tactical AI uses Ocean as a placeholder for blocked tiles.
    s.map.get_mut(pos).unwrap().terrain = Terrain::Ocean;
    rules::units::reset_turn(&mut s);
    assert_eq!(s.units[&unit].moves_left, base);
    let hill = h(5, 2);
    s.map.get_mut(hill).unwrap().terrain = Terrain::Hills;
    assert_eq!(s.unit_edge_cost(&s.units[&unit], pos, hill), Some(2));

    s.setup.rule_experiments.colonies = true;
    rules::units::reset_turn(&mut s);
    assert_eq!(s.units[&unit].moves_left, base + data::COAST_MOVES);
    assert_eq!(s.unit_edge_cost(&s.units[&unit], pos, hill), Some(1));
}
