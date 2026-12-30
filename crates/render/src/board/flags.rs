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
use super::stir::Body;
use super::walls::Walls;
use super::windows::Windows;
use crate::geom;
use crate::noise::rnd;
use std::collections::BTreeMap;
use wgpu::{
    BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// A building's model, and a place on it.
type Roof = (&'static str, [f32; 2]);

/// Where a pole can stand on each kind of town: a building's model, then the place on it. The first is the best. In the
/// older towns they are picked by eye, because the highest thing on a lot is often a tree, a chimney or the cross of a church.
/// The late cities have the clear level roofs of their landmarks, then of other buildings, then of houses.
const ROOFS: [(&str, &[Roof]); 11] = [
    (
        "town-ancient",
        &[
            ("temple", [0., -0.3]),
            ("palace", [0., 2.5]),
            ("shrine", [0., -0.45]),
            ("hall", [0., -0.5]),
            ("upper-b", [-0.55, -0.35]),
            ("flat-d", [0., 0.]),
            ("flat-b", [0., 0.]),
        ],
    ),
    (
        "town-ancient-town",
        &[
            ("town-12", [-0.68, 1.3]),
            ("town-05", [1.2, 5.4]),
            ("town-15", [0.52, 0.5]),
        ],
    ),
    (
        "town-classical-city",
        &[
            ("town-13", [-1.1, 3.4]),
            ("town-16", [0.25, 1.8]),
            ("town-23", [1.55, -5.3]),
        ],
    ),
    (
        "town-medieval-town",
        &[
            ("town-07", [-2.7, -1.7]),
            ("more-03", [-1.7, 0.]),
            ("town-14", [-0.7, 0.]),
        ],
    ),
    (
        "town-medieval-metropolis",
        &[
            ("town-36", [-3.1, 0.1]),
            ("town-10", [1.2, 0.]),
            ("town-06", [0., -1.]),
            ("town-05", [-0.19, 0.04]),
            ("town-33", [0.2, 0.12]),
            ("town-08", [0.19, 0.04]),
        ],
    ),
    (
        "town-renaissance-town",
        &[
            ("town-15", [-1.1, 1.2]),
            ("town-08", [0., -0.5]),
            ("town-23", [0.5, 0.]),
        ],
    ),
    (
        "town-renaissance-city",
        &[
            ("town-07", [-1.47, 0.]),
            ("town-18", [-3.22, 1.]),
            ("town-17", [-0.95, 4.5]),
        ],
    ),
    (
        "town-machine",
        &[
            ("peak-0b", [0.0, 0.55]),
            ("peak-1b", [4.05, 2.65]),
            ("grain-store", [0.0, -2.45]),
            ("store", [1.5, 2.2]),
            ("counting-house", [0.0, -1.55]),
            ("brewery", [0.0, 1.3]),
            ("exchange", [0.0, 2.05]),
            ("insurance", [0.75, 1.75]),
            ("theatre", [-1.05, -2.15]),
            ("court", [-1.05, -0.05]),
            ("terrace", [-0.6, 0.2]),
            ("stepped", [0.9, 0.2]),
            ("attics", [-1.8, 0.2]),
            ("gablets", [-0.75, 0.2]),
            ("gable-ends", [-1.2, 0.05]),
            ("corner-shop", [0.0, 0.2]),
            ("tiled-row", [0.0, 0.05]),
            ("villa", [-0.15, -0.1]),
            ("cottage", [0.0, 0.2]),
        ],
    ),
    (
        "town-world-war",
        &[
            ("peak-0", [0.15, 1.15]),
            ("peak-1", [-0.15, -0.05]),
            ("peak-2", [0.15, -0.05]),
            ("peak-0c", [-1.8, 0.1]),
            ("peak-2b", [0.0, 0.1]),
            ("peak-2c", [0.0, 0.25]),
            ("peak-3b", [0.3, -0.05]),
            ("flats", [1.2, -1.85]),
            ("print-house", [-1.05, -1.25]),
            ("terrace-flats", [0.3, -1.25]),
            ("store", [0.45, -1.25]),
            ("workshop", [0.0, -0.05]),
            ("corner-shops", [0.9, -1.85]),
            ("round-flats", [0.0, -1.7]),
            ("hotel", [0.0, -1.7]),
            ("brick-house", [0.0, -0.1]),
            ("stucco-house", [0.0, -0.1]),
            ("timber-house", [0.0, -0.25]),
            ("cottage", [0.0, -0.1]),
            ("pair-house", [-0.75, -0.1]),
            ("tall-house", [-0.75, 0.05]),
            ("barn-house", [0.0, -0.1]),
            ("square-house", [0.0, -0.25]),
        ],
    ),
    (
        "town-modern",
        &[
            ("peak-0", [-3.15, -1.25]),
            ("peak-0b", [0.0, -0.05]),
            ("peak-0c", [-2.7, -0.65]),
            ("peak-1", [0.0, -0.5]),
            ("peak-1b", [0.0, -2.3]),
            ("peak-1c", [0.0, 0.1]),
            ("peak-2", [-1.05, -0.95]),
            ("peak-2c", [-1.95, 0.1]),
            ("peak-3", [0.0, -1.7]),
            ("peak-3b", [0.0, -0.05]),
            ("peak-3c", [0.75, 0.1]),
            ("half-hotel", [0.15, -0.95]),
            ("half-office", [0.0, -0.05]),
            ("half-terrace", [0.15, -1.4]),
            ("half-slab", [0.0, -2.3]),
            ("half-clinic", [0.0, -0.2]),
            ("half-market", [-0.45, -1.4]),
            ("tower-court", [0.0, -1.25]),
            ("half-flats", [-0.3, -0.5]),
            ("house-brick", [0.0, -0.1]),
            ("house-cream", [0.0, -0.25]),
            ("house-board", [0.0, -0.4]),
            ("house-long", [1.05, 0.05]),
            ("house-flat", [0.0, 0.05]),
            ("house-gable", [-0.45, 0.05]),
            ("house-row", [0.0, -0.25]),
            ("house-pair", [0.0, -0.25]),
        ],
    ),
    (
        "town-future",
        &[
            ("peak-0", [0.0, -0.05]),
            ("peak-0b", [0.0, -0.05]),
            ("peak-0c", [0.0, -0.05]),
            ("peak-1", [0.0, -0.2]),
            ("peak-1b", [0.0, -0.05]),
            ("peak-1c", [-1.5, 0.85]),
            ("peak-2", [-0.15, -0.05]),
            ("peak-2b", [0.0, -0.35]),
            ("peak-2c", [0.6, 0.55]),
            ("peak-3", [0.15, -0.2]),
            ("peak-3b", [-0.15, -0.05]),
            ("peak-3c", [-0.9, -0.05]),
            ("white-slab", [-0.6, -0.05]),
            ("garden-steps", [0.0, -1.25]),
            ("drum", [0.0, -0.5]),
            ("drum-pair", [0.0, -0.05]),
            ("corner-block", [0.0, -0.2]),
            ("twin-slabs", [0.0, -0.05]),
            ("terrace-row", [0.0, -0.8]),
            ("vaulted-school", [0.0, -1.4]),
            ("home-gabled", [0.0, -0.1]),
            ("home-crossed", [0.0, -0.25]),
            ("home-arched", [0.0, 0.05]),
            ("home-hipped", [0.0, -0.1]),
            ("home-solar", [0.0, -1.15]),
            ("home-tall", [0.0, 0.05]),
            ("home-corner", [-0.75, 0.05]),
            ("home-court", [-0.45, 0.05]),
        ],
    ),
];

/// From this size of the four on, an open town is a city and has a second pennant.
pub const CITY: u8 = 2;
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
/// built, `walls` its own Walls if they stand. Its models stand `scale` times their size, and a city is `large`.
pub fn spots(
    tile: u32,
    pack: &str,
    houses: &[(&str, Place)],
    walls: Option<&Walls>,
    (scale, large): (f32, bool),
    mesh: &(Vec<Corner>, Vec<u16>),
) -> Vec<[f32; 3]> {
    let roofs = ROOFS.iter().find(|r| r.0 == pack).map_or(&[][..], |r| r.1);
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
        // Keep ties in roof or tower order. Scan the mesh only as far as the poles need.
        let mut places: Vec<_> = places.collect();
        places.sort_by_key(|p| p[1] < -BACK);
        places.into_iter().filter_map(stands)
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
        None if large => roofs.find(|p| away(&all, p)),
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
    let roofs = ROOFS.iter().find(|r| r.0 == pack)?.1;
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
    /// The windows of its town, which it goes with (`windows::Windows::of`).
    windows: [u16; 2],
}

pub struct Flags {
    layout: wgpu::PipelineLayout,
    pipe: Option<RenderPipeline>,
    rows: gpu::Rows,
    /// The room of each pennant that waves.
    pub waves: Vec<Body>,
    /// Where the poles of each town stand, and whether on a house that rises as the town settles.
    poles: BTreeMap<u32, Vec<([f32; 3], bool)>>,
}

impl Flags {
    pub fn new(d: &Device, light: &BindGroupLayout) -> Self {
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("flags"),
            bind_group_layouts: &[Some(light)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipe: None,
            rows: Default::default(),
            waves: vec![],
            poles: BTreeMap::new(),
        }
    }

    fn build_pipe(d: &Device, layout: &wgpu::PipelineLayout) -> RenderPipeline {
        let parts = [
            include_str!("light.wgsl"),
            include_str!("windows.wgsl"),
            include_str!("wind.wgsl"),
            include_str!("flags.wgsl"),
        ];
        let module = gpu::module(d, "flags", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Row>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Float32, 3 => Uint16x2],
        };
        let color = wgpu::ColorTargetState {
            format: gpu::PICTURE,
            blend: Some(BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("flags"),
            layout: Some(layout),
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
                stencil: super::stir::stencil(),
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
        })
    }

    pub fn clear(&mut self) {
        self.poles.clear();
    }

    /// The poles of a town that has been put together, or none once it is gone.
    pub fn set(&mut self, tile: u32, poles: Vec<([f32; 3], bool)>) {
        self.poles.insert(tile, poles);
    }

    /// Set out the pennants in view, and say whether any of them moves with the clock. `near` is the page's pixels to a unit at a
    /// place, `down` how far the new houses of a town still are below theirs, and `windows` those its towers open.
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
        windows: &Windows,
    ) -> bool {
        let mut rows = vec![];
        self.waves.clear();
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
                    if live {
                        // The cloth goes out along the wind (`cloth` in flags.wgsl), a little to its sides, and sinks as that drops.
                        let half = size * LONG / 2.;
                        self.waves.push(Body {
                            at: [at[0] + WIND[0] * half, at[1] + WIND[1] * half, at[2]],
                            half: [half + 0.8 * size, 3.2 * size],
                            turn: WIND[1].atan2(WIND[0]),
                            low: -3. * size,
                            high: (POLE + 1.) * size,
                        });
                    }
                    rows.push(Row {
                        at,
                        shown,
                        color: [r, g, b, if live { 255 } else { 0 }],
                        size,
                        windows: windows.of(city.tile),
                    });
                }
            }
        }
        self.rows.set(d, q, &rows);
        if !rows.is_empty() && self.pipe.is_none() {
            self.pipe = Some(Self::build_pipe(d, &self.layout));
        }
        rows.iter().any(|r| r.color[3] > 0)
    }

    /// With everything solid, after it.
    pub fn draw(&self, pass: &mut RenderPass) {
        let (Some(rows), Some(pipe)) = (self.rows.get(), self.pipe.as_ref()) else {
            return;
        };
        pass.set_pipeline(pipe);
        pass.set_vertex_buffer(0, rows.slice(..));
        pass.draw(0..22, 0..self.rows.count);
    }
}

#[test]
fn pennants_keep_priority_clearance_and_spacing() {
    use super::{pack, plan, towns};
    use bytemuck::Zeroable;

    // Take a real Place, then stand copies of a centre-anchored roof on a flat mesh.
    let pack = pack::Pack::read(&pack::files("town-ancient")).unwrap();
    let lots = plan::lots(&pack).unwrap();
    let site = plan::Site {
        tile: 0,
        scale: plan::scale(&lots),
        roads: 0,
        walled: true,
        room: plan::Room {
            reach: towns::reach(0, 8, true),
            shut: 0,
            dry: &|_| f32::MAX,
        },
    };
    let town = plan::plan(&lots, &towns::chosen(&lots, 0, 8), &site);
    let place = town.places[0];
    let corner = |position| Corner {
        position,
        ..Corner::zeroed()
    };
    let floor = [[-100., -100., 0.], [100., -100., 0.], [0., 100., 0.]];
    let mut mesh = (floor.map(corner).to_vec(), vec![0, 1, 2]);
    let pick = |points: &[[f32; 2]], walls, large, mesh: &_| {
        let houses: Vec<_> = points
            .iter()
            .map(|&at| {
                let mut roof = place;
                roof.at = at;
                ("flat-d", roof)
            })
            .collect();
        spots(0, "town-ancient", &houses, walls, (1., large), mesh)
    };
    let roofs = [[0., -20.], [0., 0.], [9., 0.], [12., 0.], [-14., 0.]];
    assert_eq!(pick(&roofs, None, false, &mesh), [[0., 0., 0.]]);
    assert_eq!(
        pick(&roofs, None, true, &mesh),
        [[0., 0., 0.], [12., 0., 0.]]
    );

    // A roof at the preferred tower forces the second pole onto another tower.
    let walls = town.walls.as_ref().unwrap();
    let [x, y, _] = pick(&[], Some(walls), false, &mesh)[0];
    let pair = pick(&[[x, y]], Some(walls), false, &mesh);
    assert_eq!(pair[0], [x, y, 0.]);
    let [a, b, _] = pair[1];
    assert!(walls.towers().contains(&[a, b]) && (x - a).hypot(y - b) > APART);

    // Obstruct the wind just beyond the near roof. The first far roof must win.
    mesh.0
        .extend([[1., -2., 4.], [4., -2., 4.], [1., 1., 4.]].map(corner));
    mesh.1.extend([3, 4, 5]);
    assert_eq!(
        pick(&[[0., -20.], [0., 0.], [0., -24.]], None, false, &mesh),
        [[0., -20., 0.]]
    );
}
