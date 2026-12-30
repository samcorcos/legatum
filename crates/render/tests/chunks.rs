//! The chunk cache: painting on rayon's threads, showing the stand-in until a chunk is back, and repainting only
//! what a new view changed.

use std::path::PathBuf;
use std::sync::Arc;

use legatum_core::view::PlayerView;
use legatum_render::terrain::art::TerrainArt;
use legatum_render::{Camera, Chunks};

fn view() -> PlayerView {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let game = legatum_wasm::Game::from_save_json(
        &legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

#[test]
fn chunks_paint_in_the_background_and_repaint_only_on_change() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let art = Arc::new(TerrainArt::load(&dir).expect("terrain art"));
    let view = view();
    let mut chunks = Chunks::new(&view, art, 2.0, true);
    let (w, h) = (1200.0, 800.0);
    let city = view.cities.iter().find(|c| c.owner == view.me).unwrap();
    let (c, r) = city.pos.to_offset();
    let camera = Camera::on_tile(c, r, 1.2);

    // The first frame shows the stand-in at once and asks for the rest.
    let first = chunks.visible(&camera, w, h);
    assert!(!first.is_empty(), "the stand-in shows straight away");
    let standin = first.len();
    let mut shown = first;
    for _ in 0..2000 {
        if chunks.settled() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        shown = chunks.visible(&camera, w, h);
    }
    assert!(chunks.settled(), "the chunks came back");
    shown = if shown.len() > standin {
        shown
    } else {
        chunks.visible(&camera, w, h)
    };
    assert!(shown.len() > standin, "painted chunks over the stand-in");
    for p in &shown {
        assert_eq!((p.pixels.width(), p.pixels.height()), (512, 512));
    }

    // Nothing changed: the same paintings, nothing asked for.
    let again = chunks.visible(&camera, w, h);
    assert!(chunks.settled());
    assert_eq!(again.len(), shown.len());
    assert!(
        again
            .iter()
            .zip(&shown)
            .all(|(a, b)| Arc::ptr_eq(&a.pixels, &b.pixels))
    );

    // The same view again changes nothing either.
    chunks.update(&view);
    let mut after = chunks.visible(&camera, w, h);
    for _ in 0..2000 {
        if chunks.settled() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        after = chunks.visible(&camera, w, h);
    }
    // Taken in off this thread; once in, nothing was asked for again.
    assert!(chunks.settled(), "the view was taken in");
    let after_again = chunks.visible(&camera, w, h);
    assert!(chunks.settled(), "an unchanged view repaints nothing");
    assert!(
        after_again
            .iter()
            .zip(&after)
            .all(|(a, b)| Arc::ptr_eq(&a.pixels, &b.pixels))
    );
    assert!(
        after[standin..]
            .iter()
            .zip(&shown[standin..])
            .all(|(a, b)| Arc::ptr_eq(&a.pixels, &b.pixels))
    );
}

/// A copy of `view` with a few tiles near our capital changing hands (a turn's border growth, as far as the land
/// painter is concerned), and the world centre of the first.
fn turn_later(view: &PlayerView) -> (PlayerView, (i32, i32)) {
    let mut next = view.clone();
    let city = view.cities.iter().find(|c| c.owner == view.me).unwrap();
    let (c, r) = city.pos.to_offset();
    let w = view.width;
    let mut changed = 0;
    for dr in -3..=3 {
        for dc in -3..=3 {
            let (x, y) = (c + dc, r + dr);
            if x < 0 || y < 0 || x >= w || y >= view.height {
                continue;
            }
            let t = &mut next.tiles[(y * w + x) as usize];
            if t.explored && t.owner.is_none() {
                t.owner = Some(view.me);
                changed += 1;
            }
        }
    }
    assert!(changed > 0, "some unowned tiles near the capital");
    (next, (c, r))
}

#[test]
fn a_new_view_never_waits_for_a_paint_in_flight() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let art = Arc::new(TerrainArt::load(&dir).expect("terrain art"));
    let view = view();
    let (next, (c, r)) = turn_later(&view);
    let (w, h) = (1200.0, 800.0);
    // Zoomed in: the dense chunks that take longest to paint.
    let camera = Camera::on_tile(c, r, 2.4);

    let mut chunks = Chunks::new(&view, art.clone(), 2.0, true);
    chunks.visible(&camera, w, h);
    assert!(!chunks.settled(), "chunks are painting");
    // Every worker is busy with a first paint: the new view must still come back at once.
    let mut slowest = std::time::Duration::ZERO;
    for _ in 0..3 {
        let t = std::time::Instant::now();
        chunks.update(&next);
        chunks.visible(&camera, w, h);
        slowest = slowest.max(t.elapsed());
    }
    eprintln!("update + frame while painting: slowest {slowest:?}");
    assert!(
        slowest < std::time::Duration::from_millis(15),
        "taking a new view blocked the caller for {slowest:?}"
    );
    for _ in 0..4000 {
        chunks.visible(&camera, w, h);
        if chunks.settled() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(chunks.settled(), "the chunks and the new view came back");
    let shown = chunks.visible(&camera, w, h);

    // What is on screen is the new view, painted as a painter that only ever saw it paints it.
    let mut fresh = Chunks::new(&next, art, 2.0, false);
    let want = fresh.visible(&camera, w, h);
    assert_eq!(shown.len(), want.len());
    for (a, b) in shown.iter().zip(&want) {
        assert_eq!(a.rect, b.rect);
        assert!(
            a.pixels.data() == b.pixels.data(),
            "chunk at {:?} is not the new view's painting",
            a.rect
        );
    }
}

/// How much of the map a real turn makes repaint: `cargo test --release --test chunks turns -- --ignored --nocapture`
/// plays a few turns of the p893 save (the AI moves, the human submits nothing) and prints, per turn, the time to take
/// the view in (off the drawing thread) and the chunks it staled at a mid zoom, out of the map's.
#[test]
#[ignore]
fn what_a_turn_repaints() {
    use legatum_render::terrain::{LEVELS, TerrainPainter, chunk_world};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut game = legatum_wasm::Game::from_save_json(
        &legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let me = game.first_human().unwrap_or(0);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let art = Arc::new(TerrainArt::load(&dir).expect("terrain art"));
    let mut painter = TerrainPainter::new(&game.player_view(me).unwrap(), art, 2.0);
    let level = 5;
    let b = painter.bounds();
    let cw = chunk_world(level);
    let all = ((b[2] - b[0]) / cw).ceil() * ((b[3] - b[1]) / cw).ceil();
    for turn in 0..6 {
        game.end_turn_json("").unwrap();
        let view = game.player_view(me).unwrap();
        let t = std::time::Instant::now();
        let mut next = painter.clone();
        let cloned = t.elapsed();
        let rects = next.update(&view);
        let took = t.elapsed();
        let whole = rects.iter().any(|r| r[2] - r[0] >= b[2] - b[0] - 1.0);
        let (nx, ny) = (
            ((b[2] - b[0]) / cw).ceil() as i32,
            ((b[3] - b[1]) / cw).ceil() as i32,
        );
        let stale = TerrainPainter::stale_chunks(&rects, level)
            .into_iter()
            .filter(|&(x, y)| {
                x >= (b[0] / cw).floor() as i32
                    && y >= (b[1] / cw).floor() as i32
                    && x <= nx
                    && y <= ny
            })
            .count();
        eprintln!(
            "turn {turn}: clone {cloned:?}, take in {took:?}; {} rects{}, {stale} of {all} chunks at level {level} ({}x)",
            rects.len(),
            if whole { " (whole map)" } else { "" },
            LEVELS[level]
        );
        painter = next;
    }
}

/// A turn repaints only the chunks its changes reach, and misses none: after each of a few real turns, every chunk
/// the update left alone still shows exactly what a painter that only ever saw the new view paints there, near and
/// zoomed out (seals, names and resource dots).
#[test]
fn a_turn_repaints_every_chunk_it_changed() {
    use legatum_render::terrain::{TerrainPainter, chunk_world};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut game = legatum_wasm::Game::from_save_json(
        &legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let me = game.first_human().unwrap_or(0);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
    let art = Arc::new(TerrainArt::load(&dir).expect("terrain art"));
    let mut painter = TerrainPainter::new(&game.player_view(me).unwrap(), art.clone(), 1.0);
    let b = painter.bounds();
    let levels = [1, 4];
    let grid = |level: usize| {
        let cw = chunk_world(level);
        let (x0, x1) = ((b[0] / cw).floor() as i32, (b[2] / cw).ceil() as i32);
        let (y0, y1) = ((b[1] / cw).floor() as i32, (b[3] / cw).ceil() as i32);
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
    };
    // Per level, each chunk's place and pixels.
    type Painted = Vec<Vec<((i32, i32), Vec<u8>)>>;
    let paint_all = |p: &TerrainPainter| -> Painted {
        levels
            .iter()
            .map(|&l| {
                grid(l)
                    .map(|(x, y)| ((x, y), p.paint_chunk(l, x, y).data().to_vec()))
                    .collect()
            })
            .collect()
    };
    let mut before = paint_all(&painter);
    let mut repainted = 0;
    let mut kept = 0;
    for turn in 0..3 {
        game.end_turn_json("").unwrap();
        let view = game.player_view(me).unwrap();
        let rects = painter.update(&view);
        let fresh = paint_all(&TerrainPainter::new(&view, art.clone(), 1.0));
        let ours = paint_all(&painter);
        for (k, &level) in levels.iter().enumerate() {
            let stale = TerrainPainter::stale_chunks(&rects, level);
            for ((cell, want), ((_, got), (_, was))) in
                fresh[k].iter().zip(ours[k].iter().zip(&before[k]))
            {
                assert!(
                    got == want,
                    "turn {turn}: chunk {level}:{cell:?} of the updated painter differs from a fresh one"
                );
                if stale.contains(cell) {
                    repainted += 1;
                } else {
                    kept += 1;
                    assert!(
                        was == want,
                        "turn {turn}: chunk {level}:{cell:?} changed but was not marked for repaint"
                    );
                }
            }
        }
        before = ours;
    }
    eprintln!("over 3 turns: {repainted} chunks repainted, {kept} kept");
    assert!(
        kept > repainted,
        "a turn repaints part of the map, not all of it"
    );
}
