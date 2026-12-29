//! The small pennants over each town, in its owner's colour (flags.wgsl). The renderer draws them itself: there is no pack.
//!
//! One flies from a roof of the town's own, and a second from a tower of its Walls, or from another roof of a city. They stream
//! with the one wind of the board (wind.wgsl). Over a town that the seat only remembers they hang still.
use super::gpu;
use super::land::Land;
use super::pack::Corner;
use super::packets::City;
use super::plan::Place;
use super::relief::smooth;
use super::walls::Walls;
use crate::geom;
use crate::noise::rnd;
use std::collections::BTreeMap;
use wgpu::{
    BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// A building's model, and a place on it.
type Roof = (&'static str, [f32; 2]);

/// Where a pole can stand on each kind of town: a building's model, then the place on it. The first is the best. They are
/// picked by eye, because the highest thing on a lot is often a tree, a chimney or the cross of a church.
const ROOFS: [(&str, [Roof; 3]); 12] = [
    (
        "town-ancient-hamlet",
        [
            ("town-10", [-3.35, 3.4]),
            ("town-13", [2.7, 0.]),
            ("town-06", [5.1, -5.4]),
        ],
    ),
    (
        "town-ancient-town",
        [
            ("town-12", [-0.68, 1.3]),
            ("town-05", [1.2, 5.4]),
            ("town-15", [0.52, 0.5]),
        ],
    ),
    (
        "town-classical-city",
        [
            ("town-13", [-1.1, 3.4]),
            ("town-16", [0.25, 1.8]),
            ("town-23", [1.55, -5.3]),
        ],
    ),
    (
        "town-medieval-town",
        [
            ("town-07", [-2.7, -1.7]),
            ("more-03", [-1.7, 0.]),
            ("town-14", [-0.7, 0.]),
        ],
    ),
    (
        "town-medieval-metropolis",
        [
            ("town-36", [-3.1, 0.1]),
            ("town-10", [1.2, 0.]),
            ("town-06", [0., -1.]),
        ],
    ),
    (
        "town-renaissance-town",
        [
            ("town-15", [-1.1, 1.2]),
            ("town-08", [0., -0.5]),
            ("town-23", [0.5, 0.]),
        ],
    ),
    (
        "town-renaissance-city",
        [
            ("town-07", [-1.47, 0.]),
            ("town-18", [-3.22, 1.]),
            ("town-17", [-0.95, 4.5]),
        ],
    ),
    (
        "town-machine-town",
        [
            ("town-29", [0.6, 1.4]),
            ("town-26", [0., 0.]),
            ("town-24", [0., 1.2]),
        ],
    ),
    (
        "town-machine-city",
        [
            ("town-17", [-1.15, -2.8]),
            ("town-11", [-0.1, -2.]),
            ("town-20", [0., 0.2]),
        ],
    ),
    (
        "town-modern-town",
        [
            ("town-18", [0., 0.]),
            ("town-23", [0.9, 1.2]),
            ("town-04", [0.6, 0.]),
        ],
    ),
    (
        "town-modern-city",
        [
            ("town-20", [0., 0.]),
            ("town-21", [0.9, 1.6]),
            ("town-02", [1.4, 0.7]),
        ],
    ),
    (
        "town-contemporary-city",
        [
            ("town-22", [0., 0.]),
            ("town-06", [0., 0.]),
            ("town-12", [0., 0.]),
        ],
    ),
];

/// From this [`super::size`] on, an open town is a city and has a second pennant.
const CITY: f32 = 1.1;
/// How far apart two pennants stand at the least.
const APART: f32 = 9.;
/// The pole, from its roof to its top, and how long its cloth is: `POLE` and `LONG` in flags.wgsl.
const POLE: f32 = 6.;
const LONG: f32 = 6.9;
/// How far below its top nothing of the town may come within reach of the cloth.
const HEM: f32 = 4.;
/// From nothing to all of it between these page pixels to a map unit. Farther off no one could see it move, and it asks for no
/// frames either.
const NEAR: [f32; 2] = [0.65, 0.95];
/// How many page pixels long the cloth should be for whoever looks from farther off: at normal zoom its true size is a speck.
/// It grows no larger than `MOST` times its size for that, so from far enough off it falls short.
const REACH: f32 = 20.;
const MOST: f32 = 2.4;
/// How far behind the middle of its hex a pole should stand at most, seen from the south as the board opens. Farther back its
/// cloth blows close under the name plate and the bars, so such a place is only for a town that has no other.
const BACK: f32 = 16.;
/// The way the wind blows, as in wind.wgsl.
const WIND: [f32; 2] = [0.966, -0.259];

/// How high the highest surface of a mesh lies over a place.
pub(super) fn top((corners, indices): &(Vec<Corner>, Vec<u16>), [x, y]: [f32; 2]) -> Option<f32> {
    let over = |t: &[u16; 3]| {
        let [a, b, c] = [0, 1, 2].map(|k| corners[t[k] as usize].position);
        let whole = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
        let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / whole;
        let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / whole;
        let w = 1. - u - v;
        // A side that stands upright has nothing over it. The tip of a roof is a corner of all its sides, so a hair outside
        // them counts.
        let over = whole.abs() > 1e-6 && u.min(v).min(w) > -0.001;
        over.then(|| u * a[2] + v * b[2] + w * c[2])
    };
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(over)
        .reduce(f32::max)
}

/// Where the poles of a town stand, counted from the middle of its hex and of its ground. `mesh` is the whole town as it is
/// built, `walls` its own Walls if they stand.
pub fn spots(
    tile: u32,
    pack: &str,
    houses: &[(&str, Place)],
    walls: Option<&Walls>,
    scale: f32,
    mesh: &(Vec<Corner>, Vec<u16>),
) -> Vec<[f32; 3]> {
    let roofs = ROOFS.iter().find(|r| r.0 == pack).map_or(&[][..], |r| &r.1);
    let mut roofs = roofs.iter().flat_map(|&(model, at)| {
        let here = houses.iter().filter(move |h| h.0 == model);
        here.map(move |h| h.1.over(at, scale))
    });
    let stands = |[x, y]: [f32; 2]| {
        let z = top(mesh, [x, y])?;
        // No roof or tree where the cloth blows.
        let clear = (1..=4).all(|k| {
            let far = LONG * k as f32 / 4.;
            let under = top(mesh, [x + far * WIND[0], y + far * WIND[1]]);
            under.is_none_or(|under| under < z + POLE - HEM)
        });
        clear.then_some([x, y, z])
    };
    let near_first = |places: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut clear: Vec<_> = places.filter_map(stands).collect();
        clear.sort_by_key(|p| p[1] < -BACK);
        clear.into_iter()
    };
    let mut roofs = near_first(&mut roofs);
    let mut all: Vec<_> = roofs.next().into_iter().collect();
    let away = |all: &[[f32; 3]], p: &[f32; 3]| {
        let far = |o: &[f32; 3]| (o[0] - p[0]).hypot(o[1] - p[1]);
        all.iter().all(|o| far(o) > APART)
    };
    let second = match walls {
        Some(walls) => {
            // Any of its towers, by the town's own dice.
            let first = (6. * rnd(i64::from(tile), 0, 3646)) as usize;
            let mut towers = (0..6).map(|k| walls.towers()[(first + k) % 6]);
            near_first(&mut towers).find(|p| away(&all, p))
        }
        None if scale > CITY => roofs.find(|p| away(&all, p)),
        None => None,
    };
    all.extend(second);
    all
}

/// The house whose roof one of these places is on, by its number, or none for a tower.
pub fn roof(
    pack: &str,
    houses: &[(&str, Place)],
    scale: f32,
    [x, y, _]: [f32; 3],
) -> Option<usize> {
    let roofs = &ROOFS.iter().find(|r| r.0 == pack)?.1;
    houses.iter().position(|(model, place)| {
        (roofs.iter()).any(|&(m, at)| m == *model && place.over(at, scale) == [x, y])
    })
}

/// One pennant.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Row {
    at: [f32; 3],
    /// How much of it shows, from 0 to 1.
    shown: f32,
    /// Its colour, then 255 in sight and 0 over a town that is only remembered.
    color: [u8; 4],
    /// How many times its true size it stands.
    size: f32,
}

pub struct Flags {
    pipe: RenderPipeline,
    rows: gpu::Rows,
    /// Where the poles of each town stand, and whether on a house that rises as the town settles.
    poles: BTreeMap<u32, Vec<([f32; 3], bool)>>,
}

impl Flags {
    pub fn new(d: &Device, light: &BindGroupLayout) -> Self {
        let parts = [
            include_str!("light.wgsl"),
            include_str!("wind.wgsl"),
            include_str!("flags.wgsl"),
        ];
        let module = gpu::module(d, "flags", &parts);
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flags"),
            bind_group_layouts: &[Some(light)],
            immediate_size: 0,
        });
        let rows = VertexBufferLayout {
            array_stride: size_of::<Row>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Float32],
        };
        let color = wgpu::ColorTargetState {
            format: gpu::PICTURE,
            blend: Some(BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("flags"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("flag"),
                compilation_options: Default::default(),
                buffers: &[Some(rows)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: gpu::DEPTH,
                depth_write_enabled: Some(true),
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
                entry_point: Some("flag_color"),
                compilation_options: Default::default(),
                targets: &[Some(color)],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipe,
            rows: Default::default(),
            poles: BTreeMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.poles.clear();
    }

    /// The poles of a town that has been put together, or none once it is gone.
    pub fn set(&mut self, tile: u32, poles: Vec<([f32; 3], bool)>) {
        self.poles.insert(tile, poles);
    }

    /// Set out the pennants in view, and say whether any of them moves with the clock. `near` is the page's pixels to a unit at a
    /// place, and `down` how far the new houses of a town still are below theirs.
    #[allow(clippy::too_many_arguments)]
    pub fn fly(
        &mut self,
        d: &Device,
        q: &Queue,
        cities: &[City],
        land: &Land,
        sees: &impl Fn([f32; 3], f32) -> bool,
        near: impl Fn([f32; 3]) -> f32,
        down: impl Fn(u32) -> Option<f32>,
    ) -> bool {
        let mut rows = vec![];
        for city in cities {
            let known = land.sight.as_ref().and_then(|s| s.tile(city.tile));
            let live = known.is_some_and(|t| t.1);
            let w = land.width();
            let [x, y] = geom::center(city.tile as i32 % w, city.tile as i32 / w);
            let foot = land.at(x, y);
            let down = down(city.tile).unwrap_or(0.);
            for ([a, b, up], rises) in self.poles.get(&city.tile).into_iter().flatten() {
                let mut at = [x + a, y + b, foot + up];
                let near = near(at);
                let size = (REACH / (LONG * near)).clamp(1., MOST);
                if *rises {
                    // From so deep that its top, too, comes out of the ground after the roof does.
                    at[2] -= down * (2. + size * POLE / up.max(1.));
                }
                let shown = smooth(NEAR[0], NEAR[1], near);
                if shown > 0.02 && sees(at, MOST * (POLE + LONG)) {
                    let [r, g, b] = city.color;
                    rows.push(Row {
                        at,
                        shown,
                        color: [r, g, b, if live { 255 } else { 0 }],
                        size,
                    });
                }
            }
        }
        self.rows.set(d, q, &rows);
        rows.iter().any(|r| r.color[3] > 0)
    }

    /// With everything solid, after it.
    pub fn draw(&self, pass: &mut RenderPass) {
        let Some(rows) = self.rows.get() else { return };
        pass.set_pipeline(&self.pipe);
        pass.set_vertex_buffer(0, rows.slice(..));
        pass.draw(0..22, 0..self.rows.count);
    }
}
