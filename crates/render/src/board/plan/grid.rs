//! The late cities stand on a grid of streets. Their towers rise about one landmark, and the blocks get lower from there to the
//! houses at the edge. What stands on a plot is a lot of the pack, picked by its height.
use super::*;

/// From the middle of one block to the next, along it and across: a block of four quarters and its street.
const STEP: [f32; 2] = [11.6, 9.];
/// Half the size of a plot: a block, half of one, a quarter. As `kit.py` in tools/art/tabletop/cities has them.
const FULL: [f32; 2] = [4.8, 3.5];
const HALF: [f32; 2] = [2.4, 3.5];
const QUARTER: [f32; 2] = [2.4, 1.75];
/// Where the hall of a small town stands from the middle of its hex. It gives way to a road there.
const HALL: f32 = 6.;
/// From this height on a block has two large buildings and not four houses, and from the next it may have a single tower.
const LARGE: f32 = 5.2;
const TOWER: f32 = 14.;
/// Buildings closer than this stand side by side, or across a street from each other.
const NEXT: f32 = 12.;

/// What makes one city unlike the next of its age and size, by its own dice.
struct Nature {
    /// How its streets lie: aslant, so that nobody looks straight at a wall.
    turn: f32,
    /// How far from the landmark, against the town's reach, its buildings have lost most of their height.
    fall: f32,
    /// A lesser group of towers, for some: where, and how high against the landmark.
    second: Option<([f32; 2], f32)>,
    /// Of the quarters among the houses, how many are gardens, and of the blocks, how many are parks.
    gardens: f32,
    parks: f32,
    /// The bays in its edge.
    edge: [f32; 2],
    /// The side its factories are on.
    smoke: f32,
}

impl Nature {
    fn of(town: &Mason, centre: [f32; 2]) -> Self {
        let dice = |k: i64| town.dice(30, k as usize);
        let aslant = 0.4 + 0.75 * dice(3);
        let reach = town.site.room.reach;
        // Away from the first.
        let way = centre[1].atan2(centre[0]) + PI + 2. * (dice(4) - 0.5);
        let out = reach * (0.45 + 0.15 * dice(5));
        let second = town.site.room.wide() && dice(6) < 0.5;
        Self {
            turn: aslant + if dice(0) < 0.5 { 0. } else { 0.5 * PI },
            fall: 0.33 + 0.2 * dice(7),
            second: second.then(|| ([out * way.cos(), out * way.sin()], 0.3 + 0.25 * dice(8))),
            gardens: 0.06 + 0.18 * dice(9),
            parks: 0.03 + 0.08 * dice(10),
            edge: [dice(11) * TAU, dice(12) * TAU],
            smoke: dice(2) * TAU,
        }
    }

    /// How high it builds at a place, against its landmark.
    fn high(&self, [x, y]: [f32; 2], centre: [f32; 2], reach: f32) -> f32 {
        let fall =
            |[a, b]: [f32; 2], far: f32| (-((x - a).hypot(y - b) / (far * reach)).powf(1.7)).exp();
        let second = self.second.map_or(0., |(at, high)| high * fall(at, 0.24));
        fall(centre, self.fall).max(second)
    }
}

/// One block: its middle, counted from the middle of the hex, how high it builds, and a number for its dice.
struct Block {
    at: [f32; 2],
    from: f32,
    high: f32,
    n: usize,
}

struct Streets<'a> {
    town: Mason<'a>,
    chosen: &'a [usize],
    nature: Nature,
    /// How many corners the town may still have, and how often each lot stands already.
    corners: usize,
    used: Vec<usize>,
}

impl Streets<'_> {
    /// The lots for a plot of this size and kind.
    fn of(&self, kind: Kind, half: [f32; 2]) -> impl Iterator<Item = usize> + '_ {
        let lots = self.town.lots;
        let own = move |&l: &usize| lots[l].kind == Some(kind) && lots[l].half == half;
        self.chosen.iter().copied().filter(own)
    }

    /// The building for a plot: any near the height wanted (0 for any at all), or else the nearest, and rather one that is rare in this town.
    fn pick(
        &self,
        kind: Kind,
        half: [f32; 2],
        high: f32,
        (at, n): ([f32; 2], usize),
    ) -> Option<usize> {
        let off = |l: usize| (self.town.lots[l].high - high).abs();
        let nearest = self.of(kind, half).map(off).fold(f32::MAX, f32::min);
        // Of houses and open ground any will do.
        let near =
            (self.of(kind, half)).filter(|&l| high == 0. || off(l) <= nearest.max(0.25 * high));
        let dice = |l: usize| self.town.dice(31, n + 7 * l);
        // One of its own next door counts as many: two alike side by side show at once.
        let beside = |l: usize| {
            let mut own = self.town.places.iter().filter(|p| p.lot == l);
            let next =
                |[x, y]: [f32; 2]| (x - at[0]).hypot(y - at[1]) < NEXT * self.town.site.scale;
            if own.any(|p| next(p.at)) { 3 } else { 0 }
        };
        near.min_by_key(|&l| (self.used[l] + beside(l), (dice(l) * 1e6) as u32))
    }

    /// Where a lot stands on a block, `off` its middle.
    fn on(&self, block: &Block, lot: usize, off: [f32; 2]) -> Place {
        let large = self.town.site.scale;
        let [x, y] = turned(off.map(|v| v * large), self.nature.turn);
        // Houses look to the street, and what fills a plot from front to back looks either way.
        let back = if off[1] == 0. {
            self.town.dice(32, block.n + lot) < 0.5
        } else {
            off[1] < 0.
        };
        let turn = self.nature.turn + if back { PI } else { 0. };
        let at = [block.at[0] + x, block.at[1] + y];
        Place::new(lot, at, turn, self.town.lots[lot].half.map(|v| v * large))
    }

    /// Build there, if the plot is free and the town can still afford it.
    fn build(&mut self, place: Place) -> bool {
        let cost = self.town.lots[place.lot].corners;
        let open = cost <= self.corners && self.town.room(&place);
        if open {
            self.corners -= cost;
            self.used[place.lot] += 1;
            self.town.places.push(place);
        }
        open
    }

    /// A house or a garden for one quarter of a block. Where the block builds high, houses would look lost: it is a garden.
    fn quarter(&self, block: &Block, off: [f32; 2]) -> Option<Place> {
        let [i, j] = off.map(|v| usize::from(v > 0.));
        let n = block.n + 100 * (2 * i + j) + 1000;
        let [x, y] = turned(off.map(|v| v * self.town.site.scale), self.nature.turn);
        let at = [block.at[0] + x, block.at[1] + y];
        let green = block.high > LARGE || self.town.dice(33, n) < self.nature.gardens;
        let garden = (green.then(|| self.pick(Kind::Garden, QUARTER, 0., (at, n)))).flatten();
        let house = || self.pick(Kind::Block, QUARTER, 0., (at, n));
        let lot = garden.or_else(house)?;
        Some(self.on(block, lot, off))
    }

    fn fill(&mut self, block: &Block, works: bool, high: f32) {
        let n = block.n;
        let far = block.from > 0.25 * self.town.site.room.reach;
        let single = if works {
            self.pick(
                Kind::Works,
                FULL,
                high * self.town.dice(34, n),
                (block.at, n),
            )
        } else if far && self.town.dice(35, n) < self.nature.parks {
            self.pick(Kind::Park, FULL, 0., (block.at, n))
        } else if block.high > (0.55 * high).max(TOWER) {
            self.pick(Kind::Block, FULL, block.high, (block.at, n))
        } else {
            None
        };
        if single.is_some_and(|lot| self.build(self.on(block, lot, [0.; 2]))) {
            return;
        }
        for x in [-HALF[0], HALF[0]] {
            let n = n + usize::from(x > 0.) * 50;
            let [a, b] = turned([x * self.town.site.scale, 0.], self.nature.turn);
            let at = [block.at[0] + a, block.at[1] + b];
            // Two of a height side by side would look like one.
            let share = if x > 0. {
                0.55 + 0.3 * self.town.dice(36, n)
            } else {
                1.
            };
            let large = (block.high > LARGE)
                .then(|| self.pick(Kind::Block, HALF, block.high * share, (at, n)));
            let large = large.flatten();
            if large.is_some_and(|lot| self.build(self.on(block, lot, [x, 0.]))) {
                continue;
            }
            for y in [-QUARTER[1], QUARTER[1]] {
                if let Some(place) = self.quarter(block, [x, y]) {
                    self.build(place);
                }
            }
        }
    }
}

/// Set out such a city. Of its landmarks `chosen` has those for its size.
pub fn plan(lots: &[Lot], chosen: &[usize], site: &Site) -> Plan {
    let town = Mason::new(lots, site);
    let reach = site.room.reach;
    let wide = site.room.wide();
    let peaks = chosen
        .iter()
        .copied()
        .filter(|&l| lots[l].kind == Some(Kind::Peak));
    let peaks: Vec<_> = peaks.collect();
    let peak = (peaks.get((town.dice(30, 13) * peaks.len() as f32) as usize)).copied();
    let high = peak.map_or(0., |l| lots[l].high);
    // The towers of a large city stand behind the garrison's place, about a landmark on the nearest ground that no piece ever
    // needs, inside the city's edge. Where the water or the Walls leave none, it makes way for as few as it can, and
    // a road would take it for good.
    let first = (4. * town.dice(30, 1)) as usize;
    let hall = |k: usize| {
        let side = [-1.5, -1.5, -0.5, -2.5][(first + k) % 4] * FRAC_PI_3;
        [HALL * side.cos(), HALL * side.sin()]
    };
    let cost = |at: [f32; 2]| {
        let nature = Nature::of(&town, at);
        let place =
            peak.map(|l| Place::new(l, at, nature.turn, lots[l].half.map(|v| v * site.scale)));
        let open = place.is_none_or(|p| town.room(&p));
        let edge = wide && at[0].hypot(at[1]) > reach * bays(at, nature.edge);
        let way = place.map_or(0., |p| town.in_the_way(&p));
        let road = wide && place.is_some_and(|p| town.across(&p) > 0);
        let count = |yes: bool, much: f32| if yes { much } else { 0. };
        let cost = way + count(!open, 1e4) + count(road, 20.) + count(edge, 0.3);
        Some((cost, (at, nature)))
    };
    let best = if wide {
        town.best(cost)
    } else {
        least((0..4).filter_map(|k| cost(hall(k))))
    };
    let (_, (centre, nature)) = best.unwrap();
    let step = STEP.map(|v| v * site.scale);
    let many = (2. * reach / step[1]) as i32 + 1;
    let mut blocks: Vec<Block> = (-many..=many)
        .flat_map(|i| (-many..=many).map(move |j| [i, j]))
        .filter_map(|cell| {
            let [i, j] = cell;
            let [x, y] = turned([i as f32 * step[0], j as f32 * step[1]], nature.turn);
            let at = [centre[0] + x, centre[1] + y];
            let n = (((i + 40) * 100 + j + 40) * 10_000) as usize;
            let from = x.hypot(y);
            let near = from == 0. || at[0].hypot(at[1]) < reach * bays(at, nature.edge);
            near.then(|| Block {
                at,
                from,
                high: high * nature.high(at, centre, reach) * (0.72 + 0.36 * town.dice(37, n)),
                n,
            })
        })
        .collect();
    blocks.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.n.cmp(&b.n)));
    let smoke = nature.smoke;
    let mut city = Streets {
        town,
        chosen,
        nature,
        corners: CORNERS,
        used: vec![0; lots.len()],
    };
    let mut begun = Vec::new();
    for (k, block) in blocks.iter().enumerate() {
        begun.push(city.town.places.len());
        let landmark = peak.filter(|_| k == 0);
        if landmark.is_some_and(|lot| city.build(city.on(block, lot, [0.; 2]))) {
            continue;
        }
        let [along, off] = turned(block.at, -smoke);
        let works = along > 0.2 * reach && off.abs() < 0.55 * reach && block.n / 10_000 % 2 == 0;
        city.fill(block, works, high);
    }
    begun.push(city.town.places.len());
    // Now the roads come. What stands in the way of one is gone, and houses and gardens take what it leaves of that plot.
    let hit = |p: &Place| city.town.across(p) & site.roads != 0;
    let mut places = Vec::new();
    // Every such plot, whatever roads there are: the Walls go round them all, and stay when a road comes.
    let mut spare = Vec::new();
    let mut left = city.corners;
    for (block, own) in blocks.iter().zip(begun.windows(2)) {
        for p in &city.town.places[own[0]..own[1]] {
            if !hit(p) {
                places.push(*p);
            }
            if lots[p.lot].half == QUARTER || city.town.across(p) == 0 {
                continue;
            }
            for off in [-1., 1.].into_iter().flat_map(|x| [[x, -1.], [x, 1.]]) {
                let off = [0, 1].map(|k| off[k] * QUARTER[k]);
                let new = city
                    .quarter(block, off)
                    .filter(|new| p.distance(new.at) == 0.);
                let Some(new) = new.filter(|new| city.town.room(new)) else {
                    continue;
                };
                let cost = lots[new.lot].corners;
                if cost > left {
                    continue;
                }
                left -= cost;
                spare.push(new);
                if hit(p) && !hit(&new) {
                    places.push(new);
                }
            }
        }
    }
    let walls = city.town.walls.as_ref().map(|walls| {
        let all = city.town.places.iter().chain(&spare);
        let all: Vec<_> = all.flat_map(|p| city.town.reach(p)).collect();
        walls.clone().round(&all, &site.room)
    });
    Plan {
        places,
        lanes: Vec::new(),
        walls,
        parade: wide,
        village: None,
    }
}
