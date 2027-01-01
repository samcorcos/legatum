//! Where the tabletop's trees stand. The woods are the 2D map's own ([`forest`]): the same trees on the same spots for
//! the same land, so both maps show one country. Here each gets a solid model, and keeps clear of roads, rivers and
//! works. Whoever draws them asks [`Tree::room`] to open the wood round a unit.
use super::relief::swell;
use crate::{
    forest,
    geom::{HEX_SIZE, HEX_W},
    noise::{center_x, center_y, neighbor_index, rnd},
    terrain::features::{banner_shift, ground_feature, mill_tree},
};
use legatum_core::types::Terrain;

/// What a tree has in the place of fires: `TREE` in models.wgsl.
pub const TREE: u16 = 6;
/// The same for a bush, a tuft or anything else small that belongs to the ground: it goes into the fog of war as trees do.
pub const PROP: u16 = 16;
/// The trees of the pack `trees`. The shrubs, dry grass and stones in it are `growth`'s.
pub const MODELS: [&str; 14] = [
    "oakA", "oakB", "oakC", "oakD", "firA", "firB", "poplar", "pine", "olive", "spruce", "lime",
    "young", "snag", "palm",
];
/// Their height and the reach of their crowns in map units, as the pack's own list has them.
pub const HIGH: [f32; MODELS.len()] = [
    11.6, 9.66, 12.06, 10.24, 15.12, 14.04, 15.83, 12.05, 7.22, 17.64, 14.75, 6.36, 8.61, 19.13,
];
pub const REACH: [f32; MODELS.len()] = [
    8., 8.7, 5.9, 10., 4.2, 4.8, 3.1, 5.33, 4.52, 3.6, 6.23, 1.62, 2.44, 6.46,
];
const OAKS: [u8; 4] = [0, 1, 2, 3];
const FIR: u8 = 4;
const BLUE_FIR: u8 = 5;
const POPLAR: u8 = 6;
const PINE: u8 = 7;
const OLIVE: u8 = 8;
const SPRUCE: u8 = 9;
const LIME: u8 = 10;
const YOUNG: u8 = 11;
const SNAG: u8 = 12;
const PALM: u8 = 13;

/// Refuse a pack whose trees have another size than the placing rules count on.
pub fn check(pack: &super::pack::Pack) -> Result<(), String> {
    for (i, name) in MODELS.iter().enumerate() {
        let m = pack.models.get(*name).ok_or_else(|| format!("No {name}"))?;
        if (m.high - HIGH[i]).abs() > 0.1 || (m.radius - REACH[i]).abs() > 0.1 {
            return Err(format!(
                "{name} is {} high and reaches {}",
                m.high, m.radius
            ));
        }
    }
    Ok(())
}

/// What one seat knows of its land. Nothing is asked about a tile whose terrain is unknown.
pub struct Land<'a> {
    pub size: [i32; 2],
    pub terrain: &'a dyn Fn(usize) -> Option<Terrain>,
    pub town: &'a dyn Fn(usize) -> bool,
    /// How far a place, counted from the tile's middle, lies from what no tree may hide on that tile.
    pub shown: &'a dyn Fn(usize, [f32; 2]) -> f32,
    /// The edges a tile's road leaves by, from the east clockwise, a bit for each.
    pub road: &'a dyn Fn(usize) -> u8,
    /// How far that road strays from the middle ([`strays`]).
    pub strays: &'a dyn Fn(usize) -> [f32; 2],
    /// The sides along which the marks page paints a line for the tile's owner, from the east clockwise, a bit for each.
    pub border: &'a dyn Fn(usize) -> u8,
    /// How far a place, counted from the tile's middle, lies from the tile's own work ([`super::works::Feet`]).
    pub works: &'a dyn Fn(usize, [f32; 2]) -> f32,
    pub mill: &'a dyn Fn(usize) -> bool,
    /// How far a place lies from the nearest river, less than 0 in the water.
    pub water: &'a dyn Fn([f32; 2]) -> f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub tile: u32,
    /// Into [`MODELS`].
    pub model: u8,
    pub at: [f32; 2],
    pub scale: f32,
    pub turn: f32,
    /// Multiplies its paint, 128 for no change.
    pub tint: [u8; 3],
}

/// A unit's place on the board: the middle of its base, the base's radius and the unit's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: [f32; 2],
    pub base: f32,
    pub high: f32,
}

/// How far behind itself a thing one unit high hides the ground in the normal view, 50 degrees above it.
pub(super) const NORMAL: f32 = 0.84;
/// The slope of the lowest view the camera takes, 20 degrees above the ground.
const LOWEST: f32 = 0.364;
/// How far from a hex's side undergrowth takes over from the trees along a border there.
const BESIDE: f32 = 14.;
/// Half the width of a road with its banks (`roaded` in ground.wgsl).
pub(super) const ROAD: f32 = 4.;

fn distance([x, y]: [f32; 2], [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6);
    let t = t.clamp(0., 1.);
    (x - ax - t * dx).hypot(y - ay - t * dy)
}

/// How far aside a tile's road runs in the middle of its hex, so that no way crosses the land like a ruled line. It goes
/// farthest round a hill. In whole steps, so that ground.wgsl can read the same place from a byte ([`strays_byte`]).
pub(super) fn strays(tile: usize, road: u8, hill: bool) -> [f32; 2] {
    let dice = |salt| rnd(tile as i64, 1, salt) as f32;
    let far = if hill { 6.5 } else { 3.5 + 2. * dice(951) };
    let side = |a: usize| road >> a & 1 == 1 && road >> (a + 3) & 1 == 1;
    let turn = match (0..3).find(|&a| side(a)) {
        // Off to one side of a way that runs straight through.
        Some(a) if road.count_ones() == 2 => {
            let left = if dice(950) < 0.5 { 1.5 } else { -1.5 };
            (a as f32 + left) * std::f32::consts::FRAC_PI_3
        }
        _ => dice(950) * std::f32::consts::TAU,
    };
    [turn.cos(), turn.sin()].map(|v| (v * far).round())
}

/// That place as `square_of` in ground.wgsl reads it.
pub(super) fn strays_byte(strays: [f32; 2]) -> u16 {
    let [x, y] = strays.map(|v| (v + 8.) as u16);
    x | y << 4
}

/// How far a road is drawn aside at this distance from the middle of its hex: not at all where it leaves it.
pub(super) fn aside(from_middle: f32) -> f32 {
    1. - super::relief::smooth(6., 30., from_middle)
}

/// How far a place lies from the middle of a tile's own road, both counted from the tile's middle. The road runs as
/// the 2D map draws it, a bend through the edges' middles or a star where three or more meet, but strays on its way.
pub(super) fn from_road(at: [f32; 2], road: u8, strays: [f32; 2]) -> f32 {
    let part = aside(at[0].hypot(at[1]));
    let at = [0, 1].map(|n| at[n] - part * strays[n]);
    let gate = |e: usize| {
        let a = e as f32 * std::f32::consts::FRAC_PI_3;
        [0.5 * HEX_W * a.cos(), 0.5 * HEX_W * a.sin()]
    };
    let gates: Vec<_> = (0..6).filter(|e| road >> e & 1 == 1).map(gate).collect();
    if let [a, b] = gates[..] {
        let on = |k: u8| {
            let t = f32::from(k) / 6.;
            [0, 1].map(|i| (1. - t) * (1. - t) * a[i] + t * t * b[i])
        };
        return (0..6)
            .map(|k| distance(at, on(k), on(k + 1)))
            .fold(f32::MAX, f32::min);
    }
    gates
        .iter()
        .map(|&g| distance(at, [0.; 2], g))
        .fold(f32::MAX, f32::min)
}

/// How far a place lies from the lines along a tile's borders, counted from the tile's middle. They run inside its own
/// sides, two of these wide.
pub(super) fn from_border(at: [f32; 2], sides: u8) -> f32 {
    const LINE: f32 = 2.2;
    let corner = |e: usize| {
        let a = (e as f32 - 0.5) * std::f32::consts::FRAC_PI_3;
        [a.cos(), a.sin()].map(|v| v * (HEX_SIZE - LINE / 0.866))
    };
    (0..6)
        .filter(|e| sides >> e & 1 == 1)
        .map(|e| distance(at, corner(e), corner(e + 1)) - LINE)
        .fold(f32::MAX, f32::min)
}

/// The model, extra scale and tint that stand for one of the 2D map's painted trees. Each kind of wood has several, of
/// different build, so that it is no orchard.
fn look(group: usize, sprite: usize) -> (u8, f32, [f32; 3]) {
    let plain = [1.; 3];
    match (group, sprite) {
        // Blue firs and spruces in the cold, green ones and pines elsewhere.
        (0, 0 | 5 | 9) => (BLUE_FIR, 1., plain),
        (0, 2 | 7 | 11) => (SPRUCE, 0.85, plain),
        (0, 1 | 4) => (PINE, 1.1, plain),
        (0, _) => (FIR, 1., plain),
        (1, 4 | 9) => (LIME, 0.95, plain),
        (1, 6) => (POPLAR, 0.95, plain),
        (1, k) => (OAKS[k % 4], 1., plain),
        // Dry country: low round crowns, olive and grey.
        (2, k) => match k % 4 {
            0 => (OAKS[2], 0.8, [1.06, 0.98, 0.82]),
            1 => (OAKS[3], 0.8, [1.06, 0.98, 0.82]),
            2 => (OLIVE, 1.1, plain),
            _ => (PINE, 0.85, [1.05, 1., 0.9]),
        },
        (_, k) if k % 2 == 0 => (SNAG, 1., plain),
        _ => (OLIVE, 0.9, [1.1, 0.95, 0.85]),
    }
}

/// Ordinary trees keep the original fir's clearance. Tall accents have a separate limit
/// so their tops can stand out while still fitting beside towns and borders.
fn fitted(model: u8, size: f32) -> f32 {
    let hides = |m: usize| NORMAL * HIGH[m] + 0.35 * REACH[m];
    size.min(hides(usize::from(FIR)) / hides(usize::from(model)))
}

/// How the leaves of a whole stand differ from the next one's: warmer here, cooler there, over a hex or two.
fn drift([x, y]: [f32; 2]) -> [f32; 3] {
    let warm = swell(x / 74., y / 74., 981) + 0.5 * swell(x / 29., y / 29., 982);
    let light = swell(x / 53., y / 53., 983);
    [
        1. + 0.24 * warm + 0.10 * light,
        1. + 0.04 * warm + 0.12 * light,
        1. - 0.22 * warm + 0.06 * light,
    ]
}

/// Lone trees and small groups on open land, on a grid of the whole map's: where each stands, its model and its size. There are
/// too few on any hex to be taken for a wood, and none where a piece stands.
fn lone(tile: usize, w: i32, terrain: Terrain) -> Vec<([f32; 2], u8, f32)> {
    // How much of the land has them, and which kinds.
    let (share, kinds): (f32, [u8; 4]) = match terrain {
        Terrain::Grassland => (0.34, [LIME, OAKS[0], POPLAR, YOUNG]),
        Terrain::Plains => (0.26, [OLIVE, PINE, OAKS[2], YOUNG]),
        Terrain::Hills => (0.30, [PINE, OAKS[1], YOUNG, YOUNG]),
        Terrain::Tundra => (0.20, [SPRUCE, BLUE_FIR, SNAG, SPRUCE]),
        _ => return vec![],
    };
    let [cx, cy] = [center_x(tile, w) as f32, center_y(tile, w) as f32];
    const STEP: f32 = 7.5;
    let cell = |v: f32| (v / STEP).floor() as i64;
    let mut out = Vec::new();
    for j in cell(cy - HEX_SIZE)..=cell(cy + HEX_SIZE) {
        for i in cell(cx - 0.5 * HEX_W)..=cell(cx + 0.5 * HEX_W) {
            let luck = |salt| rnd(i, j, salt) as f32;
            let at = [
                (i as f32 + 0.1 + 0.8 * luck(971)) * STEP,
                (j as f32 + 0.1 + 0.8 * luck(972)) * STEP,
            ];
            let own = [at[0] - cx, at[1] - cy];
            let side = own[0]
                .abs()
                .max(0.5 * own[0].abs() + 0.866_025_4 * own[1].abs());
            if side > 0.5 * HEX_W || own[0].hypot(own[1]) < 17. {
                continue;
            }
            // They stand together here and there, with bare land between.
            let group =
                swell(at[0] / 23., at[1] / 23., 973) + 0.6 * swell(at[0] / 97., at[1] / 97., 974);
            let near = super::relief::smooth(0.52 - share, 0.80 - share, group);
            if luck(975) > 0.55 * near + 0.006 {
                continue;
            }
            // One kind leads in each group.
            let lead = (swell(at[0] / 41., at[1] / 41., 976) + 0.5) * 4.;
            let kind = if luck(977) < 0.65 {
                lead
            } else {
                4. * luck(978)
            };
            let model = kinds[(kind as usize).min(3)];
            out.push((at, model, 0.55 + 0.5 * luck(979)));
        }
    }
    out
}

/// The trees standing on these tiles, the same every time for the same land.
pub fn trees(tiles: &[usize], land: &Land) -> Vec<Tree> {
    let [w, h] = land.size;
    let middle = |i: usize| [center_x(i, w) as f32, center_y(i, w) as f32];
    // A tree where there is room for one, and as large as it may be.
    let plant = |tile: usize, at: [f32; 2], (model, size, tint): (u8, f32, [f32; 3]), low: bool| {
        let crown = REACH[model as usize] * size;
        let [x, y] = middle(tile);
        let own = [at[0] - x, at[1] - y];
        // Allow the outer crown over water and works, but keep its full radius off roads.
        let clear = 0.6 * crown;
        if (land.works)(tile, own) < clear {
            return None;
        }
        let near = (0..6).filter_map(|e| neighbor_index(tile, e, w, h));
        let known = near.filter(|&j| (land.terrain)(j).is_some());
        for j in std::iter::once(tile).chain(known) {
            let [x, y] = middle(j);
            if from_road([at[0] - x, at[1] - y], (land.road)(j), (land.strays)(j)) < ROAD + crown {
                return None;
            }
        }
        if (land.water)(at) < clear {
            return None;
        }
        let key = [at[0] * 4., at[1] * 4.].map(|v| v.round() as i64);
        let luck = |salt| rnd(key[0], key[1], salt) as f32;
        // Beside a town or a border the wood opens: what would hide the ring or the line stays low, and nearer still a tree
        // goes. Some go sooner, so that it looks like a clearing. Undergrowth comes right up to them.
        let hides = NORMAL * HIGH[model as usize] * size + 0.35 * crown;
        let near = (0..6).filter_map(|e| neighbor_index(tile, e, w, h));
        let known = near.filter(|&j| (land.terrain)(j).is_some());
        let open = std::iter::once(tile).chain(known).map(|j| {
            let [x, y] = middle(j);
            let own = [at[0] - x, at[1] - y];
            (land.shown)(j, own).min(from_border(own, (land.border)(j)))
        });
        let share = open.fold(f32::MAX, f32::min) / hides;
        let least = if low { 0.4 } else { 0.5 + 0.35 * luck(923) };
        if share < least {
            return None;
        }
        let shade = 0.88 + 0.24 * luck(921);
        let stand = drift(at);
        let tint: [f32; 3] = std::array::from_fn(|k| tint[k] * stand[k]);
        Some(Tree {
            tile: tile as u32,
            model,
            at,
            scale: size * share.min(1.),
            turn: luck(922) * std::f32::consts::TAU,
            tint: tint.map(|c| (128. * c * shade).round() as u8),
        })
    };
    let mut out = Vec::new();
    for t in forest::trees_on(tiles.iter().copied(), w, h, land.terrain, land.town) {
        let shift = |i| banner_shift(i, w, h, land.town);
        // Half the trees round a sawmill are felled.
        if (land.mill)(t.tile) && mill_tree(&t, w, shift(t.tile)).0 < 2 {
            continue;
        }
        let (mut model, mut size, tint) = look(t.group, t.sprite);
        // Undergrowth is broad: a tall narrow kind would leave gaps.
        let bush = if model == POPLAR { OAKS[1] } else { model };
        let grown = size;
        let at = [t.x as f32, t.y as f32];
        let luck = |salt| rnd((at[0] * 4.) as i64, (at[1] * 4.) as i64, salt) as f32;
        let deep = depth(t.tile, at, land);
        if opens(at, deep, luck(927)) {
            continue;
        }
        // Tall groups stand over low ones, and the edge is lower than either.
        let tall = swell(at[0] / 33., at[1] / 33., 928);
        size *= (1. + 0.5 * tall) * (0.78 + 0.22 * super::relief::smooth(0., 14., deep));
        // A wood ends in young trees and low ones, and has a few old ones over the rest.
        let rim = (land.terrain)(t.tile) != Some(Terrain::Forest);
        if luck(925) < if rim { 0.45 } else { 0.07 } {
            (model, size) = (YOUNG, 1.25);
        } else if luck(926) < 0.12 {
            size *= if rim { 0.7 } else { 1.2 };
        }
        let latitude = ((t.tile as i32 / w) as f32 / (h - 1).max(1) as f32 - 0.5).abs();
        // Keep tall accents within the usual clearing around a town.
        let accent = |model: u8, size: f32| {
            let near_town = (land.town)(t.tile)
                || (0..6)
                    .filter_map(|e| neighbor_index(t.tile, e, w, h))
                    .any(|i| (land.terrain)(i).is_some() && (land.town)(i));
            let m = model as usize;
            let reach = if near_town { 16.9 } else { 19.5 };
            (
                model,
                size.min(reach / (NORMAL * HIGH[m] + 0.35 * REACH[m])),
                tint,
            )
        };
        let kind = if t.cold && t.group == 0 {
            // Keep the taller firs in stands. An occasional pine in a leafy wood stays small.
            let [x, y] = at;
            let patch = rnd(
                ((x + 0.32 * y) / 21.).floor() as i64,
                ((y - 0.32 * x) / 21.).floor() as i64,
                945,
            );
            let fir = if patch < 0.22 {
                BLUE_FIR
            } else if patch < 0.35 {
                SPRUCE
            } else {
                FIR
            };
            let size = if deep < 6. + 4. * luck(927) {
                0.91
            } else if luck(926) > 0.62 {
                1.0
            } else {
                1.45
            };
            accent(fir, size * (0.92 + 0.16 * luck(928)))
        } else if !rim
            && !t.cold
            && t.group == 1
            && latitude < 0.105
            && luck(925) < if deep < 9. { 0.04 } else { 0.16 }
        {
            accent(PALM, 1.19)
        } else {
            (model, fitted(model, size) * t.scale as f32, tint)
        };
        out.extend(plant(t.tile, at, kind, false));
        // Where a border runs through the wood, bushes of the same kind fill the ground up to its line.
        for at in around(t.tile, at, land) {
            let size =
                grown * (0.2 + 0.16 * rnd((at[0] * 4.) as i64, (at[1] * 4.) as i64, 924) as f32);
            out.extend(plant(t.tile, at, (bush, size, tint), true));
        }
    }
    for &i in tiles {
        let Some(t) = (land.terrain)(i).filter(|_| !(land.town)(i)) else {
            continue;
        };
        let (c, r) = (i as i64 % i64::from(w), i as i64 / i64::from(w));
        if let Some((x, y, _, false)) = ground_feature(t, c, r) {
            let k = crate::terrain::style::K;
            let [cx, cy] = middle(i);
            let at = [cx + (x * k) as f32, cy + (y * k) as f32];
            let (model, size, tint) = look(1, (c + 3 * r) as usize % 4);
            out.extend(plant(i, at, (model, 1.15 * size, tint), false));
        }
        for (at, model, size) in lone(i, w, t) {
            out.extend(plant(i, at, (model, fitted(model, size), [1.; 3]), false));
        }
    }
    out
}

/// How far a tree of a wood stands from open land that the seat knows. Water and unknown land are no edge.
fn depth(tile: usize, [x, y]: [f32; 2], land: &Land) -> f32 {
    let [w, h] = land.size;
    let own = [x - center_x(tile, w) as f32, y - center_y(tile, w) as f32];
    let open = |&e: &usize| {
        let near = neighbor_index(tile, e, w, h).and_then(land.terrain);
        !matches!(
            near,
            None | Some(Terrain::Forest | Terrain::Coast | Terrain::Ocean)
        )
    };
    if (land.terrain)(tile) != Some(Terrain::Forest) {
        return 0.;
    }
    (0..6)
        .filter(open)
        .map(|e| super::growth::inside(own, e))
        .fold(99., f32::min)
        .max(0.)
}

/// Whether the wood is open here: a small clearing here and there, and a thin edge. Its hex is still full of trees.
fn opens([x, y]: [f32; 2], deep: f32, luck: f32) -> bool {
    let glade = swell(x / 21., y / 21., 929) + 0.35 * swell(x / 8., y / 8., 930);
    glade > 0.30 || luck < 0.4 * (1. - super::relief::smooth(2., 13., deep))
}

/// Where the undergrowth about one of the 2D map's trees stands: only on its own hex, and only along a border with the
/// wood on both sides of it. Glades have no trees, and so no undergrowth.
fn around(tile: usize, [x, y]: [f32; 2], land: &Land) -> Vec<[f32; 2]> {
    let [w, h] = land.size;
    let [mx, my] = [center_x(tile, w) as f32, center_y(tile, w) as f32];
    let wood = |i: usize| (land.terrain)(i) == Some(Terrain::Forest) && !(land.town)(i);
    if !wood(tile) {
        return vec![];
    }
    let own = (land.border)(tile);
    let line = |e: &usize| {
        let next = neighbor_index(tile, *e, w, h).filter(|&n| wood(n));
        next.is_some_and(|n| (own >> e | (land.border)(n) >> ((e + 3) % 6)) & 1 == 1)
    };
    let lines: Vec<usize> = (0..6).filter(line).collect();
    let inside = |at: [f32; 2], e: usize| {
        let (sin, cos) = (e as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        0.5 * HEX_W - (at[0] - mx) * cos - (at[1] - my) * sin
    };
    if !lines.iter().any(|&e| inside([x, y], e) < BESIDE + 5.) {
        return vec![];
    }
    let key = [x * 4., y * 4.].map(|v| v.round() as i64);
    let luck = |salt| rnd(key[0], key[1], salt) as f32 - 0.5;
    let spot = |k: i64| [x + 10. * luck(930 + 2 * k), y + 10. * luck(931 + 2 * k)];
    let here = |at: &[f32; 2]| {
        (0..6).all(|e| inside(*at, e) >= 0.) && lines.iter().any(|&e| inside(*at, e) < BESIDE)
    };
    (0..12).map(spot).filter(here).collect()
}

impl Tree {
    /// The share of its height this tree keeps beside these units, 0 for none of it. From the lowest view and from
    /// any side it then hides at most the lower quarter of one, and its crown never reaches over a base. Follows a
    /// moving unit without a jump.
    pub fn room(&self, stands: &[Stand]) -> f32 {
        self.room_near(stands, f32::INFINITY)
    }

    /// Like [`Self::room`], considering only stands strictly within `reach` of this tree without allocating.
    pub fn room_near(&self, stands: &[Stand], reach: f32) -> f32 {
        if stands.is_empty() {
            return 1.;
        }
        let high = HIGH[self.model as usize] * self.scale;
        // A narrow tree makes room over as many steps of a walking unit as a broad one, or it would pop.
        let crown = (REACH[self.model as usize] * self.scale).max(4.);
        let mut share = 1.0_f32;
        for s in stands {
            let (dx, dy) = (self.at[0] - s.at[0], self.at[1] - s.at[1]);
            if dx.abs() >= reach || dy.abs() >= reach {
                continue;
            }
            let d = dx.hypot(dy);
            if d >= reach {
                continue;
            }
            let low = (0.25 * s.high + LOWEST * d) / high;
            let gap = d - s.base;
            let hides = crown.max(NORMAL * high + 0.35 * crown);
            let keep = if s.base >= 15. {
                // Leave low trees beside wide bases. Allow for half the extra
                // distance a treetop projects beyond the crown in the usual view.
                low.min(gap / (0.5 * (crown + hides)))
            } else {
                // Keep even the projected treetop off a foot unit's ring.
                let beside = gap / hides;
                (low.min(beside) - 0.5) * 2.
            };
            if keep < 1. {
                share = share.min(keep.max(0.));
                if share == 0. {
                    return 0.;
                }
            }
        }
        share
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Terrain::*;

    const SIZE: [i32; 2] = [14, 11];
    const HERE: usize = 5 * 14 + 6;

    fn none(_: usize) -> bool {
        false
    }
    fn bare<'a>(terrain: &'a dyn Fn(usize) -> Option<Terrain>) -> Land<'a> {
        Land {
            size: SIZE,
            terrain,
            town: &none,
            shown: &|_, _| f32::MAX,
            road: &|_| 0,
            strays: &|_| [0.; 2],
            border: &|_| 0,
            works: &|_, _| f32::MAX,
            mill: &none,
            water: &|_| f32::MAX,
        }
    }
    fn wood(_: usize) -> Option<Terrain> {
        Some(Forest)
    }
    fn middle(i: usize) -> [f32; 2] {
        [center_x(i, SIZE[0]) as f32, center_y(i, SIZE[0]) as f32]
    }
    fn all() -> Vec<usize> {
        (0..154).collect()
    }

    #[test]
    fn a_wood_keeps_the_2d_maps_own_trees() {
        let own = trees(&all(), &bare(&wood));
        let map = forest::trees_on(0..154, SIZE[0], SIZE[1], &wood, &none);
        // Every tree is one of the 2D map's, and few are left out, for clearings.
        assert!(
            own.len() * 10 > map.len() * 8,
            "{} of {}",
            own.len(),
            map.len()
        );
        let mut left = map.iter();
        for a in &own {
            let same =
                |b: &&forest::Tree| (b.tile, [b.x as f32, b.y as f32]) == (a.tile as usize, a.at);
            assert!(left.any(|b| same(&b)), "{a:?} is no tree of the 2D map");
        }
        assert_eq!(own, trees(&all(), &bare(&wood)));
        // Tile by tile gives the same trees as the whole map at once.
        let one: Vec<_> = own
            .iter()
            .filter(|t| t.tile == HERE as u32)
            .copied()
            .collect();
        assert_eq!(one, trees(&[HERE], &bare(&wood)));
        assert!((30..80).contains(&one.len()), "{}", one.len());
    }

    #[test]
    fn climate_keeps_palms_scarce_and_firs_together() {
        let own = trees(&all(), &bare(&wood));
        assert!(own.iter().any(|t| t.model == PALM));
        for i in all() {
            let on = |t: &&Tree| t.tile == i as u32;
            let palms = own.iter().filter(on).filter(|t| t.model == PALM).count();
            assert!(palms == 0 || (4..=6).contains(&(i / 14)));
            assert!(palms * 2 < own.iter().filter(on).count());
            let cold = |j| Some(if j == i { Forest } else { Tundra });
            let stand = trees(&[i], &bare(&cold));
            assert!(stand.iter().all(|t| t.model != PALM));
            let tall = stand
                .iter()
                .filter(|t| matches!(t.model, FIR | BLUE_FIR | SPRUCE) && t.scale > 1.1)
                .count();
            assert!(tall > 0, "{i}");
            assert!(
                stand
                    .iter()
                    .filter(|t| matches!(t.model, FIR | BLUE_FIR | SPRUCE))
                    .count()
                    * 2
                    > stand.len()
            );
        }
    }

    #[test]
    fn temperate_wood_keeps_its_original_models_and_sizes() {
        // Road-free tile on the third row south of the pole, recorded before #4468.
        let stand = trees(&[46], &bare(&wood));
        assert_eq!(
            stand.iter().map(|t| t.model).collect::<Vec<_>>(),
            [
                3, 10, 1, 10, 1, 3, 1, 3, 3, 4, 2, 3, 2, 3, 3, 1, 1, 1, 3, 2, 11, 3, 2, 1, 3, 2, 3,
                3, 6, 1, 2
            ]
        );
        let sizes: Vec<_> = stand
            .iter()
            .map(|t| (1000. * t.scale).round() as u16)
            .collect();
        assert_eq!(
            sizes,
            [
                1141, 1094, 1008, 953, 1131, 1173, 741, 936, 1147, 965, 1031, 773, 803, 711, 849,
                883, 1243, 1025, 875, 1183, 1520, 773, 707, 795, 989, 736, 1136, 964, 835, 1227,
                1215
            ]
        );
    }

    #[test]
    fn a_unit_leaves_a_wood_on_its_own_hex() {
        // Each row gives base radius, height, least and mean share of crown area.
        // Sample leafy woods and isolated cold woods surrounded by tundra.
        for cold in [false, true] {
            for (base, high, floor, average) in if cold {
                [
                    (10.8, 27., 0.10, 0.22),
                    (15.6, 33., 0.16, 0.29),
                    (20., 22., 0.07, 0.17),
                ]
            } else {
                [
                    (10.8, 27., 0.30, 0.53),
                    (15.6, 33., 0.32, 0.49),
                    (20., 22., 0.17, 0.30),
                ]
            } {
                let mut least = 1f32;
                let mut total = 0.;
                for i in 28..126 {
                    let terrain = |j| Some(if cold && i != j { Tundra } else { Forest });
                    let stand = Stand {
                        at: middle(i),
                        base,
                        high,
                    };
                    let own = trees(&[i], &bare(&terrain));
                    let area = |t: &Tree| (REACH[t.model as usize] * t.scale).powi(2);
                    let left = own
                        .iter()
                        .map(|t| area(t) * t.room(&[stand]).powi(2))
                        .sum::<f32>()
                        / own.iter().map(area).sum::<f32>();
                    least = least.min(left);
                    total += left;
                }
                let mean = total / 98.;
                println!("cover {cold} {base} min {least} mean {mean}");
                assert!(
                    least >= floor && mean >= average,
                    "cold {cold}, base {base}, least {least}, mean {mean}"
                );
            }
        }
    }

    #[test]
    fn a_wood_is_of_many_trees_and_open_land_has_a_few() {
        let kinds = |own: &[Tree]| {
            let mut kinds: Vec<_> = own.iter().map(|t| t.model).collect();
            kinds.sort_unstable();
            kinds.dedup();
            kinds.len()
        };
        let own = trees(&all(), &bare(&wood));
        assert!(kinds(&own) >= 6, "{} kinds", kinds(&own));
        for terrain in [Grassland, Plains, Hills, Tundra] {
            let open = move |_: usize| Some(terrain);
            let own = trees(&all(), &bare(&open));
            let count = |i: usize| own.iter().filter(|t| t.tile == i as u32).count();
            let counts: Vec<_> = all().into_iter().map(count).collect();
            // No open hex is taken for a wood, and hexes differ.
            let most = *counts.iter().max().unwrap();
            assert!((2..=14).contains(&most), "{terrain:?}: {most} on a hex");
            assert!(
                counts.iter().filter(|&&n| n <= 1).count() > 30,
                "{terrain:?}: {counts:?}"
            );
            // Hex by hex gives the same.
            let one: Vec<_> = own
                .iter()
                .filter(|t| t.tile == HERE as u32)
                .copied()
                .collect();
            assert_eq!(one, trees(&[HERE], &bare(&open)));
        }
    }

    #[test]
    fn nothing_grows_on_or_is_told_by_land_the_seat_does_not_know() {
        let known = |i: usize| (i == HERE).then_some(Forest);
        let asked = |i: usize| assert!(known(i).is_some(), "asked about {i}");
        let land = Land {
            road: &|i| {
                asked(i);
                0
            },
            // Its border runs against land the seat does not know, so no undergrowth tells whether a wood lies there.
            border: &|i| {
                asked(i);
                63
            },
            // Not even that a wonder stands there, which a seat may be told.
            shown: &|i, _| {
                asked(i);
                f32::MAX
            },
            works: &|i, _| {
                asked(i);
                f32::MAX
            },
            ..bare(&known)
        };
        let own = trees(&all(), &land);
        assert!(!own.is_empty() && own.iter().all(|t| t.tile == HERE as u32));
    }

    #[test]
    fn trees_keep_clear_of_roads_rivers_and_works() {
        let before = trees(&all(), &bare(&wood)).len();
        let next = neighbor_index(HERE, 0, 14, 11).unwrap();
        // One road bends from the west to the south-east, and three meet on the hex to its east.
        let road = |i: usize| match i {
            HERE => 0b001001,
            i if i == next => 0b101010,
            _ => 0,
        };
        let river = |[_, y]: [f32; 2]| (y - 100.).abs() - 4.;
        let works = |i: usize, [x, y]: [f32; 2]| if i == 80 { x.hypot(y) - 18. } else { f32::MAX };
        let land = Land {
            road: &road,
            strays: &|i| strays(i, road(i), i % 2 == 0),
            water: &river,
            works: &works,
            ..bare(&wood)
        };
        let own = trees(&all(), &land);
        assert!(own.len() < before);
        for t in &own {
            let crown = 0.6 * REACH[t.model as usize] * t.scale;
            for i in [HERE, next] {
                let [x, y] = middle(i);
                let own = strays(i, road(i), i % 2 == 0);
                assert!(
                    from_road([t.at[0] - x, t.at[1] - y], road(i), own)
                        >= ROAD + REACH[t.model as usize] * t.scale
                );
            }
            assert!(river(t.at) >= crown);
            let [x, y] = middle(80);
            assert!((t.at[0] - x).hypot(t.at[1] - y) >= 18. + crown || t.tile != 80);
        }
    }

    #[test]
    fn no_tree_stands_in_the_sea_round_an_island() {
        use super::super::{land, packets::Sight, shoreline::tests as shoreline};
        let [w, h] = shoreline::HEXES;
        // Islands of one hex each, whose coast bends into them.
        let isle = |c: i32, r: i32| c % 3 == 0 && r % 3 == 0;
        let terrain = |i: usize| {
            let on = isle(i as i32 % w, i as i32 / w);
            Some(if on {
                Terrain::Grassland
            } else {
                Terrain::Coast
            })
        };
        let mut map = land::Land::default();
        let tiles: Vec<_> = (0..(w * h) as usize)
            .map(|i| {
                let on = terrain(i) == Some(Terrain::Grassland);
                (if on { "Grassland" } else { "Coast" }, true, 0)
            })
            .collect();
        let format = super::super::packets::FORMAT;
        let told = serde_json::json!({"format": format, "seat": 0, "size": [w, h], "tiles": tiles, "wonders": []});
        map.see(Sight::read(&told.to_string()).unwrap());
        let (page, size) = shoreline::told(isle);
        let whole = [0, 0, size[0] as u32, size[1] as u32];
        (map.shores(size.map(|v| v as u32), whole, page.as_flattened())).unwrap();
        let all: Vec<usize> = (0..(w * h) as usize).collect();
        let grown = |water: &dyn Fn([f32; 2]) -> f32| {
            let land = Land {
                size: [w, h],
                water,
                ..bare(&terrain)
            };
            trees(&all, &land)
        };
        let wet = |t: &Tree| map.dry(t.at[0], t.at[1]) < 0.;
        // Some would stand in it if only rivers counted.
        assert!(grown(&|[x, y]| map.river_from(x, y)).iter().any(wet));
        let own = grown(&|[x, y]| map.dry(x, y));
        assert!(!own.is_empty());
        for t in &own {
            let crown = 0.6 * REACH[t.model as usize] * t.scale;
            assert!(map.dry(t.at[0], t.at[1]) >= crown, "{:?}", t.at);
        }
    }

    #[test]
    fn a_wood_opens_round_a_town_and_stays_a_wood() {
        let town = |i: usize| i == HERE;
        let shown = |i: usize, [x, y]: [f32; 2]| if town(i) { x.hypot(y) - 23. } else { f32::MAX };
        let land = |shown| Land {
            town: &town,
            shown,
            ..bare(&wood)
        };
        let before = trees(&all(), &land(&|_, _| f32::MAX));
        let own = trees(&all(), &land(&shown));
        let [x, y] = middle(HERE);
        let far = |t: &Tree| (t.at[0] - x).hypot(t.at[1] - y);
        for t in &own {
            let m = t.model as usize;
            // Its top, seen over from the normal height, falls short of the ring.
            assert!(far(t) - NORMAL * HIGH[m] * t.scale > 23., "{t:?}");
        }
        for e in 0..6 {
            let next = neighbor_index(HERE, e, SIZE[0], SIZE[1]).unwrap() as u32;
            let count = |list: &[Tree]| list.iter().filter(|t| t.tile == next).count();
            assert!(
                count(&own) * 3 > count(&before) * 2,
                "{} of {}",
                count(&own),
                count(&before)
            );
        }
        let away = |list: &[Tree]| -> Vec<Tree> {
            list.iter().filter(|t| far(t) > 40.).copied().collect()
        };
        assert_eq!(away(&own), away(&before));
    }

    #[test]
    fn a_border_through_a_wood_shows_from_every_side() {
        // The owner of HERE and the hex to its east has a line all round the two of them.
        let east = neighbor_index(HERE, 0, SIZE[0], SIZE[1]).unwrap();
        let border = |i: usize| match i {
            HERE => 0b111110,
            i if i == east => 0b110111,
            _ => 0,
        };
        let land = Land {
            border: &border,
            ..bare(&wood)
        };
        let own = trees(&all(), &land);
        let (mut shown, mut worst) = (0f32, 1f32);
        for e in 1..6 {
            let a = e as f32 * std::f32::consts::FRAC_PI_3;
            let [x, y] = middle(HERE);
            // Three places along the line, looked at from twelve sides.
            for along in [-10f32, 0., 10.] {
                let line = Stand {
                    at: [
                        x + 29. * a.cos() - along * a.sin(),
                        y + 29. * a.sin() + along * a.cos(),
                    ],
                    base: 2.,
                    high: 0.1,
                };
                for side in 0..12 {
                    let side = side as f32 * std::f32::consts::TAU / 12.;
                    let share = seen(&own, &line, 50f32.to_radians(), side);
                    (shown, worst) = (shown + share / 180., worst.min(share));
                }
            }
        }
        assert!(shown > 0.95, "{shown} of it, {worst} at worst");
        // And the wood is still a wood.
        let count = |list: &[Tree]| list.iter().filter(|t| t.tile == HERE as u32).count();
        let before = count(&trees(&all(), &bare(&wood)));
        assert!(count(&own) * 3 > before, "{} of {before}", count(&own));
    }

    #[test]
    fn undergrowth_fills_a_wood_up_to_a_border_through_it() {
        let east = neighbor_index(HERE, 0, SIZE[0], SIZE[1]).unwrap();
        // Two empires' lines run side by side between the two hexes, and no other line anywhere.
        let border = |i: usize| match i {
            HERE => 0b000001,
            i if i == east => 0b001000,
            _ => 0,
        };
        let land = |border, terrain| Land {
            border,
            ..bare(terrain)
        };
        let own = trees(&all(), &land(&border, &wood));
        // How much of the ground from the line inward lies under or close to a tree, on either side of it.
        let filled = |own: &[Tree], tile: usize, way: f32| {
            let [x, y] = middle(tile);
            let spots = (0..16).flat_map(|i| (0..29).map(move |j| (i, j)));
            let spots = spots.map(|(i, j)| {
                let inward = 0.5 * HEX_W - 5. - 0.5 * i as f32;
                [x + way * inward, y + j as f32 - 14.]
            });
            let near = |s: &[f32; 2]| {
                own.iter().any(|t| {
                    let reach = REACH[t.model as usize] * t.scale + 1.;
                    (t.at[0] - s[0]).hypot(t.at[1] - s[1]) < reach
                })
            };
            spots.filter(near).count() as f32 / (16. * 29.)
        };
        for (tile, way) in [(HERE, 1.), (east, -1.)] {
            let share = filled(&own, tile, way);
            assert!(share > 0.8, "{share} of the wood stands by the line");
        }
        // It is low: nothing in it hides the line, and away from the border the wood is as it was.
        let [x, y] = middle(HERE);
        let line = x + 0.5 * HEX_W;
        for t in own
            .iter()
            .filter(|t| [HERE, east].contains(&(t.tile as usize)) && (t.at[1] - y).abs() < 17.)
        {
            let m = t.model as usize;
            let far = (t.at[0] - line).abs() - 4.4;
            assert!(
                far + 0.01 >= (NORMAL * HIGH[m] + 0.35 * REACH[m]) * t.scale,
                "{t:?}"
            );
        }
        let before = trees(&all(), &bare(&wood));
        let away = |list: &[Tree]| -> Vec<Tree> {
            let far = |t: &&Tree| (t.at[0] - line).abs() > 24.;
            list.iter().filter(far).copied().collect()
        };
        assert_eq!(away(&own), away(&before));
        // Where the wood ends at the border its edge stays ragged: no undergrowth stands there, on either side.
        let edge = |i: usize| Some(if i == east { Grassland } else { Forest });
        let most = trees(&all(), &bare(&edge));
        let own = trees(&all(), &land(&border, &edge));
        assert!(own.iter().all(|t| most.iter().any(|m| m.at == t.at)));
        // So it does where a town stands on the other side, though its land is forest still.
        let town = |i: usize| i == east;
        let most = trees(
            &all(),
            &Land {
                town: &town,
                ..bare(&wood)
            },
        );
        let own = trees(
            &all(),
            &Land {
                town: &town,
                ..land(&border, &wood)
            },
        );
        assert!(own.iter().all(|t| most.iter().any(|m| m.at == t.at)));
    }

    #[test]
    fn a_road_runs_through_the_middles_of_its_edges() {
        let half = 0.5 * HEX_W;
        let from = |at, road| from_road(at, road, [0.; 2]);
        assert!(from([half, 0.], 1) < 1e-3 && from([0., 0.], 1) < 1e-3);
        assert!(from([-half, 0.], 1) > half - 1e-3);
        // A bend from east to south-east leaves the middle of the hex alone.
        assert!(from([half, 0.], 0b11) < 1e-3 && from([0., 0.], 0b11) > 10.);
        assert_eq!(from([0., 0.], 0), f32::MAX);
    }

    #[test]
    fn a_road_strays_from_a_straight_line_but_never_from_its_edges() {
        let half = 0.5 * HEX_W;
        for tile in 0..200 {
            for (side, road) in [0b1001u8, 0b10010, 0b100100].into_iter().enumerate() {
                for hill in [false, true] {
                    let own = strays(tile, road, hill);
                    let (sin, cos) = (side as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                    for gate in [[half * cos, half * sin], [-half * cos, -half * sin]] {
                        assert!(from_road(gate, road, own) < 1e-3);
                        // It leaves the hex square to its edge, as the next hex's road does.
                        let inward = gate.map(|v| v * (1. - 1.5 / half));
                        assert!(from_road(inward, road, own) < 0.1, "{tile} {road:b}");
                    }
                    let off = from_road([0., 0.], road, own);
                    assert!((2.5..8.).contains(&off), "{tile} {road:b} {off}");
                    // The byte in ground.wgsl holds the same place.
                    let byte = strays_byte(own);
                    assert_eq!([byte & 15, byte >> 4].map(|v| f32::from(v) - 8.), own);
                }
            }
        }
    }

    #[test]
    fn wide_rings_are_at_least_as_visible_as_before() {
        // Hidden samples on master before #4468, 36 per ring on 98 tiles,
        // at the usual 50 degrees looking north.
        let side = std::f32::consts::FRAC_PI_2;
        for (cold, base, high, before) in [
            (false, 15.6, 33., 1040),
            (false, 20., 22., 946),
            (true, 15.6, 33., 749),
            (true, 20., 22., 422),
        ] {
            let mut hidden = 0;
            for i in 28..126 {
                let terrain = |j| Some(if cold && i != j { Tundra } else { Forest });
                let [x, y] = middle(i);
                let stand = Stand {
                    at: [x, y],
                    base,
                    high,
                };
                let tiles = std::iter::once(i)
                    .chain((0..6).filter_map(|e| neighbor_index(i, e, SIZE[0], SIZE[1])))
                    .collect::<Vec<_>>();
                let mut wood = trees(&tiles, &bare(&terrain));
                wood.retain(|t| (t.at[0] - x).hypot(t.at[1] - y) < 50.);
                for tree in &mut wood {
                    tree.scale *= tree.room(&[stand]);
                }
                // Probe the coloured band just inside the nominal radius.
                let radius = base - 0.8;
                for k in 0..36 {
                    let (sin, cos) = (k as f32 * std::f32::consts::TAU / 36.).sin_cos();
                    let dot = Stand {
                        at: [x + radius * cos, y + radius * sin],
                        base: 0.01,
                        high: 0.2,
                    };
                    hidden += i32::from(seen(&wood, &dot, 50f32.to_radians(), side) < 0.5);
                }
            }
            assert!(
                hidden <= before,
                "cold {cold}, base {base}, hidden {hidden} of 3528, previously {before}"
            );
        }
    }

    /// The share of a unit's figure a player sees, looking from this height above the ground and this side.
    fn seen(trees: &[Tree], s: &Stand, angle: f32, side: f32) -> f32 {
        let wide = 0.4 * s.base;
        let (sin, cos) = side.sin_cos();
        let (mut open, mut whole) = (0, 0);
        for i in 0..7 {
            for j in 0..16 {
                let across = (i as f32 / 3. - 1.) * wide;
                let from = [
                    s.at[0] - across * sin,
                    s.at[1] + across * cos,
                    (j as f32 + 0.5) / 16. * s.high,
                ];
                let ray = [cos * angle.cos(), sin * angle.cos(), angle.sin()];
                let blocked = trees.iter().any(|t| {
                    let k = t.scale;
                    if k <= 0. {
                        return false;
                    }
                    // A crown as an egg from a fifth of its height to its top.
                    let m = t.model as usize;
                    let (r, half) = (REACH[m] * k, 0.4 * HIGH[m] * k);
                    let o = [
                        (from[0] - t.at[0]) / r,
                        (from[1] - t.at[1]) / r,
                        (from[2] - 1.5 * half) / half,
                    ];
                    let d = [ray[0] / r, ray[1] / r, ray[2] / half];
                    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    let (a, b, c) = (dot(d, d), dot(o, d), dot(o, o) - 1.);
                    let inner = b * b - a * c;
                    inner > 0. && (-b + inner.sqrt()) / a > 0.
                });
                whole += 1;
                open += i32::from(!blocked);
            }
        }
        open as f32 / whole as f32
    }

    #[test]
    fn a_unit_in_a_wood_shows_from_every_side_and_every_height() {
        let own = trees(&all(), &bare(&wood));
        let (mut worst, mut buried) = (1f32, 1f32);
        for i in (0..154).step_by(9) {
            for (base, high) in [(10.8, 27.), (15.6, 33.), (20., 22.)] {
                let s = Stand {
                    at: middle(i),
                    base,
                    high,
                };
                let near = |t: &&Tree| (t.at[0] - s.at[0]).hypot(t.at[1] - s.at[1]) < 90.;
                // The wood opens round the unit.
                let room = |t: &Tree| Tree {
                    scale: t.scale * t.room(&[s]),
                    ..*t
                };
                let near: Vec<_> = own.iter().filter(near).map(room).collect();
                for t in near.iter().filter(|t| t.scale > 0.) {
                    let m = t.model as usize;
                    let distance = (t.at[0] - s.at[0]).hypot(t.at[1] - s.at[1]);
                    let reach = if base < 15. {
                        NORMAL * HIGH[m] + 0.35 * REACH[m]
                    } else {
                        REACH[m]
                    };
                    assert!(distance - base >= t.scale * reach - 0.00001);
                }
                for angle in [20f32, 35., 50., 70.] {
                    for side in 0..12 {
                        let side = side as f32 * std::f32::consts::TAU / 12.;
                        let share = seen(&near, &s, angle.to_radians(), side);
                        worst = worst.min(share);
                        if angle == 20. {
                            buried = buried.min(share);
                        }
                    }
                }
            }
        }
        println!("least seen {worst}, at 20 degrees {buried}");
        assert!(worst >= 0.7, "{worst}");
    }

    #[test]
    fn a_wood_opens_and_closes_smoothly_round_a_walking_unit() {
        let own = trees(&all(), &bare(&wood));
        let (from, to) = (middle(HERE), middle(HERE + 1));
        let mut last: Option<Vec<f32>> = None;
        for k in 0..=100 {
            let t = k as f32 / 100.;
            let s = Stand {
                at: [0, 1].map(|i| from[i] + t * (to[i] - from[i])),
                base: 10.8,
                high: 27.,
            };
            let now: Vec<_> = own.iter().map(|t| t.room(&[s])).collect();
            assert!(now.iter().all(|r| (0. ..=1.).contains(r)));
            if let Some(last) = last {
                assert!(last.iter().zip(&now).all(|(a, b)| (a - b).abs() < 0.35));
            }
            last = Some(now);
        }
        assert!(own.iter().all(|t| t.room(&[]) == 1.));
    }

    #[test]
    fn room_near_matches_filtered_room() {
        let own = trees(&all(), &bare(&wood));
        let stands = [
            Stand {
                at: middle(HERE),
                base: 10.8,
                high: 27.,
            },
            Stand {
                at: middle(HERE + 1),
                base: 8.5,
                high: 18.,
            },
            Stand {
                at: [middle(HERE)[0] + 250., middle(HERE)[1]],
                base: 10.8,
                high: 27.,
            },
        ];
        for t in &own {
            let reach = 110.;
            let beside: Vec<_> = stands
                .iter()
                .filter(|s| (s.at[0] - t.at[0]).hypot(s.at[1] - t.at[1]) < reach)
                .copied()
                .collect();
            assert_eq!(t.room_near(&stands, reach), t.room(&beside));
        }
        // Small-reach filter boundary: a stand strictly on `reach` is excluded; one just inside is included.
        let t = own[0];
        let reach = 12.336_f32;
        let on_edge = Stand {
            at: [t.at[0] + reach, t.at[1]],
            base: 10.836,
            high: 27.,
        };
        assert_eq!(t.room_near(&[on_edge], reach), 1.);
        let inside = Stand {
            at: [t.at[0] + reach - 0.01, t.at[1]],
            ..on_edge
        };
        assert!(t.room_near(&[inside], reach) < 1.);
        assert_eq!(t.room_near(&[on_edge, inside], reach), t.room(&[inside]));
    }
}
