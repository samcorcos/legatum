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

/// How far a place lies from a town's roads: each runs from its side to the square (`from_road` in ground.wgsl).
pub fn from_roads(at: [f32; 2], square: [f32; 2], roads: u8) -> f32 {
    let own = (0..6).filter(|e| roads >> e & 1 == 1);
    own.map(|e| from_line(at, square, gate(e)))
        .fold(f32::MAX, f32::min)
}

/// How far inside its hex a place lies.
fn inside([x, y]: [f32; 2]) -> f32 {
    0.5 * HEX_W - x.abs().max(0.5 * x.abs() + 0.866 * y.abs())
}

struct Mason<'a> {
    site: &'a Site<'a>,
    square: [f32; 2],
    places: Vec<Place>,
}

impl Mason<'_> {
    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 940 + salt) as f32
    }

    /// Whether a lot can stand here: on dry ground, inside the hex or the Walls, and clear of its neighbours and the roads.
    fn fits(&self, p: &Place, apart: f32, roads: u8) -> bool {
        let site = self.site;
        p.corners(0.).iter().chain([&p.at]).all(|&c| {
            let room = match site.court {
                Some(court) => court - c[0].hypot(c[1]),
                None => inside(c) - EDGE,
            };
            room > 0. && (site.dry)(c) > BANK
        }) && self.off(p, roads)
            && !self.places.iter().any(|o| o.meets(p, apart))
    }

    fn off(&self, p: &Place, roads: u8) -> bool {
        let near = |e: usize| {
            // A road is a long thin house of its own.
            let ([x, y], [sx, sy]) = (gate(e), self.square);
            let road = Place {
                lot: 0,
                at: [0.5 * (x + sx), 0.5 * (y + sy)],
                turn: (y - sy).atan2(x - sx),
                half: [0.5 * (x - sx).hypot(y - sy) + ROAD, ROAD],
            };
            road.meets(p, 0.)
        };
        !(0..6).any(|e| roads >> e & 1 == 1 && near(e))
    }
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
    let mut town = Mason {
        site,
        square: square(site.tile),
        places: Vec::new(),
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
        if town.fits(&centre, 0., 0) {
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
    // The heart of the town, by its lanes alone. The last quarter of the houses go out along the roads, if there are any.
    let heart = match site.roads & 63 {
        0 => houses.len(),
        _ => houses.len() - houses.len() / 4,
    };
    let mut waiting: Vec<(usize, Option<[f32; 2]>)> = Vec::new();
    for &lot in &houses[..heart] {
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
                    if better && open(&place) && town.fits(&place, APART, 0) {
                        best = Some((cost, place));
                    }
                }
            }
        }
        match best {
            Some((_, place)) => town.places.push(place),
            None => waiting.push((lot, None)),
        }
    }
    // Whoever stands in a road makes room for it.
    let (kept, moved): (Vec<_>, Vec<_>) = (town.places.iter().copied())
        .partition(|p| Some(p.lot) == square || town.off(p, site.roads));
    town.places = kept;
    // Each house has a road it likes best, so that a new one draws only a few away from the others.
    let liked = |town: &Mason, lot: usize| {
        let mut sides: Vec<usize> = (0..6).filter(|e| site.roads >> e & 1 == 1).collect();
        sides.sort_by(|&a, &b| {
            let like = |e| town.dice(10, 8 * lot + e);
            like(a).total_cmp(&like(b))
        });
        sides
    };
    // A temple or a cathedral has no gap to go to, so small houses make room for the greatest three.
    let great = &houses[..houses.len().min(3)];
    let (first, mut moved): (Vec<Place>, Vec<Place>) =
        moved.into_iter().partition(|p| great.contains(&p.lot));
    waiting.retain(|(lot, _)| !great.contains(lot));
    for &lot in great {
        if town.places.iter().any(|p| p.lot == lot) {
            continue;
        }
        let was = first.iter().find(|p| p.lot == lot).map(|p| p.at);
        let likes = liked(&town, lot);
        if let Some(place) = beside(&town, lot, half(lot), &likes, was, &far) {
            town.places.push(place);
            continue;
        }
        let (large, small): (Vec<_>, Vec<_>) = (town.places.iter().copied())
            .partition(|p| Some(p.lot) == square || great.contains(&p.lot));
        town.places = large;
        let place = beside(&town, lot, half(lot), &likes, was, &far);
        let stays = |p: &Place| !place.is_some_and(|own| own.meets(p, APART));
        let (stay, go): (Vec<_>, Vec<_>) = small.into_iter().partition(stays);
        town.places.extend(stay.into_iter().chain(place));
        moved.extend(go);
    }
    // Last, so that a new road moves none of the others.
    let rest = houses[heart..].iter().filter(|l| !great.contains(l));
    let mut line: Vec<_> = rest.map(|&l| (l, None)).collect();
    line.append(&mut waiting);
    line.extend(moved.iter().map(|p| (p.lot, Some(p.at))));
    for (lot, was) in line {
        if let Some(place) = beside(&town, lot, half(lot), &liked(&town, lot), was, &far) {
            town.places.push(place);
        }
    }
    // Trees stand behind the houses and in the gaps.
    let walls = town.places.clone();
    for &lot in &trees {
        let own = half(lot);
        let reach = own[0].hypot(own[1]);
        let spot = (0..70).find_map(|k| {
            let n = 100 * lot + k;
            let house = walls.get((town.dice(11, n) * walls.len() as f32) as usize)?;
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
            (open && town.fits(&place, 0.1, site.roads)).then_some(place)
        });
        town.places.extend(spot);
    }
    Plan {
        places: town.places,
        lanes,
        court: site.court.unwrap_or(0.),
    }
}

/// The best free place beside the first of these roads that has one: near where a house stood, or as near to the square as
/// may be. With no road it stands in any gap.
fn beside(
    town: &Mason,
    lot: usize,
    [w, d]: [f32; 2],
    sides: &[usize],
    was: Option<[f32; 2]>,
    far: &impl Fn([f32; 2]) -> f32,
) -> Option<Place> {
    let cost = |at: [f32; 2], n: usize| {
        let from = |[x, y]: [f32; 2]| (x - at[0]).hypot(y - at[1]);
        was.map_or(far(at), from) + 1.5 * town.dice(15, n)
    };
    let [sx, sy] = town.square;
    let along = |e: usize| {
        let [gx, gy] = gate(e);
        let way = (gy - sy).atan2(gx - sx);
        (0..2 * 26 * 2).filter_map(move |k| {
            let (hand, row, step) = (k % 2, k / 2 % 2, k / 4);
            let n = 10_000 * lot + 200 * e + k;
            let turn = way + hand as f32 * PI + 0.12 * (town.dice(16, n) - 0.5);
            let back = ROAD + 0.1 + d + 0.6 * town.dice(17, n) + row as f32 * (2. * d + 1.6);
            let out = 2. + step as f32 + 0.5 * town.dice(18, n);
            let (sin, cos) = way.sin_cos();
            let [x, y] = turned([0., -back], turn);
            let place = Place {
                lot,
                at: [sx + out * cos + x, sy + out * sin + y],
                turn,
                half: [w, d],
            };
            let fits = town.fits(&place, APART, town.site.roads);
            fits.then(|| (cost(place.at, n), place))
        })
    };
    let least = |a: &(f32, Place), b: &(f32, Place)| a.0.total_cmp(&b.0);
    let mut roads = sides.iter();
    let found = match was {
        // One that had a place looks along every road for the nearest.
        Some(_) => sides.iter().flat_map(|&e| along(e)).min_by(least),
        None => roads.find_map(|&e| along(e).min_by(least)),
    };
    let anywhere = || {
        (0..400)
            .filter_map(|k| {
                let n = 10_000 * lot + 5000 + k;
                let (a, r) = (town.dice(19, n) * TAU, 28. * town.dice(20, n).sqrt());
                // A long house may only fit with its side to a road.
                let turn = match sides {
                    [e, ..] if k % 2 == 0 => {
                        let [x, y] = gate(*e);
                        (y - sy).atan2(x - sx) + (k / 2 % 4) as f32 * TAU / 4.
                    }
                    _ => town.dice(21, n) * TAU,
                };
                let place = Place {
                    lot,
                    at: [r * a.cos(), r * a.sin()],
                    turn,
                    half: [w, d],
                };
                let fits = town.fits(&place, APART, town.site.roads);
                fits.then(|| (cost(place.at, n), place))
            })
            .min_by(least)
    };
    found.or_else(anywhere).map(|f| f.1)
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
        let dry = |_: [f32; 2]| f32::MAX;
        let (mut moved, mut all) = (0, 0);
        for look in LOOKS {
            let lots = town(look.0);
            for tile in 0..12 {
                let one = of(&lots, look, &site(tile, look.2, 0b1, &dry));
                assert_eq!(one, of(&lots, look, &site(tile, look.2, 0b1, &dry)));
                let two = of(&lots, look, &site(tile, look.2, 0b1001, &dry));
                for p in one.places.iter().filter(|p| lots[p.lot].house) {
                    all += 1;
                    moved += usize::from(!two.places.contains(p));
                }
            }
        }
        assert!(moved * 2 < all, "{moved} of {all} houses moved");
    }

    #[test]
    fn two_towns_of_one_age_differ_and_neither_is_round() {
        let dry = |_: [f32; 2]| f32::MAX;
        let look = LOOKS[2];
        let lots = town(look.0);
        let plans: Vec<_> = (0..20)
            .map(|tile| of(&lots, look, &site(tile, look.2, 0b1001, &dry)))
            .collect();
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
            assert!(least < 0.85 * most, "town {n} is round: {reach:?}");
        }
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
