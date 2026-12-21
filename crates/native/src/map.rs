//! The map drawn natively (plans/native-client.md, phase 1b): the Rust renderer (`legatum-render`) drawing into a
//! Metal layer the app gives it, from a game the native engine already holds. No web view, no JavaScript.
//!
//! Every call comes from the app's main thread, the same thread as `legatum_engine_call` (the games live there).

use crate::GAMES;
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Chunks, MapRenderer, Pieces, build_with};
use std::ffi::{CString, c_char};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

pub struct NativeMap {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: MapRenderer,
    camera: Camera,
    /// The game shown: (owner, handle, player, the game's change count when the mesh was built).
    shown: Option<(u32, u32, u8, u64)>,
    triangles: u32,
    stats: FrameStats,
    /// The web build's `terrain/` folder, once the app has said where it is: the map is then painted.
    art_dir: Option<PathBuf>,
    /// Device pixels per point, as the web's devicePixelRatio (line widths in the painting follow it).
    dpr_hint: f64,
    land: Land,
    /// The last readout `legatum_map_frame` handed out, kept alive until the next one.
    report: CString,
}

impl NativeMap {
    /// # Safety
    /// `layer` must be a live `CAMetalLayer` that outlives the map.
    unsafe fn new(layer: *mut std::ffi::c_void, width: u32, height: u32) -> Option<NativeMap> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        // SAFETY: the caller passes a live CAMetalLayer that outlives the map.
        let surface = unsafe {
            instance
                .create_surface_unsafe(surface_target(layer)?)
                .ok()?
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("legatum map"),
            ..Default::default()
        }))
        .ok()?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            // Blend in gamma space, as a browser canvas does (legatum_render::gpu): a plain, non-sRGB target.
            .find(|f| f.remove_srgb_suffix() == *f)
            .or_else(|| {
                // Only sRGB targets: the map would draw washed out. Metal always offers Bgra8Unorm, so say so loudly.
                eprintln!(
                    "legatum map: no non-sRGB surface format in {:?}; colours will be wrong",
                    caps.formats
                );
                caps.formats.first().copied()
            })?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: Default::default(),
        };
        surface.configure(&device, &config);
        let renderer = MapRenderer::new(&device, &queue, format);
        Some(NativeMap {
            surface,
            device,
            queue,
            config,
            renderer,
            camera: Camera {
                center: [0.0, 0.0],
                zoom: 1.0,
            },
            shown: None,
            triangles: 0,
            stats: FrameStats::default(),
            art_dir: None,
            dpr_hint: 1.0,
            land: Land::None,
            report: CString::default(),
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    /// Show the newest game web view `owner` holds that has a human seat (the menu's backdrop game has none), as
    /// that human sees it. False if it holds none.
    fn show(&mut self, owner: u32) -> bool {
        let pick = pick_game(owner);
        let Some((handle, player)) = pick else {
            return false;
        };
        self.shown = Some((owner, handle, player, u64::MAX));
        self.land = Land::None;
        self.refresh(true)
    }

    /// Rebuild the triangles if the shown game changed. False if it is gone.
    fn refresh(&mut self, recentre: bool) -> bool {
        let Some((owner, handle, player, built)) = self.shown else {
            return false;
        };
        let (change, view) = match poll(owner, handle, player, built, recentre) {
            Poll::Gone => {
                self.shown = None;
                self.triangles = 0;
                return false;
            }
            Poll::Same => return true,
            Poll::Changed(change, view) => (change, Arc::new(*view)),
        };
        let painted = matches!(self.land, Land::Ready(_));
        match &mut self.land {
            Land::Ready(land) => {
                // Neither waits: the land takes the view in on its own thread and keeps showing the chunks it has
                // until the ones the view changed are repainted; the pieces only lay out from it.
                land.0.update_shared(view.clone());
                land.1.update_shared(view.clone());
            }
            Land::Building(_) => {}
            Land::None => {
                if let Some(dir) = self.art_dir.clone() {
                    let (view, dpr) = (view.clone(), self.dpr_hint);
                    // Loading the paintings and the first relief take seconds: never on the drawing thread.
                    self.land = Land::Building(std::thread::spawn(move || {
                        let art = Arc::new(TerrainArt::load(&dir).ok()?);
                        let mut pieces = Pieces::new(art.clone(), dpr, true);
                        pieces.update_shared(view.clone());
                        Some((Chunks::new(&view, art, dpr, true), pieces))
                    }));
                }
            }
        }
        let mesh = build_with(&view, painted);
        self.triangles = (mesh.indices.len() / 3) as u32;
        self.renderer.set_mesh(&self.device, &mesh);
        self.shown = Some((owner, handle, player, change));
        if recentre {
            let (w, h) = (self.config.width as f32, self.config.height as f32);
            // Start on our capital (or first city, or unit) at a comfortable zoom; else the whole map.
            let start = view
                .cities
                .iter()
                .filter(|c| c.owner == view.me)
                .max_by_key(|c| c.is_capital)
                .map(|c| c.pos)
                .or_else(|| {
                    view.units
                        .iter()
                        .find(|u| u.owner == view.me)
                        .map(|u| u.pos)
                });
            self.camera = match start {
                Some(at) => {
                    let (c, r) = at.to_offset();
                    Camera::on_tile(c, r, w.min(h) / 700.0)
                }
                None => Camera::fit(view.width, view.height, w, h),
            };
        }
        true
    }

    /// Draw one frame. Returns the CPU time it took in microseconds (at least 1), or 0 if no frame was submitted:
    /// the game is gone, or the screen had no image to draw into.
    fn render(&mut self) -> u32 {
        let t = Instant::now();
        if let Land::Building(job) = &self.land
            && job.is_finished()
        {
            let Land::Building(job) = std::mem::replace(&mut self.land, Land::None) else {
                unreachable!()
            };
            if let Ok(Some(land)) = job.join() {
                self.land = Land::Ready(Box::new(land));
                // Rebuild the mesh without the flat land and markers.
                if let Some(shown) = &mut self.shown {
                    shown.3 = u64::MAX;
                }
            }
        }
        if !self.refresh(false) {
            return 0;
        }
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        match &mut self.land {
            Land::Ready(land) => {
                let shown = land.0.visible(&self.camera, w, h);
                self.renderer.set_chunks(&self.device, &self.queue, &shown);
                // Units and city banners, each painted once on a background thread and drawn as a sprite.
                let quads = land.1.visible(&self.camera, w, h);
                self.renderer.set_sprites(&self.device, &self.queue, &quads);
            }
            _ => {
                self.renderer.set_chunks(&self.device, &self.queue, &[]);
                self.renderer.set_sprites(&self.device, &self.queue, &[]);
            }
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return 0;
            }
            _ => return 0,
        };
        let view = frame.texture.create_view(&Default::default());
        let (w, h) = (self.config.width, self.config.height);
        self.renderer
            .draw(&self.device, &self.queue, &view, w, h, &self.camera);
        self.queue.present(frame);
        t.elapsed().as_micros().clamp(1, u32::MAX as u128) as u32
    }
}

/// The painted land with its units and city banners: not asked for (no art folder yet), being set up off the
/// drawing thread, or ready.
enum Land {
    None,
    Building(JoinHandle<Option<(Chunks, Pieces)>>),
    Ready(Box<(Chunks, Pieces)>),
}

impl NativeMap {
    /// Paint the map with the web build's art in `dir` (its `terrain/` folder). False if it holds no terrain library.
    fn set_art(&mut self, dir: PathBuf, dpr: f64) -> bool {
        if !dir.join("library").is_dir() {
            return false;
        }
        self.art_dir = Some(dir);
        self.dpr_hint = dpr;
        self.land = Land::None;
        if let Some(shown) = &mut self.shown {
            shown.3 = u64::MAX;
        }
        true
    }
}

/// The on-screen readout's numbers: frames actually submitted per second, the longest gap between two submitted
/// frames, and the renderer's CPU time per submitted frame. A display refresh that submitted nothing still moves
/// the one-second window on, so a second of failures reads 0 fps rather than the last good figure.
#[derive(Default)]
pub struct FrameStats {
    window_start: Option<f64>,
    last_submitted: Option<f64>,
    submitted: u32,
    cpu_micros: u64,
    slowest: f64,
}

/// One second's figures.
#[derive(Debug, PartialEq)]
pub struct FrameReport {
    pub fps: f64,
    /// Longest gap between submitted frames, in seconds; None if fewer than two were submitted in the window.
    pub slowest: Option<f64>,
    /// Mean CPU time per submitted frame, in milliseconds; None if none was submitted.
    pub cpu_ms: Option<f64>,
}

impl FrameStats {
    /// Record one display refresh at `now` seconds; `micros` is what `render` returned (0 = nothing submitted).
    /// Returns the report when a window of at least one second closes.
    pub fn record(&mut self, now: f64, micros: u32) -> Option<FrameReport> {
        let start = *self.window_start.get_or_insert(now);
        if micros > 0 {
            if let Some(last) = self.last_submitted {
                self.slowest = self.slowest.max(now - last);
            }
            self.last_submitted = Some(now);
            self.submitted += 1;
            self.cpu_micros += micros as u64;
        }
        let elapsed = now - start;
        if elapsed < 1.0 {
            return None;
        }
        let gaps = self.slowest > 0.0;
        let report = FrameReport {
            fps: self.submitted as f64 / elapsed,
            slowest: gaps.then_some(self.slowest),
            cpu_ms: (self.submitted > 0)
                .then(|| self.cpu_micros as f64 / self.submitted as f64 / 1000.0),
        };
        // The next window measures gaps from its own first frame, so one bad second does not colour the next.
        *self = FrameStats {
            window_start: Some(now),
            last_submitted: (micros > 0).then_some(now),
            ..FrameStats::default()
        };
        Some(report)
    }
}

impl FrameReport {
    fn text(&self, triangles: u32) -> String {
        let ms = |v: Option<f64>, scale: f64, digits: usize| {
            v.map_or("–".to_string(), |v| format!("{:.*}", digits, v * scale))
        };
        format!(
            " {:.0} submitted fps · slowest {} ms · CPU {} ms/frame · {} triangles ",
            self.fps,
            ms(self.slowest, 1000.0, 0),
            ms(self.cpu_ms, 1.0, 1),
            triangles
        )
    }
}

/// What became of the shown game since its mesh was built.
enum Poll {
    /// Closed, or no longer the web view's: show nothing.
    Gone,
    Same,
    Changed(u64, Box<legatum_core::view::PlayerView>),
}

/// Check game `handle` of web view `owner`, last built at change count `built`; `force` rebuilds even if unchanged.
fn poll(owner: u32, handle: u32, player: u8, built: u64, force: bool) -> Poll {
    GAMES.with(|g| match g.borrow().get(&handle) {
        Some((o, game)) if *o == owner => {
            let change = game.change_count();
            match (change != built || force)
                .then(|| game.player_view(player).ok())
                .flatten()
            {
                Some(view) => Poll::Changed(change, Box::new(view)),
                None => Poll::Same,
            }
        }
        _ => Poll::Gone,
    })
}

/// The game a native screen shows for web view `owner`: its newest game with a human seat, as that human sees it;
/// else its newest game, as player 0. The menu's backdrop game has no human seat, so a game being played wins.
pub fn pick_game(owner: u32) -> Option<(u32, u8)> {
    GAMES.with(|g| {
        let games = g.borrow();
        let mut mine: Vec<_> = games.iter().filter(|(_, (o, _))| *o == owner).collect();
        mine.sort_by_key(|(h, _)| std::cmp::Reverse(**h));
        mine.iter()
            .find_map(|(h, (_, game))| game.first_human().map(|p| (**h, p)))
            .or_else(|| mine.first().map(|(h, _)| (**h, 0)))
    })
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn surface_target(layer: *mut std::ffi::c_void) -> Option<wgpu::SurfaceTargetUnsafe> {
    (!layer.is_null()).then_some(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
}

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
fn surface_target(_layer: *mut std::ffi::c_void) -> Option<wgpu::SurfaceTargetUnsafe> {
    None
}

/// Make a map drawing into `layer` (a `CAMetalLayer`), `width` x `height` pixels. Null if the GPU cannot start.
///
/// # Safety
/// `layer` must be a live `CAMetalLayer` that outlives the map. Main thread only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_new(
    layer: *mut std::ffi::c_void,
    width: u32,
    height: u32,
) -> *mut NativeMap {
    // SAFETY: forwarded from the caller.
    match std::panic::catch_unwind(|| unsafe { NativeMap::new(layer, width, height) }) {
        Ok(Some(map)) => Box::into_raw(Box::new(map)),
        _ => std::ptr::null_mut(),
    }
}

fn with_map<R: Default>(map: *mut NativeMap, f: impl FnOnce(&mut NativeMap) -> R) -> R {
    if map.is_null() {
        return R::default();
    }
    // SAFETY: a non-null map came from `legatum_map_new` and is used on one thread only.
    let map = unsafe { &mut *map };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(map))).unwrap_or_default()
}

/// The layer changed size (rotation, split view).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_resize(map: *mut NativeMap, width: u32, height: u32) {
    with_map(map, |m| m.resize(width, height));
}

/// Show the game web view `owner` is playing. Returns 1 if there is one, 0 if not.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_show(map: *mut NativeMap, owner: u32) -> i32 {
    with_map(map, |m| m.show(owner) as i32)
}

/// Move the map by a drag of (`dx`, `dy`) pixels.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_pan(map: *mut NativeMap, dx: f32, dy: f32) {
    with_map(map, |m| m.camera.pan_by(dx, dy));
}

/// Zoom by `factor` about the pixel (`x`, `y`) (a pinch).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_zoom(map: *mut NativeMap, factor: f32, x: f32, y: f32) {
    with_map(map, |m| {
        let (w, h) = (m.config.width as f32, m.config.height as f32);
        m.camera.zoom_at(factor, x, y, w, h);
    });
}

/// Draw one frame (call once per display refresh). Returns the CPU time it took, in microseconds.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_render(map: *mut NativeMap) -> u32 {
    with_map(map, NativeMap::render)
}

/// Draw one frame for the display refresh at `now` seconds and count it. Returns the readout text when a second's
/// figures are ready (valid until the next call), else null.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_frame(map: *mut NativeMap, now: f64) -> *const c_char {
    with_map(map, |m| {
        let micros = m.render();
        match m.stats.record(now, micros) {
            Some(report) => {
                m.report = CString::new(report.text(m.triangles)).unwrap_or_default();
                m.report.as_ptr()
            }
            None => std::ptr::null(),
        }
    })
}

/// Paint the map with the art in `terrain_dir` (the web build's `terrain/` folder, a UTF-8 path), at `dpr` device
/// pixels per point. 1 if the folder holds the art (it loads off the drawing thread), else 0 (the map stays in flat
/// colours).
///
/// # Safety
/// `terrain_dir` must be a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_set_art(
    map: *mut NativeMap,
    terrain_dir: *const c_char,
    dpr: f64,
) -> i32 {
    if terrain_dir.is_null() {
        return 0;
    }
    // SAFETY: the caller passes a NUL-terminated string.
    let dir = unsafe { std::ffi::CStr::from_ptr(terrain_dir) };
    let Ok(dir) = dir.to_str() else {
        return 0;
    };
    let dir = PathBuf::from(dir);
    with_map(map, |m| m.set_art(dir, dpr) as i32)
}

/// 1 while the map is showing a game, 0 once there is none to show (never shown, or the game was closed).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_showing(map: *mut NativeMap) -> i32 {
    with_map(map, |m| m.shown.is_some() as i32)
}

/// Free a map from `legatum_map_new`.
///
/// # Safety
/// `map` must come from `legatum_map_new` and be freed once, on the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_free(map: *mut NativeMap) {
    if !map.is_null() {
        // SAFETY: the pointer came from `Box::into_raw` in `legatum_map_new`.
        drop(unsafe { Box::from_raw(map) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::call_as;
    use serde_json::{Value, json};

    fn new_game(owner: u32, humans: bool) -> u32 {
        let setup = legatum_wasm::standard_setup_json("5", "Rome", "Mongols", "A", "B").unwrap();
        let mut setup: Value = serde_json::from_str(&setup).unwrap();
        for p in setup["players"].as_array_mut().unwrap() {
            p["is_human"] = json!(humans && p["is_human"] == json!(true));
        }
        let request = json!({ "m": "new", "a": [setup.to_string()] }).to_string();
        let answer: Value = serde_json::from_str(&call_as(owner, &request)).unwrap();
        answer["v"].as_u64().expect("handle") as u32
    }

    #[test]
    fn the_map_shows_the_game_being_played_not_the_backdrop() {
        let owner = 41;
        assert_eq!(pick_game(owner), None);
        let backdrop = new_game(owner, false);
        assert_eq!(pick_game(owner), Some((backdrop, 0)));
        let played = new_game(owner, true);
        let _later_backdrop = new_game(owner, false);
        let (handle, player) = pick_game(owner).unwrap();
        assert_eq!(handle, played);
        assert!(GAMES.with(|g| {
            g.borrow()[&played].1.player_view(player).unwrap().players[player as usize].is_human
        }));
        assert_eq!(
            pick_game(owner + 1),
            None,
            "another web view's games are not shown"
        );
    }

    #[test]
    fn a_map_that_could_not_start_is_null_and_harmless() {
        // No Metal layer here (and no Metal on Linux): the map does not start, and every call on null is a no-op.
        let map = unsafe { legatum_map_new(std::ptr::null_mut(), 100, 100) };
        assert!(map.is_null());
        legatum_map_resize(map, 10, 10);
        legatum_map_pan(map, 1.0, 1.0);
        legatum_map_zoom(map, 2.0, 0.0, 0.0);
        assert_eq!(legatum_map_show(map, 1), 0);
        assert_eq!(legatum_map_render(map), 0);
        assert!(legatum_map_frame(map, 1.0).is_null());
        assert_eq!(legatum_map_showing(map), 0);
        assert_eq!(
            unsafe { legatum_map_set_art(map, c"terrain".as_ptr(), 2.0) },
            0
        );
        unsafe { legatum_map_free(map) };
    }

    /// 60 refreshes a second for `seconds`, each submitting a frame if `submits(i)`.
    fn run(seconds: usize, submits: impl Fn(usize) -> bool) -> Vec<FrameReport> {
        let mut stats = FrameStats::default();
        (0..=60 * seconds)
            .filter_map(|i| stats.record(i as f64 / 60.0, if submits(i) { 500 } else { 0 }))
            .collect()
    }

    #[test]
    fn every_frame_submitted_reads_sixty() {
        let r = &run(1, |_| true)[0];
        assert!((r.fps - 61.0).abs() < 0.01, "{r:?}");
        assert!((r.slowest.unwrap() - 1.0 / 60.0).abs() < 1e-9);
        assert_eq!(r.cpu_ms, Some(0.5));
    }

    #[test]
    fn skipped_refreshes_are_not_counted_as_frames() {
        // Every second refresh skipped: 30 frames with 33 ms gaps, not 60 with 17 ms.
        let r = &run(1, |i| i % 2 == 0)[0];
        assert!((r.fps - 31.0).abs() < 0.01, "{r:?}");
        assert!((r.slowest.unwrap() - 2.0 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn a_second_of_failures_reads_zero() {
        let reports = run(3, |i| i <= 60 || i > 120);
        assert_eq!(reports.len(), 3);
        assert_eq!(
            reports[1],
            FrameReport {
                fps: 0.0,
                slowest: None,
                cpu_ms: None
            }
        );
        assert!(
            reports[1]
                .text(7)
                .contains(" 0 submitted fps · slowest – ms · CPU – ms/frame")
        );
        assert!(reports[2].fps > 50.0, "recovers: {:?}", reports[2]);
    }

    #[test]
    fn a_closed_game_is_no_longer_shown() {
        let owner = 43;
        let (handle, player) = {
            new_game(owner, true);
            pick_game(owner).unwrap()
        };
        let Poll::Changed(change, _) = poll(owner, handle, player, u64::MAX, false) else {
            panic!("a new game is drawn");
        };
        assert!(matches!(
            poll(owner, handle, player, change, false),
            Poll::Same
        ));
        assert!(matches!(
            poll(owner + 1, handle, player, change, false),
            Poll::Gone
        ));
        call_as(owner, &json!({ "m": "free", "h": handle }).to_string());
        assert!(matches!(
            poll(owner, handle, player, change, false),
            Poll::Gone
        ));
    }
}
