//! Render a saved game's map to a PNG, as one player sees it.
//!
//! cargo run -p legatum-render --release --example render_save -- SAVE OUT.png [--player N] [--size WxH] [--observer]
//!     [--art app/public/terrain] [--zoom Z] [--dpr D]
//!
//! With `--art`, the land, the units and the city banners are painted as on the web, at `--dpr` device px per CSS px
//! (default 1); `--zoom` is then in device px per world px, as the camera's.
//!
//! SAVE is a `.legatum` file (the game's save wrapper), gzipped or not, or a bare state JSON.

use legatum_core::view::PlayerView;
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Chunks, Headless, Pieces, build_with};
use std::io::Read;
use std::sync::Arc;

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
    let t = std::time::Instant::now();
    let mesh = build_with(&view, flag("--art").is_some());
    eprintln!(
        "{}x{} map, {} triangles, built in {:?}",
        view.width,
        view.height,
        mesh.indices.len() / 3,
        t.elapsed()
    );
    let mut gpu = Headless::new().expect("no GPU adapter (on Linux, install mesa-vulkan-drivers)");
    eprintln!("adapter: {}", gpu.adapter_name);
    let dpr: f64 = flag("--dpr").map_or(1.0, |d| d.parse().expect("dpr"));
    let mut land = flag("--art").map(|dir| {
        let t = std::time::Instant::now();
        let art = Arc::new(TerrainArt::load(std::path::Path::new(&dir)).expect("land art"));
        let chunks = Chunks::new(&view, art.clone(), dpr, false);
        let mut pieces = Pieces::new(art, dpr, false);
        pieces.update(&view);
        eprintln!("land painter ready in {:?}", t.elapsed());
        (chunks, pieces)
    });
    let mut cam = Camera::fit(view.width, view.height, w as f32, h as f32);
    if let Some(z) = flag("--zoom") {
        let mine = view
            .cities
            .iter()
            .find(|c| c.owner == view.me)
            .map(|c| c.pos.to_offset());
        let (c, r) = mine.unwrap_or((view.width / 2, view.height / 2));
        eprintln!("camera on tile col {c} row {r}");
        cam = Camera::on_tile(c, r, z.parse().expect("zoom"));
    }
    if let Some((chunks, pieces)) = &mut land {
        let t = std::time::Instant::now();
        let shown = chunks.visible(&cam, w as f32, h as f32);
        eprintln!("{} chunks painted in {:?}", shown.len(), t.elapsed());
        gpu.set_chunks(&shown);
        let t = std::time::Instant::now();
        let quads = pieces.visible(&cam, w as f32, h as f32);
        eprintln!(
            "{} units and banners painted in {:?}",
            quads.len(),
            t.elapsed()
        );
        gpu.set_sprites(&quads);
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
