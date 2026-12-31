//! Regression: a fallen (0 HP) coastal enemy city whose only land approach
//! is held by our own Archer, with our Spearman behind it. Every Normal staging search wants a free
//! tile beside the city and finds none, so without `storm_fallen` the Spearman holds forever. The pattern
//! of the rules-50 all-Normal base game 21999, where Egypt held the Mongols' Karakorum at 0 HP for
//! 888 turns with its own CombatDrone on the city's only land neighbour on its side.
mod common;

use common::{assert_valid, flat_game_with, found_cities, war_all};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::game::spawn_unit;
use legatum_core::state::Map;
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const ENEMY: PlayerId = PlayerId(1);
const TARGET: Hex = Hex::new(12, 8);
const APPROACH: Hex = Hex::new(11, 8);

/// A one-hex-wide land spit from our city at (3, 8) east to the enemy city at the tip, the rest
/// Coast: the enemy city's only land neighbour is `APPROACH`.
fn spit() -> (GameState, UnitId) {
    let mut map = Map::new(20, 16, Terrain::Coast);
    for q in 1..=12 {
        map.get_mut(Hex::new(q, 8)).unwrap().terrain = Terrain::Grassland;
    }
    let mut state = flat_game_with(
        21999,
        20,
        16,
        map,
        &[Faction::Egypt, Faction::Mongols],
        |setup| {
            for p in &mut setup.players {
                p.difficulty = AiDifficulty::Normal;
            }
        },
    );
    // Past the opening, as in the traced game (Normal's openings own the first turns).
    state.turn = 300;
    war_all(&mut state);
    found_cities(&mut state, &[(ME, Hex::new(2, 8)), (ENEMY, TARGET)]);
    for c in state.cities.values_mut().filter(|c| c.pos == TARGET) {
        c.hp = 0;
    }
    let archer = spawn_unit(&mut state, ME, UnitKind::Archer, APPROACH);
    let soldier = spawn_unit(&mut state, ME, UnitKind::Spearman, Hex::new(10, 8));
    legatum_core::visibility::update_explored(&mut state);
    assert!(
        TARGET
            .ring(1)
            .into_iter()
            .all(|h| h == APPROACH || state.map.get(h).is_none_or(|t| t.terrain == Terrain::Coast))
    );
    assert_eq!(state.units[&archer].pos, APPROACH);
    (state, soldier)
}

/// Plays our Normal seat (the enemy skips) up to `turns` turns; the turn the city fell, if it did.
fn play(turns: u32) -> Option<u32> {
    let (mut state, _) = spit();
    let mut brain = ScriptedBrain::with_difficulty(Faction::Egypt, 7, ME, AiDifficulty::Normal);
    for _ in 0..turns {
        let ours = brain.orders(&player_view(&state, ME));
        assert_valid(&state, ME, &ours);
        let turn = state.turn;
        state = resolve_turn(&state, &BTreeMap::from([(ME, ours), (ENEMY, Vec::new())])).0;
        if state
            .cities
            .values()
            .any(|c| c.pos == TARGET && c.owner == ME)
        {
            return Some(turn);
        }
    }
    None
}

#[test]
fn a_fallen_city_behind_our_own_archer_is_stormed() {
    let taken = play(12).expect("the city falls");
    // T300 the Spearman and the Archer swap places; T301 the Spearman storms the city.
    assert!(taken <= 302, "taken on turn {taken}");
}
