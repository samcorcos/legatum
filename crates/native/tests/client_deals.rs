//! The deal table, the coalition's call and the Score ledger played only through the native screens' session
//! requests, the way the SwiftUI pages do (`crates/native/src/deal.rs`, `NativeDeals.swift`).

#[path = "support/trade.rs"]
mod trade;

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

fn call(session: &mut ClientSession, request: Value) -> Value {
    let snapshot = session
        .call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::to_value(snapshot).unwrap()
}

const ALLIANCE_LOOP: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");

/// The save with deals on (the app turns them on for new games; this playtest predates them).
fn with_deals(save: &str) -> ClientSession {
    let mut envelope: Value = serde_json::from_str(save).unwrap();
    let mut game: Value = serde_json::from_str(envelope["game"].as_str().unwrap()).unwrap();
    game["setup"]["deals"] = json!(true);
    trade::connect(&mut game, INDIA);
    envelope["game"] = json!(game.to_string());
    ClientSession::load(&envelope.to_string()).expect("the save loads")
}

/// India (team 7) is met and at Peace; Switzerland (team 6) has an Alliance offer waiting for an answer.
const INDIA: u64 = 7;
const SWITZERLAND: u64 = 6;

fn orders_of(s: &Value, kind: &str) -> Vec<Value> {
    s["orders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["type"] == kind)
        .cloned()
        .collect()
}

#[test]
fn what_would_it_take_fills_their_price_and_the_offer_is_queued_with_a_trace() {
    let mut s = with_deals(ALLIANCE_LOOP);
    call(&mut s, json!({ "m": "open_empire", "team": INDIA }));
    let page = call(&mut s, json!({ "m": "snapshot" }));
    assert_eq!(page["empire"]["can_deal"], true);
    let d = call(&mut s, json!({ "m": "open_deal", "team": INDIA }));
    let deal = &d["deal"];
    assert_eq!(deal["name"], "the Indians");
    assert_eq!(deal["title"], "Deal with the Indians");
    assert_eq!(
        deal["you_give"]["factions"],
        json!(["Sparta"]),
        "your own portrait"
    );
    assert_eq!(deal["they_give"]["factions"], json!(["India"]), "theirs");
    let on: Vec<&Value> = deal["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| k["on"] == true)
        .collect();
    assert_eq!(on[0]["kind"], "OpenBorders");
    assert!(
        deal["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|k| k["kind"] != "Peace"),
        "Peace is a chip only at War"
    );
    assert_eq!(deal["verdict"]["strong"], "The Indians want more.");
    // They want more: What would it take? is the filled button, Offer deal quiet beside it.
    assert_eq!(deal["ask"], true);
    assert_eq!(deal["offer_filled"], false);
    assert!(
        deal["when"]
            .as_str()
            .unwrap()
            .starts_with("If accepted, can start on turn "),
        "{}",
        deal["when"]
    );
    assert_eq!(deal["use_price"], false, "they want more, not less");

    let d = call(&mut s, json!({ "m": "deal_take_it" }));
    assert_eq!(d["deal"]["verdict"]["tone"], "yes", "{}", d["deal"]);
    assert_eq!(d["deal"]["ask"], false, "not shown once they would accept");
    assert_eq!(d["deal"]["offer_filled"], true);
    assert_eq!(d["deal"]["use_price"], false, "their price is on the table");
    let price = d["deal"]["you_give"]["terms"][0]["value"].as_i64().unwrap();
    assert!(price > 0);
    // More than they ask: a quiet Use their price takes it back down.
    let d = call(
        &mut s,
        json!({ "m": "deal_term", "key": "gold", "mine": true, "amount": price + 5 }),
    );
    assert_eq!(d["deal"]["use_price"], true, "{}", d["deal"]);
    assert_eq!(d["deal"]["offer_filled"], true, "Offer deal stays filled");
    let d = call(&mut s, json!({ "m": "deal_take_it" }));
    assert_eq!(d["deal"]["you_give"]["terms"][0]["value"], price);
    assert_eq!(d["deal"]["use_price"], false);
    // The forecast sits under its term.
    assert!(
        d["deal"]["you_give"]["terms"][0]["forecast"]["text"]
            .as_str()
            .unwrap()
            .starts_with("You pay")
    );

    let s2 = call(&mut s, json!({ "m": "offer_deal" }));
    assert!(s2["notice"].is_null(), "{}", s2["notice"]);
    assert!(s2["deal"].is_null(), "back to India's page");
    assert_eq!(s2["empire"]["team"], INDIA);
    let offers = orders_of(&s2, "ProposeTreaty");
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0]["kind"], "OpenBorders");
    assert_eq!(offers[0]["gold"], price);
    // The trace stays: India's offer row, and India's row on the race page, each in the present tense.
    let row = s2["empire"]["offers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "OpenBorders")
        .unwrap()
        .clone();
    assert_eq!(row["state"], "queued");
    let r = call(&mut s, json!({ "m": "open_rivals" }));
    let india = r["rivals"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["team"] == INDIA)
        .unwrap()
        .clone();
    assert_eq!(india["queued"], "Offering Open Borders");
    let r = call(&mut s, json!({ "m": "cancel_diplomacy", "team": INDIA }));
    assert!(orders_of(&r, "ProposeTreaty").is_empty());
}

#[test]
fn a_trade_of_gold_a_turn_is_priced_checked_and_queued() {
    let mut s = with_deals(ALLIANCE_LOOP);
    let d = call(
        &mut s,
        json!({ "m": "open_deal", "team": INDIA, "kind": "Trade" }),
    );
    assert_eq!(
        d["deal"]["verdict"]["text"],
        "Add Gold, Food or a strategic resource to see their price."
    );
    // Nothing on the table: Offer deal says why, and nothing is queued.
    let d = call(&mut s, json!({ "m": "offer_deal" }));
    assert_eq!(
        d["notice"],
        "Add Gold, Food or a strategic resource to propose a Trade deal."
    );
    assert!(orders_of(&d, "ProposeTreaty").is_empty());
    // More Gold a turn than you can spare: the forecast says so, and the offer is refused with it.
    let d = call(
        &mut s,
        json!({ "m": "deal_term", "key": "gpt", "mine": true, "amount": 999 }),
    );
    let f = d["deal"]["errors"][0].clone();
    assert!(f.is_string(), "{}", d["deal"]);
    assert_eq!(d["deal"]["offer_enabled"], false);
    assert_eq!(d["deal"]["offer_why"], f);
    let d = call(&mut s, json!({ "m": "offer_deal" }));
    assert_eq!(d["notice"], f);
    // They give Gold a turn instead.
    call(
        &mut s,
        json!({ "m": "deal_term", "key": "gpt", "mine": true, "amount": 0 }),
    );
    let d = call(
        &mut s,
        json!({ "m": "deal_term", "key": "gpt", "mine": false, "amount": 5 }),
    );
    let theirs = &d["deal"]["they_give"]["terms"][0];
    assert_eq!(theirs["key"], "gpt");
    assert_eq!(theirs["value"], 5);
    assert_eq!(
        theirs["forecast"]["text"],
        "They pay you 5 Gold a turn for 30 turns (150 total)."
    );
    assert!(d["deal"]["verdict"].is_object(), "{}", d["deal"]);
    let d = call(&mut s, json!({ "m": "offer_deal" }));
    assert!(d["notice"].is_null(), "{}", d["notice"]);
    let offers = orders_of(&d, "ProposeTreaty");
    assert_eq!(offers[0]["kind"], "Trade");
    assert_eq!(offers[0]["gold_per_turn"], -5);
    let queued = &d["empire"]["deal_queued"];
    assert_eq!(queued["text"], "Offering Trade");
    assert_eq!(queued["detail"], "They give 5 Gold a turn");
    assert_eq!(
        queued["spoken"],
        "Offering Trade: they give 5 Gold a turn for 30 turns"
    );
    // Closing the table without offering leaves the plan alone.
    call(&mut s, json!({ "m": "open_deal", "team": INDIA }));
    let d = call(&mut s, json!({ "m": "close_deal" }));
    assert!(d["deal"].is_null());
    assert_eq!(d["empire"]["team"], INDIA);
    assert_eq!(orders_of(&d, "ProposeTreaty").len(), 1);
    // With terms on both sides, the trace says who gives what.
    call(
        &mut s,
        json!({ "m": "open_deal", "team": INDIA, "kind": "Trade", "gold": 10 }),
    );
    call(
        &mut s,
        json!({ "m": "deal_term", "key": "gpt", "mine": false, "amount": 5 }),
    );
    let d = call(&mut s, json!({ "m": "offer_deal" }));
    assert!(d["notice"].is_null(), "{}", d["notice"]);
    assert_eq!(
        d["empire"]["deal_queued"]["detail"],
        "You give 10 Gold; they give 5 Gold a turn"
    );
}

#[test]
fn an_empire_with_an_offer_waiting_says_to_answer_it_first() {
    let mut s = with_deals(ALLIANCE_LOOP);
    let d = call(&mut s, json!({ "m": "open_deal", "team": SWITZERLAND }));
    let deal = &d["deal"];
    assert!(
        deal["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|k| k["enabled"] == false)
    );
    assert_eq!(
        deal["why"][0],
        "Open Borders, Alliance, Trade: Answer Switzerland\u{2019}s Alliance offer first."
    );
    let d = call(&mut s, json!({ "m": "offer_deal" }));
    assert!(d["notice"].is_string());
    assert!(orders_of(&d, "ProposeTreaty").is_empty());
}

#[test]
fn the_score_ledger_opens_from_the_race_yours_first() {
    let mut s = with_deals(ALLIANCE_LOOP);
    let r = call(&mut s, json!({ "m": "open_rivals" }));
    assert_eq!(r["rivals"]["ledger"], "Score ledger");
    assert!(
        r["rivals"]["coalition"].is_null(),
        "nobody runs away at turn 20"
    );
    let l = call(&mut s, json!({ "m": "open_ledger" }));
    assert!(l["rivals"].is_null());
    assert_eq!(l["ledger"]["title"], "Score ledger");
    let pages = l["ledger"]["pages"].as_array().unwrap();
    assert_eq!(pages[0]["name"], "You");
    let kinds: Vec<&str> = pages[0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["work", "capital", "goal"]);
    let goal = pages[0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["kind"] == "goal")
        .unwrap();
    // The progress line says it isn't done.
    assert_eq!(goal["value"], "Honour the Veterans");
    assert_eq!(goal["progress"]["label"], "0 of 3 veterans retired");
    assert!(pages.iter().any(|p| p["name"] == "Switzerland"));
    let back = call(&mut s, json!({ "m": "open_rivals" }));
    assert!(back["ledger"].is_null() && back["rivals"].is_object());
}

#[test]
fn a_food_request_reaches_the_engine_and_appears_in_the_turn_summary() {
    let mut session = with_deals(ALLIANCE_LOOP);
    let draft = call(
        &mut session,
        json!({"m":"open_deal","team":INDIA,"kind":"Trade"}),
    );
    assert!(
        draft["deal"]["they_give"]["add"]
            .as_array()
            .unwrap()
            .iter()
            .any(|term| term["key"] == "food")
    );
    let edited = call(
        &mut session,
        json!({"m":"deal_term","key":"food","mine":false,"amount":2}),
    );
    assert_eq!(edited["deal"]["they_give"]["terms"][0]["value"], 2);
    assert_eq!(
        edited["deal"]["they_give"]["terms"][0]["forecast"]["tone"],
        "gain"
    );
    let queued = call(&mut session, json!({"m":"offer_deal"}));
    assert_eq!(orders_of(&queued, "ProposeTreaty")[0]["food_per_turn"], -2);
    assert_eq!(
        queued["empire"]["deal_queued"]["spoken"],
        "Offering Trade: they give 2 Food a turn for 30 turns"
    );
}
