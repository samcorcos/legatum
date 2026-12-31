//! The spray that hangs over a waterfall in sight, and the dust round what was just built (dust.rs), both drawn by spray.wgsl.
//! The renderer draws them itself: there is no pack.
//!
//! Each puff rises from the foot of the falls, spreads, goes off with the wind and is gone. Where every one is follows from
//! the clock alone, so on a stopped clock the spray hangs still.
use super::dust::Cloud;
use super::gpu;
use super::relief::smooth;
use crate::noise::rnd;
use legatum_core::wonders::Wonder;
use wgpu::{
    BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// One soft puff that faces the eye.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Puff {
    pub at: [f32; 3],
    /// How far out it goes.
    pub wide: f32,
    /// How much of it shows, from 0 to 1, and what tells its shape from the others'.
    pub shown: f32,
    pub own: f32,
}

/// A stretch of the foot of a waterfall, from its hex's middle and over open ground.
struct Foot {
    from: [f32; 3],
    to: [f32; 3],
    /// How high its spray rises.
    high: f32,
    puffs: usize,
}

/// A waterfall in view: which, where its hex's middle lies on open ground, and the device pixels to a map unit there.
pub type Falls = (Wonder, [f32; 3], f32);

fn feet(wonder: Wonder) -> &'static [Foot] {
    match wonder {
        // Low all along the slot, and the tall column of "the smoke that thunders" where the gorge leaves it.
        Wonder::VictoriaFalls => &[
            Foot {
                from: [-19., 4.2, -4.],
                to: [19., 4.6, -4.],
                high: 10.,
                puffs: 16,
            },
            Foot {
                from: [-3., 5.4, -3.],
                to: [8., 6.4, -3.],
                high: 21.,
                puffs: 10,
            },
        ],
        // On the shelf where the river lands first, below it, and at the horseshoe's end, where it falls all the way.
        Wonder::IguazuFalls => &[
            Foot {
                from: [-16., 0.5, 5.5],
                to: [-1., -3.5, 5.5],
                high: 7.,
                puffs: 10,
            },
            Foot {
                from: [-15., 11.5, -4.],
                to: [0., 8., -4.],
                high: 8.,
                puffs: 8,
            },
            Foot {
                from: [5., -2., -4.],
                to: [14., 2.5, -4.],
                high: 18.,
                puffs: 12,
            },
        ],
        _ => &[],
    }
}

/// Seconds from a puff's rise to its end.
const LIFE: f32 = 9.;
/// How wide a puff starts, and how much wider it ends.
const WIDE: [f32; 2] = [2.2, 4.6];
/// How far the wind has taken it by then, the way the sea's swell runs.
const BLOWN: [f32; 2] = [4.8, -1.3];
/// From nothing to all of it between these device pixels to a map unit. Farther off no one could see it move, and it asks for
/// no frames either.
const NEAR: [f32; 2] = [0.45, 0.8];

/// Whether the water of a waterfall this near can be seen to move.
pub fn stirs(pixels: f32) -> bool {
    pixels > NEAR[0]
}

/// A ball round all the moving water and spray of a waterfall whose hex's middle is here.
pub fn bound([x, y, z]: [f32; 3]) -> ([f32; 3], f32) {
    ([x + 2., y + 6., z + 6.], 30.)
}

fn puffs(&(wonder, middle, pixels): &Falls, seconds: f32) -> impl Iterator<Item = Puff> {
    let near = smooth(NEAR[0], NEAR[1], pixels);
    let all = feet(wonder).iter().enumerate();
    all.flat_map(move |(f, foot)| {
        (0..foot.puffs).map(move |k| {
            let luck = |what| rnd((64 * f + k) as i64, what, 3481) as f32;
            // Each begins its life in its own turn, and somewhere else every time.
            let lives = seconds / LIFE + (k as f32 + 0.6 * luck(0)) / foot.puffs as f32;
            let (life, age) = (lives.floor(), lives.fract());
            let along = (0.618 * (life + k as f32) + luck(1)).fract();
            let up = foot.high * (1. - (1. - age).powf(1.7)) * (0.75 + 0.25 * luck(2));
            let at = [0, 1, 2].map(|i| {
                let start = foot.from[i] + (foot.to[i] - foot.from[i]) * along;
                let blown = BLOWN.get(i).map_or(up, |w| w * age.powf(1.5));
                middle[i] + start + blown
            });
            Puff {
                at,
                wide: WIDE[0] + WIDE[1] * age.sqrt(),
                shown: near * smooth(0., 0.18, age) * (1. - smooth(0.35, 1., age)),
                own: (0.618 * life + luck(3)).fract(),
            }
        })
    })
}

pub struct Spray {
    layout: wgpu::PipelineLayout,
    /// For the spray, and for the dust.
    pipes: [Option<RenderPipeline>; 2],
    rows: gpu::Rows,
    /// How many of the rows are spray. The dust comes after it.
    wet: u32,
}

impl Spray {
    pub fn new(d: &Device, light: &BindGroupLayout) -> Self {
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("spray"),
            bind_group_layouts: &[Some(light)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipes: [None, None],
            rows: Default::default(),
            wet: 0,
        }
    }

    fn build_pipe(d: &Device, layout: &wgpu::PipelineLayout, dust: bool) -> RenderPipeline {
        let parts = [include_str!("light.wgsl"), include_str!("spray.wgsl")];
        let module = gpu::module(d, "spray", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Puff>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x2],
        };
        let mut blend = BlendState::ALPHA_BLENDING;
        if dust {
            // Things in the dust have no contact shade, which goes by the picture's alpha (finish.wgsl) and would draw their edges
            // on top of it.
            blend.alpha.src_factor = wgpu::BlendFactor::Zero;
        }
        let color = wgpu::ColorTargetState {
            format: gpu::PICTURE,
            blend: Some(blend),
            write_mask: wgpu::ColorWrites::ALL,
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("spray"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("spray"),
                compilation_options: Default::default(),
                buffers: &[Some(rows)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            // Everything solid is already there and hides it, and it hides nothing itself.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: gpu::DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: crate::gpu::SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if dust { "dust_color" } else { "spray_color" }),
                compilation_options: Default::default(),
                targets: &[Some(color)],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// Set out the spray of every waterfall in view, and all the dust.
    pub fn rise(&mut self, d: &Device, q: &Queue, falls: &[Falls], dust: &[Cloud], seconds: f32) {
        let shown = |p: &Puff| p.shown > 0.01;
        let mut rows: Vec<_> = (falls.iter())
            .flat_map(|f| puffs(f, seconds))
            .filter(shown)
            .collect();
        self.wet = rows.len() as u32;
        rows.extend(dust.iter().flat_map(Cloud::puffs).filter(shown));
        self.rows.set(d, q, &rows);
        let any = [self.wet > 0, rows.len() as u32 > self.wet];
        for (dust, pipe) in self.pipes.iter_mut().enumerate() {
            if any[dust] && pipe.is_none() {
                *pipe = Some(Self::build_pipe(d, &self.layout, dust == 1));
            }
        }
    }

    /// Over everything solid.
    pub fn draw(&self, pass: &mut RenderPass) {
        let Some(rows) = self.rows.get() else {
            return;
        };
        for (pipe, own) in (self.pipes.iter()).zip([0..self.wet, self.wet..self.rows.count]) {
            if let Some(pipe) = pipe.as_ref().filter(|_| !own.is_empty()) {
                pass.set_pipeline(pipe);
                pass.set_vertex_buffer(0, rows.slice(..));
                pass.draw(0..4, own);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FALLS: Falls = (Wonder::VictoriaFalls, [0.; 3], 2.);

    #[test]
    fn spray_keeps_to_its_own_hex_and_never_jumps() {
        let out = |p: &Puff| {
            let [x, y, _] = p.at.map(f32::abs);
            x.max(0.5 * x + 0.866 * y) + p.wide
        };
        let (middle, radius) = bound(FALLS.1);
        for falls in [FALLS, (Wonder::IguazuFalls, [0.; 3], 2.)] {
            let mut last: Vec<_> = puffs(&falls, 0.).collect();
            for step in 1..400 {
                let now: Vec<_> = puffs(&falls, step as f32 / 8.).collect();
                for (p, q) in last.iter().zip(&now) {
                    assert!(out(q) < crate::geom::HEX_W / 2., "{q:?}");
                    let from = glam::Vec3::from(q.at).distance(middle.into());
                    assert!(from + q.wide < radius, "{q:?}");
                    assert!((p.shown - q.shown).abs() < 0.15, "{p:?} {q:?}");
                    let far = (0..3).map(|i| (p.at[i] - q.at[i]).abs()).fold(0., f32::max);
                    assert!(far < 0.8 || p.shown.max(q.shown) < 0.05, "{p:?} {q:?}");
                }
                last = now;
            }
        }
    }

    #[test]
    fn far_off_there_is_none_and_it_asks_for_no_frames() {
        let (wonder, at, _) = FALLS;
        assert!(puffs(&(wonder, at, NEAR[0]), 3.).all(|p| p.shown == 0.));
        assert!(!stirs(NEAR[0]) && stirs(NEAR[1]));
        assert_eq!(puffs(&(Wonder::MountFuji, at, 2.), 3.).count(), 0);
    }
}
