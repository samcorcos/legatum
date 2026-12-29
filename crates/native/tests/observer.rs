//! Watching a game on the native screens (`crates/native/src/observer.rs`), only through the C entry points the app
//! calls: the New game page's Watch gives a game with no human seat; playing it (with the AI planned ahead on another
//! thread) gives the game a direct engine plays; stepping back and forward shows the same turns again; the map shows
//! God view or one empire's own view; and the playback stops at the game's end.

use legatum_native::observer::{
    ObserverSession, legatum_observer_call, legatum_observer_free, legatum_observer_new,
};
use legatum_native::session::{CLIENT_OWNER, ClientSession};
use legatum_native::{call, legatum_engine_free};
use legatum_wasm::Game;
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};

fn take(text: *mut c_char) -> String {
    assert!(!text.is_null());
    // SAFETY: a valid NUL-terminated string from the engine, freed once.
    let out = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
    unsafe { legatum_engine_free(text) };
    out
}

fn engine(request: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&request.to_string())).unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    answer["v"].clone()
}

fn lobby(request: Value) -> Value {
    let text = engine(json!({ "m": "lobby_call", "a": [request.to_string()] }));
    serde_json::from_str(text.as_str().unwrap()).unwrap()
}

/// The New game page with the first empire set to Watch: its page and the GameSetup it starts.
fn watch_setup(seed: &str) -> (Value, String) {
    let page = lobby(json!({ "m": "new", "mode": "solo", "seed": seed, "level": "Normal" }));
    assert_eq!(page["watching"], false);
    let change = json!({ "m": "set_slot", "seat": 0, "patch": { "kind": "ai" } });
    let page = lobby(json!({ "m": "apply", "lobby": page["lobby"], "change": change }));
    let setup = engine(
        json!({ "m": "lobby_call", "a": [json!({ "m": "setup", "lobby": page["lobby"] }).to_string()] }),
    );
    (page, setup.as_str().unwrap().to_owned())
}

struct Watch(*mut ObserverSession);

impl Watch {
    fn new(setup: &str) -> Result<Watch, String> {
        let setup = CString::new(setup).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: a valid string and a writable error pointer.
        let made = unsafe { legatum_observer_new(setup.as_ptr(), &mut error) };
        if made.is_null() {
            return Err(take(error));
        }
        Ok(Watch(made))
    }

    fn call(&self, request: Value) -> Value {
        let text = CString::new(request.to_string()).unwrap();
        // SAFETY: a live session and a valid string.
        let answer: Value = serde_json::from_str(&take(unsafe {
            legatum_observer_call(self.0, text.as_ptr())
        }))
        .unwrap();
        assert_eq!(answer["ok"], true, "{request}: {answer}");
        answer["v"].clone()
    }

    fn session(&self) -> &ObserverSession {
        // SAFETY: the session lives until `drop`.
        unsafe { &*self.0 }
    }

    fn hash(&self) -> String {
        self.session().hash()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: from `legatum_observer_new`, freed once.
        unsafe { legatum_observer_free(self.0) };
    }
}

#[test]
fn watch_on_the_new_game_page_starts_a_game_with_no_seat() {
    let (page, setup) = watch_setup("2026");
    assert_eq!(page["watching"], true, "every seat is AI");
    let parsed: Value = serde_json::from_str(&setup).unwrap();
    assert!(
        parsed["players"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["is_human"] == false)
    );
    // The game screens need a seat; watching needs none.
    assert!(ClientSession::new(&setup).is_err());
    let watch = Watch::new(&setup).unwrap();
    let first = watch.call(json!({ "m": "snapshot" }));
    assert_eq!(first["playing"], false);
    assert_eq!(first["can_back"], false);
    assert_eq!(first["can_forward"], true);
    assert_eq!(first["speed"], "1×");
    assert_eq!(first["next_in_ms"], Value::Null, "paused: no clock");
    assert_eq!(first["perspective"]["name"], "God view");
    let rows = first["perspectives"].as_array().unwrap();
    assert_eq!(rows.len(), parsed["players"].as_array().unwrap().len() + 1);
    assert!(rows[1]["sub"].as_str().unwrap().ends_with("VP"));
    assert!(first["leaders"].as_array().unwrap().len() <= 4);
    // The map draws the session's view.
    assert_eq!(
        legatum_native::map::pick_game(CLIENT_OWNER).map(|(h, _)| h),
        first["map"].as_u64().map(|h| h as u32)
    );

    // A game with a human seat is played on the game screens, not watched.
    let human = lobby(json!({ "m": "new", "mode": "solo", "seed": "7", "level": "Normal" }));
    let human = engine(
        json!({ "m": "lobby_call", "a": [json!({ "m": "setup", "lobby": human["lobby"] }).to_string()] }),
    );
    assert!(Watch::new(human.as_str().unwrap()).is_err());
}

#[test]
fn playing_gives_the_engines_own_game_and_steps_back_and_forth_through_it() {
    let (_, setup) = watch_setup("4242");
    let watch = Watch::new(&setup).unwrap();
    let mut direct = Game::from_setup_json(&setup).unwrap();
    let mut hashes = vec![direct.hash()];
    assert_eq!(watch.hash(), hashes[0]);

    let playing = watch.call(json!({ "m": "play", "on": true }));
    assert_eq!(playing["playing"], true);
    assert_eq!(playing["next_in_ms"], 900, "a turn stays 900 ms at 1×");
    for turn in 1..=12 {
        // The AI planned ahead on another thread, as while the turn plays on screen.
        watch.session().wait_for_plan();
        let s = watch.call(json!({ "m": "step" }));
        direct.end_turn_json("{}").unwrap();
        hashes.push(direct.hash());
        assert_eq!(watch.hash(), hashes[turn], "turn {turn}");
        assert_eq!(s["playing"], true);
        assert!(s["next_in_ms"].as_u64().unwrap() >= 900);
    }

    // Back pauses and goes to the turns kept, one at a time.
    let back = watch.call(json!({ "m": "back" }));
    assert_eq!(back["playing"], false);
    assert_eq!(watch.hash(), hashes[11]);
    for _ in 0..4 {
        watch.call(json!({ "m": "back" }));
    }
    assert_eq!(watch.hash(), hashes[7]);
    // Forward shows the same turns again, then plays on from the newest as if never rewound.
    for turn in 8..=15 {
        watch.call(json!({ "m": "step" }));
        if turn > 12 {
            direct.end_turn_json("{}").unwrap();
            hashes.push(direct.hash());
        }
        assert_eq!(watch.hash(), hashes[turn], "turn {turn} again");
    }

    // Speeds step round; at 8× the turns snap with no fights to wait for.
    let mut s = watch.call(json!({ "m": "speed" }));
    assert_eq!(s["speed"], "2×");
    for _ in 0..2 {
        s = watch.call(json!({ "m": "speed" }));
    }
    assert_eq!(s["speed"], "8×");
    assert_eq!(s["next_speed"], "½×");
    s = watch.call(json!({ "m": "play", "on": true }));
    assert_eq!(s["next_in_ms"], 16);
    let s = watch.call(json!({ "m": "step" }));
    assert_eq!(s["next_in_ms"], 16, "no fights drawn at 8×");
}

#[test]
fn the_map_shows_everything_or_one_empires_own_view() {
    let (_, setup) = watch_setup("99");
    let watch = Watch::new(&setup).unwrap();
    for _ in 0..3 {
        watch.call(json!({ "m": "step" }));
    }
    let all = watch.session().view().clone();
    assert!(all.tiles.iter().all(|t| t.explored), "God view: no fog");
    let god_map = watch.call(json!({ "m": "snapshot" }))["map"].clone();

    let s = watch.call(json!({ "m": "perspective", "who": 2 }));
    assert_eq!(s["perspective"]["who"], 2);
    assert_eq!(s["perspective"]["on"], true);
    assert_ne!(
        s["map"], god_map,
        "a new view on the map, with no fights from another"
    );
    let seen = watch.session().view();
    assert_eq!(seen.me.0, 2);
    assert!(
        seen.tiles.iter().any(|t| !t.explored),
        "an empire sees its own fog"
    );
    assert_eq!(
        legatum_native::map::pick_game(CLIENT_OWNER),
        Some((s["map"].as_u64().unwrap() as u32, 2))
    );
    // Its turns go on in its own view; back to God view.
    watch.call(json!({ "m": "step" }));
    assert_eq!(watch.session().view().me.0, 2);
    let s = watch.call(json!({ "m": "perspective", "who": null }));
    assert_eq!(s["perspective"]["name"], "God view");
    assert!(watch.session().view().tiles.iter().all(|t| t.explored));
}

#[test]
fn the_playback_stops_at_the_games_end() {
    let (_, setup) = watch_setup("31");
    let mut parsed: Value = serde_json::from_str(&setup).unwrap();
    parsed["turn_limit"] = json!(4);
    let watch = Watch::new(&parsed.to_string()).unwrap();
    watch.call(json!({ "m": "play", "on": true }));
    let mut last = Value::Null;
    for _ in 0..10 {
        last = watch.call(json!({ "m": "step" }));
        if last["finished"] == true {
            break;
        }
    }
    assert_eq!(last["finished"], true);
    assert_eq!(last["playing"], false, "the playback stops by itself");
    assert_eq!(last["can_forward"], false);
    assert_eq!(last["next_in_ms"], Value::Null);
    let end = last["end_line"].as_str().unwrap();
    assert!(end.contains("on turn 4"), "{end}");
    let again = watch.call(json!({ "m": "play", "on": true }));
    assert_eq!(again["playing"], false);
    assert_eq!(again["notice"], "The game is over.");
    // Stepping back from the end still works, and forward comes back to it.
    watch.call(json!({ "m": "back" }));
    let s = watch.call(json!({ "m": "step" }));
    assert_eq!(s["finished"], true);
}

#[test]
fn watching_plays_turn_beats_on_step_and_hushes_at_timelapse_and_rewind() {
    let (_, setup) = watch_setup("31");
    let mut parsed: Value = serde_json::from_str(&setup).unwrap();
    parsed["turn_limit"] = json!(4);
    let watch = Watch::new(&parsed.to_string()).unwrap();

    // Non-step requests carry no turn beats.
    let initial = watch.call(json!({ "m": "snapshot" }));
    assert_eq!(initial["feel"], json!([]));
    assert_eq!(
        watch.call(json!({ "m": "play", "on": true }))["feel"],
        json!([])
    );
    assert_eq!(
        watch.call(json!({ "m": "play", "on": false }))["feel"],
        json!([])
    );

    // Stepping forward at 1× plays turnResolved (and any turn beats for the perspective), all with buzz=true.
    let step1 = watch.call(json!({ "m": "step" }));
    let beats1 = step1["feel"].as_array().unwrap();
    assert!(!beats1.is_empty(), "step 1 should emit turn beats");
    assert_eq!(beats1[0]["feel"], "turnResolved");
    assert_eq!(beats1[0]["sound"], "turnResolved");
    assert_eq!(beats1[0]["buzz"], true);
    assert!(beats1.len() <= 4);

    // Asking for a snapshot right after does not replay the step's beats.
    assert_eq!(watch.call(json!({ "m": "snapshot" }))["feel"], json!([]));

    // Stepping back is silent; stepping forward again replays the kept turn's beats.
    let back = watch.call(json!({ "m": "back" }));
    assert_eq!(back["feel"], json!([]));
    let replay = watch.call(json!({ "m": "step" }));
    assert_eq!(replay["feel"], step1["feel"]);

    // Switching perspective to a specific empire is silent, and stepping uses that empire's fog-filtered view.
    let switched = watch.call(json!({ "m": "perspective", "who": 1 }));
    assert_eq!(switched["feel"], json!([]));
    let empire_step = watch.call(json!({ "m": "step" }));
    let empire_beats = empire_step["feel"].as_array().unwrap();
    assert!(!empire_beats.is_empty());
    assert_eq!(empire_beats[0]["feel"], "turnResolved");

    // At 8× (timelapse), stepping emits no turn beats (matching fights and web observer mode).
    for _ in 0..3 {
        let s = watch.call(json!({ "m": "speed" }));
        assert_eq!(s["feel"], json!([]));
    }
    let fast = watch.call(json!({ "m": "step" }));
    assert_eq!(fast["speed"], "8×");
    assert_eq!(fast["feel"], json!([]));

    // Back to normal speed (½× -> 1×): stepping onto the final turn emits no turnResolved, and matches winner/draw.
    watch.call(json!({ "m": "speed" }));
    watch.call(json!({ "m": "speed" }));
    let mut ended = Value::Null;
    for _ in 0..10 {
        let s = watch.call(json!({ "m": "step" }));
        if s["finished"] == true {
            ended = s;
            break;
        }
    }
    assert_eq!(ended["finished"], true);
    let end_beats = ended["feel"].as_array().unwrap();
    assert!(
        end_beats.iter().all(|b| b["feel"] != "turnResolved"),
        "finished turn should not play turnResolved: {end_beats:?}"
    );
    match watch.session().view().winner {
        Some(winner) => {
            let expected = if winner == watch.session().view().team {
                "victory"
            } else {
                "defeat"
            };
            assert!(
                end_beats.iter().any(|b| b["feel"] == expected),
                "finished turn with winner should play {expected}: {end_beats:?}"
            );
        }
        None => {
            assert!(
                end_beats
                    .iter()
                    .all(|b| b["feel"] != "victory" && b["feel"] != "defeat"),
                "draw turn should not play victory or defeat: {end_beats:?}"
            );
        }
    }

    // Stepping again once already at the end emits nothing.
    let past_end = watch.call(json!({ "m": "step" }));
    assert_eq!(past_end["feel"], json!([]));

    // Rewinding from the final turn keeps the displayed (turn, map) unchanged while clearing `finished` and `feel`.
    let rewound = watch.call(json!({ "m": "back" }));
    assert_eq!(rewound["turn"], ended["turn"]);
    assert_eq!(rewound["map"], ended["map"]);
    assert_eq!(rewound["finished"], false);
    assert_eq!(rewound["feel"], json!([]));

    // Rewind one more turn so the next step resolves a normal turn, even in a silent draw.
    watch.call(json!({ "m": "back" }));
    // Switching 4× -> 8× after a step keeps (turn, map, finished) unchanged while entering timelapse with empty `feel`.
    let mut at_4x = watch.call(json!({ "m": "snapshot" }));
    while at_4x["speed"] != "4×" {
        at_4x = watch.call(json!({ "m": "speed" }));
    }
    let stepped_4x = watch.call(json!({ "m": "step" }));
    assert_eq!(stepped_4x["speed"], "4×");
    assert_eq!(stepped_4x["finished"], false);
    assert!(!stepped_4x["feel"].as_array().unwrap().is_empty());
    let to_8x = watch.call(json!({ "m": "speed" }));
    assert_eq!(to_8x["turn"], stepped_4x["turn"]);
    assert_eq!(to_8x["map"], stepped_4x["map"]);
    assert_eq!(to_8x["finished"], stepped_4x["finished"]);
    assert_eq!(to_8x["speed"], "8×");
    assert_eq!(to_8x["feel"], json!([]));
}
