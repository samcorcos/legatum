//! What the golden tests share: the saves' views, the composite late-game view and the land art.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use legatum_core::view::PlayerView;
use legatum_render::terrain::art::TerrainArt;

pub fn view(save: &str) -> PlayerView {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves")
        .join(format!("{save}.current.legatum"));
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut state: serde_json::Value =
        serde_json::from_str(wrapper["game"].as_str().unwrap()).unwrap();
    // The saves predate stockpiles. The pictures they are held against show every build under way.
    state["players"][0]["stock"] =
        serde_json::json!({"Iron": 50, "Niter": 50, "Coal": 50, "Oil": 50, "Silicon": 50});
    let game = legatum_wasm::Game::from_save_json(&state.to_string()).unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

/// The p892 view with its map, cities and eras replaced by `fixtures/terrain-rivers-towns.txt`: a late game (from seed 7,
/// rivers, walled cities of every era, mills, mines, quarries, pastures, oil wells and saltpetre works), with fog
/// and unexplored land on the right. The golden harness feeds the same view (`composite_json`) to the web map.
pub fn composite_json() -> String {
    let mut v: serde_json::Value = serde_json::to_value(view("p892-sea-rect-t141")).unwrap();
    // Every empire has met this seat: the web's pictures were taken with all their colours on.
    v["diplomacy"]["met"] = v["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["team"].clone())
        .collect();
    let text = include_str!("../fixtures/terrain-rivers-towns.txt");
    let template = v["cities"][0].clone();
    let mut cities = Vec::new();
    let mut row = 0;
    let w = v["width"].as_i64().unwrap() as usize;
    for line in text.lines() {
        let t: Vec<&str> = line.split(' ').collect();
        match t[0] {
            "player" => {
                let id: usize = t[1].parse().unwrap();
                // Only the era: the web map's border colours come from the game's own seats.
                v["players"][id]["era"] = t[2].parse::<u8>().unwrap().into();
            }
            "city" => {
                let mut c = template.clone();
                let n = |k: usize| t[k].parse::<i64>().unwrap();
                c["id"] = n(1).into();
                c["owner"] = n(2).into();
                c["pos"] = serde_json::json!({ "q": n(3), "r": n(4) });
                c["population"] = n(5).into();
                c["walls"] = (n(6) > 0).into();
                c["walls_level"] = n(6).into();
                c["walls_building"] = (n(7) > 0).into();
                c["is_capital"] = false.into();
                cities.push(c);
            }
            "row" => {
                for (col, tok) in t[1..].iter().enumerate() {
                    let tile = &mut v["tiles"][row * w + col];
                    let mut out = serde_json::json!({ "explored": false, "visible": false, "terrain": null, "ruin": false, "owner": null });
                    if *tok != "-" {
                        let b = tok.as_bytes();
                        let terrain = match b[0] {
                            b'O' => "Ocean",
                            b'C' => "Coast",
                            b'G' => "Grassland",
                            b'P' => "Plains",
                            b'F' => "Forest",
                            b'H' => "Hills",
                            b'D' => "Desert",
                            b'T' => "Tundra",
                            _ => "Mountains",
                        };
                        out["terrain"] = terrain.into();
                        out["explored"] = true.into();
                        out["visible"] = (b[1] == b'2').into();
                        if b[2] != b'-' {
                            out["owner"] = ((b[2] as char).to_digit(16).unwrap()).into();
                        }
                        out["river"] = u8::from_str_radix(&tok[3..5], 16).unwrap().into();
                        if let Some(&k) = b.get(5) {
                            let kind = match k {
                                b'F' => "Farm",
                                b'P' => "Pasture",
                                b'Q' => "Quarry",
                                b'M' => "Mine",
                                b'L' => "LumberMill",
                                b'A' => "Aquaculture",
                                b'W' => "OilWell",
                                b'S' => "SaltpetreWorks",
                                b'Z' => "QuartzMine",
                                _ => "FishingBoats",
                            };
                            out["improvement"] = serde_json::json!({ "kind": kind, "upgraded": tok.contains('+'), "pillaged": tok.contains('!') });
                        }
                    }
                    *tile = out;
                }
                row += 1;
            }
            _ => {}
        }
    }
    // A city's own `visible` follows its tile.
    for c in &mut cities {
        let (q, r) = (
            c["pos"]["q"].as_i64().unwrap(),
            c["pos"]["r"].as_i64().unwrap(),
        );
        let i = (r * w as i64 + q + (r - (r & 1)) / 2) as usize;
        c["visible"] = v["tiles"][i]["visible"].clone();
    }
    v["cities"] = cities.into();
    v["units"] = serde_json::json!([]);
    v.to_string()
}

/// The land art, loaded once.
pub fn art() -> Arc<TerrainArt> {
    static ART: OnceLock<Arc<TerrainArt>> = OnceLock::new();
    ART.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
        Arc::new(TerrainArt::load(&dir).expect("terrain art"))
    })
    .clone()
}

/// The composite view with `fixtures/terrain-overlay-extras.txt` laid over it: roads between neighbouring cities,
/// built wonders, wonder sites at every stage, natural wonders, ruins, a few units on improved tiles and known
/// resources of every kind (some dormant, some pillaged, some on or beside towns). The overlay
/// harness (`tools/render-golden/web-overlays.cjs`) draws the same JSON.
pub fn overlay_json() -> String {
    let mut v: serde_json::Value = serde_json::from_str(&composite_json()).unwrap();
    let unit = serde_json::to_value(&view("p892-sea-rect-t141").units[0]).unwrap();
    let w = v["width"].as_i64().unwrap();
    let hex = |i: i64| {
        let (c, r) = (i % w, i / w);
        serde_json::json!({ "q": c - (r - (r & 1)) / 2, "r": r })
    };
    let mut units = Vec::new();
    for line in include_str!("../fixtures/terrain-overlay-extras.txt").lines() {
        let t: Vec<&str> = line.split(' ').collect();
        let n = |k: usize| t[k].parse::<i64>().unwrap();
        match t[0] {
            "road" => v["tiles"][n(1) as usize]["road"] = n(2).into(),
            "landmark" => {
                v["tiles"][n(1) as usize]["landmark"] =
                    serde_json::json!({ "building": t[2], "city": n(3), "of": n(4) })
            }
            "site" => {
                let city = v["cities"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|c| c["id"].as_i64() == Some(n(1)))
                    .unwrap();
                let progress = n(4);
                let stage = [0, 1, 2, 3][(progress >= 100) as usize
                    + (progress >= 400) as usize
                    + (progress >= 750) as usize];
                city["construction"] = serde_json::json!({ "building": t[2], "tile": hex(n(3)), "stage": stage, "progress": progress });
                city["walls_building"] = false.into();
            }
            "wonder" => v["tiles"][n(1) as usize]["wonder"] = t[2].into(),
            "ruin" => v["tiles"][n(1) as usize]["ruin"] = true.into(),
            "resource" => {
                let tile = &mut v["tiles"][n(1) as usize];
                tile["resource"] = t[2].into();
                if t.get(3) == Some(&"pillaged") {
                    tile["improvement"]["pillaged"] = true.into();
                }
            }
            "unit" => {
                let mut u = unit.clone();
                u["id"] = (9000 + units.len() as i64).into();
                u["pos"] = hex(n(1));
                units.push(u);
            }
            _ => {}
        }
    }
    v["units"] = units.into();
    v.to_string()
}
