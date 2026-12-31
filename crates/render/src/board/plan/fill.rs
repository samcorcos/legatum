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
#[derive(Deserialize)]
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

/// Set them out, each with a number of its own. The lot of each place is its number in `small`. `beyond` tells how far a place
/// lies from the roads of the next hexes.
pub fn fill(
    plan: &Plan,
    small: &[Small],
    site: &Site,
    beyond: impl Fn([f32; 2]) -> f32,
) -> Vec<(usize, Place)> {
    let dice = |salt: i64, n: usize| rnd(site.tile as i64, n as i64, 1200 + salt) as f32;
    let middle = square(site.tile);
    let reach = site.room.reach;
    let furthest = (plan.places.iter())
        .map(|p| p.at[0].hypot(p.at[1]))
        .fold(0., f32::max);
    // Over each side of its hex it goes no further than the houses do.
    let over = |c: [f32; 2]| {
        [0, 1, 2, 3, 4, 5].map(|e| {
            let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
            cos * c[0] + sin * c[1]
        })
    };
    let corners = plan.places.iter().flat_map(|p| p.corners(0.));
    let sides = corners.fold([0.5 * HEX_W; 6], |far, c| {
        let own = over(c);
        [0, 1, 2, 3, 4, 5].map(|e| far[e].max(own[e]))
    });
    let long = |p: &Place| p.half[0].hypot(p.half[1]);
    let open = |p: &Place| {
        p.corners(0.).iter().chain([&p.at]).all(|&c| {
            site.room.inside(c) > EDGE
                && c[0].hypot(c[1]) < furthest + 1.5
                && (site.room.dry)(c) > BANK
                && match &plan.walls {
                    Some(w) => w.holds(c),
                    None => over(c).iter().zip(sides).all(|(own, far)| *own <= far),
                }
                && from_roads(c, middle, site.roads) > ROAD
                && plan.lanes.iter().all(|way| from_way(c, way) > PATH)
        })
    };
    // No try further out than this finds open ground.
    let past = |at: [f32; 2]| at[0].hypot(at[1]) >= furthest + 1.5;
    let widest = (small.iter())
        .map(|s| s.half[0].hypot(s.half[1]) * site.scale)
        .fold(0., f32::max);
    // The houses that count as next to a spot, and all that could be in the way of a piece there.
    let mut houses = Blocks::new(furthest + 2., NEXT);
    let mut held = Blocks::new(furthest + 2., widest + 2. * ALONE);
    let mut all = plan.places.clone();
    for (k, p) in all.iter().enumerate() {
        houses.add(k, p);
        held.add(k, p);
    }
    // First rooms that share a wall with a house, on any side but its front, so that houses join into blocks.
    let rooms: Vec<usize> = (0..small.len()).filter(|&s| small[s].joins).collect();
    for (k, house) in plan.places.iter().enumerate() {
        if rooms.is_empty() || house.half[0].min(house.half[1]) < HOUSE * site.scale {
            continue;
        }
        for (side, [x, y]) in [[-1., 0.], [1., 0.], [0., -1.]].into_iter().enumerate() {
            let n = 90_000 + 4 * (4 * k + side);
            let s = rooms[(dice(0, n) * rooms.len() as f32) as usize];
            let half = small[s].half.map(|h| h * site.scale);
            // It slides along the wall, and never past the house's corners.
            let slide = 2. * dice(1, n) - 1.;
            let along = |k: usize| slide * (house.half[k] - half[k]).max(0.);
            let out = |k: usize| house.half[k] + half[k] + JOINT;
            let at = [
                x * out(0) + y.abs() * along(0),
                y * out(1) + x.abs() * along(1),
            ];
            let place = Place::new(s, house.over(at, 1.), house.turn, half);
            let clear = |o: &Place| !o.meets(&place, 0.);
            if held.near(place.at).iter().all(|&k| clear(&all[k])) && open(&place) {
                held.add(all.len(), &place);
                all.push(place);
            }
        }
    }
    let cells = (reach / STEP).ceil() as i32;
    // The wide pieces go round three times, so that few gaps stay large enough for one.
    for (round, wide) in [true, true, true, false].into_iter().enumerate() {
        let own: Vec<usize> = (0..small.len())
            .filter(|&s| !small[s].street)
            .filter(|&s| (small[s].half[0].max(small[s].half[1]) >= WIDE) == wide)
            .collect();
        let whole: f32 = own.iter().map(|&s| small[s].share).sum();
        for (n, (i, j)) in (-cells..=cells)
            .flat_map(|j| (-cells..=cells).map(move |i| (i, j)))
            .enumerate()
        {
            let n = 4 * n + 40_000 * round;
            let at = [i, j].map(|v| v as f32 * STEP);
            let at = [0, 1].map(|k| at[k] + STEP * (dice(k as i64, n) - 0.5));
            if past(at) {
                continue;
            }
            // The house it belongs to. A second one near by, or it would stand out past the town's edge.
            let mut next = [f32::MAX; 2];
            let mut house = None;
            for &k in houses.near(at) {
                let p = &plan.places[k];
                let far = p.distance(at);
                if far < next[0] {
                    (next, house) = ([far, next[0]], Some(p));
                } else if far < next[1] {
                    next[1] = far;
                }
            }
            let Some(house) = house.filter(|_| next[0] > 0. && next[0] < NEAR && next[1] < NEXT)
            else {
                continue;
            };
            for go in 0..3 {
                let mut pick = whole * dice(2 + go, n + 1);
                let Some(&s) = own.iter().find(|&&s| {
                    pick -= small[s].share;
                    pick <= 0.
                }) else {
                    continue;
                };
                let quarter = (4. * dice(5 + go, n + 2)).floor() * 0.5 * PI;
                let turn = house.turn + quarter + 0.12 * (dice(8, n) - 0.5);
                let place = Place::new(s, at, turn, small[s].half.map(|h| h * site.scale));
                let free = |o: &Place| {
                    let far = long(o) + long(&place) + CLEAR;
                    (o.at[0] - at[0]).hypot(o.at[1] - at[1]) > far || !o.meets(&place, CLEAR)
                };
                if held.near(at).iter().all(|&k| free(&all[k])) && open(&place) {
                    held.add(all.len(), &place);
                    all.push(place);
                    break;
                }
            }
        }
    }
    let own: Vec<usize> = (0..small.len()).filter(|&s| small[s].street).collect();
    let whole: f32 = own.iter().map(|&s| small[s].share).sum();
    let cells = (reach / STREET).ceil() as i32;
    let tries = (-cells..=cells).flat_map(|j| (-cells..=cells).map(move |i| [i, j]));
    for (n, cell) in tries.enumerate() {
        let n = 3 * n + 200_000;
        let at = [0, 1].map(|k| STREET * (cell[k] as f32 + 0.7 * (dice(k as i64, n) - 0.5)));
        let far = |&k: &usize| plan.places[k].distance(at);
        if past(at) || plan.walls.is_none() && houses.near(at).iter().all(|k| far(k) > OUT) {
            continue;
        }
        for go in 0..3 {
            let mut pick = whole * dice(2 + go, n + 1);
            let Some(&s) = own.iter().find(|&&s| {
                pick -= small[s].share;
                pick <= 0.
            }) else {
                continue;
            };
            let half = small[s].half.map(|h| h * site.scale);
            let place = Place::new(s, at, 2. * PI * dice(5 + go, n + 2), half);
            let clear = |o: &Place| !o.meets(&place, ALONE);
            let alone = |o: &Place| {
                small[o.lot].model != small[s].model
                    || (o.at[0] - at[0]).hypot(o.at[1] - at[1]) > AGAIN
            };
            if held.near(at).iter().all(|&k| clear(&all[k]))
                && all[plan.places.len()..].iter().all(alone)
                && open(&place)
                && place
                    .corners(0.)
                    .iter()
                    .all(|&c| from_roads(c, middle, site.roads) > ROAD + VERGE)
            {
                held.add(all.len(), &place);
                all.push(place);
                break;
            }
        }
    }
    // A large town takes in some of the next hexes, and their roads bend. What stands on one goes last, so that all the rest
    // keeps its place and its number.
    let clear = |(_, p): &(usize, Place)| {
        let corners = p.corners(0.);
        (corners.iter().chain([&p.at])).all(|&c| beyond(c) > ROAD + VERGE)
    };
    let set = all.into_iter().skip(plan.places.len());
    set.enumerate().filter(clear).collect()
}
