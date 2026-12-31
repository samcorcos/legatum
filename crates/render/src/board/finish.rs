//! The pictures a frame is drawn into, and the contact shade laid over them (finish.wgsl).
use super::gpu::{self, Draw, Into, PICTURE, Picture};
use wgpu::{
    AddressMode, BindGroup, BindGroupLayout, BindingResource, Color, CommandEncoder, Device,
    LoadOp, RenderPipeline, TextureFormat, TextureSampleType, TextureUsages, TextureView,
    TextureViewDimension,
};

const SHADE: TextureFormat = TextureFormat::Rg16Float;

pub fn wgsl() -> String {
    [include_str!("light.wgsl"), include_str!("finish.wgsl")].join("\n")
}

pub struct Finish {
    layout: BindGroupLayout,
    soft: wgpu::Sampler,
    pipes: [RenderPipeline; 3],
    pub targets: Option<Targets>,
    /// The screen's.
    pub format: TextureFormat,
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
        let pipe = |fragment, format| {
            let draw = Draw {
                module: &module,
                groups: &[light, &layout],
                vertex: "whole",
                fragment: Some(fragment),
                buffers: &[],
                strip: false,
            };
            draw.pipeline(d, Into::Flat(format))
        };
        Self {
            pipes: [
                pipe("contact", SHADE),
                pipe("calm", SHADE),
                pipe("laid", format),
            ],
            soft: gpu::sampler(d, AddressMode::ClampToEdge, 1),
            layout,
            targets: None,
            format,
            contact: true,
        }
    }

    /// The pictures for a frame of this size, in device pixels.
    pub fn targets(&mut self, d: &Device, size: [u32; 2]) -> &Targets {
        let held = self.targets.take().filter(|t| t.size == size);
        self.targets.insert(held.unwrap_or_else(|| {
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
            // Every sample is gone once the picture is made of them, so a chip that can keep them to itself does.
            let passing = match d.adapter_info().transient_saves_memory {
                Some(true) => TextureUsages::TRANSIENT_ATTACHMENT,
                _ => TextureUsages::empty(),
            };
            let color = image("board color", size, crate::gpu::SAMPLES, PICTURE, passing);
            let depth = image("board depth", size, crate::gpu::SAMPLES, gpu::DEPTH, read);
            let picture = image("board picture", size, 1, PICTURE, read);
            let shades =
                ["contact shade", "calm shade"].map(|label| image(label, half, 1, SHADE, read));
            // A step never reads what it draws into, so the first has only a blank to read.
            let blank = image("blank", [1, 1], 1, SHADE, read);
            let groups = [&blank, &shades[0], &shades[1]].map(|shade| {
                let resources = [
                    BindingResource::TextureView(&depth),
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
        }))
    }

    /// Shade the last picture and lay it on the screen's own.
    pub fn draw(&self, encoder: &mut CommandEncoder, light: &BindGroup, screen: &TextureView) {
        let Some(t) = &self.targets else { return };
        for (k, to) in [&t.shades[0], &t.shades[1], screen].into_iter().enumerate() {
            if k < 2 && !self.contact {
                gpu::pass_over(encoder, to, LoadOp::Clear(Color::WHITE));
                continue;
            }
            let mut pass = gpu::pass_over(encoder, to, LoadOp::Clear(Color::BLACK));
            pass.set_pipeline(&self.pipes[k]);
            pass.set_bind_group(0, light, &[]);
            pass.set_bind_group(1, &t.groups[k], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
