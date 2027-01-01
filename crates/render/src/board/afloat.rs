//! How a boat rides the swell, and the foam where its hull meets the water (afloat.wgsl).
//!
//! Its beat and its way are those of the surf that the player sees come in (water.wgsl). All of it follows from the boat's
//! hex, its number and the clock, so it never jumps and the camera changes nothing. The page knows nothing of it: a boat's
//! badge and the marks on its hex stay where they are.
use super::gpu::{self, Draw, Into};
use super::models::Stand;
use super::relief::smooth;
use crate::noise::hash3;
use std::f32::consts::TAU;
use wgpu::{
    BindGroup, BindGroupLayout, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// How often a swell passes each second, and the way it runs: `OFTEN` and the wind in water.wgsl.
const OFTEN: f32 = 0.105;
const WIND: [f32; 2] = [0.966, -0.259];
/// From one swell to the next, in map units: a little over two hexes, so that neighbours are never in step.
const LONG: f32 = 150.;
/// How deep the hull lies in the water, in units of its pack. Its keel was made level with the ground.
pub const DRAFT: f32 = 1.3;
/// Half length, half width, centre along the keel (map units), and whether
/// the waterline is rectangular. The foam lies just inside the hull.
const CUTTER: [f32; 4] = [21.2, 4.7, -1.9, 0.];
pub fn hull(piece: &str) -> Option<[f32; 4]> {
    match piece {
        "ship" => Some(CUTTER),
        "hoy" => Some([21.1, 4.9, 1., 0.]),
        "landing-craft" => Some([23.2, 12.2, -0.5, 1.]),
        _ => None,
    }
}
/// How steeply the swell tips a boat, and how far it lifts one.
const TIP: f32 = 0.034;
const LIFT: f32 = 0.35;
/// How far a boat rolls from side to side of its own accord, and how often each second.
const ROLL: f32 = 0.034;
const ROLLS: f32 = 0.21;
/// What is left of all that beside a town.
const HARBOUR: f32 = 0.45;
/// From nothing to all of it between these device pixels to a map unit. Farther off no one could see it move, and it asks
/// for no frames either.
const NEAR: [f32; 2] = [0.5, 0.9];
/// How far past the ends of its hull the foam may lie: as in afloat.wgsl.
const FOAM: f32 = 4.;
/// Frames a second it asks of the page's slow clock: the water's own.
pub const RATE: u8 = 8;

/// How much a boat lies at rest at a share of what it does, over so many steps: all of it before a voyage and after, none
/// under way, and none once it goes down. It rides on through a shot.
pub fn rests(clip: Option<&str>, share: f32, steps: f32) -> f32 {
    match clip {
        Some("march") => 1. - smooth(0., 0.4, steps * share.min(1. - share)),
        Some("fall") => 1. - smooth(0., 0.5, share),
        _ => 1.,
    }
}

/// How much of the swell a boat takes: `rests`, whether a town lies beside it, and the device pixels to a map unit.
pub fn takes(rests: f32, harbour: bool, pixels: f32) -> f32 {
    let calm = if harbour { HARBOUR } else { 1. };
    rests * calm * smooth(NEAR[0], NEAR[1], pixels)
}

/// A ball round a boat and its foam and no more, by how far out its hull reaches and how high it is. Only what lies in view
/// asks for frames, and the bound for drawing is wider than that.
pub fn bound([x, y, z]: [f32; 3], hull: f32, high: f32) -> ([f32; 3], f32) {
    let wide = hull + FOAM;
    ([x, y, z + high / 2.], wide.hypot(high / 2.))
}

/// Set a boat on the swell: how high it lies, and how it tips. `home` is the middle of its hex.
pub fn ride(stand: &mut Stand, id: u32, home: [f32; 2], seconds: f32, much: f32) {
    if seconds <= 0. || much <= 0. {
        return;
    }
    let luck = |what| hash3(id as i32, 3644, what) as f32;
    let along = (home[0] * WIND[0] + home[1] * WIND[1]) / LONG;
    let (high, slope) = (TAU * (along - seconds * OFTEN + 0.2 * luck(0))).sin_cos();
    let often = ROLLS * (0.9 + 0.2 * luck(1));
    let roll = ROLL * (TAU * (seconds * often + luck(2))).sin();
    let (s, c) = stand.turn.sin_cos();
    stand.at[2] += much * LIFT * high;
    stand.tip = [0, 1].map(|k| {
        let tip = much * (TIP * slope * WIND[k] + roll * [c, s][k]);
        (tip * f32::from(i16::MAX)).round() as i16
    });
}

/// The foam round one boat.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Lap {
    pub at: [f32; 2],
    /// Which way the boat is turned (`Stand::turn`).
    pub turn: f32,
    /// From 0 to 1, how much of it shows.
    pub shown: f32,
    /// How the boat tips.
    pub tip: [i16; 2],
    /// Waterline from [`hull`].
    pub hull: [f32; 4],
}

pub struct Afloat {
    groups: [BindGroupLayout; 3],
    pipe: Option<RenderPipeline>,
    pub laps: Vec<Lap>,
    rows: gpu::Rows,
}

impl Afloat {
    pub fn new(light: &BindGroupLayout, ground: &[BindGroupLayout; 2]) -> Self {
        Self {
            groups: [light.clone(), ground[0].clone(), ground[1].clone()],
            pipe: None,
            laps: vec![],
            rows: Default::default(),
        }
    }

    fn build_pipe(d: &Device, groups: &[BindGroupLayout; 3]) -> RenderPipeline {
        let parts = [
            include_str!("light.wgsl"),
            include_str!("ground_shared.wgsl"),
            include_str!("afloat.wgsl"),
        ];
        let module = gpu::module(d, "afloat", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Lap>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Snorm16x2, 2 => Float32x4],
        };
        let draw = Draw {
            module: &module,
            groups: &[&groups[0], &groups[1], &groups[2]],
            vertex: "lap",
            fragment: Some("lap_color"),
            buffers: &[rows],
            strip: true,
        };
        draw.pipeline(d, Into::Over)
    }

    pub fn send(&mut self, d: &Device, q: &Queue) {
        self.rows.set(d, q, &self.laps);
        if !self.laps.is_empty() && self.pipe.is_none() {
            self.pipe = Some(Self::build_pipe(d, &self.groups));
        }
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
    use super::*;
    use crate::board::pack;
    use crate::geom::HEX_W;

    const HOME: [f32; 2] = [300., 160.];

    /// How high a boat lies, and how it tips east and south.
    fn boat(id: u32, home: [f32; 2], seconds: f32, much: f32) -> [f32; 3] {
        let mut stand = Stand::new([home[0], home[1], 0.], 0.6, true);
        ride(&mut stand, id, home, seconds, much);
        let [a, b] = stand.tip.map(|t| f32::from(t) / f32::from(i16::MAX));
        assert_eq!(stand.at[..2], home);
        [stand.at[2], a, b]
    }

    #[test]
    fn it_keeps_the_time_of_the_surf() {
        let water = include_str!("water.wgsl");
        assert!(water.contains("const OFTEN = .105;"));
        assert!(water.contains("let wind = vec2(.966,-.259);"));
        assert_eq!((OFTEN, WIND), (0.105, [0.966, -0.259]));
        let foam = include_str!("afloat.wgsl");
        assert!(foam.contains("hull.yx+vec2(4.)"));
        assert_eq!((CUTTER, FOAM), ([21.2, 4.7, -1.9, 0.], 4.));
    }

    #[test]
    fn a_boat_moves_a_little_and_smoothly_and_lies_in_the_water() {
        let scale = crate::board::models::unit_scale("unit-ship");
        let mut most = 0_f32;
        let mut last = boat(1, HOME, 0.125, 1.);
        for tick in 2..2000 {
            let now = boat(1, HOME, tick as f32 / 8., 1.);
            let tip = now[1].hypot(now[2]);
            most = most.max(tip);
            // Neither end of the keel comes clear of the water, and the gunwale, over 3 higher, never goes under.
            assert!(now[0] + CUTTER[0] * tip < scale * DRAFT + 0.2, "{now:?}");
            assert!(
                scale * DRAFT - now[0] + CUTTER[0] * tip < 3. * scale,
                "{now:?}"
            );
            for k in 0..3 {
                let far = (now[k] - last[k]).abs() * [1., 20., 20.][k];
                assert!(far < 0.2, "{far} in one frame");
            }
            last = now;
        }
        // From two to four degrees.
        assert!((0.035..0.07).contains(&most), "{most}");
    }

    #[test]
    fn the_foam_fits_the_hull_at_the_water() {
        use crate::board::{cast, models::unit_scale, rings::STONE};
        use glam::Vec3;
        let water = STONE + DRAFT;
        for piece in cast::PIECES {
            let Some([long, wide, middle, _]) = hull(piece) else {
                continue;
            };
            let name = format!("unit-{piece}");
            let scale = unit_scale(&name);
            // tableMarks.ts and gunKind.ts share one scale for all boats.
            assert_eq!(scale, unit_scale("unit-ship"), "{piece}");
            let pack = pack::Pack::read(&pack::files(&name)).unwrap();
            let level = &pack.models[piece].levels[0];
            let own = level.corners.start as usize..level.corners.end as usize;
            let points = &pack.corners[own.clone()];
            let holds = &pack.bend.as_ref().unwrap().holds[own];
            let keel = points
                .iter()
                .zip(holds)
                .filter(|(_, h)| h.bones[0] == 1)
                .map(|(c, _)| c.position[2])
                .fold(f32::INFINITY, f32::min);
            assert!((keel - STONE).abs() < 0.1 * STONE, "{piece}: {keel}");
            // Slice the triangles. A slab side may have no corner near the water.
            let mut min = Vec3::splat(f32::INFINITY);
            let mut max = Vec3::splat(f32::NEG_INFINITY);
            let order = level.indices.start as usize..level.indices.end as usize;
            for triangle in pack.indices[order].as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|i| Vec3::from(points[usize::from(i)].position));
                for (p, q) in [(a, b), (b, c), (c, a)] {
                    if (p.z < water) != (q.z < water) {
                        let at = p.lerp(q, (water - p.z) / (q.z - p.z)) * scale;
                        min = min.min(at);
                        max = max.max(at);
                    }
                }
            }
            let half = (max - min) * 0.5;
            let center = (max.y + min.y) * 0.5;
            assert!(
                (half.y - long).abs() < 0.7
                    && (half.x - wide).abs() < 0.3
                    && (center - middle).abs() < 0.1,
                "{piece}: {min:?} to {max:?}"
            );
        }
    }

    #[test]
    fn neighbours_are_out_of_step() {
        let next = [HOME[0] + HEX_W, HOME[1]];
        let apart = (1..80).map(|t| {
            let t = t as f32 / 4.;
            (boat(1, HOME, t, 1.)[0] - boat(2, next, t, 1.)[0]).abs()
        });
        assert!(apart.fold(0., f32::max) > 0.8 * LIFT);
    }

    #[test]
    fn it_holds_still_when_it_must_and_eases_into_what_it_does() {
        assert_eq!(boat(1, HOME, 0., 1.), [0.; 3]);
        assert_eq!(boat(1, HOME, 9., 0.), [0.; 3]);
        assert_eq!(takes(1., false, NEAR[0]), 0.);
        assert_eq!(takes(1., false, NEAR[1]), 1.);
        assert_eq!(takes(1., true, 2.), HARBOUR);
        for steps in [1., 3.] {
            let rests = |share| rests(Some("march"), share, steps);
            assert_eq!([rests(0.), rests(0.5), rests(1.)], [1., 0., 1.]);
        }
        // Where a hex gives way to the next it lies level, so it may take up the next one's swell.
        assert_eq!(rests(Some("march"), 0.5 / 3., 3.), 0.);
        assert_eq!([0., 1.].map(|s| rests(Some("fall"), s, 1.)), [1., 0.]);
        assert_eq!(rests(Some("strike"), 0.4, 1.), 1.);
        assert_eq!(rests(None, 0., 0.), 1.);
    }
}
