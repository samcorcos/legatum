//! The turn's marks (`legatum_render::overlay`: selection, reach, route with turn roundels, pending lines, the Settle
//! lens's site tint, an aircraft base's range rings, barbarian camps), the natural wonders' badges and the screen's dark
//! edge against the web map's own drawing of them, and the promise that changing them never repaints or re-uploads the
//! land.
//!
//! `fixtures/marks-web.txt` holds cases in pairs of lines: a JSON case (camera in CSS px, size, device pixel ratio,
//! and the marks: a selected unit of the p892 save with its reach and a route of several turns, the other units'
//! pending lines), then `blocks x0 y0 x1 y1 <hex>`, the mean colour of every 8x8 device-px block of that crop of the
//! web's drawing (`tools/render-golden/web-marks.cjs`, then `blocks.py --marks`) laid over the map's background
//! colour. The native overlay is drawn alone on the GPU over the same background. Needs a GPU adapter (lavapipe will
//! do): without one it says so and passes, unless LEGATUM_REQUIRE_GPU is set.
//!
//! `MARKS_CASES=1 cargo test -p legatum-render --test marks -- --ignored --nocapture` prints fresh case lines from
//! the save (the marks are worked out by `legatum-client`, as the native session does).
//! `MARKS_DUMP=<dir>` writes the native frames (`native_<n>.rgba`).

mod common;

use std::sync::Arc;
use std::time::Instant;

use legatum_core::hex::Hex;
use legatum_core::settlement::SiteBand;
use legatum_core::view::PlayerView;
use legatum_render::chunks::Painted;
use legatum_render::overlay::{
    AirMarks, AirRingMark, CampMark, Marks, Overlay, PendingLine, Route, RouteStep, SettleMark,
};
use legatum_render::pieces::{Piece, Placed, SpriteQuad};
use legatum_render::{Camera, Chunks, Headless, Mesh, Pieces, palette};
use serde_json::{Value, json};

const SAVE: &str = "p892-sea-rect-t141";

fn gpu() -> Option<Headless> {
    let gpu = Headless::new();
    if gpu.is_none() {
        assert!(
            std::env::var_os("LEGATUM_REQUIRE_GPU").is_none(),
            "LEGATUM_REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!("NOTE: no GPU adapter; the marks tests did not run");
    }
    gpu
}

/// The native overlay alone for a case, as device-px RGBA over the background.
fn native(gpu: &mut Headless, case: &Value) -> (Vec<u8>, usize, usize) {
    let dpr = case["dpr"].as_f64().unwrap();
    let (w, h) = (
        (case["w"].as_f64().unwrap() * dpr).round() as u32,
        (case["h"].as_f64().unwrap() * dpr).round() as u32,
    );
    let cam = Camera {
        center: [
            case["cam"]["x"].as_f64().unwrap() as f32,
            case["cam"]["y"].as_f64().unwrap() as f32,
        ],
        zoom: (case["cam"]["zoom"].as_f64().unwrap() * dpr) as f32,
    };
    let marks: Marks = serde_json::from_value(case["marks"].clone()).unwrap();
    let mut overlay = Overlay::new(Some(common::art()), dpr);
    overlay.set(marks);
    let (mesh, quads) = overlay.frame(&cam).expect("built");
    // The screen's dark edge comes with painted land: a chunk of bare background stands in for it.
    gpu.set_chunks(&if case["marks"]["vignette"] == json!(true) {
        vec![bare_land()]
    } else {
        Vec::new()
    });
    gpu.set_sprites(&badges(case, &cam, dpr, (w, h)));
    gpu.set_overlay(&mesh, &quads);
    let rgba = gpu.render(&Mesh::default(), &cam, w, h);
    (rgba, w as usize, h as usize)
}

/// Painted land in the background's one colour, over every camera here.
fn bare_land() -> Painted {
    let [r, g, b, a] = palette::BACKGROUND;
    let mut pixels = tiny_skia::Pixmap::new(8, 8).unwrap();
    pixels.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
    Painted {
        pixels: Arc::new(pixels),
        rect: [-1e4, -1e4, 1e4, 1e4],
    }
}

/// The natural wonders' badges of a case (`wonders`, with units resting on `units`), without the units themselves.
fn badges(case: &Value, cam: &Camera, dpr: f64, (w, h): (u32, u32)) -> Vec<SpriteQuad> {
    let Some(wonders) = case["marks"]["wonders"].as_array() else {
        return Vec::new();
    };
    let mut view = common::view(SAVE);
    for t in view.tiles.iter_mut() {
        t.wonder = None;
    }
    for one in wonders {
        let at: Hex = serde_json::from_value(one["hex"].clone()).unwrap();
        let i = view.index(at).unwrap();
        let tile = &mut view.tiles[i];
        tile.wonder = serde_json::from_value(one["wonder"].clone()).unwrap();
        tile.explored = true;
        tile.visible = one["visible"] == json!(true);
    }
    view.cities.clear();
    let unit = view.units[0].clone();
    let posts: Vec<Hex> = serde_json::from_value(case["marks"]["units"].clone()).unwrap();
    view.units = posts
        .into_iter()
        .map(|pos| {
            let mut u = unit.clone();
            u.pos = pos;
            u
        })
        .collect();
    let mut pieces = Pieces::new(common::art(), dpr, false);
    pieces.update(&view);
    let (w, h) = (w as f32, h as f32);
    let placed = pieces.placed(cam, w, h);
    let quads = pieces.visible(cam, w, h);
    assert_eq!(placed.len(), quads.len());
    let badge = |p: &Placed| matches!(p.piece, Piece::Wonder(_));
    placed
        .iter()
        .zip(quads)
        .filter(|(p, _)| badge(p))
        .map(|(_, q)| q)
        .collect()
}

#[test]
fn marks_match_the_web_map() {
    let Some(mut gpu) = gpu() else { return };
    assert!(
        common::art().pieces.faces.is_some(),
        "app/public/terrain/fonts is missing a face"
    );
    let lines: Vec<&str> = include_str!("fixtures/marks-web.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(
        lines.len() >= 2 && lines.len().is_multiple_of(2),
        "cases come in pairs"
    );
    let bg = palette::BACKGROUND;
    let mut failures = Vec::new();
    for (n, pair) in lines.chunks(2).enumerate() {
        let case: Value = serde_json::from_str(pair[0]).unwrap();
        let name = case["name"].as_str().unwrap();
        let t = Instant::now();
        let (rgba, w, h) = native(&mut gpu, &case);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if let Ok(dir) = std::env::var("MARKS_DUMP") {
            std::fs::write(format!("{dir}/native_{n}.rgba"), &rgba).unwrap();
        }
        let p: Vec<&str> = pair[1].split(' ').collect();
        assert_eq!(p[0], "blocks");
        let at = |i: usize| p[i].parse::<usize>().unwrap();
        let (x0, y0, x1, y1) = (at(1), at(2), at(3), at(4));
        assert!(x1 <= w && y1 <= h, "{name}: the crop fits the frame");
        let web: Vec<u8> = (0..p[5].len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&p[5][i..i + 2], 16).unwrap())
            .collect();
        let (mut sum, mut worst, mut k) = (0.0f64, 0.0f64, 0);
        for by in (y0..y1).step_by(8) {
            for bx in (x0..x1).step_by(8) {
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
        // Outside the web's marks the native frame is bare background.
        let mut stray = 0;
        for y in 0..h {
            for x in 0..w {
                if x >= x0 && x < x1 && y >= y0 && y < y1 {
                    continue;
                }
                let i = 4 * (y * w + x);
                if (0..3).any(|c| (rgba[i + c] as i32 - bg[c] as i32).abs() > 2) {
                    stray += 1;
                }
            }
        }
        let mean = sum / k as f64;
        eprintln!(
            "{name}: {k} blocks, mean {mean:.2}, worst {worst:.1}, {stray} stray px, {ms:.1} ms"
        );
        if mean > 1.5 || worst > 24.0 || stray > 0 {
            failures.push(format!(
                "{name}: mean {mean:.2}, worst block {worst:.1}, {stray} stray px"
            ));
        }
    }
    assert!(failures.is_empty(), "off the web map: {failures:?}");
}

fn offset_index(view: &PlayerView, i: usize) -> Hex {
    let w = view.width as usize;
    Hex::from_offset((i % w) as i32, (i / w) as i32)
}

/// The cases of `fixtures/marks-web.txt`, worked out from the save as the native session would.
fn cases() -> Vec<Value> {
    use legatum_client::{intent::enemy_at, preview_route, reach_tiles};
    let view = common::view(SAVE);
    let mut own: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.military && u.max_moves >= 2)
        .collect();
    own.sort_by_key(|u| u.id);
    // A unit with a route of three turns or more to a tile 5 to 8 tiles away.
    let mut chosen = None;
    'units: for u in &own {
        if reach_tiles(&view, u, None).len() < 4 {
            continue;
        }
        let mut targets: Vec<Hex> = (0..view.tiles.len())
            .map(|i| offset_index(&view, i))
            .filter(|t| (5..=8).contains(&t.distance(u.pos)))
            .collect();
        targets.sort_by_key(|t| (std::cmp::Reverse(t.distance(u.pos)), t.q, t.r));
        for t in targets {
            let r = preview_route(&view, &[], u.id, t);
            if r.path.is_some() && r.turns >= 3 && !r.attack {
                chosen = Some((*u, t, r));
                break 'units;
            }
        }
    }
    let (unit, target, route) = chosen.expect("a unit with a long route");
    let reach: Vec<Hex> = reach_tiles(&view, unit, None)
        .into_iter()
        .map(|i| offset_index(&view, i))
        .collect();
    // Another unit, one tile or more away, with a pending move to the farthest tile it reaches.
    let other = own
        .iter()
        .find(|u| u.id != unit.id && u.pos.distance(unit.pos) >= 2)
        .expect("another unit");
    let far = reach_tiles(&view, other, None)
        .into_iter()
        .map(|i| offset_index(&view, i))
        .max_by_key(|t| (t.distance(other.pos), t.q, t.r))
        .expect("somewhere to go");
    let marks = Marks {
        advisor: None,
        selected: Some(unit.pos),
        reach: reach.clone(),
        reach_from: Some(unit.pos),
        route: Some(Route {
            from: unit.pos,
            steps: route
                .steps
                .iter()
                .map(|s| RouteStep {
                    hex: s.hex,
                    turn: s.turn,
                    ends_turn: s.ends_turn,
                })
                .collect(),
            attack: false,
            confirm: true,
        }),
        pending: vec![PendingLine {
            from: other.pos,
            to: far,
            attack: enemy_at(&view, far),
        }],
        ..Marks::default()
    };
    let mid = |a: Hex, b: Hex| {
        let (pa, pb) = (
            legatum_render::geom::hex_center(a),
            legatum_render::geom::hex_center(b),
        );
        json!({ "x": (pa[0] + pb[0]) / 2.0, "y": (pa[1] + pb[1]) / 2.0 })
    };
    let with_map = |m: &Marks| {
        let mut v = serde_json::to_value(m).unwrap();
        v["width"] = view.width.into();
        v["height"] = view.height.into();
        v
    };
    let mut first = mid(unit.pos, target);
    first["zoom"] = 1.2.into();
    // The same unit with its route ordered (no tap waiting), zoomed out on a phone's dense screen.
    let mut ordered = marks.clone();
    if let Some(r) = &mut ordered.route {
        r.confirm = false;
    }
    let mut second = mid(unit.pos, target);
    second["zoom"] = 0.8.into();
    // The Settle lens with no founder on the map: sites scored for a stand-in Settler at the capital, the top three
    // ringed, the ones out of sight fainter; around the capital, and closer in on a dense screen.
    let settle = Marks {
        settle: settle_marks(&view),
        ..Marks::default()
    };
    assert!(
        settle.settle.iter().any(|s| s.rank.is_some()) && settle.settle.iter().any(|s| s.faded),
        "ranked and faded sites"
    );
    let capital = view
        .cities
        .iter()
        .find(|c| c.owner == view.me && c.is_capital)
        .expect("a capital");
    let ranked = settle
        .settle
        .iter()
        .find(|s| s.rank == Some(1))
        .expect("a best site");
    let mut third = mid(capital.pos, ranked.hex);
    third["zoom"] = 0.6.into();
    let mut fourth = mid(ranked.hex, ranked.hex);
    fourth["zoom"] = 1.1.into();
    // Every variant the lens draws, forced where the save has none: Rome's Colonia sites (gilt rings and badges) on
    // the top three, one of them out of sight (the fainter gilt), and the deepest bands round them.
    let mut forced = settle.clone();
    for (i, site) in forced.settle.iter_mut().enumerate() {
        if site.rank.is_some() {
            site.colonia = true;
            site.faded = site.rank == Some(2);
        } else if site.hex.distance(ranked.hex) <= 3 {
            site.band = if i % 2 == 0 {
                SiteBand::Great
            } else {
                SiteBand::Exceptional
            };
        }
    }
    let mut fifth = mid(ranked.hex, ranked.hex);
    fifth["zoom"] = 0.9.into();
    let mut sixth = mid(capital.pos, ranked.hex);
    sixth["zoom"] = 0.45.into();
    // A base in the map's corner: a Bomber's ring (solid) and a Fighter's (dashed) stop at the map's edge.
    let base = Hex::from_offset(3, 3);
    let air = Marks {
        air: Some(AirMarks {
            center: base,
            size: (view.width, view.height),
            rings: vec![
                AirRingMark {
                    radius: 8,
                    guard: false,
                },
                AirRingMark {
                    radius: 5,
                    guard: true,
                },
            ],
            candidates: Vec::new(),
            hot: None,
            attack: false,
            colour: [154, 51, 34, 255],
            labels: Vec::new(),
            raised: false,
        }),
        ..Marks::default()
    };
    let mut seventh = mid(base, base);
    seventh["zoom"] = 0.6.into();
    // A camp in sight and one only remembered, at a phone's opening zoom.
    let camps = Marks {
        camps: vec![
            CampMark {
                hex: Hex::from_offset(10, 10),
                visible: true,
            },
            CampMark {
                hex: Hex::from_offset(12, 10),
                visible: false,
            },
        ],
        ..Marks::default()
    };
    let mut eighth = mid(Hex::from_offset(10, 10), Hex::from_offset(12, 10));
    eighth["zoom"] = 1.2.into();
    // The natural wonders' badges: one of each yield, one remembered, one under a unit; then zoomed out.
    let mut wonders = with_map(&Marks::default());
    wonders["wonders"] = [
        (10, 10, "MountFuji", true),
        (12, 10, "Uluru", true),
        (10, 12, "GiantsCauseway", false),
        (12, 12, "HaLongBay", true),
    ]
    .map(|(c, r, w, v)| json!({ "hex": Hex::from_offset(c, r), "wonder": w, "visible": v }))
    .into_iter()
    .collect();
    wonders["units"] = json!([Hex::from_offset(12, 12)]);
    let mut ninth = mid(Hex::from_offset(10, 10), Hex::from_offset(12, 12));
    ninth["zoom"] = 1.2.into();
    let mut tenth = ninth.clone();
    tenth["zoom"] = 0.45.into();
    // The screen's dark edge, on a phone's shape.
    let mut edge = with_map(&Marks::default());
    edge["vignette"] = true.into();
    vec![
        json!({ "name": "preview-z1.2-dpr1", "cam": first, "w": 1000, "h": 700, "dpr": 1, "marks": with_map(&marks) }),
        json!({ "name": "ordered-z0.8-dpr2", "cam": second, "w": 600, "h": 420, "dpr": 2, "marks": with_map(&ordered) }),
        json!({ "name": "settle-z0.6-dpr1", "cam": third, "w": 1000, "h": 700, "dpr": 1, "marks": with_map(&settle) }),
        json!({ "name": "settle-z1.1-dpr2", "cam": fourth, "w": 500, "h": 360, "dpr": 2, "marks": with_map(&settle) }),
        json!({ "name": "colonia-z0.9-dpr2", "cam": fifth, "w": 700, "h": 500, "dpr": 2, "marks": with_map(&forced) }),
        json!({ "name": "settle-compact-z0.45-dpr1", "cam": sixth, "w": 900, "h": 600, "dpr": 1, "marks": with_map(&settle) }),
        json!({ "name": "air-rings-at-the-edge-z0.6-dpr1", "cam": seventh, "w": 640, "h": 560, "dpr": 1, "marks": with_map(&air) }),
        json!({ "name": "camps-z1.2-dpr2", "cam": eighth, "w": 240, "h": 140, "dpr": 2, "marks": with_map(&camps) }),
        json!({ "name": "wonder-badges-z1.2-dpr2", "cam": ninth, "w": 260, "h": 240, "dpr": 2, "marks": wonders }),
        json!({ "name": "wonder-badges-far-z0.45-dpr2", "cam": tenth, "w": 160, "h": 140, "dpr": 2, "marks": wonders }),
        json!({ "name": "vignette-dpr1", "cam": tenth, "w": 192, "h": 416, "dpr": 1, "marks": edge }),
    ]
}

/// The Settle lens's marks for the view with no founder selected, as the native session lists them (`lens.rs`).
fn settle_marks(view: &PlayerView) -> Vec<SettleMark> {
    use legatum_client::lens::{Lens, settle_sites};
    let sites = settle_sites(view, Lens::Settle, None, &[]);
    let mut out: Vec<(usize, SettleMark)> = sites
        .sites
        .iter()
        .filter_map(|s| {
            let i = view.index(s.pos)?;
            let t = &view.tiles[i];
            (t.explored && t.terrain.is_some()).then_some((
                i,
                SettleMark {
                    hex: s.pos,
                    band: s.band,
                    rank: s.rank,
                    colonia: s.colonia,
                    faded: !t.visible,
                },
            ))
        })
        .collect();
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, m)| m).collect()
}

#[test]
#[ignore]
fn print_cases() {
    if std::env::var_os("MARKS_CASES").is_none() {
        return;
    }
    for c in cases() {
        println!("{c}");
    }
}

/// Selecting units, previewing and ordering moves redraws only the overlay: no chunk is painted or uploaded again,
/// and the frame stays the same land.
#[test]
fn changing_the_marks_repaints_no_chunk() {
    let Some(mut gpu) = gpu() else { return };
    let view = common::view(SAVE);
    let art = common::art();
    let (w, h) = (900u32, 600u32);
    let unit = view
        .units
        .iter()
        .find(|u| u.owner == view.me && u.max_moves > 0)
        .unwrap();
    let (c, r) = unit.pos.to_offset();
    let cam = Camera::on_tile(c, r, 1.2);
    let mut chunks = Chunks::new(&view, art.clone(), 1.0, false);
    let mut overlay = Overlay::new(Some(art), 1.0);
    let frame = |chunks: &mut Chunks, overlay: &mut Overlay, gpu: &mut Headless| {
        let shown = chunks.visible(&cam, w as f32, h as f32);
        gpu.set_chunks(&shown);
        let rebuilt = overlay.frame(&cam).map(|(mesh, quads)| {
            let n = mesh.indices.len() + quads.len();
            gpu.set_overlay(&mesh, &quads);
            n
        });
        gpu.render(&Mesh::default(), &cam, w, h);
        rebuilt
    };
    frame(&mut chunks, &mut overlay, &mut gpu);
    frame(&mut chunks, &mut overlay, &mut gpu);
    let (paints, uploads) = (chunks.paints(), gpu.renderer().chunk_uploads());
    assert!(paints > 0 && uploads > 0, "the land is painted and shown");
    let own: Vec<_> = view.units.iter().filter(|u| u.owner == view.me).collect();
    for (i, u) in own.iter().take(8).enumerate() {
        let reach: Vec<Hex> = legatum_client::reach_tiles(&view, u, None)
            .into_iter()
            .map(|t| offset_index(&view, t))
            .collect();
        let to = reach.last().copied().unwrap_or(u.pos);
        assert!(overlay.set(Marks {
            advisor: None,
            selected: Some(u.pos),
            reach,
            reach_from: Some(u.pos),
            route: Some(Route {
                from: u.pos,
                steps: vec![RouteStep {
                    hex: to,
                    turn: 1,
                    ends_turn: true,
                }],
                attack: false,
                confirm: i % 2 == 0,
            }),
            pending: Vec::new(),
            ..Marks::default()
        }));
        let t = Instant::now();
        let rebuilt = frame(&mut chunks, &mut overlay, &mut gpu);
        assert!(rebuilt.is_some_and(|n| n > 0), "the overlay redraws");
        eprintln!(
            "marks {i}: frame with a new overlay {:.2} ms",
            t.elapsed().as_secs_f64() * 1e3
        );
        assert_eq!(chunks.paints(), paints, "no chunk painted again");
        assert_eq!(
            gpu.renderer().chunk_uploads(),
            uploads,
            "no chunk uploaded again"
        );
    }
    assert!(overlay.set(Marks::default()));
    assert!(frame(&mut chunks, &mut overlay, &mut gpu).is_some());
    assert_eq!(chunks.paints(), paints);
    assert_eq!(gpu.renderer().chunk_uploads(), uploads);
}

/// A turn can bring many repainted chunks back in one frame. With a budget, each frame uploads at most that many
/// and shows the older paintings of the rest until their turn; without, the frame takes them all at once.
#[test]
fn chunk_uploads_are_bounded_per_frame() {
    let Some(mut gpu) = gpu() else { return };
    let (w, h) = (1170u32, 2532u32);
    let cam = Camera {
        center: [1000.0, 1000.0],
        zoom: 1.0,
    };
    let layer = |seed: u8| -> Vec<Painted> {
        (0..18)
            .map(|i| {
                let mut pm = tiny_skia::Pixmap::new(512, 512).unwrap();
                pm.fill(tiny_skia::Color::from_rgba8(seed, i as u8 * 9, 90, 255));
                let (x, y) = ((i % 3) as f32 * 512.0, (i / 3) as f32 * 512.0);
                Painted {
                    rect: [x, y, x + 512.0, y + 512.0],
                    pixels: Arc::new(pm),
                }
            })
            .collect()
    };
    let draw = |gpu: &mut Headless, chunks: &[Painted]| {
        let t = Instant::now();
        gpu.set_chunks(chunks);
        gpu.render(&Mesh::default(), &cam, w, h);
        t.elapsed().as_secs_f64() * 1e3
    };
    // Warm up the target and the pipeline.
    draw(&mut gpu, &[]);
    draw(&mut gpu, &[]);
    let idle = draw(&mut gpu, &[]);

    // Unbounded: a turn's 18 repainted chunks all in one frame.
    let first = layer(10);
    let all_at_once = draw(&mut gpu, &first);
    assert_eq!(gpu.renderer().chunk_uploads(), 18);

    // Bounded: the next repaint of the same places, 2 a frame, the older paintings shown meanwhile.
    gpu.renderer().set_chunk_budget(Some(2));
    let second = layer(200);
    let mut frames = Vec::new();
    while !gpu.renderer().chunks_current(&second) {
        let before = gpu.renderer().chunk_uploads();
        frames.push(draw(&mut gpu, &second));
        assert!(gpu.renderer().chunk_uploads() - before <= 2);
        assert!(frames.len() <= 9, "every chunk arrives in 9 frames");
    }
    assert_eq!(frames.len(), 9);
    assert_eq!(gpu.renderer().chunk_uploads(), 36);
    let worst = frames.iter().cloned().fold(0.0, f64::max);
    eprintln!(
        "frame with no new chunk {idle:.1} ms; 18 new chunks at once {all_at_once:.1} ms; \
         2 a frame: worst {worst:.1} ms over {} frames",
        frames.len()
    );
}

#[test]
fn a_seal_is_a_png_of_the_factions_glyph() {
    let terrain = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let png =
        legatum_render::pieces::art::seal_png(&terrain, legatum_core::Faction::Switzerland, 48)
            .expect("the Swiss seal");
    assert_eq!(&png[1..4], b"PNG");
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (48, 48));
    assert!(img.pixels().any(|p| p[3] > 200), "the glyph is drawn");
}
