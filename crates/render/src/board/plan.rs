//! Where each building of a town stands. A town grows along its streets: the great buildings near the square, houses side by
//! side with their doors to a street, and an uneven edge where the last of them give way to the land.
//!
//! A plan follows only from the hex, its size, the roads into it and the water by it, all of which the seat sees. The heart of
//! a town never looks at the roads, and only a house that stands in a new road's way makes room for it.
use super::pack::Pack;
use crate::geom::HEX_W;
use crate::noise::rnd;
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_3, PI, TAU};

/// A building with whatever stands at its walls, or a stand of trees: one model of a town's pack.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Lot {
    pub model: String,
    /// The piece of [`super::towns::pieces`] it was cut from.
    pub part: String,
    /// Half its size along its front, then from front to back. Its front looks south.
    pub half: [f32; 2],
    /// How far from the middle its maker set it: a fountain or a column stood on the square.
    from: f32,
    house: bool,
}

pub fn lots(pack: &Pack) -> Result<Vec<Lot>, String> {
    let lots = pack.manifest.get("lots").cloned().unwrap_or_default();
    let lots: Vec<Lot> = serde_json::from_value(lots).map_err(|e| format!("lots: {e}"))?;
    match lots.iter().find(|l| !pack.models.contains_key(&l.model)) {
        Some(l) => Err(format!("No model for the lot {}", l.model)),
        None => Ok(lots),
    }
}

/// Where one lot stands, counted from the middle of its hex, and how far it turns, clockwise from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub lot: usize,
    pub at: [f32; 2],
    pub turn: f32,
    half: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub places: Vec<Place>,
    /// The streets of beaten earth between the houses.
    lanes: Vec<Vec<[f32; 2]>>,
    /// Inside its Walls the whole ground is trodden, so far from the middle.
    court: f32,
}

/// What a town has to fit.
pub struct Site<'a> {
    pub tile: usize,
    /// How large its models stand.
    pub scale: f32,
    pub roads: u8,
    /// How far from the middle its Walls leave room, if it has them.
    pub court: Option<f32>,
    /// How far a place, counted from the hex's middle, lies from the nearest water.
    pub dry: &'a dyn Fn([f32; 2]) -> f32,
}

/// Half as wide as a road and its verge.
const ROAD: f32 = 3.1;
const LANE: f32 = 1.3;
/// Room between two houses.
const APART: f32 = 0.45;
/// How near to the water a wall may stand.
const BANK: f32 = 1.6;
/// How far from the middle of its sides a hex is left open, so that neighbours keep their own edge.
const EDGE: f32 = 2.4;

fn turned([x, y]: [f32; 2], turn: f32) -> [f32; 2] {
    let (sin, cos) = turn.sin_cos();
    [cos * x - sin * y, sin * x + cos * y]
}

impl Place {
    fn corners(&self, more: f32) -> [[f32; 2]; 4] {
        let [w, d] = self.half.map(|h| h + more);
        [[-w, -d], [w, -d], [w, d], [-w, d]].map(|c| {
            let [x, y] = turned(c, self.turn);
            [self.at[0] + x, self.at[1] + y]
        })
    }

    fn meets(&self, other: &Place, apart: f32) -> bool {
        let [dx, dy] = [other.at[0] - self.at[0], other.at[1] - self.at[1]];
        let reach = |p: &Place| p.half[0].hypot(p.half[1]);
        if dx.hypot(dy) > reach(self) + reach(other) + apart {
            return false;
        }
        // Two rectangles are apart if some side of one of them has the whole of the other beyond it.
        [self, other].iter().all(|p| {
            (0..2).all(|k| {
                let way = turned([[1., 0.], [0., 1.]][k], p.turn);
                let wide = |q: &Place| {
                    let side = |j: usize| {
                        let own = turned([[1., 0.], [0., 1.]][j], q.turn);
                        q.half[j] * (own[0] * way[0] + own[1] * way[1]).abs()
                    };
                    side(0) + side(1)
                };
                (dx * way[0] + dy * way[1]).abs() < wide(self) + wide(other) + apart
            })
        })
    }

    /// How far a place lies from its walls, 0 inside them.
    fn distance(&self, [x, y]: [f32; 2]) -> f32 {
        let [a, b] = turned([x - self.at[0], y - self.at[1]], -self.turn);
        let out = [a.abs() - self.half[0], b.abs() - self.half[1]];
        out[0].max(0.).hypot(out[1].max(0.))
    }
}

fn from_line([x, y]: [f32; 2], [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let [dx, dy] = [bx - ax, by - ay];
    let t = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6);
    let t = t.clamp(0., 1.);
    (x - ax - t * dx).hypot(y - ay - t * dy)
}

fn from_way(at: [f32; 2], way: &[[f32; 2]]) -> f32 {
    let far = way.windows(2).map(|w| from_line(at, w[0], w[1]));
    far.fold(f32::MAX, f32::min)
}

/// Where a road enters the hex.
fn gate(side: usize) -> [f32; 2] {
    let (sin, cos) = (side as f32 * FRAC_PI_3).sin_cos();
    [0.5 * HEX_W * cos, 0.5 * HEX_W * sin]
}

/// Where a town has its square: a little way off the middle of its hex, so that no road runs through it like a ruled line.
pub fn square(tile: usize) -> [f32; 2] {
    let dice = |salt| rnd(tile as i64, 0, salt) as f32;
    let (a, far) = (dice(938) * TAU, 3.5 + 3. * dice(939));
    // In steps, so that ground.wgsl can read the same place from a byte.
    [a.cos(), a.sin()].map(|v| (v * far).round())
}

/// That place as ground.wgsl's `square` reads it.
pub fn square_byte(tile: usize) -> u16 {
    let [x, y] = square(tile).map(|v| (v + 8.) as u16);
    x | y << 4
}

/// How far from the middle a town's road leaves the straight way in. Every ring's gates stand farther out.
const ELBOW: f32 = 14.;

/// The way of a town's road, from the middle of side `e` straight in through the gate, then to the square (`from_road` in
/// ground.wgsl).
pub fn road(square: [f32; 2], e: usize) -> [[f32; 2]; 3] {
    let gate = gate(e);
    [gate, gate.map(|v| v * ELBOW / (0.5 * HEX_W)), square]
}

/// How far a place lies from a town's roads.
pub fn from_roads(at: [f32; 2], square: [f32; 2], roads: u8) -> f32 {
    let own = (0..6).filter(|e| roads >> e & 1 == 1);
    own.map(|e| from_way(at, &road(square, e)))
        .fold(f32::MAX, f32::min)
}

/// How far inside its hex a place lies.
fn inside([x, y]: [f32; 2]) -> f32 {
    0.5 * HEX_W - x.abs().max(0.5 * x.abs() + 0.866 * y.abs())
}

struct Mason<'a> {
    site: &'a Site<'a>,
    square: [f32; 2],
    /// Every road that may come in, by its side.
    ways: [[Place; 2]; 6],
    /// The roads to keep clear of.
    roads: u8,
    places: Vec<Place>,
    /// Where houses stood before the roads came. As long as there is room elsewhere nobody builds there, so that one house
    /// that moves doesn't draw others after it.
    left: Vec<Place>,
}

impl Mason<'_> {
    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 940 + salt) as f32
    }

    /// Whether a lot can stand here: on dry ground, inside the hex or the Walls, and clear of its neighbours and the roads.
    fn fits(&self, p: &Place, apart: f32) -> bool {
        // What is cheap to ask, and says no most often, comes first.
        let site = self.site;
        let mut near = self.places.iter().chain(&self.left);
        !near.any(|o| o.meets(p, apart))
            && self.in_road(p).next().is_none()
            && p.corners(0.).iter().chain([&p.at]).all(|&c| {
                let room = match site.court {
                    Some(court) => court - c[0].hypot(c[1]),
                    None => inside(c) - EDGE,
                };
                room > 0. && (site.dry)(c) > BANK
            })
    }

    /// The roads a lot stands in.
    fn in_road(&self, p: &Place) -> impl Iterator<Item = usize> {
        self.across(p, self.roads)
    }

    fn across(&self, p: &Place, roads: u8) -> impl Iterator<Item = usize> {
        (0..6).filter(move |&e| roads >> e & 1 == 1 && self.ways[e].iter().any(|w| w.meets(p, 0.)))
    }
}

/// The two stretches of a road, each as a long thin house.
fn stretches(square: [f32; 2], e: usize) -> [Place; 2] {
    let way = road(square, e);
    [0, 1].map(|k| {
        let ([ax, ay], [bx, by]) = (way[k], way[k + 1]);
        Place {
            lot: 0,
            at: [0.5 * (ax + bx), 0.5 * (ay + by)],
            turn: (ay - by).atan2(ax - bx),
            half: [0.5 * (ax - bx).hypot(ay - by) + ROAD, ROAD],
        }
    })
}

/// A street from one side of the town to the other, or out of it, as short straight steps.
fn lane(from: f32, to: f32, long: f32, bend: f32) -> Vec<[f32; 2]> {
    let end = |a: f32| [long * a.cos(), long * a.sin()];
    let (a, b) = (end(from), end(to));
    let (sin, cos) = (0.5 * (from + to)).sin_cos();
    (0..=24)
        .map(|k| {
            let t = k as f32 / 24.;
            let sway = bend * (t * TAU).sin();
            let pull = 2. * t * (1. - t);
            [0, 1].map(|i| {
                (1. - t) * (1. - t) * a[i]
                    + t * t * b[i]
                    + pull * bend * [cos, sin][i]
                    + sway * [-sin, cos][i]
            })
        })
        .collect()
}

/// Set out the lots of a town. `large` lists them from the largest down.
pub fn plan(lots: &[Lot], chosen: &[usize], site: &Site) -> Plan {
    let middle = square(site.tile);
    let mut town = Mason {
        site,
        square: middle,
        ways: std::array::from_fn(|e| stretches(middle, e)),
        roads: 0,
        places: Vec::new(),
        left: Vec::new(),
    };
    let half = |lot: usize| lots[lot].half.map(|h| h * site.scale);
    let area = |lot: usize| 4. * half(lot)[0] * half(lot)[1];
    let built: f32 = chosen
        .iter()
        .filter(|&&l| lots[l].house)
        .map(|&l| area(l))
        .sum();
    // Its main street runs from about one side of the hex to about another, never straight back. A lesser one leaves it.
    let first = town.dice(0, 0) * TAU;
    let across = PI + 0.9 * (town.dice(1, 0) - 0.5);
    let long = (1.15 * built.sqrt()).clamp(9., 27.);
    let bend = 5. * (town.dice(2, 0) - 0.5);
    let main = lane(first, first + across, long, bend);
    let aside = first + across * (0.35 + 0.3 * town.dice(3, 0));
    let side = lane(aside, aside + PI, 0.8 * long, 0.);
    let side = side[..=12].to_vec();
    let [sx, sy] = town.square;
    let lanes = [main, side].map(|way| way.iter().map(|[x, y]| [x + sx, y + sy]).collect());
    let lanes: Vec<Vec<[f32; 2]>> = lanes.into();

    let mut order: Vec<usize> = chosen.to_vec();
    order.sort_by(|&a, &b| {
        let rank = |l: usize| (lots[l].house, area(l));
        let ((ha, aa), (hb, ab)) = (rank(a), rank(b));
        hb.cmp(&ha).then(ab.total_cmp(&aa)).then(a.cmp(&b))
    });
    // What stood on the square stays there.
    let on_square = |l: usize| !lots[l].house && lots[l].from < 3.5 && area(l) < 14.;
    let square = order.iter().copied().find(|&l| on_square(l));
    if let Some(lot) = square {
        let centre = Place {
            lot,
            at: town.square,
            turn: 0.,
            half: half(lot),
        };
        if town.fits(&centre, 0.) {
            town.places.push(centre);
        }
    }
    let houses: Vec<usize> = order.iter().copied().filter(|&l| lots[l].house).collect();
    let trees: Vec<usize> = (order.iter().copied())
        .filter(|&l| !lots[l].house && Some(l) != square)
        .collect();

    // The outline: longer along the main street, and uneven.
    let [phase, second] = [4, 5].map(|s| town.dice(s, 0) * TAU);
    let far = |[x, y]: [f32; 2]| {
        let [x, y] = [x - sx, y - sy];
        let [along, off] = turned([x, y], -first);
        let a = y.atan2(x);
        let uneven = 1. + 0.16 * (2. * a + phase).sin() + 0.13 * (3. * a + second).sin();
        (0.72 * along).hypot(1.2 * off) * uneven
    };
    let great = &houses[..houses.len().min(3)];
    let in_the_way = |town: &Mason, p: &Place| match great.contains(&p.lot) {
        true => 9. * town.across(p, 63).count() as f32,
        false => 0.,
    };
    // First by its lanes alone, as if no road came, so that a new road moves only what stands in it.
    let mut waiting = Vec::new();
    for &lot in &houses {
        let [w, d] = half(lot);
        let mut best: Option<(f32, Place)> = None;
        for (l, way) in lanes.iter().enumerate() {
            for (k, step) in way.windows(2).enumerate() {
                let turn = (step[1][1] - step[0][1]).atan2(step[1][0] - step[0][0]);
                for (side, row) in [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)] {
                    let n = 1000 * lot + 200 * l + 6 * k + 2 * row + side;
                    // A house whose front looks south, along +y, stands north of its street.
                    let turn = turn + side as f32 * PI + 0.16 * (town.dice(6, n) - 0.5);
                    let back = LANE + d + 0.7 * town.dice(7, n) + row as f32 * (2. * d + 1.6);
                    let [x, y] = turned([w * (town.dice(8, n) - 0.5), -back], turn);
                    let at = [step[0][0] + x, step[0][1] + y];
                    let place = Place {
                        lot,
                        at,
                        turn,
                        half: [w, d],
                    };
                    let cost = far(at) + 2.2 * town.dice(9, n);
                    let better = best.is_none_or(|(least, _)| cost < least);
                    let open = |p: &Place| {
                        let mut around = p.corners(0.).into_iter().chain([p.at]);
                        around.all(|c| lanes.iter().all(|way| from_way(c, way) > LANE))
                    };
                    if better && town.fits(&place, APART) && open(&place) {
                        // The greatest stand where no road can come, if there is such a place.
                        let cost = cost + in_the_way(&town, &place);
                        if best.is_some_and(|(least, _)| least <= cost) {
                            continue;
                        }
                        best = Some((cost, place));
                    }
                }
            }
        }
        match best {
            Some((_, place)) => town.places.push(place),
            None => waiting.push(lot),
        }
    }
    for lot in waiting {
        let place = beside(&town, lot, half(lot), &[], [0.; 2], &[]);
        town.places.extend(place);
    }
    let first = town.places.clone();
    // Whoever stands in a road makes room for it, and goes to the nearest place beside it.
    town.roads = site.roads;
    let mut move_out: Vec<(Place, Vec<usize>)> = Vec::new();
    for p in &first {
        let mut sides: Vec<usize> = town.in_road(p).collect();
        // With two, always the same one, whatever others come.
        sides.sort_by(|&a, &b| {
            let like = |e| town.dice(10, 8 * p.lot + e);
            like(a).total_cmp(&like(b))
        });
        if !sides.is_empty() && Some(p.lot) != square {
            move_out.push((*p, sides));
        }
    }
    town.left = move_out.iter().map(|m| m.0).collect();
    town.places.retain(|p| !town.left.contains(p));
    // From the largest down. A temple or a cathedral has no gap to go to, so small houses make room for the greatest three.
    let mut line: std::collections::VecDeque<_> = move_out.into();
    while let Some((was, sides)) = line.pop_front() {
        let find =
            |town: &Mason, small: &[Place]| beside(town, was.lot, was.half, &sides, was.at, small);
        let mut place = find(&town, &[]);
        if place.is_none() {
            let left = std::mem::take(&mut town.left);
            place = find(&town, &[]);
            if place.is_none() && great.contains(&was.lot) {
                let (large, small): (Vec<_>, Vec<_>) = (town.places.iter().copied())
                    .partition(|p| Some(p.lot) == square || great.contains(&p.lot));
                town.places = large;
                place = find(&town, &small);
                let stays = |p: &Place| !place.is_some_and(|own| own.meets(p, APART));
                let (stay, go): (Vec<_>, Vec<_>) = small.into_iter().partition(stays);
                town.places.extend(stay);
                line.extend(go.into_iter().map(|p| (p, sides.clone())));
            }
            town.left = left;
        }
        town.places.extend(place);
    }
    town.left.clear();
    // Trees stand behind the houses and in the gaps.
    for &lot in &trees {
        let own = half(lot);
        let reach = own[0].hypot(own[1]);
        let spot = (0..70).find_map(|k| {
            let n = 100 * lot + k;
            let house = first.get((town.dice(11, n) * first.len() as f32) as usize)?;
            let a = town.dice(12, n) * TAU;
            let out = house.half[0].max(house.half[1]) + reach + 3.5 * town.dice(13, n);
            let place = Place {
                lot,
                at: [house.at[0] + out * a.cos(), house.at[1] + out * a.sin()],
                turn: town.dice(14, n) * TAU,
                half: own,
            };
            let open = lanes
                .iter()
                .all(|w| from_way(place.at, w) > LANE + 0.6 * reach);
            (open && town.fits(&place, 0.1)).then_some(place)
        });
        town.places.extend(spot);
    }
    Plan {
        places: town.places,
        lanes,
        court: site.court.unwrap_or(0.),
    }
}

/// The free place nearest to where a house stood, beside the first of these roads that has one. Failing that, any gap.
/// Of the `small` houses it may drive out, it drives out few.
fn beside(
    town: &Mason,
    lot: usize,
    half: [f32; 2],
    sides: &[usize],
    was: [f32; 2],
    small: &[Place],
) -> Option<Place> {
    let cost = |[x, y]: [f32; 2], n: usize| (x - was[0]).hypot(y - was[1]) + 1.5 * town.dice(15, n);
    let free = |n: usize, at: [f32; 2], turn: f32| {
        let place = Place {
            lot,
            at,
            turn,
            half,
        };
        town.fits(&place, APART).then(|| {
            let out = small.iter().filter(|o| o.meets(&place, APART)).count();
            (cost(at, n) + 8. * out as f32, place)
        })
    };
    let least = |a: &(f32, Place), b: &(f32, Place)| a.0.total_cmp(&b.0);
    let along = |e: usize| {
        let ways = road(town.square, e);
        let stretch = move |k: usize| {
            let ([ax, ay], [bx, by]) = (ways[k + 1], ways[k]);
            ([ax, ay], (by - ay).atan2(bx - ax), (bx - ax).hypot(by - ay))
        };
        (0..2 * 4 * 24).filter_map(move |k| {
            let ([x, y], way, long) = stretch(1 - k % 2);
            let (hand, row, step) = (k / 2 % 2, k / 4 % 2, k / 8);
            let n = 10_000 * lot + 200 * e + k;
            let turn = way + hand as f32 * PI + 0.12 * (town.dice(16, n) - 0.5);
            let back =
                ROAD + 0.1 + half[1] + 0.6 * town.dice(17, n) + row as f32 * (2. * half[1] + 1.6);
            let out = long * (step as f32 + town.dice(18, n)) / 24.;
            let (sin, cos) = way.sin_cos();
            let [a, b] = turned([0., -back], turn);
            free(n, [x + out * cos + a, y + out * sin + b], turn)
        })
    };
    let anywhere = || {
        (0..400).filter_map(|k| {
            let n = 10_000 * lot + 5000 + k;
            let (a, r) = (town.dice(19, n) * TAU, 28. * town.dice(20, n).sqrt());
            // A long house may only fit with its side to a road.
            let turn = match sides {
                [e, ..] if k % 2 == 0 => (*e as f32 + 1.5 * (k / 2 % 4) as f32) * TAU / 6.,
                _ => town.dice(21, n) * TAU,
            };
            free(n, [r * a.cos(), r * a.sin()], turn)
        })
    };
    let found = sides.iter().find_map(|&e| along(e).min_by(least));
    found.or_else(|| anywhere().min_by(least)).map(|f| f.1)
}

impl Plan {
    /// How far a place, counted from the hex's middle, lies from the town's trodden ground, 0 or less on it.
    pub fn distance(&self, at: [f32; 2]) -> f32 {
        let houses = self.places.iter().map(|p| p.distance(at) - 1.2);
        let lanes = self.lanes.iter().map(|way| {
            // A lane is lost in the grass a little past the last house.
            let on = self.places.iter().any(|p| p.distance(at) < 5.);
            if on {
                from_way(at, way) - LANE
            } else {
                f32::MAX
            }
        });
        let court = if self.court > 0. {
            at[0].hypot(at[1]) - self.court
        } else {
            f32::MAX
        };
        houses.chain(lanes).fold(court, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{pack, towns};

    const LOOKS: [(&str, usize, u32); 12] = [
        ("ancient-hamlet", 0, 1),
        ("ancient-town", 0, 4),
        ("classical-city", 1, 13),
        ("medieval-town", 2, 4),
        ("medieval-metropolis", 2, 13),
        ("renaissance-town", 3, 1),
        ("renaissance-city", 3, 8),
        ("machine-town", 4, 4),
        ("machine-city", 5, 13),
        ("modern-town", 6, 1),
        ("modern-city", 6, 13),
        ("contemporary-city", 8, 13),
    ];

    fn town(look: &str) -> Vec<Lot> {
        lots(&Pack::read(&pack::files(&towns::pack(look))).unwrap()).unwrap()
    }

    fn of(lots: &[Lot], (_, age, people): (&str, usize, u32), site: &Site) -> Plan {
        plan(lots, &towns::chosen(lots, age, people), site)
    }

    fn site<'a>(tile: usize, people: u32, roads: u8, dry: &'a dyn Fn([f32; 2]) -> f32) -> Site<'a> {
        Site {
            tile,
            scale: towns::scale(people),
            roads,
            court: None,
            dry,
        }
    }

    #[test]
    fn no_house_stands_in_another_or_in_a_road_or_the_water() {
        let river = |[_, y]: [f32; 2]| 24. - y;
        for look in LOOKS {
            let lots = town(look.0);
            for (tile, roads) in [(3, 0), (40, 0b1), (77, 0b1001), (512, 0b10110), (9, 63)] {
                let site = site(tile, look.2, roads, &river);
                let plan = of(&lots, look, &site);
                let houses = |p: &&Place| lots[p.lot].house;
                let chosen = towns::chosen(&lots, look.1, look.2);
                let all = chosen.iter().filter(|&&l| lots[l].house).count();
                let stand = plan.places.iter().filter(houses).count();
                assert!(
                    stand * 10 >= all * 8,
                    "{look:?} {roads:b}: {stand} of {all}"
                );
                for (n, p) in plan.places.iter().enumerate() {
                    let others = &plan.places[..n];
                    assert!(!others.iter().any(|o| o.meets(p, 0.)), "{look:?} {tile}");
                    for c in p.corners(0.) {
                        assert!(inside(c) > EDGE - 0.01 && river(c) > BANK);
                        if n > 0 && lots[p.lot].house {
                            assert!(
                                from_roads(c, square(tile), roads) > ROAD - 0.01,
                                "{look:?} {roads:b}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_town_keeps_most_of_its_houses_when_a_road_comes() {
        let mut share = [vec![], vec![]];
        let dry = |_: [f32; 2]| f32::MAX;
        for look in LOOKS {
            let lots = town(look.0);
            for (tile, walled) in (0..24).flat_map(|t| [(t, false), (t, true)]) {
                let court = walled.then_some(19.2 * towns::scale(look.2));
                let at = |roads| Site {
                    court,
                    ..site(tile, look.2, roads, &dry)
                };
                for (one, two) in [(0, 1), (1, 0b11), (1, 0b1001), (0b1001, 0b1011)] {
                    let [a, b] = [one, two].map(|roads| of(&lots, look, &at(roads)));
                    let houses = a.places.iter().filter(|p| lots[p.lot].house);
                    let all = houses.clone().count() as f32;
                    let moved = houses.filter(|p| !b.places.contains(p)).count() as f32;
                    // Close within a ring little room is left.
                    let most = if walled { 0.85 } else { 0.65 };
                    assert!(
                        moved <= most * all,
                        "{look:?} {tile} {walled} {two:b}: {moved} of {all}"
                    );
                    share[usize::from(walled)].push(moved / all);
                }
            }
        }
        for (own, most) in share.iter().zip([0.3, 0.35]) {
            let mean = own.iter().sum::<f32>() / own.len() as f32;
            assert!(mean < most, "{mean}");
        }
    }

    #[test]
    fn two_towns_of_one_age_differ_and_neither_is_round() {
        let dry = |_: [f32; 2]| f32::MAX;
        let look = LOOKS[2];
        let lots = town(look.0);
        let plans: Vec<_> = (0..20)
            .map(|tile| of(&lots, look, &site(tile, look.2, 0b1001, &dry)))
            .collect();
        let mut round = 0.;
        for (n, plan) in plans.iter().enumerate() {
            assert!(plans[..n].iter().all(|p| p != plan));
            // How far the outermost corner lies in each of twelve directions.
            let mut reach = [0f32; 12];
            let houses = plan.places.iter().filter(|p| lots[p.lot].house);
            for [x, y] in houses.flat_map(|p| p.corners(0.)) {
                let k = ((y.atan2(x) / TAU + 1.) * 12.) as usize % 12;
                reach[k] = reach[k].max(x.hypot(y));
            }
            let most = reach.iter().copied().fold(0., f32::max);
            let least = reach.iter().copied().fold(f32::MAX, f32::min);
            round += least / most;
        }
        assert!(round < 0.85 * plans.len() as f32, "{round}");
    }

    #[test]
    fn walls_keep_their_town_inside() {
        let dry = |_: [f32; 2]| f32::MAX;
        for look in LOOKS {
            let lots = town(look.0);
            let court = 19. * towns::scale(look.2);
            let site = Site {
                court: Some(court),
                ..site(5, look.2, 0b10010, &dry)
            };
            let plan = of(&lots, look, &site);
            let size = |l: usize| lots[l].half[0] * lots[l].half[1];
            let houses = towns::chosen(&lots, look.1, look.2).into_iter();
            let greatest = houses
                .filter(|&l| lots[l].house)
                .max_by(|&a, &b| size(a).total_cmp(&size(b)));
            // Only the hamlet's own farm is too long for its ring.
            let stands = plan.places.iter().any(|p| Some(p.lot) == greatest);
            assert!(stands || look.0 == "ancient-hamlet", "{look:?}");
            let all = plan.places.iter().flat_map(|p| p.corners(0.));
            assert!(all.into_iter().all(|[x, y]| x.hypot(y) <= court));
            assert!(plan.distance([0.; 2]) <= 0. && plan.distance([court + 4., 0.]) > 2.);
        }
    }
}
