//! An early town without Walls starts as a village: a few paths worn into the grass, houses along them in loose groups, a hall by
//! the square, gardens behind. One path leads out of the hex, before any road does.
//!
//! The largest is worked out whole, whatever the size: every house has a number, and a smaller one shows the first of them. So a
//! town that grows only ever adds to what stands. A road takes away what stands in its way, and the next numbers
//! come in its place.
use super::*;

/// How many houses it has by its people: few, that tell what age it is.
const HOMES: [usize; 20] = [
    7, 10, 13, 16, 18, 20, 22, 28, 31, 34, 37, 40, 44, 46, 48, 50, 52, 54, 56, 58,
];
/// After how many houses each garden comes, and each of the greater buildings.
const GARDENS: [usize; 14] = [2, 4, 7, 10, 14, 18, 24, 27, 30, 35, 40, 45, 50, 55];
const GREAT: [usize; 4] = [15, 24, 33, 44];
/// The people of each size when it begins (`towns::SIZES`), and how far its houses go. The first two keep inside their hex.
const STAGES: [(u8, f32); 4] = [(1, 21.4), (4, 27.5), (8, 36.5), (13, 45.5)];
/// The size that has a temple.
const TEMPLE: usize = 2;
/// How much a town leaves to the side of its hex where it may not pass.
const HEDGE: f32 = 1.6;
/// Half as wide as a path, and what a house leaves free beside it.
const PATH: f32 = 0.95;
const VERGE: f32 = 1.05;
/// Where the garrison of a small one stands, one alone or two (`Board::before`), and how much room it has. That of a large one
/// stands in the middle, where low houses make way.
const GUARDS: [[f32; 2]; 3] = [[0., 24.4], [-7.9, 23.], [7.9, 23.]];
const GUARD: f32 = 7.6;
/// A garden's turn is kept in so many steps of half a circle, and its crop is one of eight (`gardened` in ground.wgsl).
const TURNS: f32 = 32.;
const CROPS: usize = 8;

/// The people of a village, or none if a town of this age and with this many is something else.
pub fn people(age: usize, people: u32, walled: bool) -> Option<u8> {
    (age == 0 && !walled).then_some(people.clamp(1, HOMES.len() as u32) as u8)
}

fn homes(people: u8) -> usize {
    HOMES[usize::from(people).clamp(1, HOMES.len()) - 1]
}

/// Which size so many people make.
fn stage(people: u8) -> usize {
    let from = |s: &(u8, f32)| people >= s.0;
    STAGES.iter().rposition(from).unwrap_or(0)
}

/// Something that has a place, the roads that would run through it, and the size it comes with.
#[derive(Clone, Copy)]
struct Spoken<T> {
    own: T,
    across: u8,
    stage: usize,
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
fn way(through: &[[f32; 2]]) -> Vec<[f32; 2]> {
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

struct Builder<'a> {
    site: &'a Site<'a>,
    lots: &'a [Lot],
    ways: [[Place; 3]; 6],
    lanes: Vec<Vec<[f32; 2]>>,
    /// Everything that has a place, in the order it comes.
    houses: Vec<Spoken<Place>>,
    gardens: Vec<Spoken<Garden>>,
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
            let open = at[0].hypot(at[1]) > far && self.clear(&bed, (stage, 2.), VERGE, 0.35);
            let new = Spoken {
                own: garden,
                across,
                stage,
            };
            open.then_some((cost, new))
        });
        least(tries).map(|g| g.1)
    }
}

/// The paths of a town from its square, the first of them out of its hex. The last two only show in a large one.
fn paths(site: &Site, square: [f32; 2]) -> (usize, Vec<Vec<[f32; 2]>>) {
    let dice = |salt: i64, n: usize| rnd(site.tile as i64, n as i64, 2000 + salt) as f32;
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
    let (side, lanes) = paths(site, middle);
    let mut town = Builder {
        site,
        lots,
        ways: std::array::from_fn(|e| stretches(middle, e)),
        lanes,
        houses: vec![],
        gardens: vec![],
    };
    let area = |l: usize| 4. * lots[l].half[0] * lots[l].half[1] * site.scale * site.scale;
    let mut all: Vec<usize> = (0..lots.len()).filter(|&l| lots[l].house).collect();
    all.sort_by(|&a, &b| area(a).total_cmp(&area(b)).then(a.cmp(&b)));
    let usual = all.get(all.len() / 2).map_or(0., |&l| area(l));
    let (plain, large): (Vec<usize>, Vec<usize>) = (all.iter().copied())
        .filter(|&l| area(l) < 2.2 * usual)
        .partition(|&l| area(l) < 1.35 * usual);
    let named = |name: &str| lots.iter().position(|l| l.model == name);
    let (hall, temple) = (named("hall"), named("temple"));
    // Two places for its hall: when a road comes through the first it stands in the second. Nothing else ever stands in either.
    for nth in 0..2 {
        let (Some(hall), hit) = (hall, town.houses.first().map_or(0, |h| h.across)) else {
            break;
        };
        if nth == 1 && hit == 0 {
            break;
        }
        let tries = (0..720).filter_map(|k| {
            let n = 1000 * nth + k;
            let (a, out) = (town.dice(10, n) * TAU, 5. + 14. * town.dice(11, n));
            let at = [middle[0] + out * a.cos(), middle[1] + out * a.sin()];
            // Its front looks to the viewer more or less, and a little to the square.
            let turn = 0.5 * a.cos().clamp(-0.7, 0.7) + 0.2 * (town.dice(12, n) - 0.5);
            let own = town.place(hall, at, turn, 1.);
            let across = town.across(&own);
            let open = across & (hit | 1 << side) == 0
                && (own.distance([0.; 2]) > PARADE && town.clear(&own, (0, 2.), VERGE, 0.5));
            let new = Spoken {
                own,
                across,
                stage: 0,
            };
            open.then(|| (out + 2.5 * across.count_ones() as f32, new))
        });
        town.houses.extend(least(tries).map(|b| b.1));
    }
    let halls = town.houses.len();
    let mut temples: Vec<Spoken<Place>> = vec![];
    // So has its temple, which comes with a later size but has its ground from the start: behind the garrison's place, seen from
    // the south, or else beside it.
    for nth in 0..2 {
        let hit = temples.first().map_or(0, |t| t.across);
        let (Some(lot), true) = (temple, nth == 0 || hit > 0) else {
            break;
        };
        let tries = (0..900).filter_map(|k| {
            let n = 1000 * nth + k;
            let off = 2.2 * (town.dice(20, n) - 0.5) * (1. + k as f32 / 450.);
            let out = 18.6 + 13. * town.dice(21, n);
            let at = [out * off.sin(), -out * off.cos()];
            let own = town.place(lot, at, 0.5 * off.clamp(-0.6, 0.6), 1.);
            let across = town.across(&own);
            let open = across & hit == 0 && town.room(&own, TEMPLE, VERGE, 0.5);
            let cost = 4. * off.abs() + 0.35 * (out - 25.).abs() + 3. * across.count_ones() as f32;
            let new = Spoken {
                own,
                across,
                stage: TEMPLE,
            };
            open.then_some((cost, new))
        });
        let new = least(tries).map(|b| b.1);
        temples.extend(new);
        town.houses.extend(new);
    }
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
                spots.push((cost, n, l, row, flank, at, dir));
            }
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let great_lots: Vec<usize> = (all.iter().copied())
        .filter(|&l| ![hall, temple].contains(&Some(l)))
        .filter(|&l| (2.2..4.5).contains(&(area(l) / usual)))
        .collect();
    let mut used = vec![false; spots.len()];
    // First what the smallest size has room for, with some to spare for the roads, then what each larger one adds.
    for stage in 0..STAGES.len() {
        let last = STAGES
            .get(stage + 1)
            .map_or(HOMES.len(), |s| usize::from(s.0) - 1);
        let most = HOMES[last - 1] + 6;
        // Every spot is tried again with other houses, a little further off.
        let tries = (0..3).flat_map(|again| spots.iter().enumerate().map(move |s| (again, s)));
        for (again, (s, &(_, n, l, row, flank, at, dir))) in tries {
            let n = n + 100_000 * again;
            let many = town.houses.len() - halls - temples.len();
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
                    stage,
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
            let deep = lots[lot].half[1] * site.scale;
            // The first path keeps the room of a road.
            let clear = if l == 0 { ROAD + 0.25 } else { VERGE + 0.2 };
            let off = clear
                + deep
                + (1.3 + 2. * again as f32) * town.dice(18, n)
                + row as f32 * (1.6 * deep + 0.6);
            // A house whose front looks south, along +y, stands north of its path.
            let turn = dir + flank as f32 * PI + 0.34 * (town.dice(19, n) - 0.5);
            let [x, y] = turned([0., -off], dir + flank as f32 * PI);
            let own = town.place(lot, [at[0] + x, at[1] + y], turn, 1.);
            let across = town.across(&own);
            if across >> side & 1 == 0 && town.room(&own, stage, VERGE, 0.3) {
                used[s] = true;
                town.houses.push(Spoken { own, across, stage });
            }
        }
    }
    // What stands with these roads, at this size.
    let size = stage(people);
    let stands = |across: u8, from: usize| across & site.roads == 0 && from <= size;
    let mut places = vec![];
    let on_square = |l: &Lot| !l.house && l.from < 3.5 && l.half[0] * l.half[1] < 4.;
    if let Some(lot) = lots.iter().position(on_square)
        && town.land(middle, 0, 0.)
    {
        places.push(town.place(lot, middle, 0., 1.));
    }
    for one in [&town.houses[..halls], &temples[..]] {
        let first = one.iter().find(|h| stands(h.across, h.stage));
        places.extend(first.map(|h| h.own));
    }
    let of_temple = |h: &&Spoken<Place>| !temples.iter().any(|t| t.own == h.own);
    let homes_: Vec<_> = town.houses[halls..].iter().filter(of_temple).collect();
    let own = homes_.iter().filter(|h| stands(h.across, h.stage));
    places.extend(own.take(homes(people)).map(|h| h.own));
    let gardens: Vec<Garden> = (town.gardens.iter().zip(GARDENS))
        .filter(|(g, after)| *after < homes(people) && stands(g.across, g.stage))
        .map(|(g, _)| g.own)
        .filter(|g| g.bed.at[0] < 99.)
        .collect();
    // Trees at the corners of the gardens and behind the houses. Each belongs to one of them and comes with it.
    let trees: Vec<usize> = (0..lots.len())
        .filter(|&l| !lots[l].house && lots[l].part == "town" && lots[l].high > 1.)
        .filter(|&l| lots[l].half[0] < 1.3 && lots[l].half[0] == lots[l].half[1])
        .collect();
    let mut grown: Vec<Place> = vec![];
    let hosts = (town.gardens.iter().map(|g| (g.own.bed, true, g.stage)))
        .chain(homes_.iter().step_by(3).map(|h| (h.own, false, h.stage)))
        .collect::<Vec<_>>();
    for (nth, (host, garden, stage)) in hosts.iter().enumerate() {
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
                let clear = town.clear(&p, (*stage, 1.), VERGE + 0.2, 0.)
                    && !grown.iter().any(|o| o.meets(&p, 0.3));
                clear.then_some(p)
            });
            if let Some(p) = found {
                grown.push(p);
                if there && stands(town.across(&p), 0) {
                    places.push(p);
                }
            }
        }
    }
    Plan {
        places,
        lanes: town.lanes,
        walls: None,
        parade: false,
        village: Some(Village { gardens, dark }),
    }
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
        path.min(house - 1.2).min(own.off_gardens(at))
    }

    /// The ground of a village for ground.wgsl, as `works::yard` keeps it: how far the bare earth is, how dark that is, how far the
    /// nearest garden is, and which way its rows run and what grows there.
    pub fn village_ground(&self, own: &Village, at: [f32; 2]) -> [f32; 4] {
        let house = self.houses(at);
        let path = self.off_paths(at, house);
        let dark = f32::from(own.dark);
        let dark = 44. + (dark - 44.) * smooth(0.8, 2.6, path);
        let (far, kind) = own.garden(at).map_or((f32::MAX, 0.), |(far, g)| {
            (far, f32::from(g.turn) * 8. + f32::from(g.crop))
        });
        let bed = ((far + 4.) * 32.).clamp(0., 255.);
        let kind = if bed < 255. { kind } else { 0. };
        // A path keeps a clearer edge than a yard.
        [(1.7 * (path - PATH)).min(house + 0.5), dark, bed, kind]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{pack, towns};

    const OPEN: &dyn Fn([f32; 2]) -> f32 = &|_| f32::MAX;

    fn ancient() -> Vec<Lot> {
        lots(&Pack::read(&pack::files("town-ancient")).unwrap()).unwrap()
    }

    fn town(
        lots: &[Lot],
        (tile, people): (usize, u8),
        (roads, shut): (u8, u8),
        dry: &dyn Fn([f32; 2]) -> f32,
    ) -> Plan {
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
        for (tile, roads) in (0..40).flat_map(|t| [(t, 0), (t, 0b1001), (t, 0b10110)]) {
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
    }

    /// Every size has about its number of houses, a hall, and from the size of a city on a temple, whatever roads there are.
    #[test]
    fn a_town_has_what_its_size_has() {
        let lots = ancient();
        let named = |plan: &Plan, name| plan.places.iter().any(|p| lots[p.lot].model == name);
        let mut without = [0; 2];
        for (tile, roads) in (0..60).flat_map(|t| [(t, 0), (t, 0b1001)]) {
            for people in [1u8, 3, 5, 7, 8, 12, 13, 20] {
                let plan = town(&lots, (tile, people), (roads, 0), OPEN);
                let (many, want) = (count(&lots, &plan), homes(people));
                assert!(
                    many * 10 >= want * 7 && many <= want + 2,
                    "{tile} {roads:b} {people}: {many}"
                );
                without[0] += usize::from(!named(&plan, "hall"));
                let temple = named(&plan, "temple");
                assert!(!temple || people >= 8);
                without[1] += usize::from(people >= 8 && !temple);
                let corners: usize = plan.places.iter().map(|p| lots[p.lot].corners).sum();
                assert!(corners < CORNERS);
            }
        }
        // Of 960 and 480.
        assert!(without[0] <= 40 && without[1] <= 24, "{without:?}");
    }

    /// Nothing stands in the water, past the land a town may take, on a road, on a path or where a small town's garrison stands.
    #[test]
    fn a_town_keeps_to_its_land() {
        let lots = ancient();
        let river = |[x, _]: [f32; 2]| 24. - x;
        for (tile, people) in (0..40).flat_map(|t| [2u8, 6, 10, 20].map(|p| (t, p))) {
            for (roads, shut, dry) in [
                (0, 0, OPEN),
                (0b1001, 0b10010, OPEN),
                (0b111010, 0b1, &river as &dyn Fn([f32; 2]) -> f32),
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
    }

    /// A road that comes later takes only the houses in its way.
    #[test]
    fn a_road_moves_no_house() {
        let lots = ancient();
        for (tile, people) in (0..40).flat_map(|t| [2u8, 6, 10, 20].map(|p| (t, p))) {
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
    }

    /// Writes the plans of some villages to the file `LEGATUM_VILLAGES`, to look at them.
    #[test]
    #[ignore = "writes plans to look at"]
    fn sketches() {
        let pack = Pack::read(&pack::files("town-ancient")).unwrap();
        let lots = lots(&pack).unwrap();
        let open = |_: [f32; 2]| f32::MAX;
        let mut out = vec![];
        for tile in [35usize, 36, 40, 77, 101, 512] {
            for people in [1u8, 3, 7, 8, 12, 20] {
                let site = Site {
                    tile,
                    scale: scale(&lots, towns::houses("ancient")),
                    roads: 0,
                    walls: None,
                    room: Room {
                        reach: 47.,
                        shut: 0,
                        dry: &open,
                    },
                };
                let p = plan(&lots, people, 105, &site);
                let own = p.village.as_ref().unwrap();
                let places: Vec<_> = (p.places.iter())
                    .map(|p| (&lots[p.lot].model, lots[p.lot].house, p.corners(0.)))
                    .collect();
                let beds: Vec<_> = own.gardens.iter().map(|g| g.bed.corners(0.)).collect();
                let corners: usize = p.places.iter().map(|p| lots[p.lot].corners).sum();
                let homes = p.places.iter().filter(|p| lots[p.lot].house).count();
                println!("{tile} {people}: {homes} houses, {corners} corners");
                out.push(serde_json::json!([tile, people, places, beds, p.lanes]));
            }
        }
        let file = std::env::var("LEGATUM_VILLAGES").unwrap();
        std::fs::write(file, serde_json::to_string(&out).unwrap()).unwrap();
    }
}
