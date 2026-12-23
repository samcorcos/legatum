//! Offscreen rendering to an RGBA image: tests, golden images and the save-to-PNG tool.

use crate::camera::Camera;
use crate::gpu::MapRenderer;
use crate::scene::Mesh;

pub struct Headless {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
    renderer: MapRenderer,
}

/// Not sRGB: the renderer blends sRGB-encoded values, as a browser canvas does.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Headless {
    /// A GPU device with no window, or `None` when the machine has no usable adapter.
    pub fn new() -> Option<Headless> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }))
        .ok()?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("legatum-render headless"),
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .ok()?;
        let renderer = MapRenderer::new(&device, &queue, FORMAT);
        Some(Headless {
            device,
            queue,
            adapter_name,
            renderer,
        })
    }

    /// Show these painted land chunks under the mesh (see [`MapRenderer::set_chunks`]).
    pub fn set_chunks(&mut self, chunks: &[crate::chunks::Painted]) {
        self.renderer.set_chunks(&self.device, &self.queue, chunks);
    }

    /// Show these painted pieces over the mesh (see [`MapRenderer::set_sprites`]).
    pub fn set_sprites(&mut self, quads: &[crate::pieces::SpriteQuad]) {
        self.renderer.set_sprites(&self.device, &self.queue, quads);
    }

    /// Show the turn's marks over the mesh (see [`MapRenderer::set_overlay`]).
    pub fn set_overlay(&mut self, mesh: &Mesh, quads: &[crate::pieces::SpriteQuad]) {
        self.renderer
            .set_overlay(&self.device, &self.queue, mesh, quads);
    }

    /// Show marks over the pieces (see [`MapRenderer::set_top_mesh`] and [`MapRenderer::set_top_sprites`]).
    pub fn set_top(&mut self, mesh: &Mesh, quads: &[crate::pieces::SpriteQuad]) {
        self.renderer.set_top_mesh(&self.device, mesh);
        self.renderer
            .set_top_sprites(&self.device, &self.queue, quads);
    }

    /// Show a moment of the fighting over the pieces (see [`MapRenderer::set_effects`]).
    pub fn set_effects(&mut self, frame: crate::effects::FxFrame) {
        self.renderer.set_effects(&self.device, &self.queue, frame);
    }

    /// The renderer, for what the wrappers above do not reach.
    pub fn renderer(&mut self) -> &mut MapRenderer {
        &mut self.renderer
    }

    /// Render `mesh` at `w` x `h` and read it back as tightly packed RGBA rows.
    pub fn render(&mut self, mesh: &Mesh, camera: &Camera, w: u32, h: u32) -> Vec<u8> {
        self.renderer.set_mesh(&self.device, mesh);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        self.renderer
            .draw(&self.device, &self.queue, &view, w, h, camera);

        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("headless readback"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = slice.get_mapped_range().expect("mapped");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            let start = y * row as usize;
            out.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        out
    }
}
