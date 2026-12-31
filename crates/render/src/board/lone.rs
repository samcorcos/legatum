//! A mountain with no other mountain beside it that the seat knows of. This is the look mountains had before ranges, kept
//! because the review panel (panel 109, 2026-12-31) did not accept the new one for a lone mountain. Lone mountains get their own
//! redesign later. It should replace this file, `lone.wgsl` and the `LONE` bit, not add a third look.
use super::peaks::{
    self, Crest, Mountain, Rise, Set, joined, length, nearest, smooth, spur, stripes, swell,
    swells, way_in,
};
use crate::{geom::HEX_SIZE, noise::rnd};
use std::f32::consts::TAU;

/// How far its foot reaches past its edge, at the least and at the most, and how it rises from there.
const SPILL: [f32; 2] = [-5., 13.];
const FOOT: f32 = 0.08;
/// How far from its middle its stone reaches at the most: past a corner of its hex, and a little more for how the heights are
/// sampled. No paint of it lies further off.
pub const REACH: f32 = HEX_SIZE + SPILL[1] + 1.;
/// How much a slope eases with each unit from its crest, and over what height slopes that meet run into each other.
pub const SOFT: [f32; 2] = [0.019, 2.6];
/// A gully's width and depth, then those of the runnels in it.
const GULLIES: [[f32; 2]; 2] = [[15., 2.8], [5.5, 0.7]];

/// The crests of one: a long one through its summit, and spurs to either side.
pub(super) fn crests(tile: usize, [x, y]: [f32; 2]) -> Vec<Crest> {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let (sin, cos) = (TAU * luck(700)).sin_cos();
    let far = 6. * luck(701).sqrt();
    let top = [x + far * cos, y + far * sin, 39. + 17. * luck(702)];
    let along = TAU * luck(710);
    let mut crests = Vec::with_capacity(16);
    for side in 0..2i64 {
        let salt = 720 + 40 * side;
        let turn = along + side as f32 * TAU / 2. + 0.7 * (luck(salt) - 0.5);
        let long = 13. + 8. * luck(salt + 1);
        // A dip, then a lesser top.
        let dip = top[2] * (0.7 + 0.1 * luck(salt + 2));
        let next = [
            top[0] + long * turn.cos(),
            top[1] + long * turn.sin(),
            top[2] * (0.52 + 0.3 * luck(salt + 3)),
        ];
        let sag = [0, 1].map(|k| top[k] + 0.55 * (next[k] - top[k]));
        let sag = [sag[0], sag[1], dip.min(0.5 * (top[2] + next[2]))];
        let fall = 2.1 + 0.3 * luck(salt + 4);
        crests.extend([(top, sag), (sag, next)].map(|(from, to)| Crest {
            from,
            to,
            fall,
            lean: [0.; 2],
        }));
        let on = |k: i64| move |i| luck(salt + 5 + 5 * k + i);
        let end = turn + 0.5 * (luck(salt + 25) - 0.5);
        crests.extend(spur(next, end, 19., [0.46, 2.], on(0)));
        for (k, across) in [(1, 1.2), (2, -1.2)] {
            let from = if luck(salt + 26 + k) < 0.5 { top } else { sag };
            let turn = turn + across + 0.5 * (luck(salt + 30 + k) - 0.5);
            let from = [from[0], from[1], 0.9 * from[2]];
            let long = 24. + 10. * luck(salt + 33 + k);
            crests.extend(spur(from, turn, long, [0.46, 2.], on(k)));
        }
    }
    crests
}

impl Mountain {
    /// The ground at a place on this tile, by the lone mountains here alone.
    pub fn lone_at(&self, at: [f32; 2]) -> Rise {
        // How far inside the foot this is. It reaches out in tongues.
        let far = nearest(&self.ends, at);
        let side = if self.own { 1. } else { -1. };
        if side * far + SPILL[1] <= 0. {
            return Rise::default();
        }
        let tongue = 0.5 + 0.5 * (0.95 * swell(at, 25., 740) + 0.45 * swell(at, 9., 741));
        let inside = side * far + SPILL[0] + (SPILL[1] - SPILL[0]) * tongue.clamp(0., 1.);
        let bank = nearest(&self.rivers, at) - 2.;
        if inside <= 0. || bank <= 0. {
            return Rise::default();
        }
        let way = way_in(&self.ends, at, far).map(|v| side * v);
        let (wide, fine) = (swells(at, 13., [742, 744]), swells(at, 5., [743, 745]));
        let bent = [0, 1].map(|k| at[k] + 2.2 * wide[k] + 0.8 * fine[k]);
        let mut rock = [-SOFT[1], 0., 0., 0.];
        for Set { middle, crests, .. } in &self.crests {
            let [x, y] = middle;
            let past = (length(at[0] - x, at[1] - y) - peaks::REACH[0]).max(0.);
            let past = 0.6 * past * past;
            if past < 60. {
                rock = (crests.iter()).fold(rock, |lie, c| c.over(lie, bent, past, SOFT));
            }
        }
        let steep = 2. * FOOT * inside;
        let foot = [
            FOOT * inside * inside,
            steep * way[0],
            steep * way[1],
            inside,
        ];
        let floor = [0.32 * inside, 0.32 * way[0], 0.32 * way[1], 0.];
        let mut lie = joined(joined(rock, floor, 5.), foot, -4.);
        // Gullies follow the slope as it is without them.
        let (bare, slope) = (lie[0], length(lie[1], lie[2]));
        let mut carved = 0.;
        let full = smooth([9., 18.], bare) * smooth([0.5, 9.], bare) * smooth([0.5, 6.], lie[3]);
        for (k, [size, deep]) in GULLIES.into_iter().enumerate() {
            let steep = length(lie[1], lie[2]).max(0.001);
            let way = [lie[1] / steep, lie[2] / steep];
            let [rib, change] = stripes(at, way, size, 750 + k as i32);
            // Some faces are smooth and some are cut deep.
            let cut = 1. + 0.9 * swell(at, 26., 770 + k as i64);
            let deep = deep * cut * full * (slope / 1.1).min(1.2);
            carved += deep * rib;
            // The runnels turn down into the gully.
            let across = deep * change * TAU / size;
            lie[1] -= across * way[1];
            lie[2] += across * way[0];
        }
        let high = (bare + carved).clamp(0., bank * (0.9 + 0.01 * bank * bank));
        let steep = length(lie[1], lie[2]);
        let ragged = 0.6 * swell(at, 5., 746) + 0.4 * swell(at, 1.8, 747);
        let stone = high + 5. * (steep - 0.8) + 3. * ragged + 4. * swell(at, 15., 749);
        // Snow lies in the gullies, and steep rock sheds it.
        let cold = bare + 4. * (ragged + swell(at, 60., 748)) - 0.5 * carved - 6. * (slope - 1.3);
        Rise {
            high,
            rock: smooth([4., 15.], stone),
            snow: ((cold - 26.) / 30.).clamp(0., 1.),
            near: 0.,
        }
    }
}
