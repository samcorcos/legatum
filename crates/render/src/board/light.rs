//! The sun: one picture of what it reaches, fitted to the part of the board in sight.
use super::gpu::{self, Draw, Into, Picture};
use super::land::Rect;
use crate::view::View;
use glam::{Mat4, Vec3, Vec4, vec3};
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Color, CommandEncoder, Device, LoadOp,
    RenderPipeline, TextureFormat, TextureSampleType, TextureUsages, TextureView,
    TextureViewDimension,
};

/// Texels along the sun picture's side.
pub const fn shadow_side(low: bool) -> u32 {
    if low { 1536 } else { 4096 }
}

/// The sun's picture is fitted to land up to this height. A few summits stand higher (`HIGHEST` in view.rs), and only at the very
/// edge of the view can they miss a part of their shadow. Another number here moves the edge of every shadow on the map a little.
const FITTED: f32 = 72.;

/// Towards the sun: west-south-west, a third of the way up.
pub const SUN: Vec3 = vec3(-0.730_5, 0.390_3, 0.560_4);

pub struct Sun {
    pub view: Mat4,
    /// Its picture's width, height and depth in map units.
    pub reach: Vec3,
}

impl Sun {
    pub fn over(view: &View, bounds: Rect) -> Self {
        let turned = Mat4::look_at_rh(SUN, Vec3::ZERO, Vec3::Z);
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for k in 0..81 {
            let at = |n: i32, size: f32| size * n as f32 / 8.;
            let screen = [at(k % 9, view.size[0]), at(k / 9, view.size[1])];
            for z in [0., FITTED] {
                let Some([x, y]) = view.level(screen, z) else {
                    continue;
                };
                let [left, top, right, bottom] = bounds;
                let q =
                    turned.transform_point3(vec3(x.clamp(left, right), y.clamp(top, bottom), z));
                (low, high) = (low.min(q), high.max(q));
            }
        }
        // The board is out of sight.
        if low.x >= high.x || low.y >= high.y {
            (low, high) = (Vec3::splat(-100.), Vec3::splat(100.));
        }
        // What stands outside the view still throws its shadow in.
        let deep = 200.;
        let (near, far) = (-high.z - deep, deep - low.z);
        let fitted = Mat4::orthographic_rh(low.x, high.x, low.y, high.y, near, far);
        Self {
            view: fitted * turned,
            reach: high - low + Vec3::Z * 2. * deep,
        }
    }

    /// Map units to a texel of its picture.
    pub fn texel(&self, side: u32) -> f32 {
        self.reach.x.max(self.reach.y) / side as f32
    }

    /// Whether a ball can throw a shadow into the view.
    pub fn sees(&self) -> impl Fn([f32; 3], f32) -> bool + use<> {
        let row = |i| self.view.row(i);
        let sides = [row(0), -row(0), row(1), -row(1)];
        let planes = sides.map(|side: Vec4| {
            let p = row(3) + side;
            p / p.truncate().length()
        });
        move |at, radius| {
            let apart = |p: &Vec4| p.truncate().dot(at.into()) + p.w;
            planes.iter().all(|p| apart(p) > -radius)
        }
    }
}

pub fn casters_wgsl() -> String {
    [include_str!("light.wgsl"), include_str!("casters.wgsl")].join("\n")
}

/// How high the things stand that the sun sees, and how far round a shadow's reach (casters.wgsl).
pub struct Casters {
    pipes: [RenderPipeline; 2],
    groups: [BindGroup; 2],
    /// First each square alone, then with all in reach of it.
    pub maps: [TextureView; 2],
}

impl Casters {
    const FORMAT: TextureFormat = TextureFormat::Rg16Float;

    /// `dark` is the sun's picture.
    pub fn new(d: &Device, blind: &BindGroupLayout, dark: &TextureView, side: u32) -> Self {
        let flat = TextureViewDimension::D2;
        let layout = gpu::layout(
            d,
            &[
                gpu::texture(TextureSampleType::Depth, flat, false),
                gpu::float(flat),
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
            ],
        );
        let point = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let code = casters_wgsl();
        let module = gpu::module(d, "casters", &[&code]);
        let pipe = |fragment| {
            let draw = Draw {
                module: &module,
                groups: &[blind, &layout],
                vertex: "whole",
                fragment: Some(fragment),
                buffers: &[],
                strip: false,
            };
            draw.pipeline(d, Into::Flat(Self::FORMAT))
        };
        let map = |label, side| {
            let picture = Picture {
                label,
                size: [side, side, 1],
                mips: 1,
                samples: 1,
                format: Self::FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            };
            picture.make(d).create_view(&Default::default())
        };
        // Texels to a square, as in the shader.
        let side = side / 8;
        let maps = [map("casters", side), map("casters in reach", side)];
        // A step never reads what it draws into, so the first has only a blank to read.
        let blank = map("blank", 1);
        let groups = [&blank, &maps[0]].map(|heights| {
            let resources = [
                BindingResource::TextureView(dark),
                BindingResource::TextureView(heights),
                BindingResource::Sampler(&point),
            ];
            gpu::bind(d, &layout, &resources)
        });
        Self {
            pipes: [pipe("gathered"), pipe("spread")],
            groups,
            maps,
        }
    }

    /// Work them out from the sun's picture as it is now.
    pub fn find(&self, encoder: &mut CommandEncoder, blind: &BindGroup) {
        for ((pipe, group), to) in self.pipes.iter().zip(&self.groups).zip(&self.maps) {
            let mut pass = gpu::pass_over(encoder, to, LoadOp::Clear(Color::BLACK));
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, blind, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_covers_all_that_is_in_sight_at_every_lean() {
        let bounds = [-40., -40., 3050., 1720.];
        for lean in [20., 35., 50., 90.] {
            let view = View::new([900., 800.], 0.8, lean, 70., [1440., 900.]).unwrap();
            let (sun, sees) = (Sun::over(&view, bounds), view.sees());
            let mut seen = 0;
            for k in 0..400 {
                let p = [(k % 20) as f32 * 150., (k / 20) as f32 * 85., 10.];
                if sees(p, 0.) {
                    seen += 1;
                    let q = sun.view.project_point3(p.into());
                    let inside = q.x.abs() <= 1.001 && q.y.abs() <= 1.001;
                    assert!(inside && (0. ..=1.).contains(&q.z), "{lean} {p:?} {q}");
                    assert!(sun.sees()(p, 1.));
                }
            }
            assert!(seen > 5);
        }
        assert!((SUN.length() - 1.).abs() < 0.001);
    }
}
