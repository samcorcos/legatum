//! The school in the water of each Fish hex in sight (fish.wgsl). The renderer draws the fish itself: there is no pack.
//!
//! A school goes round one part of its hex that is open water, clear of the boats or pens that work it. Where every fish
//! is follows from the hex and the clock alone.
use super::gpu;
use super::land::{Land, Rect, SEA};
use super::works::{Feet, Placed};
use crate::{geom, noise::rnd};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_3, TAU};
use wgpu::{
    BindGroup, BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline,
    VertexBufferLayout, VertexStepMode, vertex_attr_array,
};

/// One fish or one ripple, flat on the water.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Row {
    at: [f32; 2],
    /// Radians clockwise from the east.
    turn: f32,
    /// From 0 to 1, how much of it shows.
    shown: f32,
    /// A fish's length, or how far out a ripple can reach.
    long: f32,
    /// Where a fish is in the beat of its tail, or how far through its life a ripple is.
    beat: f32,
    /// From 0 to 1, how pale it is.
    pale: f32,
    /// 1 for a ripple.
    ripple: f32,
}

/// Where a school goes round: the middle of its way, and how wide that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haunt {
    tile: u32,
    middle: [f32; 2],
    wide: f32,
}

/// How far each fish swims behind the first, and to the side of its way.
const PLACES: [[f32; 2]; 10] = [
    [0., 0.],
    [4., 2.5],
    [5., -2.4],
    [9., 0.5],
    [10.5, 3.5],
    [12.7, -2.1],
    [14.6, 1.6],
    [16.4, 4.2],
    [18.6, -0.9],
    [21., 2.4],
];
/// How far a fish strays from its place, along its way and to the side.
const SWAY: [f32; 2] = [0.8, 0.5];
/// The shortest fish, and how much longer the longest is: a boat is about twice as long (`SIZE` in works.py).
const LONG: [f32; 2] = [4.7, 1.2];
/// The outline of a fish that beats its tail, along it and across it, in its own lengths.
const OUTLINE: [[f32; 2]; 6] = [
    [0.5, 0.],
    [0.15, 0.16],
    [0.15, -0.16],
    [-0.48, 0.],
    [-0.46, 0.25],
    [-0.46, -0.25],
];
/// Units a school swims in a second.
const SPEED: f32 = 2.4;
/// How flat its way round is.
const FLAT: f32 = 0.72;
/// How far a hex's middle is from the line that everything of its school keeps within. The edge is at 31.2.
const INSIDE: f32 = 30.4;
/// How long a ripple lasts, in seconds, and how far out it goes on the widest way.
const RIPPLE: [f32; 2] = [3., 4.6];
/// A fish fades away between these lengths, in the page's pixels. Then it asks for no frames either.
const FADE: [f32; 2] = [2.4, 3.1];

fn luck(tile: u32, what: i64) -> f32 {
    rnd(i64::from(tile), what, 3391) as f32
}

impl Haunt {
    /// The widest way round on which the whole school stays on open water of its own hex. `free` tells whether a place is
    /// clear of the hex's land work.
    fn find(tile: u32, land: &Land, free: impl Fn([f32; 2]) -> bool) -> Option<Self> {
        let width = land.width();
        let [x, y] = geom::center(tile as i32 % width, tile as i32 / width);
        let open = |at @ [a, b]: [f32; 2]| {
            from_middle(at) < INSIDE && land.at(x + a, y + b) < SEA + 0.05 && free(at)
        };
        // A little south of the middle first: the hex's medallion hangs over its north.
        let round = (0..6).map(|k| k as f32 * FRAC_PI_3);
        let ways = [[0., 6.], [0., 0.]].into_iter().chain(
            [5., 10., 15.]
                .into_iter()
                .flat_map(|out| round.clone().map(move |a| [out * a.sin(), out * a.cos()])),
        );
        let ways: Vec<_> = ways.collect();
        [17., 13., 10., 7.].into_iter().find_map(|wide| {
            let mut haunt = Self {
                tile,
                middle: [0., 0.],
                wide,
            };
            let reach: Vec<_> = haunt.reach().collect();
            let clear = |[a, b]: &&[f32; 2]| reach.iter().all(|[x, y]| open([a + x, b + y]));
            let [a, b] = ways.iter().find(clear)?;
            haunt.middle = [x + a, y + b];
            Some(haunt)
        })
    }

    /// Places round everything the school ever covers: its innermost and outermost fish, and a ripple at the first.
    fn reach(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let sides = PLACES[..self.many()].iter().map(|p| p[1]);
        let most = sides.clone().fold(0., f32::max) + SWAY[1];
        let least = sides.fold(0., f32::min) - SWAY[1];
        const STEPS: usize = 40;
        (0..STEPS).flat_map(move |k| {
            // In long strides, so that whatever is in the way is soon found.
            let come = TAU * self.wide * (k * 13 % STEPS) as f32 / STEPS as f32;
            let fish = [least, most].into_iter().flat_map(move |side| {
                let (at, turn) = self.at(come, self.snug() * side);
                outline(at, turn, LONG[0] + LONG[1])
            });
            let ([x, y], _) = self.at(come, 0.);
            let r = self.snug() * (RIPPLE[1] + SWAY[1]);
            let ring = (0..8).map(move |k| {
                let (s, c) = (k as f32 * TAU / 8.).sin_cos();
                [x + r * c, y + r * s]
            });
            fish.chain(ring)
        })
    }

    /// A narrow way holds fewer, or the first would meet the last.
    fn many(&self) -> usize {
        if self.wide > 13.5 { 10 } else { 6 }
    }

    /// How close to its way a school keeps, 1 on the widest.
    fn snug(&self) -> f32 {
        (self.wide / 17.).max(0.6)
    }

    /// How far the school has come at a time, in units. It dawdles and hurries a little.
    fn come(&self, seconds: f32) -> f32 {
        let own = luck(self.tile, 0);
        TAU * self.wide * own + SPEED * (seconds + 1.6 * (0.45 * seconds + TAU * own).sin())
    }

    /// A place so far along the way round and so far to the side of it, and the way a fish there faces.
    fn at(&self, come: f32, side: f32) -> ([f32; 2], f32) {
        let hand = if luck(self.tile, 1) < 0.5 { 1. } else { -1. };
        let (s, c) = (hand * come / self.wide).sin_cos();
        let (lean_s, lean_c) = (TAU * luck(self.tile, 2)).sin_cos();
        let put = |x: f32, y: f32| [lean_c * x - lean_s * y, lean_s * x + lean_c * y];
        let out = self.wide + side;
        let [x, y] = put(out * c, FLAT * out * s);
        let [dx, dy] = put(-hand * s, hand * FLAT * c);
        ([self.middle[0] + x, self.middle[1] + y], dy.atan2(dx))
    }

    /// Where one fish of the school is at a time, and the way it faces.
    fn fish(&self, k: usize, seconds: f32) -> ([f32; 2], f32) {
        let [back, side] = PLACES[k];
        let sway = (0.31 * seconds + TAU * self.own(k, 0)).sin();
        let come = self.come(seconds) - back + SWAY[0] * sway;
        self.at(come, self.snug() * (side + SWAY[1] * sway))
    }

    fn own(&self, k: usize, what: i64) -> f32 {
        luck(self.tile, 10 * (k as i64 + 1) + what)
    }

    /// The school at a time, `shown` from 0 to 1. On a stopped clock it is there and still.
    fn school(&self, seconds: f32, shown: f32) -> Vec<Row> {
        let fish = (0..self.many()).map(|k| {
            let (at, turn) = self.fish(k, seconds);
            Row {
                at,
                turn,
                shown,
                long: LONG[0] + LONG[1] * self.own(k, 1),
                beat: TAU * (0.85 * seconds + self.own(k, 2)).fract(),
                pale: self.own(k, 3),
                ripple: 0.,
            }
        });
        let mut rows: Vec<_> = fish.collect();
        // Now and then the first one comes up and marks the water where it is.
        let every = 14. + 9. * luck(self.tile, 3);
        let since = seconds + every * luck(self.tile, 4);
        let age = since.rem_euclid(every);
        if seconds > 0. && age < RIPPLE[0] {
            let (at, turn) = self.fish(0, seconds - age);
            rows.push(Row {
                at,
                turn,
                shown,
                long: self.snug() * RIPPLE[1],
                beat: age / RIPPLE[0],
                pale: 0.,
                ripple: 1.,
            });
        }
        rows
    }
}

/// How far a place, counted from a hex's middle, is out toward the hex's nearest edge.
fn from_middle([x, y]: [f32; 2]) -> f32 {
    let toward = |k: i32| {
        let (s, c) = (k as f32 * FRAC_PI_3).sin_cos();
        (x * c + y * s).abs()
    };
    (0..3).map(toward).fold(0., f32::max)
}

/// The places round a fish that faces `turn`.
fn outline([x, y]: [f32; 2], turn: f32, long: f32) -> [[f32; 2]; 6] {
    let (s, c) = turn.sin_cos();
    OUTLINE.map(|[u, v]| [x + long * (c * u - s * v), y + long * (s * u + c * v)])
}

pub struct Fish {
    layout: wgpu::PipelineLayout,
    pipe: Option<RenderPipeline>,
    rows: gpu::Rows,
    tiles: Vec<u32>,
    /// The hexes in sight, each with its work when the open water was looked for, and what was found.
    pub homes: BTreeMap<u32, (Option<Placed>, Option<Haunt>)>,
    /// The land, the seat's sight or a work may have changed since then.
    pub stale: bool,
}

impl Fish {
    pub fn new(d: &Device, light: &BindGroupLayout, ground: &[BindGroupLayout; 2]) -> Self {
        let groups = [Some(light), Some(&ground[0]), Some(&ground[1])];
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fish"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        Self {
            layout,
            pipe: None,
            rows: Default::default(),
            tiles: vec![],
            homes: BTreeMap::new(),
            stale: false,
        }
    }

    fn build_pipe(d: &Device, layout: &wgpu::PipelineLayout) -> RenderPipeline {
        let parts = [
            include_str!("light.wgsl"),
            include_str!("ground_shared.wgsl"),
            include_str!("fish.wgsl"),
        ];
        let module = gpu::module(d, "fish", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Row>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4],
        };
        const { assert!(size_of::<Row>() == 32) };
        let color = wgpu::ColorTargetState {
            format: gpu::PICTURE,
            blend: Some(BlendState::ALPHA_BLENDING),
            // The picture's alpha says how deep the fog lies there (finish.wgsl).
            write_mask: wgpu::ColorWrites::COLOR,
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fish"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("fish"),
                compilation_options: Default::default(),
                buffers: &[Some(rows)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            // The water is already there. Whatever stands before a fish hides it, and it hides nothing itself.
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
                entry_point: Some("fish_color"),
                compilation_options: Default::default(),
                targets: &[Some(color)],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The hexes that hold fish, in order.
    pub fn set(&mut self, tiles: Vec<u32>) {
        self.stale |= tiles != self.tiles;
        self.tiles = tiles;
    }

    pub fn clear(&mut self) {
        self.set(vec![]);
        self.homes.clear();
    }

    /// The ground of a part of the map is new, and so the water near it.
    pub fn moved(&mut self, [x0, y0, x1, y1]: Rect, width: i32) {
        self.stale = true;
        self.homes.retain(|&tile, _| {
            let [x, y] = geom::center(tile as i32 % width, tile as i32 / width);
            !(x0..=x1).contains(&x) || !(y0..=y1).contains(&y)
        });
    }

    /// Find open water where it isn't known yet, after the land has been settled. `work` is the model on a hex and its turn. A
    /// hex out of sight shows no school, whatever the page says.
    pub fn settle(
        &mut self,
        land: &Land,
        feet: Option<&Feet>,
        work: impl Fn(u32) -> Option<Placed>,
    ) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let live = |t: &&u32| {
            let known = land.sight.as_ref().and_then(|s| s.tile(**t));
            known.is_some_and(|k| k.1)
        };
        let mut last = std::mem::take(&mut self.homes);
        for &tile in self.tiles.iter().filter(live) {
            let work = work(tile);
            let same = last.remove(&tile).filter(|home| home.0 == work);
            let home = same.unwrap_or_else(|| {
                let clear = work
                    .zip(feet)
                    .map(|((model, turn), f)| f.clear(model, turn, 1.));
                let free = |at| clear.as_ref().is_none_or(|clear| clear(at));
                (work, Haunt::find(tile, land, free))
            });
            self.homes.insert(tile, home);
        }
    }

    /// Set out every school in view, and say whether there is one. `near` is the page's pixels to a unit at a place, so that the
    /// fish show from as far on a plain screen as on a sharp one.
    pub fn swim(
        &mut self,
        d: &Device,
        q: &Queue,
        seconds: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
        near: impl Fn([f32; 3]) -> f32,
    ) -> bool {
        let shown = |h: &Haunt| {
            let middle = [h.middle[0], h.middle[1], SEA];
            // 14: the outermost fish's place, sway and half its length, or more.
            if !sees(middle, h.wide + 14.) {
                return 0.;
            }
            let t = ((near(middle) * LONG[0] - FADE[0]) / (FADE[1] - FADE[0])).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let haunts = self.homes.values().filter_map(|home| home.1.as_ref());
        let shown = haunts.map(|h| (h, shown(h)));
        let rows: Vec<_> = (shown.filter(|s| s.1 > 0.02))
            .flat_map(|(h, shown)| h.school(seconds, shown))
            .collect();
        self.rows.set(d, q, &rows);
        if !rows.is_empty() && self.pipe.is_none() {
            self.pipe = Some(Self::build_pipe(d, &self.layout));
        }
        !rows.is_empty()
    }

    /// Over the ground, whose bindings it shares.
    pub fn draw(&self, pass: &mut RenderPass, ground: &[BindGroup; 2]) {
        let (Some(rows), Some(pipe)) = (self.rows.get(), self.pipe.as_ref()) else {
            return;
        };
        pass.set_pipeline(pipe);
        pass.set_bind_group(1, &ground[0], &[]);
        pass.set_bind_group(2, &ground[1], &[]);
        pass.set_vertex_buffer(0, rows.slice(..));
        pass.draw(0..4, 0..self.rows.count);
    }
}

#[cfg(test)]
mod tests {
    use super::super::packets::Sight;
    use super::*;
    use legatum_core::types::{PlayerId, Terrain};

    const HAUNT: Haunt = Haunt {
        tile: 7,
        middle: [100., 200.],
        wide: 17.,
    };

    /// All that a school's fish and ripple cover, in the renderer's own numbers.
    fn covers(r: &Row) -> Vec<[f32; 2]> {
        if r.ripple == 0. {
            return outline(r.at, r.turn, r.long).into();
        }
        let round = (0..24).map(|k| (k as f32 * TAU / 24.).sin_cos());
        round
            .map(|(s, c)| [r.at[0] + r.long * c, r.at[1] + r.long * s])
            .collect()
    }

    /// Sea on hexes `W` wide, with a straight shore across each, `off` from its middle toward `way`.
    fn coast(off: f32, way: f32) -> Land {
        const SIZE: [i32; 2] = [40, 6];
        let mut land = Land::default();
        land.see(Sight {
            resources: vec![],
            format: 1,
            seat: PlayerId(0),
            size: SIZE,
            tiles: vec![Some((Terrain::Coast, true, 0)); (SIZE[0] * SIZE[1]) as usize],
            wonders: vec![],
        });
        let texels = [1270, 190];
        let (s, c) = way.sin_cos();
        let shore = (0..texels[0] * texels[1]).flat_map(|k| {
            let x = 2. * (k % texels[0]) as f32 + 1. - geom::HEX_W / 2.;
            let y = 2. * (k / texels[0]) as f32 + 1. - geom::HEX_SIZE;
            let (col, row) = geom::tile_at(x, y);
            let [mx, my] = geom::center(col, row);
            let inland = (x - mx) * c + (y - my) * s - off;
            [(128. + 8. * inland).clamp(0., 255.) as u8, 0, 0, 0]
        });
        let shore: Vec<u8> = shore.collect();
        let size = texels.map(|v| v as u32);
        land.shores(size, [0, 0, size[0], size[1]], &shore).unwrap();
        land.raise(usize::MAX);
        land
    }

    #[test]
    fn a_school_beside_a_coast_stays_on_the_open_water_of_its_hex() {
        let (mut shifted, mut widths) = (0, std::collections::BTreeSet::new());
        for (off, way) in [(60., 0.), (22., 0.4), (12., 1.6), (12., 3.7), (4., 5.)] {
            let land = coast(off, way);
            // Every tile leans its way round differently: take one for each 10 degrees, away from the map's edge.
            let lean = |t: u32| (36. * luck(t, 2)) as usize;
            let inner = || (41..199).filter(|t| (1..39).contains(&(t % 40)));
            let tiles = (0..36).filter_map(|k| inner().find(|&t| lean(t) == k));
            assert!(tiles.clone().count() >= 35);
            let mut homes = 0;
            for tile in tiles {
                let Some(haunt) = Haunt::find(tile, &land, |_| true) else {
                    continue;
                };
                homes += 1;
                let [x, y] = geom::center(tile as i32 % 40, tile as i32 / 40);
                shifted += i32::from((haunt.middle[0] - x).hypot(haunt.middle[1] - y) > 9.);
                widths.insert(haunt.wide as i32);
                // Longer than the widest way round takes, with several ripples.
                for tick in 0..2 * 90 {
                    for row in haunt.school(tick as f32 / 2., 1.) {
                        for [a, b] in covers(&row) {
                            let place = format!("{off} {way} tile {tile} at {tick}: {row:?}");
                            assert!(from_middle([a - x, b - y]) < geom::HEX_W / 2., "{place}");
                            assert!(land.at(a, b) < SEA + 0.1, "on land, {place}");
                        }
                    }
                }
            }
            assert!(
                homes >= 30,
                "only {homes} of 36 hexes with a shore {off} off"
            );
        }
        assert!(shifted > 20 && widths.len() > 2, "{shifted} {widths:?}");
    }

    #[test]
    fn a_school_swims_forward_slowly() {
        for tile in 0..40 {
            let haunt = Haunt { tile, ..HAUNT };
            for tick in 1..400 {
                let [a, b] = [tick, tick + 1].map(|n| haunt.school(n as f32 / 8., 1.));
                for (a, b) in a.iter().zip(&b).filter(|(a, b)| a.ripple + b.ripple == 0.) {
                    let step = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
                    // At the slow tick of the map a fish moves by a small part of its own length.
                    assert!(step[0].hypot(step[1]) < 0.17 * a.long, "{tile} {step:?}");
                    let ahead = step[0] * a.turn.cos() + step[1] * a.turn.sin();
                    assert!(ahead > 0., "{tile} at {tick} swims backward: {step:?}");
                }
            }
        }
    }

    #[test]
    fn a_stopped_clock_shows_the_fish_and_no_ripple() {
        for tile in 0..200 {
            let school = Haunt { tile, ..HAUNT }.school(0., 1.);
            assert_eq!(school.len(), PLACES.len());
            assert!(school.iter().all(|r| r.ripple == 0.));
        }
    }

    #[test]
    fn a_ripple_is_rare_and_spreads_from_a_fish() {
        let (mut ripples, mut last) = (0, None::<Row>);
        for n in 1..8 * 120 {
            let school = HAUNT.school(n as f32 / 8., 1.);
            let ripple = school.iter().find(|r| r.ripple > 0.).copied();
            let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            if let Some(r) = ripple {
                ripples += 1;
                match last {
                    Some(l) => assert!(far(l.at, r.at) < 0.05, "{l:?} {r:?}"),
                    // The clock may start in the middle of one.
                    None if n == 1 => {}
                    None => assert!(far(school[0].at, r.at) < 1., "{r:?} {:?}", school[0]),
                }
            }
            last = ripple;
        }
        let share = ripples as f32 / (8. * 120.);
        assert!((0.08..0.25).contains(&share), "{share}");
    }
}
