//! A first-time player who does only what the advisor says, through the native session's requests: every card's
//! step is a control the screens have or a tile on the map (the map's ring is on that tile), every build and
//! research it names is a row of the open picker, and following it plays turn after turn to End turn. Routine steps
//! go quiet once practised, and the advisor's memory comes back through the snapshot for the phone to keep.

use legatum_core::{Faction, Hex};
use legatum_native::session::{ClientSession, solo_setup};
use serde_json::{Value, json};

mod press;
use press::press;
use std::time::Instant;

fn call(s: &mut ClientSession, request: Value) -> Value {
    serde_json::to_value(s.call(&request.to_string()).unwrap()).unwrap()
}

fn hex(v: &Value) -> Hex {
    serde_json::from_value(v.clone()).unwrap()
}

/// Do what the card's current step says.
fn follow(s: &mut ClientSession, snap: &Value) {
    let card = &snap["advisor"];
    let step = &card["steps"][card["current"].as_u64().unwrap() as usize];
    let target = &step["target"];
    match (target["kind"].as_str(), target["name"].as_str()) {
        (Some("tile"), _) => {
            let at = hex(&target["hex"]);
            // The map's overlay rings the same tile.
            let (_, marks) = legatum_native::session::marks(s.handle()).expect("marks");
            assert_eq!(marks.advisor, Some(at), "{card}");
            // "Tap Bern twice.", "Tap twice on ...", "Tap Bern 3 times.": as many taps as the step counts.
            let words: Vec<&str> = step["instruction"].as_str().unwrap().split(' ').collect();
            let taps = match words.as_slice() {
                [.., "twice."] | ["Tap", "twice", ..] => 2,
                [.., n, "more", "times."] | [.., n, "times."] => n.parse().unwrap(),
                _ => 1,
            };
            for _ in 0..taps {
                call(s, json!({"m": "tap", "hex": at}));
            }
        }
        (Some("control"), Some("turn")) => {
            if card["id"] == "endTurn" {
                call(s, json!({"m": "end_turn"}));
            } else {
                call(s, json!({"m": "next_decision"}));
            }
        }
        (Some("control"), Some("research")) => {
            call(s, json!({"m": "open_research"}));
        }
        (Some("control"), Some("changeProduction")) => {
            let city = snap["city_page"]["id"].clone();
            assert!(!city.is_null(), "the city page is open: {card}");
            call(s, json!({"m": "open_production", "city": city}));
        }
        (Some("control"), Some("tech")) => {
            // The ring is on that technology's card.
            assert_eq!(snap["research_page"]["advised"], target["value"], "{card}");
            call(s, json!({"m": "open_tech", "tech": target["value"]}));
        }
        (Some("control"), Some("startResearch")) => {
            let open = &snap["research_page"]["open"];
            assert_eq!(open["can_research"], true, "{card}");
            let after = call(s, json!({"m": "research", "tech": open["tech"]}));
            assert_eq!(after["advisor"], Value::Null, "the page is settled: {card}");
            call(s, json!({"m": "close_picker"}));
        }
        (Some("control"), Some("build")) => {
            // The ring is on the open picker's row for that item.
            let row = card["row"].as_u64().expect("the ringed row") as usize;
            let item = &snap["production_page"]["rows"][row]["item"];
            assert_eq!(item, &target["value"], "{card}");
            call(s, json!({"m": "open_build", "item": item}));
        }
        (Some("control"), Some("startBuild")) => {
            let page = &snap["production_page"];
            assert_eq!(page["open"]["build"], "Build", "{card}");
            let item = &page["open"]["item"];
            call(s, json!({"m": "build", "city": page["city"], "item": item}));
        }
        (
            Some("control"),
            Some(key @ ("found" | "sleep" | "skip" | "explore" | "heal" | "upgrade" | "aim")),
        ) => {
            // The step names the orb as the selected unit's tray shows it ("Tap Fortify.", or "Tap More, then
            // Explore." when the tray has no room for it).
            let selected = &snap["selected"];
            let find = |list: &str| {
                selected[list]
                    .as_array()
                    .and_then(|a| a.iter().find(|o| o["key"] == key).cloned())
            };
            let instruction = step["instruction"].as_str().unwrap();
            let said = match (find("actions"), find("more")) {
                (Some(orb), _) => format!("Tap {}.", orb["label"].as_str().unwrap()),
                (None, Some(orb)) => format!("Tap More, then {}.", orb["label"].as_str().unwrap()),
                _ => panic!("no {key} orb on the tray: {card} {selected}"),
            };
            assert!(
                instruction.starts_with(&said[..said.len() - 1]),
                "{instruction} / {said}"
            );
            let snap = call(s, json!({"m": "snapshot"}));
            call(s, press(&snap, key));
        }
        (Some("control"), Some("confirm")) => {
            let snap = call(s, json!({"m": "snapshot"}));
            call(s, press(&snap, "confirm"));
        }
        (Some("control"), Some("thisTurn")) => {
            // Tap the turn number, then Turn report; then put the report away.
            let list = call(s, json!({"m": "open_this_turn"}));
            assert!(list["turn_list"]["page"].is_object(), "{list}");
            call(s, json!({"m": "open_report"}));
            call(s, json!({"m": "close_page"}));
        }
        (None, None) if card["acknowledge"] == true => {
            call(s, json!({"m": "advisor_seen", "id": card["id"]}));
        }
        other => panic!("a step the screens cannot follow: {other:?} {card}"),
    }
}

#[test]
fn a_new_player_follows_the_advisor_for_twelve_turns() {
    let setup = solo_setup(11, Faction::Switzerland);
    let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "advisor_memory", "memory": {}}));
    let mut slowest = 0.0f64;
    let mut ids: Vec<String> = Vec::new();
    // Units the advisor left to the player, their moves practised.
    let mut quiet = 0;
    while s.call(r#"{"m":"snapshot"}"#).unwrap().turn <= 12 {
        let start = Instant::now();
        s.wait_for_advice();
        slowest = slowest.max(start.elapsed().as_secs_f64());
        let mut steps = 0;
        let turn = s.call(r#"{"m":"snapshot"}"#).unwrap().turn;
        loop {
            let snap = call(&mut s, json!({"m": "snapshot"}));
            if snap["turn"].as_u64() != Some(turn as u64) {
                break;
            }
            // Nothing answers a tap under a game moment: it is put away first.
            if !snap["moment"].is_null() {
                call(&mut s, json!({"m": "dismiss_moment"}));
                continue;
            }
            assert_eq!(snap["advisor_pending"], false);
            let card = snap["advisor"].clone();
            if card.is_null() && !snap["city_page"].is_null() {
                // A city's page covers the rest: put it away to go on.
                call(&mut s, json!({"m": "close_page"}));
                continue;
            }
            if card.is_null() {
                // Quiet: what is left is a routine the player has practised (a unit to move), or nothing.
                let first = &snap["decisions"][0];
                match first["kind"].as_str() {
                    None => {
                        call(&mut s, json!({"m": "end_turn"}));
                        break;
                    }
                    Some("unit") => {
                        quiet += 1;
                        let snap = call(&mut s, json!({"m": "select_unit", "unit": first["id"]}));
                        call(&mut s, press(&snap, "skip"));
                    }
                    Some(kind) => panic!("a {kind} decision left with no advice"),
                }
                continue;
            }
            // The tip is one line: its current step in at most 8 words.
            let line = card["steps"][card["current"].as_u64().unwrap() as usize]["instruction"]
                .as_str()
                .unwrap();
            assert!(line.split(' ').count() <= 8, "longer than 8 words: {line}");
            let id = card["id"].as_str().unwrap().to_owned();
            if !ids.contains(&id) {
                ids.push(id.clone());
            }
            // A step with no single answer (a Settler's city site, a build the plan had none for): decide
            // something plain and go on.
            let step = &card["steps"][card["current"].as_u64().unwrap() as usize];
            if step["target"].is_null() && card["acknowledge"] != true {
                if let Some(unit) = id.strip_prefix("unit:") {
                    let unit: u64 = unit.parse().unwrap();
                    let snap = call(&mut s, json!({"m": "select_unit", "unit": unit}));
                    call(&mut s, press(&snap, "skip"));
                } else if let Some(city) = id.strip_prefix("city:") {
                    let city: u64 = city.parse().unwrap();
                    let open = call(&mut s, json!({"m": "open_production", "city": city}));
                    let item = open["production_page"]["rows"][0]["item"].clone();
                    call(&mut s, json!({"m": "build", "city": city, "item": item}));
                } else {
                    let open = call(&mut s, json!({"m": "open_research"}));
                    let techs = open["research_page"]["eras"].as_array().unwrap().iter();
                    let tech = techs
                        .flat_map(|e| e["techs"].as_array().unwrap())
                        .find(|t| t["state"] == "open")
                        .unwrap()["tech"]
                        .clone();
                    call(&mut s, json!({"m": "research", "tech": tech}));
                    call(&mut s, json!({"m": "close_picker"}));
                }
            } else {
                follow(&mut s, &snap);
            }
            steps += 1;
            assert!(
                steps < 200,
                "the advisor goes round in circles on turn {turn}: {card}"
            );
        }
    }
    eprintln!(
        "advisor plan: slowest wait {:.0} ms; cards: {ids:?}; left to the player: {quiet}",
        slowest * 1000.0
    );
    assert!(quiet > 0, "practised moves go quiet");
    // It taught the lessons and the turn's decisions.
    for id in ["report", "howToWin", "research", "endTurn"] {
        assert!(ids.iter().any(|i| i == id), "never showed {id}: {ids:?}");
    }
    assert!(ids.iter().any(|i| i.starts_with("city:")), "{ids:?}");
    assert!(ids.iter().any(|i| i.starts_with("unit:")), "{ids:?}");
    // Its memory comes back for the phone to keep: the lessons seen and the routines practised.
    let snap = call(&mut s, json!({"m": "snapshot"}));
    let memory = &snap["advisor_memory"];
    assert_eq!(memory["enabled"], true);
    assert!(
        memory["seen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "report")
    );
    assert_eq!(memory["practice"]["endTurn"], 3);
}

#[test]
fn the_advisor_can_be_turned_off_and_remembers_across_games() {
    let setup = serde_json::to_string(&solo_setup(5, Faction::Mongols)).unwrap();
    let mut s = ClientSession::new(&setup).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    s.wait_for_advice();
    let snap = call(&mut s, json!({"m": "snapshot"}));
    assert!(!snap["advisor"].is_null());
    let snap = call(&mut s, json!({"m": "advisor_on", "on": false}));
    assert!(snap["advisor"].is_null());
    let (_, marks) = legatum_native::session::marks(s.handle()).unwrap();
    assert_eq!(marks.advisor, None);
    // A new game with the kept memory: still off; Not now leaves a suggestion for the turn.
    let memory = snap["advisor_memory"].clone();
    let mut s = ClientSession::new(&setup).unwrap();
    let snap = call(&mut s, json!({"m": "advisor_memory", "memory": memory}));
    assert!(snap["advisor"].is_null());
    let snap = call(&mut s, json!({"m": "advisor_on", "on": true}));
    // Its plan is being worked out, or (a fast machine) already done.
    assert!(
        snap["advisor_pending"] == true || !snap["advisor"].is_null(),
        "{snap}"
    );
    s.wait_for_advice();
    let first = call(&mut s, json!({"m": "snapshot"}))["advisor"]["id"].clone();
    let snap = call(&mut s, json!({"m": "advisor_skip", "id": first}));
    assert_ne!(snap["advisor"]["id"], first);
}

#[test]
fn the_advisors_poll_keeps_a_refusal_on_screen() {
    let setup = serde_json::to_string(&solo_setup(5, Faction::Mongols)).unwrap();
    let mut s = ClientSession::new(&setup).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    // Turn 1 has no report: the session refuses and says why.
    let snap = call(&mut s, json!({"m": "open_report"}));
    let notice = snap["notice"].clone();
    assert!(notice.is_string(), "{snap}");
    // The phone polls while the advisor's plan is worked out: the refusal stays.
    let snap = call(&mut s, json!({"m": "snapshot"}));
    assert_eq!(snap["notice"], notice);
    s.wait_for_advice();
    let snap = call(&mut s, json!({"m": "snapshot"}));
    assert_eq!(snap["notice"], notice);
    // The player's next action clears it.
    let snap = call(&mut s, json!({"m": "advisor_seen", "id": "nothing"}));
    assert!(snap["notice"].is_null());
}

#[test]
fn settings_turn_the_advisor_off_and_show_every_step_again() {
    // Settings writes the kept memory itself (`NativeSettings.swift`), on a fresh phone just {"enabled": false}:
    // the next game starts with the advisor off.
    let setup = serde_json::to_string(&solo_setup(5, Faction::Mongols)).unwrap();
    let mut s = ClientSession::new(&setup).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    let snap = call(
        &mut s,
        json!({"m": "advisor_memory", "memory": {"enabled": false}}),
    );
    assert!(snap["advisor"].is_null());
    assert_eq!(snap["advisor_memory"]["enabled"], false);
    // In an open game the switch sends advisor_on, and Show every step again sends advisor_reset.
    let mut memory = snap["advisor_memory"].clone();
    memory["enabled"] = json!(true);
    memory["practice"] = json!({"endTurn": 3, "move": 3});
    call(&mut s, json!({"m": "advisor_memory", "memory": memory}));
    let snap = call(&mut s, json!({"m": "advisor_reset"}));
    assert_eq!(snap["advisor_memory"]["practice"], json!({}));
    assert_eq!(snap["advisor_memory"]["enabled"], true);
    let snap = call(&mut s, json!({"m": "advisor_on", "on": false}));
    assert!(snap["advisor"].is_null());
    // What the session keeps after Settings' change carries into a new game.
    let memory = snap["advisor_memory"].clone();
    let mut s = ClientSession::new(&setup).unwrap();
    let snap = call(&mut s, json!({"m": "advisor_memory", "memory": memory}));
    assert!(snap["advisor"].is_null());
    assert_eq!(snap["advisor_memory"]["enabled"], false);
}

#[test]
fn opening_a_look_hides_both_the_tip_and_the_maps_advisor_ring_and_closing_restores_them() {
    let setup = serde_json::to_string(&solo_setup(11, Faction::Switzerland)).unwrap();
    let mut s = ClientSession::new(&setup).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    call(&mut s, json!({"m": "advisor_memory", "memory": {}}));
    s.wait_for_advice();
    // Advance until the advisor points at a map tile (e.g. moving a unit or selecting a unit/city).
    let mut tile_hex: Option<Hex> = None;
    for _ in 0..30 {
        let snap = call(&mut s, json!({"m": "snapshot"}));
        let card = &snap["advisor"];
        if card.is_null() {
            break;
        }
        let step = &card["steps"][card["current"].as_u64().unwrap() as usize];
        if step["target"]["kind"] == "tile" {
            tile_hex = Some(hex(&step["target"]["hex"]));
            break;
        }
        follow(&mut s, &snap);
    }
    let at = tile_hex.expect("expected a tile-targeted advisor step on turn 1");
    let (_, marks_before) = legatum_native::session::marks(s.handle()).unwrap();
    assert_eq!(marks_before.advisor, Some(at), "ring shown before look");

    // Long-press a tile to open a look card: both the tip and the map's advisor ring hide together.
    let looked = call(&mut s, json!({"m": "look", "hex": at}));
    assert!(looked["look"]["tile"].is_object(), "{looked}");
    assert!(
        looked["advisor"].is_null(),
        "tip hidden while look is open: {looked}"
    );
    let (_, marks_during) = legatum_native::session::marks(s.handle()).unwrap();
    assert_eq!(
        marks_during.advisor, None,
        "map advisor ring hidden while look is open"
    );

    // Closing the look restores both the tip and the map's advisor ring cleanly.
    let closed = call(&mut s, json!({"m": "close_look"}));
    assert!(closed["look"]["tile"].is_null(), "{closed}");
    assert!(
        !closed["advisor"].is_null(),
        "tip restored after look closes: {closed}"
    );
    let (_, marks_after) = legatum_native::session::marks(s.handle()).unwrap();
    assert_eq!(
        marks_after.advisor,
        Some(at),
        "map advisor ring restored after look closes"
    );
}
