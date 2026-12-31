//! Mountains, as heights of the board's own ground. Each has a crooked crest with a summit on it, and spurs that run down
//! from the crest. One crest joins two mountains side by side, so that together they make a range. Gullies follow the
//! slopes, and the foot runs out a little way into the land beside, never to where a piece stands. A mountain ends short
//! of every river. Land the seat does not know counts as flat, so no slope tells of a mountain nobody has seen.
use crate::{
    geom::HEX_SIZE,
    noise::{center_x, center_y, hash3, neighbor_index, rnd},
};
use std::f32::consts::{FRAC_PI_3, TAU};

/// The ground here above flat land in map units, how much of its paint is bare rock, and how far up into
/// the snow it reaches, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rise {
    pub high: f32,
    pub rock: f32,
    pub snow: f32,
}

/// A straight stretch of a crest or a spur, falling away on both sides.
struct Crest {
    from: [f32; 3],
    to: [f32; 3],
    fall: f32,
}

/// What the mountains here give to one hex: their own, or one beside them that takes their foot.
pub struct Mountain {
    /// Each set of crests, round the place it belongs to, and how far from there it ends.
    crests: Vec<([f32; 2], f32, Vec<Crest>)>,
    /// Where mountain meets flat land, on this hex's edges and out from its corners.
    ends: Vec<Edge>,
    /// The same where a river runs between.
    rivers: Vec<Edge>,
    /// Whether this hex is one itself.
    own: bool,
}

type Edge = [[f32; 2]; 2];

/// How far a mountain's foot reaches past its edge, at the least and at the most.
const SPILL: [f32; 2] = [-5., 13.];
/// How it rises from there: gently at first, and steeper with each step up.
const FOOT: f32 = 0.08;
/// How much a slope eases with each unit from its crest, until this far off.
const EASE: f32 = 0.019;
const EASED: f32 = 34.;
/// A hex knows only the mountains beside it. So a mountain's own crests end this far from its middle, and those it shares
/// this far from the middle of the edge they cross, before the first hex that knows nothing of them.
const REACH: [f32; 2] = [60., 38.];
/// Slopes that meet run into each other over this height.
const SOFT: f32 = 2.6;
/// A gully's width and depth, then those of the runnels in it.
const GULLIES: [[f32; 2]; 2] = [[15., 2.8], [5.5, 0.7]];
/// How far apart in height the ledges of a range stand, and at the most how much of one is level.
const BEDS: [f32; 2] = [14., 0.95];
/// Under a gully's mouth in a range its stone heaps up in a fan, this high against the gully's depth, up to these heights.
const FAN: f32 = 0.7;
const FANS: [f32; 2] = [9., 18.];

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

/// The sine of so many whole turns, to a thousandth, in a fraction of the time.
fn wave(turns: f32) -> f32 {
    let t = turns - (turns + 0.5).floor();
    let s = t * (8. - 16. * t.abs());
    s * (0.775 + 0.225 * s.abs())
}

/// How long a way is. `hypot` guards against numbers far beyond the map's, and takes much longer.
fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// Ribs and gullies that run along `way`, from 1 on a rib to -1 in a gully, then how fast that changes across them.
/// Patches of even stripes, each with its own place, melt into each other, so that gullies fork and end.
fn stripes([x, y]: [f32; 2], way: [f32; 2], size: f32, salt: i32) -> [f32; 2] {
    let (x, y) = (x / size, y / size);
    let (i, j) = ((x - 0.5).floor(), (y - 0.5).floor());
    let mut sum = [0.; 2];
    for (a, b) in (-1..=2).flat_map(|b| (-1..=2).map(move |a| (a, b))) {
        let (a, b) = (i as i32 + a, j as i32 + b);
        let luck = hash3(a, b, salt);
        let (dx, dy) = (
            x - a as f32 - luck as f32,
            y - b as f32 - (luck * 4096.).fract() as f32,
        );
        let near = 1. - (dx * dx + dy * dy) / 2.25;
        if near <= 0. {
            continue;
        }
        let turn = dy * way[0] - dx * way[1];
        let (sin, cos) = (wave(turn), wave(turn + 0.25));
        let weight = near * near * near;
        sum = [sum[0] + weight * cos, sum[1] + weight * sin];
    }
    let long = length(sum[0], sum[1]).max(0.12);
    [sum[0] / long, -sum[1] / long]
}

/// How far a place lies from a line, the way there from its nearest point, at its full length, and how far along the line
/// that point is. A mountain asks this of every crest at every sample. A build for size would make it a call, at almost
/// twice the time for the whole land.
#[inline(always)]
fn from_line([a, b]: [[f32; 2]; 2], at: [f32; 2]) -> (f32, [f32; 2], f32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / (dx * dx + dy * dy);
    let t = t.clamp(0., 1.);
    let (x, y) = (at[0] - a[0] - t * dx, at[1] - a[1] - t * dy);
    (length(x, y), [x, y], t)
}

/// The same, with the way there 1 long, or shorter within 0.001 of the line.
fn off(line: [[f32; 2]; 2], at: [f32; 2]) -> (f32, [f32; 2], f32) {
    let (far, [x, y], t) = from_line(line, at);
    (far, [x / far.max(0.001), y / far.max(0.001)], t)
}

/// A height, how it changes to the east and to the south, and how far off its crest is.
type Lie = [f32; 4];

fn mix(a: Lie, b: Lie, t: f32) -> Lie {
    let at = |k: usize| a[k] + (b[k] - a[k]) * t;
    [at(0), at(1), at(2), at(3)]
}

/// The higher of two, one running into the other. With `soft` less than 0, the lower.
fn joined(a: Lie, b: Lie, soft: f32) -> Lie {
    let t = (0.5 + 0.5 * (b[0] - a[0]) / soft).clamp(0., 1.);
    let mut out = mix(a, b, t);
    out[0] += soft * t * (1. - t);
    out
}

impl Crest {
    /// The ground here, unless it lies too far under `lie` to change it.
    fn over(&self, lie: Lie, at: [f32; 2], past: f32) -> Lie {
        let ([a, b, _], [c, d, _]) = (self.from, self.to);
        let (far, [x, y], t) = from_line([[a, b], [c, d]], at);
        let eased = far.min(EASED);
        let high = self.from[2] + (self.to[2] - self.from[2]) * t;
        let high = high - self.fall * far + EASE * eased * (2. * far - eased) - past;
        if high <= lie[0] - SOFT {
            return lie;
        }
        // Most crests lie too far under, so the way is worked out only now.
        let (x, y) = (x / far.max(0.001), y / far.max(0.001));
        let steep = self.fall - 2. * EASE * eased;
        joined(lie, [high, -steep * x, -steep * y, far], SOFT)
    }

    /// The highest it can stand within a hex's reach of a place.
    fn near(&self, at: [f32; 2]) -> f32 {
        let line = [self.from, self.to].map(|p| [p[0], p[1]]);
        let least = self.fall - 2. * EASE * EASED;
        self.from[2].max(self.to[2]) - least * (off(line, at).0 - HEX_SIZE - 2.).max(0.)
    }
}

/// Where a mountain's summit stands, and how high.
fn summit(tile: usize, [x, y]: [f32; 2]) -> [f32; 3] {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let (sin, cos) = (TAU * luck(700)).sin_cos();
    let far = 6. * luck(701).sqrt();
    [x + far * cos, y + far * sin, 39. + 17. * luck(702)]
}

/// A spur from a place on a crest: down and out, with one bend and a shoulder on the way.
fn spur(from: [f32; 3], turn: f32, long: f32, luck: impl Fn(i64) -> f32) -> [Crest; 2] {
    let step = |[x, y, _]: [f32; 3], turn: f32, long: f32, high: f32| {
        [x + long * turn.cos(), y + long * turn.sin(), high]
    };
    let bend = 0.9 * (luck(0) - 0.5);
    let knee = step(
        from,
        turn - 0.5 * bend,
        0.5 * long,
        from[2] * (0.46 + 0.16 * luck(1)),
    );
    let toe = step(
        knee,
        turn + bend,
        0.5 * long,
        from[2] * (0.1 + 0.1 * luck(2)),
    );
    let fall = 2. + 0.5 * luck(3);
    [(from, knee), (knee, toe)].map(|(from, to)| Crest { from, to, fall })
}

/// The crests of one mountain: a long one through its summit, and spurs to either side.
fn own(tile: usize, middle: [f32; 2]) -> Vec<Crest> {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let top = summit(tile, middle);
    let along = TAU * luck(710);
    let mut crests = Vec::with_capacity(14);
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
        crests.push(Crest {
            from: top,
            to: sag,
            fall,
        });
        crests.push(Crest {
            from: sag,
            to: next,
            fall,
        });
        let on = |k: i64| move |i| luck(salt + 5 + 5 * k + i);
        crests.extend(spur(next, turn + 0.5 * (luck(salt + 25) - 0.5), 19., on(0)));
        for (k, across) in [(1, 1.2), (2, -1.2)] {
            let from = if luck(salt + 26 + k) < 0.5 { top } else { sag };
            let turn = turn + across + 0.5 * (luck(salt + 30 + k) - 0.5);
            let from = [from[0], from[1], 0.9 * from[2]];
            crests.extend(spur(from, turn, 24. + 10. * luck(salt + 33 + k), on(k)));
        }
    }
    crests
}

/// What a ledge adds to a height this far up it, and how steep it makes the slope there, against the slope without it.
/// The lower part is level and the upper part a cliff.
fn ledge(level: f32, strong: f32, tall: f32) -> [f32; 2] {
    let t = ((level - 0.42) / 0.42).clamp(0., 1.);
    let steep = 6. * t * (1. - t) / 0.42 - 1.;
    [
        strong * tall * (t * t * (3. - 2. * t) - level),
        strong * steep,
    ]
}

/// The crest from one summit to the next, dipping to a pass, with a spur to either side.
fn joint(a: [f32; 3], b: [f32; 3], luck: impl Fn(i64) -> f32) -> Vec<Crest> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = length(dx, dy);
    // Some passes are deep and some are hardly a dip.
    let pass = 0.44 + 0.18 * luck(15);
    let point = |k: i64| {
        let t = k as f32 / 5.;
        let level = a[2] + (b[2] - a[2]) * t;
        if k == 0 || k == 5 {
            return [a[0] + dx * t, a[1] + dy * t, level];
        }
        let aside = 10. * (luck(k) - 0.5) / long;
        let deep = if k == 1 || k == 4 { 0.74 } else { pass };
        let deep = deep + 0.12 * (luck(10 + k) - 0.5);
        [
            a[0] + dx * t - dy * aside,
            a[1] + dy * t + dx * aside,
            level * deep,
        ]
    };
    let points: [_; 6] = std::array::from_fn(|k| point(k as i64));
    let fall = 2. + 0.4 * luck(20);
    let crest = |k: usize| Crest {
        from: points[k],
        to: points[k + 1],
        fall,
    };
    let mut crests: Vec<_> = (0..5).map(crest).collect();
    let first = if luck(21) < 0.5 { [2, 3] } else { [3, 2] };
    for (k, at) in first.into_iter().enumerate() {
        let side = if k == 0 { 1. } else { -1. };
        let turn = dy.atan2(dx) + side * (1.3 + 0.5 * luck(22 + k as i64));
        let long = 22. + 9. * luck(24 + k as i64);
        crests.extend(spur(points[at], turn, long, |i| {
            luck(30 + 10 * k as i64 + i)
        }));
    }
    crests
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
        let middle = |i: usize| [center_x(i, w) as f32, center_y(i, w) as f32];
        let here = Some(tile).filter(|&i| mountain(i));
        let near: [Option<usize>; 6] =
            std::array::from_fn(|e| neighbor_index(tile, e, w, h).filter(|&j| mountain(j)));
        // One order from wherever they are seen: slopes run into each other in turn.
        let mut all: Vec<usize> = near.into_iter().chain([here]).flatten().collect();
        all.sort_unstable();
        if all.is_empty() {
            return None;
        }
        let [x, y] = middle(tile);
        let corner = |e: usize, far: f32| {
            let a = (e as f32 - 0.5) * FRAC_PI_3;
            [x + far * HEX_SIZE * a.cos(), y + far * HEX_SIZE * a.sin()]
        };
        let (mut ends, mut rivers, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
        // The edge `e` of `a`, with `b` across it.
        let mut meet = |a: Option<usize>, b: Option<usize>, e: usize, edge: Edge| {
            let wet = |i: Option<usize>, e: usize| i.is_some_and(|i| river(i) >> (e % 6) & 1 == 1);
            if wet(a, e) || wet(b, e + 3) {
                rivers.push(edge);
            } else if let (Some(a), Some(b)) = (a, b) {
                pairs.push([a.min(b), a.max(b)]);
            } else if a.is_some() || b.is_some() {
                ends.push(edge);
            }
        };
        for e in 0..6 {
            meet(here, near[e], e, [corner(e, 1.), corner(e + 1, 1.)]);
            // The edge between two neighbours in turn ends at the corner they share with this tile.
            let out = [corner(e + 1, 2.), corner(e + 1, 1.)];
            meet(near[e], near[(e + 1) % 6], e + 2, out);
        }
        pairs.sort_unstable();
        let mut crests: Vec<_> = (all.iter())
            .map(|&i| (middle(i), REACH[0], own(i, middle(i))))
            .collect();
        for [a, b] in pairs {
            let luck = |salt: i64| rnd(a as i64, b as i64, 1000 + salt) as f32;
            let (p, q) = (middle(a), middle(b));
            let edge = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            crests.push((edge, REACH[1], joint(summit(a, p), summit(b, q), luck)));
        }
        for (_, _, set) in &mut crests {
            set.retain(|c| c.near([x, y]) > -SOFT);
        }
        Some(Self {
            crests,
            ends,
            rivers,
            own: here.is_some(),
        })
    }

    /// The ground at a place on this tile.
    pub fn at(&self, at: [f32; 2]) -> Rise {
        // Two hexes side by side see the same edges within a hex's side of the one they share, and maybe others beyond.
        let nearest = |edges: &[Edge]| {
            let all = edges.iter().map(|&e| from_line(e, at).0);
            all.fold(HEX_SIZE, f32::min)
        };
        // How far inside the foot of the mountain this is. It reaches out in tongues.
        let far = nearest(&self.ends);
        let side = if self.own { 1. } else { -1. };
        if side * far + SPILL[1] <= 0. {
            return Rise::default();
        }
        let tongue = 0.5 + 0.5 * (0.95 * swell(at, 25., 740) + 0.45 * swell(at, 9., 741));
        let inside = side * far + SPILL[0] + (SPILL[1] - SPILL[0]) * tongue.clamp(0., 1.);
        let bank = nearest(&self.rivers) - 2.;
        if inside <= 0. || bank <= 0. {
            return Rise::default();
        }
        // The way in from there. Edges about as near pull it their own ways, so that it nowhere turns at once.
        let mut way = [0.; 2];
        let mut all = 0.001;
        for &edge in &self.ends {
            let (d, [x, y], _) = off(edge, at);
            let pull =
                (1. - (d - far) / (0.4 * far + 0.001)).max(0.) * (1. - smooth([26., HEX_SIZE], d));
            // On the edge itself there is no way in, and what is left of one is chance.
            let sure = pull * d.min(1.);
            way = [way[0] + sure * x, way[1] + sure * y];
            all += pull;
        }
        let way = way.map(|v| side * v / all);
        // A little unevenness, so that no crest is ruled with a straightedge.
        let bent = [
            at[0] + 2.2 * swell(at, 13., 742) + 0.8 * swell(at, 5., 743),
            at[1] + 2.2 * swell(at, 13., 744) + 0.8 * swell(at, 5., 745),
        ];
        let mut rock = [-SOFT, 0., 0., 0.];
        // How near this is to a crest between two mountains.
        let mut range = 0f32;
        for &([x, y], reach, ref set) in &self.crests {
            let far = length(at[0] - x, at[1] - y);
            if reach == REACH[1] {
                range = range.max(smooth([reach, 16.], far));
            }
            let past = (far - reach).max(0.);
            let past = 0.6 * past * past;
            if past < 60. {
                rock = set.iter().fold(rock, |lie, c| c.over(lie, bent, past));
            }
        }
        let steep = 2. * FOOT * inside;
        let foot = [
            FOOT * inside * inside,
            steep * way[0],
            steep * way[1],
            inside,
        ];
        // Valley floors climb toward the crest. With the low passes that keeps in sight a line that runs between two
        // mountains.
        let floor = [0.32 * inside, 0.32 * way[0], 0.32 * way[1], 0.];
        let mut lie = joined(joined(rock, floor, 5.), foot, -4.);
        // Hard beds of rock stand out as ledges with a cliff under each, here strong and there worn away. In a range they
        // wander, and one bed runs on from slope to slope. A lone peak has none.
        let bare = lie[0];
        let face = smooth([9., 16.], bare)
            * smooth([3., 9.], lie[3])
            * smooth([0.6, 1.1], length(lie[1], lie[2]));
        let mut ledges = [0.; 2];
        let mut strong = 0.;
        if face * range > 0. {
            strong = BEDS[1] * range * face * smooth([-0.3, 0.2], swell(at, 27., 762));
            let wander = 9. * swell(at, 55., 760) + 1.8 * swell(at, 12., 761);
            let bed = (bare + 0.2 * at[0] - 0.13 * at[1] + wander) / BEDS[0];
            ledges = ledge(bed - bed.floor(), strong, BEDS[0]);
        }
        lie[0] += ledges[0];
        let stand = (1. + ledges[1]).max(0.05);
        // Gullies follow the slope as it is without them.
        let slope = length(lie[1], lie[2]);
        let mut carved = 0.;
        let fan = smooth(FANS, lie[0]);
        let full = smooth([0.5, 9.], lie[0]) * smooth([0.5, 6.], lie[3]);
        for (k, [size, deep]) in GULLIES.into_iter().enumerate() {
            let [_, x, y, _] = lie;
            let steep = length(x, y).max(0.001);
            let way = [x / steep, y / steep];
            let [rib, change] = stripes(at, way, size, 750 + k as i32);
            // Some faces are smooth and some are cut deep.
            let cut = 1. + 0.9 * swell(at, 26., 770 + k as i64);
            let deep = deep * cut * (1. - 0.45 * strong) * full * (slope / 1.1).min(1.2);
            let deep = deep
                * if k == 0 {
                    fan - FAN * range * (1. - fan)
                } else {
                    fan
                };
            carved += deep * rib;
            // The runnels turn down into the gully.
            let across = deep * change * TAU / size;
            lie[1] -= across * way[1];
            lie[2] += across * way[0];
        }
        lie[1] *= stand;
        lie[2] *= stand;
        let high = (lie[0] + carved).clamp(0., bank * (0.9 + 0.01 * bank * bank));
        let steep = length(lie[1], lie[2]);
        let ragged = 0.6 * swell(at, 5., 746) + 0.4 * swell(at, 1.8, 747);
        Rise {
            high,
            // Grass climbs the gentle foot, but no gully: it would show as holes in the stone.
            rock: smooth(
                [4., 15.],
                high + 5. * (steep - 0.8) + 3. * ragged + 4. * swell(at, 15., 749),
            ),
            // Snow lies in the gullies, and steep rock sheds it. A ledge gathers none of its own. The paint begins it at
            // one height in cold country and at another elsewhere (`snow` in ground.wgsl).
            snow: ((bare + 4. * (ragged + swell(at, 60., 748))
                - 0.5 * carved
                - 6. * (slope - 1.3)
                - 26.)
                / 30.)
                .clamp(0., 1.),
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
            let all: Vec<_> = (0..81)
                .map(|i| Mountain::new(i, SIZE, &mountain, &river))
                .collect();
            let high = |i: usize, at| all[i].as_ref().map_or(0., |m| m.at(at).high);
            for i in 0..81 {
                for e in 0..6 {
                    let Some(near) = neighbor_index(i, e, 9, 9) else {
                        continue;
                    };
                    let bit = |i: usize, e: usize| mountain(i) && river(i) >> (e % 6) & 1 == 1;
                    let wet = bit(i, e) || bit(near, e + 3);
                    for at in edge(i, e) {
                        let (here, there) = (high(i, at), high(near, at));
                        assert!((here - there).abs() < 0.005, "{i} {e}: {here} {there}");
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
        assert!(Mountain::new(HERE, SIZE, &|_| false, &dry).is_none());
        // Every side but the shared one comes down to its foot.
        for e in [3, 4, 5] {
            assert!(edge(HERE, e).all(|at| own.at(at).high < 14.));
        }
        assert!(edge(HERE, 1).any(|at| own.at(at).high > 18.));
    }

    #[test]
    fn a_mountains_foot_stays_low_and_clear_of_where_its_neighbours_pieces_stand() {
        for i in (0..81).filter(|i| (1..8).contains(&(i % 9)) && (9..72).contains(i)) {
            for e in 0..6 {
                // Mountains all round but for this one hex.
                let flat = next(i, e);
                let beside = Mountain::new(flat, SIZE, &|j| j != flat, &dry).unwrap();
                let [x, y] = middle(flat);
                for (dx, dy) in (-31..=31).flat_map(|a| (-31..=31).map(move |b| (a, b))) {
                    let (dx, dy) = (dx as f32, dy as f32);
                    let far = dx.abs().max(0.5 * dx.abs() + 0.866 * dy.abs());
                    if far < 31. {
                        let rise = beside.at([x + dx, y + dy]);
                        assert!(rise.high < 15. && rise.snow == 0., "{rise:?} at {dx} {dy}");
                        assert!(far > 31.177 - SPILL[1] || rise == Rise::default());
                    }
                }
            }
        }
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
