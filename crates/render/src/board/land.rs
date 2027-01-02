//! The lie of the land: a height, and a share of bare rock, for every map unit the seat knows. Everything that stands,
//! rolls or is picked reads it. Nothing in it comes from a hex the seat has not explored.
use super::kinds;
use super::landmarks::{self, Channel, Facing, Landmark};
use super::packets::{Known, Sight};
use super::peaks::{Mountain, Mountains, Rise};
use super::relief::{Hill, KINDS, ON, from_units, smooth, swell};
use super::shoreline;
use super::wonders::{self, Shapes};
use crate::{geom, noise};
use legatum_core::{types::Terrain, wonders::Wonder};
use std::collections::{BTreeMap, BTreeSet};

/// Units of land kept beyond the outermost middles.
pub const MARGIN: f32 = 48.;
/// The sea lies this high.
pub const SEA: f32 = -1.4;
/// The banks of every river, and its water. The channel is shallow, or a low view would lose the water behind its bank.
pub const BANK: f32 = 4.4;
const WATER: f32 = BANK - 0.86;
/// Whole bare rock. What is above it, up to 255, is how near the snow comes.
const STONE: f32 = 127.;
/// The part of the map that new shores shape, then the rectangle of texels that is new and what is in it.
pub type Run = (Rect, [u32; 4], Vec<[u8; 4]>);
/// What a place far from any water has (`Shores::at`).
const DRY: [f32; 3] = [16., 99., 0.];
/// Heights are worked out in squares of this many samples.
const CHUNK: usize = 16;
/// The land is worked out this far round every known hex's middle: past its corners, and past what the paint looks at.
const NEAR: f32 = 44.;
/// A new hex moves land this far from its middle: a river asks for its source's neighbours (`springs`).
const FAR: f32 = 54.;
/// The height kept beyond that, and under a wonder. It is about that of open ground, so that no slope shows from far off
/// where the known land ends.
pub const OPEN: f32 = 4.3;

/// A part of the map: left, top, right and bottom.
pub type Rect = [f32; 4];

pub fn around(tile: u32, width: i32, reach: f32) -> Rect {
    let [x, y] = geom::center(tile as i32 % width, tile as i32 / width);
    [x - reach, y - reach, x + reach, y + reach]
}

/// The painted map's shores and rivers, two units to a texel (app/src/map/shoreField.ts).
#[derive(Default)]
struct Shores {
    size: [usize; 2],
    /// Distance inland, distance inside a river's bank, how shallow the sea is, and half the river's width.
    texels: Vec<[u8; 4]>,
}

/// `grain` in ground_shared.wgsl, from close by.
fn grain(x: f32, y: f32, frequency: f32) -> f32 {
    let (u, v) = (x * frequency, y * frequency);
    let seed = |a: i32, b: i32| {
        let (i, j) = ((u.floor() as i32 + a) as u32, (v.floor() as i32 + b) as u32);
        let h = (i.wrapping_mul(374_761_393)).wrapping_add(j.wrapping_mul(668_265_263));
        let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        (h ^ (h >> 16)) as f32 / 4_294_967_296. - 0.5
    };
    let (s, t) = (smooth(0., 1., u - u.floor()), smooth(0., 1., v - v.floor()));
    let row = |b| seed(0, b) + (seed(1, b) - seed(0, b)) * s;
    row(0) + (row(1) - row(0)) * t
}

impl Shores {
    /// How far inland a place lies, how far from the water of a river, less than 0 in it, and how near its source, where
    /// it is thin, from 0 to 1.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        if self.texels.is_empty() {
            return DRY;
        }
        let w = self.size[0];
        let [u, v] = self.texel(x, y);
        let (i, j) = (u as usize, v as usize);
        let at = |k: usize, i: usize, j: usize| f32::from(self.texels[j * w + i][k]);
        let mix = |k| {
            let row = |j| at(k, i, j) + (at(k, i + 1, j) - at(k, i, j)) * u.fract();
            row(j) + (row(j + 1) - row(j)) * v.fract()
        };
        let inland = (mix(0) - 128.) / 8.;
        let half = mix(3) / 32.;
        if half == 0. {
            return [inland, DRY[1], 0.];
        }
        // The board's rivers are a little wider than the painted map's (`from_river` in ground.wgsl).
        let wide = (1.2 * half).max(0.75 + 1.41 * smooth(0.45, 1.25, half));
        [
            inland,
            half - wide - (mix(1) - 128.) / 16.,
            1. - smooth(0.6, 0.95, half),
        ]
    }

    fn texel(&self, x: f32, y: f32) -> [f32; 2] {
        let [w, h] = self.size.map(|n| n as f32 - 1.001);
        [
            ((x + geom::HEX_W / 2.) / 2. - 0.5).clamp(0., w),
            ((y + geom::HEX_SIZE) / 2. - 0.5).clamp(0., h),
        ]
    }

    /// Whether no water comes near enough to a part of the map to change its height.
    fn dry(&self, [x0, y0, x1, y1]: Rect) -> bool {
        if self.texels.is_empty() {
            return true;
        }
        let ([i0, j0], [i1, j1]) = (self.texel(x0, y0), self.texel(x1, y1));
        let dry = |t: &[u8; 4]| t[0] >= 128 + 8 * 7 && t[3] == 0;
        (j0 as usize..=j1 as usize + 1).all(|j| {
            let row = j * self.size[0];
            self.texels[row + i0 as usize..=row + i1 as usize + 1]
                .iter()
                .all(dry)
        })
    }
}

impl Shores {
    fn rows(
        &self,
        [x, y, w, h]: [usize; 4],
    ) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let across = self.size[0];
        (y..y + h).map(move |j| j * across + x..j * across + x + w)
    }

    fn write(&mut self, place: [usize; 4], new: &[[u8; 4]]) {
        for (row, new) in self.rows(place).zip(new.chunks_exact(place[2])) {
            self.texels[row].copy_from_slice(new);
        }
    }

    fn read(&self, place: [usize; 4]) -> Vec<[u8; 4]> {
        self.rows(place)
            .flat_map(|row| self.texels[row].iter().copied())
            .collect()
    }
}

/// The part of the map that a rectangle of shore texels shapes.
pub fn shore_part([x, y, w, h]: [usize; 4]) -> Rect {
    let (left, top) = (-geom::HEX_W / 2., -geom::HEX_SIZE);
    let far = |at: usize, len: usize| 2. * (at + len + 1) as f32;
    [
        left + 2. * x as f32 - 2.,
        top + 2. * y as f32 - 2.,
        left + far(x, w),
        top + far(y, h),
    ]
}

/// From this far inland a texel in a river tells which way it runs, where others tell the depth of the sea (`DRY` in
/// shoreField.ts, `run_at` in water.wgsl).
pub(super) const CLEAR_OF_SEA: u8 = 128 + 8 * 3;

/// The shores round a bay that lies on a land hex, as the page told them.
struct Bay {
    place: [usize; 4],
    raw: Vec<[u8; 4]>,
}

impl Bay {
    fn over(tile: u32, width: i32, shores: &Shores) -> Self {
        let [x0, y0, x1, y1] = around(tile, width, 38.);
        let ([i0, j0], [i1, j1]) = (shores.texel(x0, y0), shores.texel(x1, y1));
        let [x, y] = [i0 as usize, j0 as usize];
        let place = [x, y, i1 as usize + 1 - x, j1 as usize + 1 - y];
        Self {
            place,
            raw: shores.read(place),
        }
    }

    /// The page has told a rectangle of the shores anew.
    fn told(&mut self, [x, y, w, h]: [usize; 4], new: &[[u8; 4]]) {
        let [left, top, wide, high] = self.place;
        for j in y.max(top)..(y + h).min(top + high) {
            for i in x.max(left)..(x + w).min(left + wide) {
                self.raw[(j - top) * wide + i - left] = new[(j - y) * w + i - x];
            }
        }
    }

    /// The shores with the bay in them.
    fn opened(&self, (tile, wonder): (u32, Wonder), sight: &Sight, roads: u8) -> Vec<[u8; 4]> {
        let [w, h] = sight.size;
        let sea = std::array::from_fn(|e| {
            let near = noise::neighbor_index(tile as usize, e, w, h);
            let near = near.and_then(|i| sight.tile(i as u32));
            matches!(near, Some((Terrain::Coast | Terrain::Ocean, ..)))
        });
        let [cx, cy] = geom::center(tile as i32 % w, tile as i32 / w);
        let mut texels = self.raw.clone();
        for (k, t) in texels.iter_mut().enumerate() {
            let [i, j] = [k % self.place[2], k / self.place[2]];
            let x = 2. * (self.place[0] + i) as f32 + 1. - geom::HEX_W / 2. - cx;
            let y = 2. * (self.place[1] + j) as f32 + 1. - geom::HEX_SIZE - cy;
            let inland = wonders::bay(wonder, [x, y], sea, roads);
            let byte = (128. + 8. * inland).round().clamp(0., 255.) as u8;
            if byte < t[0] {
                if byte < CLEAR_OF_SEA {
                    // Shallow water, as along any coast. The way a river ran here is no depth.
                    let way = t[0] >= CLEAR_OF_SEA && t[1] > 80 && t[3] > 0;
                    t[2] = if way { 150 } else { t[2].max(150) };
                }
                t[0] = byte;
            }
        }
        texels
    }

    fn rect_for(tile: u32, width: i32, shores: &Shores, reach: f32) -> [usize; 4] {
        let [x0, y0, x1, y1] = around(tile, width, reach);
        let ([i0, j0], [i1, j1]) = (shores.texel(x0, y0), shores.texel(x1, y1));
        let [x, y] = [i0 as usize, j0 as usize];
        [x, y, i1 as usize + 1 - x, j1 as usize + 1 - y]
    }

    fn over_radius(tile: u32, width: i32, shores: &Shores, reach: f32) -> Self {
        let place = Self::rect_for(tile, width, shores, reach);
        Self {
            place,
            raw: shores.read(place),
        }
    }

    /// Sample `[inland, river_from]` from the uncut `raw` shores at world `(wx, wy)`, or `None` if
    /// outside this patch.
    fn raw_at(&self, wx: f32, wy: f32) -> Option<[f32; 2]> {
        let u = (wx + geom::HEX_W / 2.) / 2. - 0.5 - self.place[0] as f32;
        let v = (wy + geom::HEX_SIZE) / 2. - 0.5 - self.place[1] as f32;
        if u < 0. || v < 0. || u > (self.place[2] - 1) as f32 || v > (self.place[3] - 1) as f32 {
            return None;
        }
        let i = (u.round() as usize).min(self.place[2] - 1);
        let j = (v.round() as usize).min(self.place[3] - 1);
        let t = self.raw[j * self.place[2] + i];
        let inland = (f32::from(t[0]) - 128.) / 8.;
        let half = f32::from(t[3]) / 32.;
        let river = if half == 0. {
            DRY[1]
        } else {
            let wide = (1.2 * half).max(0.75 + 1.41 * smooth(0.45, 1.25, half));
            half - wide - (f32::from(t[1]) - 128.) / 16.
        };
        Some([inland, river])
    }

    /// Carve a water wonder's connecting channel(s) directly into `shores` on known land,
    /// preserving any nearer river or neighbouring wonder's channel already carved there.
    fn carve_into(
        &self,
        shores: &mut Shores,
        tile: u32,
        sight: &Sight,
        channels: &[Option<Channel>; 2],
    ) {
        let [w, h] = sight.size;
        let [cx, cy] = geom::center(tile as i32 % w, tile as i32 / w);
        let across = shores.size[0];
        let [left, top, wide, high] = self.place;
        for j in 0..high {
            let wy = 2. * (top + j) as f32 + 1. - geom::HEX_SIZE;
            let row_off = (top + j) * across + left;
            for i in 0..wide {
                let wx = 2. * (left + i) as f32 + 1. - geom::HEX_W / 2.;
                // Fog-of-war invariant: never modify a texel inside an unexplored hex.
                let (col, row) = geom::tile_at(wx, wy);
                if !(0..w).contains(&col)
                    || !(0..h).contains(&row)
                    || sight.tile((row * w + col) as u32).is_none()
                {
                    continue;
                }
                let (x, y) = (wx - cx, wy - cy);
                let t = &mut shores.texels[row_off + i];
                for ch in channels.iter().flatten() {
                    let [ax, ay] = ch.from;
                    let [bx, by] = ch.to;
                    let [dx, dy] = [bx - ax, by - ay];
                    let len2 = dx * dx + dy * dy;
                    if len2 < 1e-4 {
                        continue;
                    }
                    let s = ((x - ax) * dx + (y - ay) * dy) / len2;
                    let clamped = s.clamp(0., 1.);
                    let dist = (x - (ax + clamped * dx)).hypot(y - (ay + clamped * dy));
                    // Flare slightly toward the sea so coastal outflows meet surf without a tight sand lip.
                    let hw = if ch.sea {
                        ch.half_width * (1. + 0.35 * smooth(0.25, 1., clamped))
                    } else {
                        ch.half_width
                    };
                    // Keep the channel tucked behind `from` without cutting back under the wonder core.
                    if s < -0.15 || dist > hw + 7.5 {
                        continue;
                    }
                    let our_wide = (1.2 * hw).max(0.75 + 1.41 * smooth(0.45, 1.25, hw));
                    let our_inside = hw - dist;
                    let our_far = hw - our_wide - our_inside;

                    let cur_hw = f32::from(t[3]) / 32.;
                    let cur_far = if cur_hw > 0. {
                        let cur_wide = (1.2 * cur_hw).max(0.75 + 1.41 * smooth(0.45, 1.25, cur_hw));
                        cur_hw - cur_wide - (f32::from(t[1]) - 128.) / 16.
                    } else {
                        DRY[1]
                    };
                    if our_far < cur_far {
                        let river_byte =
                            (128. + 16. * our_inside.max(-8.)).round().clamp(0., 255.) as u8;
                        let width_byte = (hw * 32.).round().clamp(1., 255.) as u8;
                        t[1] = river_byte;
                        t[3] = width_byte;
                        if t[0] >= CLEAR_OF_SEA && river_byte > 80 {
                            let flow = ch.flow.rem_euclid(std::f32::consts::TAU);
                            t[2] = (flow / std::f32::consts::TAU * 255.)
                                .round()
                                .clamp(0., 255.) as u8;
                        }
                    }
                    // On coastal outflows, ease the beach lip down along the outer mouth into shallow water.
                    if ch.sea && s > 0.3 && dist < hw + 3.5 {
                        let mouth = smooth(0.3, 0.85, clamped);
                        let target_inland = (dist - hw * 1.1) * 1.1;
                        let cur_inland = (f32::from(t[0]) - 128.) / 8.;
                        let eased = cur_inland + (target_inland - cur_inland) * mouth;
                        let byte = (128. + 8. * eased).round().clamp(0., 255.) as u8;
                        if byte < t[0] {
                            if byte < CLEAR_OF_SEA {
                                let way = t[0] >= CLEAR_OF_SEA && t[1] > 80 && t[3] > 0;
                                t[2] = if way { 150 } else { t[2].max(150) };
                            }
                            t[0] = byte;
                        }
                    }
                }
            }
        }
    }
}

/// Ground made level for a town or a land work.
#[derive(Clone, Debug, PartialEq)]
pub struct Yard {
    pub middles: Vec<[f32; 2]>,
    /// Level this near to a middle, and as the land lies beyond the second.
    pub reach: [f32; 2],
    /// It lies at least this high.
    pub least: f32,
    /// The middle of a hex whose places for units it keeps off.
    pub clear: Option<[f32; 2]>,
}

impl Yard {
    /// Under a town of any size, so that the land stays as it is while the town grows.
    pub fn town(tile: u32, width: i32) -> Self {
        Self {
            middles: vec![geom::center(tile as i32 % width, tile as i32 / width)],
            reach: [32.5, 45.],
            least: 0.,
            clear: None,
        }
    }

    /// Under a wonder, wide enough for the road round it. On a hill or a mountain it is a terrace.
    pub fn wonder(tile: u32, width: i32, terrain: Terrain) -> Self {
        let raised = matches!(terrain, Terrain::Hills | Terrain::Mountains);
        Self {
            least: if raised { OPEN + 7.2 } else { 0. },
            ..Self::town(tile, width)
        }
    }

    /// The middles that change anything in a part, from the top down.
    fn near(&self, [x0, y0, x1, y1]: Rect) -> Vec<[f32; 2]> {
        let far = self.reach[1];
        let near =
            |[x, y]: &[f32; 2]| *x > x0 - far && *x < x1 + far && *y > y0 - far && *y < y1 + far;
        let mut middles: Vec<_> = self.middles.iter().copied().filter(near).collect();
        middles.sort_by(|a, b| a[1].total_cmp(&b[1]));
        middles
    }

    /// Those of `near` that change anything in a row. A work covers dozens of places, and only a few of them reach one.
    fn reaching<'a>(&self, near: &'a [[f32; 2]], y: f32) -> &'a [[f32; 2]] {
        let far = self.reach[1];
        let first = near.partition_point(|m| m[1] <= y - far);
        &near[first..first + near[first..].partition_point(|m| m[1] < y + far)]
    }

    /// How level the ground is at a place, from 0 to 1, by the middles that reach it.
    fn at(&self, near: &[[f32; 2]], x: f32, y: f32) -> f32 {
        let level = self.reach[0].powi(2);
        let mut far = f32::MAX;
        for [a, b] in near {
            far = far.min((x - a).powi(2) + (y - b).powi(2));
            // No nearer one could make it more level.
            if far <= level {
                return 1.;
            }
        }
        1. - smooth(self.reach[0], self.reach[1], far.sqrt())
    }

    /// The rectangle outside which it changes nothing.
    fn part(&self) -> Rect {
        let far = self.reach[1];
        self.middles
            .iter()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, [x, y]| {
                [
                    r[0].min(x - far),
                    r[1].min(y - far),
                    r[2].max(x + far),
                    r[3].max(y + far),
                ]
            })
    }

    /// How high it lies: lower than most of the land it takes, so that it is cut in more than built up.
    fn high(&self, natural: impl Fn(f32, f32) -> f32) -> f32 {
        let r = 0.96 * self.reach[0];
        let spots = (0..49).map(|k| [(k % 7) as f32 / 3. - 1., (k / 7) as f32 / 3. - 1.]);
        let spots: Vec<_> = spots
            .filter(|p| self.middles.len() == 1 && p[0].hypot(p[1]) < 1.)
            .collect();
        let around = |m: &[f32; 2]| match spots.is_empty() {
            true => vec![natural(m[0], m[1])],
            false => spots
                .iter()
                .map(|p| natural(m[0] + r * p[0], m[1] + r * p[1]))
                .collect(),
        };
        let mut under: Vec<f32> = self.middles.iter().flat_map(around).collect();
        under.sort_by(f32::total_cmp);
        under[under.len() * 3 / 10].max(self.least)
    }
}

#[derive(Default)]
pub struct Land {
    pub sight: Option<Sight>,
    pub wonders: Shapes,
    /// As the page told them, and as the board runs them.
    page: Shores,
    /// What of the shoreline is new, for the board to send to the graphics chip.
    pub reruns: Vec<Run>,
    shores: Shores,
    hills: BTreeMap<u32, Hill>,
    /// The look of every Hill and Mountain the seat knows (`looks`), and for a mountain in a range its kind.
    looks: BTreeMap<u32, u8>,
    /// The ranges that become high ones as soon as nobody is looking.
    due: kinds::Due,
    /// Whether the stone of the high ranges is here. Until then there are none.
    pub cliff: bool,
    /// Of every hex that has one, or lies beside one and takes its foot.
    mountains: BTreeMap<u32, Mountains>,
    /// A byte a hex, a bit for each side a road leaves by.
    roads: Vec<u8>,
    /// Every hex whose hills and mountains were made anew, for the board to paint again.
    pub reshaped: BTreeSet<u32>,
    /// The bays opened into the shores, by their hex.
    bays: BTreeMap<u32, Bay>,
    /// Water-wonder channels carved into the shores, by their hex.
    channels: BTreeMap<u32, Bay>,
    /// Cached orientation and channels for finished water wonders on known hexes.
    facings: BTreeMap<u32, Facing>,
    /// The hexes with level ground, and how high it lies. Not a number until it is worked out.
    level: BTreeMap<u32, (Yard, f32)>,
    /// Natural land has changed since those heights were worked out.
    risen: bool,
    /// Samples across and down, each in the middle of its own unit.
    pub grid: [usize; 2],
    /// The land before any shore, river or town: its height, and its bare rock.
    natural: Vec<(f32, u8)>,
    z: Vec<f32>,
    /// Bare rock, up to half, then the snow on it.
    rock: Vec<u8>,
    /// Squares whose natural land has changed, and those where anything has.
    stale: BTreeSet<usize>,
    moved: BTreeSet<usize>,
}

impl Land {
    pub fn width(&self) -> i32 {
        self.sight.as_ref().map_or(1, |s| s.size[0])
    }

    /// Take a new view of the land. Returns the hexes that look different, each with whether its land is new and not only
    /// in or out of sight, and whether it is another map.
    pub fn see(&mut self, sight: Sight) -> (Vec<(u32, bool)>, bool) {
        let [w, h] = sight.size;
        let same = |old: &Sight| old.seat == sight.seat && old.size == sight.size;
        let old = self.sight.take().filter(same);
        let another = old.is_none();
        if another {
            let far = geom::center(w - 1, h.min(2) - 1)[0] + 2. * MARGIN;
            let grid = [
                far.ceil() as usize,
                (geom::ROW_H * (h - 1) as f32 + 2. * MARGIN) as usize,
            ];
            let cells = grid[0] * grid[1];
            *self = Self {
                wonders: std::mem::take(&mut self.wonders),
                cliff: self.cliff,
                grid,
                natural: vec![(OPEN, 0); cells],
                z: vec![OPEN; cells],
                rock: vec![0; cells],
                ..Self::default()
            };
        }
        let mut changed = Vec::new();
        let mut new_land = Vec::new();
        for i in 0..sight.tiles.len() as u32 {
            let (was, is) = (old.as_ref().and_then(|o| o.tile(i)), sight.tile(i));
            let stood = old.as_ref().and_then(|o| self.wonders.on(o, i));
            let another = stood != self.wonders.on(&sight, i);
            let mineral_changed = old.as_ref().and_then(|o| o.mineral(i)) != sight.mineral(i);
            if was == is && !another && !mineral_changed {
                continue;
            }
            let land = |t: Option<Known>| t.map(|(terrain, _, river)| (terrain, river));
            let new = land(was) != land(is) || another;
            changed.push((i, new || mineral_changed));
            if !new {
                continue;
            }
            new_land.push((
                i,
                [was, is]
                    .iter()
                    .flatten()
                    .any(|t| t.0 == Terrain::Mountains),
            ));
        }
        self.rise(&sight, &new_land);
        // The line takes in only known land, so it runs on where a hex is found.
        let found =
            |&i: &u32| old.as_ref().and_then(|o| o.tile(i)).is_some() != sight.tile(i).is_some();
        let found: Vec<_> = changed.iter().map(|c| c.0).filter(found).collect();
        self.sight = Some(sight);
        self.learn(&found, w);
        (changed, another)
    }

    /// Run the shoreline anew round hexes that were found. Those near each other are done together.
    fn learn(&mut self, found: &[u32], width: i32) {
        if self.page.texels.is_empty() {
            return;
        }
        let mut parts: Vec<Rect> = vec![];
        for &tile in found {
            let mut part = around(tile, width, geom::HEX_SIZE);
            let apart = |a: &Rect, b: &Rect| {
                let gap = 2. * shoreline::REACH as f32;
                a[0] > b[2] + gap || b[0] > a[2] + gap || a[1] > b[3] + gap || b[1] > a[3] + gap
            };
            while let Some(k) = parts.iter().position(|p| !apart(p, &part)) {
                let [x0, y0, x1, y1] = parts.swap_remove(k);
                part = [
                    x0.min(part[0]),
                    y0.min(part[1]),
                    x1.max(part[2]),
                    y1.max(part[3]),
                ];
            }
            parts.push(part);
        }
        for [x0, y0, x1, y1] in parts {
            let [i0, j0] = self.page.texel(x0, y0).map(|v| v as usize);
            let [i1, j1] = self.page.texel(x1, y1).map(|v| v as usize + 2);
            let run = self.run_shores([i0, j0, i1 - i0, j1 - j0], false);
            self.reruns.push(run);
        }
    }

    /// Raise what stands on these hexes again, each with whether it is or was a mountain.
    fn rise(&mut self, sight: &Sight, tiles: &[(u32, bool)]) {
        let [w, h] = sight.size;
        let (mut ranges, mut rolling) = (BTreeSet::new(), BTreeSet::new());
        let plain = |i: u32| self.wonders.on(sight, i).is_none();
        let hill = |i: usize| {
            matches!(sight.tile(i as u32), Some((Terrain::Hills, ..))) && plain(i as u32)
        };
        let peak = |i: usize| {
            matches!(sight.tile(i as u32), Some((Terrain::Mountains, ..))) && plain(i as u32)
        };
        // What the seat has just found can change the look of all the hills that lie together.
        let mut looks = looks(sight, &hill, &peak);
        self.due = kinds::hold(
            kinds::ranges(sight, peak),
            &self.looks,
            &mut looks,
            self.cliff,
        );
        let old = std::mem::replace(&mut self.looks, looks);
        let turned: Vec<u32> = (old.iter())
            .filter(|(i, look)| self.looks.get(i).is_some_and(|new| new != *look))
            .map(|l| *l.0)
            .collect();
        // Hills and mountains answer to their neighbours.
        let near = |i: u32| {
            let next = (0..6).filter_map(move |e| noise::neighbor_index(i as usize, e, w, h));
            next.chain([i as usize])
        };
        for &(i, mountain) in tiles {
            if self.hills.get(&i).is_some_and(Hill::own) || hill(i as usize) {
                rolling.extend(near(i));
                // Mountains reach down into the hills beside them.
                ranges.extend(near(i));
            }
            // Hills and their feet leave room for a river as soon as its hex is known, and take it back when it is gone.
            rolling.extend(near(i).filter(|n| self.hills.contains_key(&(*n as u32))));
            if mountain {
                ranges.extend(near(i));
                // One beside it may stand alone no more, and that changes its whole foot.
                let beside = near(i).filter(|&n| peak(n));
                ranges.extend(beside.flat_map(|n| near(n as u32)));
            }
        }
        let river = |i: usize| sight.tile(i as u32).map_or(0, |t| t.2);
        for &i in &turned {
            match hill(i as usize) {
                true => rolling.extend(near(i)),
                false => ranges.extend(near(i)),
            }
        }
        for &i in &rolling {
            match near(i as u32).any(hill) {
                true => drop(self.hills.insert(
                    i as u32,
                    Hill::new(
                        i,
                        sight.size,
                        |i| hill(i).then(|| self.looks[&(i as u32)]),
                        river,
                    ),
                )),
                false => drop(self.hills.remove(&(i as u32))),
            }
        }
        for &i in &ranges {
            let tile = i as u32;
            match Mountain::new(i, sight.size, &peak, &hill, &river, &|i| {
                self.looks[&(i as u32)]
            }) {
                [None, None] => drop(self.mountains.remove(&tile)),
                some => drop(self.mountains.insert(tile, some)),
            }
        }
        self.reshaped
            .extend(ranges.union(&rolling).map(|&i| i as u32));
        for tile in tiles
            .iter()
            .map(|t| t.0)
            .chain(ranges.union(&rolling).map(|&i| i as u32))
        {
            self.mark(around(tile, w, NEAR), true);
        }
        for &(tile, _) in tiles {
            self.mark(around(tile, w, FAR), false);
        }
    }

    /// Whether the seat knows a range, and whether it knows one that is or should be high.
    pub fn ranges(&self) -> [bool; 2] {
        let any = |look| self.looks.values().any(|&l| l >= look);
        [any(kinds::BROWN), any(kinds::HIGH) || !self.due.is_empty()]
    }

    /// Whether a mountain of a high range stands on this hex.
    pub fn high(&self, tile: u32) -> bool {
        self.looks.get(&tile) == Some(&kinds::HIGH)
    }

    /// Give one range that should be high its look, unless any of it can be seen. Returns whether one changed.
    pub fn turn(&mut self, seen: impl Fn([f32; 2], f32) -> bool) -> bool {
        if self.due.is_empty() || !self.cliff {
            return false;
        }
        let Some(sight) = self.sight.take() else {
            return false;
        };
        let w = sight.size[0];
        let shown = |&i: &u32| seen(geom::center(i as i32 % w, i as i32 / w), kinds::AROUND);
        let hidden = |range: &&Vec<u32>| !range.iter().any(shown);
        let found = self.due.iter().find(hidden).cloned();
        if let Some(range) = &found {
            // Without a look it takes its true one.
            self.looks.retain(|i, _| !range.contains(i));
            self.rise(
                &sight,
                &range.iter().map(|&i| (i, true)).collect::<Vec<_>>(),
            );
        }
        self.sight = Some(sight);
        found.is_some()
    }

    /// Take the shapes of the natural wonders. Returns the hexes that have one.
    pub fn shape(&mut self, wonders: Shapes) -> Vec<u32> {
        self.wonders = wonders;
        let Some(sight) = self.sight.take() else {
            return vec![];
        };
        let tiles: Vec<u32> = self.wonders.all(&sight).map(|w| w.0).collect();
        self.rise(
            &sight,
            &tiles.iter().map(|&t| (t, true)).collect::<Vec<_>>(),
        );
        self.sight = Some(sight);
        tiles
    }

    /// The natural wonder on a hex, if it has a shape.
    pub fn wonder(&self, tile: u32) -> Option<Wonder> {
        let mut all = self.sight.iter().flat_map(|s| self.wonders.all(s));
        all.find(|w| w.0 == tile).map(|w| w.1)
    }

    /// Take a rectangle of the shores. A new map's first one has to cover all of it. Returns the part of the map it shapes, and
    /// the rectangle of the board's own shores (`shoreline`) that is new, with its texels.
    pub fn shores(
        &mut self,
        size: [u32; 2],
        place: [u32; 4],
        bytes: &[u8],
    ) -> Result<Run, &'static str> {
        let [x, y, w, h] = place.map(|v| v as usize);
        let size = size.map(|v| v as usize);
        let fits = |at: usize, len: usize, all: usize| len > 0 && at + len <= all && all <= 8192;
        if !fits(x, w, size[0]) || !fits(y, h, size[1]) || bytes.len() != w * h * 4 {
            return Err("Invalid shore rectangle");
        }
        let fresh = self.shores.size != size;
        if fresh {
            if [x, y, w, h] != [0, 0, size[0], size[1]] {
                return Err("A new map needs all its shores");
            }
            self.shores = Shores {
                size,
                texels: vec![[0; 4]; size[0] * size[1]],
            };
            self.page = Shores {
                size,
                texels: self.shores.texels.clone(),
            };
        }
        self.page.write([x, y, w, h], bytes.as_chunks::<4>().0);
        Ok(self.run_shores([x, y, w, h], fresh))
    }

    /// Run the shoreline anew where this rectangle of the page's texels moves it. `fresh` when no line has run yet.
    fn run_shores(&mut self, [x, y, w, h]: [usize; 4], fresh: bool) -> Run {
        let size = self.page.size;
        // What is new moves the line some way round it as well.
        let reach = shoreline::REACH;
        let [left, top] = [x.saturating_sub(reach), y.saturating_sub(reach)];
        let place = [
            left,
            top,
            (x + w + reach).min(size[0]) - left,
            (y + h + reach).min(size[1]) - top,
        ];
        let known = |col: i32, row: i32| {
            self.sight.as_ref().is_none_or(|s| {
                (0..s.size[0]).contains(&col)
                    && (0..s.size[1]).contains(&row)
                    && s.tile((row * s.size[0] + col) as u32).is_some()
            })
        };
        let mut new = shoreline::run(&self.page.texels, size, place, known);
        for bay in self.bays.values_mut() {
            bay.told(place, &new);
        }
        for channel in self.channels.values_mut() {
            channel.told(place, &new);
        }
        let mut place = place;
        if !fresh {
            // Far from what is new hardly any of the line moves. Only what did is drawn again.
            let old = self.shores.read(place);
            let moved = (0..new.len()).filter(|&n| new[n] != old[n]);
            let ends = moved.fold([usize::MAX, usize::MAX, 0, 0], |e, n| {
                let [i, j] = [n % place[2], n / place[2]];
                [e[0].min(i), e[1].min(j), e[2].max(i + 1), e[3].max(j + 1)]
            });
            let [x0, y0, x1, y1] = if ends[2] == 0 { [0, 0, 1, 1] } else { ends };
            new = (y0..y1)
                .flat_map(|j| new[j * place[2] + x0..j * place[2] + x1].iter().copied())
                .collect();
            place = [place[0] + x0, place[1] + y0, x1 - x0, y1 - y0];
        }
        self.shores.write(place, &new);
        let part = shore_part(place);
        self.mark(part, false);
        (part, place.map(|v| v as u32), new)
    }

    /// Take all the shores just as they are told, for a test that needs a shore nearer a hex's middle than the board's own runs.
    #[cfg(test)]
    pub fn shores_as_told(&mut self, size: [usize; 2], texels: Vec<[u8; 4]>) {
        self.shores = Shores { size, texels };
        self.mark(shore_part([0, 0, size[0], size[1]]), false);
    }

    pub fn shore_size(&self) -> [u32; 2] {
        self.shores.size.map(|n| n as u32)
    }

    /// Open the bays that lie on the land, as the land round them, their roads and the shores are now. Returns the
    /// rectangles of shore that are new, each with its texels.
    pub fn open_bays(&mut self) -> Vec<([u32; 4], Vec<[u8; 4]>)> {
        if self.shores.texels.is_empty() {
            return vec![];
        }
        let Some(sight) = self.sight.take() else {
            return vec![];
        };
        let tiles: Vec<(u32, Wonder)> = (self.wonders.all(&sight))
            .filter(|w| wonders::bayed(w.1))
            .collect();
        let mut new = vec![];
        let gone: Vec<u32> = (self.bays.keys().copied())
            .filter(|t| !tiles.iter().any(|w| w.0 == *t))
            .collect();
        for tile in gone {
            let bay = self.bays.remove(&tile).unwrap();
            new.push((bay.place, bay.raw));
        }
        for (tile, wonder) in tiles {
            let bay = (self.bays.entry(tile))
                .or_insert_with(|| Bay::over(tile, sight.size[0], &self.shores));
            let roads = self.roads.get(tile as usize).copied().unwrap_or(0);
            new.push((bay.place, bay.opened((tile, wonder), &sight, roads)));
        }
        self.sight = Some(sight);
        new.retain(|(place, texels)| self.shores.read(*place) != *texels);
        for (place, texels) in &new {
            self.shores.write(*place, texels);
            for channel in self.channels.values_mut() {
                channel.told(*place, texels);
            }
            self.mark(shore_part(*place), false);
        }
        let places = new.into_iter();
        places.map(|(p, t)| (p.map(|v| v as u32), t)).collect()
    }

    /// Orient finished water wonders (`MaribDam`, `GrandCanal`) toward adjacent rivers or Coast/Ocean
    /// and carve short connecting channels into the shores. Returns any changed shore rectangles.
    pub fn open_channels(&mut self, landmarks: &[Landmark]) -> Vec<([u32; 4], Vec<[u8; 4]>)> {
        let Some(sight) = self.sight.take() else {
            self.facings.clear();
            return vec![];
        };
        let has_shores = !self.shores.texels.is_empty();
        let [w, h] = sight.size;
        let candidates: Vec<&Landmark> = landmarks
            .iter()
            .filter(|m| m.2 == 0 && landmarks::joins_water(m.1) && sight.tile(m.0).is_some())
            .collect();

        // Snapshot all rectangles that currently hold or may hold a channel before restoring raw
        // baselines, so overlapping patches from neighbouring wonders stay clean and idempotent.
        let mut places: BTreeSet<[usize; 4]> = BTreeSet::new();
        let mut before: Vec<([usize; 4], Vec<[u8; 4]>)> = vec![];
        if has_shores {
            for cut in self.channels.values() {
                places.insert(cut.place);
            }
            for mark in &candidates {
                places.insert(Bay::rect_for(mark.0, w, &self.shores, 50.));
            }
            for &place in &places {
                before.push((place, self.shores.read(place)));
            }
            // Restore every existing channel patch to its uncut baseline first, so any newly
            // added neighbouring wonder captures clean uncut `raw` texels free of neighbours' cuts.
            for cut in self.channels.values() {
                self.shores.write(cut.place, &cut.raw);
            }
        }

        let mut active: BTreeMap<u32, Facing> = BTreeMap::new();
        for mark in &candidates {
            let [cx, cy] = geom::center(mark.0 as i32 % w, mark.0 as i32 / w);
            let facing = if has_shores {
                let cut = self
                    .channels
                    .entry(mark.0)
                    .or_insert_with(|| Bay::over_radius(mark.0, w, &self.shores, 50.));
                landmarks::facing(&sight, mark, |dx, dy| {
                    let (wx, wy) = (cx + dx, cy + dy);
                    let (col, row) = geom::tile_at(wx, wy);
                    if !(0..w).contains(&col)
                        || !(0..h).contains(&row)
                        || sight.tile((row * w + col) as u32).is_none()
                    {
                        return None;
                    }
                    cut.raw_at(wx, wy)
                })
            } else {
                landmarks::facing(&sight, mark, |_, _| None)
            };
            if let Some(facing) = facing {
                active.insert(mark.0, facing);
            }
        }

        let mut dirty = vec![];
        if has_shores {
            self.channels.retain(|t, _| active.contains_key(t));
            // Carve every active wonder's channels into the shared restored `self.shores` so
            // overlapping neighbour patches preserve both channels cleanly.
            for (&tile, facing) in &active {
                if let Some(cut) = self.channels.get(&tile) {
                    cut.carve_into(&mut self.shores, tile, &sight, &facing.channels);
                }
            }
            for (place, prev) in before {
                let now = self.shores.read(place);
                if now != prev {
                    self.mark(shore_part(place), false);
                    dirty.push((place.map(|v| v as u32), now));
                }
            }
        }

        self.facings = active;
        self.sight = Some(sight);
        dirty
    }

    /// Clockwise rotation (radians) of the landmark standing on `tile`, or `0.` if unrotated.
    pub fn landmark_turn(&self, tile: u32) -> f32 {
        self.facings.get(&tile).map_or(0., |f| f.turn)
    }

    /// Take the roads: a wonder's bridge or approach may move with them.
    pub fn pave(&mut self, roads: &[u8]) {
        let old = std::mem::replace(&mut self.roads, roads.to_vec());
        let w = self.width();
        let bits = |all: &[u8], tile: u32| all.get(tile as usize).copied().unwrap_or(0);
        let sight = self.sight.take();
        for (tile, _) in sight
            .iter()
            .flat_map(|s| self.wonders.all(s))
            .collect::<Vec<_>>()
        {
            if bits(&old, tile) != bits(roads, tile) {
                self.mark(around(tile, w, NEAR), true);
            }
        }
        // A foot that runs out over a hex makes way for its road.
        let feet = self.hills.keys().chain(self.mountains.keys()).copied();
        for tile in feet.collect::<BTreeSet<_>>() {
            if bits(&old, tile) != bits(roads, tile) {
                self.mark(around(tile, w, NEAR), true);
            }
        }
        self.sight = sight;
    }

    /// Level the ground of these hexes, and give back what other ground was levelled before.
    pub fn settle(&mut self, mut yards: BTreeMap<u32, Yard>) -> Vec<Rect> {
        yards.retain(|t, _| self.sight.as_ref().is_some_and(|s| s.tile(*t).is_some()));
        let mut moved: BTreeSet<u32> = self.level.keys().copied().collect();
        moved.extend(yards.keys());
        moved.retain(|t| self.level.get(t).map(|l| &l.0) != yards.get(t));
        yards.retain(|t, _| moved.contains(t));
        let old = moved.iter().filter_map(|t| self.level.remove(t));
        let mut parts: Vec<Rect> = old.map(|(yard, _)| yard.part()).collect();
        parts.extend(yards.values().map(Yard::part));
        self.level
            .extend(yards.into_iter().map(|(t, yard)| (t, (yard, f32::NAN))));
        parts.iter().for_each(|&p| self.mark(p, false));
        parts
    }

    fn chunks(&self) -> [usize; 2] {
        self.grid.map(|n| n.div_ceil(CHUNK))
    }

    fn mark(&mut self, part: Rect, natural: bool) {
        let [across, down] = self.chunks();
        let cell = |v: f32| ((v + MARGIN).max(0.) as usize) / CHUNK;
        for y in cell(part[1])..=cell(part[3]) {
            for x in cell(part[0])..=cell(part[2]) {
                if x < across && y < down {
                    self.moved.insert(y * across + x);
                    if natural {
                        self.stale.insert(y * across + x);
                    }
                }
            }
        }
    }

    /// The samples of one square: its left, top, right and bottom.
    fn square(&self, chunk: usize) -> [usize; 4] {
        let across = self.chunks()[0];
        let [x, y] = [chunk % across * CHUNK, chunk / across * CHUNK];
        [
            x,
            y,
            (x + CHUNK).min(self.grid[0]),
            (y + CHUNK).min(self.grid[1]),
        ]
    }

    /// Whether [`Self::raise`] has nothing left to do.
    pub fn raised(&self) -> bool {
        self.stale.is_empty() && self.moved.is_empty()
    }

    /// Work out what has changed, at most so many squares of it. Returns the rectangles of samples that are new: left, top,
    /// width and height. However many calls it takes, the land ends the same.
    pub fn raise(&mut self, most: usize) -> Vec<[usize; 4]> {
        let Some(sight) = self.sight.take() else {
            return vec![];
        };
        let mut left = most;
        while left > 0
            && let Some(c) = self.stale.pop_first()
        {
            left -= 1;
            self.risen = true;
            let square @ [x0, y0, x1, y1] = self.square(c);
            let near = self.nearby(&sight, square.map(|v| v as f32 - MARGIN));
            // Beyond the known land there is nothing to tell.
            let new = if near.known {
                natural_square(&near, [x0, y0])
            } else {
                [(OPEN, 0); CHUNK * CHUNK]
            };
            for (j, row) in (y0..y1).zip(new.as_chunks::<CHUNK>().0) {
                let at = j * self.grid[0];
                self.natural[at + x0..at + x1].copy_from_slice(&row[..x1 - x0]);
            }
        }
        // Whatever is level takes its height from the land round it, so that has to be there first.
        if !self.stale.is_empty() {
            self.sight = Some(sight);
            return vec![];
        }
        let mut level = std::mem::take(&mut self.level);
        let risen = std::mem::take(&mut self.risen);
        for (yard, high) in level.values_mut().filter(|l| risen || l.1.is_nan()) {
            let new = yard.high(|x, y| {
                let [i, j] = [x, y].map(|v| (v + MARGIN).max(0.) as usize);
                self.natural[j.min(self.grid[1] - 1) * self.grid[0] + i.min(self.grid[0] - 1)].0
            });
            if new != *high {
                *high = new;
                self.mark(yard.part(), false);
            }
        }
        let mut fresh: Vec<[usize; 4]> = Vec::new();
        let yards: Vec<_> = level
            .values()
            .map(|(y, high)| (y.part(), y, *high))
            .collect();
        while left > 0
            && let Some(c) = self.moved.pop_first()
        {
            left -= 1;
            let [x0, y0, x1, y1] = self.square(c);
            let part = [x0, y0, x1, y1].map(|v| v as f32 - MARGIN);
            let meets =
                |r: &Rect| r[0] < part[2] && r[2] > part[0] && r[1] < part[3] && r[3] > part[1];
            let yards: Vec<_> = (yards.iter().filter(|y| meets(&y.0)))
                .map(|(_, yard, high)| (*yard, *high, yard.near(part)))
                .collect();
            // Most squares have no unknown land by them and no water, and need not ask at every sample.
            let (known, unknown) = around_known(&sight, part);
            let wet = known && !self.shores.dry(part);
            self.lower(&sight, [x0, y0, x1, y1], &yards, unknown, wet);
            self.reefs(&sight, [x0, y0, x1, y1]);
            // Squares side by side go to the graphics card as one.
            match fresh.last_mut() {
                Some(r) if r[1] == y0 && r[0] + r[2] == x0 => r[2] += x1 - x0,
                _ => fresh.push([x0, y0, x1 - x0, y1 - y0]),
            }
        }
        (self.level, self.sight) = (level, Some(sight));
        fresh
    }

    /// Bring one square down to the yards on it, and to its water. `unknown` says whether any land by it is unknown, and `wet`
    /// whether water can come near it. On its own for the reason [`natural_square`] is.
    #[inline(never)]
    fn lower(
        &mut self,
        sight: &Sight,
        [x0, y0, x1, y1]: [usize; 4],
        yards: &[(&Yard, f32, Vec<[f32; 2]>)],
        unknown: bool,
        wet: bool,
    ) {
        let [w, h] = sight.size;
        for j in y0..y1 {
            let y = j as f32 + 0.5 - MARGIN;
            let mut row = [(0., 0.); CHUNK];
            let natural = &self.natural[j * self.grid[0] + x0..][..x1 - x0];
            for (out, (z, rock)) in row.iter_mut().zip(natural) {
                *out = (*z, f32::from(*rock));
            }
            for (yard, level, near) in yards {
                let near = yard.reaching(near, y);
                if near.is_empty() {
                    continue;
                }
                for (i, (z, rock)) in (x0..x1).zip(&mut row) {
                    let x = i as f32 + 0.5 - MARGIN;
                    let mut m = yard.at(near, x, y);
                    if let Some([a, b]) = yard.clear.filter(|_| m > 0.) {
                        m *= smooth(11., 17., from_units([x - a, y - b])[0]);
                    }
                    *z += (level - *z) * m;
                    *rock *= 1. - m;
                }
            }
            for (i, (mut z, mut rock)) in (x0..x1).zip(row) {
                let x = i as f32 + 0.5 - MARGIN;
                let at = j * self.grid[0] + i;
                if !wet {
                    // Added up as below, or water under unknown land would show in the last bit.
                    self.z[at] = SEA + (z - SEA);
                    self.rock[at] = rock as u8;
                    continue;
                }
                // The slopes seen from far off reach a little past the known land. What they find there is always the
                // same, whatever lies under it.
                let known = |(dx, dy): (f32, f32)| {
                    let (col, row) = geom::tile_at(x + dx, y + dy);
                    (0..w).contains(&col)
                        && (0..h).contains(&row)
                        && sight.tile((row * w + col) as u32).is_some()
                };
                let shore = !unknown
                    || [(0., 0.), (1.5, 0.), (-1.5, 0.), (0., 1.5), (0., -1.5)]
                        .into_iter()
                        .any(known);
                let [inland, river, source] = if shore { self.shores.at(x, y) } else { DRY };
                let mountain = || {
                    let (col, row) = geom::tile_at(x, y);
                    let on = sight.tile((row * w + col) as u32);
                    matches!(on, Some((Terrain::Mountains, ..)))
                };
                // All land comes down to the banks of a river. Where one springs inside a mountain, its walls stay bare stone.
                let bank = 1. - smooth(1.6, 7.2, river);
                let mut wall = smooth(5., 11., z - BANK) * rock.min(STONE);
                if bank == 0. || wall == 0. || !mountain() {
                    wall = 0.;
                }
                rock += (wall - rock) * bank;
                z += (BANK - z) * bank;
                z += (WATER - z) * (1. - smooth(-0.4, 0.4, river));
                // It comes out between rocks.
                if source > 0. && (0.3..8.).contains(&river) && springs(sight, x, y) {
                    let lump = swell(x / 4.2, y / 4.2, 77);
                    let near = source * smooth(0.3, 1.1, river) * (1. - smooth(4., 8., river));
                    let up = near * smooth(0., 0.14, lump);
                    z += up * (1.6 + 9. * lump);
                    // On a mountain they are bare, or the lowest of them would be white. On a Hill the paint takes its stone from this.
                    let most = if mountain() { STONE } else { 255. };
                    rock = rock.max(most * smooth(0.25, 0.5, up));
                }
                let crag = match (-7. ..9.).contains(&inland) {
                    true => self.crag(sight, x, y),
                    false => 0.,
                };
                // A river comes down to the sea over a longer way, or the drop at its mouth would shade its own water.
                let eased = 8. * (1. - smooth(-0.4, 7.2, river));
                z = SEA + (z - SEA) * smooth(-1.5, 7. - 3.6 * crag + eased, inland);
                if crag > 0. {
                    // As a cliff approaches a beach, pull its seaward toe back into the bank and lower it
                    // smoothly into stepped ledges and loose boulders instead of ending at an upright cut.
                    let pull = 3.8 * (1. - smooth(0.2, 0.9, crag));
                    let raw = super::cliff::shore(x, y, inland - pull) * smooth(3., 8., river);
                    let cliff = raw * crag * crag;
                    let proud = (SEA + cliff - z).max(0.);
                    z = z.max(SEA + cliff);
                    let break_up = 0.25 * swell(x / 8., y / 8., 95);
                    let exposed = smooth(0.22, 1.35, cliff)
                        * smooth(0.16, 0.76, crag + break_up)
                        * (1. - 0.85 * smooth(2.5, 7.2, inland) * (1. - smooth(0.15, 1.4, proud)));
                    rock = rock.max(STONE * exposed);
                }
                self.z[at] = z;
                self.rock[at] = rock as u8;
            }
        }
    }

    /// How much of the land round a place on the shore is hills or mountains, which meet the sea in rock. A new hex changes
    /// nothing further off than [`FAR`].
    fn crag(&self, sight: &Sight, x: f32, y: f32) -> f32 {
        let [w, h] = sight.size;
        let (mut high, mut low, mut clear) = (0., 0., 1f32);
        let row = (y / geom::ROW_H).floor() as i32;
        for r in (row..=row + 1).filter(|r| (0..h).contains(r)) {
            let col = (x / geom::HEX_W - 0.5 * (r & 1) as f32).floor() as i32;
            for c in (col..=col + 1).filter(|c| (0..w).contains(c)) {
                let tile = (r * w + c) as u32;
                let Some((terrain, ..)) = sight.tile(tile) else {
                    continue;
                };
                let [a, b] = geom::center(c, r);
                let dist = (x - a).hypot(y - b);
                let wonder = self.wonders.on(sight, tile).is_some();
                if wonder {
                    // Nothing comes up through a wonder.
                    clear = clear.min(smooth(36., 46., dist));
                }
                if matches!(terrain, Terrain::Ocean | Terrain::Coast) || dist >= 53.5 {
                    continue;
                }
                let share = 1. - smooth(16., 53.5, dist);
                let rises = matches!(terrain, Terrain::Hills | Terrain::Mountains);
                if rises && !wonder {
                    high += share;
                } else {
                    low += share;
                }
            }
        }
        if high == 0. {
            return 0.;
        }
        // Keep full cliffs along continuous hill/mountain coasts while tapering broadly into adjacent low land.
        let edge = (high * low * 4.).min(1.);
        let drift =
            (0.16 * swell(x / 16., y / 16., 93) + 0.08 * swell(x / 6.5, y / 6.5, 94)) * edge;
        clear * smooth(0.08, 0.68, high - 0.30 * low + drift)
    }

    /// Raise what stands out of the sea on the reefs and in the bays of a square.
    fn reefs(&mut self, sight: &Sight, [x0, y0, x1, y1]: [usize; 4]) {
        for &(tile, _) in &sight.wonders {
            let Some(wonder) = self
                .wonders
                .on(sight, tile)
                .filter(|&k| self.wonders.wet(k))
            else {
                continue;
            };
            let [cx, cy] = geom::center(tile as i32 % sight.size[0], tile as i32 / sight.size[0]);
            let roads = self.roads.get(tile as usize).copied().unwrap_or(0);
            for j in y0..y1 {
                for i in x0..x1 {
                    let at = [i as f32 + 0.5 - MARGIN - cx, j as f32 + 0.5 - MARGIN - cy];
                    let share = wonders::share(at);
                    if share > 0. {
                        let z = &mut self.z[j * self.grid[0] + i];
                        *z = z.max(SEA + share * self.wonders.with(wonder, at, roads));
                    }
                }
            }
        }
    }

    /// The land that shapes a part of the map.
    fn nearby(&self, sight: &Sight, [x0, y0, x1, y1]: Rect) -> Near<'_> {
        let [w, h] = sight.size;
        let mut near = Near::default();
        let row = |y: f32| (y / geom::ROW_H) as i32;
        let col = |x: f32| (x / geom::HEX_W) as i32;
        for r in row(y0 - NEAR).max(0)..=(row(y1 + NEAR) + 1).min(h - 1) {
            for c in (col(x0 - NEAR) - 1).max(0)..=(col(x1 + NEAR) + 1).min(w - 1) {
                let at = geom::center(c, r);
                let across = (x0 - NEAR..x1 + NEAR).contains(&at[0]);
                let down = (y0 - NEAR..y1 + NEAR).contains(&at[1]);
                let tile = (r * w + c) as u32;
                if !across || !down {
                    continue;
                }
                // The foot of a known mountain runs on under unknown land, or its slope would drop where that begins.
                let mountain = self.mountains.get(&tile);
                let roads = self.roads.get(tile as usize).copied().unwrap_or(0);
                near.mountains.extend(mountain.map(|m| ((c, r), m, roads)));
                if sight.tile(tile).is_none() {
                    continue;
                }
                near.known = true;
                near.hills
                    .extend(self.hills.get(&tile).map(|hill| ((c, r), hill, roads)));
                let wonder = self.wonders.on(sight, tile);
                near.wonders
                    .extend(wonder.map(|k| (at, k, roads, &self.wonders)));
            }
        }
        near
    }

    pub fn sample(&self, i: usize, j: usize) -> f32 {
        self.z[j.min(self.grid[1] - 1) * self.grid[0] + i.min(self.grid[0] - 1)]
    }

    /// The way the ground faces, then its rock, each from 0 to 255: every sample of a part of the grid, row by row.
    pub fn lay(&self, [x, y, w, h]: [usize; 4]) -> Vec<[u8; 4]> {
        let [across, down] = self.grid;
        let mut out = Vec::with_capacity(w * h);
        for j in y..y + h {
            let row = |j: usize| &self.z[j * across..][..across];
            let (above, here, below) =
                (row(j.saturating_sub(1)), row(j), row((j + 1).min(down - 1)));
            let rock = &self.rock[j * across..][..across];
            out.extend((x..x + w).map(|i| {
                let dx = (here[(i + 1).min(across - 1)] - here[i.saturating_sub(1)]) / 2.;
                let dy = (below[i] - above[i]) / 2.;
                let long = (1. + dx * dx + dy * dy).sqrt();
                // Rounded by hand: a browser has no instruction for it, and these are never less than 0.
                let byte = |v: f32| {
                    let v = 127.5 + 127.5 * v / long;
                    let whole = v as u8;
                    whole + u8::from(v - f32::from(whole) >= 0.5)
                };
                [byte(-dx), byte(-dy), byte(1.), rock[i]]
            }));
        }
        out
    }

    /// How high a flat base so wide stands: on the highest ground under it, so that none hides its rim.
    pub fn under(&self, x: f32, y: f32, wide: f32) -> f32 {
        let turns = (0..16).map(|k| (k as f32 * std::f32::consts::FRAC_PI_8).sin_cos());
        turns
            .flat_map(|(s, c)| {
                [0.25, 0.5, 0.75, 1.].map(|r| self.at(x + r * wide * c, y + r * wide * s))
            })
            .fold(self.at(x, y), f32::max)
    }

    /// The height of the drawn ground. Land the seat does not know lies under the fog of war, at 0.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let (col, row) = geom::tile_at(x, y);
        if self.known(col, row).is_none() {
            return 0.;
        }
        let (u, v) = (x + MARGIN - 0.5, y + MARGIN - 0.5);
        let (i, j) = (u as usize, v as usize);
        let line = |j| self.sample(i, j) + (self.sample(i + 1, j) - self.sample(i, j)) * u.fract();
        line(j) + (line(j + 1) - line(j)) * v.fract()
    }

    /// How far a place lies from the nearest river, less than 0 in the water.
    pub fn river_from(&self, x: f32, y: f32) -> f32 {
        self.shores.at(x, y)[1]
    }

    /// How far a place lies from the nearest water, sea or river, less than 0 in it.
    pub fn dry(&self, x: f32, y: f32) -> f32 {
        let [inland, river, _] = self.shores.at(x, y);
        inland.min(river)
    }

    /// How far inland a place lies, less than 0 in the sea.
    pub fn inland(&self, x: f32, y: f32) -> f32 {
        self.shores.at(x, y)[0]
    }

    /// How far a place lies from the sand of a beach, less than 0 on it: the line that `beached` in water.wgsl paints, as it is close
    /// by. Its rocky stretches, where sand is narrow, are told apart only where no desert is near (`desert`).
    pub fn off_sand(&self, x: f32, y: f32, desert: bool) -> f32 {
        let inland = self.inland(x, y);
        if inland >= 15.75 {
            return inland;
        }
        let rocky = match desert {
            true => 0.,
            false => smooth(
                0.08,
                0.34,
                grain(y + 3., x + 151., 0.011) + 0.08 * grain(x, y, 0.06),
            ),
        };
        let wide = (5.6 + 19. * grain(x + 40., y + 9., 0.013)).max(1.5);
        let wide = wide + (1.6 - wide) * rocky;
        let ragged = 2.2 * grain(x, y, 0.21) + 1.1 * grain(x, y, 0.8);
        // The wash runs up over low land wherever it is.
        (inland + ragged - wide).min(inland - 4.7)
    }

    /// Whether grass grows here: dry land, clear of the water, and no bare rock.
    pub fn grassy(&self, x: f32, y: f32) -> bool {
        let [inland, river, _] = self.shores.at(x, y);
        let (i, j) = ((x + MARGIN) as usize, (y + MARGIN) as usize);
        let rock = self.rock.get(j * self.grid[0] + i);
        inland > 4. && river > 2.8 && rock.is_some_and(|&r| r < 20)
    }

    /// Whether a mountain stands on this hex or runs out into it.
    pub fn mountainous(&self, tile: u32) -> bool {
        self.mountains.contains_key(&tile)
    }

    pub fn known(&self, col: i32, row: i32) -> Option<super::packets::Known> {
        let sight = self.sight.as_ref()?;
        let [w, h] = sight.size;
        let on = (0..w).contains(&col) && (0..h).contains(&row);
        on.then(|| sight.tile((row * w + col) as u32)).flatten()
    }
}

/// The hills, mountains and wonders near a part of the map, and whether the seat knows any land there.
#[derive(Default)]
struct Near<'a> {
    known: bool,
    /// Each with the roads of its hex.
    hills: Vec<((i32, i32), &'a Hill, u8)>,
    mountains: Vec<((i32, i32), &'a Mountains, u8)>,
    /// Each with its middle and its roads.
    wonders: Vec<([f32; 2], usize, u8, &'a Shapes)>,
}

/// The land of one square before any shore, river or town. A browser runs a function in slow code until it has been called
/// a few times, so the work of a whole map must not be one call.
#[inline(never)]
fn natural_square(near: &Near, [x0, y0]: [usize; 2]) -> [(f32, u8); CHUNK * CHUNK] {
    std::array::from_fn(|k| {
        let at = [x0 + k % CHUNK, y0 + k / CHUNK].map(|v| v as f32 + 0.5 - MARGIN);
        let [z, rock] = natural(near, at[0], at[1]);
        (z, (rock * 255.) as u8)
    })
}

/// The land before any shore, river or town.
fn natural(near: &Near, x: f32, y: f32) -> [f32; 2] {
    let [mut z, mut rock] = risen(near, x, y);
    for ([cx, cy], wonder, roads, shapes) in near.wonders.iter().filter(|w| !w.3.wet(w.1)) {
        let at = [x - cx, y - cy];
        let share = wonders::share(at);
        if share > 0. {
            z += (OPEN + shapes.with(*wonder, at, *roads) - z) * share;
            // Where its own paint covers all of the ground, no border tints it.
            if wonders::painted(at) {
                rock = 0.5;
            }
        }
    }
    [z, rock]
}

/// Open ground, and the hills and mountains on it.
fn risen(near: &Near, x: f32, y: f32) -> [f32; 2] {
    let roll = 0.6 * swell(x * 0.021, y * 0.021, 5) + 0.3 * swell(x * 0.055, y * 0.055, 6);
    let mut flat = 4.3 + 3.4 * (roll + 0.1 * swell(x * 0.17, y * 0.17, 7));
    // A natural wonder stands on level ground, and the land round it comes level on its way there. Otherwise a step shows
    // all round its hex.
    for ([cx, cy], ..) in near.wonders.iter().filter(|w| !w.3.wet(w.1)) {
        let uneven = 0.06 * swell(x * 0.13, y * 0.13, 8);
        flat += (OPEN - flat) * wonders::level([x - cx, y - cy], uneven);
    }
    if near.hills.is_empty() && near.mountains.is_empty() {
        return [flat, 0.];
    }
    let mut z = flat;
    let here = geom::tile_at(x, y);
    let hill = near.hills.iter().find(|h| h.0 == here);
    let mountains = near.mountains.iter().find(|m| m.0 == here);
    let (col, row) = here;
    let middle = geom::center(col, row);
    let at = [x, y];
    let mut bared = 0.;
    if let Some(&(_, hill, roads)) = hill {
        let clear = match hill.own() {
            true => 1.,
            false => clear_of(middle, roads, |to| hill.beside(to), at),
        };
        let [high, stone] = hill.at(x, y);
        z += clear * high;
        // Under where snow would begin (`crag` in crag.wgsl).
        bared = 0.42 * clear * stone;
    }
    let Some(&(_, [range, lone], roads)) = mountains else {
        return [z, bared];
    };
    let rise = range.as_ref().map_or(Rise::default(), |m| m.at(at));
    // A hill leans into the mountain beside it: its slope stays up on that side. On the edge they share it is at nothing.
    z += 6. * rise.near * smooth(0., 4., z - flat);
    z = run_into(z, flat, rise.high);
    let [lone_high, lone_rock] = lone.as_ref().map_or([0.; 2], |m| {
        let rise = m.lone_at(at);
        let clear = match m.own {
            true => 1.,
            false => clear_of(middle, roads, |to| m.stands_at(to), at),
        };
        [clear * rise.high, clear * (rise.rock + rise.snow)]
    });
    let Some((_, hill, _)) = hill.filter(|h| h.1.own()) else {
        let rock = (rise.rock + rise.snow).max(lone_rock);
        return [run_into(z, flat, lone_high), bared.max(rock / 2.)];
    };
    // A ridge runs down from the mountain to the top of the hill, with stone on the mountain's side.
    let ridge = (range.as_ref()).map(|m| m.shoulder(at, z - flat, hill.level()));
    let [more, stone] = ridge.unwrap_or_default();
    // A Hill beside a lone mountain keeps its own ground.
    [run_into(z + more, flat, lone_high), bared.max(stone / 2.)]
}

/// The land at `z` where a mountain stands `high` over the flat: the higher of the two, one running into the other.
fn run_into(z: f32, flat: f32, high: f32) -> f32 {
    let foot = flat + high;
    let soft = 7. * smooth(1., 9., z - flat) * smooth(0., 4., high);
    let share = (0.5 + 0.5 * (foot - z) / soft.max(1e-3)).clamp(0., 1.);
    z + (foot - z) * share + soft * share * (1. - share)
}

/// How much of a foot from the hex beside may lie on this one, from 0 to 1. It keeps off the middle, where pieces, towns, works
/// and deposits have their place, and off a road, unless that leads to one of those `beside`, and is whole on the hex's sides.
fn clear_of(
    [cx, cy]: [f32; 2],
    roads: u8,
    beside: impl Fn([f32; 2]) -> bool,
    [x, y]: [f32; 2],
) -> f32 {
    let (dx, dy) = (x - cx, y - cy);
    let [far, out] = from_units([dx, dy]);
    let (past, left) = ((far - 9.).max(0.), (1. - out) * geom::HEX_W / 2.);
    let mut clear = smooth(0., 1., past / (past + left).max(1e-3));
    for e in (0..6).filter(|&e| roads >> e & 1 == 1) {
        let (s, c) = (e as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        if beside([cx + geom::HEX_W * c, cy + geom::HEX_W * s]) {
            continue;
        }
        let along = (dx * c + dy * s).clamp(0., geom::HEX_W / 2.);
        clear *= smooth(4., 12., (dx - along * c).hypot(dy - along * s));
    }
    clear
}

/// The look of every Hill and Mountain the seat knows: the one that stands on its ground (`ON`). Hills that lie together all have
/// the one that suits most of them, and of two that suit as many the first.
fn looks(
    sight: &Sight,
    hill: &impl Fn(usize) -> bool,
    peak: &impl Fn(usize) -> bool,
) -> BTreeMap<u32, u8> {
    let look = |i: usize| open_ground(sight, i as u32).map_or(0, |ground| ON[ground]);
    let all = 0..sight.tiles.len();
    let mut looks: BTreeMap<u32, u8> = (all.clone().filter(|&i| peak(i)))
        .map(|i| (i as u32, look(i)))
        .collect();
    let [w, h] = sight.size;
    for first in all.filter(|&i| hill(i)) {
        if looks.contains_key(&(first as u32)) {
            continue;
        }
        let mut group = vec![first];
        looks.insert(first as u32, 0);
        let mut k = 0;
        while k < group.len() {
            let here = group[k];
            for next in (0..6).filter_map(|e| noise::neighbor_index(here, e, w, h)) {
                if hill(next) && looks.insert(next as u32, 0).is_none() {
                    group.push(next);
                }
            }
            k += 1;
        }
        let mut votes = [0; KINDS];
        for &i in &group {
            votes[usize::from(look(i))] += 1;
        }
        let most = (0..KINDS as u8)
            .rev()
            .max_by_key(|&k| votes[usize::from(k)]);
        looks.extend(group.into_iter().map(|i| (i as u32, most.unwrap_or(0))));
    }
    looks
}

/// The painted ground a wood, a hill or a mountain stands on: what most of its explored neighbours lie on.
pub fn open_ground(sight: &Sight, tile: u32) -> Option<usize> {
    use Terrain::*;
    let layer = |t| {
        [Plains, Grassland, Desert, Tundra]
            .iter()
            .position(|l| *l == t)
    };
    let (terrain, ..) = sight.tile(tile)?;
    if matches!(terrain, Ocean | Coast) {
        return None;
    }
    layer(terrain).or_else(|| {
        let [w, h] = sight.size;
        let mut votes = [0; 4];
        votes[1] = 1;
        for e in 0..6 {
            let next = noise::neighbor_index(tile as usize, e, w, h);
            let ground = next.and_then(|n| layer(sight.tile(n as u32)?.0));
            if let Some(k) = ground {
                votes[k] += 2;
            }
        }
        (0..4).max_by_key(|&k| (votes[k], k == 1))
    })
}

/// Whether any land by a part of the map is known, and whether any is not.
fn around_known(sight: &Sight, [x0, y0, x1, y1]: Rect) -> (bool, bool) {
    let [w, h] = sight.size;
    let (mut known, mut unknown) = (false, false);
    // Every place in the part, and a little past it, lies in a hex whose middle is this near.
    let near = geom::HEX_SIZE + 2.;
    for row in ((y0 - near) / geom::ROW_H).floor() as i32..=((y1 + near) / geom::ROW_H) as i32 {
        for col in
            ((x0 - near) / geom::HEX_W).floor() as i32 - 1..=((x1 + near) / geom::HEX_W) as i32
        {
            let on = (0..w).contains(&col) && (0..h).contains(&row);
            let tile = on.then(|| sight.tile((row * w + col) as u32)).flatten();
            known |= tile.is_some();
            unknown |= tile.is_none();
        }
    }
    (known, unknown)
}

/// Whether a river that is thin here starts here: beside high ground, and with no unknown land for it to come from.
fn springs(sight: &Sight, x: f32, y: f32) -> bool {
    let [w, h] = sight.size;
    let mut high = false;
    for (dx, dy) in [(0., 0.), (16., 0.), (-16., 0.), (0., 16.), (0., -16.)] {
        let (col, row) = geom::tile_at(x + dx, y + dy);
        if !(0..w).contains(&col) || !(0..h).contains(&row) {
            continue;
        }
        let Some((terrain, ..)) = sight.tile((row * w + col) as u32) else {
            return false;
        };
        high |= matches!(terrain, Terrain::Hills | Terrain::Mountains);
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::types::PlayerId;

    fn sight(size: [i32; 2], land: impl Fn(i32, i32) -> Option<Terrain>) -> Sight {
        let tiles = (0..size[0] * size[1])
            .map(|i| land(i % size[0], i / size[0]).map(|t| (t, true, 0)))
            .collect();
        Sight {
            format: 1,
            seat: PlayerId(0),
            size,
            tiles,
            wonders: vec![],
            resources: vec![],
        }
    }

    fn raised(s: Sight) -> Land {
        let mut land = Land::default();
        land.see(s);
        land.raise(usize::MAX);
        land
    }

    #[test]
    fn hills_and_mountains_stand_over_the_plain_and_unknown_land_lies_at_nothing() {
        let on = |ground: Terrain| {
            raised(sight([6, 5], move |c, r| match (c, r) {
                (1, 2) => Some(Terrain::Hills),
                (3, 2) => Some(Terrain::Mountains),
                (5, _) => None,
                _ => Some(ground),
            }))
        };
        let land = on(Terrain::Plains);
        let top = |c, r| {
            let [x, y] = geom::center(c, r);
            (0..900)
                .map(|k| land.at(x + (k % 30) as f32 - 15., y + (k / 30) as f32 - 15.))
                .fold(0., f32::max)
        };
        assert!((2.0..7.).contains(&top(0, 0)));
        assert!((9. ..24.).contains(&top(1, 2)));
        assert!((30. ..72.).contains(&top(3, 2)));
        let peak_rock = |land: &Land, c, r, far: usize| {
            let [x, y] = geom::center(c, r);
            (0..4 * far * far)
                .map(|k| {
                    let i = (x + (k % (2 * far)) as f32 - far as f32 + MARGIN) as usize;
                    let j = (y + (k / (2 * far)) as f32 - far as f32 + MARGIN) as usize;
                    land.lay([i, j, 1, 1])[0][3]
                })
                .max()
                .unwrap_or(0)
        };
        // On dry land a Hill has bare ledges, but only down its side and never so much as a mountain. On any other its own
        // ground covers all of it.
        assert_eq!(peak_rock(&land, 1, 2, 6), 0, "a hill's top is bare");
        let ledge = peak_rock(&land, 1, 2, 30);
        assert!((60..=108).contains(&ledge), "{ledge}");
        assert!(peak_rock(&land, 3, 2, 15) > 112, "a mountain lost its rock");
        let green = on(Terrain::Grassland);
        assert_eq!(peak_rock(&green, 1, 2, 30), 0, "a green hill is bare");
        let [x, y] = geom::center(5, 2);
        assert_eq!(land.at(x, y), 0.);
        assert_eq!(land.at(-400., 9000.), 0.);
    }

    #[test]
    fn a_change_works_out_the_same_land_as_starting_afresh() {
        let before = |c: i32, r: i32| {
            (c < 4).then_some(if (c + r) % 3 == 0 {
                Terrain::Hills
            } else {
                Terrain::Plains
            })
        };
        let after = |c: i32, r: i32| {
            let t = if (c, r) == (4, 2) {
                Some(Terrain::Mountains)
            } else {
                before(c, r)
            };
            t.filter(|_| (c, r) != (0, 0))
        };
        let mut land = raised(sight([7, 6], before));
        let pit = |at: [[f32; 2]; 1]| {
            let [x, y] = geom::center(3, 2);
            Yard {
                middles: at.map(|[a, b]| [x + a, y + b]).to_vec(),
                reach: [3., 11.],
                least: 0.,
                clear: None,
            }
        };
        let yards = || BTreeMap::from([(9, Yard::town(9, 7)), (17, pit([[20., 8.]]))]);
        let (changed, another) = land.see(sight([7, 6], after));
        assert_eq!((changed.len(), another), (2, false));
        land.settle(BTreeMap::from([
            (9, Yard::town(9, 7)),
            (17, pit([[0., -24.]])),
        ]));
        land.settle(yards());
        land.raise(usize::MAX);
        let mut fresh = Land::default();
        fresh.see(sight([7, 6], after));
        fresh.settle(yards());
        fresh.raise(usize::MAX);
        for r in 0..6 {
            for c in 0..7 {
                let [x, y] = geom::center(c, r);
                for (dx, dy) in [(0., 0.), (20., 7.), (-25., 11.), (3., -30.)] {
                    assert_eq!(land.at(x + dx, y + dy), fresh.at(x + dx, y + dy), "{c} {r}");
                }
            }
        }
        assert!(land.see(sight([7, 6], after)).0.is_empty());
    }

    /// Every height and stone of a map, and the look of every hill and mountain.
    fn look(land: &Land) -> (Vec<f32>, Vec<u8>, BTreeMap<u32, u8>) {
        (land.z.clone(), land.rock.clone(), land.looks.clone())
    }

    #[test]
    fn a_mountain_becomes_part_of_a_range_only_when_the_other_is_found() {
        use Terrain::*;
        // Two mountains side by side, another two hexes off, and a Hill beside each. The seat first knows only one of the two.
        let real = |c: i32, r: i32| match (c, r) {
            (3, 3) | (4, 3) | (6, 3) => Mountains,
            (3, 4) | (5, 2) => Hills,
            _ => Plains,
        };
        let hidden = |c, r| (c, r) == (4, 3) || c > 6;
        let seen = |all: bool, other: Terrain| {
            sight([10, 7], move |c, r| {
                let truth = if (c, r) == (4, 3) { other } else { real(c, r) };
                (all || !hidden(c, r)).then_some(truth)
            })
        };
        let mut land = raised(seen(false, Mountains));
        let tile = |c: u32, r: u32| r * 10 + c;
        let lone = |land: &Land, t| {
            let of = land.mountains.get(&t);
            of.is_some_and(|[_, lone]| lone.as_ref().is_some_and(|m| m.own))
        };
        assert!(lone(&land, tile(3, 3)) && lone(&land, tile(6, 3)));
        assert!(!lone(&land, tile(4, 3)));
        // Whatever lies there, the map before it is found is the same.
        assert!(look(&land) == look(&raised(seen(false, Plains))));
        let known_flat = raised(seen(true, Plains));
        assert!(lone(&known_flat, tile(3, 3)));
        // Found, it and the first are a range, and the third still stands alone.
        land.see(seen(true, Mountains));
        land.raise(usize::MAX);
        assert!(!lone(&land, tile(3, 3)) && !lone(&land, tile(4, 3)));
        assert!(lone(&land, tile(6, 3)));
        assert!(look(&land) == look(&raised(seen(true, Mountains))));
        assert!(look(&land).0 != look(&known_flat).0);
        // And the other way round.
        land.see(seen(true, Plains));
        land.raise(usize::MAX);
        assert!(look(&land) == look(&known_flat));
    }

    #[test]
    fn a_range_takes_another_kind_only_while_nobody_looks() {
        use super::kinds::{BROWN, HIGH};
        // A range of eleven, of which the seat first knows three mountains.
        let seen = |far: i32| {
            sight([16, 9], move |c, r| {
                let land = match (c, r) {
                    (3..=13, 4) => Terrain::Mountains,
                    _ => Terrain::Plains,
                };
                (c < far).then_some(land)
            })
        };
        let range = |cols: std::ops::Range<u32>| cols.map(|c| 4 * 16 + c);
        let looks = |land: &Land, cols| range(cols).map(|t| land.looks[&t]).collect::<Vec<_>>();
        let with_cliff = |s: Sight| {
            let mut land = Land {
                cliff: true,
                ..Land::default()
            };
            land.see(s);
            land.raise(usize::MAX);
            land
        };
        let mut land = with_cliff(seen(6));
        assert_eq!(looks(&land, 3..6), [BROWN; 3]);
        // What was in view stays as it was, and what is found of it joins it.
        land.see(seen(16));
        land.raise(usize::MAX);
        assert_eq!(looks(&land, 3..14), [BROWN; 11]);
        let shown = look(&land);
        assert!(!land.turn(|[x, _], _| (geom::center(3, 4)[0] - x).abs() < 1.));
        assert!(look(&land) == shown && land.raised());
        // Out of view it turns, and is as if the seat had always known it.
        assert!(land.turn(|_, _| false));
        land.raise(usize::MAX);
        assert_eq!(looks(&land, 3..14), [HIGH; 11]);
        assert!(look(&land) == look(&with_cliff(seen(16))));
        assert!(!land.turn(|_, _| false));
        // A turn taken back hides most of it again. What is left looks at once as it does to a seat that never knew more.
        land.see(seen(6));
        land.raise(usize::MAX);
        assert!(look(&land) == look(&with_cliff(seen(6))));
        // Before its stone is here it is a brown one, and the stone is wanted.
        let mut early = raised(seen(16));
        assert_eq!(looks(&early, 3..14), [BROWN; 11]);
        assert!(early.ranges() == [true; 2] && !early.turn(|_, _| false));
        early.cliff = true;
        assert!(early.turn(|_, _| false));
        early.raise(usize::MAX);
        assert!(look(&early) == look(&with_cliff(seen(16))));
    }

    /// What the graphics card holds once the land is raised, or after a few steps of so many squares: every height, and every
    /// lie of the land.
    fn sent(land: &mut Land, held: &mut Vec<(f32, [u8; 4])>, [most, steps]: [usize; 2]) {
        let [w, h] = land.grid;
        held.resize(w * h, (OPEN, [128, 128, 255, 0]));
        for _ in 0..steps {
            if land.raised() {
                break;
            }
            for [x, y, wide, high] in land.raise(most) {
                for (i, j) in (y..y + high).flat_map(|j| (x..x + wide).map(move |i| (i, j))) {
                    held[j * w + i].0 = land.sample(i, j);
                }
                let (left, top) = (x.saturating_sub(1), y.saturating_sub(1));
                let (right, low) = ((x + wide + 1).min(w), (y + high + 1).min(h));
                let part = (top..low).flat_map(|j| (left..right).map(move |i| j * w + i));
                for (at, lay) in part.zip(land.lay([left, top, right - left, low - top])) {
                    held[at].1 = lay;
                }
            }
        }
    }

    #[test]
    fn any_changes_in_any_order_end_in_the_same_land_as_starting_afresh() {
        use Terrain::*;
        const LANDS: [Terrain; 6] = [Plains, Hills, Mountains, Coast, Forest, Mountains];
        let size = [9, 7];
        for game in 0..12i64 {
            let toss = |step: i64, salt: i64, of: usize| {
                (crate::noise::rnd(game * 1000 + step, salt, 7) * of as f64) as usize % of
            };
            let mut tiles: Vec<Option<Known>> = vec![None; 63];
            let mut yards = BTreeMap::new();
            let texels = [274 + 40, 206];
            let mut shore = vec![[255u8, 0, 0, 0]; texels[0] * texels[1]];
            let all = [0, 0, texels[0] as u32, texels[1] as u32];
            let texels = texels.map(|v| v as u32);
            let (mut land, mut held) = (Land::default(), vec![]);
            land.cliff = true;
            let packet = |tiles: &[Option<Known>]| Sight {
                format: 1,
                seat: PlayerId(0),
                size,
                tiles: tiles.to_vec(),
                wonders: vec![],
                resources: vec![],
            };
            land.see(packet(&tiles));
            land.shores(texels, all, shore.as_flattened()).unwrap();
            for step in 0..60 {
                let tile = toss(step, 1, 63);
                match toss(step, 2, 8) {
                    0..=3 => {
                        let river = [0, 0, 5, 18][toss(step, 3, 4)];
                        tiles[tile] = Some((LANDS[toss(step, 4, 6)], step % 2 == 0, river));
                        land.see(packet(&tiles));
                    }
                    4 => {
                        tiles[tile] = None;
                        yards.remove(&(tile as u32));
                        land.see(packet(&tiles));
                        land.settle(yards.clone());
                    }
                    5 | 6 => {
                        let [x, y] = geom::center(tile as i32 % 9, tile as i32 / 9);
                        let work = Yard {
                            middles: (0..5).map(|k| [x + 3. * k as f32, y - 20.]).collect(),
                            reach: [3., 11.],
                            least: 0.,
                            clear: None,
                        };
                        // One reaches into its neighbours, so that what they become moves all of it.
                        let wide = Yard {
                            middles: vec![[x, y]],
                            reach: [50., 90.],
                            least: 0.,
                            clear: None,
                        };
                        let town = Yard::town(tile as u32, 9);
                        let kinds = [Some(town), Some(work), Some(wide), None];
                        match kinds[toss(step, 5, 4)].clone() {
                            Some(yard) if tiles[tile].is_some() => {
                                yards.insert(tile as u32, yard);
                            }
                            _ => drop(yards.remove(&(tile as u32))),
                        }
                        land.settle(yards.clone());
                    }
                    _ => {
                        let (x, y) = (toss(step, 6, 250), toss(step, 7, 150));
                        let new = [toss(step, 8, 256) as u8, toss(step, 9, 256) as u8, 0, 0];
                        for j in y..y + 40 {
                            shore[j * texels[0] as usize + x..][..50].fill(new);
                        }
                        let place = [x as u32, y as u32, 50, 40];
                        land.shores(texels, place, [new; 2000].as_flattened())
                            .unwrap();
                    }
                }
                // Several packets often come before a frame.
                if toss(step, 10, 3) > 0 {
                    sent(
                        &mut land,
                        &mut held,
                        [[9, 2], [30, 9999]][step as usize % 2],
                    );
                }
            }
            // Whatever was held back while it was in view.
            while land.turn(|_, _| false) {}
            sent(&mut land, &mut held, [usize::MAX; 2]);
            let (mut fresh, mut other) = (Land::default(), vec![]);
            fresh.cliff = true;
            fresh.see(packet(&tiles));
            fresh.settle(yards.clone());
            fresh.shores(texels, all, shore.as_flattened()).unwrap();
            sent(&mut fresh, &mut other, [usize::MAX; 2]);
            assert_eq!(land.grid, fresh.grid);
            let wrong = held.iter().zip(&other).filter(|(a, b)| a != b).count();
            assert_eq!(wrong, 0, "game {game}: {wrong} samples differ");
            assert!(look(&land) == look(&fresh));
            assert!(land.raise(usize::MAX).is_empty());
        }
    }

    #[test]
    fn no_ground_rises_over_a_base() {
        let land = raised(sight([12, 9], |_, _| Some(Terrain::Hills)));
        for (col, row) in (0..108).map(|i| (i % 12, i / 12)) {
            let [x, y] = geom::center(col, row);
            // The narrowest base of a piece, the commonest two and the widest.
            for wide in [10.8, 13., 18., 20.] {
                let foot = land.under(x, y, wide);
                for i in 0..41 * 41 {
                    let (dx, dy) = ((i % 41 - 20) as f32, (i / 41 - 20) as f32);
                    let over = land.at(x + dx, y + dy) - foot;
                    // A base is 2.8 high, and most of its rim has to show.
                    assert!(
                        dx.hypot(dy) > wide || over < 1.,
                        "{over} over a base {wide} wide on {col} {row}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_town_stands_level() {
        let mut land = Land::default();
        land.see(sight([5, 5], |_, _| Some(Terrain::Hills)));
        land.settle(BTreeMap::from([(12, Yard::town(12, 5))]));
        land.raise(usize::MAX);
        let [x, y] = geom::center(2, 2);
        let z = land.at(x, y);
        for k in 0..12 {
            let a = k as f32 * std::f32::consts::FRAC_PI_6;
            assert!((land.at(x + 30. * a.cos(), y + 30. * a.sin()) - z).abs() < 0.01);
        }
    }

    #[test]
    fn a_work_levels_only_the_ground_it_covers() {
        let mut land = raised(sight([5, 5], |_, _| Some(Terrain::Hills)));
        let [x, y] = geom::center(2, 2);
        let before: Vec<f32> = (0..70).map(|k| land.at(x, y + k as f32 - 35.)).collect();
        let middles: Vec<_> = (0..7).map(|k| [x + 3. * k as f32 - 9., y - 22.]).collect();
        land.settle(BTreeMap::from([(
            12,
            Yard {
                middles: middles.clone(),
                reach: [3., 11.],
                least: 0.,
                clear: None,
            },
        )]));
        land.raise(usize::MAX);
        let z = land.at(x, y - 22.);
        assert!(
            middles
                .iter()
                .all(|m| (land.at(m[0], m[1]) - z).abs() < 0.01)
        );
        let after = |k: usize| land.at(x, y + k as f32 - 35.);
        assert!((26..70).all(|k| after(k) == before[k]));
        assert!(
            land.settle(BTreeMap::from([(
                12,
                Yard {
                    middles,
                    reach: [3., 11.],
                    least: 0.,
                    clear: None,
                }
            )]))
            .is_empty()
        );
        assert_eq!(land.settle(BTreeMap::new()).len(), 1);
    }

    #[test]
    fn ground_is_as_level_as_all_the_middles_of_its_yard_make_it() {
        let toss = |n: usize, salt| crate::noise::rnd(n as i64, salt, 17) as f32;
        for (count, reach) in [(1, [28., 40.]), (1, [30.5, 40.]), (40, [3., 11.])] {
            let middles = (0..count).map(|n| [64. * toss(n, 1), 64. * toss(n, 2)]);
            let yard = Yard {
                middles: middles.collect(),
                reach,
                least: 0.,
                clear: None,
            };
            for (n, x0, y0) in (0..64).map(|n| (n, n % 8 * 16 - 32, n / 8 * 16 - 32)) {
                let near = yard.near([x0, y0, x0 + 16, y0 + 16].map(|v| v as f32));
                for k in 0..256 {
                    let (x, y) = ((x0 + k % 16) as f32 + 0.5, (y0 + k / 16) as f32 + 0.5);
                    let away = |[a, b]: &[f32; 2]| (x - a).powi(2) + (y - b).powi(2);
                    let far = yard.middles.iter().map(away).fold(f32::MAX, f32::min);
                    let level = 1. - smooth(reach[0], reach[1], far.sqrt());
                    let found = yard.at(yard.reaching(&near, y), x, y);
                    assert_eq!(found.to_bits(), level.to_bits(), "square {n}, {x} {y}");
                }
            }
        }
    }

    #[test]
    fn the_sea_lies_low_and_flat_and_a_shore_patch_changes_only_its_part() {
        let mut land = Land::default();
        land.see(sight([8, 6], |_, _| Some(Terrain::Plains)));
        let size = [274, 172];
        assert!(land.shores(size, [2, 2, 2, 2], &[0; 16]).is_err());
        land.shores(size, [0, 0, 274, 172], &[255, 0, 0, 0].repeat(274 * 172))
            .unwrap();
        land.raise(usize::MAX);
        let far = land.at(400., 200.);
        land.shores(size, [0, 0, 60, 60], &[0; 60 * 60 * 4])
            .unwrap();
        let squares: usize = land
            .raise(usize::MAX)
            .iter()
            .map(|[_, _, w, h]| w * h)
            .sum();
        assert_eq!(land.at(0., 0.), SEA);
        assert_eq!(land.at(400., 200.), far);
        // The patch is 120 units wide, and only what moved round it is redone.
        assert!(squares < 180 * 180, "{squares}");
    }

    /// A river beside a bay still runs the way the page says, and none of its bearings is taken for a depth.
    #[test]
    fn a_bay_keeps_the_way_a_river_runs() {
        const TILE: u32 = 2 * 6 + 2;
        let sight = sight([6, 5], |_, _| Some(Terrain::Plains));
        let place = [40, 40, 90, 60];
        let opened = |wonder, texel: [u8; 4]| {
            let raw = vec![texel; place[2] * place[3]];
            Bay { place, raw }.opened((TILE, wonder), &sight, 0)
        };
        for wonder in [Wonder::GiantsCauseway, Wonder::HaLongBay] {
            for way in [0, 64, 200, 255] {
                let [mut dry, mut wet] = [0, 0];
                for t in opened(wonder, [255, 160, way, 64]) {
                    assert_eq!([t[1], t[3]], [160, 64]);
                    if t[0] >= CLEAR_OF_SEA {
                        assert_eq!(t[2], way, "{wonder:?}: the river turned at {t:?}");
                        dry += usize::from(t[0] < 255);
                    } else {
                        assert_eq!(t[2], 150, "{wonder:?}: a bearing is a depth at {t:?}");
                        wet += 1;
                    }
                }
                assert!(dry > 0 && wet > 0, "{wonder:?}: {dry} dry, {wet} wet");
            }
            // The sea's own depth stays where it is shallower.
            let sea = opened(wonder, [140, 0, 220, 0]);
            assert!(sea.iter().any(|t| t[0] < 140) && sea.iter().all(|t| t[2] == 220));
        }
    }

    /// A bay on the land is open to the sea the seat knows, and to nothing else.
    #[test]
    fn a_bay_joins_the_sea_beside_it_and_leaves_its_neighbours_alone() {
        const SIZE: [i32; 2] = [6, 5];
        const BAY: u32 = 2 * 6 + 2;
        let see = |east: Option<Terrain>| {
            let mut s = sight(SIZE, |c, r| match (c, r) {
                (3, 2) => east,
                _ => Some(Terrain::Plains),
            });
            s.wonders = vec![(BAY, Wonder::HaLongBay)];
            s
        };
        let mut land = Land {
            wonders: Shapes::read(
                &super::super::pack::Pack::read(&super::super::pack::files("wonders")).unwrap(),
                &super::super::pack::files("wonders"),
            )
            .unwrap(),
            ..Land::default()
        };
        land.see(see(None));
        assert!(land.open_bays().is_empty());
        assert!(
            land.sight.is_some(),
            "the land is lost before its shores come"
        );
        // The page's shores: dry land, and sea on the hex to the east.
        let size = [203u32, 144];
        let [sx, sy] = geom::center(3, 2);
        let inland = |k: u32| {
            let x = 2. * (k % size[0]) as f32 + 1. - geom::HEX_W / 2. - sx;
            let y = 2. * (k / size[0]) as f32 + 1. - geom::HEX_SIZE - sy;
            let out = x.abs().max(0.5 * x.abs() + 0.866 * y.abs()) - geom::HEX_W / 2.;
            [(128. + 8. * out).clamp(0., 255.) as u8, 0, 0, 0]
        };
        let texels: Vec<[u8; 4]> = (0..size[0] * size[1]).map(inland).collect();
        let whole = [0, 0, size[0], size[1]];
        land.shores(size, whole, texels.as_flattened()).unwrap();
        assert_eq!(land.open_bays().len(), 1);
        assert!(land.open_bays().is_empty(), "nothing is new");
        let middle = geom::center(2, 2);
        let wet =
            |land: &Land, x: f32, y: f32| land.shores.at(middle[0] + x, middle[1] + y)[0] < 0.;
        assert!(wet(&land, 0., 0.));
        assert!(!wet(&land, 29.5, 0.), "the unknown hex's sea shows");
        for e in 0..6 {
            let (s, c) = (e as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            assert!(e == 0 || !wet(&land, 33. * c, 33. * s), "side {e}");
        }
        land.see(see(Some(Terrain::Coast)));
        assert_eq!(land.open_bays().len(), 1);
        assert!(wet(&land, 29.5, 0.) && !wet(&land, -29.5, 0.));
        // A road to the west keeps its ground.
        let mut roads = vec![0; 30];
        roads[BAY as usize] = 1 << 3;
        land.pave(&roads);
        land.open_bays();
        assert!(!wet(&land, -27.5, 0.));
        // Told again by the page, the shores end the same.
        let opened = land.shores.texels.clone();
        land.shores(size, whole, texels.as_flattened()).unwrap();
        land.open_bays();
        assert!(land.shores.texels == opened);
        let mut gone = see(Some(Terrain::Coast));
        gone.wonders.clear();
        land.see(gone);
        land.open_bays();
        // As on a board that never had the bay and always knew the sea.
        let mut fresh = Land::default();
        let mut plain = see(Some(Terrain::Coast));
        plain.wonders.clear();
        fresh.see(plain);
        fresh.shores(size, whole, texels.as_flattened()).unwrap();
        assert!(land.shores.texels == fresh.shores.texels);
    }

    #[test]
    fn what_is_told_of_an_unknown_hex_reaches_nothing_beside_it() {
        // An oak on (7, 3) grows close to (8, 3), which the seat has not found.
        const SIZE: [i32; 2] = [12, 8];
        let oak = [498.8288, 171.35922];
        let size = [390u32, 234];
        let hex = |n: u32| {
            let x = 2. * (n % size[0]) as f32 + 1. - geom::HEX_W / 2.;
            let y = 2. * (n / size[0]) as f32 + 1. - geom::HEX_SIZE;
            geom::tile_at(x, y)
        };
        let all = [[255, 0, 0, 0], [255; 4], [0; 4], [128, 200, 30, 90]].map(|under| {
            let mut land = Land::default();
            land.see(sight(SIZE, |c, r| {
                ((c, r) != (8, 3)).then_some(Terrain::Grassland)
            }));
            let texel = |n| {
                if hex(n) == (8, 3) {
                    under
                } else {
                    [255, 0, 0, 0]
                }
            };
            let texels: Vec<[u8; 4]> = (0..size[0] * size[1]).map(texel).collect();
            let whole = [0, 0, size[0], size[1]];
            let sent = land.shores(size, whole, texels.as_flattened()).unwrap().2;
            assert_eq!(land.river_from(oak[0], oak[1]), DRY[1]);
            (sent, land.shores.texels)
        });
        assert!(all.iter().all(|own| *own == all[0]));
    }

    #[test]
    fn the_causeways_headland_stands_on_land_and_its_columns_in_the_sea() {
        let files = super::super::pack::files("wonders");
        let pack = super::super::pack::Pack::read(&files).unwrap();
        let shapes = Shapes::read(&pack, &files).unwrap();
        let mut s = sight([3, 3], |_, _| Some(Terrain::Plains));
        s.wonders = vec![(4, Wonder::GiantsCauseway)];
        let shape = shapes.on(&s, 4).unwrap();
        let bay = |x: f32, y: f32| wonders::bay(Wonder::GiantsCauseway, [x, y], [false; 6], 0);
        assert!(bay(7.2, -12.4) > 2. && bay(-8., 8.) < -2.);
        let mut high = 0;
        for j in -34..=34 {
            for i in -29..=29 {
                let at = [i as f32, j as f32];
                // The ground of the headland rises only where the shores leave land under it.
                if shapes.with(shape, at, 0) > 1. {
                    high += 1;
                    assert!(bay(at[0], at[1]) > 0., "{at:?} stands in the sea");
                }
            }
        }
        assert!(high > 400, "{high}");
    }

    #[test]
    fn the_land_comes_level_where_a_wonder_begins() {
        let files = super::super::pack::files("wonders");
        let pack = super::super::pack::Pack::read(&files).unwrap();
        let see = |wonder: Option<Wonder>| {
            let mut s = sight([7, 7], |_, _| Some(Terrain::Plains));
            s.wonders = wonder.map(|w| (24, w)).into_iter().collect();
            let mut land = Land {
                wonders: Shapes::read(&pack, &files).unwrap(),
                ..Land::default()
            };
            land.see(s);
            land.raise(usize::MAX);
            land
        };
        let (bare, land) = (see(None), see(Some(Wonder::Uluru)));
        let [cx, cy] = geom::center(3, 3);
        let mut rough = 0f32;
        for k in 0..360 {
            let (s, c) = (k as f32).to_radians().sin_cos();
            // The hex's own side at this bearing.
            let side = geom::HEX_W / 2. / c.abs().max(0.5 * c.abs() + 0.866_025_4 * s.abs());
            let at = |l: &Land, far: f32| l.at(cx + far * c, cy + far * s);
            rough = rough.max((at(&bare, side) - OPEN).abs());
            let high = at(&land, side);
            assert!((high - OPEN).abs() < 0.4, "{high} at {k} degrees");
            assert_eq!(at(&land, NEAR + 2.), at(&bare, NEAR + 2.), "{k} degrees");
        }
        assert!(rough > 0.6, "the plain is level here anyway: {rough}");
    }

    #[test]
    fn mineral_reveal_marks_new_land_while_fog_toggle_does_not() {
        use super::super::packets::Resource;
        let mut land = Land::default();
        let make = |live: bool, resources: Vec<(u32, Resource)>| Sight {
            format: super::super::packets::FORMAT,
            seat: PlayerId(0),
            size: [3, 3],
            tiles: vec![Some((Terrain::Hills, live, 0)); 9],
            wonders: vec![],
            resources,
        };
        let _ = land.see(make(true, vec![]));
        // Revealing a mineral deposit on an explored tile must trigger replanting (`new == true`).
        let (changed, another) = land.see(make(true, vec![(4, Resource::Iron)]));
        assert!(!another);
        assert_eq!(changed, vec![(4, true)]);
        // Toggling sight/fog without changing the mineral must not mark the tile as new land.
        let (changed, another) = land.see(make(false, vec![(4, Resource::Iron)]));
        assert!(!another);
        assert!(changed.iter().all(|&(_, new)| !new));
        assert!(changed.contains(&(4, false)));
    }

    #[test]
    fn water_wonder_channels_carve_idempotently_restore_and_respect_fog() {
        use legatum_core::types::BuildingKind;
        let mut s = sight([5, 5], |c, r| {
            // Leave far-east column unexplored to verify fog-of-war safety.
            if c == 4 && r == 2 {
                None
            } else {
                Some(Terrain::Plains)
            }
        });
        let tile = 2 * 5 + 2; // (col 2, row 2)
        // Put a river on edge 0 (East) of tile (2, 2).
        s.tiles[tile as usize] = Some((Terrain::Plains, true, 1 << 0));
        let mut land = Land::default();
        land.see(s);

        let w_px = (geom::HEX_W * 5.5 / 2.).ceil() as u32;
        let h_px = ((geom::ROW_H * 4. + 2. * geom::HEX_SIZE) / 2.).ceil() as u32;
        let dry_shores = [255u8, 0, 90, 0].repeat((w_px * h_px) as usize);
        land.shores([w_px, h_px], [0, 0, w_px, h_px], &dry_shores)
            .unwrap();

        let dam = [Landmark(tile, BuildingKind::MaribDam, 0)];
        let [cx, cy] = geom::center(2, 2);
        // Before carving, the point just outside the dam's east rim is dry.
        assert!(land.river_from(cx + 26., cy) > 10.);

        // First call carves the channel and turns the dam toward the East river.
        let first = land.open_channels(&dam);
        assert_eq!(first.len(), 1);
        assert!((land.landmark_turn(tile) - (-std::f32::consts::FRAC_PI_2)).abs() < 0.05);
        assert!(land.river_from(cx + 26., cy) < 0.);

        // Second call is completely idempotent.
        assert!(land.open_channels(&dam).is_empty());

        // Removing the landmark restores the original dry shore and resets turn to 0.
        let restored = land.open_channels(&[]);
        assert_eq!(restored.len(), 1);
        assert_eq!(land.landmark_turn(tile), 0.);
        assert!(land.river_from(cx + 26., cy) > 10.);
    }

    #[test]
    fn adjacent_water_wonders_preserve_both_channels_idempotently_and_restore_cleanly() {
        use legatum_core::types::BuildingKind;
        // 6x5 map: Marib Dam at (2, 2) and Grand Canal at adjacent (3, 2), sharing a river on edge 0 / edge 3
        // (between col 2 and col 3 — hex centres are 62.35 units apart so their 50-unit patches overlap).
        let mut s = sight([6, 5], |_, _| Some(Terrain::Plains));
        let left = 2 * 6 + 2; // (2, 2)
        let right = 2 * 6 + 3; // (3, 2)
        s.tiles[left as usize] = Some((Terrain::Plains, true, 1 << 0)); // river on East edge
        s.tiles[right as usize] = Some((Terrain::Plains, true, 1 << 3)); // river on West edge
        let mut land = Land::default();
        land.see(s);

        let w_px = (geom::HEX_W * 6.5 / 2.).ceil() as u32;
        let h_px = ((geom::ROW_H * 4. + 2. * geom::HEX_SIZE) / 2.).ceil() as u32;
        let dry_shores = [255u8, 0, 90, 0].repeat((w_px * h_px) as usize);
        land.shores([w_px, h_px], [0, 0, w_px, h_px], &dry_shores)
            .unwrap();

        let dam = Landmark(left, BuildingKind::MaribDam, 0);
        let canal = Landmark(right, BuildingKind::GrandCanal, 0);
        let [lx, ly] = geom::center(2, 2);
        let [rx, ry] = geom::center(3, 2);

        // Build Marib Dam first, then add adjacent Grand Canal in a later call so Grand Canal
        // would capture Marib Dam's channel into its `raw` if `open_channels` didn't restore first.
        assert!(!land.open_channels(&[dam]).is_empty());
        let dam_ch = land.facings[&left].channels[0].unwrap();
        // Probe near Marib Dam's mouth (well clear of the shared river edge where Grand Canal ends).
        let dam_probe = [lx + dam_ch.from[0] + 1., ly + dam_ch.from[1]];
        assert!(land.river_from(dam_probe[0], dam_probe[1]) < 0.);

        assert!(!land.open_channels(&[dam, canal]).is_empty());
        let canal_ch = land.facings[&right].channels[0].unwrap();
        let canal_probe = [
            rx + 0.5 * (canal_ch.from[0] + canal_ch.to[0]),
            ry + 0.5 * (canal_ch.from[1] + canal_ch.to[1]),
        ];
        // (a) Both channels survive intact in the overlapping region.
        assert!(
            land.river_from(dam_probe[0], dam_probe[1]) < 0.,
            "Marib Dam channel erased by adjacent Grand Canal"
        );
        assert!(
            land.river_from(canal_probe[0], canal_probe[1]) < 0.,
            "Grand Canal channel erased by adjacent Marib Dam"
        );

        // (b) Repeat call is completely idempotent (zero dirty rectangles).
        assert!(land.open_channels(&[dam, canal]).is_empty());

        // (c) Removing Marib Dam restores its mouth to dry land while leaving Grand Canal's channel intact.
        assert!(!land.open_channels(&[canal]).is_empty());
        assert!(
            land.river_from(dam_probe[0], dam_probe[1]) > 2.,
            "Marib Dam channel was not restored to dry (leaked into Grand Canal raw)"
        );
        assert!(
            land.river_from(canal_probe[0], canal_probe[1]) < 0.,
            "Grand Canal channel was damaged when removing Marib Dam"
        );
        assert!(land.open_channels(&[canal]).is_empty());

        // Removing both restores the entire overlapping region to the original dry baseline.
        assert!(!land.open_channels(&[]).is_empty());
        assert!(land.river_from(dam_probe[0], dam_probe[1]) > 10.);
        assert!(land.river_from(canal_probe[0], canal_probe[1]) > 10.);
    }
}
