//! Coast-only unit embarkation v1 (#967):
//! - Unlocked by Ancient `Currency` (active starting the turn after research completes).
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
    // Keep both players alive.
    spawn_unit(&mut s, P0, UnitKind::Settler, h(0, height - 1));
    spawn_unit(&mut s, P1, UnitKind::Settler, h(width - 1, height - 1));
    reveal_all(&mut s);
    s
}

#[test]
fn real_seed_1_one_hex_coastal_bypass_and_currency_timing() {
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

    // 1. Before Currency: Coast is impassable, validation refuses Coast, land route is 4 steps.
    let v_before = player_view(&s, P0);
    assert!(!s.can_embark_coast(P0));
    assert!(!v_before.can_embark_coast(P0));
    assert!(!validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: coast }]).is_empty());
    let land_path = v_before
        .movement_path(P0, UnitKind::Spearman, start, dest)
        .expect("4-step land route exists");
    assert_eq!(land_path.len(), 4);
    assert!(!land_path.contains(&coast));

    // 2. Research Currency: completes at end of turn, AFTER movement -> still not active during that turn.
    s.player_mut(P0).researching = Some(TechId::Currency);
    s.player_mut(P0).science_stored = eras::tech_def(TechId::Currency).cost - 1;
    assert!(
        !validate_orders(&s, P0, &[Order::MoveUnit { unit: u, to: coast }]).is_empty(),
        "Currency not yet complete before turn resolution"
    );
    let mut orders = BTreeMap::new();
    orders.insert(P0, vec![Order::SkipUnit { unit: u }]);
    let (mut s, _) = resolve_turn(&s, &orders);
    assert!(
        s.player(P0).techs.contains(&TechId::Currency),
        "Currency completed during turn resolution"
    );
    reveal_all(&mut s);

    // 3. Next turn: Currency is known -> Coast bypass is valid, view & core agree on 2-edge route!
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

    // 4. Deep Ocean remains impassable even with Currency.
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
    s.player_mut(P0).techs.insert(TechId::Currency);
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
    s.player_mut(P0).techs.insert(TechId::Currency);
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
    s.player_mut(P0).techs.insert(TechId::Currency);
    s.player_mut(P1).techs.insert(TechId::Currency);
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
    s2.player_mut(P0).techs.insert(TechId::Currency);
    s2.player_mut(P1).techs.insert(TechId::Currency);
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
    s.player_mut(P0).techs.insert(TechId::Currency);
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

    // Neutral Coast (unowned) is open to all with Currency.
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
    s.player_mut(P0).techs.insert(TechId::Currency);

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
    s.player_mut(P0).techs.insert(TechId::Currency);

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
