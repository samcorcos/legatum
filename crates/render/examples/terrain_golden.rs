//! Paints terrain chunks natively and compares them with chunks the web map painted (see the golden harness that
//! dumps `view.json`, `field.f32`, `soft_*.rgba` and `web_<lv>_<cx>_<cy>.rgba` into a folder).
//!
//! usage: cargo run --release -p legatum-render --example terrain_golden -- <dir> [dpr]

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use legatum_core::view::PlayerView;
use legatum_render::terrain::{CHUNK, TerrainArt, TerrainPainter};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let dpr: f64 = args.get(2).map_or(1.0, |v| v.parse().unwrap());
    let view: PlayerView =
        serde_json::from_str(&std::fs::read_to_string(dir.join("view.json")).unwrap()).unwrap();
    let terrain = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let t0 = Instant::now();
    let art = Arc::new(TerrainArt::load(&terrain).unwrap());
    let t1 = Instant::now();
    let painter = TerrainPainter::new(&view, art, dpr);
    let t2 = Instant::now();
    println!(
        "art {:.1} ms, painter (fields, soft, relief) {:.1} ms",
        (t1 - t0).as_secs_f64() * 1e3,
        (t2 - t1).as_secs_f64() * 1e3
    );

    // Field.
    if let Ok(bytes) = std::fs::read(dir.join("field.f32")) {
        let web: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let f = &painter.field().f;
        let max = web
            .iter()
            .zip(f)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        let exact = web.iter().zip(f).filter(|(a, b)| a == b).count();
        println!(
            "field: {} cells, max diff {max:e}, bit-exact {exact}",
            web.len()
        );
    }
    // Soft layers (web: unpremultiplied RGBA).
    let softs = painter.softs();
    let mut list: Vec<(&str, &legatum_render::terrain::soft::Soft)> = vec![
        ("color", &softs.color),
        ("relief", &softs.relief),
        ("shallow", &softs.shallow),
        ("shallowMask", &softs.shallow_mask),
        ("under", &softs.under),
        ("groundExtent", &softs.ground_extent),
    ];
    let names: Vec<String> = softs
        .ground
        .iter()
        .map(|(k, _)| format!("ground_{k:?}"))
        .collect();
    for (k, (_, s)) in softs.ground.iter().enumerate() {
        list.push((names[k].as_str(), s));
    }
    for (name, s) in list {
        let f = dir.join(format!("soft_{name}_{}x{}.rgba", s.w, s.h));
        let Ok(web) = std::fs::read(&f) else {
            println!("soft {name}: no web file {}", f.display());
            continue;
        };
        let n = s.w * s.h;
        let mut sum = 0f64;
        let mut cnt = 0usize;
        for i in 0..n {
            // Compare premultiplied.
            let wa = web[4 * i + 3] as f64;
            let ours: [f64; 4] = if s.c == 4 {
                std::array::from_fn(|c| s.data[4 * i + c] as f64)
            } else {
                let a = s.data[i] as f64;
                [a, a, a, a]
            };
            let wp: [f64; 4] = std::array::from_fn(|c| {
                if c == 3 {
                    wa
                } else {
                    web[4 * i + c] as f64 * wa / 255.0
                }
            });
            let (wp, ours) = if s.c == 1 {
                ([wa; 4], ours)
            } else {
                (wp, ours)
            };
            for c in 0..4 {
                sum += (wp[c] - ours[c]).abs();
            }
            cnt += 4;
        }
        println!(
            "soft {name}: mean abs diff {:.3} (0..255, premultiplied)",
            sum / cnt as f64
        );
    }

    // Chunks.
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().into_string().unwrap())
        .filter(|n| n.starts_with("web_") && n.ends_with(".rgba"))
        .collect();
    entries.sort();
    for name in entries {
        let parts: Vec<i32> = name[4..name.len() - 5]
            .split('_')
            .map(|v| v.parse().unwrap())
            .collect();
        let (lv, cx, cy) = (parts[0] as usize, parts[1], parts[2]);
        let web = std::fs::read(dir.join(&name)).unwrap();
        let mut times = Vec::new();
        let mut pm = None;
        for _ in 0..5 {
            let t = Instant::now();
            pm = Some(painter.paint_layers(lv, cx, cy, true, false));
            times.push(t.elapsed().as_secs_f64() * 1e3);
        }
        let pm = pm.unwrap();
        let ours = pm.data();
        let mut sum = 0f64;
        let mut big = 0usize;
        for k in 0..CHUNK * CHUNK {
            let a = ours[4 * k + 3] as f64;
            let mut d = 0f64;
            for c in 0..3 {
                let v = if a > 0.0 {
                    ours[4 * k + c] as f64 * 255.0 / a
                } else {
                    0.0
                };
                d += (v - web[4 * k + c] as f64).abs();
            }
            d += (a - web[4 * k + 3] as f64).abs();
            sum += d / 4.0;
            if d / 4.0 > 24.0 {
                big += 1;
            }
        }
        // Unpremultiplied copy for viewing, then a side-by-side (web | native | diff x4).
        let mut rs = vec![0u8; CHUNK * CHUNK * 4];
        for k in 0..CHUNK * CHUNK {
            let c = pm.pixels()[k].demultiply();
            rs[4 * k..4 * k + 4].copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        std::fs::write(dir.join(format!("rs_{lv}_{cx}_{cy}.rgba")), &rs).unwrap();
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "chunk {lv}:{cx}:{cy}: mean abs diff {:.2}/255, pixels off by >24: {:.2}%, paint ms min {:.1} median {:.1}",
            sum / (CHUNK * CHUNK) as f64,
            100.0 * big as f64 / (CHUNK * CHUNK) as f64,
            times[0],
            times[2]
        );
    }
}
