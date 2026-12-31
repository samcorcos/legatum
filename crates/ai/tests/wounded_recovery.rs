//! Wounded recovery through the full Default planner and real turn resolution.

mod common;

use common::{
    assert_valid, at, explore_all, found_cities, resolve_clean, standard_flat_game, war_all,
};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::data;
use legatum_core::game::spawn_unit;
use legatum_core::visibility::update_explored;
use legatum_core::*;
use std::collections::BTreeMap;

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

fn scenario(faction: Faction) -> (GameState, UnitId) {
    let mut state = standard_flat_game(
        7,
        24,
        16,
        Terrain::Grassland,
        [faction, Faction::India],
        |setup| setup.barbarians = false,
    );
    found_cities(&mut state, &[(ME, at(2, 8)), (OTHER, at(22, 8))]);
    // Ordinary recovery must work after the one-time faction objective is complete.
    state.player_mut(ME).faction_goal_done = true;
    explore_all(&mut state, ME);
    state.turn = 30;
    let wounded = spawn_unit(&mut state, ME, UnitKind::Spearman, at(10, 8));
    state.units.get_mut(&wounded).unwrap().hp = 40;
    (state, wounded)
}

fn step(state: &mut GameState, difficulty: AiDifficulty) -> Vec<Order> {
    update_explored(state);
    let view = player_view(state, ME);
    let orders =
        ScriptedBrain::with_difficulty(view.faction_of(ME), 7, ME, difficulty).orders(&view);
    assert_valid(state, ME, &orders);
    let (next, _) = resolve_clean(state, &BTreeMap::from([(ME, orders.clone())]));
    *state = next;
    orders
}

#[test]
fn wounded_sparta_at_war_can_recover_normally() {
    for difficulty in [AiDifficulty::Easy, AiDifficulty::Normal] {
        let (mut state, wounded) = scenario(Faction::Sparta);
        war_all(&mut state);
        for _ in 0..3 {
            let orders = step(&mut state, difficulty);
            // The AI never puts a wounded unit to sleep; an idle one still gains the flat 2.
            assert!(!orders.contains(&Order::SleepUnit {
                unit: wounded,
                until_healed: false
            }));
        }
    }
}

#[test]
fn wounded_units_that_can_heal_in_the_field_still_rest_there() {
    let (mut state, wounded) = scenario(Faction::Byzantium);
    let before = state.units[&wounded].clone();
    let orders = step(&mut state, AiDifficulty::Normal);
    assert!(orders.contains(&Order::SkipUnit { unit: wounded }));
    assert_eq!(state.units[&wounded].pos, before.pos);
    assert_eq!(state.units[&wounded].hp - before.hp, data::HEAL_FIELD);
}
