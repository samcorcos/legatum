//! This turn's list and Undo on the native screens (#2731), through the requests the phone sends.

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

mod press;
use press::{choose_promotions, press};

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
    let row = list(&snap, "needs")
        .iter()
        .rfind(|r| r["rest"] == "needs orders" && !r["pos"].is_null())
        .unwrap()
        .clone();
    let snap = call(&mut s, row["go"].clone());
    assert!(snap["turn_list"]["page"].is_null());
    assert_eq!(snap["selected"]["kind"], "unit");
    assert_eq!(snap["selected"]["pos"], row["pos"]);

    // With a waiting unit in hand the button goes to the one after it, which then leads the list.
    let snap = call(&mut s, json!({ "m": "open_this_turn" }));
    let first = &list(&snap, "needs")[0];
    assert_eq!(first["subject"], snap["top"]["next"]["what"]);
    assert_eq!(first["picture"], snap["top"]["next"]["picture"]);
    assert_eq!(list(&snap, "needs").len(), decisions);
    let at = first["pos"].clone();
    let snap = call(&mut s, json!({ "m": "next_decision" }));
    assert_eq!(snap["selected"]["pos"], at);

    // A row whose decision is gone opens nothing in its place.
    call(&mut s, press(&snap, "skip"));
    let snap = call(&mut s, row["go"].clone());
    assert!(snap["turn_list"]["page"].is_null());
}

/// Next from the list puts the list away first, whatever it opens: it would stay over it.
#[test]
fn next_closes_the_list_whatever_it_opens() {
    let mut opened = std::collections::BTreeSet::new();
    let open = |s: &mut ClientSession| {
        let list = call(s, json!({ "m": "open_this_turn" }));
        assert!(!list["turn_list"]["page"].is_null());
        let kind = list["decisions"][0]["kind"].as_str().unwrap().to_string();
        let snap = call(s, json!({ "m": "next_decision" }));
        assert!(snap["turn_list"]["page"].is_null(), "{kind}");
        let shown = match kind.as_str() {
            "city" => !snap["production_page"].is_null(),
            "research" => !snap["research_page"].is_null(),
            "unit" => snap["selected"]["kind"] == "unit",
            "free_techs" => !snap["economy"]["free_techs"].is_null(),
            "diplomacy" => !snap["empire"].is_null(),
            _ => true,
        };
        assert!(shown, "{kind}: {snap}");
        kind
    };
    // A new game: the unit in hand, the city it founds, then research.
    let setup = legatum_native::session::solo_setup(11, legatum_core::Faction::Switzerland);
    let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
    call(&mut s, json!({ "m": "plan_ahead", "on": false }));
    for _ in 0..40 {
        let snap = call(&mut s, json!({ "m": "snapshot" }));
        let decisions = snap["decisions"].as_array().unwrap().clone();
        let Some(first) = decisions.first() else {
            call(&mut s, json!({ "m": "end_turn" }));
            continue;
        };
        opened.insert(open(&mut s));
        match first["kind"].as_str().unwrap() {
            "unit" => {
                // The only waiting unit already in hand: the list still goes.
                if decisions.iter().filter(|d| d["kind"] == "unit").count() == 1 {
                    opened.insert(open(&mut s));
                }
                let snap = call(&mut s, json!({ "m": "snapshot" }));
                let snap = call(&mut s, press(&snap, "found"));
                let orders = snap["orders"].as_array().unwrap();
                if !orders.iter().any(|o| o["type"] == "FoundCity") {
                    call(&mut s, press(&snap, "skip"));
                }
            }
            kind @ ("city" | "research") => {
                let snap = call(&mut s, json!({ "m": "snapshot" }));
                if kind == "city" {
                    let rows = snap["production_page"]["rows"].as_array().unwrap();
                    let row = rows.iter().find(|r| r["blocked"].is_null()).unwrap();
                    call(
                        &mut s,
                        json!({ "m": "build", "city": first["id"], "item": row["item"] }),
                    );
                } else {
                    let eras = snap["research_page"]["eras"].as_array().unwrap();
                    let mut techs = eras.iter().flat_map(|e| e["techs"].as_array().unwrap());
                    let tech = techs.find(|t| t["state"] == "open").unwrap();
                    call(&mut s, json!({ "m": "research", "tech": tech["tech"] }));
                }
            }
            _ => break,
        }
        if opened_all(&opened) {
            break;
        }
    }
    assert!(opened_all(&opened), "{opened:?}");
}

fn opened_all(kinds: &std::collections::BTreeSet<String>) -> bool {
    ["unit", "city", "research"]
        .iter()
        .all(|k| kinds.contains(*k))
}

#[test]
fn an_order_is_listed_undone_and_cancelled() {
    let mut s = load("p892-blue-rects-t117");
    let snap = call(&mut s, json!({ "m": "snapshot" }));
    assert!(snap["turn_list"]["undo"].is_null());
    choose_promotions(|request| call(&mut s, request));
    let snap = call(&mut s, json!({ "m": "next_decision" }));
    let unit = snap["selected"]["id"].clone();
    let given = snap["orders"].clone();

    // An order the map draws no mark for can be undone.
    let skip = press(&snap, "skip");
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
    assert!(row["cancel"]["orders"].is_string());
    let at = list(&snap, "orders")
        .iter()
        .position(|r| *r == row)
        .unwrap();
    let count = list(&snap, "orders").len();
    let snap = call(&mut s, row["cancel"].clone());
    assert_eq!(snap["orders"], given);
    assert_eq!(
        snap["turn_list"]["undo"]["text"],
        "Cancelled. Crossbowman: Skips this turn"
    );
    // The row keeps its place, and what needs you again stands under everything else.
    assert_eq!(list(&snap, "orders").len(), count);
    let gone = list(&snap, "orders")[at].clone();
    assert_eq!(
        (&gone["id"], &gone["line"]),
        (&row["id"], &json!("Cancelled"))
    );
    assert!(gone["cancel"].is_null() && gone["open"].is_null());
    assert_eq!(list(&snap, "also").len(), 1);
    // The × tapped again does nothing.
    let snap = call(&mut s, row["cancel"].clone());
    assert_eq!(snap["orders"], given);
    // Put back gives the order again, once, in the same row.
    let snap = call(&mut s, gone["put_back"].clone());
    let snap2 = call(&mut s, gone["put_back"].clone());
    assert_eq!(snap["orders"], snap2["orders"]);
    assert_eq!(list(&snap, "orders")[at], row);
    assert!(list(&snap, "also").is_empty());
    // Closed and opened again, a cancelled order is gone.
    call(&mut s, row["cancel"].clone());
    call(&mut s, json!({ "m": "close_page" }));
    let snap = call(&mut s, json!({ "m": "open_this_turn" }));
    assert_eq!(list(&snap, "orders").len(), count - 1);
    assert!(list(&snap, "also").is_empty());
    call(&mut s, json!({ "m": "close_page" }));

    // Undo ends with the turn.
    let snap = call(&mut s, json!({ "m": "end_turn" }));
    assert!(snap["turn_list"]["undo"].is_null());
}

/// A second unit told the same thing in the same words can be undone too, and only by its own notice.
#[test]
fn undo_follows_a_repeated_order() {
    let mut s = load("lists-long");
    let snap = call(&mut s, json!({ "m": "snapshot" }));
    let mut seen: Vec<(String, Value)> = Vec::new();
    let mut twins = None;
    for d in snap["decisions"].as_array().unwrap() {
        if d["kind"] != "unit" {
            continue;
        }
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": d["id"] }));
        let name = snap["selected"]["name"].as_str().unwrap().to_string();
        if let Some((_, first)) = seen.iter().find(|(n, _)| *n == name) {
            twins = Some((first.clone(), d["id"].clone()));
            break;
        }
        seen.push((name, d["id"].clone()));
    }
    let (one, two) = twins.expect("two units of a kind wait");
    let mut skip = |unit: &Value| {
        let snap = call(&mut s, json!({ "m": "select_unit", "unit": unit }));
        call(&mut s, press(&snap, "skip"))
    };
    let after_one = skip(&one);
    let first = after_one["turn_list"]["undo"].clone();
    let second = skip(&two)["turn_list"]["undo"].clone();
    assert_eq!(second["text"], first["text"]);
    assert_ne!(second["id"], first["id"]);
    let snap = call(&mut s, json!({ "m": "undo", "id": first["id"] }));
    assert_eq!(snap["turn_list"]["undo"], second, "another notice's Undo");
    let snap = call(&mut s, json!({ "m": "undo", "id": second["id"] }));
    assert_eq!(snap["orders"], after_one["orders"]);
}

/// The pages the screenshot tour opens (mobile/ios/screens/TopBarPages.swift): a city first, and research first once its
/// queue is emptied.
#[test]
fn the_tour_s_saves_reach_a_city_and_research() {
    for (save, kind) in [
        ("p892-sea-rect-t141", "city"),
        ("p892-blue-rects-t117", "research"),
    ] {
        let mut s = load(save);
        choose_promotions(|request| call(&mut s, request));
        let snap = call(&mut s, json!({ "m": "next_decision" }));
        let mut snap = call(&mut s, press(&snap, "skip"));
        if kind == "research" {
            snap = call(&mut s, json!({ "m": "set_research_queue", "techs": [] }));
        }
        assert_eq!(snap["decisions"][0]["kind"], kind, "{save}");
        let snap = call(&mut s, json!({ "m": "open_this_turn" }));
        assert!(!list(&snap, "needs").is_empty());
    }
}
