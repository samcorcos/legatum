//! Medieval settlements share one pack. Lay out the streets once for the largest
//! footprint, then admit a house only where every later stage also has room.
use super::*;

fn offset([x, y]: [f32; 2], angle: f32, along: f32, across: f32) -> [f32; 2] {
    let [u, v] = turned([along, across], angle);
    [x + u, y + v]
}

const HAMLET: usize = 15;
const HOMES: [usize; 4] = [HAMLET, 36, 86, 143];
const WALLED_HOMES: [usize; 4] = [36, 76, 114, 156];

const GRID_DIM: usize = 16;
const GRID_SPAN: f32 = 56.;
const GRID_CELL: f32 = (2. * GRID_SPAN) / GRID_DIM as f32;

/// Fixed-size spatial bucket grid over `[-56, 56]^2` for O(1) plot overlap and
/// nearest-neighbour queries during Medieval infill and yard placement.
struct Grid {
    cells: Vec<Vec<usize>>,
}

impl Grid {
    fn new() -> Self {
        Self {
            cells: vec![Vec::new(); GRID_DIM * GRID_DIM],
        }
    }

    fn bounds([x, y]: [f32; 2], radius: f32) -> (usize, usize, usize, usize) {
        let to = |v: f32| {
            (((v + GRID_SPAN) / GRID_CELL).floor() as isize).clamp(0, GRID_DIM as isize - 1)
                as usize
        };
        (
            to(x - radius),
            to(x + radius),
            to(y - radius),
            to(y + radius),
        )
    }

    fn insert(&mut self, idx: usize, p: &Place) {
        let (x0, x1, y0, y1) = Self::bounds(p.at, p.half[0] + p.half[1]);
        for cy in y0..=y1 {
            let row = cy * GRID_DIM;
            for cx in x0..=x1 {
                self.cells[row + cx].push(idx);
            }
        }
    }

    fn clear(&self, places: &[Place], p: &Place, apart: f32) -> bool {
        let (x0, x1, y0, y1) = Self::bounds(p.at, p.half[0] + p.half[1] + apart);
        for cy in y0..=y1 {
            let row = cy * GRID_DIM;
            for cx in x0..=x1 {
                for &idx in &self.cells[row + cx] {
                    if places[idx].meets(p, apart) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn nearest_turn(
        &self,
        places: &[Place],
        at: [f32; 2],
        max_dist: f32,
        skip_first: usize,
    ) -> Option<f32> {
        let (x0, x1, y0, y1) = Self::bounds(at, max_dist);
        let mut best_d2 = max_dist * max_dist;
        let mut best_turn = None;
        for cy in y0..=y1 {
            let row = cy * GRID_DIM;
            for cx in x0..=x1 {
                for &idx in &self.cells[row + cx] {
                    if idx < skip_first {
                        continue;
                    }
                    let q = &places[idx];
                    let d2 = (q.at[0] - at[0]).powi(2) + (q.at[1] - at[1]).powi(2);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_turn = Some(q.turn);
                    }
                }
            }
        }
        best_turn
    }
}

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
    let rear = chapel([-5., -26.], 1.4, 0.60);
    let courtyard = town.dice(740, 0);
    let ring = |i, shut| {
        // The cottages rarely reach the minimum gate clearance. Vary the
        // hamlet's starting radius so tightening does not always put its
        // towers in the same six places. Leave the outer works room at 13.
        let margin = match i {
            0 => 0.75 * courtyard,
            3 => 1.5,
            _ => 0.,
        };
        let reach = towns::reach(towns::MEDIEVAL, towns::SIZES[i], true) - margin;
        let dry = |at| (here.room.dry)(at) - 0.6;
        let room = Room {
            reach,
            shut,
            dry: &dry,
        };
        let scale = towns::walls("medieval-metropolis");
        // The bank already gives the ring an uneven outline. Keep the
        // full depth on the opposite side for the second church green.
        let widest = Walls::widest(scale, &room);
        if widest.towers().iter().any(|&p| dry(p) < 5.) {
            return widest;
        }
        let wall = Walls::mark_out(here.tile, scale, &room);
        // Keep the rear church green clear for the garrison on an open plain.
        let narrow =
            i == 3 && wall.towers().iter().map(|[x, y]| x.hypot(*y)).sum::<f32>() < 6. * 42.6;
        if narrow
            || (i >= 2
                && shut & 0b110000 == 0
                && rear
                    .reach(&lots[church], here.scale * rear.large)
                    .iter()
                    .any(|&p| !wall.holds(p)))
        {
            widest
        } else {
            wall
        }
    };
    let rings = [0, 1, 2, 3].map(|i| ring(i, 0));
    let ring_lines: [crate::board::walls::Lines; 4] = rings.each_ref().map(Walls::lines);
    let inside = |w: &crate::board::walls::Lines, p: &Place| {
        p.reach(&lots[p.lot], here.scale * p.large)
            .into_iter()
            .all(|c| w.hold(c))
    };
    let bounds: Vec<_> = (0..4).map(|i| ring(i, here.room.shut)).collect();
    let bound_lines: Vec<crate::board::walls::Lines> = bounds.iter().map(Walls::lines).collect();
    let allowed_at = |p: &Place, from: usize| {
        let room = Room {
            reach: towns::reach(towns::MEDIEVAL, towns::SIZES[from], here.walls.is_some()),
            ..here.room
        };
        p.corners(0.).into_iter().all(|c| room.open(c) > EDGE)
            && (here.walls.is_none()
                || (bound_lines[from..]
                    .iter()
                    .chain(&ring_lines[from..])
                    .all(|w| inside(w, p))))
    };
    let allowed = |p: &Place, from: usize| {
        p.corners(0.).into_iter().all(|c| here.room.open(c) > EDGE)
            && (here.walls.is_none()
                || (bound_lines[from..]
                    .iter()
                    .chain(&ring_lines[from..])
                    .all(|w| inside(w, p))))
    };
    // A tower stands in one of the gaps between possible roads. Try the
    // north first, then the opposite bank, then the other four corners.
    let corners = [0, 3, 5, 1, 4, 2].map(|i| i as f32 * FRAC_PI_3);
    let dry_plot = |p: &Place| p.corners(0.).into_iter().all(|c| (here.room.dry)(c) > BANK);
    let plots = corners
        .into_iter()
        .flat_map(|turn| [16., 16.8, 15.2].map(|r| chapel(turned([0., -r], turn), turn, 0.42)))
        .filter(|p| town.across(p) == 0 && dry_plot(p) && ring_lines.iter().all(|w| inside(w, p)));
    let fallback_plots = corners
        .into_iter()
        .flat_map(|turn| {
            [16., 16.8, 15.2, 14.0, 12.8].map(|r| chapel(turned([0., -r], turn), turn, 0.42))
        })
        .filter(|p| town.across(p) == 0 && dry_plot(p) && ring_lines.iter().all(|w| inside(w, p)));
    let first = plots
        .clone()
        .next()
        .unwrap_or_else(|| chapel([0., -16.], 0., 0.42));
    // A closed side can pull the wall across the chapel on a narrow coast.
    // Pick the nearest remaining plot without re-laying the rest of the town.
    let small = if allowed_at(&first, 0) {
        first
    } else {
        let distance = |p: &Place| (p.at[0] - first.at[0]).hypot(p.at[1] - first.at[1]);
        plots
            .filter(|p| allowed_at(p, 0))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .or_else(|| {
                fallback_plots
                    .filter(|p| allowed_at(p, 0))
                    .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            })
            .unwrap_or(first)
    };
    let slant = 0.3 * (town.dice(102, 1) - 0.5);
    // Keep the street network anchored on the permanent frontage/market so a
    // closed side shifting the chapel relocates only the chapel and the plots
    // directly under it.
    let frontage = first.turn + slant;
    let market = offset(first.at, frontage, 0., 6.5);
    town.places.push(first);
    // Keep alternative church greens clear from the first terrace onward.
    // The rear site clears paired units. A neighbour can close it from behind.
    let mut greens = vec![first];
    let churches: Vec<_> =
        std::iter::once(rear)
            .chain(corners.into_iter().flat_map(|turn| {
                [23., 21., 19.].map(|r| chapel(turned([0., -r], turn), turn, 0.60))
            }))
            .filter(|p| {
                if town.across(p) != 0
                    || !dry_plot(p)
                    || !ring_lines[2..].iter().all(|w| inside(w, p))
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
    let main = (town.square[1] - market[1]).atan2(town.square[0] - market[0]);
    let arms = [
        (main, 43.),
        (frontage + 0.19, 30.),
        (frontage + PI - 0.14, 30.),
    ];
    for (dir, len) in arms {
        let mid = offset(market, dir, len * 0.48, 0.);
        let mut end = offset(mid, dir + bend, len * 0.52, 0.);
        while site.room.open(end) < 2. {
            end = offset(end, dir + bend, -1., 0.);
            if (end[0] - mid[0]).hypot(end[1] - mid[1]) < 1. {
                break;
            }
        }
        line(market, mid, 1.24, both);
        line(mid, end, 1.24, both);
    }
    // A curved cross street between the two side lanes.
    {
        let radius = 16.;
        let mut prev = offset(market, frontage + 0.19, radius, 0.);
        for step in 1..=4 {
            let dir = frontage + 0.19 + (PI - 0.33) * step as f32 / 4.;
            let next = offset(market, dir, radius, 0.);
            line(prev, next, 1.18, &[-1.]);
            prev = next;
        }
    }
    // Short closes across the ends of the long streets.
    for j in 0..5 {
        let dir = main + (j as f32 - 2.) * 0.52;
        let a = dir + PI * 0.5;
        let depth = 25. + town.dice(455, j) * 3.;
        rows.insert(
            j,
            (
                offset(offset(market, dir, depth, 0.), a, -7., 0.),
                a,
                14.,
                -1.,
                1.35,
            ),
        );
    }
    let primary = rows.clone();
    // Compact joined rows tucked inside the six wedges between road corridors
    // so walled pop 1–7 towns keep coherent blocks on both sides of any road.
    let wedge_start = rows.len();
    for w in 0..6 {
        let bisector = (w as f32 + 0.5) * FRAC_PI_3;
        let twist = (town.dice(610, w) - 0.5) * 0.44;
        let inner_a = bisector + PI * 0.5 + twist;
        let r1 = 12.2 + 2.2 * town.dice(611, w);
        rows.push((
            offset(turned([r1, 0.], bisector), inner_a, -6.4, 0.),
            inner_a,
            12.8,
            -1.,
            1.28,
        ));
        let mid_a = bisector + PI * 0.5 + (town.dice(614, w) - 0.5) * 0.42;
        let r2 = 17.8 + 2.2 * town.dice(615, w);
        rows.push((
            offset(turned([r2, 0.], bisector), mid_a, -7.8, 0.),
            mid_a,
            15.6,
            -1.,
            1.28,
        ));
        let outer_a = bisector + PI * 0.5 + (town.dice(613, w) - 0.5) * 0.44;
        let r3 = 23.0 + 2.4 * town.dice(612, w);
        rows.push((
            offset(turned([r3, 0.], bisector), outer_a, -8.2, 0.),
            outer_a,
            16.4,
            -1.,
            1.28,
        ));
    }
    let wedge_end = rows.len();
    for &(start, a, len, s, _) in &primary {
        let gap = 8.4;
        let b = a + (0.39 + 0.29 * town.dice(111, rows.len())) * s;
        let side = offset(start, a, -2., s * gap);
        for sign in [-s, s] {
            rows.push((side, b, len + 4., sign, 1.32));
        }
    }
    let mut occupied = streets;
    let plaza = Place::new(0, market, frontage, [3.1, 2.5]);
    occupied.push(plaza);
    // Reserve only the primary rear church green up front (keeping the inner
    // pop-4 walled space free of two unused backup greens). When a closed north
    // side selects a fallback church, only the plots directly under that chosen
    // church are cleared at all tiers (preserving monotonic growth).
    let big_church = churches
        .iter()
        .copied()
        .find(|p| allowed_at(p, 2) && !p.meets(&small, 0.05));
    if let Some(&first_church) = churches.first() {
        occupied.push(first_church);
    }
    let hamlet_greens: Vec<Place> = std::iter::once(first)
        .chain(churches.first().copied())
        .collect();
    let target = 365;
    // The first cottages face one another along the lanes closest to the chapel.
    hamlet(
        &mut town,
        &stages,
        &low,
        &mut lanes,
        &hamlet_greens,
        &ring_lines,
    );
    let starters = town.places.len().saturating_sub(1);
    let mut house_grid = Grid::new();
    for (idx, p) in town.places.iter().enumerate() {
        house_grid.insert(idx, p);
    }
    let mut runs = Vec::new();
    for (i, &(start, a, len, s, gap)) in rows.iter().enumerate() {
        let is_wedge = (wedge_start..wedge_end).contains(&i);
        let mut cursor = 0.;
        let mut row = Vec::new();
        for j in 0..5 {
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
            let mut lot = if j == 0 && i % 4 == 0 && !is_wedge {
                lots.iter().position(|l| l.model == "town-36").unwrap()
            } else {
                *pick(pool, town.dice(185, k))
            };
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
            let at = offset(start, a, u, s * (gap + half[1]));
            let p = Place::new(lot, at, a + if s > 0. { PI } else { 0. }, half);
            cursor += 2. * half[0] + 0.02;
            let road_ok = !is_wedge || town.across(&p) == 0;
            if road_ok && town.room(&p) && !occupied.iter().any(|o| o.meets(&p, 0.)) {
                row.push(p);
            } else if !row.is_empty() {
                runs.push((i, std::mem::take(&mut row)));
            }
        }
        if !row.is_empty() {
            runs.push((i, row));
        }
    }
    let first_secondary = primary.len();
    runs.sort_by_key(|(i, r)| {
        let is_wedge = (wedge_start..wedge_end).contains(i);
        (
            r.len() < 2,
            !is_wedge && *i >= first_secondary,
            r.len() < 3,
            6 - r.len(),
        )
    });
    for (i, row) in runs {
        let is_wedge = (wedge_start..wedge_end).contains(&i);
        let (_, a, _, s, gap) = rows[i];
        let mut group = vec![];
        for p in row {
            let apart = if is_wedge { 0.05 } else { 0.08 };
            if house_grid.clear(&town.places, &p, apart)
                && !occupied.iter().any(|o| o.meets(&p, 0.))
            {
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
        if i >= first_secondary || gap == 1.35 {
            let len = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
            let path = Place::new(0, offset(lo, a, len / 2., 0.), a, [len / 2., 1.05]);
            if !is_wedge {
                if !house_grid.clear(&town.places, &path, 0.) {
                    continue;
                }
                occupied.push(path);
            }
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
        for p in group.into_iter().take(target - town.places.len()) {
            let idx = town.places.len();
            town.places.push(p);
            house_grid.insert(idx, &p);
        }
    }
    // Continue a terrace along the lane before adding isolated cottages.
    // Run two road-free inner passes first, then a general pass.
    for pass in 0..3 {
        let original = town.places.len();
        for i in 1..original {
            if town.places.len() >= target {
                break;
            }
            let last = town.places[i];
            for side in [-1., 1.] {
                let pool = if last.at[0].hypot(last.at[1]) < 16. {
                    &low
                } else {
                    &homes
                };
                let lot = *pick(pool, town.dice(568 + pass * 17, i));
                let half = lots[lot].half.map(|v| v * site.scale);
                let a = last.turn;
                let at = offset(
                    last.at,
                    last.turn,
                    side * (half[0] + last.half[0] + 0.03),
                    0.,
                );
                let p = Place::new(lot, at, a, half);
                if (pass >= 2 || (town.across(&p) == 0 && inside(&ring_lines[1], &p)))
                    && town.room(&p)
                    && house_grid.clear(&town.places, &p, 0.02)
                    && !occupied.iter().any(|o| o.meets(&p, 0.))
                {
                    let idx = town.places.len();
                    town.places.push(p);
                    house_grid.insert(idx, &p);
                    break;
                }
            }
        }
    }
    // Fill outer pockets first so open pop-8/13 towns extend naturally along
    // their outer streets, using the spatial grid and early exit once full.
    let narrow: Vec<_> = low
        .iter()
        .copied()
        .filter(|&k| lots[k].half[0] <= 1.53)
        .collect();
    let kind = (here.tile + here.tile / 6) % 3;
    let mut core_block: Vec<Place> = std::iter::once(plaza)
        .chain(churches.first().copied())
        .collect();
    // Reserve potential square prop spots in `core_block` so walled infill
    // and walled yards never displace a square prop that stood unwalled.
    let mut reserve_prop = |name: &str, along: f32, across: f32, rotation: f32| {
        if let Some(lot) = lots.iter().position(|l| l.model == name) {
            let half = lots[lot].half.map(|v| v * site.scale);
            core_block.push(Place::new(
                lot,
                offset(market, frontage, along, across),
                frontage + rotation,
                half,
            ));
        }
    };
    match kind {
        0 => {
            reserve_prop("well", 0., 0., 0.);
            reserve_prop("stall", 1.55, -2.55, 0.);
        }
        2 => {
            for side in [-1., 1.] {
                reserve_prop("yard-wall", side * 5.0, -5.3, PI * 0.5);
            }
        }
        _ => {}
    }
    let mut outer_misses = 0usize;
    for k in 0..5000 {
        if town.places.len() >= 225 || outer_misses >= 900 {
            break;
        }
        let a = town.dice(211, k) * TAU;
        let r = 44. * town.dice(212, k).sqrt();
        let at = turned([r, 0.], a);
        let infill = k >= 2400;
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
        let apart = if infill { 0.02 } else { 0.14 };
        if town.room(&p)
            && house_grid.clear(&town.places, &p, apart)
            && !occupied.iter().any(|o| o.meets(&p, 0.))
            && !house_grid.clear(&town.places, &p, 1.55)
        {
            let idx = town.places.len();
            town.places.push(p);
            house_grid.insert(idx, &p);
            outer_misses = 0;
        } else {
            outer_misses += 1;
        }
    }
    // Shared garden trees placed for both open and walled towns so adding
    // Walls keeps every open garden that fits inside the ring. Keep the
    // shared set compact (8 trees, mostly outside the innermost core) so
    // walled infill still has full interior room for joined house rows.
    let trees = ["village-less-00", "village-less-05", "town-07", "town-09"];
    let tree_lots: [usize; 4] =
        trees.map(|model| lots.iter().position(|l| l.model == model).unwrap());
    let mut yards: Vec<Place> = Vec::new();
    let mut yard_grid = Grid::new();
    let mut tree_misses = 0usize;
    for k in 0..800 {
        if yards.len() >= 8 || tree_misses >= 240 {
            break;
        }
        let lot = *pick(&tree_lots, town.dice(855, k));
        let large = 1.05 + town.dice(858, k) * 0.35;
        let half = lots[lot].half.map(|v| v * site.scale * large);
        let r = 8. + town.dice(853, k).sqrt() * if k % 3 == 0 { 22. } else { 15. };
        let angle = TAU * town.dice(854, k);
        let at = turned([r, 0.], angle);
        if r <= 20. && !ring_lines.iter().all(|w| w.hold(at)) {
            tree_misses += 1;
            continue;
        }
        let mut p = Place::new(lot, at, angle + PI * 0.5, half);
        p.large = large;
        if (k >= 500 || town.across(&p) == 0)
            && (r > 20. || ring_lines.iter().all(|w| inside(w, &p)))
            && town.room(&p)
            && house_grid.clear(&town.places, &p, 0.06)
            && yard_grid.clear(&yards, &p, 0.06)
            && !core_block.iter().any(|o| o.meets(&p, 0.06))
        {
            let idx = yards.len();
            yards.push(p);
            yard_grid.insert(idx, &p);
            tree_misses = 0;
        } else {
            tree_misses += 1;
        }
    }
    // Walled-only interior fill: pack extra compact houses and residual
    // courtyards/gardens/walls inside `rings[0]` and `rings[1]` only when the
    // town actually has Walls, using the spatial grid and per-phase early exits.
    let mut walled_infill: Vec<Place> = Vec::new();
    if here.walls.is_some() {
        let mut infill_grid = Grid::new();
        let mut in0_rf = 0usize;
        let mut in1_rf = 0usize;
        let mut in0_all = 0usize;
        let mut in1_all = 0usize;
        for p in &town.places {
            let rf = town.across(p) == 0;
            if ring_lines[1..].iter().all(|w| inside(w, p)) {
                in1_all += 1;
                if rf {
                    in1_rf += 1;
                }
                if inside(&ring_lines[0], p) {
                    in0_all += 1;
                    if rf {
                        in0_rf += 1;
                    }
                }
            }
        }
        // Two ring passes (pop-1 core, pop-4 interior), each with three
        // independent phases so a saturated road-free wedge never starves
        // unused road corridors:
        //   0: road-free, normal lots + `occupied` blocker
        //   1: road-free, compact narrow lots + `core_block` blocker
        //   2: any direction (fills unused road strips), narrow lots + `core_block`
        for (pass, max_r, cap_rf, cap_all) in [
            (0usize, 22.5f32, WALLED_HOMES[0] + 10, WALLED_HOMES[0] + 30),
            (1, 30.0, WALLED_HOMES[1] + 14, WALLED_HOMES[1] + 54),
        ] {
            for (phase, tries, max_valid_misses, require_rf) in [
                (0usize, 1400usize, 450usize, true),
                (1, 2200, 650, true),
                (2, 2600, 750, false),
            ] {
                let mut valid_misses = 0usize;
                for j in 0..tries {
                    let (filled, cap) = match (pass == 0, require_rf) {
                        (true, true) => (in0_rf, cap_rf),
                        (false, true) => (in1_rf, cap_rf),
                        (true, false) => (in0_all, cap_all),
                        (false, false) => (in1_all, cap_all),
                    };
                    if filled >= cap
                        || town.places.len() + walled_infill.len() >= target
                        || valid_misses >= max_valid_misses
                    {
                        break;
                    }
                    let k = phase * 3000 + j;
                    let a = town.dice(231 + pass as i64 * 11, k) * TAU;
                    let r = max_r * town.dice(232 + pass as i64 * 11, k).sqrt();
                    let at = turned([r, 0.], a);
                    let center_in_ring = if pass == 0 {
                        ring_lines.iter().all(|w| w.hold(at))
                    } else {
                        ring_lines[1..].iter().all(|w| w.hold(at))
                    };
                    if !center_in_ring {
                        continue;
                    }
                    let near_t = house_grid
                        .nearest_turn(&town.places, at, 9.0, 1)
                        .or_else(|| infill_grid.nearest_turn(&walled_infill, at, 9.0, 0));
                    let Some(nearest_turn) = near_t else {
                        continue;
                    };
                    let lot = *pick(
                        if r < 16. {
                            &low
                        } else if phase >= 1 {
                            &narrow
                        } else {
                            &homes
                        },
                        town.dice(233 + pass as i64 * 11, k),
                    );
                    let turn = match k % 4 {
                        0 => nearest_turn,
                        1 => nearest_turn + PI * 0.5,
                        2 => a + PI * 0.5,
                        _ => nearest_turn + PI,
                    };
                    let p = Place::new(lot, at, turn, lots[lot].half.map(|v| v * site.scale));
                    let road_free = town.across(&p) == 0;
                    if require_rf && !road_free {
                        continue;
                    }
                    let in_ring = if pass == 0 {
                        ring_lines.iter().all(|w| inside(w, &p))
                    } else {
                        ring_lines[1..].iter().all(|w| inside(w, &p))
                    };
                    if in_ring
                        && town.room(&p)
                        && house_grid.clear(&town.places, &p, 0.02)
                        && infill_grid.clear(&walled_infill, &p, 0.02)
                        && yard_grid.clear(&yards, &p, 0.04)
                        && (phase != 0 || !occupied.iter().any(|o| o.meets(&p, 0.)))
                        && !core_block.iter().any(|o| o.meets(&p, 0.05))
                        && (!house_grid.clear(&town.places, &p, 3.6)
                            || !infill_grid.clear(&walled_infill, &p, 3.6))
                    {
                        let idx = walled_infill.len();
                        walled_infill.push(p);
                        infill_grid.insert(idx, &p);
                        if pass == 0 {
                            in0_all += 1;
                            in1_all += 1;
                            if road_free {
                                in0_rf += 1;
                                in1_rf += 1;
                            }
                        } else {
                            in1_all += 1;
                            if road_free {
                                in1_rf += 1;
                            }
                            if ring_lines[0].hold(at) && inside(&ring_lines[0], &p) {
                                in0_all += 1;
                                if road_free {
                                    in0_rf += 1;
                                }
                            }
                        }
                        valid_misses = 0;
                    } else {
                        valid_misses += 1;
                    }
                }
            }
        }
        // Residual walled pockets: fenced courtyards, extra green garden trees,
        // and low stone yard walls, split into independent stages so saturated
        // road-free wedges do not starve unused road corridors.
        let courtyard_lots: [usize; 2] =
            ["town-21", "town-28"].map(|model| lots.iter().position(|l| l.model == model).unwrap());
        let court_limit = yards.len() + 24;
        for (stage, k_range, max_misses, require_rf) in [
            (0usize, 0..1200usize, 500usize, true),
            (1, 1200..2400, 500, true),
            (2, 2400..3400, 500, false),
        ] {
            let mut misses = 0usize;
            for k in k_range {
                if yards.len() >= court_limit || misses >= max_misses {
                    break;
                }
                let lot = *pick(&courtyard_lots, town.dice(841, k));
                let half = lots[lot].half.map(|v| v * site.scale);
                let r = if stage == 0 {
                    4.5 + town.dice(842, k).sqrt() * 17.5
                } else {
                    4.5 + town.dice(842, k).sqrt() * 26.5
                };
                let angle = TAU * town.dice(843, k);
                let at = turned([r, 0.], angle);
                let center_ok = if stage == 0 {
                    ring_lines.iter().all(|w| w.hold(at))
                } else {
                    r > 26. || ring_lines[1..].iter().all(|w| w.hold(at))
                };
                if !center_ok {
                    continue;
                }
                let p = Place::new(lot, at, angle + PI * 0.5, half);
                if require_rf && town.across(&p) != 0 {
                    continue;
                }
                let ring_ok = if stage == 0 {
                    ring_lines.iter().all(|w| inside(w, &p))
                } else {
                    r > 26. || ring_lines[1..].iter().all(|w| inside(w, &p))
                };
                if ring_ok
                    && town.room(&p)
                    && house_grid.clear(&town.places, &p, 0.04)
                    && infill_grid.clear(&walled_infill, &p, 0.04)
                    && yard_grid.clear(&yards, &p, 0.04)
                    && !core_block.iter().any(|o| o.meets(&p, 0.05))
                {
                    let idx = yards.len();
                    yards.push(p);
                    yard_grid.insert(idx, &p);
                    misses = 0;
                } else {
                    misses += 1;
                }
            }
        }
        let extra_tree_limit = yards.len() + 36;
        for (stage, k_range, max_misses, require_rf) in [
            (0usize, 0..1000usize, 450usize, true),
            (1, 1000..2200, 450, true),
            (2, 2200..3200, 450, false),
        ] {
            let mut misses = 0usize;
            for k in k_range {
                if yards.len() >= extra_tree_limit || misses >= max_misses {
                    break;
                }
                let lot = *pick(&tree_lots, town.dice(875, k));
                let large = 1.08 + town.dice(878, k) * 0.44;
                let half = lots[lot].half.map(|v| v * site.scale * large);
                let r = town.dice(873, k).sqrt()
                    * if stage == 0 {
                        21.
                    } else if stage == 1 {
                        28.
                    } else if k % 4 == 0 {
                        39.
                    } else {
                        32.
                    };
                let angle = TAU * town.dice(874, k);
                let at = turned([r, 0.], angle);
                let center_ok = if stage == 0 {
                    ring_lines.iter().all(|w| w.hold(at))
                } else {
                    r > 26. || ring_lines[1..].iter().all(|w| w.hold(at))
                };
                if !center_ok {
                    continue;
                }
                let mut p = Place::new(lot, at, angle + PI * 0.5, half);
                p.large = large;
                if require_rf && town.across(&p) != 0 {
                    continue;
                }
                let ring_ok = if stage == 0 {
                    ring_lines.iter().all(|w| inside(w, &p))
                } else {
                    r > 26. || ring_lines[1..].iter().all(|w| inside(w, &p))
                };
                if ring_ok
                    && town.room(&p)
                    && house_grid.clear(&town.places, &p, 0.04)
                    && infill_grid.clear(&walled_infill, &p, 0.04)
                    && yard_grid.clear(&yards, &p, 0.04)
                    && !core_block.iter().any(|o| o.meets(&p, 0.05))
                {
                    let idx = yards.len();
                    yards.push(p);
                    yard_grid.insert(idx, &p);
                    misses = 0;
                } else {
                    misses += 1;
                }
            }
        }
        if let Some(wall_lot) = lots.iter().position(|l| l.model == "yard-wall") {
            let half = lots[wall_lot].half.map(|v| v * site.scale);
            let wall_limit = yards.len() + 8;
            let mut misses = 0usize;
            for k in 0..600 {
                if yards.len() >= wall_limit || misses >= 250 {
                    break;
                }
                let r = 6. + town.dice(861, k).sqrt() * 23.;
                let angle = TAU * town.dice(862, k);
                let at = turned([r, 0.], angle);
                if !ring_lines[1..].iter().all(|w| w.hold(at)) {
                    continue;
                }
                let p = Place::new(wall_lot, at, angle + PI * 0.5, half);
                if town.across(&p) != 0 {
                    continue;
                }
                if ring_lines[1..].iter().all(|w| inside(w, &p))
                    && town.room(&p)
                    && house_grid.clear(&town.places, &p, 0.05)
                    && infill_grid.clear(&walled_infill, &p, 0.05)
                    && yard_grid.clear(&yards, &p, 0.05)
                    && !core_block.iter().any(|o| o.meets(&p, 0.05))
                {
                    let idx = yards.len();
                    yards.push(p);
                    yard_grid.insert(idx, &p);
                    misses = 0;
                } else {
                    misses += 1;
                }
            }
        }
    }
    yards.sort_by_key(|p| (p.at[0].hypot(p.at[1]) * 10.) as usize);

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
            pool.sort_by_key(|p| {
                (
                    !ring_lines[i..].iter().all(|w| inside(w, p)),
                    i == 1 && town.across(p) != 0,
                )
            });
        }
        let can = |p: &Place| stages[i..].iter().all(|stage| stage.room(p));
        let mut count = places.len();
        // Only a short fringe of a street should extend beyond the buildable
        // centre. On a bank the centre has less ground, so the fringe does too.
        let mut fringe = places
            .iter()
            .filter(|p| !ring_lines[i..].iter().all(|w| inside(w, p)))
            .count();

        pool.retain(|p| {
            if count > HOMES[i]
                || (i == 0 && count > starters && !places.iter().skip(1).any(|h| h.meets(p, 1.3)))
                || !can(p)
                || (i == 3 && places.iter().all(|other| !p.meets(other, 2.4)))
            {
                return true;
            }
            if !ring_lines[i..].iter().all(|w| inside(w, p)) {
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

    let mut spares = walled_infill;
    for p in pool {
        if p.at[0].hypot(p.at[1]) < 45. {
            spares.push(p);
        }
    }
    let gardens = yards.len();
    let mut prop = |name: &str, along: f32, across: f32, rotation: f32| {
        let lot = lots.iter().position(|l| l.model == name).unwrap();
        let at = offset(market, frontage, along, across);
        let p = Place::new(
            lot,
            at,
            frontage + rotation,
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
                prop("stall", 1.55, -2.55, 0.);
            }
            2 => {
                for side in [-1., 1.] {
                    prop("yard-wall", side * 5.0, -5.3, PI * 0.5);
                }
            }
            _ => {}
        }
    }
    let yard_reach = if here.walls.is_some() {
        [24., 31., 39., 45.][tier]
    } else {
        [17., 22., 30., 35.][tier]
    };
    let gardens_shown = yards[..gardens].partition_point(|p| p.at[0].hypot(p.at[1]) < yard_reach);
    yards.drain(gardens_shown..gardens);
    // Inside Walls, keep every open house that fits and promote additional
    // later-tier / spare houses inside the wall rings (preferring road-free
    // interior plots) monotonically by tier so small walled towns stay filled
    // without breaking growth or road invariants.
    if here.walls.is_some() {
        let mut all_houses = places;
        all_houses.extend(spares);
        let mut used = vec![false; all_houses.len()];
        let mut selected = Vec::new();
        let mut candidates: Vec<usize> = (limits[0]..all_houses.len()).collect();
        candidates.sort_by_key(|&idx| {
            let p = &all_houses[idx];
            (
                town.across(p) != 0,
                !ring_lines[0..].iter().all(|w| inside(w, p)),
                !ring_lines[1..].iter().all(|w| inside(w, p)),
                (p.at[0].hypot(p.at[1]) * 10.) as usize,
            )
        });
        for i in 0..=tier {
            let start = if i == 0 { 0 } else { limits[i - 1] };
            for idx in start..limits[i] {
                if !used[idx] {
                    used[idx] = true;
                    selected.push(all_houses[idx]);
                }
            }
            let mut inside_count = selected
                .iter()
                .filter(|p| ring_lines[i..].iter().all(|w| inside(w, p)))
                .count();
            for &idx in &candidates {
                if inside_count > WALLED_HOMES[i] {
                    break;
                }
                if used[idx] {
                    continue;
                }
                let p = &all_houses[idx];
                if ring_lines[i..].iter().all(|w| inside(w, p)) {
                    used[idx] = true;
                    selected.push(*p);
                    inside_count += 1;
                }
            }
        }
        places = selected;
    } else {
        places.truncate(limits[tier]);
    }
    places.extend(yards);
    // If a closed side displaced the chapel from `first` to `small`, swap only
    // the chapel and drop only the few plots overlapping `small` instead of
    // re-laying the town.
    if small != first {
        places.retain(|p| *p != first && !p.meets(&small, 0.05));
        places.insert(0, small);
    }
    // If a closed north side moved the large church to a fallback green, keep
    // that green clear at every tier so growth never demolishes an earlier plot.
    if let Some(p) = big_church {
        if churches.first().is_none_or(|&c| c != p) {
            places.retain(|q| !q.meets(&p, 0.05));
        }
        if tier >= 2 {
            places.insert(0, p);
        }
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
    let mut paths = vec![vec![small.at, market], vec![market, town.square]];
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
    let mut unlinked = paths.split_off(2);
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
    paths.insert(
        0,
        vec![market, offset(market, frontage, [3.2, 1.9, 3.8][kind], 0.)],
    );
    Plan {
        places,
        lanes: paths,
        walls,
        parade: false,
        early: false,
        village: None,
        worn: Default::default(),
        planting: Vec::new(),
    }
}

fn hamlet(
    town: &mut Mason,
    stages: &[Mason; 4],
    low: &[usize],
    lanes: &mut Vec<Vec<[f32; 2]>>,
    greens: &[Place],
    rings: &[crate::board::walls::Lines; 4],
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
                    .all(|c| w.hold(c))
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
    // Keep six to nine cottages clear of every road spoke (including narrow
    // coastal banks) so even all six roads plus a shifted chapel leave a core.
    let keep = if (site.room.dry)([0., -18.]) < 8. {
        8
    } else {
        7
    };
    for k in 0..1200 {
        if best.len() >= keep {
            break;
        }
        let lot = cottages[best.len()];
        let half = lots[lot].half.map(|v| v * site.scale);
        let turn = (k % 6) as f32 * FRAC_PI_3;
        let at = turned(
            [
                (town.dice(718, k) - 0.5) * 6.,
                -9.5 - 8. * town.dice(717, k),
            ],
            turn,
        );
        let p = Place::new(lot, at, turn, half);
        if fits(&p) && town.across(&p) == 0 && !best.iter().any(|q| q.meets(&p, 0.04)) {
            best.push(p);
        }
    }
    // Run paired rows down the first street. Build outwards from its
    // middle so both sides are occupied before either reaches the wall.
    let turn = (town.dice(719, 0) - 0.5) * 0.42;
    for side in [-1., 1.] {
        let start = offset([0.; 2], turn, 0., side * 7.6);
        lanes.push(vec![
            offset(start, turn, -12., -side * 3.1),
            offset(start, turn, 12., -side * 3.1),
        ]);
        for sign in [-1., 1.] {
            let mut cursor = 0.;
            for _ in 0..4 {
                if best.len() == HAMLET {
                    break;
                }
                let lot = cottages[best.len()];
                let half = lots[lot].half.map(|v| v * site.scale);
                let at = offset(start, turn, sign * (cursor + half[0]), 0.);
                cursor += 2. * half[0] + 0.03;
                let p = Place::new(lot, at, turn + if side > 0. { PI } else { 0. }, half);
                if fits(&p) && town.across(&p) & 9 == 0 && !best.iter().any(|q| q.meets(&p, 0.01)) {
                    best.push(p);
                }
            }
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

    // Continue an existing row in preference to a detached cottage.
    for i in keep..best.len() {
        let h = best[i];
        'extend: for j in 0..i {
            let prev = best[j];
            if best
                .iter()
                .enumerate()
                .any(|(k, q)| k != i && q.meets(&h, 0.12))
            {
                break;
            }
            for side in [1., -1.] {
                let at = offset(
                    prev.at,
                    prev.turn,
                    side * (prev.half[0] + h.half[0] + 0.035),
                    0.,
                );
                let p = Place::new(h.lot, at, prev.turn, h.half);
                if fits(&p)
                    && town.across(&p) & 9 == 0
                    && !best
                        .iter()
                        .enumerate()
                        .any(|(k, q)| k != i && q.meets(&p, 0.))
                {
                    best[i] = p;
                    break 'extend;
                }
            }
        }
    }
    for k in 0..800 {
        if best.len() == HAMLET {
            break;
        }
        let lot = cottages[best.len()];
        let half = lots[lot].half.map(|v| v * site.scale);
        let turn = town.dice(720, k) * TAU;
        let at = turned([16. * town.dice(723, k).sqrt(), 0.], turn);
        let p = Place::new(lot, at, turn, half);
        if fits(&p) && town.across(&p) & 9 == 0 && !best.iter().any(|q| q.meets(&p, 0.06)) {
            best.push(p);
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
                if walled {
                    assert!(houses.len() > HAMLET, "{tile}");
                } else {
                    assert_eq!(houses.len(), HAMLET + 1, "{tile}");
                }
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
    // Water on one side and a neighbour on another can pull a tower
    // over the chapel even when the shore alone leaves plenty of room.
    for (tile, distance, [dx, dy]) in [
        (0, f32::MAX, [0., 0.]),
        (0, 24., [0., 1.]),
        (0, 24., [-1., 0.]),
        (0, 29., [-1., 0.]),
        (9, 28., [0., 1.]),
        (23, 29., [1., 0.]),
        (23, 30., [1., 0.]),
    ] {
        let dry = |[x, y]: [f32; 2]| distance + dx * x + dy * y;
        for roads in [0, 63] {
            for shut in (0..6).flat_map(|i| [1 << i, (1 << i) | (1 << ((i + 1) % 6))]) {
                let mut previous = Vec::new();
                for (tier, people) in towns::SIZES.into_iter().enumerate() {
                    let site = Site {
                        tile,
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
                        lost.push((
                            tile,
                            distance,
                            roads,
                            shut,
                            tier,
                            churches.len(),
                            houses,
                            gone,
                        ));
                    }
                    previous = layout.places;
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn dry_hamlets_and_the_share_of_houses_kept_inside_walls() {
    use crate::board::{pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    for tile in 0..40 {
        for tier in [0, 2, 3] {
            let count = |walled: bool| {
                let site = Site {
                    tile,
                    roads: 0,
                    walls: walled.then(|| towns::walls(name)),
                    scale: scale(&lots, towns::houses(name)),
                    room: Room {
                        reach: towns::reach(towns::MEDIEVAL, towns::SIZES[tier], walled),
                        shut: 0,
                        dry: &|_| f32::MAX,
                    },
                };
                plan(&lots, &site, tier)
                    .places
                    .iter()
                    .filter(|p| lots[p.lot].house)
                    .count()
            };
            let [open, enclosed] = [false, true].map(count);
            if tier == 0 {
                assert!(
                    (15..=17).contains(&open) && (15..=40).contains(&enclosed),
                    "{tile}: {open}, {enclosed}"
                );
            } else {
                assert!(
                    enclosed * 100 >= open * 85,
                    "{tile} {tier}: {enclosed} of {open}"
                );
            }
        }
    }
}

#[test]
fn walled_pop4_built_share_and_closed_side_stability_and_all_64_shuts() {
    use crate::board::{AIR_WIDE, Garrison, ON_FOOT, ON_HORSE, WIDEST, pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    let wall_area = |w: &Walls| -> f32 {
        let t = w.towers();
        0.5 * (0..6)
            .map(|i| {
                let [ax, ay] = t[i];
                let [bx, by] = t[(i + 1) % 6];
                ax * by - ay * bx
            })
            .sum::<f32>()
            .abs()
    };
    let built_area = |p: &Plan| -> (f32, f32, usize, usize) {
        let mut h_area = 0f32;
        let mut y_area = 0f32;
        let (mut h_cnt, mut y_cnt) = (0usize, 0usize);
        for q in &p.places {
            let a = 4. * q.half[0] * q.half[1];
            if lots[q.lot].house {
                h_area += a;
                h_cnt += 1;
            } else {
                y_area += a;
                y_cnt += 1;
            }
        }
        (h_area, y_area, h_cnt, y_cnt)
    };
    // 1. Measure the 9 real walled pop-4 towns (roads & closed sides matching `usual` + 270)
    // and assert explicit per-town floors (>= 26.0% for every non-camp town, >= 23.0% for
    // camp+through tile 270) plus >= 28.0% mean across all 9.
    let real_cases: [(usize, u8, u8, f32, &str); 9] = [
        (270, 0b100100, 0b010000, 0.23, "camp NW + through"),
        (445, 0b000001, 0b000000, 0.26, "road E"),
        (508, 0b000100, 0b001000, 0.26, "road SW + mtn W"),
        (750, 0b000100, 0b100000, 0.26, "road SW + mtn NE"),
        (762, 0b001000, 0b000001, 0.26, "road W + coast E"),
        (835, 0b100100, 0b000010, 0.26, "through NE-SW + wonder SE"),
        (938, 0b000010, 0b100000, 0.26, "road SE + mtn NE"),
        (969, 0b001000, 0b000000, 0.26, "road W"),
        (976, 0b100000, 0b001000, 0.26, "road NE + mtn W"),
    ];
    let mut share_sum = 0f32;
    let mut min_share = f32::MAX;
    let mut low_towns = Vec::new();
    for (tile, roads, shut, floor, label) in real_cases {
        let dry: Box<dyn Fn([f32; 2]) -> f32> = if tile == 762 {
            Box::new(|[x, _]: [f32; 2]| HEX_W * 0.5 - 2. - x)
        } else {
            Box::new(|_: [f32; 2]| f32::MAX)
        };
        let site = Site {
            tile,
            roads,
            walls: Some(towns::walls(name)),
            scale: scale(&lots, towns::houses(name)),
            room: Room {
                reach: towns::reach(towns::MEDIEVAL, 4, true),
                shut,
                dry: &*dry,
            },
        };
        let p = plan(&lots, &site, 1);
        let w = p.walls.as_ref().unwrap();
        let area = wall_area(w);
        let (ha, ya, hc, yc) = built_area(&p);
        let share = (ha + ya) / area;
        share_sum += share;
        min_share = min_share.min(share);
        let tri0: usize = p
            .places
            .iter()
            .map(|q| pack.models[&lots[q.lot].model].levels[0].indices.len() / 3)
            .sum();
        let tri1: usize = p
            .places
            .iter()
            .map(|q| {
                let lv = &pack.models[&lots[q.lot].model].levels;
                lv[1.min(lv.len() - 1)].indices.len() / 3
            })
            .sum();
        eprintln!(
            "POP4 {tile} ({label}): houses={hc} yards={yc} built={:.1}% (houses {:.1}% + yards {:.1}%) area={area:.0} tri=[{tri0},{tri1}]",
            share * 100.,
            ha / area * 100.,
            ya / area * 100.
        );
        if share < floor {
            low_towns.push(format!(
                "tile {tile} ({label}): {:.1}% < {:.1}%",
                share * 100.,
                floor * 100.
            ));
        }
    }
    let mean_share = share_sum / real_cases.len() as f32;
    eprintln!(
        "POP4 MEAN built={:.1}% MIN={:.1}%",
        mean_share * 100.,
        min_share * 100.
    );
    assert!(
        low_towns.is_empty(),
        "pop-4 walled built share below per-town floor: {}",
        low_towns.join("; ")
    );
    assert!(
        mean_share >= 0.28,
        "mean pop-4 walled built share too low: {:.1}%",
        mean_share * 100.
    );

    // Also report pop 1, 8, 13 walled stats on real tiles.
    for (tier, people) in [(0, 1u32), (2, 8), (3, 13)] {
        let mut s_sum = 0f32;
        let mut max_t0 = 0usize;
        let mut max_t1 = 0usize;
        for (tile, roads, shut, _, _) in real_cases {
            let site = Site {
                tile,
                roads,
                walls: Some(towns::walls(name)),
                scale: scale(&lots, towns::houses(name)),
                room: Room {
                    reach: towns::reach(towns::MEDIEVAL, people, true),
                    shut,
                    dry: &|_| f32::MAX,
                },
            };
            let p = plan(&lots, &site, tier);
            let area = wall_area(p.walls.as_ref().unwrap());
            let (ha, ya, _, _) = built_area(&p);
            s_sum += (ha + ya) / area;
            let tri0: usize = p
                .places
                .iter()
                .map(|q| pack.models[&lots[q.lot].model].levels[0].indices.len() / 3)
                .sum();
            let tri1: usize = p
                .places
                .iter()
                .map(|q| {
                    let lv = &pack.models[&lots[q.lot].model].levels;
                    lv[1.min(lv.len() - 1)].indices.len() / 3
                })
                .sum();
            max_t0 = max_t0.max(tri0);
            max_t1 = max_t1.max(tri1);
        }
        eprintln!(
            "POP{people} WALLED MEAN built={:.1}% max_tri=[{max_t0},{max_t1}]",
            s_sum / real_cases.len() as f32 * 100.
        );
    }

    // 2. Closed-side stability when a narrow coast displaces the chapel:
    // ONLY the chapel/church green and affected edge plots should change (0% needless churn).
    let worst_churn = std::sync::Mutex::new(0f32);
    std::thread::scope(|scope| {
        let lots = &lots;
        let worst_churn = &worst_churn;
        for (ux, uy) in [(-1f32, 0f32), (1., 0.), (0., 1.)] {
            scope.spawn(move || {
                let mut local_worst = 0f32;
                let town_scale = scale(lots, towns::houses(name));
                for d in [24f32, 28., 29., 30., 32.] {
                    let dry = move |[x, y]: [f32; 2]| d + ux * x + uy * y;
                    for tile in [0usize, 4, 9, 23] {
                        let make = |shut, t| {
                            let site = Site {
                                tile,
                                roads: 0,
                                walls: Some(towns::walls(name)),
                                scale: town_scale,
                                room: Room {
                                    reach: towns::reach(towns::MEDIEVAL, towns::SIZES[t], true),
                                    shut,
                                    dry: &dry,
                                },
                            };
                            plan(lots, &site, t)
                        };
                        let bases: [Plan; 4] = std::array::from_fn(|t| make(0, t));
                        for e in 0..6u8 {
                            let nexts: [Plan; 4] = std::array::from_fn(|t| make(1 << e, t));
                            let church_next = nexts[2]
                                .places
                                .iter()
                                .find(|p| lots[p.lot].model == "town-27" && p.large > 0.5)
                                .copied();
                            for tier in 0..4usize {
                                let base_h: Vec<_> = bases[tier]
                                    .places
                                    .iter()
                                    .filter(|p| lots[p.lot].house)
                                    .copied()
                                    .collect();
                                let next = &nexts[tier];
                                let next_room = Room {
                                    reach: towns::reach(towns::MEDIEVAL, towns::SIZES[tier], true),
                                    shut: 1 << e,
                                    dry: &dry,
                                };
                                let chapel_next = next
                                    .places
                                    .iter()
                                    .find(|p| lots[p.lot].model == "town-27" && p.large < 0.5)
                                    .copied();
                                let needless = base_h
                                    .iter()
                                    .filter(|p| {
                                        !next.places.contains(p)
                                            && lots[p.lot].model != "town-27"
                                            && chapel_next.is_none_or(|c| !p.meets(&c, 0.05))
                                            && church_next.is_none_or(|c| !p.meets(&c, 0.05))
                                            && p.corners(0.)
                                                .iter()
                                                .all(|&c| next_room.open(c) > EDGE)
                                            && nexts[tier..].iter().all(|np| {
                                                let w = np.walls.as_ref().unwrap();
                                                p.reach(&lots[p.lot], town_scale * p.large)
                                                    .iter()
                                                    .all(|&c| w.holds(c))
                                            })
                                    })
                                    .count();
                                local_worst =
                                    local_worst.max(needless as f32 / base_h.len().max(1) as f32);
                            }
                        }
                    }
                }
                let mut g = worst_churn.lock().unwrap();
                *g = g.max(local_worst);
            });
        }
    });
    let worst_churn = *worst_churn.lock().unwrap();
    eprintln!(
        "CLOSED-SIDE NEEDLESS CHURN worst={:.1}%",
        worst_churn * 100.
    );
    assert!(
        worst_churn == 0.0,
        "closed side caused needless re-layout churn: {:.1}%",
        worst_churn * 100.
    );

    // 3. ALL 64 closed-side combinations across water distances 24..=34 and roads (none/one/through),
    // partitioned across at most 4 worker threads.
    let distances: [usize; 11] = [24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34];
    std::thread::scope(|scope| {
        let lots = &lots;
        for chunk in distances.chunks(3) {
            scope.spawn(move || {
                for &d in chunk {
                    let dry = move |[x, _]: [f32; 2]| d as f32 - x;
                    for roads in [0u8, 1, 9] {
                        for shut in 0u8..64 {
                            let mut prev = Vec::new();
                            for (tier, people) in towns::SIZES.into_iter().enumerate() {
                                let site = Site {
                                    tile: 9,
                                    roads,
                                    walls: Some(towns::walls(name)),
                                    scale: scale(lots, towns::houses(name)),
                                    room: Room {
                                        reach: towns::reach(towns::MEDIEVAL, people, true),
                                        shut,
                                        dry: &dry,
                                    },
                                };
                                let layout = plan(lots, &site, tier);
                                let w = layout.walls.as_ref().unwrap();
                                assert!(
                                    prev.iter().all(|p| layout.places.contains(p)),
                                    "growth lost plot at d={d} roads={roads} shut={shut:06b} tier={tier}"
                                );
                                for (i, q) in layout.places.iter().enumerate() {
                                    assert!(
                                        layout.places[..i].iter().all(|o| !q.meets(o, 0.)),
                                        "overlap at d={d} roads={roads} shut={shut:06b} tier={tier}"
                                    );
                                    assert!(
                                        q.reach(&lots[q.lot], site.scale * q.large)
                                            .iter()
                                            .all(|&c| w.outside(c) < -w.scale()),
                                        "outside wall at d={d} roads={roads} shut={shut:06b} tier={tier}"
                                    );
                                }
                                prev = layout.places;
                            }
                        }
                    }
                }
            });
        }
    });

    // 4. Unit ring visibility: foot (ON_FOOT), Horseman (ON_HORSE), gun (18.), Tank (WIDEST),
    // tested at two headings (0 and FRAC_PI_3), confirming buildings clear under_piece cleanly,
    // never move when a unit arrives or leaves, and the large church survives garrisons.
    for tile in [0usize, 9, 445, 835] {
        for (tier, people) in [(1usize, 4u32), (2, 8), (3, 13)] {
            let site = Site {
                tile,
                roads: 9,
                walls: Some(towns::walls(name)),
                scale: scale(&lots, towns::houses(name)),
                room: Room {
                    reach: towns::reach(towns::MEDIEVAL, people, true),
                    shut: 0,
                    dry: &|_| f32::MAX,
                },
            };
            let layout = plan(&lots, &site, tier);
            let church_big = layout
                .places
                .iter()
                .find(|p| lots[p.lot].model == "town-27" && p.large > 0.5);
            if tier >= 2 {
                assert!(
                    church_big.is_some(),
                    "missing big church tile={tile} tier={tier}"
                );
            }
            let mut bomber = super::tests::bomber();
            for base in [ON_FOOT, ON_HORSE, 18., WIDEST] {
                for heading in [0.0f32, FRAC_PI_3] {
                    bomber.heading = heading;
                    let who = Garrison {
                        units: 1,
                        base,
                        air: Some(AIR_WIDE),
                        wings: Some(bomber),
                        gear: false,
                    };
                    let takes = who.takes();
                    let visible: Vec<_> = layout
                        .places
                        .iter()
                        .filter(|p| !takes.iter().any(|t| p.under_piece(t, &lots)))
                        .copied()
                        .collect();
                    // No surviving building may intrude into the unit's base ring at either heading.
                    let ground_take = takes
                        .iter()
                        .find(|t| t.wings.is_none())
                        .expect("ground unit take");
                    let ring_pts: Vec<[f32; 2]> = (0..12)
                        .map(|k| {
                            let a = heading + k as f32 * TAU / 12.;
                            [
                                ground_take.at[0] + base * 0.95 * a.cos(),
                                ground_take.at[1] + base * 0.95 * a.sin(),
                            ]
                        })
                        .collect();
                    for p in &visible {
                        for &pt in &ring_pts {
                            assert!(
                                p.distance(pt) > 0.,
                                "building inside ring tile={tile} tier={tier} base={base} h={heading}"
                            );
                        }
                    }
                    // Large church stays visible on open-north tiles for every single-unit garrison.
                    if let Some(c) = church_big {
                        assert!(
                            visible.contains(c),
                            "big church hidden by base={base} tile={tile} tier={tier}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn walls_keep_every_open_market_prop() {
    use crate::board::{pack, towns};
    let name = towns::look(towns::MEDIEVAL, 1);
    let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
    let lots = lots(&pack).unwrap();
    let sc = scale(&lots, towns::houses(name));
    let is_market_prop =
        |lot: usize| matches!(lots[lot].model.as_str(), "well" | "stall" | "yard-wall");
    let mut seen_well = 0usize;
    let mut seen_stall = 0usize;
    let mut seen_yard_wall = 0usize;
    for tile in 0..18usize {
        for (tier, people) in [(1usize, 4u32), (2, 8), (3, 13)] {
            for roads in [0u8, 1, 9, 0b100100] {
                for shut in [0u8, 1, 8, 16, 32, 0b010101] {
                    let open = plan(
                        &lots,
                        &Site {
                            tile,
                            roads,
                            walls: None,
                            scale: sc,
                            room: Room {
                                reach: towns::reach(towns::MEDIEVAL, people, false),
                                shut,
                                dry: &|_| f32::MAX,
                            },
                        },
                        tier,
                    );
                    let walled = plan(
                        &lots,
                        &Site {
                            tile,
                            roads,
                            walls: Some(towns::walls(name)),
                            scale: sc,
                            room: Room {
                                reach: towns::reach(towns::MEDIEVAL, people, true),
                                shut,
                                dry: &|_| f32::MAX,
                            },
                        },
                        tier,
                    );
                    let w = walled.walls.as_ref().unwrap();
                    for p in open.places.iter().filter(|p| is_market_prop(p.lot)) {
                        let fits = p
                            .reach(&lots[p.lot], sc * p.large)
                            .iter()
                            .all(|&c| w.holds(c));
                        if !fits {
                            continue;
                        }
                        match lots[p.lot].model.as_str() {
                            "well" => seen_well += 1,
                            "stall" => seen_stall += 1,
                            "yard-wall" => seen_yard_wall += 1,
                            _ => {}
                        }
                        assert!(
                            walled.places.contains(p),
                            "adding Walls dropped open market prop {} on tile={tile} tier={tier} roads={roads:06b} shut={shut:06b}",
                            lots[p.lot].model
                        );
                    }
                }
            }
        }
    }
    assert!(
        seen_well > 0 && seen_stall > 0 && seen_yard_wall > 0,
        "expected all market prop kinds to be exercised: well={seen_well} stall={seen_stall} yard_wall={seen_yard_wall}"
    );
}
