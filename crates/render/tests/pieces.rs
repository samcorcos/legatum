//! Units and city banners (`legatum_render::pieces`) against the web map's own drawing of them.
//! `fixtures/pieces-web-blocks.txt` holds, for crops of the p892 save seen from col 20 row 23 at zoom 1.2 (1200x800,
//! dpr 1) around four city banners and a few units, the mean colour of every 8x8 block of the web map's canvas
//! (`tools/render-golden/web-map.cjs`, then `tools/render-golden/blocks.py --crops`). The native frame (painted land
//! plus pieces) is rendered offscreen for the same camera. The land under the pieces differs a little from the
//! web's, so the bound is on the mean and the worst block of each crop. Needs a GPU adapter (lavapipe will do):
//! without one it says so and passes, unless LEGATUM_REQUIRE_GPU is set. The banners are lettered with the faces in
//! `app/public/terrain/fonts`.
//! Lines named `air_*` are crops of `p892-sea-rect-t141-air` (the same save with aircraft in Thun and Bern, Thun
//! marked an original capital so its badge sits beside the capital seal), held to the web's wing badge on the banner
//! edge.
//! `PIECES_DUMP=<file.rgba>` writes the native frame (`<file>.air.rgba` the air save's).

mod common;

use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

use legatum_render::pieces::{Piece, SpriteQuad};
use legatum_render::{Camera, Chunks, Headless, Pieces, build_with, work};

fn composite_quads(quads: &[SpriteQuad], cam: &Camera, w: u32, h: u32) -> tiny_skia::Pixmap {
    let mut canvas = tiny_skia::Pixmap::new(w, h).unwrap();
    for q in quads {
        let [x0, y0] = cam.world_to_screen(q.rect[0], q.rect[1], w as f32, h as f32);
        let [x1, y1] = cam.world_to_screen(q.rect[2], q.rect[3], w as f32, h as f32);
        let sx = (x1 - x0) / q.pixels.width() as f32;
        let sy = (y1 - y0) / q.pixels.height() as f32;
        let paint = tiny_skia::PixmapPaint {
            opacity: q.alpha,
            quality: tiny_skia::FilterQuality::Nearest,
            ..Default::default()
        };
        canvas.draw_pixmap(
            0,
            0,
            tiny_skia::Pixmap::as_ref(&q.pixels),
            &paint,
            tiny_skia::Transform::from_row(sx, 0.0, 0.0, sy, x0, y0),
            None,
        );
    }
    canvas
}

#[test]
fn units_and_banners_match_the_web_map() {
    let Some(mut gpu) = Headless::new() else {
        assert!(
            std::env::var_os("LEGATUM_REQUIRE_GPU").is_none(),
            "LEGATUM_REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!("NOTE: no GPU adapter; the pieces golden did not run");
        return;
    };
    let art = common::art();
    assert!(
        art.pieces.faces.is_some(),
        "app/public/terrain/fonts is missing a face"
    );
    let (w, h) = (1200u32, 800u32);
    let cam = Camera::on_tile(20, 23, 1.2);
    let mut frame = |save: &str, dump: &str| {
        let view = common::view(save);
        let mut chunks = Chunks::new(&view, art.clone(), 1.0, false);
        let mut pieces = Pieces::new(art.clone(), 1.0, false);
        pieces.update(&view);
        gpu.set_chunks(&chunks.visible(&cam, w as f32, h as f32));
        let quads = pieces.visible(&cam, w as f32, h as f32);
        assert!(quads.len() >= 15, "only {} pieces drawn", quads.len());
        gpu.set_sprites(&quads);
        let rgba = gpu.render(&build_with(&view, true), &cam, w, h);
        if let Ok(path) = std::env::var("PIECES_DUMP") {
            std::fs::write(format!("{path}{dump}"), &rgba).unwrap();
        }
        rgba
    };
    let plain = frame("p892-sea-rect-t141", "");
    let air = frame("p892-sea-rect-t141-air", ".air.rgba");
    // Banners: the land under them and the text's antialiasing. Units: the figures are resampled from the 256 px
    // paintings differently and the web draws them at fractional positions, so their edges differ by a pixel.
    let bounds = |unit: bool| if unit { (6.5, 18.0) } else { (3.0, 12.0) };
    let mut failures = Vec::new();
    for line in include_str!("fixtures/pieces-web-blocks.txt")
        .lines()
        .filter(|l| !l.is_empty())
    {
        let p: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| p[i].parse::<usize>().unwrap();
        let (name, x0, y0, x1, y1) = (p[0], n(1), n(2), n(3), n(4));
        let rgba = if name.starts_with("air_") {
            &air
        } else {
            &plain
        };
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
                            s += rgba[4 * (y * w as usize + x) + c] as u32;
                        }
                    }
                    d = d.max((s as f64 / 64.0 - web[3 * k + c] as f64).abs());
                }
                sum += d;
                worst = worst.max(d);
                k += 1;
            }
        }
        let mean = sum / k as f64;
        eprintln!("{name}: mean {mean:.2}, worst {worst:.1}");
        let (mean_bound, worst_bound) = bounds(name.contains("unit"));
        if mean > mean_bound || worst > worst_bound {
            failures.push(format!("{name}: mean {mean:.2}, worst block {worst:.1}"));
        }
    }
    assert!(failures.is_empty(), "off the web map: {failures:?}");
}

/// The app paints pieces off the drawing thread, so a banner that changes shows its last painting until the new one is
/// back. Renders that paint at once (every other test here) cannot see the gap.
#[test]
fn a_banner_stays_up_while_its_changes_paint() {
    let (w, h) = (1200.0, 800.0);
    let cam = Camera::on_tile(20, 23, 1.2);
    let mut view = common::view("p892-sea-rect-t141");
    for c in &mut view.cities {
        (c.hp, c.walls_max_hp, c.walls_hp) = (c.max_hp, 100, 100);
    }
    let mut pieces = Pieces::new(common::art(), 1.0, true);
    let mut show = |view: &legatum_core::view::PlayerView, settle: bool, what: &str| {
        pieces.update(view);
        let all = pieces.placed(&cam, w, h);
        let banners = all
            .iter()
            .filter(|p| matches!(p.piece, Piece::Banner(_)))
            .count();
        assert!(banners >= 4, "only {banners} banners in the frame");
        let first = pieces.visible(&cam, w, h).len();
        if !settle {
            assert_eq!(first, all.len(), "{what}: a piece is missing");
        }
        while !pieces.settled() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            pieces.visible(&cam, w, h);
        }
    };
    show(&view, true, "first paint");
    view.cities.iter_mut().for_each(|c| c.walls_hp = 60);
    show(&view, false, "the first hit on the Walls");
    view.cities.iter_mut().for_each(|c| c.walls_hp = 0);
    show(&view, false, "the Walls fall");
    view.cities.iter_mut().for_each(|c| c.hp = 40);
    show(&view, false, "the city is hurt");
    view.cities.iter_mut().for_each(|c| c.population += 1);
    show(&view, false, "a new turn's population");
}

/// So does a piece whose owner, Walls, rank or posture changed: the same city or unit as it last looked.
#[test]
fn a_captured_city_and_a_promoted_unit_stay_up_while_they_repaint() {
    let (w, h) = (1200.0, 800.0);
    // Banners and miniatures, then seals and roundels.
    for zoom in [1.2, 0.4] {
        let cam = Camera::on_tile(20, 23, zoom);
        let mut view = common::view("p892-sea-rect-t141");
        view.cities.iter_mut().for_each(|c| c.walls = false);
        for u in &mut view.units {
            (u.level, u.fortify) = (0, 0);
        }
        let mut pieces = Pieces::new(common::art(), 1.0, true);
        let mut last: Vec<Piece> = Vec::new();
        let mut show = |view: &legatum_core::view::PlayerView, what: &str| {
            pieces.update(view);
            let all: Vec<Piece> = pieces
                .placed(&cam, w, h)
                .into_iter()
                .map(|p| p.piece)
                .collect();
            let shown = pieces.visible(&cam, w, h).len();
            if !last.is_empty() {
                assert_ne!(all, last, "{what} at {zoom}: nothing changed");
                assert_eq!(shown, all.len(), "{what} at {zoom}: a piece is missing");
            }
            last = all;
            while !pieces.settled() {
                std::thread::sleep(Duration::from_millis(5));
                pieces.visible(&cam, w, h);
            }
        };
        show(&view, "first paint");
        view.cities.iter_mut().for_each(|c| c.population += 1);
        show(&view, "a new turn's population");
        for c in &mut view.cities {
            (c.walls, c.walls_level) = (true, 1);
        }
        show(&view, "new Walls");
        let taker = view.players.iter().find(|p| p.id != view.me).unwrap().id;
        view.cities.iter_mut().for_each(|c| c.owner = taker);
        show(&view, "a capture");
        view.units.iter_mut().for_each(|u| u.level = 1);
        show(&view, "a promotion");
        if zoom > 1.0 {
            view.units.iter_mut().for_each(|u| u.fortify = 1);
            show(&view, "digging in");
        }
    }
}

/// Units and banners never wait for the land: with every thread that paints it busy, they still come. The map tells
/// its first units are in only once a frame has shown them all.
#[test]
fn pieces_are_painted_ahead_of_the_land() {
    let (w, h) = (1200.0, 800.0);
    let cam = Camera::on_tile(20, 23, 1.2);
    let view = common::view("p892-sea-rect-t141");
    let mut pieces = Pieces::new(common::art(), 1.0, true);
    assert!(!pieces.arrived(), "no frame yet");
    pieces.update(&view);
    let land = Arc::new(Mutex::new(()));
    let busy = land.lock().unwrap();
    for _ in 0..rayon::current_num_threads() * 2 {
        let land = land.clone();
        work::spawn(move || drop(land.lock()));
    }
    let all = pieces.placed(&cam, w, h).len();
    assert!(all >= 15, "only {all} pieces");
    let started = Instant::now();
    loop {
        let shown = pieces.visible(&cam, w, h).len();
        assert_eq!(pieces.arrived(), shown == all);
        if shown == all {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{shown} of {all} pieces: the rest wait for the land"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(busy);
    pieces.visible(&Camera::on_tile(5, 5, 1.2), w, h);
    assert!(pieces.arrived(), "it stays so");
}

/// The selected aircraft stands among its base's units (`aircraftAsUnit`), and a wing's answer this turn rides on its
/// badge.
#[test]
fn a_selected_aircraft_stands_on_its_base_and_a_wing_wears_its_answer() {
    let (w, h) = (1200.0, 800.0);
    let cam = Camera::on_tile(20, 23, 1.2);
    let view = common::view("p892-sea-rect-t141-air");
    let plane = view
        .aircraft
        .iter()
        .find(|a| a.owner == view.me)
        .expect("an aircraft");
    let base = view.cities.iter().find(|c| c.id == plane.city).unwrap().id;
    let mut pieces = Pieces::new(common::art(), 1.0, false);
    pieces.update(&view);
    let units = |pieces: &Pieces| {
        pieces
            .placed(&cam, w, h)
            .iter()
            .filter(|p| matches!(p.piece, Piece::Unit(_) | Piece::Pip(_)))
            .count()
    };
    let wing = |pieces: &Pieces| {
        pieces
            .placed(&cam, w, h)
            .into_iter()
            .find_map(|p| match p.piece {
                Piece::Wing(look) => Some(look),
                _ => None,
            })
            .expect("a wing badge")
    };
    let before = units(&pieces);
    assert_eq!(wing(&pieces).answer, None);
    assert!(pieces.set_air(Some(plane.id), vec![(base, "mark-move".into())]));
    assert_eq!(units(&pieces), before + 1);
    let answered = pieces
        .placed(&cam, w, h)
        .into_iter()
        .any(|p| matches!(&p.piece, Piece::Wing(l) if l.answer.as_deref() == Some("mark-move")));
    assert!(answered);
    assert!(
        !pieces.set_air(Some(plane.id), vec![(base, "mark-move".into())]),
        "nothing changed"
    );
    pieces.set_air(None, Vec::new());
    assert_eq!(units(&pieces), before);
}

/// The selected aircraft painted on its base is no garrison: a city with no health left still shows its population at
/// risk on its siege bar.
#[test]
fn a_selected_aircraft_does_not_garrison_its_base() {
    let (w, h) = (1200.0, 800.0);
    let mut view = common::view("p892-sea-rect-t141-air");
    let plane = view
        .aircraft
        .iter()
        .find(|a| a.owner == view.me)
        .expect("an aircraft")
        .clone();
    let city = view.cities.iter_mut().find(|c| c.id == plane.city).unwrap();
    city.hp = 0;
    city.detail.as_mut().unwrap().attacked_last_turn = true;
    let at = city.pos;
    view.units.retain(|u| u.pos != at);
    let cam = Camera {
        center: legatum_render::geom::hex_center(at),
        zoom: 1.2,
    };
    let mut pieces = Pieces::new(common::art(), 1.0, false);
    pieces.update(&view);
    let exposed = |pieces: &Pieces| {
        pieces
            .placed(&cam, w, h)
            .into_iter()
            .filter_map(|p| match p.piece {
                Piece::Bar(b) => Some(b.exposed),
                _ => None,
            })
            .max()
    };
    let before = exposed(&pieces);
    assert!(before.is_some_and(|n| n > 0), "{before:?}");
    pieces.set_air(Some(plane.id), Vec::new());
    assert_eq!(exposed(&pieces), before);
}

/// Zoomed out, a unit you could attack shows how strong it is in place of its rank badge, while keeping the gilt rim
/// at rank 5+.
#[test]
fn a_far_strength_mark_takes_the_rank_badges_place() {
    use legatum_render::pieces::units::{PipLook, paint_pip};
    let art = common::art();
    let paint = |rank: u8, has_strength: bool| {
        let look = PipLook {
            slug: None,
            color: [180, 40, 40],
            ink: [120, 20, 20],
            faction: None,
            barbarian: false,
            military: true,
            rank,
            hp: 100,
            has_strength,
        };
        paint_pip(&art.pieces, &look, 1.0).finish().0
    };
    assert!(paint(3, false).data() != paint(0, false).data());
    assert!(paint(3, true).data() == paint(0, true).data());
    // Rank 5+ keeps its gilt rim even when the strength mark replaces the badge.
    assert!(paint(5, true).data() != paint(0, true).data());
}

/// Zoomed out (0.3 zoom), a unit standing directly to the right must never cover part of a neighbour's stronger/weaker
/// mark: strength marks are placed and painted after all unit roundels.
#[test]
fn a_far_strength_mark_draws_over_a_neighbour_to_the_right() {
    use legatum_client::marks::StrengthMark;
    use legatum_core::hex::Hex;
    use legatum_core::types::{Faction, PlayerId, UnitId, UnitKind};
    use legatum_render::pieces::layout::Focus;
    use legatum_render::pieces::units::PIP_HALF;

    let mut view = common::view("p892-sea-rect-t141");
    // Clear cities and unrelated units around an open row so only our two adjacent units sit there.
    let (col_a, row_a) = (18, 18);
    let hex_a = Hex::from_offset(col_a, row_a);
    let hex_b = Hex::from_offset(col_a + 1, row_a);
    view.cities
        .retain(|c| c.pos.distance(hex_a) > 4 && c.pos.distance(hex_b) > 4);
    let template = view.units[0].clone();
    // Pick a blue/cool faction for unit B so its roundel is visually distinct from unit A's red stronger mark.
    let blue_owner = view
        .players
        .iter()
        .find(|p| {
            matches!(
                p.faction,
                Faction::Athens | Faction::Russia | Faction::Switzerland
            )
        })
        .map(|p| p.id)
        .unwrap_or(PlayerId(1));
    let mut unit_a = template.clone();
    unit_a.id = UnitId(9001);
    unit_a.owner = view.me;
    unit_a.kind = UnitKind::Knight;
    unit_a.military = true;
    unit_a.pos = hex_a;
    unit_a.hp = 100;
    unit_a.level = 0;
    let mut unit_b = template;
    unit_b.id = UnitId(9002);
    unit_b.owner = blue_owner;
    unit_b.kind = UnitKind::Spearman;
    unit_b.military = true;
    unit_b.pos = hex_b;
    unit_b.hp = 100;
    unit_b.level = 0;
    *view.units = vec![unit_a, unit_b];

    let mut pieces = Pieces::new(common::art(), 1.0, false);
    pieces.update(&view);
    pieces.set_focus(Focus {
        strength: vec![StrengthMark {
            unit: UnitId(9001),
            theirs: 36,
            yours: 18,
            neutral: false,
        }],
        ..Focus::default()
    });

    let (w, h) = (1000u32, 600u32);
    let cam = Camera::on_tile(col_a, row_a, 0.3);
    let placed = pieces.placed(&cam, w as f32, h as f32);
    let last_pip = placed
        .iter()
        .rposition(|p| matches!(p.piece, Piece::Pip(_)))
        .expect("two unit pips");
    let strength_idx = placed
        .iter()
        .position(|p| matches!(p.piece, Piece::Strength(s) if s.far))
        .expect("far strength mark");
    assert!(
        strength_idx > last_pip,
        "strength mark at index {strength_idx} must draw after last unit pip at {last_pip}"
    );

    // Composite every SpriteQuad in exact GPU draw order and verify the pixel where unit A's strength mark overlaps
    // unit B's roundel shows unit A's red strength chip rather than unit B's roundel.
    let quads = pieces.visible(&cam, w as f32, h as f32);
    let canvas = composite_quads(&quads, &cam, w, h);

    let [ax, ay] = cam.world_to_screen(
        legatum_render::geom::hex_center(hex_a)[0],
        legatum_render::geom::hex_center(hex_a)[1],
        w as f32,
        h as f32,
    );
    let [bx, by] = cam.world_to_screen(
        legatum_render::geom::hex_center(hex_b)[0],
        legatum_render::geom::hex_center(hex_b)[1],
        w as f32,
        h as f32,
    );
    // Unit A's strength chip is centred at (ax + PIP_HALF + 6, ay - PIP_HALF) with width ~12.8, height ~11.2.
    // At 0.3 zoom, unit B is ~18.7 px to the right with roundel radius PIP_HALF + 1 = 9 px, so (ax + 16, ay - 6)
    // lies inside BOTH unit A's red strength chip AND unit B's roundel.
    let (chip_cx, chip_cy) = (ax + (PIP_HALF + 6.0) as f32, ay - PIP_HALF as f32);
    let (sample_x, sample_y) = (
        (chip_cx + 2.0).round() as u32,
        (chip_cy + 2.0).round() as u32,
    );
    let dist_to_b = ((sample_x as f32 - bx).hypot(sample_y as f32 - by)) as f64;
    assert!(
        dist_to_b < PIP_HALF + 1.0,
        "sample ({sample_x}, {sample_y}) must lie inside unit B's roundel (dist={dist_to_b:.2}, B=({bx:.1}, {by:.1}))"
    );
    let px = canvas.pixel(sample_x, sample_y).unwrap();
    // Unpremultiply or check red dominance (red stronger chip A::BAD is #a83226 = rgb(168, 50, 38)).
    assert!(
        px.alpha() > 200
            && px.red() > 120
            && px.red() as i32 > px.green() as i32 + 50
            && px.red() as i32 > px.blue() as i32 + 50,
        "overlap pixel at ({sample_x}, {sample_y}) must show unit A's red strength mark on top of unit B's roundel, got rgba=({}, {}, {}, {})",
        px.red(),
        px.green(),
        px.blue(),
        px.alpha()
    );
}

/// In background-painting mode (native and painted-map web), the first frame that shows a far strength mark must
/// never fall back to the cached unmarked pip with its gold rank badge protruding beneath the synchronous strength
/// arrow: the first marked frame must match the settled frame pixel-for-pixel (arrow + rank 5+ gilt rim only).
#[test]
fn a_far_strength_mark_replaces_the_rank_badge_on_its_first_background_frame() {
    use legatum_client::marks::StrengthMark;
    use legatum_core::hex::Hex;
    use legatum_core::types::{PlayerId, UnitKind};
    use legatum_render::pieces::layout::Focus;

    let mut view = common::view("p892-sea-rect-t141");
    view.cities.clear();
    view.units.truncate(1);
    let u = &mut view.units[0];
    u.owner = PlayerId(1);
    u.kind = UnitKind::Knight;
    u.military = true;
    u.level = 5;
    u.hp = 100;
    u.pos = Hex::from_offset(18, 18);
    let unit_id = u.id;

    let (w, h) = (1000u32, 600u32);
    let cam = Camera::on_tile(18, 18, 0.3);
    let mut pieces = Pieces::new(common::art(), 1.0, true);
    pieces.update(&view);
    let mut unmarked_quads = pieces.visible(&cam, w as f32, h as f32);
    while !pieces.settled() {
        std::thread::sleep(Duration::from_millis(5));
        unmarked_quads = pieces.visible(&cam, w as f32, h as f32);
    }
    let unmarked_expected = pieces.placed(&cam, w as f32, h as f32).len();
    assert_eq!(
        unmarked_quads.len(),
        unmarked_expected,
        "unmarked unit pip (and any wonder badges) must be cached"
    );

    // Hold both `work::spawn_first` piece-painting workers on a barrier so any background repaint cannot finish
    // before we capture the first marked frame.
    let entered = Arc::new(Barrier::new(3));
    let release = Arc::new(Barrier::new(3));
    struct Release(Option<Arc<Barrier>>);
    impl Drop for Release {
        fn drop(&mut self) {
            if let Some(b) = self.0.take() {
                b.wait();
            }
        }
    }
    for _ in 0..2 {
        let entered = entered.clone();
        let release = release.clone();
        work::spawn_first(move || {
            entered.wait();
            release.wait();
        });
    }
    entered.wait();
    let guard = Release(Some(release));

    pieces.set_focus(Focus {
        strength: vec![StrengthMark {
            unit: unit_id,
            theirs: 36,
            yours: 18,
            neutral: false,
        }],
        ..Focus::default()
    });
    let first_quads = pieces.visible(&cam, w as f32, h as f32);
    drop(guard);

    let mut settled_quads = pieces.visible(&cam, w as f32, h as f32);
    while !pieces.settled() {
        std::thread::sleep(Duration::from_millis(5));
        settled_quads = pieces.visible(&cam, w as f32, h as f32);
    }
    assert_eq!(
        first_quads.len(),
        unmarked_expected + 1,
        "first marked frame must include the marked pip + strength chip"
    );
    assert_eq!(
        settled_quads.len(),
        unmarked_expected + 1,
        "settled marked frame must include the marked pip + strength chip"
    );

    let unmarked_canvas = composite_quads(&unmarked_quads, &cam, w, h);
    let first_canvas = composite_quads(&first_quads, &cam, w, h);
    let settled_canvas = composite_quads(&settled_quads, &cam, w, h);
    assert_ne!(
        first_canvas.data(),
        unmarked_canvas.data(),
        "marked frame must differ from the unmarked rank-badge frame"
    );
    let diff_pixels = first_canvas
        .pixels()
        .iter()
        .zip(settled_canvas.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        diff_pixels, 0,
        "first marked frame differed from settled frame by {diff_pixels} pixels (cached unmarked rank badge leaked under strength arrow)"
    );

    // Clearing the strength mark on a unit never seen unmarked before must also keep the pip on screen via kin
    // while the unmarked pip paints in the background.
    let mut fresh = Pieces::new(common::art(), 1.0, true);
    fresh.update(&view);
    fresh.set_focus(Focus {
        strength: vec![StrengthMark {
            unit: unit_id,
            theirs: 36,
            yours: 18,
            neutral: false,
        }],
        ..Focus::default()
    });
    let mut marked_only = fresh.visible(&cam, w as f32, h as f32);
    while !fresh.settled() {
        std::thread::sleep(Duration::from_millis(5));
        marked_only = fresh.visible(&cam, w as f32, h as f32);
    }
    assert_eq!(marked_only.len(), unmarked_expected + 1);

    let entered = Arc::new(Barrier::new(3));
    let release = Arc::new(Barrier::new(3));
    for _ in 0..2 {
        let entered = entered.clone();
        let release = release.clone();
        work::spawn_first(move || {
            entered.wait();
            release.wait();
        });
    }
    entered.wait();
    let guard = Release(Some(release));
    fresh.set_focus(Focus::default());
    let deselected = fresh.visible(&cam, w as f32, h as f32);
    drop(guard);
    assert_eq!(
        deselected.len(),
        unmarked_expected,
        "deselecting a unit first seen marked must keep its pip visible while the unmarked pip repaints"
    );
    while !fresh.settled() {
        std::thread::sleep(Duration::from_millis(5));
        fresh.visible(&cam, w as f32, h as f32);
    }
}

/// Before contact an empire wears no colour, emblem or Alpine Redoubt anywhere on the map, and the land it holds
/// repaints when it is met.
#[test]
fn an_empire_not_met_yet_is_grey_until_contact() {
    use legatum_core::types::{Faction, PlayerId};
    use legatum_render::palette;
    use legatum_render::pieces::Seats;
    use legatum_render::scene::Owners;
    use legatum_render::terrain::TerrainPainter;

    let met = common::view("p892-sea-rect-t141");
    // Seat 1 plays Switzerland too, so it wears a free faction's colour once met.
    let swiss = met
        .players
        .iter()
        .find(|p| p.faction == Faction::Switzerland && p.id != met.me)
        .unwrap()
        .clone();
    let mut unmet = met.clone();
    unmet.diplomacy.met.retain(|t| *t != swiss.team);
    unmet
        .diplomacy
        .relations
        .retain(|r| !r.between(swiss.team, met.team));
    assert!(met.tiles.iter().any(|t| t.owner == Some(swiss.id)));

    let nobody = PlayerId(200);
    let seats = Seats::of(&unmet);
    assert_eq!(seats.player_faction(swiss.id), None);
    assert_eq!(seats.color(swiss.id).rgb, seats.color(nobody).rgb);
    assert_eq!(Owners::of(&unmet).color(swiss.id), palette::UNKNOWN_OWNER);
    // Everyone else keeps the colours they wear once all are met.
    let after = Seats::of(&met);
    assert_eq!(after.player_faction(swiss.id), Some(Faction::Switzerland));
    assert_ne!(after.color(swiss.id).rgb, after.color(nobody).rgb);
    assert_eq!(seats.color(met.me).rgb, after.color(met.me).rgb);

    let mut painter = TerrainPainter::new(&unmet, common::art(), 1.0);
    assert!(painter.update(&unmet).is_empty());
    assert!(!painter.update(&met).is_empty());

    // A finished game hides nobody.
    unmet.finished = true;
    assert_eq!(
        Seats::of(&unmet).player_faction(swiss.id),
        Some(Faction::Switzerland)
    );
}
