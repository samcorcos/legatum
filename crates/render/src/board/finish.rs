//! The pictures a frame is drawn into, and the contact shade laid over them (finish.wgsl).
use super::gpu::{self, Draw, Into, PICTURE, Picture};
use super::stir::{SQUARE, Squares};
use wgpu::{
    AddressMode, BindGroup, BindGroupLayout, BindingResource, Color, CommandEncoder, Device,
    LoadOp, Queue, RenderPass, RenderPipeline, TextureFormat, TextureSampleType, TextureUsages,
    TextureView, TextureViewDimension,
};

/// The marked parts of the screen, and of the shades, which are half as large (`stir::Squares`).
pub type Parts = [gpu::Rows; 2];

const SHADE: TextureFormat = TextureFormat::Rg16Float;

pub fn wgsl() -> String {
    [include_str!("light.wgsl"), include_str!("finish.wgsl")].join("\n")
}

pub struct Finish {
    layout: BindGroupLayout,
    soft: wgpu::Sampler,
    pipes: [RenderPipeline; 3],
    /// Empties the parts of the last picture that are drawn again, and lets the stencil through there.
    empty: RenderPipeline,
    parts: Parts,
    targets: Option<Targets>,
    /// Whether contact shade is laid over the picture. Only a test leaves it out.
    pub contact: bool,
}

pub struct Targets {
    size: [u32; 2],
    pub color: TextureView,
    pub depth: TextureView,
    pub picture: TextureView,
    shades: [TextureView; 2],
    groups: [BindGroup; 3],
}

impl Finish {
    pub fn new(d: &Device, light: &BindGroupLayout, format: TextureFormat) -> Self {
        let flat = TextureViewDimension::D2;
        let types = [
            gpu::texture(TextureSampleType::Depth, flat, true),
            gpu::float(flat),
            gpu::float(flat),
            gpu::FILTERING,
        ];
        let layout = gpu::layout(d, &types);
        let code = wgsl();
        let module = gpu::module(d, "finish", &[&code]);
        let part = [wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4],
        }];
        let pipe = |fragment, format| {
            let whole = fragment == "laid";
            let draw = Draw {
                module: &module,
                groups: &[light, &layout],
                vertex: if whole { "whole" } else { "part" },
                fragment: Some(fragment),
                buffers: if whole { &[] } else { &part },
                strip: !whole,
            };
            draw.pipeline(d, Into::Flat(format))
        };
        Self {
            pipes: [
                pipe("contact", SHADE),
                pipe("calm", SHADE),
                pipe("laid", format),
            ],
            empty: Self::emptier(d, &module, &part),
            parts: Default::default(),
            soft: gpu::sampler(d, AddressMode::ClampToEdge, 1),
            layout,
            targets: None,
            contact: true,
        }
    }

    fn emptier(
        d: &Device,
        module: &wgpu::ShaderModule,
        part: &[wgpu::VertexBufferLayout],
    ) -> RenderPipeline {
        let face = wgpu::StencilFaceState {
            pass_op: wgpu::StencilOperation::Replace,
            ..Default::default()
        };
        let again = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        };
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("emptied"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("emptied"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("part"),
                compilation_options: Default::default(),
                buffers: &part.iter().cloned().map(Some).collect::<Vec<_>>(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: gpu::DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState {
                    front: face,
                    back: face,
                    read_mask: 1,
                    write_mask: 1,
                },
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: crate::gpu::SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("emptied"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: PICTURE,
                    blend: Some(wgpu::BlendState {
                        color: again,
                        alpha: again,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// Say which parts of the screen are drawn: all of it, or only those marked.
    pub fn mark(&mut self, d: &Device, q: &Queue, size: [u32; 2], squares: Option<&Squares>) {
        let sizes = [(size, SQUARE), (size.map(|v| v.div_ceil(2)), SQUARE / 2)];
        for (rows, (size, side)) in self.parts.iter_mut().zip(sizes) {
            let parts = squares.map_or(vec![[-1., 1., 1., -1.]], |s| s.parts(size, side));
            rows.set(d, q, &parts);
        }
    }

    /// Empty the marked parts of the last picture, before anything is drawn into them again. The rest of it stays as it is.
    pub fn empty(&self, pass: &mut RenderPass, with: Color) {
        let Some(parts) = self.parts[0].get() else {
            return;
        };
        pass.set_pipeline(&self.empty);
        pass.set_blend_constant(with);
        pass.set_vertex_buffer(0, parts.slice(..));
        pass.draw(0..4, 0..self.parts[0].count);
    }

    /// The pictures for a frame of this size, in device pixels.
    pub fn resize(&mut self, d: &Device, size: [u32; 2]) {
        let held = self.targets.take().filter(|t| t.size == size);
        self.targets = Some(held.unwrap_or_else(|| {
            let image = |label, [w, h]: [u32; 2], samples, format, more| {
                let usage = TextureUsages::RENDER_ATTACHMENT | more;
                let picture = Picture {
                    label,
                    size: [w, h, 1],
                    mips: 1,
                    samples,
                    format,
                    usage,
                };
                picture.make(d).create_view(&Default::default())
            };
            let read = TextureUsages::TEXTURE_BINDING;
            let half = size.map(|v| v.div_ceil(2));
            // A still view keeps both for the next frame, which draws only part of them again.
            let none = TextureUsages::empty();
            let color = image("board color", size, crate::gpu::SAMPLES, PICTURE, none);
            let depth = image("board depth", size, crate::gpu::SAMPLES, gpu::DEPTH, read);
            let deep = depth.texture().create_view(&wgpu::TextureViewDescriptor {
                aspect: wgpu::TextureAspect::DepthOnly,
                ..Default::default()
            });
            let picture = image("board picture", size, 1, PICTURE, read);
            let shades =
                ["contact shade", "calm shade"].map(|label| image(label, half, 1, SHADE, read));
            // A step never reads what it draws into, so the first has only a blank to read.
            let blank = image("blank", [1, 1], 1, SHADE, read);
            let groups = [&blank, &shades[0], &shades[1]].map(|shade| {
                let resources = [
                    BindingResource::TextureView(&deep),
                    BindingResource::TextureView(&picture),
                    BindingResource::TextureView(shade),
                    BindingResource::Sampler(&self.soft),
                ];
                gpu::bind(d, &self.layout, &resources)
            });
            Targets {
                size,
                color,
                depth,
                picture,
                shades,
                groups,
            }
        }));
    }

    pub fn targets(&self) -> Option<&Targets> {
        self.targets.as_ref()
    }

    /// Shade the last picture and lay it on the screen's own. The shades keep what is not marked, if they are to be `kept`.
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        light: &BindGroup,
        screen: &TextureView,
        kept: bool,
    ) {
        let Some(t) = &self.targets else { return };
        for (k, to) in [&t.shades[0], &t.shades[1], screen].into_iter().enumerate() {
            if k < 2 && !self.contact {
                gpu::pass_over(encoder, to, LoadOp::Clear(Color::WHITE));
                continue;
            }
            let load = match kept && k < 2 {
                true => LoadOp::Load,
                false => LoadOp::Clear(Color::BLACK),
            };
            let mut pass = gpu::pass_over(encoder, to, load);
            pass.set_pipeline(&self.pipes[k]);
            pass.set_bind_group(0, light, &[]);
            pass.set_bind_group(1, &t.groups[k], &[]);
            if k == 2 {
                pass.draw(0..3, 0..1);
            } else if let Some(parts) = self.parts[1].get() {
                pass.set_vertex_buffer(0, parts.slice(..));
                pass.draw(0..4, 0..self.parts[1].count);
            }
        }
    }
}
