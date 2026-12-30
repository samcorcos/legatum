//! Re-encode the game state embedded in scenario files after an intentional rules or state-format
//! change (a state field added or removed changes `GameState::hash`, which the scenario loader
//! checks). The state is loaded without the hash check and written back with its new hash;
//! baselines are left alone (re-record them with `legatum-sim scenario --fixture <file> --record`).
//! Usage: cargo run --release -p legatum-sim --example rehash_scenarios -- scenarios/*.json
//! Recorded human games (`tools/sim/fixtures/human-games/*.json`, format `legatum-human-game`)
//! carry the same encoded state and are re-encoded the same way.
use legatum_wasm::scenario::{EncodedState, ScenarioFile, decode_state_unchecked, encode_state};
use std::{env, fs};

fn main() {
    for path in env::args().skip(1) {
        let raw = fs::read_to_string(&path).expect("read scenario");
        let mut value: serde_json::Value = serde_json::from_str(&raw).expect("parse scenario JSON");
        if value["format"] == "legatum-human-game" {
            let old: EncodedState = serde_json::from_value(value["state"].clone()).expect("state");
            let state = decode_state_unchecked(&old).expect("decode state");
            let new = encode_state(&state);
            println!("{path}: hash {} -> {}", old.hash, new.hash);
            value["state"] = serde_json::to_value(new).expect("state JSON");
            fs::write(&path, format!("{value}\n")).expect("write recorded game");
            continue;
        }
        value
            .as_object_mut()
            .expect("scenario object")
            .remove("lab");
        let mut file = ScenarioFile::parse_fixture(&value.to_string()).expect("parse scenario");
        let old = file.state.hash.clone();
        let state = decode_state_unchecked(&file.state).expect("decode state");
        file.state = legatum_wasm::scenario::encode_fixture(&state);
        let mut out = serde_json::to_string_pretty(&file).expect("scenario JSON");
        out.push('\n');
        fs::write(&path, out).expect("write scenario");
        println!("{path}: hash {old} -> {}", file.state.hash);
    }
}
