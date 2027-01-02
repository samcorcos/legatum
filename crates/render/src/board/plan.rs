//! Where each building of a town stands. A town grows along its streets: the great buildings near the square, houses side by
//! side with their doors to a street, and an uneven edge where the last of them give way to the land.
//!
//! Houses are one size in every town, so a large one has more of them, and goes past the sides of its hex wherever the land
//! there is open.
//!
//! A plan follows only from the hex, its size, its Walls, the roads into it and what lies round it, all of which the seat sees. A
//! road can come in from six sides only, so every building has its place, or a few in order, before any road does. A new road
//! moves or removes what stands in its way and nothing else.
use super::caravans;
use super::pack::{Corner, Pack};
use super::relief::smooth;
use super::walls::Walls;
use crate::geom::HEX_W;
use crate::noise::rnd;
use serde::Deserialize;
use std::cell::{Cell, OnceCell};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_3, PI, TAU};

pub mod classical;
pub mod fill;
mod grid;
pub mod medieval;
pub mod streets;
pub mod village;
mod worn;

/// What a lot of a late city is to its streets (`grid.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The one landmark of a city, one for each size.
    Peak,
    /// Any other building, picked by its height.
    Block,
    Works,
    Park,
    Garden,
}

/// A building with whatever stands at its walls, or a stand of trees: one model of a town's pack.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Lot {
    pub model: String,
    /// The part of its look it was cut from: `town`, or one only some sizes (`less`, `more`) or ages (`early`, `late`) have.
    pub part: String,
    /// Original median house size on the first lot when unused models were removed.
    #[serde(default)]
    median: Option<f32>,
    /// Half its size along its front, then from front to back. Its front looks south.
    pub half: [f32; 2],
    /// How far from the middle its maker set it: a fountain or a column stood on the square.
    from: f32,
    pub(super) house: bool,
    #[serde(skip)]
    pub(super) roof: Option<[f32; 3]>,
    #[serde(default)]
    pub kind: Option<Kind>,
    /// How many corners its near mesh has.
    #[serde(skip)]
    corners: usize,
    #[serde(skip)]
    triangles: usize,
    #[serde(skip)]
    high: f32,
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
        lot.triangles = model.levels[0].indices.len() / 3;
        (lot.corners, lot.high) = (model.levels[0].corners.len(), model.high);
        // Near and far: the far mesh goes a little further here and there.
        let own = model.levels.iter().map(|l| &l.corners);
        let own = own.flat_map(|r| &pack.corners[r.start as usize..r.end as usize]);
        // A lot can include a garden or even be just trees. Find the ridge from the
        // highest straight walls, once per model. The centre of the lot may be a yard.
        let near = &model.levels[0].corners;
        let corners = &pack.corners[near.start as usize..near.end as usize];
        let walls = corners
            .iter()
            .filter(|c| c.position[2] > 0.5 && c.normal[2] == 0)
            .map(|c| c.position);
        if walls.clone().take(8).count() == 8
            && let Some([a, b, high]) = walls.clone().max_by(|a, b| a[2].total_cmp(&b[2]))
            && high > 2.
        {
            let ridge = walls.filter(|&[x, y, z]| z > high - 0.15 && (x - a).hypot(y - b) < 7.);
            let [x, y, n] = ridge.fold([0.; 3], |[u, v, n], [x, y, _]| [u + x, v + y, n + 1.]);
            // Even the middle of the tallest walls can be an open courtyard.
            // Snap to a real upward-facing surface on the same building.
            let distance = |[u, v, z]: [f32; 3]| (u - x / n).hypot(v - y / n).hypot(z - high);
            lot.roof = corners
                .iter()
                .filter(|c| c.normal[2] > 0 && c.position[2] >= high * 0.75)
                .map(|c| c.position)
                .min_by(|a, b| distance(*a).total_cmp(&distance(*b)));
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

/// How large an ordinary house stands on the map: the side of a cube of its bulk.
const HOUSE: f32 = 2.6;
/// The most corners a town's lots may have between them. Its Walls come on top, and one mesh counts them in 16 bits.
const CORNERS: usize = 42_000;
/// How much of its room a town builds on.
const BUILT: f32 = 0.3;
/// The most of that which goes to large buildings.
const LARGE: f32 = 0.4;

/// Whether a look stands on streets of its own (`grid.rs`). Its lots are made at their true size.
fn streets(lots: &[Lot]) -> bool {
    lots.iter().any(|l| l.kind.is_some())
}

/// How large the models of a look have to stand for its houses to be as large as they should be: `houses` times the ordinary one
/// (`towns::houses`). Each look was made to fill the same circle, so the more houses it has, the smaller they were made.
pub fn scale(lots: &[Lot], houses: f32) -> f32 {
    if streets(lots) {
        return 1.;
    }
    if let Some(size) = lots.first().and_then(|l| l.median) {
        return houses * HOUSE / size;
    }
    let bulk = |l: &Lot| (4. * l.half[0] * l.half[1] * l.high).cbrt();
    let mut all: Vec<f32> = lots.iter().filter(|l| l.house).map(bulk).collect();
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2)
        .map_or(houses, |middle| houses * HOUSE / middle)
}

/// The lots that fill a town's room, out of those its look has: fewer in a small town, some of them more than once in a large
/// one.
fn filled(lots: &[Lot], chosen: &[usize], site: &Site) -> Vec<usize> {
    let area = |l: usize| 4. * lots[l].half[0] * lots[l].half[1] * site.scale * site.scale;
    // The bays of an open city take a fifth of its circle.
    let bays = if site.room.wide() && site.walls.is_none() {
        0.8
    } else {
        1.
    };
    let room = site.room.reach.powi(2) * PI * bays;
    let (mut houses, trees): (Vec<usize>, Vec<usize>) =
        chosen.iter().partition(|&&l| lots[l].house);
    houses.sort_by(|&a, &b| area(b).total_cmp(&area(a)).then(a.cmp(&b)));
    let mut left = BUILT * room;
    let mut large = LARGE * left;
    let ordinary = houses.get(houses.len() / 2).map_or(0., |&l| area(l));
    let mut corners = CORNERS;
    let mut out = Vec::new();
    // The great buildings first, but none that would leave a small town no houses. The greatest always stands. The other two
    // are the town's own pick of the next four, and the rest of those stay away, so that not every city has the same three.
    let great = houses.len().min(3);
    if site.room.wide() && houses.len() > 40 {
        houses[1..5].rotate_left(site.tile % 4);
        houses.drain(3..5);
    }
    for &l in &houses[..great] {
        if area(l) < 0.6 * large {
            (left, large) = (left - area(l), large - area(l));
            corners -= lots[l].corners;
            out.push(l);
        }
    }
    let trees_in = |times: usize| trees.iter().map(|&l| lots[l].corners).sum::<usize>() * times;
    // Some towns are greener than others.
    let green = 0.5 + rnd(site.tile as i64, 1, 940) as f32;
    let times = ((green * room / 2500.).round() as usize).max(1);
    let times = (1..=times).rev().find(|&t| trees_in(t) < CORNERS / 5);
    corners -= times.map_or(0, trees_in);
    // Ordinary houses in a mixed order, each once before any comes again. Then the plainer ones, which cost less to draw.
    let mut rest = houses.split_off(great);
    rest.sort_by_key(|&l| (l * 7 + site.tile) % 31);
    let mut plain = rest.clone();
    plain.sort_by(|&a, &b| {
        let cost = |l: usize| lots[l].corners as f32 / area(l);
        cost(a).total_cmp(&cost(b))
    });
    plain.truncate(rest.len().div_ceil(2));
    for l in rest.into_iter().chain(plain.into_iter().cycle().take(400)) {
        if left <= 0. || corners < lots[l].corners {
            break;
        }
        if area(l) > 2.5 * ordinary {
            if area(l) > large {
                continue;
            }
            large -= area(l);
        }
        left -= area(l);
        corners -= lots[l].corners;
        out.push(l);
    }
    for _ in 0..times.unwrap_or(0) {
        out.extend(&trees);
    }
    out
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
    /// How much larger it stands than its look has it.
    pub large: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub places: Vec<Place>,
    planting: Vec<(&'static str, Place)>,
    /// The streets of beaten earth between the houses.
    lanes: Vec<Vec<[f32; 2]>>,
    pub walls: Option<Walls>,
    /// Whether its garrison stands in its middle, as a large town's does: the ground there is trodden.
    parade: bool,
    /// Whether it is an early town (`village.rs`): its ground is bare earth, and its houses keep their looks as it grows.
    pub early: bool,
    /// What it has besides, if it is a village.
    pub village: Option<village::Village>,
    /// What an early town has worn bare besides its lanes.
    worn: worn::Worn,
}

/// What a town has to fit.
#[derive(Clone, Copy)]
pub struct Site<'a> {
    pub tile: usize,
    /// How large its models stand.
    pub scale: f32,
    pub roads: u8,
    /// How large its Walls stand, if it has them or has them going up (`towns::walls`).
    pub walls: Option<f32>,
    pub room: Room<'a>,
}

/// The land a town may take, counted from the middle of its hex.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    /// How far it goes at the most.
    pub reach: f32,
    /// The sides of its hex it may not pass, a bit for each from the east clockwise.
    pub shut: u8,
    /// How far a place lies from the nearest water.
    pub dry: &'a dyn Fn([f32; 2]) -> f32,
}

impl Room<'_> {
    fn shut(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let sides = (0..6).filter(|e| self.shut >> e & 1 == 1);
        sides.map(|e| [(e as f32 * FRAC_PI_3).cos(), (e as f32 * FRAC_PI_3).sin()])
    }

    /// How far inside it a place lies, whatever the water does.
    fn inside(&self, [x, y]: [f32; 2]) -> f32 {
        let sides = self.shut().map(|[a, b]| 0.5 * HEX_W - a * x - b * y);
        sides.fold(self.reach - x.hypot(y), f32::min)
    }

    /// How far a place lies from its end or from the water.
    pub fn open(&self, at: [f32; 2]) -> f32 {
        (self.dry)(at).min(self.inside(at))
    }

    /// How far it goes in a direction, less so much at its end, whatever the water does.
    pub fn far(&self, [x, y]: [f32; 2], less: f32) -> f32 {
        let sides = self.shut().map(|[a, b]| a * x + b * y);
        let sides = sides.filter(|way| *way > 0.01);
        sides
            .map(|way| (0.5 * HEX_W - less) / way)
            .fold(self.reach - less, f32::min)
    }

    pub fn wide(&self) -> bool {
        wide(self.reach)
    }
}

/// The outline of the resting model in strips from the nose to the tail.
/// Keep the lowest point of each strip so a roof can fit under a high wing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wings {
    strips: [[f32; 2]; Self::COUNT],
    step: f32,
    pub heading: f32,
}

impl Wings {
    const COUNT: usize = 12;
    const LEAN: f32 = 2.; // Travel of a tip as the aircraft banks on the rod.

    pub fn of(pack: &Pack, base: super::models::Base) -> Self {
        let mut strips = [[0., f32::INFINITY]; Self::COUNT];
        let length = pack
            .corners
            .iter()
            .map(|c| c.position[1].abs())
            .fold(0., f32::max);
        let step = 2. * length * base.scale / Self::COUNT as f32;
        for corner in &pack.corners {
            let [x, y, z] = corner.position.map(|v| v * base.scale);
            // The stone and rod already have their own clearance.
            if z <= base.high * base.scale || x.hypot(y) <= base.radius {
                continue;
            }
            let strip = ((y / step + Self::COUNT as f32 / 2.) as usize).min(Self::COUNT - 1);
            let [span, low] = &mut strips[strip];
            *span = span.max(x.abs());
            *low = low.min(z - base.high * (base.scale - 1.));
        }
        Self {
            strips,
            step,
            heading: base.rest,
        }
    }

    fn meets(&self, p: &Place, [x, y]: [f32; 2], high: f32) -> bool {
        self.strips.iter().enumerate().any(|(i, &[span, low])| {
            if high + Self::LEAN < low {
                return false;
            }
            let along = (i as f32 + 0.5 - self.strips.len() as f32 / 2.) * self.step;
            let [dx, dy] = turned([0., along], self.heading);
            let strip = Place::new(0, [x + dx, y + dy], self.heading, [span, self.step / 2.]);
            p.meets(&strip, Self::LEAN)
        })
    }
}

/// Ground in a town that a piece takes, counted from the middle of the hex.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub at: [f32; 2],
    wide: f32,
    wings: Option<Wings>,
}

impl Taken {
    pub fn ground(at: [f32; 2], wide: f32) -> Self {
        Self {
            at,
            wide,
            wings: None,
        }
    }

    pub fn aircraft(at: [f32; 2], wide: f32, wings: Option<Wings>) -> Self {
        Self { at, wide, wings }
    }
}

/// How high on the ramp of a bridge the gateway of a walled town may stand.
const FOOT_OF_BRIDGE: f32 = 2.;

/// The ground under a gateway of the caravans so large, from the middle of its front and the way out of the town there.
pub fn under_gateway([x, y]: [f32; 2], turn: f32, large: f32) -> [Taken; 4] {
    let (sin, cos) = turn.sin_cos();
    [
        [-0.57f32, -1.13],
        [-0.57, 1.13],
        [-1.7, -1.13],
        [-1.7, 1.13],
    ]
    .map(|at| at.map(|v| v * large))
    .map(|[a, b]| Taken::ground([x + a * cos - b * sin, y + a * sin + b * cos], 1.3 * large))
}

/// The middle of that ground, and how far it goes.
pub fn gateway([x, y]: [f32; 2], turn: f32, large: f32) -> [f32; 3] {
    let far = 1.1 * large;
    [x - far * turn.cos(), y - far * turn.sin(), 0.]
}
pub const GATEWAY: f32 = 2.5;

/// Whether a town of this reach goes so far past the sides of its hex that a garrison outside it would stand in the next. The
/// corners of a small town's Walls go past them too, but their sides don't.
pub fn wide(reach: f32) -> bool {
    reach > crate::geom::HEX_SIZE
}

/// Half as wide as a road and its verge.
const ROAD: f32 = 3.1;
const LANE: f32 = 1.3;
/// How far the paving of a town without Walls goes from its middle.
const OPEN: f32 = 14.;
/// Room between two houses.
const APART: f32 = 0.45;
/// How near to the water a wall may stand.
const BANK: f32 = 1.6;
/// How far from the end of its room a town without Walls stops.
const EDGE: f32 = 1.;
/// The place in the middle of its hex where a large town's garrison stands. Only low houses stand there, and they make way when it
/// comes. A small town's garrison stands outside.
pub const PARADE: f32 = 11.5;
/// A building lower than this may stand on that place.
const LOW: f32 = 5.2;
/// How many places behind it a landmark tries, outward and across.
const BEHIND: [usize; 2] = [34, 21];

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
            large: 1.,
        }
    }

    /// The furthest corners of all that belongs to its lot, standing at this scale.
    fn reach(&self, lot: &Lot, scale: f32) -> [[f32; 2]; 16] {
        let [cos, sin] = self.way;
        lot.reach.map(|c| {
            let [x, y] = c.map(|v| v * scale);
            [
                self.at[0] + (cos * x - sin * y),
                self.at[1] + (sin * x + cos * y),
            ]
        })
    }

    pub fn corners(&self, more: f32) -> [[f32; 2]; 4] {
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

    /// Stand level on the highest ground under the lot, so the garden clears the slope.
    pub fn foot(&self, ground: &dyn Fn([f32; 2]) -> f32) -> f32 {
        self.corners(0.)
            .into_iter()
            .chain([self.at])
            .map(ground)
            .fold(0., f32::max)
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
            let [x, y, z] = c.position.map(|v| v * scale * self.large);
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

    /// Whether it stands on ground that something takes.
    pub fn under(&self, t: &Taken) -> bool {
        self.distance(t.at) < t.wide
    }

    /// Low houses fit under the wings. Towers on the city grid must clear the tips.
    pub fn under_piece(&self, t: &Taken, lots: &[Lot]) -> bool {
        let lot = &lots[self.lot];
        // The landmark stays on the skyline even when a wing reaches its lot. An Ancient temple has no room past the ring of a chariot
        // inside its Walls, so that ring lies over its lowest steps.
        let temple = lot.model == "temple" || classical::is_temple(lots, self.lot);
        let wide = if temple {
            t.wide.min(super::ON_FOOT)
        } else {
            t.wide
        };
        self.distance(t.at) < wide
            || (lot.kind != Some(Kind::Peak)
                && !temple
                && t.wings
                    .as_ref()
                    .is_some_and(|w| w.meets(self, t.at, lot.high)))
    }

    /// Whether all corners, edge midpoints and centre of this place stay clear of roads in neighbouring hexes.
    pub fn clear_of(&self, beyond: &impl Fn([f32; 2]) -> f32) -> bool {
        let c = self.corners(0.);
        let mids = [0, 1, 2, 3].map(|i| {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
        });
        c.iter()
            .chain(&mids)
            .chain([&self.at])
            .all(|&at| beyond(at) > ROAD)
    }

    /// How far a place lies from its walls, 0 inside them.
    fn distance(&self, at: [f32; 2]) -> f32 {
        let [x, y] = self.outside(at);
        x.hypot(y)
    }

    /// The same along its two sides.
    fn outside(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let ([x, y], [cos, sin]) = ([x - self.at[0], y - self.at[1]], self.way);
        // Turned back.
        let [a, b] = [cos * x + sin * y, cos * y - sin * x];
        [
            (a.abs() - self.half[0]).max(0.),
            (b.abs() - self.half[1]).max(0.),
        ]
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

/// Somewhere a lot could stand, what that costs, and the roads that would run through it.
struct Spot {
    place: Place,
    cost: f32,
    across: u8,
    /// How many of the town's places it is known to be clear of. Places only ever come, so none is asked about twice.
    clear: Cell<usize>,
}

/// What such a spot says once something stands there.
const TAKEN: usize = usize::MAX;

struct Mason<'a> {
    site: &'a Site<'a>,
    lots: &'a [Lot],
    square: [f32; 2],
    /// Every road that may come in, by its side.
    ways: [[Place; 3]; 6],
    /// The most its Walls may take in, if it has them.
    walls: Option<Walls>,
    /// The bays in the edge of a large town without Walls (`bays`), shallower than a late city's: its houses need the room.
    edge: Option<[f32; 2]>,
    /// The greens of a large town, where only trees stand: the middle of each, and how far it goes.
    greens: Vec<([f32; 2], f32)>,
    /// What is spoken for.
    places: Vec<Place>,
}

/// How far a large city goes in the direction of a place, against its whole reach: two waves round it, each from its own start,
/// so that no two have one outline and none is round.
fn bays([x, y]: [f32; 2], [one, two]: [f32; 2]) -> f32 {
    let a = y.atan2(x);
    1. - 0.1 * (1. + (2. * a + one).sin()) - 0.06 * (1. + (3. * a + two).sin())
}

impl<'a> Mason<'a> {
    fn new(lots: &'a [Lot], site: &'a Site<'a>) -> Self {
        let middle = square(site.tile);
        let walls = |large| Walls::mark_out(site.tile, large, &site.room);
        Mason {
            site,
            lots,
            square: middle,
            ways: std::array::from_fn(|e| stretches(middle, e)),
            walls: site.walls.map(walls),
            edge: None,
            greens: Vec::new(),
            places: Vec::new(),
        }
    }

    fn dice(&self, salt: i64, n: usize) -> f32 {
        rnd(self.site.tile as i64, n as i64, 940 + salt) as f32
    }

    /// Whether a lot can stand here: on dry ground, inside the town's room or its Walls, and, unless it is low, off the middle of a
    /// large town.
    fn room(&self, p: &Place) -> bool {
        let site = self.site;
        // Quick to tell for most.
        if self.walls.as_ref().is_some_and(|w| !w.holds(p.at)) {
            return false;
        }
        let within = match &self.walls {
            Some(walls) => self.reach(p).into_iter().all(|c| walls.holds(c)),
            None => p.corners(0.).into_iter().all(|c| {
                let far = self
                    .edge
                    .map_or(f32::MAX, |e| site.room.reach * (0.3 + 0.7 * bays(c, e)));
                site.room.inside(c) > EDGE && c[0].hypot(c[1]) < far
            }),
        };
        let built = |&(at, far): &([f32; 2], f32)| p.distance(at) < far;
        within
            && !(self.lots[p.lot].house && self.greens.iter().any(built))
            && (!site.room.wide()
                || p.distance([0.; 2]) > PARADE
                || self.lots[p.lot].high * site.scale < LOW)
            && (p.corners(0.).iter().chain([&p.at])).all(|&c| (site.room.dry)(c) > BANK)
    }

    /// How often a building here would make way in a large town: 0 if no piece ever needs its ground. One on the next hex counts
    /// for little, and one unit alone in the town, the usual garrison, for much.
    fn in_the_way(&self, p: &Place) -> f32 {
        if !self.site.room.wide() {
            return 0.;
        }
        let [own, beside] = super::Garrison::ever_takes().each_ref().map(|all| {
            let need = all.iter().filter(|(t, _)| p.under(t));
            need.map(|(_, times)| times).sum::<f32>()
        });
        let alone = p.distance([0.; 2]) < super::WIDEST;
        own + 0.01 * beside + if alone { 40. } else { 0. }
    }

    /// Places for the landmark of a large town: behind the garrison's, seen from the south, so that it hides nobody there. The
    /// nearest come first, to the left and the right in turn.
    fn behind(&self) -> impl Iterator<Item = [f32; 2]> {
        let first = (4. * self.dice(30, 1)) as usize;
        (0..BEHIND[0] * BEHIND[1]).map(move |k| {
            let (out, k) = (k / BEHIND[1], k % BEHIND[1]);
            let (out, off) = (18.6 + 0.5 * out as f32, 0.06 * k.div_ceil(2) as f32);
            let left = (k + first).is_multiple_of(2);
            let side = -0.5 * PI + if left { off } else { -off };
            [out * side.cos(), out * side.sin()]
        })
    }

    /// Places all round a large town, for when the land behind it is closed: from its back to its front.
    fn around(&self) -> impl Iterator<Item = [f32; 2]> {
        let reach = self.site.room.reach;
        (0..53).flat_map(move |k: usize| {
            let off = 0.06 * k as f32;
            let outs = (0..)
                .map(|n| 18.6 + n as f32)
                .take_while(move |&out| out < reach);
            outs.flat_map(move |out| {
                [off, -off].map(|off| {
                    let side = -0.5 * PI + off;
                    [out * side.cos(), out * side.sin()]
                })
            })
        })
    }

    /// The best place for a landmark by what each costs, and what it gave besides. A cost of 1 is one piece it makes way for.
    fn best<T>(&self, cost: impl Fn([f32; 2]) -> Option<(f32, T)>) -> Option<(f32, T)> {
        let behind = least(self.behind().filter_map(&cost));
        if behind.as_ref().is_some_and(|best| best.0 < 1.) {
            return behind;
        }
        let around = self.around().filter_map(&cost);
        least(behind.into_iter().chain(around))
    }

    /// The best of those for a building off these roads: where it makes way for the fewest pieces, then where no road may come.
    fn landmark(&self, lot: usize, roads: u8, but: Option<&Place>) -> Option<Place> {
        let half = self.lots[lot].half.map(|h| h * self.site.scale);
        // Its front looks to the square, more or less.
        let turn = 0.6 * (self.dice(28, 0) - 0.5);
        let turns = [0., 0.25, -0.25, 0.5, -0.5, 0.8, -0.8].map(|t| turn + t);
        let open = |p: &Place| {
            self.across(p) & roads == 0
                && self.room(p)
                && but.is_none_or(|other| !other.meets(p, APART))
        };
        let cost = |p: &Place| self.in_the_way(p) + if self.across(p) > 0 { 0.6 } else { 0. };
        let at = |at: [f32; 2]| {
            let all = turns.map(|t| Place::new(lot, at, t, half)).into_iter();
            let all = all.filter(open).map(|p| (cost(&p), p));
            least(all)
        };
        self.best(at).map(|b| b.1)
    }

    /// The furthest corners of all that belongs to a lot here.
    fn reach(&self, p: &Place) -> [[f32; 2]; 16] {
        p.reach(&self.lots[p.lot], self.site.scale)
    }

    /// Whether it is clear of its neighbours there.
    fn clear(&self, p: &Place, apart: f32) -> bool {
        !self.places.iter().any(|o| o.meets(p, apart))
    }

    /// The same for a spot, which remembers.
    fn still_clear(&self, spot: &Spot) -> bool {
        let new = &self.places[spot.clear.get()..];
        let clear = !new.iter().any(|o| o.meets(&spot.place, APART));
        spot.clear
            .set(if clear { self.places.len() } else { TAKEN });
        clear
    }

    /// The roads that would run through a lot, if they came.
    fn across(&self, p: &Place) -> u8 {
        (0..6).filter(|&e| self.runs(p, e)).map(|e| 1 << e).sum()
    }

    fn runs(&self, p: &Place, e: usize) -> bool {
        self.ways[e].iter().any(|w| w.meets(p, 0.))
    }
}

/// The one of these that a roll from 0 to 1 falls on. `rnd` is always less than 1, but as an `f32` it can round up to it.
fn pick<T>(all: &[T], roll: f32) -> &T {
    &all[((roll * all.len() as f32) as usize).min(all.len() - 1)]
}

/// The first of those that cost the least. It stops at one that costs nothing.
fn least<T>(all: impl Iterator<Item = (f32, T)>) -> Option<(f32, T)> {
    let mut best: Option<(f32, T)> = None;
    for one in all {
        if one.0 <= 0. {
            return Some(one);
        }
        if best.as_ref().is_none_or(|b| one.0 < b.0) {
            best = Some(one);
        }
    }
    best
}

/// Every road that can come.
const ALL: u8 = 63;

/// Place a square piece beside the roads when any road reaches the square, still near the middle of the town.
/// Returns `None` if no clean spot fits.
#[allow(clippy::too_many_arguments)]
pub(super) fn beside_square(
    lot: usize,
    half: [f32; 2],
    tile: usize,
    middle: [f32; 2],
    ways: &[[Place; 3]; 6],
    roads: u8,
    clear: impl Fn(&Place) -> bool,
    off_lanes: impl Fn(&Place) -> bool,
) -> Option<Place> {
    let max_half = half[0].max(half[1]);
    let start = (rnd(tile as i64, 0, 941) * 24.) as usize;
    let off_roads =
        |p: &Place| (0..6).all(|e| roads >> e & 1 == 0 || !ways[e].iter().any(|w| w.meets(p, 0.)));
    let try_pass = |need_off_lanes: bool| {
        for ring in 0..12 {
            let far = ROAD + max_half + 0.35 + 0.7 * ring as f32;
            for step in 0..24 {
                let a = ((start + step) % 24) as f32 * TAU / 24.;
                let at = [middle[0] + far * a.cos(), middle[1] + far * a.sin()];
                let place = Place::new(lot, at, 0., half);
                if clear(&place) && (!need_off_lanes || off_lanes(&place)) && off_roads(&place) {
                    return Some(place);
                }
            }
        }
        None
    };
    try_pass(true).or_else(|| try_pass(false))
}

/// The stretches of a road, each as a long thin house: the two in its hex, and the one before them in the next hex, which
/// bends a little already.
fn stretches(square: [f32; 2], e: usize) -> [Place; 3] {
    let way = road(square, e);
    let [x, y] = way[0];
    let out = [1.27 * x, 1.27 * y];
    let turn = y.atan2(x);
    let before = Place::new(0, out, turn, [0.27 * 0.5 * HEX_W, ROAD + 1.2]);
    let [a, b] = [0, 1].map(|k| {
        let ([ax, ay], [bx, by]) = (way[k], way[k + 1]);
        Place::new(
            0,
            [0.5 * (ax + bx), 0.5 * (ay + by)],
            (ay - by).atan2(ax - bx),
            [0.5 * (ax - bx).hypot(ay - by) + ROAD, ROAD],
        )
    });
    [a, b, before]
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
    if streets(lots) {
        return grid::plan(lots, chosen, site);
    }
    let chosen = &filled(lots, chosen, site)[..];
    let reach = site.room.reach;
    let mut town = Mason::new(lots, site);
    let half = |lot: usize| lots[lot].half.map(|h| h * site.scale);
    let area = |lot: usize| 4. * half(lot)[0] * half(lot)[1];
    // The landmark of a large town takes its place before anything else, and one for when a road comes through that.
    let greatest = chosen.iter().copied().filter(|&l| lots[l].house);
    let greatest = greatest.max_by(|&a, &b| area(a).total_cmp(&area(b)).then(b.cmp(&a)));
    let greatest = greatest.filter(|_| site.room.wide());
    let mark = greatest.and_then(|lot| town.landmark(lot, 0, None));
    let spare = mark.filter(|p| town.across(p) > 0).and_then(|p| {
        let next = |roads| town.landmark(p.lot, roads, Some(&p));
        next(ALL).or_else(|| next(town.across(&p)))
    });
    if site.room.wide() {
        // No bay lies behind its middle, where its landmark stands, and no green is on that.
        let mut edges = (0..99).map(|n| [0, 1].map(|k| town.dice(23, 2 * n + k) * TAU));
        town.edge = edges.find(|&edge| bays([0., -1.], edge) > 0.93);
        // One to three, so that no large town is one even spread of roofs.
        let green = |n: usize| {
            let (a, far) = (
                town.dice(24, n) * TAU,
                reach * (0.5 + 0.35 * town.dice(25, n)),
            );
            let green = [far * a.cos(), far * a.sin()];
            let wide = 3.5 + 3.5 * town.dice(26, n);
            let near = |p: &Place| p.distance(green) < wide;
            let across = mark.iter().chain(&spare).any(near);
            (green.map(|v| if across { -v } else { v }), wide)
        };
        town.greens = (0..1 + (3. * town.dice(27, 0)) as usize)
            .map(green)
            .collect();
    }
    let built: f32 = chosen
        .iter()
        .filter(|&&l| lots[l].house)
        .map(|&l| area(l))
        .sum();
    // Its main street runs from about one side of the hex to about another, never straight back. A lesser one leaves it.
    let first = town.dice(0, 0) * TAU;
    let across = PI + 0.9 * (town.dice(1, 0) - 0.5);
    let long = (1.15 * built.sqrt()).clamp(9., reach - 6.);
    let bend = 5. * (town.dice(2, 0) - 0.5);
    let main = lane(first, first + across, long, bend);
    let aside = first + across * (0.35 + 0.3 * town.dice(3, 0));
    let side = lane(aside, aside + PI, 0.8 * long, 0.);
    let side = side[..=12].to_vec();
    let [sx, sy] = town.square;
    let mut lanes = vec![main, side];
    if site.room.wide() {
        // A large town has a second lesser street, on the other side, and one along either side of the main one.
        let back = first + across + (TAU - across) * (0.35 + 0.3 * town.dice(3, 1));
        lanes.push(lane(back, back + PI, 0.8 * long, 0.)[..=12].to_vec());
        for (k, off) in [-1., 1.].into_iter().enumerate() {
            let off = off * reach * (0.42 + 0.08 * town.dice(3, 2 + k));
            let beside = lane(first, first + PI, 0.8 * long, 0.4 * bend);
            let [x, y] = [-off * first.sin(), off * first.cos()];
            lanes.push(beside.iter().map(|[a, b]| [a + x, b + y]).collect());
        }
    }
    let mut lanes: Vec<Vec<[f32; 2]>> = (lanes.iter())
        .map(|way| way.iter().map(|[x, y]| [x + sx, y + sy]).collect())
        .collect();
    // They end at the landmark.
    for place in mark.iter().chain(&spare) {
        for way in &mut lanes {
            let parts = way.split(|&at| place.distance(at) < 2. * LANE);
            *way = parts.max_by_key(|part| part.len()).unwrap().to_vec();
        }
        lanes.retain(|way| way.len() > 1);
    }

    let mut order: Vec<usize> = chosen.to_vec();
    order.sort_by(|&a, &b| {
        let rank = |l: usize| (lots[l].house, area(l));
        let ((ha, aa), (hb, ab)) = (rank(a), rank(b));
        hb.cmp(&ha).then(ab.total_cmp(&aa)).then(a.cmp(&b))
    });
    // What stood on the square stays there.
    let on_square = |l: usize| !lots[l].house && lots[l].from < 3.5 && area(l) < 14.;
    let square = order.iter().copied().find(|&l| on_square(l));
    if let Some(lot) = square.filter(|_| !site.room.wide()) {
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
        greens: town.greens.clone(),
        ..town
    };
    let spot = |place: Place, n: usize| Spot {
        cost: far(place.at) + 2.2 * land.dice(9, n),
        across: land.across(&place),
        clear: Cell::new(0),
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
    // Places all over the town's room, each with the way of the street nearest to it and how far off that is. A house there
    // turns as the street does, or it would look dropped.
    let gaps: OnceCell<Vec<([f32; 2], f32, f32)>> = OnceCell::new();
    let gap = |k: usize| {
        let (a, out) = (land.dice(19, k) * TAU, reach * land.dice(20, k).sqrt());
        let at = [out * a.cos(), out * a.sin()];
        let steps = lanes.iter().flat_map(|way| way.windows(2));
        let steps = steps.map(|s| (from_line(at, s[0], s[1]), s));
        let (far, s) = steps.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let way = (s[1][1] - s[0][1]).atan2(s[1][0] - s[0][0]);
        (far > LANE).then_some((at, way, far))
    };
    let anywhere = |lot: usize| {
        let gaps = gaps.get_or_init(|| {
            (0..(0.5 * reach * reach) as usize)
                .filter_map(gap)
                .collect()
        });
        let own = half(lot);
        let tries = gaps.iter().enumerate().filter_map(|(k, &(at, way, far))| {
            let n = 10_000 * lot + 5000 + k;
            if far < LANE + own[0].min(own[1]) {
                return None;
            }
            let quarter = (4. * land.dice(21, n)).floor() * 0.5 * PI;
            let turn = way + quarter + 0.2 * (land.dice(22, n) - 0.5);
            let place = Place::new(lot, at, turn, own);
            land.room(&place).then(|| spot(place, n))
        });
        tries.collect::<Vec<Spot>>()
    };
    let spots_of: Vec<[OnceCell<Vec<Spot>>; 2]> = lots.iter().map(|_| Default::default()).collect();
    // The best place clear of these roads, along a lane if there is one. `dear` is what a place costs besides.
    let seek = |town: &Mason, lot: usize, roads: u8, dear: &dyn Fn(&Spot) -> f32| {
        let best = |spots: &[Spot]| {
            let mut best: Option<(f32, Place)> = None;
            for spot in spots
                .iter()
                .filter(|s| s.across & roads == 0 && s.clear.get() != TAKEN)
            {
                let cost = spot.cost + dear(spot);
                if best.is_none_or(|(least, _)| cost < least) && town.still_clear(spot) {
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
    // A large town's landmark has its place already.
    if let Some(place) = mark {
        let mut own = vec![place];
        own.extend(spare);
        town.places.extend(&own);
        spots.push(own);
    }
    for (nth, &lot) in houses[..great].iter().enumerate().skip(spots.len()) {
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
    if site.walls.is_some() {
        // Inside Walls room is dear, so no more of it is kept for later. The gaps fill with small houses, some of them alike.
        let own: usize = chosen.iter().map(|&l| lots[l].corners).sum();
        let mut left = CORNERS.saturating_sub(own);
        for nth in 0..houses.len() {
            let small = houses.len().div_ceil(2);
            let lot = houses[houses.len() - 1 - nth % small];
            if left < lots[lot].corners {
                break;
            }
            let place = seek(&town, lot, 0, &ways(1.));
            left -= place.map_or(0, |p| lots[p.lot].corners);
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
        town.walls = Some(walls.round(&all, &site.room));
    }
    // Trees stand behind the houses and in the gaps.
    let first: Vec<Place> = (spots.iter().filter_map(|own| own.first().copied())).collect();
    for (nth, &lot) in trees.iter().enumerate() {
        let own = half(lot);
        let reach = own[0].hypot(own[1]);
        let spot = (0..70).find_map(|k| {
            let n = 100 * nth + k;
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
    let centre = town
        .places
        .first()
        .filter(|p| Some(p.lot) == square)
        .copied()
        .and_then(|old| {
            if site.roads == 0 {
                return Some(old);
            }
            let max_half = old.half[0].max(old.half[1]);
            beside_square(
                old.lot,
                old.half,
                site.tile,
                town.square,
                &town.ways,
                site.roads,
                |p| {
                    town.room(p)
                        && !town.places[1..].iter().any(|o| o.meets(p, APART))
                        && !blocks.iter().any(|(_, b)| b.meets(p, APART))
                },
                |p| lanes.iter().all(|w| from_way(p.at, w) > LANE + max_half),
            )
        });
    let new = blocks.iter().filter(|(way, _)| way & site.roads != 0);
    let new = new.map(|(_, place)| place).filter(stands);
    let places = centre
        .into_iter()
        .chain(left.copied())
        .chain(new.copied())
        .collect();
    Plan {
        places,
        lanes,
        walls: town.walls,
        parade: site.room.wide(),
        early: false,
        village: None,
        worn: Default::default(),
        planting: Vec::new(),
    }
}

impl Plan {
    /// Remove any building, tree, planting or garden that stands on a bent road in a neighbouring hex.
    /// Walls and every other building keep their exact place.
    pub fn clear_beyond(&mut self, beyond: impl Fn([f32; 2]) -> f32) {
        self.places.retain(|p| p.clear_of(&beyond));
        self.planting.retain(|(_, p)| p.clear_of(&beyond));
        if let Some(village) = &mut self.village {
            village.gardens.retain(|g| g.bed.clear_of(&beyond));
        }
    }

    /// A number for each of its places, by its lot and how many of the same stand before it: a town that has grown keeps those
    /// it had, as many of each as there were.
    pub fn numbers(&self) -> Vec<usize> {
        let mut many = BTreeMap::new();
        let next = |p: &Place| {
            let n = many.entry(p.lot).or_insert(0);
            *n += 1;
            p.lot + 1000 * (*n - 1)
        };
        self.places.iter().map(next).collect()
    }

    /// How much of a place is paved, 0 to 1: the open ways between the houses, not up to their doors and never past the Walls. A
    /// town without Walls is paved about its middle.
    pub fn paved(&self, at: [f32; 2]) -> f32 {
        if self.village.is_some() {
            return 0.;
        }
        let depth = match &self.walls {
            Some(walls) => -walls.outside(at),
            None => OPEN - at[0].hypot(at[1]),
        };
        let square = self.parade.then(|| at[0].hypot(at[1]) - PARADE);
        let ways =
            (self.lanes.iter().map(|way| from_way(at, way) - LANE)).chain([self.off_worn(at)]);
        // Most places lie outside or off the ways, and need no look at the houses.
        let mut paved = smooth(0.8, 3., depth);
        if paved > 0. {
            paved *= 1. - smooth(0.2, 2.4, ways.chain(square).fold(f32::MAX, f32::min));
        }
        if paved > 0. {
            paved *= smooth(0.2, 1.4, self.houses(at));
        }
        paved
    }

    /// How much farther out the gateway of the caravans has to stand than this place on a road out of the town: past the last
    /// house beside the road and out among the outer houses, or in the wall. It is less than 0 where a bridge begins, which
    /// lifts the road this much here. Only a wall close to the water has its gateway on the foot of the bridge.
    pub fn edge(&self, at: [f32; 2], lift: f32, large: f32) -> f32 {
        match &self.walls {
            None if lift > 0. => -1.,
            Some(_) if lift > FOOT_OF_BRIDGE => -1.,
            Some(walls) => (caravans::WALL * large - walls.outside(at)).max(0.),
            None if self.houses(at) < caravans::WIDE * large => caravans::DEEP * large,
            None => {
                let far = self.places.iter().map(|p| p.at[0].hypot(p.at[1]));
                (0.85 * far.fold(0., f32::max) - at[0].hypot(at[1])).max(0.)
            }
        }
    }

    /// How far a place, counted from the hex's middle, lies from the nearest house.
    fn houses(&self, at: [f32; 2]) -> f32 {
        // Most houses lie too far off to one side already, and need no more working out.
        let nearer = |near: f32, p: &Place| match p.outside(at) {
            [x, y] if x.max(y) >= near => near,
            [x, y] => near.min(x.hypot(y)),
        };
        self.places.iter().fold(f32::MAX, nearer)
    }

    /// How far a place, counted from the hex's middle, lies from the town's trodden ground, 0 or less on it.
    pub fn distance(&self, at: [f32; 2]) -> f32 {
        if let Some(own) = &self.village {
            return self.in_village(own, at);
        }
        let mut house = self.houses(at);
        // Inside the Walls of an early town no grass is left between its houses.
        if self
            .walls
            .as_ref()
            .is_some_and(|w| self.early && w.outside(at) < 0.)
        {
            house = (0.35 * house).min(2.2);
        }
        // A lane is lost in the grass a little past the last house.
        let lanes = self.lanes.iter().filter(|_| house < 5.);
        let lanes = lanes.map(|way| from_way(at, way) - LANE);
        // Nothing grows close under the wall.
        let foot = (self.walls.iter()).map(|w| w.outside(at).abs() - 1.4);
        let square = self.parade.then(|| at[0].hypot(at[1]) - PARADE);
        let all = lanes.chain(foot).chain(square).chain([self.off_worn(at)]);
        all.fold(house - 1.2, f32::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::bridges::{self, Bridge};
    use crate::board::land::{Land, Yard};
    use crate::board::models::reach_down;
    use crate::board::{flags, pack, scatter, towns};
    use crate::{geom, noise};

    const LOOKS: [(&str, usize, u32); 12] = [
        ("ancient", 0, 1),
        ("ancient-town", 1, 4),
        ("classical-city", 1, 13),
        ("medieval-metropolis", 2, 4),
        ("medieval-metropolis", 2, 13),
        ("renaissance-town", 3, 1),
        ("renaissance-city", 3, 8),
        ("machine", 4, 4),
        ("machine", 5, 13),
        ("world-war", 6, 13),
        ("modern", 7, 8),
        ("future", 8, 13),
    ];

    fn town(look: &str) -> Vec<Lot> {
        lots(&Pack::read(&pack::files(&towns::pack(look))).unwrap()).unwrap()
    }

    fn of(lots: &[Lot], (_, age, people): (&str, usize, u32), site: &Site) -> Plan {
        if age == 1 && people >= 8 {
            return classical::plan(lots, people as u8, site);
        }
        if let Some(people) = village::people(age, people) {
            return village::plan(lots, people, towns::ground(age), site);
        }
        if age == towns::MEDIEVAL {
            return medieval::plan(lots, site, towns::size(people));
        }
        plan(lots, &towns::chosen(lots, age, people), site)
    }

    fn greatest(lots: &[Lot], (_, age, people): (&str, usize, u32)) -> Option<usize> {
        // The temple is the permanent Classical landmark. Its theatre has a
        // wider unscaled lot but can give way to an aircraft behind two units.
        if age == 1 && people >= 8 {
            let name = classical::TEMPLE;
            return lots.iter().position(|l| l.model == name);
        }
        // A village has no temple yet.
        if village::people(age, people).is_some_and(|people| people < 8) {
            return lots.iter().position(|l| l.model == "hall");
        }
        let size = |l: usize| lots[l].half[0] * lots[l].half[1];
        let houses = towns::chosen(lots, age, people).into_iter();
        houses
            .filter(|&l| lots[l].house)
            .max_by(|&a, &b| size(a).total_cmp(&size(b)))
    }

    fn site<'a>(
        lots: &[Lot],
        tile: usize,
        (look, age, people): (&str, usize, u32),
        roads: u8,
        dry: &'a dyn Fn([f32; 2]) -> f32,
    ) -> Site<'a> {
        Site {
            tile,
            scale: scale(lots, towns::houses(look)),
            roads,
            walls: None,
            room: Room {
                reach: towns::reach(age, people, false),
                // Some towns have a side or two that they may not pass.
                shut: [0, 0b1, 0b11000][tile % 3],
                dry,
            },
        }
    }

    /// The same site for a town of this many people with Walls.
    fn walled<'a>((look, age, people): (&str, usize, u32), site: Site<'a>) -> Site<'a> {
        Site {
            walls: Some(towns::walls(look)),
            room: Room {
                reach: towns::reach(age, people, true),
                ..site.room
            },
            ..site
        }
    }

    /// On this hex a walled village draws a roll that is 1 as an `f32`.
    #[test]
    fn a_roll_that_rounds_up_to_one_picks_the_last() {
        let roll = rnd(2050, 1_000_393, 2017) as f32;
        assert_eq!(roll, 1.);
        assert_eq!(*pick(&[3, 4, 5], roll), 5);
        assert_eq!(*pick(&[3, 4, 5], 0.), 3);
        for people in [1, 4, 8, 13, 20] {
            let look = (towns::look(0, people), 0, people);
            let lots = town(look.0);
            for (ringed, roads) in [(false, 0), (true, 0), (true, 0b1001)] {
                let own = site(&lots, 2050, look, roads, &|_| f32::MAX);
                let site = if ringed { walled(look, own) } else { own };
                assert!(!of(&lots, look, &site).places.is_empty());
            }
        }
    }

    #[test]
    fn no_house_stands_in_another_or_in_a_road_or_the_water() {
        let river = |[_, y]: [f32; 2]| 24. - y;
        for look in LOOKS {
            let lots = town(look.0);
            for (tile, roads) in [(3, 0), (40, 0b1), (77, 0b1001), (512, 0b10110), (9, 63)] {
                let site = site(&lots, tile, look, roads, &river);
                let plan = of(&lots, look, &site);
                let houses = |p: &&Place| lots[p.lot].house;
                let all = if look.1 == 1 && look.2 >= 8 {
                    classical::minimum(look.2)
                } else if streets(&lots) || plan.village.is_some() || look.1 == towns::MEDIEVAL {
                    let room = Room {
                        shut: 0,
                        dry: &|_| f32::MAX,
                        ..site.room
                    };
                    let all = of(
                        &lots,
                        look,
                        &Site {
                            room,
                            roads: 0,
                            ..site
                        },
                    );
                    all.places.iter().filter(houses).count()
                } else {
                    let chosen = filled(&lots, &towns::chosen(&lots, look.1, look.2), &site);
                    chosen.iter().filter(|&&l| lots[l].house).count()
                };
                let stand = plan.places.iter().filter(houses).count();
                // The river and a shut side leave it less room than it is meant to fill.
                let reach = site.room.reach;
                let grid =
                    (0..400).map(|k| [k % 20, k / 20].map(|v| reach * (0.1 * v as f32 - 0.95)));
                let (own, open): (Vec<_>, Vec<_>) = grid
                    .filter(|[x, y]| x.hypot(*y) < reach)
                    .map(|at| ((), site.room.open(at) > 2.))
                    .unzip();
                let share = open.iter().filter(|o| **o).count() as f32 / own.len() as f32;
                assert!(
                    stand as f32
                        >= share
                            * all as f32
                            * if roads.count_ones() < 3 && !streets(&lots) {
                                0.6
                            } else {
                                0.3
                            },
                    "{look:?} {roads:b}: {stand} of {all}"
                );
                for (n, p) in plan.places.iter().enumerate() {
                    let others = &plan.places[..n];
                    // The plots of one block touch.
                    let apart = if streets(&lots) { -0.01 } else { 0. };
                    assert!(!others.iter().any(|o| o.meets(p, apart)), "{look:?} {tile}");
                    for c in p.corners(0.) {
                        assert!(site.room.inside(c) > EDGE - 0.01 && river(c) > BANK);
                        if roads != 0 && (lots[p.lot].house || lots[p.lot].from < 3.5) {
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

    /// What fills the gaps, in so many tries at a time.
    fn gaps(
        plan: &Plan,
        small: &[fill::Small],
        site: &Site,
        tries: usize,
        beyond: impl Fn([f32; 2]) -> f32,
    ) -> Vec<(usize, Place)> {
        let mut own = fill::Filling::new(plan, small.to_vec(), site.scale);
        while !own.go_on(plan, site, tries) {}
        own.standing(plan, beyond, &[])
    }

    /// What a near view adds stays off everything a player reads: houses, lanes, roads, the wall and the water.
    #[test]
    fn what_fills_the_gaps_keeps_clear_of_all_that_stands() {
        let river = |[_, y]: [f32; 2]| 24. - y;
        let fine = Pack::read(&pack::files("town-ancient-close")).unwrap();
        let small = fill::small(&fine).unwrap();
        let (mut street, mut on_roads) = (0, 0);
        for look in &LOOKS[..1] {
            let lots = town(look.0);
            for people in towns::SIZES {
                let look = (look.0, look.1, people);
                for (tile, roads) in [
                    (3, 0),
                    (40, 0b1),
                    (77, 0b1001),
                    (105, 63),
                    (512, 0b10110),
                    (9, 63),
                ] {
                    // Each of its roads bends over a hill in the next hex.
                    let next: Vec<_> = (0..6)
                        .filter(|e| roads >> e & 1 == 1)
                        .filter_map(|e| {
                            let back = (e + 3) % 6;
                            let bend = 1 << back | 1 << ((back + 4) % 6);
                            let t = noise::neighbor_index(tile, e, 48, 48)?;
                            let at = gate(e).map(|v| 2. * v);
                            Some((at, bend, scatter::strays(t, bend, true)))
                        })
                        .collect();
                    let beyond = |[x, y]: [f32; 2]| {
                        let far = next
                            .iter()
                            .map(|([a, b], road, strays): &([f32; 2], u8, _)| {
                                scatter::from_road([x - a, y - b], *road, *strays)
                            });
                        far.fold(f32::MAX, f32::min)
                    };
                    let open = site(&lots, tile, look, roads, &river);
                    let shut = walled(look, site(&lots, tile, look, roads, &river));
                    for site in [open, shut] {
                        let plan = of(&lots, look, &site);
                        let new = gaps(&plan, &small, &site, usize::MAX, beyond);
                        // However many tries there are in a part.
                        assert_eq!(new, gaps(&plan, &small, &site, 700, beyond));
                        // All keep the number they have where no road is near.
                        let all = gaps(&plan, &small, &site, usize::MAX, |_| f32::MAX);
                        assert!(new.iter().all(|own| all.contains(own)));
                        on_roads += all.len() - new.len();
                        let new: Vec<Place> = new.into_iter().map(|(_, p)| p).collect();
                        street += new.iter().filter(|p| small[p.lot].street).count();
                        // Six roads leave the smallest villages hardly a gap.
                        let most = plan.places.len();
                        assert!(
                            look.1 == 0 && most < 14 || new.len() > most / 3,
                            "{look:?}: {}",
                            new.len()
                        );
                        // Over a side of the hex without Walls, no further than today's houses.
                        for e in (0..6).filter(|_| plan.walls.is_none()) {
                            let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                            let far = |all: &[Place], least: f32| {
                                let corners = all.iter().flat_map(|p| p.corners(0.));
                                corners.fold(least, |far, [x, y]| far.max(cos * x + sin * y))
                            };
                            let today = far(&plan.places, 0.5 * HEX_W);
                            assert!(far(&new, 0.) <= today + 0.001, "{look:?}, side {e}");
                        }
                        for (n, p) in new.iter().enumerate() {
                            let others = plan.places.iter().chain(&new[..n]);
                            assert!(!others.into_iter().any(|o| o.meets(p, 0.)));
                            for c in p.corners(0.) {
                                assert!(site.room.inside(c) > EDGE - 0.01 && river(c) > BANK);
                                assert!(from_roads(c, square(tile), roads) > ROAD - 0.01);
                                assert!(beyond(c) > ROAD, "{look:?} {tile}");
                                assert!(plan.walls.as_ref().is_none_or(|w| w.holds(c)));
                            }
                        }
                    }
                }
            }
        }
        // Carts, wells and trees on open ground, in all these towns.
        eprintln!("{street} on open ground, {on_roads} gone from roads");
        assert!(street > 80 && on_roads > 0, "{street} {on_roads}");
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
                        let all = |look: (&str, usize, u32)| -> Vec<Plan> {
                            (0..64)
                                .map(|roads| {
                                    let own = site(&lots, tile, look, roads, &dry);
                                    let site = if walled {
                                        super::tests::walled(look, own)
                                    } else {
                                        own
                                    };
                                    of(&lots, look, &site)
                                })
                                .collect()
                        };
                        let plans = all(look);
                        let full = if look.1 == 0 {
                            all((look.0, 0, 20))
                        } else {
                            vec![]
                        };
                        for (roads, e) in (0..64).flat_map(|roads| (0..6).map(move |e| (roads, e)))
                        {
                            let [a, b] = [roads, roads | 1 << e].map(|r| &plans[r].places);
                            let way = stretches(square(tile), e);
                            // A road through the Classical hall moves it to the
                            // one spare site. Only houses on that site give way.
                            let hall = "town-16";
                            let shifted = |q: &Place| {
                                look.1 == 1
                                    && look.2 >= 8
                                    && lots[q.lot].model == hall
                                    && !a.contains(q)
                                    && a.iter().any(|old| {
                                        old.lot == q.lot && way.iter().any(|w| w.meets(old, 0.))
                                    })
                            };
                            // Trees and houses alike.
                            for p in a.iter().filter(|p| !b.contains(p)) {
                                // The tree by a village house goes with it, and so may one that only came because of other roads.
                                // Or a great building needs its ground, whose first place the road took, also one that comes later.
                                let moved = |q: &&Place| {
                                    ["hall", "temple", "palace"].contains(&&*lots[q.lot].model)
                                        && !a.contains(q)
                                        && q.meets(p, 0.3)
                                };
                                let hit = way.iter().any(|w| w.meets(p, 0.))
                                    || look.0 == "classical-city"
                                        && p.reach(
                                            &lots[p.lot],
                                            scale(&lots, towns::houses(look.0)) * p.large,
                                        )
                                        .iter()
                                        .any(|&at| from_way(at, &road(square(tile), e)) <= 1.9)
                                    || b.iter().any(|q| shifted(q) && q.meets(p, 0.))
                                    || look.1 == 0
                                        && (!lots[p.lot].house
                                            || !plans[0].places.contains(p)
                                            || full[roads | 1 << e]
                                                .places
                                                .iter()
                                                .any(|q| moved(&q)));
                                assert!(hit, "{look:?} {tile} {walled} {roads:06b} {e}: {p:?}");
                            }
                            // In an early town others come for it, by a path and beside the road, as many as it had or fewer. A few more
                            // stand there when the hall or the temple moves and leaves its ground to houses.
                            let more = if look.1 == 0 { 3 } else { 2 };
                            let homes =
                                |p: &[Place]| p.iter().filter(|p| lots[p.lot].house).count();
                            assert!(
                                homes(b) <= homes(&plans[0].places) + more,
                                "{look:?} {tile} {roads:06b} {e}"
                            );
                            // What is new was in the way itself.
                            for p in b.iter().filter(|p| !a.contains(p)) {
                                let moved = a.iter().any(|q| q.lot == p.lot && !b.contains(q));
                                // Inside Walls only the greatest building and the square piece have another place.
                                let on_square = !lots[p.lot].house && lots[p.lot].from < 3.5;
                                let moved =
                                    moved && (!walled || Some(p.lot) == greatest || on_square);
                                // Or it stands on the ground of a building that was.
                                let gone = |q: &&Place| !b.contains(q) && q.distance(p.at) == 0.;
                                let block =
                                    (walled || streets(&lots)) && a.iter().any(|q| gone(&q));
                                assert!(
                                    moved || block || shifted(p) || look.1 == 0,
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
            .map(|tile| of(&lots, look, &site(&lots, tile, look, 0b1001, &dry)))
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

    /// A larger town covers more land and has more houses at a given scale.
    #[test]
    fn towns_grow_in_area_and_add_houses_at_each_scale() {
        let dry = |_: [f32; 2]| f32::MAX;
        for ages in 0..9 {
            let (mut before, mut least) = ((0, 0., 0.), usize::MAX);
            for people in towns::SIZES {
                let look = (towns::look(ages, people), ages, people);
                let lots = town(look.0);
                let site = Site {
                    room: Room {
                        shut: 0,
                        ..site(&lots, 6, look, 0, &dry).room
                    },
                    ..site(&lots, 6, look, 0, &dry)
                };
                let plan = of(&lots, look, &site);
                let houses: Vec<_> = plan.places.iter().filter(|p| lots[p.lot].house).collect();
                let bulk = |p: &&Place| {
                    (4. * p.half[0] * p.half[1] * lots[p.lot].high * site.scale).cbrt()
                };
                let mut all: Vec<f32> = houses.iter().map(bulk).collect();
                all.sort_by(f32::total_cmp);
                // A plot has its garden too, so there the houses' height tells.
                let quarter = |p: &&Place| streets(&lots) && p.half[1] < 2.;
                let mut low = houses
                    .iter()
                    .copied()
                    .filter(quarter)
                    .map(|p| lots[p.lot].high);
                assert!(
                    low.all(|high| (0.8..1.45).contains(&(high / HOUSE))),
                    "{look:?}"
                );
                let middle = if streets(&lots) {
                    HOUSE
                } else {
                    all[all.len() / 2]
                };
                let house = HOUSE * towns::houses(look.0);
                let most = if ages == 0 { 0.25 } else { 0.2 };
                assert!((middle / house - 1.).abs() < most, "{look:?}: {middle}");
                let far = houses.iter().flat_map(|p| p.corners(0.));
                let far = far.map(|[x, y]| x.hypot(y)).fold(0., f32::max);
                let built: f32 = houses.iter().map(|p| 4. * p.half[0] * p.half[1]).sum();
                assert!(
                    // The city pack at eight replaces small houses with larger ones.
                    (houses.len() > before.0 || ages == 1 && people == 8 && middle > HOUSE)
                        && built > 1.1 * before.1
                        && (far > before.2 || ages == 0 && far == before.2),
                    "{look:?} {} {built} {far}",
                    houses.len()
                );
                before = (houses.len(), built, far);
                least = least.min(houses.len());
            }
            // The largest goes well past its hex, and stops short of whatever stands in the next.
            let most = towns::reach(ages, 13, false);
            assert!(
                before.2 > if ages == 0 { 0.7 } else { 0.85 } * most && before.2 < most,
                "{ages}: {}",
                before.2
            );
            assert!(before.0 >= 2 * least, "{ages}: {least} {}", before.0);
        }
    }

    /// The Walls of the largest cities stand in the next hexes, and those of each size hold more ground than the last.
    #[test]
    fn walls_grow_with_their_town_and_go_past_its_hex() {
        let dry = |_: [f32; 2]| f32::MAX;
        for ages in 0..9 {
            let mut before = 0.;
            for people in towns::SIZES {
                let look = (towns::look(ages, people), ages, people);
                let lots = town(look.0);
                let own = walled(look, site(&lots, 6, look, 0, &dry));
                let room = Room {
                    shut: 0,
                    ..own.room
                };
                let walls = of(&lots, look, &Site { room, ..own }).walls.unwrap();
                let reach = (0..48).map(|k| walls.reach(turned([1., 0.], k as f32 * TAU / 48.)));
                let far = reach.sum::<f32>() / 48.;
                // Those of a village stand no further out than its houses ask for.
                let more = if ages == 0 { 1. } else { 2. };
                assert!(far > before + more, "{look:?}: {far} after {before}");
                before = far;
            }
            assert!(before > 1.2 * HEX_W / 2., "{ages}: {before}");
        }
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
                    ..walled(look, site(&lots, tile, look, 0, &dry))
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
                            walls.outside([x, y]) < -walls.scale()
                        });
                        assert!(inside, "{look:?} {tile} {roads:b} {p:?}");
                    }
                    // The houses near, then far. The most here: 23,797 in a Renaissance city and 7790 in a Medieval metropolis.
                    for (level, most) in [(0, 24_000), (1, 8000)] {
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
                let stands = quiet.places.iter().any(|p| match lots[p.lot].kind {
                    Some(kind) => kind == Kind::Peak || look.2 < 8,
                    None => Some(p.lot) == greatest(&lots, look),
                });
                assert!(stands, "{look:?} {tile}");
            }
        }
    }

    #[test]
    fn fires_stand_on_roofs_in_every_age() {
        for age in 0..9 {
            for people in towns::SIZES {
                let look = (towns::look(age, people), age, people);
                let pack = Pack::read(&pack::files(&towns::pack(look.0))).unwrap();
                let lots = lots(&pack).unwrap();
                for lot in &lots {
                    let Some([x, y, z]) = lot.roof else { continue };
                    let level = &pack.models[&lot.model].levels[0];
                    let part = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
                    let mesh = (
                        pack.corners[part(&level.corners)].to_vec(),
                        pack.indices[part(&level.indices)].to_vec(),
                    );
                    assert!(
                        flags::top(&mesh, [x, y]).is_some_and(|h| h >= z - 0.01),
                        "{look:?} {}",
                        lot.model
                    );
                }
                let site = site(&lots, 12, look, 0, &|_| f32::MAX);
                let town = of(&lots, look, &site);
                let houses: Vec<_> = town
                    .places
                    .iter()
                    .map(|p| (&lots[p.lot].model[..], *p))
                    .collect();
                let roofs = towns::roofs(&houses, &lots, site.scale, &|_| 3.);
                assert_eq!(roofs.len(), 3, "{look:?} {roofs:?}");
                assert!(roofs.iter().all(|p| p[2] > 3.));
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
                    for (tile, roads, ringed) in
                        set.flat_map(|(t, r)| [(t, r, false), (t, r, true)])
                    {
                        let own = site(&lots, tile, look, roads, &dry);
                        let site = if ringed { self::walled(look, own) } else { own };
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
                        for (model, side) in towns::ring(u8::from(ringed), roads) {
                            put(model, &|own| walls.unwrap().bend(side, own));
                        }
                        let spots = flags::spots(
                            tile as u32,
                            &from,
                            &houses,
                            walls,
                            (site.scale, look.2 >= 8),
                            &mesh,
                        );
                        let named = format!("{look:?} {tile} {roads:b} {ringed}: {spots:?}");
                        let tower = |at: [f32; 2]| walls.is_some_and(|w| w.towers().contains(&at));
                        // Six roads can take every roof of a walled town that has one, and never its towers.
                        let towers = spots.iter().filter(|s| tower([s[0], s[1]])).count();
                        assert!(towers == usize::from(ringed), "{named}");
                        assert!(ringed || !spots.is_empty(), "{named}");
                        for [x, y, z] in spots {
                            let most = if streets(&lots) { 70. } else { 14. };
                            assert!(z > 1.6 * site.scale && z < most, "{named}");
                            assert!(site.room.inside([x, y]) > 0., "{named}");
                        }
                    }
                });
            }
        });
    }

    /// Every ring there is, bent round real towns: in the room it has, and out of the water.
    #[test]
    fn a_ring_stays_in_its_room_and_dry() {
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
                            ..walled(look, site(&lots, tile, look, 0, dry))
                        };
                        let walls = of(&lots, look, &site).walls.unwrap();
                        for &(pack, name) in &rings {
                            for (own, e) in
                                corners(pack, name).flat_map(|c| (0..6).map(move |e| (c, e)))
                            {
                                for c in walls.bend(e, own) {
                                    let [x, y, _] = c.position;
                                    let open = site.room.open([x, y]);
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
        let lots = lots(&pack).unwrap();
        let site = walled(look, site(&lots, 32, look, 1, &|_| f32::MAX));
        let walls = of(&lots, look, &site).walls.unwrap();
        let own = towns::ring(10, 1).map(|r| (&pack, r));
        let rings = own.chain(towns::works(look.1, 10, 1).map(|r| (&works, r)));
        let (mut feet, mut deepest) = (0, 0f32);
        for (pack, (name, side)) in rings {
            for made in corners(pack, name) {
                let before = walls.bend(side, made);
                let mut after = before.clone();
                reach_down(&mut after, walls.scale(), &ground, &|at| ground(at).max(0.));
                for (a, b) in before.iter().zip(after) {
                    let [x, y, z] = b.position;
                    if a.position[2] < 0.12 * walls.scale() {
                        feet += 1;
                        assert!(z - ground([x, y]) < 0.12 * walls.scale(), "{name}: {z}");
                        deepest = deepest.min(z);
                    } else {
                        // The rest climbs where the land does.
                        let [_, _, stood] = a.position;
                        let position = [x, y, stood + ground([x, y]).max(0.)];
                        assert_eq!(Corner { position, ..*a }, b);
                    }
                }
            }
        }
        assert!(feet > 300 && deepest < -1., "{feet} feet, {deepest}");
    }

    pub(super) fn bomber() -> Wings {
        let name = "unit-jet-bomber";
        let pack = Pack::read(&pack::files(name)).unwrap();
        let mut base: crate::board::models::Base =
            serde_json::from_value(pack.manifest["base"].clone()).unwrap();
        base.scale = crate::board::models::unit_scale(name);
        Wings::of(&pack, base)
    }

    #[test]
    fn a_town_reserves_the_heading_where_the_plane_will_rest() {
        let wings = bomber();
        for (units, heading) in [(0, wings.heading), (1, 1.52), (2, wings.heading)] {
            let garrison = crate::board::Garrison {
                units,
                air: Some(crate::board::AIR_WIDE),
                wings: Some(wings),
                ..Default::default()
            };
            let plane = garrison.takes().into_iter().find_map(|p| p.wings).unwrap();
            assert_eq!(plane.heading, heading);
        }
    }

    #[test]
    fn only_tall_buildings_make_way_beyond_the_aircraft_stone() {
        let mut lots = town(towns::look(7, 13));
        let building = Place::new(0, [26., -8.], 0., [1.; 2]);
        lots[0].kind = Some(Kind::Block);
        let mut wings = bomber();
        wings.heading = 0.;
        let plane = Taken::aircraft([0.; 2], crate::board::AIR_WIDE, Some(wings));
        lots[0].high = 10.;
        assert!(!building.under_piece(&plane, &lots));
        lots[0].high = 35.;
        assert!(building.under_piece(&plane, &lots));
        lots[0].kind = Some(Kind::Peak);
        assert!(!building.under_piece(&plane, &lots));
        lots[0].kind = Some(Kind::Block);
        wings.heading = PI / 2.;
        let turned = Taken::aircraft([0.; 2], crate::board::AIR_WIDE, Some(wings));
        assert!(!building.under_piece(&turned, &lots));
        assert!(!building.under_piece(&Taken::ground([0.; 2], crate::board::AIR_WIDE), &lots));
    }

    /// A skyline keeps its landmark whoever comes and goes, and the houses under a piece make way.
    #[test]
    fn the_landmark_of_a_large_town_never_makes_way() {
        use crate::board::{AIR_WIDE, Garrison, ON_FOOT, WIDEST};
        let base = |name: &str| {
            let of = Pack::read(&pack::files(name)).unwrap().manifest;
            of["base"]["radius"].as_f64().unwrap() as f32
        };
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/tabletop");
        let names = std::fs::read_dir(folder).unwrap();
        let names = names.map(|f| f.unwrap().file_name().into_string().unwrap());
        // A finer copy stands on the base of its unit.
        let own = names.filter(|n| n.starts_with("unit-") && !n.ends_with("-close"));
        let widest = own.map(|n| base(&n));
        assert_eq!(widest.fold(0., f32::max), WIDEST);
        for name in [
            "unit-biplane",
            "unit-bomber",
            "unit-jet-bomber",
            "unit-drones",
        ] {
            assert!(base(name) <= AIR_WIDE);
        }
        let mut all = Vec::new();
        let bomber = bomber();
        for (units, air) in [(0, true), (1, false), (1, true), (2, false), (2, true)] {
            for (base, gear) in [
                (ON_FOOT, false),
                (ON_FOOT, true),
                (WIDEST, false),
                (WIDEST, true),
            ] {
                let wings = air.then_some(bomber);
                let air = air.then_some(AIR_WIDE);
                all.push(Garrison {
                    units,
                    base,
                    air,
                    wings,
                    gear,
                });
            }
        }
        let all = &all;
        std::thread::scope(|threads| {
            for age in 0..9 {
                threads.spawn(move || {
                    // Every town that fails: one often hides the next.
                    let mut lost = vec![];
                    for (people, ringed) in [(8, false), (13, false), (8, true), (13, true)] {
                        let look = (towns::look(age, people), age, people);
                        let lots = town(look.0);
                        let mut made_way = 0;
                        // With sides closed all round it, those behind it too. The last three tiles once lost theirs so.
                        // The early ages take ten times as long to set out.
                        let tiles = if streets(&lots) { 24 } else { 6 };
                        for (tile, roads, shut) in (0..tiles).chain([50, 98, 107]).flat_map(|t| {
                            let shut = [0, 0b1001, 0b1111, 0b11_0000, 0b1_1000, 0b10_0001];
                            (shut.into_iter().zip([0, 0b1001, 63, 0, 0b11, 63]))
                                .map(move |(shut, roads)| (t, roads, shut))
                        }) {
                            let own = site(&lots, tile, look, roads, &|_| f32::MAX);
                            let own = if ringed { walled(look, own) } else { own };
                            let plan = of(
                                &lots,
                                look,
                                &Site {
                                    room: Room { shut, ..own.room },
                                    ..own
                                },
                            );
                            let landmark = |p: &&Place| match lots[p.lot].kind {
                                Some(kind) => kind == Kind::Peak,
                                None => Some(p.lot) == greatest(&lots, look),
                            };
                            let mark = plan.places.iter().find(landmark);
                            let Some(mark) = mark else {
                                lost.push(format!("{look:?} {tile} {roads:b} {shut:b} {ringed}: none"));
                                continue;
                            };
                            for who in all {
                                let takes = who.takes();
                                // Closed in behind, only one unit alone is sure to leave it: on foot in every age, and a
                                // vehicle too in the late ones.
                                let alone = who.units == 1 && who.air.is_none() && !who.gear;
                                let sure = alone && (who.base < WIDEST || streets(&lots));
                                if (shut & 0b11_0000 == 0 || sure)
                                    && takes.iter().any(|t| mark.under_piece(t, &lots))
                                {
                                    lost.push(format!(
                                        "{look:?} {tile} {roads:b} {shut:b} {ringed}: {mark:?} {who:?}"
                                    ));
                                }
                                let under =
                                    |p: &&Place| takes.iter().any(|t| p.under_piece(t, &lots));
                                made_way += plan.places.iter().filter(under).count();
                            }
                        }
                        assert!(
                            made_way > tiles * all.len(),
                            "{look:?} {ringed}: {made_way}"
                        );
                    }
                    assert!(lost.is_empty(), "{}", lost.join("\n"));
                });
            }
        });
    }

    /// Even when a cramped walled site leaves no room for the landmark, the grid still ranks fallback centres by `in_the_way`.
    #[test]
    fn a_cramped_walled_grid_city_keeps_its_fallback_centre() {
        let look = (towns::look(4, 8), 4, 8);
        let lots = town(look.0);
        let dry = |[x, y]: [f32; 2]| 28.0 - x.hypot(y);
        let own = walled(look, site(&lots, 50, look, 0, &dry));
        let plan = of(
            &lots,
            look,
            &Site {
                room: Room {
                    shut: 63,
                    ..own.room
                },
                ..own
            },
        );
        assert!(
            plan.places
                .iter()
                .all(|p| lots[p.lot].kind != Some(Kind::Peak))
        );
        assert_eq!(plan.places.len(), 32);
    }

    /// The gateways of the caravans: no house is left under one, few have to make way, and Walls stay behind it.
    #[test]
    fn a_gateway_touches_no_house() {
        use crate::board::caravans::{Caravans, Route};
        std::thread::scope(|s| {
            for look in LOOKS {
                s.spawn(move || {
                    let pack = Pack::read(&pack::files(&towns::pack(look.0))).unwrap();
                    let lots = lots(&pack).unwrap();
                    let large = towns::houses(look.0);
                    let each = (0..12).flat_map(|t| (0..6).map(move |e| (t, e)));
                    // On open ground, and with a river under a bridge on the next side, so wide from its middle.
                    for ((tile, e), (ring, river)) in each.flat_map(|at| {
                        [false, true]
                            .into_iter()
                            .flat_map(|ring| [0f32, 2.2, 6.2].map(|river| (ring, river)))
                            .map(move |how| (at, how))
                    }) {
                        let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                        let out = move |[x, y]: [f32; 2]| x * cos + y * sin;
                        let dry = move |at| match river {
                            0. => f32::MAX,
                            _ => HEX_W / 2. - river - out(at),
                        };
                        let mut site = site(&lots, tile, look, 63, &dry);
                        site.room.shut = if river > 0. { 1 << e } else { 0 };
                        if ring {
                            site = walled(look, site);
                        }
                        let plan = of(&lots, look, &site);
                        let mut c = Caravans::default();
                        c.set(
                            vec![Route {
                                path: vec![0, 1, 2],
                                load: 1,
                                era: 0,
                            }],
                            Default::default(),
                        );
                        let far = |t: u32| [HEX_W * t as f32 * cos, HEX_W * t as f32 * sin];
                        let ramp = |at: [f32; 2]| {
                            let bridge = Bridge {
                                tile: 0,
                                at: [HEX_W / 2. * cos, HEX_W / 2. * sin],
                                turn: e as f32 * FRAC_PI_3,
                                model: if river > 3. { "bridge4" } else { "bridge0" },
                            };
                            match river {
                                0. => 0.,
                                _ => bridges::lift(&[bridge], at, 1.),
                            }
                        };
                        let own = |t, at| (t == 0).then(|| [plan.edge(at, ramp(at), large), large]);
                        c.lay(|t, _, _| vec![far(t)], own, |_| true);
                        let (_, front, turn) = c.gates().next().unwrap();
                        let named = format!("{look:?} {tile} {ring} {river} {e}: {front:?}");
                        let place = |x: f32, y: f32| {
                            let [x, y] = turned([x, y], turn);
                            [front[0] + x, front[1] + y]
                        };
                        let takes = under_gateway(front, turn, large);
                        let (gone, left): (Vec<&Place>, Vec<&Place>) =
                            (plan.places.iter()).partition(|p| takes.iter().any(|t| p.under(t)));
                        for (x, y) in (0..=9).flat_map(|x| (-9..=9).map(move |y| (x, y))) {
                            let at = place(-0.25 * large * x as f32, 0.25 * large * y as f32);
                            assert!(left.iter().all(|p| p.distance(at) > 0.), "{named}");
                        }
                        // The open side of a town loses nothing. By a river a few small houses go.
                        let most = if river > 0. || ring { 6 } else { 0 };
                        assert!(gone.len() <= most, "{named}: {}", gone.len());
                        let peak = |p: &&Place| lots[p.lot].kind == Some(Kind::Peak);
                        assert!(!gone.iter().any(peak), "{named}: the landmark");
                        assert!(dry(front) > 0., "{named}");
                        if let Some(walls) = &plan.walls {
                            assert!(
                                (0.5..6.).contains(&walls.outside(front)),
                                "{named} {}",
                                walls.outside(front)
                            );
                        } else if river == 0. {
                            // A village may have no house at all on that side.
                            let most = if plan.village.is_some() { 28. } else { 18. };
                            assert!(plan.houses(place(1., 0.)) < most, "{named}");
                        }
                    }
                });
            }
        });
    }

    /// Across every era, town size and road set (0..64), no square piece overlaps a road or caravan path,
    /// roadless towns keep their well on the square unchanged, and through-road towns still place their well nearby.
    #[test]
    fn no_square_piece_overlaps_a_road_and_roadless_towns_keep_their_well() {
        let dry = |_: [f32; 2]| f32::MAX;
        let groups: [&[usize]; 4] = [&[0, 1], &[2, 3], &[4, 5], &[6, 7, 8]];
        let placed_beside = std::sync::atomic::AtomicUsize::new(0);
        let checked_through = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for &ages in &groups {
                let placed_beside = &placed_beside;
                let checked_through = &checked_through;
                scope.spawn(move || {
                    for &age in ages {
                        let sizes: &[u32] = if age < 4 { &towns::SIZES } else { &[1, 13] };
                        for &people in sizes {
                            let look = (towns::look(age, people), age, people);
                            let lots = town(look.0);
                            let is_square = |lot: usize| {
                                !lots[lot].house
                                    && lots[lot].from < 3.5
                                    && lots[lot].kind.is_none()
                            };
                            let cases: &[(usize, bool)] = if age == 0 || (age == 3 && people < 8) {
                                &[(3, false), (14, true), (68, true), (75, true)]
                            } else {
                                &[(3, false), (68, true)]
                            };
                            for &(tile, ringed) in cases {
                                let middle = square(tile);
                                let own_site = |roads: u8| {
                                    let s = site(&lots, tile, look, roads, &dry);
                                    if ringed { walled(look, s) } else { s }
                                };
                                let village_layout = village::people(age, people)
                                    .map(|_| village::Layout::new(&lots, &own_site(0)));
                                let make_plan = |s: &Site| {
                                    if let (Some(p), Some(layout)) =
                                        (village::people(age, people), village_layout.as_ref())
                                    {
                                        layout.show(&lots, p, towns::ground(age), s)
                                    } else {
                                        of(&lots, look, s)
                                    }
                                };
                                let roadless = make_plan(&own_site(0));
                                // Roadless Ancient and small Renaissance towns keep their well on the square.
                                if age == 0 || (age == 3 && people < 8) {
                                    let sq = roadless.places.iter().find(|p| is_square(p.lot));
                                    assert!(
                                        sq.is_some_and(|p| p.at == middle),
                                        "roadless well moved: {look:?} {tile} {ringed}"
                                    );
                                }
                                for roads in 1..64u8 {
                                    let s = own_site(roads);
                                    let plan = make_plan(&s);
                                    let ways: Vec<_> = (0..6)
                                        .filter(|e| roads >> e & 1 == 1)
                                        .map(|e| stretches(middle, e))
                                        .collect();
                                    let check_piece = |p: &Place, label: &str| {
                                        for w in ways.iter().flatten() {
                                            assert!(
                                                !w.meets(p, 0.),
                                                "{label} hits road stretch: {look:?} {tile} {ringed} {roads:06b} {p:?}"
                                            );
                                        }
                                        let c = p.corners(0.);
                                        let mids = [0, 1, 2, 3].map(|i| {
                                            let (a, b) = (c[i], c[(i + 1) % 4]);
                                            [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
                                        });
                                        const { assert!(ROAD - 0.01 > caravans::WIDE) };
                                        for &pt in c.iter().chain(&mids).chain([&p.at]) {
                                            let d = from_roads(pt, middle, roads);
                                            assert!(
                                                d > ROAD - 0.01,
                                                "{label} too close to road/caravan ({d}): {look:?} {tile} {ringed} {roads:06b} {p:?}"
                                            );
                                        }
                                    };
                                    for (i, p) in plan.places.iter().enumerate() {
                                        if is_square(p.lot) {
                                            check_piece(p, "square piece");
                                            for (j, o) in plan.places.iter().enumerate() {
                                                if i != j {
                                                    assert!(
                                                        !o.meets(p, 0.),
                                                        "square piece overlaps {j}: {look:?} {tile} {ringed} {roads:06b}"
                                                    );
                                                }
                                            }
                                            if let Some(walls) = &plan.walls {
                                                let own = p.reach(
                                                    &lots[p.lot],
                                                    s.scale * p.large,
                                                );
                                                assert!(
                                                    own.iter().all(|&c| walls.holds(c)),
                                                    "square piece outside walls: {look:?} {tile} {roads:06b}"
                                                );
                                            }
                                        }
                                    }
                                    if age == 1 && people >= 8 {
                                        for (name, p) in classical::furnish(&plan, people as u8, &s)
                                        {
                                            check_piece(&p, name);
                                        }
                                    }
                                    if roads == 0b001001 && (age == 0 || (age == 3 && people < 8)) {
                                        checked_through
                                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                        if let Some(p) =
                                            plan.places.iter().find(|p| is_square(p.lot))
                                        {
                                            let off = (p.at[0] - middle[0])
                                                .hypot(p.at[1] - middle[1]);
                                            assert!(
                                                off > ROAD && off < 14.,
                                                "well not beside square ({off}): {look:?} {tile} {ringed}"
                                            );
                                            placed_beside
                                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        let placed = placed_beside.load(std::sync::atomic::Ordering::Relaxed);
        let checked = checked_through.load(std::sync::atomic::Ordering::Relaxed);
        assert!(
            placed * 5 >= checked * 4,
            "too few wells placed beside through-roads: {placed}/{checked}"
        );
    }

    /// Across every era's large town, no house, tree, planting or garden stands on a bent road in a neighbouring hex,
    /// walls stay unchanged, landmarks survive, and houses away from the bent road are untouched.
    #[test]
    fn no_large_town_house_overlaps_a_bent_road_in_a_neighbouring_hex() {
        let dry = |_: [f32; 2]| f32::MAX;
        let groups: [&[usize]; 4] = [&[0, 1], &[2, 3], &[4, 5], &[6, 7, 8]];
        let hit_houses = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for &ages in &groups {
                let hit_houses = &hit_houses;
                scope.spawn(move || {
                    for &age in ages {
                        for people in [8u32, 13] {
                            let look = (towns::look(age, people), age, people);
                            let lots = town(look.0);
                            for (tile, ringed) in
                                [(105, false), (106, true), (112, false), (117, true)]
                            {
                                let roads = 63u8;
                                let s = site(&lots, tile, look, roads, &dry);
                                let s = Site {
                                    room: Room { shut: 0, ..s.room },
                                    ..s
                                };
                                let s = if ringed { walled(look, s) } else { s };
                                // Every neighbouring hex has a road bending over a hill.
                                let next: Vec<_> = (0..6)
                                    .filter_map(|e| {
                                        let back = (e + 3) % 6;
                                        let bend = 1 << back | 1 << ((back + 4) % 6);
                                        let t = noise::neighbor_index(tile, e, 48, 6)?;
                                        let at = gate(e).map(|v| 2. * v);
                                        Some((at, bend, scatter::strays(t, bend, true)))
                                    })
                                    .collect();
                                let beyond = |[x, y]: [f32; 2]| {
                                    let near = |[i, j]: [f32; 2]| {
                                        (x * i + y * j) / HEX_W > 0.5 * HEX_W - 12.
                                    };
                                    next.iter()
                                        .filter(|(at, ..)| near(*at))
                                        .map(|([a, b], road, strays)| {
                                            scatter::from_road([x - a, y - b], *road, *strays)
                                        })
                                        .fold(f32::MAX, f32::min)
                                };
                                let before = of(&lots, look, &s);
                                let mut after = before.clone();
                                after.clear_beyond(beyond);
                                assert_eq!(before.walls, after.walls, "{look:?} {tile} {ringed}");
                                let min_beyond = |p: &Place| {
                                    let c = p.corners(0.);
                                    let mids = [0, 1, 2, 3].map(|i| {
                                        let (a, b) = (c[i], c[(i + 1) % 4]);
                                        [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
                                    });
                                    c.iter()
                                        .chain(&mids)
                                        .chain([&p.at])
                                        .map(|&pt| beyond(pt))
                                        .fold(f32::MAX, f32::min)
                                };
                                for p in &before.places {
                                    let d = min_beyond(p);
                                    if d <= ROAD {
                                        if lots[p.lot].house {
                                            hit_houses
                                                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                        }
                                        assert!(
                                            !after.places.contains(p),
                                            "house still on bent road ({d}): {look:?} {tile} {ringed}"
                                        );
                                    } else {
                                        assert!(
                                            after.places.contains(p),
                                            "clear house removed ({d}): {look:?} {tile} {ringed}"
                                        );
                                    }
                                }
                                for p in &after.places {
                                    assert!(
                                        min_beyond(p) > ROAD,
                                        "remaining place on bent road: {look:?} {tile} {ringed}"
                                    );
                                }
                                for (_, p) in &after.planting {
                                    assert!(
                                        min_beyond(p) > ROAD,
                                        "planting on bent road: {look:?} {tile} {ringed}"
                                    );
                                }
                                if let Some(v) = &after.village {
                                    for g in &v.gardens {
                                        assert!(
                                            min_beyond(&g.bed) > ROAD,
                                            "garden on bent road: {look:?} {tile} {ringed}"
                                        );
                                    }
                                }
                                // Landmark must survive.
                                let landmark = |p: &Place| match lots[p.lot].kind {
                                    Some(kind) => kind == Kind::Peak,
                                    None => Some(p.lot) == greatest(&lots, look),
                                };
                                if before.places.iter().any(landmark) {
                                    assert!(
                                        after.places.iter().any(landmark),
                                        "landmark lost: {look:?} {tile} {ringed}"
                                    );
                                }
                            }
                        }
                    }
                });
            }
        });
        assert!(
            hit_houses.load(std::sync::atomic::Ordering::Relaxed) > 0,
            "expected at least one large-town house to hit a bent neighbour road before clearing"
        );
    }

    /// Relocating or omitting the square well keeps every unrelated house's joined room identical.
    #[test]
    fn relocating_or_omitting_well_preserves_unrelated_rooms() {
        let dry = |_: [f32; 2]| f32::MAX;
        let look = ("ancient", 0, 1);
        let lots = town(look.0);
        let fine = Pack::read(&pack::files("town-ancient-close")).unwrap();
        let small = fill::small(&fine).unwrap();
        let tile = 68;
        let roads = 0b001001;
        let s = walled(look, site(&lots, tile, look, roads, &dry));
        let moved_plan = of(&lots, look, &s);
        let well_lot = lots.iter().position(|l| l.model == "well").unwrap();
        assert_eq!(
            moved_plan.places.first().map(|p| p.lot),
            Some(well_lot),
            "relocated well must stay at slot 0"
        );
        let moved_well = moved_plan.places[0];
        let old_well = Place::new(well_lot, square(tile), 0., moved_well.half);

        // Hypothetical pre-fix plan (well on the square at slot 0) and omitted-well plan (slot 0 removed).
        let mut on_square_plan = moved_plan.clone();
        on_square_plan.places[0] = old_well;
        let mut omitted_plan = moved_plan.clone();
        omitted_plan.places.remove(0);

        let rooms_of = |plan: &Plan| -> Vec<(usize, [i32; 2], i32)> {
            let far = |p: &Place| p.distance(old_well.at) > 4. && p.distance(moved_well.at) > 4.;
            let mut out: Vec<_> = gaps(plan, &small, &s, usize::MAX, |_| f32::MAX)
                .into_iter()
                .map(|(_, p)| p)
                .filter(|p| small[p.lot].joins && far(p))
                .map(|p| {
                    (
                        p.lot,
                        p.at.map(|v| (v * 100.).round() as i32),
                        (p.turn * 1000.).round() as i32,
                    )
                })
                .collect();
            out.sort();
            out
        };
        let baseline = rooms_of(&on_square_plan);
        assert!(baseline.len() >= 4, "expected joined rooms away from well");
        assert_eq!(
            rooms_of(&moved_plan),
            baseline,
            "relocating well shifted unrelated joined rooms"
        );
        assert_eq!(
            rooms_of(&omitted_plan),
            baseline,
            "omitting well shifted unrelated joined rooms"
        );
    }

    #[test]
    fn ancient_and_classical_walls_follow_towns_and_keep_invariants() {
        let dry = |_: [f32; 2]| f32::MAX;
        // 1. Measure 24 dry tiles across Ancient and Classical pop 4/8/13 and verify
        // every building clears its wall and outlines genuinely differ across tiles.
        for (label, age, people, min_diff_pct) in [
            ("Ancient pop4", 0, 4u32, 3.0f32),
            ("Ancient pop8", 0, 8, 2.5),
            ("Ancient pop13", 0, 13, 2.5),
            ("Classical pop4", 1, 4, 3.0),
            ("Classical pop8", 1, 8, 2.0),
            ("Classical pop13", 1, 13, 2.0),
        ] {
            let look_name = towns::look(age, people);
            let look = (look_name, age, people);
            let lots = town(look_name);
            let town_reach = towns::reach(age, people, true);
            let mut outlines = Vec::new();
            let mut even_sum = 0f32;
            let mut area_ratio_sum = 0f32;
            let mut side_gap_sum = 0f32;
            for tile in 0..24 {
                let mut s = walled(look, site(&lots, tile, look, 0, &dry));
                s.room.shut = 0;
                let base_plan = of(&lots, look, &s);
                let w = base_plan.walls.as_ref().unwrap();
                even_sum += w.evenness();
                // Adding any road must open a gate without moving any wall corner.
                for roads in [1u8, 0b1001, 0b10110, 63] {
                    let with_road = of(&lots, look, &Site { roads, ..s });
                    assert_eq!(
                        with_road.walls.as_ref(),
                        Some(w),
                        "{label} tile={tile} roads={roads:06b} moved wall"
                    );
                    for side in 0..6 {
                        let expect_gate = roads >> side & 1 == 1;
                        let part = towns::ring(1, roads).find(|&(_, e)| e == side).unwrap().0;
                        assert_eq!(part == "gate", expect_gate);
                    }
                    // Every building must keep wall clearance (strict on Ancient and Classical 8/13;
                    // Classical pop 4 uses the untouched generic planner's `Walls::round` 0.01 tolerance).
                    let strict = !(age == 1 && people < 8);
                    for p in &with_road.places {
                        for c in p.reach(&lots[p.lot], s.scale * p.large) {
                            let ok = if strict {
                                w.holds(c)
                            } else {
                                w.outside(c) < -1.5 * w.scale() + 0.01
                            };
                            assert!(
                                ok,
                                "{label} tile={tile} roads={roads:06b} building outside wall"
                            );
                        }
                    }
                }
                let rays: Vec<f32> = (0..48)
                    .map(|k| w.reach(turned([1., 0.], k as f32 * TAU / 48.)))
                    .collect();
                outlines.push(rays);
                let pts: Vec<[f32; 2]> = base_plan
                    .places
                    .iter()
                    .flat_map(|p| p.reach(&lots[p.lot], s.scale * p.large))
                    .collect();
                let t = w.towers();
                let w_area: f32 = 0.5
                    * (0..6)
                        .map(|i| {
                            let [ax, ay] = t[i];
                            let [bx, by] = t[(i + 1) % 6];
                            ax * by - ay * bx
                        })
                        .sum::<f32>()
                        .abs();
                let b_area: f32 = base_plan
                    .places
                    .iter()
                    .map(|p| 4. * p.half[0] * p.half[1])
                    .sum();
                area_ratio_sum += b_area / w_area;
                let mut gap = 0f32;
                for e in 0..6 {
                    let a = t[(e + 5) % 6];
                    let b = t[e];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = dx.hypot(dy);
                    let (wx, wy) = (dx / len, dy / len);
                    let min_in = pts
                        .iter()
                        .map(|&p| wx * (p[1] - a[1]) - wy * (p[0] - a[0]))
                        .fold(f32::MAX, f32::min);
                    gap += (min_in - 1.5 * w.scale()).max(0.);
                }
                side_gap_sum += gap / 6.;
            }
            let mut pair_diff = 0f32;
            let mut pairs = 0usize;
            for i in 0..outlines.len() {
                for j in (i + 1)..outlines.len() {
                    let d: f32 = outlines[i]
                        .iter()
                        .zip(&outlines[j])
                        .map(|(a, b)| (a - b).abs())
                        .sum::<f32>()
                        / 48.;
                    pair_diff += d / town_reach;
                    pairs += 1;
                }
            }
            let diff_pct = 100. * pair_diff / pairs as f32;
            eprintln!(
                "{label:18}: pair_diff={diff_pct:.2}% even={:.3} built/wall={:.1}% avg_side_slack={:.2}",
                even_sum / 24.,
                100. * area_ratio_sum / 24.,
                side_gap_sum / 24.
            );
            assert!(
                diff_pct >= min_diff_pct,
                "{label}: outline difference {diff_pct:.2}% < {min_diff_pct:.2}%"
            );
        }

        // 2. Verify coast, river, and closed-side handling + road-gate stability on Ancient & Classical.
        type Water = fn([f32; 2]) -> f32;
        let coast: Water = |[x, _]| 27. - x;
        let river: Water = |[_, y]| 25. - y;
        let open_dry: Water = |_| f32::MAX;
        let env_cases: [(&str, u8, Water); 4] = [
            ("coast", 0b000001, coast),
            ("river", 0b000010, river),
            ("closed-north", 0b110000, open_dry),
            ("closed-three", 0b010101, open_dry),
        ];
        for (age, people) in [(0, 4u32), (0, 8), (0, 13), (1, 4), (1, 8), (1, 13)] {
            let look_name = towns::look(age, people);
            let look = (look_name, age, people);
            let pack = Pack::read(&pack::files(&towns::pack(look_name))).unwrap();
            let lots = lots(&pack).unwrap();
            for tile in [0usize, 5, 22, 107, 326] {
                for &(env_name, shut, water) in &env_cases {
                    let mut s = walled(look, site(&lots, tile, look, 0, &water));
                    s.room.shut = shut;
                    let quiet = of(&lots, look, &s);
                    let w = quiet.walls.as_ref().unwrap();
                    for roads in [0u8, 0b001001, 63] {
                        let plan = of(&lots, look, &Site { roads, ..s });
                        assert_eq!(
                            plan.walls.as_ref(),
                            Some(w),
                            "{look:?} tile={tile} {env_name} roads={roads:06b} moved wall"
                        );
                        let strict = !(age == 1 && people < 8);
                        for p in &plan.places {
                            for c in p.reach(&lots[p.lot], s.scale * p.large) {
                                let ok = if strict {
                                    w.holds(c)
                                } else {
                                    w.outside(c) < -1.5 * w.scale() + 0.01
                                };
                                assert!(
                                    ok,
                                    "{look:?} tile={tile} {env_name} roads={roads:06b} clipped house"
                                );
                            }
                        }
                        for (part, side) in towns::ring(1, roads) {
                            for made in corners(&pack, part) {
                                for c in w.bend(side, made) {
                                    let open = s.room.open([c.position[0], c.position[1]]);
                                    assert!(
                                        open > 0.,
                                        "{look:?} tile={tile} {env_name} {part} side={side}: open={open}"
                                    );
                                }
                            }
                        }
                    }
                    if age == 1 && people >= 8 && env_name == "closed-north" {
                        let has =
                            |model: &str| quiet.places.iter().any(|p| lots[p.lot].model == model);
                        assert!(
                            has("town-13") && has("town-04"),
                            "{look:?} tile={tile} {env_name}: lost temple or theatre"
                        );
                    }
                }
            }
        }

        // 3. Final drawn wall nesting: pop 4 <= pop 8 <= pop 13 (and pop 1 <= pop 4 for Ancient)
        // across all 24 dry tiles and coast/river/closed-side environments.
        let nested_in = |inner: &Walls, outer: &Walls, msg: &str| {
            for &c in &inner.towers() {
                assert!(
                    outer.outside(c) <= 0.01,
                    "{msg}: inner corner {c:?} extends outside outer wall by {:.3}",
                    outer.outside(c)
                );
            }
        };
        let anc_lots = town(towns::look(0, 13));
        let cls4_lots = town(towns::look(1, 4));
        let cls_lots = town(towns::look(1, 13));
        let mut cls48_over = 0usize;
        for tile in 0..24 {
            let anc_w = |p: u32| {
                let lk = (towns::look(0, p), 0, p);
                let mut s = walled(lk, site(&anc_lots, tile, lk, 0, &dry));
                s.room.shut = 0;
                of(&anc_lots, lk, &s).walls.unwrap()
            };
            let [a1, a4, a8, a13] = [1, 4, 8, 13].map(anc_w);
            nested_in(&a1, &a4, &format!("Ancient dry tile={tile} 1->4"));
            nested_in(&a4, &a8, &format!("Ancient dry tile={tile} 4->8"));
            nested_in(&a8, &a13, &format!("Ancient dry tile={tile} 8->13"));

            let cls_w = |p: u32| {
                let lk = (towns::look(1, p), 1, p);
                let ls = if p < 8 { &cls4_lots } else { &cls_lots };
                let mut s = walled(lk, site(ls, tile, lk, 0, &dry));
                s.room.shut = 0;
                of(ls, lk, &s).walls.unwrap()
            };
            let [c4, c8, c13, c20] = [4, 8, 13, 20].map(cls_w);
            if c4.towers().iter().any(|&c| c8.outside(c) > 0.01) {
                cls48_over += 1;
            }
            nested_in(&c8, &c13, &format!("Classical dry tile={tile} 8->13"));
            nested_in(&c13, &c20, &format!("Classical dry tile={tile} 13->20"));
        }
        eprintln!("Classical 4->8 pack-transition outside count: {cls48_over}/24");
        for tile in [0usize, 5, 12, 21, 107] {
            for &(env_name, shut, water) in &env_cases {
                let anc_w = |p: u32| {
                    let lk = (towns::look(0, p), 0, p);
                    let mut s = walled(lk, site(&anc_lots, tile, lk, 0, &water));
                    s.room.shut = shut;
                    of(&anc_lots, lk, &s).walls.unwrap()
                };
                let [a4, a8, a13] = [4, 8, 13].map(anc_w);
                nested_in(&a4, &a8, &format!("Ancient {env_name} tile={tile} 4->8"));
                nested_in(&a8, &a13, &format!("Ancient {env_name} tile={tile} 8->13"));

                let cls_w = |p: u32| {
                    let lk = (towns::look(1, p), 1, p);
                    let ls = if p < 8 { &cls4_lots } else { &cls_lots };
                    let mut s = walled(lk, site(ls, tile, lk, 0, &water));
                    s.room.shut = shut;
                    of(ls, lk, &s).walls.unwrap()
                };
                let [c8, c13] = [8, 13].map(cls_w);
                nested_in(
                    &c8,
                    &c13,
                    &format!("Classical {env_name} tile={tile} 8->13"),
                );
            }
        }

        // 4. Open-town isolation and Classical house stability when adding Walls.
        for tile in [0usize, 5, 12, 21] {
            let anc_lk = (towns::look(0, 13), 0, 13);
            let mut open_anc = site(&anc_lots, tile, anc_lk, 0, &dry);
            open_anc.room.shut = 0;
            let layout = village::Layout::new(&anc_lots, &open_anc);
            assert!(layout.knows(0, 0, false));
            assert!(!layout.knows(0, 0, true));
            let _ = layout.show(&anc_lots, 13, 105, &open_anc);
            assert!(
                !layout.knows(0, 0, true),
                "open Ancient tile={tile} should not initialize walled_inside"
            );
            for &(env_name, shut, water) in &env_cases {
                let lk = (towns::look(1, 13), 1, 13);
                let mut open_s = site(&cls_lots, tile, lk, 0, &water);
                open_s.room.shut = shut;
                let mut wall_s = walled(lk, open_s);
                wall_s.room.shut = shut;
                let open_p = of(&cls_lots, lk, &open_s);
                let wall_p = of(&cls_lots, lk, &wall_s);
                assert_eq!(
                    open_p.places, wall_p.places,
                    "Classical tile={tile} {env_name}: adding Walls shifted houses"
                );
            }
        }

        // 5. Later-age walled plans (Medieval through Future) continue using untouched `Walls::round`.
        for (age, people) in [
            (2usize, 8u32),
            (2, 13),
            (3, 8),
            (3, 13),
            (4, 13),
            (5, 13),
            (6, 13),
            (7, 13),
        ] {
            let look_name = towns::look(age, people);
            let lk = (look_name, age, people);
            let lots = town(look_name);
            for tile in [0usize, 5, 12] {
                let mut s = walled(lk, site(&lots, tile, lk, 0, &dry));
                s.room.shut = 0;
                let quiet = of(&lots, lk, &s);
                let w = quiet.walls.as_ref().unwrap();
                let with_roads = of(
                    &lots,
                    lk,
                    &Site {
                        roads: 0b101001,
                        ..s
                    },
                );
                assert_eq!(
                    with_roads.walls.as_ref(),
                    Some(w),
                    "age={age} people={people} tile={tile}: road moved later-age wall"
                );
            }
        }
        let cls12_lk = (towns::look(1, 13), 1, 13);
        let mut cls12_s = walled(cls12_lk, site(&cls_lots, 12, cls12_lk, 0, &dry));
        cls12_s.room.shut = 0b110000;
        let cls12_houses = of(&cls_lots, cls12_lk, &cls12_s)
            .places
            .iter()
            .filter(|p| cls_lots[p.lot].house)
            .count();
        let anc21_lk = (towns::look(0, 13), 0, 13);
        let mut anc21_s = walled(anc21_lk, site(&anc_lots, 21, anc21_lk, 0, &dry));
        anc21_s.room.shut = 0;
        let anc21_houses = of(&anc_lots, anc21_lk, &anc21_s)
            .places
            .iter()
            .filter(|p| anc_lots[p.lot].house)
            .count();
        let mut anc_ms = Vec::new();
        let mut cls_ms = Vec::new();
        for tile in 0..24 {
            let mut s = walled(anc21_lk, site(&anc_lots, tile, anc21_lk, 0, &dry));
            s.room.shut = 0;
            let t0 = std::time::Instant::now();
            let _ = of(&anc_lots, anc21_lk, &s);
            anc_ms.push(t0.elapsed().as_secs_f64() * 1e3);

            let mut s = walled(cls12_lk, site(&cls_lots, tile, cls12_lk, 0, &dry));
            s.room.shut = 0;
            let t0 = std::time::Instant::now();
            let _ = of(&cls_lots, cls12_lk, &s);
            cls_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
        anc_ms.sort_by(f64::total_cmp);
        cls_ms.sort_by(f64::total_cmp);
        eprintln!(
            "counts: cls13_tile12_north_closed={cls12_houses} anc13_tile21={anc21_houses} | median_ms: anc13={:.2} cls13={:.2}",
            anc_ms[12], cls_ms[12]
        );
    }
}
