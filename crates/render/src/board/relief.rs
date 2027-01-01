//! The shape of the hills: one rolling land over all that lie beside each other, with long round ridges that cross the sides of
//! the hexes, and a foot that runs out a little way into the land beside. Mountains are in `peaks`.
use super::{
    geom,
    peaks::{corner, length, nearest, stripes},
};
use crate::noise::{self, hash3, rnd};
use std::f32::consts::{PI, TAU};

/// Where the second of two units that share a hex stands from its middle. The first stands across from it (`pieceOffset` in
/// grid.ts), and one alone in the middle.
pub const PAIR: [f32; 2] = [16.704, -4.32];
/// Ground this near to one of those places lies in one plane, tilted as the hill is there, and has its own shape again at the
/// second. Then the same for the two at the sides.
const STAND: [[f32; 2]; 2] = [[11., 21.], [9., 19.]];
/// The steepest that such a plane is.
const TILT: f32 = 0.3;
/// How far from its middle a hex counts toward how hilly a place is. The neighbours of the hex a place lies in are then all
/// that can count, so that it never knows of one the next hex does not.
const COUNTS: f32 = 72.;
/// The ridges of the country are worked out at places this far apart, the same ones for every hex, and read between those.
/// Working them out at every place took most of the time it takes to raise the land.
const STEP: f32 = 5.;
/// How many of those a hex needs across and down.
const PLACES: [usize; 2] = [15, 17];
/// What makes one kind of hills. Another kind is another set of these.
struct Look {
    /// How far apart its ridges lie.
    apart: f32,
    /// How far the ridges turn from one part of the country to the next.
    turn: f32,
    /// How much of the way from one ridge to the next is its steep side: a half where both sides are alike.
    steep: f32,
    /// How far the two sides of a Hill's own crest reach: the steep one, then the other.
    sides: [f32; 2],
    /// From 0 for round crests to 1 for an edge.
    edge: f32,
    /// How high its lowest valleys stand, and its ridges over those.
    high: [f32; 2],
    /// How far the beds of stone on the steep side stand out as steps, and how bare that side is.
    steps: f32,
    bare: f32,
    /// How far rain has cut into the edge.
    cut: f32,
    /// How much of the land round a place must be hill for a foot to begin, and for the hills to have their whole height.
    foot: [f32; 2],
}

/// How many kinds of hills there are. Lone mountains have as many (`lone`).
pub const KINDS: usize = 2;
/// Rolling highland, then rocky ledges: grass climbs slowly to an edge, and under it the beds lie bare.
const LOOKS: [Look; KINDS] = [
    Look {
        apart: 64.,
        turn: 3.4,
        steep: 0.42,
        sides: [17., 25.],
        edge: 0.3,
        high: [2.9, 13.2],
        steps: 0.,
        bare: 0.,
        cut: 0.,
        foot: [0.2, 0.8],
    },
    Look {
        apart: 62.,
        turn: 1.3,
        steep: 0.2,
        sides: [11., 42.],
        edge: 1.,
        high: [2.6, 14.7],
        steps: 0.09,
        bare: 1.,
        cut: 1.,
        foot: [0.16, 0.6],
    },
];
/// Which of them stands on Plains, Grassland, Desert and Tundra (`GROUNDS` in ground.rs).
pub const ON: [u8; 4] = [1, 0, 1, 0];

impl Look {
    /// How softly a crest runs into the ridges round it.
    fn soft(&self) -> f32 {
        0.2 - 0.1 * self.edge
    }

    /// Which way the ridges run here.
    fn run(&self, x: f32, y: f32) -> f32 {
        self.turn * swell(x / 260., y / 260., 91) - 0.15
    }

    /// How far the edge stands back or out here, this far along it: short gullies down the steep side, and spurs between.
    fn cut(&self, along: f32, across: f32) -> f32 {
        if self.cut == 0. {
            return 0.;
        }
        let v = across / 40.;
        self.cut * (6.5 * swell(along / 8., v, 105) + 3. * swell(along / 3.6, v, 106))
    }

    /// The gentle side of a ridge, from 0 at its foot to 1 on the crest.
    fn rise(&self, t: f32) -> f32 {
        let round = smooth(0., 1., t);
        round + (t.max(0.).powf(1.2) - round) * self.edge
    }

    /// The steep side, from 0 on the crest to 1 at its foot: how high it is still, and how bare.
    fn drop(&self, t: f32, [x, y]: [f32; 2]) -> [f32; 2] {
        if self.steps == 0. {
            return [1. - smooth(-0.25 * self.edge, 1., t), 0.];
        }
        // Each bed is a small cliff with a ledge under it.
        let bed = (TAU * 2.4 * t + 4. * swell(x / 30., y / 30., 101)).sin();
        let step = t + self.steps * bed * smooth(0., 0.2, t);
        let bare = smooth(-0.02, 0.06, t) * (1. - smooth(0.7, 1.05, t));
        [1. - smooth(-0.25 * self.edge, 0.97, step), bare]
    }
}

/// How far a place lies from where units stand on its hex, and how far out it is, from 0 in the middle to 1 on the hex's sides.
/// Both from the hex's middle.
pub fn from_units([x, y]: [f32; 2]) -> [f32; 2] {
    let along = (x * PAIR[0] + y * PAIR[1]) / (PAIR[0] * PAIR[0] + PAIR[1] * PAIR[1]);
    let along = along.clamp(-1., 1.);
    let out = x.abs().max(0.5 * x.abs() + 0.866_025_4 * y.abs());
    [
        length(x - along * PAIR[0], y - along * PAIR[1]),
        (2. * out / geom::HEX_W).min(1.),
    ]
}

pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Smooth noise about 0, up to a half either way, with blobs one unit of (`u`, `v`) wide.
pub fn swell(u: f32, v: f32, salt: i32) -> f32 {
    let (i, j) = (u.floor(), v.floor());
    let (s, t) = (smooth(0., 1., u - i), smooth(0., 1., v - j));
    let c = |a, b| hash3(i as i32 + a, j as i32 + b, salt) as f32 - 0.5;
    (c(0, 0) * (1. - s) + c(1, 0) * s) * (1. - t) + (c(0, 1) * (1. - s) + c(1, 1) * s) * t
}

/// How far aside a ridge takes a place to be, so that it winds.
fn wander([x, y]: [f32; 2]) -> [f32; 2] {
    let by = |salt| 15. * swell(x / 43., y / 43., salt) + 4. * swell(x / 15., y / 15., salt + 9);
    [by(94), by(95)]
}

/// The crest that every Hill has near its own middle, or the back between two: how high as a share, the way it runs, how it bends, and how far its two
/// sides reach. Without it a hill far from the ridges of its country would be a hollow.
struct Crest {
    look: u8,
    /// The middles of its hexes.
    middles: [[f32; 2]; 2],
    /// How far along it keeps its height, and where it has ended.
    long: [f32; 2],
    at: [f32; 2],
    way: [f32; 2],
    high: f32,
    bend: f32,
    /// How much wider than others it is.
    wide: f32,
}

impl Crest {
    fn new(tile: usize, w: i32, look: u8, [x, y]: [f32; 2]) -> Self {
        let luck = |salt: i64| rnd((tile as i32 % w).into(), (tile as i32 / w).into(), salt) as f32;
        let turn = LOOKS[usize::from(look)].run(x, y)
            + (1.3 - 0.6 * LOOKS[usize::from(look)].edge) * (luck(1) - 0.5);
        let (s, c) = turn.sin_cos();
        // An edge lies on the steep side of the middle, so that a piece has the slope over it to stand on.
        let aside = 14. * LOOKS[usize::from(look)].edge;
        Self {
            look,
            middles: [[x, y]; 2],
            long: [8., 50.],
            at: [
                x + 6. * (luck(2) - 0.5) - aside * s,
                y + 6. * (luck(3) - 0.5) + aside * c,
            ],
            way: [c, s],
            high: 0.86 + 0.2 * luck(6),
            bend: 0.014 * (luck(7) - 0.5),
            wide: 0.92 + 0.22 * luck(4),
        }
    }

    /// The back that two hills side by side share, if they do. Two or three in a row have one, then a valley runs through.
    fn back([a, b]: [(usize, [f32; 2]); 2], look: u8) -> Option<Self> {
        let kind = &LOOKS[usize::from(look)];
        if kind.edge > 0.5 {
            return None;
        }
        let (dx, dy) = (b.1[0] - a.1[0], b.1[1] - a.1[1]);
        let at = [(a.1[0] + b.1[0]) / 2., (a.1[1] + b.1[1]) / 2.];
        let far = length(dx, dy);
        let (s, c) = kind.run(at[0], at[1]).sin_cos();
        // The ridges of the country run near enough this way.
        let agrees = (dx * c + dy * s).abs() / far;
        let luck = |salt| rnd(a.0 as i64, b.0 as i64, salt) as f32;
        if agrees < 0.8 || luck(11) > 0.8 {
            return None;
        }
        Some(Self {
            look,
            middles: [a.1, b.1],
            long: [14., 46.],
            at: [at[0], at[1]],
            way: [dx / far, dy / far],
            high: 0.84 + 0.12 * luck(12),
            bend: 0.012 * (luck(13) - 0.5),
            wide: 1.02 + 0.2 * luck(14),
        })
    }

    /// How high it is here, how bare, and how much it keeps other ridges from filling the ground under its edge.
    /// `real` is the place itself. Past the hexes beside its own nothing is left of a crest, because others don't know of it.
    fn over(&self, look: &Look, [x, y]: [f32; 2], real: [f32; 2]) -> [f32; 3] {
        let far = self
            .middles
            .map(|m| (real[0] - m[0]).powi(2) + (real[1] - m[1]).powi(2));
        let far = far[0].max(far[1]);
        if far >= COUNTS * COUNTS {
            return [-look.soft(), 0., 0.];
        }
        let far = far.sqrt();
        let (dx, dy) = (x - self.at[0], y - self.at[1]);
        let along = dx * self.way[0] + dy * self.way[1];
        let left = (1. - smooth(self.long[0], self.long[1], along.abs()))
            * (1. - smooth(50., COUNTS, far));
        if left == 0. {
            return [-look.soft(), 0., 0.];
        }
        let across = dy * self.way[0] - dx * self.way[1] - self.bend * along * along;
        // Rain cuts only the edge and what is under it.
        let by = smooth(-16., -4., across) * (1. - smooth(24., 34., across));
        let across = match by > 0. {
            true => across + by * look.cut(along + 31. * self.high, across),
            false => across,
        };
        let [steep, gentle] = look.sides.map(|side| self.wide * side);
        // Where it ends it lies under the others, or the soft join would lift them.
        let (high, sunk) = (self.high * left, look.soft() * (1. - left));
        if across < 0. {
            let rise = look.rise((1. + across / gentle).max(0.));
            return [high * rise - sunk, 0., 0.];
        }
        let [share, bare] = look.drop(across / steep, [x, y]);
        let clear = smooth(0., 0.5 * steep, across) * (1. - smooth(steep, 2.6 * steep, across));
        [
            high * share - sunk,
            bare * smooth(0.3, 0.6, left),
            0.85 * look.edge * left * clear,
        ]
    }
}

/// What the hills here give to one hex: a Hill, or one beside it that takes its foot.
pub struct Hill {
    middle: [f32; 2],
    /// This hex and those round it, each with its look if it is a Hill.
    round: [([f32; 2], Option<u8>); 7],
    crests: Vec<Crest>,
    /// For each look that is near, the ridges of the country at the places `STEP` apart (`stripes`), then how far those wind.
    ridges: Vec<(u8, Vec<[f32; 4]>)>,
    /// The hex sides near here that a river runs along.
    rivers: Vec<[[f32; 2]; 2]>,
    /// Whether this hex is a Hill itself, and the planes in which its middle and its other two
    /// places for a unit lie then: the height, and the slope each way.
    own: bool,
    planes: [[f32; 3]; 3],
}

impl Hill {
    /// `hill` gives the look of each hex that the seat knows to be a Hill. It and `river` are asked only about this one and
    /// those beside it.
    /// `river` gives a hex's river sides, a bit for each from the east clockwise.
    pub fn new(
        tile: usize,
        [w, h]: [i32; 2],
        hill: impl Fn(usize) -> Option<u8>,
        river: impl Fn(usize) -> u8,
    ) -> Self {
        let middle = geom::center(tile as i32 % w, tile as i32 / w);
        let near: [Option<usize>; 6] =
            std::array::from_fn(|e| noise::neighbor_index(tile, e, w, h));
        let own = hill(tile).is_some();
        let round = std::array::from_fn(|k| {
            if k == 6 {
                return (middle, hill(tile));
            }
            let (s, c) = (k as f32 * PI / 3.).sin_cos();
            let at = [middle[0] + geom::HEX_W * c, middle[1] + geom::HEX_W * s];
            (at, near[k].and_then(&hill))
        });
        // In the order of the map, so that hexes add up what they share alike.
        let mut all: Vec<(usize, u8)> = (near.into_iter().flatten().chain([tile]))
            .filter_map(|t| Some((t, hill(t)?)))
            .collect();
        all.sort_unstable();
        let crests = all.iter().map(|&(t, look)| {
            let at = geom::center(t as i32 % w, t as i32 / w);
            Crest::new(t, w, look, at)
        });
        let mut crests: Vec<Crest> = crests.collect();
        for (k, &(t, look)) in all.iter().enumerate() {
            let at = |t: usize| (t, geom::center(t as i32 % w, t as i32 / w));
            for &(other, _) in all[k + 1..].iter().filter(|o| o.1 == look) {
                let ends = [at(t), at(other)];
                let apart = length(ends[1].1[0] - ends[0].1[0], ends[1].1[1] - ends[0].1[1]);
                if apart < 1.1 * geom::HEX_W {
                    crests.extend(Crest::back(ends, look));
                }
            }
        }
        let wet = |t: Option<usize>, e: usize| t.is_some_and(|t| river(t) >> (e % 6) & 1 == 1);
        let mut rivers = Vec::new();
        for e in 0..6 {
            let next = near[(e + 1) % 6];
            if wet(Some(tile), e) || wet(near[e], e + 3) {
                rivers.push([corner(middle, e, 1.), corner(middle, e + 1, 1.)]);
            }
            if wet(near[e], e + 2) || wet(next, e + 5) {
                rivers.push([corner(middle, e + 1, 1.), corner(middle, e + 1, 2.)]);
            }
        }
        let mut hill = Self {
            middle,
            round,
            crests,
            ridges: Vec::new(),
            rivers,
            own,
            planes: [[0.; 3]; 3],
        };
        for look in 0..LOOKS.len() as u8 {
            if all.iter().any(|h| h.1 == look) {
                let (kind, [a, b]) = (&LOOKS[usize::from(look)], hill.first());
                let places = (0..PLACES[0] * PLACES[1]).map(|k| {
                    let (i, j) = (k % PLACES[0], k / PLACES[0]);
                    let at = [(a + i as f32) * STEP, (b + j as f32) * STEP];
                    let (s, c) = kind.run(at[0], at[1]).sin_cos();
                    let by = wander(at);
                    let bent = [at[0] + by[0], at[1] + by[1]];
                    let [rib, change] = stripes(bent, [c, s], kind.apart, 96);
                    [rib, change, by[0], by[1]]
                });
                hill.ridges.push((look, places.collect()));
            }
        }
        if own {
            // The mean over where a piece stands. The highest there would stand every one on a knob.
            hill.planes = [0., 1., -1.].map(|k| {
                let [x, y] = [middle[0] + k * PAIR[0], middle[1] + k * PAIR[1]];
                let mut plane = [hill.slope(x, y)[0] / 7., 0., 0.];
                for (s, c) in (0..6).map(|k| (k as f32 * PI / 3.).sin_cos()) {
                    let z = hill.slope(x + 9. * c, y + 9. * s)[0];
                    plane[0] += z / 7.;
                    plane[1] += z * c / 27.;
                    plane[2] += z * s / 27.;
                }
                let ease = (TILT / length(plane[1], plane[2]).max(1e-3)).min(1.);
                [plane[0], ease * plane[1], ease * plane[2]]
            });
        }
        hill
    }

    /// Whether this hex is a Hill itself.
    pub fn own(&self) -> bool {
        self.own
    }

    /// Whether the hex beside this one whose middle is at a place is a Hill.
    pub fn beside(&self, [x, y]: [f32; 2]) -> bool {
        let there = |a: [f32; 2]| (a[0] - x).hypot(a[1] - y) < 1.;
        self.round
            .iter()
            .any(|&(at, hill)| hill.is_some() && there(at))
    }

    /// How high its middle stands over flat land.
    pub fn level(&self) -> f32 {
        self.planes[0][0]
    }

    /// The last of the places `STEP` apart before this hex, counted from the corner of the map.
    fn first(&self) -> [f32; 2] {
        let [x, y] = self.middle;
        [
            ((x - geom::HEX_W / 2.) / STEP).floor(),
            ((y - geom::HEX_SIZE) / STEP).floor(),
        ]
    }

    /// How much of the land round a place is hill of each look, from 0 to 1.
    fn shares(&self, x: f32, y: f32) -> [f32; LOOKS.len()] {
        let (mut hills, mut all) = ([0.; LOOKS.len()], 0.);
        for ([a, b], look) in self.round {
            let (dx, dy) = (x - a, y - b);
            let near = (1. - (dx * dx + dy * dy) / (COUNTS * COUNTS)).max(0.);
            let near = near * near * near;
            all += near;
            if let Some(look) = look {
                hills[usize::from(look)] += near;
            }
        }
        hills.map(|v| v / all.max(1e-6))
    }

    /// One land over all the hills beside each other: a few long ridges with low spurs, and wide valleys between. Its height,
    /// and how bare it is.
    fn slope(&self, x: f32, y: f32) -> [f32; 2] {
        let shares = self.shares(x, y);
        let all: f32 = shares.iter().sum();
        // The foot of the hills wanders in and out over the sides of their hexes.
        if all == 0. {
            return [0.; 2];
        }
        let foot = |k: usize| -> f32 {
            let part = shares.iter().zip(&LOOKS).map(|(s, look)| s * look.foot[k]);
            part.sum::<f32>() / all
        };
        if all + 0.15 <= foot(0) {
            return [0.; 2];
        }
        let ragged = 0.2 * swell(x / 23., y / 23., 92) + 0.1 * swell(x / 9., y / 9., 93);
        let share = smooth(foot(0), foot(1), all + ragged);
        if share == 0. {
            return [0.; 2];
        }
        // A river has a valley of its own. Beyond it hardly any of the foot is left.
        let share = share * smooth(2., 17., nearest(&self.rivers, [x, y]));
        if share == 0. {
            return [0.; 2];
        }
        let (mut high, mut bare) = (0., 0.);
        // Two groups with different looks that both reach here run into each other.
        for (look, part) in (0..).zip(shares).filter(|s| s.1 > 0.) {
            let own = self.ridges(look, [x, y]);
            high += part / all * own[0];
            bare += part / all * own[1];
        }
        let bumps = 1.3 * swell(x / 13., y / 13., 99) + 0.45 * swell(x / 5., y / 5., 100);
        [
            ((high + bumps) * share).max(0.),
            bare * smooth(0.2, 0.5, share),
        ]
    }

    /// The land of one look at a place.
    fn ridges(&self, kind: u8, [x, y]: [f32; 2]) -> [f32; 2] {
        let look = &LOOKS[usize::from(kind)];
        let Some((_, places)) = self.ridges.iter().find(|r| r.0 == kind) else {
            return [0.; 2];
        };
        let [a, b] = self.first();
        let (u, v) = (x / STEP - a, y / STEP - b);
        let i = (u.max(0.) as usize).min(PLACES[0] - 2);
        let j = (v.max(0.) as usize).min(PLACES[1] - 2);
        let (u, v) = (u - i as f32, v - j as f32);
        let line = |j: usize, k: usize| {
            let [one, next] = [0, 1].map(|n| places[j * PLACES[0] + i + n][k]);
            one + (next - one) * u
        };
        let [rib, change, aside, down] =
            [0, 1, 2, 3].map(|k| line(j, k) + (line(j + 1, k) - line(j, k)) * v);
        let bent = [x + aside, y + down];
        // How far down the steep side this is, or how far past it on the way up to the next crest.
        // Ridges run more across the map than up it, and a turn that changes from place to place cannot be measured along.
        let cut = look.cut(bent[0], bent[1]);
        let turn = (-change).atan2(rib) / TAU + cut / look.apart;
        let turn = turn.rem_euclid(1.);
        let [mut ridge, mut bare] = match turn < look.steep {
            true => look.drop(turn / look.steep, bent),
            false => [look.rise((turn - look.steep) / (1. - look.steep)), 0.],
        };
        // Where ridges fork or end neither side is steep.
        let sure = smooth(0.2, 1., length(rib, change));
        // Where every hill has a round crest of its own, more ridges between would only be lumps.
        ridge = (0.6 + 0.32 * look.edge) * (0.45 + (ridge - 0.45) * sure);
        // Ledges break off and begin again.
        let whole = 1. - look.edge * smooth(0., 0.25, swell(x / 47., y / 47., 102));
        ridge *= 0.45 + 0.55 * whole;
        bare *= sure * smooth(0.3, 0.8, whole);
        for crest in self.crests.iter().filter(|crest| crest.look == kind) {
            let [own, stone, clear] = crest.over(look, bent, [x, y]);
            ridge *= 1. - clear;
            bare *= 1. - clear;
            let under = ridge;
            let soft = look.soft();
            let t = (0.5 + 0.5 * (own - ridge) / soft).clamp(0., 1.);
            ridge += (own - ridge) * t + soft * t * (1. - t);
            bare = bare * (1. - t) + stone * smooth(-0.25, 0.05, own - under);
        }
        // Turf runs down over the stone here and there.
        let turf = match bare > 0. {
            true => smooth(
                -0.5,
                -0.26,
                swell(x / 21., y / 21., 103) + 0.4 * swell(x / 7., y / 7., 104),
            ),
            false => 0.,
        };
        let [low, tall] = look.high;
        let high = low + tall * ridge * (1. + 0.6 * swell(x / 110., y / 110., 98));
        [high, look.bare * bare * turf]
    }

    /// How far the hills rise over flat land at a place on the map in this hex, level where a piece stands, and how much of the
    /// ground there is bare stone.
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let [mut z, bare] = self.slope(x, y);
        if !self.own || z == 0. {
            return [z, bare];
        }
        let (dx, dy) = (x - self.middle[0], y - self.middle[1]);
        let [_, out] = from_units([dx, dy]);
        let inside = 1. - smooth(0.84, 1., out);
        let (mut all, mut left, mut lies) = (0., 1., 0.);
        for (k, [high, a, b]) in [0., 1., -1.].into_iter().zip(self.planes) {
            let (dx, dy) = (dx - k * PAIR[0], dy - k * PAIR[1]);
            let far = length(dx, dy);
            let plane = high + a * dx + b * dy;
            if k == 0. {
                // Nothing beside a unit rises far over its feet.
                z -= inside * (z - plane - 12. * smooth(17., 34., far)).max(0.);
            }
            let [near, end] = STAND[usize::from(k != 0.)];
            // One who stands alone comes first: that is most of them.
            let share = left * inside * (1. - smooth(near, end, far));
            all += share;
            left *= 1. - share;
            lies += share * plane;
        }
        if all > 0. {
            z += (1. - left) * (lies / all - z);
        }
        [z.max(0.), bare * left]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [i32; 2] = [9, 9];

    fn hills(look: u8, is: impl Fn(usize) -> bool) -> Vec<Hill> {
        let river = |t: usize| (rnd(t as i64, 3, 9) * 9.) as u8 & 1;
        let all = 0..(SIZE[0] * SIZE[1]) as usize;
        all.map(|t| Hill::new(t, SIZE, |t| is(t).then_some(look), river))
            .collect()
    }

    #[test]
    fn a_hill_rises_and_is_level_where_a_piece_stands() {
        let looks = [0, 1].map(|look| hills(look, |t| t % 5 != 0));
        for hill in looks.iter().flatten().filter(|h| h.own) {
            let mut top = 0f32;
            for x in -30..=30 {
                for y in -30..=30 {
                    let (x, y) = (x as f32, y as f32);
                    let [z, _] = hill.at(hill.middle[0] + x, hill.middle[1] + y);
                    assert!(z >= 0.);
                    top = top.max(z);
                }
            }
            assert!((9. ..20.).contains(&top), "{top}");
            // A ring may tilt with the hill, but it lies in one plane. Where two units share the hex their rings reach near its
            // sides, and bend a little there: less than half as far as when every hill had one level spot.
            for k in [0., 1., -1.] {
                let at = |r: f32, turn: usize| {
                    let (s, c) = (turn as f32 * PI / 8.).sin_cos();
                    let [x, y] = [0, 1].map(|i| hill.middle[i] + k * PAIR[i]);
                    hill.at(x + r * c, y + r * s)[0]
                };
                for turn in 0..8 {
                    let bent = (at(11., turn) + at(11., turn + 8)) / 2. - at(0., 0);
                    let most = if k == 0. { 0.6 } else { 3.6 };
                    assert!(bent.abs() < most, "{bent} at place {k}");
                }
            }
        }
    }

    #[test]
    fn hexes_side_by_side_agree_and_hills_run_on_over_the_side_they_share() {
        let mut saddles = Vec::new();
        for map in 0..40 {
            let all = hills((map % 2) as u8, |t| rnd(map, t as i64, 5) < 0.6);
            for (tile, hill) in all.iter().enumerate() {
                for e in 0..6 {
                    let next = noise::neighbor_index(tile, e, SIZE[0], SIZE[1]);
                    let Some(next) = next.map(|n| &all[n]) else {
                        continue;
                    };
                    let (s, c) = (e as f32 * PI / 3.).sin_cos();
                    let mut top = 0f32;
                    for k in -18..=18 {
                        let k = k as f32;
                        let x = hill.middle[0] + geom::HEX_W / 2. * c - k * s;
                        let y = hill.middle[1] + geom::HEX_W / 2. * s + k * c;
                        let (z, other) = (hill.at(x, y)[0], next.at(x, y)[0]);
                        assert!((z - other).abs() < 0.05, "{z} meets {other}");
                        top = top.max(z);
                    }
                    if hill.own && next.own {
                        saddles.push(top);
                    }
                }
            }
        }
        // Between most hills the land stays high.
        let high = saddles.iter().filter(|z| **z > 6.).count();
        assert!(high * 3 > saddles.len() * 2, "{high} of {}", saddles.len());
    }
}
