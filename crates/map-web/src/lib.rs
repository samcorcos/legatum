//! The browser owns the canvas. The board and its shaders stay in legatum-render.

pub mod guard;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use legatum_render::{Board, View};
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use wasm_bindgen::prelude::*;
    use wgpu::{CurrentSurfaceTexture, Device, Queue, Surface, SurfaceConfiguration};

    use crate::guard::{
        DrawDecision, PendingFrames, check_pack_budget, clamp_initial_surface,
        sanitize_aim_for_input, sanitize_aim_output, sanitize_ground_output, sanitize_pick_output,
        sanitize_pose_rows, sanitize_screen_point, sanitize_stand_output, sanitize_world_point,
        validate_draw_frame, validate_ground_size, validate_pack_manifest, validate_pack_name,
        validate_pack_picture_size, validate_packet_json, validate_page, validate_page_part,
        validate_page_place, validate_page_size, validate_shores, validate_tile_bytes,
        validate_view_matrices, validate_view_params,
    };

    /// RAII guard that closes every extracted `ImageBitmap` on normal and error returns
    /// (shipped WASM builds abort on panic).
    struct CloseBitmaps(BTreeMap<String, web_sys::ImageBitmap>);

    impl Drop for CloseBitmaps {
        fn drop(&mut self) {
            for picture in self.0.values() {
                picture.close();
            }
        }
    }

    #[wasm_bindgen]
    pub struct WebMap {
        device: Device,
        queue: Queue,
        surface: Surface<'static>,
        config: SurfaceConfiguration,
        board: Board,
        pending: PendingFrames,
    }

    #[wasm_bindgen]
    pub async fn open_map(
        canvas: web_sys::HtmlCanvasElement,
        lost: js_sys::Function,
        low: bool,
    ) -> Result<WebMap, JsValue> {
        let (raw_w, raw_h) = (canvas.width(), canvas.height());
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|e| e.to_string())?;
        let (w, h) = clamp_initial_surface(raw_w, raw_h, device.limits().max_texture_dimension_2d);
        let mut config = surface
            .get_default_config(&adapter, w, h)
            .ok_or("No WebGPU canvas format")?;
        config.format = config.format.remove_srgb_suffix();
        config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        // Either one ends this map, whenever it comes: a pipeline may first be built long after the opening.
        let refused = lost.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let _ = refused.call1(&JsValue::UNDEFINED, &error.to_string().into());
        }));
        device.set_device_lost_callback(move |reason, message| {
            let why = format!("The graphics device was lost ({reason:?}): {message}");
            let _ = lost.call1(&JsValue::UNDEFINED, &why.into());
        });
        surface.configure(&device, &config);
        let mut board = Board::with_quality(&device, config.format, low);
        board.spread = true;
        // Nothing waits for this: the graphics chip works on it while the page sends the land and the models.
        board.warm(&device, &queue);
        Ok(WebMap {
            device,
            queue,
            surface,
            config,
            board,
            pending: PendingFrames::new(),
        })
    }

    /// Return `[groundWgsl, modelsWgsl, castersWgsl, halveWgsl, finishWgsl]` so the browser can
    /// pre-compile startup pipelines off the GPU compositor thread via `GPUDevice.createRenderPipelineAsync()`
    /// before `open_map` runs synchronous `wgpu` pipeline creation (#4086).
    #[wasm_bindgen]
    pub fn shader_sources() -> js_sys::Array {
        let out = js_sys::Array::new();
        for source in Board::heavy_shader_sources() {
            out.push(&JsValue::from_str(&source));
        }
        out
    }

    /// A canvas as a picture to copy, and its size.
    fn picture(
        canvas: web_sys::HtmlCanvasElement,
    ) -> (wgpu::CopyExternalImageSourceInfo, wgpu::Extent3d) {
        let size = wgpu::Extent3d {
            width: canvas.width(),
            height: canvas.height(),
            depth_or_array_layers: 1,
        };
        let source = wgpu::CopyExternalImageSourceInfo {
            source: wgpu::ExternalImageSource::HTMLCanvasElement(canvas),
            origin: wgpu::Origin2d::ZERO,
            flip_y: false,
        };
        (source, size)
    }

    /// Validate scalar parameters and the real `legatum_render::View` forward + inverse matrices
    /// before mutating `Board`.
    #[allow(clippy::too_many_arguments)]
    pub fn validate_candidate_view(
        aim_x: f32,
        aim_y: f32,
        zoom: f32,
        lean: f32,
        turn: f32,
        width: f32,
        height: f32,
    ) -> Result<[f32; 16], &'static str> {
        validate_view_params(aim_x, aim_y, zoom, lean, turn, width, height)?;
        let candidate =
            View::new([aim_x, aim_y], zoom, lean, turn, [width, height]).ok_or("Invalid view")?;
        let mat = candidate.matrix();
        let forward = mat.to_cols_array();
        let back = mat.inverse().to_cols_array();
        validate_view_matrices(&forward, &back)?;
        Ok(forward)
    }

    #[wasm_bindgen]
    impl WebMap {
        /// Where the tabletop is seen from. The aim is the board's point in the middle of the screen, `zoom` the CSS pixels
        /// to a world unit there, `lean` the degrees down from the horizon (90 straight down, 50 normal, 20 lowest), `turn`
        /// the degrees clockwise from north that are up on the screen. The size is in CSS pixels. Returns the matrix from
        /// the board (x east, y south, z up) to clip space, column by column: a point shows at
        /// `((x / w + 1) / 2 * width, (1 - y / w) / 2 * height)`, and is behind the eye when `w` is not above 0.
        #[allow(clippy::too_many_arguments)]
        pub fn set_view(
            &mut self,
            aim_x: f32,
            aim_y: f32,
            zoom: f32,
            lean: f32,
            turn: f32,
            width: f32,
            height: f32,
        ) -> Result<Vec<f32>, JsValue> {
            validate_candidate_view(aim_x, aim_y, zoom, lean, turn, width, height)
                .map_err(JsValue::from_str)?;
            let cols = self
                .board
                .set_view([aim_x, aim_y], zoom, lean, turn, [width, height])
                .map(|m| m.to_cols_array().to_vec())
                .ok_or_else(|| JsValue::from_str("Invalid view"))?;
            Ok(cols)
        }

        /// How far the map has gone over to the Empire map, each from 0 to 1: the land pressed flat, what stands on it sunk
        /// into it, its paint given way to paper, its units shrunk into the marks the page draws. `set_view` comes after it.
        pub fn set_empire(&mut self, flat: f32, sunk: f32, paper: f32, units: f32) {
            self.board.set_empire(flat, sunk, paper, units);
        }

        /// The height of the drawn ground. Unknown land lies at 0.
        pub fn ground(&self, x: f32, y: f32) -> f32 {
            let Some([x, y]) = sanitize_world_point(x, y) else {
                return 0.0;
            };
            sanitize_ground_output(self.board.ground(x, y))
        }

        /// `[x, y]` where a piece posed at a place stands as seen now: a garrison steps out in front of its town. Hang its
        /// badge and ring there.
        pub fn stand(&self, x: f32, y: f32) -> Vec<f32> {
            let Some(pt) = sanitize_world_point(x, y) else {
                return vec![0.0, 0.0];
            };
            sanitize_stand_output(self.board.stand(pt))
        }

        /// `[x, y, tile]` where the line of sight through a point of the screen first meets the ground. Empty off the map.
        pub fn pick(&self, px: f32, py: f32) -> Vec<f32> {
            let Some(screen) = sanitize_screen_point(px, py) else {
                return Vec::new();
            };
            sanitize_pick_output(self.board.pick(screen))
        }

        /// `[aim_x, aim_y]` that brings the board's point (`x`, `y`), at height `z`, under a point of the screen, for a drag
        /// or a zoom that holds what is under the pointer. Empty above the horizon.
        pub fn aim_for(&self, x: f32, y: f32, z: f32, px: f32, py: f32) -> Vec<f32> {
            let Some((to, z, screen)) = sanitize_aim_for_input(x, y, z, px, py) else {
                return Vec::new();
            };
            let aim = self.board.view().and_then(|v| v.aim_for(to, z, screen));
            sanitize_aim_output(aim)
        }

        /// The page's flat marks: a picture of this rectangle of the world, seen from straight above with north up. It
        /// lies on the ground, over its paint and under everything that stands there but the trees, which let it show. A new
        /// one replaces it.
        pub fn install_page(
            &mut self,
            canvas: web_sys::HtmlCanvasElement,
            left: f32,
            top: f32,
            width: f32,
            height: f32,
        ) -> Result<(), JsValue> {
            let (source, size) = picture(canvas);
            let texels = [size.width, size.height];
            validate_page(
                texels,
                left,
                top,
                width,
                height,
                self.device.limits().max_texture_dimension_2d,
            )
            .map_err(JsValue::from_str)?;
            let copy = |to: wgpu::TexelCopyTextureInfo| {
                let to = to.to_tagged(wgpu::PredefinedColorSpace::Srgb, true);
                self.queue.copy_external_image_to_texture(&source, to, size);
            };
            let (d, q) = (&self.device, &self.queue);
            self.board
                .install_page(d, q, texels, [left, top], [width, height], copy)
                .map_err(JsValue::from_str)
        }

        /// One seat's land, `{seat, size, tiles, wonders}`. Never an engine or a whole save. Another map or seat clears
        /// everything the other calls have sent.
        pub fn update(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update(&self.device, json).map_err(JsValue::from)
        }

        /// One rectangle of the painted map's shoreline and rivers.
        pub fn update_shores(
            &mut self,
            size: &[u32],
            place: &[u32],
            texels: &[u8],
        ) -> Result<(), JsValue> {
            let (size, place) =
                validate_shores(size, place, texels.len()).map_err(JsValue::from_str)?;
            self.board
                .update_shores(&self.device, &self.queue, size, place, texels)
                .map_err(JsValue::from_str)
        }

        /// `[seat, [[tile, id, tier, era, faction, walls, approaches, burnt, color], ...]]`, by tile.
        pub fn update_cities(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_cities(json).map_err(JsValue::from)
        }

        /// The tiles whose town stands as a solid piece. The page draws the rest.
        pub fn towns(&self) -> Vec<u32> {
            self.board.towns()
        }

        /// The tiles whose land work, camp or ruin stands as a solid piece. The page draws the rest.
        pub fn works(&self) -> Vec<u32> {
            self.board.works()
        }

        /// Where each of those stands on its hex, four numbers each (`Board::work_sides`).
        pub fn work_sides(&self) -> Vec<f32> {
            self.board.work_sides().into_flattened()
        }

        /// The tiles whose natural wonder has ground of its own. The page paints the rest.
        pub fn wonders(&self) -> Vec<u32> {
            self.board.wonders()
        }

        /// `[seat, [{tile, kind, upgraded, pillaged, occupied}, ...]]`, by tile.
        pub fn update_improvements(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_improvements(json).map_err(JsValue::from)
        }

        /// The tiles whose built wonder, finished or begun, stands as a solid piece. The page paints the rest.
        pub fn landmarks(&self) -> Vec<u32> {
            self.board.landmarks()
        }

        /// The wonders and Yam Relay Stations this seat is told of, also on land it has not explored: `[seat, [[tile, building],
        /// ...]]`, by tile. One still being built adds its stage, 1 to 3: `[tile, building, stage]`.
        pub fn update_landmarks(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_landmarks(json).map_err(JsValue::from)
        }

        /// Camps, ruins and tombs: `[seat, [{tile, kind}, ...]]`, by tile.
        pub fn update_sites(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_sites(json).map_err(JsValue::from)
        }

        /// The hexes in sight where this seat sees Fish: `[seat, [tile, ...]]`, in order. A school swims in each.
        pub fn update_fish(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_fish(json).map_err(JsValue::from)
        }

        /// Where this seat's road traffic travels this turn, and the hexes nobody goes to: `[seat, [{path, load, era}, ...], [tile, ...]]`.
        /// Loaded caravans go along each road for Food, Production, and research diffusion.
        pub fn update_caravans(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_caravans(json).map_err(JsValue::from)
        }

        /// The edges each hex's road leaves by, a bit for each, from the east clockwise. One byte a hex, 0 where unknown.
        pub fn update_roads(&mut self, edges: &[u8]) -> Result<(), JsValue> {
            validate_tile_bytes(edges).map_err(JsValue::from_str)?;
            self.board.update_roads(edges).map_err(JsValue::from)
        }

        /// The sides of each hex along which its owner has a border line, a bit for each, from the east clockwise.
        pub fn update_borders(&mut self, sides: &[u8]) -> Result<(), JsValue> {
            validate_tile_bytes(sides).map_err(JsValue::from_str)?;
            self.board.update_borders(sides).map_err(JsValue::from)
        }

        /// Name everyone the coming frames may show: `[seat, [{id, kind, faction, color}, ...]]`. The faction is null for an
        /// empire not met, the color four bytes.
        pub fn update_units(&mut self, json: &str) -> Result<(), JsValue> {
            validate_packet_json(json).map_err(JsValue::from_str)?;
            self.board.update_units(json).map_err(JsValue::from)
        }

        /// Place the named units, seventeen numbers each: where the unit rests, then how far it leans east and south, come last, until the next call. Returns the ids that stand as solid pieces.
        pub fn pose_units(&mut self, rows: &[f32]) -> Vec<u32> {
            let safe = sanitize_pose_rows(rows);
            self.board.pose_units(&safe)
        }

        /// One of the 2D map's four painted open grounds, 1024 px square.
        pub fn install_ground(
            &mut self,
            name: &str,
            canvas: web_sys::HtmlCanvasElement,
        ) -> Result<(), JsValue> {
            let (source, size) = picture(canvas);
            validate_ground_size(size.width, size.height).map_err(JsValue::from_str)?;
            let copy = |to: wgpu::TexelCopyTextureInfo| {
                let to = to.to_tagged(wgpu::PredefinedColorSpace::Srgb, false);
                self.queue.copy_external_image_to_texture(&source, to, size);
            };
            self.board
                .install_ground(&self.device, &self.queue, name, copy)
                .map_err(JsValue::from_str)
        }

        /// The packs of solid models this board needs and has not got: folders under `map-gpu/board/`.
        pub fn packs_wanted(&self) -> Vec<String> {
            self.board.packs_wanted()
        }

        /// Whether units may show their finer models from close by. Off, those are neither fetched nor drawn.
        pub fn show_close_ups(&mut self, on: bool) {
            self.board.close_ups = on;
        }

        /// The finer packs that the view asks for as it comes near a unit. Nothing waits for them.
        pub fn packs_close(&self) -> Vec<String> {
            self.board.packs_close()
        }

        /// The packs this board will probably need next, read off what the seat knows. Fetch them while nothing else loads,
        /// so that they are in the browser's cache by then, and install them only once `packs_wanted` names them.
        pub fn packs_ahead(&self) -> Vec<String> {
            self.board.packs_ahead()
        }

        /// One pack's files by name: a picture as an `ImageBitmap`, unpacked with `premultiplyAlpha` and
        /// `colorSpaceConversion` both 'none', and any other as a `Uint8Array`. The pictures are closed.
        pub fn install_pack(&mut self, name: &str, files: &js_sys::Object) -> Result<(), JsValue> {
            use js_sys::{Object, Reflect, Uint8Array};
            validate_pack_name(name).map_err(JsValue::from_str)?;
            let device_max_dim = self.device.limits().max_texture_dimension_2d;
            let mut data = BTreeMap::new();
            let mut pictures = CloseBitmaps(BTreeMap::new());
            let mut total_bytes = 0usize;
            for (file_count, key) in Object::keys(files).iter().enumerate() {
                let held = Reflect::get(files, &key)?;
                let file = key.as_string().ok_or("Invalid file name")?;
                match held.dyn_into::<web_sys::ImageBitmap>() {
                    Ok(picture) => {
                        let w = picture.width();
                        let h = picture.height();
                        if let Err(msg) = validate_pack_picture_size(w, h, device_max_dim) {
                            picture.close();
                            return Err(msg.into());
                        }
                        let approx_bytes =
                            usize::try_from(u64::from(w) * u64::from(h) * 4).unwrap_or(usize::MAX);
                        total_bytes = match check_pack_budget(file_count, total_bytes, approx_bytes)
                        {
                            Ok(next) => next,
                            Err(msg) => {
                                picture.close();
                                return Err(msg.into());
                            }
                        };
                        if let Some(prev) = pictures.0.insert(file, picture) {
                            prev.close();
                        }
                    }
                    Err(held) => {
                        let bytes = held.dyn_into::<Uint8Array>()?;
                        total_bytes =
                            check_pack_budget(file_count, total_bytes, bytes.length() as usize)
                                .map_err(JsValue::from_str)?;
                        data.insert(file, bytes.to_vec());
                    }
                }
            }
            let manifest = data
                .get("manifest.json")
                .ok_or_else(|| JsValue::from_str("No manifest.json"))?;
            let poses_len = data.get("poses.f32").map(Vec::len);
            validate_pack_manifest(name, manifest, poses_len, device_max_dim)
                .map_err(JsValue::from_str)?;
            let copy = |file: &str, size: [u32; 2], to: wgpu::TexelCopyTextureInfo| {
                let picture = pictures.0.get(file).ok_or_else(|| format!("No {file}"))?;
                if [picture.width(), picture.height()] != size {
                    return Err(format!("{file} is not {size:?}"));
                }
                let source = wgpu::CopyExternalImageSourceInfo {
                    source: wgpu::ExternalImageSource::ImageBitmap(picture.clone()),
                    origin: wgpu::Origin2d::ZERO,
                    flip_y: false,
                };
                let whole = wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                };
                let to = to.to_tagged(wgpu::PredefinedColorSpace::Srgb, false);
                self.queue
                    .copy_external_image_to_texture(&source, to, whole);
                Ok(())
            };
            let done = self
                .board
                .install_pack(&self.device, &self.queue, name, &data, &copy);
            drop(pictures);
            done.map_err(JsValue::from)
        }

        /// Whether the last frame left ground to paint, so that another should follow though nothing moves.
        pub fn painting(&self) -> bool {
            self.board.painting()
        }

        /// A page of marks that comes in parts (`tablePage.ts`), while another one shows.
        pub fn begin_page(&mut self, w: u32, h: u32) -> Result<(), JsValue> {
            validate_page_size([w, h], self.device.limits().max_texture_dimension_2d)
                .map_err(JsValue::from_str)?;
            (self.board.begin_page(&self.device, [w, h])).map_err(JsValue::from_str)
        }

        pub fn page_part(
            &mut self,
            canvas: web_sys::HtmlCanvasElement,
            x: u32,
            y: u32,
        ) -> Result<(), JsValue> {
            let (source, size) = picture(canvas);
            validate_page_part([x, y], [size.width, size.height]).map_err(JsValue::from_str)?;
            let copy = |to: wgpu::TexelCopyTextureInfo| {
                let to = to.to_tagged(wgpu::PredefinedColorSpace::Srgb, true);
                self.queue.copy_external_image_to_texture(&source, to, size);
            };
            self.board
                .page_part([x, y], [size.width, size.height], copy)
                .map_err(JsValue::from_str)
        }

        pub fn take_page(
            &mut self,
            left: f32,
            top: f32,
            width: f32,
            height: f32,
        ) -> Result<(), JsValue> {
            validate_page_place(left, top, width, height).map_err(JsValue::from_str)?;
            let marks = [left, top, width, height];
            self.board
                .take_page(&self.device, &self.queue, marks)
                .map_err(JsValue::from_str)
        }

        pub fn finish_page(
            &mut self,
            slot: usize,
            left: f32,
            top: f32,
            width: f32,
            height: f32,
            show: bool,
        ) -> Result<(), JsValue> {
            validate_page_place(left, top, width, height).map_err(JsValue::from_str)?;
            let marks = [left, top, width, height];
            self.board
                .finish_page(&self.device, &self.queue, slot, marks, show)
                .map_err(JsValue::from_str)
        }

        pub fn keep_page(&mut self, slot: usize) {
            self.board.keep_page(slot);
        }

        pub fn show_page(&mut self, slot: usize) {
            self.board.show_page(slot);
        }

        /// Whether dust rises round something just built, so that the next frame should follow at once.
        pub fn rising(&self) -> bool {
            self.board.rising()
        }

        /// Give one mountain range that the last picture did not show the look it should have. Whether there was one: then ask
        /// `get_ready` again before the next picture.
        pub fn turn_range(&mut self) -> bool {
            self.board.turn_range()
        }

        /// The coming packets show another moment of the game, not the next one, so nothing in them counts as just built.
        pub fn look_away(&mut self) {
            self.board.look_away();
        }

        /// Frames per second requested by visible models on the page's idle tick.
        pub fn ambient(&self) -> u8 {
            self.board.ambient()
        }

        /// A pending turn can use the second slot for the next seat-visible view.
        pub fn has_pending_frame(&self) -> bool {
            self.pending.has_pending()
        }

        /// The host can coalesce camera changes before preparing another frame.
        pub fn busy(&self) -> bool {
            self.pending.busy()
        }

        /// Do a small part of what the next frame would have to do first, and say whether it is all done. Before it shows another
        /// map or player, the page asks once a frame until it is.
        pub fn get_ready(&mut self) -> bool {
            self.board.get_ready(&self.device, &self.queue)
        }

        /// Switch before the page asks which model packs to fetch.
        pub fn set_low_quality(&mut self, low: bool) {
            self.board.set_low_quality(&self.device, low);
        }

        /// Toggle opt-in multi-figure unit squads without rebuilding the board or reloading packs.
        pub fn set_unit_squads(&mut self, enabled: bool) {
            self.board.set_unit_squads(enabled);
        }

        /// Draw one frame as `set_view` last said, `w` by `h` device pixels. False when it has to wait.
        pub fn draw_view(&mut self, w: u32, h: u32, seconds: f32) -> Result<bool, JsValue> {
            let DrawDecision::Draw([w, h]) =
                validate_draw_frame(w, h, seconds, self.device.limits().max_texture_dimension_2d)
                    .map_err(JsValue::from_str)?
            else {
                return Ok(false);
            };
            if self.busy() || self.board.view().is_none() {
                return Ok(false);
            }
            if (self.config.width, self.config.height) != (w, h) {
                (self.config.width, self.config.height) = (w, h);
                self.surface.configure(&self.device, &self.config);
            }
            let frame = match self.surface.get_current_texture() {
                CurrentSurfaceTexture::Success(t) | CurrentSurfaceTexture::Suboptimal(t) => t,
                CurrentSurfaceTexture::Outdated => {
                    self.surface.configure(&self.device, &self.config);
                    return Ok(false);
                }
                CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                    return Ok(false);
                }
                _ => return Err("WebGPU surface unavailable".into()),
            };
            let screen = frame.texture.create_view(&Default::default());
            self.board
                .draw(&self.device, &self.queue, &screen, [w, h], seconds);
            let pending = self.pending.clone();
            pending.begin();
            self.queue.on_submitted_work_done(move || {
                pending.complete();
            });
            self.queue.present(frame);
            Ok(true)
        }
    }

    impl Drop for WebMap {
        fn drop(&mut self) {
            self.device.destroy();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::validate_candidate_view;

        #[test]
        fn singular_view_is_rejected_against_real_renderer_view() {
            assert!(validate_candidate_view(1e6, 1e6, 1000.0, 20.0, 0.0, 1.0, 1.0).is_err());
            assert!(validate_candidate_view(-1e6, 1e6, 1000.0, 20.0, 90.0, 1.0, 1.0).is_err());
            assert!(validate_candidate_view(900.0, 700.0, 1.25, 50.0, 0.0, 1440.0, 900.0).is_ok());
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::{WebMap, open_map, validate_candidate_view};
