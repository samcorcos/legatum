//! The map drawn natively (plans/native-client.md, phase 1b): the Rust renderer (`legatum-render`) drawing into a
//! Metal layer the app gives it, from a game the native engine already holds. No web view, no JavaScript.
//!
//! Every call comes from the thread that holds the game it shows (the games are thread-local): the main thread for
//! the web view's games, the native game screens' engine thread for theirs.

use crate::GAMES;
use crate::playback::{Look, Moment, Stage};
use crate::session::{self, CLIENT_OWNER};
use crate::sound::{LandSound, MapSounds};
use legatum_client::combat_fx::{Pt, world};
use legatum_client::intent::{PreviewTap, retaps_preview};
use legatum_render::camera::ZoomLimits;
use legatum_render::effects::FxFrame;
use legatum_render::overlay::Marks;
use legatum_render::pieces::{Focus, PieceFx};
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Chunks, Effects, MapRenderer, Overlay, Pieces, build_with};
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
    /// The turn's marks over the land, read from the native session that plays the shown game, if any.
    overlay: Overlay,
    /// The version of the session's marks the overlay shows, and what was holding marks back.
    marks_seen: Option<(u64, HoldBack)>,
    /// The screens are hiding the advisor's tip (turn summary, Lens sheet, World map, tile look, ...): hide the map's
    /// advisor ring too, so tip and rings show and hide together.
    advisor_hidden: bool,
    /// The last turn's fights, while they play.
    stage: Stage,
    /// What the stage's seconds count from.
    clock: Instant,
    /// How many pixels the screens' panels cover at the top and the foot of the map.
    covered: (f32, f32),
    /// The shown map's size in tiles, for picking.
    dims: (i32, i32),
    /// An eased move of the camera to a tile (`legatum_map_focus`).
    glide: Option<Glide>,
    /// The tiles the player is being asked about (`session::subject`), and whether to check that they can be seen.
    subject: (Vec<legatum_core::Hex>, bool),
    /// The last tap and the tile it fell on, until the map is moved by hand or sent to a tile
    /// ([`tapped_tile`]).
    tapped: Option<(PreviewTap, legatum_core::Hex)>,
    /// Frames presented so far, to tell when the first frame after a change to the game is on its way to the screen.
    presented: u64,
    /// The last readout `legatum_map_frame` handed out, kept alive until the next one.
    report: CString,
    /// The land or sea heard under the middle of the view.
    land_sound: LandSound,
    /// The last answer of `legatum_map_sounds`, kept alive until the next one.
    sounds: CString,
    /// The world map of the shown view (`crate::worldmap`).
    pub(crate) world: crate::worldmap::WorldMap,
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
            // Every device gets these limits: only what the renderer needs, as its headless tests ask
            // (crates/render/src/headless.rs). wgpu's defaults ask for 16 values between shader stages, and Metal below the
            // A11 chip, the iOS Simulator's too, gives 15.
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .inspect_err(|e| eprintln!("legatum map: {e}"))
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
        let mut renderer = MapRenderer::new(&device, &queue, format);
        renderer.set_chunk_budget(Some(CHUNK_UPLOADS_PER_FRAME));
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
            overlay: Overlay::new(None, 1.0),
            marks_seen: None,
            advisor_hidden: false,
            stage: Stage::default(),
            clock: Instant::now(),
            covered: (0.0, 0.0),
            dims: (0, 0),
            glide: None,
            subject: Default::default(),
            tapped: None,
            presented: 0,
            report: CString::default(),
            land_sound: LandSound::default(),
            sounds: CString::default(),
            world: Default::default(),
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
        // Swift falls silent as it lets a game go: this one says its land afresh.
        self.land_sound = LandSound::default();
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
        self.dims = (view.width, view.height);
        self.world.set_view(view.clone());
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
                        pieces.set_focus(Focus::TOUCH);
                        pieces.update_shared(view.clone());
                        let effects = Effects::new(art.clone(), dpr);
                        let chunks = Chunks::new(&view, art.clone(), dpr, true);
                        Some(((chunks, pieces, effects), art))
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
            // Start on our capital (or first city, or unit) at the web's zoom; else the whole map.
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
                    Camera::on_tile(c, r, opening_zoom(self.dpr_hint))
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
            if let Ok(Some((drawn, art))) = job.join() {
                self.land = Land::Ready(Box::new(drawn));
                // The roundels can be lettered now: the overlay starts again with the art's faces.
                self.overlay = Overlay::new(Some(art), self.dpr_hint);
                self.marks_seen = None;
                // Rebuild the mesh without the flat land and markers.
                if let Some(shown) = &mut self.shown {
                    shown.3 = u64::MAX;
                }
            }
        }
        if !self.refresh(false) {
            return 0;
        }
        let now = self.clock.elapsed().as_secs_f64();
        let session = self.session();
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        if let Some((plan, cues)) = self.stage.sync(session, now)
            && let Land::Ready(land) = &mut self.land
            && let Some(seats) = land.1.seats()
        {
            // The turn's lettering and aircraft are painted while the first units move, and so are the units and
            // banners around each fight the camera will go to.
            land.2.warm(plan, cues, seats, &self.camera);
            if let Some(plan) = plan {
                let (cam, clear) = (self.camera, Clear::of(h, self.covered, self.dpr_hint));
                let beats = plan.queue.iter().flat_map(|q| &q.beats);
                let fights = beats.map(|b| (b.start, clear.centre_on_fight(b.center, cam.zoom, h)));
                let stops = std::iter::once((0.0, cam.center)).chain(fights);
                land.1.warm(plan, &cam, stops, w, h);
            }
        }
        self.look(now);
        if let Some(glide) = &self.glide {
            let (center, done) = glide.at(glide.start.elapsed().as_secs_f32());
            self.camera.center = center;
            if done {
                self.glide = None;
            }
        }
        self.camera.keep_on_map(self.dims.0, self.dims.1, w, h);
        self.sync_marks(now);
        self.show_subject();
        if let Some((mesh, quads)) = self.overlay.frame(&self.camera) {
            self.renderer
                .set_overlay(&self.device, &self.queue, &mesh, &quads);
        }
        match &mut self.land {
            Land::Ready(land) => {
                let shown = land.0.visible(&self.camera, w, h);
                self.renderer.set_chunks(&self.device, &self.queue, &shown);
                let mut moment = self.stage.moment(now);
                let plan = moment.as_ref().and_then(|m| m.plan);
                land.1.set_fx(plan.map(|(plan, t)| PieceFx::at(plan, t)));
                // Units and city banners, each painted once on a background thread and drawn as a sprite.
                let quads = land.1.visible(&self.camera, w, h);
                self.renderer.set_sprites(&self.device, &self.queue, &quads);
                if let Some(m) = &mut moment {
                    // A figure goes with what was hit, and none shows through the bar at the top of the screen (9: half the
                    // tallest).
                    land.1.place_cues(&mut m.cues, &self.camera, w, h);
                    let top = self.covered.0 as f64 / self.dpr_hint;
                    m.cues
                        .retain(|c| c.spot.is_none_or(|p| p.y - c.rise - 9.0 > top));
                }
                // The fights over the units and banners: nothing to draw, and nothing done, when none play.
                let frame = match (&moment, land.1.seats()) {
                    (Some(Moment { plan, cues }), Some(seats)) => {
                        land.2.frame(*plan, cues, seats, &self.camera, w, h)
                    }
                    _ => FxFrame::default(),
                };
                self.renderer.set_effects(&self.device, &self.queue, frame);
            }
            _ => {
                self.renderer.set_chunks(&self.device, &self.queue, &[]);
                self.renderer.set_sprites(&self.device, &self.queue, &[]);
                self.renderer
                    .set_effects(&self.device, &self.queue, FxFrame::default());
            }
        }
        // For the next turn, after this frame took up the last: `ahead` and `sync` then answer alike for each turn.
        let painted = matches!(&self.land, Land::Ready(land) if land.1.arrived());
        self.stage.set_blank(!painted);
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
        self.presented += 1;
        t.elapsed().as_micros().clamp(1, u32::MAX as u128) as u32
    }
}

impl NativeMap {
    /// The shown game, when a native session plays it (None for a web view's game).
    fn session(&self) -> Option<u32> {
        let (owner, handle, ..) = self.shown?;
        (owner == CLIENT_OWNER).then_some(handle)
    }

    /// What the map asks to hear since the last frame (`legatum_map_sounds`); None when nothing changed.
    fn sounds(&mut self) -> Option<MapSounds> {
        let now = self.clock.elapsed().as_secs_f64();
        let battle = self.stage.sounds(now);
        let handle = self.session()?;
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let middle = self.camera.hex_at(w / 2.0, h / 2.0, w, h);
        let land = self
            .world
            .view()
            .and_then(|view| self.land_sound.listen(now, handle, view, middle));
        (battle.is_some() || land.is_some()).then_some(MapSounds { battle, land })
    }

    /// Glide to where the playback wants the camera, if anywhere: the middle of the part of the map no panel covers;
    /// a fight goes half a tile lower.
    fn look(&mut self, now: f64) {
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let (cam, clear) = (self.camera, Clear::of(h, self.covered, self.dpr_hint));
        match self.stage.look(now, |p| clear.in_sight(&cam, p, w, h)) {
            Some(Look::Fight(p)) => self.go(clear.centre_on_fight(p, cam.zoom, h), FIGHT_SECONDS),
            // Unless a tap has chosen something else since.
            Some(Look::Unit(at)) if self.selected() == Some(at) => {
                self.go(clear.centre_on(world(at), cam.zoom, h), FOCUS_SECONDS);
            }
            _ => {}
        }
    }

    /// Glide the camera to `to` over `secs`; at once with Reduce Motion on.
    fn go(&mut self, to: [f32; 2], secs: f32) {
        if self.stage.still() {
            self.glide = None;
            self.camera.center = to;
            return;
        }
        self.glide = Some(Glide {
            from: self.camera.center,
            to,
            start: Instant::now(),
            secs,
        });
    }

    /// Bring the tiles the player is being asked about (an aimed attack's unit and target) out from under the panels
    /// and the screen's edge, when they come up or a panel grows. Tiles that can be seen leave the map where it is.
    fn show_subject(&mut self) {
        if !std::mem::take(&mut self.subject.1) {
            return;
        }
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let mut cam = self.camera;
        if let Some(glide) = &self.glide {
            cam.center = glide.to;
        }
        let tiles: Vec<Pt> = self.subject.0.iter().map(|&t| world(t)).collect();
        if let Some(to) = Clear::of(h, self.covered, self.dpr_hint).bring(&cam, &tiles, w, h) {
            self.go(to, FOCUS_SECONDS);
        }
    }

    /// The tile of the session's selection.
    fn selected(&self) -> Option<legatum_core::Hex> {
        session::marks(self.session()?)?.1.selected
    }

    /// The panels cover `top` and `foot` pixels of the map.
    fn cover(&mut self, top: f32, foot: f32) {
        let more = top > self.covered.0 || foot > self.covered.1;
        self.covered = (top.max(0.0), foot.max(0.0));
        if more {
            self.stage.look_again();
            self.subject.1 = true;
        }
    }

    /// Follow the marks and the selection of the session that plays the shown game (nothing for a web view's game). A frame with no
    /// new marks costs one lookup.
    fn sync_marks(&mut self, now: f64) {
        let handle = self.session();
        let hold = HoldBack {
            moves: self.stage.moving(now),
            fights: handle.is_some_and(|h| self.stage.ahead(h, now) > 0.0),
            advisor_hidden: self.advisor_hidden,
        };
        let version = handle.and_then(session::marks_version).map(|v| (v, hold));
        if version == self.marks_seen {
            return;
        }
        self.marks_seen = version;
        let mut marks = handle
            .and_then(session::marks)
            .map(|(_, m)| m)
            .unwrap_or_default();
        hold.hold_back(&mut marks);
        self.overlay.set(marks);
        let subject = handle.map(session::subject).unwrap_or_default();
        if subject != self.subject.0 {
            self.subject = (subject, true);
        }
        if let Land::Ready(land) = &mut self.land {
            land.1
                .set_focus(handle.and_then(session::focus).unwrap_or(Focus::TOUCH));
        }
    }

    fn touch(&mut self) {
        self.stage.skip(self.clock.elapsed().as_secs_f64());
        self.glide = None;
    }

    /// The player moves the map: the fights still waiting play now, and the camera stays where the player puts it.
    pub(crate) fn take(&mut self) {
        self.touch();
        self.tapped = None;
        self.stage.take();
    }

    /// The tile under pixel (`x`, `y`), if it is on the shown map.
    fn pick(&self, x: f32, y: f32) -> Option<legatum_core::Hex> {
        self.shown?;
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let hex = self.camera.hex_at(x, y, w, h);
        let (c, r) = hex.to_offset();
        (c >= 0 && r >= 0 && c < self.dims.0 && r < self.dims.1).then_some(hex)
    }

    /// The tile a tap at pixel (`x`, `y`) means: the one under it, or the previewed one when the map glided away from
    /// under the finger since the first tap.
    fn tap(&mut self, x: f32, y: f32) -> Option<legatum_core::Hex> {
        let under = self.pick(x, y);
        let waiting = self.session().and_then(session::waiting_tile);
        let dpr = self.dpr_hint;
        let [cx, cy] = self.camera.center.map(f64::from);
        let tap = PreviewTap {
            point: (f64::from(x) / dpr, f64::from(y) / dpr),
            cam: (cx, cy, f64::from(self.camera.zoom)),
        };
        tapped_tile(&mut self.tapped, waiting, tap, under)
    }

    /// Where the centre of `hex` is drawn, in pixels of the layer (it may be off screen).
    fn place(&self, hex: legatum_core::Hex) -> Option<[f32; 2]> {
        self.shown?;
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let [x, y] = legatum_render::geom::hex_center(hex);
        Some(self.camera.world_to_screen(x, y, w, h))
    }

    /// Bring a tile to the middle of the part of the map no panel covers, at once or eased over a moment; for a turn
    /// whose fights are about to play, after them.
    fn focus(&mut self, hex: legatum_core::Hex, animate: bool) {
        self.tapped = None;
        if !self.stage.go_now(hex) {
            return;
        }
        let h = self.config.height as f32;
        let clear = Clear::of(h, self.covered, self.dpr_hint);
        self.center_on(clear.centre_on(world(hex), self.camera.zoom, h), animate);
    }

    /// The map's view in world px (centre x and y, width, height), with a game shown.
    pub(crate) fn viewport(&self) -> Option<[f32; 4]> {
        self.shown?;
        let z = self.camera.zoom.max(1e-6);
        let c = self.camera.center;
        Some([
            c[0],
            c[1],
            self.config.width as f32 / z,
            self.config.height as f32 / z,
        ])
    }

    /// Centre the camera on world point `to`, at once or eased over a moment.
    pub(crate) fn center_on(&mut self, to: [f32; 2], animate: bool) {
        if animate {
            self.go(to, FOCUS_SECONDS);
        } else {
            self.glide = None;
            self.camera.center = to;
        }
    }
}

/// What holds marks back on the map: the last turn's moves or fights, or the screens hiding the advisor's tip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct HoldBack {
    /// Units on their way.
    moves: bool,
    /// Fights one after another, as `legatum_map_fights` counts them.
    fights: bool,
    /// The screens are hiding the advisor's tip (turn summary, Lens sheet, World map, tile look, Guide, ...).
    advisor_hidden: bool,
}

impl HoldBack {
    /// Take off the marks that wait for it: the reach for the moves, and the advisor's ring for the fights or a hidden
    /// tip.
    fn hold_back(self, marks: &mut Marks) {
        if self.moves {
            marks.reach.clear();
        }
        if self.fights || self.advisor_hidden {
            marks.advisor = None;
        }
    }
}

/// The tile `tap` means, `under` being the one it fell on. `last` is the tap before it, with its tile. If that tap
/// previewed the tile still `waiting` for a second one, and the map has glided since, a tap on the same spot means that
/// tile (`retaps_preview`, as on the web), and `last` stays, for one more.
fn tapped_tile(
    last: &mut Option<(PreviewTap, legatum_core::Hex)>,
    waiting: Option<legatum_core::Hex>,
    tap: PreviewTap,
    under: Option<legatum_core::Hex>,
) -> Option<legatum_core::Hex> {
    if let Some((made, tile)) = last
        && waiting == Some(*tile)
        && retaps_preview(Some(made), tap.point, tap.cam)
    {
        return waiting;
    }
    *last = under.map(|tile| (tap, tile));
    under
}

/// The web's opening zoom (`cam` in `MapCanvas.tsx`), in device px: close enough that the fights are drawn in full
/// and not as far marks (`FAR_HEX_PX`).
fn opening_zoom(dpr: f64) -> f32 {
    (0.9 * dpr) as f32
}

/// The least height left clear, in points, that the camera aims for: about a tile and a half at the opening zoom.
const LEAST_CLEAR: f64 = 96.0;

/// The part of the map's height no panel covers, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Clear {
    middle: f32,
    height: f32,
}

impl Clear {
    /// Of a map `h` px tall with `covered` px at its top and foot. With too little left to show a fight in, the whole
    /// map: the panels are in the way wherever the camera goes.
    fn of(h: f32, covered: (f32, f32), dpr: f64) -> Clear {
        let height = h - covered.0 - covered.1;
        if height < (LEAST_CLEAR * dpr) as f32 {
            return Clear {
                middle: h / 2.0,
                height: h,
            };
        }
        Clear {
            middle: covered.0 + height / 2.0,
            height,
        }
    }

    /// Whether world point `p` is seen where it is: in the middle 60% of the clear part (`QUEUE_SAFE_FRAME`).
    fn in_sight(&self, cam: &Camera, p: Pt, w: f32, h: f32) -> bool {
        let [x, y] = cam.world_to_screen(p.x as f32, p.y as f32, w, h);
        (x - w / 2.0).abs() <= w * 0.3 && (y - self.middle).abs() <= self.height * 0.3
    }

    /// Whether every tile of `tiles` is whole in the clear part.
    fn holds(&self, cam: &Camera, tiles: &[Pt], w: f32, h: f32) -> bool {
        let half = legatum_render::geom::HEX_SIZE * cam.zoom;
        tiles.iter().all(|p| {
            let [x, y] = cam.world_to_screen(p.x as f32, p.y as f32, w, h);
            (x - w / 2.0).abs() <= w / 2.0 - half
                && (y - self.middle).abs() <= self.height / 2.0 - half
        })
    }

    /// The camera's centre that shows `tiles` when some are hidden: the middle of them all, or the last one when they
    /// do not fit together. None when they can all be seen, or there are none.
    fn bring(&self, cam: &Camera, tiles: &[Pt], w: f32, h: f32) -> Option<[f32; 2]> {
        let last = *tiles.last()?;
        if self.holds(cam, tiles, w, h) {
            return None;
        }
        let n = tiles.len() as f64;
        let mid = Pt {
            x: tiles.iter().map(|p| p.x).sum::<f64>() / n,
            y: tiles.iter().map(|p| p.y).sum::<f64>() / n,
        };
        let mut there = *cam;
        there.center = self.centre_on(mid, cam.zoom, h);
        let to = if self.holds(&there, tiles, w, h) {
            mid
        } else {
            last
        };
        Some(self.centre_on(to, cam.zoom, h))
    }

    /// The camera's centre that puts `p` in the middle of the clear part.
    fn centre_on(&self, p: Pt, zoom: f32, h: f32) -> [f32; 2] {
        [p.x as f32, p.y as f32 + (h / 2.0 - self.middle) / zoom]
    }

    /// The camera's centre for a fight at `p`: half a tile below the middle, because its figures stand above it and
    /// must not touch the top bar. Less when zoomed in, so the fight stays well inside the clear part.
    fn centre_on_fight(&self, p: Pt, zoom: f32, h: f32) -> [f32; 2] {
        let drop = (legatum_render::geom::HEX_SIZE * zoom).min(self.height * 0.15);
        let [x, y] = self.centre_on(p, zoom, h);
        [x, y - drop / zoom]
    }
}

/// New chunk textures a frame: a turn can bring a dozen repainted chunks (1 MB each) back at once.
const CHUNK_UPLOADS_PER_FRAME: usize = 2;

/// How long `legatum_map_focus` takes to glide to a tile.
const FOCUS_SECONDS: f32 = 0.3;
/// How long the glide to the next of the team's fights takes (`GLIDE_MS` in `queueCamera.ts`): within the
/// quiet each one opens with (`BEAT_LEAD_MS`).
const FIGHT_SECONDS: f32 = 0.38;

/// An eased move of the camera's centre.
pub struct Glide {
    from: [f32; 2],
    to: [f32; 2],
    start: Instant,
    secs: f32,
}

impl Glide {
    /// The centre `t` seconds in (eased out), and whether the glide is over.
    pub fn at(&self, t: f32) -> ([f32; 2], bool) {
        let k = (t / self.secs.max(1e-3)).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - k).powi(3);
        let lerp = |i: usize| self.from[i] + (self.to[i] - self.from[i]) * e;
        ([lerp(0), lerp(1)], k >= 1.0)
    }
}

/// The painted land with its units and city banners: not asked for (no art folder yet), being set up off the
/// drawing thread, or ready.
enum Land {
    None,
    Building(JoinHandle<Option<(Drawn, Arc<TerrainArt>)>>),
    Ready(Box<Drawn>),
}

/// The land, what stands on it, and the fights over them.
type Drawn = (Chunks, Pieces, Effects);

impl NativeMap {
    /// Paint the map with the web build's art in `dir` (its `terrain/` folder). False if it holds no terrain library.
    fn set_art(&mut self, dir: PathBuf, dpr: f64) -> bool {
        self.dpr_hint = dpr;
        if !dir.join("library").is_dir() {
            return false;
        }
        self.art_dir = Some(dir);
        self.land = Land::None;
        self.overlay = Overlay::new(None, dpr);
        self.marks_seen = None;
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
        Some(_) => Poll::Gone,
        // An online game's view, sent by its host (`crate::online`).
        None if owner == crate::session::CLIENT_OWNER => {
            match crate::online::shown_view(handle, built, force) {
                Some(Some((change, view))) if view.me.0 == player => {
                    Poll::Changed(change, Box::new(view))
                }
                Some(Some(_)) | None => Poll::Gone,
                Some(None) => Poll::Same,
            }
        }
        None => Poll::Gone,
    })
}

/// The game a native screen shows for web view `owner`: its newest game with a human seat, as that human sees it;
/// else its newest game, as player 0. The menu's backdrop game has no human seat, so a game being played wins.
pub fn pick_game(owner: u32) -> Option<(u32, u8)> {
    // An online game being played wins over any game held here.
    if owner == crate::session::CLIENT_OWNER
        && let Some(online) = crate::online::newest_view()
    {
        return Some(online);
    }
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
/// `layer` must be a live `CAMetalLayer` that outlives the map. Call every `legatum_map_*` on one thread, the one
/// that holds the games it shows.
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

pub(crate) fn with_map<R: Default>(map: *mut NativeMap, f: impl FnOnce(&mut NativeMap) -> R) -> R {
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

/// Move the map by a drag of (`dx`, `dy`) pixels. Like a tap, it ends the wait for the fights still to play.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_pan(map: *mut NativeMap, dx: f32, dy: f32) {
    with_map(map, |m| {
        m.take();
        m.camera.pan_by(dx, dy);
    });
}

/// The player tapped the map: every fight still waiting its turn plays now, and the camera leaves its place only for
/// the new turn's first unit, once they are over. The tap itself does what it always does.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_touch(map: *mut NativeMap) {
    with_map(map, NativeMap::touch);
}

/// Reduce Motion (nonzero: on): the map shows how a turn's fights ended at once, with no motion.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_set_still(map: *mut NativeMap, still: i32) {
    with_map(map, |m| m.stage.set_still(still != 0));
}

/// Hide the advisor's ring on the map (nonzero: hidden) whenever the screens hide its tip (turn summary, Lens sheet,
/// World map, tile look, Guide, or another sheet), so the tip and both rings show and hide together.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_set_advisor_hidden(map: *mut NativeMap, hidden: i32) {
    with_map(map, |m| m.advisor_hidden = hidden != 0);
}

/// The screens' panels cover the top `top` and the bottom `foot` pixels of the map: the camera brings a fight into the
/// part between them.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_cover(map: *mut NativeMap, top: f32, foot: f32) {
    with_map(map, |m| m.cover(top, foot));
}

/// Call right after a turn ends: for how many more seconds its fights will play one after another (0: none do). The
/// turn's summary and moments wait that long, or until the player touches the map.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_fights(map: *mut NativeMap) -> f64 {
    with_map(map, |m| {
        let now = m.clock.elapsed().as_secs_f64();
        m.session().map_or(0.0, |h| m.stage.ahead(h, now))
    })
}

/// Zoom by `factor` about the pixel (`x`, `y`) (a pinch).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_zoom(map: *mut NativeMap, factor: f32, x: f32, y: f32) {
    with_map(map, |m| {
        let (w, h) = (m.config.width as f32, m.config.height as f32);
        m.stage.take();
        m.glide = None;
        m.tapped = None;
        let limits = ZoomLimits::of(m.dims.0, m.dims.1, w, h, m.dpr_hint);
        m.camera.zoom_at(factor, [x, y], [w, h], limits);
    });
}

/// The tile under pixel (`x`, `y`) of the layer, in axial coordinates (`*q`, `*r`). Returns 1 if it is on the shown
/// map, else 0 (and leaves `*q`, `*r` alone).
///
/// # Safety
/// `q` and `r` must be null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_pick(
    map: *mut NativeMap,
    x: f32,
    y: f32,
    q: *mut i32,
    r: *mut i32,
) -> i32 {
    // SAFETY: as this function's.
    unsafe { answer_tile(with_map(map, |m| m.pick(x, y)), q, r) }
}

/// The tile a tap at pixel (`x`, `y`) means: as `legatum_map_pick`, but when the map has glided since a tap previewed
/// a tile, a second tap on the same spot still means that tile. Call once for each tap.
///
/// # Safety
/// `q` and `r` must be null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_tap(
    map: *mut NativeMap,
    x: f32,
    y: f32,
    q: *mut i32,
    r: *mut i32,
) -> i32 {
    // SAFETY: as this function's.
    unsafe { answer_tile(with_map(map, |m| m.tap(x, y)), q, r) }
}

/// Write `hex` to (`*q`, `*r`) and return 1, or return 0 for none.
///
/// # Safety
/// `q` and `r` must be null or writable.
unsafe fn answer_tile(hex: Option<legatum_core::Hex>, q: *mut i32, r: *mut i32) -> i32 {
    let Some(hex) = hex else {
        return 0;
    };
    // SAFETY: the caller passes writable pointers or null.
    unsafe {
        if !q.is_null() {
            *q = hex.q;
        }
        if !r.is_null() {
            *r = hex.r;
        }
    }
    1
}

/// Where the centre of the tile at axial (`q`, `r`) is drawn, in pixels of the layer (`*x`, `*y`; it may be off
/// screen). Returns 1 if a map is shown, else 0 (and leaves `*x`, `*y` alone). The advisor's tip line moves out of
/// the way of the tile it rings.
///
/// # Safety
/// `x` and `y` must be null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_map_place(
    map: *mut NativeMap,
    q: i32,
    r: i32,
    x: *mut f32,
    y: *mut f32,
) -> i32 {
    match with_map(map, |m| m.place(legatum_core::Hex::new(q, r))) {
        Some([px, py]) => {
            // SAFETY: the caller passes writable pointers or null.
            unsafe {
                if !x.is_null() {
                    *x = px;
                }
                if !y.is_null() {
                    *y = py;
                }
            }
            1
        }
        None => 0,
    }
}

/// Bring the tile at axial (`q`, `r`) to the middle of the part of the map no panel covers: eased over a moment if
/// `animate`, else at once. A pan or pinch stops a glide.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_focus(map: *mut NativeMap, q: i32, r: i32, animate: i32) {
    with_map(map, |m| m.focus(legatum_core::Hex::new(q, r), animate != 0));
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

/// Call after each frame: what the map asks to hear, as JSON (`sound::MapSounds`; valid until the next call), or null
/// when nothing changed. `battle` replaces every battle sound still playing or to come; `land` is the land or sea loop
/// from now on ("" for none).
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_sounds(map: *mut NativeMap) -> *const c_char {
    with_map(map, |m| {
        let told = m.sounds().and_then(|s| serde_json::to_string(&s).ok());
        match told.and_then(|json| CString::new(json).ok()) {
            Some(json) => {
                m.sounds = json;
                m.sounds.as_ptr()
            }
            None => std::ptr::null(),
        }
    })
}

/// How many frames the map has presented. A frame presented after a change to the shown game (an End turn, say)
/// was drawn from the changed game: every frame looks for changes before it draws.
#[unsafe(no_mangle)]
pub extern "C" fn legatum_map_presented(map: *mut NativeMap) -> u64 {
    with_map(map, |m| m.presented)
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
/// `map` must come from `legatum_map_new` and be freed once, on the thread that made it.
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
        legatum_map_touch(map);
        legatum_map_set_still(map, 1);
        legatum_map_set_advisor_hidden(map, 1);
        legatum_map_set_advisor_hidden(map, 0);
        legatum_map_cover(map, 10.0, 10.0);
        assert_eq!(legatum_map_fights(map), 0.0);
        legatum_map_zoom(map, 2.0, 0.0, 0.0);
        assert_eq!(legatum_map_show(map, 1), 0);
        assert_eq!(legatum_map_render(map), 0);
        assert!(legatum_map_frame(map, 1.0).is_null());
        assert_eq!(legatum_map_showing(map), 0);
        let (mut q, mut r) = (7, 8);
        assert_eq!(
            unsafe { legatum_map_pick(map, 1.0, 1.0, &mut q, &mut r) },
            0
        );
        assert_eq!(unsafe { legatum_map_tap(map, 1.0, 1.0, &mut q, &mut r) }, 0);
        assert_eq!((q, r), (7, 8));
        legatum_map_focus(map, 1, 2, 1);
        assert_eq!(
            unsafe { legatum_map_set_art(map, c"terrain".as_ptr(), 2.0) },
            0
        );
        unsafe { legatum_map_free(map) };
    }

    #[test]
    fn a_game_opens_close_enough_to_draw_its_fights_in_full() {
        use legatum_render::pieces::layout::{FAR_HEX_PX, HEX_SIZE};
        for (width, dpr) in [(320.0, 2.0), (375.0, 2.0), (375.0, 3.0), (390.0, 3.0)] {
            let zoom = Camera::on_tile(3, 3, opening_zoom(dpr)).zoom as f64 / dpr;
            assert!(HEX_SIZE * zoom >= FAR_HEX_PX, "{width} pt at {dpr}x");
            assert!((zoom - 0.9).abs() < 1e-6, "the web's zoom");
            assert!(
                width / (HEX_SIZE * zoom * 3f64.sqrt()) > 5.0,
                "five tiles across"
            );
        }
    }

    #[test]
    fn a_fight_behind_the_tray_is_brought_into_the_clear_part_of_a_small_phone() {
        // 320 x 568 points at 2x: the top bar and summary to 114, the unit's tray and turn button from 361.
        let (w, h, dpr) = (640.0, 1136.0, 2.0);
        let covered = (114.0 * 2.0, (568.0 - 361.0) * 2.0);
        let clear = Clear::of(h, covered, dpr);
        assert_eq!((clear.middle, clear.height), (475.0, 494.0));
        let mut cam = Camera::on_tile(10, 10, opening_zoom(dpr));
        let under = |cam: &Camera, y: f32| {
            let [x, y] = cam.screen_to_world(w / 2.0, y, w, h);
            Pt::new(x as f64, y as f64)
        };
        let fight = under(&cam, 420.0 * 2.0);
        let whole = Clear::of(h, (0.0, 0.0), dpr);
        assert!(
            whole.in_sight(&cam, fight, w, h),
            "the old rule left it there"
        );
        assert!(!clear.in_sight(&cam, fight, w, h));
        cam.center = clear.centre_on(fight, cam.zoom, h);
        let [x, y] = cam.world_to_screen(fight.x as f32, fight.y as f32, w, h);
        assert!(
            (x - 320.0).abs() < 0.1 && (y - 475.0).abs() < 0.1,
            "{x},{y}"
        );
        assert!(clear.in_sight(&cam, fight, w, h));
        // A fight goes half a tile lower, clear of the top bar and still in sight, also at the closest zoom.
        for zoom in [opening_zoom(dpr), 2.4 * dpr as f32] {
            cam.zoom = zoom;
            cam.center = clear.centre_on_fight(fight, zoom, h);
            let [_, y] = cam.world_to_screen(fight.x as f32, fight.y as f32, w, h);
            let drop = (legatum_render::geom::HEX_SIZE * zoom).min(494.0 * 0.15);
            assert!((y - 475.0 - drop).abs() < 0.1, "{y} at zoom {zoom}");
            assert!(clear.in_sight(&cam, fight, w, h));
        }
        // An open picker leaves no room: the camera aims as if nothing covered the map.
        assert_eq!(Clear::of(h, (200.0, 800.0), dpr), whole);
    }

    /// An aimed attack comes out from under the panels whole, a sight that is clear stays put, and of two tiles too far
    /// apart to fit the target wins.
    #[test]
    fn an_aimed_attack_is_brought_into_the_clear_part_of_the_map() {
        let (w, h, dpr) = (640.0, 1136.0, 2.0);
        let clear = Clear::of(h, (120.0, 400.0), dpr);
        let mut cam = Camera::on_tile(10, 10, opening_zoom(dpr));
        let tile = |c, r| world(legatum_core::Hex::from_offset(c, r));
        // Clear already.
        cam.center = clear.centre_on(tile(10, 10), cam.zoom, h);
        assert_eq!(clear.bring(&cam, &[tile(10, 10)], w, h), None);
        assert_eq!(clear.bring(&cam, &[], w, h), None);
        // The target under the strip.
        let fight = [tile(10, 13), tile(10, 14)];
        cam.center = clear.bring(&cam, &fight, w, h).expect("it moves");
        assert!(clear.holds(&cam, &fight, w, h));
        assert_eq!(clear.bring(&cam, &fight, w, h), None, "and then stays");
        // Too far apart: the target.
        let far = [tile(2, 2), tile(18, 14)];
        cam.center = clear.bring(&cam, &far, w, h).unwrap();
        assert!(clear.holds(&cam, &far[1..], w, h));
    }

    /// The map glides after a preview, which leaves another tile under the finger: a second tap there still confirms.
    #[test]
    fn a_second_tap_on_the_same_spot_means_the_previewed_tile_after_a_glide() {
        let hex = legatum_core::Hex::new;
        let tap = |x: f64, cam_y: f64| PreviewTap {
            point: (x, 300.0),
            cam: (0.0, cam_y, 1.8),
        };
        let (aimed, other) = (hex(4, 4), hex(4, 6));
        let mut last = None;
        assert_eq!(
            tapped_tile(&mut last, None, tap(100.0, 0.0), Some(aimed)),
            Some(aimed)
        );
        let first = last;
        // The map did not move: the tile under the finger, even close by.
        assert_eq!(
            tapped_tile(&mut last, Some(aimed), tap(110.0, 0.0), Some(other)),
            Some(other)
        );
        // It glided: the previewed tile, again and again (a tap too soon gives no order), even off the map's edge.
        last = first;
        for under in [Some(other), None, Some(other)] {
            assert_eq!(
                tapped_tile(&mut last, Some(aimed), tap(110.0, 90.0), under),
                Some(aimed)
            );
        }
        // A tap elsewhere means the tile it falls on, and so does one with no preview waiting, or another tile's.
        for (waiting, x) in [
            (Some(aimed), 140.0),
            (None, 100.0),
            (Some(hex(9, 9)), 100.0),
        ] {
            last = first;
            assert_eq!(
                tapped_tile(&mut last, waiting, tap(x, 90.0), Some(other)),
                Some(other)
            );
            assert_eq!(last.map(|(_, tile)| tile), Some(other));
        }
    }

    /// The advisor's ring waits for the turn's fights and hides whenever the screens hide the tip (turn summary, Lens
    /// sheet, World map, tile look, Guide), returning as soon as both clear; the reach waits for the moves.
    #[test]
    fn the_advisors_ring_waits_for_the_fights_and_the_reach_for_the_moves() {
        let tile = legatum_core::Hex::new(4, 4);
        let shown = |moves, fights, advisor_hidden| {
            let mut marks = Marks {
                reach: vec![tile],
                advisor: Some(tile),
                ..Marks::default()
            };
            HoldBack {
                moves,
                fights,
                advisor_hidden,
            }
            .hold_back(&mut marks);
            (!marks.reach.is_empty(), marks.advisor.is_some())
        };
        assert_eq!(shown(false, false, false), (true, true));
        assert_eq!(
            shown(false, true, false),
            (true, false),
            "a turn with only shots"
        );
        assert_eq!(shown(true, false, false), (false, true));
        assert_eq!(shown(true, true, false), (false, false));
        assert_eq!(
            shown(false, false, true),
            (true, false),
            "hidden while tip is hidden (Lens, World map, summary, look)"
        );
        assert_eq!(shown(true, false, true), (false, false));
        assert_eq!(shown(false, true, true), (true, false));
        assert_eq!(shown(true, true, true), (false, false));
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
    fn a_focus_glide_eases_to_the_tile_and_stops() {
        let g = Glide {
            from: [0.0, 0.0],
            to: [100.0, -50.0],
            start: Instant::now(),
            secs: 0.3,
        };
        assert_eq!(g.at(0.0), ([0.0, 0.0], false));
        let (half, done) = g.at(0.15);
        assert!(
            !done && half[0] > 50.0 && half[0] < 100.0,
            "eased out: {half:?}"
        );
        assert_eq!(g.at(0.3), ([100.0, -50.0], true));
        assert_eq!(g.at(9.0), ([100.0, -50.0], true));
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
