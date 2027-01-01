//! Loaded caravans on the roads, wherever the seat's own goods travel this turn (`caravans.rs` in the core says which way).
//!
//! A road sends one off so often that thirty Food make three times as many as ten. Each goes at its own steady pace
//! from the sender's town to the receiver's and is gone. One sets off only when its whole way will be clear of all that go
//! the same way, so that none ever has to wait on the road. They keep to the right, let one coming the other way by and go
//! round a piece that stands on the road. Nobody goes to a place that is fought over or under attack: whoever is on the way
//! there ends its trip in the nearest open town on its road, ahead or behind (`turn_back`). Only the picture knows of them.
use super::{packets::Sight, relief::smooth, scatter};
use crate::noise::{hash3, neighbor_index};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const PACK: &str = "caravans";
/// The travelling scholar and his donkey cart (`tools/art/caravans/scholar.py`).
pub const SCHOLARS: &str = "scholars";
/// How often a second they ask to be drawn. At the normal zoom that is about a point each time, and twice as often cost
/// a small graphics card too much for a map nobody touches.
pub const RATE: u8 = 12;
/// The same while a road with goods is in view and nobody is on it, so that the next one sets off. Each such frame passes
/// less than `LEAP`.
pub const WAIT: u8 = 3;
/// The seconds between two that carry one Food. Ten Food send one every 12 seconds.
const OFTEN: f32 = 120.;
/// Most cities send only 1 to 3 Food, and that has to be seen too.
const SELDOM: f32 = 30.;
/// The most on all roads together. With more goods than that every road sends fewer by the same share.
const MOST: f32 = 90.;
/// How much of the busiest stretch of road may be taken. Past that every road sends fewer by the same share, or the first
/// to leave a shared gate would leave no room for the others.
const FULL: f32 = 0.8;
/// How far right of the road's middle one keeps, and how far while another comes by.
const LANE: [f32; 2] = [0.6, 1.6];
/// The packs of the gateways it drives out of and into, a model for each age of town (`tools/art/caravans/gates.py`).
pub const GATES: &str = "caravan-gates";
/// How far behind its front a gateway cuts off what is still inside: just past the dark face there.
const DARK: f32 = 0.3;
/// How far out of a wall one stands, how near the middle of its road a house would touch it, and how deep the ground is that
/// it takes (`under_gateway` in plan.rs). All of a gateway goes by the scale of its town's houses (`towns::houses`).
pub const WALL: f32 = 1.2;
pub const WIDE: f32 = 2.5;
pub const DEEP: f32 = 3.3;
/// How far from the edge of the land in sight one begins to fade.
const FADE: f32 = 12.;
/// The third of [`super::models::Stand::tint`] for a caravan, of which only what lies between the two ends in its `tip` shows
/// (`CUT` in models.wgsl).
pub const CUT: u8 = 254;
/// Two gateways nearer to each other than this leave no road to show anybody on.
const NEAR: f32 = 10.;
/// How far from a town's middle its gateway stands at the least and at the most: where its road is straight, and before the
/// middle of the next hex.
const FRONT: [f32; 2] = [15., 62.];
/// The furthest right that a long one goes.
const WIDEST: f32 = LANE[1] + 0.4;
/// How far past a gate one that is wholly out of it gets back to its own side of the road.
const MERGE: f32 = 12.;
/// How far past a gate one leaves it free for the next, who by then finds room to pass.
const CLEAR: f32 = 10.;
/// How far before a gate it begins to turn its front to the middle of the opening.
const ALIGN: f32 = 9.;
/// How quickly the passing steering look-ahead eases in and out (share of `trail` per second).
const LOOK_RATE: f32 = 0.8;
/// Continuous-time relaxation rate (1/s) pulling the rear-axle anchor from the look-ahead point
/// back toward the load's centre, keeping steering smooth across frame rates when passing mid-turn.
const ANCHOR_RELAX: f32 = 3.45;
/// Between the middles of two that follow each other, past half the length of both.
const GAP: f32 = 1.5;
/// The longest a frame may count for: after a pause nobody jumps ahead.
const LEAP: f32 = 0.5;
/// The seconds that the next of a road keeps behind one held up while a scholar is about. Two in a bunch could not turn
/// round without running into each other.
const SPREAD: f32 = 8.;
/// How many of a road may wait for their moment to set off. With one, a road between busy ones would send too few.
const AHEAD: usize = 8;
/// How far from a town's middle one is still inside its gate, and not seen.
const SHUT: f32 = 10.;
/// How far apart the places are at which two roads are compared.
const STEP: f32 = 2.5;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// The tiles of its road, from the sender's town to the receiver's.
    pub path: Vec<u32>,
    /// Food a turn. 0 for the last where goods no longer go. One that turned round has -1, and less the slower it must go.
    pub load: i32,
    /// The sender's, 0 Ancient.
    pub era: u8,
    /// The sender's colour, for the cloth on a scholar's cart. Goods have none.
    #[serde(default)]
    pub scholar: Option<[u8; 3]>,
}

impl Route {
    /// Its model, how many units it goes in a second, and half its length.
    pub fn kind(&self) -> (&'static str, f32, f32) {
        let (model, speed, half) = match self.era {
            _ if self.scholar.is_some() => ("scholar", 3., 3.),
            0..=2 => ("packhorse", 3.5, 2.),
            3..=4 => ("wagon", 3.5, 4.6),
            5..=6 => ("lorry", 4.5, 3.6),
            _ => ("semi", 5., 4.6),
        };
        (
            model,
            speed * (1.1 + 0.1 * (self.load.min(-1) % 10) as f32),
            half,
        )
    }
}

/// How large each stands, always and everywhere: just low enough for the gateways, which are 3 high.
pub fn size(model: &str) -> f32 {
    match model {
        "packhorse" | "scholar" => 0.28,
        "wagon" => 0.35,
        "lorry" => 0.31,
        _ => 0.285,
    }
}

/// The gateway of a town of this age, 0 Ancient.
pub fn gateway(age: usize) -> &'static str {
    match age {
        0..=1 => "mud",
        2..=3 => "stone",
        4..=6 => "brick",
        _ => "concrete",
    }
}

/// This seat's routes, each along known land from one hex to the next, and the hexes nobody goes to.
pub fn read(json: &str, sight: &Sight) -> Result<(Vec<Route>, BTreeSet<u32>), String> {
    let (seat, routes, shut): (legatum_core::types::PlayerId, Vec<Route>, BTreeSet<u32>) =
        serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat || shut.iter().any(|&t| sight.tile(t).is_none()) {
        return Err("Another seat's caravans, or a fight it does not see".into());
    }
    let [w, h] = sight.size;
    let beside =
        |a: u32, b: u32| (0..6).any(|e| neighbor_index(a as usize, e, w, h) == Some(b as usize));
    for r in &routes {
        if r.load <= 0 || r.path.len() < 2 || r.path.iter().any(|&t| sight.tile(t).is_none()) {
            return Err("A caravan without a load or off the known land".into());
        }
        if !r.path.windows(2).all(|p| beside(p[0], p[1])) {
            return Err("A caravan off its road".into());
        }
    }
    Ok((routes, shut))
}

/// A road's course over the board, and how far along it each place lies.
#[derive(Clone, Debug, Default)]
struct Way {
    places: Vec<([f32; 2], f32)>,
    long: f32,
    /// From where to where each hex of the route lies.
    hexes: Vec<[f32; 2]>,
    /// The stretches inside a town, from gate to gate, where nobody shows. It begins and ends in one.
    shut: Vec<[f32; 2]>,
    gates: Vec<Gate>,
    /// The stretches on hexes out of sight, and the ends of a road that no town ends: nobody shows there.
    dark: Vec<[f32; 2]>,
    /// Where each closed hex begins, and up to where nobody hidden may come out: the far gate of its town, or its middle.
    closed: Vec<[f32; 2]>,
}

/// Where a road goes through the edge of a town.
#[derive(Clone, Copy, Debug)]
struct Gate {
    /// The town, and the hex next to it that the road comes from or goes to.
    of: [u32; 2],
    /// How far along the road its front lies.
    at: f32,
    /// Whether one goes out here.
    out: bool,
}

impl Gate {
    /// From where to where one so long goes in the middle of the road, with no room for another who comes the other way.
    fn span(&self, half: f32) -> [f32; 2] {
        let past = if self.out { [1., CLEAR] } else { [CLEAR, 1.] };
        [self.at - half - past[0], self.at + half + past[1]]
    }
}

impl Way {
    #[cfg(test)]
    fn new(points: impl IntoIterator<Item = [f32; 2]>) -> Self {
        let mut way = Self::default();
        way.extend(points);
        way
    }

    fn extend(&mut self, points: impl IntoIterator<Item = [f32; 2]>) {
        for p in points {
            let far = self.places.last().map_or(0., |(q, _)| apart(*q, p));
            if far > 0.2 || self.places.is_empty() {
                self.long += far;
                self.places.push((p, self.long));
            }
        }
    }

    /// How much of one `half` as long as it is, that has gone so far, is out of the towns: from so far behind its middle
    /// to so far before it, or nothing.
    fn out(&self, gone: f32, half: f32) -> Option<[f32; 2]> {
        let mut ends = [-half, half];
        for &[from, to] in &self.shut {
            // It comes out of a town at the front, and goes in at the back.
            if gone > (from + to) / 2. {
                ends[0] = ends[0].max(to - gone);
            } else {
                ends[1] = ends[1].min(from - gone);
            }
        }
        (ends[0] < ends[1]).then_some(ends)
    }

    fn shows(&self, gone: f32, of: &Route) -> bool {
        gone >= 0. && self.out(gone, of.kind().2 + 0.5).is_some()
    }

    /// The place of a part of one that has gone so far, and the way it goes there. Inside a town that is straight on from
    /// its gateway, whatever the road does there, so that a long one is in line with the opening before it shows.
    fn part(&self, at: f32, gone: f32) -> ([f32; 2], [f32; 2]) {
        for &[from, to] in &self.shut {
            let gate = if gone > (from + to) / 2. { to } else { from };
            if (from..to).contains(&at) && gate.is_finite() {
                let ([x, y], [a, b]) = self.on(gate);
                return ([x + (at - gate) * a, y + (at - gate) * b], [a, b]);
            }
        }
        self.on(at.clamp(0., self.long))
    }

    /// The way into the next town for one so long that has come so far, and how much of that it takes by now: all of it as
    /// its front goes in.
    fn aim(&self, gone: f32, half: f32) -> Option<([f32; 2], f32)> {
        let mut gates = self.gates.iter().filter(|g| !g.out);
        let gate = gates.find(|g| (g.at - half - ALIGN..g.at).contains(&gone))?;
        let left = (gate.at - half - gone).max(0.);
        Some((self.on(gate.at).0, 1. - smooth(0., ALIGN, left)))
    }

    /// How much of one shows here: as it leaves the land in sight it fades, always at its full size.
    fn share(&self, gone: f32) -> f32 {
        let off = |&[from, to]: &[f32; 2]| (from - gone).max(gone - to);
        smooth(0., FADE, self.dark.iter().map(off).fold(FADE, f32::min))
    }

    /// How far right of the middle one may be here: not at all in a town or its gates.
    fn room(&self, gone: f32, half: f32) -> f32 {
        let off = |&[from, to]: &[f32; 2]| (from - gone).max(gone - to) - half;
        let off = self.shut.iter().map(off).fold(MERGE, f32::min);
        smooth(0., MERGE, off) * WIDEST
    }

    /// The gates that both roads go through, one out and one in.
    fn against<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = [&'a Gate; 2]> {
        let all = self.gates.iter();
        all.flat_map(|a| other.gates.iter().map(move |b| [a, b]))
            .filter(|[a, b]| a.of == b.of && a.out != b.out)
    }

    /// How far along one at this place is, if it is on this road.
    fn near(&self, at: [f32; 2]) -> Option<f32> {
        let steps = (0..=(self.long * 4.) as usize).map(|n| n as f32 / 4.);
        let off = |&gone: &f32| apart(self.on(gone).0, at);
        (steps.min_by(|a, b| off(a).total_cmp(&off(b)))).filter(|gone| off(gone) < 1.)
    }

    fn at(&self, gone: f32) -> [f32; 2] {
        let k = self.places.partition_point(|p| p.1 < gone);
        let (Some(b), Some(a)) = (
            self.places.get(k).or(self.places.last()),
            self.places.get(k.saturating_sub(1)),
        ) else {
            return [0.; 2];
        };
        let t = ((gone - a.1) / (b.1 - a.1).max(0.01)).clamp(0., 1.);
        [0, 1].map(|n| a.0[n] + t * (b.0[n] - a.0[n]))
    }

    /// The place, and the way it goes there. A corner is cut a little, as a cart takes it.
    fn on(&self, gone: f32) -> ([f32; 2], [f32; 2]) {
        let [a, b] = [gone - 4., gone + 4.].map(|s| self.at(s.clamp(0., self.long)));
        let far = apart(a, b).max(0.01);
        // As far to either side, or those near an end of the road would close up.
        let side = gone.min(self.long - gone).clamp(0., 4.);
        let [c, d] = [gone - side, gone + side].map(|s| self.at(s.clamp(0., self.long)));
        (
            [0, 1].map(|n| (c[n] + d[n]) / 2.),
            [0, 1].map(|n| (b[n] - a[n]) / far),
        )
    }

    /// The way of one that turns round here to the left and goes back to `end`.
    fn back(&self, from: f32, bend: f32, end: f32) -> Self {
        let mut way = self.clone();
        way.gates.retain(|g| g.at < from);
        way.shut.retain(|v| v[0] < from);
        way.dark.retain(|v| v[0] < from);
        way.hexes.retain(|v| v[0] < from);
        (way.places, way.closed, way.long) = (vec![], vec![], from - 14.);
        way.extend((-14..=0).map(|n| self.at(from + n as f32)));
        let ([mut x, mut y], [a, b]) = self.on(from);
        let mut angle = b.atan2(a);
        way.extend((0..42).map(|n| {
            // A sixth of a circle to the right, five sixths to the left and a sixth to the right, ten degrees at a time.
            let by = if (6..36).contains(&n) { -10f32 } else { 10. }.to_radians();
            let (b, a) = (angle + by / 2.).sin_cos();
            (x, y) = (x + bend * by.abs() * a, y + bend * by.abs() * b);
            angle += by;
            [x, y]
        }));
        way.extend((1..=(2. * (from - end)) as usize).map(|n| self.at(from - n as f32 / 2.)));
        let far = way.long + end;
        (way.gates.iter_mut()).for_each(|g| (g.at, g.out) = (far - g.at, !g.out));
        (way.shut
            .iter_mut()
            .chain(&mut way.dark)
            .chain(&mut way.hexes))
        .for_each(|v| *v = [far - v[1], far - v[0]]);
        way
    }

    /// Whether this road still follows the same path around `gone`.
    fn same_around(&self, other: &Self, gone: f32, trail: f32) -> bool {
        if self.long <= 0. || other.long <= 0. || gone < 0. || gone > self.long.min(other.long) {
            return false;
        }
        [
            gone - trail - 8.,
            gone - trail,
            gone - trail * 0.5,
            gone,
            gone + 4.,
            gone + trail,
        ]
        .into_iter()
        .all(|s| {
            apart(
                self.at(s.clamp(0., self.long)),
                other.at(s.clamp(0., other.long)),
            ) <= 0.05
        })
    }
}

/// Rear wheel offset behind the load's centre (`tools/art/caravans`), in tabletop units.
fn trail(model: &str) -> f32 {
    let own = match model {
        "scholar" => 6.02,
        "wagon" => 2.24 * 4.4,
        "lorry" => 1.45 * 4.4,
        "semi" => 3. * 3.9,
        _ => 0.,
    };
    own * size(model)
}

fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[derive(Clone, Copy, Debug)]
struct Walker {
    route: usize,
    /// How far it is on its way. Below 0 it has yet to set off.
    gone: f32,
    /// How far it went before it came to this road, and whether its place on the road is still to be found.
    before: f32,
    moved: bool,
    at: [f32; 2],
    ahead: [f32; 2],
    /// How far right of the road's middle it keeps.
    lane: f32,
    /// Eased passing look-ahead share in `0..=1`, initialized lazily from `lane`.
    look: Option<f32>,
    /// Duration of the last advancing step, so paused redraws reuse the same steering blend.
    step: f32,
    /// Only advance the steering reference when time passes. Drawing twice at
    /// the same instant must never feed the first draw back into the second.
    previous_rear: Option<[f32; 2]>,
    rear: Option<[f32; 2]>,
}

/// One as the frame shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: [f32; 2],
    /// Radians clockwise from the east.
    pub turn: f32,
    pub model: &'static str,
    /// As in [`Route::scholar`].
    pub scholar: Option<[u8; 3]>,
    /// Units it has gone since it set off.
    pub rolled: f32,
    /// How much of it is out of the towns: from so far behind its middle to so far before it.
    pub ends: [f32; 2],
    /// How much of it shows, less than 1 near the edge of the land in sight.
    pub share: f32,
}

#[derive(Default)]
pub struct Caravans {
    routes: Vec<Route>,
    ways: Vec<Way>,
    /// The seconds between two on each route, and until the next.
    every: Vec<f32>,
    next: Vec<f32>,
    /// For two routes, how many seconds after one of the first one of the second may not set off, from and to.
    clash: Vec<Vec<Vec<[f32; 2]>>>,
    out: Vec<Walker>,
    clock: f32,
    /// Whether the roads have to be followed anew, and whether any goods were on them before.
    stale: bool,
    begun: bool,
    /// The gateways of [`Self::gates`]. The last ones stand until the roads are followed anew.
    fronts: Vec<(u32, [f32; 2], f32)>,
    /// The hexes nobody goes to, and the bridges nobody turns round on: the middle and how far each reaches from there.
    shut: BTreeSet<u32>,
    pub bridges: Vec<([f32; 2], f32)>,
    /// Counts the frames, so that all get their turn to look for a place to turn round.
    turn: usize,
}

impl Caravans {
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    /// Which of the two packs its travellers need.
    pub fn packs(&self) -> impl Iterator<Item = &'static str> + '_ {
        let any = |scholar| self.routes.iter().any(|r| r.scholar.is_some() == scholar);
        [(PACK, false), (SCHOLARS, true)]
            .into_iter()
            .filter(move |p| any(p.1))
            .map(|p| p.0)
    }

    pub fn set(&mut self, routes: Vec<Route>, shut: BTreeSet<u32>) {
        (self.stale, self.shut) = (self.stale || shut != self.shut, shut);
        if self.routes == routes {
            return;
        }
        let old = std::mem::replace(&mut self.routes, routes);
        let next = std::mem::take(&mut self.next);
        let mut ways = std::mem::take(&mut self.ways);
        // Whoever is on a road that goods still take goes on as before. On any other, or in a new era, nobody of the old
        // kind sets off any more, and those who show end their trip as they are, unless the map stands still. A scholar goes
        // on, or back, only while a road of his empire still has the part he is on, and is gone with a road that closed.
        let place: Vec<Option<usize>> = (old.iter().enumerate())
            .map(|(k, o)| {
                let same = |r: &Route| {
                    o.load >= 0
                        && r.path == o.path
                        && r.kind() == o.kind()
                        && r.scholar == o.scholar
                };
                if let Some(n) = self.routes.iter().position(same) {
                    return Some(n);
                }
                if o.scholar.is_some() {
                    let gone = (self.out.iter().find(|w| w.route == k && w.gone >= 0.))?.gone;
                    let (hexes, back) = (&ways[k].hexes, o.load < 0);
                    let hex = if back {
                        let on = hexes.iter().position(|h| h[0] <= gone);
                        on.unwrap_or(hexes.len().saturating_sub(1))
                    } else {
                        hexes.partition_point(|h| h[1] < gone)
                    };
                    let here = o.path.get(hex)?;
                    let found = self.routes.iter().enumerate().find_map(|(n, r)| {
                        let at = r.path.iter().position(|t| t == here)?;
                        // Going home, all that is left of his way has to be on the road still. Where the road now begins
                        // later he fades there, as he does where sight now ends at his hex.
                        let goes_on = if back {
                            let home = o.path[..=hex].iter().rev();
                            home.zip(r.path[..=at].iter().rev()).all(|(a, b)| a == b)
                        } else {
                            let ahead = o.path[hex..].iter().zip(&r.path[at..]);
                            ahead.take(2).all(|(a, b)| a == b)
                        };
                        (r.load > 0 && r.scholar == o.scholar && goes_on).then_some((n, at))
                    });
                    let (n, at) = found?;
                    if !back {
                        return Some(n);
                    }
                    if at < hex {
                        let end = ways[k].hexes[hex - at][1];
                        ways[k].dark.push([end, f32::INFINITY]);
                    }
                }
                let out = (self.out.iter()).any(|w| w.route == k && ways[k].shows(w.gone, o));
                (out && self.clock > 0.).then(|| {
                    self.routes.push(Route {
                        load: o.load.min(0),
                        ..o.clone()
                    });
                    self.routes.len() - 1
                })
            })
            .collect();
        self.out.retain_mut(|w| {
            let shows = ways[w.route].shows(w.gone, &old[w.route]);
            let stays = |n: &usize| shows || w.gone >= 0. && self.routes[*n].load > 0;
            let goes_on = place[w.route].filter(stays);
            w.moved = goes_on.is_some_and(|n| self.routes[n].path != old[w.route].path);
            w.route = goes_on.unwrap_or(0);
            goes_on.is_some()
        });
        self.ways = (0..self.routes.len()).map(|_| Way::default()).collect();
        self.next = vec![-1.; self.routes.len()];
        for (k, n) in place.into_iter().enumerate() {
            if let Some(n) = n {
                if let Some(way) = ways.get_mut(k).filter(|way| way.long > 0.) {
                    self.ways[n] = std::mem::take(way);
                }
                if old[k].load > 0 {
                    self.next[n] = next[k];
                }
            }
        }
        self.stale = true;
        if self.routes.is_empty() {
            self.fronts.clear();
        }
    }

    /// The roads, a town or the land have changed.
    pub fn stir(&mut self) {
        self.stale = true;
    }

    /// Another moment of the game: nobody is on the way from the last one.
    pub fn look_away(&mut self) {
        (self.out, self.begun, self.stale) = (vec![], false, true);
        self.next.fill(-1.);
    }

    /// Follow every road again, if need be. `course` gives a hex's road from one of its sides to another, or to and from
    /// the middle where it begins and ends. `edge` tells, for a town and a place on a road out of it, how much farther out
    /// its gateway has to stand: 0 where the place is clear of the town, and less where no gateway may stand any more.
    /// After that it tells how large the town's gateways are. It gives nothing for a hex without a town. `seen` tells whether one can be seen on a hex.
    pub fn lay(
        &mut self,
        course: impl Fn(u32, Option<u32>, Option<u32>) -> Vec<[f32; 2]>,
        edge: impl Fn(u32, [f32; 2]) -> Option<[f32; 2]>,
        seen: impl Fn(u32) -> bool,
    ) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let way = |r: &Route| {
            let mut way = Way::default();
            let mut towns = vec![];
            for (k, &tile) in r.path.iter().enumerate() {
                let [before, after] =
                    [k.checked_sub(1), Some(k + 1)].map(|k| k.and_then(|k| r.path.get(k).copied()));
                let whole = course(tile, before, after);
                let town = whole.first().and_then(|&p| edge(tile, p)).map(|e| e[1]);
                let start = way.long;
                if let Some(large) = town {
                    way.extend(before.iter().flat_map(|_| course(tile, before, None)));
                    towns.push((tile, way.long, [before, after], large));
                    way.extend(after.iter().flat_map(|_| course(tile, None, after)));
                } else {
                    way.extend(whole);
                    let first = before.is_none().then_some([f32::NEG_INFINITY, start]);
                    let last = after.is_none().then_some([way.long, f32::INFINITY]);
                    way.dark.extend(first.into_iter().chain(last));
                }
                way.hexes.push([start, way.long]);
                if self.shut.contains(&tile) {
                    way.closed.push([start, (start + way.long) / 2.]);
                }
                if !seen(tile) {
                    way.dark.push([start, way.long]);
                }
            }
            let largest = towns.iter().map(|t| t.3).fold(1., f32::max);
            for (tile, middle, next, large) in towns {
                let front = |k: usize| {
                    let to = next[k]?;
                    let out = [-1., 1.][k];
                    let (mut front, first) = (FRONT[0], FRONT[0] - DEEP * large);
                    for n in 0..=(2. * (FRONT[1] - first)) as usize {
                        let far = first + n as f32 / 2.;
                        let more = edge(tile, way.at(middle + out * far)).map_or(0., |e| e[0]);
                        if more < 0. {
                            front = front.min(far - 0.5);
                            break;
                        }
                        if more > 0. {
                            front = front.max(far + more);
                        }
                    }
                    let at = middle + out * front.min(FRONT[1]);
                    Some(Gate {
                        of: [tile, to],
                        at,
                        out: k == 1,
                    })
                };
                let gates = [front(0), front(1)];
                let [from, to] = [(0, f32::NEG_INFINITY), (1, f32::INFINITY)]
                    .map(|(k, none)| gates[k].map_or(none, |g| g.at + [DARK, -DARK][k] * large));
                way.gates.extend(gates.into_iter().flatten());
                way.shut.push([from, to]);
                let own = |c: &&mut [f32; 2]| c[0] <= middle && self.shut.contains(&tile);
                (way.closed.iter_mut().rfind(own).into_iter()).for_each(|c| c[1] = to);
            }
            // Two towns side by side have no road between them to show.
            for k in 1..way.shut.len() {
                let [last, next] = [way.shut[k - 1][1], way.shut[k][0]];
                if next - last < NEAR {
                    let middle = (last + next) / 2.;
                    (way.shut[k - 1][1], way.shut[k][0]) = (middle, middle);
                    let far = NEAR / 2. + DARK * largest;
                    way.gates.retain(|g| (g.at - middle).abs() > far);
                }
            }
            way
        };
        let old_ways = std::mem::replace(&mut self.ways, self.routes.iter().map(way).collect());
        self.out.retain_mut(|w| {
            // The same place on the new road.
            let Some(gone) = (!w.moved)
                .then_some(w.gone)
                .or_else(|| self.ways[w.route].near(w.at))
            else {
                return false;
            };
            w.before += w.gone - gone;
            (w.gone, w.moved) = (gone, false);
            true
        });
        for (k, r) in (self.routes.iter().enumerate()).filter(|r| r.1.load < 0) {
            let mut way = old_ways[k].clone();
            if r.scholar.is_some() {
                // He shows only on land in sight, also on his way back.
                way.dark
                    .retain(|v| v[0] == f32::NEG_INFINITY || v[1] == f32::INFINITY);
                let hidden = (r.path.iter().zip(&way.hexes)).filter(|h| !seen(*h.0));
                way.dark.extend(hidden.map(|h| *h.1));
            }
            self.ways[k] = way;
        }
        // On a map that stands still a closed road is empty.
        (self.out).retain(|w| self.clock > 0. || self.ways[w.route].closed.is_empty());
        self.stay_in();
        for w in &mut self.out {
            let trail = trail(self.routes[w.route].kind().0);
            let same = trail > 0.
                && old_ways
                    .get(w.route)
                    .is_some_and(|old| old.same_around(&self.ways[w.route], w.gone, trail));
            if !same {
                w.look = None;
                w.step = 0.;
                w.previous_rear = None;
                w.rear = None;
            }
        }
        self.fronts = self.fronts();
        // A scholar's road may be in sight on several stretches, and a fight on one closes them all.
        let roads = || self.routes.iter().zip(&self.ways);
        let barred = |r: &Route, way: &Way| {
            let his = |o: (&Route, &Way)| o.0.scholar == r.scholar && !o.1.closed.is_empty();
            !way.closed.is_empty() || r.scholar.is_some() && roads().any(his)
        };
        self.every = roads()
            .map(|(r, way)| match r.load {
                load if load > 0 && !barred(r, way) => match r.scholar {
                    // The next scholar sets off when the last is there.
                    Some(_) => (way.long / r.kind().1).max(SELDOM),
                    None => (OFTEN / load as f32).min(SELDOM),
                },
                _ => f32::INFINITY,
            })
            .collect();
        self.compare(0);
        let on_road = |((r, w), t): ((&Route, &Way), &f32)| w.long / r.kind().1 / t;
        let all: f32 = (self.routes.iter().zip(&self.ways))
            .zip(&self.every)
            .map(on_road)
            .sum();
        let fewer = (all / MOST).max(self.busiest() / FULL).max(1.);
        self.every.iter_mut().for_each(|t| *t *= fewer);
        let mut past = vec![];
        for k in 0..self.routes.len() {
            if self.every[k] == f32::INFINITY {
                self.next[k] = f32::INFINITY;
                continue;
            }
            if (0. ..f32::INFINITY).contains(&self.next[k]) {
                continue;
            }
            let (route, every) = (&self.routes[k], self.every[k]);
            let ends = [route.path[0], route.path[route.path.len() - 1]].map(|t| t as i32);
            // No two roads out of a town send at once.
            let first = every * hash3(ends[0], ends[1], 3389) as f32;
            self.next[k] = first;
            let trip = self.ways[k].long / route.kind().1;
            past.extend(
                (1..)
                    .map(|n| (first - n as f32 * every, k))
                    .take_while(|p| p.0 > -trip),
            );
        }
        // The first look finds the roads already in use. Later a new road starts from the town.
        if !self.begun {
            past.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut after = vec![f32::NEG_INFINITY; self.routes.len()];
            for (at, k) in past {
                if self.sent(k) {
                    continue;
                }
                let wait = self.clear(k, at.max(after[k]));
                after[k] = self.after(k, at, wait);
                if wait < 0. {
                    self.book(k, wait);
                }
            }
            for (next, after) in self.next.iter_mut().zip(after) {
                *next = next.max(after);
            }
        }
        self.place();
    }

    /// Find for every two routes from the `first` on when one that sets off would come too near one that goes its way.
    fn compare(&mut self, first: usize) {
        let places = |(k, (r, w)): (usize, (&Route, &Way))| -> Vec<_> {
            let from = w.places.first().map_or(0., |p| p.1) + SHUT;
            let needed = k >= first || self.every[k].is_finite();
            let seen = if needed { w.long - from - SHUT } else { 0. }.max(0.);
            (0..=(seen / STEP) as usize)
                .map(|n| from + n as f32 * STEP)
                .map(|gone| (w.on(gone), gone / r.kind().1))
                .collect()
        };
        let places: Vec<Vec<_>> = self
            .routes
            .iter()
            .zip(&self.ways)
            .enumerate()
            .map(places)
            .collect();
        let old = std::mem::take(&mut self.clash);
        let clash = |a: usize, b: usize| {
            if a.max(b) < first {
                return old[a][b].clone();
            }
            let [la, lb] = [a, b].map(|k| self.routes[k].kind().2);
            let room = la + lb + GAP;
            let mut times = vec![];
            for ((p, to), s) in &places[a] {
                let mut next = 0;
                while let Some(&[((q, on), t), ((r, then), u)]) = places[b].get(next..next + 2) {
                    let from = [q[0] - p[0], q[1] - p[1]];
                    // Places so far off are passed over together.
                    let off = from[0].abs().max(from[1].abs()) - room;
                    next += ((off / STEP) as usize).max(1);
                    if off > STEP || along(*to, on).max(along(*to, then)) < 0.2 {
                        continue;
                    }
                    // The part of the short way from q to r that is too near p.
                    let way = [r[0] - q[0], r[1] - q[1]];
                    let long = along(way, way).max(0.01);
                    let mid = -along(from, way) / long;
                    let half = mid * mid - (along(from, from) - room * room) / long;
                    let [c, d] = [-1., 1.].map(|n| (mid + n * half.max(0.).sqrt()).clamp(0., 1.));
                    if c < d {
                        times.push([s - t - d * (u - t), s - t - c * (u - t)]);
                    }
                }
            }
            // Two that go opposite ways are never in one gate together.
            for gates in self.ways[a].against(&self.ways[b]) {
                let [[from, to], [first, last]] = [(gates[0], a), (gates[1], b)].map(|(g, k)| {
                    let (_, speed, half) = self.routes[k].kind();
                    g.span(half).map(|v| v / speed)
                });
                times.push([from - last, to - first]);
            }
            times.sort_by(|a, b| a[0].total_cmp(&b[0]));
            times.dedup_by(|next, last| {
                let one = next[0] <= last[1] + 0.1;
                if one {
                    last[1] = last[1].max(next[1]);
                }
                one
            });
            times
        };
        let all = 0..self.routes.len();
        self.clash = (all.clone())
            .map(|a| all.clone().map(|b| clash(a, b)).collect())
            .collect();
    }

    /// The first moment from `wait` seconds on when one may set off and never come too near another.
    fn clear(&self, k: usize, mut wait: f32) -> f32 {
        loop {
            let from = wait;
            for o in &self.out {
                let left = -o.gone / self.routes[o.route].kind().1;
                for [a, b] in &self.clash[k][o.route] {
                    if (a..b).contains(&&(left - wait)) {
                        wait = left - a + 0.01;
                    }
                }
            }
            if wait == from {
                return wait;
            }
        }
    }

    /// Whether this is the road of a scholar whose empire has one out already. It never has two.
    fn sent(&self, k: usize) -> bool {
        let from = self.routes[k].scholar;
        from.is_some() && (self.out.iter()).any(|w| self.routes[w.route].scholar == from)
    }

    /// Whoever is on the way to a closed hex turns round where it finds room, unless the nearest open town is ahead. The last
    /// place before it must do, whoever is in the way. One that is past it drives on. In a frame all at their last place
    /// turn, or else one of the others looks for room.
    fn turn_back(&mut self) {
        self.turn += 1;
        let (all, known) = (0..self.out.len(), self.routes.len());
        let mut ready: Vec<_> = all.filter_map(|i| Some((self.turning(i)?, i))).collect();
        ready.sort_by_key(|((later, ..), i)| (*later, (i + self.turn) % self.out.len()));
        let last = ready.iter().filter(|((later, ..), _)| !later).count();
        for ((later, bend, end), i) in ready.into_iter().take(last.max(1)) {
            let w = self.out[i];
            let back = self.ways[w.route].back(w.gone + 4., bend, end);
            // The most that it may touch others, and how much slower than usual it goes.
            let (mut most, mut slow) = (if later { 1 } else { usize::MAX }, 0);
            for n in 1..if later { 2 } else { 8 } {
                let touches = self.touches(i, &back, -n, most);
                if touches < most {
                    (most, slow) = (touches, n);
                }
            }
            if slow == 0 {
                return;
            }
            let mut own = self.routes[w.route].clone();
            own.load = -slow - if most > 0 { 10 } else { 0 };
            self.out[i].route = self.routes.len();
            self.routes.push(own);
            self.ways.push(back);
            self.every.push(f32::INFINITY);
            self.next.push(f32::INFINITY);
        }
        if self.routes.len() > known {
            self.compare(known);
        }
    }

    /// For one that may turn round here: whether it can later too, how widely, and how far back it goes.
    fn turning(&self, i: usize) -> Option<(bool, f32, f32)> {
        let w = self.out[i];
        let (way, (model, _, half)) = (&self.ways[w.route], self.routes[w.route].kind());
        let n = (way.closed.iter()).position(|c| w.gone < c[0])?;
        // The nearest open town with no closed hex between.
        let reach = if n > 0 { way.closed[n - 1][0] } else { -1. }..way.closed[n][0];
        let open = |g: &&Gate| reach.contains(&g.at) && !self.shut.contains(&g.of[0]);
        let near = (way.gates.iter().filter(open)).min_by_key(|g| (g.at - w.gone).abs() as i32);
        let bend = 4.6 + 0.4 * trail(model);
        let deep = 4. + (1. + 3f32.sqrt()) * bend;
        // Out of the gateways, in sight and off the bridges.
        let fits = |gone: f32| {
            let whole = |g| way.share(g) == 1. && way.room(g, half) > 0.;
            let middle = way.at(gone + deep / 2.);
            let off = |b: &([f32; 2], f32)| apart(b.0, middle) > b.1 + deep / 2. + half;
            whole(gone) && whole(gone + deep) && self.bridges.iter().all(off)
        };
        if near.is_some_and(|g| g.at > w.gone) || !fits(w.gone) {
            return None;
        }
        // It has a few frames to look at the last place.
        let left = (reach.end - deep - half - w.gone).max(0.) as usize;
        let later = (3..=left).any(|n| fits(w.gone + n as f32));
        Some((later, bend, near.map_or(0., |g| g.at - half - 3.)))
    }

    /// How often one that takes this way from here on comes too near another. It stops counting at `most`.
    fn touches(&self, me: usize, back: &Way, load: i32, most: usize) -> usize {
        let w = &self.out[me];
        let body = |way: &Way, w: &Walker, on: f32| {
            let half = self.routes[w.route].kind().2;
            [-0.9, 0., 0.9].map(|n| {
                let ([x, y], [a, b]) = way.on(w.gone + on + n * half);
                let lane = LANE[1].min(way.room(w.gone + on, half));
                [x - b * lane, y + a * lane]
            })
        };
        let pace = self.routes[w.route].kind().1 * (1.1 + 0.1 * load as f32);
        let mut all = 0;
        for (_, o) in (self.out.iter().enumerate()).filter(|o| o.0 != me) {
            let (way, (_, speed, half)) = (&self.ways[o.route], self.routes[o.route].kind());
            let long = ((back.long - w.gone) / pace).min((way.long - o.gone) / speed);
            let mut t = 0.;
            while t < long && all < most {
                let gone = o.gone + t * speed;
                // Nothing happens before these two can be near each other.
                let far = apart(way.at(gone), back.at(w.gone + t * pace)) - 14.;
                if far <= 0. && gone >= 0. && way.out(gone, half).is_some() {
                    let [own, other] = [body(back, w, t * pace), body(way, o, t * speed)];
                    let [a, b] = [own, other].map(|v| [v[2][0] - v[0][0], v[2][1] - v[0][1]]);
                    // Past the turn those who come the other way only matter in a gateway.
                    let passes = t * pace > 45. && way.room(gone, half) > 0. && along(a, b) <= 0.;
                    let mut both = own.iter().flat_map(|p| other.map(|q| apart(*p, q)));
                    all += usize::from(!passes && both.any(|far| far < 3.2));
                }
                t += (far / (pace + speed)).max(0.5);
            }
        }
        all
    }

    /// The first moment for the next of a road, where one that was due `at` sets off only after `wait`.
    fn after(&self, k: usize, at: f32, wait: f32) -> f32 {
        if wait > at && self.routes.iter().any(|r| r.scholar.is_some()) {
            wait + self.every[k].min(SPREAD)
        } else {
            f32::NEG_INFINITY
        }
    }

    fn book(&mut self, k: usize, wait: f32) {
        let (_, speed, half) = self.routes[k].kind();
        let gone = -wait * speed;
        let mut one = Walker::new(k, gone, &self.ways[k]);
        one.lane = one.lane.min(self.ways[k].room(gone, half));
        self.out.push(one);
    }

    /// The share of the time that the busiest stretch of road, or the way out of a town, is taken.
    fn busiest(&self) -> f32 {
        let steps =
            |r: &Route| -> BTreeSet<[u32; 2]> { r.path.windows(2).map(|p| [p[0], p[1]]).collect() };
        let steps: Vec<_> = self.routes.iter().map(steps).collect();
        let mut most = 0f32;
        // None sets off any more where only the last of an earlier era are on their way.
        let sending = (0..)
            .zip(&self.routes)
            .filter(|r| self.every[r.0].is_finite());
        for (k, r) in sending {
            let (_, speed, half) = r.kind();
            let ahead = self.ways[k].on(0.).1;
            let mut gate = 0.;
            let mut gates: BTreeMap<[u32; 2], f32> = BTreeMap::new();
            let mut road = vec![0.; r.path.len() - 1];
            for (j, o) in self.routes.iter().enumerate() {
                let taken = (half + o.kind().2 + GAP) / speed / self.every[j];
                if o.path[0] == r.path[0] && along(self.ways[j].on(0.).1, ahead) >= 0. {
                    gate += taken;
                }
                for both in self.ways[k].against(&self.ways[j]) {
                    let long = |g: &Gate, r: &Route| {
                        let (_, speed, half) = r.kind();
                        let [from, to] = g.span(half);
                        (to - from) / speed
                    };
                    *gates.entry(both[0].of).or_default() +=
                        (long(both[0], r) + long(both[1], o)) / self.every[j];
                }
                for (p, sum) in r.path.windows(2).zip(&mut road) {
                    if steps[j].contains(&[p[0], p[1]]) {
                        *sum += taken;
                    }
                }
            }
            most = road
                .into_iter()
                .chain(gates.into_values())
                .fold(most.max(gate), f32::max);
        }
        most
    }

    /// The hexes on which somebody is on the way or will be.
    pub fn tiles(&self) -> impl Iterator<Item = u32> {
        let used = |k: usize| self.every[k].is_finite() || self.out.iter().any(|w| w.route == k);
        (0..)
            .zip(&self.routes)
            .filter(move |r| used(r.0))
            .flat_map(|r| r.1.path.iter().copied())
    }

    /// Every gateway in use, by its town: the middle of its front, and the way out of the town there in radians clockwise from
    /// the east.
    pub fn gates(&self) -> impl Iterator<Item = (u32, [f32; 2], f32)> {
        self.fronts.iter().copied()
    }

    fn fronts(&self) -> Vec<(u32, [f32; 2], f32)> {
        // The last counts. One that turned round knows its gateways as they were then.
        let all = (self.ways.iter().rev()).flat_map(|w| w.gates.iter().map(move |g| (w, g)));
        let own: BTreeMap<[u32; 2], _> = all
            .map(|(w, g)| {
                let (at, [a, b]) = w.on(g.at);
                (g.of, (at, if g.out { [a, b] } else { [-a, -b] }))
            })
            .collect();
        (own.into_iter())
            .map(|(of, (at, [a, b]))| (of[0], at, b.atan2(a)))
            .collect()
    }

    /// Whoever is hidden in a closed town, or in a town before a closed hex, stays there. So does one that has arrived.
    fn stay_in(&mut self) {
        self.out.retain(|w| {
            let way = &self.ways[w.route];
            let free = way.closed.iter().all(|c| w.gone >= c[1]);
            w.gone < way.long && (free || way.shows(w.gone, &self.routes[w.route]))
        });
    }

    fn place(&mut self) {
        for w in &mut self.out {
            (w.at, w.ahead) = self.ways[w.route].on(w.gone);
        }
    }

    /// Let the time up to `seconds` pass. A clock at 0 holds everyone still.
    pub fn go(&mut self, seconds: f32) {
        let passed = (seconds - self.clock).clamp(0., LEAP);
        self.clock = seconds;
        if passed == 0. || self.routes.is_empty() {
            return;
        }
        self.begun = true;
        self.next.iter_mut().for_each(|t| *t -= passed);
        // Whoever has waited longest chooses first.
        let ahead = |k: usize| {
            let booked = |w: &&Walker| w.route == k && w.gone < 0.;
            self.out.iter().filter(booked).count()
        };
        let mut due: Vec<usize> = (0..self.routes.len())
            .filter(|&k| self.next[k] <= 0. && ahead(k) < AHEAD)
            .collect();
        due.sort_by(|&a, &b| self.next[a].total_cmp(&self.next[b]));
        for k in due {
            if self.sent(k) {
                continue;
            }
            let wait = self.clear(k, 0.);
            self.book(k, wait);
            // One held up makes good the time, but never more than one round of it.
            self.next[k] = (self.next[k] + self.every[k]).max(-self.every[k]);
            self.next[k] = self.next[k].max(self.after(k, 0., wait));
        }
        self.turn_back();
        self.place();
        let before = self.out.clone();
        for w in &mut self.out {
            let (model, speed, half) = self.routes[w.route].kind();
            let wide = LANE[1] - LANE[0];
            let mut lane = LANE[0];
            for o in before.iter().filter(|o| o.gone >= 0.) {
                if along(o.ahead, w.ahead) < -0.3 {
                    let room = half + self.routes[o.route].kind().2 + GAP;
                    // Start steering before long loads meet. Stay within the bridge ramps.
                    let (early, extra) = if model == "packhorse" {
                        (1.6, 0.)
                    } else {
                        (2.5, WIDEST - LANE[1])
                    };
                    let near = 1. - smooth(room, early * room, apart(o.at, w.at));
                    lane = lane.max(LANE[0] + near * (wide + extra));
                }
            }
            lane = lane.min(self.ways[w.route].room(w.gone, half));
            let prev_look = w.look.unwrap_or_else(|| smooth(LANE[0], LANE[1], w.lane));
            w.lane += (lane - w.lane).clamp(-2. * passed, 2. * passed);
            let target_look = smooth(LANE[0], LANE[1], w.lane);
            w.look = Some(
                prev_look
                    + (target_look - prev_look).clamp(-LOOK_RATE * passed, LOOK_RATE * passed),
            );
            w.step = passed;
            w.previous_rear = w.rear;
            w.gone += passed * speed;
        }
        self.stay_in();
        for w in &mut self.out {
            // Unseen inside a town it turns to the way out.
            if !self.ways[w.route].shows(w.gone, &self.routes[w.route]) {
                (w.look, w.step, w.previous_rear, w.rear) = (None, 0., None, None);
            }
        }
        self.place();
    }

    /// Everyone on the roads, round the pieces that stand there.
    pub fn shown(&mut self, pieces: &[scatter::Stand]) -> impl Iterator<Item = Shown> {
        let (routes, ways) = (&self.routes, &self.ways);
        self.out.iter_mut().filter_map(move |w| {
            let (route, way) = (&routes[w.route], &ways[w.route]);
            let ends = way
                .out(w.gone, route.kind().2 + 0.5)
                .filter(|_| w.gone >= 0.)?;
            let share = way.share(w.gone);
            let place = |gone: f32| {
                let ([x, y], [a, b]) = way.part(gone, w.gone);
                let mut side = w.lane;
                // In a gateway there is no room to go round anyone.
                let free = (way.room(gone, route.kind().2) / WIDEST).min(1.);
                for p in pieces {
                    let to = [p.at[0] - x, p.at[1] - y];
                    let (front, across) = (along(to, [a, b]), along(to, [-b, a]));
                    // It bears out well before the stone, so that it never turns sharply.
                    let wide = p.base + 5.;
                    let near = 1. - smooth(0.6 * wide, 2.2 * wide, front.abs());
                    // On the side of the piece it is on already.
                    let clear = if across > side {
                        across - wide
                    } else {
                        across + wide
                    };
                    if (across - side).abs() < wide {
                        side += free * near * (clear - side);
                    }
                }
                [x - b * side, y + a * side]
            };
            let model = route.kind().0;
            // Keep the centre on the booked lane, including over narrow bridges.
            // Pull the rear axle behind it, letting the nose swing out on turns.
            let at = place(w.gone);
            let trail = trail(model);
            let direction = if trail > 0. {
                let look = w.look.unwrap_or_else(|| smooth(LANE[0], LANE[1], w.lane));
                let lead = trail * look;
                // Anchor the rear axle between the centre and the look-ahead target so easing
                // into a pass mid-bend turns smoothly across frame rates instead of snapping.
                let blend = (-ANCHOR_RELAX * w.step).exp();
                let back = w
                    .previous_rear
                    .unwrap_or_else(|| place(w.gone + blend * lead - trail));
                let front = place(w.gone + lead);
                let distance = apart(front, back);
                let axis = if distance > 0.01 {
                    [0, 1].map(|i| (front[i] - back[i]) / distance)
                } else {
                    w.ahead
                };
                let axis = match way.aim(w.gone, route.kind().2) {
                    Some((gate, share)) => {
                        let far = apart(gate, at).max(0.01);
                        let to = [0, 1].map(|i| (gate[i] - at[i]) / far);
                        let own = [0, 1].map(|i| axis[i] + share * (to[i] - axis[i]));
                        own.map(|v| v / own[0].hypot(own[1]).max(0.01))
                    }
                    None => axis,
                };
                let anchor = [0, 1].map(|i| at[i] + blend * (front[i] - at[i]));
                w.rear = Some([0, 1].map(|i| anchor[i] - trail * axis[i]));
                axis
            } else {
                let front = place(w.gone + 2.);
                [0, 1].map(|i| front[i] - at[i])
            };
            Some(Shown {
                at,
                turn: direction[1].atan2(direction[0]),
                model,
                scholar: route.scholar,
                rolled: w.before + w.gone,
                ends,
                share,
            })
        })
    }
}

impl Walker {
    fn new(route: usize, gone: f32, way: &Way) -> Self {
        let (at, ahead) = way.on(gone);
        Self {
            route,
            gone,
            before: 0.,
            moved: false,
            at,
            ahead,
            lane: LANE[1],
            look: None,
            step: 0.,
            previous_rear: None,
            rear: None,
        }
    }
}

fn along(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No hex is fought over.
    fn none() -> BTreeSet<u32> {
        BTreeSet::new()
    }

    /// A straight road east, hex by hex, and a second out of the same town to the south-east.
    fn course(tile: u32, _: Option<u32>, _: Option<u32>) -> Vec<[f32; 2]> {
        let far = (tile % 100) as f32 * 62.;
        let (x, y) = if tile < 100 {
            (far, 0.)
        } else {
            (0.6 * far, 0.8 * far)
        };
        vec![[x, y], [x + 1., y]]
    }

    fn route(from: u32, to: u32, load: i32, era: u8) -> Route {
        let path = if from < to {
            (from..=to).collect()
        } else {
            (to..=from).rev().collect()
        };
        Route {
            path,
            load,
            era,
            scholar: None,
        }
    }

    fn sent(c: &mut Caravans, seconds: f32) -> Vec<usize> {
        c.lay(course, |_, _| None, |_| true);
        let mut sent = vec![0; c.routes.len()];
        let from = c.clock;
        for k in 1..=(seconds * 24.) as usize {
            c.go(from + k as f32 / 24.);
            for w in c
                .out
                .iter()
                .filter(|w| w.gone > 0. && w.gone <= c.routes[w.route].kind().1 / 24. * 1.001)
            {
                sent[w.route] += 1;
            }
        }
        sent
    }

    #[test]
    fn thirty_food_send_three_for_every_one_that_ten_do() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 30, 0), route(100, 106, 10, 0)], none());
        let sent = sent(&mut c, 600.);
        assert!((147..=153).contains(&sent[0]), "{sent:?}");
        assert!((49..=51).contains(&sent[1]), "{sent:?}");
    }

    /// Two branches that leave one town by the same road, whichever is first in the list and whatever travels.
    #[test]
    fn a_busy_branch_leaves_room_for_a_quiet_one() {
        let far = |t: u32| (t % 100) as f32 * 62.;
        let fork = |t: u32, _: Option<u32>, _: Option<u32>| {
            let [x, y] = if t < 100 {
                [far(t), 0.]
            } else {
                [186. + 31. * (t / 100) as f32, 54. * (t / 100) as f32]
            };
            vec![[x, y], [x + 1., y]]
        };
        for era in [0, 3, 5, 7] {
            for busy in [0, 1] {
                let load = |k: usize| if k == busy { 30 } else { 10 };
                let branch = |k: usize, path: Vec<u32>| Route {
                    path,
                    load: load(k),
                    era,
                    scholar: None,
                };
                let mut c = Caravans::default();
                c.set(
                    vec![
                        branch(0, (0..7).collect()),
                        branch(1, vec![0, 1, 2, 3, 103, 204, 304]),
                    ],
                    none(),
                );
                c.lay(fork, |_, _| None, |_| true);
                let mut sent = [0f32; 2];
                for k in 1..=(1200 * RATE as usize) {
                    c.go(k as f32 / RATE as f32);
                    // One that has just set off has gone no farther than one step.
                    for w in &c.out {
                        let step = c.routes[w.route].kind().1 / RATE as f32;
                        sent[w.route] += f32::from(w.gone > 0. && w.gone <= step * 1.001);
                    }
                }
                let share = sent[busy] / sent[1 - busy];
                assert!((2.8..3.2).contains(&share), "era {era}: {sent:?}");
                assert!(sent[1 - busy] > 30., "era {era}: {sent:?}");
            }
        }
    }

    /// Each route's hexes a step apart from one corner to the next.
    fn paved(c: &mut Caravans, eras: u8, loads: &[(i32, &[u32])], at: impl Fn(u32) -> [f32; 2]) {
        c.set(
            (loads.iter())
                .map(|&(load, path)| Route {
                    path: path.to_vec(),
                    load,
                    era: eras,
                    scholar: None,
                })
                .collect(),
            none(),
        );
        c.lay(|t, _, _| vec![at(t)], |_, _| None, |_| true);
    }

    /// Two and three roads that join: all of them keep arriving, minute after minute.
    #[test]
    fn roads_that_join_never_jam() {
        let at = |t: u32| {
            let along = (t % 10) as f32 * 62.35;
            match t / 10 {
                0 => [500. + along, 500.],
                // From the south-west and the north-west onto the third hex of the road.
                1 => [
                    500. + 62.35 * 2. - 31.18 * (2 - t % 10) as f32,
                    500. + 54. * (2 - t % 10) as f32,
                ],
                _ => [
                    500. + 62.35 * 2. - 31.18 * (2 - t % 10) as f32,
                    500. - 54. * (2 - t % 10) as f32,
                ],
            }
        };
        let main: &[u32] = &[0, 1, 2, 3, 4, 5, 6];
        let south: &[u32] = &[10, 11, 2, 3, 4, 5, 6];
        let north: &[u32] = &[20, 21, 2, 3, 4, 5, 6];
        for era in [0, 3, 5, 7] {
            for loads in [
                vec![(30, main), (10, south)],
                vec![(10, main), (30, south)],
                vec![(20, main), (20, south), (20, north)],
                vec![(20, south), (10, north), (30, main)],
            ] {
                let mut c = Caravans::default();
                paved(&mut c, era, &loads, at);
                let mut arrived = vec![[0; 6]; loads.len()];
                for k in 1..=(1200 * RATE as usize) {
                    // Whoever reaches the end of its road in this step.
                    for w in &c.out {
                        let step = c.routes[w.route].kind().1 / RATE as f32;
                        if w.gone + step >= c.ways[w.route].long {
                            arrived[w.route][(k - 1) / (200 * RATE as usize)] += 1;
                        }
                    }
                    c.go(k as f32 / RATE as f32);
                    for (i, a) in c.out.iter().enumerate() {
                        for b in &c.out[i + 1..] {
                            // On the road they share, past the join.
                            if k > 1200 && a.gone.min(b.gone) > 160. {
                                let far = apart(a.at, b.at);
                                let long = c.routes[a.route].kind().2 + c.routes[b.route].kind().2;
                                assert!(far > long * 0.9, "{far} of {long}, era {era}, {loads:?}");
                            }
                        }
                    }
                }
                for a in &arrived {
                    assert!(a[1..].iter().all(|&n| n > 0), "era {era}: {arrived:?}");
                }
            }
        }
    }

    const SIZE: i32 = 9;

    /// Some routes between six towns on a grown tree of roads.
    fn network(seed: i32) -> Vec<Route> {
        let near = |t: u32| (0..6).filter_map(move |e| neighbor_index(t as usize, e, SIZE, SIZE));
        let mut n = 0;
        let mut roll = |most: usize| {
            n += 1;
            (hash3(seed, n, 77) as f32 * most as f32) as usize % most
        };
        let all = (SIZE * SIZE) as usize;
        let mut up = vec![None; all];
        let mut reached = vec![roll(all) as u32];
        while reached.len() < all {
            let from = reached[roll(reached.len())];
            let free: Vec<_> = near(from)
                .filter(|t| !reached.contains(&(*t as u32)))
                .collect();
            if !free.is_empty() {
                let next = free[roll(free.len())];
                up[next] = Some(from);
                reached.push(next as u32);
            }
        }
        let home = |t: usize| -> Vec<u32> {
            std::iter::successors(Some(t as u32), |&t| up[t as usize]).collect()
        };
        let towns = [0; 6].map(|_| roll(all));
        let mut routes: Vec<Route> = vec![];
        for _ in 0..3 + roll(8) {
            let (a, b) = (home(towns[roll(6)]), home(towns[roll(6)]));
            let up = a.iter().position(|t| b.contains(t)).unwrap();
            let down = b.iter().position(|t| *t == a[up]).unwrap();
            let path: Vec<u32> = a[..=up]
                .iter()
                .chain(b[..down].iter().rev())
                .copied()
                .collect();
            let era = [0, 3, 5, 7][if seed % 2 == 0 {
                seed as usize / 2 % 4
            } else {
                roll(4)
            }];
            if path.len() > 2 && routes.iter().all(|r| r.path != path) {
                routes.push(Route {
                    path,
                    load: 1 + roll(30) as i32,
                    era,
                    scholar: None,
                });
            }
        }
        routes
    }

    fn middle(t: u32, _: Option<u32>, _: Option<u32>) -> Vec<[f32; 2]> {
        let [x, y] = crate::geom::center(t as i32 % SIZE, t as i32 / SIZE);
        vec![[x, y]]
    }

    /// Any roads at all, six towns on a grown tree of them: nobody runs into another, and every town keeps sending.
    #[test]
    fn on_any_roads_all_goods_arrive() {
        for seed in 0..60 {
            let mut c = Caravans::default();
            c.set(network(seed), none());
            c.lay(middle, |_, _| None, |_| true);
            let mut sent = vec![[0; 3]; c.routes.len()];
            for k in 0..900 * 4 {
                c.go(k as f32 / 4.);
                let out: Vec<_> = c.out.iter().filter(|w| w.gone > 0.).collect();
                for (i, a) in out.iter().enumerate() {
                    let (_, speed, half) = c.routes[a.route].kind();
                    sent[a.route][k / 1200] += usize::from(a.gone <= speed / 4. * 1.001);
                    for b in &out[i + 1..] {
                        let far = apart(a.at, b.at) / (half + c.routes[b.route].kind().2);
                        let left = |w: &Walker| w.gone.min(c.ways[w.route].long - w.gone);
                        let seen = left(a).min(left(b));
                        let clear = far > 0.9 || along(a.ahead, b.ahead) < 0.5;
                        assert!(clear || seen < SHUT + STEP, "{seed}: {far}");
                    }
                }
            }
            assert!(
                sent.iter().flatten().all(|&n| n > 0),
                "{seed}: {sent:?} {:?}",
                c.every
            );
        }
    }

    /// Two that are due at the same moment out of one gate, anywhere on the map, do not leave as one.
    #[test]
    fn one_at_a_time_through_a_gate() {
        let mut c = Caravans::default();
        let at = |t: u32| [500. + 62.35 * (t % 10) as f32, 500. + 54. * (t / 10) as f32];
        paved(&mut c, 3, &[(10, &[0, 1, 2, 3]), (10, &[0, 1, 2, 12])], at);
        c.out.clear();
        c.next = vec![0.05; 2];
        (1..60).for_each(|k| c.go(k as f32 / 12.));
        let gone: Vec<f32> = c.out.iter().map(|w| w.gone).collect();
        assert_eq!(gone.len(), 2);
        assert!((gone[0] - gone[1]).abs() > 2. * 4.6, "{gone:?}");
    }

    #[test]
    fn a_small_load_is_seen_and_a_great_one_stays_within_bounds() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 1, 0)], none());
        assert!(sent(&mut c, 160.)[0] >= 2);
        let mut c = Caravans::default();
        c.set(
            (0..40)
                .map(|k| route(100 * k, 100 * k + 9, 60, 7))
                .collect(),
            none(),
        );
        c.lay(
            |t, _, _| vec![[(t % 100) as f32 * 62., (t / 100) as f32 * 50.]],
            |_, _| None,
            |_| true,
        );
        assert!(c.out.len() <= MOST as usize + 40, "{}", c.out.len());
    }

    #[test]
    fn nobody_runs_into_another_on_the_same_road() {
        let mut c = Caravans::default();
        // Horses and faster lorries share a road, and more come the other way.
        c.set(
            vec![route(0, 8, 40, 0), route(2, 8, 40, 6), route(8, 0, 40, 6)],
            none(),
        );
        c.lay(course, |_, _| None, |_| true);
        let mut far = false;
        for k in 1..4000 {
            c.go(k as f32 / 24.);
            far |= c.out.iter().any(|w| w.route == 0 && w.gone > 400.);
            if k < 1500 {
                continue;
            }
            for (i, a) in c.out.iter().enumerate() {
                for b in &c.out[i + 1..] {
                    let far = apart(a.at, b.at);
                    let long = c.routes[a.route].kind().2 + c.routes[b.route].kind().2;
                    let left = |w: &Walker| w.gone.min(c.ways[w.route].long - w.gone);
                    if left(a).min(left(b)) < SHUT {
                        continue;
                    }
                    if along(a.ahead, b.ahead) > 0. {
                        assert!(far > long * 0.9, "{far} of {long} at {k}");
                    } else if far < 2. && a.gone.min(b.gone) >= 0. {
                        assert!(a.lane + b.lane > 2.8, "{} {}", a.lane, b.lane);
                    }
                }
            }
        }
        assert!(far);
    }

    #[test]
    fn a_new_turn_leaves_those_on_the_road_and_a_lost_road_empties() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 10, 0), route(100, 106, 30, 0)], none());
        c.lay(course, |_, _| None, |_| true);
        c.go(0.4);
        let on = |c: &Caravans, path: u32| -> Vec<f32> {
            let mine = |w: &&Walker| c.routes[w.route].path[0] == path && w.gone >= 0.;
            c.out.iter().filter(mine).map(|w| w.gone).collect()
        };
        let before = [on(&c, 0), on(&c, 100)];
        assert!(before.iter().all(|b| !b.is_empty()));
        c.set(vec![route(100, 106, 20, 0), route(200, 203, 30, 0)], none());
        c.lay(course, |_, _| None, |_| true);
        assert_eq!([on(&c, 0), on(&c, 100)], before);
        assert!(on(&c, 200).is_empty(), "a new road starts from its town");
        // Nobody sets off any more, and the last ones end their trip.
        c.set(vec![], none());
        c.lay(course, |_, _| None, |_| true);
        assert_eq!([on(&c, 0), on(&c, 100)], before);
        for k in 1..=130 * 24 {
            c.go(0.4 + k as f32 / 24.);
        }
        assert!(c.out.is_empty() && c.tiles().next().is_none());
    }

    /// Lets time pass and watches everyone in view: each goes on from where it was a moment ago at its own size, and
    /// comes and goes only a little at a time through a gate, or faded at the edge of the land in sight.
    struct Watch {
        last: Vec<Shown>,
        now: f32,
    }

    impl Watch {
        fn new(c: &mut Caravans, now: f32) -> Self {
            c.go(now);
            let last = c.shown(&[]).collect();
            Self { last, now }
        }

        fn run(&mut self, c: &mut Caravans, seconds: f32, mut each: impl FnMut(&[Shown])) {
            for _ in 0..(seconds * 12.) as usize {
                self.now += 1. / 12.;
                c.go(self.now);
                let next: Vec<Shown> = c.shown(&[]).collect();
                let far = 1.;
                let long = |s: &Shown| (s.ends[1] - s.ends[0]) * s.share;
                let mut left: Vec<&Shown> = next.iter().collect();
                for a in &self.last {
                    let near = |b: &&Shown| {
                        a.model == b.model
                            && apart(a.at, b.at) < far
                            && (a.turn - b.turn).cos() > 0.9
                            && (b.rolled - a.rolled).abs() < far
                    };
                    match left.iter().position(near) {
                        Some(k) => {
                            let b = left.swap_remove(k);
                            assert!((long(a) - long(b)).abs() < 1.5, "{a:?} to {b:?}");
                        }
                        None => assert!(long(a) < 1.5, "gone in plain sight: {a:?}, now {next:?}"),
                    }
                }
                for b in left {
                    assert!(
                        long(b) < 1.5,
                        "out of nowhere: {b:?}, before {:?}",
                        self.last
                    );
                }
                each(&next);
                self.last = next;
            }
        }
    }

    const PAIR: [(u32, f32); 2] = [(0, 20.), (5, 20.)];

    /// Both ways along the road of [`spoke`] between two towns, after a while.
    fn pair(era: u8, shut: &[u32]) -> (Caravans, Watch) {
        let mut c = Caravans::default();
        let both = vec![route(0, 5, 12, era), route(5, 0, 12, era)];
        c.set(both, none());
        c.lay(spoke, towns(&PAIR), |_| true);
        let mut watch = Watch::new(&mut c, 1.);
        watch.run(&mut c, 100., |_| ());
        close(&mut c, shut);
        (c, watch)
    }

    fn close(c: &mut Caravans, shut: &[u32]) {
        let live = c.routes.iter().filter(|r| r.load > 0).cloned().collect();
        c.set(live, shut.iter().copied().collect());
        c.lay(spoke, towns(&PAIR), |_| true);
    }

    /// Twelve hexes of road with towns at `all`, closed at `shut` after a while. `each` then sees everyone for `seconds`.
    fn besieged(
        era: u8,
        all: &[(u32, f32)],
        shut: &[u32],
        bridges: &[([f32; 2], f32)],
        mut each: impl FnMut(&Caravans, &[Shown]),
    ) -> (Caravans, Watch) {
        let mut c = Caravans {
            bridges: bridges.to_vec(),
            ..Default::default()
        };
        let far = all.last().unwrap().0;
        c.set(vec![route(0, far, 6, era)], none());
        c.lay(spoke, towns(all), |_| true);
        let mut watch = Watch::new(&mut c, 1.);
        watch.run(&mut c, 260., |_| ());
        c.set(vec![route(0, far, 6, era)], shut.iter().copied().collect());
        c.lay(spoke, towns(all), |_| true);
        for _ in 0..(200 * 12) {
            watch.run(&mut c, 0.09, |_| ());
            each(&c, &watch.last);
        }
        (c, watch)
    }

    const EVERY: [u8; 4] = [0, 3, 5, 8];

    /// Whoever is on the way to a fight goes to the nearest open town on its road, ahead or behind, and its trip ends there.
    #[test]
    fn each_goes_to_the_nearest_open_town() {
        for era in EVERY {
            for (town, all) in [
                (4, [(0, 20.), (4, 20.), (12, 20.)]),
                (8, [(0, 20.), (8, 20.), (12, 20.)]),
            ] {
                let at = town as f32 * 62.;
                let mut turned = BTreeSet::new();
                let mut arrive = [0; 2];
                let mut last = vec![];
                let (c, _) = besieged(era, &all, &[12], &[], |c, all| {
                    assert!(all.iter().all(|s| s.at[0] < 724.), "{all:?}");
                    for w in &c.out {
                        if c.routes[w.route].load < 0 && turned.insert(w.route) {
                            // It has the farther town behind it only if that is on the way to the nearer.
                            let x = w.at[0];
                            assert!(x < at / 2. + 2. || x > at + 20., "era {era}, {town}: {w:?}");
                        }
                    }
                    let gone = |s: &&Shown| !all.iter().any(|o: &Shown| apart(o.at, s.at) < 1.);
                    for s in last.iter().filter(gone) {
                        let [home, middle] = [0., at].map(|x| (s.at[0] - x).abs() < 28.);
                        assert!(home != middle, "neither town: {s:?}");
                        arrive[usize::from(middle)] += 1;
                    }
                    last = all.to_vec();
                });
                assert!(
                    turned.len() > 1 && arrive[1] > turned.len() / 2,
                    "{era}: {arrive:?}"
                );
                assert!(arrive[0] > 0 || town == 4, "{era}: {arrive:?}");
                assert!(c.out.is_empty(), "all have arrived");
            }
        }
    }

    /// With the sender's town under attack too they go home anyway.
    #[test]
    fn with_no_open_town_they_go_home() {
        for era in EVERY {
            let mut left = f32::INFINITY;
            let (c, _) = besieged(era, &PAIR, &[0, 5], &[], |_, all| {
                assert!(all.iter().all(|s| s.at[0] < 290.), "{all:?}");
                left = all.iter().fold(left, |m, s| m.min(s.at[0]));
            });
            assert!(c.out.is_empty() && left < 24., "era {era}: {left}");
            // Nor does anyone end its trip in a closed town on the way home.
            let (mut far, mut through) = (BTreeSet::new(), false);
            besieged(
                era,
                &[(0, 20.), (4, 20.), (8, 20.)],
                &[4, 8],
                &[],
                |c, _| {
                    for w in c.out.iter().filter(|w| c.routes[w.route].load < 0) {
                        if w.at[0] > 280. {
                            far.insert(w.route);
                        }
                        through |= w.at[0] < 200. && far.contains(&w.route);
                    }
                },
            );
            assert!(through, "era {era}");
        }
    }

    /// No turn touches a bridge or a gateway, nobody ever stands still, and one that is in the gateway goes in.
    #[test]
    fn they_turn_only_on_open_road() {
        for era in EVERY {
            for at in [150., 186., 240., 262.] {
                let bridge = ([at, 0.], 9.5);
                let half = route(0, 1, 1, era).kind().2;
                let mut last: Vec<(usize, f32)> = vec![];
                let mut turned = 0;
                besieged(era, &PAIR, &[5], &[bridge], |c, all| {
                    for (k, gone) in &last {
                        let now = c
                            .out
                            .iter()
                            .filter(|w| w.gone > *gone + 0.2 && w.gone < gone + 1.);
                        let on = |w: &Walker| w.route == *k || c.routes[w.route].load < 0;
                        let ended = |w: &&Way| *gone + 1. > w.long;
                        assert!(
                            now.clone().any(on)
                                || c.ways.get(*k).iter().any(ended)
                                || *gone < 21.
                                || !c.ways[*k].closed.is_empty() && *gone > 285.,
                            "{k} {gone} {:?}",
                            c.out
                        );
                    }
                    last = c
                        .out
                        .iter()
                        .filter(|w| w.gone >= 0.)
                        .map(|w| (w.route, w.gone))
                        .collect();
                    for s in all.iter().filter(|s| s.turn.sin().abs() > 0.5) {
                        turned += 1;
                        let [x, _] = s.at;
                        assert!(
                            (x - at).abs() > 9.5 && x > 20. + half && x < 290. - half,
                            "{s:?}"
                        );
                    }
                });
                assert!(turned > 0, "era {era}, bridge at {at}");
            }
        }
    }

    /// On a full road all look for room at once. Those at their last place still turn in time.
    #[test]
    fn on_a_full_road_nobody_misses_the_last_place() {
        for n in 0..12 {
            let mut c = Caravans::default();
            let mut now = 0.;
            for (shut, seconds) in [(none(), 250. + n as f32 / 4.), ([12].into(), 5.)] {
                c.set(vec![route(0, 12, 60, 0)], shut);
                c.lay(spoke, towns(&[(0, 20.), (12, 20.)]), |_| true);
                for _ in 0..(seconds * 12.) as usize {
                    now += 1. / 12.;
                    c.go(now);
                }
            }
            // The last place is about 694 along. Those past it when the town closed have gone 17 more.
            let missed =
                |w: &&Walker| c.routes[w.route].load > 0 && (696. ..709.).contains(&w.gone);
            assert!(
                c.routes.len() > 1 && !c.out.iter().any(|w| missed(&w)),
                "{n}: {:?}",
                c.out
            );
        }
    }

    /// Those who leave the closed town drive away, and nobody new comes out. When it opens again trade starts again, and
    /// those going home finish that trip.
    #[test]
    fn leaving_goes_on_and_an_opened_town_trades_again() {
        for era in EVERY {
            for shut in [0, 5] {
                let (mut c, mut watch) = pair(era, &[shut]);
                let x = shut as f32 * 62.;
                let away = |s: &&Shown| (s.turn.cos() > 0.) == (shut == 0);
                let leaving = watch.last.iter().filter(away).count();
                assert!(leaving > 1);
                // Whoever is still inside the open town stays in.
                let least = |all: &[Shown]| {
                    let coming = all.iter().filter(|s| (s.turn.cos() > 0.) != (shut == 0));
                    coming.fold(f32::INFINITY, |m, s| m.min(s.rolled))
                };
                let first = least(&watch.last);
                watch.run(&mut c, 10., |all| assert!(least(all) >= first, "{all:?}"));
                watch.run(&mut c, 10., |all| {
                    // Not out of the open town either.
                    let new = |s: &Shown| match s.turn.cos() > 0. {
                        true => s.at[0] < 30.,
                        false => s.at[0] > 280.,
                    };
                    assert!(!all.iter().any(new), "era {era}: {all:?}");
                });
                let back = |c: &Caravans| -> Vec<usize> {
                    let of = |w: &Walker| (&c.ways[w.route], &c.routes[w.route]);
                    let on = c
                        .out
                        .iter()
                        .filter(|w| of(w).1.load < 0 && of(w).0.shows(w.gone, of(w).1));
                    on.map(|w| w.route).collect()
                };
                let mut home = back(&c);
                assert!(!home.is_empty(), "era {era}");
                close(&mut c, &[]);
                assert_eq!(back(&c).len(), home.len());
                let mut there = 0;
                watch.run(&mut c, 150., |all| {
                    there = there.max(all.iter().filter(|s| (s.at[0] - x).abs() < 40.).count());
                });
                home = back(&c);
                assert!(home.is_empty() && there > 0, "era {era}: {there} {home:?}");
            }
        }
    }

    /// Whoever is hidden in a closed town when the fight begins stays in, however far out its gates stand, also in a town that
    /// the road only passes through, and in an open town with the fight right behind its gate.
    #[test]
    fn nobody_hidden_comes_out_of_a_closed_town() {
        for era in EVERY {
            for (towns_on, shut, town) in [
                ([(0, 40.), (12, 20.)], 0, 0.),
                ([(4, 40.), (12, 20.)], 4, 248.),
                ([(4, 45.), (12, 20.)], 5, 248.),
            ] {
                let mut hidden = 0;
                for n in 0..8 {
                    let mut c = Caravans::default();
                    let mut now = 1.;
                    let mut first = f32::INFINITY;
                    for shut in [none(), [shut].into()] {
                        c.set(vec![route(0, 12, 60, era)], shut);
                        c.lay(spoke, towns(&towns_on), |_| true);
                        if c.ways[0].closed.is_empty() {
                            for _ in 0..1000 + n {
                                now += 0.25;
                                c.go(now);
                                hidden += (c.out.iter())
                                    .filter(|w| (town + 10. ..town + 36.).contains(&w.gone))
                                    .count();
                            }
                            // The one that left last before the attack.
                            let out = c.shown(&[]).filter(|s| s.at[0] > town);
                            first = out.fold(first, |m, s| m.min(s.rolled));
                            continue;
                        }
                        for _ in 0..80 {
                            now += LEAP;
                            c.go(now);
                            let new = |s: &Shown| s.at[0] > town && s.rolled < first;
                            let new: Vec<_> = c.shown(&[]).filter(new).collect();
                            assert!(new.is_empty(), "era {era}, {town}, {n}: {new:?}");
                        }
                    }
                    assert!(first < town + 200., "{first}");
                }
                assert!(hidden > 0);
            }
        }
    }

    /// One that is on a hex as a battle begins there drives on and out of it.
    #[test]
    fn one_in_the_battle_drives_on_out_of_it() {
        for era in EVERY {
            let mut c = Caravans::default();
            for shut in [none(), [6].into()] {
                c.set(vec![route(0, 12, 6, era)], shut);
                c.lay(spoke, towns(&[(0, 20.), (12, 20.)]), |_| true);
            }
            // The hex lies from 341 to 403.
            c.out = [342., 346., 350.]
                .map(|gone| Walker::new(0, gone, &c.ways[0]))
                .into();
            for k in 1..=20 * 12 {
                c.go(k as f32 / 12.);
            }
            let out = |w: &Walker| w.route == 0 && w.gone > 403.;
            assert!(c.out.len() == 3 && c.out.iter().all(out), "{:?}", c.out);
        }
    }

    /// Three that reach their last place in the same slow frame all turn there.
    #[test]
    fn all_at_their_last_place_turn_in_one_frame() {
        let on = |t: u32| [(t % 100) as f32 * 62., (t / 100) as f32 * 200.];
        let course = |t: u32, before: Option<u32>, after: Option<u32>| -> Vec<[f32; 2]> {
            let side = |to: Option<u32>| to.map(|to| [0, 1].map(|n| (on(t)[n] + on(to)[n]) / 2.));
            let ends = [side(before), Some(on(t)), side(after)];
            ends.into_iter().flatten().collect()
        };
        let edge = |t: u32, [x, _]: [f32; 2]| {
            t.is_multiple_of(5)
                .then(|| [(20. - (x - on(t)[0]).abs()).max(0.), 1.])
        };
        for era in EVERY {
            let mut c = Caravans::default();
            let roads = (0..3)
                .map(|n| route(n * 100, n * 100 + 5, 1, era))
                .collect();
            c.set(roads, [5, 105, 205].into());
            c.lay(course, edge, |_| true);
            let at = |c: &mut Caravans, gone: f32| {
                c.out = (0..3).map(|k| Walker::new(k, gone, &c.ways[k])).collect();
            };
            let mut last = 310.;
            at(&mut c, last);
            while c.turning(0).is_none() {
                last -= 0.25;
                at(&mut c, last);
            }
            assert!(!c.turning(0).unwrap().0 && last > 200., "{last}");
            c.go(LEAP);
            let turned = c.out.iter().filter(|w| c.routes[w.route].load < 0);
            assert_eq!(turned.count(), 3, "era {era}: {:?}", c.out);
        }
    }

    /// Whether the bodies of two touch, each as long and as wide as its model.
    fn touch(a: &Shown, b: &Shown) -> bool {
        let body = |s: &Shown| match s.model {
            "packhorse" => [1.95, 1.05],
            "wagon" => [4.55, 1.41],
            "lorry" => [3.4, 1.41],
            _ => [4.5, 1.17],
        };
        let axes = |s: &Shown| {
            let (sin, cos) = s.turn.sin_cos();
            [[cos, sin], [-sin, cos]]
        };
        let to = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
        let reach = |s: &Shown, on: [f32; 2]| -> f32 {
            (0..2)
                .map(|k| body(s)[k] * along(axes(s)[k], on).abs())
                .sum()
        };
        let mut all = axes(a).into_iter().chain(axes(b));
        all.all(|on| along(to, on).abs() < reach(a, on) + reach(b, on) - 0.05)
    }

    /// The course the ground paints for such roads.
    fn painted(routes: &[Route]) -> impl Fn(u32, Option<u32>, Option<u32>) -> Vec<[f32; 2]> {
        let side = |t: u32, to: u32| {
            (0..6).find(|&e| neighbor_index(t as usize, e, SIZE, SIZE) == Some(to as usize))
        };
        let mut bits = BTreeMap::<u32, u8>::new();
        for p in routes.iter().flat_map(|r| r.path.windows(2)) {
            *bits.entry(p[0]).or_default() |= 1 << side(p[0], p[1]).unwrap();
            *bits.entry(p[1]).or_default() |= 1 << side(p[1], p[0]).unwrap();
        }
        move |t, before, after| {
            let way = |to| {
                let e = side(t, to).unwrap();
                super::super::bridges::course(t as usize, SIZE, bits[&t], e, None, [0.; 2])
            };
            let mut whole = before.map(way).unwrap_or_default();
            if before.is_none() || bits[&t].count_ones() != 2 {
                whole.extend(after.map(way).into_iter().flatten().rev());
            }
            whole
        }
    }

    /// Fights come and go all over a net of roads: whoever turns round touches nobody, unless it had to turn at the last
    /// place before the closed hex. `share` thins out the goods.
    fn turns(share: i32, seeds: std::ops::Range<i32>) -> [usize; 4] {
        let [mut free, mut forced] = [0; 2];
        let [mut hit, mut bumped] = [BTreeSet::new(), BTreeSet::new()];
        for seed in seeds {
            let mut routes = network(seed);
            routes
                .iter_mut()
                .for_each(|r| r.load = (r.load / share).max(1));
            let all: Vec<u32> = routes.iter().flat_map(|r| r.path.clone()).collect();
            let mut c = Caravans::default();
            for turn in 0..12 {
                let pick = |n| all[(hash3(seed, turn * 3 + n, 11) * all.len() as f64) as usize];
                c.set(routes.clone(), (0..turn % 3).map(pick).collect());
                c.lay(painted(&routes), |_, _| None, |_| true);
                let mut known = c.routes.len();
                for k in 1..=60 * 6 {
                    c.go((turn * 60) as f32 + k as f32 / 6.);
                    let new = &c.routes[known..];
                    free += new.iter().filter(|r| (-9..0).contains(&r.load)).count();
                    forced += new.iter().filter(|r| r.load < -10).count();
                    known = c.routes.len();
                    let all: Vec<Shown> = c.shown(&[]).collect();
                    // How it turned, and whether it is still about it.
                    let of = |s: &Shown| {
                        let w = c.out.iter().find(|w| w.gone == s.rolled).unwrap();
                        let turns = w.gone < c.ways[w.route].places[0].1 + 62.;
                        (w.route, c.routes[w.route].load, turns)
                    };
                    for (i, a) in all.iter().enumerate() {
                        for b in &all[i + 1..] {
                            if apart(a.at, b.at) > 9.5 || a.share.min(b.share) < 0.9 || !touch(a, b)
                            {
                                continue;
                            }
                            let pair = [of(a), of(b)];
                            let had_to = pair.iter().any(|p| p.1 < -10);
                            for (route, load, _) in pair.iter().filter(|p| p.2 || p.1 < -10) {
                                if *load < -10 {
                                    bumped.insert((seed, turn, *route));
                                } else if *load < 0 && !had_to {
                                    hit.insert((seed, turn, *route));
                                }
                            }
                        }
                    }
                }
            }
        }
        [free, hit.len(), forced, bumped.len()]
    }

    #[test]
    fn whoever_turns_round_touches_nobody() {
        std::thread::scope(|s| {
            let all: Vec<_> = [(3, 0..15), (3, 15..30), (1, 0..15), (1, 15..30)]
                .into_iter()
                .map(|(share, seeds)| s.spawn(move || (share, turns(share, seeds))))
                .collect();
            for (share, [free, hit, forced, _]) in all.into_iter().map(|t| t.join().unwrap()) {
                assert!(
                    free > 300 && hit * 30 < free,
                    "{share}: {hit} of {free} touch another"
                );
                let most = if share == 3 { 12 } else { 2 };
                assert!(forced * most < free, "{share}: {forced} forced, {free} not");
            }
        });
    }

    /// A road that is cut, or a load that goes another way, takes nobody off the old road, and nobody new comes out.
    #[test]
    fn a_dropped_road_lets_the_last_ones_arrive() {
        let (mut c, mut watch) = pair(3, &[]);
        let least = |all: &[Shown]| all.iter().fold(f32::INFINITY, |m, s| m.min(s.rolled));
        let first = least(&watch.last);
        // One is just about to come out.
        c.out.push(Walker::new(0, 13., &c.ways[0]));
        c.set(vec![], none());
        c.lay(spoke, towns(&PAIR), |_| true);
        assert!(!c.is_empty());
        watch.run(&mut c, 120., |all| assert!(least(all) >= first, "{all:?}"));
        assert!(c.out.is_empty());
    }

    /// Without animations nobody can finish a trip, so a road that goods no longer take is empty at once.
    #[test]
    fn on_a_still_map_a_dropped_road_is_empty() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 5, 12, 0)], none());
        c.lay(spoke, towns(&PAIR), |_| true);
        c.go(0.);
        assert!(c.shown(&[]).count() > 1);
        c.set(vec![], none());
        assert!(c.is_empty() && c.out.is_empty());
        c.set(vec![route(5, 0, 12, 0)], none());
        c.lay(spoke, towns(&PAIR), |_| true);
        assert!(c.shown(&[]).count() > 1, "and a new one is in use at once");
    }

    /// Nor does a road fill up there as it is closed and opened again.
    #[test]
    fn on_a_still_map_an_opened_road_has_as_many_as_before() {
        let mut c = Caravans::default();
        let mut many = vec![];
        for shut in [&[][..], &[5], &[], &[5], &[]] {
            c.set(vec![route(0, 5, 12, 0)], shut.iter().copied().collect());
            c.lay(spoke, towns(&PAIR), |_| true);
            c.go(0.);
            many.push(c.out.len());
        }
        assert!(
            many[0] > 1 && many == [many[0], 0, many[0], 0, many[0]],
            "{many:?}"
        );
    }

    /// An earlier turn has its own traffic, not the lorries of the later one.
    #[test]
    fn an_earlier_turn_has_nobody_of_a_later_one() {
        let (mut c, _) = pair(6, &[5]);
        c.look_away();
        c.set(vec![route(0, 5, 12, 0)], none());
        c.lay(spoke, towns(&PAIR), |_| true);
        let seen: Vec<Shown> = c.shown(&[]).collect();
        assert!(
            seen.len() > 1 && seen.iter().all(|s| s.model == "packhorse"),
            "{seen:?}"
        );
        // The same roads are in use at once too.
        c.look_away();
        c.lay(spoke, towns(&PAIR), |_| true);
        assert_eq!(c.shown(&[]).count(), seen.len());
    }

    /// Longer wagons take the place of packhorses, or faster lorries that of wagons, only as they set off.
    #[test]
    fn a_new_era_leaves_no_convoy_in_a_heap() {
        for (before, after) in [(2, 3), (4, 5), (6, 7)] {
            let mut c = Caravans::default();
            c.set(vec![route(0, 9, 40, before)], none());
            c.lay(course, |_, _| None, |_| true);
            c.go(0.1);
            let old = route(0, 9, 40, before).kind().0;
            let count = |c: &mut Caravans, model| c.shown(&[]).filter(|s| s.model == model).count();
            let out = count(&mut c, old);
            assert!(out > 5);
            for load in [40, 30] {
                c.set(vec![route(0, 9, load, after)], none());
                c.lay(course, |_, _| None, |_| true);
            }
            assert_eq!(count(&mut c, old), out, "nobody changes or goes on the way");
            for k in 1..(200 * 12) {
                c.go(0.1 + k as f32 / 12.);
                let left = |w: &Walker| w.gone.min(c.ways[w.route].long - w.gone);
                let seen: Vec<_> = c.out.iter().filter(|w| left(w) > SHUT + STEP).collect();
                for (i, a) in seen.iter().enumerate() {
                    for b in &seen[i + 1..] {
                        let long = c.routes[a.route].kind().2 + c.routes[b.route].kind().2;
                        assert!(apart(a.at, b.at) > long, "{before}: {a:?} {b:?}");
                    }
                }
            }
            assert_eq!(count(&mut c, old), 0);
            assert!(count(&mut c, route(0, 9, 1, after).kind().0) > 3);
            c.set(vec![route(0, 9, 40, after)], none());
            assert_eq!(c.routes.len(), 1);
        }
    }

    /// The slower wagons of the era before do not set the pace of the lorries that follow them.
    #[test]
    fn a_new_era_sends_as_many_as_if_it_had_always_been() {
        for load in [12, 36] {
            let mut fresh = Caravans::default();
            fresh.set(vec![route(0, 6, load, 5)], none());
            fresh.lay(course, |_, _| None, |_| true);
            let mut c = Caravans::default();
            c.set(vec![route(0, 6, load, 4)], none());
            c.lay(course, |_, _| None, |_| true);
            c.set(vec![route(0, 6, load, 5)], none());
            c.lay(course, |_, _| None, |_| true);
            assert_eq!(c.every[0], fresh.every[0]);
            (1..2400).for_each(|k| c.go(k as f32 / 12.));
            c.set(vec![route(0, 6, load, 5)], none());
            c.stir();
            c.lay(course, |_, _| None, |_| true);
            assert_eq!(c.every[0], fresh.every[0]);
            assert_eq!(c.every[0], OFTEN / load as f32, "the road has room");
        }
    }

    #[test]
    fn a_stopped_clock_holds_them_still_and_a_pause_is_no_leap() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 30, 0)], none());
        c.lay(course, |_, _| None, |_| true);
        c.go(0.);
        let still: Vec<f32> = c.out.iter().map(|w| w.gone).collect();
        assert!(still.len() > 5, "the first look finds the road in use");
        c.go(0.);
        assert!(c.out.iter().map(|w| w.gone).eq(still.iter().copied()));
        c.go(900.);
        assert!(c.out[0].gone - still[0] <= LEAP * 7. + 0.01);
    }

    #[test]
    fn passing_on_bends_stays_on_bridges_and_limits_overlap() {
        use super::super::bridges;
        for exit in [1, 2, 4, 5] {
            for junction in [false, true] {
                let bits = (1 << 3) | (1 << exit) | u8::from(junction);
                let course = |e| bridges::course(0, 1, bits, e, None, [0.; 2]);
                let mut road = course(3);
                if junction {
                    road.extend(course(exit).into_iter().rev());
                }
                let [x, y] = *road.last().unwrap();
                road.insert(0, [-200., 0.]);
                road.push([x * 6., y * 6.]);
                let bridge = bridges::Bridge {
                    tile: 0,
                    at: road[1],
                    turn: 0.,
                    model: "bridge0",
                };
                let length = Way::new(road.iter().copied()).long;
                let mut hits = 0;
                let mut crossings = 0;
                for a in [3, 5, 7] {
                    for b in [3, 5, 7] {
                        let mut c = Caravans::default();
                        c.set(vec![route(0, 2, 1, a), route(2, 0, 1, b)], none());
                        c.ways = vec![
                            Way::new(road.iter().copied()),
                            Way::new(road.iter().rev().copied()),
                        ];
                        c.next.fill(1e6);
                        let [ha, hb] = [0, 1].map(|i| c.routes[i].kind().2);
                        for offset in -12..=12 {
                            let meet = c.ways[0].long / 2. + offset as f32 * 4.;
                            c.out = (0..2)
                                .map(|k| {
                                    let end = if k == 0 { meet } else { c.ways[k].long - meet };
                                    Walker::new(k, end - 5. * c.routes[k].kind().1, &c.ways[k])
                                })
                                .collect();
                            c.clock = 0.;
                            let mut touching = false;
                            for frame in 1..=90 {
                                c.go(frame as f32 / 12.);
                                let mut shown = c.shown(&[]);
                                let (p, q) = (shown.next().unwrap(), shown.next().unwrap());
                                for (v, gone) in [(p, p.rolled), (q, length - q.rolled)] {
                                    if (gone - (200. + bridge.at[0])).abs() < 8.
                                        && (v.at[0] - bridge.at[0]).abs() < 3.
                                    {
                                        crossings += 1;
                                        assert!(
                                            bridges::lift(std::slice::from_ref(&bridge), v.at, 4.)
                                                > 1.45,
                                            "{exit} {junction} {v:?}"
                                        );
                                    }
                                }
                                if apart(p.at, q.at) > 40. {
                                    continue;
                                }
                                // Closest distance from each end to the other centre line.
                                let gap = |p: Shown, q: Shown, hp: f32, hq: f32| {
                                    let (sin, cos) = q.turn.sin_cos();
                                    let d = [
                                        p.at[0] + hp * p.turn.cos() - q.at[0],
                                        p.at[1] + hp * p.turn.sin() - q.at[1],
                                    ];
                                    let x = along(d, [cos, sin]).clamp(-hq, hq);
                                    apart(d, [cos * x, sin * x])
                                };
                                let clear = gap(p, q, ha, hb)
                                    .min(gap(p, q, -ha, hb))
                                    .min(gap(q, p, hb, ha))
                                    .min(gap(q, p, -hb, ha));
                                touching |= clear < 2.35;
                            }
                            hits += usize::from(touching);
                        }
                    }
                }
                assert!(crossings > 0);
                // The old centre pivot touched in up to this many of 225 encounters
                // for each turn and its reflection, counting 6.6 across (2.35 now that they are smaller) the two half-widths.
                let limit = match (exit == 1 || exit == 5, junction) {
                    (true, false) => 80,
                    (true, true) => 88,
                    (false, false) => 120,
                    (false, true) => 93,
                };
                assert!(hits <= limit, "exit {exit}, junction {junction}: {hits}");
            }
        }
    }

    #[test]
    fn drawing_a_paused_turn_twice_does_not_steer_again() {
        for era in [3, 5, 7] {
            let mut c = Caravans::default();
            c.set(vec![route(0, 2, 1, era)], none());
            c.ways = vec![Way::new([[0., 0.], [80., 0.], [140., 80.]])];
            c.out = vec![Walker::new(0, 80., &c.ways[0])];
            let first = c.shown(&[]).next().unwrap();
            c.go(0.);
            assert_eq!(c.shown(&[]).next(), Some(first));
        }
    }

    #[test]
    fn rear_wheels_roll_in_the_direction_of_the_load_through_both_turns() {
        for (era, rear) in [(3, 3.4496), (5, 1.9778), (7, 3.3345)] {
            for side in [-1., 1.] {
                let mut c = Caravans::default();
                c.set(vec![route(0, 2, 1, era)], none());
                c.ways = vec![Way::new([[0., 0.], [80., 0.], [200., side * 160.]])];
                c.out = vec![Walker::new(0, 50., &c.ways[0])];
                c.out[0].lane = LANE[0];
                c.next.fill(1e6);
                let speed = c.routes[0].kind().1;
                let mut last: Option<[f32; 2]> = None;
                for step in 0..=300 {
                    let gone = 50. + step as f32 * 0.5;
                    c.go((gone - 50.) / speed);
                    let p = c.shown(&[]).next().unwrap();
                    let (sin, cos) = p.turn.sin_cos();
                    let axle = [p.at[0] - rear * cos, p.at[1] - rear * sin];
                    if step == 0 {
                        assert!(apart(p.at, [gone, LANE[0]]) < 0.001);
                    }
                    if let Some([x, y]) = last {
                        let travel = [axle[0] - x, axle[1] - y];
                        assert!(along(travel, [-sin, cos]).abs() < 0.001);
                    }
                    if step == 300 {
                        assert!((sin - side * 0.8).abs() < 0.03);
                    }
                    last = Some(axle);
                }
            }
        }
    }

    #[test]
    fn they_go_round_a_piece_on_the_road_without_a_jump() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 5, 0)], none());
        c.lay(course, |_, _| None, |_| true);
        c.out = vec![Walker::new(0, 60., &c.ways[0])];
        c.next = vec![1e6];
        c.place();
        let piece = [scatter::Stand {
            at: [186., 0.],
            base: 15.,
            high: 40.,
        }];
        let mut last: Option<Shown> = None;
        for k in 1..800 {
            c.go(k as f32 / 24.);
            let Some(now) = c.shown(&piece).next() else {
                break;
            };
            assert!(
                apart(now.at, piece[0].at) > 15.,
                "{:?} on the stone",
                now.at
            );
            if let Some(last) = last {
                assert!(
                    apart(now.at, last.at) < 0.8,
                    "{:?} to {:?}",
                    last.at,
                    now.at
                );
                assert!((now.turn - last.turn).abs() < 0.12);
            }
            last = Some(now);
        }
    }

    const RED: Option<[u8; 3]> = Some([200, 40, 40]);

    fn scholar(from: u32, to: u32, scholar: Option<[u8; 3]>) -> Route {
        Route {
            scholar,
            ..route(from, to, 1, 0)
        }
    }

    /// An empire never has two scholars out, on however many stretches its road is seen. The faster horses behind one leave
    /// the town later and never catch up.
    #[test]
    fn an_empire_has_one_scholar_out_and_no_horse_waits_behind_him() {
        let mut c = Caravans::default();
        let blue = Some([40, 60, 160]);
        c.set(
            vec![
                scholar(0, 3, RED),
                scholar(5, 9, RED),
                scholar(100, 106, blue),
                route(0, 9, 30, 0),
            ],
            none(),
        );
        c.lay(course, |_, _| None, |_| true);
        assert_eq!(c.packs().collect::<Vec<_>>(), [PACK, SCHOLARS]);
        let mut sent = [0; 4];
        let mut far = f32::MAX;
        for k in 1..(900 * RATE as usize) {
            c.go(k as f32 / RATE as f32);
            for w in &c.out {
                let step = c.routes[w.route].kind().1 / RATE as f32;
                sent[w.route] += usize::from(w.gone > 0. && w.gone <= step * 1.001);
            }
            let routes = &c.routes;
            let of = |own| (c.out.iter()).filter(move |w| routes[w.route].scholar == own);
            assert!(of(RED).count() <= 1 && of(blue).count() <= 1);
            // Inside the gates nobody shows.
            let seen = |w: &&Walker| w.gone.min(c.ways[w.route].long - w.gone) > SHUT + STEP;
            for a in of(RED).filter(seen) {
                let horses = of(None).filter(seen).map(|b| apart(a.at, b.at));
                far = horses.fold(far, f32::min);
            }
        }
        assert!(sent[..3].iter().all(|&n| n >= 3), "{sent:?}");
        assert!(sent[3] > 120, "{sent:?}");
        assert!(far > 0.9 * (2. + 3.), "{far}");
    }

    /// More or less of his road comes in sight: he goes on where he is, and his wheels turn on. When his road closes he is
    /// gone, also while his empire sends one by another.
    #[test]
    fn a_scholar_goes_on_only_while_his_road_is_open() {
        let walk = |then: Vec<Route>| {
            let mut c = Caravans::default();
            let mut step = |routes: Option<Vec<Route>>| {
                if let Some(routes) = routes {
                    c.set(routes, none());
                    c.lay(course, |_, _| None, |_| true);
                }
                c.go(c.clock + 0.1);
                c.shown(&[]).next().map(|s| (s.at, s.rolled))
            };
            let mut last = step(Some(vec![scholar(2, 9, RED)]));
            // To the middle of the road, in hex 5 or so.
            while last.is_none_or(|l| !(5.2 * 62.0..5.4 * 62.).contains(&l.0[0])) {
                last = step(None);
            }
            (last.unwrap(), step(Some(then)))
        };
        for (from, to) in [(0, 9), (2, 7), (4, 12), (3, 6)] {
            let (was, now) = walk(vec![scholar(from, to, RED)]);
            let now = now.expect("still on his way");
            assert!(apart(was.0, now.0) < 0.8, "{was:?} to {now:?}");
            assert!((now.1 - was.1 - 0.3).abs() < 0.3, "{was:?} to {now:?}");
        }
        for other in [
            vec![scholar(100, 106, RED)],
            vec![scholar(0, 4, RED)],
            vec![scholar(9, 2, RED)],
            vec![scholar(2, 9, Some([1; 3]))],
            vec![route(2, 9, 4, 0)],
        ] {
            let (was, now) = walk(other);
            assert!(
                now.is_none_or(|n| apart(was.0, n.0) > 5.),
                "{was:?} to {now:?}"
            );
        }
    }

    /// A town under attack turns a scholar back with the traders, by the same code. Nobody sets off while it lasts, and he
    /// is gone at once when his empire's road closes, also on his way home.
    #[test]
    fn a_scholar_turns_back_from_a_town_under_attack_with_the_traders() {
        let all = || vec![route(0, 5, 12, 0), scholar(0, 5, RED)];
        let on_the_way = || {
            let mut c = Caravans::default();
            c.set(all(), none());
            c.lay(spoke, towns(&PAIR), |_| true);
            let mut watch = Watch::new(&mut c, 1.);
            let his = |s: &Shown| s.scholar == RED && (120. ..130.).contains(&s.at[0]);
            while !watch.last.iter().any(his) {
                watch.run(&mut c, 0.09, |_| ());
            }
            c.set(all(), [5].into());
            c.lay(spoke, towns(&PAIR), |_| true);
            (c, watch)
        };
        let homeward = |c: &Caravans, scholar: Option<[u8; 3]>| {
            let of =
                |w: &&Walker| c.routes[w.route].load < 0 && c.routes[w.route].scholar == scholar;
            c.out.iter().filter(of).count()
        };
        // However busy the road, those whom he held up turn without running into each other.
        for (load, era) in [(6, 0), (12, 0), (30, 0), (6, 3), (12, 3)] {
            for n in 0..4 {
                let all = || {
                    let traders = [route(0, 5, load, era), route(5, 0, load, era)];
                    [traders.to_vec(), vec![scholar(0, 5, RED)]].concat()
                };
                let mut c = Caravans::default();
                let (mut now, mut touching) = (1., 0);
                for (shut, steps) in [(none(), 2400 + n * 137), ([5].into(), 1500)] {
                    let closed = c.clock > 0.;
                    c.set(all(), shut);
                    c.lay(spoke, towns(&PAIR), |_| true);
                    for _ in 0..steps {
                        now += 1. / 12.;
                        c.go(now);
                        let all: Vec<Shown> = c.shown(&[]).filter(|_| closed).collect();
                        let mut pairs = (0..all.len()).flat_map(|i| (0..i).map(move |j| [i, j]));
                        touching += usize::from(pairs.any(|[i, j]| touch(&all[i], &all[j])));
                    }
                }
                assert!(touching < 6, "{load}, era {era}, {n}: {touching} frames");
            }
        }
        let (mut c, mut watch) = on_the_way();
        let mut turned = [0; 2];
        for _ in 0..200 * 12 {
            watch.run(&mut c, 0.09, |all| {
                assert!(all.iter().all(|s| s.at[0] < 290.), "{all:?}");
                assert!(all.iter().filter(|s| s.scholar == RED).count() <= 1);
            });
            turned = [(0, None), (1, RED)].map(|(k, s)| turned[k].max(homeward(&c, s)));
        }
        assert!(turned[0] > 0 && turned[1] == 1, "{turned:?}");
        assert!(c.out.is_empty(), "all are home and nobody new set off");

        // On his way home his road closes: he is gone, and the traders drive on.
        let (mut c, mut watch) = on_the_way();
        while homeward(&c, RED) == 0 || homeward(&c, None) == 0 {
            watch.run(&mut c, 0.09, |_| ());
        }
        let (mut hidden, mut now) = (c, watch.now);
        // The siege goes on into the next turn, and he goes on home. Where the land is out of sight by then he fades.
        hidden.set(all(), [5, 77].into());
        hidden.lay(spoke, towns(&PAIR), |t| t != 1);
        assert_eq!(homeward(&hidden, RED), 1);
        let mut faded = false;
        while homeward(&hidden, RED) > 0 {
            now += 0.1;
            hidden.go(now);
            for s in hidden.shown(&[]).filter(|s| s.scholar == RED) {
                let dark = (40. ..85.).contains(&s.at[0]);
                assert!(!dark || s.share == 0., "{s:?}");
                faded |= dark;
            }
        }
        assert!(faded);
        let (mut c, mut watch) = on_the_way();
        while homeward(&c, RED) == 0 {
            watch.run(&mut c, 0.09, |_| ());
        }
        let traders = c.shown(&[]).filter(|s| s.scholar.is_none()).count();
        c.set(all()[..1].to_vec(), [5].into());
        c.lay(spoke, towns(&PAIR), |_| true);
        let left: Vec<_> = c.shown(&[]).map(|s| s.scholar).collect();
        assert!(traders > 0 && left == vec![None; traders], "{left:?}");

        // His empire's road still has the hex he is on and the next one home. Where it then leaves his way he is gone at
        // once. Where it begins there he fades, and never walks on a road that is no longer his.
        for (road, stays) in [(vec![30, 1, 2, 3, 4, 5], false), ((1..6).collect(), true)] {
            let (mut c, mut watch) = on_the_way();
            while homeward(&c, RED) == 0 {
                watch.run(&mut c, 0.09, |_| ());
            }
            let now = Route {
                path: road,
                ..scholar(0, 5, RED)
            };
            // The next turns change nothing more.
            for _ in 0..3 {
                c.set(vec![route(0, 5, 12, 0), now.clone()], [5].into());
                c.lay(spoke, towns(&PAIR), |_| true);
                assert_eq!(homeward(&c, RED) > 0, stays);
            }
            let mut least = f32::INFINITY;
            watch.last = c.shown(&[]).collect();
            watch.run(&mut c, 60., |all| {
                let his = all.iter().filter(|s| s.scholar == RED && s.share > 0.);
                least = his.fold(least, |m, s| m.min(s.at[0]));
            });
            assert_eq!(least < f32::INFINITY, stays);
            assert!(least > 30., "{least}");
        }
    }

    /// His road is in sight on two stretches, with the fight on the second: nobody sets off on the first either.
    #[test]
    fn a_fight_on_one_stretch_holds_a_scholar_back_on_all() {
        let mut c = Caravans::default();
        let blue = Some([40, 60, 160]);
        c.set(
            vec![
                scholar(0, 3, RED),
                scholar(5, 9, RED),
                scholar(100, 106, blue),
            ],
            [9].into(),
        );
        let sent = sent(&mut c, 200.);
        assert!(sent[..2] == [0, 0] && sent[2] > 0, "{sent:?}");
    }

    /// The page writes this packet (`mapSurface.test.ts`): traders, a scholar and a town under attack.
    #[test]
    fn the_board_reads_the_traders_and_the_scholar_that_the_page_sends() {
        let [land, packet]: [serde_json::Value; 2] =
            serde_json::from_str(include_str!("../../tests/fixtures/caravans-web.json")).unwrap();
        assert_eq!(land["format"], super::super::packets::FORMAT);
        let sight = Sight::read(&land.to_string()).unwrap();
        let (routes, shut) = read(&packet.to_string(), &sight).unwrap();
        let kinds: Vec<_> = routes
            .iter()
            .map(|r| (r.kind().0, r.scholar.is_some()))
            .collect();
        assert_eq!(kinds, [("packhorse", false), ("scholar", true)]);
        assert_eq!(shut, [1].into());
    }

    /// Less of his road ahead comes in sight: he goes on. Then another empire sends one, and he is gone.
    #[test]
    fn a_scholar_is_gone_when_his_empire_sends_nobody() {
        let mut c = Caravans::default();
        let mut set = |routes: Vec<Route>| {
            c.set(routes, none());
            c.lay(course, |_, _| None, |_| true);
            c.go(c.clock + 0.1);
            c.shown(&[]).map(|s| (s.at, s.scholar)).collect::<Vec<_>>()
        };
        let first = set(vec![scholar(0, 6, RED)]);
        let then = set(vec![scholar(0, 5, RED)]);
        assert_eq!([first.len(), then.len()], [1, 1]);
        assert!(apart(first[0].0, then[0].0) < 0.5);
        assert!(
            set(vec![scholar(0, 5, Some([1; 3]))])
                .iter()
                .all(|s| s.1 != RED)
        );
    }

    #[test]
    fn a_seat_only_has_its_own_goods_on_land_it_knows() {
        let sight = serde_json::json!({"format": super::super::packets::FORMAT, "seat": 1, "size": [3, 1],
            "tiles": [["Plains", true, 0], ["Plains", true, 0], null]});
        let sight = Sight::read(&sight.to_string()).unwrap();
        let row = |path: &str, load: i32| format!(r#"{{"path":{path},"load":{load},"era":0}}"#);
        let read = |seat: u8, row: String| read(&format!("[{seat},[{row}],[]]"), &sight);
        assert_eq!(read(1, row("[0,1]", 3)).unwrap().0[0].path, [0, 1]);
        for (seat, bad) in [
            (0, row("[0,1]", 3)),
            (1, row("[0,1]", 0)),
            (1, row("[1,2]", 3)),
            (1, row("[0]", 3)),
            (1, row("[0,0]", 3)),
        ] {
            assert!(read(seat, bad.clone()).is_err(), "{bad}");
        }
        let shut = |tile: u32| super::read(&format!("[1,[],[{tile}]]"), &sight);
        assert_eq!(shut(1).unwrap().1, [1].into());
        assert!(shut(2).is_err(), "a fight in the dark");
    }

    /// A caravan goes in and out of its towns whole, a little at a time, and never shows on the inner side of a gate. The
    /// town in the middle of its way has two.
    #[test]
    fn a_caravan_goes_through_a_gate_nose_first_and_at_full_length() {
        let gate = towns(&[(0, 42.), (2, 17.), (5, 20.)]);
        let shut = [
            [-99., 42. - DARK],
            [124. - 17. + DARK, 124. + 17. - DARK],
            [310. - 20. + DARK, 999.],
        ];
        for era in [0, 3, 6, 8] {
            let mut c = Caravans::default();
            c.set(vec![route(0, 5, 1, era)], none());
            c.lay(spoke, &gate, |_| true);
            c.out = vec![Walker::new(0, 0., &c.ways[0])];
            let (_, speed, half) = c.routes[0].kind();
            let (mut long, mut whole, mut first) = (0f32, 0, None);
            for k in 1..(320. / speed * 24.) as usize {
                c.next[0] = 99.;
                c.go(k as f32 / 24.);
                let now = c.shown(&[]).next();
                let size = now.map_or(0., |s| s.ends[1] - s.ends[0]);
                assert!(
                    (size - long).abs() < speed / 24. + 0.01,
                    "{era}: {long} to {size}"
                );
                long = size;
                let Some(s) = now else { continue };
                let [from, to] = s.ends.map(|v| s.at[0] + v);
                first.get_or_insert(from);
                whole += usize::from(size > 2. * half);
                // Its ends count from the road, which `on` cuts by nothing on a straight one.
                assert!(
                    shut.iter().all(|t| to < t[0] + 0.1 || from > t[1] - 0.1),
                    "{era}: {from} {to}"
                );
            }
            assert!(
                (first.unwrap() - 42. + DARK).abs() < 0.1,
                "nose first, {first:?}"
            );
            assert!(whole > 100, "{whole}");
        }
    }

    /// The straight road of [`course`], half a hex to either side of each middle.
    fn spoke(tile: u32, before: Option<u32>, after: Option<u32>) -> Vec<[f32; 2]> {
        let at = tile as f32 * 62.;
        let side = |to: Option<u32>| to.map(|to| at + 31. * (to as f32 - tile as f32));
        let ends = [side(before), Some(at), side(after)];
        ends.into_iter().flatten().map(|x| [x, 0.]).collect()
    }

    /// Round towns on that road, with how far from its middle the gateways of each stand.
    fn towns(all: &[(u32, f32)]) -> impl Fn(u32, [f32; 2]) -> Option<[f32; 2]> + '_ {
        |tile, [x, _]| {
            let (_, far) = all.iter().find(|t| t.0 == tile)?;
            Some([(far - (x - tile as f32 * 62.).abs()).max(0.), 1.])
        }
    }

    /// However sharply the road turns inside a town, a long one goes in and comes out in the middle of the gateway.
    #[test]
    fn it_goes_straight_through_a_gateway_after_a_turn_in_the_town() {
        for (era, rate) in [0, 3, 5, 7].into_iter().flat_map(|e| [(e, 12.), (e, 3.)]) {
            for turn in [-120f32, -60., 0., 60., 120.] {
                let (sin, cos) = turn.to_radians().sin_cos();
                let at = |t: u32| match t {
                    0..=2 => [62. * t as f32, 0.],
                    _ => [
                        124. + 62. * (t - 2) as f32 * cos,
                        62. * (t - 2) as f32 * sin,
                    ],
                };
                let road = |t: u32, before: Option<u32>, after: Option<u32>| {
                    let half = |to: u32| [0, 1].map(|i| (at(t)[i] + at(to)[i]) / 2.);
                    let ends = [before.map(half), Some(at(t)), after.map(half)];
                    ends.into_iter().flatten().collect()
                };
                let edge = |t: u32, p: [f32; 2]| {
                    let far = apart(p, at(t));
                    [0, 2, 4].contains(&t).then(|| [(15. - far).max(0.), 1.])
                };
                let mut c = Caravans::default();
                c.set(vec![route(0, 4, 1, era), route(4, 0, 1, era)], none());
                c.lay(road, edge, |_| true);
                let mut cut = 0;
                for k in 1..(200. * rate) as usize {
                    c.go(k as f32 / rate);
                    let gone: Vec<_> = (c.out.iter())
                        .filter(|w| {
                            let half = c.routes[w.route].kind().2 + 0.5;
                            w.gone >= 0. && c.ways[w.route].out(w.gone, half).is_some()
                        })
                        .map(|w| (w.route, w.gone))
                        .collect();
                    let shown: Vec<_> = c.shown(&[]).collect();
                    assert_eq!(gone.len(), shown.len());
                    for ((r, gone), s) in gone.into_iter().zip(shown) {
                        for g in &c.ways[r].gates {
                            let ([x, y], [a, b]) = c.ways[r].on(g.at);
                            let far = g.at - gone;
                            if !(s.ends[0]..s.ends[1]).contains(&far) {
                                continue;
                            }
                            cut += 1;
                            let (sin, cos) = s.turn.sin_cos();
                            let p = [s.at[0] + far * cos - x, s.at[1] + far * sin - y];
                            let aside = along(p, [-b, a]).abs();
                            // A wagon has 0.14 to spare on each side, a packhorse 0.5.
                            assert!(
                                aside < if era == 0 { 0.3 } else { 0.12 },
                                "era {era} {rate} {turn}: {aside} {g:?} {s:?}"
                            );
                        }
                    }
                }
                assert!(cut > 20, "{cut}");
            }
        }
    }

    /// A gateway stands past the last of the town, never on a bridge, and two that would meet leave the road out.
    #[test]
    fn a_gateway_stands_where_the_town_ends() {
        let fronts = |edge: &dyn Fn(u32, [f32; 2]) -> Option<[f32; 2]>| {
            let mut c = Caravans::default();
            c.set(vec![route(0, 2, 1, 0), route(2, 0, 1, 0)], none());
            c.lay(spoke, edge, |_| true);
            c.gates()
                .map(|(town, [x, y], turn)| {
                    assert!(
                        y == 0. && (turn.cos() - if town == 0 { 1. } else { -1. }).abs() < 0.01
                    );
                    (town, x.round() as i32)
                })
                .collect::<Vec<_>>()
        };
        let all = [(0, 30.), (2, 50.)];
        let plain = towns(&all);
        assert_eq!(fronts(&plain), [(0, 30), (2, 74)], "one for both ways");
        let bridge = |t: u32, [x, y]: [f32; 2]| match x {
            26. ..=36. if t == 0 => Some([-1., 1.]),
            _ => plain(t, [x, y]),
        };
        assert!(matches!(fronts(&bridge)[0], (0, 25 | 26)));
        assert_eq!(fronts(&towns(&[(0, 60.), (2, 60.)])), [], "side by side");
    }

    /// At the edge of the land in sight it fades, and never changes its size.
    #[test]
    fn out_of_sight_nobody_shows() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 5, 1, 3)], none());
        c.lay(spoke, |_, _| None, |tile| tile != 3);
        let mut last = 0.;
        for k in 0..=3100 {
            let at = k as f32 / 10.;
            let share = c.ways[0].share(at);
            assert!((share - last).abs() < 0.02, "{at}: {last} to {share}");
            let hidden = at == 0. || at == 310. || (155. ..=217.).contains(&at);
            assert_eq!(share == 0., hidden, "{at}");
            last = share;
        }
    }

    /// Where one goes out and one comes in, a gate has room for one. Outside it they pass each other as anywhere.
    #[test]
    fn two_never_meet_in_a_gate() {
        for (era, other) in [(0, 0), (3, 3), (6, 8), (8, 8), (0, 8)] {
            let mut c = Caravans::default();
            c.set(vec![route(0, 5, 12, era), route(5, 0, 9, other)], none());
            c.lay(spoke, towns(&[(0, 20.), (5, 20.)]), |_| true);
            let mut met = 0;
            let mut sent = [0; 2];
            for k in 1..(600 * RATE as usize) {
                c.go(k as f32 / RATE as f32);
                for w in c
                    .out
                    .iter()
                    .filter(|w| w.gone >= 0. && w.gone <= c.routes[w.route].kind().1 / 12.)
                {
                    sent[w.route] += 1;
                }
                let on: Vec<_> = (c.out.iter())
                    .map(|w| (w, c.routes[w.route].kind().2))
                    .filter(|(w, half)| c.ways[w.route].out(w.gone, *half).is_some())
                    .collect();
                for (i, (a, half)) in on.iter().enumerate() {
                    for (b, more) in &on[i + 1..] {
                        if a.route != b.route && apart(a.at, b.at) < half + more {
                            met += 1;
                            assert!(a.lane + b.lane > 2.8, "{era} {other}: {a:?} {b:?}");
                        }
                    }
                }
            }
            assert!(met > 0);
            assert!(sent.iter().all(|&n| n > 15), "{era} {other}: {sent:?}");
        }
    }

    #[test]
    fn redrawing_an_unchanged_road_keeps_caravan_heading_steady() {
        let bend = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.]],
            1 => vec![[80., 0.]],
            2 => vec![[140., 80.]],
            3 => vec![[200., 160.]],
            _ => vec![[0., 200.], [62. * (t % 10) as f32, 200.]],
        };
        let later_changed = |t: u32, b: Option<u32>, a: Option<u32>| match t {
            3 => vec![[220., 110.]],
            _ => bend(t, b, a),
        };
        for (era, next_era) in [(4, 5), (6, 7), (7, 8)] {
            let setup = || {
                let mut c = Caravans::default();
                c.set(vec![route(0, 3, 1, era)], none());
                c.lay(bend, |_, _| None, |_| true);
                c.out = vec![Walker::new(0, 50., &c.ways[0])];
                c.out[0].lane = LANE[0];
                c.next.fill(1e6);
                c
            };
            let (mut steady, mut redrawn) = (setup(), setup());
            let speed = steady.routes[0].kind().1;
            for step in 0..=90 {
                let t = step as f32 * 0.5 / speed;
                if step == 64 {
                    redrawn.stir();
                    redrawn.lay(bend, |_, _| None, |_| true);
                } else if step == 68 {
                    // Surviving route shifts index and load changes on a new turn.
                    redrawn.set(vec![route(10, 12, 5, era), route(0, 3, 2, era)], none());
                    redrawn.lay(bend, |_, _| None, |_| true);
                } else if step == 72 {
                    // Only a hex far ahead of the walker moves; the local bend is unchanged.
                    redrawn.stir();
                    redrawn.lay(later_changed, |_, _| None, |_| true);
                } else if step == 76 {
                    // Era advances while the old load finishes its trip on the same road.
                    redrawn.set(vec![route(0, 3, 2, next_era)], none());
                    redrawn.lay(later_changed, |_, _| None, |_| true);
                    if route(0, 3, 1, era).kind() != route(0, 3, 1, next_era).kind() {
                        assert_eq!(redrawn.routes[redrawn.out[0].route].load, 0);
                    }
                }
                steady.go(t);
                redrawn.go(t);
                let want = steady.shown(&[]).next().unwrap();
                let got = redrawn.shown(&[]).next().unwrap();
                assert_eq!(got, want, "era {era} step {step}");
                if matches!(step, 64 | 68 | 72 | 76) {
                    // Repeated paused draws (including another unchanged redraw while paused)
                    // never steer again or jump.
                    redrawn.go(t);
                    assert_eq!(
                        redrawn.shown(&[]).next(),
                        Some(want),
                        "paused redraw era {era} step {step}"
                    );
                    redrawn.stir();
                    if step < 72 {
                        redrawn.lay(bend, |_, _| None, |_| true);
                    } else {
                        redrawn.lay(later_changed, |_, _| None, |_| true);
                    }
                    redrawn.go(t);
                    assert_eq!(
                        redrawn.shown(&[]).next(),
                        Some(want),
                        "repeated paused redraw era {era} step {step}"
                    );
                }
            }
        }
    }

    #[test]
    fn consecutive_set_before_lay_keeps_populated_way_and_heading() {
        let bend = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.]],
            1 => vec![[80., 0.]],
            2 => vec![[140., 80.]],
            3 => vec![[200., 160.]],
            _ => vec![[0., 200.], [62. * (t % 10) as f32, 200.]],
        };
        for (era, peer_era) in [(3, 4), (5, 6), (7, 8)] {
            let setup = || {
                let mut c = Caravans::default();
                c.set(vec![route(0, 3, 1, era)], none());
                c.lay(bend, |_, _| None, |_| true);
                c.out = vec![Walker::new(0, 50., &c.ways[0])];
                c.out[0].lane = LANE[0];
                c.next.fill(1e6);
                c
            };
            let (mut steady, mut redrawn) = (setup(), setup());
            let speed = steady.routes[0].kind().1;
            let mut t = 0.;
            let mut paused = None;
            for step in 0..=64 {
                t = step as f32 * 0.5 / speed;
                steady.go(t);
                redrawn.go(t);
                let want = steady.shown(&[]).next().unwrap();
                let got = redrawn.shown(&[]).next().unwrap();
                assert_eq!(got, want, "era {era} step {step}");
                paused = Some(want);
            }
            // Two route updates arrive before `lay`: the first adds a same-model route on the
            // same path (with an empty Way placeholder), and the second collapses both slots back
            // to index 0.
            redrawn.set(vec![route(0, 3, 1, era), route(0, 3, 4, peer_era)], none());
            redrawn.set(vec![route(0, 3, 1, era)], none());
            redrawn.lay(bend, |_, _| None, |_| true);
            redrawn.go(t);
            assert_eq!(
                redrawn.shown(&[]).next(),
                paused,
                "paused redraw after consecutive set, era {era}"
            );
            let next_t = 65. * 0.5 / speed;
            steady.go(next_t);
            redrawn.go(next_t);
            assert_eq!(
                redrawn.shown(&[]).next(),
                steady.shown(&[]).next(),
                "next moving frame after consecutive set, era {era}"
            );
        }
    }

    #[test]
    fn moving_a_road_on_redraw_drops_stale_rear_axle() {
        let original = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.]],
            1 => vec![[80., 0.]],
            _ => vec![[140., 80.]],
        };
        let shifted = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 25.]],
            1 => vec![[80., 25.]],
            _ => vec![[140., 105.]],
        };
        let flipped = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.]],
            1 => vec![[80., 0.]],
            _ => vec![[140., -80.]],
        };
        let lengthened_before = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.], [40., 18.]],
            1 => vec![[80., 0.]],
            _ => vec![[140., 80.]],
        };
        let check_moved = |era: u8,
                           start_gone: f32,
                           steps: usize,
                           before: &dyn Fn(u32, Option<u32>, Option<u32>) -> Vec<[f32; 2]>,
                           after: &dyn Fn(u32, Option<u32>, Option<u32>) -> Vec<[f32; 2]>,
                           label: &str| {
            let mut c = Caravans::default();
            c.set(vec![route(0, 2, 1, era)], none());
            c.lay(before, |_, _| None, |_| true);
            c.out = vec![Walker::new(0, start_gone, &c.ways[0])];
            c.out[0].lane = LANE[0];
            c.next.fill(1e6);
            let speed = c.routes[0].kind().1;
            let mut t = 0.;
            for step in 0..=steps {
                t = step as f32 * 0.5 / speed;
                c.go(t);
                c.shown(&[]).next().unwrap();
            }
            let (gone, lane) = (c.out[0].gone, c.out[0].lane);
            c.stir();
            c.lay(after, |_, _| None, |_| true);
            let mut fresh = Caravans::default();
            fresh.set(vec![route(0, 2, 1, era)], none());
            fresh.lay(after, |_, _| None, |_| true);
            fresh.out = vec![Walker::new(0, gone, &fresh.ways[0])];
            fresh.out[0].lane = lane;
            fresh.next.fill(1e6);
            let want = fresh.shown(&[]).next().unwrap();
            c.go(t);
            assert_eq!(c.shown(&[]).next(), Some(want), "{label} era {era}");
            c.go(t);
            assert_eq!(c.shown(&[]).next(), Some(want), "{label} paused era {era}");
        };
        let hex_road = |junction: bool| {
            move |t: u32, _: Option<u32>, _: Option<u32>| match t {
                0 => vec![[-120., 0.]],
                1 => {
                    let bits = (1 << 3) | (1 << 1) | u8::from(junction);
                    let mut pts = super::super::bridges::course(0, 1, bits, 3, None, [0.; 2]);
                    if junction {
                        pts.extend(
                            super::super::bridges::course(0, 1, bits, 1, None, [0.; 2])
                                .into_iter()
                                .rev(),
                        );
                    }
                    pts
                }
                _ => vec![[90., 155.]],
            }
        };
        let (bend_hex, junction_hex) = (hex_road(false), hex_road(true));
        for era in [3, 5, 7] {
            check_moved(era, 50., 64, &original, &shifted, "shifted");
            check_moved(era, 50., 64, &original, &flipped, "flipped");
            check_moved(era, 50., 64, &original, &lengthened_before, "lengthened");
            check_moved(era, 95., 60, &bend_hex, &junction_hex, "junction");
        }
    }

    #[test]
    fn wide_town_gate_stays_steady_and_hidden_across_redraw() {
        let road = |t: u32, _: Option<u32>, _: Option<u32>| match t {
            0 => vec![[0., 0.], [24., 6.]],
            1 => vec![[50., 0.]],
            2 => vec![[110., 45.]],
            _ => vec![[170., 90.]],
        };
        let gate = |t: u32, [x, y]: [f32; 2]| (t == 0).then(|| [(42. - x.hypot(y)).max(0.), 1.]);
        for era in [3, 5, 7] {
            let setup = || {
                let mut c = Caravans::default();
                c.set(vec![route(0, 3, 1, era)], none());
                c.lay(road, gate, |_| true);
                c.out = vec![Walker::new(0, 10., &c.ways[0])];
                c.next.fill(1e6);
                c
            };
            let (mut steady, mut redrawn) = (setup(), setup());
            let (_, speed, half) = steady.routes[0].kind();
            let mut first_visible = f32::MAX;
            for step in 0..=120 {
                let t = step as f32 * 0.5 / speed;
                // Redraw inside the gate, emerging through the gate, and mid-turn just outside it.
                if matches!(step, 30 | 56 | 84) {
                    redrawn.stir();
                    redrawn.lay(road, gate, |_| true);
                }
                steady.go(t);
                redrawn.go(t);
                let want = steady.shown(&[]).next();
                let got = redrawn.shown(&[]).next();
                assert_eq!(got, want, "era {era} step {step}");
                if let Some(got) = got {
                    first_visible = first_visible.min(got.rolled);
                }
                if matches!(step, 30 | 56 | 84) {
                    redrawn.go(t);
                    assert_eq!(redrawn.shown(&[]).next(), want);
                }
            }
            assert!(
                (first_visible + half - steady.ways[0].shut[0][1]).abs() < 1.,
                "era {era}: {first_visible}"
            );
        }
    }

    #[test]
    fn passing_on_a_sharp_bend_eases_heading_swing() {
        use super::super::bridges;
        let diff_deg = |a: f32, b: f32| {
            let mut d = (a - b).rem_euclid(std::f32::consts::TAU);
            if d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            d.abs().to_degrees()
        };
        let measure = |substeps: usize| {
            let mut worst_60 = [0f32; 3];
            let mut worst_60_junc = [0f32; 3];
            let mut worst_120 = [0f32; 3];
            let mut worst_120_junc = [0f32; 3];
            let mut worst_120_half_sec = [0f32; 3];
            for exit in [1, 2, 4, 5] {
                for junction in [false, true] {
                    let bits = (1 << 3) | (1 << exit) | u8::from(junction);
                    let course = |e| bridges::course(0, 1, bits, e, None, [0.; 2]);
                    let mut road = course(3);
                    if junction {
                        road.extend(course(exit).into_iter().rev());
                    }
                    let [x, y] = *road.last().unwrap();
                    road.insert(0, [-200., 0.]);
                    road.push([x * 6., y * 6.]);
                    for (ia, a) in [3, 5, 7].into_iter().enumerate() {
                        for (ib, b) in [3, 5, 7].into_iter().enumerate() {
                            let mut c = Caravans::default();
                            c.set(vec![route(0, 2, 1, a), route(2, 0, 1, b)], none());
                            c.ways = vec![
                                Way::new(road.iter().copied()),
                                Way::new(road.iter().rev().copied()),
                            ];
                            c.next.fill(1e6);
                            let offsets: Vec<i32> = if substeps == 1 {
                                (-25..=25).collect()
                            } else {
                                (-12..=12).step_by(3).collect()
                            };
                            for offset in offsets {
                                let meet = c.ways[0].long / 2. + offset as f32 * 4.;
                                c.out = (0..2)
                                    .map(|k| {
                                        let end = if k == 0 { meet } else { c.ways[k].long - meet };
                                        let mut w = Walker::new(
                                            k,
                                            (end - 5. * c.routes[k].kind().1).max(50.),
                                            &c.ways[k],
                                        );
                                        w.lane = LANE[0];
                                        w
                                    })
                                    .collect();
                                c.clock = 0.;
                                let mut history: [Vec<f32>; 2] = [vec![], vec![]];
                                let dt = 1. / (RATE as f32 * substeps as f32);
                                'run: for frame in 1..=110 {
                                    let mut shown = Vec::new();
                                    for sub in 1..=substeps {
                                        let t = ((frame - 1) * substeps + sub) as f32 * dt;
                                        c.go(t);
                                        shown = c.shown(&[]).collect();
                                        if shown.len() < 2 {
                                            break 'run;
                                        }
                                    }
                                    for (k, (idx, s)) in
                                        [(ia, shown[0]), (ib, shown[1])].into_iter().enumerate()
                                    {
                                        if let Some(&prev) = history[k].last() {
                                            let step_deg = diff_deg(s.turn, prev);
                                            let slot = match (exit == 1 || exit == 5, junction) {
                                                (true, false) => &mut worst_60[idx],
                                                (true, true) => &mut worst_60_junc[idx],
                                                (false, false) => &mut worst_120[idx],
                                                (false, true) => &mut worst_120_junc[idx],
                                            };
                                            *slot = slot.max(step_deg);
                                        }
                                        if history[k].len() >= 6
                                            && !(exit == 1 || exit == 5)
                                            && !junction
                                        {
                                            let half_sec_deg =
                                                diff_deg(s.turn, history[k][history[k].len() - 6]);
                                            worst_120_half_sec[idx] =
                                                worst_120_half_sec[idx].max(half_sec_deg);
                                        }
                                        history[k].push(s.turn);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            (
                worst_60,
                worst_60_junc,
                worst_120,
                worst_120_junc,
                worst_120_half_sec,
            )
        };
        let (w60, w60j, w120, w120j, w120_half) = measure(1);
        let (_, _, w120_60fps, w120j_60fps, _) = measure(5);
        eprintln!(
            "12fps [wagon, lorry, semi]: 60={w60:.2?} 60j={w60j:.2?} 120={w120:.2?} 120j={w120j:.2?} 0.5s={w120_half:.2?}"
        );
        eprintln!("60fps [wagon, lorry, semi]: 120={w120_60fps:.2?} 120j={w120j_60fps:.2?}");
        for (i, model) in ["wagon", "lorry", "semi"].into_iter().enumerate() {
            assert!(w60[i] <= 3.0, "{model} 60 deg bend: {:.2}", w60[i]);
            assert!(w60j[i] <= 8.5, "{model} 60 deg junction: {:.2}", w60j[i]);
            assert!(w120[i] <= 9.0, "{model} 120 deg bend: {:.2}", w120[i]);
            assert!(
                w120j[i] <= 25.0,
                "{model} 120 deg junction: {:.2}",
                w120j[i]
            );
            assert!(
                w120_half[i] <= 50.0,
                "{model} 120 deg bend over 0.5 s: {:.2}",
                w120_half[i]
            );
            assert!(
                w120_60fps[i] <= 9.5,
                "{model} 120 deg bend at 60 fps: {:.2}",
                w120_60fps[i]
            );
            assert!(
                w120j_60fps[i] <= 26.0,
                "{model} 120 deg junction at 60 fps: {:.2}",
                w120j_60fps[i]
            );
        }
    }

    #[test]
    fn passing_mid_bend_preserves_paused_and_redraw_continuity() {
        use super::super::bridges;
        let make_road = |shift_y: f32| {
            let bits = (1 << 3) | (1 << 2);
            let mut road = bridges::course(0, 1, bits, 3, None, [0.; 2]);
            let [x, y] = *road.last().unwrap();
            road.insert(0, [-200., 0.]);
            road.push([x * 6., y * 6.]);
            for p in &mut road {
                p[1] += shift_y;
            }
            road
        };
        let road = make_road(0.);
        let moved_road = make_road(20.);
        let lay_from = |pts: &[[f32; 2]]| {
            let pts = pts.to_vec();
            move |t: u32, _: Option<u32>, after: Option<u32>| match (t, after) {
                (0, Some(1)) => pts.clone(),
                (2, Some(1)) => pts.iter().rev().copied().collect(),
                _ => vec![],
            }
        };
        for era in [3, 5, 7] {
            let setup = || {
                let mut c = Caravans::default();
                c.set(vec![route(0, 2, 1, era), route(2, 0, 1, era)], none());
                c.lay(lay_from(&road), |_, _| None, |_| true);
                c.next.fill(1e6);
                let meet = c.ways[0].long / 2.;
                c.out = (0..2)
                    .map(|k| {
                        let end = if k == 0 { meet } else { c.ways[k].long - meet };
                        let mut w =
                            Walker::new(k, (end - 5. * c.routes[k].kind().1).max(50.), &c.ways[k]);
                        w.lane = LANE[0];
                        w
                    })
                    .collect();
                c.clock = 0.;
                c
            };
            let (mut steady, mut redrawn) = (setup(), setup());
            let mut saw_mid_ramp = false;
            let mut last_t = 0.;
            for frame in 1..=80 {
                let t = frame as f32 / RATE as f32;
                last_t = t;
                steady.go(t);
                redrawn.go(t);
                let want: Vec<Shown> = steady.shown(&[]).collect();
                let got: Vec<Shown> = redrawn.shown(&[]).collect();
                assert_eq!(got, want, "era {era} frame {frame}");
                let ramping = redrawn
                    .out
                    .iter()
                    .any(|w| w.look.is_some_and(|l| l > 0.05 && l < 0.95));
                if ramping && !saw_mid_ramp {
                    saw_mid_ramp = true;
                    // Repeated paused draw at the exact mid-pass instant never drifts.
                    redrawn.go(t);
                    assert_eq!(
                        redrawn.shown(&[]).collect::<Vec<_>>(),
                        want,
                        "paused mid-pass era {era} frame {frame}"
                    );
                    // Redrawing an unchanged road mid-pass preserves look-ahead and heading.
                    redrawn.stir();
                    redrawn.lay(lay_from(&road), |_, _| None, |_| true);
                    redrawn.go(t);
                    assert_eq!(
                        redrawn.shown(&[]).collect::<Vec<_>>(),
                        want,
                        "unchanged redraw mid-pass era {era} frame {frame}"
                    );
                }
            }
            assert!(saw_mid_ramp, "era {era} never ramped look-ahead mid-bend");
            // Moving the road mid-trip drops stale rear axle, look-ahead, and step.
            let snap: Vec<(usize, f32, f32)> = redrawn
                .out
                .iter()
                .map(|w| (w.route, w.gone, w.lane))
                .collect();
            redrawn.stir();
            redrawn.lay(lay_from(&moved_road), |_, _| None, |_| true);
            let mut fresh = Caravans::default();
            fresh.set(vec![route(0, 2, 1, era), route(2, 0, 1, era)], none());
            fresh.lay(lay_from(&moved_road), |_, _| None, |_| true);
            fresh.next.fill(1e6);
            fresh.out = snap
                .into_iter()
                .map(|(r, gone, lane)| {
                    let mut w = Walker::new(r, gone, &fresh.ways[r]);
                    w.lane = lane;
                    w
                })
                .collect();
            let want_moved: Vec<Shown> = fresh.shown(&[]).collect();
            redrawn.go(last_t);
            assert_eq!(
                redrawn.shown(&[]).collect::<Vec<_>>(),
                want_moved,
                "moved redraw mid-pass era {era}"
            );
        }
    }
}
