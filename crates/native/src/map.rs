//! The map drawn natively (plans/native-client.md, phase 1b): the Rust renderer (`legatum-render`) drawing into a
//! Metal layer the app gives it, from a game the native engine already holds. No web view, no JavaScript.
//!
//! Every call comes from the app's main thread, the same thread as `legatum_engine_call` (the games live there).

use crate::GAMES;
use legatum_render::{Camera, MapRenderer, build};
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
            .find(|f| f.remove_srgb_suffix() != *f)
            .or_else(|| caps.formats.first().copied())?;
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
        let renderer = MapRenderer::new(&device, format);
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
        self.refresh(true)
    }

    /// Rebuild the triangles if the shown game changed. False if it is gone.
    fn refresh(&mut self, recentre: bool) -> bool {
        let Some((owner, handle, player, built)) = self.shown else {
            return false;
        };
        let fresh = GAMES.with(|g| {
            let games = g.borrow();
            match games.get(&handle) {
                Some((o, game)) if *o == owner => Some(
                    (game.change_count() != built || recentre)
                        .then(|| {
                            game.player_view(player)
                                .ok()
                                .map(|v| (game.change_count(), v))
                        })
                        .flatten(),
                ),
                _ => None,
            }
        });
        let Some(fresh) = fresh else {
            self.shown = None;
            return false;
        };
        let Some((change, view)) = fresh else {
            return true;
        };
        let mesh = build(&view);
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

    /// Draw one frame. Returns the CPU time it took, in microseconds.
    fn render(&mut self) -> u32 {
        let t = Instant::now();
        self.refresh(false);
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
        t.elapsed().as_micros().min(u32::MAX as u128) as u32
    }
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

/// Triangles in the current map, for the on-screen readout.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_triangles(map: *mut NativeMap) -> u32 {
    with_map(map, |m| m.triangles)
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
        assert_eq!(legatum_map_triangles(map), 0);
        unsafe { legatum_map_free(map) };
    }
}
