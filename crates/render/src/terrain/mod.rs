//! The painterly land map, chunk by chunk: a port of the web map's `TerrainCache` chunk painter
//! (`app/src/map/terrain.ts` `paintChunk`) so the native map paints the same 512 px chunks the web map does, on any
//! thread, and the GPU only shows them. Same levels (`LEVELS`), chunk grid and stand-in layer as the web.
//!
//! Layer order (terrain.ts): deep water, the ocean watercolour and its mottle; the painted shallows; the coastline
//! (mask, coast ink, seafoam and swell lines, [`coast`]); the land (blended colour, hillshade, mottle, grain, the
//! painted ground of each biome, improvement grounds, the organic underlay, shaded relief and rock detail) cut to the
//! coast mask; the ground glyphs and the woods ([`features`]); the grid; rivers ([`rivers`]); the remembered loose
//! pieces and towns ([`towns`]); fog (desaturate and wash); territory (border look `c`); the pieces and towns in
//! sight; the fog hatch and the edge of sight; the unexplored veil and its edge line. The sprite layers draw through
//! [`sprite`] (Chromium's `drawImage` resampling), in parallel row bands of the chunk.
//!
//! Ported for the default look only: S2 organic terrain (`isOrganic()`) with the tree library, painted water
//! (`getTerrainVariant() !== 'current'`), border variant `c`, the `ATLAS` style, and `artFade = 1` (no lens). In that
//! look every explored forest, hill and mountain belongs to an organic region, so the web draws no per-hex feature
//! sprite there (the old `terrain/forests`, `hills`, `mountains` and `far` sprites were deleted on 2026-12-20). Also not here: payoff-moment holds (`setHold`: owners are the view's), and the canvas
//! loss, retry and worker plumbing. Where the web would wait for a lazy texture or sprite, the art is simply loaded.
//! The town art is read beside the terrain folder (`../../src/assets` in a checkout; else `terrain/cities` and
//! `terrain/construction`), so an app bundle must carry it there for towns to show.

pub mod art;
pub mod coast;
pub mod features;
pub mod geom;
pub mod overlay;
pub mod raster;
pub mod regions;
pub mod rivers;
pub mod soft;
pub mod sprite;
pub mod style;
pub mod towns;

use std::sync::Arc;

use legatum_client::diplomacy::people_hidden;
use legatum_core::types::{Faction, ImprovementKind, PlayerId, Terrain};
use legatum_core::view::PlayerView;
use rayon::prelude::*;
use tiny_skia::{
    BlendMode, FillRule, LineCap, LineJoin, Mask, Paint, PathBuilder, Pattern, Pixmap, SpreadMode,
    Stroke, Transform,
};

use crate::noise::{HEX_SIZE, HEX_W, ROW_H, center_x, center_y, nearest_tile, neighbor_index, rnd};
use crate::relief::{ROCK_DETAIL_TEXELS, ReliefCache, ReliefPatch};
pub use art::TerrainArt;
use geom::{corners, hex_path, is_far, tiles_in_rect};
use raster::{Axis, Image, Px, bilerp1, bilerp4, load, multiply, over, scale, soft_light, store};
use regions::{Regions, SMALL_REGION, compute_regions, organic_kind};
use soft::{Soft, Softs};
use style::{K, Rgba};

/// Chunk side in device pixels.
pub const CHUNK: usize = 512;
/// Device pixels per world pixel for each cached level (about sqrt(2) apart).
pub const LEVELS: [f64; 9] = [0.3, 0.42, 0.6, 0.85, 1.2, 1.7, 2.4, 3.4, 4.8];
/// The stand-in layer: the whole map at the overview's scale, drawn as if seen at [`STANDIN_ZOOM`].
pub const STANDIN: usize = LEVELS.len();
pub const STANDIN_ZOOM: f64 = 0.62;
/// `levelFor` picks a level once it reaches 97% of the camera zoom.
pub const LEVEL_SLACK: f64 = 0.97;
/// Field grid spacing (world px) for the coastline field.
const G: f64 = 4.0;
const MARGIN: f64 = 96.0;
/// How far organic sprites reach past their tile (`ORGANIC_REACH`): the chunk's tile gathering margin.
const ORGANIC_REACH: f64 = HEX_SIZE * 2.4;
/// Stepped erase over a non-farm neighbour (hex radius fraction, alpha), outermost first.
const FIELD_EDGE_FEATHER: [(f64, f32); 4] = [(1.05, 0.25), (1.0, 0.35), (0.97, 0.45), (0.94, 1.0)];

/// Device px per world px of a level (or of the stand-in).
pub fn scale_of(level: usize) -> f64 {
    if level == STANDIN {
        LEVELS[0]
    } else {
        LEVELS[level]
    }
}

/// The cache level for an effective scale (device px per world px).
pub fn level_for(eff: f64) -> usize {
    LEVELS
        .iter()
        .position(|&l| l >= eff * LEVEL_SLACK)
        .unwrap_or(LEVELS.len() - 1)
}

/// World size of one chunk of a level.
pub fn chunk_world(level: usize) -> f64 {
    CHUNK as f64 / scale_of(level)
}

/// Whether a chunk level bakes the improvement fields (`bakesFields`).
pub fn bakes_fields(level_zoom: f64) -> bool {
    !is_far((HEX_SIZE * level_zoom) / LEVEL_SLACK)
}

fn is_water(t: Option<Terrain>) -> bool {
    matches!(t, Some(Terrain::Ocean | Terrain::Coast))
}

const IMP_NONE: u8 = 0;
const IMP_FARM: u8 = 1;
const IMP_IRRIGATED: u8 = 2;
pub(crate) const IMP_PASTURE: u8 = 3;
pub(crate) const IMP_RANCH: u8 = 7;

/// How a tile's improvement shows in the chunks (`improvementGroundCode`): a painted ground (farms, pastures) and
/// loose pieces or mill wood (`features::IMP_*`).
fn imp_code(t: &legatum_core::view::TileView) -> u8 {
    use features::*;
    match (&t.improvement, t.explored) {
        (Some(imp), true) if !imp.pillaged => match imp.kind {
            ImprovementKind::Farm if imp.upgraded => IMP_IRRIGATED,
            ImprovementKind::Farm => IMP_FARM,
            ImprovementKind::Pasture if imp.upgraded => IMP_RANCH,
            ImprovementKind::Pasture => IMP_PASTURE,
            ImprovementKind::LumberMill => IMP_LUMBER,
            ImprovementKind::Mine if t.terrain == Some(Terrain::Hills) => {
                if imp.upgraded {
                    IMP_DEEP_MINE
                } else {
                    IMP_MINE
                }
            }
            ImprovementKind::Quarry if imp.upgraded => IMP_DEEP_QUARRY,
            ImprovementKind::Quarry => IMP_QUARRY,
            ImprovementKind::SaltpetreWorks => IMP_SALTPETRE,
            ImprovementKind::OilWell => IMP_OIL,
            ImprovementKind::QuartzMine => IMP_QUARTZ,
            _ => IMP_NONE,
        },
        _ => IMP_NONE,
    }
}

/// How strongly each painted improvement ground shows (`improvementGroundLook`).
struct ImpLook {
    reach: f64,
    inner: f64,
    mid: f32,
    alpha: f32,
    edge: bool,
}

const IMP_LAYERS: [(&[u8], ImpKind); 3] = [
    (&[IMP_FARM], ImpKind::Farm),
    (&[IMP_IRRIGATED], ImpKind::Irrigated),
    (&[IMP_PASTURE, IMP_RANCH], ImpKind::Pasture),
];

#[derive(Clone, Copy)]
enum ImpKind {
    Farm,
    Irrigated,
    Pasture,
}

impl ImpKind {
    fn look(self) -> ImpLook {
        match self {
            ImpKind::Pasture => ImpLook {
                reach: 1.15,
                inner: 0.56,
                mid: 0.58,
                alpha: 0.86,
                edge: false,
            },
            _ => ImpLook {
                reach: 1.2,
                inner: 0.68,
                mid: 0.8,
                alpha: 0.96,
                edge: true,
            },
        }
    }
    fn texture(self, art: &TerrainArt) -> &Image {
        match self {
            ImpKind::Farm => &art.farm,
            ImpKind::Irrigated => &art.irrigated_farm,
            ImpKind::Pasture => &art.pasture,
        }
    }
}

/// What the painter knows of each tile, and the map's organic regions.
#[derive(Clone)]
pub struct Land {
    pub w: i32,
    pub h: i32,
    /// minX, minY, maxX, maxY (world).
    pub bounds: [f64; 4],
    pub explored: Vec<bool>,
    pub visible: Vec<bool>,
    pub terrain: Vec<Option<Terrain>>,
    pub owner: Vec<Option<u8>>,
    pub imp: Vec<u8>,
    pub regions: Regions,
}

impl Land {
    fn tile_terrain(&self, i: usize) -> Option<Terrain> {
        if self.explored[i] {
            self.terrain[i]
        } else {
            None
        }
    }

    /// 1 on explored land, 0 on explored water; an unexplored tile takes the majority of its explored neighbours.
    fn land_value(&self, i: usize) -> f32 {
        if self.explored[i] {
            return if is_water(self.terrain[i]) { 0.0 } else { 1.0 };
        }
        let (mut land, mut water) = (0, 0);
        for e in 0..6 {
            if let Some(nb) = neighbor_index(i, e, self.w, self.h)
                && self.explored[nb]
            {
                if is_water(self.terrain[nb]) {
                    water += 1;
                } else {
                    land += 1;
                }
            }
        }
        if water > land { 0.0 } else { 1.0 }
    }

    /// A mountain of an organic range too small for the range wash (a lone peak or a group of up to SMALL_REGION).
    fn lone_rock(&self, i: usize) -> bool {
        if self.terrain[i] != Some(Terrain::Mountains) {
            return false;
        }
        let r = self.regions.id[i];
        r >= 0 && self.regions.size[r as usize] <= SMALL_REGION
    }

    /// The commonest explored land terrain round a tile that is not a painted feature (first found wins ties), else Plains.
    fn foot_terrain(&self, i: usize) -> Terrain {
        let mut n: Vec<(Terrain, u32)> = Vec::new();
        for e in 0..6 {
            let t = neighbor_index(i, e, self.w, self.h).and_then(|j| self.tile_terrain(j));
            let Some(t) = t else { continue };
            if is_water(Some(t)) || organic_kind(Some(t)).is_some() {
                continue;
            }
            match n.iter_mut().find(|(k, _)| *k == t) {
                Some((_, c)) => *c += 1,
                None => n.push((t, 1)),
            }
        }
        let (mut best, mut most) = (Terrain::Plains, 0);
        for (t, k) in n {
            if k > most {
                best = t;
                most = k;
            }
        }
        best
    }

    /// A land tile's colour in the blended colour field (`terrainColor`), jittered per tile.
    pub fn terrain_color(&self, i: usize) -> [u8; 3] {
        let t = self.terrain[i].expect("explored land");
        let lone = self.lone_rock(i);
        let ground = if lone { self.foot_terrain(i) } else { t };
        let mut color = rgb(style::pal(ground));
        let region = self.regions.id[i];
        if region >= 0
            && self.regions.edge[i] == 0
            && matches!(t, Terrain::Mountains | Terrain::Hills)
            && !lone
        {
            let open = (0..6).any(|e| {
                neighbor_index(i, e, self.w, self.h).is_some_and(|j| {
                    let tj = self.tile_terrain(j);
                    tj.is_some() && !is_water(tj) && organic_kind(tj).is_none()
                })
            });
            if open {
                let foot = rgb(style::pal(self.foot_terrain(i)));
                let k = if t == Terrain::Mountains { 0.76 } else { 0.85 };
                color = std::array::from_fn(|c| {
                    crate::noise::js_round(foot[c] as f64 * (1.0 - k) + color[c] as f64 * k) as u8
                });
            }
        }
        let j = (rnd(i as i64 % self.w as i64, i as i64 / self.w as i64, 9) - 0.5) * 0.08;
        color.map(|v| {
            let v = v as f64;
            crate::noise::js_round(if j > 0.0 {
                v + (255.0 - v) * j
            } else {
                v * (1.0 + j)
            }) as u8
        })
    }

    /// Whether a shared edge gets the cased grid line (`casedEdge`).
    fn cased_edge(&self, i: usize, j: usize) -> bool {
        let (a, b) = (organic_kind(self.terrain[i]), organic_kind(self.terrain[j]));
        match (a, b) {
            (None, None) => false,
            (Some(_), Some(_)) => true,
            (Some(_), None) => !self.lone_rock(i),
            (None, Some(_)) => !self.lone_rock(j),
        }
    }
}

fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// The blurred land field the coastline is traced from, on a `G` world px grid, and a summed-area table of its
/// coastal cells.
#[derive(Clone)]
pub struct Field {
    pub fx0: f64,
    pub fy0: f64,
    pub fw: usize,
    pub fh: usize,
    pub f: Vec<f32>,
    pub edge_sum: Vec<i32>,
    sample_idx: Vec<u32>,
}

impl Field {
    fn new(bounds: [f64; 4], w: i32, h: i32) -> Field {
        let fx0 = bounds[0] - MARGIN;
        let fy0 = bounds[1] - MARGIN;
        let fw = ((bounds[2] - bounds[0] + 2.0 * MARGIN) / G).ceil() as usize + 1;
        let fh = ((bounds[3] - bounds[1] + 2.0 * MARGIN) / G).ceil() as usize + 1;
        let sample_idx = (0..fw * fh)
            .map(|k| {
                nearest_tile(fx0 + (k % fw) as f64 * G, fy0 + (k / fw) as f64 * G, w, h) as u32
            })
            .collect();
        Field {
            fx0,
            fy0,
            fw,
            fh,
            f: vec![0.0; fw * fh],
            edge_sum: vec![0; (fw + 1) * (fh + 1)],
            sample_idx,
        }
    }

    fn rebuild(&mut self, land: &Land) {
        let lv: Vec<f32> = (0..land.explored.len())
            .map(|i| land.land_value(i))
            .collect();
        for (v, &k) in self.f.iter_mut().zip(&self.sample_idx) {
            *v = lv[k as usize];
        }
        raster::blur_field(&mut self.f, self.fw, self.fh, (6.5 * K) / G);
        let w1 = self.fw + 1;
        for y in 0..self.fh {
            let mut row = 0;
            for x in 0..self.fw {
                let a = self.f[y * self.fw + x];
                row += (a > 0.002 && a < 0.998) as i32;
                self.edge_sum[(y + 1) * w1 + x + 1] = self.edge_sum[y * w1 + x + 1] + row;
            }
        }
    }
}

/// One highland's relief, premultiplied as the canvas holds it.
#[derive(Clone)]
struct Relief {
    patch: Arc<ReliefPatch>,
    rgba: Image,
    /// The rock coverage (alpha only).
    rock: Vec<u8>,
}

impl Relief {
    fn rect(&self) -> [f64; 4] {
        let p = &self.patch;
        let (x0, y0, s) = (p.x0 as f64, p.y0 as f64, p.scale as f64);
        [x0, y0, x0 + p.w as f64 / s, y0 + p.h as f64 / s]
    }
}

/// Paints the land map's chunks for one player's view. `Send + Sync`: chunks can be painted on worker threads.
#[derive(Clone)]
pub struct TerrainPainter {
    /// Device pixels per CSS pixel: strokes floored at CSS pixels, the fog hatch and the veil scale with it.
    pub dpr: f64,
    art: Arc<TerrainArt>,
    land: Land,
    field: Field,
    soft: Softs,
    relief_cache: ReliefCache,
    relief: Vec<Relief>,
    /// Border colour per player id (`mapBorderColor`).
    border: Vec<Rgba>,
    /// Player ids not met yet: their borders are dashed (`UNMET_DASH`).
    unmet: Vec<u8>,
    /// Every tree on the map, back to front (`buildForest`), and each tile's trees (indices, ascending).
    trees: Vec<crate::forest::Tree>,
    trees_by_tile: Vec<Vec<u32>>,
    /// The river curves (`buildRiverNetwork`).
    rivers: Vec<rivers::Curve>,
    /// The town on each tile, if any.
    towns: Vec<Option<towns::Town>>,
    /// What the static layers over the land draw ([`overlay`]).
    overlays: overlay::Overlays,
    /// Per-tile signature of what the chunks paint from (`update`'s diff).
    sig: Vec<u64>,
    /// Hatch tiles for the fog and the unexplored veil, in device px.
    fog_hatch: Pixmap,
    /// The unexplored veil's parchment and hatch, one periodic tile in device px, and the same tile blurred.
    veil_tile: Image,
    veil_blur: Image,
}

/// A rectangle in world coordinates: min x, min y, max x, max y.
pub type WorldRect = [f64; 4];

impl TerrainPainter {
    pub fn new(view: &PlayerView, art: Arc<TerrainArt>, dpr: f64) -> TerrainPainter {
        let dpr = if dpr.is_finite() && dpr > 0.0 {
            dpr
        } else {
            1.0
        };
        let (w, h) = (view.width, view.height);
        let bounds = [
            -HEX_W / 2.0,
            -HEX_SIZE,
            HEX_W * (w as f64 - 0.5) + HEX_W / 2.0,
            ROW_H * (h - 1) as f64 + HEX_SIZE,
        ];
        let n = (w * h) as usize;
        let land = Land {
            w,
            h,
            bounds,
            explored: vec![false; n],
            visible: vec![false; n],
            terrain: vec![None; n],
            owner: vec![None; n],
            imp: vec![0; n],
            regions: compute_regions(w, h, |_| None),
        };
        let field = Field::new(bounds, w, h);
        let soft = soft::build_soft(&land);
        let mut p = TerrainPainter {
            dpr,
            art,
            land,
            field,
            soft,
            relief_cache: ReliefCache::default(),
            relief: Vec::new(),
            border: Vec::new(),
            unmet: Vec::new(),
            trees: Vec::new(),
            trees_by_tile: vec![Vec::new(); n],
            rivers: Vec::new(),
            towns: vec![None; n],
            overlays: overlay::Overlays::default(),
            sig: vec![u64::MAX; n],
            fog_hatch: hatch_tile(style::FOG_HATCH, js_round(6.0 * dpr) as u32, 1.0),
            veil_tile: Image::new(1, 1),
            veil_blur: Image::new(1, 1),
        };
        let hatch = hatch_tile(
            style::UNEXPLORED_INK,
            js_round(7.0 * dpr) as u32,
            (dpr * 0.8).max(1.0) as f32,
        );
        p.veil_tile = veil_tile(&hatch);
        p.veil_blur = blurred_tile(&p.veil_tile, style::UNEXPLORED_BLUR * dpr);
        p.update(view);
        p
    }

    /// The map in world units (minX, minY, maxX, maxY).
    pub fn bounds(&self) -> WorldRect {
        self.land.bounds
    }

    /// The land model (fields and regions are derived from it).
    pub fn land(&self) -> &Land {
        &self.land
    }

    /// The coastline field.
    pub fn field(&self) -> &Field {
        &self.field
    }

    /// The soft layers.
    pub fn softs(&self) -> &Softs {
        &self.soft
    }

    /// Take a new view: rebuild the land fields if the land changed and return the world rects whose chunks must
    /// repaint (see [`TerrainPainter::stale_chunks`]); empty when nothing this painter draws changed.
    pub fn update(&mut self, view: &PlayerView) -> Vec<WorldRect> {
        let (w, h) = (self.land.w, self.land.h);
        let n = (w * h) as usize;
        // A tile whose owner's border colour changed repaints too: an empire met for the first time.
        let was = std::mem::replace(&mut self.border, border_colors(view));
        self.unmet = view
            .players
            .iter()
            .filter(|p| people_hidden(view, p))
            .map(|p| p.id.0)
            .collect();
        let kind_at = |i: usize| {
            let t = &view.tiles[i];
            if t.explored {
                organic_kind(t.terrain)
            } else {
                None
            }
        };
        let regions = compute_regions(w, h, kind_at);
        let mut land_changed = false;
        let mut rects = Vec::new();
        for i in 0..n {
            let t = &view.tiles[i];
            let r = regions.id[i];
            let region_sig = if r < 0 {
                0u64
            } else {
                let s = regions.size[r as usize];
                let bucket = if s <= SMALL_REGION {
                    1
                } else if s < 8 {
                    2
                } else {
                    3
                };
                1 + bucket + 4 * (regions.edge[i] as u64 + 1)
            };
            let terrain = t.terrain.map_or(0, |t| t as u64 + 1);
            let river = if t.explored { t.river as u64 & 63 } else { 0 };
            let land_sig = t.explored as u64 | terrain << 1 | region_sig << 5 | river << 11;
            let s = land_sig
                | (t.visible as u64) << 20
                | (t.owner.map_or(0, |o| o.0 as u64 + 1)) << 21
                | (imp_code(t) as u64) << 30;
            let recoloured = t
                .owner
                .is_some_and(|o| was.get(o.0 as usize) != self.border.get(o.0 as usize));
            if s == self.sig[i] && !recoloured {
                continue;
            }
            const LAND: u64 = (1 << 20) - 1;
            if self.sig[i] == u64::MAX || (s ^ self.sig[i]) & LAND != 0 {
                land_changed = true;
            }
            self.sig[i] = s;
            let (x, y) = (center_x(i, w), center_y(i, w));
            rects.push([x, y, x, y]);
            self.land.explored[i] = t.explored;
            self.land.visible[i] = t.visible;
            self.land.terrain[i] = t.terrain;
            self.land.owner[i] = t.owner.map(|o| o.0);
            self.land.imp[i] = imp_code(t);
        }
        let mut towns_changed = false;
        for (i, town) in towns_of(view).into_iter().enumerate() {
            if town != self.towns[i] {
                if town.is_some() != self.towns[i].is_some() {
                    towns_changed = true;
                }
                let (x, y) = (center_x(i, w), center_y(i, w));
                rects.push([x, y, x, y]);
                self.towns[i] = town;
            }
        }
        if land_changed || towns_changed {
            let terrain = &self.land.terrain;
            let explored = &self.land.explored;
            let at = |i: usize| if explored[i] { terrain[i] } else { None };
            let placed = &self.towns;
            let city = |i: usize| placed[i].is_some();
            self.trees = crate::forest::build_forest(w, h, &at, &city);
            self.trees_by_tile = vec![Vec::new(); n];
            for (k, t) in self.trees.iter().enumerate() {
                self.trees_by_tile[t.tile].push(k as u32);
            }
        }
        if land_changed {
            let curves = rivers::build(&view.tiles, w, h);
            let pad = rivers::WARP_PAD;
            let sigs = |cs: &[rivers::Curve]| -> std::collections::HashSet<[i64; 10]> {
                cs.iter().map(|c| c.sig()).collect()
            };
            let (old, new) = (sigs(&self.rivers), sigs(&curves));
            for (cs, other) in [(&self.rivers, &new), (&curves, &old)] {
                for c in cs.iter().filter(|c| !other.contains(&c.sig())) {
                    let r = c.rect;
                    rects.push([r[0] - pad, r[1] - pad, r[2] + pad, r[3] + pad]);
                }
            }
            self.rivers = curves;
        }
        if land_changed {
            let mut tp = Prof::new();
            self.land.regions = regions;
            self.field.rebuild(&self.land);
            tp.mark("fields");
            self.soft = soft::build_soft(&self.land);
            tp.mark("soft");
            let terrain = &self.land.terrain;
            let explored = &self.land.explored;
            let at = |i: usize| if explored[i] { terrain[i] } else { None };
            let patches = self.relief_cache.update(w, h, &at);
            tp.mark("relief");
            let old: Vec<Relief> = std::mem::take(&mut self.relief);
            for r in &old {
                if !patches.iter().any(|p| Arc::ptr_eq(p, &r.patch)) {
                    rects.push(r.rect());
                }
            }
            self.relief = patches
                .into_iter()
                .map(|patch| {
                    if let Some(k) = old.iter().position(|r| Arc::ptr_eq(&r.patch, &patch)) {
                        return Relief {
                            patch,
                            rgba: old[k].rgba.clone(),
                            rock: old[k].rock.clone(),
                        };
                    }
                    let r = Relief {
                        rgba: Image::from_straight(patch.w as usize, patch.h as usize, &patch.rgba),
                        rock: patch.rock.as_chunks::<4>().0.iter().map(|p| p[3]).collect(),
                        patch,
                    };
                    rects.push(r.rect());
                    r
                })
                .collect();
        }
        let overlays = overlay::Overlays::new(view, &self.art, self.dpr);
        rects.extend(overlays.changes(
            &self.overlays,
            w,
            self.dpr,
            self.art.overlay.fonts.as_ref(),
        ));
        self.overlays = overlays;
        rects
    }

    /// The chunks of `level` that the rects returned by [`TerrainPainter::update`] reach (blur, displacement and
    /// bands reach about two hexes, organic art a little more).
    pub fn stale_chunks(rects: &[WorldRect], level: usize) -> Vec<(i32, i32)> {
        let m = (HEX_SIZE * 2.4).max(ORGANIC_REACH + HEX_SIZE);
        let cw = chunk_world(level);
        let mut out = Vec::new();
        for r in rects {
            let ys = ((r[1] - m) / cw).floor() as i32..((r[3] + m) / cw).ceil() as i32;
            for y in ys {
                for x in ((r[0] - m) / cw).floor() as i32..((r[2] + m) / cw).ceil() as i32 {
                    if !out.contains(&(x, y)) {
                        out.push((x, y));
                    }
                }
            }
        }
        out
    }

    /// Paint one chunk: `level` indexes [`LEVELS`] (or is [`STANDIN`]), `(cx, cy)` its place on that level's grid
    /// (chunk `(cx, cy)` covers world `cx * cw .. (cx + 1) * cw`). Opaque, CHUNK px square, premultiplied: the land,
    /// then the static layers over it ([`overlay`]; not on the stand-in).
    pub fn paint_chunk(&self, level: usize, cx: i32, cy: i32) -> Pixmap {
        self.paint_layers(level, cx, cy, true, level != STANDIN)
    }

    /// [`TerrainPainter::paint_chunk`] with only the land (`land`) or only the static layers over it, on a clear
    /// chunk (`overlays`), or both.
    pub fn paint_layers(
        &self,
        level: usize,
        cx: i32,
        cy: i32,
        land: bool,
        overlays: bool,
    ) -> Pixmap {
        let s = scale_of(level);
        let cw = CHUNK as f64 / s;
        let (x0, y0) = (cx as f64 * cw, cy as f64 * cw);
        let b = self.land.bounds;
        let (w, h) = (self.land.w, self.land.h);
        let off = x0 + cw < b[0] - HEX_SIZE
            || y0 + cw < b[1] - HEX_SIZE
            || x0 > b[2] + HEX_SIZE
            || y0 > b[3] + HEX_SIZE;
        let m = 84f64.max(HEX_SIZE + ORGANIC_REACH);
        let tiles = if off {
            Vec::new()
        } else {
            tiles_in_rect(x0 - m, y0 - m, x0 + cw + m, y0 + cw + m, w, h)
        };
        let explored = &self.land.explored;
        let any_explored = tiles.iter().any(|&i| explored[i]);
        let zoom = if level == STANDIN {
            STANDIN_ZOOM
        } else {
            s / self.dpr
        };
        let ctx = Ctx {
            x0,
            y0,
            s,
            cw,
            px: 1.0 / zoom,
            zoom,
        };
        let mut out = Pixmap::new(CHUNK as u32, CHUNK as u32).expect("chunk");
        if land {
            self.paint_ground(&mut out, &ctx, &tiles, any_explored);
        }
        if overlays && !off {
            let mut tp = Prof::new();
            self.paint_overlays(&mut out, &ctx, &tiles);
            tp.mark("overlays");
        }
        out
    }

    fn paint_ground(&self, out: &mut Pixmap, ctx: &Ctx, tiles: &[usize], any_explored: bool) {
        let explored = &self.land.explored;
        let s = ctx.s;
        let (out, tiles) = (&mut *out, tiles);
        if any_explored {
            self.paint_land(out, ctx, tiles);
        }
        let mut tp = Prof::new();
        if !self.veil_is_empty(ctx) {
            self.paint_veil(out, ctx, tiles, any_explored);
        }
        tp.mark("veil");
        if any_explored {
            let mut pb = PathBuilder::new();
            self.edges(&mut pb, ctx, tiles, |i| explored[i], |_| true);
            stroke(
                out,
                pb,
                style::UNEXPLORED_EDGE,
                ctx.px * s,
                LineCap::Butt,
                None,
            );
        }
    }

    fn paint_land(&self, out: &mut Pixmap, c: &Ctx, tiles: &[usize]) {
        let land = &self.land;
        let mut tp = Prof::new();
        let mut any_water = false;
        let mut any_coast = false;
        for &i in tiles {
            if !land.explored[i] {
                continue;
            }
            if land.terrain[i] == Some(Terrain::Coast) {
                any_water = true;
                any_coast = true;
                break;
            }
            if land.terrain[i] == Some(Terrain::Ocean) {
                any_water = true;
            }
        }
        // 3. The coastline: the land mask and the shoreline lines (computed first: where the land covers the chunk,
        // the water under it is never seen, so it is not painted).
        let n = CHUNK;
        let mut mask = vec![0u8; n * n];
        let mut lines = vec![0u8; n * n * 4];
        coast::coast_pixels(&self.field, c.x0, c.y0, c.s, &mut mask, &mut lines);
        tp.mark("coast");
        let layers = LandLayers::new(self, c, tiles);
        let art = &*self.art;
        let sea_mottle = style::SEA_MOTTLE * if any_water { 0.55 } else { 1.0 };
        let deep = [style::DEEP.r, style::DEEP.g, style::DEEP.b, 1.0];
        let ocean = any_water.then(|| (c.pattern(art.ocean.w, 1.0), &art.ocean));
        let shallow = any_coast.then(|| {
            (
                SoftRows::new(&self.soft.shallow_mask, c),
                c.pattern(art.coast.w, 1.0),
            )
        });
        tp.mark("setup");
        const BAND: usize = 16;
        out.data_mut()
            .par_chunks_mut(4 * n * BAND)
            .enumerate()
            .for_each(|(band, rows)| {
                let mut st = layers.state();
                let mut sh_cache = RowCache::default();
                let mut sh_row = vec![0f32; n];
                for (k, row) in rows.chunks_mut(4 * n).enumerate() {
                    let py = band * BAND + k;
                    layers.prepare(&mut st, py);
                    if let Some((sr, _)) = &shallow {
                        sr.row(&mut sh_cache, py, &mut sh_row);
                    }
                    #[allow(clippy::needless_range_loop)]
                    for px in 0..n {
                        let k = py * n + px;
                        // 4-6. The land, cut to the mask.
                        let m = mask[k];
                        let l = if m > 0 {
                            scale(layers.at(&st, px, py), m as f32 / 255.0)
                        } else {
                            [0.0; 4]
                        };
                        if l[3] >= 254.5 / 255.0 {
                            store(row, px, l);
                            continue;
                        }
                        // 1. Deep water, the ocean watercolour (where the chunk has water) and its mottle.
                        let mut d = deep;
                        if let Some(((ox, oy), tex)) = &ocean {
                            d = over(d, scale(bilerp4(&tex.data, tex.w, ox, px, oy, py), 0.92));
                        }
                        if any_water {
                            d = soft_light(d, scale(layers.mottle(px, py), sea_mottle));
                        }
                        // 2. The painted shallows, cut to the wobbly coast mask.
                        if let Some((_, (tx, ty))) = &shallow {
                            let a = sh_row[px];
                            if a > 0.0 {
                                let t = bilerp4(&art.coast.data, art.coast.w, tx, px, ty, py);
                                d = over(d, scale(t, q8(a) * 0.94));
                            }
                        }
                        // 3. The shoreline lines.
                        if lines[4 * k + 3] != 0 {
                            d = over(d, load(&lines, k));
                        }
                        store(row, px, over(d, l));
                    }
                }
            });
        tp.mark("base");
        // 8. The ground glyphs and the woods (organic terrain draws them under the grid).
        let fv = self.feature_view(c);
        let city = |i: usize| self.towns[i].is_some();
        let ft = features::Tiles {
            explored: &land.explored,
            visible: &land.visible,
            terrain: &land.terrain,
            imp: &land.imp,
            city: &city,
        };
        let lib = &self.art.library;
        features::draw_glyphs(out, lib, &fv, &ft, tiles);
        let mut picked: Vec<usize> = tiles
            .iter()
            .flat_map(|&i| self.trees_by_tile[i].iter().map(|&k| k as usize))
            .collect();
        picked.sort_unstable();
        let mills = features::forest_mills(lib, &fv, &ft, tiles);
        if !picked.is_empty() || !mills.is_empty() {
            banded(out, |cv| {
                features::draw_forest_with_mills(cv, lib, &fv, &ft, &self.trees, &picked, &mills)
            });
        }
        tp.mark("glyphs, woods");
        // 7. Grid: each shared edge once, land edges darker than sea edges, a cased line where it touches organic art.
        self.paint_grid(out, c, tiles);
        tp.mark("grid");
        // 9. Rivers.
        let rv = rivers::View {
            x0: c.x0,
            y0: c.y0,
            x1: c.x0 + c.cw,
            y1: c.y0 + c.cw,
            s: c.s,
            px: c.px,
        };
        let river_caps = rivers::prepare(&self.rivers, &rv);
        if !river_caps.is_empty() {
            banded(out, |cv| rivers::draw_prepared(cv, &river_caps));
        }
        tp.mark("rivers");
        // Remembered towns and pieces sit under the fog wash with their land.
        let fog_pieces = features::collect_pieces(lib, &fv, &ft, tiles, false);
        let fog_towns = self.collect_towns(c, tiles, false);
        if !fog_pieces.is_empty() || !fog_towns.is_empty() {
            banded(out, |cv| {
                features::draw_collected_pieces(cv, &fv, &fog_pieces, false);
                self.paint_collected_towns(cv, c, &fog_towns, false);
            });
        }
        tp.mark("remembered towns");
        // 10. Fog: desaturate and wash explored-but-unseen hexes.
        let mut fog = PathBuilder::new();
        let mut any_fog = false;
        for &i in tiles {
            if land.explored[i] && !land.visible[i] {
                hex_path(
                    &mut fog,
                    center_x(i, land.w),
                    center_y(i, land.w),
                    HEX_SIZE + 0.5 * K,
                    false,
                    c.map(),
                );
                any_fog = true;
            }
        }
        let fog = if any_fog { fog.finish() } else { None };
        if let Some(fog) = &fog {
            let mut p = paint(Rgba::hexa(0x808080, style::FOG_DESAT));
            p.blend_mode = BlendMode::Saturation;
            out.fill_path(fog, &p, FillRule::Winding, Transform::identity(), None);
            let p = paint(style::FOG_TINT.with_alpha(style::FOG_ALPHA));
            out.fill_path(fog, &p, FillRule::Winding, Transform::identity(), None);
        }
        tp.mark("fog");
        // 11. Territory above the fog tint, then the pieces and towns in sight.
        self.paint_territory(out, c, tiles);
        tp.mark("territory");
        let vis_pieces = features::collect_pieces(lib, &fv, &ft, tiles, true);
        let vis_towns = self.collect_towns(c, tiles, true);
        if !vis_pieces.is_empty() || !vis_towns.is_empty() {
            banded(out, |cv| {
                features::draw_collected_pieces(cv, &fv, &vis_pieces, true);
                self.paint_collected_towns(cv, c, &vis_towns, true);
            });
        }
        tp.mark("towns");
        // 12. Fog hatch and the edge of current vision.
        if let Some(fog) = &fog {
            let pitch = self.fog_hatch.width() as f64;
            let shift = |v: f64| -(v * c.s).rem_euclid(pitch) as f32;
            let p = Paint {
                anti_alias: true,
                shader: Pattern::new(
                    self.fog_hatch.as_ref(),
                    SpreadMode::Repeat,
                    tiny_skia::FilterQuality::Bilinear,
                    style::FOG_HATCH_ALPHA,
                    Transform::from_translate(shift(c.x0), shift(c.y0)),
                ),
                ..Paint::default()
            };
            out.fill_path(fog, &p, FillRule::Winding, Transform::identity(), None);
            let mut pb = PathBuilder::new();
            let (vis, exp) = (&land.visible, &land.explored);
            self.edges(
                &mut pb,
                c,
                tiles,
                |i| vis[i],
                |nb| nb.is_some_and(|j| exp[j]),
            );
            stroke(out, pb, style::FOG_EDGE, c.px * c.s, LineCap::Butt, None);
        }
        tp.mark("hatch");
    }

    /// One improvement ground's soft union mask over the chunk (`paintChunk` "Painted improvement ground"), or None
    /// when no tile in reach has it.
    fn imp_mask(&self, c: &Ctx, tiles: &[usize], codes: &[u8], kind: ImpKind) -> Option<Vec<f32>> {
        let land = &self.land;
        let has = |i: usize| codes.contains(&land.imp[i]);
        if !tiles.iter().any(|&i| has(i)) {
            return None;
        }
        let n = CHUNK;
        let look = kind.look();
        let disc_r = HEX_SIZE * look.reach;
        let r0 = disc_r * look.inner;
        // The gradient's alpha at world distance d from its centre (stops 0: 1, 0.55: mid, 1: 0; padded).
        let grad = move |d: f64| -> f32 {
            let t = ((d - r0) / (disc_r - r0)).clamp(0.0, 1.0) as f32;
            if t <= 0.55 {
                1.0 + (look.mid - 1.0) * (t / 0.55)
            } else {
                look.mid * (1.0 - (t - 0.55) / 0.45)
            }
        };
        let mut a = vec![0f32; n * n];
        let mut last = None;
        for &i in tiles {
            if !has(i) {
                continue;
            }
            let (wx, wy) = (center_x(i, land.w), center_y(i, land.w));
            last = Some((wx, wy));
            let (dx, dy) = ((wx - c.x0) * c.s, (wy - c.y0) * c.s);
            let rd = disc_r * c.s;
            let r_out = rd + 0.5;
            let r_out2 = r_out * r_out;
            let xa = ((dx - rd - 1.0).floor().max(0.0) as usize).min(n);
            let xb = ((dx + rd + 1.0).ceil().max(0.0) as usize).min(n);
            let ya = ((dy - rd - 1.0).floor().max(0.0) as usize).min(n);
            let yb = ((dy + rd + 1.0).ceil().max(0.0) as usize).min(n);
            for y in ya..yb {
                let ddy = y as f64 + 0.5 - dy;
                let ddy2 = ddy * ddy;
                let row_k = y * n;
                for x in xa..xb {
                    let ddx = x as f64 + 0.5 - dx;
                    let dd2 = ddx * ddx + ddy2;
                    if dd2 >= r_out2 {
                        continue;
                    }
                    let dd = dd2.sqrt();
                    let cov = (rd - dd + 0.5).clamp(0.0, 1.0) as f32;
                    if cov <= 0.0 {
                        continue;
                    }
                    let v = grad(dd / c.s) * cov;
                    let k = row_k + x;
                    a[k] = v + a[k] * (1.0 - v);
                }
            }
        }
        if look.edge {
            // Fields stop at the edge of any non-farm tile: stepped hex outlines erase the spill. The erase is filled
            // with the canvas's current fill style, the last farm's gradient (as the web paints it), so it only bites
            // within that disc.
            let mut cut: Vec<usize> = Vec::new();
            for &i in tiles {
                if !has(i) {
                    continue;
                }
                for e in 0..6 {
                    if let Some(j) = neighbor_index(i, e, land.w, land.h)
                        && !has(j)
                        && !cut.contains(&j)
                    {
                        cut.push(j);
                    }
                }
            }
            if let (false, Some((lx, ly))) = (cut.is_empty(), last) {
                let (ldx, ldy) = ((lx - c.x0) * c.s, (ly - c.y0) * c.s);
                let mut cov = Mask::new(n as u32, n as u32).expect("mask");
                for (rad, alpha) in FIELD_EDGE_FEATHER {
                    cov.clear();
                    let mut pb = PathBuilder::new();
                    for &j in &cut {
                        hex_path(
                            &mut pb,
                            center_x(j, land.w),
                            center_y(j, land.w),
                            HEX_SIZE * rad,
                            false,
                            c.map(),
                        );
                    }
                    let Some(path) = pb.finish() else { continue };
                    cov.fill_path(&path, FillRule::Winding, true, Transform::identity());
                    for (k, &cv) in cov.data().iter().enumerate() {
                        if cv == 0 || a[k] == 0.0 {
                            continue;
                        }
                        let (x, y) = ((k % n) as f64 + 0.5 - ldx, (k / n) as f64 + 0.5 - ldy);
                        let g = grad((x * x + y * y).sqrt() / c.s);
                        a[k] *= 1.0 - alpha * g * cv as f32 / 255.0;
                    }
                }
            }
        }
        let ge = &self.soft.ground_extent;
        let ax = Axis::clamp(n, ge.w, (c.x0 - ge.ox) * ge.scale, ge.scale / c.s);
        let ay = Axis::clamp(n, ge.h, (c.y0 - ge.oy) * ge.scale, ge.scale / c.s);
        for py in 0..n {
            for px in 0..n {
                let k = py * n + px;
                if a[k] > 0.0 {
                    let e = if ax.ok[px] && ay.ok[py] {
                        bilerp1(&ge.data, ge.w, &ax, px, &ay, py)
                    } else {
                        0.0
                    };
                    a[k] = q8(q8(a[k]) * e);
                }
            }
        }
        Some(a)
    }

    fn feature_view(&self, c: &Ctx) -> features::View {
        features::View {
            x0: c.x0,
            y0: c.y0,
            s: c.s,
            zoom: c.zoom,
            w: self.land.w,
            h: self.land.h,
        }
    }

    /// Collect the explored towns in sight (or remembered) once per chunk (shared across parallel row bands).
    fn collect_towns<'a>(
        &'a self,
        c: &Ctx,
        tiles: &[usize],
        in_sight: bool,
    ) -> Vec<(f64, f64, &'a towns::Town, Vec<usize>)> {
        if self.art.cities.is_none() {
            return Vec::new();
        }
        let land = &self.land;
        let far = is_far(HEX_SIZE * c.zoom);
        let map = c.map();
        let mut out = Vec::new();
        for &i in tiles {
            let Some(town) = &self.towns[i] else { continue };
            if !land.explored[i] || land.visible[i] != in_sight {
                continue;
            }
            let blocked = if far {
                Vec::new()
            } else {
                towns::blocked_dirs(i, land.w, land.h, |j| (land.explored[j], land.terrain[j]))
            };
            let (x, y) = map(center_x(i, land.w), center_y(i, land.w));
            out.push((x as f64, y as f64, town, blocked));
        }
        out
    }

    /// `drawTowns`: draw pre-collected towns clipped to `cv`'s row band.
    fn paint_collected_towns(
        &self,
        cv: &mut sprite::Canvas,
        c: &Ctx,
        collected: &[(f64, f64, &towns::Town, Vec<usize>)],
        in_sight: bool,
    ) {
        let Some(art) = &self.art.cities else { return };
        let td = towns::TownDraw {
            art,
            s: c.s,
            far: is_far(HEX_SIZE * c.zoom),
            alpha: if in_sight { 1.0 } else { 0.75 },
        };
        for (x, y, town, blocked) in collected {
            td.draw(cv, *x, *y, town, blocked);
        }
    }

    fn paint_grid(&self, out: &mut Pixmap, c: &Ctx, tiles: &[usize]) {
        let land = &self.land;
        let (w, h) = (land.w, land.h);
        let px = c.px * c.s;
        let reach = (px * style::GRID_ART_CASING) as f32;
        let (mut lpb, mut wpb, mut apb) = (Segs::new(reach), Segs::new(reach), Segs::new(reach));
        let cr = corners();
        let map = c.map();
        for &i in tiles {
            if !land.explored[i] {
                continue;
            }
            let (cx, cy) = (center_x(i, w), center_y(i, w));
            for e in 0..3 {
                let Some(nb) = neighbor_index(i, e, w, h) else {
                    continue;
                };
                if !land.explored[nb] {
                    continue;
                }
                let wet = is_water(land.terrain[i]) && is_water(land.terrain[nb]);
                let (a, b) = (cr[e], cr[(e + 1) % 6]);
                let p0 = map(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
                let p1 = map(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
                if wet { &mut wpb } else { &mut lpb }.push(p0, p1);
                if land.cased_edge(i, nb) {
                    apb.push(p0, p1);
                }
            }
        }
        // The plain lines keep the round caps the glyph pass leaves on the canvas.
        if let Some(path) = wpb.path() {
            stroke_path(out, &path, style::GRID_WATER, px, LineCap::Round, None);
        }
        if let Some(path) = lpb.path() {
            stroke_path(out, &path, style::GRID, px, LineCap::Round, None);
        }
        if let Some(path) = apb.path() {
            for (col, wd) in [
                (style::GRID_ART_LIGHT, px * style::GRID_ART_CASING),
                (style::GRID_ART_DARK, px * style::GRID_ART_CORE),
            ] {
                stroke_path(out, &path, col, wd, LineCap::Round, None);
            }
        }
    }

    /// Territory, border look `c` (`drawBoldTerritory`): each empire's tint, an inner band and its lines, clipped to
    /// its own tiles so two neighbours' lines sit side by side.
    ///
    /// The web strokes the boundary (six ever narrower strokes for the band, then the seat line and its ink edge) with
    /// round caps. A round-capped stroke of width 2r covers exactly the pixels within r of the path, so here each
    /// stroke is drawn from the pixels' distance to the boundary segments, with a one-pixel antialiased edge.
    fn paint_territory(&self, out: &mut Pixmap, c: &Ctx, tiles: &[usize]) {
        let land = &self.land;
        let (w, h) = (land.w, land.h);
        let spec = style::BORDER_C;
        let mut owners: Vec<(u8, Vec<usize>)> = Vec::new();
        for &i in tiles {
            let Some(own) = land.owner[i] else { continue };
            if !land.explored[i] {
                continue;
            }
            match owners.iter_mut().find(|(o, _)| *o == own) {
                Some((_, l)) => l.push(i),
                None => owners.push((own, vec![i])),
            }
        }
        if owners.is_empty() {
            return;
        }
        let floor = |world: f64, min_px: f64| {
            if world > 0.0 {
                world.max(min_px * c.px)
            } else {
                0.0
            }
        };
        let ink = style::INK.with_alpha(spec.ink_alpha);
        let map = c.map();
        let cr = corners();
        let n = CHUNK;
        let depth = (floor(spec.band, spec.band_min) * c.s) as f32;
        let ink_w = (floor(spec.ink, spec.ink_min) * c.s) as f32;
        let line_w = (floor(spec.line, spec.line_min) * c.s) as f32;
        // Half-widths (px) of the strokes, in paint order: the band's six, then per path the seat line and the ink.
        let steps = 6;
        let reach = depth.max(ink_w * spec.shared as f32 + line_w) + 1.0;
        let mut clip = Mask::new(n as u32, n as u32).expect("clip");
        let mut d_free = vec![f32::INFINITY; n * n];
        let mut d_shared = vec![f32::INFINITY; n * n];
        for (owner, idx) in owners {
            let col = self
                .border
                .get(owner as usize)
                .copied()
                .unwrap_or(Rgba::hex(style::NO_SEAT_BORDER));
            let mut area = PathBuilder::new();
            for &i in &idx {
                hex_path(
                    &mut area,
                    center_x(i, w),
                    center_y(i, w),
                    HEX_SIZE + 0.4 * K,
                    false,
                    map,
                );
            }
            let Some(area) = area.finish() else { continue };
            let bb = area.bounds();
            if bb.right() < 0.0 || bb.bottom() < 0.0 || bb.left() > n as f32 || bb.top() > n as f32
            {
                continue;
            }
            out.fill_path(
                &area,
                &paint(col.with_alpha(spec.tint)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let (mut free, mut shared) = (Segs::new(reach), Segs::new(reach));
            for &i in &idx {
                let (cx, cy) = (center_x(i, w), center_y(i, w));
                for e in 0..6 {
                    let nb = neighbor_index(i, e, w, h);
                    let other = nb.filter(|&j| land.explored[j]);
                    if other.is_some_and(|j| land.owner[j] == Some(owner)) {
                        continue;
                    }
                    let (a, b) = (cr[e], cr[(e + 1) % 6]);
                    let p0 = map(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
                    let p1 = map(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
                    let meets = other.is_some_and(|j| land.owner[j].is_some());
                    if meets { &mut shared } else { &mut free }.push(p0, p1);
                }
            }
            if free.segs.is_empty() && shared.segs.is_empty() {
                continue;
            }
            // Only pixels inside the owner's area (the clip) and its box can change.
            clip.clear();
            clip.fill_path(&area, FillRule::Winding, true, Transform::identity());
            let x0 = (bb.left().floor().max(0.0) as usize).min(n);
            let x1 = (bb.right().ceil().max(0.0) as usize).min(n);
            let y0 = (bb.top().floor().max(0.0) as usize).min(n);
            let y1 = (bb.bottom().ceil().max(0.0) as usize).min(n);
            for d in [&mut d_free, &mut d_shared] {
                for y in y0..y1 {
                    d[y * n + x0..y * n + x1].fill(f32::INFINITY);
                }
            }
            let box_ = (x0, x1, y0, y1);
            distance_to(&mut d_free, &free.segs, reach, box_);
            distance_to(&mut d_shared, &shared.segs, reach, box_);
            let cov = |d: f32, r: f32| (r - d + 0.5).clamp(0.0, 1.0);
            // Grey alone reads as Germany's steel, so an empire not met yet has a dashed line, like its "?" disc.
            let dashes = self.unmet.contains(&owner).then(|| {
                let on = |segs: &[[(f32, f32); 2]], r: f32| dash_cover(segs, r, box_);
                (
                    on(&free.segs, ink_w + line_w),
                    on(&shared.segs, ink_w * spec.shared as f32 + line_w),
                )
            });
            let band_col = col.with_alpha(spec.band_alpha / steps as f32);
            let pre = |c: Rgba| [c.r * c.a, c.g * c.a, c.b * c.a, c.a];
            let (band_p, col_p, ink_p) = (pre(band_col), pre(col), pre(ink));
            let clip_d = clip.data();
            let shared_mul = spec.shared as f32;
            let rows = out.data_mut();
            for y in y0..y1 {
                let row_k = y * n;
                for x in x0..x1 {
                    let k = row_k + x;
                    let cl = clip_d[k] as f32 / 255.0;
                    if cl == 0.0 {
                        continue;
                    }
                    let df = d_free[k];
                    let ds = d_shared[k];
                    let da = df.min(ds);
                    if da > reach {
                        continue;
                    }
                    let mut p = load(rows, k);
                    for s in 0..steps {
                        let r = depth * (1.0 - s as f32 / steps as f32);
                        let a = cov(da, r) * cl;
                        if a > 0.0 {
                            p = over(p, scale(band_p, a));
                        }
                    }
                    for (d, mul, dash) in [
                        (df, 1.0, dashes.as_ref().map(|d| d.0[k])),
                        (ds, shared_mul, dashes.as_ref().map(|d| d.1[k])),
                    ] {
                        let iw = ink_w * mul;
                        let a = dash.unwrap_or_else(|| cov(d, iw + line_w)) * cl;
                        if a > 0.0 {
                            p = over(p, scale(col_p, a));
                        }
                        let a = cov(d, iw) * cl;
                        if a > 0.0 {
                            p = over(p, scale(ink_p, a));
                        }
                    }
                    store(rows, k, p);
                }
            }
        }
    }

    /// Whether the unexplored veil of the chunk has nothing in it, blur reach included (`veilIsEmpty`).
    fn veil_is_empty(&self, c: &Ctx) -> bool {
        let b = self.land.bounds;
        let reach = (3.0 * style::UNEXPLORED_BLUR * self.dpr + 2.0) / c.s;
        let (x0, y0, cw) = (c.x0, c.y0, c.cw);
        if x0 - reach < b[0] + HEX_W / 2.0 || x0 + cw + reach > b[2] - HEX_W / 2.0 {
            return false;
        }
        if y0 - reach < b[1] + HEX_SIZE / 2.0 || y0 + cw + reach > b[3] - HEX_SIZE / 2.0 {
            return false;
        }
        let m = reach + HEX_SIZE;
        tiles_in_rect(
            x0 - m,
            y0 - m,
            x0 + cw + m,
            y0 + cw + m,
            self.land.w,
            self.land.h,
        )
        .iter()
        .all(|&i| self.land.explored[i])
    }

    /// The unexplored veil: the chunk minus the explored hexes (as one union), parchment with a fine hatch, its edge
    /// softened by a blur.
    ///
    /// The web blurs the whole veil (parchment, hatch and holes) on a padded scratch canvas. The parchment and hatch
    /// are one periodic tile, so here the tile is blurred once ([`TerrainPainter::new`]) and only the veil's coverage
    /// is blurred per chunk; the two are multiplied. That differs from blurring their product only where the hatch
    /// meets a hole's soft edge, by a fraction of the hatch's 14% ink.
    fn paint_veil(&self, out: &mut Pixmap, c: &Ctx, tiles: &[usize], any_explored: bool) {
        let n = CHUNK;
        let sx = (c.x0 * c.s).round() as i64;
        let sy = (c.y0 * c.s).round() as i64;
        if !any_explored {
            let tile = &self.veil_tile;
            let pitch = tile.w;
            out.data_mut()
                .par_chunks_mut(4 * n)
                .enumerate()
                .for_each(|(py, row)| {
                    let ty = (py as i64 + sy).rem_euclid(pitch as i64) as usize;
                    for px in 0..n {
                        let tx = (px as i64 + sx).rem_euclid(pitch as i64) as usize;
                        let v = load(&tile.data, ty * pitch + tx);
                        store(row, px, over(load(row, px), v));
                    }
                });
            return;
        }
        let sigma = style::UNEXPLORED_BLUR * self.dpr;
        let tile = &self.veil_blur;
        let pad = (3.0 * sigma).ceil() as usize + 3;
        let side = CHUNK + 2 * pad;
        let mut known = PathBuilder::new();
        let mut any = false;
        let (x0, y0, s) = (c.x0, c.y0, c.s);
        let bmap = move |x: f64, y: f64| {
            (
                ((x - x0) * s + pad as f64) as f32,
                ((y - y0) * s + pad as f64) as f32,
            )
        };
        for &i in tiles {
            if self.land.explored[i] {
                hex_path(
                    &mut known,
                    center_x(i, self.land.w),
                    center_y(i, self.land.w),
                    HEX_SIZE + 0.6,
                    false,
                    bmap,
                );
                any = true;
            }
        }
        let mut a = vec![255u8; side * side];
        if let (true, Some(path)) = (any, known.finish()) {
            let mut cov = Mask::new(side as u32, side as u32).expect("veil");
            cov.fill_path(&path, FillRule::Winding, true, Transform::identity());
            for (v, &k) in a.iter_mut().zip(cov.data()) {
                *v = 255 - k;
            }
        }
        raster::blur_u8(&mut a, side, side, 1, sigma);
        // The hatch is in device px, anchored at the level's origin: texel = chunk px + x0 * s (a whole number).
        let pitch = tile.w;
        out.data_mut()
            .par_chunks_mut(4 * n)
            .enumerate()
            .for_each(|(py, row)| {
                let ty = (py as i64 + sy).rem_euclid(pitch as i64) as usize;
                let arow = &a[(py + pad) * side + pad..];
                for (px, &av) in arow[..n].iter().enumerate() {
                    if av == 0 {
                        continue;
                    }
                    let tx = (px as i64 + sx).rem_euclid(pitch as i64) as usize;
                    let v = load(&tile.data, ty * pitch + tx);
                    if av == 255 {
                        store(row, px, over(load(row, px), v));
                    } else {
                        store(row, px, over(load(row, px), scale(v, av as f32 / 255.0)));
                    }
                }
            });
    }

    /// Boundary edges of tiles where `inside` holds and the neighbour does not (and `want(neighbour)`).
    fn edges(
        &self,
        pb: &mut PathBuilder,
        c: &Ctx,
        tiles: &[usize],
        inside: impl Fn(usize) -> bool,
        want: impl Fn(Option<usize>) -> bool,
    ) {
        let (w, h) = (self.land.w, self.land.h);
        let cr = corners();
        let map = c.map();
        for &i in tiles {
            if !inside(i) {
                continue;
            }
            let (cx, cy) = (center_x(i, w), center_y(i, w));
            for e in 0..6 {
                let nb = neighbor_index(i, e, w, h);
                if nb.is_some_and(&inside) || !want(nb) {
                    continue;
                }
                let (a, b) = (cr[e], cr[(e + 1) % 6]);
                let p0 = map(cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
                let p1 = map(cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
                pb.move_to(p0.0, p0.1);
                pb.line_to(p1.0, p1.1);
            }
        }
    }
}

/// The chunk being painted.
struct Ctx {
    x0: f64,
    y0: f64,
    /// Device px per world px.
    s: f64,
    /// World size of the chunk.
    cw: f64,
    /// One CSS pixel in world units.
    px: f64,
    /// CSS px per world px the chunk is drawn for.
    zoom: f64,
}

impl Ctx {
    /// Pixel to texel axes for a world-space pattern of `size` texels, `m` world px per texel, repeating.
    fn pattern(&self, size: usize, m: f64) -> (Axis, Axis) {
        (
            Axis::repeat(CHUNK, size, self.x0 / m, 1.0 / (self.s * m)),
            Axis::repeat(CHUNK, size, self.y0 / m, 1.0 / (self.s * m)),
        )
    }

    /// Pixel to texel axes for a soft layer drawn over the map (`drawSoft`).
    fn soft_axes(&self, sf: &Soft) -> (Axis, Axis) {
        (
            Axis::clamp(CHUNK, sf.w, (self.x0 - sf.ox) * sf.scale, sf.scale / self.s),
            Axis::clamp(CHUNK, sf.h, (self.y0 - sf.oy) * sf.scale, sf.scale / self.s),
        )
    }

    fn map(&self) -> impl Fn(f64, f64) -> (f32, f32) + Copy {
        let (x0, y0, s) = (self.x0, self.y0, self.s);
        move |x, y| (((x - x0) * s) as f32, ((y - y0) * s) as f32)
    }
}

/// A soft layer resampled to the chunk a row at a time: each source row is resampled across the chunk once and kept
/// while the rows below still need it (the layers are 2 to 20 times coarser than a chunk's pixels).
struct SoftRows<'a> {
    soft: &'a Soft,
    x: Axis,
    y: Axis,
    span: Option<(usize, usize)>,
}

/// The two source rows a [`SoftRows`] last resampled.
struct RowCache {
    rows: [(usize, Vec<f32>); 2],
}

impl Default for RowCache {
    fn default() -> RowCache {
        RowCache {
            rows: [(usize::MAX, Vec::new()), (usize::MAX, Vec::new())],
        }
    }
}

impl<'a> SoftRows<'a> {
    fn new(soft: &'a Soft, c: &Ctx) -> SoftRows<'a> {
        let (x, y) = c.soft_axes(soft);
        let span = x.span();
        SoftRows { soft, x, y, span }
    }

    /// The cache slot holding source row `r` (resampled across), loading it over the row `keep` is not.
    fn slot(&self, cache: &mut RowCache, r: usize, keep: usize) -> usize {
        if let Some(k) = cache.rows.iter().position(|(row, _)| *row == r) {
            return k;
        }
        let k = if cache.rows[0].0 == keep { 1 } else { 0 };
        let (sw, ch) = (self.soft.w, self.soft.c);
        let buf = &mut cache.rows[k].1;
        buf.clear();
        buf.resize(CHUNK * ch, 0.0);
        if let Some((a, b)) = self.span {
            let src = &self.soft.data[r * sw * ch..(r + 1) * sw * ch];
            for px in a..b {
                let (x0, x1, fx) = (
                    self.x.i0[px] as usize * ch,
                    self.x.i1[px] as usize * ch,
                    self.x.f[px],
                );
                for c in 0..ch {
                    let (p, q) = (src[x0 + c] as f32, src[x1 + c] as f32);
                    buf[px * ch + c] = (p + (q - p) * fx) * (1.0 / 255.0);
                }
            }
        }
        cache.rows[k].0 = r;
        k
    }

    /// Output row `py` into `out` (CHUNK times the layer's channels, 0..1, premultiplied); zero outside the layer.
    fn row(&self, cache: &mut RowCache, py: usize, out: &mut [f32]) {
        if !self.y.ok[py] || self.span.is_none() {
            out.fill(0.0);
            return;
        }
        let (i0, i1, fy) = (self.y.i0[py] as usize, self.y.i1[py] as usize, self.y.f[py]);
        let k0 = self.slot(cache, i0, i1);
        let k1 = self.slot(cache, i1, i0);
        let (a, b) = (&cache.rows[k0].1, &cache.rows[k1].1);
        for ((o, &p), &q) in out.iter_mut().zip(a).zip(b) {
            *o = p + (q - p) * fy;
        }
    }
}

/// The land layers of one chunk (colour field, hillshade, mottle, grain, painted grounds, improvement grounds,
/// underlay, relief and rock detail), ready to composite per pixel as the web's `sc.land` canvas does.
struct LandLayers<'a> {
    color: SoftRows<'a>,
    relief: SoftRows<'a>,
    under: SoftRows<'a>,
    extent: SoftRows<'a>,
    grounds: Vec<(SoftRows<'a>, &'a Image)>,
    mottle: (Axis, Axis),
    mottle_img: &'a Image,
    grain: &'a Image,
    tex: (Axis, Axis),
    imps: Vec<(Vec<f32>, &'a Image, f32)>,
    imp_axes: (Axis, Axis),
    under_alpha: f32,
    hit: Vec<(&'a Relief, Axis, Axis)>,
    detail: (Axis, Axis),
    rock_detail: &'a Image,
}

/// One band's row buffers and caches for [`LandLayers`].
struct LandRow {
    color: Vec<f32>,
    relief: Vec<f32>,
    under: Vec<f32>,
    extent: Vec<f32>,
    grounds: Vec<Vec<f32>>,
    caches: Vec<RowCache>,
}

impl<'a> LandLayers<'a> {
    fn new(p: &'a TerrainPainter, c: &Ctx, tiles: &[usize]) -> LandLayers<'a> {
        let (art, land, sf) = (&*p.art, &p.land, &p.soft);
        let n = CHUNK;
        let grounds = sf
            .ground
            .iter()
            .filter(|(k, _)| {
                *k != Terrain::Tundra
                    || tiles
                        .iter()
                        .any(|&i| land.explored[i] && land.terrain[i] == Some(Terrain::Tundra))
            })
            .filter_map(|(k, m)| Some((SoftRows::new(m, c), art.ground(*k)?)))
            .collect();
        // Improvement grounds, at near and normal zoom only.
        let imps = if bakes_fields(c.zoom) {
            IMP_LAYERS
                .iter()
                .filter_map(|(codes, kind)| {
                    p.imp_mask(c, tiles, codes, *kind)
                        .map(|m| (m, kind.texture(art), kind.look().alpha))
                })
                .collect()
        } else {
            Vec::new()
        };
        let hit = p
            .relief
            .iter()
            .filter(|r| {
                let [a, b, cc, d] = r.rect();
                !(a > c.x0 + c.cw || b > c.y0 + c.cw || cc < c.x0 || d < c.y0)
            })
            .map(|r| {
                let pt = &r.patch;
                let ps = pt.scale as f64;
                (
                    r,
                    Axis::clamp(n, pt.w as usize, (c.x0 - pt.x0 as f64) * ps, ps / c.s),
                    Axis::clamp(n, pt.h as usize, (c.y0 - pt.y0 as f64) * ps, ps / c.s),
                )
            })
            .collect();
        LandLayers {
            color: SoftRows::new(&sf.color, c),
            relief: SoftRows::new(&sf.relief, c),
            under: SoftRows::new(&sf.under, c),
            extent: SoftRows::new(&sf.ground_extent, c),
            grounds,
            mottle: c.pattern(256, 4.0),
            mottle_img: raster::mottle(),
            grain: raster::grain(),
            tex: c.pattern(1024, 1.0),
            imps,
            imp_axes: c.pattern(512, 0.42),
            under_alpha: if is_far(HEX_SIZE * c.zoom) { 0.5 } else { 1.0 },
            hit,
            detail: c.pattern(512, 1.0 / ROCK_DETAIL_TEXELS as f64),
            rock_detail: &art.rock_detail,
        }
    }

    fn state(&self) -> LandRow {
        LandRow {
            color: vec![0.0; 4 * CHUNK],
            relief: vec![0.0; 4 * CHUNK],
            under: vec![0.0; 4 * CHUNK],
            extent: vec![0.0; CHUNK],
            grounds: self.grounds.iter().map(|_| vec![0.0; CHUNK]).collect(),
            caches: (0..4 + self.grounds.len())
                .map(|_| RowCache::default())
                .collect(),
        }
    }

    /// Resample the soft layers for output row `py`.
    fn prepare(&self, st: &mut LandRow, py: usize) {
        let (c, rest) = st.caches.split_at_mut(4);
        self.color.row(&mut c[0], py, &mut st.color);
        self.relief.row(&mut c[1], py, &mut st.relief);
        self.under.row(&mut c[2], py, &mut st.under);
        self.extent.row(&mut c[3], py, &mut st.extent);
        for ((g, _), (cache, out)) in self
            .grounds
            .iter()
            .zip(rest.iter_mut().zip(st.grounds.iter_mut()))
        {
            g.row(cache, py, out);
        }
    }

    /// The grey mottle at a pixel (opaque).
    #[inline(always)]
    fn mottle(&self, px: usize, py: usize) -> Px {
        bilerp4(
            &self.mottle_img.data,
            256,
            &self.mottle.0,
            px,
            &self.mottle.1,
            py,
        )
    }

    /// The land at a chunk pixel, before the coast mask (`prepare` has run for its row).
    #[inline]
    fn at(&self, st: &LandRow, px: usize, py: usize) -> Px {
        let px4 = |v: &[f32]| -> Px { [v[4 * px], v[4 * px + 1], v[4 * px + 2], v[4 * px + 3]] };
        let mut l = px4(&st.color);
        l = over(l, scale(px4(&st.relief), style::RELIEF));
        l = soft_light(l, scale(self.mottle(px, py), style::MOTTLE));
        let ga = self.grain.data[4 * ((py % 256) * 256 + px % 256) + 3] as f32 / 255.0;
        l = over(l, [0.0, 0.0, 0.0, ga * style::GRAIN]);
        let extent = st.extent[px];
        if extent > 0.0 {
            for (k, (_, tex)) in self.grounds.iter().enumerate() {
                let a = st.grounds[k][px];
                if a <= 0.0 {
                    continue;
                }
                let t = bilerp4(&tex.data, tex.w, &self.tex.0, px, &self.tex.1, py);
                l = over(l, scale(t, q8(q8(a) * extent) * 0.9));
            }
        }
        for (im, tex, alpha) in &self.imps {
            let a = im[py * CHUNK + px];
            if a > 0.0 {
                let t = bilerp4(&tex.data, tex.w, &self.imp_axes.0, px, &self.imp_axes.1, py);
                l = over(l, scale(t, a * alpha));
            }
        }
        let u = px4(&st.under);
        if u[3] > 0.0 {
            l = multiply(l, scale(u, self.under_alpha));
        }
        if !self.hit.is_empty() {
            let mut rock = 0.0f32;
            for (r, x, y) in &self.hit {
                if !(x.ok[px] && y.ok[py]) {
                    continue;
                }
                let rp = bilerp4(&r.rgba.data, r.rgba.w, x, px, y, py);
                if rp[3] > 0.0 {
                    l = over(l, rp);
                }
                let ra = bilerp1(&r.rock, r.rgba.w, x, px, y, py);
                rock = ra + rock * (1.0 - ra);
            }
            if rock > 0.0 {
                let d = bilerp4(
                    &self.rock_detail.data,
                    512,
                    &self.detail.0,
                    px,
                    &self.detail.1,
                    py,
                );
                l = multiply(l, scale(d, q8(rock)));
            }
        }
        l
    }
}

/// Line segments in chunk pixels, stroked as one path. Round-capped segments that meet are chained into polylines
/// with round joins first: the same union of pixels, with far fewer caps for the stroker to build. Segments farther
/// than `reach` outside the chunk are dropped.
struct Segs {
    reach: f32,
    segs: Vec<[(f32, f32); 2]>,
}

impl Segs {
    fn new(reach: f32) -> Segs {
        Segs {
            reach,
            segs: Vec::new(),
        }
    }

    fn push(&mut self, a: (f32, f32), b: (f32, f32)) {
        let (lo, hi) = (-self.reach, CHUNK as f32 + self.reach);
        if (a.0 < lo && b.0 < lo)
            || (a.0 > hi && b.0 > hi)
            || (a.1 < lo && b.1 < lo)
            || (a.1 > hi && b.1 > hi)
        {
            return;
        }
        self.segs.push([a, b]);
    }

    fn path(&self) -> Option<tiny_skia::Path> {
        use std::collections::HashMap;
        let key = |p: (f32, f32)| ((p.0 * 16.0).round() as i64, (p.1 * 16.0).round() as i64);
        let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (k, s) in self.segs.iter().enumerate() {
            at.entry(key(s[0])).or_default().push(k);
            at.entry(key(s[1])).or_default().push(k);
        }
        let mut used = vec![false; self.segs.len()];
        let mut pb = PathBuilder::new();
        for k in 0..self.segs.len() {
            if used[k] {
                continue;
            }
            used[k] = true;
            let [a, mut end] = self.segs[k];
            pb.move_to(a.0, a.1);
            pb.line_to(end.0, end.1);
            while let Some(&j) = at
                .get(&key(end))
                .and_then(|l| l.iter().find(|&&j| !used[j]))
            {
                used[j] = true;
                let s = self.segs[j];
                end = if key(s[0]) == key(end) { s[1] } else { s[0] };
                pb.line_to(end.0, end.1);
            }
        }
        pb.finish()
    }
}

/// Lower `d` (px) to each pixel's distance from the nearest segment, within `reach` of a segment and inside `box_`
/// (x0, x1, y0, y1), from pixel centres.
fn distance_to(
    d: &mut [f32],
    segs: &[[(f32, f32); 2]],
    reach: f32,
    box_: (usize, usize, usize, usize),
) {
    if segs.is_empty() {
        return;
    }
    let (bx0, bx1, by0, by1) = box_;
    // Track squared distances across all segments, taking sqrt once at the end.
    // Because f32::sqrt is monotonic, min(d2).sqrt() is bit-identical to min(d2.sqrt()).
    for &[a, b] in segs {
        let xa = ((a.0.min(b.0) - reach).floor().max(bx0 as f32) as usize).min(bx1);
        let xb = ((a.0.max(b.0) + reach).ceil().max(0.0) as usize).min(bx1);
        let ya = ((a.1.min(b.1) - reach).floor().max(by0 as f32) as usize).min(by1);
        let yb = ((a.1.max(b.1) + reach).ceil().max(0.0) as usize).min(by1);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-12);
        for y in ya..yb {
            let py = y as f32 + 0.5 - a.1;
            let row_k = y * CHUNK;
            for x in xa..xb {
                let px = x as f32 + 0.5 - a.0;
                let t = ((px * dx + py * dy) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (px - t * dx, py - t * dy);
                let dist2 = ex * ex + ey * ey;
                let k = row_k + x;
                if dist2 < d[k] {
                    d[k] = dist2;
                }
            }
        }
    }
    for y in by0..by1 {
        let row = &mut d[y * CHUNK + bx0..y * CHUNK + bx1];
        for v in row.iter_mut() {
            if v.is_finite() {
                *v = v.sqrt();
            }
        }
    }
}

/// How much of each pixel a dashed stroke of half-width `r` covers (`UNMET_DASH`): every segment is one hex edge, two
/// periods long, starting and ending half way through a dash, with butt ends.
fn dash_cover(
    segs: &[[(f32, f32); 2]],
    r: f32,
    (bx0, bx1, by0, by1): (usize, usize, usize, usize),
) -> Vec<f32> {
    let mut out = vec![0.0f32; CHUNK * CHUNK];
    for &[a, b] in segs {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / len, dy / len);
        let lo = |v: f32, min: usize, max: usize| (v.floor().max(min as f32) as usize).min(max);
        let hi = |v: f32, max: usize| (v.ceil().max(0.0) as usize).min(max);
        let reach = r + 1.0;
        for y in lo(a.1.min(b.1) - reach, by0, by1)..hi(a.1.max(b.1) + reach, by1) {
            for x in lo(a.0.min(b.0) - reach, bx0, bx1)..hi(a.0.max(b.0) + reach, bx1) {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let (t, off) = (px * ux + py * uy, (px * uy - py * ux).abs());
                let across = (r - off + 0.5).clamp(0.0, 1.0);
                if across == 0.0 {
                    continue;
                }
                let along = [(0.0, 0.125), (0.375, 0.625), (0.875, 1.0)]
                    .iter()
                    .map(|&(s, e): &(f32, f32)| {
                        (t - s * len + 0.5).clamp(0.0, 1.0) * (e * len - t + 0.5).clamp(0.0, 1.0)
                    })
                    .fold(0.0, f32::max);
                let k = y * CHUNK + x;
                out[k] = out[k].max(across * along);
            }
        }
    }
    out
}

#[cfg(test)]
#[test]
fn an_unmet_border_is_dashed_and_joins_at_its_corners() {
    // One 80 px edge along y = 40: a dash at each end and one in the middle.
    let cover = dash_cover(&[[(20.0, 40.0), (100.0, 40.0)]], 3.0, (0, CHUNK, 0, CHUNK));
    let at = |x: usize| cover[40 * CHUNK + x];
    assert_eq!([at(22), at(60), at(97)], [1.0; 3]);
    assert_eq!([at(18), at(40), at(80), at(102)], [0.0; 4]);
    assert_eq!(cover[46 * CHUNK + 60], 0.0);
}

/// Run `f` over row bands of a chunk's pixels in parallel; every sprite pass clips to its band, so the bands
/// together paint exactly what one pass over the whole chunk would.
fn banded(out: &mut Pixmap, f: impl Fn(&mut sprite::Canvas) + Sync) {
    const BAND: usize = 32;
    let w = out.width() as usize;
    out.data_mut()
        .par_chunks_mut(4 * w * BAND)
        .enumerate()
        .for_each(|(b, data)| {
            let h = data.len() / (4 * w);
            f(&mut sprite::Canvas {
                data,
                w,
                y0: b * BAND,
                h,
            });
        });
}

/// A canvas `Uint8` store of a 0..1 alpha.
#[inline(always)]
fn q8(v: f32) -> f32 {
    (v * 255.0).round() / 255.0
}

fn js_round(x: f64) -> f64 {
    crate::noise::js_round(x)
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c.skia());
    p.anti_alias = true;
    p
}

fn stroke(
    out: &mut Pixmap,
    pb: PathBuilder,
    col: Rgba,
    width: f64,
    cap: LineCap,
    clip: Option<&Mask>,
) {
    if let Some(path) = pb.finish() {
        stroke_path(out, &path, col, width, cap, clip);
    }
}

fn stroke_path(
    out: &mut Pixmap,
    path: &tiny_skia::Path,
    col: Rgba,
    width: f64,
    cap: LineCap,
    clip: Option<&Mask>,
) {
    let st = Stroke {
        width: width as f32,
        line_cap: cap,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    out.stroke_path(path, &paint(col), &st, Transform::identity(), clip);
}

/// `hatchTile`: 45-degree lines that tile seamlessly, `pitch` px square.
fn hatch_tile(col: Rgba, pitch: u32, width: f32) -> Pixmap {
    let mut pm = Pixmap::new(pitch.max(1), pitch.max(1)).expect("hatch");
    let p = pitch as f32;
    let mut pb = PathBuilder::new();
    for (a, b) in [
        ((-1.0, p + 1.0), (p + 1.0, -1.0)),
        ((-1.0, 1.0), (1.0, -1.0)),
        ((p - 1.0, p + 1.0), (p + 1.0, p - 1.0)),
    ] {
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
    }
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &paint(col), &st, Transform::identity(), None);
    }
    pm
}

/// The veil's periodic tile: parchment with the hatch over it.
fn veil_tile(hatch: &Pixmap) -> Image {
    let p = hatch.width() as usize;
    let u = style::UNEXPLORED;
    let mut img = Image::new(p, p);
    for k in 0..p * p {
        let v = over([u.r, u.g, u.b, 1.0], load(hatch.data(), k));
        store(&mut img.data, k, v);
    }
    img
}

/// A periodic tile blurred as part of an endless plane of itself.
fn blurred_tile(tile: &Image, sigma: f64) -> Image {
    let p = tile.w;
    let reps = 2 * ((3.0 * sigma + 4.0) / p as f64).ceil() as usize + 1;
    let side = p * reps;
    let mut big = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let k = (y % p) * p + x % p;
            big[4 * (y * side + x)..4 * (y * side + x) + 4]
                .copy_from_slice(&tile.data[4 * k..4 * k + 4]);
        }
    }
    raster::blur_u8(&mut big, side, side, 4, sigma);
    let mut out = Image::new(p, p);
    let o = (reps / 2) * p;
    for y in 0..p {
        let src = 4 * ((o + y) * side + o);
        out.data[4 * y * p..4 * (y + 1) * p].copy_from_slice(&big[src..src + 4 * p]);
    }
    out
}

/// Each player id's border colour (`mapBorderColor`): its seat faction's, a repeated faction moved to a free one.
/// The town on each tile (`update`'s `cityAt`, `wallAt` and `ownerEra`): finished Walls by their level, else Walls being
/// built (`sitesOf`: footings while a city builds Walls or the Walls of Constantinople, unless it builds a wonder).
fn towns_of(view: &PlayerView) -> Vec<Option<towns::Town>> {
    use legatum_core::types::{BuildingKind, ProductionItem};
    let (w, h) = (view.width, view.height);
    let mut out = vec![None; (w * h) as usize];
    let player = |id: PlayerId| view.players.iter().find(|p| p.id == id);
    for c in view.cities.iter() {
        let (col, row) = c.pos.to_offset();
        if col < 0 || row < 0 || col >= w || row >= h {
            continue;
        }
        let owner = player(c.owner);
        // The Swiss Alpine Redoubt says whose city it is, so before contact it is drawn as ordinary Walls.
        let bastion =
            owner.is_some_and(|p| p.faction == Faction::Switzerland && !people_hidden(view, p));
        let producing = c.detail.as_ref().and_then(|d| d.producing.as_ref());
        let builds_constantinople = c.constantinople_walls_stage > 0
            || (c.owner == view.me
                && matches!(
                    producing,
                    Some(ProductionItem::Building {
                        building: BuildingKind::WallsOfConstantinople
                    })
                ));
        let wall = if c.walls {
            Some(towns::Wall {
                ring: towns::ring_era_of(c.walls_level.max(1) as i64),
                bastion,
                constantinople: c.constantinople_walls,
                building: false,
            })
        } else {
            let wonder = matches!(producing, Some(ProductionItem::Wonder { .. }))
                || c.construction.is_some();
            let walls_site = c.walls_building
                || c.constantinople_walls_stage > 0
                || (c.owner == view.me
                    && matches!(
                        producing,
                        Some(ProductionItem::Building {
                            building: BuildingKind::Walls | BuildingKind::WallsOfConstantinople
                        })
                    ));
            (!wonder && walls_site).then_some(towns::Wall {
                ring: towns::ring_era_of(1),
                bastion,
                constantinople: builds_constantinople,
                building: true,
            })
        };
        out[(row * w + col) as usize] = Some(towns::Town {
            id: c.id.0 as i64,
            era: owner.map_or(0, |p| p.era.max(1) as usize - 1),
            population: c.population,
            wall,
        });
    }
    out
}

fn border_colors(view: &PlayerView) -> Vec<Rgba> {
    let mut players: Vec<(PlayerId, Faction)> =
        view.players.iter().map(|p| (p.id, p.faction)).collect();
    players.sort_by_key(|p| p.0.0);
    let factions: Vec<Faction> = players.iter().map(|p| p.1).collect();
    let mut free = Faction::ALL.iter().filter(|f| !factions.contains(f));
    let mut seen = Vec::new();
    let seats: Vec<Faction> = factions
        .iter()
        .map(|&f| {
            if seen.contains(&f) {
                free.next().copied().unwrap_or(f)
            } else {
                seen.push(f);
                f
            }
        })
        .collect();
    // seatFactions is indexed by position, which the web takes as the player id.
    let mut out = vec![Rgba::hex(style::NO_SEAT_BORDER); 256];
    for (k, f) in seats.into_iter().enumerate() {
        out[k] = Rgba::hex(style::seat_border(f));
    }
    for p in view.players.iter().filter(|p| people_hidden(view, p)) {
        out[p.id.0 as usize] = Rgba::hex(style::NO_SEAT_BORDER);
    }
    out
}

#[allow(dead_code)]
fn _assert_send_sync() {
    fn check<T: Send + Sync>() {}
    check::<TerrainPainter>();
}

/// Stage timings on stderr when `LEGATUM_TERRAIN_PROFILE` is set.
struct Prof(Option<std::time::Instant>);

impl Prof {
    fn new() -> Prof {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let on = *ON.get_or_init(|| std::env::var_os("LEGATUM_TERRAIN_PROFILE").is_some());
        Prof(on.then(std::time::Instant::now))
    }

    fn mark(&mut self, what: &str) {
        if let Some(t) = self.0 {
            eprintln!("  {what}: {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
            self.0 = Some(std::time::Instant::now());
        }
    }
}
