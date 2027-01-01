//! A mountain with no other mountain beside it that the seat knows of: a small group of peaks of its own, one of four forms,
//! with low foothills that grass climbs. It is painted as every other mountain is (`crag.wgsl`).
use super::{
    geom,
    peaks::{Crest, Mountain, Rise, Set, joined, length, nearest, smooth, spur, stripes, swells},
    relief::KINDS,
};
use crate::noise::rnd;
use std::f32::consts::TAU;

/// What makes one kind of lone mountain, apart from its form. Another kind is another set of these.
struct Look {
    /// How high it stands as a share of its form, at the least and at the most, and how wide.
    tall: [f32; 2],
    wide: f32,
    /// How steep its sides are, and how steep its foothills.
    fall: [f32; 2],
    /// A gully's width and depth, then those of the runnels in it.
    gullies: [[f32; 2]; 2],
    /// How far hard beds of stone stand out as steps, and how thick a bed is.
    beds: [f32; 2],
    /// Between which heights its grass gives way to stone.
    stone: [f32; 2],
}

/// The looks, for the same land as those of the hills (`LOOKS` in relief.rs).
const LOOKS: [Look; KINDS] = [
    Look {
        tall: [0.81, 1.03],
        wide: 1.,
        fall: [1.75, 1.15],
        gullies: [[13., 2.6], [5.2, 1.]],
        beds: [0., 10.],
        stone: [10., 19.],
    },
    Look {
        tall: [0.88, 1.1],
        wide: 0.87,
        fall: [2.3, 1.15],
        gullies: [[13., 2.2], [5.2, 0.8]],
        beds: [2.1, 10.],
        stone: [6., 13.],
    },
];

/// How much a slope eases with each unit from its crest, and over what height slopes that meet run into each other.
pub const SOFT: [f32; 2] = [0.014, 2.4];
/// How far from its middle its foot begins to melt into the land, and where it ends: before the first hex that does not know it.
const FOOT: [f32; 2] = [44., 62.];
/// From this height on it carries snow. The paint begins it at one height in cold country and at another elsewhere (`crag`).
const SNOW: f32 = 26.;
/// It runs into the plain over this height.
const MELT: f32 = 3.5;

/// The crest lines of the forms: one long line through the summits, then its branches. Each place is across, down and how high.
type Line = &'static [[f32; 3]];
const FORMS: [&[Line]; 4] = [
    // A long comb.
    &[
        &[
            [-37., 8., 9.],
            [-24., 2., 27.],
            [-13., 4., 23.],
            [-3., -5., 46.],
            [8., -2., 32.],
            [16., -7., 38.],
            [30., -2., 20.],
            [39., 5., 8.],
        ],
        &[[-3., -5., 38.], [2., 12., 19.], [-3., 24., 8.]],
        &[[16., -7., 30.], [21., 10., 13.]],
        &[[-24., 2., 22.], [-27., 17., 9.]],
    ],
    // Two tops and a saddle.
    &[
        &[
            [-31., -4., 13.],
            [-15., -5., 45.],
            [-1., 2., 23.],
            [15., -5., 34.],
            [31., 4., 12.],
        ],
        &[[-15., -5., 37.], [-19., 11., 21.], [-14., 24., 8.]],
        &[[15., -5., 27.], [16., 13., 14.]],
        &[[-15., -5., 30.], [-9., -24., 12.]],
    ],
    // One high end, and a broken shoulder down from it.
    &[
        &[
            [29., -5., 14.],
            [20., -9., 36.],
            [14., -5., 29.],
            [6., -9., 47.],
            [-4., -2., 25.],
            [-13., -4., 37.],
            [-22., 6., 19.],
            [-34., 11., 9.],
        ],
        &[[6., -9., 38.], [10., 9., 19.], [6., 23., 8.]],
        &[[-13., -4., 29.], [-17., 13., 12.]],
    ],
    // One summit. Seen from the south, two ridges run down from it to the front and one behind.
    &[
        &[
            [-35., 4., 9.],
            [-22., -4., 21.],
            [-11., -7., 33.],
            [-1., -10., 48.],
            [9., -8., 31.],
            [21., -1., 22.],
            [35., 4., 8.],
        ],
        &[
            [-1., -10., 41.],
            [-6., 4., 28.],
            [-13., 15., 17.],
            [-17., 27., 7.],
        ],
        &[
            [-1., -10., 39.],
            [7., 5., 24.],
            [12., 17., 15.],
            [20., 27., 6.],
        ],
        &[[-1., -10., 38.], [4., -25., 16.]],
    ],
];

/// The crests of one. Any two side by side have different forms.
pub(super) fn crests(tile: usize, [x, y]: [f32; 2], look: u8) -> Vec<Crest> {
    let look = &LOOKS[usize::from(look)];
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let (col, row) = geom::tile_at(x, y);
    let form = FORMS[(col + 2 * row).rem_euclid(4) as usize];
    // Its mirror image is another mountain.
    let hand = if luck(700) < 0.5 { 1. } else { -1. };
    // Its long side stays about across the unturned view, where its outline shows best and hides least behind it.
    let (sin, cos) = (0.8 * (luck(701) - 0.5)).sin_cos();
    let [low, high] = look.tall;
    let tall = low + (high - low) * luck(702);
    let put = |salt: i64, [across, down, high]: [f32; 3]| {
        let a = hand * look.wide * (across + 5. * (luck(salt) - 0.5));
        let b = look.wide * (down + 5. * (luck(salt + 1) - 0.5));
        [x + a * cos - b * sin, y + b * cos + a * sin, high * tall]
    };
    let mut crests = Vec::with_capacity(24);
    for (i, line) in form.iter().enumerate() {
        let points: Vec<_> = (line.iter().enumerate())
            .map(|(k, &at)| put(710 + 20 * i as i64 + 2 * k as i64, at))
            .collect();
        crests.extend(points.windows(2).map(|ends| Crest {
            from: ends[0],
            to: ends[1],
            fall: look.fall[0],
            lean: [0.; 2],
        }));
    }
    // Low foothills run out into the grass on every side.
    let first = TAU * luck(800);
    for k in 0..6 {
        let luck = move |i: i64| luck(801 + 8 * k + i);
        let turn = first + (k as f32 + 0.6 * (luck(0) - 0.5)) * TAU / 6.;
        let from = [
            x + 21. * turn.cos(),
            y + 17. * turn.sin(),
            13. + 5. * luck(1),
        ];
        let hill = spur(from, turn, 24. + 9. * luck(2), [0.55, 0.], |i| luck(3 + i));
        crests.extend(hill.map(|c| Crest {
            fall: look.fall[1],
            ..c
        }));
    }
    crests
}

impl Mountain {
    /// The ground at a place on this tile, by the lone mountains here alone.
    pub fn lone_at(&self, at: [f32; 2]) -> Rise {
        let bank = nearest(&self.rivers, at) - 2.;
        if bank <= 0. {
            return Rise::default();
        }
        let (wide, fine) = (swells(at, 13., [742, 744]), swells(at, 5., [743, 745]));
        let bent = [0, 1].map(|k| at[k] + 2.6 * wide[k] + 0.9 * fine[k]);
        let mut lie = [0.; 4];
        // Of two beside this hex the one that stands higher here gives the look.
        let mut most = (0., &LOOKS[0]);
        for Set {
            middle,
            look,
            crests,
            ..
        } in &self.crests
        {
            let far = length(at[0] - middle[0], at[1] - middle[1]);
            let left = 1. - smooth(FOOT, far + 5. * wide[0]);
            if left <= 0. {
                continue;
            }
            let mut own = [-SOFT[1], 0., 0., 0.];
            own = (crests.iter()).fold(own, |lie, c| c.over(lie, bent, 0., SOFT));
            // Where nothing is left of it, it lies so far under the plain that it doesn't lift that. Else a step
            // would show along the sides of the last hex that knows of it.
            let sunk = own[0] * left - MELT * (1. - left);
            if sunk > most.0 {
                most = (sunk, &LOOKS[usize::from(*look)]);
            }
            lie = joined(lie, [sunk, own[1] * left, own[2] * left, own[3]], MELT);
        }
        let look = most.1;
        // Gullies follow the slope as it is without them.
        let (bare, slope) = (lie[0], length(lie[1], lie[2]));
        if bare <= 0. {
            return Rise::default();
        }
        let full = smooth([3., 14.], bare) * smooth([0.5, 5.], lie[3]);
        let mut carved = 0.;
        for (k, [size, deep]) in look.gullies.into_iter().enumerate() {
            let steep = length(lie[1], lie[2]).max(0.001);
            let way = [lie[1] / steep, lie[2] / steep];
            let [rib, change] = stripes(at, way, size, 750 + k as i32);
            // Some faces are smooth and some are cut deep.
            let deep = deep * full * (slope / 1.1).min(1.2) * (1. + 0.8 * wide[k]);
            // A rib is sharper than the gully beside it is.
            carved += deep * (0.5 + 0.5 * rib - (0.5 - 0.5 * rib).max(0.).sqrt());
            // The runnels turn down into the gully.
            let across = deep * change * TAU / size;
            lie[1] -= across * way[1];
            lie[2] += across * way[0];
        }
        let [out, thick] = look.beds;
        let beds = if out > 0. {
            let tipped = bare + carved + 0.12 * at[0] + 3. * wide[1];
            out * smooth([8., 16.], bare) * (TAU * tipped / thick).sin()
        } else {
            0.
        };
        let high = (bare + carved + beds).clamp(0., bank * (0.9 + 0.01 * bank * bank));
        let ragged = 0.6 * swells(at, 5., [746])[0] + 0.4 * swells(at, 1.8, [747])[0];
        let patch = swells(at, 15., [749])[0];
        // Grass climbs its foot and the gullies.
        let stone = high + 7. * (slope - 0.9) + 3. * ragged + 5. * patch + 0.8 * carved;
        // Snow lies in the gullies, and steep rock sheds it.
        let cold = bare + 4. * ragged - 0.5 * carved - 6. * (slope - 1.3);
        Rise {
            high,
            // Turf keeps a bank along a river.
            rock: smooth(look.stone, stone) * smooth([7., 12.], bank + 3. * ragged),
            snow: ((cold - SNOW) / 30.).clamp(0., 1.),
            near: 0.,
        }
    }

    /// Whether a mountain here stands on the hex whose middle is at a place.
    pub fn stands_at(&self, [x, y]: [f32; 2]) -> bool {
        let near = |s: &Set| length(s.middle[0] - x, s.middle[1] - y) < 1.;
        self.crests.iter().any(near)
    }
}

#[cfg(test)]
mod tests {
    use super::FORMS;

    /// With a second top at its other end it looked like a block with a level crest.
    #[test]
    fn the_fourth_form_has_one_summit() {
        let (ridge, branches) = FORMS[3].split_first().unwrap();
        let high = |p: &[f32; 3]| p[2];
        let top = (1..ridge.len() - 1)
            .max_by(|&a, &b| high(&ridge[a]).total_cmp(&high(&ridge[b])))
            .unwrap();
        assert!(ridge[..=top].is_sorted_by(|a, b| high(a) < high(b)));
        assert!(ridge[top..].is_sorted_by(|a, b| high(a) > high(b)));
        for branch in branches {
            assert_eq!(branch[0][..2], ridge[top][..2], "leaves from the summit");
            assert!(high(&branch[0]) < high(&ridge[top]));
            assert!(branch.is_sorted_by(|a, b| high(a) > high(b)));
        }
    }
}
