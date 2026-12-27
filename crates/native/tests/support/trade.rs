pub fn connect(game: &mut serde_json::Value, partner: u64) {
    use serde_json::json;
    // This turn-20 position predates Roadworks. Give the partners an explored
    // road so these price and draft tests exercise legal commercial terms.
    let mut state: legatum_core::GameState =
        legatum_wasm::json::state_from_value(game.clone(), true).unwrap();
    let us = legatum_core::PlayerId(0);
    let partner = legatum_core::PlayerId(partner as u8);
    let capital = state.cities_of(us).next().unwrap().pos;
    let other = state.cities_of(partner).next().unwrap().pos;
    legatum_core::roads::connect(&mut state.map, capital, &[other]);
    for player in [us, partner] {
        legatum_core::visibility::reveal_all_to_team(&mut state, player);
    }
    game["map"] = json!(state.map);
    game["players"] = json!(state.players);
}
