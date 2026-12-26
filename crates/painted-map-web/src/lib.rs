//! The painted map in the browser: `legatum-render` drawing on an `OffscreenCanvas` with WebGPU, or WebGL2 where
//! there is none. The web app runs it in a worker behind `?rustmap=1` (`app/src/rustmap/rustmap.worker.ts`), which hands it
//! one player's filtered view, the camera, and a way to read the art. The page tells it what the player has in hand
//! (`RustMap::turn`): it draws the selection, reach, route and pending orders the iPhone draws
//! (`legatum_client::marks`), and answers what a tap does (`legatum_client::map_tap`). The page also says which lens
//! is on (`RustMap::lens`): it draws the Settle lens's sites and the Yields overlay's icons.

pub mod state;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use legatum_render::terrain::TerrainArt;
    use legatum_render::{Chunks, MapRenderer, Mesh, Pieces, build_with, files, work};
    use wasm_bindgen::prelude::*;

    use crate::state::{
        MapSession, PieceUpdate, filter_upload_sprites, format_banners, validate_camera,
        validate_dpr, validate_surface_size,
    };

    /// The folder the art is offered under (`app/src/rustmap/art.ts`).
    const TERRAIN: &str = "terrain";
    /// New chunk textures a frame, as on iPhone.
    const CHUNK_UPLOADS_PER_FRAME: usize = 2;
    /// Frames in a row the canvas may give nothing to draw on.
    const MISSES: u32 = 10;

    #[wasm_bindgen]
    pub struct RustMap {
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
        /// Frames in a row with nothing to draw on.
        misses: u32,
        backend: wgpu::Backend,
        renderer: MapRenderer,
        art: Arc<TerrainArt>,
        /// The land and the pieces, once a view has been shown.
        land: Option<(Chunks, Pieces)>,
        session: MapSession,
    }

    fn js(e: impl std::fmt::Display) -> JsError {
        JsError::new(&e.to_string())
    }

    #[wasm_bindgen]
    impl RustMap {
        /// A map on `canvas`, painted at `dpr` device px per CSS px. `listed` names the art files whose folders the
        /// renderer looks through; `read(path)` gives any file's bytes, or undefined. `webgl` leaves WebGPU out.
        /// `lost(why)` is called if the browser takes the graphics device away.
        pub async fn create(
            canvas: web_sys::OffscreenCanvas,
            dpr: f64,
            webgl: bool,
            listed: Vec<String>,
            read: js_sys::Function,
            lost: js_sys::Function,
        ) -> Result<RustMap, JsError> {
            let dpr = validate_dpr(dpr).map_err(js)?;
            std::panic::set_hook(Box::new(|info| {
                web_sys::console::error_1(&info.to_string().into());
            }));
            files::offer(
                listed.into_iter().map(PathBuf::from).collect(),
                Box::new(move |path| {
                    let bytes = read.call1(&JsValue::NULL, &path.into()).ok()?;
                    Some(bytes.dyn_into::<js_sys::Uint8Array>().ok()?.to_vec())
                }),
            );
            let backends = if webgl {
                wgpu::Backends::GL
            } else {
                wgpu::Backends::BROWSER_WEBGPU | wgpu::Backends::GL
            };
            // A canvas keeps the first kind of context it gives, so WebGPU is ruled out before the surface is made.
            let instance =
                wgpu::util::new_instance_with_webgpu_detection(wgpu::InstanceDescriptor {
                    backends,
                    ..wgpu::InstanceDescriptor::new_without_display_handle()
                })
                .await;
            let (raw_w, raw_h) = (canvas.width(), canvas.height());
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
                .map_err(js)?;
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    ..Default::default()
                })
                .await
                .map_err(js)?;
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    label: Some("legatum map"),
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    ..Default::default()
                })
                .await
                .map_err(js)?;
            device.set_device_lost_callback(move |reason, message| {
                let why = format!("graphics device lost ({reason:?}): {message}");
                let _ = lost.call1(&JsValue::NULL, &why.into());
            });
            let max_tex_dim = device.limits().max_texture_dimension_2d;
            let (width, height) = validate_surface_size(raw_w, raw_h, max_tex_dim).map_err(js)?;
            let caps = surface.get_capabilities(&adapter);
            // Blend in gamma space, as a browser canvas does (legatum_render::gpu): a plain, non-sRGB target.
            let format = caps
                .formats
                .iter()
                .copied()
                .find(|f| f.remove_srgb_suffix() == *f)
                .ok_or_else(|| js("no plain surface format"))?;
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width,
                height,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
                color_space: Default::default(),
            };
            surface.configure(&device, &config);
            let mut renderer = MapRenderer::new(&device, &queue, format);
            renderer.set_chunk_budget(Some(CHUNK_UPLOADS_PER_FRAME));
            let art = Arc::new(TerrainArt::load(Path::new(TERRAIN)).map_err(js)?);
            let session =
                MapSession::with_max_tex_dim(Some(art.clone()), dpr, max_tex_dim).map_err(js)?;
            Ok(RustMap {
                surface,
                device,
                queue,
                config,
                misses: 0,
                backend: adapter.get_info().backend,
                renderer,
                art,
                land: None,
                session,
            })
        }

        /// Which graphics API draws the map: `webgpu` or `webgl2`.
        pub fn backend(&self) -> String {
            match self.backend {
                wgpu::Backend::BrowserWebGpu => "webgpu".into(),
                _ => "webgl2".into(),
            }
        }

        /// Show a player's view (the JSON of the web app's filtered `PlayerView`). Every view after the first must be
        /// the same player's of the same game: what is already painted stays up until its repaint. If the map size or
        /// seat changes, the chunk and piece caches rebuild cleanly.
        pub fn show(&mut self, view: &str) -> Result<(), JsError> {
            let (update, piece_update) = self.session.show_view(view).map_err(js)?;
            let mesh = build_with(&update.view, true);
            self.renderer.set_mesh(&self.device, &mesh);
            if update.reset_land {
                self.land = None;
                let empty = Mesh::default();
                self.renderer.set_chunks(&self.device, &self.queue, &[]);
                self.renderer.set_sprites(&self.device, &self.queue, &[]);
                self.renderer
                    .set_overlay(&self.device, &self.queue, &empty, &[]);
                self.renderer.set_top_mesh(&self.device, &empty);
                self.renderer
                    .set_top_sprites(&self.device, &self.queue, &[]);
            }
            match &mut self.land {
                Some((chunks, pieces)) => {
                    chunks.update_shared(update.view.clone());
                    pieces.update_shared(update.view);
                }
                None => {
                    let chunks =
                        Chunks::new(&update.view, self.art.clone(), self.session.dpr, true);
                    let mut pieces = Pieces::new(self.art.clone(), self.session.dpr, true);
                    pieces.update_shared(update.view);
                    self.land = Some((chunks, pieces));
                }
            }
            self.apply_pieces(piece_update);
            Ok(())
        }

        /// The lens and overlays (JSON: `{settle, yields}`, `settle` the Settle lens's sites as
        /// `legatum_render::overlay::SettleMark`, `yields` whether the Yields overlay is on).
        pub fn lens(&mut self, lens: &str) -> Result<(), JsError> {
            let piece_update = self.session.set_lens(lens).map_err(js)?;
            self.apply_pieces(piece_update);
            Ok(())
        }

        /// What the player has in hand (JSON: `Turn` in `app/src/rustmap/input.ts`: `orders`, `selected` as
        /// `{kind: "unit" | "city" | "air", id}`, `tap`, `hover`, `mode`, `touch`, the aircraft picker `air`, and the tile
        /// pickers `improve`, `place` and `buys`, the failing orders' indices `errors`, and the phone's target
        /// `tags`): the marks and the banners' fade follow it.
        pub fn turn(&mut self, turn: &str) -> Result<(), JsError> {
            let piece_update = self.session.set_turn(turn).map_err(js)?;
            self.apply_pieces(piece_update);
            Ok(())
        }

        /// The city banners as the last frame drew them (JSON `{x, y, w, h}[]`, CSS px from the canvas's top left), for the
        /// page's hover cards to keep clear of (MapCanvas's `banners`).
        pub fn banners(&self) -> String {
            let covers = self
                .land
                .as_ref()
                .map(|(_, pieces)| pieces.banner_covers())
                .unwrap_or_default();
            format_banners(&covers)
        }

        /// The tiles where a click picks (JSON `{q, r}[]`: lit improvement, placement or purchase tiles and the open air
        /// picker's targets, `Marks::pick_tiles`), for the page's hover cards to keep clear of.
        pub fn picks(&self) -> String {
            self.session.picks_json()
        }

        /// The page's panels over the map (JSON `{x, y, w, h}[]`, CSS px from the canvas's top left).
        pub fn avoid(&mut self, rects: &str) -> Result<(), JsError> {
            self.session.set_avoid(rects).map_err(js)
        }

        /// What a tap does (JSON: what [`RustMap::turn`] takes, with `seat`, `hex` and `now`), as JSON
        /// (`legatum_client::map_tap::MapTap`). With no view yet, it selects.
        pub fn tap(&self, tap: &str) -> Result<String, JsError> {
            self.session.tap(tap).map_err(js)
        }

        fn apply_pieces(&mut self, update: Option<PieceUpdate>) {
            if let (Some(update), Some((_, pieces))) = (update, &mut self.land) {
                pieces.set_focus(update.focus);
                pieces.set_air(update.air, update.wings);
            }
        }

        /// The canvas changed size (device px). Rejects zero or oversized surfaces explicitly
        /// so the app falls back rather than silently distorting CSS-to-canvas picking.
        pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsError> {
            let (w, h) =
                validate_surface_size(width, height, self.device.limits().max_texture_dimension_2d)
                    .map_err(js)?;
            if (self.config.width, self.config.height) != (w, h) {
                self.config.width = w;
                self.config.height = h;
                self.surface.configure(&self.device, &self.config);
            }
            Ok(())
        }

        /// Draw one frame centred on world point (`x`, `y`) at `zoom` device px per world px. True once everything on
        /// screen is shown in its own painting; until then, call [`RustMap::paint`] and draw again.
        pub fn draw(&mut self, x: f32, y: f32, zoom: f32) -> Result<bool, JsError> {
            let camera = validate_camera(x, y, zoom).map_err(js)?;
            let Some((chunks, pieces)) = &mut self.land else {
                return Ok(true);
            };
            let (w, h) = (self.config.width as f32, self.config.height as f32);
            let max_tex_dim = self.device.limits().max_texture_dimension_2d;
            if let Some((mesh, quads)) = self.session.overlay_frame(&camera, max_tex_dim) {
                self.renderer
                    .set_overlay(&self.device, &self.queue, &mesh, &quads);
                if let Some((mesh, quads)) = self.session.overlay.top() {
                    self.renderer.set_top_mesh(&self.device, &mesh);
                    self.session.top = filter_upload_sprites(quads, max_tex_dim);
                }
            }
            let land = chunks.visible(&camera, w, h);
            self.renderer.set_chunks(&self.device, &self.queue, &land);
            let (quads, tags) = pieces.visible_layers(&camera, w, h);
            let quads = filter_upload_sprites(quads, max_tex_dim);
            self.renderer.set_sprites(&self.device, &self.queue, &quads);
            // The marks over the pieces, and the air rings' labels on screen, clear of the banners just drawn.
            let mut top = self.session.top.clone();
            let mut avoid = pieces.banner_covers();
            avoid.extend_from_slice(&self.session.avoid);
            top.extend(self.session.overlay.ring_labels(&camera, w, h, &avoid));
            // The phone's target tags go over the picker marks, so a reticle never covers one (render.ts).
            top.extend(tags);
            let top = filter_upload_sprites(top, max_tex_dim);
            self.renderer
                .set_top_sprites(&self.device, &self.queue, &top);
            let settled =
                chunks.settled() && pieces.settled() && self.renderer.chunks_current(&land);
            let frame = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f)
                | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                _ => {
                    self.misses = self.misses.saturating_add(1);
                    if self.misses > MISSES {
                        return Err(js("the canvas gives nothing to draw on"));
                    }
                    self.surface.configure(&self.device, &self.config);
                    return Ok(false);
                }
            };
            self.misses = 0;
            let target = frame.texture.create_view(&Default::default());
            let (w, h) = (self.config.width, self.config.height);
            self.renderer
                .draw(&self.device, &self.queue, &target, w, h, &camera);
            self.queue.present(frame);
            Ok(settled)
        }

        /// Paint one waiting chunk or piece. False if none was waiting.
        pub fn paint(&mut self) -> bool {
            work::run_next()
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::RustMap;
