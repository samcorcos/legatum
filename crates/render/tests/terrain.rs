//! The native land painter against the web map. `fixtures/terrain-web-blocks.txt` holds, for a few chunks of two
//! saves and of a composite late-game view (`rivers-towns`) at several zoom levels, the mean colour of every 32x32
//! block of the chunk as the web map's `paintChunk` painted it in headless Chromium, every layer on: ground accents
//! and snow, forests and mills, rivers, loose improvement pieces and towns with their walls. The composite's
//! overview levels (0, 9) and 3:2:1 are left out: there the base painter's explored ocean already sits about
//! 1/255 brighter than the web's, before any sprite is drawn. The web's coast field sums are recorded too: the
//! native field matches it bit for bit.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use legatum_core::view::PlayerView;
use legatum_render::terrain::{CHUNK, TerrainPainter, art::TerrainArt};

fn view(save: &str) -> PlayerView {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves")
        .join(format!("{save}.current.legatum"));
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let game = legatum_wasm::Game::from_save_json(wrapper["game"].as_str().unwrap()).unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

/// The p892 view with its map, cities and eras replaced by `fixtures/terrain-rivers-towns.txt`: a late game (from seed 7,
/// rivers, walled cities of every era, mills, mines, quarries, pastures, oil wells and saltpetre works), with fog
/// and unexplored land on the right. The golden harness feeds the same view (`composite_json`) to the web map.
fn composite_json() -> String {
    let mut v: serde_json::Value = serde_json::to_value(view("p892-sea-rect-t141")).unwrap();
    let text = include_str!("fixtures/terrain-rivers-towns.txt");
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

/// Writes the composite view for the golden harness: `COMPOSITE_OUT=<file> cargo test ... -- --ignored`.
#[test]
#[ignore]
fn write_composite_view() {
    std::fs::write(std::env::var("COMPOSITE_OUT").unwrap(), composite_json()).unwrap();
}

fn art() -> Arc<TerrainArt> {
    static ART: OnceLock<Arc<TerrainArt>> = OnceLock::new();
    ART.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
        Arc::new(TerrainArt::load(&dir).expect("terrain art"))
    })
    .clone()
}

fn painter(save: &str) -> &'static TerrainPainter {
    static P892: OnceLock<TerrainPainter> = OnceLock::new();
    static P893: OnceLock<TerrainPainter> = OnceLock::new();
    static TOWNS: OnceLock<TerrainPainter> = OnceLock::new();
    let cell = match save {
        "p892-sea-rect-t141" => &P892,
        "p893-zoom-scout-t34" => &P893,
        "rivers-towns" => &TOWNS,
        _ => unreachable!(),
    };
    cell.get_or_init(|| {
        let v = if save == "rivers-towns" {
            serde_json::from_str(&composite_json()).unwrap()
        } else {
            view(save)
        };
        TerrainPainter::new(&v, art(), 1.0)
    })
}

/// Mean straight-alpha RGB of each 32x32 block, as the web's `getImageData` reads it.
fn blocks(rgba: &[u8]) -> Vec<f64> {
    const B: usize = 32;
    let n = CHUNK / B;
    let mut out = vec![0f64; n * n * 3];
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            let i = 4 * (y * CHUNK + x);
            let a = rgba[i + 3] as f64;
            let k = 3 * ((y / B) * n + x / B);
            for c in 0..3 {
                let v = if a > 0.0 {
                    (rgba[i + c] as f64 * 255.0 / a).round().min(255.0)
                } else {
                    0.0
                };
                out[k + c] += v / (B * B) as f64;
            }
        }
    }
    out
}

#[test]
fn chunks_match_the_web_map() {
    let text = include_str!("fixtures/terrain-web-blocks.txt");
    let mut failures = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = line.split(' ').collect();
        let (save, lv, cx, cy) = (
            parts[0],
            parts[1].parse::<usize>().unwrap(),
            parts[2].parse::<i32>().unwrap(),
            parts[3].parse::<i32>().unwrap(),
        );
        let web: Vec<f64> = (0..parts[4].len() / 2)
            .map(|i| u8::from_str_radix(&parts[4][2 * i..2 * i + 2], 16).unwrap() as f64)
            .collect();
        let pm = painter(save).paint_chunk(lv, cx, cy);
        assert!(
            pm.data().chunks(4).all(|p| p[3] == 255),
            "{save} {lv}:{cx}:{cy} is not opaque"
        );
        let ours = blocks(pm.data());
        let diffs: Vec<f64> = ours.iter().zip(&web).map(|(a, b)| (a - b).abs()).collect();
        let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
        let max = diffs.iter().cloned().fold(0.0, f64::max);
        eprintln!("{save} {lv}:{cx}:{cy}: block mean diff {mean:.2}, max {max:.2} (of 255)");
        // Today: mean 0.4-0.9, max under 5 (borders, grid lines and sprite resampling antialias slightly differently).
        if mean > 1.0 || max > 8.0 {
            failures.push(format!(
                "{save} {lv}:{cx}:{cy}: mean {mean:.2}, max {max:.2}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "chunks drifted from the web map: {failures:?}"
    );
}

#[test]
fn the_coast_field_matches_the_web_bit_for_bit() {
    // (cells, a hash of the f32 bit patterns) of the web's `TerrainCache.field` for the same views.
    for (save, cells, hash) in [
        ("p892-sea-rect-t141", 391716, 0x02548b2ffa93e918u64),
        ("p893-zoom-scout-t34", 275805, 0x5c1eb5412ca6c4dc),
    ] {
        let f = &painter(save).field().f;
        assert_eq!(f.len(), cells, "{save}");
        let ours = f.iter().fold(0u64, |h, v| {
            h.wrapping_mul(1000003).wrapping_add(v.to_bits() as u64)
        });
        assert_eq!(ours, hash, "{save}");
    }
}

#[test]
fn painting_is_deterministic_and_an_unchanged_view_repaints_nothing() {
    let save = "p893-zoom-scout-t34";
    let p = painter(save);
    let a = p.paint_chunk(3, 2, 1);
    let b = p.paint_chunk(3, 2, 1);
    assert_eq!(a.data(), b.data());
    let mut fresh = TerrainPainter::new(&view(save), art(), 1.0);
    assert!(fresh.update(&view(save)).is_empty());
    assert_eq!(fresh.paint_chunk(3, 2, 1).data(), a.data());
}

#[test]
fn the_painter_can_paint_from_other_threads() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<TerrainPainter>();
}
