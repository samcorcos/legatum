//! Small helpers for the board's textures, layouts and pipelines.
use std::num::NonZero;
use wgpu::{
    AddressMode, BindGroup, BindGroupEntry, BindGroupLayout, BindGroupLayoutEntry, BindingResource,
    BindingType, Buffer, BufferBindingType, BufferUsages, CompareFunction, Device, Extent3d,
    FilterMode, Queue, RenderPipeline, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderModule, ShaderStages, Texture, TextureDimension, TextureFormat, TextureSampleType,
    TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension, VertexBufferLayout,
};

pub const DEPTH: TextureFormat = TextureFormat::Depth24Plus;
/// The picture, as the screen shows it. Its values are already on the screen's curve.
pub const PICTURE: TextureFormat = TextureFormat::Rgba8Unorm;

pub fn float(dimension: TextureViewDimension) -> BindingType {
    texture(
        TextureSampleType::Float { filterable: true },
        dimension,
        false,
    )
}

pub fn texture(
    sample_type: TextureSampleType,
    view_dimension: TextureViewDimension,
    multisampled: bool,
) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled,
    }
}

pub const INTEGER: BindingType = BindingType::Texture {
    sample_type: TextureSampleType::Uint,
    view_dimension: TextureViewDimension::D2,
    multisampled: false,
};
pub const FILTERING: BindingType = BindingType::Sampler(SamplerBindingType::Filtering);
pub const COMPARING: BindingType = BindingType::Sampler(SamplerBindingType::Comparison);

pub fn uniform(size: u64) -> BindingType {
    BindingType::Buffer {
        ty: BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: NonZero::new(size),
    }
}

/// Bindings counted from 0, open to both stages.
pub fn layout(d: &Device, types: &[BindingType]) -> BindGroupLayout {
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, &ty)| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    })
}

pub fn bind(d: &Device, layout: &BindGroupLayout, resources: &[BindingResource]) -> BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, r)| BindGroupEntry {
            binding,
            resource: r.clone(),
        })
        .collect();
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

pub struct Picture<'a> {
    pub label: &'a str,
    pub size: [u32; 3],
    pub mips: u32,
    pub samples: u32,
    pub format: TextureFormat,
    pub usage: TextureUsages,
}

impl Picture<'_> {
    pub fn make(&self, d: &Device) -> Texture {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some(self.label),
            size: Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: self.size[2],
            },
            mip_level_count: self.mips,
            sample_count: self.samples,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: self.usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
}

/// A whole texture, read as a stack of layers.
pub fn layers(t: &Texture) -> TextureView {
    t.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// One level of one layer.
pub fn level(t: &Texture, layer: u32, level: u32) -> TextureView {
    t.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: layer,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

pub fn sampler(d: &Device, edge: AddressMode, sharp: u16) -> Sampler {
    d.create_sampler(&SamplerDescriptor {
        address_mode_u: edge,
        address_mode_v: edge,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: sharp,
        ..Default::default()
    })
}

pub fn comparing(d: &Device) -> Sampler {
    d.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        compare: Some(CompareFunction::LessEqual),
        ..Default::default()
    })
}

/// Write one rectangle of a texture's first level.
pub fn write(q: &Queue, to: &Texture, [x, y, w, h]: [u32; 4], bytes: &[u8]) {
    q.write_texture(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d { x, y, z: 0 },
            ..to.as_image_copy()
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes.len() as u32 / h),
            rows_per_image: None,
        },
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

/// A buffer that is written anew when its contents change, and grows when it has to.
#[derive(Default)]
pub struct Rows {
    buffer: Option<Buffer>,
    pub count: u32,
}

impl Rows {
    pub fn set<T: bytemuck::Pod>(&mut self, d: &Device, q: &Queue, rows: &[T]) {
        self.count = rows.len() as u32;
        let bytes: &[u8] = bytemuck::cast_slice(rows);
        if bytes.is_empty() {
            return;
        }
        let size = bytes.len() as u64;
        let held = self.buffer.take().filter(|b| b.size() >= size);
        let buffer = held.unwrap_or_else(|| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some("board rows"),
                size: size.next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        q.write_buffer(&buffer, 0, bytes);
        self.buffer = Some(buffer);
    }

    /// The buffer, when it holds any rows.
    pub fn get(&self) -> Option<&Buffer> {
        self.buffer.as_ref().filter(|_| self.count > 0)
    }
}

pub fn module(d: &Device, label: &str, parts: &[&str]) -> ShaderModule {
    d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(parts.join("\n").into()),
    })
}

/// How a pipeline draws: into the sun's depth, into the multisampled picture, thinly over what is already in that, solid but
/// half there over it, only into its depth, over a whole flat texture, or over two at once.
#[derive(Clone, Copy, PartialEq)]
pub enum Into {
    Sun,
    Picture,
    Over,
    Fading,
    Depth,
    Flat(TextureFormat),
    Two([TextureFormat; 2]),
}

pub struct Draw<'a> {
    pub module: &'a ShaderModule,
    pub groups: &'a [&'a BindGroupLayout],
    pub vertex: &'a str,
    pub fragment: Option<&'a str>,
    pub buffers: &'a [VertexBufferLayout<'a>],
    pub strip: bool,
}

impl Draw<'_> {
    pub fn pipeline(&self, d: &Device, into: Into) -> RenderPipeline {
        self.build_pipeline(d, into, None)
    }

    /// Like [`Self::pipeline`], with hardware back-face culling using `front_face`.
    pub fn pipeline_culled(
        &self,
        d: &Device,
        into: Into,
        front_face: wgpu::FrontFace,
    ) -> RenderPipeline {
        self.build_pipeline(d, into, Some(front_face))
    }

    fn build_pipeline(
        &self,
        d: &Device,
        into: Into,
        front_face: Option<wgpu::FrontFace>,
    ) -> RenderPipeline {
        let groups: Vec<_> = self.groups.iter().map(|g| Some(*g)).collect();
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.vertex),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let buffers: Vec<_> = self.buffers.iter().cloned().map(Some).collect();
        let format = match into {
            Into::Flat(format) | Into::Two([format, _]) => format,
            _ => PICTURE,
        };
        let mut targets = vec![Some(match into {
            // The picture's alpha says how deep the fog lies there (finish.wgsl).
            Into::Over => wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::COLOR,
            },
            // Contact shade is laid as strongly as the picture's alpha says (`laid` in finish.wgsl), so that of what is half there is paler.
            // What is all there, or gone, leaves the alpha as it was.
            Into::Fading => wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState {
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::SrcAlpha,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    ..wgpu::BlendState::ALPHA_BLENDING
                }),
                write_mask: wgpu::ColorWrites::ALL,
            },
            Into::Depth => wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::empty(),
            },
            _ => format.into(),
        })];
        if into == Into::Sun {
            targets.clear();
        }
        if let Into::Two([_, second]) = into {
            targets.push(Some(second.into()));
        }
        let topology = if self.strip {
            wgpu::PrimitiveTopology::TriangleStrip
        } else {
            wgpu::PrimitiveTopology::TriangleList
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.vertex),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.module,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology,
                front_face: front_face.unwrap_or_default(),
                cull_mode: front_face.map(|_| wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: (!matches!(into, Into::Flat(_) | Into::Two(_))).then(|| {
                wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(into != Into::Over),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }
            }),
            multisample: wgpu::MultisampleState {
                count: if matches!(
                    into,
                    Into::Picture | Into::Over | Into::Fading | Into::Depth
                ) {
                    crate::gpu::SAMPLES
                } else {
                    1
                },
                ..Default::default()
            },
            fragment: self.fragment.map(|entry| wgpu::FragmentState {
                module: self.module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub fn halve_wgsl() -> String {
    include_str!("halve.wgsl").into()
}

/// Fills a texture's lower levels, each the average of the four texels above it.
pub struct Halver {
    module: ShaderModule,
    pub layout: BindGroupLayout,
}

impl Halver {
    pub fn new(d: &Device) -> Self {
        let code = halve_wgsl();
        let module = module(d, "halve", &[&code]);
        let layout = layout(d, &[float(TextureViewDimension::D2)]);
        Self { module, layout }
    }

    pub fn pipeline(&self, d: &Device, format: TextureFormat) -> RenderPipeline {
        self.draws(d, "halve", format)
    }

    /// Another of the shader's fragments, over all of a texture.
    pub fn draws(&self, d: &Device, fragment: &str, format: TextureFormat) -> RenderPipeline {
        let draw = Draw {
            module: &self.module,
            groups: &[&self.layout],
            vertex: "whole",
            fragment: Some(fragment),
            buffers: &[],
            strip: false,
        };
        draw.pipeline(d, Into::Flat(format))
    }

    /// Halve every level of one layer, all of it or only what lies under a part of its first level.
    pub fn run(
        &self,
        d: &Device,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &RenderPipeline,
        t: &Texture,
        layer: u32,
        part: Option<[u32; 4]>,
    ) {
        for next in 1..t.mip_level_count() {
            let above = level(t, layer, next - 1);
            let group = bind(d, &self.layout, &[BindingResource::TextureView(&above)]);
            let (to, load) = (level(t, layer, next), wgpu::LoadOp::Load);
            let mut pass = pass_over(encoder, &to, load);
            if let Some([x, y, w, h]) = part {
                let size = [t.width(), t.height()].map(|s| (s >> next).max(1));
                let from = [x, y].map(|v| v >> next);
                let to = [x + w, y + h].map(|v| (v >> next) + 1);
                let [w, h] = [0, 1].map(|k| to[k].min(size[k]).saturating_sub(from[k]));
                if w == 0 || h == 0 {
                    continue;
                }
                pass.set_scissor_rect(from[0], from[1], w, h);
            }
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// A pass over one flat texture, with no depth.
pub fn pass_over<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    to: &TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    pass_over_all(encoder, &[to], load)
}

/// The same over some of one size at once.
pub fn pass_over_all<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    to: &[&TextureView],
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    let colors: Vec<_> = (to.iter())
        .map(|&view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &colors,
        ..Default::default()
    })
}
