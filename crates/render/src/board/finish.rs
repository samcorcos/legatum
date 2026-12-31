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

/// Low shades at most three quarters of a pixel per CSS pixel along each axis.
/// Projection and the screen-sized overlay still use the full view.
pub fn scene_size(screen: [u32; 2], view: [f32; 2], low: bool) -> [u32; 2] {
    if !low {
        return screen;
    }
    std::array::from_fn(|i| ((view[i] * 0.75).round() as u32).clamp(1, screen[i]))
}

pub struct Finish {
    layout: BindGroupLayout,
    soft: wgpu::Sampler,
    pipes: [RenderPipeline; 3],
    stretch: RenderPipeline,
    pub targets: Option<Targets>,
    /// The screen's.
    pub format: TextureFormat,
    /// High normally applies contact shade. A test can isolate the picture underneath.
    pub contact: bool,
}

pub struct Targets {
    size: [u32; 2],
    low: bool,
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
        let pipe = |vertex, fragment, format| {
            let draw = Draw {
                module: &module,
                groups: &[light, &layout],
                vertex,
                fragment: Some(fragment),
                buffers: &[],
                strip: false,
            };
            draw.pipeline(d, Into::Flat(format))
        };
        Self {
            pipes: [
                pipe("whole", "contact", SHADE),
                pipe("whole", "calm", SHADE),
                pipe("whole", "laid", format),
            ],
            stretch: pipe("stretch", "plain", format),
            soft: gpu::sampler(d, AddressMode::ClampToEdge, 1),
            layout,
            targets: None,
            format,
            contact: true,
        }
    }

    /// The pictures for a frame of this size, in device pixels.
    pub fn targets(&mut self, d: &Device, size: [u32; 2], low: bool) -> &Targets {
        let held = self
            .targets
            .take()
            .filter(|t| t.size == size && t.low == low);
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
            let half = if low {
                [1; 2]
            } else {
                size.map(|v| v.div_ceil(2))
            };
            // Every sample is gone once the picture is made of them, so a chip that can keep them to itself does.
            let passing = match d.adapter_info().transient_saves_memory {
                Some(true) => TextureUsages::TRANSIENT_ATTACHMENT,
                _ => TextureUsages::empty(),
            };
            let color = image("board color", size, crate::gpu::SAMPLES, PICTURE, passing);
            let depth = image(
                "board depth",
                size,
                crate::gpu::SAMPLES,
                gpu::DEPTH,
                if low { passing } else { read },
            );
            // Binding a discarded depth texture would make WebGPU clear it again, even though Low never samples it.
            let sampled_depth = if low {
                image(
                    "unused depth",
                    [1, 1],
                    crate::gpu::SAMPLES,
                    gpu::DEPTH,
                    read,
                )
            } else {
                depth.clone()
            };
            let picture = image("board picture", size, 1, PICTURE, read);
            let shades =
                ["contact shade", "calm shade"].map(|label| image(label, half, 1, SHADE, read));
            // A step never reads what it draws into, so the first has only a blank to read.
            let blank = image("blank", [1, 1], 1, SHADE, read);
            let groups = [&blank, &shades[0], &shades[1]].map(|shade| {
                let resources = [
                    BindingResource::TextureView(&sampled_depth),
                    BindingResource::TextureView(&picture),
                    BindingResource::TextureView(shade),
                    BindingResource::Sampler(&self.soft),
                ];
                gpu::bind(d, &self.layout, &resources)
            });
            Targets {
                size,
                low,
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
        if t.low {
            let mut pass = gpu::pass_over(encoder, screen, LoadOp::Clear(Color::BLACK));
            pass.set_pipeline(&self.stretch);
            pass.set_bind_group(0, light, &[]);
            pass.set_bind_group(1, &t.groups[0], &[]);
            pass.draw(0..3, 0..1);
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_low_caps_the_scene_and_never_asks_for_an_empty_texture() {
        let view = [1440., 900.];
        assert_eq!(scene_size([2880, 1800], view, false), [2880, 1800]);
        for size in [[1440, 900], [2880, 1800]] {
            assert_eq!(scene_size(size, view, true), [1080, 675]);
        }
        assert_eq!(scene_size([1, 1], [0.1, 0.1], true), [1, 1]);
    }
}
