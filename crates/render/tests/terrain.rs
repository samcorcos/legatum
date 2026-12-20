//! The native land painter against the web map. `fixtures/terrain-web-blocks.txt` holds, for a few chunks of two
//! saves at several zoom levels, the mean colour of every 32x32 block of the chunk as the web map's `paintChunk`
//! painted it in headless Chromium (glyphs, forests, rivers, towns and loose pieces left out, as the native
//! painter leaves them out). The web's coast field sums are recorded too: the native field matches it bit for bit.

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
    let cell = match save {
        "p892-sea-rect-t141" => &P892,
        "p893-zoom-scout-t34" => &P893,
        _ => unreachable!(),
    };
    cell.get_or_init(|| TerrainPainter::new(&view(save), art(), 1.0))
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
        // Today: mean 0.3-0.7, max under 5 (borders and grid lines antialias slightly differently).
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
