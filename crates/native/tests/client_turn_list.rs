//! This turn's list and Undo on the native screens (#2731), through the requests the phone sends.

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

fn load(name: &str) -> ClientSession {
    let path = format!("../wasm/tests/fixtures/saves/{name}.current.legatum");
    ClientSession::load(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn call(s: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(s.call(&request.to_string()).unwrap()).unwrap()
}

fn list<'a>(snap: &'a Value, part: &str) -> &'a Vec<Value> {
    snap["turn_list"]["page"][part].as_array().unwrap()
}

#[test]
fn every_decision_is_a_row_that_opens_it() {
    let mut s = load("lists-long");
    let snap = call(&mut s, json!({ "m": "open_this_turn" }));
    let decisions = snap["decisions"].as_array().unwrap().len();
    assert_eq!(list(&snap, "needs").len(), decisions);
    assert_eq!(
        snap["turn_list"]["page"]["kicker"],
        format!("{decisions} need you")
    );
    // The first row is the one the turn button names.
    let first = &list(&snap, "needs")[0];
    assert_eq!(first["subject"], snap["top"]["next"]["what"]);
    assert_eq!(first["picture"], snap["top"]["next"]["picture"]);
    // The city under attack leads what is worth a look.
    let look = &list(&snap, "look")[0];
    assert_eq!(look["subject"], "Herakleia Trachinia");
    assert_eq!(look["rest"], "is under attack");
    assert_eq!(look["alarm"], true);

    // A later unit's row takes that unit, and the list goes.
    let (index, row) = list(&snap, "needs")
        .iter()
        .enumerate()
        .rfind(|(_, r)| r["rest"] == "needs orders" && !r["pos"].is_null())
        .map(|(i, r)| (i, r.clone()))
        .unwrap();
    assert_eq!(row["go"], json!({ "m": "open_decision", "index": index }));
    let snap = call(&mut s, row["go"].clone());
    assert!(snap["turn_list"]["page"].is_null());
    assert_eq!(snap["selected"]["kind"], "unit");
    assert_eq!(snap["selected"]["pos"], row["pos"]);
}

#[test]
fn an_order_is_listed_undone_and_cancelled() {
    let mut s = load("p892-blue-rects-t117");
    let snap = call(&mut s, json!({ "m": "next_decision" }));
    let unit = snap["selected"]["id"].clone();
    let given = snap["orders"].clone();
    assert!(snap["turn_list"]["undo"].is_null());

    // An order the map draws no mark for can be undone.
    let skip = json!({ "m": "skip" });
    let snap = call(&mut s, skip.clone());
    assert_ne!(snap["orders"], given, "{}", snap["notice"]);
    let undo = snap["turn_list"]["undo"].clone();
    assert_eq!(undo["text"], "Crossbowman: Skips this turn");
    // It stays while nothing else is ordered, and another notice's Undo does nothing.
    let snap = call(&mut s, json!({ "m": "deselect" }));
    assert_eq!(snap["turn_list"]["undo"], undo);
    let snap = call(&mut s, json!({ "m": "undo", "id": undo["id"] }));
    assert_eq!(snap["orders"], given);
    assert!(snap["turn_list"]["undo"].is_null());

    // Given again, it is listed with its ×, which can be undone too.
    call(&mut s, json!({ "m": "select_unit", "unit": unit }));
    call(&mut s, skip);
    let snap = call(&mut s, json!({ "m": "open_this_turn" }));
    let row = list(&snap, "orders")
        .iter()
        .find(|r| r["line"] == "Skips this turn")
        .unwrap()
        .clone();
    assert_eq!(row["cancel_label"], "Cancel: Crossbowman, Skips this turn");
    assert_eq!(
        list(&snap, "orders").len(),
        snap["orders"].as_array().unwrap().len()
    );
    // The app rewrites snake_case keys of what it sends back, so the order goes as text.
    assert!(row["cancel"]["order"].is_string());
    let snap = call(&mut s, row["cancel"].clone());
    assert_eq!(snap["orders"], given);
    assert_eq!(
        snap["turn_list"]["undo"]["text"],
        "Cancelled. Crossbowman: Skips this turn"
    );
    assert!(!snap["turn_list"]["page"].is_null(), "the list stays open");

    // Undo ends with the turn.
    let snap = call(&mut s, json!({ "m": "end_turn" }));
    assert!(snap["turn_list"]["undo"].is_null());
}
