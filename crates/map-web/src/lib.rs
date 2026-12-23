//! The browser owns the canvas. Map geometry and shaders stay in legatum-render.
#![cfg(target_arch = "wasm32")]

use legatum_core::view::PlayerView;
use legatum_render::{Camera, Landscape};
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
    landscape: Landscape,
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
    device.set_device_lost_callback(move |_, _| {
        let _ = lost.call0(&JsValue::UNDEFINED);
    });
    surface.configure(&device, &config);
    let landscape = Landscape::new(&device, config.format);
    Ok(WebMap {
        device,
        queue,
        surface,
        config,
        landscape,
        pending: Arc::default(),
    })
}

#[wasm_bindgen]
impl WebMap {
    /// One filtered revision, never an engine or a whole save.
    pub fn update(&mut self, json: &str) -> Result<(), JsValue> {
        let view: PlayerView = serde_json::from_str(json).map_err(|e| {
            self.landscape.clear();
            e.to_string()
        })?;
        self.landscape.set_view(&self.device, &self.queue, &view);
        Ok(())
    }

    /// The host can coalesce camera changes before preparing another frame.
    pub fn busy(&self) -> bool {
        self.pending.load(Ordering::Relaxed) >= 2
    }

    /// Size and scale are physical pixels. Center coordinates remain in world units.
    pub fn draw(
        &mut self,
        w: u32,
        h: u32,
        x: f32,
        y: f32,
        zoom: f32,
        seconds: f32,
    ) -> Result<bool, JsValue> {
        if w == 0 || h == 0 || self.busy() {
            return Ok(false);
        }
        if (self.config.width, self.config.height) != (w, h) {
            self.config.width = w;
            self.config.height = h;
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
        let target = frame.texture.create_view(&Default::default());
        self.landscape.draw(
            &self.device,
            &self.queue,
            &target,
            [w, h],
            &Camera {
                center: [x, y],
                zoom,
            },
            seconds,
        );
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
