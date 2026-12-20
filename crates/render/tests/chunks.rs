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
    let game = legatum_wasm::Game::from_save_json(wrapper["game"].as_str().unwrap()).unwrap();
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
    let after = chunks.visible(&camera, w, h);
    assert!(chunks.settled(), "an unchanged view repaints nothing");
    assert!(
        after[standin..]
            .iter()
            .zip(&shown[standin..])
            .all(|(a, b)| Arc::ptr_eq(&a.pixels, &b.pixels))
    );
}
