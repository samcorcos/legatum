//! Oblique, depth-tested land under the map's existing marks and pieces.
//! The host owns the surface and the animation clock. Only a seat's PlayerView
//! can supply geometry. A terrain or seat change invalidates all shadows.

mod mesh;

use crate::{Camera, geom, gpu::SAMPLES, palette};
use legatum_core::types::{PlayerId, Terrain};
use legatum_core::view::{PlayerView, TileView};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{BindingResource, Device, TextureFormat, TextureView};

const DEPTH: TextureFormat = TextureFormat::Depth24Plus;
const SHADOW_SIZE: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
    water: f32,
    owner: [u16; 2],
}

// Keep only the seat-visible inputs read by mesh::build. Compare exactly so
// an unchanged revision costs one scan, with no allocation or GPU uploads.
type KnownTile = (Option<Terrain>, u8);

struct TerrainRevision {
    seat: PlayerId,
    size: [i32; 2],
    tiles: Vec<Option<KnownTile>>,
}

impl TerrainRevision {
    fn tile(t: &TileView) -> Option<KnownTile> {
        t.explored.then_some((t.terrain, t.river))
    }

    fn new(view: &PlayerView) -> Self {
        Self {
            seat: view.me,
            size: [view.width, view.height],
            tiles: view.tiles.iter().map(Self::tile).collect(),
        }
    }

    fn matches(&self, view: &PlayerView) -> bool {
        self.seat == view.me
            && self.size == [view.width, view.height]
            && self
                .tiles
                .iter()
                .copied()
                .eq(view.tiles.iter().map(Self::tile))
    }
}

struct Visibility {
    bytes: Vec<u8>,
    texture: wgpu::Texture,
    binding: wgpu::BindGroup,
}

impl Visibility {
    fn new(device: &Device, terrain: &wgpu::RenderPipeline, view: &PlayerView) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("landscape visibility"),
            size: wgpu::Extent3d {
                width: view.width as u32,
                height: view.height as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("landscape visibility"),
            layout: &terrain.get_bind_group_layout(1),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&texture.create_view(&Default::default())),
            }],
        });
        Self {
            bytes: Vec::with_capacity(view.tiles.len()),
            texture,
            binding,
        }
    }

    fn update(&mut self, queue: &wgpu::Queue, view: &PlayerView) {
        let values = view.tiles.iter().map(|tile| {
            if tile.explored && tile.visible {
                255
            } else {
                0
            }
        });
        if self.bytes.iter().copied().eq(values.clone()) {
            return;
        }
        self.bytes.clear();
        self.bytes.extend(values);
        // Queue writes accept tightly packed rows even for odd map widths.
        queue.write_texture(
            self.texture.as_image_copy(),
            &self.bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.texture.width()),
                rows_per_image: None,
            },
            self.texture.size(),
        );
    }
}

struct Geometry {
    visibility: Visibility,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Targets {
    size: [u32; 2],
    color: TextureView,
    depth: TextureView,
}

pub struct Landscape {
    format: TextureFormat,
    uniforms: wgpu::Buffer,
    terrain: wgpu::RenderPipeline,
    lighting: wgpu::BindGroup,
    sun: wgpu::RenderPipeline,
    sun_camera: wgpu::BindGroup,
    shadows: TextureView,
    redraw_shadows: bool,
    shadow_bounds: [f32; 4],
    revision: Option<TerrainRevision>,
    geometry: Option<Geometry>,
    targets: Option<Targets>,
}

fn attachment(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    sampled: bool,
) -> TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("landscape attachment"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: if sampled { 1 } else { SAMPLES },
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: if sampled {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            },
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    format: Option<TextureFormat>,
) -> wgpu::RenderPipeline {
    let sun = format.is_none();
    let targets = [format.map(wgpu::ColorTargetState::from)];
    const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32, 4 => Uint16x2
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if sun {
            "landscape sunlight"
        } else {
            "landscape"
        }),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if sun { "sunlight" } else { "project" }),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &ATTRIBUTES,
            })],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: if sun {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.15,
                    clamp: 0.,
                }
            } else {
                Default::default()
            },
        }),
        multisample: wgpu::MultisampleState {
            count: if sun { 1 } else { SAMPLES },
            ..Default::default()
        },
        fragment: format.map(|_| wgpu::FragmentState {
            module,
            entry_point: Some("shade"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Landscape {
    /// Like MapRenderer, the output is display-encoded for a non-sRGB target.
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("landscape/light.wgsl"));
        let terrain = pipeline(device, &module, Some(format));
        let sun = pipeline(device, &module, None);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("landscape camera"),
            size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadows = attachment(device, [SHADOW_SIZE; 2], DEPTH, true);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(&shadows),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: BindingResource::Sampler(&sampler),
            },
        ];
        let lighting = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("landscape lighting"),
            layout: &terrain.get_bind_group_layout(0),
            entries: &entries,
        });
        let sun_camera = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("landscape sun camera"),
            layout: &sun.get_bind_group_layout(0),
            entries: &entries[..1],
        });
        Self {
            format,
            uniforms,
            terrain,
            lighting,
            sun,
            sun_camera,
            shadows,
            redraw_shadows: true,
            shadow_bounds: [0.; 4],
            revision: None,
            geometry: None,
            targets: None,
        }
    }

    /// Replace the previous seat's buffers even on a completely unexplored map.
    pub fn set_view(&mut self, device: &Device, queue: &wgpu::Queue, view: &PlayerView) {
        let limit = device
            .limits()
            .max_texture_dimension_2d
            .min(u16::MAX.into());
        if view.width <= 0
            || view.height <= 0
            || view.width as u32 > limit
            || view.height as u32 > limit
            || view.width.checked_mul(view.height).map(|n| n as usize) != Some(view.tiles.len())
        {
            self.clear();
            return;
        }
        if self.revision.as_ref().is_some_and(|r| r.matches(view)) {
            if let Some(g) = &mut self.geometry {
                g.visibility.update(queue, view);
            }
            return;
        }
        let [x0, y0, x1, y1] = geom::map_bounds(view.width, view.height);
        // Include room for the longest shadow from a mountain at the map edge.
        self.shadow_bounds = [
            x0 - 64.,
            y0 - 64.,
            1. / (x1 - x0 + 128.),
            1. / (y1 - y0 + 128.),
        ];
        let (vertices, indices) = mesh::build(view);
        self.geometry = (!indices.is_empty()).then(|| Geometry {
            visibility: {
                let mut mask = Visibility::new(device, &self.terrain, view);
                mask.update(queue, view);
                mask
            },
            vertices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("landscape vertices"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("landscape indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: indices.len() as u32,
        });
        self.revision = Some(TerrainRevision::new(view));
        self.redraw_shadows = true;
    }

    /// Drop all seat-dependent data after a rejected update.
    pub fn clear(&mut self) {
        self.geometry = None;
        self.revision = None;
        self.redraw_shadows = true;
    }

    /// Draw with zoom in drawing-buffer pixels. Pass a fixed time for reduced motion.
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        target: &TextureView,
        size: [u32; 2],
        camera: &Camera,
        time_seconds: f32,
    ) {
        let [w, h] = size;
        if w == 0 || h == 0 {
            return;
        }
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(Targets {
                size,
                color: attachment(device, size, self.format, false),
                depth: attachment(device, size, DEPTH, false),
            });
        }
        let targets = self.targets.as_ref().expect("sized above");
        let mut data = [[0.; 4]; 6];
        data[..4].copy_from_slice(&camera.matrix(w as f32, h as f32));
        data[4] = self.shadow_bounds;
        data[5] = [time_seconds, camera.zoom, 1. / SHADOW_SIZE as f32, 0.];
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&data));
        let bg = palette::UNEXPLORED;
        let clear = wgpu::Color {
            r: bg[0] as f64 / 255.,
            g: bg[1] as f64 / 255.,
            b: bg[2] as f64 / 255.,
            a: 1.,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        for sun in [true, false] {
            if sun && !self.redraw_shadows {
                continue;
            }
            let colors = [Some(wgpu::RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Discard,
                },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if sun {
                    "landscape shadows"
                } else {
                    "landscape surface"
                }),
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: if sun { &self.shadows } else { &targets.depth },
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: if sun {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(g) = &self.geometry {
                pass.set_pipeline(if sun { &self.sun } else { &self.terrain });
                pass.set_bind_group(
                    0,
                    if sun {
                        &self.sun_camera
                    } else {
                        &self.lighting
                    },
                    &[],
                );
                if !sun {
                    pass.set_bind_group(1, &g.visibility.binding, &[]);
                }
                pass.set_vertex_buffer(0, g.vertices.slice(..));
                pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..g.count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
        self.redraw_shadows = false;
    }
}

#[cfg(test)]
mod tests;
