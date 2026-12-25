//! The browser owns the canvas. The board and its shaders stay in legatum-render.
#![cfg(target_arch = "wasm32")]

use legatum_render::Board;
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};
use wasm_bindgen::prelude::*;
use wgpu::{CurrentSurfaceTexture, Device, Queue, Surface, SurfaceConfiguration};

#[wasm_bindgen]
pub struct WebMap {
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    board: Board,
    pending: Arc<AtomicU32>,
}

#[wasm_bindgen]
pub async fn open_map(
    canvas: web_sys::HtmlCanvasElement,
    lost: js_sys::Function,
) -> Result<WebMap, JsValue> {
    let (w, h) = (canvas.width().max(1), canvas.height().max(1));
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
    device.set_device_lost_callback(move |_, _| {
        let _ = lost.call1(&JsValue::UNDEFINED, &"The graphics device was lost".into());
    });
    surface.configure(&device, &config);
    let board = Board::new(&device, config.format);
    Ok(WebMap {
        device,
        queue,
        surface,
        config,
        board,
        pending: Arc::default(),
    })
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
        self.board
            .set_view([aim_x, aim_y], zoom, lean, turn, [width, height])
            .map(|m| m.to_cols_array().to_vec())
            .ok_or_else(|| "Invalid view".into())
    }

    /// The height of the drawn ground. Unknown land lies at 0.
    pub fn ground(&self, x: f32, y: f32) -> f32 {
        self.board.ground(x, y)
    }

    /// `[x, y]` where a piece posed at a place stands as seen now: a garrison steps out in front of its town. Hang its
    /// badge and ring there.
    pub fn stand(&self, x: f32, y: f32) -> Vec<f32> {
        self.board.stand([x, y]).to_vec()
    }

    /// `[x, y, tile]` where the line of sight through a point of the screen first meets the ground. Empty off the map.
    pub fn pick(&self, px: f32, py: f32) -> Vec<f32> {
        self.board
            .pick([px, py])
            .map_or(Vec::new(), |([x, y], tile)| vec![x, y, tile as f32])
    }

    /// `[aim_x, aim_y]` that brings the board's point (`x`, `y`), at height `z`, under a point of the screen, for a drag
    /// or a zoom that holds what is under the pointer. Empty above the horizon.
    pub fn aim_for(&self, x: f32, y: f32, z: f32, px: f32, py: f32) -> Vec<f32> {
        let aim = self
            .board
            .view()
            .and_then(|v| v.aim_for([x, y], z, [px, py]));
        aim.map_or(Vec::new(), |aim| aim.to_vec())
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
        self.board.update(&self.device, json).map_err(JsValue::from)
    }

    /// One rectangle of the painted map's shoreline and rivers.
    pub fn update_shores(
        &mut self,
        size: &[u32],
        place: &[u32],
        texels: &[u8],
    ) -> Result<(), JsValue> {
        let (Ok(size), Ok(place)) = (size.try_into(), place.try_into()) else {
            return Err("Invalid shore rectangle".into());
        };
        self.board
            .update_shores(&self.device, &self.queue, size, place, texels)
            .map_err(JsValue::from_str)
    }

    /// `[seat, [[tile, id, tier, era, faction, walls, approaches], ...]]`, by tile.
    pub fn update_cities(&mut self, json: &str) -> Result<(), JsValue> {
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

    /// The tiles whose natural wonder has ground of its own. The page paints the rest.
    pub fn wonders(&self) -> Vec<u32> {
        self.board.wonders()
    }

    /// `[seat, [{tile, kind, upgraded, pillaged, occupied}, ...]]`, by tile.
    pub fn update_improvements(&mut self, json: &str) -> Result<(), JsValue> {
        self.board.update_improvements(json).map_err(JsValue::from)
    }

    /// The tiles whose built wonder, finished or begun, stands as a solid piece. The page paints the rest.
    pub fn landmarks(&self) -> Vec<u32> {
        self.board.landmarks()
    }

    /// The wonders and Yam Relay Stations this seat is told of, also on land it has not explored: `[seat, [[tile, building],
    /// ...]]`, by tile. One still being built adds its stage, 1 to 3: `[tile, building, stage]`.
    pub fn update_landmarks(&mut self, json: &str) -> Result<(), JsValue> {
        self.board.update_landmarks(json).map_err(JsValue::from)
    }

    /// Camps, ruins and tombs: `[seat, [{tile, kind}, ...]]`, by tile.
    pub fn update_sites(&mut self, json: &str) -> Result<(), JsValue> {
        self.board.update_sites(json).map_err(JsValue::from)
    }

    /// The edges each hex's road leaves by, a bit for each, from the east clockwise. One byte a hex, 0 where unknown.
    pub fn update_roads(&mut self, edges: &[u8]) -> Result<(), JsValue> {
        self.board.update_roads(edges).map_err(JsValue::from)
    }

    /// The sides of each hex along which its owner has a border line, a bit for each, from the east clockwise.
    pub fn update_borders(&mut self, sides: &[u8]) -> Result<(), JsValue> {
        self.board.update_borders(sides).map_err(JsValue::from)
    }

    /// Name everyone the coming frames may show: `[seat, [{id, kind, faction, color}, ...]]`. The faction is null for an
    /// empire not met, the color four bytes.
    pub fn update_units(&mut self, json: &str) -> Result<(), JsValue> {
        self.board.update_units(json).map_err(JsValue::from)
    }

    /// Place the named units, thirteen numbers each, until the next call. Returns the ids that stand as solid pieces.
    pub fn pose_units(&mut self, rows: &[f32]) -> Vec<u32> {
        self.board.pose_units(rows)
    }

    /// One of the 2D map's four painted open grounds, 1024 px square.
    pub fn install_ground(
        &mut self,
        name: &str,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<(), JsValue> {
        let (source, size) = picture(canvas);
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

    /// The packs this board will probably need next, read off what the seat knows. Fetch them while nothing else loads,
    /// so that they are in the browser's cache by then, and install them only once `packs_wanted` names them.
    pub fn packs_ahead(&self) -> Vec<String> {
        self.board.packs_ahead()
    }

    /// One pack's files by name: a picture as an `ImageBitmap`, unpacked with `premultiplyAlpha` and
    /// `colorSpaceConversion` both 'none', and any other as a `Uint8Array`. The pictures are closed.
    pub fn install_pack(&mut self, name: &str, files: &js_sys::Object) -> Result<(), JsValue> {
        use js_sys::{Object, Reflect, Uint8Array};
        let (mut data, mut pictures) = (BTreeMap::new(), BTreeMap::new());
        for key in Object::keys(files).iter() {
            let held = Reflect::get(files, &key)?;
            let file = key.as_string().ok_or("Invalid file name")?;
            match held.dyn_into::<web_sys::ImageBitmap>() {
                Ok(picture) => drop(pictures.insert(file, picture)),
                Err(held) => drop(data.insert(file, held.dyn_into::<Uint8Array>()?.to_vec())),
            }
        }
        let copy = |file: &str, size: [u32; 2], to: wgpu::TexelCopyTextureInfo| {
            let picture = pictures.get(file).ok_or_else(|| format!("No {file}"))?;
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
        pictures.values().for_each(web_sys::ImageBitmap::close);
        done.map_err(JsValue::from)
    }

    /// Whether the last frame left ground to paint, so that another should follow though nothing moves.
    pub fn painting(&self) -> bool {
        self.board.painting()
    }

    /// Whether the lamp is still on its way to newly known land, so that another frame should follow though nothing moves.
    pub fn gliding(&self) -> bool {
        self.board.gliding()
    }

    /// A pending turn can use the second slot for the next seat-visible view.
    pub fn has_pending_frame(&self) -> bool {
        self.pending.load(Ordering::Relaxed) != 0
    }

    /// The host can coalesce camera changes before preparing another frame.
    pub fn busy(&self) -> bool {
        self.pending.load(Ordering::Relaxed) >= 2
    }

    /// Do a small part of what the next frame would have to do first, and say whether it is all done. Before it shows another
    /// map or player, the page asks once a frame until it is.
    pub fn get_ready(&mut self) -> bool {
        self.board.get_ready(&self.device, &self.queue)
    }

    /// Draw one frame as `set_view` last said, `w` by `h` device pixels. False when it has to wait.
    pub fn draw_view(&mut self, w: u32, h: u32, seconds: f32) -> Result<bool, JsValue> {
        if w == 0 || h == 0 || self.busy() || self.board.view().is_none() {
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
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return Ok(false),
            _ => return Err("WebGPU surface unavailable".into()),
        };
        let screen = frame.texture.create_view(&Default::default());
        self.board
            .draw(&self.device, &self.queue, &screen, [w, h], seconds);
        let pending = self.pending.clone();
        pending.fetch_add(1, Ordering::Relaxed);
        self.queue.on_submitted_work_done(move || {
            pending.fetch_sub(1, Ordering::Relaxed);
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
