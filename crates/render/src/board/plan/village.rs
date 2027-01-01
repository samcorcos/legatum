//! An early town without Walls starts as a village: a few paths worn into the grass, houses along them in loose groups, a hall by
//! the square, gardens behind. One path leads out of the hex, before any road does.
//!
//! The largest is worked out whole, whatever the size: every house has a number, and a smaller one shows the first of them. So a
//! town that grows only ever adds to what stands. A road takes away what stands in its way, and the next numbers
//! come in its place.
use super::worn::PATH;
use super::*;
use crate::board::towns;

/// How many houses it has by its people: few, that tell what age it is.
const HOMES: [usize; 20] = [
    7, 10, 13, 16, 18, 20, 22, 28, 31, 34, 37, 40, 44, 46, 48, 50, 52, 54, 56, 58,
];
/// Inside Walls room is dear, and houses stand closer: so many for every five.
const WALLED: usize = 8;
/// After how many houses each garden comes, and each of the greater buildings.
const GARDENS: [usize; 14] = [2, 4, 7, 10, 14, 18, 24, 27, 30, 35, 40, 45, 50, 55];
const GREAT: [usize; 3] = [24, 33, 44];
/// The people of each size when it begins (`towns::SIZES`), and how far its houses go. The first two keep inside their hex.
const STAGES: [(u8, f32); 4] = [(1, 21.), (4, 27.), (8, 37.), (13, 45.5)];
/// What tells a larger town from a smaller at a glance: the size and the people it comes with.
const PALACE: (usize, u8) = (1, 5);
const TEMPLE: (usize, u8) = (2, 8);
/// The palace stands a little larger than a house of its kind would, so that it shows from afar.
const PALATIAL: f32 = 1.2;
/// How many ways to lay the paths are tried, and what the great buildings may cost for the first that will do.
const DRAWS: usize = 24;
const GOOD: f32 = 24.;
/// How much a town leaves to the side of its hex where it may not pass.
const HEDGE: f32 = 1.6;
/// What a house leaves free beside a path.
const VERGE: f32 = 1.05;
/// Where the garrison of a small one stands, one alone or two (`Board::before`), and how much room it has. That of a large one
/// stands in the middle, where low houses make way.
const GUARDS: [[f32; 2]; 3] = [[0., 24.4], [-7.9, 23.], [7.9, 23.]];
const GUARD: f32 = 7.6;
/// Between six roads there is only room for one a little smaller.
const TIGHT: f32 = 0.8;
/// How many places are tried for each.
const TRIES: usize = 500;
/// What it costs when there is no place at all for a great building.
const NOWHERE: f32 = 60.;
/// A garden's turn is kept in so many steps of half a circle, and its crop is one of eight (`gardened` in ground.wgsl).
const TURNS: f32 = 32.;
const CROPS: usize = 8;

/// The people of a village, or none if a town of this age is something else.
pub fn people(age: usize, people: u32) -> Option<u8> {
    (age == 0).then_some(people.clamp(1, HOMES.len() as u32) as u8)
}

fn homes(people: u8) -> usize {
    HOMES[usize::from(people).clamp(1, HOMES.len()) - 1]
}

/// Which size so many people make.
fn stage(people: u8) -> usize {
    let from = |s: &(u8, f32)| people >= s.0;
    STAGES.iter().rposition(from).unwrap_or(0)
}

/// Something that has a place, the roads that would run through it, and how many people it comes with.
#[derive(Clone, Copy)]
struct Spoken<T> {
    own: T,
    across: u8,
    from: u8,
}

/// A bed of one crop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Garden {
    bed: Place,
    crop: u8,
    turn: u8,
}

impl Garden {
    /// How far a place lies from its edge, less than 0 inside.
    fn from(&self, at: [f32; 2]) -> f32 {
        let [x, y] = turned(
            [at[0] - self.bed.at[0], at[1] - self.bed.at[1]],
            -self.bed.turn,
        );
        let [a, b] = [x.abs() - self.bed.half[0], y.abs() - self.bed.half[1]];
        a.max(0.).hypot(b.max(0.)) + a.max(b).min(0.)
    }
}

/// What a plan knows of a village besides its houses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Village {
    pub gardens: Vec<Garden>,
    /// How dark its yards are, as `towns::ground` has it.
    pub dark: u8,
}

/// A bent way through these places.
pub(super) fn way(through: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let at = |k: isize| through[k.clamp(0, through.len() as isize - 1) as usize];
    let mut out = vec![];
    for k in 0..through.len() as isize - 1 {
        let [a, b, c, d] = [k - 1, k, k + 1, k + 2].map(at);
        for s in 0..6 {
            let t = s as f32 / 6.;
            out.push([0, 1].map(|i| {
                let bend = 2. * a[i] - 5. * b[i] + 4. * c[i] - d[i];
                let twist = 3. * b[i] - a[i] - 3. * c[i] + d[i];
                0.5 * (2. * b[i] + (c[i] - a[i]) * t + bend * t * t + twist * t * t * t)
            }));
        }
    }
    out.push(at(through.len() as isize));
    out
}

/// The place so far along a way, and the direction there.
fn along(way: &[[f32; 2]], mut far: f32) -> Option<([f32; 2], f32)> {
    for s in way.windows(2) {
        let [dx, dy] = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
        let long = dx.hypot(dy);
        if far <= long {
            let t = far / long.max(1e-6);
            return Some(([s[0][0] + t * dx, s[0][1] + t * dy], dy.atan2(dx)));
        }
        far -= long;
    }
    None
}

/// Beside a path, where a house may stand.
struct Spot {
    /// Its number for the dice.
    n: usize,
    lane: usize,
    /// How many rows behind the path, and on which side of it.
    row: usize,
    flank: usize,
    at: [f32; 2],
    dir: f32,
}

struct Builder<'a> {
    site: &'a Site<'a>,
    lots: &'a [Lot],
    ways: [[Place; 3]; 6],
    lanes: Vec<Vec<[f32; 2]>>,
    /// Everything that has a place, in the order it comes.
    houses: Vec<Spoken<Place>>,
    gardens: Vec<Spoken<Garden>>,
    /// The Walls it may get, at each size.
    around: Vec<Walls>,
}

impl Builder<'_> {
    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 2000 + salt) as f32
    }

    fn across(&self, p: &Place) -> u8 {
        let runs = |e: &usize| self.ways[*e].iter().any(|w| w.meets(p, 0.));
        (0..6).filter(runs).map(|e| 1 << e).sum()
    }

    /// Whether the land is open there for a town of this size, or so much further out.
    fn land(&self, at: [f32; 2], stage: usize, more: f32) -> bool {
        let shut = |e: &usize| stage < 2 || self.site.room.shut >> e & 1 == 1;
        let inside = (0..6).filter(shut).all(|e| {
            let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
            at[0] * cos + at[1] * sin < 0.5 * HEX_W - HEDGE
        });
        at[0].hypot(at[1]) < STAGES[stage].1 + more && inside && (self.site.room.dry)(at) > BANK
    }

    /// Nothing high stands where the garrison of a large town will.
    fn room(&self, p: &Place, stage: usize, verge: f32, apart: f32) -> bool {
        let low = self.lots[p.lot].high * self.site.scale * p.large < LOW;
        (low || p.distance([0.; 2]) > PARADE) && self.clear(p, (stage, 0.), verge, apart)
    }

    fn clear(&self, p: &Place, (stage, more): (usize, f32), verge: f32, apart: f32) -> bool {
        let corners = p.corners(0.);
        corners.iter().all(|&c| self.land(c, stage, more))
            && (stage > 1 || GUARDS.iter().all(|&g| p.distance(g) > GUARD))
            // A path is a row of short steps, and no house is as narrow as one.
            && self.lanes.iter().flatten().all(|&at| p.distance(at) > verge)
            && !self.houses.iter().any(|o| o.own.meets(p, apart))
            && !self.gardens.iter().any(|g| g.own.bed.meets(p, apart))
    }

    fn place(&self, lot: usize, at: [f32; 2], turn: f32, large: f32) -> Place {
        let half = self.lots[lot].half.map(|h| h * self.site.scale * large);
        Place {
            large,
            ..Place::new(lot, at, turn, half)
        }
    }

    /// A house at such a spot, if there is room.
    fn beside(
        &self,
        spot: &Spot,
        lot: usize,
        (n, again): (usize, usize),
        side: usize,
        stage: usize,
    ) -> Option<Spoken<Place>> {
        let deep = self.lots[lot].half[1] * self.site.scale;
        // The first path keeps the room of a road.
        let clear = if spot.lane == 0 {
            ROAD + 0.25
        } else {
            VERGE + 0.2
        };
        let loose = (1.3 + 2. * again as f32) * self.dice(18, n);
        let off = clear + deep + loose + spot.row as f32 * (1.6 * deep + 0.6);
        // A house whose front looks south, along +y, stands north of its path.
        let back = spot.dir + spot.flank as f32 * PI;
        let turn = back + 0.34 * (self.dice(19, n) - 0.5);
        let [x, y] = turned([0., -off], back);
        let own = self.place(lot, [spot.at[0] + x, spot.at[1] + y], turn, 1.);
        let across = self.across(&own);
        let open = across >> side & 1 == 0 && self.room(&own, stage, VERGE, 0.3);
        open.then_some(Spoken {
            own,
            across,
            from: STAGES[stage].0,
        })
    }

    /// Whether the Walls a town may get at this size would hold it.
    fn held(&self, p: &Place, stage: usize) -> bool {
        let own = p.reach(&self.lots[p.lot], self.site.scale * p.large);
        own.iter().all(|&c| self.around[stage].holds(c))
    }

    /// Keep the ground of one great building, and a second and a third place for when roads come through the first. Nothing else ever
    /// stands in any of them. They may overlap, since it only stands in one. `at` gives its `k`th try: the place, the turn and what
    /// it costs. Returns the cost of the first, too.
    fn landmark(
        &self,
        lot: Option<(usize, f32)>,
        (stage, from): (usize, u8),
        shut: u8,
        at: impl Fn(usize) -> ([f32; 2], f32, f32),
    ) -> (f32, Vec<Spoken<Place>>) {
        let (mut first, mut out) = (NOWHERE, Vec::<Spoken<Place>>::new());
        let Some((lot, large)) = lot else {
            return (0., out);
        };
        for nth in 0..3 {
            let Some(hit) = no_road(nth, &out) else {
                break;
            };
            let mut best: Option<(f32, Spoken<Place>)> = None;
            for k in 0..TRIES {
                let (at, turn, mut cost) = at(TRIES * nth + k);
                // Near the first, so that the larger ones keep little ground between them.
                let first = out.first().map_or(at, |o| o.own.at);
                cost +=
                    if stage == 0 { 0. } else { 0.2 } * (at[0] - first[0]).hypot(at[1] - first[1]);
                let dear = |cost: f32| best.as_ref().is_some_and(|b| b.0 <= cost);
                if dear(cost) {
                    continue;
                }
                let large = large * if nth == 2 { TIGHT } else { 1. };
                let own = self.place(lot, at, turn, large);
                let across = self.across(&own);
                cost += 2.5 * across.count_ones() as f32;
                let open = across & (hit | shut) == 0
                    && !dear(cost)
                    && own.distance([0.; 2]) > PARADE
                    && self.clear(&own, (stage, 0.), VERGE, 0.5);
                if !open {
                    continue;
                }
                // A temple never makes way for a garrison, and none is left outside the Walls.
                cost += match self.held(&own, stage) {
                    true => 0.,
                    // Any other finds room nearby when they come.
                    false if stage < 2 => 8.,
                    false => 40.,
                };
                cost += if stage < 2 { 0. } else { temple_way(&own).0 };
                if !dear(cost) {
                    best = Some((cost, Spoken { own, across, from }));
                }
            }
            let Some((cost, best)) = best else {
                continue;
            };
            if out.is_empty() {
                first = cost;
            }
            out.push(best);
        }
        // A temple should have a place whatever roads there will be.
        if stage > 1 && out.iter().all(|o| o.across != 0) {
            first += 3.;
        }
        (first, out)
    }

    /// The next garden: behind the houses or right by a path, its rows along it or across.
    fn garden(&self, nth: usize, stage: usize) -> Option<Spoken<Garden>> {
        let tries = (0..160).filter_map(|k| {
            let n = 100 * nth + k;
            let lane = &self.lanes[k % self.lanes.len()];
            let out = 5. + [17., 17., 28., 38.][stage] * self.dice(31, n);
            let (at, dir) = along(lane, out)?;
            let step = PI / TURNS;
            let turn = ((dir + 0.5 * PI * f32::from(self.dice(32, n) < 0.4)) / step).round();
            let half = [2.9 + 1.5 * self.dice(33, n), 2. + 0.9 * self.dice(34, n)];
            let side = if self.dice(35, n) < 0.5 { 1. } else { -1. };
            let off = VERGE + half[1].max(1.5) + 9. * self.dice(36, n);
            let at = [
                at[0] - side * off * dir.sin(),
                at[1] + side * off * dir.cos(),
            ];
            let bed = Place::new(0, at, turn * step, half);
            let across = self.across(&bed);
            // Near the houses, but not among the first of them.
            let house = (self.houses.iter()).map(|o| o.own.distance(at));
            let house = house.fold(f32::MAX, f32::min);
            let cost = (house - half[0] - 1.).abs()
                + 3. * self.dice(37, n)
                + 0.5 * across.count_ones() as f32;
            let garden = Garden {
                bed,
                crop: (self.dice(38, nth) * CROPS as f32) as u8,
                turn: turn.rem_euclid(TURNS) as u8,
            };
            let far = [8., 8., 20., 27.][stage];
            let open = at[0].hypot(at[1]) > far && self.clear(&bed, (stage, 0.), VERGE, 0.35);
            let new = Spoken {
                own: garden,
                across,
                from: STAGES[stage].0,
            };
            open.then_some((cost, new))
        });
        least(tries).map(|g| g.1)
    }
}

/// The sides whose roads must miss the next place of a great building: those that run through its first one, and all of them for the
/// last. None if it needs no more.
fn no_road(nth: usize, all: &[Spoken<Place>]) -> Option<u8> {
    if all.iter().any(|h| h.across == 0) {
        return None;
    }
    Some(match nth {
        0 => 0,
        1 => all.first().map_or(0, |h| h.across),
        _ => 0b11_1111,
    })
}

/// The places of the hall, the temple and the palace.
type Great = [Vec<Spoken<Place>>; 3];

/// How dear a place is for the temple, and whether it would make way for a garrison there. It should never do so for one on
/// horseback, two on foot, their siege gear or an aircraft. The ring of a chariot or an elephant is larger than so large a
/// building can leave it inside the Walls (`Place::under_piece`).
fn temple_way(p: &Place) -> (f32, bool) {
    use crate::board::{
        AIR_BEHIND, AIR_BESIDE, AIR_WIDE, GEAR_ALONE, GEAR_PAIRED, ON_FOOT, ON_HORSE, PAIR, WIDEST,
    };
    let takes = [
        ([0.; 2], ON_HORSE),
        (PAIR, ON_FOOT),
        (PAIR.map(|v| -v), ON_FOOT),
        (GEAR_ALONE, ON_FOOT),
        (GEAR_PAIRED, ON_FOOT),
        (AIR_BESIDE, AIR_WIDE),
        (AIR_BEHIND, AIR_WIDE),
    ];
    let near = takes.iter().any(|&(at, wide)| p.distance(at) < wide);
    // So near that it would have to make way (`Place::under_piece`).
    let under = (takes.iter()).any(|&(at, wide)| p.distance(at) < wide.min(ON_FOOT) + 0.02);
    let wide = (WIDEST - p.distance([0.; 2])).max(0.);
    (0.3 * wide + if near { 40. } else { 0. }, under)
}

/// The paths of a town from its square, the first of them out of its hex. The last two only show in a large one. Each `draw` lays
/// others.
fn paths(site: &Site, square: [f32; 2], draw: usize) -> (usize, Vec<Vec<[f32; 2]>>) {
    let dice =
        |salt: i64, n: usize| rnd(site.tile as i64, (n + 10 * draw) as i64, 2000 + salt) as f32;
    let first = (6. * dice(0, 0)) as usize;
    let dry = |e: &usize| {
        let gate = gate(*e);
        (3..=10).all(|k| (site.room.dry)(gate.map(|v| 0.1 * k as f32 * v)) > 3.)
    };
    let side = (0..6).map(|k| (first + k) % 6);
    let side = side.clone().find(dry).unwrap_or(first);
    let from = |[x, y]: [f32; 2], a: f32, far: f32| [x + far * a.cos(), y + far * a.sin()];
    let [gate, elbow, _] = road(square, side);
    let sway = 1.4 * (dice(1, 0) - 0.5);
    let out = [
        square,
        elbow,
        [
            0.72 * gate[0] - sway * gate[1] * 0.06,
            0.72 * gate[1] + sway * gate[0] * 0.06,
        ],
        gate.map(|v| 0.95 * v),
    ];
    let back = side as f32 * FRAC_PI_3 + PI + 1.1 * (dice(2, 0) - 0.5);
    let bend = 0.9 * (dice(3, 0) - 0.5);
    let back = [
        square,
        from(square, back + bend, 9.),
        from(square, back, 19.),
        from(square, back - 0.6 * bend, 28.),
        from(square, back + 0.2 * bend, 46.),
    ];
    let mut lanes = vec![way(&out), way(&back)];
    // The third leaves one of them a little way from the square, to one side or the other.
    let of = usize::from(dice(4, 0) < 0.6);
    let (fork, dir) = along(&lanes[of], 7. * dice(5, 0)).unwrap_or((square, 0.));
    let turn = (0.36 + 0.22 * dice(6, 0)) * PI;
    let a = dir + if dice(7, 0) < 0.5 { turn } else { -turn };
    let bend = 0.8 * (dice(8, 0) - 0.5);
    lanes.push(way(&[
        fork,
        from(fork, a + bend, 7.),
        from(fork, a, 15.),
        from(fork, a - bend, 23.),
        from(fork, a + 0.3 * bend, 40.),
    ]));
    for k in 0..2 {
        let far = 13. + 4. * dice(50, k);
        let Some((fork, dir)) = along(&lanes[1 + k], far) else {
            continue;
        };
        // On the side with more room: away from the other of the two.
        let other = along(&lanes[2 - k], far).map_or(square, |o| o.0);
        let [_, off] = turned([other[0] - fork[0], other[1] - fork[1]], -dir);
        let left = off < 0.;
        let turn = (0.3 + 0.16 * dice(51, k)) * PI;
        let a = dir + if left { turn } else { -turn };
        lanes.push(way(&[fork, from(fork, a, 9.), from(fork, a - 0.3, 26.)]));
    }
    // They end at the water and where the town may not go.
    let last = STAGES[STAGES.len() - 1].1;
    let room = Room {
        reach: last,
        ..site.room
    };
    for lane in &mut lanes {
        let open = |at: &[f32; 2]| (site.room.dry)(*at) > 2.4 && room.inside(*at) > 0.;
        let end = lane.iter().position(|at| !open(at)).unwrap_or(lane.len());
        lane.truncate(end);
    }
    lanes.retain(|l| l.len() > 2);
    (side, lanes)
}

/// Set out a town of this many people.
pub fn plan(lots: &[Lot], people: u8, dark: u8, site: &Site) -> Plan {
    let middle = square(site.tile);
    let mut town = Builder {
        site,
        lots,
        ways: std::array::from_fn(|e| stretches(middle, e)),
        lanes: vec![],
        houses: vec![],
        gardens: vec![],
        around: (STAGES.iter())
            .map(|&(from, _)| {
                let reach = towns::reach(0, from.into(), true);
                Walls::widest(towns::walls("ancient"), &Room { reach, ..site.room })
            })
            .collect(),
    };
    let area = |l: usize| 4. * lots[l].half[0] * lots[l].half[1] * site.scale * site.scale;
    let mut all: Vec<usize> = (0..lots.len()).filter(|&l| lots[l].house).collect();
    all.sort_by(|&a, &b| area(a).total_cmp(&area(b)).then(a.cmp(&b)));
    let usual = all.get(all.len() / 2).map_or(0., |&l| area(l));
    let (plain, large): (Vec<usize>, Vec<usize>) = (all.iter().copied())
        .filter(|&l| area(l) < 2.2 * usual)
        .partition(|&l| area(l) < 1.35 * usual);
    let named = |name: &str| lots.iter().position(|l| l.model == name);
    let dice = |salt: i64, n: usize| rnd(site.tile as i64, n as i64, 2000 + salt) as f32;
    let round = |k: usize, salt: i64, from: f32, more: f32| {
        let (a, out) = (dice(salt, k) * TAU, from + more * dice(salt + 1, k));
        (
            [middle[0] + out * a.cos(), middle[1] + out * a.sin()],
            a,
            out,
        )
    };
    // Their fronts look to the viewer more or less, and a little to the square.
    let front = |k: usize, a: f32| 0.5 * a.cos().clamp(-0.7, 0.7) + 0.2 * (dice(12, k) - 0.5);
    // The paths leave the great buildings their ground, which they have from the start whatever size they come with: the temple
    // behind the garrison's place, seen from the south, or else beside it, the hall by the square and the palace away from both.
    let mut best: Option<(f32, usize, Great)> = None;
    for draw in 0..DRAWS {
        let (side, lanes) = paths(site, middle, draw);
        let old = std::mem::replace(&mut town.lanes, lanes);
        let temple = named("temple").map(|l| (l, 1.));
        let (a, temples) = town.landmark(temple, TEMPLE, 0, |k| {
            let off = 2.2 * (dice(20, k) - 0.5) * (1. + (k % TRIES) as f32 / (0.5 * TRIES as f32));
            let out = 21. + 9. * dice(21, k);
            // Between the two roads at the back, when there is one on every side.
            let (off, out) = if k >= 2 * TRIES {
                (0.08 * off, 22.8 + 0.3 * (out - 21.))
            } else {
                (off, out)
            };
            let at = [out * off.sin(), -out * off.cos()];
            let cost = 4. * off.abs() + 0.2 * (out - 24.).abs();
            (at, 0.5 * off.clamp(-0.6, 0.6), cost)
        });
        town.houses.extend(&temples);
        // The place of the temple, the first to be seen from afar, counts for more.
        let a = 3. * a;
        if best.as_ref().is_some_and(|best| best.0 <= a) {
            (town.lanes, town.houses) = (old, vec![]);
            continue;
        }
        let (b, halls) = town.landmark(named("hall").map(|l| (l, 1.)), (0, 1), 1 << side, |k| {
            let (at, a, out) = round(k, 10, 5., 14.);
            (at, front(k, a), 0.2 * (out - 5.))
        });
        town.houses.extend(&halls);
        let palace = named("palace").map(|l| (l, PALATIAL));
        let (c, palaces) = town.landmark(palace, PALACE, 1 << side, |k| {
            let (at, a, out) = round(k, 24, 11., 15.);
            let near = |h: &Spoken<Place>| (17. - h.own.distance(at)).max(0.);
            let near = halls.iter().map(near).fold(0., f32::max);
            (at, front(k, a), 0.1 * (out - 11.) + near)
        });
        town.houses.clear();
        if best.as_ref().is_some_and(|best| best.0 <= a + b + c) {
            town.lanes = old;
        } else {
            best = Some((a + b + c, side, [halls, temples, palaces]));
        }
        if a + b + c < GOOD {
            break;
        }
    }
    let Some((_, side, [mut halls, mut temples, mut palaces])) = best else {
        unreachable!("there is always a first draw")
    };
    town.houses = [&halls[..], &temples, &palaces].concat();
    let marks = town.houses.len();
    // Where a house may stand: along each path on both sides, and here and there behind the first row.
    let weights = [
        0.85,
        0.85 + 0.5 * town.dice(13, 0),
        0.9 + 0.6 * town.dice(13, 1),
    ];
    let mut spots = vec![];
    for (l, lane) in town.lanes.iter().enumerate() {
        // The late paths start a way out.
        let (from, weight) = weights.get(l).map_or((14., 1.), |w| (0., *w));
        for step in 0..76 {
            let far = 2.5 + 0.62 * step as f32;
            let Some((at, dir)) = along(lane, far) else {
                break;
            };
            for k in 0..8 {
                let (flank, row) = (k % 2, k / 2);
                let n = 1000 * l + 8 * step + k;
                // Houses stand in groups, with a gap of grass or a garden between two.
                let group = (0.42 * far + TAU * town.dice(14, 10 * l + k)).sin();
                let gap = if group > 0.62 { 9. } else { 0. };
                let cost = from + weight * far + 4. * row as f32 + 5. * town.dice(15, n) + gap;
                let spot = Spot {
                    n,
                    lane: l,
                    row,
                    flank,
                    at,
                    dir,
                };
                spots.push((cost, spot));
            }
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.n.cmp(&b.1.n)));
    let great_lots: Vec<usize> = (all.iter().copied())
        .filter(|&l| lots[l].model != "hall" && lots[l].model != "temple")
        .filter(|&l| (2.2..4.5).contains(&(area(l) / usual)))
        .collect();
    let mut used = vec![false; spots.len()];
    // First what the smallest size has room for, with some to spare for the roads, then what each larger one adds.
    for (stage, &(from, ..)) in STAGES.iter().enumerate() {
        let last = STAGES
            .get(stage + 1)
            .map_or(HOMES.len(), |s| usize::from(s.0) - 1);
        let most = HOMES[last - 1] + 6;
        // Every spot is tried again with other houses, a little further off.
        let tries = (0..3).flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)));
        for (again, (s, spot)) in tries {
            let n = spot.1.n + 100_000 * again;
            let many = town.houses.len() - marks;
            if many >= most {
                break;
            }
            if used[s] {
                continue;
            }
            let garden = town.gardens.len();
            if GARDENS.get(garden).is_some_and(|&after| many >= after) {
                // One that has no place is no bed at all, and keeps its number.
                let none = Garden {
                    bed: Place::new(0, [999.; 2], 0., [0.; 2]),
                    crop: 0,
                    turn: 0,
                };
                let none = Spoken {
                    own: none,
                    across: 0,
                    from,
                };
                town.gardens
                    .push(town.garden(garden, stage).unwrap_or(none));
            }
            // The greater buildings come among the later houses.
            let great = GREAT.iter().position(|&n| n == many);
            let great = great.and_then(|k| great_lots.get(k % great_lots.len().max(1)).copied());
            let from = if many > 6 && !large.is_empty() && town.dice(16, n) < 0.12 {
                &large
            } else {
                &plain
            };
            let pick = from.get((town.dice(17, n) * from.len() as f32) as usize);
            let Some(lot) = great.or(pick.copied()) else {
                break;
            };
            if let Some(own) = town.beside(&spots[s].1, lot, (n, again), side, stage) {
                used[s] = true;
                town.houses.push(own);
            }
        }
    }
    // Walls go round what stands: as far out as they may, and then in as close as it lets them, whatever roads there are. The
    // gardens inside them are built over.
    let size = stage(people);
    let widest = |stage: usize| {
        let reach = towns::reach(0, STAGES[stage].0.into(), true);
        let room = Room { reach, ..site.room };
        site.walls.map(|large| Walls::widest(large, &room))
    };
    let holds = |walls: &Option<Walls>, p: &Place| {
        let own = || p.reach(&lots[p.lot], site.scale * p.large);
        walls
            .as_ref()
            .is_none_or(|w| own().iter().all(|&c| w.holds(c)))
    };
    let mut more: Vec<Vec<Spoken<Place>>> = vec![vec![]; STAGES.len()];
    let mut main = town.houses[marks..].to_vec();
    if site.walls.is_some() {
        town.gardens.clear();
        // A great building that has no room inside them is built anew where it has, in place of what stands there.
        for k in 0..3 {
            let all = [&halls, &temples, &palaces];
            let stage = [0, TEMPLE.0, PALACE.0][k];
            let walls = widest(stage);
            let Some(old) = all[k].first().copied() else {
                continue;
            };
            // A place where a temple would make way for a garrison counts only if there is no better.
            let good = |p: &Place| k != 1 || !temple_way(p).1;
            let held = all[k].iter().filter(|h| holds(&walls, &h.own)).copied();
            let (mut new, poor): (Vec<_>, Vec<_>) = held.partition(|h| good(&h.own));
            if new.len() == all[k].len() {
                continue;
            }
            for nth in new.len()..3 {
                let Some(hit) = no_road(nth, &new) else {
                    break;
                };
                let tries = (0..if k == 1 { 1800 } else { 900 }).filter_map(|t| {
                    let n = 1000 * nth + t;
                    let (a, out) = (dice(61, n) * TAU, STAGES[stage].1 * dice(62, n));
                    let mut at = [out * a.cos(), out * a.sin()];
                    if k == 1 && t >= 900 {
                        // Behind the garrison there is little room between sides that are shut.
                        at = [16. * (dice(61, n) - 0.5), -18. - 10. * dice(62, n)];
                    }
                    let (mut turn, mut large) = (0.4 * (dice(63, n) - 0.5), old.own.large);
                    // Between the two roads at the back, as above, or smaller still where sides that are shut draw the Walls in.
                    let tight = (k, nth) == (1, 2);
                    let least = tight && t >= 900;
                    if tight {
                        let (near, more, size) = if least {
                            (20., 5.5, 0.85)
                        } else {
                            (22.8, 2.7, 1.)
                        };
                        (turn, large) = (0.2 * turn, large * TIGHT * size);
                        at = [3. * (dice(61, n) - 0.5), -near - more * dice(62, n)];
                    }
                    let own = town.place(old.own.lot, at, turn, large);
                    let across = town.across(&own);
                    let others = (0..3).filter(|&o| o != k).flat_map(|o| all[o]);
                    let mut others = others.map(|h| h.own);
                    let crossed =
                        |lane: &[[f32; 2]]| lane.iter().any(|&at| own.distance(at) <= VERGE);
                    let crossed =
                        |n: usize| town.lanes.iter().skip(n).filter(|l| crossed(l)).count();
                    // A side path ends at the temple if it has no other good place.
                    let (ends, blocked) = match k {
                        1 => (crossed(1), crossed(0) > crossed(1)),
                        _ => (0, crossed(0) > 0),
                    };
                    let open = across & hit == 0
                        && holds(&walls, &own)
                        && !others.any(|o| o.meets(&own, 0.5))
                        && !blocked;
                    let gone = main.iter().filter(|h| h.own.meets(&own, 0.3)).count() as f32;
                    let front = (PARADE - own.distance([0.; 2])).max(0.);
                    let far = (at[0] - old.own.at[0]).hypot(at[1] - old.own.at[1]);
                    let way = if k == 1 { temple_way(&own).0 } else { 0. };
                    let way = way + 100. * ends as f32 + if good(&own) { 0. } else { 200. };
                    let way = way + if least { 50. } else { 0. };
                    let cost = gone + front + 0.3 * far + 2. * across.count_ones() as f32 + way;
                    open.then_some((cost, Spoken { own, across, ..old }))
                });
                new.extend(least(tries).map(|b| b.1));
            }
            if k == 1 {
                for lane in town.lanes.iter_mut().skip(1) {
                    let met = |at: &[f32; 2]| new.iter().any(|h| h.own.distance(*at) <= VERGE);
                    lane.truncate(lane.iter().position(met).unwrap_or(lane.len()));
                }
                town.lanes.retain(|l| l.len() > 2);
            }
            new.extend(poor);
            main.retain(|h| new.iter().all(|o| !o.own.meets(&h.own, 0.3)));
            *[&mut halls, &mut temples, &mut palaces][k] = new;
        }
        town.houses = [&halls[..], &temples, &palaces, &main].concat();
        for stage in 0..=size {
            let walls = widest(stage);
            let until = STAGES.get(stage + 1).map_or(HOMES.len() as u8, |s| s.0 - 1);
            let inside = main.iter().filter(|h| h.from <= until);
            let mut many = inside.filter(|h| holds(&walls, &h.own)).count();
            let most = homes(until) * WALLED / 5 + 12;
            // First some near the Walls, so that these go further round a larger town, then along the paths, and then wherever no path
            // comes to.
            let far = towns::reach(0, STAGES[stage].0.into(), true);
            let few = most.min(many + 8);
            for k in 0..900 {
                let (least, most) = if k < 300 { (0.44, few) } else { (0., most) };
                if k == 300 {
                    for (again, (s, spot)) in
                        (3..6).flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)))
                    {
                        if many >= most {
                            break;
                        }
                        let n = spot.1.n + 100_000 * again;
                        let lot = plain[(town.dice(17, n) * plain.len() as f32) as usize];
                        if used[s] {
                            continue;
                        }
                        let new = town.beside(&spot.1, lot, (n, again - 3), side, stage);
                        if let Some(own) = new.filter(|h| holds(&walls, &h.own)) {
                            used[s] = true;
                            many += 1;
                            more[stage].push(own);
                            town.houses.push(own);
                        }
                    }
                }
                if many >= most {
                    continue;
                }
                let n = 1_000_000 * (stage + 1) + k;
                let a = dice(64, n) * TAU;
                let out = far * (least + (1. - least) * dice(65, n)).sqrt();
                let at = [out * a.cos(), out * a.sin()];
                let lot = plain[(dice(17, n) * plain.len() as f32) as usize];
                let own = town.place(lot, at, front(n, a), 1.);
                let low = lots[lot].high * site.scale < LOW;
                if (low || own.distance([0.; 2]) > PARADE)
                    && holds(&walls, &own)
                    && town.clear(&own, (stage, 8.), VERGE, 0.4)
                {
                    let own = Spoken {
                        own,
                        across: town.across(&own),
                        from: STAGES[stage].0,
                    };
                    many += 1;
                    more[stage].push(own);
                    town.houses.push(own);
                }
            }
        }
    }
    let walls = widest(size);
    // What stands with these roads, at this size.
    let known = |h: &Spoken<Place>| h.from <= people && holds(&walls, &h.own);
    let stands = |across: u8| across & site.roads == 0;
    // In the order they come: with the first size whose Walls have room for it.
    let sizes: Vec<_> = (0..STAGES.len()).map(widest).collect();
    let comes = |h: &Spoken<Place>| {
        let from = stage(h.from);
        (from..sizes.len())
            .find(|&s| holds(&sizes[s], &h.own))
            .unwrap_or(sizes.len())
    };
    let mut numbered: Vec<(usize, Spoken<Place>)> = (STAGES.iter().zip(&more))
        .flat_map(|(&(from, _), more)| {
            let own = main.iter().filter(move |h| h.from == from);
            own.map(|h| (comes(h), *h))
                .chain(more.iter().map(|h| (stage(h.from), *h)))
        })
        .collect();
    numbered.sort_by_key(|h| h.0);
    let numbered: Vec<Spoken<Place>> = numbered.into_iter().map(|h| h.1).collect();
    let mut places = vec![];
    let on_square = |l: &Lot| !l.house && l.from < 3.5 && l.half[0] * l.half[1] < 4.;
    if let Some(lot) = lots.iter().position(on_square)
        && town.land(middle, 0, 0.)
    {
        places.push(town.place(lot, middle, 0., 1.));
    }
    for one in [&halls, &temples, &palaces] {
        let first = one.iter().find(|h| known(h) && stands(h.across));
        places.extend(first.map(|h| h.own));
    }
    let crowd = if walls.is_some() { WALLED } else { 5 };
    let many = homes(people) * crowd / 5;
    let own = numbered.iter().filter(|h| known(h) && stands(h.across));
    places.extend(own.take(many).map(|h| h.own));
    let gardens: Vec<Garden> = (town.gardens.iter().zip(GARDENS))
        .filter(|(g, after)| *after < homes(people) && g.from <= people && stands(g.across))
        .map(|(g, _)| g.own)
        .filter(|g| g.bed.at[0] < 99.)
        .collect();
    let walls = walls.as_ref().map(|walls| {
        let all = halls
            .iter()
            .chain(&temples)
            .chain(&palaces)
            .chain(&numbered);
        let all = all.filter(|h| stage(h.from) <= size && holds(&Some(walls.clone()), &h.own));
        let all: Vec<_> = all
            .flat_map(|h| h.own.reach(&lots[h.own.lot], site.scale * h.own.large))
            .collect();
        walls.clone().round(&all, &site.room)
    });
    // Trees at the corners of the gardens and behind the houses. Each belongs to one of them and comes with it.
    let trees: Vec<usize> = (0..lots.len())
        .filter(|&l| !lots[l].house && lots[l].part == "town" && lots[l].high > 1.)
        .filter(|&l| lots[l].half[0] < 1.3 && lots[l].half[0] == lots[l].half[1])
        .collect();
    let mut grown: Vec<Place> = vec![];
    let hosts = (town.gardens.iter().map(|g| (g.own.bed, true, g.from)))
        .chain(numbered.iter().step_by(3).map(|h| (h.own, false, h.from)))
        .collect::<Vec<_>>();
    for (nth, (host, garden, from)) in hosts.iter().enumerate() {
        let there = if *garden {
            gardens.iter().any(|g| g.bed == *host)
        } else {
            places.contains(host)
        };
        for k in 0..if *garden { 3 } else { 1 } {
            if trees.is_empty() || host.at[0] > 99. {
                break;
            }
            let found = (0..14).find_map(|t| {
                let n = 1000 * nth + 20 * k + t;
                let lot = trees[(town.dice(41, n) * trees.len() as f32) as usize];
                let long = host.half[0].hypot(host.half[1]) + 1. + 2. * town.dice(42, n);
                let a = town.dice(43, n) * TAU;
                let at = [host.at[0] + long * a.cos(), host.at[1] + long * a.sin()];
                let large = 1.5 + 0.8 * town.dice(44, n);
                let p = town.place(lot, at, town.dice(45, n) * TAU, large);
                let clear = town.clear(&p, (stage(*from), 0.), VERGE + 0.2, 0.)
                    && !grown.iter().any(|o| o.meets(&p, 0.3));
                clear.then_some(p)
            });
            if let Some(p) = found {
                grown.push(p);
                if there && stands(town.across(&p)) && holds(&walls, &p) {
                    places.push(p);
                }
            }
        }
    }
    // Where roads took houses away and the next ones have no place either, others come between what is left. They go by the people
    // one by one, so that these too only ever get more, and keep off all that could still come.
    let mut late: Vec<Place> = vec![];
    for people in (1..=people).filter(|_| site.roads != 0) {
        let stage = stage(people);
        let around = widest(stage);
        let own =
            |h: &&Spoken<Place>| h.from <= people && holds(&around, &h.own) && stands(h.across);
        let want = homes(people) * crowd / 5;
        let here: Vec<Place> = (numbered.iter().filter(own).take(want).map(|h| h.own)).collect();
        let far = match &around {
            Some(_) => towns::reach(0, STAGES[stage].0.into(), true),
            None => STAGES[stage].1,
        };
        for t in 0..250 {
            if here.len() + late.len() >= want {
                break;
            }
            let n = 2_000_000 + 1000 * usize::from(people) + t;
            let (a, out) = (dice(71, n) * TAU, far * dice(72, n).sqrt());
            let at = [out * a.cos(), out * a.sin()];
            let lot = plain[(dice(73, n) * plain.len() as f32) as usize];
            let new = town.place(lot, at, front(n, a), 1.);
            let free = |h: &Spoken<Place>| !stands(h.across) || !h.own.meets(&new, 0.3);
            let near = |p: &Place| p.distance(at) < 6.;
            let bed = |g: &&Spoken<Garden>| stands(g.across) && g.own.bed.meets(&new, 0.3);
            let low = lots[lot].high * site.scale < LOW;
            let open = (low || new.distance([0.; 2]) > PARADE)
                && stands(town.across(&new))
                && (stage > 1 || GUARDS.iter().all(|&g| new.distance(g) > GUARD))
                && new
                    .corners(0.)
                    .iter()
                    .all(|&c| town.land(c, stage, if around.is_some() { 8. } else { 0. }))
                && holds(&around, &new)
                && holds(&walls, &new)
                && (town.lanes.iter().flatten()).all(|&at| new.distance(at) > VERGE)
                && town.houses.iter().all(free)
                && !town.gardens.iter().any(|g| bed(&g))
                && !grown.iter().chain(&late).any(|o| o.meets(&new, 0.3))
                && (here.is_empty() && late.is_empty() || here.iter().chain(&late).any(near));
            if open {
                late.push(new);
            }
        }
    }
    places.extend(late);
    let mut plan = Plan {
        places,
        lanes: town.lanes,
        parade: walls.is_some() && site.room.wide(),
        village: walls.is_none().then_some(Village { gardens, dark }),
        walls,
        worn: Default::default(),
    };
    super::worn::wear(&mut plan, lots, site);
    plan
}

impl Village {
    /// How far a place lies from the nearest garden, less than 0 in it, and which that is.
    fn garden(&self, at: [f32; 2]) -> Option<(f32, &Garden)> {
        let all = self.gardens.iter().map(|g| (g.from(at), g));
        all.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn off_gardens(&self, at: [f32; 2]) -> f32 {
        self.garden(at).map_or(f32::MAX, |g| g.0)
    }
}

impl Plan {
    /// How far a place lies from a village's paths, counted as further where the grass takes them back: past its last houses, and
    /// for the one that leads out before the hex ends.
    fn off_paths(&self, at: [f32; 2], house: f32) -> f32 {
        let far = (self.lanes.iter().enumerate()).map(|(k, lane)| {
            let lost = match k {
                0 => 1.6 * ((at[0].hypot(at[1]) - 27.) / 5.).clamp(0., 1.),
                _ => 0.5 * (house - 5.).max(0.),
            };
            from_way(at, lane) + lost
        });
        far.fold(f32::MAX, f32::min)
    }

    pub(super) fn in_village(&self, own: &Village, at: [f32; 2]) -> f32 {
        let house = self.houses(at);
        let path = self.off_paths(at, house) - LANE;
        path.min(house - 1.2)
            .min(own.off_gardens(at))
            .min(self.off_worn(at))
    }

    /// The ground of a village for ground.wgsl, as `works::yard` keeps it: how far the bare earth is, how dark that is, how far the
    /// nearest garden is, and which way its rows run and what grows there.
    pub fn village_ground(&self, own: &Village, at: [f32; 2]) -> [f32; 4] {
        let house = self.houses(at);
        let path = self.off_paths(at, house);
        let dark = f32::from(own.dark);
        // Right beside the houses it is darker than their roofs, so that these can be told from it at any distance.
        let dark = dark + (165. - dark) * (1. - smooth(0.6, 3.4, house));
        let dark = super::worn::walked(dark, path - PATH);
        let dark = self.shade(dark, at);
        let (far, kind) = own.garden(at).map_or((f32::MAX, 0.), |(far, g)| {
            (far, f32::from(g.turn) * 8. + f32::from(g.crop))
        });
        let bed = ((far + 4.) * 32.).clamp(0., 255.);
        let kind = if bed < 255. { kind } else { 0. };
        // A path keeps a clearer edge than a yard.
        let far = (1.7 * (path - PATH)).min(house + 0.5);
        [far.min(1.7 * self.off_worn(at)), dark, bed, kind]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack;

    type Dry = dyn Fn([f32; 2]) -> f32 + Sync;
    const OPEN: &Dry = &|_| f32::MAX;

    /// Checks towns on so many hexes, eight at a time.
    fn each_tile(tiles: usize, check: impl Fn(usize) + Sync) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            loop {
                let tile = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if tile >= tiles {
                    break;
                }
                check(tile);
            }
        };
        std::thread::scope(|all| (0..8).for_each(|_| drop(all.spawn(work))));
    }

    fn ancient() -> Vec<Lot> {
        lots(&Pack::read(&pack::files("town-ancient")).unwrap()).unwrap()
    }

    fn town(lots: &[Lot], (tile, people): (usize, u8), (roads, shut): (u8, u8), dry: &Dry) -> Plan {
        let site = Site {
            tile,
            scale: scale(lots, towns::houses("ancient")),
            roads,
            walls: None,
            room: Room {
                reach: towns::reach(0, people.into(), false),
                shut,
                dry,
            },
        };
        plan(lots, people, 105, &site)
    }

    fn count(lots: &[Lot], plan: &Plan) -> usize {
        plan.places.iter().filter(|p| lots[p.lot].house).count()
    }

    /// A town that grows keeps every house, garden and tree it has, and each of its people brings more houses.
    #[test]
    fn a_town_that_grows_only_adds() {
        let lots = ancient();
        each_tile(24, |tile| {
            for roads in [0, 0b1001, 0b10110] {
                let mut last: Option<Plan> = None;
                for people in 1..=20 {
                    let new = town(&lots, (tile, people), (roads, 0), OPEN);
                    if let Some(old) = &last {
                        let named = format!("{tile} {roads:b} {people}");
                        assert!(old.places.iter().all(|p| new.places.contains(p)), "{named}");
                        let gardens = |p: &Plan| p.village.clone().unwrap().gardens;
                        let new_ = gardens(&new);
                        assert!(gardens(old).iter().all(|g| new_.contains(g)), "{named}");
                        assert!(count(&lots, &new) >= count(&lots, old), "{named}");
                        assert_eq!(old.lanes, new.lanes);
                    }
                    last = Some(new);
                }
            }
        });
    }

    /// Every size has about its number of houses, a hall, and from the size of a city on a temple, whatever roads there are.
    #[test]
    fn a_town_has_what_its_size_has() {
        let lots = ancient();
        let named = |plan: &Plan, name| plan.places.iter().any(|p| lots[p.lot].model == name);
        let without = std::sync::Mutex::new([0; 3]);
        each_tile(60, |tile| {
            for roads in [0, 0b1001] {
                for people in [1u8, 3, 5, 7, 8, 12, 13, 20] {
                    let plan = town(&lots, (tile, people), (roads, 0), OPEN);
                    let (many, want) = (count(&lots, &plan), homes(people));
                    assert!(
                        many * (2 + usize::from(roads != 0)) >= want && many <= want + want / 3 + 5,
                        "{tile} {roads:b} {people}: {many}"
                    );
                    for (k, (name, from)) in [("hall", 1), ("temple", 8), ("palace", 5)]
                        .into_iter()
                        .enumerate()
                    {
                        let there = named(&plan, name);
                        assert!(!there || people >= from);
                        without.lock().unwrap()[k] += usize::from(people >= from && !there);
                    }
                    let corners: usize = plan.places.iter().map(|p| lots[p.lot].corners).sum();
                    assert!(corners < CORNERS);
                }
            }
        });
        // Of 960, 480 and 720.
        let without = without.into_inner().unwrap();
        assert!(
            without[0] <= 40 && without[1] <= 24 && without[2] <= 60,
            "{without:?}"
        );
    }

    /// Nothing stands in the water, past the land a town may take, on a road, on a path or where a small town's garrison stands.
    #[test]
    fn a_town_keeps_to_its_land() {
        let lots = ancient();
        let river = |[x, _]: [f32; 2]| 24. - x;
        each_tile(40, |tile| {
            for people in [2u8, 6, 10, 20] {
                for (roads, shut, dry) in [
                    (0, 0, OPEN),
                    (0b1001, 0b10010, OPEN),
                    (0b111010, 0b1, &river as &Dry),
                ] {
                    let plan = town(&lots, (tile, people), (roads, shut), dry);
                    let named = format!("{tile} {people} {roads:b}");
                    let far = towns::reach(0, people.into(), false);
                    let small = people < 8;
                    for (k, p) in plan.places.iter().enumerate() {
                        for [x, y] in p.corners(0.) {
                            assert!(x.hypot(y) < far && dry([x, y]) > BANK, "{named}");
                            for e in (0..6).filter(|e| small || shut >> e & 1 == 1) {
                                let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                                assert!(x * cos + y * sin < 0.5 * HEX_W, "{named}");
                            }
                        }
                        assert!(plan.places[..k].iter().all(|o| !o.meets(p, 0.)), "{named}");
                        if lots[p.lot].house {
                            assert!(from_roads(p.at, square(tile), roads) > ROAD, "{named}");
                            assert!(
                                plan.lanes.iter().all(|l| from_way(p.at, l) > PATH),
                                "{named}"
                            );
                            assert!(
                                !small || GUARDS.iter().all(|&g| p.distance(g) > GUARD),
                                "{named}"
                            );
                        }
                    }
                }
            }
        });
    }

    /// A road that comes later takes only the houses in its way.
    #[test]
    fn a_road_moves_no_house() {
        let lots = ancient();
        each_tile(40, |tile| {
            for people in [2u8, 6, 10, 20] {
                let old = town(&lots, (tile, people), (0, 0), OPEN);
                for e in 0..6 {
                    let new = town(&lots, (tile, people), (1 << e, 0), OPEN);
                    let way = stretches(square(tile), e);
                    let free = |p: &&Place| !way.iter().any(|w| w.meets(p, 0.));
                    let houses = old.places.iter().filter(|p| lots[p.lot].house);
                    assert!(
                        houses.filter(free).all(|p| new.places.contains(p)),
                        "{tile} {people} {e}"
                    );
                }
            }
        });
    }

    /// Walls hold every house there is, the great buildings among them, stand the same whatever roads there are, and one size
    /// larger only adds to what is inside.
    #[test]
    fn walls_go_round_a_town_that_keeps_its_houses() {
        let lots = ancient();
        let outside = std::sync::Mutex::new([0; 3]);
        each_tile(40, |tile| {
            let mut last: Option<Plan> = None;
            for people in [2u8, 5, 6, 8, 11, 13, 20] {
                let own = |roads| {
                    let open = OPEN;
                    let room = Room {
                        reach: towns::reach(0, people.into(), true),
                        shut: 0,
                        dry: open,
                    };
                    let site = Site {
                        tile,
                        scale: scale(&lots, towns::houses("ancient")),
                        roads,
                        walls: Some(towns::walls("ancient")),
                        room,
                    };
                    plan(&lots, people, 105, &site)
                };
                let new = own(0);
                let named = format!("{tile} {people}");
                let walls = new.walls.as_ref().unwrap();
                assert_eq!(Some(walls), own(0b1001).walls.as_ref(), "{named}");
                let least = if people < 8 { 8 } else { 11 };
                assert!(count(&lots, &new) * 10 >= homes(people) * least, "{named}");
                for p in &new.places {
                    assert!(
                        {
                            let own = p.reach(
                                &lots[p.lot],
                                scale(&lots, towns::houses("ancient")) * p.large,
                            );
                            own.iter().all(|&c| walls.outside(c) < -walls.scale())
                        },
                        "{named} {}",
                        lots[p.lot].model
                    );
                }
                if let Some(old) = &last {
                    let houses = old.places.iter().filter(|p| lots[p.lot].house);
                    assert!(
                        houses.into_iter().all(|p| new.places.contains(p)),
                        "{named}"
                    );
                }
                for (k, (name, from)) in [("hall", 1), ("temple", 8), ("palace", 5)]
                    .into_iter()
                    .enumerate()
                {
                    let there = new.places.iter().any(|p| lots[p.lot].model == name);
                    outside.lock().unwrap()[k] += usize::from(people >= from && !there);
                }
                last = Some(new);
            }
        });
        // Of 280, 160 and 240.
        let outside = outside.into_inner().unwrap();
        assert!(outside.iter().all(|&n| n <= 8), "{outside:?}");
    }

    /// Writes the plans of some villages to the file `LEGATUM_VILLAGES`, to look at them.
    #[test]
    #[ignore = "writes plans to look at"]
    fn sketches() {
        let pack = Pack::read(&pack::files("town-ancient")).unwrap();
        let lots = lots(&pack).unwrap();
        let open = |_: [f32; 2]| f32::MAX;
        let mut out = vec![];
        let cases = std::env::var("CASES").unwrap_or_else(|_| {
            [35, 36, 40, 77, 101, 512]
                .map(|t| format!("{t}:1:0:0 {t}:5:0:0 {t}:8:0:0 {t}:3:1:0 {t}:10:1:0 {t}:20:1:0"))
                .join(" ")
        });
        for case in cases.split(' ') {
            let c: Vec<usize> = case.split(':').map(|v| v.parse().unwrap()).collect();
            let (tile, people, walls) = (c[0], c[1] as u8, (c[2] > 0).then_some(1.65));
            {
                let site = Site {
                    tile,
                    scale: scale(&lots, towns::houses("ancient")),
                    roads: c[3] as u8,
                    walls,
                    room: Room {
                        reach: towns::reach(0, people.into(), walls.is_some()),
                        shut: c.get(4).map_or(0, |v| *v as u8),
                        dry: &open,
                    },
                };
                let now = std::time::Instant::now();
                let p = plan(&lots, people, 105, &site);
                eprintln!("time {tile} {people} {:?}", now.elapsed());
                let own = p.village.clone().unwrap_or_default();
                let places: Vec<_> = (p.places.iter())
                    .map(|p| (&lots[p.lot].model, lots[p.lot].house, p.corners(0.)))
                    .collect();
                let beds: Vec<_> = own.gardens.iter().map(|g| g.bed.corners(0.)).collect();
                let corners: usize = p.places.iter().map(|p| lots[p.lot].corners).sum();
                let homes = p.places.iter().filter(|p| lots[p.lot].house).count();
                println!("{tile} {people}: {homes} houses, {corners} corners");
                out.push(serde_json::json!([
                    tile,
                    people,
                    places,
                    beds,
                    p.lanes,
                    p.walls.map(|w| w.towers()),
                    c[3],
                    square(tile)
                ]));
            }
        }
        let file = std::env::var("LEGATUM_VILLAGES").unwrap();
        std::fs::write(file, serde_json::to_string(&out).unwrap()).unwrap();
    }
}
