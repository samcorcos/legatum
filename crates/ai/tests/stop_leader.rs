//! StopLeader calibration (#1103). Prove the position is solvable from the planner's
//! public information before measuring how often any particular brain finds the move.
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::rules::{battle::capture_city, cities::found_city};
use legatum_core::state::Map;
use legatum_core::visibility::update_explored;
use legatum_core::*;
use std::collections::BTreeMap;

const US: PlayerId = PlayerId(0);
const LEADER: PlayerId = PlayerId(1);
const ROME: PlayerId = PlayerId(2);

fn last_turn() -> (GameState, UnitId) {
    let mut setup = GameSetup::standard(7, [Faction::Sparta, Faction::Mongols]);
    setup.players.truncate(3);
    setup.players[2].faction = Faction::Rome;
    for (seat, player) in setup.players.iter_mut().enumerate() {
        player.team = TeamId(seat as u8);
        player.is_human = false;
        player.difficulty = AiDifficulty::Hard;
    }
    setup.barbarians = false;
    setup.legacy_all_war = true;
    // Isolate the one point for holding Rome. Both contenders retain their own capital.
    setup.rule_experiments.vp_target = Some(1);
    setup.width = 16;
    setup.height = 12;
    let mut state = blank_game(
        &setup,
        Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    let mut found = |player, x, y| {
        let settler = spawn_unit(
            &mut state,
            player,
            UnitKind::Settler,
            Hex::from_offset(x, y),
        );
        found_city(&mut state, settler, &mut vec![]).unwrap()
    };
    found(US, 1, 1);
    found(LEADER, 13, 2);
    let rome = found(ROME, 7, 5);
    let alternative = found(ROME, 3, 5);
    capture_city(&mut state, rome, LEADER, &mut vec![]);
    for _ in 1..data::VP_HOLD_TURNS {
        state = resolve_turn(&state, &BTreeMap::new()).0;
    }
    state.cities.get_mut(&rome).unwrap().hp = 1;
    // One unit can reach either city. Only the occupied capital is worth a point.
    state.cities.get_mut(&alternative).unwrap().hp = 1;
    let unit = spawn_unit(&mut state, US, UnitKind::Spearman, Hex::from_offset(5, 5));
    update_explored(&mut state);
    (state, unit)
}

#[test]
fn taking_rome_breaks_the_visible_hold_on_the_last_turn() {
    let (state, unit) = last_turn();
    let view = player_view(&state, US);
    let team = view.team_of(LEADER);
    let standing = view.standings.iter().find(|s| s.team == team).unwrap();
    let hold = standing.victory_hold.unwrap();
    assert_eq!(hold.turns_held + 1, hold.turns_needed);
    assert_eq!(standing.vp, standing.target);
    let city = view.cities.iter().find(|c| c.name == "Rome").unwrap();
    assert!(city.visible);
    assert_eq!(city.owner, LEADER);
    assert!(view.players[LEADER.0 as usize].vp_sources.contains(&(
        VpSource::CapitalTaken { capital: city.id },
        scoring::CAPITAL_VP
    )));

    let (wait, _) = resolve_turn(&state, &BTreeMap::new());
    assert_eq!(wait.winner, Some(team));
    assert_eq!(wait.vp_holds[&team], hold.turns_needed);

    // A successful capture elsewhere still loses the game on this turn.
    let other = view
        .cities
        .iter()
        .find(|c| c.owner == ROME && c.visible)
        .unwrap();
    let divert = vec![Order::MoveUnit {
        unit,
        to: other.pos,
    }];
    assert!(validate_orders(&state, US, &divert).is_empty());
    let (side, _) = resolve_turn(&state, &BTreeMap::from([(US, divert)]));
    assert_eq!(side.cities[&other.id].owner, US);
    assert_eq!(side.winner, Some(team));

    let orders = vec![Order::MoveUnit { unit, to: city.pos }];
    assert!(validate_orders(&state, US, &orders).is_empty());
    let (take, events) = resolve_turn(&state, &BTreeMap::from([(US, orders)]));
    assert_eq!(take.cities[&city.id].owner, US);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::VictoryHoldBroken { team: t, .. } if *t == team))
    );
    assert!(!take.vp_holds.contains_key(&team));
    assert!(!take.finished);
}
