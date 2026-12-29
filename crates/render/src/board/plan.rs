//! Where each building of a town stands. A town grows along its streets: the great buildings near the square, houses side by
//! side with their doors to a street, and an uneven edge where the last of them give way to the land.
//!
//! A plan follows only from the hex, its size, its Walls, the roads into it and the water by it, all of which the seat sees. A
//! road can come in from six sides only, so every building has its place, or a few in order, before any road does. A new road
//! moves or removes what stands in its way and nothing else.
use super::pack::{Corner, Pack};
use super::walls::Walls;
use crate::geom::HEX_W;
use crate::noise::rnd;
use serde::Deserialize;
use std::cell::OnceCell;
use std::f32::consts::{FRAC_PI_3, PI, TAU};

/// A building with whatever stands at its walls, or a stand of trees: one model of a town's pack.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Lot {
    pub model: String,
    /// The part of its look it was cut from: `town`, or one only some sizes (`less`, `more`) or ages (`early`, `late`) have.
    pub part: String,
    /// Half its size along its front, then from front to back. Its front looks south.
    pub half: [f32; 2],
    /// How far from the middle its maker set it: a fountain or a column stood on the square.
    from: f32,
    house: bool,
    #[serde(skip)]
    pub(super) roof: Option<[f32; 3]>,
    /// The furthest it goes each way with all it has, its bushes, fences and chimneys too. Among houses these mingle, but none
    /// may stick out through a town wall.
    #[serde(skip)]
    reach: [[f32; 2]; 16],
}

pub fn lots(pack: &Pack) -> Result<Vec<Lot>, String> {
    let lots = pack.manifest.get("lots").cloned().unwrap_or_default();
    let mut lots: Vec<Lot> = serde_json::from_value(lots).map_err(|e| format!("lots: {e}"))?;
    for lot in &mut lots {
        let model = pack.models.get(&lot.model);
        let model = model.ok_or_else(|| format!("No model for the lot {}", lot.model))?;
        // Near and far: the far mesh goes a little further here and there.
        let own = model.levels.iter().map(|l| &l.corners);
        let own = own.flat_map(|r| &pack.corners[r.start as usize..r.end as usize]);
        // A lot can include a garden or even be just trees. Find the ridge from the
        // highest straight walls, once per model. The centre of the lot may be a yard.
        let near = &model.levels[0].corners;
        let walls = pack.corners[near.start as usize..near.end as usize]
            .iter()
            .filter(|c| c.position[2] > 0.5 && c.normal[2] == 0)
            .map(|c| c.position);
        if walls.clone().take(8).count() == 8
            && let Some([a, b, high]) = walls.clone().max_by(|a, b| a[2].total_cmp(&b[2]))
            && high > 2.
        {
            let ridge = walls.filter(|&[x, y, z]| z > high - 0.15 && (x - a).hypot(y - b) < 7.);
            let [x, y, n] = ridge.fold([0.; 3], |[u, v, n], [x, y, _]| [u + x, v + y, n + 1.]);
            lot.roof = Some([x / n, y / n, high]);
        }
        lot.reach = std::array::from_fn(|k| {
            let (sin, cos) = (k as f32 * TAU / 16.).sin_cos();
            let ground = own.clone().map(|c| [c.position[0], c.position[1]]);
            let far = |[x, y]: &[f32; 2]| cos * x + sin * y;
            let furthest = ground.max_by(|a, b| far(a).total_cmp(&far(b)));
            furthest.unwrap_or_default()
        });
    }
    Ok(lots)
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
    pub walls: Option<Walls>,
}

/// What a town has to fit.
pub struct Site<'a> {
    pub tile: usize,
    /// How large its models stand.
    pub scale: f32,
    pub roads: u8,
    /// Whether it has Walls, or has them going up.
    pub walled: bool,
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

    /// Where a place on its model lies, counted from the middle of the hex.
    pub fn over(&self, at: [f32; 2], scale: f32) -> [f32; 2] {
        let [x, y] = turned(at.map(|v| v * scale), self.turn);
        [self.at[0] + x, self.at[1] + y]
    }

    /// The corners of its model as they stand here.
    pub fn stand(&self, model: &[Corner], scale: f32) -> Vec<Corner> {
        let [cos, sin] = self.way;
        let turned = |[x, y]: [f32; 2]| [cos * x - sin * y, sin * x + cos * y];
        let stood = |c: &Corner| {
            let [x, y, z] = c.position.map(|v| v * scale);
            let [a, b, up, open] = c.normal;
            let ([x, y], way) = (turned([x, y]), turned([a, b].map(f32::from)));
            let [a, b] = way.map(|v| v.round() as i8);
            Corner {
                position: [self.at[0] + x, self.at[1] + y, z],
                normal: [a, b, up, open],
                ..*c
            }
        };
        model.iter().map(stood).collect()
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
pub(super) fn inside([x, y]: [f32; 2]) -> f32 {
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
    lots: &'a [Lot],
    square: [f32; 2],
    /// Every road that may come in, by its side.
    ways: [[Place; 2]; 6],
    /// The most its Walls may take in, if it has them.
    walls: Option<Walls>,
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
        let within = match &self.walls {
            Some(walls) => self.reach(p).into_iter().all(|c| walls.holds(c)),
            None => p.corners(0.).into_iter().all(|c| inside(c) > EDGE),
        };
        within && (p.corners(0.).iter().chain([&p.at])).all(|&c| (site.dry)(c) > BANK)
    }

    /// The furthest corners of all that belongs to a lot here.
    fn reach(&self, p: &Place) -> [[f32; 2]; 16] {
        self.lots[p.lot].reach.map(|c| {
            let [x, y] = turned(c.map(|v| v * self.site.scale), p.turn);
            [p.at[0] + x, p.at[1] + y]
        })
    }

    /// Whether it is clear of its neighbours there.
    fn clear(&self, p: &Place, apart: f32) -> bool {
        !self.places.iter().any(|o| o.meets(p, apart))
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

/// Set out the lots of a town. `chosen` lists them in any order.
pub fn plan(lots: &[Lot], chosen: &[usize], site: &Site) -> Plan {
    let middle = square(site.tile);
    let mut town = Mason {
        site,
        lots,
        square: middle,
        ways: std::array::from_fn(|e| stretches(middle, e)),
        walls: (site.walled).then(|| Walls::mark_out(site.tile, site.scale, site.dry)),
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
        walls: town.walls.clone(),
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
    // Each building's places, the one it likes best first. No other building or tree ever has the same ground, so a road changes
    // only what stands in its way. The greatest three choose first, and the greatest of all, a temple or a cathedral, looks
    // for its other place before anything else is built.
    let great = houses.len().min(3);
    let mut spots: Vec<Vec<Place>> = Vec::new();
    // Another place, for when a road comes through this one.
    let other = |town: &Mason, place: &Place| {
        let run = town.across(place);
        let safe = || seek(town, place.lot, ALL, &free);
        let clear = || safe().or_else(|| seek(town, place.lot, run, &ways(3.)));
        (run > 0).then(clear).flatten()
    };
    for (nth, &lot) in houses[..great].iter().enumerate() {
        let place = seek(&town, lot, ALL, &free).or_else(|| seek(&town, lot, 0, &ways(9.)));
        town.places.extend(place);
        let mut own: Vec<Place> = place.into_iter().collect();
        if nth == 0 {
            let second = place.and_then(|p| other(&town, &p));
            town.places.extend(second);
            own.extend(second);
        }
        spots.push(own);
    }
    // Most small houses stand clear of every road. The rest fill the ways that no road has taken.
    let clear = houses.len() - houses.len() / 4;
    for (nth, &lot) in houses.iter().enumerate().skip(great) {
        let safe = (nth < clear)
            .then(|| seek(&town, lot, ALL, &free))
            .flatten();
        let place = safe.or_else(|| seek(&town, lot, 0, &ways(-4.)));
        town.places.extend(place);
        spots.push(place.into_iter().collect());
    }
    let mut blocks: Vec<(u8, Place)> = Vec::new();
    if site.walled {
        // Inside Walls room is dear, so no more of it is kept for later. The gaps fill with small houses, some of them alike.
        for nth in 0..houses.len() {
            let small = houses.len().div_ceil(2);
            let lot = houses[houses.len() - 1 - nth % small];
            let place = seek(&town, lot, 0, &ways(1.));
            town.places.extend(place);
            spots.push(place.into_iter().collect());
        }
        // Where a road strikes a building out, a block of small houses takes what it leaves of that ground. The greatest
        // building's other place stays empty, or a road to the first would fill it.
        let small = &houses[houses.len() - houses.len().div_ceil(3)..];
        let room = |k: usize| small.iter().map(|&l| half(l)[k]).fold(0., f32::max);
        let cell = [room(0), room(1)].map(|h| 2. * h + APART);
        for old in spots.iter().filter_map(|own| own.first()) {
            let [across, back] = [0, 1].map(|k| ((2. * old.half[k] + APART) / cell[k]) as usize);
            for k in 0..across * back {
                let at = |k: usize, of: usize, i: usize| {
                    (k as f32 + 0.5 - 0.5 * of as f32) * 2. * old.half[i] / of as f32
                };
                let [x, y] = turned(
                    [at(k % across, across, 0), at(k / across, back, 1)],
                    old.turn,
                );
                let lot = small[(k + old.lot) % small.len()];
                let place = Place::new(lot, [old.at[0] + x, old.at[1] + y], old.turn, half(lot));
                if town.room(&place) {
                    blocks.push((town.across(old), place));
                }
            }
        }
    } else {
        // Those have another place in the gaps left, if there is one.
        for own in &mut spots {
            if let [only] = own[..] {
                let second = other(&town, &only);
                town.places.extend(second);
                own.extend(second);
            }
        }
    }
    if let Some(walls) = town.walls.clone() {
        let all = town.places.iter().chain(blocks.iter().map(|b| &b.1));
        let all: Vec<_> = all.flat_map(|p| town.reach(p)).collect();
        town.walls = Some(walls.round(&all, site.dry));
    }
    // Trees stand behind the houses and in the gaps.
    let first: Vec<Place> = (spots.iter().filter_map(|own| own.first().copied())).collect();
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
            (open && town.clear(&place, 0.1) && town.room(&place)).then_some(place)
        });
        town.places.extend(spot);
        spots.push(spot.into_iter().collect());
    }
    // Now the roads come. What has no place left is gone.
    let stands = |p: &&Place| town.across(p) & site.roads == 0;
    let left = spots.iter().filter_map(|own| own.iter().find(stands));
    let centre = town.places.iter().filter(|p| Some(p.lot) == square);
    let new = blocks.iter().filter(|(way, _)| way & site.roads != 0);
    let new = new.map(|(_, place)| place).filter(stands);
    let places = centre.chain(left).chain(new).copied().collect();
    Plan {
        places,
        lanes,
        walls: town.walls,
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
        // Nothing grows close under the wall.
        let foot = (self.walls.iter()).map(|w| w.outside(at).abs() - 1.4);
        houses.chain(lanes).chain(foot).fold(f32::MAX, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::land::{Land, Yard};
    use crate::board::models::reach_down;
    use crate::board::{flags, pack, towns};
    use crate::geom;
    use std::collections::BTreeMap;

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

    fn greatest(lots: &[Lot], (_, age, people): (&str, usize, u32)) -> Option<usize> {
        let size = |l: usize| lots[l].half[0] * lots[l].half[1];
        let houses = towns::chosen(lots, age, people).into_iter();
        houses
            .filter(|&l| lots[l].house)
            .max_by(|&a, &b| size(a).total_cmp(&size(b)))
    }

    fn site<'a>(tile: usize, people: u32, roads: u8, dry: &'a dyn Fn([f32; 2]) -> f32) -> Site<'a> {
        Site {
            tile,
            scale: towns::scale(people),
            roads,
            walled: false,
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
    fn a_new_road_changes_only_what_stands_in_its_way() {
        let dry = |_: [f32; 2]| f32::MAX;
        std::thread::scope(|all| {
            for look in LOOKS {
                all.spawn(move || {
                    let lots = town(look.0);
                    let greatest = greatest(&lots, look);
                    for (tile, walled) in [
                        (2, false),
                        (15, false),
                        (0, true),
                        (6, true),
                        (27, true),
                        (101, true),
                    ] {
                        let plans: Vec<Plan> = (0..64)
                            .map(|roads| {
                                let site = Site {
                                    walled,
                                    ..site(tile, look.2, roads, &dry)
                                };
                                of(&lots, look, &site)
                            })
                            .collect();
                        for (roads, e) in (0..64).flat_map(|roads| (0..6).map(move |e| (roads, e)))
                        {
                            let [a, b] = [roads, roads | 1 << e].map(|r| &plans[r].places);
                            let way = stretches(square(tile), e);
                            // Trees and houses alike.
                            for p in a.iter().filter(|p| !b.contains(p)) {
                                let hit = way.iter().any(|w| w.meets(p, 0.));
                                assert!(hit, "{look:?} {tile} {walled} {roads:06b} {e}: {p:?}");
                            }
                            // What is new was in the way itself.
                            for p in b.iter().filter(|p| !a.contains(p)) {
                                let moved = a.iter().any(|q| q.lot == p.lot && !b.contains(q));
                                // Inside Walls only the greatest has another place.
                                let moved = moved && (!walled || Some(p.lot) == greatest);
                                // Or it stands on the ground of a building that was.
                                let gone = |q: &&Place| !b.contains(q) && q.distance(p.at) == 0.;
                                let block = walled && a.iter().any(|q| gone(&q));
                                assert!(
                                    moved || block,
                                    "{look:?} {tile} {walled} {roads:06b} {e}: {p:?}"
                                );
                            }
                        }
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
        assert!(round < 0.9 * plans.len() as f32, "{round}");
    }

    /// Every corner of a model, near and far.
    fn corners<'a>(pack: &'a Pack, model: &str) -> impl Iterator<Item = &'a [Corner]> {
        let levels = pack.models[model].levels.iter().map(|l| &l.corners);
        levels.map(|r| &pack.corners[r.start as usize..r.end as usize])
    }

    #[test]
    fn walls_keep_their_town_inside() {
        let dry = |_: [f32; 2]| f32::MAX;
        for look in LOOKS {
            let pack = Pack::read(&pack::files(&towns::pack(look.0))).unwrap();
            let lots = lots(&pack).unwrap();
            for tile in (0..6).chain([32]) {
                let site = Site {
                    walled: true,
                    ..site(tile, look.2, 0, &dry)
                };
                let quiet = of(&lots, look, &site);
                let walls = quiet.walls.as_ref().unwrap();
                for roads in [0, 0b1001, 63] {
                    let plan = of(&lots, look, &Site { roads, ..site });
                    // A road opens a gate and moves no wall.
                    assert_eq!(plan.walls, quiet.walls);
                    for p in &plan.places {
                        let own = corners(&pack, &lots[p.lot].model);
                        let mut own = own.flat_map(|c| p.stand(c, site.scale));
                        let inside = own.all(|c| {
                            let [x, y, _] = c.position;
                            walls.outside([x, y]) < -site.scale
                        });
                        assert!(inside, "{look:?} {tile} {roads:b} {p:?}");
                    }
                    // The houses near, then far. The most in dry hexes 0 to 59 with eight sets of roads: 15,483 and 4154.
                    for (level, most) in [(0, 16_500), (1, 4300)] {
                        let count = |names: &mut dyn Iterator<Item = &str>| {
                            let levels = names.map(|n| &pack.models[n].levels);
                            levels
                                .map(|l| &l[level.min(l.len() - 1)])
                                .map(|l| [l.indices.len() / 3, l.corners.len()])
                                .fold([0; 2], |[a, b], [c, d]| [a + c, b + d])
                        };
                        let names = plan.places.iter().map(|p| lots[p.lot].model.as_str());
                        let [triangles, own] = count(&mut names.clone());
                        assert!(
                            triangles <= most,
                            "{look:?} {tile} {roads:b} {level}: {triangles}"
                        );
                        // With its Walls it is one mesh, whose corners are counted in 16 bits.
                        let ring = count(&mut towns::ring(1, roads).map(|r| r.0))[1];
                        assert!(own + ring < 60_000, "{look:?} {tile}: {own} and {ring}");
                    }
                }
                let stands = quiet
                    .places
                    .iter()
                    .any(|p| Some(p.lot) == greatest(&lots, look));
                assert!(stands, "{look:?} {tile}");
            }
        }
    }

    /// Every kind of open town has a clear roof for its pennant, and all Walls a tower for one.
    #[test]
    fn a_pennant_stands_on_a_roof_of_every_town_and_on_a_tower_of_its_walls() {
        let dry = |_: [f32; 2]| f32::MAX;
        std::thread::scope(|all| {
            for look in LOOKS {
                all.spawn(move || {
                    let from = towns::pack(look.0);
                    let pack = Pack::read(&pack::files(&from)).unwrap();
                    let lots = lots(&pack).unwrap();
                    let set = (0..24).flat_map(|t| [0u8, 0b1001, 63].map(move |r| (t, r)));
                    for (tile, roads, walled) in
                        set.flat_map(|(t, r)| [(t, r, false), (t, r, true)])
                    {
                        let site = Site {
                            walled,
                            ..site(tile, look.2, roads, &dry)
                        };
                        let plan = of(&lots, look, &site);
                        let mut mesh: (Vec<Corner>, Vec<u16>) = Default::default();
                        let mut put = |model: &str, stand: &dyn Fn(&[Corner]) -> Vec<Corner>| {
                            let own = &pack.models[model].levels[0];
                            let part = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
                            let base = mesh.0.len() as u16;
                            mesh.0.extend(stand(&pack.corners[part(&own.corners)]));
                            mesh.1
                                .extend(pack.indices[part(&own.indices)].iter().map(|i| i + base));
                        };
                        let places = plan.places.iter();
                        let houses: Vec<_> = places.map(|p| (&lots[p.lot].model[..], *p)).collect();
                        for (model, place) in &houses {
                            put(model, &|own| place.stand(own, site.scale));
                        }
                        let walls = plan.walls.as_ref();
                        for (model, side) in towns::ring(u8::from(walled), roads) {
                            put(model, &|own| walls.unwrap().bend(side, own));
                        }
                        let spots =
                            flags::spots(tile as u32, &from, &houses, walls, site.scale, &mesh);
                        let named = format!("{look:?} {tile} {roads:b} {walled}: {spots:?}");
                        let tower = |at: [f32; 2]| walls.is_some_and(|w| w.towers().contains(&at));
                        // Six roads can take every roof of a walled town that has one, and never its towers.
                        let towers = spots.iter().filter(|s| tower([s[0], s[1]])).count();
                        assert!(towers == usize::from(walled), "{named}");
                        assert!(walled || !spots.is_empty(), "{named}");
                        for [x, y, z] in spots {
                            assert!(z > 1.6 * site.scale && z < 14., "{named}");
                            assert!(inside([x, y]) > 0., "{named}");
                        }
                    }
                });
            }
        });
    }

    /// Every ring there is, bent round real towns: in its own hex, and out of the water.
    #[test]
    fn a_ring_stays_in_its_hex_and_dry() {
        let works = Pack::read(&pack::files(towns::WORKS)).unwrap();
        let lake = |[x, y]: [f32; 2]| 30.8 - x.hypot(y);
        let river = |[_, y]: [f32; 2]| 26. - y;
        let waters: [&(dyn Fn([f32; 2]) -> f32 + Sync); 3] = [&|_| f32::MAX, &lake, &river];
        std::thread::scope(|all| {
            for look in LOOKS {
                let works = &works;
                all.spawn(move || {
                    let pack = Pack::read(&pack::files(&towns::pack(look.0))).unwrap();
                    let lots = lots(&pack).unwrap();
                    let own = ["wall", "gate"].map(|name| (&pack, name));
                    let rings = works.models.keys().map(|name| (works, name.as_str()));
                    let rings: Vec<_> = own.into_iter().chain(rings).collect();
                    for (tile, (n, dry)) in
                        (0..12).flat_map(|t| waters.iter().enumerate().map(move |w| (t, w)))
                    {
                        let site = Site {
                            walled: true,
                            ..site(tile, look.2, 0, dry)
                        };
                        let walls = of(&lots, look, &site).walls.unwrap();
                        for &(pack, name) in &rings {
                            for (own, e) in
                                corners(pack, name).flat_map(|c| (0..6).map(move |e| (c, e)))
                            {
                                for c in walls.bend(e, own) {
                                    let [x, y, _] = c.position;
                                    let open = inside([x, y]).min(dry([x, y]));
                                    assert!(open > 0., "{look:?} {tile} {n} {name}: {open} {c:?}");
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    /// The widest ring round a large town on a hill, whose sides fall away under the ring's corners.
    #[test]
    fn no_wall_hangs_over_the_side_of_a_hill() {
        let mut land = Land::default();
        let tiles = vec![("Hills", true, 0); 81];
        let hills = serde_json::json!({"format": 1, "seat": 0, "size": [9, 9], "tiles": tiles, "wonders": []});
        land.see(serde_json::from_value(hills).unwrap());
        land.settle(BTreeMap::from([(32, Yard::town(32, 9))]));
        land.raise(usize::MAX);
        let [x, y] = geom::center(5, 3);
        let ground = |[a, b]: [f32; 2]| land.at(x + a, y + b) - land.at(x, y);
        let look = LOOKS[11];
        let pack = Pack::read(&pack::files(&towns::pack(look.0))).unwrap();
        let works = Pack::read(&pack::files(towns::WORKS)).unwrap();
        let site = Site {
            walled: true,
            ..site(32, look.2, 1, &|_| f32::MAX)
        };
        let walls = of(&lots(&pack).unwrap(), look, &site).walls.unwrap();
        let own = towns::ring(10, 1).map(|r| (&pack, r));
        let rings = own.chain(towns::works(look.1, 10, 1).map(|r| (&works, r)));
        let (mut feet, mut deepest) = (0, 0f32);
        for (pack, (name, side)) in rings {
            for made in corners(pack, name) {
                let before = walls.bend(side, made);
                let mut after = before.clone();
                reach_down(&mut after, site.scale, &ground);
                for (a, b) in before.iter().zip(after) {
                    let [x, y, z] = b.position;
                    if a.position[2] < 0.12 * site.scale {
                        feet += 1;
                        assert!(z - ground([x, y]) < 0.12 * site.scale, "{name}: {z}");
                        deepest = deepest.min(z);
                    } else {
                        assert_eq!(*a, b);
                    }
                }
            }
        }
        assert!(feet > 300 && deepest < -1., "{feet} feet, {deepest}");
    }
}
