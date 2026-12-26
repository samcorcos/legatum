//! The request a button of the iPhone's screens sends (`NativeGame.runUnitOrder` and `confirm`, UnitOrders.swift and
//! ForecastStrip.swift): it names what the screen shows and the state it wants.

use serde_json::{Value, json};

/// Press the button `key` of the selected unit (`snap` is what is on screen).
pub fn press(snap: &Value, key: &str) -> Value {
    let unit = &snap["selected"]["id"];
    let pressed = ["actions", "more"]
        .iter()
        .filter_map(|list| snap["selected"][*list].as_array())
        .flatten()
        .any(|a| a["key"] == key && a["on"] == true);
    match key {
        "found" | "skip" | "sleep" => json!({"m": key, "unit": unit, "on": !pressed}),
        "confirm" => {
            let p = &snap["preview"];
            json!({"m": key, "unit": p["unit"], "target": p["to"], "ranged": p["ranged"]})
        }
        "declare_war" => {
            let w = &snap["war_prompt"];
            json!({"m": "unit_order", "do": key, "unit": w["unit"], "target": w["target"], "team": w["team"]})
        }
        _ => json!({"m": "unit_order", "do": key, "unit": unit, "on": !pressed}),
    }
}

/// Choose the first promotion on offer for every unit the turn button asks about, so that its orders come next. `call`
/// sends a request and answers with the snapshot.
#[allow(dead_code)] // Not every test file that presses buttons has veterans.
pub fn choose_promotions(mut call: impl FnMut(Value) -> Value) {
    loop {
        let snap = call(json!({"m": "snapshot"}));
        if snap["decisions"][0]["kind"] != "promotion" {
            return;
        }
        let snap = call(json!({"m": "next_decision"}));
        let chosen = &snap["selected"];
        let perk = &chosen["promotion"]["choices"][0]["perk"];
        let snap =
            call(json!({"m": "unit_order", "do": "promote", "unit": chosen["id"], "perk": perk}));
        assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    }
}
