//! Draws the map with wgpu: the painted land chunks ([`crate::chunks`]) as textured squares, then a [`Mesh`] of
//! what stands on the land, uploaded once per view change, then the turn's marks ([`crate::overlay`]: a mesh and
//! painted marks, uploaded when they change), then the painted units and city banners ([`crate::pieces`]) as
//! textured squares. One pipeline; the camera is a uniform. Works on any target wgpu can reach
//! (Metal, Vulkan, GL, WebGPU, WebGL2).
//!
//! The target must not be an sRGB format: colours and textures stay sRGB-encoded end to end, so blending happens on
//! the encoded values as in a browser canvas (a soft halo or an anti-aliased rule then looks as on the web).

use crate::camera::Camera;
use crate::chunks::Painted;
use crate::effects::FxFrame;
use crate::palette;
use crate::pieces::SpriteQuad;
use crate::scene::{CHUNK, Mesh, SPRITE, VIGNETTE, Vertex};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Multisampling for smooth hex edges.
pub const SAMPLES: u32 = 4;

pub struct MapRenderer {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    chunk_layout: wgpu::BindGroupLayout,
    /// Bound for the mesh (the bind group must always be complete).
    no_chunk: wgpu::BindGroup,
    /// Uploaded chunks, kept while the same painting is shown; the ones to draw this frame, in order, with the
    /// world rectangle each covers.
    chunks: Vec<(Arc<tiny_skia::Pixmap>, [f32; 4], wgpu::BindGroup)>,
    chunk_vertices: Option<wgpu::Buffer>,
    /// The screen's soft dark edge, over the painted land and under the marks and pieces. Drawn only with painted land.
    vignette: MeshBuffers,
    /// At most this many new chunk textures a frame (None: all of them). The rest wait for later frames, showing
    /// the older painting of the same place meanwhile (or the stand-in under it).
    chunk_budget: Option<usize>,
    /// Chunk textures uploaded so far (tests and measurements).
    chunk_uploads: u64,
    /// The units and city banners.
    sprites: SpriteLayer,
    mesh: MeshBuffers,
    /// The marks of the turn being planned ([`crate::overlay`]): a mesh, then painted marks, over the land and the
    /// mesh and under the pieces.
    overlay_mesh: MeshBuffers,
    overlay_sprites: SpriteLayer,
    /// The marks over the units and banners (the web's picker and air marks, the air rings' labels): a mesh, then
    /// painted marks.
    top_mesh: MeshBuffers,
    top_sprites: SpriteLayer,
    /// The turn's fights ([`crate::effects`]), over everything.
    effects: EffectsLayer,
    format: wgpu::TextureFormat,
    msaa: Option<(wgpu::TextureView, u32, u32)>,
}

impl MapRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map globals"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("map chunks"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bind_group = bind(device, &layout, &globals, &sampler);
        let chunk_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map chunk"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2)],
        });
        // A 1-pixel stand-in keeps the chunk bind group complete while the mesh draws (flat colours ignore it).
        let blank = upload(device, queue, 1, 1, &[255; 4], TEXELS);
        let no_chunk = chunk_bind(device, &chunk_layout, &blank);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&layout), Some(&chunk_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4, 2 => Float32x2, 3 => Uint8x4],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mut vignette = MeshBuffers::default();
        vignette.set(device, &vignette_mesh());
        MapRenderer {
            pipeline,
            globals,
            bind_group,
            chunk_layout,
            no_chunk,
            chunks: Vec::new(),
            chunk_vertices: None,
            vignette,
            chunk_budget: None,
            chunk_uploads: 0,
            sprites: SpriteLayer::default(),
            mesh: MeshBuffers::default(),
            overlay_mesh: MeshBuffers::default(),
            overlay_sprites: SpriteLayer::default(),
            top_mesh: MeshBuffers::default(),
            top_sprites: SpriteLayer::default(),
            effects: EffectsLayer::default(),
            format,
            msaa: None,
        }
    }

    /// Show these painted land chunks under the mesh, bottom first (call every frame: only new paintings upload, at
    /// most the budget's worth a frame).
    pub fn set_chunks(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, chunks: &[Painted]) {
        let mut old = std::mem::take(&mut self.chunks);
        let mut budget = self.chunk_budget.unwrap_or(usize::MAX);
        let mut vertices = Vec::with_capacity(chunks.len() * 6);
        for c in chunks {
            let (pixels, group) = match old.iter().position(|(p, _, _)| Arc::ptr_eq(p, &c.pixels)) {
                Some(k) => {
                    let (p, _, g) = old.swap_remove(k);
                    (p, g)
                }
                None if budget > 0 => {
                    budget -= 1;
                    self.chunk_uploads += 1;
                    let px = &c.pixels;
                    let view = upload(device, queue, px.width(), px.height(), px.data(), TEXELS);
                    (
                        c.pixels.clone(),
                        chunk_bind(device, &self.chunk_layout, &view),
                    )
                }
                // Over budget: the older painting of the same place until a later frame uploads this one.
                None => match old.iter().position(|(_, r, _)| *r == c.rect) {
                    Some(k) => {
                        let (p, _, g) = old.swap_remove(k);
                        (p, g)
                    }
                    None => continue,
                },
            };
            let [x0, y0, x1, y1] = c.rect;
            let style = [CHUNK, 0, 0, 0];
            for (pos, uv) in [
                ([x0, y0], [0.0, 0.0]),
                ([x1, y0], [1.0, 0.0]),
                ([x1, y1], [1.0, 1.0]),
                ([x0, y0], [0.0, 0.0]),
                ([x1, y1], [1.0, 1.0]),
                ([x0, y1], [0.0, 1.0]),
            ] {
                vertices.push(Vertex {
                    pos,
                    color: [255; 4],
                    uv,
                    style,
                });
            }
            self.chunks.push((pixels, c.rect, group));
        }
        self.chunk_vertices = (!vertices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map chunks"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
    }

    /// Upload at most `budget` new chunk textures a frame (None: every one at once, as tests and tools want). A
    /// turn can bring a dozen repainted chunks back in the same frame; uploading them all would stall it.
    pub fn set_chunk_budget(&mut self, budget: Option<usize>) {
        self.chunk_budget = budget;
    }

    /// Chunk textures uploaded since the renderer was made.
    pub fn chunk_uploads(&self) -> u64 {
        self.chunk_uploads
    }

    /// Whether every chunk last given to [`MapRenderer::set_chunks`] is shown in its own painting.
    pub fn chunks_current(&self, chunks: &[Painted]) -> bool {
        chunks.len() == self.chunks.len()
            && chunks
                .iter()
                .zip(&self.chunks)
                .all(|(c, (p, _, _))| Arc::ptr_eq(&c.pixels, p))
    }

    /// Show these painted pieces over the mesh, bottom first (call every frame: only new paintings upload).
    pub fn set_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quads: &[SpriteQuad],
    ) {
        self.sprites
            .set(device, queue, &self.chunk_layout, quads, "map pieces");
    }

    /// Replace what is drawn (call when the view changes, not every frame).
    pub fn set_mesh(&mut self, device: &wgpu::Device, mesh: &Mesh) {
        self.mesh.set(device, mesh);
    }

    /// Replace the overlay: its lines and washes, then its painted marks (call when it changes, not every frame).
    pub fn set_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &Mesh,
        quads: &[SpriteQuad],
    ) {
        self.overlay_mesh.set(device, mesh);
        self.overlay_sprites
            .set(device, queue, &self.chunk_layout, quads, "map overlay");
    }

    /// Replace the lines and washes over the pieces ([`crate::overlay::Overlay::top`]; call when they change).
    pub fn set_top_mesh(&mut self, device: &wgpu::Device, mesh: &Mesh) {
        self.top_mesh.set(device, mesh);
    }

    /// Show these painted marks over the pieces, under the fights (each frame they move, like the pieces).
    pub fn set_top_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quads: &[SpriteQuad],
    ) {
        self.top_sprites.set(
            device,
            queue,
            &self.chunk_layout,
            quads,
            "map marks over the pieces",
        );
    }

    /// Show this moment of the fighting over the pieces (call every frame while it plays, then once with nothing).
    pub fn set_effects(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: FxFrame) {
        self.effects.set(device, queue, &self.chunk_layout, frame);
    }

    fn msaa_view(&mut self, device: &wgpu::Device, w: u32, h: u32) -> &wgpu::TextureView {
        if !matches!(self.msaa, Some((_, mw, mh)) if mw == w && mh == h) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("map msaa"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.msaa = Some((tex.create_view(&Default::default()), w, h));
        }
        &self.msaa.as_ref().expect("just made").0
    }

    /// Draw the map into `target` (`w` x `h` pixels) as seen by `camera`, where the camera's zoom
    /// counts target pixels.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        w: u32,
        h: u32,
        camera: &Camera,
    ) {
        let matrix = camera.matrix(w as f32, h as f32);
        queue.write_buffer(&self.globals, 0, bytemuck::cast_slice(&matrix));
        let bg = palette::BACKGROUND;
        let clear = wgpu::Color {
            r: bg[0] as f64 / 255.0,
            g: bg[1] as f64 / 255.0,
            b: bg[2] as f64 / 255.0,
            a: 1.0,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let msaa = self.msaa_view(device, w, h).clone();
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa,
                    depth_slice: None,
                    resolve_target: Some(target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            if let Some(cv) = &self.chunk_vertices {
                pass.set_vertex_buffer(0, cv.slice(..));
                for (k, (_, _, group)) in self.chunks.iter().enumerate() {
                    pass.set_bind_group(1, group, &[]);
                    let first = k as u32 * 6;
                    pass.draw(first..first + 6, 0..1);
                }
            }
            self.mesh.draw(&mut pass, &self.no_chunk);
            if self.chunk_vertices.is_some() {
                self.vignette.draw(&mut pass, &self.no_chunk);
            }
            self.overlay_mesh.draw(&mut pass, &self.no_chunk);
            self.overlay_sprites.draw(&mut pass);
            self.sprites.draw(&mut pass);
            self.top_mesh.draw(&mut pass, &self.no_chunk);
            self.top_sprites.draw(&mut pass);
            self.effects.draw(&mut pass);
        }
        queue.submit([encoder.finish()]);
    }
}

/// The whole screen as one square in clip space, for the vignette.
fn vignette_mesh() -> Mesh {
    let corner = |x: f32, y: f32| Vertex {
        pos: [2.0 * x - 1.0, 1.0 - 2.0 * y],
        color: palette::VIGNETTE,
        uv: [x, y],
        style: [VIGNETTE, 0, 0, 0],
    };
    Mesh {
        vertices: vec![
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(1.0, 1.0),
            corner(0.0, 1.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}

/// An indexed mesh on the GPU.
#[derive(Default)]
struct MeshBuffers {
    buffers: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
}

impl MeshBuffers {
    fn set(&mut self, device: &wgpu::Device, mesh: &Mesh) {
        self.buffers = (!mesh.indices.is_empty()).then(|| {
            let v = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map vertices"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let i = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            (v, i, mesh.indices.len() as u32)
        });
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, no_chunk: &wgpu::BindGroup) {
        if let Some((v, i, n)) = &self.buffers {
            pass.set_bind_group(1, no_chunk, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*n, 0, 0..1);
        }
    }
}

/// Painted squares on the GPU, each from its own texture, kept while the same painting is shown, in the order
/// drawn this frame (a painting drawn twice is listed twice).
#[derive(Default)]
struct SpriteLayer {
    sprites: Vec<(Arc<tiny_skia::Pixmap>, wgpu::BindGroup)>,
    vertices: Option<wgpu::Buffer>,
}

impl SpriteLayer {
    fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        quads: &[SpriteQuad],
        label: &str,
    ) {
        type Groups = std::collections::HashMap<*const tiny_skia::Pixmap, wgpu::BindGroup>;
        let mut old: Groups = self
            .sprites
            .drain(..)
            .map(|(p, g)| (Arc::as_ptr(&p), g))
            .collect();
        let mut now = Groups::new();
        let mut vertices = Vec::with_capacity(quads.len() * 6);
        for q in quads {
            let key = Arc::as_ptr(&q.pixels);
            let group = match now.get(&key).cloned().or_else(|| old.remove(&key)) {
                Some(g) => g,
                None => {
                    let px = &q.pixels;
                    let view = upload(device, queue, px.width(), px.height(), px.data(), TEXELS);
                    chunk_bind(device, layout, &view)
                }
            };
            now.insert(key, group.clone());
            let [x0, y0, x1, y1] = q.rect;
            let [u0, v0, u1, v1] = q.uv;
            let color = [
                255,
                255,
                255,
                (q.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            ];
            let style = [SPRITE, 0, 0, 0];
            let turned = |[x, y]: [f32; 2]| match q.turn {
                Some(([cx, cy], angle)) => {
                    let (sin, cos) = angle.sin_cos();
                    let (dx, dy) = (x - cx, y - cy);
                    [cx + dx * cos - dy * sin, cy + dx * sin + dy * cos]
                }
                None => [x, y],
            };
            for (pos, uv) in [
                ([x0, y0], [u0, v0]),
                ([x1, y0], [u1, v0]),
                ([x1, y1], [u1, v1]),
                ([x0, y0], [u0, v0]),
                ([x1, y1], [u1, v1]),
                ([x0, y1], [u0, v1]),
            ] {
                vertices.push(Vertex {
                    pos: turned(pos),
                    color,
                    uv,
                    style,
                });
            }
            self.sprites.push((q.pixels.clone(), group));
        }
        self.vertices = (!vertices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(sv) = &self.vertices {
            pass.set_vertex_buffer(0, sv.slice(..));
            for (k, (_, group)) in self.sprites.iter().enumerate() {
                pass.set_bind_group(1, group, &[]);
                let first = k as u32 * 6;
                pass.draw(first..first + 6, 0..1);
            }
        }
    }
}

/// A frame of effects: one mesh whose runs each sample one texture, kept while it is on screen.
#[derive(Default)]
struct EffectsLayer {
    runs: Vec<(
        Arc<tiny_skia::Pixmap>,
        wgpu::BindGroup,
        std::ops::Range<u32>,
    )>,
    mesh: MeshBuffers,
}

impl EffectsLayer {
    fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        frame: FxFrame,
    ) {
        let old = std::mem::take(&mut self.runs);
        for (pixels, range) in frame.runs {
            let known = self.runs.iter().chain(&old);
            let group = match known.into_iter().find(|r| Arc::ptr_eq(&r.0, &pixels)) {
                Some(r) => r.1.clone(),
                None => {
                    let (w, h) = (pixels.width(), pixels.height());
                    let view = upload(device, queue, w, h, pixels.data(), TEXELS);
                    chunk_bind(device, layout, &view)
                }
            };
            self.runs.push((pixels, group, range));
        }
        self.mesh.set(device, &frame.mesh);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((v, i, _)) = &self.mesh.buffers {
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            for (_, group, range) in &self.runs {
                pass.set_bind_group(1, group, &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
        }
    }
}

fn texture_entry(binding: u32, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

/// Textures hold sRGB-encoded bytes and are sampled as they are (see the module note).
const TEXELS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Upload a `w` x `h` RGBA8 image (premultiplied).
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    data: &[u8],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("map chunk"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * w),
            rows_per_image: Some(h),
        },
        size,
    );
    texture.create_view(&Default::default())
}

fn chunk_bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    pixels: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("map chunk"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(pixels),
        }],
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("map"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
