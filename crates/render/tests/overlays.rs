//! The static layers over the land (`legatum_render::terrain::overlay`) against the web map's own drawing of them.
//! `fixtures/overlay-web-blocks.txt` holds, for chunks of the overlay composite (`common::overlay_json`: the
//! rivers-towns view plus roads, built wonders, wonder sites at every stage, natural wonders, ruins, camps and units
//! on improved tiles) at several zoom levels, the mean colour of every 32x32 block of the layers as
//! `tools/render-golden/web-overlays.cjs` drew them in headless Chromium with the web's functions for that chunk's
//! camera, laid over flat grey. The native layers are painted on a clear chunk and laid over the same grey.
//! `OVERLAY_DUMP=<dir>` writes the native layers there (`native_<level>_<cx>_<cy>.rgba`, straight alpha).
//!
//! The fonts the names and banners are lettered in live in `app/public/terrain/fonts`, so the checkout always has
//! them; without them the names would vanish and built wonders, which step aside for the banners, would move.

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
    assert!(
        common::art().overlay.fonts.is_some(),
        "app/public/terrain/fonts is missing a face"
    );
    let bound = 2.5;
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

/// An installed app's art folder paints exactly what the checkout paints: `APP_TERRAIN=<app>/terrain cargo test
/// --release --test overlays -- --ignored`, where `<app>` is `app/dist` after `tools/release/app-dist.sh` (or
/// `app/public` with that script's copies laid into it). The app has no `src/assets`, so every file the native map
/// paints must reach the app under its own name.
#[test]
#[ignore]
fn an_app_bundle_paints_as_the_checkout_does() {
    let dir = std::env::var("APP_TERRAIN").expect("APP_TERRAIN=<app>/terrain");
    paints_as_the_checkout_does(std::path::Path::new(&dir));
}

/// The same for the app that takes pictures of the native screens: `mobile/ios/screens/art.sh` lays its art out, with
/// `app-dist.sh`'s own copies. Art that is missing is skipped without an error, so only a comparison notices.
#[cfg(unix)]
#[test]
fn the_screenshot_tour_paints_as_the_checkout_does() {
    let dir = std::env::temp_dir().join(format!("legatum-tour-art-{}", std::process::id()));
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mobile/ios/screens/art.sh");
    let laid_out = std::process::Command::new(script).arg(&dir).status();
    let painted = std::panic::catch_unwind(|| {
        assert!(laid_out.expect("art.sh starts").success(), "art.sh failed");
        paints_as_the_checkout_does(&dir.join("terrain"));
    });
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(why) = painted {
        std::panic::resume_unwind(why);
    }
}

fn paints_as_the_checkout_does(dir: &std::path::Path) {
    let art = std::sync::Arc::new(legatum_render::terrain::TerrainArt::load(dir).expect("app art"));
    assert_eq!(
        art.overlay.fonts.is_some(),
        common::art().overlay.fonts.is_some(),
        "the app has the faces the checkout has"
    );
    let v = serde_json::from_str(&common::overlay_json()).unwrap();
    let app = TerrainPainter::new(&v, art, 1.0);
    let text = include_str!("fixtures/overlay-web-blocks.txt");
    for line in text.lines().filter(|l| !l.is_empty()) {
        let p: Vec<i64> = line
            .split(' ')
            .skip(1)
            .take(3)
            .map(|s| s.parse().unwrap())
            .collect();
        let (lv, cx, cy) = (p[0] as usize, p[1] as i32, p[2] as i32);
        let ours = app.paint_chunk(lv, cx, cy);
        let checkout = painter().paint_chunk(lv, cx, cy);
        let differ = ours
            .data()
            .iter()
            .zip(checkout.data())
            .filter(|(a, b)| a != b)
            .count();
        eprintln!("{lv}:{cx}:{cy}: {differ} bytes differ");
        assert_eq!(
            differ, 0,
            "chunk {lv}:{cx}:{cy} paints differently from the app's art"
        );
    }
}
