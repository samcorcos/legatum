//! Shared setup and replay helpers for `crates/ai/tests/*.rs` integration tests.
#![allow(dead_code)]

use legatum_ai::ScriptedBrain;
use legatum_core::diplomacy::{Relation, RelationState, TreatyKind};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::rng::{Rng, purpose};
use legatum_core::rules::cities::found_city;
use legatum_core::rules::units::order_unit;
use legatum_core::state::Map;
use legatum_core::*;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
pub struct ArchivedTurn {
    pub turn: u32,
    pub orders: BTreeMap<PlayerId, Vec<Order>>,
}

pub fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

pub fn load_gz<T: DeserializeOwned>(bytes: &[u8]) -> T {
    serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap()
}

pub fn roundtrip(state: &GameState) -> GameState {
    serde_json::from_slice(&serde_json::to_vec(state).unwrap()).unwrap()
}

pub fn ai_seed(state: &GameState, player: PlayerId) -> u64 {
    Rng::derive(state.setup.seed, &[purpose::AI, player.0 as u64]).next_u64()
}

pub fn normal_brain(state: &GameState, player: PlayerId) -> ScriptedBrain {
    ScriptedBrain::new(state.player(player).faction, ai_seed(state, player), player)
}

pub fn brain(state: &GameState, player: PlayerId, difficulty: AiDifficulty) -> ScriptedBrain {
    ScriptedBrain::with_difficulty(
        state.player(player).faction,
        ai_seed(state, player),
        player,
        difficulty,
    )
}

pub fn seat_brain(state: &GameState, player: PlayerId) -> ScriptedBrain {
    let difficulty = state.setup.players[player.0 as usize].difficulty;
    brain(state, player, difficulty)
}

pub fn unit_order(orders: &[Order], unit: UnitId) -> Option<&Order> {
    orders.iter().find(|o| order_unit(o) == Some(unit))
}

pub fn unit_orders(orders: Vec<Order>, unit: UnitId) -> Vec<Order> {
    orders
        .into_iter()
        .filter(|o| order_unit(o) == Some(unit))
        .collect()
}

pub fn move_destination(order: &Order) -> Option<Hex> {
    match order {
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => Some(*to),
        _ => None,
    }
}

/// Keep the Swiss AI profile in old corridor fixtures whose only route must stay open in the valley.
pub fn impassable_mountains(setup: &mut GameSetup) {
    setup
        .rule_experiments
        .faction_rules_off
        .insert(legatum_core::experiments::FactionRule::SwissAlpinePasses);
}

pub fn flat_game_with(
    seed: u64,
    width: i32,
    height: i32,
    map: Map,
    factions: &[Faction],
    configure: impl FnOnce(&mut GameSetup),
) -> GameState {
    let mut setup = GameSetup::all_ai(seed);
    setup.width = width;
    setup.height = height;
    setup.players.truncate(factions.len());
    for (i, (&faction, player)) in factions.iter().zip(&mut setup.players).enumerate() {
        player.faction = faction;
        player.team = TeamId(i as u8);
    }
    configure(&mut setup);
    blank_game(&setup, map)
}

pub fn flat_game(
    seed: u64,
    width: i32,
    height: i32,
    terrain: Terrain,
    factions: &[Faction],
) -> GameState {
    flat_game_with(
        seed,
        width,
        height,
        Map::new(width, height, terrain),
        factions,
        |_| {},
    )
}

pub fn standard_flat_game(
    seed: u64,
    width: i32,
    height: i32,
    terrain: Terrain,
    factions: [Faction; 2],
    configure: impl FnOnce(&mut GameSetup),
) -> GameState {
    let mut setup = GameSetup::standard(seed, factions);
    setup.width = width;
    setup.height = height;
    setup.turn_limit = None;
    setup.players.truncate(2);
    for (seat, player) in setup.players.iter_mut().enumerate() {
        player.team = TeamId(seat as u8);
    }
    configure(&mut setup);
    blank_game(&setup, Map::new(width, height, terrain))
}

pub fn found_city_at(state: &mut GameState, owner: PlayerId, pos: Hex) -> CityId {
    let settler = spawn_unit(state, owner, UnitKind::Settler, pos);
    found_city(state, settler, &mut Vec::new()).unwrap()
}

pub fn found_cities(state: &mut GameState, cities: &[(PlayerId, Hex)]) {
    for &(owner, pos) in cities {
        found_city_at(state, owner, pos);
    }
}

pub fn explore_all(state: &mut GameState, player: PlayerId) {
    for i in 0..state.map.len() {
        state.player_mut(player).explored.set(i);
    }
}

pub fn fail_all_sites_except(state: &mut GameState, player: PlayerId, allowed: &[Hex]) {
    for i in 0..state.map.len() {
        let h = state.map.hex_at(i);
        if !allowed.contains(&h) {
            state.player_mut(player).failed_city_sites.insert(h);
        }
    }
}

pub fn war_all(state: &mut GameState) {
    for relation in &mut state.diplomacy.as_mut().unwrap().relations {
        relation.state = RelationState::War;
    }
}

pub fn relation_mut(state: &mut GameState, a: u8, b: u8) -> &mut Relation {
    state
        .diplomacy
        .as_mut()
        .unwrap()
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(a), TeamId(b)))
        .unwrap()
}

pub fn set_relation(state: &mut GameState, a: u8, b: u8, rel: RelationState, since: u32) {
    let r = relation_mut(state, a, b);
    r.state = rel;
    r.effective_turn = since;
}

pub fn set_armies(view: &mut PlayerView, values: &[(PlayerId, i32)]) {
    for p in view.players.iter_mut() {
        p.army = values
            .iter()
            .find(|(id, _)| *id == p.id)
            .map_or(0, |(_, n)| *n);
    }
}

pub fn propose_treaty(to: u8, kind: TreatyKind, gold: i32) -> Order {
    Order::ProposeTreaty {
        to: TeamId(to),
        kind,
        gold,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }
}

/// The pre-8.8.1 plain-Hard Sparta war policy: no forced campaign or follow-up targets,
/// so peace is judged on strength and danger alone.
pub fn with_legacy_sparta(mut brain: ScriptedBrain) -> ScriptedBrain {
    brain.decisions.sparta_conquest_bundle = 0;
    brain.decisions.sparta_force_campaign = 0;
    brain.decisions.sparta_strike_min_hp = 50;
    brain.decisions.sparta_expedition_min_hp = 60;
    brain.decisions.sparta_march_min_hp = 30;
    brain.decisions.sparta_capture_heal_forecast = 0;
    brain
}

/// Three empires, all met: Sparta (0) at `at(4, 6)` with five Pikemen, Team 1 at `at(11, 6)`,
/// and Team 2 at `far`.
pub fn sparta_three_empire_game(deals: bool, far: Hex) -> GameState {
    let mut setup = GameSetup::all_ai(44);
    setup.width = 28;
    setup.height = 20;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Sparta;
    setup.deals = deals;
    let mut state = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
    found_cities(
        &mut state,
        &[
            (PlayerId(0), at(4, 6)),
            (PlayerId(1), at(11, 6)),
            (PlayerId(2), far),
        ],
    );
    for pos in [at(5, 6), at(6, 6), at(5, 7), at(6, 7), at(7, 7)] {
        spawn_unit(&mut state, PlayerId(0), UnitKind::Pikeman, pos);
    }
    visibility::update_explored(&mut state);
    let teams = state.teams();
    state.diplomacy.as_mut().unwrap().meet_all(&teams);
    state
}

pub fn skip_all_units(state: &GameState) -> BTreeMap<PlayerId, Vec<Order>> {
    let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
    for u in state.units.values() {
        orders
            .entry(u.owner)
            .or_default()
            .push(Order::SkipUnit { unit: u.id });
    }
    orders
}

pub fn assert_valid(state: &GameState, player: PlayerId, orders: &[Order]) {
    let errors = validate_orders(state, player, orders);
    assert!(errors.is_empty(), "{errors:?}\norders: {orders:?}");
}

pub fn resolve_player(
    state: &GameState,
    player: PlayerId,
    orders: Vec<Order>,
) -> (GameState, Vec<Event>) {
    resolve_turn(state, &BTreeMap::from([(player, orders)]))
}

pub fn resolve_clean(
    state: &GameState,
    orders: &BTreeMap<PlayerId, Vec<Order>>,
) -> (GameState, Vec<Event>) {
    let (next, events) = resolve_turn(state, orders);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { .. })),
        "{events:?}"
    );
    (next, events)
}

pub fn assert_roundtrip_orders(
    state: &GameState,
    player: PlayerId,
    mut decide: impl FnMut(&PlayerView) -> Vec<Order>,
) -> Vec<Order> {
    let orders = decide(&player_view(state, player));
    assert_valid(state, player, &orders);
    assert_eq!(orders, decide(&player_view(&roundtrip(state), player)));
    orders
}

pub fn buy_quote(state: &GameState, player: PlayerId, city: CityId, item: ProductionItem) -> i32 {
    player_view(state, player)
        .cities
        .iter()
        .find(|c| c.id == city)
        .unwrap()
        .detail
        .as_ref()
        .unwrap()
        .options
        .iter()
        .find(|o| o.item == item)
        .unwrap()
        .buy_cost
        .unwrap()
}

pub fn fogged_empty_hex(state: &GameState, view: &PlayerView) -> Hex {
    (0..state.map.len())
        .map(|i| state.map.hex_at(i))
        .find(|h| {
            view.tile(*h).is_some_and(|t| !t.visible)
                && state.map.move_cost(*h).is_some()
                && state.units.values().all(|u| u.pos != *h)
                && state.cities.values().all(|c| c.pos != *h)
        })
        .unwrap()
}
