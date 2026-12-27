//! Where each building of a town stands. A town grows along its streets: the great buildings near the square, houses side by
//! side with their doors to a street, and an uneven edge where the last of them give way to the land.
//!
//! A plan follows only from the hex, its size, its Walls, the roads into it and the water by it, all of which the seat sees. A
//! road can come in from six sides only, so every building has its place, or a few in order, before any road does. A new road
//! moves what stands in its way and nothing else.
use super::pack::Pack;
use crate::geom::HEX_W;
use crate::noise::rnd;
use serde::Deserialize;
use std::cell::OnceCell;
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
    /// The cosine and sine of its turn.
    way: [f32; 2],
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
    fn new(lot: usize, at: [f32; 2], turn: f32, half: [f32; 2]) -> Self {
        let way = [turn.cos(), turn.sin()];
        Place {
            lot,
            at,
            turn,
            half,
            way,
        }
    }

    fn corners(&self, more: f32) -> [[f32; 2]; 4] {
        let [w, d] = self.half.map(|h| h + more);
        let [cos, sin] = self.way;
        [[-w, -d], [w, -d], [w, d], [-w, d]].map(|[x, y]| {
            [
                self.at[0] + cos * x - sin * y,
                self.at[1] + sin * x + cos * y,
            ]
        })
    }

    fn meets(&self, other: &Place, apart: f32) -> bool {
        let [dx, dy] = [other.at[0] - self.at[0], other.at[1] - self.at[1]];
        let long = |p: &Place| p.half[0] + p.half[1];
        let reach = long(self) + long(other) + apart;
        if dx * dx + dy * dy > reach * reach {
            return false;
        }
        // Two rectangles are apart if some side of one of them has the whole of the other beyond it.
        let [[a, b], [c, d]] = [self.way, other.way];
        let (cos, sin) = ((a * c + b * d).abs(), (a * d - b * c).abs());
        let near = |p: &Place, q: &Place| {
            let [cx, sx] = p.way;
            let along = (dx * cx + dy * sx).abs();
            let off = (dy * cx - dx * sx).abs();
            along < p.half[0] + q.half[0] * cos + q.half[1] * sin + apart
                && off < p.half[1] + q.half[0] * sin + q.half[1] * cos + apart
        };
        near(self, other) && near(other, self)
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

/// Somewhere a lot could stand, what that costs, and the roads that would run through it.
struct Spot {
    place: Place,
    cost: f32,
    across: u8,
}

struct Mason<'a> {
    site: &'a Site<'a>,
    square: [f32; 2],
    /// Every road that may come in, by its side.
    ways: [[Place; 2]; 6],
    /// What is spoken for.
    places: Vec<Place>,
}

impl Mason<'_> {
    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 940 + salt) as f32
    }

    /// Whether a lot can stand here: on dry ground, inside the hex or the Walls.
    fn room(&self, p: &Place) -> bool {
        let site = self.site;
        p.corners(0.).iter().chain([&p.at]).all(|&c| {
            let room = match site.court {
                Some(court) => court - c[0].hypot(c[1]),
                None => inside(c) - EDGE,
            };
            room > 0. && (site.dry)(c) > BANK
        })
    }

    /// Whether it is clear of its neighbours there.
    fn clear(&self, p: &Place, apart: f32) -> bool {
        !self.places.iter().any(|o| o.meets(p, apart))
    }

    /// The same town with some places free again.
    fn without(&self, free: &[Place]) -> Self {
        let mut places = self.places.clone();
        places.retain(|p| !free.contains(p));
        Mason { places, ..*self }
    }

    /// The roads that would run through a lot, if they came.
    fn across(&self, p: &Place) -> u8 {
        (0..6).filter(|&e| self.runs(p, e)).map(|e| 1 << e).sum()
    }

    fn runs(&self, p: &Place, e: usize) -> bool {
        self.ways[e].iter().any(|w| w.meets(p, 0.))
    }
}

/// Every road that can come.
const ALL: u8 = 63;

/// The two stretches of a road, each as a long thin house.
fn stretches(square: [f32; 2], e: usize) -> [Place; 2] {
    let way = road(square, e);
    [0, 1].map(|k| {
        let ([ax, ay], [bx, by]) = (way[k], way[k + 1]);
        Place::new(
            0,
            [0.5 * (ax + bx), 0.5 * (ay + by)],
            (ay - by).atan2(ax - bx),
            [0.5 * (ax - bx).hypot(ay - by) + ROAD, ROAD],
        )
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
        let centre = Place::new(lot, town.square, 0., half(lot));
        if town.room(&centre) {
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
    let land = Mason {
        places: Vec::new(),
        ..town
    };
    let spot = |place: Place, n: usize| Spot {
        cost: far(place.at) + 2.2 * land.dice(9, n),
        across: land.across(&place),
        place,
    };
    // Where a lot could stand if it were alone, with the cost of each place and the roads that would run through it: in a row
    // along a lane, and in any gap.
    let along = |lot: usize| {
        let own = half(lot);
        let mut open: Vec<Spot> = Vec::new();
        for (l, way) in lanes.iter().enumerate() {
            for (k, step) in way.windows(2).enumerate() {
                let turn = (step[1][1] - step[0][1]).atan2(step[1][0] - step[0][0]);
                for (side, row) in [(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)] {
                    let n = 1000 * lot + 200 * l + 6 * k + 2 * row + side;
                    // A house whose front looks south, along +y, stands north of its street.
                    let turn = turn + side as f32 * PI + 0.16 * (land.dice(6, n) - 0.5);
                    let deep = row as f32 * (2. * own[1] + 1.6);
                    let back = LANE + own[1] + 0.7 * land.dice(7, n) + deep;
                    let [x, y] = turned([own[0] * (land.dice(8, n) - 0.5), -back], turn);
                    let place = Place::new(lot, [step[0][0] + x, step[0][1] + y], turn, own);
                    let far = own[0].hypot(own[1]) + LANE;
                    let open_to = |way: &Vec<[f32; 2]>| {
                        let middle = from_way(place.at, way);
                        let mut corners = place.corners(0.).into_iter();
                        middle > far || middle > LANE && corners.all(|c| from_way(c, way) > LANE)
                    };
                    if land.room(&place) && lanes.iter().all(open_to) {
                        open.push(spot(place, n));
                    }
                }
            }
        }
        open
    };
    let anywhere = |lot: usize| {
        let tries = (0..400).filter_map(|k| {
            let n = 10_000 * lot + 5000 + k;
            let (a, out) = (land.dice(19, n) * TAU, 28. * land.dice(20, n).sqrt());
            let place = Place::new(
                lot,
                [out * a.cos(), out * a.sin()],
                land.dice(21, n) * TAU,
                half(lot),
            );
            land.room(&place).then(|| spot(place, n))
        });
        tries.collect::<Vec<Spot>>()
    };
    let spots_of: Vec<[OnceCell<Vec<Spot>>; 2]> = lots.iter().map(|_| Default::default()).collect();
    // The best place clear of these roads, along a lane if there is one. `dear` is what a place costs besides.
    let seek = |town: &Mason, lot: usize, roads: u8, dear: &dyn Fn(&Spot) -> f32| {
        let best = |spots: &[Spot]| {
            let mut best: Option<(f32, Place)> = None;
            for spot in spots.iter().filter(|s| s.across & roads == 0) {
                let cost = spot.cost + dear(spot);
                if best.is_none_or(|(least, _)| cost < least) && town.clear(&spot.place, APART) {
                    best = Some((cost, spot.place));
                }
            }
            best.map(|b| b.1)
        };
        let [lane, any] = &spots_of[lot];
        best(lane.get_or_init(|| along(lot))).or_else(|| best(any.get_or_init(|| anywhere(lot))))
    };
    let free = |_: &Spot| 0.;
    // What each road that may still come through a place adds.
    let ways = |each: f32| move |s: &Spot| each * s.across.count_ones() as f32;
    // Each building's places, the one it likes best first. A temple or a cathedral should always stand. Where no place is clear
    // of every road that may come, the greatest three have others for when one does.
    let great = houses.len().min(3);
    let mut spots: Vec<Vec<Place>> = Vec::new();
    for &lot in &houses[..great] {
        let mut own: Vec<Place> = seek(&town, lot, ALL, &free).into_iter().collect();
        let mut run = 0;
        while own.is_empty() || run != 0 && own.len() < 6 {
            let Some(place) = seek(&town, lot, run, &ways(9.)) else {
                break;
            };
            run |= town.across(&place);
            own.push(place);
        }
        town.places.extend(&own);
        spots.push(own);
    }
    let theirs = |k: fn(usize) -> bool| -> Vec<Place> {
        let own = spots.iter().flat_map(|own| own.iter().enumerate());
        own.filter(|(n, _)| k(*n)).map(|(_, p)| *p).collect()
    };
    let (now, later) = (theirs(|n| n == 0), theirs(|n| n > 0));
    // Most small houses stand clear of every road. The rest fill the ways that no road has taken.
    let clear = houses.len() - houses.len() / 4;
    for (nth, &lot) in houses.iter().enumerate().skip(great) {
        let find = |town: &Mason| {
            let safe = (nth < clear).then(|| seek(town, lot, ALL, &free)).flatten();
            safe.or_else(|| seek(town, lot, 0, &ways(-4.)))
        };
        // On the ground a great building keeps for later only if there is no other.
        let place = find(&town).or_else(|| find(&town.without(&later)));
        town.places.extend(place);
        spots.push(place.into_iter().collect());
    }
    // A house that may have to go has other places too: in the gaps left, or on the ground a great building leaves when it moves.
    for left in [false, true] {
        if left {
            town = town.without(&now);
        }
        for own in &mut spots[great..] {
            let Some(&Place { lot, .. }) = own.first() else {
                continue;
            };
            let safe =
                |p: &Place| town.across(p) == 0 && !later.iter().any(|other| other.meets(p, 0.));
            if !own.iter().any(safe) {
                let run = own.iter().fold(0, |run, p| run | town.across(p));
                let other =
                    seek(&town, lot, ALL, &free).or_else(|| seek(&town, lot, run, &ways(3.)));
                town.places.extend(other);
                own.extend(other);
            }
        }
    }
    let first: Vec<Place> = (spots.iter().filter_map(|own| own.first().copied())).collect();
    // Now the roads come. A house without a place left is gone.
    town.places.retain(|p| Some(p.lot) == square);
    for own in &spots {
        let stands = |p: &&Place| town.across(p) & site.roads == 0 && town.clear(p, 0.);
        let place = own.iter().find(stands).copied();
        town.places.extend(place);
    }
    // Small houses make room for a great building that would be gone.
    for &lot in &houses[..great.min(1)] {
        if town.places.iter().any(|p| p.lot == lot) {
            continue;
        }
        let small = |p: &Place| houses[great..].contains(&p.lot);
        let small: Vec<Place> = town.places.iter().copied().filter(small).collect();
        let met = |s: &Spot| small.iter().filter(|p| p.meets(&s.place, 0.)).count();
        let dear = |s: &Spot| 5. * met(s) as f32;
        let place = seek(&town.without(&small), lot, site.roads, &dear);
        if let Some(place) = place {
            (town.places).retain(|p| !small.contains(p) || !p.meets(&place, 0.));
            town.places.push(place);
        }
    }
    // Trees stand behind the houses and in the gaps.
    for &lot in &trees {
        let own = half(lot);
        let reach = own[0].hypot(own[1]);
        let spot = (0..70).find_map(|k| {
            let n = 100 * lot + k;
            let house = first.get((town.dice(11, n) * first.len() as f32) as usize)?;
            let a = town.dice(12, n) * TAU;
            let out = house.half[0].max(house.half[1]) + reach + 3.5 * town.dice(13, n);
            let place = Place::new(
                lot,
                [house.at[0] + out * a.cos(), house.at[1] + out * a.sin()],
                town.dice(14, n) * TAU,
                own,
            );
            let open = lanes
                .iter()
                .all(|w| from_way(place.at, w) > LANE + 0.6 * reach);
            (open
                && town.across(&place) & site.roads == 0
                && town.clear(&place, 0.1)
                && town.room(&place))
            .then_some(place)
        });
        town.places.extend(spot);
    }
    Plan {
        places: town.places,
        lanes,
        court: site.court.unwrap_or(0.),
    }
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
                    stand * 10 >= all * if roads.count_ones() < 3 { 7 } else { 5 },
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
    fn a_new_road_moves_only_what_stands_in_its_way() {
        let dry = |_: [f32; 2]| f32::MAX;
        std::thread::scope(|all| {
            for look in LOOKS.into_iter().step_by(2) {
                all.spawn(move || {
                    let lots = town(look.0);
                    for (tile, walled) in [(15, false), (4, true), (12, true)] {
                        let plans: Vec<Plan> = (0..64)
                            .map(|roads| {
                                let site = Site {
                                    court: walled.then_some(19.2 * towns::scale(look.2)),
                                    ..site(tile, look.2, roads, &dry)
                                };
                                of(&lots, look, &site)
                            })
                            .collect();
                        let (mut hits, mut others, mut steps) = (0., 0., 0.);
                        for (roads, e) in (0..64).flat_map(|roads| (0..6).map(move |e| (roads, e)))
                        {
                            if roads >> e & 1 == 1 {
                                continue;
                            }
                            let [a, b] = [roads, roads | 1 << e].map(|r| &plans[r].places);
                            let houses: Vec<_> = a.iter().filter(|p| lots[p.lot].house).collect();
                            let all = houses.len() as f32;
                            let moved = houses.iter().filter(|p| !b.contains(p));
                            let way = stretches(square(tile), e);
                            let (hit, other): (Vec<&Place>, Vec<_>) =
                                moved.partition(|p| way.iter().any(|w| w.meets(p, 0.)));
                            // Only a great building that has to move sends others away.
                            let most = if walled { 0.3 } else { 0.2 };
                            let told = format!("{look:?} {tile} {walled} {roads:06b} {e}");
                            assert!(other.len() as f32 <= most * all, "{told}: {}", other.len());
                            hits += hit.len() as f32 / all;
                            others += other.len() as f32 / all;
                            steps += 1.;
                        }
                        let told = format!("{look:?} {tile} {walled}");
                        assert!(others / steps < 0.06, "{told}: {}", others / steps);
                        assert!(hits / steps < 0.2, "{told}: {}", hits / steps);
                    }
                });
            }
        });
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
