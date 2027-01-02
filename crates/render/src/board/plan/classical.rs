//! Classical cities grow in streets around a forum from population eight.
use super::*;
use crate::board::{towns, works};

pub(super) const TEMPLE: &str = "town-13";
const THEATRE: &str = "town-04";

pub(super) fn is_temple(lots: &[Lot], lot: usize) -> bool {
    lots[lot].model == TEMPLE && lots.iter().any(|l| l.model == THEATRE && l.part == "late")
}

fn forum(tile: usize) -> Place {
    Place::new(0, square(tile), 0., [8., 6.])
}

pub fn yard(plan: &Plan, tile: usize) -> Vec<[u8; 4]> {
    let square = forum(tile);
    works::map(works::TOWN, |at| {
        let wall = plan.walls.as_ref().map_or(f32::MAX, |w| w.outside(at));
        let [x, y] = [0, 1].map(|i| (at[i] - square.at[i]).abs() - square.half[i]);
        let edge = x.max(y);
        let mut worn = 0.;
        let far = if wall <= 0. {
            let lane = plan
                .lanes
                .iter()
                .map(|way| from_way(at, way))
                .fold(f32::MAX, f32::min);
            worn = worn::walked(towns::ground(1).into(), lane - worn::PATH)
                * (edge - 1.6).clamp(0., 1.);
            // Only the vine beds keep their turf inside the walls.
            let garden = plan
                .planting
                .iter()
                .filter(|(name, _)| *name == "vines")
                .map(|(_, p)| p.distance(at))
                .fold(f32::MAX, f32::min);
            (3.4 - 3. * garden).max(-1.4).min(-wall)
        } else {
            plan.distance(at).min(edge - 1.).min(wall.abs() - 0.5)
        };
        [
            far,
            worn,
            wall.abs() * 25.,
            255. * (0.5 - edge / 3.).clamp(0., 1.),
        ]
    })
}

/// A roof keeps its shade as neighbours come and go.
pub fn roof<'a>(name: &'a str, p: &Place) -> &'a str {
    if name != "more-05" {
        return name;
    }
    let [x, y] = p.at.map(|v| (v * 10.).round() as i64);
    match (rnd(x, y, 193) * 4.) as usize {
        0 => "umber",
        1 => "sunny",
        _ => name,
    }
}

/// Occupy spare land only after laying out the houses. None of these pieces
/// carries a flag, counts as a house or competes for a future building plot.
pub fn furnish(plan: &Plan, people: u8, site: &Site) -> Vec<(&'static str, Place)> {
    let mut pieces = plan.planting.clone();
    let [x, y] = square(site.tile);
    let mut put = |name, at, turn, half: [f32; 2], size| {
        let mut p = Place::new(0, at, turn, half.map(|v| v * size));
        p.large = size / site.scale;
        if plan.places.iter().any(|q| p.meets(q, 0.05))
            || pieces.iter().any(|(_, q)| p.meets(q, 0.2))
            || !p.corners(0.).iter().all(|&c| {
                site.room.open(c) > BANK && plan.walls.as_ref().is_none_or(|w| w.holds(c))
            })
            || (0..6).any(|e| {
                site.roads >> e & 1 != 0 && stretches([x, y], e).iter().any(|w| w.meets(&p, 0.))
            })
        {
            return false;
        }
        pieces.push((name, p));
        true
    };
    // On a through road the basin sits beside the carriageway.
    let size = 1.15;
    if !put("spring", [x, y], 0., [1.93; 2], size) {
        let [w, h] = forum(site.tile).half;
        'basin: for size in [0.71, 0.55, 0.44] {
            for dx in [-1., 1., 0.] {
                for dy in [-1., 1., 0.] {
                    let at = [x + dx * (w - 2. * size), y + dy * (h - 2. * size)];
                    if put("spring", at, 0., [1.93; 2], size) {
                        break 'basin;
                    }
                }
            }
        }
    }
    let mut stalls = [
        [5.4, 4.45],
        [-5.4, 4.45],
        [5.4, -1.],
        [-5.4, -1.],
        [0., 4.55],
        [-5.4, -4.5],
        [5.4, -4.5],
        [-2., 4.6],
        [2., 4.6],
        [-2., -4.6],
        [2., -4.6],
    ]
    .into_iter();
    for round in 0..=usize::from(people >= 20) {
        let mut placed = 0;
        for [a, b] in stalls.by_ref() {
            let size = if site.roads == 0 { 1. } else { 0.85 };
            if put("market", [x + a, y + b], 0., [1.8, 1.2], size) {
                placed += 1;
                if placed == 2 {
                    break;
                }
            }
        }
        if round == 0 && people >= 13 {
            'portico: for size in [0.91, 0.75] {
                for (offset, turn) in [(-4.65, 0.), (4.65, PI)] {
                    for shift in [0., -2.8, 2.8] {
                        if put("portico", [x + shift, y + offset], turn, [5.15, 1.4], size) {
                            break 'portico;
                        }
                    }
                }
            }
        }
    }
    pieces
}

// Plant before roads arrive. A road clears only the pieces in its path.
fn plant(
    houses: &[Place],
    site: &Site,
    walls: Option<&Walls>,
    reserve: Option<Place>,
) -> Vec<(&'static str, Place)> {
    let mut pieces: Vec<(&str, Place)> = Vec::new();
    // Keep the square clear. Vine rows belong to a house, parallel to its
    // walls. Narrower gaps can take a single tree. Try the whole town before
    // planting a second tree beside the same house.
    let square = forum(site.tile);
    let count = if walls.is_some() { 33 } else { 24 };
    let mut planted = 0;
    for pass in 0..6 {
        for (i, house) in houses.iter().enumerate() {
            let dice = |j| rnd(site.tile as i64, i as i64, j) as f32;
            let (model, half, size) = if pass == 0 && dice(189) < 0.24 {
                ("vines", [1.91, 1.43], 0.85 + 0.25 * dice(183))
            } else if dice(184 + pass) < 0.42 {
                ("cypress", [0.76; 2], 0.88 + 0.34 * dice(194 + pass))
            } else {
                ("olive", [1.13; 2], 1.05 + 0.45 * dice(194 + pass))
            };
            for j in 0..4 {
                let side = (j + (dice(204 + pass) * 4.) as usize) % 4;
                let axis = side as f32 * PI / 2.;
                let depth = house.half[(side + 1) % 2];
                let along = (dice(214 + pass) - 0.5) * 1.5 * house.half[side % 2];
                let offset = depth + half[1] * size + 0.26 + 0.38 * pass as f32;
                let at = house.over(turned([along, offset], axis), 1.);
                let turn = house.turn + axis;
                let mut p = Place::new(0, at, turn, half.map(|v| v * size));
                p.large = size / site.scale;
                if square.meets(&p, 0.)
                    || reserve.is_some_and(|q| q.meets(&p, 0.))
                    || houses.iter().any(|q| p.meets(q, 0.05))
                    || pieces.iter().any(|(_, q)| p.meets(q, 0.2))
                    || !p
                        .corners(0.)
                        .iter()
                        .all(|&c| site.room.open(c) > BANK && walls.is_none_or(|w| w.holds(c)))
                {
                    continue;
                }
                pieces.push((model, p));
                planted += 1;
                if planted == count {
                    return pieces;
                }
                break;
            }
        }
    }
    pieces
}

fn theatre_side(tile: usize) -> f32 {
    if rnd(tile as i64, 0, 2921) < 0.5 {
        -FRAC_PI_3
    } else {
        2. * FRAC_PI_3
    }
}

// Choose before taking any roads into account. Even an open city must fit inside
// the Walls it may have at eight. A constrained coast can rule out a whole side.
fn landmark(
    town: &Mason,
    lot: usize,
    walls: &Walls,
    later: &Walls,
    temple: bool,
    fallback: bool,
) -> Option<Place> {
    let model = &town.lots[lot];
    let mut best = None;
    let room = Room {
        reach: towns::reach(1, 8, false),
        ..town.site.room
    };
    let garrison = &crate::board::Garrison::ever_takes()[0];
    // A gate lies due east and west. Opposite diagonal corners leave
    // all six roads clear. The temple has to miss both aircraft slots.
    let side = theatre_side(town.site.tile);
    let shift = (rnd(town.site.tile as i64, 0, 2922) as f32 - 0.5) * 0.24;
    let other = if side < 0. {
        2. * FRAC_PI_3
    } else {
        -FRAC_PI_3
    };
    // Keep the full temple where it fits. On a closed side try the
    // other corners before settling for a smaller plot.
    let north = [shift, shift * 0.5, 0.];
    let other_sites = [-FRAC_PI_3, FRAC_PI_3, -2. * FRAC_PI_3, 2. * FRAC_PI_3, PI];
    let first = [side];
    let next = [other];
    let stages = if fallback {
        [
            (&north[..], &[0.6, 0.55][..]),
            (&other_sites[..], &[0.6, 0.55][..]),
            (&north[..], &[0.5, 0.45][..]),
            (&other_sites[..], &[0.5, 0.45][..]),
        ]
    } else if temple {
        [
            (&north[..], &[1., 0.9, 0.8][..]),
            (&other_sites[..], &[1., 0.9, 0.8][..]),
            (&north[..], &[0.7, 0.6][..]),
            (&other_sites[..], &[0.7, 0.6][..]),
        ]
    } else {
        [
            (&first[..], &[0.8, 0.77][..]),
            (&next[..], &[0.8, 0.77][..]),
            (&north[..], &[0.8][..]),
            (&other_sites[..], &[0.8][..]),
        ]
    };
    for (axes, sizes) in stages {
        for &large in sizes {
            for &axis in axes {
                let scale = town.site.scale * large;
                let radii = (0..=18).rev().map(|step| 20. + step as f32 * 0.5);
                for out in std::iter::once(27.35).chain(radii) {
                    let at = turned([0., -out], axis);
                    let [x, y] = town.square;
                    // The temple steps run out towards local -y. The theatre opens towards +y.
                    let front = (at[0] - x).atan2(y - at[1]);
                    let turn = if temple {
                        front + PI
                    } else if axis > PI / 2. {
                        axis - PI
                    } else {
                        axis
                    };
                    let mut p = Place::new(lot, at, turn, model.half.map(|h| h * scale));
                    p.large = large;
                    if !town.clear(&p, APART)
                        || town.across(&p) != 0
                        || !p.corners(0.).iter().all(|&c| room.open(c) > BANK)
                        || !p
                            .reach(model, scale)
                            .iter()
                            .all(|&c| walls.holds(c) && later.holds(c))
                    {
                        continue;
                    }
                    if !temple && p.distance(crate::board::PAIR) < crate::board::ON_HORSE {
                        continue;
                    }
                    // Keep the temple clear of the garrison. For the theatre
                    // prefer the same corner even when siege gear comes and goes.
                    let hits = garrison
                        .iter()
                        .filter(|(t, _)| p.under_piece(t, town.lots))
                        .map(|(_, n)| n)
                        .sum::<f32>();
                    if (!temple && (axis == side || axis == other)) || hits == 0. {
                        return Some(p);
                    }
                    if best.is_none_or(|(old, _)| hits < old) {
                        best = Some((hits, p));
                    }
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

#[derive(Clone, Copy, PartialEq)]
enum Plot {
    Street,
    Corner,
    Trellis,
    Outer,
    Gap,
}

fn streets([x, y]: [f32; 2], dice: impl Fn(i64, i64) -> f64) -> Vec<(f32, i64, Plot, Place)> {
    let mut plots = Vec::new();
    // A pair of short frontages beside the forum. The roof faces out,
    // leaving the courtyard tree towards the middle of town.
    for sign in [-1., 1.] {
        for j in -2..=2 {
            let at = [x + 4.96 * j as f32, y + sign * 8.05];
            let turn = if sign < 0. { PI } else { 0. };
            plots.push((
                0.3 + 0.04 * at[0].hypot(at[1]),
                2000 + j,
                Plot::Street,
                Place::new(0, at, turn, [2.46, 1.85]),
            ));
        }
    }
    // Two short streets along the sides of each block. Adjacent houses
    // share a setback, with one corner sometimes facing the side street.
    for row in -5..=5 {
        for col in -5..=5 {
            let block = 20 * row + col + 200;
            let u = x + (col as f32 + 0.5) * 11.6 + (dice(block, 0) as f32 - 0.5) * 1.2;
            let v = y + (row as f32 + 0.5) * 10.1 + (dice(block, 1) as f32 - 0.5) * 1.4;
            let rank = u.hypot(v) * (0.9 + 0.2 * dice(block, 3) as f32);
            for k in 0..4 {
                let i = block * 4 + k;
                let a = if k % 2 == 0 { -1. } else { 1. };
                let b = if k < 2 { -1. } else { 1. };
                let side = (dice(block, 5) * 6.) as usize == k as usize;
                let turn = if side {
                    -a * PI / 2.
                } else if b < 0. {
                    PI
                } else {
                    0.
                };
                let at = [u + 2.42 * a, v + b * (1.9 + 0.6 * dice(i, 2) as f32)];
                let plot = Place::new(0, at, turn, [2.46, 2.2]);
                plots.push((rank, i, Plot::Street, plot));
            }
        }
    }
    // A site between two roads is still available at a six-way crossroads.
    // Leave the south avenue to the blocks on either side of it.
    for k in 0..6 {
        let turn = k as f32 * FRAC_PI_3;
        for r in [14., 16., 19., 24., 38.5] {
            if k == 3 && r > 14. && r < 38. {
                continue;
            }
            let at = turned([0., -r], turn);
            let rank = if r > 38. {
                39.
            } else if r < 17. {
                r * 0.01
            } else {
                r * 0.09
            };
            if (k == 0 || k == 5) && r == 14. {
                plots.push((
                    rank,
                    -10 - k,
                    Plot::Trellis,
                    Place::new(0, at, turn, [1.75; 2]),
                ));
            }
            plots.push((
                rank,
                -1 - k,
                Plot::Corner,
                Place::new(0, at, turn + PI, [2.35, 1.81]),
            ));
        }
    }
    // A final pair at the end of the south street connects the last
    // outlying roof to its block before the ring fills in at twenty.
    for y in [31., 34.7] {
        plots.push((
            29.,
            -4,
            Plot::Corner,
            Place::new(0, [0., y], PI, [2.35, 1.81]),
        ));
    }
    // Short additional frontages along the outer streets.
    for k in 0..6 {
        let turn = k as f32 * FRAC_PI_3;
        for row in 0..3 {
            for j in -5..=5 {
                let at = turned([32. + 3.75 * row as f32, j as f32 * 4.85], turn);
                let i = 3000 + 100 * k + 20 * row + j;
                plots.push((
                    32. + 3. * row as f32 + 3. * dice(i, 1) as f32,
                    i,
                    Plot::Outer,
                    Place::new(0, at, turn + PI / 2., [2.46, 2.2]),
                ));
            }
        }
    }
    for row in -8..=8 {
        for col in -7..=7 {
            let at = [x + col as f32 * 5.2, y + row as f32 * 4.2];
            let i = 4000 + row * 20 + col;
            plots.push((
                100. + at[0].hypot(at[1]),
                i,
                Plot::Gap,
                Place::new(0, at, if row < 0 { PI } else { 0. }, [2.46, 1.81]),
            ));
        }
    }
    plots.sort_by(|a, b| a.0.total_cmp(&b.0));
    plots
}

// Nearest edges of two non-overlapping plots, including angled corners.
fn gap(a: &Place, b: &Place) -> f32 {
    let from = |p: &Place, q: &Place| {
        p.corners(0.)
            .into_iter()
            .map(|c| q.distance(c))
            .fold(f32::MAX, f32::min)
    };
    from(a, b).min(from(b, a))
}

// Lay short terraces beside the square before fitting single cottages.
// Test all six approaches even if no road has reached this tile yet.
fn terraces(
    town: &Mason,
    square: &Place,
    reserve: Option<Place>,
    lengths: &[usize],
    valid: impl Fn(&Place) -> bool,
) -> Vec<Place> {
    let mut result = Vec::new();
    let mut used = [false; 4];
    let mut losses = [0u8; 6];
    for (index, &length) in lengths.iter().enumerate() {
        let mut best = None;
        for (side, &taken) in used.iter().enumerate() {
            if taken {
                continue;
            }
            let dice = |salt| rnd(town.site.tile as i64, side as i64, salt) as f32;
            let turn = side as f32 * PI / 2. + (dice(825) - 0.5) * 0.22;
            let depth = square.half[(side + 1) % 2];
            for extra in [0., 2., 4.5] {
                let mut row = Vec::new();
                for j in -5..=5 {
                    let along = (j as f32 + dice(826) - 0.5) * 4.96;
                    let [a, b] = turned([along, -depth - 2.85 - extra], turn);
                    let at = [square.at[0] + a, square.at[1] + b];
                    let p = Place::new(0, at, turn, [2.46, 1.85]);
                    if !valid(&p)
                        || !town.clear(&p, 0.02)
                        || result.iter().any(|q| p.meets(q, 0.02))
                    {
                        row.clear();
                        continue;
                    }
                    row.push((p, town.across(&p)));
                    let n = row.len().min(length);
                    if n < 2 {
                        continue;
                    }
                    let run = &row[row.len() - n..];
                    let mut hits = losses;
                    let mut cost = dice(827) * 2.;
                    for (q, mask) in run {
                        cost += 0.04 * q.at[0].hypot(q.at[1]) + 0.08 * gap(q, square);
                        if reserve.is_some_and(|r| r.meets(q, 0.)) {
                            cost += 3.;
                        }
                        for (e, v) in hits.iter_mut().enumerate() {
                            *v += (mask >> e) & 1;
                        }
                    }
                    cost +=
                        hits.iter().sum::<u8>() as f32 + 2. * *hits.iter().max().unwrap() as f32;
                    let minimum = if index == 0 { 3 } else { 2 };
                    let rank = (n < minimum, (cost + 3.2 * (length - n) as f32).to_bits());
                    if best.as_ref().is_none_or(|(score, _, _, _)| rank < *score) {
                        best = Some((
                            rank,
                            side,
                            hits,
                            run.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
                        ));
                    }
                }
            }
        }
        if let Some((_, side, hits, row)) = best {
            used[side] = true;
            losses = hits;
            result.extend(row);
        }
    }
    result
}

// The first four rows line the square, then parallel streets fill the outskirts.
// Reserve the same plots at every size before choosing the first street.
pub fn plan(lots: &[Lot], people: u8, site: &Site) -> Plan {
    debug_assert!(people >= 8);
    // Grow the same streets before considering the neighbouring hexes.
    // A wonder can take a plot on its own side, not reorder the rest of town.
    let open_site = Site {
        walls: None,
        room: Room {
            shut: 0,
            ..site.room
        },
        ..*site
    };
    let mut town = Mason::new(lots, &open_site);
    let room = |reach| Room {
        reach,
        ..open_site.room
    };
    let dry = |at| (site.room.dry)(at) - 1.5;
    // Keep the outermost masonry of the largest ring and the projecting
    // towers of the Walls of Constantinople on dry ground.
    let ring_for = |people, shut| {
        Walls::widest(
            towns::walls("classical-city"),
            &Room {
                dry: &dry,
                shut,
                ..room(towns::reach(1, people, true) - if people >= 13 { 1.25 } else { 0. })
            },
        )
    };
    let walls = |people| ring_for(people, 0);
    let named = |name: &str| lots.iter().position(|l| l.model == name).unwrap();
    let square = forum(site.tile);
    // The front of the hall faces local +y, towards the square.
    let hall = named("town-16");
    let x: f32 = if town.square[0] > 0. { -10. } else { 10. };
    // Along a river the largest ring can pull a corner further inland
    // than the smaller one. Leave that strip free at every earlier size.
    let rings = [1, 4, 8, 13].map(|n| ring_for(n, site.room.shut));
    let inside = walls(1);
    let fits = |p: &Place| {
        p.corners(0.).iter().all(|&c| {
            room(towns::reach(1, 1, false)).open(c) > BANK
                && inside.holds(c)
                && rings[2..].iter().all(|w| w.holds(c))
        })
    };
    // Reserve the whole hall before filling the streets.
    let half = [3.11, 3.74];
    let primary = Place::new(hall, [x, 0.], x.signum() * PI / 2., half);

    // Keep a site free between roads even at a six-way crossroads.
    let spare = (|| {
        for large in [1., 0.95, 0.9, 0.85] {
            // The exact mirror plot lies across the east-west road.
            // Try the two corners either side of it first.
            let sign = if x > 0. { -1 } else { 1 };
            for k in [2 * sign, sign, 3, -2 * sign, -sign, 0] {
                let axis = k as f32 * FRAC_PI_3;
                for out in [15.65, 15.55, 15.45, 15.75, 15.85, 16., 15., 14.5, 14., 13.] {
                    for turn in [axis, axis + PI / 2., axis - PI / 2.] {
                        let mut p = Place::new(
                            hall,
                            turned([0., -out], axis),
                            turn,
                            half.map(|v| v * large),
                        );
                        p.large = large;
                        if fits(&p) && town.across(&p) == 0 {
                            return Some(p);
                        }
                    }
                }
            }
        }
        None
    })();
    let options = [fits(&primary).then_some(primary), spare];
    let first = options.into_iter().flatten().next();
    let active = options
        .into_iter()
        .flatten()
        .find(|p| town.across(p) & site.roads == 0);
    // Keep a forecourt and steps clear of the early street.
    town.places.extend(first.map(|mut p| {
        if p == primary {
            p.half = [4.4, 7.1];
        }
        p
    }));
    let move_hall = first != active;
    let [x, y] = town.square;
    let dice = |i: i64, j: i64| rnd(site.tile as i64, i, 2900 + j);
    let mut plots = streets([x, y], dice);
    let turn = if dice(0, 23) < 0.5 { PI / 2. } else { 0. };
    for (_, _, kind, p) in &mut plots {
        if matches!(kind, Plot::Street | Plot::Gap) && turn != 0. {
            let [u, v] = p.at;
            *p = Place::new(0, [x - (v - y), y + (u - x)], p.turn + turn, p.half);
        }
    }
    let cottage = named("more-05");
    let pergola = named("more-00");
    let infill = named("more-14");
    let homes = [
        "town-20", "more-02", "more-03", "more-04", "more-05", "more-06", "more-15", "more-18",
    ]
    .map(named);
    let courts = ["town-21", "town-17", "town-01"].map(named);
    let reserved = [0., theatre_side(site.tile)].map(|axis| {
        Place::new(
            0,
            turned([0., if axis <= 0. { -26. } else { -27.35 }], axis),
            axis,
            if axis <= 0. { [9., 9.] } else { [8.1, 6.1] },
        )
    });
    let mut early = 0;
    let reach = |p: &Place| p.reach(&lots[p.lot], site.scale * p.large);
    let add_marks = |town: &mut Mason, limit: &Walls, later: &Walls| {
        let start = town.places.len();
        town.places.extend(spare);
        for name in [TEMPLE, THEATRE] {
            if let Some(p) = landmark(town, named(name), limit, later, name == TEMPLE, false) {
                town.places.push(p);
            }
        }
        if spare.is_some() {
            town.places.remove(start);
        }
    };

    let mut joined = 0;
    let mut built = 0;
    let mut villas = 0;
    // Reserve the last three courtyards before ordinary houses fill their sites.
    let mut later = Vec::new();
    // Use the two smaller radii as inner districts, built before the outer streets.
    for (stage, limit, target) in [(1, 9, 0), (4, 21, 0), (8, 44, 3), (13, 74, 8), (20, 110, 8)] {
        if stage > people {
            break;
        }
        let open = room(towns::reach(1, stage.into(), false));
        // Even an open town uses the ground that will fit inside its Walls.
        let ring = walls(stage.into());
        if stage <= 4 {
            let lengths = [3 + usize::from(dice(7, 28) > 0.5), 3];
            let valid = |p: &Place| {
                let garden = Place::new(0, p.over([-0.55, -1.49], 1.), p.turn, [2.93, 3.30]);
                !square.meets(p, 0.)
                    && !reserved.iter().any(|r| p.meets(r, APART))
                    && p.corners(0.).iter().all(|&c| open.open(c) > BANK)
                    && garden.corners(0.).iter().all(|&c| {
                        ring.holds(c) && rings[usize::from(stage == 4)..].iter().all(|w| w.holds(c))
                    })
            };
            // Continue each frontage a house farther before starting the third.
            if stage == 4 {
                let start = usize::from(first.is_some());
                let mut last = None;
                for i in start..start + joined {
                    let house = town.places[i];
                    if last == Some(house.turn) {
                        continue;
                    }
                    let here = &town.places[start..start + joined];
                    let next = here
                        .iter()
                        .filter(|q| q.turn == house.turn)
                        .flat_map(|q| {
                            [-4.96, 4.96]
                                .map(|d| Place::new(cottage, q.over([d, 0.], 1.), q.turn, q.half))
                        })
                        .filter(|p| valid(p) && town.clear(p, 0.02))
                        .min_by_key(|p| {
                            (
                                town.across(p).count_ones(),
                                p.at[0].hypot(p.at[1]).to_bits(),
                            )
                        });
                    if let Some(p) = next {
                        town.places.push(p);
                        built += 1;
                    }
                    last = Some(house.turn);
                }
            }
            let rows = terraces(
                &town,
                &square,
                spare,
                if stage == 1 { &lengths } else { &[4] },
                valid,
            );
            if stage == 1 {
                joined = rows.len();
            }
            for mut p in rows {
                p.lot = cottage;

                town.places.push(p);
                built += 1;
            }
        }
        if stage == 8 {
            // Replay both early streets first. If a shore rules out a
            // reserved plot, a landmark can take only vacant ground.
            early = town.places.len();
            add_marks(&mut town, &ring, &ring);
        }
        for court in [true, false] {
            for &(_, i, kind, mut p) in &plots {
                if built >= limit || (court && villas >= target) {
                    break;
                }
                let corner = matches!(kind, Plot::Corner | Plot::Trellis);
                if (court && corner)
                    || (stage < 20 && kind == Plot::Outer)
                    || (stage == 13 && p.at[0].hypot(p.at[1]) > 33. && !(corner && i == -4))
                {
                    continue;
                }
                let lot = if kind == Plot::Gap && stage >= 8 && !court {
                    infill
                } else if court {
                    *pick(&courts, dice(i, 7) as f32)
                } else if kind == Plot::Trellis {
                    pergola
                } else if kind == Plot::Corner {
                    cottage
                } else {
                    *pick(&homes, dice(i, 4) as f32)
                };
                p.lot = lot;
                if stage < 8 {
                    if reserved.iter().any(|r| p.meets(r, APART)) {
                        continue;
                    }
                } else {
                    p.half = lots[lot].half.map(|v| v * site.scale);
                }
                if (kind != Plot::Trellis && square.meets(&p, 0.))
                    || (corner && town.across(&p) != 0)
                    || !p.corners(0.).iter().all(|&c| open.open(c) > BANK)
                    || !town.clear(&p, 0.02)
                {
                    continue;
                }
                if stage < 8 {
                    // The tiled house has a tree at the back. Reserve its
                    // full depth even when replaying this street at eight.
                    let garden = Place::new(lot, p.over([-0.55, -1.49], 1.), p.turn, [2.93, 3.30]);
                    let plot = if kind == Plot::Trellis { p } else { garden };
                    if !plot.corners(0.).iter().all(|&c| {
                        ring.holds(c) && rings[usize::from(stage == 4)..].iter().all(|w| w.holds(c))
                    }) {
                        continue;
                    }
                    // An occasional city tree projects beyond the early garden.
                    // Keep the address and use a plain cottage there instead.
                    if !reach(&p)
                        .iter()
                        .all(|&c| rings[2..].iter().all(|w| w.holds(c)))
                    {
                        p.lot = cottage;
                    }
                } else if !town.reach(&p).iter().all(|&c| ring.holds(c)) {
                    continue;
                }
                if court && villas >= 5 && stage == 13 {
                    later.push(p);
                }
                town.places.push(p);
                built += 1;
                villas += usize::from(court);
            }
        }
    }
    if people < 20 {
        town.places.retain(|p| !later.contains(p));
    }
    let boundary = match people {
        8 => &rings[2],
        _ => &rings[3],
    };
    {
        let rest = town.places.split_off(early);
        let mut kept = Mason::new(lots, site);
        kept.places = town.places;
        add_marks(&mut kept, &rings[2], &rings[3]);
        // If a shore or a neighbour blocks all the usual temple plots,
        // try the gaps between the roads with a smaller temple. Keep both
        // hall sites free and let only the cottages on this plot give way.
        let temple = named(TEMPLE);
        if !kept.places.iter().any(|p| p.lot == temple) {
            let mut reserved = Mason::new(lots, site);
            reserved.places.extend(options.into_iter().flatten());
            reserved.places.extend(
                kept.places
                    .iter()
                    .copied()
                    .filter(|p| p.lot == named(THEATRE)),
            );
            if let Some(p) = landmark(&reserved, temple, &rings[2], &rings[3], true, true) {
                kept.places.retain(|q| q.lot == hall || !q.meets(&p, 0.));
                kept.places.push(p);
            }
        }
        let open = Room {
            reach: towns::reach(1, people.into(), false),
            ..site.room
        };
        for p in rest {
            if ![TEMPLE, THEATRE].contains(&lots[p.lot].model.as_str())
                && kept.clear(&p, 0.)
                && p.corners(0.).iter().all(|&c| open.open(c) > BANK)
                && reach(&p)
                    .iter()
                    .all(|&c| boundary.holds(c) && rings[3].holds(c))
            {
                kept.places.push(p);
            }
        }
        town.places = kept.places;
    }
    if let Some(first) = first {
        town.places[0] = first;
    }
    let free = |p: &Place| {
        (!move_hall || active.is_none_or(|q| !q.meets(p, 0.)))
            && (0..6)
                .all(|e| site.roads >> e & 1 == 0 || !town.ways[e].iter().any(|w| w.meets(p, 0.)))
    };
    // Replay the original gardens (and pop-8 wall for nesting) before clearing the new streets and gates.
    let pop8 = (people > 8).then(|| {
        let first = Site {
            roads: 0,
            room: Room {
                reach: towns::reach(1, 8, site.walls.is_some()),
                ..site.room
            },
            ..*site
        };
        plan(lots, 8, &first)
    });
    let walls = site.walls.map(|_| {
        let all = town
            .places
            .iter()
            .chain(options.iter().flatten())
            .flat_map(reach)
            .collect::<Vec<_>>();
        let inner = if people >= 20 {
            let prev_site = Site {
                roads: 0,
                room: Room {
                    reach: towns::reach(1, 13, true),
                    ..site.room
                },
                ..*site
            };
            plan(lots, 13, &prev_site).walls
        } else {
            pop8.as_ref().and_then(|p| p.walls.clone())
        };
        let start = if people == 8 {
            let room_8_shut = Room {
                dry: &dry,
                shut: site.room.shut,
                ..room(towns::reach(1, 8, true))
            };
            rings[2].within(&rings[3], &room_8_shut)
        } else {
            boundary.clone()
        };
        start.round_fitted(&all, &site.room, inner.as_ref())
    });
    let mut planting = if people == 8 {
        plant(&town.places, site, walls.as_ref(), spare)
    } else {
        let mut gardens = pop8.unwrap().planting;
        gardens.retain(|(_, p)| {
            !town.places.iter().any(|q| p.meets(q, 0.05))
                && walls
                    .as_ref()
                    .is_none_or(|w| p.corners(0.).iter().all(|&c| w.holds(c)))
        });
        gardens
    };
    planting.retain(|(_, p)| town.across(p) & site.roads == 0);
    town.places.retain(free);
    // Courtyard trees and walls can extend beyond the house lot.
    if site.roads != 0 {
        town.places.retain(|p| {
            reach(p)
                .iter()
                .all(|&c| from_roads(c, square.at, site.roads) > 1.9)
        });
        planting.retain(|(name, p)| {
            *name != "olive"
                || from_roads(p.at, square.at, site.roads) > ROAD + 1.28 * p.large * site.scale
        });
    }
    if move_hall {
        town.places.extend(active);
    }
    // Reserve the basin, portico and four stalls before spending the rest
    // of the near triangle budget on gardens, in their original order.
    let mut cost = 72
        + 90
        + 4 * 60
        + town
            .places
            .iter()
            .map(|p| lots[p.lot].triangles)
            .sum::<usize>();
    planting.retain(|(name, _)| {
        cost += match *name {
            "vines" => 192,
            "cypress" => 144,
            _ => 60,
        };
        cost <= 12_300
    });
    let lanes = if walls.is_some() {
        towns::ring(1, site.roads)
            .filter(|(part, _)| *part == "gate")
            .map(|(_, side)| road(square.at, side).to_vec())
            .collect()
    } else {
        let far = site.room.reach - 5.;
        [-12., 0., 12.]
            .into_iter()
            .flat_map(|off| {
                [
                    vec![[-far, y + off], [far, y + off]],
                    vec![[x + off, -far], [x + off, far]],
                ]
            })
            .collect()
    };
    Plan {
        places: town.places,
        planting,
        lanes,
        walls,
        parade: true,
        early: false,
        village: None,
        worn: Default::default(),
    }
}

#[cfg(test)]
pub fn minimum(people: u32) -> usize {
    match people {
        8 => 40,
        13 => 64,
        20 => 90,
        _ => unreachable!(),
    }
}

#[cfg(test)]
pub fn check_pack(look: &str, pack: &Pack) {
    let lots = lots(pack).unwrap();
    for people in [8, 13, 20]
        .into_iter()
        .filter(|&n| towns::look(1, n) == look)
    {
        for (tile, roads) in (0..64).map(|roads| (92, roads)).chain([(1393, 0)]) {
            for walled in [false, true] {
                let site = Site {
                    tile,
                    roads,
                    scale: scale(&lots, towns::houses(look)),
                    walls: walled.then(|| towns::walls(look)),
                    room: Room {
                        reach: towns::reach(1, people, walled),
                        shut: 0,
                        dry: &|_| f32::MAX,
                    },
                };
                let made = plan(&lots, people as u8, &site);
                let pieces = furnish(&made, people as u8, &site);
                let count = made.places.iter().filter(|p| lots[p.lot].house).count();
                if roads == 0 {
                    assert!(count >= minimum(people), "{look} {people} {count}");
                }
                for (level, limit, wall_limit) in [(0, 12300, 3750), (1, 3700, 900)] {
                    let tris = |name: &str| {
                        let levels = &pack.models[name].levels;
                        levels[level.min(levels.len() - 1)].indices.len() / 3
                    };
                    let town = made
                        .places
                        .iter()
                        .map(|p| tris(roof(&lots[p.lot].model, p)))
                        .sum::<usize>()
                        + pieces.iter().map(|(name, _)| tris(name)).sum::<usize>();
                    let ring = towns::ring(1, roads)
                        .map(|(name, _)| tris(name))
                        .sum::<usize>();
                    assert!(
                        town <= limit && ring <= wall_limit,
                        "{look} {people} {roads} {level} {town} {ring}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Garrison, pack};

    fn load(name: &str) -> Vec<Lot> {
        lots(&Pack::read(&pack::files(&towns::pack(name))).unwrap()).unwrap()
    }

    #[test]
    fn houses_grow_when_the_pack_changes() {
        let [small, large] = [7, 8].map(|people| {
            let name = towns::look(1, people);
            let lots = load(name);
            let scale = scale(&lots, towns::houses(name));
            let mut area = 0.;
            let mut height = 0.;
            let mut count = 0;
            for tile in [0, 5, 92, 104, 224, 230] {
                let site = Site {
                    tile,
                    scale,
                    roads: 0,
                    walls: None,
                    room: Room {
                        reach: towns::reach(1, people, false),
                        shut: 0,
                        dry: &|_| f32::MAX,
                    },
                };
                let made = if people == 7 {
                    super::super::plan(&lots, &towns::chosen(&lots, 1, people), &site)
                } else {
                    plan(&lots, 8, &site)
                };
                for p in made.places {
                    let lot = &lots[p.lot];
                    if lot.house {
                        let size = scale * p.large;
                        area += 4. * lot.half[0] * lot.half[1] * size * size;
                        height += lot.high * size;
                        count += 1;
                    }
                }
            }
            [area, height].map(|v| v / count as f32)
        });
        assert!(
            large[0] >= small[0] && large[1] >= small[1],
            "{small:?} to {large:?}"
        );
    }

    #[test]
    fn walls_follow_the_houses_before_a_road_comes() {
        let lots = load("classical-city");
        for people in [8, 13] {
            let mut outlines = vec![];
            for tile in [0, 5, 50, 104, 224, 230, 236] {
                let site = Site {
                    tile,
                    roads: 0,
                    scale: scale(&lots, 1.5),
                    walls: Some(towns::walls("classical-city")),
                    room: Room {
                        reach: towns::reach(1, people, true),
                        shut: 0,
                        dry: &|_| f32::MAX,
                    },
                };
                let ring = plan(&lots, people as u8, &site).walls.unwrap();
                assert_eq!(
                    Some(&ring),
                    plan(&lots, people as u8, &Site { roads: 63, ..site })
                        .walls
                        .as_ref()
                );
                if !outlines.contains(&ring) {
                    outlines.push(ring);
                }
            }
            assert!(outlines.len() == 7, "{people} {:?}", outlines);
        }
    }

    #[test]
    fn growth_keeps_the_market_and_gardens_clear_of_new_houses() {
        let lots = load("classical-city");
        let mut original = Vec::new();
        for people in [8, 13, 20] {
            let site = Site {
                tile: 404,
                roads: 9,
                scale: scale(&lots, 1.5),
                walls: Some(towns::walls("classical-city")),
                room: Room {
                    reach: towns::reach(1, people, true),
                    shut: 0,
                    dry: &|_| f32::MAX,
                },
            };
            let city = plan(&lots, people as u8, &site);
            let pieces = furnish(&city, people as u8, &site);
            if people == 8 {
                assert!(pieces.iter().any(|(name, _)| *name == "spring"));
                original = pieces;
            } else {
                for piece in &original {
                    let p = &piece.1;
                    if city.places.iter().all(|q| !p.meets(q, 0.05))
                        && p.corners(0.)
                            .iter()
                            .all(|&c| city.walls.as_ref().unwrap().holds(c))
                    {
                        assert!(pieces.contains(piece), "lost {piece:?} at {people}");
                    }
                }
            }
        }
    }

    #[test]
    fn courtyards_clear_the_road_even_past_their_lots() {
        let pack = Pack::read(&pack::files("town-classical-city")).unwrap();
        let lots = lots(&pack).unwrap();
        let scale = scale(&lots, 1.5);
        let d = |s| rnd(28, 99, s) as f32;
        let (s, c) = (d(2) * TAU).sin_cos();
        let coast = |[x, y]: [f32; 2]| {
            26. + 9. * d(3) - c * x - s * y + 1.5 * (0.2 * (c * y - s * x)).sin()
        };
        for (tile, people, shut) in [(3036, 8, 16), (660, 13, 0)] {
            let site = Site {
                tile,
                scale,
                roads: 9,
                walls: None,
                room: Room {
                    reach: towns::reach(1, people, false),
                    shut,
                    dry: if shut == 0 { &|_| f32::MAX } else { &coast },
                },
            };
            for p in plan(&lots, people as u8, &site).places {
                let name = &lots[p.lot].model;
                for l in &pack.models[name].levels {
                    let mesh = &pack.corners[l.corners.start as usize..l.corners.end as usize];
                    for v in p.stand(mesh, scale) {
                        let [x, y, _] = v.position;
                        let distance = from_roads([x, y], square(tile), site.roads);
                        assert!(distance > 1.9, "{tile} {name} {distance}");
                    }
                }
            }
        }
    }

    #[test]
    fn constrained_shores_keep_the_temple_and_clear_the_wall() {
        let pack = Pack::read(&pack::files("town-classical-city")).unwrap();
        let lots = lots(&pack).unwrap();
        let scale = scale(&lots, 1.5);
        for side in 0..4 {
            let tile = 92 + side;
            for bank in [24., 29., 34.] {
                let dry = |[x, y]: [f32; 2]| bank - [x, y, -x, -y][side];
                for shut in [0, 1, 3, 21, 63] {
                    let mut before = Vec::new();
                    for people in [8, 13] {
                        let site = Site {
                            tile,
                            scale,
                            roads: 9,
                            walls: Some(towns::walls("classical-city")),
                            room: Room {
                                reach: towns::reach(1, people, true),
                                shut,
                                dry: &dry,
                            },
                        };
                        let made = plan(&lots, people as u8, &site);
                        assert!(before.iter().all(|q| made.places.contains(q)));
                        for name in ["town-16", TEMPLE] {
                            assert!(
                                made.places.iter().any(|q| lots[q.lot].model == name),
                                "{name} {side} {bank} {shut}"
                            );
                        }
                        let walls = made.walls.as_ref().unwrap();
                        let furniture = furnish(&made, people as u8, &site);
                        let houses = made.places.iter().map(|q| (roof(&lots[q.lot].model, q), q));
                        for (name, q) in houses.chain(furniture.iter().map(|(name, q)| (*name, q)))
                        {
                            for level in &pack.models[name].levels {
                                let mesh = &pack.corners
                                    [level.corners.start as usize..level.corners.end as usize];
                                for v in q.stand(mesh, scale) {
                                    let [x, y, _] = v.position;
                                    let at = [x, y];
                                    assert!(
                                        walls.outside(at) < -walls.scale()
                                            && dry(at) > 0.
                                            && from_roads(at, square(site.tile), site.roads) > 1.9,
                                        "{name} {side} {bank} {shut} {people} {at:?}"
                                    );
                                }
                            }
                        }
                        before = made.places;
                    }
                }
            }
        }
    }

    #[test]
    fn growth_keeps_houses_along_water() {
        let city = load("classical-city");
        for (tile, k, offset) in [
            (40, 7, 34.),
            (105, 7, 34.),
            (0, 0, 24.),
            (92, 5, 30.),
            (98, 8, 40.),
            (224, 10, 24.),
            (5, 3, 30.),
            (77, 11, 34.),
        ] {
            let (s, c) = (k as f32 * PI / 6. + 0.1).sin_cos();
            for water in 0..3 {
                let dry = |[x, y]: [f32; 2]| {
                    let bank = offset - c * x - s * y;
                    let river = bank.abs() - 2.5;
                    match water {
                        0 => bank,
                        1 => river,
                        _ => river.min(26. + s * x - c * y),
                    }
                };
                // Sample the same fifteen points per side as Board::shut.
                let shut = (0..6)
                    .filter(|&e| {
                        (0..15).any(|i| {
                            dry(turned(
                                [28. + 3. * (i % 3) as f32, 7. * (i / 3) as f32 - 14.],
                                e as f32 * FRAC_PI_3,
                            )) < 1.5
                        })
                    })
                    .map(|e| 1 << e)
                    .sum();
                for roads in [0, 1, 9, 63] {
                    for walled in [false, true] {
                        let mut previous = Vec::<Place>::new();
                        let mut hall_site = None;
                        for people in [8, 13, 20] {
                            let lots = &city;
                            let site = Site {
                                tile,
                                roads,
                                scale: scale(lots, 1.5),
                                walls: walled.then(|| towns::walls("classical-city")),
                                room: Room {
                                    reach: towns::reach(1, people, walled),
                                    shut,
                                    dry: &dry,
                                },
                            };
                            let now = plan(lots, people as u8, &site);
                            let hall = now
                                .places
                                .iter()
                                .find(|p| lots[p.lot].model == "town-16")
                                .unwrap_or_else(|| {
                                    panic!("no hall {tile} {water} {roads} {people}")
                                });
                            let now_hall = (hall.at, hall.turn, hall.large, hall.half);
                            assert_eq!(*hall_site.get_or_insert(now_hall), now_hall);
                            for p in previous {
                                assert!(
                                    now.places
                                        .iter()
                                        .any(|q| p.at == q.at && p.large <= q.large && p == *q),
                                    "lost {p:?} at {tile} {water} {roads} {people} {shut}"
                                );
                            }
                            previous = now.places;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn growth_and_roads_keep_the_forum_and_both_landmarks() {
        let bomber = super::super::tests::bomber();
        let city = load("classical-city");
        let named =
            [TEMPLE, THEATRE].map(|name| city.iter().position(|l| l.model == name).unwrap());
        let mut sides = BTreeMap::new();
        for tile in [0, 1, 6, 92, 98, 104, 224, 230, 236, 356, 362, 2050] {
            let mut first = None;
            let mut open_plans = Vec::new();
            for ring in [false, true] {
                for roads in [0, 1, 2, 4, 8, 16, 32, 63] {
                    let mut prev = Vec::<Place>::new();
                    let mut hall_site = None;
                    for people in [8, 13, 20] {
                        let lots = &city;
                        let site = Site {
                            tile,
                            scale: scale(lots, 1.5),
                            roads,
                            walls: ring.then(|| towns::walls("classical-city")),
                            room: Room {
                                reach: towns::reach(1, people, ring),
                                shut: 0,
                                dry: &|_| f32::MAX,
                            },
                        };
                        let now = plan(lots, people as u8, &site);
                        let hall = now
                            .places
                            .iter()
                            .find(|p| lots[p.lot].model == "town-16")
                            .unwrap();
                        let now_hall = (hall.at, hall.turn, hall.large, hall.half);
                        assert_eq!(*hall_site.get_or_insert(now_hall), now_hall);
                        if !ring {
                            open_plans.push(now.places.clone());
                        } else {
                            assert_eq!(open_plans.remove(0), now.places);
                        }
                        for p in prev {
                            assert!(
                                now.places.contains(&p),
                                "lost {p:?} at {tile} {ring} {roads} {people}"
                            );
                        }
                        prev = now.places;
                        let pair = named.map(|lot| {
                            prev.iter()
                                .copied()
                                .find(|p| p.lot == lot)
                                .unwrap_or_else(|| {
                                    panic!("missing {} {tile} {ring} {roads}", lots[lot].model)
                                })
                        });
                        assert_eq!(*first.get_or_insert(pair), pair, "{tile} {ring} {roads}");
                        sides.insert(pair[1].at[0] > 0., tile);
                        check_garrison(tile, pair, lots, bomber);
                    }
                }
            }
        }
        assert_eq!(sides.len(), 2);
    }

    #[test]
    fn closing_a_side_keeps_every_house_that_still_fits() {
        for people in [8, 13, 20] {
            let name = towns::look(1, people);
            let lots = load(name);
            for tile in [0, 5, 50, 107, 2050] {
                for roads in [0, 1, 9, 21, 63] {
                    let site = Site {
                        tile,
                        roads,
                        scale: scale(&lots, 1.5),
                        walls: Some(towns::walls(name)),
                        room: Room {
                            reach: towns::reach(1, people, true),
                            shut: 0,
                            dry: &|_| f32::MAX,
                        },
                    };
                    let before = plan(&lots, people as u8, &site);
                    for side in 0..6 {
                        let shut = Site {
                            room: Room {
                                shut: 1 << side,
                                ..site.room
                            },
                            ..site
                        };
                        let now = plan(&lots, people as u8, &shut);
                        let open = plan(
                            &lots,
                            people as u8,
                            &Site {
                                walls: None,
                                room: Room {
                                    reach: towns::reach(1, people, false),
                                    ..shut.room
                                },
                                ..shut
                            },
                        );
                        assert_eq!(open.places, now.places);
                        let walls = now.walls.unwrap();
                        let landmark =
                            |p: &Place| [TEMPLE, THEATRE].contains(&lots[p.lot].model.as_str());
                        for p in &before.places {
                            if landmark(p) || now.places.contains(p) {
                                continue;
                            }
                            let behind = now.places.iter().any(|q| landmark(q) && p.meets(q, 0.));
                            let outside = p
                                .reach(&lots[p.lot], site.scale)
                                .iter()
                                .any(|&c| !walls.holds(c));
                            assert!(
                                behind || outside,
                                "lost {p:?} at {tile} {roads} {side} {people}"
                            );
                        }
                    }
                }
            }
        }
    }

    fn check_garrison(tile: usize, pair: [Place; 2], lots: &[Lot], bomber: Wings) {
        use crate::board::{AIR_WIDE, ON_FOOT, ON_HORSE, WIDEST};
        for units in 0..=2 {
            for base in [ON_FOOT, ON_HORSE, 18., WIDEST] {
                for air in [false, true] {
                    for gear in [false, true] {
                        let who = Garrison {
                            units,
                            base,
                            air: air.then_some(AIR_WIDE),
                            wings: air.then_some(bomber),
                            gear,
                        };
                        let [temple, theatre] =
                            pair.map(|p| who.takes().iter().any(|t| p.under_piece(t, lots)));
                        assert!(!temple, "{tile} {who:?}");
                        // The southeast corner is the lone siege slot.
                        // The northwest corner yields to an aircraft behind
                        // two units. Wide machines can reach either corner.
                        let split = units == 2 || (units == 1 && air);
                        let exception = (split && base > ON_HORSE)
                            || if pair[1].at[0] > 0. {
                                gear && units < 2 && !air
                            } else {
                                units == 2 && air
                            };
                        assert!(!theatre || exception, "{tile} {who:?} {pair:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn siege_gear_leaves_the_theatre_site_free_again() {
        use crate::board::{ON_FOOT, PAIR};
        let lots = load("classical-city");
        let tile = 0;
        let site = Site {
            tile,
            roads: 0,
            scale: scale(&lots, 1.5),
            walls: None,
            room: Room {
                reach: towns::reach(1, 13, false),
                shut: 0,
                dry: &|_| f32::MAX,
            },
        };
        let made = plan(&lots, 13, &site);
        let theatre = made
            .places
            .iter()
            .find(|p| lots[p.lot].model == THEATRE)
            .unwrap();
        assert!(theatre.at[0] > 0.);
        // The opposite (southwest) site would be under ordinary infantry.
        let at = [-theatre.at[0], theatre.at[1]];
        let sw = Place::new(theatre.lot, at, -theatre.turn, theatre.half);
        assert!(sw.under_piece(&Taken::ground(PAIR.map(|x| -x), ON_FOOT), &lots));
        let visible = |gear| {
            let who = Garrison {
                units: 0,
                base: ON_FOOT,
                air: None,
                wings: None,
                gear,
            };
            made.places
                .iter()
                .filter(|p| !who.takes().iter().any(|t| p.under_piece(t, &lots)))
                .copied()
                .collect::<Vec<_>>()
        };
        let before = visible(false);
        assert!(before.contains(theatre));
        assert!(!visible(true).contains(theatre));
        assert_eq!(before, visible(false));
    }

    #[test]
    fn the_forum_fits_and_the_complete_mesh_is_lighter_at_both_distances() {
        // Near and far triangle counts for these same views before the
        // change. The old hall and trellises are no longer in the pack.
        for (tile, people, ring, before) in [
            (104, 8, false, [14004, 3676]),
            (224, 13, false, [12160, 3912]),
            (230, 8, true, [17498, 3898]),
            (236, 13, true, [14868, 4226]),
            (356, 20, false, [11366, 3704]),
            (362, 20, true, [13732, 3964]),
        ] {
            let name = towns::look(1, people);
            let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
            let lots = lots(&pack).unwrap();
            let site = Site {
                tile,
                scale: scale(&lots, towns::houses(name)),
                roads: u8::from(ring),
                walls: ring.then(|| towns::walls(name)),
                room: Room {
                    reach: towns::reach(1, people, ring),
                    shut: 0,
                    dry: &|_| f32::MAX,
                },
            };
            let made = plan(&lots, people as u8, &site);
            let pieces = furnish(&made, people as u8, &site);
            let has = |model| pieces.iter().any(|&(name, _)| name == model);
            assert!(has("spring"), "no basin at {tile}");
            assert!(has("market"), "stalls at {tile}");
            assert_eq!(has("portico"), people >= 13, "colonnade at {tile}");
            for (i, (_, p)) in pieces.iter().enumerate() {
                assert!(made.places.iter().all(|q| !p.meets(q, 0.)));
                assert!(pieces[..i].iter().all(|(_, q)| !p.meets(q, 0.)));
                assert!(!ring || stretches(square(tile), 0).iter().all(|q| !p.meets(q, 0.)));
            }
            for (level, old) in before.into_iter().enumerate() {
                let tris = |name: &str| {
                    let levels = &pack.models[name].levels;
                    levels[level.min(levels.len() - 1)].indices.len() / 3
                };
                let new = made
                    .places
                    .iter()
                    .map(|p| tris(roof(&lots[p.lot].model, p)))
                    .sum::<usize>()
                    + pieces.iter().map(|(name, _)| tris(name)).sum::<usize>()
                    + if ring {
                        5 * tris("wall") + tris("gate")
                    } else {
                        0
                    };
                eprintln!("tile {tile} level {level} {new} vs {old}");
                assert!(new < old, "tile {tile} level {level} {new} vs {old}");
            }
        }
    }
}
