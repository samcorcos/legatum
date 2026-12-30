//! Renders a real save offscreen and checks what landed on the pixels. Needs a GPU adapter; on Linux
//! a software one does (`mesa-vulkan-drivers`, lavapipe). Without one it says so and passes, unless
//! LEGATUM_REQUIRE_GPU is set, which makes a missing adapter fail.

use legatum_core::view::PlayerView;
use legatum_render::{Camera, Headless, build, geom, palette};

fn view() -> PlayerView {
    let text = include_str!("../../wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum");
    let wrapper: serde_json::Value = serde_json::from_str(text).unwrap();
    let game = legatum_wasm::Game::from_save_json(
        &legatum_wasm::json::fixture_state(wrapper["game"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

fn gpu() -> Option<Headless> {
    let gpu = Headless::new();
    if gpu.is_none() {
        assert!(
            std::env::var_os("LEGATUM_REQUIRE_GPU").is_none(),
            "LEGATUM_REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!(
            "NOTE: no GPU adapter; the render checks did not run (install mesa-vulkan-drivers)"
        );
    }
    gpu
}

fn close(a: &[u8], b: [u8; 4], tol: i32) -> bool {
    (0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= tol)
}

#[test]
fn a_save_renders_terrain_cities_and_fog_where_they_are() {
    let Some(mut gpu) = gpu() else { return };
    let view = view();
    let (w, h) = (900u32, 600u32);
    let mesh = build(&view);
    // Close in, 1:1, on our first city.
    let mine = view
        .cities
        .iter()
        .find(|c| c.owner == view.me)
        .expect("player 0 has a city");
    let (col, row) = mine.pos.to_offset();
    let cam = Camera::on_tile(col, row, 1.0);
    let rgba = gpu.render(&mesh, &cam, w, h);
    let px = |x: f32, y: f32| {
        let i = ((y as u32 * w + x as u32) * 4) as usize;
        rgba[i..i + 4].to_vec()
    };
    let at_world = |p: [f32; 2]| {
        px(
            p[0] - cam.center[0] + w as f32 / 2.0,
            p[1] - cam.center[1] + h as f32 / 2.0,
        )
    };

    // The city's middle shows its owner's colour.
    let owner = legatum_render::scene::Owners::of(&view).color(mine.owner);
    let [cx, cy] = geom::hex_center(mine.pos);
    let centre = at_world([cx - 9.0, cy]); // beside the capital's mark
    assert!(
        close(&centre, owner, 6),
        "city centre {centre:?}, owner colour {owner:?}"
    );

    // Every tile on screen whose centre is bare (no city, unit, border) shows its terrain, faded if
    // remembered, parchment if unexplored.
    let mut checked = [0; 3];
    for r in 0..view.height {
        for c in 0..view.width {
            let t = &view.tiles[(r * view.width + c) as usize];
            let hex = legatum_core::hex::Hex::from_offset(c, r);
            let busy =
                view.cities.iter().any(|x| x.pos == hex) || view.units.iter().any(|u| u.pos == hex);
            let p = geom::center(c, r);
            let s = [
                p[0] - cam.center[0] + w as f32 / 2.0,
                p[1] - cam.center[1] + h as f32 / 2.0,
            ];
            if busy || s[0] < 2.0 || s[1] < 2.0 || s[0] > w as f32 - 2.0 || s[1] > h as f32 - 2.0 {
                continue;
            }
            let (want, kind) = match (t.explored, t.terrain) {
                (true, Some(tr)) if t.visible => (palette::terrain(tr), 0),
                (true, Some(tr)) => (palette::fogged(palette::terrain(tr)), 1),
                _ => (palette::UNEXPLORED, 2),
            };
            let got = at_world(p);
            assert!(
                close(&got, want, 6),
                "tile ({c},{r}) kind {kind}: got {got:?}, want {want:?}"
            );
            checked[kind] += 1;
        }
    }
    assert!(
        checked[0] > 10 && checked[1] > 10,
        "too few tiles checked: {checked:?}"
    );
}

#[test]
fn the_whole_map_fits_the_screen() {
    let Some(mut gpu) = gpu() else { return };
    let view = view();
    let (w, h) = (640u32, 400u32);
    let cam = Camera::fit(view.width, view.height, w as f32, h as f32);
    let rgba = gpu.render(&build(&view), &cam, w, h);
    // Corners are background; the middle is map.
    let bg = palette::BACKGROUND;
    assert!(close(&rgba[0..4], bg, 3), "top-left {:?}", &rgba[0..4]);
    let mid = ((h / 2 * w + w / 2) * 4) as usize;
    assert!(!close(&rgba[mid..mid + 4], bg, 3), "middle is background");
}
