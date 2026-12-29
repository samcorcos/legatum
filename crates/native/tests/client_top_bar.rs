//! The top bar on the native screens (#2730), through the requests the phone sends: the treasury, the race, research
//! and the Gold page.

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

/// The save with the player's great deed (the Hoard) under way and two missions scored.
fn load_with_missions(name: &str) -> ClientSession {
    use legatum_core::PlayerId;
    use legatum_core::missions::fixture;
    let path = format!("../wasm/tests/fixtures/saves/{name}.current.legatum");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let game = file["game"].as_str().unwrap();
    let mut state = legatum_wasm::json::parse_state(game).unwrap();
    fixture::score(&mut state, PlayerId(0), 2);
    fixture::begin_great_deed(&mut state, PlayerId(0));
    ClientSession::load(&legatum_wasm::json::state_to_json(&state)).unwrap()
}

fn call(s: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(s.call(&request.to_string()).unwrap()).unwrap()
}

#[test]
fn the_gold_opens_where_it_comes_from_and_closes() {
    let mut s = load_with_missions("p892-blue-rects-t117");
    let snap = call(&mut s, json!({ "m": "open_gold" }));
    let top = &snap["top"];
    assert_eq!(top["treasury"]["figure"], "1,396");
    assert_eq!(top["treasury"]["income"], "+46");
    assert_eq!(top["treasury"]["reserve"]["percent"], 27);
    let page = &top["gold_page"];
    assert_eq!(page["title"], "1,396 Gold");
    assert_eq!(page["kicker"], "+46 a turn");
    assert_eq!(
        page["reserve"]["status"],
        "In your treasury: 1,396 of 5,000"
    );
    let sum = &page["sums"][0];
    assert_eq!(sum["title"], "Gold per turn");
    assert_eq!(sum["total"]["value"], "46");
    let snap = call(&mut s, json!({ "m": "close_page" }));
    assert!(snap["top"]["gold_page"].is_null());
}

#[test]
fn the_race_and_research_say_how_you_stand() {
    let mut s = load_with_missions("p892-blue-rects-t117");
    let snap = call(&mut s, json!({ "m": "deselect" }));
    let top = &snap["top"];
    assert_eq!(top["race"]["you"], "2");
    assert_eq!(top["race"]["of"], "/10");
    assert!(top["race"]["hold"].is_null());
    assert_eq!(top["research"]["state"], "turns");
    assert_eq!(top["research"]["badge"], "6");
    assert_eq!(top["research"]["percent"], 52);
    assert!(top["turn_limit"].is_null());
}
