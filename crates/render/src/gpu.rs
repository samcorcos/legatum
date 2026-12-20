//! Draws a [`Mesh`] with wgpu: one pipeline, the mesh uploaded once per view change, the camera a
//! uniform. Works on any target wgpu can reach (Metal, Vulkan, GL, WebGPU, WebGL2).

use crate::art::{ArtSet, GROUND_LAYERS, Mipped, mips, premultiplied};
use crate::camera::Camera;
use crate::palette;
use crate::relief::ReliefPatch;
use crate::scene::{Mesh, Vertex};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Multisampling for smooth hex edges.
pub const SAMPLES: u32 = 4;

pub struct MapRenderer {
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    bind_group: wgpu::BindGroup,
    relief_layout: wgpu::BindGroupLayout,
    /// Bound for everything but relief (the bind group must always be complete).
    no_relief: wgpu::BindGroup,
    /// Uploaded relief patches with their quad's first index in `relief_indices`, kept while the same patch is shown.
    reliefs: Vec<(Arc<ReliefPatch>, wgpu::BindGroup)>,
    relief_vertices: Option<wgpu::Buffer>,
    relief_indices: Option<wgpu::Buffer>,
    /// Where in the mesh's indices the relief is drawn (after the land, before what stands on it).
    relief_at: u32,
    vertices: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    index_count: u32,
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
                texture_entry(1, wgpu::TextureViewDimension::D2Array),
                texture_entry(2, wgpu::TextureViewDimension::D2),
                texture_entry(4, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("map art"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        // Until art arrives, 1-pixel stand-ins keep the bind group valid (flat colours need no art).
        let blank = Mipped {
            width: 1,
            height: 1,
            levels: vec![vec![255; 4]],
        };
        let ground = upload(device, queue, std::slice::from_ref(&blank), true, SRGB);
        let atlas = upload(device, queue, std::slice::from_ref(&blank), false, SRGB);
        let bind_group = bind(device, &layout, &globals, &ground, &atlas, &atlas, &sampler);
        let relief_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map relief"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                texture_entry(1, wgpu::TextureViewDimension::D2),
            ],
        });
        let no_relief = relief_bind(device, &relief_layout, &atlas, &atlas);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&layout), Some(&relief_layout)],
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
        MapRenderer {
            pipeline,
            globals,
            layout,
            sampler,
            bind_group,
            relief_layout,
            no_relief,
            reliefs: Vec::new(),
            relief_vertices: None,
            relief_indices: None,
            relief_at: 0,
            vertices: None,
            indices: None,
            index_count: 0,
            format,
            msaa: None,
        }
    }

    /// Use the painted art (ground textures and sprites) for meshes built with its layout.
    pub fn set_art(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, art: &ArtSet) {
        debug_assert_eq!(art.ground.len(), GROUND_LAYERS.len());
        let ground = upload(device, queue, &art.ground, true, SRGB);
        let atlas = upload(device, queue, std::slice::from_ref(&art.atlas), false, SRGB);
        let rock = upload(
            device,
            queue,
            std::slice::from_ref(&art.rock_detail),
            false,
            SRGB,
        );
        self.bind_group = bind(
            device,
            &self.layout,
            &self.globals,
            &ground,
            &atlas,
            &rock,
            &self.sampler,
        );
    }

    /// Show these relief patches (hills and mountains), uploading only ones not already on the GPU.
    pub fn set_reliefs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        patches: &[Arc<ReliefPatch>],
    ) {
        let mut old = std::mem::take(&mut self.reliefs);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for p in patches {
            let group = match old.iter().position(|(q, _)| Arc::ptr_eq(p, q)) {
                Some(k) => old.swap_remove(k).1,
                None => {
                    let rgba = upload_one(
                        device,
                        queue,
                        &mips(premultiplied(&p.rgba), p.w, p.h, 1),
                        SRGB,
                    );
                    let rock = upload_one(
                        device,
                        queue,
                        &mips(p.rock.clone(), p.w, p.h, 1),
                        wgpu::TextureFormat::Rgba8Unorm,
                    );
                    relief_bind(device, &self.relief_layout, &rgba, &rock)
                }
            };
            let b = vertices.len() as u32;
            let (x0, y0) = (p.x0, p.y0);
            let (x1, y1) = (x0 + p.w as f32 / p.scale, y0 + p.h as f32 / p.scale);
            let style = [crate::scene::RELIEF, 0, 0, 0];
            for (pos, uv) in [
                ([x0, y0], [0.0, 0.0]),
                ([x1, y0], [1.0, 0.0]),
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
            indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
            self.reliefs.push((p.clone(), group));
        }
        self.relief_vertices = (!vertices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map relief vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        self.relief_indices = (!indices.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map relief indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            })
        });
    }

    /// Replace what is drawn (call when the view changes, not every frame).
    pub fn set_mesh(&mut self, device: &wgpu::Device, mesh: &Mesh) {
        if mesh.indices.is_empty() {
            self.vertices = None;
            self.indices = None;
            self.index_count = 0;
            return;
        }
        self.vertices = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map vertices"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        );
        self.indices = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("map indices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );
        self.index_count = mesh.indices.len() as u32;
        self.relief_at = mesh.relief_at.min(self.index_count);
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
            r: srgb_to_linear(bg[0]),
            g: srgb_to_linear(bg[1]),
            b: srgb_to_linear(bg[2]),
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
            if let (Some(v), Some(i)) = (&self.vertices, &self.indices) {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.no_relief, &[]);
                pass.set_vertex_buffer(0, v.slice(..));
                pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.relief_at, 0, 0..1);
                if let (Some(rv), Some(ri)) = (&self.relief_vertices, &self.relief_indices) {
                    pass.set_vertex_buffer(0, rv.slice(..));
                    pass.set_index_buffer(ri.slice(..), wgpu::IndexFormat::Uint32);
                    for (k, (_, group)) in self.reliefs.iter().enumerate() {
                        pass.set_bind_group(1, group, &[]);
                        let first = k as u32 * 6;
                        pass.draw_indexed(first..first + 6, 0, 0..1);
                    }
                    pass.set_bind_group(1, &self.no_relief, &[]);
                    pass.set_vertex_buffer(0, v.slice(..));
                    pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
                }
                pass.draw_indexed(self.relief_at..self.index_count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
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

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Upload same-sized images as the layers of one texture, with their mip levels; `array` gives an array view.
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layers: &[Mipped],
    array: bool,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let first = &layers[0];
    let size = wgpu::Extent3d {
        width: first.width,
        height: first.height,
        depth_or_array_layers: layers.len() as u32,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("map art"),
        size,
        mip_level_count: first.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (layer, img) in layers.iter().enumerate() {
        for (level, data) in img.levels.iter().enumerate() {
            let (w, h) = ((img.width >> level).max(1), (img.height >> level).max(1));
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * w),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    let dimension = if array {
        wgpu::TextureViewDimension::D2Array
    } else {
        wgpu::TextureViewDimension::D2
    };
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dimension),
        ..Default::default()
    })
}

fn upload_one(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    img: &Mipped,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    upload(device, queue, std::slice::from_ref(img), false, format)
}

fn relief_bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    rgba: &wgpu::TextureView,
    rock: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("map relief"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(rgba),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(rock),
            },
        ],
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    ground: &wgpu::TextureView,
    atlas: &wgpu::TextureView,
    rock: &wgpu::TextureView,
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
                binding: 1,
                resource: wgpu::BindingResource::TextureView(ground),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(atlas),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(rock),
            },
        ],
    })
}

/// The renderer draws into sRGB targets, so the clear colour is given in linear light.
fn srgb_to_linear(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
