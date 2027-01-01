//! Mountains, as heights of the board's own ground. Each has a crooked crest with a summit on it, and a few ribs that run down
//! from there with plain faces between them. One crest joins two mountains side by side, so that together they make a range.
//! The foot runs out a little way into the land beside, never to where a piece stands. A mountain ends short of every river.
//! Land the seat does not know counts as flat, so no slope tells of a mountain nobody has seen.
use super::{
    cliff,
    kinds::{self, Shape},
    lone,
};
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
    /// How near the edge of a mountain this is, for a Hill beside it to lean on.
    pub near: f32,
}

/// A straight stretch of a crest or a spur, falling away on both sides.
pub(super) struct Crest {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub fall: f32,
    /// The side it leans away from: that much steeper there, and that much gentler on the other.
    pub lean: [f32; 2],
}

/// One way for a mountain to be built.
struct Form {
    /// Its crest to either side of the summit, in two steps: how far each turns, how long it is, and how high it ends as
    /// a share of the summit.
    arms: [[[f32; 3]; 2]; 2],
    /// How steep its sides are, and how much it leans.
    fall: f32,
    lean: f32,
}

/// The forms, and no two mountains side by side have the same (`form`).
const FORMS: [Form; 7] = [
    // Broad, with a long crest.
    Form {
        arms: [
            [[0.1, 10., 0.84], [0.4, 11., 0.7]],
            [[-0.2, 9., 0.8], [-0.4, 11., 0.74]],
        ],
        fall: 1.9,
        lean: 0.1,
    },
    // A sharp horn.
    Form {
        arms: [
            [[0., 8., 0.64], [0.3, 10., 0.44]],
            [[0.3, 9., 0.6], [-0.4, 9., 0.36]],
        ],
        fall: 1.9,
        lean: 0.12,
    },
    // One slope long and one a cliff.
    Form {
        arms: [
            [[0.2, 10., 0.88], [0.3, 10., 0.6]],
            [[-0.1, 10., 0.8], [-0.3, 11., 0.5]],
        ],
        fall: 1.9,
        lean: 0.42,
    },
    // Two tops.
    Form {
        arms: [
            [[0., 10., 0.82], [0.2, 9., 0.92]],
            [[0.3, 8., 0.72], [-0.3, 9., 0.46]],
        ],
        fall: 1.9,
        lean: 0.15,
    },
    // A long, crooked ridge.
    Form {
        arms: [
            [[0.5, 10., 0.8], [-0.9, 13., 0.87]],
            [[0.5, 10., 0.9], [-0.9, 13., 0.66]],
        ],
        fall: 1.95,
        lean: 0.2,
    },
    // Low and stout.
    Form {
        arms: [
            [[0.3, 9., 0.8], [0.5, 9., 0.62]],
            [[0.2, 8., 0.74], [-0.3, 9., 0.5]],
        ],
        fall: 2.3,
        lean: 0.25,
    },
    // Bent like an S.
    Form {
        arms: [
            [[0.4, 11., 0.72], [0.4, 14., 0.5]],
            [[0.4, 9., 0.8], [0.5, 14., 0.58]],
        ],
        fall: 2.,
        lean: 0.1,
    },
];

/// What the mountains here give to one hex: their own, or one beside them that takes their foot.
pub struct Mountain {
    /// Each set of crests, round the place it belongs to, and how far from there it ends.
    pub(super) crests: Vec<Set>,
    /// Where mountain meets flat land, on this hex's edges and out from its corners.
    pub(super) ends: Vec<Edge>,
    /// The same where a river runs between.
    pub(super) rivers: Vec<Edge>,
    /// Corners where two mountains side by side meet open land. Their foot fills the notch between them.
    notches: Vec<[f32; 2]>,
    /// The edges of this open hex that run from one mountain to another. Low foothills join the two along them.
    links: Vec<Edge>,
    /// If this hex is a Hill, its edges to mountains and its other edges.
    joins: Vec<Edge>,
    sides: Vec<Edge>,
    /// Where the one crest that joins this mountain to others crosses its edge: the range ends here.
    end: Option<[f32; 2]>,
    /// The summits here. Ribs fan out from each.
    tops: Vec<[f32; 2]>,
    /// The leading ones among them. Valley floors fall away from these.
    hubs: Vec<[f32; 2]>,
    /// Whether this hex is one itself.
    pub(super) own: bool,
    middle: [f32; 2],
    /// The kind of the range. Two kinds can meet for a while (`kinds::hold`): then each mountain here with its own.
    shape: Shape,
    meet: Vec<([f32; 2], Shape)>,
}

type Edge = [[f32; 2]; 2];

pub(super) struct Set {
    pub middle: [f32; 2],
    /// Its look, if it is a lone mountain's (`LOOKS` in lone.rs).
    pub look: u8,
    reach: f32,
    pub crests: Vec<Crest>,
    /// Its highest place, how far out its crests run, and how fast at the least the slopes fall away beyond them.
    bound: [f32; 3],
}

impl Set {
    fn new((middle, look): ([f32; 2], u8), reach: f32, crests: Vec<Crest>) -> Self {
        let mut bound = [0f32, 0., f32::MAX];
        for c in &crests {
            for [x, y, high] in [c.from, c.to] {
                bound[0] = bound[0].max(high);
                bound[1] = bound[1].max(length(x - middle[0], y - middle[1]));
            }
            bound[2] = bound[2].min(c.least(EASE));
        }
        Self {
            middle,
            look,
            reach,
            crests,
            bound,
        }
    }
}

/// What the mountains with others beside them give to a hex, then what the lone ones do.
pub type Mountains = [Option<Mountain>; 2];

/// How far a mountain's foot reaches past its edge, at the least and at the most.
const SPILL: [f32; 2] = [-5., 11.];
/// How steeply it rises from there, and how much steeper it gets with each step up.
const FOOT: [f32; 2] = [0.3, 0.05];
/// Further in than the first it steepens by the second.
const CLIFF: [f32; 2] = [10., 0.1];
/// Between two open hexes a low spur runs out this much further, along the edge they share.
const SPUR: f32 = 9.;
/// How high the foothills between two mountains stand that only touch the same two hexes.
const LINK: f32 = 3.5;
/// How much a slope eases with each unit from its crest, until this far off.
const EASE: f32 = 0.017;
const EASED: f32 = 34.;
/// A hex knows only the mountains beside it. So a mountain's own crests end this far from its middle, and those it shares
/// this far from the middle of the edge they cross, before the first hex that knows nothing of them.
pub(super) const REACH: [f32; 2] = [60., 38.];
/// Where two kinds of range meet, each mountain counts this far from its middle: less than to the first hex that does not know it.
const MEET: f32 = 70.;
/// Slopes that meet run into each other over this height.
const SOFT: f32 = 1.6;
/// A gully's width and depth, then those of the runnels in it.
const GULLIES: [[f32; 2]; 2] = [[14., 3.], [5.5, 1.1]];
/// How high a spur's shoulder stands at the least, as a share, and how steep its sides are.
const SPURS: [f32; 2] = [0.36, 1.9];
/// How far from a top they still fan out, short of the first hex that does not know it.
const FANS: f32 = 30.;

/// How high mountains of each rank stand.
const TOPS: [[f32; 2]; 3] = [[50., 58.], [41., 47.], [35., 40.]];
const RANKS: i64 = 2;

pub(super) fn smooth([a, b]: [f32; 2], v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Soft noise from -1 to 1, one swell every `size` units.
pub(super) fn swell(at: [f32; 2], size: f32, salt: i64) -> f32 {
    swells(at, size, [salt])[0]
}

/// The same for more salts at once, which saves most of the work.
pub(super) fn swells<const N: usize>([x, y]: [f32; 2], size: f32, salts: [i64; N]) -> [f32; N] {
    let (x, y) = (x / size, y / size);
    let (i, j) = (below(x), below(y));
    let (u, v) = (smooth([0., 1.], x - i), smooth([0., 1.], y - j));
    let (i, j) = (i as i64, j as i64);
    salts.map(|salt| {
        let at = |a: i64, b: i64| 2. * rnd(i + a, j + b, salt) as f32 - 1.;
        let row = |b| at(0, b) * (1. - u) + at(1, b) * u;
        row(0) * (1. - v) + row(1) * v
    })
}

/// `floor`, which is a call on some processors, and this is asked for most of all.
fn below(v: f32) -> f32 {
    let whole = v as i32 as f32;
    if whole > v { whole - 1. } else { whole }
}

/// The sine of so many whole turns, to a thousandth, in a fraction of the time.
fn wave(turns: f32) -> f32 {
    let t = turns - below(turns + 0.5);
    let s = t * (8. - 16. * t.abs());
    s * (0.775 + 0.225 * s.abs())
}

/// How long a way is. `hypot` guards against numbers far beyond the map's, and takes much longer.
pub(super) fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// Ribs and gullies that run along `way`, from 1 on a rib to -1 in a gully, then how fast that changes across them.
/// Patches of even stripes, each with its own place, melt into each other, so that gullies fork and end.
pub(super) fn stripes([x, y]: [f32; 2], way: [f32; 2], size: f32, salt: i32) -> [f32; 2] {
    let (x, y) = (x / size, y / size);
    let (i, j) = (below(x - 0.5), below(y - 0.5));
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

/// How far a place lies from the nearest of these edges. Two hexes side by side see the same ones within a hex's side of the one
/// they share, and maybe others beyond.
pub(super) fn nearest(edges: &[Edge], at: [f32; 2]) -> f32 {
    let all = edges.iter().map(|&e| from_line(e, at).0);
    all.fold(HEX_SIZE, f32::min)
}

/// The way from the nearest of these edges, which lies `far` off. Edges about as near pull it their own ways, so that it
/// nowhere turns at once.
pub(super) fn way_in(edges: &[Edge], at: [f32; 2], far: f32) -> [f32; 2] {
    let mut way = [0.; 2];
    let mut all = 0.001;
    for &edge in edges {
        let (d, [x, y], _) = off(edge, at);
        let pull =
            (1. - (d - far) / (0.4 * far + 0.001)).max(0.) * (1. - smooth([26., HEX_SIZE], d));
        // On the edge itself there is no way in, and what is left of one is chance.
        let sure = pull * d.min(1.);
        way = [way[0] + sure * x, way[1] + sure * y];
        all += pull;
    }
    way.map(|v| v / all)
}

/// The corner of a hex before its edge `e`, or a place out from there, as many sides from the hex's middle.
pub(super) fn corner([x, y]: [f32; 2], e: usize, far: f32) -> [f32; 2] {
    let a = (e as f32 - 0.5) * FRAC_PI_3;
    [x + far * HEX_SIZE * a.cos(), y + far * HEX_SIZE * a.sin()]
}

/// A height, how it changes to the east and to the south, and how far off its crest is.
type Lie = [f32; 4];

fn mix(a: Lie, b: Lie, t: f32) -> Lie {
    let at = |k: usize| a[k] + (b[k] - a[k]) * t;
    [at(0), at(1), at(2), at(3)]
}

/// The higher of two, one running into the other. With `soft` less than 0, the lower.
pub(super) fn joined(a: Lie, b: Lie, soft: f32) -> Lie {
    let t = (0.5 + 0.5 * (b[0] - a[0]) / soft).clamp(0., 1.);
    let mut out = mix(a, b, t);
    out[0] += soft * t * (1. - t);
    out
}

impl Crest {
    /// The ground here, unless it lies too far under `lie` to change it. Its slopes ease so much with each unit, and run into
    /// others over that height.
    #[inline(always)]
    pub(super) fn over(&self, lie: Lie, at: [f32; 2], past: f32, [ease, soft]: [f32; 2]) -> Lie {
        let ([a, b, _], [c, d, _]) = (self.from, self.to);
        let (far, [x, y], t) = from_line([[a, b], [c, d]], at);
        let eased = far.min(EASED);
        let high = self.from[2] + (self.to[2] - self.from[2]) * t;
        let lean = 1. + (self.lean[0] * x + self.lean[1] * y) / far.max(0.001);
        let high = high - lean * (self.fall * far - ease * eased * (2. * far - eased)) - past;
        if high <= lie[0] - soft {
            return lie;
        }
        // Most crests lie too far under, so the way is worked out only now.
        let (x, y) = (x / far.max(0.001), y / far.max(0.001));
        let steep = lean * (self.fall - 2. * ease * eased);
        joined(lie, [high, -steep * x, -steep * y, far], soft)
    }

    /// How fast its slopes fall away at the least.
    fn least(&self, ease: f32) -> f32 {
        let lean = 1. - length(self.lean[0], self.lean[1]);
        lean * (self.fall - 2. * ease * EASED)
    }

    /// The highest it can stand within a hex's reach of a place.
    fn near(&self, at: [f32; 2], ease: f32) -> f32 {
        let line = [self.from, self.to].map(|p| [p[0], p[1]]);
        self.from[2].max(self.to[2]) - self.least(ease) * (off(line, at).0 - HEX_SIZE - 2.).max(0.)
    }
}

/// The column and row of a hex, so that its neighbours are 1 apart along either, or along both the opposite ways.
fn place([x, y]: [f32; 2]) -> [i64; 2] {
    let row = (y / (1.5 * HEX_SIZE)).round() as i64;
    [
        (x / (HEX_SIZE * 1.732_050_8) - 0.5 * row as f32).round() as i64,
        row,
    ]
}

/// A mountain's part in its range: 0 leads, and 1 and 2 stand lower. Any three that touch have one of each. So the crests
/// between a leader and the others stay high and those between the others dip low, and the valleys run out between them.
fn rank(middle: [f32; 2]) -> usize {
    let [along, row] = place(middle);
    (along - row + RANKS).rem_euclid(3) as usize
}

/// How a mountain is built. Seven forms go round in a pattern that never sets one beside itself.
fn form(middle: [f32; 2]) -> &'static Form {
    let [along, row] = place(middle);
    &FORMS[(along + 3 * row).rem_euclid(7) as usize]
}

/// Where a mountain's summit stands, and how high. Heights build toward one part of a range and fall away from it.
fn summit(tile: usize, [x, y]: [f32; 2], shape: Shape) -> [f32; 3] {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let (sin, cos) = (TAU * luck(700)).sin_cos();
    let far = 6. * luck(701).sqrt();
    let [low, high] = TOPS[rank([x, y])];
    let top = low + (high - low) * (0.6 * luck(702) + 0.4 * (0.5 + 0.5 * swell([x, y], 120., 703)));
    // A little to the south, so that in the unturned view it hides less of the line along its northern sides.
    let south = 5.;
    [x + far * cos, y + south + far * sin, shape.tall * top]
}

/// A spur from a place on a crest: down and out, with one bend and a shoulder on the way. `knee` is how high that is at the
/// least, as a share, and `fall` how steep its sides are.
pub(super) fn spur(
    from: [f32; 3],
    turn: f32,
    long: f32,
    [knee, fall]: [f32; 2],
    luck: impl Fn(i64) -> f32,
) -> [Crest; 2] {
    let step = |[x, y, _]: [f32; 3], turn: f32, long: f32, high: f32| {
        [x + long * turn.cos(), y + long * turn.sin(), high]
    };
    let bend = 0.9 * (luck(0) - 0.5);
    let knee = step(
        from,
        turn - 0.5 * bend,
        0.5 * long,
        from[2] * (knee + 0.16 * luck(1)),
    );
    let toe = step(
        knee,
        turn + bend,
        0.5 * long,
        from[2] * (0.1 + 0.1 * luck(2)),
    );
    let fall = fall + 0.5 * luck(3);
    let lean = [0.; 2];
    [(from, knee), (knee, toe)].map(|(from, to)| Crest {
        from,
        to,
        fall,
        lean,
    })
}

/// The crests of one mountain: a long one through its summit, and a rib to either side.
fn own(tile: usize, middle: [f32; 2], shape: Shape) -> Vec<Crest> {
    let luck = |salt: i64| rnd(tile as i64, 17, salt) as f32;
    let form = form(middle);
    let top = summit(tile, middle, shape);
    // Crests in one part of the country run about the same way.
    let along = 2.6 * swell(middle, 210., 711) + 1.3 * (luck(710) - 0.5);
    let side = along + TAU / 4. * if luck(712) < 0.5 { 1. } else { -1. };
    let lean = [form.lean * side.cos(), form.lean * side.sin()];
    // Its mirror image is another mountain.
    let hand = if luck(713) < 0.5 { 1. } else { -1. };
    let mut crests = Vec::with_capacity(12);
    for (side, arm) in form.arms.iter().enumerate() {
        let salt = 720 + 40 * side as i64;
        let mut turn = along + side as f32 * TAU / 2. + 0.5 * (luck(salt) - 0.5);
        let mut from = top;
        let fall = shape.fall * 1.08 * form.fall + 0.3 * (luck(salt + 4) - 0.5);
        for (k, [bend, long, share]) in arm.iter().enumerate() {
            let luck = |i: i64| luck(salt + 1 + 2 * k as i64 + i) - 0.5;
            turn += hand * bend;
            let long = long * (1. + 0.4 * luck(0));
            let to = [
                from[0] + long * turn.cos(),
                from[1] + long * turn.sin(),
                top[2] * (0.8 * share + 0.12 * luck(1)),
            ];
            crests.push(Crest {
                from,
                to,
                fall,
                lean,
            });
            from = to;
        }
        let on = |k: i64| move |i| luck(salt + 5 + 5 * k + i);
        let end = turn + 0.5 * (luck(salt + 25) - 0.5);
        crests.extend(spur(from, end, 19., SPURS, on(0)));
        for (k, across) in [(1, 1.1), (2, -1.2)] {
            let turn = along + side as f32 * TAU / 2. + across + 0.6 * (luck(salt + 30 + k) - 0.5);
            let from = [top[0], top[1], 0.82 * top[2]];
            let long = 24. + 10. * luck(salt + 33 + k);
            crests.extend(spur(from, turn, long, SPURS, on(k)));
        }
    }
    crests
}

/// The crest from one summit to the next. It dips to a pass off its middle, with lesser tops on the way, and a spur runs down
/// from them to either side. Where it is `low` the valleys on both sides run out over it.
fn joint([a, b]: [[f32; 3]; 2], low: bool, shape: Shape, luck: impl Fn(i64) -> f32) -> Vec<Crest> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = length(dx, dy);
    // A dip, a lesser top, the pass, and a last small top under the other summit.
    let mut way = [
        (0.2, 0.64),
        (0.38, 0.77 + 0.12 * luck(15)),
        (0.61, 0.47 + 0.08 * luck(16)),
        (0.79, 0.66 + 0.1 * luck(19)),
    ];
    if low {
        way = [
            (0.22, 0.56),
            (0.36, 0.54 + 0.1 * luck(15)),
            (0.58, 0.27 + 0.06 * luck(16)),
            (0.76, 0.5 + 0.08 * luck(19)),
        ];
    }
    if luck(17) < 0.5 {
        way.reverse();
        way = way.map(|(t, high)| (1. - t, high));
    }
    let point = |k: usize| {
        let (t, high) = way[k];
        let t = t + 0.06 * (luck(k as i64) - 0.5);
        let aside = 13. * (luck(4 + k as i64) - 0.5) / long;
        [
            a[0] + dx * t - dy * aside,
            a[1] + dy * t + dx * aside,
            (a[2] + (b[2] - a[2]) * t) * high,
        ]
    };
    let points = [a, point(0), point(1), point(2), point(3), b];
    let fall = shape.fall * (2. + 0.4 * luck(20));
    let crest = |k: usize| Crest {
        from: points[k],
        to: points[k + 1],
        fall,
        lean: [0.; 2],
    };
    let mut crests: Vec<_> = (0..5).map(crest).collect();
    if low {
        return crests;
    }
    let mut tops: Vec<usize> = (1..5).collect();
    tops.sort_by(|&i, &j| points[j][2].total_cmp(&points[i][2]));
    let first = if luck(21) < 0.5 { 1. } else { -1. };
    for (k, &at) in tops[..2].iter().enumerate() {
        let k = k as i64;
        let side = if k == 0 { first } else { -first };
        let turn = dy.atan2(dx) + side * (1.2 + 0.7 * luck(22 + k));
        let long = 22. + 9. * luck(24 + k);
        let luck = |i| luck(30 + 10 * k + i);
        crests.extend(spur(points[at], turn, long, SPURS, luck));
    }
    crests
}

/// The crest from a summit down into the Hill beside it, `b` being that hex's middle.
fn descent(a: [f32; 3], b: [f32; 2], luck: impl Fn(i64) -> f32) -> Vec<Crest> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let point = |t: f32, high: f32, k: i64| {
        let aside = 0.24 * (luck(k) - 0.5);
        [a[0] + dx * t - dy * aside, a[1] + dy * t + dx * aside, high]
    };
    let points = [
        a,
        point(0.28, (0.6 + 0.12 * luck(3)) * a[2], 0),
        point(0.52, 21., 1),
        point(0.75, 12., 2),
    ];
    let crest = |ends: &[[f32; 3]]| Crest {
        from: ends[0],
        to: ends[1],
        fall: 1.35,
        lean: [0.; 2],
    };
    points.windows(2).map(crest).collect()
}

impl Mountain {
    /// `mountain` and `hill` say no for land the seat does not know. `hill` is asked only about this tile and its neighbours, and
    /// `mountain` one hex further, for whether a neighbour stands alone.
    /// `river` gives a mountain tile's river edges, a bit for each from the east clockwise, and `look` a mountain's look,
    /// which for one in a range is its kind.
    pub fn new(
        tile: usize,
        [w, h]: [i32; 2],
        mountain: &dyn Fn(usize) -> bool,
        hill: &dyn Fn(usize) -> bool,
        river: &dyn Fn(usize) -> u8,
        look: &dyn Fn(usize) -> u8,
    ) -> Mountains {
        let next = |i| (0..6).filter_map(move |e| neighbor_index(i, e, w, h));
        let grouped = |i| mountain(i) && next(i).any(mountain);
        let lone = |i| mountain(i) && !grouped(i);
        [
            Self::of(tile, [w, h], [&grouped, hill], river, look, false),
            Self::of(tile, [w, h], [&lone, &|_| false], river, look, true),
        ]
    }

    /// One of those two, from the mountains that belong to it.
    fn of(
        tile: usize,
        [w, h]: [i32; 2],
        [mountain, hill]: [&dyn Fn(usize) -> bool; 2],
        river: &dyn Fn(usize) -> u8,
        look: &dyn Fn(usize) -> u8,
        alone: bool,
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
        let corner = |e, far| corner([x, y], e, far);
        let wet = |i: Option<usize>, e: usize| i.is_some_and(|i| river(i) >> (e % 6) & 1 == 1);
        let (mut ends, mut rivers, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
        let (mut notches, mut links) = (Vec::new(), Vec::new());
        // The Hills here, and each mountain with a Hill beside it.
        let foothill = Some(tile).filter(|&i| here.is_none() && hill(i));
        let foothills: [Option<usize>; 6] = std::array::from_fn(|e| {
            neighbor_index(tile, e, w, h).filter(|&j| near[e].is_none() && hill(j))
        });
        let mut descents = Vec::new();
        let (mut joins, mut sides) = (Vec::new(), Vec::new());
        // The edge `e` of `a`, with `b` across it, and either of them if it is a Hill.
        let mut meet = |[a, b]: [Option<usize>; 2], hills: [Option<usize>; 2], e, edge: Edge| {
            if wet(a, e) || wet(b, e + 3) {
                rivers.push(edge);
            } else if let (Some(a), Some(b)) = (a, b) {
                pairs.push([a.min(b), a.max(b)]);
            } else if a.is_some() || b.is_some() {
                ends.push(edge);
                if let (Some(a), Some(b)) = (a.or(b), hills[0].or(hills[1])) {
                    descents.push([a, b]);
                }
            }
        };
        for e in 0..6 {
            let edge = [corner(e, 1.), corner(e + 1, 1.)];
            meet([here, near[e]], [foothill, foothills[e]], e, edge);
            if foothill.is_some() {
                let dry = near[e].is_some() && !wet(near[e], e + 3);
                if dry { &mut joins } else { &mut sides }.push(edge);
            }
            // The edge between two neighbours in turn ends at the corner they share with this tile.
            let out = [corner(e + 1, 2.), corner(e + 1, 1.)];
            let next = (e + 1) % 6;
            let hills = [foothills[e], foothills[next]];
            meet([near[e], near[next]], hills, e + 2, out);
        }
        for e in 0..6 {
            // The three hexes round a corner, with the edges between them.
            let (a, b) = (near[e], near[(e + 1) % 6]);
            let river = [(here, e, a), (a, e + 2, b), (here, e + 1, b)]
                .into_iter()
                .any(|(i, e, j)| wet(i, e) || wet(j, e + 3));
            if !river && [here, a, b].into_iter().flatten().count() == 2 {
                notches.push(corner(e + 1, 1.));
            }
            if here.is_none() && a.is_some() && b.is_none() && near[(e + 2) % 6].is_some() {
                links.push([corner(e + 1, 1.), corner(e + 2, 1.)]);
            }
        }
        pairs.sort_unstable();
        descents.sort_unstable();
        let mut joints = (pairs.iter()).filter(|p| p.contains(&tile));
        let end = match (joints.next(), joints.next()) {
            (Some(&[a, b]), None) => {
                let (p, q) = (middle(a), middle(b));
                Some([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.])
            }
            _ => None,
        };
        let shape = |i: usize| kinds::shape(if alone { kinds::BROWN } else { look(i) });
        let top = |i: usize| summit(i, middle(i), shape(i));
        // Only ranges fan out from their tops.
        let ranged = || all.iter().filter(|_| !alone);
        let tops: Vec<_> = ranged().map(|&i| top(i)).map(|[x, y, _]| [x, y]).collect();
        let hubs = (ranged().map(|&i| middle(i)))
            .filter(|&m| rank(m) == 0)
            .collect();
        let [ease, soft] = if alone { lone::SOFT } else { [EASE, SOFT] };
        let mut crests: Vec<_> = (all.iter())
            .map(|&i| {
                let set = match alone {
                    true => lone::crests(i, middle(i), look(i)),
                    false => own(i, middle(i), shape(i)),
                };
                ((middle(i), if alone { look(i) } else { 0 }), REACH[0], set)
            })
            .collect();
        for [a, b] in pairs {
            let luck = |salt: i64| rnd(a as i64, b as i64, 1000 + salt) as f32;
            let (p, q) = (middle(a), middle(b));
            let low = rank(p) > 0 && rank(q) > 0;
            let edge = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            crests.push((
                (edge, 0),
                REACH[1],
                joint(
                    [top(a), top(b)],
                    low,
                    Shape::between([a, b].map(|i| (shape(i), 1.)).into_iter()),
                    luck,
                ),
            ));
        }
        for [a, b] in descents {
            let luck = |salt: i64| rnd(a as i64, b as i64, 1100 + salt) as f32;
            let (p, q) = (middle(a), middle(b));
            let edge = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            crests.push(((edge, 0), REACH[1], descent(top(a), q, luck)));
        }
        let crests = (crests.into_iter())
            .map(|(of, reach, mut set)| {
                set.retain(|c| c.near([x, y], ease) > -soft);
                Set::new(of, reach, set)
            })
            .filter(|set| !set.crests.is_empty() || set.reach == REACH[1])
            .collect();
        Some(Self {
            crests,
            ends,
            rivers,
            notches,
            links,
            joins,
            sides,
            end,
            tops,
            hubs,
            own: here.is_some(),
            middle: [x, y],
            shape: shape(all[0]),
            meet: match all.iter().all(|&i| shape(i) == shape(all[0])) {
                true => vec![],
                false => all.iter().map(|&i| (middle(i), shape(i))).collect(),
            },
        })
    }

    /// If this tile is a Hill beside a mountain: how much the ridge that comes down from there adds to a place on it, and how
    /// much of the paint is stone. `now` is how high the place stands and `top` how high the Hill does, both over flat land.
    pub fn shoulder(&self, at: [f32; 2], now: f32, top: f32) -> [f32; 2] {
        let mut out = [0f32; 2];
        // Where a piece stands the Hill keeps its own shape.
        let round = smooth(
            [11., 21.],
            length(at[0] - self.middle[0], at[1] - self.middle[1]),
        );
        for (k, &join) in self.joins.iter().enumerate() {
            let (far, [x, y], _) = off(join, at);
            // On its other edges the next hex knows nothing of this.
            let others = self.joins.iter().enumerate().filter(|o| o.0 != k);
            let clear = (others.map(|o| o.1).chain(&self.sides))
                .map(|&e| from_line(e, at).0)
                .fold(HEX_SIZE, f32::min);
            // One ridge, from the middle of the edge to the Hill's own top.
            let ([ax, ay], [bx, by]) = (join[0], join[1]);
            let long = length(bx - ax, by - ay);
            let along = [(bx - ax) / long, (by - ay) / long];
            let aside = (at[0] - self.middle[0]) * along[0] + (at[1] - self.middle[1]) * along[1];
            let aside = (aside + 5. * swell(at, 13., 768)).abs();
            let share = round
                * smooth([0., 9.], clear)
                * (1. - smooth([5., 17.], aside))
                * (1. - smooth([16., 27.], far));
            if share <= 0. {
                continue;
            }
            let edge = self.at([at[0] - far * x, at[1] - far * y]);
            let high = edge.high + (top - edge.high) * smooth([0., 20.], far);
            let ragged = 6. * swell(at, 9., 767) * smooth([0., 4.], far);
            let stone = edge.rock * share * (1. - smooth([8., 13.], far + ragged));
            out = [out[0].max(share * (high - now)), out[1].max(stone)];
        }
        out
    }

    /// The kind of the range at a place on this tile.
    fn shape(&self, at: [f32; 2]) -> Shape {
        if self.meet.is_empty() {
            return self.shape;
        }
        let near = |[x, y]: [f32; 2]| (1. - length(at[0] - x, at[1] - y) / MEET).max(1e-6);
        Shape::between(self.meet.iter().map(|&(m, shape)| (shape, near(m).powi(2))))
    }

    /// The ground at a place on this tile.
    pub fn at(&self, at: [f32; 2]) -> Rise {
        // How far inside the foot of the mountain this is. It reaches out in tongues.
        let far = nearest(&self.ends, at);
        let side = if self.own { 1. } else { -1. };
        if !self.own && far >= SPILL[1] + SPUR && self.links.is_empty() {
            return Rise::default();
        }
        // Away from every hex's middle there is room for more of it. Hexes beside each other agree where that is.
        let corner = smooth(
            [27., 34.5],
            length(at[0] - self.middle[0], at[1] - self.middle[1]),
        );
        let notch = (self.notches.iter())
            .map(|p| 1. - smooth([12., 28.], length(at[0] - p[0], at[1] - p[1])))
            .fold(0., f32::max);
        // Noise takes the most time here, so it is asked only where it counts.
        let corner = if corner > 0. {
            corner * notch.max(smooth([-0.25, 0.25], swell(at, 31., 763)))
        } else {
            0.
        };
        let reach = SPILL[1] + SPUR * corner;
        let bank = nearest(&self.rivers, at) - 2.;
        // Foothills on the way to the next mountain. They end on every mountain's own edge, which does not know of them.
        let link = (self.links.iter())
            .map(|&l| 1. - smooth([1., SPILL[1]], off(l, at).0))
            .fold(0., f32::max);
        // Scattered knolls: an unbroken bank would look like a wall, and trace the edge.
        let mut link = LINK * link * smooth([0., 9.], far.min(bank));
        if link > 0. {
            link *= smooth([-0.15, 0.5], swell(at, 15., 765) + 0.3 * swell(at, 6., 766));
        }
        let foothill = Rise {
            high: link,
            rock: 0.3 * smooth([2., 4.], link),
            snow: 0.,
            near: (1. - smooth([2., SPILL[1] - 1.], far)) * smooth([0., 5.], bank),
        };
        if side * far + reach <= 0. {
            return foothill;
        }
        let tongue = 0.5 + 0.65 * swell(at, 23., 740) + 0.3 * swell(at, 10., 741);
        let edge = SPILL[0] + (reach - SPILL[0]) * tongue.clamp(0.75 * notch, 1.);
        // Further out it is lower, and no higher on the edge.
        let inside = (side * far + edge) * (SPILL[1] / edge.max(SPILL[1]));
        if inside <= 0. || bank <= 0. {
            return foothill;
        }
        let way = way_in(&self.ends, at, far).map(|v| side * v);
        // A little unevenness, so that no crest is ruled with a straightedge.
        let wide = swells(at, 19., [742, 744]);
        let fine = swells(at, 5., [743, 745]);
        let bent = [0, 1].map(|k| at[k] + 1.8 * wide[k] + 0.9 * fine[k]);
        let shape = self.shape(at);
        let mut rock = [-SOFT, 0., 0., 0.];
        // How near this is to a crest between two mountains.
        let mut range = 0f32;
        for set in &self.crests {
            let [x, y] = set.middle;
            let far = length(at[0] - x, at[1] - y);
            if set.reach == REACH[1] {
                range = range.max(smooth([set.reach, 16.], far));
            }
            let past = (far - set.reach).max(0.);
            let past = 0.6 * past * past;
            // The bend moves a place by less than 4.
            let [top, out, least] = set.bound;
            let most = top - least * (far - 4. - out).max(0.) - past;
            if past < 60. && most > rock[0] - SOFT {
                rock =
                    (set.crests.iter()).fold(rock, |lie, c| c.over(lie, bent, past, [EASE, SOFT]));
            }
        }
        let cliff = CLIFF[1];
        let deep = (inside - CLIFF[0]).max(0.);
        // The last mountain of a range falls away from the others.
        if let Some([x, y]) = self.end {
            let away = smooth([18., 50.], length(at[0] - x, at[1] - y)) * smooth([0., 5.], far);
            // As far as a low spur, about as high as the foot is on the hex's edge.
            let over = rock[0] - 11.;
            if over > 0. {
                let left = 1. - 0.45 * away;
                rock = [11. + over * left, rock[1] * left, rock[2] * left, rock[3]];
            }
        }
        // It comes down to a river, and is not cut off beside it.
        let left = 0.45 + 0.55 * smooth([0., 26.], bank);
        rock = [rock[0] * left, rock[1] * left, rock[2] * left, rock[3]];
        let steep = FOOT[0] + 2. * (FOOT[1] * inside + cliff * deep);
        let foot = [
            FOOT[0] * inside + FOOT[1] * inside * inside + cliff * deep * deep,
            steep * way[0],
            steep * way[1],
            inside,
        ];
        // Valley floors climb toward the crest. With the low passes that keeps in sight a line that runs between two
        // mountains. A lone peak has none to speak of.
        let climb = 0.16 + 0.16 * range;
        let mut rough = 0.;
        if range > 0. {
            // They run down and out from the leading summit.
            let hub = (self.hubs.iter())
                .map(|m| 1. - length(at[0] - m[0], at[1] - m[1]) / 60.)
                .fold(0., f32::max);
            rough = range * (7. * hub + 2.5 * swell(at, 15., 764) + 1.5 * swell(at, 7., 772));
        }
        let floor = [
            climb * inside + rough,
            climb * way[0],
            climb * way[1],
            inside,
        ];
        let mut lie = joined(joined(rock, floor, 2.5), foot, -4.);
        let slope = length(lie[1], lie[2]);
        let bare = lie[0];
        // Gullies follow the slope as it is without them, and fan out from the summits.
        let mut carved = 0.;
        let mut ribs = 0.;
        let full = smooth([1., 12.], bare)
            * smooth([0.5, 6.], lie[3])
            * (slope / 1.1).clamp(0.55 * range * smooth([0.05, 0.25], slope), 1.2);
        if full > 0. {
            let mut fan = [0.; 2];
            for &[x, y] in &self.tops {
                let (dx, dy) = (x - at[0], y - at[1]);
                let near = (1. - (dx * dx + dy * dy) / (FANS * FANS)).max(0.);
                let pull = 0.8 * near * near / length(dx, dy).max(4.);
                fan = [fan[0] + pull * dx, fan[1] + pull * dy];
            }
            for (k, [size, deep]) in GULLIES.into_iter().enumerate() {
                let way = [lie[1] + fan[0], lie[2] + fan[1]];
                let long = length(way[0], way[1]).max(0.001);
                let way = way.map(|v| v / long);
                let [rib, change] = stripes(at, way, size, 750 + k as i32);
                // Some faces are smooth and some are cut deep.
                // No deeper than this, or a gully is a black slit.
                let deep = shape.carve
                    * deep
                    * (full * (1. + 0.7 * swell(at, 26., 770 + k as i64))).min(1.25);
                // A rib is sharper than the gully beside it is.
                let sharp = 1. - 2. * (0.5 - 0.5 * rib).max(0.).sqrt();
                carved += deep * (0.5 * rib + 0.5 * sharp);
                ribs += deep * rib;
                // The runnels turn down into the gully.
                let across = deep * change * TAU / size;
                lie[1] -= across * way[1];
                lie[2] += across * way[0];
            }
        }
        lie[0] += carved;
        if shape.cliff > 0. {
            let out = cliff::out(at, lie[0], [lie[1], lie[2]]);
            // The summits keep their points.
            let top = (self.tops.iter())
                .map(|t| length(at[0] - t[0], at[1] - t[1]))
                .fold(99., f32::min);
            lie[0] += 6.
                * shape.cliff
                * smooth([3., 12.], top)
                * smooth([8., 16.], bare)
                * smooth([0.4, 1.], slope)
                * (out - 0.6);
        }
        let most = bank * (0.9 + 0.01 * bank * bank);
        // Where the water cuts into a mountain it leaves a wall of bare stone. Grass would be drawn out into streaks down it.
        let cut = smooth([0., 8.], lie[0] - most) * smooth([4., 8.], bank);
        let high = lie[0].clamp(0., most);
        // Noise moves the edge of the stone by 8 at the most, and that of the snow by 8 too.
        // Grass runs up the gullies at the foot, but no further: higher up it would show as holes in the stone.
        let firm = 1.5 * bare + 5. * (slope - 0.8) + 3.2 * ribs * (1. - smooth([8., 14.], bare))
            // Inside a group there is none.
            + 9. * range * smooth([14., 26.], inside);
        let cold = 5. * shape.cliff + lie[0] - 6. * (slope - 1.3) - 26.;
        let edged = (firm > -3. && firm < 17.) || bank < 20.;
        let ragged = if edged || cold > -8. {
            0.6 * swell(at, 5., 746) + 0.4 * swell(at, 1.8, 747)
        } else {
            0.
        };
        let patch = if edged { swell(at, 15., 749) } else { 0. };
        let drift = if cold > -8. { swell(at, 60., 748) } else { 0. };
        Rise {
            near: foothill.near,
            high: high.max(link),
            // Grass climbs the gentle foot, and ends at the stone in a ragged line.
            // The water bends to both sides of the edge it runs along. Stone up to the edge would show on the far bank.
            rock: smooth([0., 2.], inside)
                * smooth([5., 9.], firm + 3. * ragged + 5. * patch)
                * smooth([7., 12.], bank + 3. * ragged + 5. * patch + 4. * cut),
            // Steep rock sheds snow. The paint begins it at
            // one height in cold country and at another elsewhere (`snow` in ground.wgsl).
            snow: ((cold + 4. * (ragged + drift)) / 30.).clamp(0., 1.),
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
            // About half of the map is mountain, or so little that most stand alone. Some edges carry a river that only one of
            // their tiles tells of.
            let share = [0.55, 0.15][seed as usize % 2];
            let mountain = |i: usize| rnd(i as i64, seed, 1) < share;
            let hill = |i: usize| rnd(i as i64, seed, 1) > 0.75;
            let river = |i: usize| {
                let wet = |e: &i64| rnd(i as i64, seed * 6 + e, 2) < 0.1;
                (0..6).filter(wet).map(|e| 1 << e).sum::<u8>()
            };
            // Every third map is of one kind of range. On the others kinds meet.
            let look = |i: usize| {
                let beside = (0..6).filter_map(|e| neighbor_index(i, e, 9, 9));
                let kind = if seed % 3 == 0 {
                    seed / 3
                } else {
                    (2. * rnd(i as i64, seed, 3)) as i64
                };
                match { beside }.any(mountain) {
                    true => kinds::BROWN + (kind % 2) as u8,
                    false => 0,
                }
            };
            let all: Vec<_> = (0..81)
                .map(|i| Mountain::new(i, SIZE, &mountain, &hill, &river, &look))
                .collect();
            let high = |i: usize, at| {
                let [range, lone] = &all[i];
                let high = range.as_ref().map_or(0., |m| m.at(at).high);
                high.max(lone.as_ref().map_or(0., |m| m.lone_at(at).high))
            };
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
    fn a_range_keeps_its_stone_clear_of_a_river() {
        // The water bends up to a few units to either side of the edge, and stone beside the edge would lie across it.
        let (mut dry_stone, mut most) = (0, 0f32);
        for e in 0..6 {
            let across = next(HERE, e);
            let river = |i: usize| if i == HERE { 1 << e } else { 0 };
            let make = |i, river: &dyn Fn(usize) -> u8| {
                let [range, _] = Mountain::new(i, SIZE, &|_| true, &|_| false, river, &|_| 0);
                range.unwrap()
            };
            for i in [HERE, across] {
                let [wet, dry] = [make(i, &river), make(i, &dry)];
                let [x, y] = middle(i);
                for [ex, ey] in edge(HERE, e) {
                    // Straight in from the edge.
                    let [nx, ny] = [x - ex, y - ey];
                    let long = length(nx, ny);
                    for far in [0., 1.5, 3.] {
                        let at = [ex + nx / long * far, ey + ny / long * far];
                        most = most.max(wet.at(at).rock);
                        dry_stone += usize::from(dry.at(at).rock > 0.5);
                    }
                }
            }
        }
        assert!(
            dry_stone > 500,
            "without a river there is stone: {dry_stone}"
        );
        assert!(most < 0.05, "stone beside a river: {most}");
    }

    #[test]
    fn unknown_land_is_flat_land_and_nothing_far_is_asked() {
        let near: Vec<usize> = (0..6).map(|e| next(HERE, e)).collect();
        let asked = |i: usize| {
            let two = near.iter().flat_map(|&n| (0..6).map(move |e| next(n, e)));
            assert!(two.chain([HERE]).any(|n| n == i), "asked about {i}");
            i == HERE || i == near[1]
        };
        let beside = |i: usize| {
            assert!(i == HERE || near.contains(&i), "asked about {i}");
            false
        };
        let own = Mountain::new(HERE, SIZE, &asked, &beside, &dry, &|_| 0)[0]
            .take()
            .unwrap();
        let none = Mountain::new(HERE, SIZE, &|_| false, &|_| true, &dry, &|_| 0);
        assert!(none.iter().all(Option::is_none));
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
                let beside = Mountain::new(flat, SIZE, &|j| j != flat, &|_| false, &dry, &|_| 0);
                let beside = beside[0].as_ref().unwrap();
                let [x, y] = middle(flat);
                for (dx, dy) in (-31..=31).flat_map(|a| (-31..=31).map(move |b| (a, b))) {
                    let (dx, dy) = (dx as f32, dy as f32);
                    let far = dx.abs().max(0.5 * dx.abs() + 0.866_025 * dy.abs());
                    if far < 31. {
                        let rise = beside.at([x + dx, y + dy]);
                        assert!(rise.high < 15. && rise.snow == 0., "{rise:?} at {dx} {dy}");
                        assert!(far > 31.176 - SPILL[1] || rise == Rise::default());
                    }
                }
            }
        }
    }

    #[test]
    fn a_mountain_towers_but_stays_under_the_highest_ground() {
        for i in 0..81 {
            for look in [0, kinds::BROWN, kinds::HIGH] {
                let range = look > 0;
                let mountain = |j| range || j == i;
                let own = Mountain::new(i, SIZE, &mountain, &|_| false, &dry, &|_| look);
                assert!(own[1].is_none() == range);
                let [x, y] = middle(i);
                let mut top = 0f32;
                for (a, b) in (-36..=36).flat_map(|a| (-31..=31).map(move |b| (a, b))) {
                    let (dx, dy) = (b as f32, a as f32);
                    if dx.abs() * 0.5 + dy.abs() * 0.866 > 31. {
                        continue;
                    }
                    let at = [x + dx, y + dy];
                    let r = match &own {
                        [Some(m), _] => m.at(at),
                        [_, m] => m.as_ref().unwrap().lone_at(at),
                    };
                    assert!((0. ..=1.).contains(&r.rock) && (0. ..=1.).contains(&r.snow));
                    top = top.max(r.high);
                }
                let under = match look {
                    kinds::HIGH => crate::view::HIGHEST,
                    _ => 72.,
                };
                assert!((30. ..under).contains(&top), "{i}: {top}");
            }
        }
    }
}
