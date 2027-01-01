//! Medieval settlements share one pack. Lay out the streets once for the largest
//! footprint, then admit a house only where every later stage also has room.
use super::*;

fn offset([x, y]: [f32; 2], angle: f32, along: f32, across: f32) -> [f32; 2] {
    let [u, v] = turned([along, across], angle);
    [x + u, y + v]
}

const HAMLET: usize = 10;
const HOMES: [usize; 4] = [HAMLET, 36, 86, 143];

pub fn plan(lots: &[Lot], here: &Site, tier: usize) -> Plan {
    let tier = tier.min(3);
    use crate::board::towns;
    // Lay out the open town first. The shore is permanent. A road, neighbour or
    // wall can only exclude places, never change the order they were built in.
    let sites: [Site; 4] = towns::SIZES.map(|people| Site {
        roads: 0,
        walls: None,
        room: Room {
            reach: towns::reach(towns::MEDIEVAL, people, false),
            shut: 0,
            ..here.room
        },
        ..*here
    });
    let site = &sites[3];
    let stages = sites.each_ref().map(|s| Mason::new(lots, s));
    let mut town = Mason::new(lots, site);
    let church = lots.iter().position(|l| l.model == "town-27").unwrap();
    let chapel = |at, turn, large| {
        let half = lots[church].half.map(|v| v * site.scale * large);
        let mut p = Place::new(church, at, turn, half);
        p.large = large;
        p
    };
    let courtyard = town.dice(740, 0);
    let ring = |i, shut| {
        // Ten cottages rarely reach the minimum gate clearance. Vary the
        // hamlet's starting radius so tightening does not always put its
        // towers in the same six places. Leave the outer works room at 13.
        let margin = match i {
            0 => 0.75 * courtyard,
            3 => 1.5,
            _ => 0.,
        };
        let reach = towns::reach(towns::MEDIEVAL, towns::SIZES[i], true) - margin;
        let dry = |at| (here.room.dry)(at) - 0.6;
        Walls::widest(
            towns::walls("medieval-metropolis"),
            &Room {
                reach,
                shut,
                dry: &dry,
            },
        )
    };
    let rings = [0, 1, 2, 3].map(|i| ring(i, 0));
    let inside = |w: &Walls, p: &Place| {
        p.reach(&lots[p.lot], here.scale * p.large)
            .into_iter()
            .all(|c| w.holds(c))
    };
    // A tower stands in one of the gaps between possible roads. Try the
    // north first, then the opposite bank, then the other four corners.
    let corners = [0, 3, 5, 1, 4, 2].map(|i| i as f32 * FRAC_PI_3);
    let dry_plot = |p: &Place| p.corners(0.).into_iter().all(|c| (here.room.dry)(c) > BANK);
    let small = corners
        .into_iter()
        .flat_map(|turn| [16., 16.8, 15.2].map(|r| chapel(turned([0., -r], turn), turn, 0.42)))
        .find(|p| town.across(p) == 0 && dry_plot(p) && rings.iter().all(|w| inside(w, p)))
        .unwrap_or_else(|| chapel([0., -16.], 0., 0.42));
    let angle = small.turn + 0.3 * (town.dice(102, 1) - 0.5);
    let square = offset(small.at, angle, 0., 6.5);
    town.places.push(small);
    // Keep alternative church greens clear from the first terrace onward.
    // The rear site clears paired units. A neighbour can close it from behind.
    let rear = chapel([-2.7, -26.4], 0.77, 0.60);
    let mut greens = vec![small];
    let churches: Vec<_> =
        std::iter::once(rear)
            .chain(corners.into_iter().flat_map(|turn| {
                [21., 19., 23.].map(|r| chapel(turned([0., -r], turn), turn, 0.60))
            }))
            .filter(|p| {
                if town.across(p) != 0
                    || !dry_plot(p)
                    || !rings[2..].iter().all(|w| inside(w, p))
                    || greens.iter().any(|q| q.meets(p, 0.1))
                {
                    return false;
                }
                greens.push(*p);
                true
            })
            .take(3)
            .collect();
    let homes: Vec<_> = lots
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            l.model.starts_with("town-") && l.house && l.half[0] > 1.35 && l.half[0] < 2.1
        })
        .map(|(i, _)| i)
        .collect();
    let low: Vec<_> = homes
        .iter()
        .copied()
        .filter(|&k| lots[k].high * site.scale < LOW)
        .collect();
    let mut lanes = Vec::new();
    let mut streets = Vec::new();
    let mut rows = Vec::new();
    let mut line = |start: [f32; 2], end: [f32; 2], width: f32, sides: &[f32]| {
        let [x, y] = [end[0] - start[0], end[1] - start[1]];
        let a = y.atan2(x);
        let len = x.hypot(y);
        streets.push(Place::new(
            0,
            offset(start, a, len * 0.5, 0.),
            a,
            [len * 0.5, width],
        ));
        lanes.push(vec![start, end]);
        for &s in sides {
            rows.push((start, a, len, s, width + 0.14));
        }
    };
    let both = &[1., -1.];
    let bend = (0.19 + 0.14 * town.dice(111, 4)) * if town.dice(111, 5) > 0.5 { 1. } else { -1. };
    let main = (town.square[1] - square[1]).atan2(town.square[0] - square[0]);
    let arms = [(main, 43.), (angle + 0.19, 30.), (angle + PI - 0.14, 30.)];
    for (dir, len) in arms {
        let mid = offset(square, dir, len * 0.48, 0.);
        let mut end = offset(mid, dir + bend, len * 0.52, 0.);
        while site.room.open(end) < 2. {
            end = offset(end, dir + bend, -1., 0.);
            if (end[0] - mid[0]).hypot(end[1] - mid[1]) < 1. {
                break;
            }
        }
        line(square, mid, 1.67, both);
        line(mid, end, 1.67, both);
    }
    // A curved cross street between the two side lanes.
    {
        let radius = 16.;
        let mut prev = offset(square, angle + 0.19, radius, 0.);
        for step in 1..=4 {
            let dir = angle + 0.19 + (PI - 0.33) * step as f32 / 4.;
            let next = offset(square, dir, radius, 0.);
            line(prev, next, 1.56, &[-1.]);
            prev = next;
        }
    }
    // Short closes across the ends of the long streets.
    for j in 0..5 {
        let dir = main + (j as f32 - 2.) * 0.52;
        let a = dir + PI * 0.5;
        let depth = 28. + town.dice(455, j) * 3.;
        rows.insert(
            j,
            (
                offset(offset(square, dir, depth, 0.), a, -7., 0.),
                a,
                14.,
                -1.,
                1.75,
            ),
        );
    }
    let primary = rows.clone();
    for &(start, a, len, s, _) in &primary {
        let gap = 11.6;
        let b = a + (0.39 + 0.29 * town.dice(111, rows.len())) * s;
        let side = offset(start, a, -2., s * gap);
        for sign in [-s, s] {
            rows.push((side, b, len + 4., sign, 1.68));
        }
    }
    let mut occupied = streets;
    let plaza = Place::new(0, square, angle, [3.4, 2.8]);
    occupied.push(plaza);
    occupied.extend(churches.iter().copied());
    let target = 215;
    // The first cottages face one another along the lanes closest to the chapel.
    hamlet(&mut town, &stages, &low, &mut lanes, &greens, &rings);
    let starters = town.places.len().saturating_sub(1);
    let mut runs = Vec::new();
    for (i, &(start, a, len, s, gap)) in rows.iter().enumerate() {
        let mut cursor = 0.;
        let mut row = Vec::new();
        for j in 0..6 {
            let k = i * 7 + j;
            let pool = if offset(start, a, cursor + 2., s * (gap + 1.5))
                .iter()
                .map(|v| v * v)
                .sum::<f32>()
                < 16. * 16.
            {
                &low
            } else {
                &homes
            };
            let mut lot = *pick(pool, town.dice(185, k));
            if let Some(prev) = row.last() {
                let prev: &Place = prev;
                for n in 0..4 {
                    if (lots[lot].high - lots[prev.lot].high).abs() > 0.22 {
                        break;
                    }
                    lot = *pick(pool, town.dice(187, k * 4 + n));
                }
            }
            let half = lots[lot].half.map(|v| v * site.scale);
            let u = cursor + half[0];
            if u > len + 0.7 {
                break;
            }
            let at = offset(
                start,
                a,
                u,
                s * (gap + half[1] + 0.36 * town.dice(338, k) - 0.09),
            );
            let p = Place::new(lot, at, a + if s > 0. { PI } else { 0. }, half);
            cursor += 2. * half[0] + 0.04 + town.dice(116, k) * 0.22;
            if town.room(&p) && !occupied.iter().any(|o| o.meets(&p, 0.)) {
                row.push(p);
            } else if !row.is_empty() {
                runs.push((i, std::mem::take(&mut row)));
            }
        }
        if !row.is_empty() {
            runs.push((i, row));
        }
    }
    let first = primary.len();
    runs.sort_by_key(|(i, r)| (r.len() < 3, *i >= first, 6 - r.len()));
    for (i, row) in runs {
        let (_, a, _, s, gap) = rows[i];
        let mut group = vec![];
        for p in row {
            if town.clear(&p, 0.18) && !occupied.iter().any(|o| o.meets(&p, 0.)) {
                group.push(p);
            } else if !group.is_empty() {
                break;
            }
        }
        if group.len() < 2 || town.places.len() >= target {
            continue;
        }
        let front = |p: &Place| offset(p.at, a, 0., -s * (gap + p.half[1]));
        let lo = front(group.first().unwrap());
        let hi = front(group.last().unwrap());
        if i >= first || gap == 1.75 {
            let len = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
            let path = Place::new(0, offset(lo, a, len / 2., 0.), a, [len / 2., 1.45]);
            if !town.clear(&path, 0.) {
                continue;
            }
            occupied.push(path);
            let mut best = 10.;
            let mut link = None;
            for end in [lo, hi] {
                for way in &lanes {
                    let [x, y] = way[0];
                    let [u, v] = way[1];
                    let (dx, dy) = (u - x, v - y);
                    let t = (((end[0] - x) * dx + (end[1] - y) * dy)
                        / (dx * dx + dy * dy).max(0.01))
                    .clamp(0., 1.);
                    let near = [x + t * dx, y + t * dy];
                    let dist = (near[0] - end[0]).hypot(near[1] - end[1]);
                    if dist < best {
                        best = dist;
                        link = Some(vec![end, near]);
                    }
                }
            }
            if let Some(link) = link {
                lanes.push(link);
            }
            lanes.push(vec![lo, hi]);
        }
        town.places
            .extend(group.into_iter().take(target - town.places.len()));
    }
    // Continue a terrace round a slight bend before adding isolated cottages.
    let original = town.places.len();
    for i in 1..original {
        if town.places.len() >= target {
            break;
        }
        let last = town.places[i];
        for side in [-1., 1.] {
            let lot = *pick(&homes, town.dice(568, i));
            let half = lots[lot].half.map(|v| v * site.scale);
            let a = last.turn + side * 0.21;
            let at = offset(
                last.at,
                last.turn,
                side * (half[0] + last.half[0] + 0.46),
                0.24,
            );
            let p = Place::new(lot, at, a, half);
            if town.room(&p) && town.clear(&p, 0.04) && !occupied.iter().any(|o| o.meets(&p, 0.)) {
                town.places.push(p);
                break;
            }
        }
    }
    // Fill the narrow gaps along the bank with the smaller cottages.
    let narrow: Vec<_> = low
        .iter()
        .copied()
        .filter(|&k| lots[k].half[0] <= 1.53)
        .collect();
    let mut outliers = 0;
    for k in 0..6800 {
        if town.places.len() >= target {
            break;
        }
        let a = town.dice(211, k) * TAU;
        let r = 37. * town.dice(212, k).sqrt();
        let at = turned([r, 0.], a);
        let infill = k >= 4000;
        let lot = *pick(
            if infill {
                &narrow
            } else if r < 15. {
                &low
            } else {
                &homes
            },
            town.dice(213, k),
        );
        let p = Place::new(
            lot,
            at,
            a + PI * 0.5,
            lots[lot].half.map(|v| v * site.scale),
        );
        if town.room(&p)
            && town.clear(&p, if infill { 0.02 } else { 0.19 })
            && !occupied.iter().any(|o| o.meets(&p, 0.))
        {
            if town.clear(&p, 1.35) {
                if outliers >= 3 || k < 1700 {
                    continue;
                }
                outliers += 1;
            }
            town.places.push(p);
        }
    }
    let mut limits = [0; 4];
    let mut places = Vec::new();
    let mut pool = std::mem::take(&mut town.places);
    if pool.first().is_some_and(|p| p.lot == church) {
        places.push(pool.remove(0));
    }
    for i in 0..4 {
        // Prefer terraces that will still fit behind the ring. Leave the last
        // houses at the edge where they can follow an open street out of town.
        if i > 0 {
            pool.sort_by_key(|p| (!inside(&rings[i], p), i == 1 && town.across(p) != 0));
        }
        let can = |p: &Place| stages[i..].iter().all(|stage| stage.room(p));
        let mut count = places.len();
        // Only a short fringe of a street should extend beyond the buildable
        // centre. On a bank the centre has less ground, so the fringe does too.
        let mut fringe = places.iter().filter(|p| !inside(&rings[i], p)).count();
        let pool_neighbours = if i == 3 { pool.clone() } else { vec![] };
        pool.retain(|p| {
            if count > HOMES[i]
                || (i == 0 && count > starters && !places.iter().skip(1).any(|h| h.meets(p, 1.3)))
                || !can(p)
                || (i == 3
                    && places
                        .iter()
                        .chain(&pool_neighbours)
                        .all(|other| other.at == p.at || !p.meets(other, 1.9)))
            {
                return true;
            }
            if !inside(&rings[i], p) {
                if fringe >= count / 8 {
                    return true;
                }
                fringe += 1;
            }
            count += 1;
            places.push(*p);
            false
        });
        limits[i] = places.len();
    }
    let mut yards = Vec::new();
    let mut spares = Vec::new();
    for p in pool {
        if p.at[0].hypot(p.at[1]) < 37. {
            spares.push(p);
        }
    }
    for (k, h) in places.iter().enumerate().skip(1) {
        if yards.len() >= 10 {
            break;
        }
        if h.at[0].hypot(h.at[1]) < 12. {
            continue;
        }
        let model = *pick(
            &["town-07", "town-09", "town-21", "town-28"],
            town.dice(560, k),
        );
        let lot = lots.iter().position(|l| l.model == model).unwrap();
        let half = lots[lot].half.map(|v| v * site.scale);
        let at = offset(h.at, h.turn, 0., -h.half[1] - half[1] - 0.36);
        let p = Place::new(lot, at, h.turn, half);
        if town.room(&p)
            && !places
                .iter()
                .chain(&yards)
                .chain(&spares)
                .any(|o| o.meets(&p, 0.12))
            && !occupied.iter().any(|o| o.meets(&p, 0.))
        {
            yards.push(p);
        }
    }
    let gardens = yards.len();
    let kind = (here.tile + here.tile / 6) % 3;
    let mut prop = |name: &str, along: f32, across: f32, rotation: f32| {
        let lot = lots.iter().position(|l| l.model == name).unwrap();
        let at = offset(square, angle, along, across);
        let p = Place::new(
            lot,
            at,
            angle + rotation,
            lots[lot].half.map(|v| v * site.scale),
        );
        if town.room(&p)
            && !places
                .iter()
                .chain(&yards)
                .chain(&spares)
                .any(|o| o.meets(&p, 0.05))
        {
            yards.push(p);
        }
    };
    if tier > 0 {
        match kind {
            0 => {
                prop("well", 0., 0., 0.);
                for side in [-1., 1.] {
                    prop("stall", side * 1.55, -2.55, 0.);
                }
            }
            2 => {
                for side in [-1., 1.] {
                    prop("yard-wall", side * 5.0, -5.3, PI * 0.5);
                }
            }
            _ => {}
        }
    }
    let gardens_shown = [0, 3, 7, 10][tier].min(gardens);
    yards.drain(gardens_shown..gardens);
    // A wall first takes in all the houses it can. Only houses it displaces
    // get a spare plot. Roads and neighbours can then only remove buildings.
    places.truncate(limits[tier]);
    if here.walls.is_some() {
        let mut extra = Vec::new();
        for i in 0..=tier {
            let lost = places[..limits[i]]
                .iter()
                .filter(|p| !inside(&rings[i], p))
                .count();
            // A spare already in use stays in use when the next ring expands.
            spares.retain(|p| {
                if extra.len() >= lost || !rings[i..].iter().all(|w| inside(w, p)) {
                    return true;
                }
                extra.push(*p);
                false
            });
        }
        places.extend(extra);
    }
    places.extend(yards);
    // If a river or closed side pulls a later wall in, do not build a
    // house there only to demolish it during growth.
    let bounds: Vec<_> = (0..4).map(|i| ring(i, here.room.shut)).collect();
    let allowed = |p: &Place, from: usize| {
        p.corners(0.).into_iter().all(|c| here.room.open(c) > EDGE)
            && (here.walls.is_none() || bounds[from..].iter().all(|w| inside(w, p)))
    };
    if tier >= 2
        && let Some(&p) = churches.iter().find(|p| allowed(p, 2))
    {
        places.insert(0, p);
    }
    // Fit the ring to every building that can stand on this land, including
    // gardens and the church. A later road opens a gate without moving a tower.
    places.retain(|p| allowed(p, tier));
    let walls = here.walls.map(|_| {
        let widest = bounds[tier].clone();
        let corners: Vec<_> = places
            .iter()
            .flat_map(|p| p.reach(&lots[p.lot], here.scale * p.large))
            .collect();
        widest.round(&corners, &here.room)
    });
    places.retain(|p| town.across(p) & here.roads == 0);
    let mut paths = vec![vec![square, town.square]];
    for lane in lanes {
        let [x, y] = lane[0];
        let [dx, dy] = [lane[1][0] - x, lane[1][1] - y];
        let len = dx.hypot(dy);
        if len < 0.2 {
            continue;
        }
        let a = dy.atan2(dx);
        let mut lo = len;
        let mut hi = 0f32;
        for p in &places {
            if !lots[p.lot].house || p.lot == church || (p.turn - a).sin().abs() > 0.34 {
                continue;
            }
            let [u, v] = turned([p.at[0] - x, p.at[1] - y], -a);
            if u < -0.5
                || u > len + 0.5
                || v * (p.turn - a).cos() >= 0.
                || v.abs() > p.half[1] + 2.5
            {
                continue;
            }
            lo = lo.min((u - p.half[0]).max(0.));
            hi = hi.max((u + p.half[0]).min(len));
        }
        if hi > lo + 0.5 {
            paths.push(vec![offset([x, y], a, lo, 0.), offset([x, y], a, hi, 0.)]);
        }
    }
    // Join each side lane to the nearest street already linked to the square.
    // Split the growing network from the lanes still to be joined.
    let mut unlinked = paths.split_off(1);
    while !unlinked.is_empty() {
        let mut nearest = (f32::MAX, 0, [0.; 2], [0.; 2]);
        for (i, path) in unlinked.iter().enumerate() {
            for &[x, y] in path {
                for lane in &paths {
                    let [u, v] = lane[0];
                    let (dx, dy) = (lane[1][0] - u, lane[1][1] - v);
                    let t = (((x - u) * dx + (y - v) * dy) / (dx * dx + dy * dy).max(0.01))
                        .clamp(0., 1.);
                    let near = [u + t * dx, v + t * dy];
                    let dist = (near[0] - x).hypot(near[1] - y);
                    if dist < nearest.0 {
                        nearest = (dist, i, [x, y], near);
                    }
                }
            }
        }
        let (dist, i, start, end) = nearest;
        if dist > 0.1 {
            paths.push(vec![start, end]);
        }
        paths.push(unlinked.swap_remove(i));
    }
    // A pair of narrow paths fade out behind the last cottages.
    if here.walls.is_none() && tier > 0 {
        for sign in [-1., 1.] {
            let outer = places
                .iter()
                .filter(|p| lots[p.lot].house && p.at[0] * sign > 0.)
                .max_by(|a, b| (sign * a.at[0]).total_cmp(&(sign * b.at[0])));
            if let Some(p) = outer {
                let end = offset(p.at, 0., sign * 5., 2.);
                if here.room.open(end) > 0. {
                    paths.push(vec![p.at, end, end]);
                }
            }
        }
    }
    paths.insert(
        0,
        vec![square, offset(square, angle, [3.2, 1.9, 3.8][kind], 0.)],
    );
    Plan {
        places,
        lanes: paths,
        walls,
        parade: false,
        early: false,
        village: None,
        worn: Default::default(),
    }
}

pub fn ground(plan: &Plan, at: [f32; 2], hamlet: bool) -> [f32; 4] {
    let square = plan.lanes[0][0];
    let end = plan.lanes[0][1];
    let plaza = (at[0] - square[0]).hypot(at[1] - square[1])
        - (end[0] - square[0]).hypot(end[1] - square[1]);
    let lane = plan
        .lanes
        .iter()
        .skip(1)
        .map(|way| {
            if way.len() == 3 {
                let end = (at[0] - way[1][0]).hypot(at[1] - way[1][1]);
                from_way(at, &way[..2]) - 0.64 + 3.6 * smooth(4., 0., end)
            } else {
                from_way(at, way) - 1.7
            }
        })
        .fold(plaza, f32::min);
    let wall = plan
        .walls
        .as_ref()
        .map_or(f32::MAX, |w| w.outside(at).abs());
    let apron = if hamlet { 3.1 } else { 0.75 };
    let far = (plan.houses(at) - apron).min(wall - 1.4).min(lane - 2.);
    let path = smooth(1.2, -0.3, lane);
    [
        far,
        if hamlet {
            90. - 45. * path
        } else {
            123. - 76. * path
        },
        wall * 25.,
        255. * path,
    ]
}

fn hamlet(
    town: &mut Mason,
    stages: &[Mason; 4],
    low: &[usize],
    lanes: &mut Vec<Vec<[f32; 2]>>,
    greens: &[Place],
    rings: &[Walls; 4],
) {
    let site = town.site;
    let lots = town.lots;
    let mut best = Vec::new();
    let small: Vec<_> = low
        .iter()
        .copied()
        .filter(|&lot| lots[lot].half[0] <= 1.53)
        .collect();
    let cottages: Vec<_> = (0..HAMLET)
        .map(|k| *pick(&small, town.dice(721, k)))
        .collect();
    // First keep four houses between the spokes even if all six roads
    // arrive. Rotate the first street from tile to tile.
    let axis = site.tile % 3;
    let fits = |p: &Place| {
        stages.iter().all(|t| t.room(p))
            && rings.iter().all(|w| {
                p.reach(&lots[p.lot], site.scale)
                    .into_iter()
                    .all(|c| w.holds(c))
            })
            && !greens.iter().any(|q| q.meets(p, 0.2))
    };
    for e in [0, 3, 1, 4, 2, 5] {
        let a = ((e + axis) % 6) as f32 * FRAC_PI_3;
        let lot = cottages[best.len()];
        let half = lots[lot].half.map(|v| v * site.scale);
        for r in [12., 14., 16., 17.] {
            let at = turned([0., -r], a);
            let p = Place::new(lot, at, a, half);
            if town.across(&p) == 0 && fits(&p) {
                best.push(p);
                break;
            }
        }
        if best.len() >= 4 {
            break;
        }
    }
    for e in [axis, 0, 1, 2] {
        if best.len() == HAMLET {
            break;
        }
        for dir in [e, e + 3] {
            let [_, knee, centre] = road(town.square, dir);
            lanes.push(vec![centre, knee]);
        }
        for depth in [2., 6., 10., 14., 18.] {
            for dir in [e, e + 3] {
                let [gate, knee, centre] = road(town.square, dir);
                let a = (knee[1] - centre[1]).atan2(knee[0] - centre[0]);
                let b = gate[1].atan2(gate[0]);
                let length = (knee[1] - centre[1]).hypot(knee[0] - centre[0]);
                let (start, turn, u) = if depth < length {
                    (centre, a, depth)
                } else {
                    (knee, b, depth - length)
                };
                for side in [-1., 1.] {
                    if best.len() == HAMLET {
                        break;
                    }
                    let lot = cottages[best.len()];
                    let half = lots[lot].half.map(|v| v * site.scale);
                    for gap in [0.2, 0.8, 1.5, 2.4] {
                        let at = offset(start, turn, u, side * (ROAD + half[1] + gap));
                        let p = Place::new(lot, at, turn + if side > 0. { PI } else { 0. }, half);
                        if fits(&p)
                            && town.across(&p) & 9 == 0
                            && !best.iter().any(|q: &Place| q.meets(&p, 0.06))
                        {
                            best.push(p);
                            break;
                        }
                    }
                }
            }
        }
    }

    town.places.extend(best);
}

#[test]
fn medieval_growth_preserves_houses_and_both_sides_of_the_road() {
    use crate::board::{pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    for (tile, roads, walled) in [
        (116, 0, false),
        (122, 1, false),
        (92, 9, false),
        (284, 9, true),
        (302, 9, true),
        (458, 9, false),
        (356, 0, true),
        (362, 9, true),
    ] {
        let mut previous = Vec::new();
        for (tier, people) in towns::SIZES.into_iter().enumerate() {
            let site = Site {
                tile,
                roads,
                walls: walled.then(|| towns::walls(name)),
                scale: scale(&lots, towns::houses(name)),
                room: Room {
                    reach: towns::reach(towns::MEDIEVAL, people, walled),
                    shut: 0,
                    dry: &|_| f32::MAX,
                },
            };
            let layout = plan(&lots, &site, tier);
            let houses: Vec<_> = layout
                .places
                .iter()
                .copied()
                .filter(|p| lots[p.lot].house)
                .collect();
            assert!(
                houses.len() > previous.len() && previous.iter().all(|p| houses.contains(p)),
                "{tile} {tier}"
            );
            if tier >= 2 {
                let church = &houses[0];
                assert_eq!(lots[church.lot].model, "town-27");
                assert!(church.large >= 1.3 * houses[1].large);
                assert!(!church.under_piece(&Taken::ground([0.; 2], crate::board::ON_FOOT), &lots));
            }
            let mason = Mason::new(&lots, &site);
            for (i, p) in layout.places.iter().enumerate() {
                assert_eq!(mason.across(p) & roads, 0);
                assert!(
                    layout.places[..i].iter().all(|q| !p.meets(q, 0.)),
                    "{tile} {tier} {i}"
                );
            }
            if tier == 0 {
                assert_eq!(houses.len(), HAMLET + 1, "{tile}");
                if roads == 9 {
                    for side in [-1., 1.] {
                        let count = houses
                            .iter()
                            .skip(1)
                            .filter(|p| side * p.at[1] > 0.)
                            .count();
                        assert!(count >= 2, "{tile} {side} {count}");
                    }
                }
            }
            previous = houses;
        }
    }
}
#[test]
fn roads_walls_and_neighbours_keep_the_places_they_leave_free() {
    use crate::board::{pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    let mut outlines: [Vec<Walls>; 4] = Default::default();
    for tile in [0, 9, 116, 284, 458] {
        let mut previous = [Vec::new(), Vec::new()];
        for (tier, people) in towns::SIZES.into_iter().enumerate() {
            let at = |roads, walled: bool, shut| {
                let site = Site {
                    tile,
                    roads,
                    walls: walled.then(|| towns::walls(name)),
                    scale: scale(&lots, towns::houses(name)),
                    room: Room {
                        reach: towns::reach(towns::MEDIEVAL, people, walled),
                        shut,
                        dry: &|_| f32::MAX,
                    },
                };
                plan(&lots, &site, tier)
            };
            let open = at(0, false, 0);
            let ring = at(0, true, 0);
            let walls = ring.walls.as_ref().unwrap();
            assert!(
                !outlines[tier].contains(walls),
                "same walls on tile {tile} at size {people}"
            );
            outlines[tier].push(walls.clone());
            let kept = |p: &Place| {
                p.reach(&lots[p.lot], scale(&lots, towns::houses(name)) * p.large)
                    .into_iter()
                    .all(|c| walls.holds(c))
            };
            for p in &open.places {
                assert!(
                    !kept(p) || ring.places.contains(p),
                    "{tile} {tier} walls {p:?}"
                );
            }
            for (i, current) in [&open, &ring].into_iter().enumerate() {
                let road = at(9, i == 1, 0);
                let closed = at(0, i == 1, 1);
                for p in &previous[i] {
                    assert!(current.places.contains(p), "{tile} {tier} growth {i} {p:?}");
                }
                for p in &current.places {
                    let crosses = [0, 3]
                        .into_iter()
                        .flat_map(|e| stretches(square(tile), e))
                        .any(|w| w.meets(p, 0.));
                    assert_eq!(
                        road.places.contains(p),
                        !crosses,
                        "{tile} {tier} road {p:?}"
                    );
                }
                assert!(
                    closed.places.iter().all(|p| current.places.contains(p)),
                    "{tile} {tier} neighbour {i}"
                );
                previous[i] = current.places.clone();
            }
        }
    }
}
#[test]
fn the_two_churches_and_every_plot_survive_growth_by_a_closed_side() {
    use crate::board::{pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    let mut lost = Vec::new();
    for (land, dry) in [
        |_: [f32; 2]| f32::MAX,
        |[_, y]: [f32; 2]| 24. + y,
        |[x, _]: [f32; 2]| 24. - x,
    ]
    .into_iter()
    .enumerate()
    {
        for roads in [0, 63] {
            for shut in (0..6).flat_map(|i| [1 << i, (1 << i) | (1 << ((i + 1) % 6))]) {
                let mut previous = Vec::new();
                for (tier, people) in towns::SIZES.into_iter().enumerate() {
                    let site = Site {
                        tile: 0,
                        roads,
                        walls: Some(towns::walls(name)),
                        scale: scale(&lots, towns::houses(name)),
                        room: Room {
                            reach: towns::reach(towns::MEDIEVAL, people, true),
                            shut,
                            dry: &dry,
                        },
                    };
                    let layout = plan(&lots, &site, tier);
                    let churches: Vec<_> = layout
                        .places
                        .iter()
                        .filter(|p| lots[p.lot].model == "town-27")
                        .collect();
                    let houses = layout.places.iter().filter(|p| lots[p.lot].house).count();
                    let gone = previous
                        .iter()
                        .filter(|p| !layout.places.contains(p))
                        .count();
                    if !churches.iter().any(|p| p.large == 0.42)
                        || churches.iter().any(|p| p.large == 0.60) != (tier >= 2)
                        || houses < 5
                        || gone != 0
                    {
                        lost.push((land, roads, shut, tier, churches.len(), houses, gone));
                    }
                    previous = layout.places;
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}
