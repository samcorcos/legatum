//! Render a saved game's map to a PNG, as one player sees it.
//!
//! cargo run -p legatum-render --release --example render_save -- SAVE OUT.png [--player N] [--size WxH] [--observer]
//!     [--art app/public/terrain] [--zoom Z]
//!
//! SAVE is a `.legatum` file (the game's save wrapper), gzipped or not, or a bare state JSON.

use legatum_core::view::PlayerView;
use legatum_render::{ArtSet, Camera, Headless, build_with};
use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .map(|i| args[i + 1].clone())
    };
    let (save, out) = (&args[0], &args[1]);
    let player: u8 = flag("--player").map_or(0, |p| p.parse().expect("player"));
    let (w, h) = flag("--size").map_or((1600, 1000), |s| {
        let (w, h) = s.split_once('x').expect("WxH");
        (w.parse().expect("width"), h.parse().expect("height"))
    });
    let view = load_view(save, player, args.iter().any(|a| a == "--observer"));
    let art = flag("--art").map(|dir| {
        let t = std::time::Instant::now();
        let art = ArtSet::load(std::path::Path::new(&dir)).expect("art");
        eprintln!("art loaded in {:?}", t.elapsed());
        art
    });
    let t = std::time::Instant::now();
    let mesh = build_with(&view, art.as_ref().map(|a| &a.layout));
    eprintln!(
        "{}x{} map, {} triangles, built in {:?}",
        view.width,
        view.height,
        mesh.indices.len() / 3,
        t.elapsed()
    );
    let mut gpu = Headless::new().expect("no GPU adapter (on Linux, install mesa-vulkan-drivers)");
    eprintln!("adapter: {}", gpu.adapter_name);
    if let Some(art) = &art {
        gpu.set_art(art);
        let t = std::time::Instant::now();
        let terrain_at = |i: usize| {
            view.tiles
                .get(i)
                .filter(|t| t.explored)
                .and_then(|t| t.terrain)
        };
        let reliefs = legatum_render::relief::ReliefCache::default().update(
            view.width,
            view.height,
            &terrain_at,
        );
        eprintln!(
            "{} relief patches built in {:?}",
            reliefs.len(),
            t.elapsed()
        );
        gpu.set_reliefs(&reliefs);
    }
    let mut cam = Camera::fit(view.width, view.height, w as f32, h as f32);
    if let Some(z) = flag("--zoom") {
        let mine = view
            .cities
            .iter()
            .find(|c| c.owner == view.me)
            .map(|c| c.pos.to_offset());
        let (c, r) = mine.unwrap_or((view.width / 2, view.height / 2));
        cam = Camera::on_tile(c, r, z.parse().expect("zoom"));
    }
    let rgba = gpu.render(&mesh, &cam, w, h);
    write_png(out, w, h, &rgba);
}

pub fn load_view(path: &str, player: u8, observer: bool) -> PlayerView {
    let bytes = std::fs::read(path).expect("read save");
    let text = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut s = String::new();
        flate2::read::GzDecoder::new(&bytes[..])
            .read_to_string(&mut s)
            .expect("gunzip");
        s
    } else {
        String::from_utf8(bytes).expect("utf-8")
    };
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    let state = value
        .get("game")
        .and_then(|g| g.as_str())
        .map_or(text.clone(), str::to_owned);
    let game = legatum_wasm::Game::from_save_json(&state).expect("load save");
    let json = if observer {
        game.observer_view_json()
    } else {
        game.view_json(player)
    };
    serde_json::from_str(&json.expect("view")).expect("PlayerView")
}

fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(rgba)
        .expect("png data");
}
