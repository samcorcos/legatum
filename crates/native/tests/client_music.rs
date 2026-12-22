//! The music the native screens are told to play: the session snapshot's `music` through `music_call`, as
//! `NativeSound.swift` asks it, with the shipped manifest.

use legatum_native::call;
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

/// Sparta at Peace, turn 20 (`crates/native/tests/client_diplomacy.rs`); Switzerland is team 6.
const AT_PEACE: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");

/// What `NativeSound` holds: the manifest's music and what plays.
struct Player {
    tracks: Vec<Value>,
    playing: Value,
}

impl Player {
    fn choose(&mut self, music: &Value) -> String {
        let request = json!({ "tracks": self.tracks, "playing": self.playing, "choose": music, "random": 0.5 });
        let answer: Value = serde_json::from_str(&call(
            &json!({ "m": "music_call", "a": [request.to_string()] }).to_string(),
        ))
        .unwrap();
        self.playing = serde_json::from_str(answer["v"].as_str().expect("an answer")).unwrap();
        self.playing["track"].as_str().expect("a track").to_owned()
    }
}

#[test]
fn a_game_opens_on_its_peoples_track_and_war_music_starts_with_the_war() {
    let manifest: Vec<Value> =
        serde_json::from_str(include_str!("../../../app/public/audio/manifest.json")).unwrap();
    let mut player = Player {
        tracks: manifest
            .into_iter()
            .filter(|e| e.get("mood").is_some())
            .collect(),
        playing: Value::Null,
    };
    let title = player.choose(&json!({ "mood": "title", "era": 1 }));
    assert_eq!(title, "music/atlas.m4a");

    let mut session = ClientSession::load(AT_PEACE).expect("the save loads");
    let mut hear = |session: &mut ClientSession, request: Value| {
        let snapshot = json!(session.call(&request.to_string()).unwrap());
        assert_eq!(snapshot["music"]["people"], "Sparta");
        let track = player.choose(&snapshot["music"]);
        (snapshot["music"]["mood"].clone(), track)
    };
    // Nothing a player does in the turn changes the music, a War declared but not begun included.
    for request in [
        json!({ "m": "snapshot" }),
        json!({ "m": "next_unit" }),
        json!({ "m": "open_research" }),
        json!({ "m": "close_picker" }),
        json!({ "m": "declare_war", "team": 6 }),
    ] {
        let (mood, track) = hear(&mut session, request);
        assert_eq!(mood, "peace");
        assert_eq!(track, "music/only-300-stood.m4a");
    }
    let (mood, war) = hear(&mut session, json!({ "m": "end_turn" }));
    assert_eq!(mood, "war");
    assert_eq!(war, "music/taiko-1.m4a", "the middle of the three");
    let (_, next_turn) = hear(&mut session, json!({ "m": "end_turn" }));
    assert_eq!(next_turn, war, "the War goes on: so does its track");
}
