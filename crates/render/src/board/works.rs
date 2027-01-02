//! Which solid model stands for each land work, and which way it faces. Every work is built round one side of its hex,
//! turning by whole hex sides to leave water, roads and neighbouring towns free. Both fishing boats and fish farms
//! also try a small turn and shift chosen by the hex. A tight shore or a large town can force a farm back to the arc.
use super::bridges::RAMP;
use super::pack::Pack;
use super::packets::SiteKind;
use super::scatter::{from_border, from_road};
use crate::noise::{hash3, rnd};
use legatum_core::types::ImprovementKind;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, TAU};

/// Stands where a town has its fires (`towns::fires`), for the shader to blacken a pillaged work from end to end.
pub const PILLAGED: u16 = 7;
/// Stands there too, for the shader to light the gifts at an Ancient Ruin.
const GIFTS: u16 = 5;
/// And there, for snow on the ledges of a mine or a quarry and on the roof of a byre.
const SNOWY: u16 = 32;

/// The model of one length of the fence round a pasture.
const FENCE: &str = "pasture-fence";

/// A piece that the board places round a pasture's byre: its model, where it stands from the hex's middle, and its turn.
pub type Loose = (&'static str, [f32; 2], f32);

/// A hex's own ground, as `DESERT` and `TUNDRA` in ground.wgsl.
const DESERT: u16 = 2;
const TUNDRA: u16 = 3;

/// What a work has in the place of a town's fires, on this ground.
pub fn fires(model: &str, pillaged: bool, ground: u16) -> u16 {
    match model {
        "ruin" => GIFTS,
        _ if pillaged => PILLAGED,
        _ if ground == TUNDRA && floor(model) != 0. => SNOWY,
        _ => 0,
    }
}

/// What multiplies its paint there, 128 for no change: a mine or a quarry is cut into the sandstone of a desert.
pub fn stone(model: &str, ground: u16) -> [u8; 3] {
    match ground {
        DESERT if matches!(floor(model), 2. | 3.) && !workshop(model) => [152, 132, 99],
        _ => [128; 3],
    }
}

/// Whether the fire took this piece of a pillaged pasture: some of its fence lies in gaps.
pub fn fallen(piece: &str, tile: u32, k: usize) -> bool {
    piece == FENCE && hash3(tile as i32, k as i32 / 2, 936) < 0.4
}

/// Frames a second the moving parts ask of the page's slow clock: the wind's own.
pub const RATE: u8 = 8;
/// They stand still where a map unit is fewer device pixels than this: nobody could see them move.
pub const SHOWS: f32 = 1.;

/// Whether a model has parts that move.
pub fn busy(model: &str) -> bool {
    !matches!(
        model,
        "farm" | "camp" | "ruin" | "pasture" | "ranch" | "ranch-shed" | "cow-brown" | FENCE
    ) && !model.starts_with("tomb")
}

/// `Stand::blend` of a work, or of a built wonder with boats, whose parts move: 0, how far it is from one pose to the next, and the two. Every tile is at a
/// moment of its own. On a stopped clock they stand as they were built.
pub fn moved((round, steps): (f32, u8), tile: u32, seconds: f32) -> [u8; 4] {
    if seconds <= 0. {
        return [0; 4];
    }
    let share = hash3(tile as i32, 0, 5) as f32 + seconds / round;
    let at = share.rem_euclid(1.) * f32::from(steps);
    let row = (at as u8).min(steps - 1);
    [0, ((at - f32::from(row)) * 255.) as u8, row, row + 1]
}

/// The model of the pack `works` for an improvement, as the 2D map picks its painting. A pillaged one keeps it.
pub fn model(kind: ImprovementKind, upgraded: bool, rivers: u8) -> &'static str {
    match (kind, upgraded) {
        (ImprovementKind::Farm, false) => "farm",
        (ImprovementKind::Farm, true) if rivers == 0 => "well-farm",
        (ImprovementKind::Farm, true) => "irrigated-farm",
        (ImprovementKind::Pasture, false) => "pasture",
        (ImprovementKind::Pasture, true) => "ranch",
        (ImprovementKind::Quarry, false) => "quarry",
        (ImprovementKind::Quarry, true) => "deep-quarry",
        (ImprovementKind::Mine, false) => "mine",
        (ImprovementKind::Mine, true) => "deep-mine",
        (ImprovementKind::LumberMill, _) => "lumber-mill",
        (ImprovementKind::OilWell, false) => "oil-well",
        (ImprovementKind::OilWell, true) => "deep-oil-well",
        (ImprovementKind::SaltpetreWorks, false) => "saltpetre-works",
        (ImprovementKind::SaltpetreWorks, true) => "deep-saltpetre-works",
        (ImprovementKind::QuartzMine, false) => "quartz-mine",
        (ImprovementKind::QuartzMine, true) => "deep-quartz-mine",
        (ImprovementKind::FishingBoats, false) => "fishing-boats",
        (ImprovementKind::FishingBoats, true) | (ImprovementKind::Aquaculture, _) => "aquaculture",
    }
}

/// Three colours of the staggered grid, 0 to 2. Across a row the colour advances one,
/// and the two neighbours on the next row have the other two colours.
pub fn colour(tile: u32, width: u32) -> usize {
    let (col, row) = (tile % width, tile / width);
    ((col + 2 * (row % 2)) % 3) as usize
}

const BOATS: [&str; 3] = ["fishing-boats", "fishing-single", "fishing-pair"];

pub fn boats(tile: u32, width: u32) -> &'static str {
    BOATS[colour(tile, width)]
}

pub fn pens(tile: u32, width: u32) -> &'static str {
    ["aquaculture", "fish-jetty", "fish-floats"][colour(tile, width)]
}

/// Neighbouring mills, wells and saltpetre works face different sides of their hexes where there is room.
/// Neighbouring quartz mines are mirrored or turned a little. All prefer to show their fronts to the player.
pub fn faces_player(model: &str) -> bool {
    floor(model) >= 2.
}

/// Keep the sides of a gun or tank ring clear. Use the same layout as between roads.
pub fn beside_wide_unit(model: &'static str) -> &'static str {
    if workshop(model) && !irrigated(model) {
        close(model).unwrap_or(model)
    } else {
        model
    }
}

fn irrigated(model: &str) -> bool {
    matches!(model, "irrigated-farm" | "well-farm")
}

pub(super) fn workshop(model: &str) -> bool {
    irrigated(model)
        || floor(model) == 4.
        || matches!(
            model.trim_end_matches("-close"),
            "quartz-mine" | "deep-quartz-mine"
        )
}

/// A mine or a quarry cut into the hillside: strongly directional, showing its mouth or cut benches to the viewer.
pub(super) fn dug(model: &str) -> bool {
    matches!(floor(model), 2. | 3.) && !workshop(model)
}

/// Whether a work at this turn shows its front (or one step aside, mirrored) toward the normal view from the south.
fn shows_front(turn: f32) -> bool {
    matches!(((turn / FRAC_PI_3).round() as i32).rem_euclid(6), 0 | 1 | 5)
}

/// Distance inward from the hex's six sides.
fn inside_hex([x, y]: [f32; 2]) -> f32 {
    let side = |e: usize| {
        let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
        x * cos + y * sin
    };
    0.866_025_4 * crate::geom::HEX_SIZE - (0..6).map(side).fold(0f32, f32::max)
}

/// Whether a model stands with its left and right exchanged, on a tile of this [`colour`]. A mine or a quarry that roads have
/// turned aside does so by its turn instead, for its mouth looks a little inward: that way it still shows it to the view.
pub fn mirrored(model: &str, tile: u32, colour: usize, turn: f32) -> bool {
    match model {
        "fish-floats" => hash3(tile as i32, 0, 234) < 0.5,
        _ if !faces_player(model) => false,
        _ => match ((turn / FRAC_PI_3).round() as i32).rem_euclid(6) {
            0 | 3 => colour == 1,
            aside => aside > 3,
        },
    }
}

/// The usual extra turn about the middle of the hex.
const SWING: f32 = 0.26;

/// Whether the work can take an extra turn on this tile and must check for borders.
pub fn swings(model: &str, colour: usize) -> bool {
    model == "irrigated-farm"
        || (faces_player(model) || irrigated(model))
            && (colour == 2 || (colour == 1 && workshop(model)))
}

/// The model for a site.
pub fn site(kind: SiteKind) -> Option<&'static str> {
    match kind {
        SiteKind::Camp => Some("camp"),
        SiteKind::Ruin => Some("ruin"),
        SiteKind::TombStage1 => Some("tomb-1"),
        SiteKind::TombStage2 => Some("tomb-2"),
        SiteKind::TombStage3 => Some("tomb-3"),
        SiteKind::Tomb => Some("tomb"),
    }
}

/// The works whose ground is worn, in the order of ground.wgsl's `yards`, and how dark the earth is there: from pale stone
/// dust to coal and oil.
const WORN: [(&str, u8); 29] = [
    ("farm", 110),
    ("irrigated-farm", 110),
    ("irrigated-farm-close", 110),
    ("pasture", 120),
    ("ranch", 120),
    ("quarry", 25),
    ("quarry-close", 25),
    ("deep-quarry", 25),
    ("deep-quarry-close", 25),
    ("mine", 45),
    ("mine-close", 45),
    ("deep-mine", 55),
    ("deep-mine-close", 55),
    ("lumber-mill", 90),
    ("lumber-mill-close", 90),
    ("oil-well", 205),
    ("oil-well-close", 205),
    ("deep-oil-well", 220),
    ("deep-oil-well-close", 220),
    ("saltpetre-works", 75),
    ("saltpetre-works-close", 75),
    ("deep-saltpetre-works", 75),
    ("deep-saltpetre-works-close", 75),
    ("quartz-mine", 15),
    ("quartz-mine-close", 15),
    ("deep-quartz-mine", 15),
    ("deep-quartz-mine-close", 15),
    ("camp", 105),
    ("well-farm", 110),
];

/// The same work with fewer loose pieces round it, its buildings as large as ever, for a hex where roads and rivers leave no
/// room for all of it.
fn close(model: &str) -> Option<&'static str> {
    let named = |n: &&str| n.strip_suffix("-close") == Some(model);
    WORN.iter().map(|w| w.0).find(named)
}

/// The side of a yard's map, over so many units of ground round the hex's middle: [`ROUND`] for a work, [`TOWN`] for a town.
pub const YARD: u32 = 72;
const ROUND: f32 = 72.;
/// A town's trodden edge goes a little past its last house.
pub const TOWN: f32 = 2. * (super::towns::MOST + 5.);

/// How many of the maps are the works'. A town's own come after them.
pub const YARDS: usize = WORN.len();

/// The map of one yard: how far off each place lies from what stands there, how dark its earth is, and how far off the line of
/// a town's Walls lies, and last how much of it is paved.
pub fn yard(
    round: f32,
    dark: u8,
    far: impl Fn([f32; 2]) -> f32,
    walls: impl Fn([f32; 2]) -> f32,
    paved: impl Fn([f32; 2]) -> f32,
) -> Vec<[u8; 4]> {
    map(round, |place| {
        let bytes = [walls(place).abs() * 25., 255. * paved(place)];
        [far(place), dark.into(), bytes[0], bytes[1]]
    })
}

/// The map of a yard from what each place on it has: how far off it lies, and then three bytes.
pub fn map(round: f32, of: impl Fn([f32; 2]) -> [f32; 4]) -> Vec<[u8; 4]> {
    let at = |k: u32| ((k as f32 + 0.5) / YARD as f32 - 0.5) * round;
    (0..YARD * YARD)
        .map(|k| {
            let [far, a, b, c] = of([at(k % YARD), at(k / YARD)]);
            [(far + 2.) * 14., a, b, c].map(|v| v as u8)
        })
        .collect()
}

/// What ground.wgsl reads of a work: which way it is turned, from 1, and eight times its place in [`WORN`]. 0 for one that
/// leaves its ground alone.
pub fn worn(model: &str, turn: f32) -> u16 {
    let place = WORN.iter().position(|w| w.0 == model);
    place.map_or(0, |k| {
        (turn / FRAC_PI_3).round() as u16 % 6 + 1 + 8 * k as u16
    })
}

/// The ground each model covers, as the pack lists it: squares by their middles, counted from the hex's own.
#[derive(Deserialize)]
pub struct Feet {
    /// The side of a square.
    step: f32,
    covers: BTreeMap<String, Vec<[f32; 2]>>,
    /// The ground that is a work's own, for those that have some.
    #[serde(default)]
    floors: BTreeMap<String, Floor>,
}

/// A pen's grass, or the bare floor of a quarry or a mine.
#[derive(Deserialize)]
struct Floor {
    /// Its corners in order.
    outline: Vec<[f32; 2]>,
    /// The places in a pen round which the grass is worn off. A bare floor has none.
    trodden: Vec<[f32; 2]>,
}

impl Floor {
    /// How far outside of it a place lies, and less than 0 inside.
    fn distance(&self, [x, y]: [f32; 2]) -> f32 {
        let next = self.outline.iter().cycle().skip(1);
        let (mut near, mut inside) = (f32::MAX, false);
        for (&[a, b], &[c, d]) in self.outline.iter().zip(next) {
            let (along, down) = (c - a, d - b);
            let t = ((x - a) * along + (y - b) * down) / (along * along + down * down);
            let t = t.clamp(0., 1.);
            near = near.min((x - a - t * along).hypot(y - b - t * down));
            inside ^= (b > y) != (d > y) && x < a + along * (y - b) / down;
        }
        if inside { -near } else { near }
    }

    fn to_trodden(&self, [x, y]: [f32; 2]) -> f32 {
        let far = |[a, b]: &[f32; 2]| (x - a).hypot(y - b);
        self.trodden.iter().map(far).fold(f32::MAX, f32::min)
    }
}

/// What a work's floor is, as ground.wgsl's `worn` tells them apart.
fn floor(model: &str) -> f32 {
    match model.trim_end_matches("-close") {
        "pasture" | "ranch" => 1.,
        "quarry" | "deep-quarry" => 2.,
        "mine" | "deep-mine" | "quartz-mine" | "deep-quartz-mine" => 3.,
        "lumber-mill"
        | "oil-well"
        | "deep-oil-well"
        | "saltpetre-works"
        | "deep-saltpetre-works" => 4.,
        _ => 0.,
    }
}

/// The model a work stands as, its turn, and how far it is moved across its hex, in the model's own directions before it is
/// turned.
pub type Placed = (&'static str, f32, [f32; 2]);

/// How far that is from the hex's middle on the map.
pub fn moved_by((_, turn, [x, y]): Placed) -> [f32; 2] {
    let (sin, cos) = turn.sin_cos();
    [cos * x - sin * y, sin * x + cos * y]
}

/// Nothing of a work lies this near the middle of its hex, where a unit stands.
const MIDDLE: f32 = 10.;

/// How far a river's banks reach from its water.
const BANKS: f32 = 2.2;

impl Feet {
    pub fn read(pack: &Pack) -> Result<Self, String> {
        let feet = pack.manifest.get("feet").ok_or("No feet")?;
        let mut feet = Self::deserialize(feet).map_err(|e| format!("feet: {e}"))?;
        // Either way round, so that a mirrored one needs no list of its own.
        for (_, covers) in feet.covers.iter_mut().filter(|(n, _)| faces_player(n)) {
            let other: Vec<_> = covers.iter().map(|[x, y]| [-x, *y]).collect();
            covers.extend(
                other
                    .into_iter()
                    .filter(|at| !covers.contains(at))
                    .collect::<Vec<_>>(),
            );
        }
        let known = |n: &String| feet.covers.contains_key(n);
        match pack.models.keys().find(|n| !known(n)) {
            Some(n) => Err(format!("No feet for {n}")),
            None => Ok(feet),
        }
    }

    /// Those squares for a work as it stands.
    pub fn turned(&self, placed: Placed) -> impl Iterator<Item = [f32; 2]> {
        let (model, turn, _) = placed;
        let [a, b] = moved_by(placed);
        let (sin, cos) = turn.sin_cos();
        let covers = self.covers.get(model).map_or(&[][..], Vec::as_slice);
        covers
            .iter()
            .map(move |[x, y]| [cos * x - sin * y + a, sin * x + cos * y + b])
    }

    /// The layout and the turn for a tile's work, given the edges its roads take, a bit for each from the east clockwise, how
    /// far they stray from its middle, and how far a place from its middle lies from what is there now, water or a town
    /// beside it, and from the ground that such a town may yet take. `border` has a bit for each side with a border's line.
    /// It never changes its size: where no turn keeps all of it
    /// off the water, that town and the roads, it stands [`close`]. Fishing boats and fish farms try a small extra turn and shift
    /// chosen by the hex. They move towards open water if needed. If a jetty or loose group cannot clear the shore,
    /// the ship and neighbouring towns, try the arc, even if a town has only just grown into the way.
    /// Neighbours have different colours ([`colour`]), and so pastures, mines and quarries side by side are no copies of each other.
    pub fn place(
        &self,
        model: &'static str,
        (tile, colour): (usize, usize),
        (road, strays): (u8, [f32; 2]),
        border: u8,
        rivers: u8,
        taken: impl Fn([f32; 2]) -> [f32; 2],
    ) -> Placed {
        // Every hex differs, but some works have a front, and show it to the normal view if they can: a tomb, a ruin's lit door,
        // the cut of a quarry and the mouth of a mine. These next try a turn to either side, and their backs last.
        let fishing =
            BOATS.contains(&model) || matches!(model, "aquaculture" | "fish-jetty" | "fish-floats");
        let varies = fishing || irrigated(model) || floor(model) == 4.;
        let front = varies || model == "ruin" || faces_player(model) || model.starts_with("tomb");
        let chance = rnd(tile as i64, 3, 930);
        let order = |k: usize| match front {
            // Adjacent hexes prefer different sides, with the original front as the next choice.
            true if varies && colour == 1 => [5, 0, 1, 4, 2, 3][k],
            true if varies && colour == 2 => [1, 0, 5, 2, 4, 3][k],
            true if chance < 0.5 => [0, 1, 5, 2, 4, 3][k],
            true => [0, 5, 1, 4, 2, 3][k],
            false if matches!(model, "pasture" | "ranch") => {
                (2 * colour + usize::from(chance < 0.5) + k) % 6
            }
            false => ((chance * 6.) as usize + k) % 6,
        };
        let half = 0.5 * self.step;
        // What is there now comes first, with a bridge's ramps where a road meets water, and then the roads. Room for a town to
        // grow only settles between turns that are equal on those: else a work moves into a river to make way for houses that may
        // never come.
        let covered = |placed| {
            let on = |at: [f32; 2]| {
                let road = from_road(at, road, strays) < super::scatter::ROAD + half;
                let [now, later] = taken(at);
                let banks = if road { RAMP } else { BANKS };
                [now < banks + half, road, later < BANKS + half]
            };
            (self.turned(placed).map(on)).fold([0; 3], |sum, on| {
                [0, 1, 2].map(|n| sum[n] + usize::from(on[n]))
            })
        };
        // Try the river banks first, favouring the eastern corner on a bend.
        // If neither layout fits at the water, place a well like any inland Farm.
        let model = if model == "irrigated-farm" && rivers != 0 {
            for bank in [1, 5, 0, 2, 4, 3]
                .into_iter()
                .filter(|e| rivers & (1 << e) != 0)
            {
                let side = ((bank + 1) % 6) as f32 * FRAC_PI_3;
                for name in [model, "irrigated-farm-close"] {
                    for by in [0.30 + colour as f32 * 0.02, SWING, SWING * 0.5, 0.] {
                        let angle = if bank == 5 { FRAC_PI_3 - by } else { by };
                        let p = (name, side + angle, [0.; 2]);
                        if covered(p) == [0; 3]
                            && self.turned(p).all(|at| from_border(at, border) > half)
                        {
                            return p;
                        }
                    }
                }
            }
            "well-farm"
        } else {
            model
        };
        // The first of the best, so that equal ones differ from tile to tile.
        let turns = |model, over| (0..6).map(move |k| (model, order(k) as f32 * FRAC_PI_3, over));
        let best = |model| {
            let all = turns(model, [0.; 2]).map(|t| (covered(t), t));
            all.min_by_key(|t| t.0).unwrap()
        };
        // Its compact layout only where no turn of the whole one is clear.
        let shift_front = |target: &'static str, base: ([usize; 3], Placed)| {
            if !dug(model) || (base.0[..2] == [0; 2] && shows_front(base.1.1)) {
                return base;
            }
            // Prefer a small outward shift that keeps the mouth or cut benches facing the viewer over turning away
            // (or falling back to a compact layout), while staying inside the hex, off borders and off the unit ring.
            const SHIFTS: [[f32; 2]; 5] = [[0., -1.], [-1., -1.], [1., -1.], [0., -2.], [0., -2.5]];
            let front = [order(0), order(1), order(2)];
            SHIFTS
                .into_iter()
                .flat_map(|over| {
                    front
                        .into_iter()
                        .filter(|&k| matches!(k, 0 | 1 | 5))
                        .map(move |k| (target, k as f32 * FRAC_PI_3, over))
                })
                .filter_map(|p| {
                    let cov = covered(p);
                    (cov[..2] == [0; 2]
                        && (base.0[..2] != [0; 2] || cov[2] <= base.0[2])
                        && self.distance(p, [0.; 2]) > MIDDLE
                        && self
                            .turned(p)
                            .all(|at| inside_hex(at) > 1. && from_border(at, border) > half))
                    .then_some((cov, p))
                })
                .min_by_key(|(cov, _)| cov[2])
                .unwrap_or(base)
        };
        let whole = shift_front(model, best(model));
        if swings(model, colour) && whole.1.2 == [0.; 2] {
            // Even a nearly symmetric saw shed should face a different way from its neighbour.
            let turns = if workshop(model) {
                let by = if colour == 1 { SWING } else { -SWING };
                [by, by * 0.5]
            } else {
                [SWING, -SWING]
            };
            let swung = turns.map(|by| (model, whole.1.1 + by, [0.; 2]));
            // One end of it comes near a side of the hex so, where a border's line may run.
            let clear = |p: &Placed| {
                let off_line = |at| from_border(at, border) > half;
                covered(*p) == [0; 3]
                    && self.distance(*p, [0.; 2]) > MIDDLE
                    && self.turned(*p).all(off_line)
            };
            if let Some(swung) = swung.into_iter().find(clear) {
                return swung;
            }
        }
        if fishing {
            // Vary the angle and spacing only where the whole footprint stays clear.
            let slant = (rnd(tile as i64, 6, 190) as f32 - 0.5) * 0.92;
            let shift = (rnd(tile as i64, 6, 191) as f32 - 0.5) * 2.4;
            let turned = (model, whole.1.1 + slant, [shift, 0.]);
            if covered(turned) == [0; 3] && self.distance(turned, [0.; 2]) > MIDDLE {
                return turned;
            }
        }
        if fishing && whole.0[0] > 0 {
            // As little as will do, and never into the place of a ship on the hex.
            let ways = [0f32, -1., 1., -2., 2., -4., 4., -6., 6.].into_iter();
            let mut moves: Vec<_> = ways
                .flat_map(|x| [0f32, 2., 4., 6., 8.].map(|y| [x, y]))
                .collect();
            moves.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
            // The arc leaves more room in the middle to slide away from a tight shore.
            // Keep the preferred layout wherever it fits, then try the original arc.
            let arc = matches!(model, "fish-jetty" | "fish-floats").then_some("aquaculture");
            for layout in [Some(model), arc].into_iter().flatten() {
                let mut all = moves.iter().flat_map(|&over| turns(layout, over));
                if let Some(clear) =
                    all.find(|p| self.distance(*p, [0.; 2]) > MIDDLE && covered(*p)[0] == 0)
                {
                    return clear;
                }
            }
            // The coast can close round a single sea hex. Keep the skiff and two narrow pens there.
            return if BOATS.contains(&model) {
                whole.1
            } else {
                best("fish-inlet").1
            };
        }
        let small = close(model)
            .filter(|_| whole.0[..2] != [0; 2])
            .map(|m| shift_front(m, best(m)));
        let either = [Some(whole), small].into_iter().flatten();
        either.min_by_key(|t| t.0).unwrap().1
    }

    /// A map for each of [`WORN`], facing north: how far off the work stands, and how dark the earth is.
    pub fn yards(&self) -> Vec<[u8; 4]> {
        let map = |(model, dark): (&'static str, u8)| {
            let far = move |[x, y]: [f32; 2]| {
                match model.trim_end_matches("-close") {
                    // Trodden all over inside its palisade.
                    "camp" => x.hypot(y) - 21.,
                    // Trodden in the pen and round its byre, but hardly past the rails.
                    "pasture" | "ranch" => self.distance((model, 0., [0.; 2]), [x, y]) + 1.,
                    // Before the cut, not over the hill behind it: that keeps the grass of the land.
                    "quarry" | "deep-quarry" | "mine" | "deep-mine" => {
                        let own = self.distance((model, 0., [0.; 2]), [x, y]) + 1.;
                        let hill = if model.ends_with("-close") { 25. } else { 22. };
                        own.max(1.4 * (x.hypot(y) - hill))
                    }
                    _ => self.distance((model, 0., [0.; 2]), [x, y]),
                }
            };
            map(ROUND, |at| {
                let Some(own) = self.floors.get(model) else {
                    return [far(at), dark.into(), 255., 0.];
                };
                let worn = match own.trodden.len() {
                    0 => dark.into(),
                    _ => (own.to_trodden(at) + 2.) * 14.,
                };
                [
                    far(at),
                    worn,
                    (own.distance(at) + 8.) * 14.,
                    60. * floor(model),
                ]
            })
        };
        WORN.into_iter().flat_map(map).collect()
    }

    /// How far a place lies from a work, both counted from the hex's middle. 0 or less on it.
    pub fn distance(&self, placed: Placed, [x, y]: [f32; 2]) -> f32 {
        let near = |[a, b]: [f32; 2]| (x - a).hypot(y - b);
        let nearest = self.turned(placed).map(near).fold(f32::MAX, f32::min);
        nearest - 0.7 * self.step
    }

    /// Where each length of the fence round a pasture stands, from the hex's middle, and its turn. It goes round most of the
    /// tile, and leaves out whatever is not `open`, and its gate by the byre. Where the only `road` comes in, its gate stands
    /// open. None round another work.
    pub fn fence(
        &self,
        placed: Placed,
        tile: u32,
        road: u8,
        open: impl Fn([f32; 2]) -> bool,
    ) -> Vec<Loose> {
        const SIDES: usize = 33;
        if floor(placed.0) != 1. {
            return Vec::new();
        }
        let (sin, cos) = placed.1.sin_cos();
        let gate = self.floors.get(placed.0).and_then(|f| f.trodden.last());
        let gate = gate.map(|[x, y]| [cos * x - sin * y, sin * x + cos * y]);
        // A little inside of the hex, rounder than it, and no two alike.
        let corner = |k: usize| {
            let turn = k as f32 * TAU / SIDES as f32;
            let out = (turn / FRAC_PI_3).fract() - 0.5;
            let side = 27.3 / (out.abs() * 0.8 * FRAC_PI_3).cos();
            let far = side + 1.4 * (rnd(tile as i64, k as i64 / 3, 931) as f32 - 0.5);
            [far * turn.cos(), far * turn.sin()]
        };
        let length = |k: usize| {
            let ([a, b], [c, d]) = (corner(k), corner((k + 1) % SIDES));
            let at = [(a + c) / 2., (b + d) / 2.];
            let shut = gate.is_none_or(|g| (at[0] - g[0]).hypot(at[1] - g[1]) > 3.4);
            (shut && [[a, b], at, [c, d]].into_iter().all(&open))
                .then(|| (FENCE, at, (d - b).atan2(c - a)))
        };
        let mut out: Vec<Loose> = (0..SIDES).filter_map(length).collect();
        if road.count_ones() == 1 {
            let way = road.trailing_zeros() as f32 * FRAC_PI_3;
            let off = |[x, y]: [f32; 2]| (x - 29. * way.cos()).hypot(y - 29. * way.sin());
            // It hangs on a post beside the road, on the side where there is room for it, and leans away from the road.
            let hung = |k: usize| {
                let after = (k + 1) % SIDES;
                let side = match [k, after].map(|k| length(k).is_some()) {
                    [true, false] => 0.35,
                    [false, true] => -0.35,
                    _ => return None,
                };
                let [x, y] = corner(after);
                let inward = way + std::f32::consts::PI + side;
                let at = [x + 2.6 * inward.cos(), y + 2.6 * inward.sin()];
                (off([x, y]) < 12. && open(at)).then_some((off([x, y]), (FENCE, at, inward)))
            };
            let gates = (0..SIDES).filter_map(hung);
            out.extend(gates.min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| g.1));
        }
        out
    }

    /// The herd of a pasture, and a ranch's shed: spread over the tile between the byre and the roads, and clear of the place
    /// of a unit. Each stands wherever the next corner of the hex, or then the next side, has room for it.
    pub fn herd(
        &self,
        placed: Placed,
        tile: u32,
        open: impl Fn([f32; 2], f32) -> bool,
    ) -> Vec<Loose> {
        let pieces: &[&'static str] = match placed.0 {
            "pasture" => &["cow-pale", "cow-pied", "cow-brown", "cow-pale"],
            "ranch" => &[
                "ranch-shed",
                "cow-pale",
                "cow-pied",
                "cow-brown",
                "cow-pale",
                "cow-pied",
            ],
            _ => return Vec::new(),
        };
        let dice = |k: usize, salt| rnd(tile as i64, k as i64, salt) as f32;
        let first = (dice(0, 932) * 6.) as usize;
        let places = (0..36).map(|k| {
            // The corners first, every other one and then those between, and the sides after them. Then all over again, each a little to one side.
            let corner =
                (first + [0, 2, 4, 1, 3, 5][k % 6]) as f32 + if k % 12 < 6 { 0.5 } else { 0. };
            (k, corner * FRAC_PI_3)
        });
        let mut pieces = pieces.iter().peekable();
        let mut out: Vec<Loose> = Vec::new();
        for (k, turn) in places {
            let Some(&&model) = pieces.peek() else { break };
            let shed = model == "ranch-shed";
            let (turn, far) = match shed {
                true => (turn, 22.5),
                false => (turn + 0.3 * (dice(k, 933) - 0.5), 16.5 + 4.5 * dice(k, 934)),
            };
            let at = [far * turn.cos(), far * turn.sin()];
            let free =
                |l: &Loose| (at[0] - l.1[0]).hypot(at[1] - l.1[1]) > if shed { 8. } else { 7. };
            if out.iter().all(free) && open(at, if shed { 3.5 } else { 2.5 }) {
                let faces = if shed {
                    turn - FRAC_PI_2
                } else {
                    TAU * dice(k, 935)
                };
                out.push((model, at, faces));
                pieces.next();
            }
        }
        out
    }

    /// The same from its floor too, where no plant grows.
    pub fn from_floor(&self, placed: Placed, at: [f32; 2]) -> f32 {
        let (sin, cos) = placed.1.sin_cos();
        let [ox, oy] = placed.2;
        let own = [
            cos * at[0] + sin * at[1] - ox,
            cos * at[1] - sin * at[0] - oy,
        ];
        let floor = self.floors.get(placed.0);
        floor
            .map_or(f32::MAX, |f| f.distance(own))
            .min(self.distance(placed, at))
    }

    /// How far a place lies before a work, as the normal view from the south has it, also with the map turned a little to
    /// either side. A thing there that hides no more ground than this hides none of the work. Beside it and behind it
    /// nothing does.
    pub fn before(&self, placed: Placed, [x, y]: [f32; 2]) -> f32 {
        let behind = |[a, b]: &[f32; 2]| y > *b && (x - a).abs() < y - b + self.step;
        let near = |[a, b]: [f32; 2]| (x - a).hypot(y - b);
        let squares = self.turned(placed).filter(behind);
        squares.map(near).fold(f32::MAX, f32::min) - 0.7 * self.step
    }

    /// Whether places lie more than `room` from a work. It turns the work once, for many of them.
    pub fn clear(&self, placed: Placed, room: f32) -> impl Fn([f32; 2]) -> bool + use<> {
        let squares: Vec<_> = self.turned(placed).collect();
        let least = (room + 0.7 * self.step).powi(2);
        move |[x, y]| {
            let far = |[a, b]: &[f32; 2]| (x - a) * (x - a) + (y - b) * (y - b) > least;
            squares.iter().all(far)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack::Corner;
    use crate::geom::HEX_SIZE;

    /// A yard in the north, from north-west to north-east.
    fn yard() -> Feet {
        let place = |k: i32| {
            let a = (k as f32 * 15. - 90.).to_radians();
            [27. * a.cos(), 27. * a.sin()]
        };
        Feet {
            step: 3.,
            covers: BTreeMap::from([("mine".into(), (-3..=3).map(place).collect())]),
            floors: BTreeMap::new(),
        }
    }

    const NONE: (u8, [f32; 2]) = (0, [0.; 2]);
    const FREE: [f32; 2] = [f32::MAX; 2];

    impl Feet {
        fn turn(
            &self,
            model: &'static str,
            tile: usize,
            way: (u8, [f32; 2]),
            taken: impl Fn([f32; 2]) -> [f32; 2],
        ) -> f32 {
            self.place(model, (tile, 0), way, 0, 0, taken).1
        }
    }

    #[test]
    fn only_a_riverside_irrigated_farm_has_a_wheel() {
        use ImprovementKind::Farm;
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        assert_eq!(model(Farm, true, 0), "well-farm");
        for edge in 0..6 {
            assert_eq!(model(Farm, true, 1 << edge), "irrigated-farm");
            assert_eq!(model(Farm, false, 1 << edge), "farm");
            let (sin, cos) = (edge as f32 * FRAC_PI_3).sin_cos();
            let bank = |[x, y]: [f32; 2]| 0.866 * HEX_SIZE - 3. - x * cos - y * sin;
            for tile in 0..3 {
                let placed = feet.place("irrigated-farm", (tile, tile), NONE, 0, 1 << edge, |at| {
                    [bank(at), f32::MAX]
                });
                assert_eq!(placed.0, "irrigated-farm");
                let (s, c) = placed.1.sin_cos();
                let intake = [25.68 * s, -25.68 * c];
                assert!((BANKS..6.).contains(&bank(intake)), "{edge} {placed:?}");
                assert!(
                    feet.turned(placed)
                        .all(|at| bank(at) >= BANKS + feet.step / 2.)
                );
            }
        }
    }

    #[test]
    fn a_farm_uses_its_well_when_the_only_bank_is_blocked() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let east = 1;
        let bank = |[x, _]: [f32; 2]| [0.866 * HEX_SIZE - 3. - x, f32::MAX];
        // A bend from the north-east to the east crosses both wheel layouts.
        let roads = (0b100001, [0.; 2]);
        for tile in 0..3 {
            let at = (tile, tile);
            let blocked = feet.place("irrigated-farm", at, roads, east, east, bank);
            assert_eq!(blocked, feet.place("well-farm", at, roads, east, 0, bank));
            assert_eq!(beside_wide_unit(blocked.0), "well-farm");
            let clear = feet.place("irrigated-farm", at, NONE, east, east, bank);
            assert_eq!(clear.0, "irrigated-farm");
        }
    }

    #[test]
    fn the_shader_reads_a_towns_map_as_wide_as_it_is_and_after_the_works() {
        let shader = include_str!("ground.wgsl");
        assert!(
            shader.contains(&format!("const YARDS = {YARDS}u;")),
            "{YARDS}"
        );
        assert!(
            shader.contains(&format!("const ROUND = {TOWN}.;")),
            "{TOWN}"
        );
        let layer = |model| WORN.iter().position(|w| w.0 == model).unwrap() as u16;
        for (name, number) in [
            ("PASTURE", layer("pasture")),
            ("RANCH", layer("ranch")),
            ("DESERT", DESERT),
            ("TUNDRA", TUNDRA),
        ] {
            let line = format!("const {name} = {number}u;");
            assert!(shader.contains(&line), "{line}");
        }
    }

    #[test]
    fn neighbouring_pens_differ_even_where_the_coast_turns() {
        for width in [15, 16, 17] {
            for tile in 0..width * 12 {
                let name = pens(tile, width);
                for edge in 0..6 {
                    if let Some(other) =
                        crate::noise::neighbor_index(tile as usize, edge, width as i32, 12)
                    {
                        assert_ne!(name, pens(other as u32, width));
                    }
                }
            }
        }
    }

    #[test]
    fn neighbouring_works_are_no_copies() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        // Its own ground, without that of its mirror image.
        let own = Feet::deserialize(&pack.manifest["feet"]).unwrap();
        let far = |placed: Placed| {
            let out = |[x, y]: [f32; 2]| {
                let side = |e: usize| {
                    let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
                    x * cos + y * sin
                };
                (0..6).map(side).fold(0., f32::max)
            };
            own.turned(placed).map(out).fold(0., f32::max)
        };
        for model in [
            "pasture",
            "ranch",
            "quarry",
            "deep-quarry",
            "mine",
            "deep-mine",
            "lumber-mill",
            "oil-well",
            "deep-oil-well",
            "saltpetre-works",
            "deep-saltpetre-works",
            "quartz-mine",
            "deep-quartz-mine",
        ] {
            for tile in 0..40 {
                let stood = [0, 1, 2].map(|colour| {
                    let placed = feet.place(model, (tile, colour), NONE, 0, 0, |_| FREE);
                    assert_eq!(placed.0, model);
                    // The ground of these works is wider than the builder's own limit once it swings about its middle, so
                    // what holds is the hex itself: none comes within a unit of its side.
                    assert!(far(placed) < 0.866 * HEX_SIZE - 1., "{model}");
                    if workshop(model) && colour != 0 {
                        let side = (placed.1 / FRAC_PI_3).round();
                        let swing = placed.1 - side * FRAC_PI_3;
                        let signed = if colour == 1 { swing } else { -swing };
                        assert!(signed + 1e-6 >= 0.13, "{model} {swing}");
                    }
                    let turn = (placed.1 * 1e3) as i32;
                    (turn, mirrored(model, tile as u32, colour, placed.1))
                });
                let apart = stood[0] != stood[1] && stood[1] != stood[2] && stood[2] != stood[0];
                assert!(apart, "{model} {stood:?}");
            }
        }
    }

    #[test]
    fn neighbouring_buildings_and_boats_face_different_sides_in_the_open() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        for model in [
            "lumber-mill",
            "oil-well",
            "deep-oil-well",
            "saltpetre-works",
            "deep-saltpetre-works",
            "irrigated-farm",
            "well-farm",
            "fishing-boats",
            "aquaculture",
            "fish-jetty",
            "fish-floats",
        ] {
            let sides = (0..20)
                .map(|tile| {
                    let colour = colour(tile as u32, 5);
                    let placed = feet.place(model, (tile, colour), NONE, 0, 0, |_| FREE);
                    let side = (placed.1 / FRAC_PI_3).round() as i32;
                    assert!(matches!(side, 0 | 1 | 5));
                    side
                })
                .collect::<Vec<_>>();
            for tile in 0..20 {
                for edge in 0..6 {
                    if let Some(other) = crate::noise::neighbor_index(tile, edge, 5, 4) {
                        assert_ne!(sides[tile], sides[other], "{model} {tile} {other}");
                    }
                }
            }
        }
    }

    /// Check every visible corner against the border lines, including a reflected layout.
    #[test]
    fn a_dug_work_clears_borders_and_a_horseman() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        for model in [
            "quarry",
            "deep-quarry",
            "mine",
            "deep-mine",
            "lumber-mill",
            "oil-well",
            "deep-oil-well",
            "saltpetre-works",
            "deep-saltpetre-works",
            "quartz-mine",
            "deep-quartz-mine",
        ] {
            let level = pack.models[model].levels[0].corners.clone();
            let corners = &pack.corners[level.start as usize..level.end as usize];
            let mut swung = 0;
            for (border, tile) in (0..64u8).flat_map(|b| (0..6).map(move |t| (b, t))) {
                let colour = if workshop(model) { 1 + tile % 2 } else { 2 };
                let placed = feet.place(model, (tile, colour), NONE, border, 0, |_| FREE);
                let flip = mirrored(model, tile as u32, colour, placed.1);
                let aside = placed.1.rem_euclid(FRAC_PI_3);
                swung += usize::from(aside.min(FRAC_PI_3 - aside) > 0.1);
                let (sin, cos) = placed.1.sin_cos();
                for c in corners.iter().filter(|c| c.position[2] > 0.15) {
                    let [x, y, _] = c.position;
                    let x = if flip { -x } else { x };
                    let at = [cos * x - sin * y, sin * x + cos * y];
                    let off = from_border(at, border);
                    assert!(off > -0.1, "{model} {tile} {border:06b}: {off}");
                }
            }
            // Nor does anything of it stand on the ring of a horseman, 15.6 wide.
            let near = (corners.iter().filter(|c| c.position[2] > 0.15))
                .map(|c| c.position[0].hypot(c.position[1]))
                .fold(f32::MAX, f32::min);
            assert!(near > 15.7, "{model}: {near}");
            println!("{model}: {swung} of 384 swing");
            assert!(swung >= 6, "{model}");
        }
    }

    #[test]
    fn wide_units_leave_the_work_in_a_narrow_strip_at_the_back() {
        for name in ["mine", "deep-mine", "quarry", "deep-quarry"] {
            assert_eq!(beside_wide_unit(name), name);
        }
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        for name in [
            "lumber-mill",
            "saltpetre-works",
            "deep-saltpetre-works",
            "oil-well",
            "deep-oil-well",
            "quartz-mine",
            "deep-quartz-mine",
        ] {
            let model = beside_wide_unit(name);
            assert_eq!(Some(model), close(name));
            assert_eq!(beside_wide_unit(model), model);
            assert_eq!(stone(name, DESERT), [128; 3]);
            assert_eq!(stone(model, DESERT), [128; 3]);
            let level = pack.models[model].levels[0].corners.clone();
            for c in &pack.corners[level.start as usize..level.end as usize] {
                let [x, y, _] = c.position;
                assert!(x.abs() < 7. && y < -18., "{model} {x} {y}");
            }
        }
    }

    /// Whatever roads cross it, a pasture is fenced, its herd is whole, and none of it stands on a road, in the byre or where a
    /// unit does.
    #[test]
    fn a_pasture_keeps_its_herd_and_its_fence_beside_any_road() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let mut hung = 0;
        for (model, herd, tile) in (0..40).flat_map(|t| [("pasture", 4, t), ("ranch", 6, t)]) {
            for road in 0..64u8 {
                let strays = crate::board::scatter::strays(tile, road, false);
                let placed = feet.place(model, (tile, 0), (road, strays), 0, 0, |_| FREE);
                assert_eq!(placed.0, model);
                let open = |at: [f32; 2], room: f32| {
                    feet.distance(placed, at) > room && from_road(at, road, strays) > 4. + room
                };
                let cows = feet.herd(placed, tile as u32, open);
                let fence = feet.fence(placed, tile as u32, road, |at| open(at, 0.8));
                let roads = road.count_ones() as usize;
                let told = format!("{model} {tile} {road:06b}: {} {}", cows.len(), fence.len());
                // Four roads leave a ranch room for one piece fewer, and six leave any pasture fewer still.
                assert!(
                    cows.len() >= herd - usize::from(roads > 3) - usize::from(roads > 4),
                    "{told}"
                );
                assert!(fence.len() >= 25 - 3 * roads, "{told}");
                // The gate beside a road that ends there: a length that leads into the field from the fence.
                let gates = fence.iter().filter(|(_, [x, y], turn)| {
                    (x * turn.sin() - y * turn.cos()).abs() < 0.8 * x.hypot(*y)
                });
                let gates = gates.count();
                assert!(gates <= usize::from(roads == 1), "{told}");
                hung += gates;
                for (n, a) in cows.iter().enumerate() {
                    assert!(a.1[0].hypot(a.1[1]) > 16., "{told}");
                    let near = |b: &Loose| (a.1[0] - b.1[0]).hypot(a.1[1] - b.1[1]) < 7.;
                    assert!(!cows[n + 1..].iter().any(near), "{told}");
                }
            }
        }
        // Of 480 with one road. A byre hard by the road leaves no room for a gate there.
        assert!(hung > 400, "{hung}");
    }

    #[test]
    fn a_work_turns_away_from_roads_and_rivers() {
        let feet = yard();
        for tile in 0..40 {
            for road in 0..64u8 {
                let way = (road, [0.; 2]);
                let placed = feet.place("mine", (tile, 0), way, 0, 0, |_| FREE);
                let on = feet
                    .turned(placed)
                    .filter(|&p| from_road(p, road, [0.; 2]) < 4.5);
                // Two neighbouring free edges are enough room.
                let free = (0..6).any(|e| road >> e & 1 == 0 && road >> ((e + 1) % 6) & 1 == 0);
                assert!(on.count() == 0 || !free, "{tile} {road:06b}");
            }
            // A river over the south of the hex, as one runs that goes round a town.
            let turn = feet.turn("mine", tile, NONE, |[_, y]| [20. - y, f32::MAX]);
            let far = 0.866 * 27.;
            assert!(
                feet.turned(("mine", turn, [0.; 2])).all(|[_, y]| y < far),
                "{tile}"
            );
        }
        let mut feet = feet;
        let covers = feet.covers["mine"].clone();
        // The plain barn can still turn to any side.
        feet.covers.insert("farm".into(), covers);
        let turns: std::collections::BTreeSet<_> = (0..40)
            .map(|t| feet.turn("farm", t, NONE, |_| FREE).to_bits())
            .collect();
        assert_eq!(turns.len(), 6);
    }

    /// A road from the west over a river on that side, and a small town to the east (#4496). Every work fits between them, if it takes
    /// room that the town may want one day.
    #[test]
    fn a_work_keeps_off_a_bridge_though_a_town_next_door_may_grow() {
        use crate::board::{scatter::ROAD, towns::MOST};
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let wide = 3f32.sqrt() * HEX_SIZE;
        let water = |x: f32| x + wide / 2. - 1.8;
        let town = |[x, y]: [f32; 2], reach: f32| (x - wide).hypot(y) - reach;
        let clear = |model: &'static str, tile, reach: f32| {
            let taken = |at: [f32; 2]| [water(at[0]).min(town(at, reach)), town(at, MOST)];
            let placed = feet.place(model, (tile, tile % 3), (0b001000, [0.; 2]), 0, 0, taken);
            let ramp = |[x, y]: [f32; 2]| y.abs() < ROAD && water(x) < RAMP;
            (feet.turned(placed)).all(|at| water(at[0]) > BANKS && !ramp(at))
        };
        let whole = |n: &&str| !n.ends_with("-close") && *n != "camp";
        let works: Vec<_> = WORN.iter().map(|w| w.0).filter(whole).collect();
        for &model in &works {
            assert!((0..40).all(|tile| clear(model, tile, 28.)), "{model}");
        }
        // Room for the town to grow counted as much as the water would send some of them back onto the bridge.
        let back = |&model: &&'static str| !(0..40).all(|tile| clear(model, tile, MOST));
        let sent: Vec<_> = works.iter().copied().filter(back).collect();
        println!("sent back onto the bridge: {sent:?}");
        assert!(!sent.is_empty());
    }

    #[test]
    fn what_has_a_front_shows_it_where_it_can() {
        let mut feet = yard();
        let covers = feet.covers["mine"].clone();
        for model in ["tomb-1", "ruin", "quarry", "deep-mine"] {
            feet.covers.insert(model.into(), covers.clone());
            assert!((0..40).all(|t| feet.turn(model, t, NONE, |_| FREE) == 0.));
            // Roads to the north-west and the north-east push it aside, but not right round while a turn aside is free.
            assert_ne!(feet.turn(model, 0, (0b110000, [0.; 2]), |_| FREE), 0.);
        }
        // With a road to the north-west alone, one turn to the east is enough, and the other way about.
        let aside = |t, road| feet.turn("quarry", t, (road, [0.; 2]), |_| FREE);
        assert!((0..40).all(|t| aside(t, 0b010000) == FRAC_PI_3));
        assert!((0..40).all(|t| aside(t, 0b100000) == 5. * FRAC_PI_3));
    }

    #[test]
    fn the_ground_is_worn_where_a_work_stands_and_nowhere_else() {
        let maps = yard().yards();
        let side = YARD as usize;
        assert_eq!(maps.len(), WORN.len() * side * side);
        let mine = worn("mine", 0.) as usize / 8;
        // A texel to a unit: the yard lies 24 rows north of the middle, and not on the hill behind it.
        let at = |k: usize, x: usize, y: usize| maps[(k * side + y) * side + x][0];
        assert!(at(mine, 36, 12) < 70 && at(mine, 36, 36) == 255);
        assert!(at(mine, 36, 6) > 150);
        // The others have no model in this pack.
        assert_eq!(at(0, 36, 9), 255);
        let turned = |k: u16| worn("mine", k as f32 * FRAC_PI_3) % 8;
        assert!((0..6).all(|k| turned(k) == k + 1));
        assert_eq!(
            [worn("tomb", 0.), worn("ruin", 1.), worn("aquaculture", 0.)],
            [0; 3]
        );
    }

    #[test]
    fn a_place_knows_how_far_off_the_work_is() {
        let feet = yard();
        assert!(feet.distance(("mine", 0., [0.; 2]), [0., -27.]) <= 0.);
        assert!(feet.distance(("mine", 0., [0.; 2]), [0., 0.]) > 24.);
        // Half a turn takes the yard to the south.
        assert!(feet.distance(("mine", 3. * FRAC_PI_3, [0.; 2]), [0., 27.]) <= 0.);
        assert_eq!(feet.distance(("camp", 0., [0.; 2]), [0., 0.]), f32::MAX);
    }
    #[test]
    fn the_pack_has_every_work_inside_its_hex_with_room_for_a_unit() {
        use {ImprovementKind::*, SiteKind::*};
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let kinds = [
            Farm,
            Pasture,
            Quarry,
            Mine,
            LumberMill,
            Aquaculture,
            OilWell,
            SaltpetreWorks,
            QuartzMine,
            FishingBoats,
        ];
        let works = kinds
            .into_iter()
            .flat_map(|k| [model(k, false, 0), model(k, true, 1)])
            .chain([model(Farm, true, 0)]);
        let sites = [Camp, Ruin, TombStage1, TombStage2, TombStage3, Tomb]
            .into_iter()
            .filter_map(site);
        for name in works
            .flat_map(|w| [Some(w), close(w)])
            .flatten()
            .chain([
                "fish-jetty",
                "fish-floats",
                "fishing-single",
                "fishing-pair",
                "fish-inlet",
            ])
            .chain(sites)
        {
            assert!(pack.models[name].radius < HEX_SIZE, "{name}");
            assert!(feet.distance((name, 0., [0.; 2]), [0., 0.]) > 10., "{name}");
        }
    }

    /// Every land work of the pack, at its one size, beside every road that can cross its hex and with a river along one to
    /// three of its sides.
    #[test]
    fn a_work_keeps_its_size_and_stays_off_roads_and_out_of_rivers() {
        use ImprovementKind::*;
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let kinds = [
            Farm,
            Pasture,
            Quarry,
            Mine,
            LumberMill,
            OilWell,
            SaltpetreWorks,
            QuartzMine,
        ];
        let works: std::collections::BTreeSet<_> = kinds
            .into_iter()
            .flat_map(|k| [model(k, false, 0), model(k, true, 1)])
            .chain([model(Farm, true, 0)])
            .collect();
        assert_eq!(works.len(), 16);
        // The water along so many of the hex's sides, from the first on.
        let river = |sides: usize, [x, y]: [f32; 2]| {
            let side = |k: usize| {
                let (sin, cos) = (k as f32 * FRAC_PI_3).sin_cos();
                0.866 * HEX_SIZE - x * cos - y * sin - 3.
            };
            (0..sides).map(side).fold(f32::MAX, f32::min)
        };
        let half = 0.5 * feet.step;
        for name in works {
            let (mut cases, mut narrow, mut tight) = ([0; 2], [0; 2], 0);
            for (road, tile, sides) in (0..64u8).flat_map(|road| {
                (0..12).flat_map(move |tile| (0..4usize).map(move |sides| (road, tile, sides)))
            }) {
                if sides > 0 && road.count_ones() > 3 {
                    continue;
                }
                let way = (
                    road,
                    super::super::scatter::strays(tile, road, tile % 3 == 0),
                );
                let wet = |at| river(sides, at);
                let placed = feet.place(name, (tile, tile % 3), way, 0, (1 << sides) - 1, |at| {
                    [wet(at), f32::MAX]
                });
                let built = placed.0;
                let well = name == "irrigated-farm" && sides > 0 && built == "well-farm";
                assert!(built == name || Some(built) == close(name) || well);
                let case = usize::from(sides > 0);
                cases[case] += 1;
                narrow[case] += usize::from(Some(built) == close(name));
                let least = |room: &dyn Fn([f32; 2]) -> f32| {
                    (feet.turned(placed)).map(room).fold(f32::MAX, f32::min)
                };
                let verge = least(&|at| from_road(at, road, way.1) - 4. - half);
                let bank = least(&|at| wet(at) - BANKS - half);
                let told = format!("{built} {road:06b} {sides} {tile}: verge {verge}, bank {bank}");
                assert!(bank >= 0., "{told}");
                // Where water takes half the hex and roads the rest, a corner may reach the verge.
                assert!(verge >= if sides < 2 { 0. } else { -4. }, "{told}");
                tight += usize::from(verge < 0.);
                // A road that ends here or runs straight through leaves room for all of it.
                let straight =
                    road.count_ones() < 2 || matches!(road, 0b001001 | 0b010010 | 0b100100);
                assert!(sides > 0 || !straight || built == name, "{told}");
            }
            println!("{name}: close in {narrow:?} of {cases:?}, {tight} touch a verge");
        }
    }

    #[test]
    fn a_unit_never_moves_the_wheel_well_or_barn() {
        for name in [
            "farm",
            "irrigated-farm",
            "irrigated-farm-close",
            "well-farm",
        ] {
            assert_eq!(beside_wide_unit(name), name);
        }
    }

    #[test]
    fn neighbouring_boats_differ_even_along_a_straight_coast() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        for shore in [20., 22., 27.] {
            let mut last = None;
            for tile in 0..12 {
                let name = boats(tile, 12);
                let colour = colour(tile, 12);
                let placed = feet.place(name, (tile as usize, colour), NONE, 0, 0, |[_, y]| {
                    [shore + y + 0.7, shore + y - 5.8]
                });
                assert_ne!(last, Some(placed.0));
                assert!(feet.turned(placed).all(|[_, y]| y + shore > 2.5));
                last = Some(placed.0);
            }
        }
    }

    /// The buildings of a close layout are those of the whole one, as high as ever.
    #[test]
    fn a_close_work_is_built_as_large_as_a_whole_one() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        for (name, _) in WORN {
            let Some(small) = close(name) else { continue };
            let [whole, small] = [name, small].map(|n| pack.models[n].high);
            assert!(
                (0.8..1.2).contains(&(small / whole)),
                "{name}: {whole} {small}"
            );
        }
    }

    #[test]
    fn a_works_parts_come_round_without_a_jump() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let round = pack.round.unwrap();
        assert_eq!(moved(round, 7, 0.), [0; 4]);
        let at = |tile, n: i32| {
            let [_, part, row, next] = moved(round, tile, 0.01 + 0.05 * n as f32);
            assert_eq!(next, row + 1);
            f32::from(row) + f32::from(part) / 255.
        };
        let steps = f32::from(round.1);
        let far = (0..1000).map(|n| (at(7, n + 1) - at(7, n)).rem_euclid(steps));
        assert!(far.fold(0., f32::max) < 0.3);
        assert!((at(7, 0) - at(8, 0)).abs() > 0.5, "each in its own time");
        // The last row is the first, where everything stands as it was built.
        let bend = pack.bend.unwrap();
        let wide = bend.bones as usize * 12;
        assert_eq!(bend.poses.len(), wide * (round.1 as usize + 1));
        let still = |row: &[f32]| {
            row.iter().enumerate().all(|(k, v)| {
                let own = if k % 12 % 5 == 0 { 1. } else { 0. };
                (v - own).abs() < 1e-4
            })
        };
        assert!(still(&bend.poses[..wide]) && still(&bend.poses[bend.poses.len() - wide..]));
    }

    #[test]
    fn a_herd_looks_up_and_never_into_the_ground() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let bend = pack.bend.as_ref().unwrap();
        // How high a corner is in each pose.
        let highs = |c: &Corner| -> Vec<f32> {
            let ([x, y, z], part) = (c.position, c.extra[3] as usize % 128);
            (bend.poses.chunks(bend.bones as usize * 12))
                .map(|row| &row[part * 12 + 8..][..4])
                .map(|m| m[0] * x + m[1] * y + m[2] * z + m[3])
                .collect()
        };
        for name in ["cow-pale", "cow-pied"] {
            for level in &pack.models[name].levels {
                let corners =
                    &pack.corners[level.corners.start as usize..level.corners.end as usize];
                let mut most = BTreeMap::new();
                for c in corners.iter().filter(|c| c.extra[3] > 128) {
                    let highs = highs(c);
                    let low = highs.iter().copied().fold(f32::MAX, f32::min);
                    // It nods a little as it crops the grass.
                    assert!(
                        low > 0.12 && low > highs[0] - 0.15,
                        "{name} {low} {}",
                        highs[0]
                    );
                    let up = most.entry(c.extra[3]).or_insert(0f32);
                    *up = highs.iter().fold(*up, |up, z| up.max(z - highs[0]));
                }
                // Three parts to a neck. The last is the head.
                let heads: Vec<_> = most.values().skip(2).step_by(3).collect();
                assert_eq!(heads.len(), 1);
                assert!(heads.iter().all(|&&up| up > 0.6), "{name} {heads:?}");
            }
        }
    }

    #[test]
    fn only_a_pastures_herd_goes_when_it_is_pillaged() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        for (name, model) in &pack.models {
            let herd = name.starts_with("cow-");
            for (far, level) in model.levels.iter().enumerate() {
                let corners =
                    &pack.corners[level.corners.start as usize..level.corners.end as usize];
                if herd {
                    let marked = corners.iter().filter(|c| c.extra[3] >= 128).count();
                    assert!(marked <= [480, 240][far], "{name}");
                }
                let sides = &pack.indices[level.indices.start as usize..level.indices.end as usize];
                let mark = |&i: &u16| corners[i as usize].extra[3];
                assert_eq!(corners.iter().any(|c| c.extra[3] >= 128), herd, "{name}");
                // A side goes whole or stays whole.
                let gone = |i| mark(i) >= 128;
                assert!(
                    sides
                        .chunks(3)
                        .all(|s| s.iter().all(|i| gone(i) == gone(&s[0])))
                );
                let moves = corners.iter().any(|c| c.extra[3] % 128 > 0);
                assert_eq!(moves, busy(name), "{name}");
            }
        }
    }

    /// A mine or quarry prefers a small outward shift or a compact viewer-facing layout over turning away from the viewer,
    /// clears roads, borders and horsemen, and stays steady as a neighbouring town grows (#4739).
    #[test]
    fn mines_and_quarries_face_viewer_where_a_small_shift_allows_it() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let half = 0.5 * feet.step;
        for model in ["mine", "deep-mine", "quarry", "deep-quarry"] {
            // Straight roads across a hill (SE-NW and SW-NE) must never flip a mine/quarry away from the viewer
            // when there is no border blocking the small outward shift.
            for road in [0b001001u8, 0b010010, 0b100100] {
                for tile in 0..20 {
                    let st = super::super::scatter::strays(tile, road, true);
                    let placed = feet.place(model, (tile, tile % 3), (road, st), 0, 0, |_| FREE);
                    assert_eq!(placed.0, model, "{model} {road:06b} {tile}: {placed:?}");
                    assert!(
                        shows_front(placed.1),
                        "{model} {road:06b} {tile} turned away: {placed:?}"
                    );
                    assert!(
                        feet.turned(placed).all(|at| from_road(at, road, st)
                            >= super::super::scatter::ROAD + half
                            && inside_hex(at) > 1.),
                        "{model} {road:06b} {tile} overlapped road or hex edge"
                    );
                }
            }
            // Also verify no clear full-size mine/quarry shrinks to `-close` just because it faces away.
            let mut shifted_count = 0;
            let mut back_count = 0;
            let mut away_count = 0;
            let mut close_count = 0;
            for road in 1..64u8 {
                for tile in 0..20 {
                    let st = super::super::scatter::strays(tile, road, true);
                    let colour = tile % 3;
                    let placed = feet.place(model, (tile, colour), (road, st), 0, 0, |_| FREE);
                    let step = ((placed.1 / FRAC_PI_3).round() as i32).rem_euclid(6);
                    if placed.2 != [0.; 2] {
                        shifted_count += 1;
                    }
                    if placed.0 != model {
                        close_count += 1;
                    }
                    if step == 3 {
                        back_count += 1;
                    }
                    if !shows_front(placed.1) {
                        away_count += 1;
                    }
                    assert!(
                        feet.turned(placed)
                            .all(|at| from_road(at, road, st) >= super::super::scatter::ROAD + half),
                        "{model} {road:06b} {tile}: overlapped road"
                    );
                    // Check borders on shifted tiles too.
                    if tile < 4 {
                        for border in [0b110000u8, 0b010001, 0b101000, 0b111111] {
                            let p =
                                feet.place(model, (tile, colour), (road, st), border, 0, |_| FREE);
                            if p.2 != [0.; 2] {
                                let mesh = &pack.models[p.0].levels[0].corners;
                                let mesh_corners =
                                    &pack.corners[mesh.start as usize..mesh.end as usize];
                                let flip = mirrored(p.0, tile as u32, colour, p.1);
                                let (sin, cos) = p.1.sin_cos();
                                let [a, b] = moved_by(p);
                                for c in mesh_corners.iter().filter(|c| c.position[2] > 0.15) {
                                    let [x, y, _] = c.position;
                                    let x = if flip { -x } else { x };
                                    let at = [cos * x - sin * y + a, sin * x + cos * y + b];
                                    assert!(
                                        from_border(at, border) > -0.1,
                                        "{model} {road:06b} {border:06b}: border hit"
                                    );
                                    assert!(
                                        at[0].hypot(at[1]) > 15.7,
                                        "{model} {road:06b}: horseman hit"
                                    );
                                }
                            }
                        }
                    }
                }
            }
            println!(
                "{model}: shifted={shifted_count}, close={close_count}/1260, back={back_count}/1260, away={away_count}/1260"
            );
            assert!(shifted_count > 0, "{model} never shifted");
            assert!(
                away_count < 320,
                "{model}: too many away-facing ({away_count})"
            );
        }
    }

    /// Works never oscillate back and forth in place, layout or turn as a neighbouring town grows (#4739).
    #[test]
    fn a_mine_does_not_jump_back_and_forth_as_a_town_grows() {
        use crate::board::towns::MOST;
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let feet = Feet::read(&pack).unwrap();
        let wide = 3f32.sqrt() * HEX_SIZE;
        let town = |e: usize, [x, y]: [f32; 2], reach: f32| {
            let (sin, cos) = (e as f32 * FRAC_PI_3).sin_cos();
            (x - wide * cos).hypot(y - wide * sin) - reach
        };
        for model in ["mine", "deep-mine", "quarry", "deep-quarry"] {
            for edge in 0..6 {
                for road in [0u8, 0b001001, 0b010010, 0b100100, 0b111001] {
                    for tile in 0..6 {
                        let st = super::super::scatter::strays(tile, road, true);
                        let mut seen = Vec::new();
                        for reach in [24., 28., 32., 36., MOST] {
                            let p = feet.place(model, (tile, tile % 3), (road, st), 0, 0, |at| {
                                [town(edge, at, reach), town(edge, at, MOST)]
                            });
                            if seen.last() != Some(&p) {
                                assert!(
                                    !seen.contains(&p),
                                    "{model} edge={edge} road={road:06b} tile={tile} oscillated: {seen:?} -> {p:?}"
                                );
                                seen.push(p);
                            }
                        }
                    }
                }
            }
        }
    }

    /// A compact plain mine keeps a visible timber windlass above its rock and an upgraded compact saltpetre works stays distinct (#4739).
    #[test]
    fn compact_mine_and_upgraded_saltpetre_keep_visible_cues() {
        let pack = Pack::read(&crate::board::pack::files("works")).unwrap();
        let mine_close = &pack.models["mine-close"];
        let deep_mine_close = &pack.models["deep-mine-close"];
        assert!(
            mine_close.high >= 8.2 && mine_close.high < deep_mine_close.high - 4.,
            "mine-close high {} should rise above its rock while staying distinct from deep-mine-close {}",
            mine_close.high,
            deep_mine_close.high
        );
        let plain_salt = &pack.models["saltpetre-works-close"];
        let deep_salt = &pack.models["deep-saltpetre-works-close"];
        assert!(
            deep_salt.high > plain_salt.high + 0.5,
            "deep-saltpetre-works-close high {} should clearly exceed saltpetre-works-close {}",
            deep_salt.high,
            plain_salt.high
        );
        assert!(
            deep_salt.levels[0].indices.len() > plain_salt.levels[0].indices.len(),
            "deep-saltpetre-works-close should include distinct upgrade geometry"
        );
    }
}
