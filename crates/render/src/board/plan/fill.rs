//! What fills the gaps between a town's houses once the view is close (`close.rs`): yards, sheds, stalls, planting. It goes on
//! ground the plan leaves free and inside the town's own outline, so a town reaches no further with it and nothing else moves.
use super::*;
use serde::Deserialize;

/// From the middle of one try to the next.
const STEP: f32 = 1.35;
/// How far from the nearest house it may stand, and how far apart two of them stay.
const NEAR: f32 = 3.4;
const CLEAR: f32 = 0.16;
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
    let mut set: Vec<Place> = Vec::new();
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
            if plan.places.iter().chain(&set).all(clear) && open(&place) {
                set.push(place);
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
            // The house it belongs to. A second one near by, or it would stand out past the town's edge.
            let mut next = [f32::MAX; 2];
            let mut house = None;
            for p in &plan.places {
                let far = p.distance(at);
                if far < next[0] {
                    (next, house) = ([far, next[0]], Some(p));
                } else if far < next[1] {
                    next[1] = far;
                }
            }
            let Some(house) =
                house.filter(|_| next[0] > 0. && next[0] < NEAR && next[1] < 2.2 * NEAR)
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
                if plan.places.iter().chain(&set).all(free) && open(&place) {
                    set.push(place);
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
        let far = (plan.places.iter()).fold(f32::MAX, |far, p| far.min(p.distance(at)));
        if plan.walls.is_none() && far > OUT {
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
            if plan.places.iter().all(clear)
                && set.iter().all(|o| clear(o) && alone(o))
                && open(&place)
                && place
                    .corners(0.)
                    .iter()
                    .all(|&c| from_roads(c, middle, site.roads) > ROAD + VERGE)
            {
                set.push(place);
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
    set.into_iter().enumerate().filter(clear).collect()
}
