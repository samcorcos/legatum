//! Your team played only through the native screens' session requests, the way the SwiftUI pages do
//! (`crates/native/src/team.rs`, `NativeTeam.swift`): Gold given to a teammate from the Rivals page's Your team, with
//! its row in the queued strip and its ×.

use legatum_core::{Faction, TeamId};
use legatum_native::session::{ClientSession, solo_setup};
use serde_json::{Value, json};

fn call(session: &mut ClientSession, request: Value) -> Value {
    let snapshot = session
        .call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::to_value(snapshot).unwrap()
}

fn session(setup: legatum_core::GameSetup) -> ClientSession {
    let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
    s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    s
}

/// You and an AI teammate (Egypt), against four AI empires.
fn team_setup() -> legatum_core::GameSetup {
    let mut setup = solo_setup(11, Faction::Rome);
    setup.players[1].faction = Faction::Egypt;
    setup.players[1].team = TeamId(0);
    setup
}

fn gifts(s: &Value) -> Vec<Value> {
    s["orders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["type"] == "GiveGold")
        .cloned()
        .collect()
}

#[test]
fn gold_goes_to_a_teammate_from_your_team_and_comes_back_with_its_x() {
    let mut s = session(team_setup());
    let page = call(&mut s, json!({ "m": "open_rivals" }));
    let team = page["rivals"]["team"].as_array().unwrap();
    assert_eq!(team.len(), 1, "your one teammate: {team:?}");
    assert_eq!(team[0]["name"], "Egypt");
    assert_eq!(team[0]["faction"], "Egypt");
    assert!(team[0]["queued"].is_null());
    let mate = team[0]["player"].as_u64().unwrap();

    // Their page: who they are and what you can give.
    let p = call(&mut s, json!({ "m": "open_teammate", "player": mate }));
    let tm = &p["team"]["teammate"];
    assert_eq!(tm["name"], "Egypt", "{tm}");
    assert_eq!(
        tm["rule"],
        "It arrives next turn, after this turn’s purchases."
    );
    let free = tm["free"].as_i64().unwrap();
    assert_eq!(free, p["gold"].as_i64().unwrap(), "nothing promised yet");
    assert!(free > 0, "a new game starts with Gold");
    assert!(
        p["rivals"].is_null(),
        "the teammate's page replaces the race"
    );

    // More than you have is refused with the reason; nothing is queued.
    let refused = call(
        &mut s,
        json!({ "m": "give_gold_to", "to": mate, "amount": free + 1 }),
    );
    assert_eq!(refused["notice"], "You don't have that much Gold to give.");
    assert!(gifts(&refused).is_empty());

    let given = call(
        &mut s,
        json!({ "m": "give_gold_to", "to": mate, "amount": 5 }),
    );
    assert!(given["notice"].is_null(), "{}", given["notice"]);
    assert_eq!(
        gifts(&given),
        vec![json!({ "type": "GiveGold", "to": mate, "amount": 5 })]
    );
    let tm = &given["team"]["teammate"];
    assert_eq!(tm["queued"], 5);
    assert_eq!(tm["free"].as_i64().unwrap(), free - 5);
    assert_eq!(tm["queued_line"], "Giving 5 Gold to Egypt.");

    // Its row in This turn names them and takes it back.
    let list = call(&mut s, json!({ "m": "open_this_turn" }));
    let strip = list["turn_list"]["page"]["orders"].as_array().unwrap();
    let row = strip
        .iter()
        .find(|r| r["title"] == "Giving 5 Gold to Egypt")
        .unwrap_or_else(|| panic!("a strip row: {strip:?}"));
    assert_eq!(row["line"], "\u{2212}5 Gold");
    assert_eq!(row["open"], json!({ "m": "open_teammate", "player": mate }));
    assert_eq!(row["cancel_label"], "Cancel the gift to Egypt");
    assert_eq!(
        given["team"]["teammate"]["cancel_label"],
        "Cancel: Giving 5 Gold to Egypt"
    );

    // Back on the race, the teammate's row keeps the trace.
    let race = call(&mut s, json!({ "m": "open_rivals" }));
    assert_eq!(race["rivals"]["team"][0]["queued"], "Giving 5 Gold");
    assert_eq!(
        race["rivals"]["team"][0]["cancel_label"],
        "Cancel: Giving 5 Gold to Egypt"
    );

    let cancelled = call(&mut s, row["cancel"].clone());
    assert!(gifts(&cancelled).is_empty());
    // Given again and the turn ended: the Gold reaches them.
    call(
        &mut s,
        json!({ "m": "give_gold_to", "to": mate, "amount": 5 }),
    );
    let next = call(&mut s, json!({ "m": "end_turn" }));
    assert!(gifts(&next).is_empty(), "a new turn's plan");
    let events = next["last_turn"]["events"].as_array().unwrap();
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "GoldGiven" && e["to"] == mate),
        "the gift arrived: {events:?}"
    );
}

#[test]
fn a_rival_is_not_a_teammate_and_a_solo_game_has_no_team() {
    let mut s = session(solo_setup(11, Faction::Rome));
    let page = call(&mut s, json!({ "m": "open_rivals" }));
    assert_eq!(
        page["rivals"]["team"],
        json!([]),
        "no teammates in a solo game"
    );
    let p = call(&mut s, json!({ "m": "open_teammate", "player": 1 }));
    assert_eq!(p["notice"], "They are not on your team.");
    assert!(p["team"]["teammate"].is_null());
    let p = call(&mut s, json!({ "m": "give_gold_to", "to": 1, "amount": 5 }));
    assert_eq!(p["notice"], "You can't give Gold to them now.");
    assert!(gifts(&p).is_empty());
}
