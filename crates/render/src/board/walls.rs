//! The line of a town's Walls: six corners drawn in as close round its buildings as they go, a tower on each. It follows only
//! from the places the buildings have before any road comes (`plan.rs`), so a new road opens a gate and moves no wall.
//!
//! A pack has each side of a round ring, made for the east. [`Walls::bend`] lays such a side along a straight one.
use super::pack::Corner;
use super::plan::Room;
use crate::noise::rnd;
use std::f32::consts::{FRAC_PI_3, FRAC_PI_6};

/// How far from the middle the made sides stand, along the wall itself.
const ROUND: f32 = 20.5;
/// Half the stretch of a side round its gate that keeps its length.
const GATE: f32 = 3.6;
/// How much room the line leaves between itself and a building.
const FOOT: f32 = 1.5;
/// Where the line lies at the least, so that every road is on its straight way in at its gate (`ELBOW` in plan.rs).
const LEAST: f32 = 16.5;
/// The share of the ground a regular line would take in that a town wants inside its own.
const ENOUGH: f32 = 0.8;
/// How far it stays from the end of a town's room.
const EDGE: f32 = 4.;
/// How far out from the line anything stands: the Walls of Constantinople, at the stage that reaches furthest.
const OUT: f32 = 2.35;
/// What stays open past that, to the water and to the end of its room.
const SPARE: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct Walls {
    /// Clockwise from above. The one at `k` lies about 30° past the middle of side `k`.
    corners: [[f32; 2]; 6],
    scale: f32,
}

fn along(a: f32) -> [f32; 2] {
    [a.cos(), a.sin()]
}

fn dot([a, b]: [f32; 2], [c, d]: [f32; 2]) -> f32 {
    a * c + b * d
}

fn cross([a, b]: [f32; 2], [c, d]: [f32; 2]) -> f32 {
    a * d - b * c
}

fn less([a, b]: [f32; 2], [c, d]: [f32; 2]) -> [f32; 2] {
    [a - c, b - d]
}

/// 2D convex hull (monotone chain) of `pts`, used to speed up repeated linear half-plane checks.
fn convex_hull(mut pts: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    if pts.len() <= 3 {
        return pts;
    }
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    pts.dedup();
    if pts.len() <= 3 {
        return pts;
    }
    let mut lower: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for &p in &pts {
        while lower.len() >= 2
            && cross(
                less(lower[lower.len() - 1], lower[lower.len() - 2]),
                less(p, lower[lower.len() - 2]),
            ) <= 0.
        {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for &p in pts.iter().rev() {
        while upper.len() >= 2
            && cross(
                less(upper[upper.len() - 1], upper[upper.len() - 2]),
                less(p, upper[upper.len() - 2]),
            ) <= 0.
        {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn unit(v: [f32; 2]) -> [f32; 2] {
    let long = v[0].hypot(v[1]);
    v.map(|v| v / long)
}

/// The sides of some Walls, where each begins and which way it goes, and how much room they want.
pub struct Lines {
    sides: [([f32; 2], [f32; 2]); 6],
    room: f32,
}

impl Lines {
    /// What [`Walls::holds`] says.
    pub fn hold(&self, at: [f32; 2]) -> bool {
        (self.sides.iter()).all(|&(a, way)| -cross(way, less(at, a)) < -self.room)
    }
}

impl Walls {
    /// How large they stand, against their models.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Where a town's Walls may stand at the most: out in some directions and in at others, by the town's own dice, and on dry
    /// ground.
    pub fn mark_out(tile: usize, scale: f32, dry: &Room) -> Self {
        Self::marked(tile, scale, dry, 24, 0.76, 0, 0, &|_| true)
    }

    /// Like [`Walls::mark_out`], allowing a custom inward floor `least`, keeping every corner whose bit is set in `keep`
    /// at its full reach, dampening corners adjacent to `flank`, and accepting only candidates that satisfy `ok`.
    pub fn mark_out_where(
        tile: usize,
        scale: f32,
        dry: &Room,
        least: f32,
        keep: u8,
        flank: u8,
        ok: impl Fn(&Self) -> bool,
    ) -> Self {
        Self::marked(tile, scale, dry, 24, least, keep, flank, &ok)
    }

    /// The most they may take in, the same way in every direction but for the water.
    pub fn widest(scale: f32, dry: &Room) -> Self {
        Self::marked(0, scale, dry, 0, 0.76, 0, 0, &|_| true)
    }

    /// Scale a dry outline from `base_reach` down into `dry`, draining against water and closed sides
    /// without switching to another draw or expanding unaffected sides.
    pub fn fit_into(&self, base_reach: f32, dry: &Room) -> Self {
        let ratio = ((dry.reach - EDGE) / (base_reach - EDGE)).min(1.);
        let scaled = Walls {
            corners: self.corners.map(|[x, y]| [x * ratio, y * ratio]),
            scale: self.scale,
        };
        if !scaled.stands(&[]) {
            return Self::widest(self.scale, dry);
        }
        let drained = scaled.drained_fine(dry);
        if drained.spare(dry) >= SPARE {
            return drained;
        }
        let widest = Self::widest(self.scale, dry);
        if drained.spare(dry) >= widest.spare(dry) {
            drained
        } else {
            widest
        }
    }

    /// Ensure every corner lies inside (or on) `outer` while remaining a valid outline in `dry`.
    pub fn within(&self, outer: &Self, dry: &Room) -> Self {
        let mut clamped = self.clone();
        let mut moved = false;
        for k in 0..6 {
            let c = clamped.corners[k];
            if outer.outside(c) > 0. {
                let (mut lo, mut hi) = (0.0f32, 1.0f32);
                for _ in 0..20 {
                    let mid = 0.5 * (lo + hi);
                    if outer.outside([c[0] * mid, c[1] * mid]) <= -0.01 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                clamped.corners[k] = [c[0] * lo, c[1] * lo];
                moved = true;
            }
        }
        if !moved {
            return self.clone();
        }
        if clamped.stands(&[]) {
            let drained = clamped.drained_fine(dry);
            if drained.spare(dry) >= self.spare(dry).min(SPARE)
                && drained.corners.iter().all(|&c| outer.outside(c) <= 0.001)
            {
                return drained;
            }
        }
        outer.clone()
    }

    /// Out of so many drawn by the dice, or none.
    #[allow(clippy::too_many_arguments)]
    fn marked(
        tile: usize,
        scale: f32,
        dry: &Room,
        drawn: usize,
        least: f32,
        keep: u8,
        flank: u8,
        ok: &dyn Fn(&Self) -> bool,
    ) -> Self {
        let dice = |k: usize, salt| rnd(tile as i64, k as i64, salt) as f32;
        // The furthest a corner goes in a direction: to the end of the room, or to the first water on the way.
        let most = |a: f32| {
            let (way, far) = (along(a), dry.far(along(a), EDGE));
            let steps = (0..)
                .map(|k| LEAST + 2. + k as f32)
                .take_while(|&out| out < far);
            let mut wet = steps.filter(|&out| (dry.dry)(way.map(|v| v * out)) < EDGE);
            wet.next().unwrap_or(far)
        };
        let kept = keep | if dry.wide() { 1 << 4 } else { 0 };
        let flanked = flank | if dry.wide() { 1 << 4 } else { 0 };
        let draw = |n: usize, wild: f32| Walls {
            corners: std::array::from_fn(|k| {
                let a = FRAC_PI_6 + k as f32 * FRAC_PI_3;
                // Corners with landmarks (and their flanking corners) keep room so buildings there are never pinched.
                let near_kept =
                    (flanked >> ((k + 5) % 6) & 1 == 1) || (flanked >> ((k + 1) % 6) & 1 == 1);
                let wild = if kept >> k & 1 == 1 {
                    0.
                } else if near_kept {
                    0.4 * wild
                } else {
                    wild
                };
                let a = a + wild * 0.5 * (dice(k + 6 * n, 950) - 0.5);
                let share = 1. - wild * (1. - least) * dice(k + 6 * n, 951);
                along(a).map(|v| v * share * most(a))
            }),
            scale,
        };
        // The first that stays off the water and leaves the town enough ground, or the one that comes nearest to it. Each is a
        // little tamer than the last.
        let even = draw(0, 0.);
        let enough = ENOUGH * even.ground();
        let mut best = even.drained(dry);
        for n in 0..drawn {
            let walls = draw(n, 1. - 0.02 * n as f32);
            if walls.ground() < enough || !walls.stands(&[]) {
                continue;
            }
            let walls = walls.drained(dry);
            if !ok(&walls) {
                continue;
            }
            let [own, other] = [&walls, &best].map(|w| (w.spare(dry), w.ground()));
            if own.0 >= SPARE && own.1 >= enough {
                return walls;
            }
            if own > other {
                best = walls;
            }
        }
        best
    }

    /// Outer corner point of the furthest ring at corner `k`.
    fn rim(&self, k: usize) -> [f32; 2] {
        let k = k % 6;
        let [a, b] = [self.way(k), self.way((k + 1) % 6)];
        let far = OUT * self.scale / (1. + dot(a, b));
        let [x, y] = self.corners[k];
        [x + far * (a[1] + b[1]), y - far * (a[0] + b[0])]
    }

    /// What the furthest ring leaves open past side `e`, to the water or the end of its room.
    fn open(&self, e: usize, dry: &Room) -> f32 {
        let [a, b] = [self.rim(e + 5), self.rim(e)];
        let at = |t: f32| [0, 1].map(|i| a[i] + t * (b[i] - a[i]));
        let open = (0..=12).map(|n| at(n as f32 / 12.));
        open.map(|p| dry.open(p)).fold(f32::MAX, f32::min)
    }

    /// The least of all six, or as much as it needs.
    fn spare(&self, dry: &Room) -> f32 {
        (0..6).map(|e| self.open(e, dry)).fold(SPARE, f32::min)
    }

    /// Drawn in from the water and the end of its room, as far as its roads let it.
    fn drained(mut self, dry: &Room) -> Self {
        let wet = |walls: &Self, e: usize| walls.open(e, dry) < SPARE;
        for _ in 0..40 {
            let mut still = true;
            for k in 0..6 {
                if wet(&self, k) || wet(&self, (k + 1) % 6) {
                    let mut new = self.clone();
                    new.corners[k] = new.corners[k].map(|v| 0.97 * v);
                    if new.stands(&[]) {
                        (self, still) = (new, false);
                    }
                }
            }
            if still {
                break;
            }
        }
        self
    }

    /// Fine-step draining used when fitting a shaped outline into closed sides or water,
    /// pulling offending corners first so already-inland neighbours are not over-shrunk.
    fn drained_fine(mut self, dry: &Room) -> Self {
        let wet = |walls: &Self, e: usize| walls.open(e, dry) < SPARE;
        for _ in 0..180 {
            let mut still = true;
            for k in 0..6 {
                if dry.open(self.rim(k)) < SPARE {
                    let mut new = self.clone();
                    new.corners[k] = new.corners[k].map(|v| 0.99 * v);
                    if new.stands(&[]) {
                        (self, still) = (new, false);
                    }
                }
            }
            if still {
                for k in 0..6 {
                    if wet(&self, k) || wet(&self, (k + 1) % 6) {
                        let mut new = self.clone();
                        new.corners[k] = new.corners[k].map(|v| 0.99 * v);
                        if new.stands(&[]) {
                            (self, still) = (new, false);
                        }
                    }
                }
            }
            if still {
                break;
            }
        }
        self
    }

    /// Draw them in as close round these places as they go.
    pub fn round(self, inside: &[[f32; 2]], dry: &Room) -> Self {
        let mut walls = self;
        // A corner that grows sharper reaches further out.
        let mut least = walls.spare(dry);
        // Each corner in turn takes the step that leaves the least ground inside.
        for step in [1.6, 0.8, 0.4] {
            for _ in 0..40 {
                let before = walls.clone();
                for k in 0..6 {
                    let [x, y] = walls.corners[k];
                    let steps = (0..8).filter_map(|way| {
                        let [a, b] = along(way as f32 * FRAC_PI_6 * 1.5);
                        let mut new = walls.clone();
                        new.corners[k] = [x + step * a, y + step * b];
                        let less = walls.outside(new.corners[k]) < 0.;
                        (less && new.stands(inside)).then_some(new)
                    });
                    let mut steps: Vec<_> = steps.collect();
                    steps.sort_by(|a, b| a.ground().total_cmp(&b.ground()));
                    if let Some(best) = steps.into_iter().find(|w| w.spare(dry) >= least) {
                        (least, walls) = (best.spare(dry), best);
                    }
                }
                if walls == before {
                    break;
                }
            }
        }
        walls
    }

    /// Draw Ancient and Classical Walls in tightly around `inside`, allowing corners to slide
    /// along edges and sides to pull or tilt inward within the starting polygon while preserving
    /// strict building clearance and optional nesting around an earlier population's final wall.
    pub fn round_fitted(
        self,
        inside: &[[f32; 2]],
        dry: &Room,
        must_contain: Option<&Walls>,
    ) -> Self {
        let start = self.clone();
        let mut walls = self;
        // Split points by whether they already clear `start` with strict `holds` margin, then
        // reduce each set to its 2D convex hull (linear half-plane tests are identical on the hull).
        let (strict_hull, loose_hull) = {
            let lines = walls.lines();
            let mut strict = Vec::new();
            let mut loose = Vec::new();
            for &p in inside {
                if lines.hold(p) {
                    strict.push(p);
                } else {
                    loose.push(p);
                }
            }
            (convex_hull(strict), convex_hull(loose))
        };
        // Every vertex of `must_contain` stays inside or on the fitted wall.
        let inner: &[[f32; 2]] = must_contain.map_or(&[], |w| &w.corners);
        let inner_ok = |w: &Self, sides: &[usize]| {
            if inner.is_empty() {
                return true;
            }
            sides.iter().all(|&e| {
                let [a, b] = w.side(e);
                let way = unit(less(b, a));
                inner.iter().all(|&c| {
                    let cur = cross(way, less(c, a));
                    cur >= -1e-4 || cur >= start.side_clearance(e, c) - 1e-4
                })
            })
        };
        let mut least = walls.spare(dry);
        for step in [3.2, 1.6, 0.8, 0.4, 0.2] {
            for _ in 0..40 {
                let before = walls.clone();
                // 1. Single-corner moves (16 compass directions + 4 edge-aligned slides).
                for k in 0..6 {
                    let [x, y] = walls.corners[k];
                    let ground = walls.ground();
                    let prev = walls.way(k);
                    let next = walls.way((k + 1) % 6);
                    let dirs = (0..16)
                        .map(|way| along(way as f32 * FRAC_PI_6 * 0.75))
                        .chain([prev, [-prev[0], -prev[1]], next, [-next[0], -next[1]]]);
                    let checked = [(k + 5) % 6, k, (k + 1) % 6];
                    let hull_sides = [k, (k + 1) % 6];
                    let mut steps: Vec<_> = dirs
                        .filter_map(|[a, b]| {
                            let pt = [x + step * a, y + step * b];
                            if start.outside(pt) > 0. {
                                return None;
                            }
                            let mut new = walls.clone();
                            new.corners[k] = pt;
                            (new.ground() < ground - 0.02
                                && new.stands_sides(
                                    &checked,
                                    &hull_sides,
                                    &strict_hull,
                                    &loose_hull,
                                )
                                && inner_ok(&new, &hull_sides))
                            .then_some(new)
                        })
                        .collect();
                    steps.sort_by(|a, b| a.ground().total_cmp(&b.ground()));
                    if let Some(best) = steps.into_iter().find(|w| w.spare(dry) >= least) {
                        (least, walls) = (best.spare(dry), best);
                    }
                }
                // 2. Pair-corner edge pulls and tilts: slide both endpoints of side `e` along its
                // adjacent edges so a loose side can move inward or rotate even when neighbours are tight.
                for e in 0..6 {
                    let c0 = (e + 5) % 6;
                    let c1 = e;
                    let ground = walls.ground();
                    let d0 = walls.way(c0);
                    let d0 = [-d0[0], -d0[1]];
                    let d1 = walls.way((e + 1) % 6);
                    let [p0, p1] = [walls.corners[c0], walls.corners[c1]];
                    let checked = [(e + 4) % 6, c0, e, (e + 1) % 6];
                    let hull_sides = [c0, e, (e + 1) % 6];
                    let pairs = [
                        (step, step),
                        (step, 0.5 * step),
                        (0.5 * step, step),
                        (step, -0.5 * step),
                        (-0.5 * step, step),
                    ];
                    let mut steps: Vec<_> = pairs
                        .into_iter()
                        .filter_map(|(s0, s1)| {
                            let q0 = [p0[0] + s0 * d0[0], p0[1] + s0 * d0[1]];
                            let q1 = [p1[0] + s1 * d1[0], p1[1] + s1 * d1[1]];
                            if start.outside(q0) > 0. || start.outside(q1) > 0. {
                                return None;
                            }
                            let mut new = walls.clone();
                            new.corners[c0] = q0;
                            new.corners[c1] = q1;
                            (new.ground() < ground - 0.02
                                && new.stands_sides(
                                    &checked,
                                    &hull_sides,
                                    &strict_hull,
                                    &loose_hull,
                                )
                                && inner_ok(&new, &hull_sides))
                            .then_some(new)
                        })
                        .collect();
                    steps.sort_by(|a, b| a.ground().total_cmp(&b.ground()));
                    if let Some(best) = steps.into_iter().find(|w| w.spare(dry) >= least) {
                        (least, walls) = (best.spare(dry), best);
                    }
                }
                if walls == before {
                    break;
                }
            }
        }
        walls
    }

    /// The same lines worked out once, to ask about many places ([`Lines::hold`]).
    pub fn lines(&self) -> Lines {
        Lines {
            sides: std::array::from_fn(|e| {
                let [a, b] = self.side(e);
                (a, unit(less(b, a)))
            }),
            room: FOOT * self.scale,
        }
    }

    /// Whether a building's corner can stand here, with room before the wall.
    pub fn holds(&self, at: [f32; 2]) -> bool {
        (0..6).all(|e| self.past(e, at) < -FOOT * self.scale)
    }

    fn side(&self, e: usize) -> [[f32; 2]; 2] {
        [self.corners[(e + 5) % 6], self.corners[e]]
    }

    fn way(&self, e: usize) -> [f32; 2] {
        let [a, b] = self.side(e);
        unit(less(b, a))
    }

    /// Twice the ground inside.
    pub fn ground(&self) -> f32 {
        (0..6).map(|e| self.side(e)).map(|[a, b]| cross(a, b)).sum()
    }

    fn side_clearance(&self, e: usize, p: [f32; 2]) -> f32 {
        let [a, b] = self.side(e);
        cross(unit(less(b, a)), less(p, a))
    }

    /// Fast geometry and convex-hull clearance check for a subset of affected sides.
    fn stands_sides(
        &self,
        geom_sides: &[usize],
        hull_sides: &[usize],
        strict_hull: &[[f32; 2]],
        loose_hull: &[[f32; 2]],
    ) -> bool {
        let foot = FOOT * self.scale;
        let loose = foot - 0.01;
        for &e in geom_sides {
            let [a, b] = self.side(e);
            let way = unit(less(b, a));
            let [from, to, far] = self.gate(e);
            let turn = dot(way, unit(less(self.corners[(e + 1) % 6], b)));
            let own = along(e as f32 * FRAC_PI_3);
            if !(cross(own, way) > 0.9
                && from.min(to) > 1.7 * GATE * self.scale
                && far > LEAST
                && (0.17..0.97).contains(&turn))
            {
                return false;
            }
        }
        for &e in hull_sides {
            let [a, b] = self.side(e);
            let way = unit(less(b, a));
            if strict_hull.iter().any(|&p| cross(way, less(p, a)) <= foot)
                || loose_hull.iter().any(|&p| cross(way, less(p, a)) <= loose)
            {
                return false;
            }
        }
        true
    }

    fn stands(&self, inside: &[[f32; 2]]) -> bool {
        (0..6).all(|e| {
            let [a, b] = self.side(e);
            let way = unit(less(b, a));
            let [from, to, far] = self.gate(e);
            let turn = dot(way, unit(less(self.corners[(e + 1) % 6], b)));
            let own = along(e as f32 * FRAC_PI_3);
            // A road goes through not far from straight, with a stretch of wall on either hand.
            cross(own, way) > 0.9
                && from.min(to) > 1.7 * GATE * self.scale
                && far > LEAST
                // Every corner is one, and none is sharp.
                && (0.17..0.97).contains(&turn)
                && inside
                    .iter()
                    .all(|&p| cross(way, less(p, a)) > FOOT * self.scale - 0.01)
        })
    }

    /// Where the road of a side goes through it: how far from its two corners, and from the middle of the hex.
    fn gate(&self, e: usize) -> [f32; 3] {
        let [a, b] = self.side(e);
        let own = along(e as f32 * FRAC_PI_3);
        let long = less(b, a);
        let share = -cross(own, a) / cross(own, long);
        let whole = long[0].hypot(long[1]);
        let at = [a[0] + share * long[0], a[1] + share * long[1]];
        [share * whole, (1. - share) * whole, dot(at, own)]
    }

    /// The middle of the tower at each corner.
    pub fn towers(&self) -> [[f32; 2]; 6] {
        self.corners
    }

    /// How far a place lies outside the line, less than 0 inside it.
    pub fn outside(&self, at: [f32; 2]) -> f32 {
        (0..6).map(|e| self.past(e, at)).fold(f32::MIN, f32::max)
    }

    fn past(&self, e: usize, at: [f32; 2]) -> f32 {
        let [a, b] = self.side(e);
        -cross(unit(less(b, a)), less(at, a))
    }

    /// The nearest corner's distance from the middle by the furthest one's: 1 for a regular line.
    #[cfg(test)]
    pub fn evenness(&self) -> f32 {
        let far = self.corners.map(|[x, y]| x.hypot(y));
        far.into_iter().fold(f32::MAX, f32::min) / far.into_iter().fold(0., f32::max)
    }

    /// How far the line lies from the middle in a direction.
    pub fn reach(&self, way: [f32; 2]) -> f32 {
        let far = (0..6).filter_map(|e| {
            let [a, b] = self.side(e);
            let long = less(b, a);
            let open = cross(way, long);
            (open > 0.).then(|| cross(a, long) / open)
        });
        far.fold(f32::MAX, f32::min)
    }

    /// The corners of a made side as they stand along side `e`.
    pub fn bend(&self, e: usize, side: &[Corner]) -> Vec<Corner> {
        let (scale, [a, b]) = (self.scale, self.side(e));
        let [from, to, _] = self.gate(e);
        let way = unit(less(b, a));
        let out = [way[1], -way[0]];
        // At a corner two sides meet along the line that halves it.
        let half = |a: [f32; 2], b: [f32; 2]| cross(a, b) / (1. + dot(a, b));
        let (before, after) = (self.way((e + 5) % 6), self.way((e + 1) % 6));
        let mitre = [half(before, way), half(way, after)];
        let turned = |c: &Corner| c.position[1].atan2(c.position[0]);
        // Some sides have the tower of their first corner.
        let tower = side.iter().any(|c| turned(c) < -FRAC_PI_6 - 0.02);
        let slant = unit([before[0] + way[0], before[1] + way[1]]);
        let (gate, whole) = (GATE * scale, ROUND * FRAC_PI_6 * scale);
        let bent = |c: &Corner| {
            let [x, y, z] = c.position;
            let (r, a_) = (x.hypot(y), turned(c));
            let (sin, cos) = a_.sin_cos();
            // Along the wall and out from it, as the side was made.
            let [nx, ny] = [c.normal[0], c.normal[1]].map(f32::from);
            let lit = [cos * ny - sin * nx, cos * nx + sin * ny];
            let post = tower && a_ < -FRAC_PI_6 + 0.05;
            let ([x, y], lit, way, out) = if post {
                let (sin, cos) = (a_ + FRAC_PI_6).sin_cos();
                let [s, o] = [r * sin * scale, (r * cos - ROUND) * scale];
                let out = [slant[1], -slant[0]];
                let at = std::array::from_fn(|i| a[i] + s * slant[i] + o * out[i]);
                // The tower turns as one.
                let (sin, cos) = FRAC_PI_6.sin_cos();
                let lit = [cos * ny + sin * nx, cos * nx - sin * ny];
                (at, lit, slant, out)
            } else {
                let s = a_ * ROUND * scale;
                let o = (r - ROUND) * scale;
                let k = usize::from(s > 0.);
                let long = [from, to][k];
                let far = match s.abs() {
                    s if s <= gate => s,
                    s => gate + (s - gate) * (long - gate) / (whole - gate),
                };
                let near = (1. - (long - far) / (long - gate)).clamp(0., 1.);
                let far = far + near * o * mitre[k];
                let s = if s > 0. { from + far } else { from - far };
                let at = std::array::from_fn(|i| a[i] + s * way[i] + o * out[i]);
                (at, lit, way, out)
            };
            let lit = [0, 1].map(|i| (lit[0] * way[i] + lit[1] * out[i]).round() as i8);
            Corner {
                position: [x, y, z * scale],
                normal: [lit[0], lit[1], c.normal[2], c.normal[3]],
                ..*c
            }
        };
        side.iter().map(bent).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{pack, towns};

    const REACH: f32 = towns::MOST;

    fn room(reach: f32) -> Room<'static> {
        Room {
            reach,
            shut: 0,
            dry: &|_| f32::MAX,
        }
    }

    impl Walls {
        fn hexagon(scale: f32) -> Self {
            let far = REACH - EDGE;
            let corner = |k| along(FRAC_PI_6 + k as f32 * FRAC_PI_3).map(|v| v * far);
            Walls {
                corners: std::array::from_fn(corner),
                scale,
            }
        }
    }

    /// A long town, a round one, and one with nothing in it.
    fn towns() -> [Walls; 3] {
        let ring = |[w, h]: [f32; 2]| -> Vec<[f32; 2]> {
            (0..36)
                .map(|k| along(k as f32 * FRAC_PI_6 * 0.5))
                .map(|[x, y]| [w * x, h * y])
                .collect()
        };
        [
            Walls::hexagon(1.).round(&ring([21., 11.]), &room(REACH)),
            Walls::hexagon(1.1).round(&ring([24., 24.]), &room(REACH)),
            Walls::hexagon(0.9).round(&[], &room(REACH)),
        ]
    }

    /// Left to themselves all towns of one size would have the same line.
    #[test]
    fn no_two_walls_are_alike_and_few_are_regular() {
        for reach in [29., REACH] {
            let all: Vec<_> = (0..40)
                .map(|tile| Walls::mark_out(tile, 1.1, &room(reach)))
                .collect();
            assert!((1..40).all(|n| all[..n].iter().all(|w| *w != all[n])));
            let even = all.iter().map(Walls::evenness).sum::<f32>() / 40.;
            assert!(even < 0.88, "{reach}: {even}");
        }
    }

    #[test]
    fn a_wall_follows_its_town() {
        let [long, round, bare] = towns();
        assert!(long.ground() < 0.75 * round.ground());
        assert!(bare.ground() < long.ground());
        for walls in [long, round, bare] {
            assert!(walls.stands(&[]), "{walls:?}");
            for k in 0..360 {
                let way = along((k as f32).to_radians());
                let far = walls.reach(way);
                assert!(walls.outside(way.map(|v| v * far)).abs() < 0.01);
                assert!(far < REACH - EDGE + 0.01);
            }
        }
    }

    /// Every piece of every ring, bent: it stays by its line and inside the hex, and a gate keeps its shape.
    #[test]
    fn a_made_side_lies_along_a_straight_one() {
        for name in ["town-ancient", "town-modern", towns::WORKS] {
            let pack = pack::Pack::read(&pack::files(name)).unwrap();
            let rings = pack
                .models
                .iter()
                .filter(|(k, _)| name == towns::WORKS || ["wall", "gate"].contains(&k.as_str()));
            for (kind, model) in rings {
                for level in &model.levels {
                    let r = level.corners.start as usize..level.corners.end as usize;
                    let made = &pack.corners[r];
                    for walls in towns() {
                        for e in 0..6 {
                            for (c, b) in made.iter().zip(walls.bend(e, made)) {
                                let [x, y, z] = b.position;
                                let r = c.position[0].hypot(c.position[1]);
                                let off = walls.outside([x, y]) - (r - ROUND) * walls.scale;
                                assert!(off.abs() < 0.9 * walls.scale, "{kind} {off} {c:?}");
                                assert!((z - c.position[2] * walls.scale).abs() < 1e-3);
                                assert!(x.hypot(y) < REACH, "{kind}");
                                let long = |n: [i8; 4]| f32::from(n[0]).hypot(f32::from(n[1]));
                                assert!((long(c.normal) - long(b.normal)).abs() < 1.5);
                            }
                        }
                    }
                }
            }
        }
    }
}
