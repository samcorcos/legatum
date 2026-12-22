//! The world map (`legatum_render::minimap`) against the web's own drawing of it (`app/src/map/minimapView.ts`
//! `drawMinimapBase` and `drawMinimapOverlay`), on the p892 save.
//!
//! `fixtures/minimap-web.txt` holds cases in pairs of lines: a JSON case (the box in CSS px, the device pixel ratio,
//! the cities ringed as under attack or approached, the main map's view, any cities made Colonias or
//! original capitals), then
//! `blocks w h <hex>`: the web image's size in device px and the mean colour of every 8x8 block of it
//! (`tools/render-golden/web-minimap.cjs`). Painted on the CPU, so no GPU is needed.
//!
//! `MINIMAP_VIEW=<dir> cargo test -p legatum-render --test minimap -- --ignored write_view` writes the save's view
//! (`<dir>/view.json`) for the web side. `MINIMAP_DUMP=<dir>` writes the native images (`native_<n>.rgba`).

mod common;

use std::sync::Arc;

use legatum_core::CityId;
use legatum_core::view::GoalCityView;
use legatum_render::minimap::{Layout, MiniMarks, Minimap};
use serde_json::Value;

const SAVE: &str = "p892-sea-rect-t141";

fn marks(case: &Value) -> MiniMarks {
    let alarms = case["alarms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (CityId(a[0].as_u64().unwrap() as u32), a[1] == "attack"))
        .collect();
    let viewport = case["viewport"].as_object().map(|v| {
        let f = |k: &str| v[k].as_f64().unwrap() as f32;
        [f("x"), f("y"), f("w") / f("zoom"), f("h") / f("zoom")]
    });
    MiniMarks { alarms, viewport }
}

#[test]
fn the_world_map_matches_the_web() {
    let view = Arc::new(common::view(SAVE));
    let lines: Vec<&str> = include_str!("fixtures/minimap-web.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(
        lines.len() >= 2 && lines.len().is_multiple_of(2),
        "cases come in pairs"
    );
    let mut failures = Vec::new();
    for (n, pair) in lines.chunks(2).enumerate() {
        let case: Value = serde_json::from_str(pair[0]).unwrap();
        let name = case["name"].as_str().unwrap();
        let f = |k: &str| case[k].as_f64().unwrap() as f32;
        // A case may make some of the cities Colonias (a gilt goal ring), which the save has none of.
        let mut shown = (*view).clone();
        for id in case["colonias"].as_array().into_iter().flatten() {
            let id = CityId(id.as_u64().unwrap() as u32);
            let city = shown.cities.iter().find(|c| c.id == id).expect("the city");
            shown.colonias.push(GoalCityView {
                of: shown.me,
                holder: city.owner,
                city: id,
                at: city.pos,
                name: city.name.clone(),
            });
        }
        // Or make some original capitals (a frame, and a wider alarm ring): the save has none in sight.
        for id in case["capitals"].as_array().into_iter().flatten() {
            let id = CityId(id.as_u64().unwrap() as u32);
            let mut cities: Vec<_> = shown.cities.iter().cloned().collect();
            let city = cities.iter_mut().find(|c| c.id == id).expect("the city");
            city.original_capital = true;
            city.original_capital_of = Some(city.owner);
            shown.cities = cities.into();
        }
        // Or capitals you hold the point of (a dashed frame).
        for id in case["scored"].as_array().into_iter().flatten() {
            let id = CityId(id.as_u64().unwrap() as u32);
            let me = shown.me;
            let you = shown.players.iter_mut().find(|p| p.id == me).unwrap();
            you.capitals_taken.push((id, String::new()));
        }
        let map = Minimap::new(Arc::new(shown), f("maxW"), f("maxH"), f("dpr")).expect("a map");
        let image = map.draw(&marks(&case));
        let (w, h) = (image.width() as usize, image.height() as usize);
        if let Ok(dir) = std::env::var("MINIMAP_DUMP") {
            std::fs::write(format!("{dir}/native_{n}.rgba"), image.data()).unwrap();
        }
        let p: Vec<&str> = pair[1].split(' ').collect();
        assert_eq!(p[0], "blocks");
        assert_eq!(
            (
                p[1].parse::<usize>().unwrap(),
                p[2].parse::<usize>().unwrap()
            ),
            (w, h),
            "{name}: the same size as the web's"
        );
        let web: Vec<u8> = (0..p[3].len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&p[3][i..i + 2], 16).unwrap())
            .collect();
        let rgba = image.data();
        let (mut sum, mut worst, mut k) = (0.0f64, 0.0f64, 0);
        for by in (0..h - h % 8).step_by(8) {
            for bx in (0..w - w % 8).step_by(8) {
                let mut d = 0.0f64;
                for c in 0..3 {
                    let mut s = 0u32;
                    for y in by..by + 8 {
                        for x in bx..bx + 8 {
                            s += rgba[4 * (y * w + x) + c] as u32;
                        }
                    }
                    d = d.max((s as f64 / 64.0 - web[3 * k + c] as f64).abs());
                }
                sum += d;
                worst = worst.max(d);
                k += 1;
            }
        }
        assert_eq!(k * 3, web.len(), "{name}: every block compared");
        let mean = sum / k as f64;
        eprintln!("{name}: {w}x{h}, {k} blocks, mean {mean:.2}, worst {worst:.1}");
        if mean > 1.5 || worst > 24.0 {
            failures.push(format!("{name}: mean {mean:.2}, worst block {worst:.1}"));
        }
    }
    assert!(failures.is_empty(), "off the web's world map: {failures:?}");
}

/// A tap on the world map goes back to the world point under it, the edges clamped.
#[test]
fn a_tap_maps_back_to_the_world() {
    let l = Layout::fit(40, 30, 390.0, 300.0);
    assert!(l.w <= 390.0 && l.h <= 300.0 && (l.w == 390.0 || l.h == 300.0));
    let [x, y] = l.to_world(l.w / 2.0, l.h / 2.0);
    let (mx, my) = l.to_mini(x, y);
    assert!((mx - l.w / 2.0).abs() < 1e-3 && (my - l.h / 2.0).abs() < 1e-3);
    assert_eq!(l.to_world(-20.0, -20.0), l.to_world(0.0, 0.0));
}

#[test]
#[ignore]
fn write_view() {
    let Ok(dir) = std::env::var("MINIMAP_VIEW") else {
        return;
    };
    let view = common::view(SAVE);
    std::fs::write(
        format!("{dir}/view.json"),
        serde_json::to_string(&view).unwrap(),
    )
    .unwrap();
    // Ideas for the cases' alarms: the viewer's cities.
    for c in view.cities.iter().filter(|c| c.owner == view.me) {
        eprintln!(
            "city {} at {:?}{}",
            c.id.0,
            c.pos,
            if c.is_capital { " (capital)" } else { "" }
        );
    }
}
