//! How a boat rides the swell, and the foam where its stone meets the water (afloat.wgsl).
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
/// What all this is made for: how far out a boat's stone reaches and how thick it is, in map units (the pack's `base`).
#[cfg(test)]
const STONE: [f32; 2] = [20., 2.772];
/// How steeply the swell tips a boat, how far it lifts one, and how deep one lies in it, so that no side comes clear of
/// the water.
const TIP: f32 = 0.034;
const LIFT: f32 = 0.35;
const DEEP: f32 = 0.45;
/// How far a boat rolls from side to side of its own accord, and how often each second.
const ROLL: f32 = 0.034;
const ROLLS: f32 = 0.21;
/// What is left of all that beside a town.
const HARBOUR: f32 = 0.45;
/// From nothing to all of it between these device pixels to a map unit. Farther off no one could see it move, and it asks
/// for no frames either.
const NEAR: [f32; 2] = [0.5, 0.9];
/// How far past its stone the foam may lie: as in afloat.wgsl.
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

/// A ball round a boat and its foam and no more, by how far out its stone and its hull reach and how high it is. Only what
/// lies in view asks for frames, and the bound for drawing is wider than that.
pub fn bound([x, y, z]: [f32; 3], base: f32, hull: f32, high: f32) -> ([f32; 3], f32) {
    let wide = hull.max(base + FOAM);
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
    stand.at[2] += much * (LIFT * high - DEEP);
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
    /// How far out its stone reaches.
    pub base: f32,
    /// From 0 to 1, how much of it shows.
    pub shown: f32,
    /// How its stone tips.
    pub tip: [i16; 2],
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
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Snorm16x2],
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
        assert!(include_str!("afloat.wgsl").contains("(foot.z+4.)"));
        assert_eq!(FOAM, 4.);
    }

    #[test]
    fn a_boat_moves_a_little_and_smoothly_and_lies_in_the_water() {
        let [out, thick] = STONE;
        let mut most = 0_f32;
        let mut last = boat(1, HOME, 0.125, 1.);
        for tick in 2..2000 {
            let now = boat(1, HOME, tick as f32 / 8., 1.);
            let tip = now[1].hypot(now[2]);
            most = most.max(tip);
            // The side that comes up most stays within a hair of the water, and the one that goes down keeps its edge dry.
            assert!(now[0] + out * tip < 0.5 * thick, "{now:?}");
            assert!(now[0] - out * tip + thick > 0.2, "{now:?}");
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
    fn the_boats_own_stone_is_the_one_this_is_made_for() {
        let pack = pack::Pack::read(&pack::files("unit-ship")).unwrap();
        let base = &pack.manifest["base"];
        let told = ["radius", "high"].map(|k| base[k].as_f64().unwrap() as f32);
        assert_eq!(told, STONE);
        let scale = super::super::models::unit_scale("unit-ship");
        // Every level of detail stands on the same stone.
        let holds = &pack.bend.as_ref().unwrap().holds;
        for level in &pack.models["ship"].levels {
            let own = level.corners.start as usize..level.corners.end as usize;
            let of = |stone: bool, what: fn([f32; 3]) -> f32| {
                let corners = pack.corners[own.clone()].iter().zip(&holds[own.clone()]);
                let mine = corners.filter(move |(_, h)| (h.bones[0] == 0) == stone);
                mine.map(|(c, _)| what(c.position)).collect::<Vec<_>>()
            };
            let most = |of: Vec<f32>| of.into_iter().fold(f32::MIN, f32::max);
            let measured = [
                most(of(true, |p| p[0].hypot(p[1]))),
                -most(of(true, |p| -p[2])),
                most(of(true, |p| p[2])),
            ];
            let [out, thick] = STONE;
            for (is, made) in measured.into_iter().zip([out, 0., thick]) {
                assert!((is - made).abs() < 0.05, "{measured:?}");
            }
            // The enlarged hull sits slightly into the stone. The ends can project,
            // but most of the continuous keel must be supported, including the middle.
            let keel = thick + (-most(of(false, |p| -p[2])) - thick) * scale;
            assert!((thick - 0.3..thick + 0.05).contains(&keel), "{keel}");
            let hull = pack.corners[own.clone()].iter().zip(&holds[own]);
            let feet = hull.filter(|(c, h)| h.bones[0] != 0 && c.position[2] <= thick);
            let ends = feet.map(|(c, _)| c.position[1] * scale);
            let stern = ends.clone().fold(f32::INFINITY, f32::min);
            let bow = ends.fold(f32::NEG_INFINITY, f32::max);
            assert!(stern < 0. && bow > 0.);
            let supported = bow.min(out) - stern.max(-out);
            assert!(supported > (bow - stern) * 0.5, "{stern}..{bow}");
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
