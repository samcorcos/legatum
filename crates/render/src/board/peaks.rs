//! Mountains, as heights of the board's own ground. Each is cut in flat planes, like the painted ones: a great peak,
//! lesser ones leaning on it, and shoulders. One ridge joins two mountains side by side and makes a range. A mountain
//! ends short of every edge it does not share with another, and of every river. Land the seat does not know counts
//! as flat, so no slope tells of a mountain nobody has seen.
use crate::{
    geom::HEX_SIZE,
    noise::{center_x, center_y, neighbor_index, rnd},
};
use std::f32::consts::{FRAC_PI_3, TAU};

/// The ground here above flat land in map units, and how much of its paint is bare rock and snow, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rise {
    pub high: f32,
    pub rock: f32,
    pub snow: f32,
}

/// A pyramid. Its ridges and gullies run down from the top, with one flat plane from each to the next.
struct Peak {
    top: [f32; 3],
    /// The least it falls in a unit, whichever way.
    least: f32,
    /// Where a plane starts, its fall to the east and to the south, and how much higher its snow begins.
    planes: Vec<([f32; 2], [f32; 2], f32)>,
}

/// The joined crest from the middle of one mountain to the middle of the next.
struct Ridge {
    from: [f32; 2],
    along: [f32; 2],
    long: f32,
    /// At even steps along it: how high, and how far it steps aside.
    crest: [[f32; 2]; 7],
    /// Down either side, ribs and gullies in turn: how far along each is, and its fall.
    falls: [[[f32; 2]; 7]; 2],
}

/// One mountain tile, with what its neighbours lend it.
pub struct Mountain {
    peaks: Vec<Peak>,
    ridges: Vec<Ridge>,
    /// The edges where mountains end, of this tile and out from its corners.
    ends: Vec<[[f32; 2]; 2]>,
}

/// In hexes from the middle: east, south, height, falls down its ridges and gullies, turn.
type Cut = (f32, f32, f32, &'static [f32], f32);
/// One great peak, twins, a broad massif and a steep horn. One peak always leads.
const SHAPES: [&[Cut]; 4] = [
    &[
        (0.05, -0.12, 1.46, &[1.62, 2.0, 1.55, 2.1, 1.7, 1.95], 0.35),
        (-0.35, 0.08, 0.78, &[1.35, 1.75, 1.45, 1.8, 1.4], 1.1),
        (0.4, 0., 0.6, &[1.2, 1.6, 1.25, 1.7, 1.3], 2.2),
        (-0.18, -0.42, 0.52, &[1.2, 1.6, 1.3, 1.55], 0.1),
        (0.1, 0.42, 0.36, &[0.95, 1.3, 1.05, 1.35], 0.9),
    ],
    &[
        (-0.26, -0.12, 1.1, &[1.6, 2.0, 1.5, 1.9, 1.55], 0.8),
        (0.27, -0.04, 1.42, &[1.7, 2.1, 1.6, 2.15, 1.65, 1.95], 2.4),
        (-0.04, 0.38, 0.44, &[1.0, 1.4, 1.1, 1.45], 0.3),
        (-0.54, 0.24, 0.32, &[0.95, 1.3, 1.05, 1.3], 1.9),
        (0.06, -0.48, 0.42, &[1.15, 1.5, 1.2, 1.5], 1.0),
    ],
    &[
        (-0.06, -0.14, 1.2, &[1.25, 1.7, 1.35, 1.75, 1.3, 1.6], 1.3),
        (0.26, 0., 0.9, &[1.25, 1.7, 1.2, 1.75, 1.35], 0.2),
        (-0.38, 0., 0.62, &[1.15, 1.6, 1.25, 1.5], 2.0),
        (-0.06, 0.42, 0.36, &[0.95, 1.3, 1.0, 1.35], 2.7),
        (0.5, -0.32, 0.36, &[1.05, 1.4, 1.1, 1.45], 0.5),
    ],
    &[
        (-0.1, -0.08, 1.62, &[1.85, 2.2, 1.75, 2.3, 1.9, 2.15], 1.9),
        (0.28, -0.2, 0.8, &[1.4, 1.85, 1.5, 1.8, 1.4], 0.6),
        (-0.42, 0.24, 0.48, &[1.1, 1.5, 1.2, 1.55], 0.2),
        (0.36, 0.32, 0.38, &[1.0, 1.35, 1.05, 1.4], 2.9),
        (-0.46, -0.36, 0.36, &[1.05, 1.4, 1.1, 1.45], 2.3),
    ],
];
/// Broad ones round the foot; many small ones looked like teeth.
const SHOULDERS: i64 = 7;
/// How far from an edge a mountain's foot starts to rise, and the steepest it does so.
const FOOT: f32 = 2.;
const SCREE: f32 = 1.7;
/// How much deeper than the ground about it a gully keeps its grass.
const GULLY: f32 = 5.;
/// The high ground a range stands on, and how far from the edges it is reached.
const PLINTH: f32 = 7.;
const INNER: [f32; 2] = [6., 22.];

fn smooth([a, b]: [f32; 2], v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Soft noise from -1 to 1, one swell every `size` units.
fn swell([x, y]: [f32; 2], size: f32, salt: i64) -> f32 {
    let (x, y) = (x / size, y / size);
    let (i, j) = (x.floor(), y.floor());
    let at = |a: i64, b: i64| 2. * rnd(i as i64 + a, j as i64 + b, salt) as f32 - 1.;
    let (u, v) = (smooth([0., 1.], x - i), smooth([0., 1.], y - j));
    let row = |b| at(0, b) * (1. - u) + at(1, b) * u;
    row(0) * (1. - v) + row(1) * v
}

impl Peak {
    /// `luck` shifts each ridge and gully a little from its even place.
    fn new(top: [f32; 3], falls: &[f32], turn: f32, luck: impl Fn(i64) -> f32) -> Self {
        let n = falls.len();
        let way = |k: usize| {
            let a = turn + TAU * (k as f32 + 0.4 * (luck(k as i64) - 0.5)) / n as f32;
            [a.cos(), a.sin()]
        };
        let ways: Vec<_> = (0..n).map(way).collect();
        let plane = |k: usize| {
            let (a, b) = (ways[k], ways[(k + 1) % n]);
            let (p, q) = (falls[k], falls[(k + 1) % n]);
            let d = a[0] * b[1] - a[1] * b[0];
            let bare = 16. * (luck(k as i64 + 20) - 0.5);
            (
                a,
                [(p * b[1] - q * a[1]) / d, (q * a[0] - p * b[0]) / d],
                bare,
            )
        };
        Self {
            top,
            least: falls.iter().copied().fold(f32::MAX, f32::min),
            planes: (0..n).map(plane).collect(),
        }
    }

    /// Its height here if above `floor`, and the snow of that plane.
    fn above(&self, at: [f32; 2], floor: f32) -> Option<[f32; 2]> {
        let d = [at[0] - self.top[0], at[1] - self.top[1]];
        let room = (self.top[2] - floor) / self.least;
        if room <= 0. || d[0] * d[0] + d[1] * d[1] >= room * room {
            return None;
        }
        let n = self.planes.len();
        let past = |k: usize| {
            let [x, y] = self.planes[k % n].0;
            x * d[1] - y * d[0] >= 0.
        };
        let k = (0..n).find(|&k| past(k) && !past(k + 1)).unwrap_or(0);
        let (_, [x, y], bare) = self.planes[k];
        let high = self.top[2] - x * d[0] - y * d[1];
        (high > floor).then_some([high, bare])
    }
}

impl Ridge {
    fn new(from: [f32; 2], to: [f32; 2], luck: impl Fn(i64) -> f32) -> Self {
        let span = [to[0] - from[0], to[1] - from[1]];
        let long = span[0].hypot(span[1]);
        let within = |k, [a, b]: [f32; 2]| a + (b - a) * luck(k);
        let sag = within(0, [0.46, 0.62]);
        let high = [
            0.95,
            0.86 * within(1, [0.85, 1.05]),
            sag + 0.1,
            sag,
            sag + within(2, [0.08, 0.16]),
            0.8 * within(3, [0.85, 1.05]),
            0.95,
        ];
        let inside = |k: usize| k > 0 && k < 6;
        let aside = |k: usize| {
            if inside(k) {
                within(4 + k as i64, [-0.09, 0.09])
            } else {
                0.
            }
        };
        let fall = |side: usize, k: usize| {
            let salt = (20 + 20 * side + 2 * k) as i64;
            let shift = if inside(k) {
                within(salt, [-0.045, 0.045])
            } else {
                0.
            };
            let steep = if k % 2 == side {
                [0.92, 1.1]
            } else {
                [1.6, 2.1]
            };
            [k as f32 / 6. + shift, within(salt + 1, steep)]
        };
        Self {
            from,
            along: span.map(|v| v / long),
            long,
            crest: std::array::from_fn(|k| [high[k], aside(k)].map(|v| v * HEX_SIZE)),
            falls: [0, 1].map(|side| std::array::from_fn(|k| fall(side, k))),
        }
    }

    /// Its height here; under the ground away from it.
    fn above(&self, at: [f32; 2]) -> f32 {
        let d = [at[0] - self.from[0], at[1] - self.from[1]];
        let [x, y] = self.along;
        let on = (d[0] * x + d[1] * y) / self.long;
        let t = on.clamp(0., 1.);
        let k = ((t * 6.) as usize).min(5);
        let (a, b, part) = (self.crest[k], self.crest[k + 1], t * 6. - k as f32);
        let [high, aside] = [0, 1].map(|i| a[i] + part * (b[i] - a[i]));
        let off = d[1] * x - d[0] * y - aside;
        let falls = &self.falls[usize::from(off > 0.)];
        let k = (1..6).find(|&k| t < falls[k][0]).unwrap_or(6);
        let ([p, a], [q, b]) = (falls[k - 1], falls[k]);
        let fall = a + (b - a) * (t - p) / (q - p);
        // Past its ends it drops away under the mountains there.
        high - fall * off.abs() - 1.5 * self.long * (on - t).abs()
    }
}

fn highest(peaks: &[Peak], at: [f32; 2]) -> [f32; 2] {
    peaks
        .iter()
        .fold([0.; 2], |h, p| p.above(at, h[0]).unwrap_or(h))
}

/// The peaks of one tile. Each tile picks a shape, and turns and stretches it its own way.
fn own(tile: usize, [x, y]: [f32; 2]) -> Vec<Peak> {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let (sin, cos) = (luck(700) * TAU).sin_cos();
    let mirror = if luck(701) < 0.5 { -1. } else { 1. };
    let tall = HEX_SIZE * (0.88 + 0.14 * luck(702));
    let shape = SHAPES[(luck(703) * 4.) as usize % 4];
    let mut peaks = Vec::with_capacity(shape.len() + SHOULDERS as usize);
    for (k, (east, south, high, falls, turn)) in shape.iter().copied().enumerate() {
        let k = 710 + 10 * k as i64;
        let (e, s) = (mirror * east * HEX_SIZE, south * HEX_SIZE);
        let high = tall * high * (0.95 + 0.1 * luck(k));
        let top = [x + cos * e - sin * s, y + sin * e + cos * s, high];
        peaks.push(Peak::new(top, falls, turn + luck(700) * TAU, |i| {
            luck(k + 1 + i)
        }));
    }
    for k in 0..SHOULDERS {
        let salt = 800 + 10 * k;
        let turn = TAU * (k as f32 + 0.5 * (luck(salt) - 0.5)) / SHOULDERS as f32;
        let reach = HEX_SIZE * (0.26 + 0.28 * luck(salt + 1));
        let at = [x + reach * turn.cos(), y + reach * turn.sin()];
        let [high, _] = highest(&peaks, at);
        if high > 0.12 * HEX_SIZE {
            let falls: [f32; 5] = std::array::from_fn(|i| 1.05 + 0.7 * luck(salt + 2 + i as i64));
            let top = [
                at[0],
                at[1],
                high + HEX_SIZE * (0.05 + 0.05 * luck(salt + 7)),
            ];
            peaks.push(Peak::new(top, &falls, turn, |i| {
                if i < 20 { 0.5 } else { luck(salt + i - 12) }
            }));
        }
    }
    peaks
}

impl Mountain {
    /// `mountain` is asked only about this tile and its neighbours, and says no for land the seat does not know.
    /// `river` gives a mountain tile's river edges, a bit for each from the east clockwise.
    pub fn new(
        tile: usize,
        [w, h]: [i32; 2],
        mountain: &dyn Fn(usize) -> bool,
        river: &dyn Fn(usize) -> u8,
    ) -> Option<Self> {
        if !mountain(tile) {
            return None;
        }
        let middle = |i: usize| [center_x(i, w) as f32, center_y(i, w) as f32];
        let [x, y] = middle(tile);
        let near: [Option<usize>; 6] =
            std::array::from_fn(|e| neighbor_index(tile, e, w, h).filter(|&j| mountain(j)));
        let mut peaks = own(tile, [x, y]);
        for j in near.into_iter().flatten() {
            peaks.extend(own(j, middle(j)));
        }
        let wet = |i: usize, e: usize| river(i) >> (e % 6) & 1 == 1;
        let corner = |e: usize, far: f32| {
            let a = (e as f32 - 0.5) * FRAC_PI_3;
            [x + far * HEX_SIZE * a.cos(), y + far * HEX_SIZE * a.sin()]
        };
        let (mut ends, mut ridges) = (Vec::new(), Vec::new());
        // The edge `e` of `a`, with `b` across it.
        let mut meet = |a: Option<usize>, b: Option<usize>, e: usize, edge: [[f32; 2]; 2]| {
            let (Some(a), Some(b)) = (a, b) else {
                // Between two flat tiles no mountain ends.
                if a.is_some() || b.is_some() {
                    ends.push(edge);
                }
                return;
            };
            if wet(a, e) || wet(b, e + 3) {
                ends.push(edge);
                return;
            }
            let luck = |salt: i64| rnd(a.min(b) as i64, a.max(b) as i64, salt) as f32;
            ridges.push(Ridge::new(middle(a.min(b)), middle(a.max(b)), |k| {
                luck(1000 + k)
            }));
        };
        for e in 0..6 {
            meet(Some(tile), near[e], e, [corner(e, 1.), corner(e + 1, 1.)]);
            // The edge between two neighbours in turn ends at the corner they share with this tile.
            let out = [corner(e + 1, 2.), corner(e + 1, 1.)];
            meet(near[e], near[(e + 1) % 6], e + 2, out);
        }
        Some(Self {
            peaks,
            ridges,
            ends,
        })
    }

    /// The ground at a place on this tile.
    pub fn at(&self, at: [f32; 2]) -> Rise {
        let end = |[a, b]: &[[f32; 2]; 2]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0., 1.);
            (at[0] - a[0] - t * dx).hypot(at[1] - a[1] - t * dy)
        };
        let end = self.ends.iter().map(end).fold(2. * HEX_SIZE, f32::min);
        let end = end - FOOT + 1.6 * swell(at, 7., 740) + 0.4 * swell(at, 2.6, 747);
        if end <= 0. {
            return Rise::default();
        }
        // A little unevenness, so that no edge is ruled with a straightedge.
        let bent = [
            at[0] + 0.8 * swell(at, 9., 741) + 0.35 * swell(at, 4., 742),
            at[1] + 0.8 * swell(at, 9., 743) + 0.35 * swell(at, 4., 744),
        ];
        let rock = |at| {
            let [high, bare] = highest(&self.peaks, at);
            let ridge = self.ridges.iter().map(|r| r.above(at));
            [ridge.fold(high, f32::max), bare]
        };
        let [high, bare] = rock(bent);
        // Low down, grass climbs into the gullies.
        let gully = if high < 0.6 * HEX_SIZE {
            let beside = [[3.5, 0.], [0., 3.5], [-3.5, 0.], [0., -3.5]];
            let about = beside.map(|[x, y]| rock([bent[0] + x, bent[1] + y])[0]);
            (0.25 * about.iter().sum::<f32>() - high - 0.15).clamp(0., 3.6)
        } else {
            0.
        };
        let high = high.max(PLINTH * smooth(INNER, end));
        // Rounded where the rock runs out into its scree.
        let scree = SCREE * end;
        let high = 0.5 * (high + scree - (high - scree).hypot(1.5)).max(0.);
        let ragged = 0.6 * swell(at, 5., 745) + 0.4 * swell(at, 1.8, 746);
        Rise {
            high,
            rock: smooth([1., 2.4], high - GULLY * gully + 0.9 * ragged),
            snow: smooth([30., 31.2], high + 4. * ragged - bare),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [i32; 2] = [9, 9];
    const HERE: usize = 4 * 9 + 4;

    fn middle(i: usize) -> [f32; 2] {
        [center_x(i, SIZE[0]) as f32, center_y(i, SIZE[0]) as f32]
    }
    fn dry(_: usize) -> u8 {
        0
    }
    fn next(i: usize, e: usize) -> usize {
        neighbor_index(i, e, 9, 9).unwrap()
    }
    /// Points along edge `e` of a tile.
    fn edge(i: usize, e: usize) -> impl Iterator<Item = [f32; 2]> {
        let [x, y] = middle(i);
        let corner = move |e: usize| {
            let a = (e as f32 - 0.5) * FRAC_PI_3;
            [x + HEX_SIZE * a.cos(), y + HEX_SIZE * a.sin()]
        };
        (0..=60).map(move |k| {
            let (a, b, t) = (corner(e), corner(e + 1), k as f32 / 60.);
            [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
        })
    }

    #[test]
    fn neighbours_meet_at_one_height_along_every_edge() {
        for seed in 0..40 {
            // About half of the map is mountain, and some edges carry a river that only one of their tiles tells of.
            let mountain = |i: usize| rnd(i as i64, seed, 1) < 0.55;
            let river = |i: usize| {
                let wet = |e: &i64| rnd(i as i64, seed * 6 + e, 2) < 0.1;
                (0..6).filter(wet).map(|e| 1 << e).sum::<u8>()
            };
            let new = |i: usize| Mountain::new(i, SIZE, &mountain, &river);
            for i in (0..81).filter(|&i| mountain(i)) {
                let own = new(i).unwrap();
                for e in 0..6 {
                    let near = neighbor_index(i, e, 9, 9);
                    let other = near.and_then(new);
                    let bit = |i: usize, e: usize| river(i) >> (e % 6) & 1 == 1;
                    let wet = other.is_some() && (bit(i, e) || bit(near.unwrap(), e + 3));
                    for at in edge(i, e) {
                        let here = own.at(at).high;
                        let there = other.as_ref().map_or(0., |o| o.at(at).high);
                        assert!((here - there).abs() < 0.02, "{i} {e}: {here} {there}");
                        assert!(!wet || here == 0.);
                    }
                }
            }
        }
    }

    #[test]
    fn unknown_land_is_flat_land_and_only_neighbours_are_asked() {
        let near: Vec<usize> = (0..6).map(|e| next(HERE, e)).collect();
        let asked = |i: usize| {
            assert!(i == HERE || near.contains(&i), "asked about {i}");
            i == HERE || i == near[1]
        };
        let own = Mountain::new(HERE, SIZE, &asked, &dry).unwrap();
        assert!(Mountain::new(near[0], SIZE, &|_| false, &dry).is_none());
        // Every side but the shared one ends at the foot of the mountain.
        for e in [0, 2, 3, 4, 5] {
            assert!(edge(HERE, e).all(|at| own.at(at) == Rise::default()));
        }
        assert!(edge(HERE, 1).any(|at| own.at(at).high > 12.));
    }

    #[test]
    fn a_mountain_towers_but_stays_under_the_highest_ground() {
        for i in 0..81 {
            for range in [true, false] {
                let own = Mountain::new(i, SIZE, &|j| range || j == i, &dry).unwrap();
                let [x, y] = middle(i);
                let mut top = 0f32;
                for (a, b) in (-36..=36).flat_map(|a| (-31..=31).map(move |b| (a, b))) {
                    let (dx, dy) = (b as f32, a as f32);
                    if dx.abs() * 0.5 + dy.abs() * 0.866 > 31. {
                        continue;
                    }
                    let r = own.at([x + dx, y + dy]);
                    assert!((0. ..=1.).contains(&r.rock) && (0. ..=1.).contains(&r.snow));
                    top = top.max(r.high);
                }
                let under = crate::view::HIGHEST;
                assert!((30. ..under).contains(&top), "{i}: {top}");
            }
        }
    }
}
