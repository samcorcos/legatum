//! The map's lenses and the world map played only through the native screens' session requests, the way the SwiftUI
//! map tools do (`crates/native/src/lens.rs`, `worldmap.rs`, `NativeMapTools.swift`).

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

fn call(session: &mut ClientSession, request: Value) -> Value {
    let snapshot = session
        .call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::to_value(snapshot).unwrap()
}

fn new_game() -> ClientSession {
    let setup = legatum_native::session::solo_setup(7, legatum_core::Faction::Rome);
    let setup = legatum_wasm::json::setup_to_value(&setup).to_string();
    ClientSession::new(&setup).unwrap()
}

#[test]
fn the_settle_lens_ranks_the_best_sites_and_marks_them_on_the_map() {
    let mut session = new_game();
    let s = call(&mut session, json!({ "m": "snapshot" }));
    assert_eq!(s["lens"]["lens"], "default");
    assert!(s["lens"]["best"].as_array().unwrap().is_empty());
    assert!(
        session.marks().settle.is_empty(),
        "no tint under the Default lens"
    );

    let s = call(&mut session, json!({ "m": "set_lens", "lens": "settle" }));
    assert_eq!(s["lens"]["lens"], "settle");
    let best = s["lens"]["best"].as_array().unwrap();
    assert!(!best.is_empty() && best.len() <= 3, "{best:?}");
    for (i, b) in best.iter().enumerate() {
        assert_eq!(b["rank"], i as u64 + 1);
    }
    let marks = session.marks().settle;
    assert!(!marks.is_empty(), "the Settle lens tints the sites");
    let ranked = marks.iter().filter(|m| m.rank.is_some()).count();
    assert_eq!(ranked, best.len(), "the ranked rings are the sheet's sites");

    let s = call(&mut session, json!({ "m": "set_lens", "lens": "default" }));
    assert_eq!(s["lens"]["lens"], "default");
    assert!(session.marks().settle.is_empty());
}

#[test]
fn a_selected_founder_brings_the_settle_lens_until_another_unit_is_taken_up() {
    let mut session = new_game();
    let s = call(&mut session, json!({ "m": "snapshot" }));
    let waiting = s["units_needing_orders"].as_array().unwrap().clone();
    let s = waiting
        .iter()
        .map(|u| call(&mut session, json!({ "m": "select_unit", "unit": u })))
        .find(|s| s["selected"]["unit"] == "Settler")
        .unwrap_or_else(|| panic!("Rome starts with a Settler waiting: {waiting:?}"));
    assert_eq!(
        s["lens"]["lens"], "settle",
        "a founder brings the Settle lens"
    );
    assert_eq!(s["lens"]["from_capital"], false);

    // Turned off for this founder, it stays off while it is in hand.
    let s = call(&mut session, json!({ "m": "set_lens", "lens": "default" }));
    assert_eq!(s["lens"]["lens"], "default");
    let s = call(&mut session, json!({ "m": "snapshot" }));
    assert_eq!(s["lens"]["lens"], "default");

    let s = call(&mut session, json!({ "m": "deselect" }));
    assert_eq!(s["lens"]["lens"], "default");
}
