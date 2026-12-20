//! The static layers over the land (`legatum_render::terrain::overlay`) against the web map's own drawing of them.
//! `fixtures/overlay-web-blocks.txt` holds, for chunks of the overlay composite (`common::overlay_json`: the
//! rivers-towns view plus roads, built wonders, wonder sites at every stage, natural wonders, ruins, camps and units
//! on improved tiles) at several zoom levels, the mean colour of every 32x32 block of the layers as
//! `tools/render-golden/web-overlays.cjs` drew them in headless Chromium with the web's functions for that chunk's
//! camera, laid over flat grey. The native layers are painted on a clear chunk and laid over the same grey.
//! `OVERLAY_DUMP=<dir>` writes the native layers there (`native_<level>_<cx>_<cy>.rgba`, straight alpha).
//!
//! The names are lettered only when the app's fonts are installed (`npm ci` in `app/`, which the Rust CI jobs do
//! not run). Without them the faint names stay inside the general bound, so when the fonts are there the test also
//! holds every block within 2.5 (the names off, the chunks they cross read 3 to 4).

mod common;

use std::sync::OnceLock;

use legatum_render::terrain::{CHUNK, TerrainPainter};

fn painter() -> &'static TerrainPainter {
    static P: OnceLock<TerrainPainter> = OnceLock::new();
    P.get_or_init(|| {
        let v = serde_json::from_str(&common::overlay_json()).unwrap();
        TerrainPainter::new(&v, common::art(), 1.0)
    })
}

/// Mean RGB of each 32x32 block of a premultiplied layer laid over grey 128.
fn blocks_over_grey(pm: &[u8]) -> Vec<f64> {
    const B: usize = 32;
    let n = CHUNK / B;
    let mut out = vec![0f64; n * n * 3];
    for y in 0..CHUNK {
        for x in 0..CHUNK {
            let i = 4 * (y * CHUNK + x);
            let a = pm[i + 3] as f64;
            let k = 3 * ((y / B) * n + x / B);
            for c in 0..3 {
                out[k + c] += (pm[i + c] as f64 + 128.0 * (255.0 - a) / 255.0) / (B * B) as f64;
            }
        }
    }
    out
}

#[test]
fn overlays_match_the_web_map() {
    let text = include_str!("fixtures/overlay-web-blocks.txt");
    let dump = std::env::var("OVERLAY_DUMP").ok();
    let lettered = common::art().overlay.fonts.is_some();
    if !lettered {
        eprintln!("the app's fonts are not installed (npm ci in app/): names not checked");
    }
    let bound = if lettered { 2.5 } else { 8.0 };
    let mut failures = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = line.split(' ').collect();
        let (lv, cx, cy) = (
            parts[1].parse::<usize>().unwrap(),
            parts[2].parse::<i32>().unwrap(),
            parts[3].parse::<i32>().unwrap(),
        );
        let web: Vec<f64> = (0..parts[4].len() / 2)
            .map(|i| u8::from_str_radix(&parts[4][2 * i..2 * i + 2], 16).unwrap() as f64)
            .collect();
        let t = std::time::Instant::now();
        let pm = painter().paint_layers(lv, cx, cy, false, true);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if let Some(dir) = &dump {
            let straight: Vec<u8> = pm
                .pixels()
                .iter()
                .flat_map(|p| {
                    let c = p.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                })
                .collect();
            std::fs::write(format!("{dir}/native_{lv}_{cx}_{cy}.rgba"), straight).unwrap();
        }
        let ours = blocks_over_grey(pm.data());
        let diffs: Vec<f64> = ours.iter().zip(&web).map(|(a, b)| (a - b).abs()).collect();
        let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
        let max = diffs.iter().cloned().fold(0.0, f64::max);
        eprintln!("{lv}:{cx}:{cy}: block mean diff {mean:.2}, max {max:.2} (of 255), {ms:.1} ms");
        if mean > 1.0 || max > bound {
            failures.push(format!("{lv}:{cx}:{cy}: mean {mean:.2}, max {max:.2}"));
        }
    }
    assert!(
        failures.is_empty(),
        "static layers drifted from the web map: {failures:?}"
    );
}
