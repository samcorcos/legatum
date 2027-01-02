//! An early town without Walls starts as a village: a few paths worn into the grass, houses along them in loose groups, a hall by
//! the square, gardens behind. One path leads out of the hex, before any road does.
//!
//! Every place there is on a hex is worked out once, from the land alone, in the order they come ([`Layout`]). Its people, the roads, the
//! sides it may not pass and its Walls only choose from it. So a town that grows only ever adds to what stands. A road takes away
//! what stands in its way, and the next ones come in its place.
use super::worn::PATH;
use super::*;
use crate::board::towns;
use crate::board::walls::Lines;
use std::sync::LazyLock;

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

/// Something that has a place, the roads that would run through it, the sides of the hex it goes past, and how many people it comes with.
#[derive(Clone, Copy)]
struct Spoken<T> {
    own: T,
    across: u8,
    past: u8,
    from: u8,
}

/// A bed of one crop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Garden {
    pub(super) bed: Place,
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

/// A place for a great building and what it costs there before anything else stands.
struct Try {
    cost: f32,
    new: Spoken<Place>,
}

/// Whether a place keeps inside a side of its hex that the town may not pass.
fn short_of([x, y]: [f32; 2], e: usize) -> bool {
    // Asked many thousand times for one town.
    static SIDES: LazyLock<[(f32, f32); 6]> =
        LazyLock::new(|| std::array::from_fn(|e| (e as f32 * FRAC_PI_3).sin_cos()));
    let (sin, cos) = SIDES[e];
    x * cos + y * sin < 0.5 * HEX_W - HEDGE
}

struct Builder<'a> {
    site: Site<'a>,
    lots: &'a [Lot],
    ways: [[Place; 3]; 6],
    lanes: Vec<Vec<[f32; 2]>>,
    /// Everything that has a place, in the order it comes.
    houses: Vec<Spoken<Place>>,
    /// The gardens. One that found no place keeps its number.
    gardens: Vec<Option<Spoken<Garden>>>,
    /// The Walls it may get, at each size, and the lines they keep their houses inside.
    around: Vec<Walls>,
    lines: Vec<Lines>,
}

impl<'a> Builder<'a> {
    fn new(lots: &'a [Lot], site: Site<'a>) -> Self {
        let middle = square(site.tile);
        let scale = towns::walls("ancient");
        let max_reach = towns::reach(0, STAGES[STAGES.len() - 1].0.into(), true);
        let reach_8 = towns::reach(0, STAGES[2].0.into(), true);
        let mut around: Vec<_> = (STAGES.iter())
            .map(|&(from, _)| {
                let reach = towns::reach(0, from.into(), true);
                Walls::widest(scale, &Room { reach, ..site.room })
            })
            .collect();
        // Keep open villages (`site.walls.is_none()`) identical to their existing house plots, and
        // keep full opposite-side depth when neighbouring sides are closed (`site.room.shut != 0`).
        // On open-surround walled tiles, shape stage-2/3 envelopes along the village's main outgoing
        // path while preserving north temple and pop-4/5 palace clearance, then nest every stage.
        if site.walls.is_some() {
            if site.room.shut == 0 {
                let dry_max = Room {
                    reach: max_reach,
                    shut: 0,
                    dry: &|_| f32::MAX,
                };
                let dry_8 = Room {
                    reach: reach_8,
                    shut: 0,
                    dry: &|_| f32::MAX,
                };
                let widest_max = Walls::widest(scale, &dry_max);
                let first = *pick(&[0, 1, 2, 3, 4, 5], rnd(site.tile as i64, 0, 2000) as f32);
                let keep = (1u8 << 4) | (1u8 << first);
                let temple_box = [[-7.8f32, -30.8], [7.8, -30.8], [7.8, -15.6], [-7.8, -15.6]];
                let base =
                    Walls::mark_out_where(site.tile, scale, &dry_max, 0.83, keep, keep, |w| {
                        let r8 = w.fit_into(max_reach, &dry_8);
                        w.ground() >= 0.955 * widest_max.ground()
                            && temple_box.iter().all(|&p| r8.holds(p))
                            && around[1].towers().iter().all(|&c| r8.outside(c) <= 0.)
                    });
                for (stage, &(from, _)) in STAGES.iter().enumerate().skip(2) {
                    let reach = towns::reach(0, from.into(), true);
                    let room = Room { reach, ..site.room };
                    if !around[stage]
                        .towers()
                        .iter()
                        .any(|&p| (site.room.dry)(p) < 5.)
                    {
                        around[stage] = base.fit_into(max_reach, &room);
                    }
                }
            }
            for s in (0..3).rev() {
                let reach = towns::reach(0, STAGES[s].0.into(), true);
                let room = Room { reach, ..site.room };
                around[s] = around[s].within(&around[s + 1], &room);
            }
        }
        Builder {
            site,
            lots,
            ways: std::array::from_fn(|e| stretches(middle, e)),
            lanes: vec![],
            houses: vec![],
            gardens: vec![],
            lines: around.iter().map(Walls::lines).collect(),
            around,
        }
    }

    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 2000 + salt) as f32
    }

    /// What has this place, with the roads and sides it would be in the way of.
    fn spoken<T>(&self, own: T, p: &Place, from: u8) -> Spoken<T> {
        let runs = |e: &usize| self.ways[*e].iter().any(|w| w.meets(p, 0.));
        let past = |e: &usize| p.corners(0.).iter().any(|&c| !short_of(c, *e));
        let bits = |on: &dyn Fn(&usize) -> bool| (0..6).filter(on).map(|e| 1 << e).sum();
        Spoken {
            own,
            across: bits(&runs),
            past: bits(&past),
            from,
        }
    }

    /// Whether the land is open there for a town of this size, or so much further out.
    fn land(&self, at: [f32; 2], stage: usize, more: f32) -> bool {
        let shut = |e: &usize| stage < 2 || self.site.room.shut >> e & 1 == 1;
        at[0].hypot(at[1]) < STAGES[stage].1 + more
            && (0..6).filter(shut).all(|e| short_of(at, e))
            && (self.site.room.dry)(at) > BANK
    }

    /// Whether it would be in nobody's way in a small town: inside its hex, and clear of the garrison.
    fn small(&self, p: &Place) -> bool {
        let inside = |c: &[f32; 2]| (0..6).all(|e| short_of(*c, e));
        p.corners(0.).iter().all(inside) && GUARDS.iter().all(|&g| p.distance(g) > GUARD)
    }

    /// Nothing high stands where the garrison of a large town will.
    fn high(&self, p: &Place) -> bool {
        self.lots[p.lot].high * self.site.scale * p.large >= LOW && p.distance([0.; 2]) <= PARADE
    }

    fn clear(&self, p: &Place, ground: (usize, f32), verge: f32, apart: f32) -> bool {
        self.ground(p, ground) && self.alone(p, verge, apart)
    }

    /// Whether a town of this size may stand there, or so much further out.
    fn ground(&self, p: &Place, (stage, more): (usize, f32)) -> bool {
        (stage > 1 || GUARDS.iter().all(|&g| p.distance(g) > GUARD))
            && p.corners(0.).iter().all(|&c| self.land(c, stage, more))
    }

    /// Whether it is clear of all there is so far. Once it is not, it never is again.
    fn alone(&self, p: &Place, verge: f32, apart: f32) -> bool {
        // So far round its middle no path can touch it.
        let far = p.half[0].hypot(p.half[1]) + verge + 0.1;
        let near = |at: [f32; 2]| {
            let [x, y] = [at[0] - p.at[0], at[1] - p.at[1]];
            x * x + y * y < far * far
        };
        let mut beds = self.gardens.iter().flatten();
        !self.houses.iter().any(|o| o.own.meets(p, apart))
            && !beds.any(|g| g.own.bed.meets(p, apart))
            // A path is a row of short steps, and no house is as narrow as one.
            && !(self.lanes.iter().flatten()).any(|&at| near(at) && p.distance(at) <= verge)
    }

    fn place(&self, lot: usize, at: [f32; 2], turn: f32, large: f32) -> Place {
        let half = self.lots[lot].half.map(|h| h * self.site.scale * large);
        Place {
            large,
            ..Place::new(lot, at, turn, half)
        }
    }

    /// A house at such a spot, if there is room. `taken` keeps what was found in its way there, so that no later size asks again.
    fn beside(
        &self,
        spot: &Spot,
        lot: usize,
        (n, again): (usize, usize),
        side: usize,
        stage: usize,
        taken: &mut Option<usize>,
    ) -> Option<Spoken<Place>> {
        if *taken == Some(lot) {
            return None;
        }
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
        if self.high(&own) || !self.ground(&own, (stage, 0.)) {
            return None;
        }
        if !self.alone(&own, VERGE, 0.3) {
            *taken = Some(lot);
            return None;
        }
        let new = self.spoken(own, &own, STAGES[stage].0);
        (new.across >> side & 1 == 0).then_some(new)
    }

    /// Whether the Walls a town may get at this size would hold it (and every later size when walled).
    fn held(&self, p: &Place, stage: usize) -> bool {
        let own = p.reach(&self.lots[p.lot], self.site.scale * p.large);
        if self.site.walls.is_some() {
            own.iter()
                .all(|&c| self.lines[stage..].iter().all(|l| l.hold(c)))
        } else {
            own.iter().all(|&c| self.lines[stage].hold(c))
        }
    }

    /// The tries for the `nth` place of a great building, without those where a garrison stands. They are the same however the paths
    /// run. `at` gives the place, the turn and what it costs.
    fn tries(
        &self,
        (lot, large): (usize, f32),
        from: u8,
        nth: usize,
        at: impl Fn(usize) -> ([f32; 2], f32, f32),
    ) -> Vec<Try> {
        let tries = (TRIES * nth..TRIES * (nth + 1)).filter_map(|k| {
            let (at, turn, cost) = at(k);
            let large = large * if nth == 2 { TIGHT } else { 1. };
            let own = self.place(lot, at, turn, large);
            (own.distance([0.; 2]) > PARADE).then(|| Try {
                cost,
                new: self.spoken(own, &own, from),
            })
        });
        tries.collect()
    }

    /// Keep the ground of one great building, and a second and a third place for when roads come through the first. Nothing else ever
    /// stands in any of them. They may overlap, since it only stands in one. `tries` gives those for each, and `more` is what a place
    /// costs beyond that. Returns the cost of the first, too.
    fn landmark<'t>(
        &self,
        stage: usize,
        shut: u8,
        tries: impl Fn(usize) -> &'t [Try],
        more: impl Fn([f32; 2]) -> f32,
    ) -> (f32, Vec<Spoken<Place>>) {
        let (mut first, mut out) = (NOWHERE, Vec::<Spoken<Place>>::new());
        for nth in 0..3 {
            let Some(hit) = no_road(nth, &out) else {
                break;
            };
            let mut best: Option<(f32, Spoken<Place>)> = None;
            for Try { cost, new } in tries(nth) {
                let (own, at) = (new.own, new.own.at);
                let mut cost = cost + more(at);
                // Near the first, so that the larger ones keep little ground between them.
                let first = out.first().map_or(at, |o| o.own.at);
                cost +=
                    if stage == 0 { 0. } else { 0.2 } * (at[0] - first[0]).hypot(at[1] - first[1]);
                let dear = |cost: f32| best.as_ref().is_some_and(|b| b.0 <= cost);
                if dear(cost) {
                    continue;
                }
                cost += 2.5 * new.across.count_ones() as f32;
                let open = new.across & (hit | shut) == 0
                    && !dear(cost)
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
                    best = Some((cost, *new));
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
            let new = self.spoken((), &bed, STAGES[stage].0);
            // Near the houses, but not among the first of them.
            let house = (self.houses.iter()).map(|o| o.own.distance(at));
            let house = house.fold(f32::MAX, f32::min);
            let cost = (house - half[0] - 1.).abs()
                + 3. * self.dice(37, n)
                + 0.5 * new.across.count_ones() as f32;
            let garden = Garden {
                bed,
                crop: (self.dice(38, nth) * CROPS as f32).min(CROPS as f32 - 1.) as u8,
                turn: turn.rem_euclid(TURNS) as u8,
            };
            let far = [8., 8., 20., 27.][stage];
            let open = at[0].hypot(at[1]) > far && self.clear(&bed, (stage, 0.), VERGE, 0.35);
            let new = self.spoken(garden, &bed, new.from);
            open.then_some((cost, new))
        });
        least(tries).map(|g| g.1)
    }

    /// Lay the paths, and keep their ground for the great buildings, which they have from the start whatever size they come with: the
    /// temple behind the garrison's place, seen from the south, or else beside it, the hall by the square and the palace away from
    /// both. Returns the side the first path leaves by, too.
    fn reserve(&mut self) -> (usize, Great) {
        let (tile, middle) = (self.site.tile, square(self.site.tile));
        let lots = self.lots;
        let named = |name: &str| lots.iter().position(|l| l.model == name);
        let dice = |salt: i64, n: usize| rnd(tile as i64, n as i64, 2000 + salt) as f32;
        let round = |k: usize, salt: i64, from: f32, more: f32| {
            let (a, out) = (dice(salt, k) * TAU, from + more * dice(salt + 1, k));
            (
                [middle[0] + out * a.cos(), middle[1] + out * a.sin()],
                a,
                out,
            )
        };
        // Their fronts look to the viewer more or less, and a little to the square.
        let front = |k: usize, a: f32| front(a, dice(12, k));
        let temple = |k: usize| {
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
        };
        let hall = |k: usize| {
            let (at, a, out) = round(k, 10, 5., 14.);
            (at, front(k, a), 0.2 * (out - 5.))
        };
        let palace = |k: usize| {
            let (at, a, out) = round(k, 24, 11., 15.);
            (at, front(k, a), 0.1 * (out - 11.))
        };
        // Worked out once for all the draws, and only as far as one needs them.
        let kept: [[OnceCell<Vec<Try>>; 3]; 3] = Default::default();
        // The paths aside, this is the builder as it stays.
        let still = Builder::new(self.lots, self.site);
        let temples = |nth: usize| {
            let roll =
                || named("temple").map_or(vec![], |l| still.tries((l, 1.), TEMPLE.1, nth, temple));
            &kept[0][nth].get_or_init(roll)[..]
        };
        let halls = |nth: usize| {
            let roll = || named("hall").map_or(vec![], |l| still.tries((l, 1.), 1, nth, hall));
            &kept[1][nth].get_or_init(roll)[..]
        };
        let palaces = |nth: usize| {
            let roll = || {
                named("palace").map_or(vec![], |l| {
                    still.tries((l, PALATIAL), PALACE.1, nth, palace)
                })
            };
            &kept[2][nth].get_or_init(roll)[..]
        };
        // A building that its pack lacks costs nothing.
        let or_none = |name: &str, found: (f32, Vec<Spoken<Place>>)| match named(name) {
            Some(_) => found,
            None => (0., found.1),
        };
        let mut best: Option<(f32, usize, Great)> = None;
        for draw in 0..DRAWS {
            let (side, lanes) = paths(&self.site, middle, draw);
            let old = std::mem::replace(&mut self.lanes, lanes);
            let (a, temples) = or_none("temple", self.landmark(TEMPLE.0, 0, temples, |_| 0.));
            self.houses.extend(&temples);
            // The place of the temple, the first to be seen from afar, counts for more.
            let a = 3. * a;
            if best.as_ref().is_some_and(|best| best.0 <= a) {
                (self.lanes, self.houses) = (old, vec![]);
                continue;
            }
            let (b, halls) = or_none("hall", self.landmark(0, 1 << side, halls, |_| 0.));
            self.houses.extend(&halls);
            let (c, palaces) = or_none(
                "palace",
                self.landmark(PALACE.0, 1 << side, palaces, |at| {
                    let near = |h: &Spoken<Place>| (17. - h.own.distance(at)).max(0.);
                    halls.iter().map(near).fold(0., f32::max)
                }),
            );
            self.houses.clear();
            if best.as_ref().is_some_and(|best| best.0 <= a + b + c) {
                self.lanes = old;
            } else {
                best = Some((a + b + c, side, [halls, temples, palaces]));
            }
            if a + b + c < GOOD {
                break;
            }
        }
        let (_, side, great) = best.expect("there is always a first draw");
        (side, great)
    }

    /// Where a house may stand: along each path on both sides, and here and there behind the first row. The best come first.
    fn spots(&self) -> Vec<Spot> {
        let weights = [
            0.85,
            0.85 + 0.5 * self.dice(13, 0),
            0.9 + 0.6 * self.dice(13, 1),
        ];
        let mut spots = vec![];
        for (l, lane) in self.lanes.iter().enumerate() {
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
                    let group = (0.42 * far + TAU * self.dice(14, 10 * l + k)).sin();
                    let gap = if group > 0.62 { 9. } else { 0. };
                    let cost = from + weight * far + 4. * row as f32 + 5. * self.dice(15, n) + gap;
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
        spots.into_iter().map(|s| s.1).collect()
    }

    /// The houses of every size and the gardens, in the order they come. Returns which of these spots they took.
    fn settle(&mut self, side: usize, spots: &[Spot]) -> Vec<bool> {
        let (lots, marks) = (self.lots, self.houses.len());
        let Kinds {
            all,
            usual,
            plain,
            large,
        } = &self.kinds();
        let great_lots: Vec<usize> = (all.iter().copied())
            .filter(|&l| lots[l].model != "hall" && lots[l].model != "temple")
            .filter(|&l| (2.2..4.5).contains(&(self.area(l) / usual)))
            .collect();
        let mut used = vec![false; spots.len()];
        let mut taken = vec![None; 3 * spots.len()];
        // First what the smallest size has room for, with some to spare for the roads, then what each larger one adds.
        for stage in 0..STAGES.len() {
            let last = STAGES
                .get(stage + 1)
                .map_or(HOMES.len(), |s| usize::from(s.0) - 1);
            let most = HOMES[last - 1] + 6;
            // Every spot is tried again with other houses, a little further off.
            let tries = (0..3).flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)));
            for (again, (s, spot)) in tries {
                let n = spot.n + 100_000 * again;
                let many = self.houses.len() - marks;
                if many >= most {
                    break;
                }
                if used[s] {
                    continue;
                }
                let garden = self.gardens.len();
                if GARDENS.get(garden).is_some_and(|&after| many >= after) {
                    self.gardens.push(self.garden(garden, stage));
                }
                // The greater buildings come among the later houses.
                let great = GREAT.iter().position(|&n| n == many);
                let great =
                    great.and_then(|k| great_lots.get(k % great_lots.len().max(1)).copied());
                let from = if many > 6 && !large.is_empty() && self.dice(16, n) < 0.12 {
                    large
                } else {
                    plain
                };
                if from.is_empty() {
                    break;
                }
                let lot = great.unwrap_or_else(|| *pick(from, self.dice(17, n)));
                let taken = &mut taken[again * spots.len() + s];
                if let Some(own) = self.beside(spot, lot, (n, again), side, stage, taken) {
                    used[s] = true;
                    self.houses.push(own);
                }
            }
        }
        used
    }

    /// The houses of its look: all from the smallest to the largest, the area of an ordinary one, and those that are ordinary and large.
    fn kinds(&self) -> Kinds {
        let area = |l: usize| self.area(l);
        let mut all: Vec<usize> = (0..self.lots.len())
            .filter(|&l| self.lots[l].house)
            .collect();
        all.sort_by(|&a, &b| area(a).total_cmp(&area(b)).then(a.cmp(&b)));
        let usual = all.get(all.len() / 2).map_or(0., |&l| area(l));
        let (plain, large) = (all.iter().copied())
            .filter(|&l| area(l) < 2.2 * usual)
            .partition(|&l| area(l) < 1.35 * usual);
        Kinds {
            all,
            usual,
            plain,
            large,
        }
    }

    fn area(&self, l: usize) -> f32 {
        let [a, b] = self.lots[l].half.map(|h| h * self.site.scale);
        4. * a * b
    }

    /// Whether a great building has room there: inside its Walls, or else on land that the town may take.
    fn fits(&self, p: &Place, stage: usize, walled: bool) -> bool {
        if walled {
            return self.held(p, stage);
        }
        p.corners(0.).iter().all(|&c| self.land(c, stage, 0.))
    }

    /// Give each great building that has no room inside the Walls, or past a side that is shut, a place where it has. The temple comes
    /// first, since it has the fewest places, and the hall and the palace make way for it. What they meet of these houses makes way
    /// for the one that stands.
    fn move_in(&mut self, great: &mut Great, houses: &[Spoken<Place>], walled: bool) {
        let dice = |salt: i64, n: usize| rnd(self.site.tile as i64, n as i64, 2000 + salt) as f32;
        for k in [1, 0, 2] {
            let all = &*great;
            let stage = [0, TEMPLE.0, PALACE.0][k];
            let Some(old) = all[k].first().copied() else {
                continue;
            };
            // A place where a temple would make way for a garrison counts only if there is no better. Without Walls it stays there.
            let clear = |p: &Place| k != 1 || !temple_way(p).1;
            let good = |p: &Place| !walled || clear(p);
            let free = |p: &Place| k == 1 || !all[1].iter().any(|t| t.own.meets(p, 0.));
            let fit = all[k].iter().copied();
            let fit = fit.filter(|h| self.fits(&h.own, stage, walled) && free(&h.own));
            let (mut new, poor): (Vec<_>, Vec<_>) = fit.partition(|h| good(&h.own));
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
                    // Between the two roads at the back, as above, or between two others where sides that are shut draw the Walls in.
                    let tight = (k, nth) == (1, 2);
                    let aside = tight && t >= 900;
                    if tight {
                        (turn, large) = (0.2 * turn, large * TIGHT);
                        at = [3. * (dice(61, n) - 0.5), -22.8 - 2.7 * dice(62, n)];
                    }
                    if aside {
                        let (sin, cos) = ([7., 11., 5., 1.][t % 4] * PI / 6.
                            + 0.2 * (dice(61, n) - 0.5))
                            .sin_cos();
                        let far = 20. + 12. * dice(62, n);
                        at = [far * cos, far * sin];
                    }
                    let own = self.place(old.own.lot, at, turn, large);
                    if !self.fits(&own, stage, walled) {
                        return None;
                    }
                    let moved = self.spoken(own, &own, old.from);
                    let across = moved.across;
                    let others = (0..3).filter(|&o| o != k).flat_map(|o| &all[o]);
                    let others = others.filter(|o| o.own.meets(&own, 0.5)).count();
                    let crossed =
                        |lane: &[[f32; 2]]| lane.iter().any(|&at| own.distance(at) <= VERGE);
                    let crossed = self.lanes.iter().filter(|l| crossed(l)).count();
                    // A path ends at the temple, and the others make way, if that has no other good place. Without Walls they stood
                    // there before, and move only if it has no other at all.
                    let (ends, blocked) = if k == 1 {
                        (crossed + others * if walled { 1 } else { 50 }, false)
                    } else {
                        (0, crossed + others > 0)
                    };
                    let open = across & hit == 0 && !blocked;
                    let gone = houses.iter().filter(|h| h.own.meets(&own, 0.3)).count() as f32;
                    let front = (PARADE - own.distance([0.; 2])).max(0.);
                    let far = (at[0] - old.own.at[0]).hypot(at[1] - old.own.at[1]);
                    let way = if k == 1 { temple_way(&own).0 } else { 0. };
                    let way = way + 20. * ends as f32 + if clear(&own) { 0. } else { 200. };
                    let way = way + if aside { 50. } else { 0. };
                    // One who stands alone in the middle counts before all others.
                    let alone = k == 1 && own.distance([0.; 2]) < crate::board::ON_FOOT + 0.02;
                    let way = way + if alone { 200. } else { 0. };
                    let cost = gone + front + 0.3 * far + 2. * across.count_ones() as f32 + way;
                    open.then_some((cost, moved))
                });
                new.extend(least(tries).map(|b| b.1));
            }
            if k == 1 {
                for lane in &mut self.lanes {
                    let met = |at: &[f32; 2]| new.iter().any(|h| h.own.distance(*at) <= VERGE);
                    lane.truncate(lane.iter().position(met).unwrap_or(lane.len()));
                }
                self.lanes.retain(|l| l.len() > 2);
            }
            new.extend(poor);
            great[k] = new;
        }
    }

    /// Houses for the gaps that these leave inside the Walls of each size, in the order they come.
    fn spare(
        &self,
        houses: &[Spoken<Place>],
        great: &Great,
        (side, spots, used): (usize, &[Spot], &[bool]),
    ) -> Vec<Spoken<Place>> {
        let Kinds { plain, .. } = self.kinds();
        // They may stand where a great building would only go because of a road, and then make way for it.
        let stood: Vec<_> = (great.iter()).filter_map(|g| g.first().copied()).collect();
        let mut town = Builder {
            houses: [&stood, houses].concat(),
            lanes: self.lanes.clone(),
            ..Builder::new(self.lots, self.site)
        };
        // And none blocks the way from the temple to the nearest path.
        if let Some(temple) = great[1].first() {
            let goals = self.lanes.iter().flat_map(|l| l.iter().step_by(3).copied());
            let goals: Vec<_> = goals.chain([square(self.site.tile)]).collect();
            let places: Vec<_> = town.houses.iter().map(|h| h.own).collect();
            (town.lanes).extend(super::worn::from_temple(&temple.own, &goals, &places));
        }
        let marks = town.houses.len();
        let mut used = used.to_vec();
        let mut taken = vec![None; 3 * spots.len()];
        for (stage, &(from, _)) in STAGES.iter().enumerate() {
            let until = STAGES.get(stage + 1).map_or(HOMES.len() as u8, |s| s.0 - 1);
            let inside = (houses.iter()).filter(|h| h.from <= until && self.held(&h.own, stage));
            let inside = inside.filter(|h| !stood.iter().any(|g| g.own.meets(&h.own, 0.3)));
            let inside = inside.count();
            let most = homes(until) * WALLED / 5 + 12;
            let far = towns::reach(0, from.into(), true);
            let begun = town.houses.len();
            let many = |town: &Builder| inside + town.houses.len() - begun;
            if self.site.walls.is_none() {
                // Unwalled towns keep their exact original reserve layout and order.
                let few = most.min(inside + 8);
                for k in 0..900 {
                    let (least, most) = if k < 300 { (0.44, few) } else { (0., most) };
                    if k == 300 {
                        for (again, (s, spot)) in (3..6)
                            .flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)))
                        {
                            if many(&town) >= most {
                                break;
                            }
                            if used[s] {
                                continue;
                            }
                            let n = spot.n + 100_000 * again;
                            let lot = *pick(&plain, town.dice(17, n));
                            let taken = &mut taken[(again - 3) * spots.len() + s];
                            let new = town.beside(spot, lot, (n, again - 3), side, stage, taken);
                            if let Some(own) = new.filter(|h| self.held(&h.own, stage)) {
                                used[s] = true;
                                town.houses.push(own);
                            }
                        }
                    }
                    if many(&town) >= most {
                        continue;
                    }
                    let n = 1_000_000 * (stage + 1) + k;
                    let a = town.dice(64, n) * TAU;
                    let out = far * (least + (1. - least) * town.dice(65, n)).sqrt();
                    let at = [out * a.cos(), out * a.sin()];
                    let lot = *pick(&plain, town.dice(17, n));
                    let own = town.place(lot, at, front(a, town.dice(12, n)), 1.);
                    let low = self.lots[lot].high * self.site.scale < LOW;
                    if (low || own.distance([0.; 2]) > PARADE)
                        && self.held(&own, stage)
                        && town.clear(&own, (stage, 8.), VERGE, 0.4)
                    {
                        town.houses.push(town.spoken(own, &own, from));
                    }
                }
            } else {
                // Walled towns fill along their own paths first, then into gaps inside the shaped wall.
                for (again, (s, spot)) in
                    (3..6).flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)))
                {
                    if many(&town) >= most {
                        break;
                    }
                    if used[s] {
                        continue;
                    }
                    let n = spot.n + 100_000 * again;
                    let lot = *pick(&plain, town.dice(17, n));
                    let taken = &mut taken[(again - 3) * spots.len() + s];
                    let new = town.beside(spot, lot, (n, again - 3), side, stage, taken);
                    if let Some(own) = new.filter(|h| self.held(&h.own, stage)) {
                        used[s] = true;
                        town.houses.push(own);
                    }
                }
                let stage_houses: Vec<&Spoken<Place>> = houses
                    .iter()
                    .filter(|h| h.from <= until && self.held(&h.own, stage))
                    .collect();
                for k in 0..1600 {
                    if many(&town) >= most {
                        break;
                    }
                    let n = 1_000_000 * (stage + 1) + k;
                    let a = town.dice(64, n) * TAU;
                    let at = if k < 1000 && !stage_houses.is_empty() {
                        let host = stage_houses[k % stage_houses.len()].own.at;
                        let off = 3.5 + 4.5 * town.dice(65, n);
                        [host[0] + off * a.cos(), host[1] + off * a.sin()]
                    } else {
                        let cap = if k < 1300 { 0.78 } else { 0.94 };
                        let out = far * cap * town.dice(65, n).sqrt();
                        [out * a.cos(), out * a.sin()]
                    };
                    let lot = *pick(&plain, town.dice(17, n));
                    let own = town.place(lot, at, front(a, town.dice(12, n)), 1.);
                    let low = self.lots[lot].high * self.site.scale < LOW;
                    if (low || own.distance([0.; 2]) > PARADE)
                        && self.held(&own, stage)
                        && town.clear(&own, (stage, 8.), VERGE, 0.4)
                    {
                        town.houses.push(town.spoken(own, &own, from));
                    }
                }
            }
            // Then small ones where no road can come, until there are as many of those as the town has without Walls. Its houses there
            // must not be fewer once they go up, whatever roads it has.
            let clear = |h: &&Spoken<Place>| {
                h.across == 0
                    && h.from <= until
                    && self.held(&h.own, stage)
                    && !stood.iter().any(|g| g.own.meets(&h.own, 0.3))
            };
            let clear = town.houses[stood.len()..].iter().filter(clear);
            let mut short = homes(until).saturating_sub(clear.count());
            let backup_end = if self.site.walls.is_some() {
                12_000
            } else {
                5000
            };
            for k in 1000..backup_end {
                if short == 0 {
                    break;
                }
                let n = 1_000_000 * (stage + 1) + k;
                let a = town.dice(64, n) * TAU;
                let cap = if self.site.walls.is_some() && k < 5000 {
                    0.76
                } else {
                    1.0
                };
                let out = far * cap * town.dice(65, n).sqrt();
                let lot = *pick(&plain[..plain.len().div_ceil(3)], town.dice(17, n));
                let own = town.place(
                    lot,
                    [out * a.cos(), out * a.sin()],
                    front(a, town.dice(12, n)),
                    1.,
                );
                let (verge, apart) = if self.site.walls.is_some() && k >= 4500 {
                    (0.45, 0.1)
                } else {
                    (VERGE, 0.3)
                };
                if !self.held(&own, stage) || !town.clear(&own, (stage, 8.), verge, apart) {
                    continue;
                }
                let new = town.spoken(own, &own, from);
                if new.across == 0 {
                    town.houses.push(new);
                    short -= 1;
                }
            }
        }
        town.houses.split_off(marks)
    }

    /// Trees at the corners of the gardens and behind some of the houses, which follow so many great buildings. Each belongs to one
    /// of them and comes with it.
    fn trees(&self, great: usize) -> Vec<Tree> {
        let lots = self.lots;
        let trees: Vec<usize> = (0..lots.len())
            .filter(|&l| !lots[l].house && lots[l].part == "town" && lots[l].high > 1.)
            .filter(|&l| lots[l].half[0] < 1.3 && lots[l].half[0] == lots[l].half[1])
            .collect();
        let mut out: Vec<Tree> = vec![];
        if trees.is_empty() {
            return out;
        }
        let beds = (self.gardens.iter()).map(|g| g.map(|g| (g.own.bed, 3, g.from)));
        let houses = self.houses[great..].iter().step_by(3);
        let hosts = beds.chain(houses.map(|h| Some((h.own, 1, h.from))));
        for (nth, host) in hosts.enumerate() {
            let Some((host, many, from)) = host else {
                continue;
            };
            for k in 0..many {
                let found = (0..14).find_map(|t| {
                    let n = 1000 * nth + 20 * k + t;
                    let lot = *pick(&trees, self.dice(41, n));
                    let long = host.half[0].hypot(host.half[1]) + 1. + 2. * self.dice(42, n);
                    let a = self.dice(43, n) * TAU;
                    let at = [host.at[0] + long * a.cos(), host.at[1] + long * a.sin()];
                    let large = 1.5 + 0.8 * self.dice(44, n);
                    let p = self.place(lot, at, self.dice(45, n) * TAU, large);
                    let clear = self.clear(&p, (stage(from), 0.), VERGE + 0.2, 0.)
                        && !out.iter().any(|o| o.tree.own.meets(&p, 0.3));
                    clear.then(|| self.spoken(p, &p, from))
                });
                out.extend(found.map(|tree| Tree { tree, host }));
            }
        }
        out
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
    let first = *pick(&[0, 1, 2, 3, 4, 5], dice(0, 0));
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

/// The front of a house that stands this way from the middle looks to the viewer more or less, and a little to the square.
fn front(a: f32, roll: f32) -> f32 {
    0.5 * a.cos().clamp(-0.7, 0.7) + 0.2 * (roll - 0.5)
}

struct Kinds {
    all: Vec<usize>,
    usual: f32,
    plain: Vec<usize>,
    large: Vec<usize>,
}

/// A tree, and the house or the bed it belongs to.
struct Tree {
    tree: Spoken<Place>,
    host: Place,
}

/// What else has a place once there are Walls, or once a road or a side that is shut takes houses away.
struct Inside {
    great: Great,
    lanes: Vec<Vec<[f32; 2]>>,
    /// The houses that fill the gaps, and whether each has room in the town without Walls.
    spare: Vec<(Spoken<Place>, bool)>,
    trees: Vec<Tree>,
}

struct WalledInside {
    inside: Inside,
    rings: [Walls; 4],
}

/// Every place there is for a town on a hex, in the order they come. It goes by the land alone. Who lives there, the roads, the sides
/// that are shut and the Walls only choose from it ([`Layout::show`]), so none of them moves a house.
pub struct Layout {
    side: usize,
    lanes: Vec<Vec<[f32; 2]>>,
    great: Great,
    houses: Vec<Spoken<Place>>,
    used: Vec<bool>,
    gardens: Vec<Option<Spoken<Garden>>>,
    trees: Vec<Tree>,
    inside: OnceCell<Inside>,
    walled_inside: OnceCell<WalledInside>,
}

/// The same hex, whatever comes to it.
fn bare<'a>(site: &Site<'a>) -> Site<'a> {
    let room = Room {
        shut: 0,
        ..site.room
    };
    Site {
        roads: 0,
        walls: None,
        room,
        ..*site
    }
}

impl Layout {
    pub fn new(lots: &[Lot], site: &Site) -> Self {
        let mut town = Builder::new(lots, bare(site));
        let (side, great) = town.reserve();
        town.houses = great.concat();
        let marks = town.houses.len();
        let used = town.settle(side, &town.spots());
        let trees = town.trees(marks);
        Layout {
            side,
            great,
            houses: town.houses.split_off(marks),
            used,
            lanes: town.lanes,
            gardens: town.gardens,
            trees,
            inside: OnceCell::new(),
            walled_inside: OnceCell::new(),
        }
    }

    /// Whether all that a town with these roads, shut sides and Walls needs is worked out.
    pub fn knows(&self, roads: u8, shut: u8, walled: bool) -> bool {
        if walled {
            self.walled_inside.get().is_some()
                && ((roads, shut) == (0, 0) || self.inside.get().is_some())
        } else {
            (roads, shut) == (0, 0) || self.inside.get().is_some()
        }
    }

    fn build_inside(&self, lots: &[Lot], base_site: Site) -> Inside {
        let mut town = Builder::new(lots, base_site);
        town.lanes = self.lanes.clone();
        let spots = town.spots();
        let mut great = self.great.clone();
        town.move_in(&mut great, &self.houses, true);
        let spare = town.spare(&self.houses, &great, (self.side, &spots, &self.used));
        town.houses = [&great.concat()[..], &self.houses, &spare].concat();
        let trees = town.trees(great.iter().flatten().count());
        // In the town without Walls they keep off all that could ever stand there, and near one of its houses.
        let open = |h: &Spoken<Place>| {
            let meets = |o: &Place| o.meets(&h.own, 0.3);
            let near = |o: &&Spoken<Place>| o.from <= h.from && o.own.distance(h.own.at) < 6.;
            let small = stage(h.from) < 2;
            (h.own.corners(0.).iter()).all(|&c| town.land(c, stage(h.from), 0.))
                && !(small && GUARDS.iter().any(|&g| h.own.distance(g) <= GUARD))
                && self.houses.iter().any(|o| near(&o))
                && !self.great.iter().flatten().any(|o| meets(&o.own))
                && !self.gardens.iter().flatten().any(|g| meets(&g.own.bed))
                && !self.trees.iter().any(|t| meets(&t.tree.own))
                && (self.lanes.iter().flatten()).all(|&at| h.own.distance(at) > VERGE)
        };
        let spare = spare.into_iter().map(|h| (h, open(&h))).collect();
        Inside {
            great,
            lanes: town.lanes,
            spare,
            trees,
        }
    }

    fn inside(&self, lots: &[Lot], site: &Site) -> &Inside {
        self.inside
            .get_or_init(|| self.build_inside(lots, bare(site)))
    }

    fn walled_inside(&self, lots: &[Lot], site: &Site) -> &WalledInside {
        self.walled_inside.get_or_init(|| {
            let walled_bare = Site {
                walls: Some(towns::walls("ancient")),
                ..bare(site)
            };
            let inside = self.build_inside(lots, walled_bare);
            let town = Builder::new(lots, walled_bare);
            let open_inside = self.inside(lots, site);
            let rings = self.compute_walled_rings(
                lots,
                &walled_bare,
                &town,
                &inside,
                &inside.great,
                open_inside,
                &self.great,
                3,
            );
            let rings: [Walls; 4] = rings.try_into().unwrap();
            WalledInside { inside, rings }
        })
    }

    /// Sort spare and later houses by the earliest stage where they can stand.
    fn sorted_spare<'a>(
        &'a self,
        inside: &'a Inside,
        town: &Builder,
        size: usize,
        walled: bool,
    ) -> Vec<(usize, &'a Spoken<Place>)> {
        let usable = |h: &Spoken<Place>, s: usize| {
            let held = !walled || town.held(&h.own, s);
            let early = || walled && (s > 1 || town.small(&h.own));
            held && (stage(h.from) <= s || early())
        };
        let mut list: Vec<_> = inside
            .spare
            .iter()
            .filter(|(_, open)| walled || *open)
            .map(|(h, _)| h)
            .chain(&self.houses)
            .filter_map(|h| Some(((0..=size).find(|&s| usable(h, s))?, h)))
            .collect();
        list.sort_by_key(|h| h.0);
        list
    }

    /// Shared building-selection pass used by both `set_out` and the 64-road walled ring union.
    #[allow(clippy::too_many_arguments)]
    fn select_places<'a>(
        &'a self,
        great: &Great,
        spare_list: Option<&[(usize, &'a Spoken<Place>)]>,
        lazy_spare: impl FnOnce() -> Vec<(usize, &'a Spoken<Place>)>,
        house_held: Option<&[[bool; 4]]>,
        people: u8,
        roads: u8,
        shut: u8,
        walled: bool,
        out: &mut Vec<Place>,
    ) {
        let size = stage(people);
        let stands = |across: u8, past: u8| across & roads == 0 && (walled || past & shut == 0);
        let great_ones: Vec<Spoken<Place>> = great
            .iter()
            .filter_map(|all| all.iter().find(|h| stands(h.across, h.past)).copied())
            .collect();
        let free = |p: &Place| !great_ones.iter().any(|g| g.own.meets(p, 0.3));
        let mut kept = Vec::new();
        for all in great {
            let stood = all.iter().position(|h| stands(h.across, h.past));
            kept.extend_from_slice(&all[..stood.map_or(all.len(), |k| k + 1)]);
        }
        let held_at = |idx: usize, s: usize| match house_held {
            Some(held) if walled => held[idx][s],
            _ => true,
        };
        let (mut gaps, mut lost) = (0usize, 0usize);
        for ppl in 1..=people {
            let st = stage(ppl);
            let mut had = 0usize;
            let mut took = 0usize;
            for (idx, h) in self.houses.iter().enumerate() {
                if h.from <= ppl {
                    if held_at(idx, st) {
                        had += 1;
                    }
                    took += 1;
                    if took == homes(ppl) {
                        break;
                    }
                }
            }
            if walled {
                gaps = gaps.max((homes(ppl) * WALLED / 5).saturating_sub(had));
            }
            let mut left = 0usize;
            let mut taken_ok = 0usize;
            for (idx, h) in self.houses.iter().enumerate() {
                if h.from <= ppl && stands(h.across, h.past) {
                    taken_ok += 1;
                    if held_at(idx, st)
                        && free(&h.own)
                        && !kept.iter().any(|o| o.own.meets(&h.own, 0.3))
                    {
                        left += 1;
                    }
                    if taken_ok == homes(ppl) {
                        break;
                    }
                }
            }
            lost = lost.max(had.saturating_sub(left));
        }
        let more = gaps + lost;
        for h in &great_ones {
            if h.from <= people {
                out.push(h.own);
            }
        }
        let mut taken_ok = 0usize;
        for (idx, h) in self.houses.iter().enumerate() {
            if h.from <= people && stands(h.across, h.past) {
                taken_ok += 1;
                if held_at(idx, size) && free(&h.own) {
                    out.push(h.own);
                }
                if taken_ok == homes(people) {
                    break;
                }
            }
        }
        if more > 0 {
            let owned;
            let list = match spare_list {
                Some(list) => list,
                None => {
                    owned = lazy_spare();
                    &owned
                }
            };
            let here = out.len();
            for &(_, h) in list {
                if out.len() == here + more {
                    break;
                }
                if free(&h.own) && stands(h.across, h.past) && !out.contains(&h.own) {
                    out.push(h.own);
                }
            }
        }
    }

    /// Compute nested final walls for stages `0..=max_stage` over the union of all 64 road masks,
    /// ensuring each stage's final wall contains the previous stage's final wall and stays road-invariant.
    #[allow(clippy::too_many_arguments)]
    fn compute_walled_rings(
        &self,
        lots: &[Lot],
        site: &Site,
        town: &Builder,
        walled_inside: &Inside,
        walled_great: &Great,
        open_inside: &Inside,
        open_great: &Great,
        max_stage: usize,
    ) -> Vec<Walls> {
        let on_square = |l: &Lot| !l.house && l.from < 3.5 && l.half[0] * l.half[1] < 4.;
        let middle = square(site.tile);
        let sq_place = lots
            .iter()
            .position(on_square)
            .filter(|_| town.land(middle, 0, 0.))
            .map(|lot| town.place(lot, middle, 0., 1.));
        let house_held: Vec<[bool; 4]> = self
            .houses
            .iter()
            .map(|h| std::array::from_fn(|s| town.held(&h.own, s)))
            .collect();
        let other = |p: &Place| !walled_great.iter().flatten().any(|g| g.own.lot == p.lot);
        let mut rings: Vec<Walls> = Vec::with_capacity(max_stage + 1);
        let mut buf = Vec::new();
        for (s, &(from, _)) in STAGES.iter().enumerate().take(max_stage + 1) {
            let until = STAGES.get(s + 1).map_or(HOMES.len() as u8, |n| n.0 - 1);
            let walled_spare = self.sorted_spare(walled_inside, town, s, true);
            let open_spare = self.sorted_spare(open_inside, town, s, false);
            let mut seen: Vec<Place> = Vec::new();
            let mut add = |p: Place| {
                if !seen.contains(&p) {
                    seen.push(p);
                }
            };
            if let Some(p) = sq_place {
                add(p);
            }
            for roads in 0..64u8 {
                buf.clear();
                self.select_places(
                    walled_great,
                    Some(&walled_spare),
                    Vec::new,
                    Some(&house_held),
                    until,
                    roads,
                    site.room.shut,
                    true,
                    &mut buf,
                );
                for &p in &buf {
                    add(p);
                }
                if (roads, site.room.shut) != (0, 0) {
                    let g_ones: Vec<Spoken<Place>> = walled_great
                        .iter()
                        .filter_map(|all| all.iter().find(|h| h.across & roads == 0).copied())
                        .collect();
                    buf.clear();
                    self.select_places(
                        open_great,
                        Some(&open_spare),
                        Vec::new,
                        None,
                        until,
                        roads,
                        site.room.shut,
                        false,
                        &mut buf,
                    );
                    for &p in &buf {
                        if lots[p.lot].house
                            && other(&p)
                            && town.held(&p, s)
                            && !g_ones.iter().any(|g| g.own.meets(&p, 0.3))
                        {
                            add(p);
                        }
                    }
                }
            }
            let all: Vec<_> = seen
                .into_iter()
                .flat_map(|p| p.reach(&lots[p.lot], site.scale * p.large))
                .collect();
            let room_s = Room {
                reach: towns::reach(0, from.into(), true),
                ..site.room
            };
            let prev = rings.last();
            rings.push(town.around[s].clone().round_fitted(&all, &room_s, prev));
        }
        rings
    }

    /// The town that so many people have here, on ground this dark.
    pub fn show(&self, lots: &[Lot], people: u8, dark: u8, site: &Site) -> Plan {
        let mut plan = self.set_out(lots, people, dark, site);
        super::worn::wear(&mut plan, lots, site);
        plan
    }

    /// The same before anybody has walked there.
    fn set_out(&self, lots: &[Lot], people: u8, dark: u8, site: &Site) -> Plan {
        let (size, walled) = (stage(people), site.walls.is_some());
        let mut town = Builder::new(lots, *site);
        let (great, lanes, trees) = if walled {
            let own = &self.walled_inside(lots, site).inside;
            (&own.great, &own.lanes, &own.trees)
        } else {
            (&self.great, &self.lanes, &self.trees)
        };
        let mut great = great.clone();
        town.lanes = lanes.clone();
        if site.room.shut != 0 {
            town.move_in(&mut great, &self.houses, walled);
        }
        // Inside Walls what they hold is what keeps within the sides.
        let stands = |across: u8, past: u8| {
            across & site.roads == 0 && (walled || past & site.room.shut == 0)
        };
        let holds = |p: &Place, stage: usize| !walled || town.held(p, stage);
        let great_ones: Vec<Spoken<Place>> = (great.iter())
            .filter_map(|all| all.iter().find(|h| stands(h.across, h.past)).copied())
            .collect();
        let free = |p: &Place| !great_ones.iter().any(|g| g.own.meets(p, 0.3));
        let mut places = vec![];
        let on_square = |l: &Lot| !l.house && l.from < 3.5 && l.half[0] * l.half[1] < 4.;
        let middle = square(site.tile);
        if site.roads == 0
            && let Some(lot) = lots.iter().position(on_square)
            && town.land(middle, 0, 0.)
        {
            places.push(town.place(lot, middle, 0., 1.));
        }
        let house_held: Option<Vec<[bool; 4]>> = walled.then(|| {
            self.houses
                .iter()
                .map(|h| std::array::from_fn(|s| town.held(&h.own, s)))
                .collect()
        });
        self.select_places(
            &great,
            None,
            || {
                let ins = if walled {
                    &self.walled_inside(lots, site).inside
                } else {
                    self.inside(lots, site)
                };
                self.sorted_spare(ins, &town, size, walled)
            },
            house_held.as_deref(),
            people,
            site.roads,
            site.room.shut,
            walled,
            &mut places,
        );
        // Those that stood in before the Walls came stay, too.
        if walled && (site.roads, site.room.shut) != (0, 0) {
            let open_site = Site {
                walls: None,
                ..*site
            };
            let before = self.set_out(lots, people, dark, &open_site).places;
            let other = |p: &Place| !great.iter().flatten().any(|g| g.own.lot == p.lot);
            for p in before {
                if lots[p.lot].house
                    && other(&p)
                    && holds(&p, size)
                    && free(&p)
                    && !places.contains(&p)
                {
                    places.push(p);
                }
            }
        }
        let gardens: Vec<Garden> = (self.gardens.iter().zip(GARDENS))
            .filter(|(_, after)| !walled && *after < homes(people))
            .filter_map(|(g, _)| g.filter(|g| g.from <= people && stands(g.across, g.past)))
            .map(|g| g.own)
            .filter(|g| free(&g.bed))
            .collect();
        // Walls go round only the buildings that can actually stand at this stage under any road set,
        // nested across stages so growth never moves a wall inward and adding a road never moves it.
        let walls = walled.then(|| {
            if site.room.shut == 0 {
                self.walled_inside(lots, site).rings[size].clone()
            } else {
                let walled_inside = &self.walled_inside(lots, site).inside;
                let open_inside = self.inside(lots, site);
                let mut open_great = self.great.clone();
                let mut open_town = Builder::new(
                    lots,
                    Site {
                        walls: None,
                        ..*site
                    },
                );
                open_town.lanes = self.lanes.clone();
                open_town.move_in(&mut open_great, &self.houses, false);
                let mut rings = self.compute_walled_rings(
                    lots,
                    site,
                    &town,
                    walled_inside,
                    &great,
                    open_inside,
                    &open_great,
                    size,
                );
                rings.pop().unwrap()
            }
        });
        let within = |p: &Place| {
            let reach = || p.reach(&lots[p.lot], site.scale * p.large);
            (walls.as_ref()).is_none_or(|w| reach().iter().all(|&c| w.holds(c)))
        };
        for Tree { tree, host } in trees {
            let there = gardens.iter().any(|g| g.bed == *host) || places.contains(host);
            let open = stands(tree.across, tree.past) && within(&tree.own) && free(&tree.own);
            if there && open {
                places.push(tree.own);
            }
        }
        if site.roads != 0
            && let Some(lot) = lots.iter().position(on_square)
        {
            let half = lots[lot].half.map(|h| h * site.scale);
            let max_half = half[0].max(half[1]);
            // Check against every building, garden and tree that can ever stand on these roads
            // so the well keeps one fixed place as the town grows from 1 to 20 people.
            let spare = &self.inside(lots, site).spare;
            let clear = |p: &Place| {
                p.corners(0.)
                    .iter()
                    .chain([&p.at])
                    .all(|&c| town.land(c, 0, 0.))
                    && town.small(p)
                    && within(p)
                    && free(p)
                    && !places.iter().any(|o| o.meets(p, 0.35))
                    && !self
                        .houses
                        .iter()
                        .filter(|h| stands(h.across, h.past))
                        .any(|h| h.own.meets(p, 0.35))
                    && !spare
                        .iter()
                        .filter(|(h, open)| (walled || *open) && stands(h.across, h.past))
                        .any(|(h, _)| h.own.meets(p, 0.35))
                    && !self
                        .gardens
                        .iter()
                        .flatten()
                        .filter(|g| stands(g.across, g.past))
                        .any(|g| g.own.bed.meets(p, 0.35))
                    && !trees
                        .iter()
                        .filter(|t| stands(t.tree.across, t.tree.past))
                        .any(|t| t.tree.own.meets(p, 0.35))
            };
            let off_lanes = |p: &Place| {
                town.lanes
                    .iter()
                    .all(|l| from_way(p.at, l) > super::worn::PATH + max_half)
            };
            if let Some(well) = beside_square(
                lot, half, site.tile, middle, &town.ways, site.roads, clear, off_lanes,
            ) {
                places.insert(0, well);
            }
        }
        let mut lanes = town.lanes;
        for lane in &mut lanes {
            // They end where the town may not go.
            let past =
                |at: &[f32; 2]| (0..6).any(|e| site.room.shut >> e & 1 == 1 && !short_of(*at, e));
            lane.truncate(lane.iter().position(past).unwrap_or(lane.len()));
        }
        Plan {
            places,
            lanes,
            parade: walled && site.room.wide(),
            early: true,
            village: (!walled).then_some(Village { gardens, dark }),
            walls,
            worn: Default::default(),
            planting: Vec::new(),
        }
    }
}

/// A town of so many people. It keeps the layout of a hex as the board does, as long as the water by it is the same.
#[cfg(test)]
pub fn plan(lots: &[Lot], people: u8, dark: u8, site: &Site) -> Plan {
    use std::collections::HashMap;
    use std::rc::Rc;
    type Key = (usize, usize, u32, Vec<u32>);
    thread_local!(static KEPT: std::cell::RefCell<HashMap<Key, Rc<Layout>>> = Default::default());
    let water = (0..169).map(|k| {
        let at = [k % 13, k / 13].map(|v| 9. * v as f32 - 54.);
        (site.room.dry)(at).to_bits()
    });
    let key = (site.tile, lots.len(), site.scale.to_bits(), water.collect());
    let layout = KEPT.with_borrow_mut(|kept| {
        let new = || Rc::new(Layout::new(lots, site));
        kept.entry(key).or_insert_with(new).clone()
    });
    layout.show(lots, people, dark, site)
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

    const ROADS: [u8; 4] = [0, 0b1001, 0b10_0110, 63];

    /// The town on a hex as its people, roads, sides that are shut and Walls change.
    fn same_hex(lots: &[Lot], tile: usize) -> impl Fn(u8, u8, u8, bool) -> Plan + '_ {
        let site = move |people: u8, roads, shut, walled: bool| Site {
            tile,
            scale: scale(lots, towns::houses("ancient")),
            roads,
            walls: walled.then(|| towns::walls("ancient")),
            room: Room {
                reach: towns::reach(0, people.into(), walled),
                shut,
                dry: OPEN,
            },
        };
        let layout = Layout::new(lots, &site(1, 0, 0, false));
        move |people, roads, shut, walled| {
            layout.show(lots, people, 105, &site(people, roads, shut, walled))
        }
    }

    /// The houses and great buildings of one that the other lacks.
    fn lost<'a>(lots: &'a [Lot], old: &'a Plan, new: &'a Plan) -> Vec<&'a Place> {
        let own = old.places.iter().filter(|p| is_building(&lots[p.lot]));
        own.filter(|p| !new.places.contains(p)).collect()
    }

    fn is_building(lot: &Lot) -> bool {
        lot.house || is_great(lot)
    }

    fn is_great(lot: &Lot) -> bool {
        ["hall", "temple", "palace"].contains(&lot.model.as_str())
    }

    /// With Walls or without, whatever roads there are and sides that are shut.
    #[test]
    fn nothing_goes_as_a_town_grows() {
        let lots = ancient();
        each_tile(24, |tile| {
            let town = same_hex(&lots, tile);
            for (walled, shut) in [(false, 0), (true, 0), (false, 0b1_0000), (true, 0b1_0000)] {
                for roads in ROADS {
                    let mut old = town(1, roads, shut, walled);
                    for people in 2..=20 {
                        let new = town(people, roads, shut, walled);
                        let lost = lost(&lots, &old, &new);
                        assert!(
                            lost.is_empty(),
                            "{tile} {people} {roads:b} {shut:b} {walled}: {lost:?}"
                        );
                        old = new;
                    }
                }
            }
        });
    }

    /// When Walls come, a house only goes if it would stand outside them or in the way of a great building that has its place there. Of
    /// 768 towns tested, a few have fewer houses than before, nearly all with several roads. In those no house is left that could still
    /// come in.
    #[test]
    fn walls_go_up_round_the_houses_that_stand() {
        let lots = ancient();
        let many = std::sync::Mutex::new([0; 5]);
        let size = scale(&lots, towns::houses("ancient"));
        each_tile(24, |tile| {
            let at = |roads, people: u8| Site {
                tile,
                scale: size,
                roads,
                walls: Some(towns::walls("ancient")),
                room: Room {
                    reach: towns::reach(0, people.into(), true),
                    shut: 0,
                    dry: OPEN,
                },
            };
            let layout = Layout::new(&lots, &at(0, 1));
            let town = |people: u8, roads, walled: bool| {
                let walls = walled.then(|| towns::walls("ancient"));
                layout.show(
                    &lots,
                    people,
                    105,
                    &Site {
                        walls,
                        ..at(roads, people)
                    },
                )
            };
            for roads in ROADS {
                let full = town(20, roads, true);
                for people in [1, 3, 5, 7, 8, 12, 13, 20] {
                    let (old, new) = (town(people, roads, false), town(people, roads, true));
                    let named = format!("{tile} {people} {roads:b}");
                    let walls = Builder::new(&lots, at(roads, people));
                    let outside = |p: &Place| !walls.held(p, stage(people));
                    let great = |p: &&Place| is_great(&lots[p.lot]);
                    let all = lost(&lots, &old, &new);
                    let temples = &layout.walled_inside.get().unwrap().inside.great[1];
                    for p in &all {
                        let own = match lots[p.lot].model.as_str() {
                            "hall" => 0,
                            "palace" => PALACE.0,
                            "temple" => TEMPLE.0,
                            _ => stage(people),
                        };
                        // A great building has one place for every size, so the Walls it comes with have to hold it.
                        let outside = !walls.held(p, own);
                        // The ground of one that comes later is kept free from the start. The others also keep off where the temple may
                        // have to go for a road.
                        let mut others =
                            full.places.iter().filter(great).filter(|o| o.lot != p.lot);
                        let under = others.any(|o| o.meets(p, 0.5))
                            || own < 2 && great(p) && temples.iter().any(|t| t.own.meets(p, 0.));
                        // A great building only moves. A temple also does so for the garrison. On two of these hexes the palace is left out:
                        // a road runs through every place it has inside the Walls.
                        let moved = !great(p) || new.places.iter().any(|o| o.lot == p.lot);
                        if !moved && lots[p.lot].model == "palace" {
                            let own = &layout.walled_inside.get().unwrap().inside.great[2];
                            // `walls` only lends its roads here.
                            let crossed =
                                |o: &Spoken<Place>| walls.spoken(0, &o.own, 0).across & roads != 0;
                            assert!(outside || under, "{named} {p:?}");
                            assert!(own.iter().all(crossed), "{named}");
                            many.lock().unwrap()[4] += 1;
                            continue;
                        }
                        let hides = lots[p.lot].model == "temple" && temple_way(p).1;
                        assert!(moved && (outside || under || hides), "{named} {p:?}");
                    }
                    let fewer = count(&lots, &old).saturating_sub(count(&lots, &new));
                    if fewer > 0 {
                        // Every house there is for this hex stands there, or something is in its way.
                        let spare = &layout.walled_inside.get().unwrap().inside.spare;
                        for h in layout.houses.iter().chain(spare.iter().map(|(h, _)| h)) {
                            let late = stage(h.from) > stage(people) && !walls.small(&h.own);
                            let mut great = full.places.iter().filter(great);
                            let blocked = h.across & roads != 0
                                || outside(&h.own)
                                || late
                                || great.any(|o| o.meets(&h.own, 0.3));
                            assert!(
                                blocked || new.places.contains(&h.own),
                                "{named} {:?}",
                                h.own
                            );
                        }
                    }
                    let mut many = many.lock().unwrap();
                    many[0] += all.len();
                    many[1] += count(&lots, &old);
                    many[2] += usize::from(fewer > 0);
                    many[3] = many[3].max(fewer);
                }
            }
        });
        let [gone, all, towns, most, palaces] = many.into_inner().unwrap();
        println!(
            "{gone} of {all} buildings go or move for Walls. {towns} towns have fewer, by {most} at most"
        );
        assert!(
            towns <= 70 && most <= 7,
            "{towns} towns have fewer houses, by {most} at most"
        );
        assert!(palaces <= 18, "{palaces} towns lose their palace");
        assert!(gone * 5 < all, "{gone} of {all}");
    }

    /// When a side shuts, as for a wonder next door, only what goes past it makes way, and what the temple needs if that has to move.
    #[test]
    fn a_side_that_shuts_moves_only_what_goes_past_it() {
        let lots = ancient();
        each_tile(24, |tile| {
            let town = same_hex(&lots, tile);
            for roads in [0, 0b1001] {
                for people in [1, 3, 7, 8, 13, 20] {
                    let old = town(people, roads, 0, false);
                    for e in 0..6 {
                        let new = town(people, roads, 1 << e, false);
                        for p in lost(&lots, &old, &new) {
                            let past = p.corners(0.).iter().any(|&c| !short_of(c, e));
                            let full = town(20, roads, 1 << e, false);
                            let great = full.places.iter().filter(|o| is_great(&lots[o.lot]));
                            let under = great.into_iter().any(|o| o.meets(p, 0.3));
                            assert!(past || under, "{tile} {people} {roads:b} {e}: {p:?}");
                        }
                    }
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
}
