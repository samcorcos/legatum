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
