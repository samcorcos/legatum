//! What fills the gaps between a town's houses once the view is close (`close.rs`): yards, sheds, stalls, planting. It goes on
//! ground the plan leaves free and inside the town's own outline, so a town reaches no further with it and nothing else moves.
use super::*;
use serde::Deserialize;

/// From the middle of one try to the next.
const STEP: f32 = 1.35;
/// How far from the nearest house it may stand, and how far apart two of them stay.
const NEAR: f32 = 3.4;
const CLEAR: f32 = 0.16;
/// A second house this near keeps it from standing out past the town's edge.
const NEXT: f32 = 2.2 * NEAR;
/// Half as wide as the way that stays open along a lane.
const PATH: f32 = 0.95;
/// A piece with half its size at least this is set out before the smaller ones, which take what is left.
const WIDE: f32 = 0.85;
/// A house with half its size at least this has rooms built on to it, this far from its wall.
const HOUSE: f32 = 0.9;
const JOINT: f32 = 0.03;
/// What stands on open ground comes last: from one try to the next, how clear of all else it stays and how far from another of its
/// kind, and how far from the houses where no Walls close the town in.
const STREET: f32 = 1.5;
const ALONE: f32 = 0.35;
const AGAIN: f32 = 5.;
const OUT: f32 = 2.6;
/// How much further from the middle of the road than a house: whoever marches there passes it by.
const VERGE: f32 = 0.3;

/// One of the pieces there are: half its size over the ground, and how often it is picked, against the others.
#[derive(Clone, Deserialize)]
pub struct Small {
    pub model: String,
    pub half: [f32; 2],
    pub share: f32,
    /// Whether it may be built on to a house.
    #[serde(default)]
    pub joins: bool,
    /// Whether it stands on open ground away from the houses: a cart by the road, a well on a square.
    #[serde(default)]
    pub street: bool,
}

/// Which places lie near a spot, so that a try asks only those and not the whole town. Each block lists, in their order, all that
/// may be within `reach` of a spot in it.
struct Blocks {
    reach: f32,
    /// Blocks from the middle to the edge.
    out: i32,
    lists: Vec<Vec<usize>>,
}

impl Blocks {
    const SIDE: f32 = 4.;

    fn new(far: f32, reach: f32) -> Self {
        let out = (far / Self::SIDE).ceil() as i32 + 1;
        let lists = vec![vec![]; ((2 * out + 1) * (2 * out + 1)) as usize];
        Self { reach, out, lists }
    }

    /// A spot past the edge counts to the block next to it.
    fn block(&self, v: f32) -> i32 {
        ((v / Self::SIDE).round() as i32).clamp(-self.out, self.out) + self.out
    }

    fn add(&mut self, k: usize, p: &Place) {
        let far = self.reach + p.half[0].hypot(p.half[1]);
        let [[a, b], [c, d]] = p.at.map(|v| [self.block(v - far), self.block(v + far)]);
        for j in c..=d {
            for i in a..=b {
                self.lists[(j * (2 * self.out + 1) + i) as usize].push(k);
            }
        }
    }

    fn near(&self, [x, y]: [f32; 2]) -> &[usize] {
        &self.lists[(self.block(y) * (2 * self.out + 1) + self.block(x)) as usize]
    }
}

/// What a finer pack has for the gaps.
pub fn small(pack: &Pack) -> Option<Vec<Small>> {
    Vec::deserialize(pack.manifest.get("fill")?).ok()
}

/// A town's gaps as they are filled. All the tries of a large town take longer than one picture has, so they come in parts
/// (`Filling::go_on`), and what stands in the end is the same however they are parted.
pub struct Filling {
    small: Vec<Small>,
    /// The town's own places, and then what came.
    all: Vec<Place>,
    /// For each piece added after `plan.places`, the house index it joins (if it is a joined room).
    hosts: Vec<Option<usize>>,
    /// The houses that count as next to a spot, and all that could be in the way of a piece there.
    houses: Blocks,
    held: Blocks,
    /// How far the houses go from the middle, and over each side of the hex: it goes no further.
    furthest: f32,
    sides: [f32; 6],
    /// How many tries are behind it.
    tries: usize,
}

/// How far a place lies towards each side of the hex.
fn over(ways: &[(f32, f32); 6], [x, y]: [f32; 2]) -> [f32; 6] {
    ways.map(|(sin, cos)| cos * x + sin * y)
}

fn ways() -> [(f32, f32); 6] {
    [0, 1, 2, 3, 4, 5].map(|e| (e as f32 * FRAC_PI_3).sin_cos())
}

/// The town and its land, as every try asks for them.
struct Ground<'a> {
    plan: &'a Plan,
    site: &'a Site<'a>,
    ways: [(f32, f32); 6],
    roads: Vec<[[f32; 2]; 3]>,
    furthest: f32,
    sides: [f32; 6],
}

impl Ground<'_> {
    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 1200 + salt) as f32
    }

    /// No try further out than this finds open ground.
    fn past(&self, at: [f32; 2]) -> bool {
        at[0].hypot(at[1]) >= self.furthest + 1.5
    }

    fn off_roads(&self, at: [f32; 2], far: f32) -> bool {
        self.roads.iter().all(|way| from_way(at, way) > far)
    }

    fn open(&self, p: &Place) -> bool {
        p.corners(0.).iter().chain([&p.at]).all(|&c| {
            !self.past(c)
                && match &self.plan.walls {
                    Some(w) => w.holds(c),
                    None => {
                        let own = over(&self.ways, c).into_iter();
                        own.zip(self.sides).all(|(own, far)| own <= far)
                    }
                }
                && self.off_roads(c, ROAD)
                && self.plan.lanes.iter().all(|way| from_way(c, way) > PATH)
                && self.plan.worn.free(c)
                && (self.plan.village.iter()).all(|own| own.off_gardens(c) > CLEAR)
                && self.site.room.inside(c) > EDGE
                && (self.site.room.dry)(c) > BANK
        })
    }
}

impl Filling {
    pub fn new(plan: &Plan, small: Vec<Small>, scale: f32) -> Self {
        let furthest = (plan.places.iter())
            .map(|p| p.at[0].hypot(p.at[1]))
            .fold(0., f32::max);
        let ways = ways();
        let corners = plan.places.iter().flat_map(|p| p.corners(0.));
        let sides = corners.fold([0.5 * HEX_W; 6], |far, c| {
            let own = over(&ways, c);
            [0, 1, 2, 3, 4, 5].map(|e| far[e].max(own[e]))
        });
        let widest = (small.iter())
            .map(|s| s.half[0].hypot(s.half[1]) * scale)
            .fold(0., f32::max);
        let mut houses = Blocks::new(furthest + 2., NEXT);
        let mut held = Blocks::new(furthest + 2., widest + 2. * ALONE);
        for (k, p) in plan.places.iter().enumerate() {
            houses.add(k, p);
            held.add(k, p);
        }
        Filling {
            small,
            all: plan.places.clone(),
            hosts: Vec::new(),
            houses,
            held,
            furthest,
            sides,
            tries: 0,
        }
    }

    /// The next so many tries, and whether that was the last. `plan` and `site` are those it began with.
    pub fn go_on(&mut self, plan: &Plan, site: &Site, tries: usize) -> bool {
        let middle = square(site.tile);
        let roads = (0..6).filter(|e| site.roads >> e & 1 == 1);
        let land = Ground {
            plan,
            site,
            ways: ways(),
            roads: roads.map(|e| road(middle, e)).collect(),
            furthest: self.furthest,
            sides: self.sides,
        };
        // First rooms that share a wall with a house, so that houses join into blocks. The wide pieces go round three times, so that few
        // gaps stay large enough for one, and then the small ones. What stands on open ground comes last.
        let round = |step: f32| {
            let out = (site.room.reach / step).ceil() as i32;
            (out, (2 * out + 1).pow(2) as usize)
        };
        let cell = |out: i32, n: usize| {
            let wide = 2 * out as usize + 1;
            [n % wide, n / wide].map(|v| (v as i32 - out) as f32)
        };
        let (rooms, (out, near), (far, street)) =
            (3 * plan.places.len(), round(STEP), round(STREET));
        let kinds = |is: &dyn Fn(&Small) -> bool| -> Vec<usize> {
            (0..self.small.len())
                .filter(|&s| is(&self.small[s]))
                .collect()
        };
        let wide = |s: &Small| s.half[0].max(s.half[1]) >= WIDE;
        let joins = kinds(&|s| s.joins);
        let sizes = [true, false].map(|large| kinds(&|s| !s.street && wide(s) == large));
        let alone = kinds(&|s| s.street);
        let last = rooms + 4 * near + street;
        for n in self.tries..last.min(self.tries.saturating_add(tries)) {
            let (host, new) = if n < rooms {
                (Some(n / 3), self.room(&land, &joins, n / 3, n % 3))
            } else if n < rooms + 4 * near {
                let (round, n) = ((n - rooms) / near, (n - rooms) % near);
                (
                    None,
                    self.gap(
                        &land,
                        &sizes[round / 3],
                        4 * n + 40_000 * round,
                        cell(out, n),
                    ),
                )
            } else {
                let n = n - rooms - 4 * near;
                (
                    None,
                    self.street(&land, &alone, 3 * n + 200_000, cell(far, n)),
                )
            };
            if let Some(place) = new {
                self.held.add(self.all.len(), &place);
                self.all.push(place);
                self.hosts.push(host);
            }
        }
        self.tries = last.min(self.tries.saturating_add(tries));
        self.tries == last
    }

    fn half(&self, land: &Ground, s: usize) -> [f32; 2] {
        self.small[s].half.map(|h| h * land.site.scale)
    }

    /// One of these kinds, by their shares.
    fn pick(&self, own: &[usize], dice: f32) -> Option<usize> {
        let mut pick = dice * own.iter().map(|&s| self.small[s].share).sum::<f32>();
        let found = own.iter().find(|&&s| {
            pick -= self.small[s].share;
            pick <= 0.
        });
        found.copied()
    }

    /// Whether this holds for all that stands near a spot.
    fn free(&self, at: [f32; 2], clear: impl Fn(&Place) -> bool) -> bool {
        self.held.near(at).iter().all(|&k| clear(&self.all[k]))
    }

    /// A room on a side of a house, any but its front.
    fn room(&self, land: &Ground, joins: &[usize], k: usize, side: usize) -> Option<Place> {
        let house = &land.plan.places[k];
        if joins.is_empty() || house.half[0].min(house.half[1]) < HOUSE * land.site.scale {
            return None;
        }
        // Keep each house's room seed stable even if a square piece (e.g. a well) was omitted from slot 0.
        let omitted = land
            .plan
            .places
            .first()
            .is_some_and(|first| first.half[0].min(first.half[1]) >= HOUSE * land.site.scale);
        let slot = k + usize::from(omitted);
        let [x, y]: [f32; 2] = [[-1., 0.], [1., 0.], [0., -1.]][side];
        let n = 90_000 + 4 * (4 * slot + side);
        let s = *pick(joins, land.dice(0, n));
        let half = self.half(land, s);
        // It slides along the wall, and never past the house's corners.
        let slide = 2. * land.dice(1, n) - 1.;
        let along = |k: usize| slide * (house.half[k] - half[k]).max(0.);
        let out = |k: usize| house.half[k] + half[k] + JOINT;
        let at = [
            x * out(0) + y.abs() * along(0),
            y * out(1) + x.abs() * along(1),
        ];
        let place = Place::new(s, house.over(at, 1.), house.turn, half);
        let clear = |o: &Place| !o.meets(&place, 0.);
        (self.free(place.at, clear) && land.open(&place)).then_some(place)
    }

    /// Something beside a house.
    fn gap(&self, land: &Ground, own: &[usize], n: usize, cell: [f32; 2]) -> Option<Place> {
        let at = [0, 1].map(|k| cell[k] * STEP + STEP * (land.dice(k as i64, n) - 0.5));
        if land.past(at) {
            return None;
        }
        // The house it belongs to. A second one near by, or it would stand out past the town's edge.
        let mut next = [f32::MAX; 2];
        let mut house = None;
        for &k in self.houses.near(at) {
            let p = &land.plan.places[k];
            let far = p.distance(at);
            if far < next[0] {
                (next, house) = ([far, next[0]], Some(p));
            } else if far < next[1] {
                next[1] = far;
            }
        }
        let house = house.filter(|_| next[0] > 0. && next[0] < NEAR && next[1] < NEXT)?;
        let long = |half: [f32; 2]| half[0].hypot(half[1]);
        (0..3).find_map(|go| {
            let s = self.pick(own, land.dice(2 + go, n + 1))?;
            let quarter = (4. * land.dice(5 + go, n + 2)).floor() * 0.5 * PI;
            let turn = house.turn + quarter + 0.12 * (land.dice(8, n) - 0.5);
            let place = Place::new(s, at, turn, self.half(land, s));
            let own = long(place.half);
            let free = |o: &Place| {
                let far = long(o.half) + own + CLEAR;
                (o.at[0] - at[0]).hypot(o.at[1] - at[1]) > far || !o.meets(&place, CLEAR)
            };
            (self.free(at, free) && land.open(&place)).then_some(place)
        })
    }

    /// Something on open ground.
    fn street(&self, land: &Ground, own: &[usize], n: usize, cell: [f32; 2]) -> Option<Place> {
        let plan = land.plan;
        let at = [0, 1].map(|k| STREET * (cell[k] + 0.7 * (land.dice(k as i64, n) - 0.5)));
        let far = |&k: &usize| plan.places[k].distance(at) > OUT;
        if land.past(at) || plan.walls.is_none() && self.houses.near(at).iter().all(far) {
            return None;
        }
        (0..3).find_map(|go| {
            let s = self.pick(own, land.dice(2 + go, n + 1))?;
            let turn = 2. * PI * land.dice(5 + go, n + 2);
            let place = Place::new(s, at, turn, self.half(land, s));
            let clear = |o: &Place| !o.meets(&place, ALONE);
            let alone = |o: &Place| {
                self.small[o.lot].model != self.small[s].model
                    || (o.at[0] - at[0]).hypot(o.at[1] - at[1]) > AGAIN
            };
            let verge = |&c: &[f32; 2]| land.off_roads(c, ROAD + VERGE);
            let fits = self.free(at, clear)
                && self.all[plan.places.len()..].iter().all(alone)
                && land.open(&place)
                && place.corners(0.).iter().all(verge);
            fits.then_some(place)
        })
    }

    /// The model of a place's lot.
    pub fn model(&self, p: &Place) -> &str {
        &self.small[p.lot].model
    }

    /// What came, each with a number of its own. The lot of each place is its number in `small`. `beyond` tells how far a place lies
    /// from the roads of the next hexes: a large town takes in some of those, and their roads bend. What stands on one goes last,
    /// along with any joined room whose host house in `plan.places` was cleared, so that all the rest keeps its place and its number.
    pub fn standing(
        &self,
        plan: &Plan,
        beyond: impl Fn([f32; 2]) -> f32,
        cleared: &[usize],
    ) -> Vec<(usize, Place)> {
        let clear = |(k, p): &(usize, &Place)| {
            let host_ok = self.hosts[*k].is_none_or(|h| !cleared.contains(&h));
            let corners = p.corners(0.);
            host_ok && (corners.iter().chain([&p.at])).all(|&c| beyond(c) > ROAD + VERGE)
        };
        let set = self.all.iter().skip(plan.places.len()).enumerate();
        set.filter(clear).map(|(k, p)| (k, *p)).collect()
    }
}
