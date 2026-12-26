//! The blurred whole-map layers (`buildSoft` and `buildUnderlay` in `app/src/map/terrain.ts`): the blended land
//! colour, the hillshade, the shallows and their painted-coast mask, each open-ground biome's mask, the explored
//! land's sharp outline and the organic underlay. Low resolution (half or a quarter of a world px); chunks
//! sample them bilinearly.

use std::collections::HashMap;

use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, Transform};

use super::geom::{hex_path, wobbly_hex};
use super::raster::blur_u8;
use super::regions::SMALL_REGION;
use super::style::{self, K, Rgba};
use super::{Land, MARGIN};
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index, rnd};
use legatum_core::types::Terrain;

const SC_COLOR: f64 = 0.5;
const SC_SOFT: f64 = 0.25;

/// One soft layer: `c` channels (4 premultiplied RGBA, or 1 alpha) at `scale` px per world px, pixel (0, 0) at
/// world `(ox, oy)`.
#[derive(Clone)]
pub struct Soft {
    pub w: usize,
    pub h: usize,
    pub c: usize,
    pub data: Vec<u8>,
    pub scale: f64,
    pub ox: f64,
    pub oy: f64,
}

/// The open-ground kinds with a painted texture (`GROUND_KINDS`, plus Tundra when the map has explored tundra).
pub const GROUND_KINDS: [Terrain; 4] = [
    Terrain::Grassland,
    Terrain::Plains,
    Terrain::Desert,
    Terrain::Tundra,
];

#[derive(Clone)]
pub struct Softs {
    pub color: Soft,
    pub relief: Soft,
    pub shallow: Soft,
    pub shallow_mask: Soft,
    pub under: Soft,
    /// Per [`GROUND_KINDS`] entry; Tundra is None while no explored tundra exists.
    pub ground: Vec<(Terrain, Soft)>,
    pub ground_extent: Soft,
}

struct Frame {
    ox: f64,
    oy: f64,
    ww: f64,
    wh: f64,
}

impl Frame {
    fn size(&self, scale: f64) -> (usize, usize) {
        (
            ((self.ww * scale).ceil() as usize).max(1),
            ((self.wh * scale).ceil() as usize).max(1),
        )
    }
    /// World to layer px.
    fn map(&self, scale: f64) -> impl Fn(f64, f64) -> (f32, f32) + Copy {
        let (ox, oy) = (self.ox, self.oy);
        move |x, y| (((x - ox) * scale) as f32, ((y - oy) * scale) as f32)
    }
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c.skia());
    p.anti_alias = true;
    p
}

fn rgba_soft(fr: &Frame, scale: f64, draw: impl FnOnce(&mut Pixmap), sigma: f64) -> Soft {
    let (w, h) = fr.size(scale);
    let mut pm = Pixmap::new(w as u32, h as u32).expect("soft layer");
    draw(&mut pm);
    let mut data = pm.take();
    blur_u8(&mut data, w, h, 4, sigma);
    Soft {
        w,
        h,
        c: 4,
        data,
        scale,
        ox: fr.ox,
        oy: fr.oy,
    }
}

fn mask_soft(fr: &Frame, scale: f64, draw: impl FnOnce(&mut Mask), sigma: f64) -> Soft {
    let (w, h) = fr.size(scale);
    let mut m = Mask::new(w as u32, h as u32).expect("soft mask");
    draw(&mut m);
    let mut data = m.data().to_vec();
    blur_u8(&mut data, w, h, 1, sigma);
    Soft {
        w,
        h,
        c: 1,
        data,
        scale,
        ox: fr.ox,
        oy: fr.oy,
    }
}

fn fill(pm: &mut Pixmap, pb: PathBuilder, c: Rgba) {
    if let Some(p) = pb.finish() {
        pm.fill_path(
            &p,
            &paint(c),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn fill_mask(m: &mut Mask, pb: PathBuilder) {
    if let Some(p) = pb.finish() {
        m.fill_path(&p, FillRule::Winding, true, Transform::identity());
    }
}

pub fn build_soft(land: &Land) -> Softs {
    let (w, h) = (land.w, land.h);
    let b = land.bounds;
    let fr = Frame {
        ox: b[0] - MARGIN,
        oy: b[1] - MARGIN,
        ww: b[2] - b[0] + 2.0 * MARGIN,
        wh: b[3] - b[1] + 2.0 * MARGIN,
    };
    let n = (w * h) as usize;
    let explored = |i: usize| land.explored[i];
    let terrain = |i: usize| land.terrain[i];
    let water = |i: usize| super::is_water(land.terrain[i]);
    let cx = |i: usize| center_x(i, w);
    let cy = |i: usize| center_y(i, w);

    // Land colour: land hexes, plus water next to land and the unexplored rim painted with a neighbouring land
    // colour so the blur has no dark fringe; one fill per colour, in order of first use.
    let color = || {
        rgba_soft(
            &fr,
            SC_COLOR,
            |pm| {
                let map = fr.map(SC_COLOR);
                let mut buckets: Vec<([u8; 3], PathBuilder)> = Vec::new();
                let mut by_col: HashMap<[u8; 3], usize> = HashMap::new();
                for i in 0..n {
                    let src = if explored(i) && !water(i) {
                        Some(i)
                    } else {
                        (0..6)
                            .filter_map(|e| neighbor_index(i, e, w, h))
                            .find(|&nb| explored(nb) && !water(nb))
                    };
                    let Some(src) = src else { continue };
                    let col = land.terrain_color(src);
                    let k = *by_col.entry(col).or_insert_with(|| {
                        let idx = buckets.len();
                        buckets.push((col, PathBuilder::new()));
                        idx
                    });
                    wobbly_hex(&mut buckets[k].1, cx(i), cy(i), HEX_SIZE + 0.3 * K, map);
                }
                for (col, pb) in buckets {
                    let c =
                        Rgba::hex(((col[0] as u32) << 16) | ((col[1] as u32) << 8) | col[2] as u32);
                    fill(pm, pb, c);
                }
            },
            style::BLEND * K * SC_COLOR,
        )
    };

    // Hillshade: pseudo-elevation from terrain, lit from the north-west.
    let relief = || {
        rgba_soft(
            &fr,
            SC_SOFT,
            |pm| {
                let map = fr.map(SC_SOFT);
                let base = |t: Option<Terrain>| match t {
                    None => 0.1,
                    Some(Terrain::Ocean) => -0.5,
                    Some(Terrain::Coast) => -0.25,
                    Some(Terrain::Hills) => 0.55,
                    Some(Terrain::Mountains) => 1.0,
                    Some(Terrain::Forest) => 0.16,
                    Some(_) => 0.08,
                };
                let elev: Vec<f32> = (0..n)
                    .map(|i| (base(terrain(i)) + (rnd(i as i64, 3, 17) - 0.5) * 0.14) as f32)
                    .collect();
                let sm: Vec<f32> = (0..n)
                    .map(|i| {
                        let mut acc = elev[i] as f64 * 2.0;
                        let mut wsum = 2.0;
                        for e in 0..6 {
                            if let Some(nb) = neighbor_index(i, e, w, h) {
                                acc += elev[nb] as f64;
                                wsum += 1.0;
                            }
                        }
                        (acc / wsum) as f32
                    })
                    .collect();
                for i in 0..n {
                    if !explored(i) || water(i) {
                        continue;
                    }
                    let at = |j: Option<usize>| sm[j.unwrap_or(i)] as f64;
                    let nb = |e| neighbor_index(i, e, w, h);
                    let mut s = (at(nb(4)) - at(nb(1))) * 1.5 + (at(nb(3)) - at(nb(0))) * 0.5;
                    s += match terrain(i) {
                        Some(Terrain::Mountains) => 0.25,
                        Some(Terrain::Hills) => 0.12,
                        _ => 0.0,
                    };
                    let s = s.clamp(-1.0, 1.0);
                    if s.abs() < 0.04 {
                        continue;
                    }
                    let c = if s > 0.0 { style::LIGHT } else { style::SHADOW };
                    let mut pb = PathBuilder::new();
                    hex_path(&mut pb, cx(i), cy(i), HEX_SIZE, false, map);
                    fill(pm, pb, c.with_alpha(s.abs().min(1.0) as f32));
                }
            },
            9.0 * K * SC_SOFT,
        )
    };

    // Shallows: coast hexes blurred into the deep, and the wobbly mask the painted coast is cut to.
    let shallow = || {
        rgba_soft(
            &fr,
            SC_SOFT,
            |pm| {
                let map = fr.map(SC_SOFT);
                let mut pb = PathBuilder::new();
                for i in 0..n {
                    if explored(i) && terrain(i) == Some(Terrain::Coast) {
                        hex_path(&mut pb, cx(i), cy(i), HEX_SIZE * 1.05, false, map);
                    }
                }
                fill(pm, pb, style::SHALLOW);
            },
            12.0 * K * SC_SOFT,
        )
    };
    let shallow_mask = || {
        mask_soft(
            &fr,
            SC_SOFT,
            |m| {
                let map = fr.map(SC_SOFT);
                let mut pb = PathBuilder::new();
                for i in 0..n {
                    if explored(i) && terrain(i) == Some(Terrain::Coast) {
                        wobbly_hex(&mut pb, cx(i), cy(i), HEX_SIZE * 1.06, map);
                    }
                }
                fill_mask(m, pb);
            },
            10.0 * K * SC_SOFT,
        )
    };

    let any_tundra = (0..n).any(|i| explored(i) && terrain(i) == Some(Terrain::Tundra));
    let ground = || -> Vec<(Terrain, Soft)> {
        GROUND_KINDS
            .iter()
            .filter(|&&k| k != Terrain::Tundra || any_tundra)
            .map(|&kind| {
                let soft = mask_soft(
                    &fr,
                    SC_COLOR,
                    |m| {
                        let map = fr.map(SC_COLOR);
                        let mut pb = PathBuilder::new();
                        for i in 0..n {
                            if explored(i) && terrain(i) == Some(kind) {
                                wobbly_hex(&mut pb, cx(i), cy(i), HEX_SIZE + 0.3 * K, map);
                            }
                        }
                        fill_mask(m, pb);
                    },
                    1.8 * K * SC_COLOR,
                );
                (kind, soft)
            })
            .collect()
    };
    let ground_extent = || {
        mask_soft(
            &fr,
            SC_COLOR,
            |m| {
                let map = fr.map(SC_COLOR);
                let mut pb = PathBuilder::new();
                for i in 0..n {
                    if explored(i) && !water(i) {
                        hex_path(&mut pb, cx(i), cy(i), HEX_SIZE + 0.15 * K, false, map);
                    }
                }
                fill_mask(m, pb);
            },
            0.0,
        )
    };
    let (((color, relief), (shallow, shallow_mask)), ((ground, ground_extent), under)) =
        rayon::join(
            || {
                rayon::join(
                    || rayon::join(color, relief),
                    || rayon::join(shallow, shallow_mask),
                )
            },
            || {
                rayon::join(
                    || rayon::join(ground, ground_extent),
                    || build_underlay(land, &fr),
                )
            },
        );
    Softs {
        color,
        relief,
        shallow,
        shallow_mask,
        under,
        ground,
        ground_extent,
    }
}

/// The organic underlay: a soft wash under each big region (canopy shade under a wood, rock under a range, a little
/// earth under rolling hills), deeper toward the interior, kept inside the regions' own wobbly union.
fn build_underlay(land: &Land, fr: &Frame) -> Soft {
    let r = &land.regions;
    let w = land.w;
    let cx = |i: usize| center_x(i, w);
    let cy = |i: usize| center_y(i, w);
    let mut soft = rgba_soft(
        fr,
        SC_SOFT,
        |pm| {
            let map = fr.map(SC_SOFT);
            for k in 0..r.kind.len() {
                if r.size[k] <= SMALL_REGION {
                    continue;
                }
                let (col, a) = match r.kind[k] {
                    Terrain::Forest => (style::TREE_DARK, [0.15, 0.25, 0.32]),
                    Terrain::Mountains => (style::ROCK, [0.28, 0.36, 0.42]),
                    _ => (style::HILL_LINE, [0.16, 0.24, 0.3]),
                };
                for d in 0..3i8 {
                    let mut pb = PathBuilder::new();
                    let mut any = false;
                    for &i in &r.tiles[k] {
                        if r.edge[i].min(2) != d {
                            continue;
                        }
                        let size = HEX_SIZE * if d == 0 { 0.88 } else { 1.02 };
                        wobbly_hex(&mut pb, cx(i), cy(i), size, map);
                        any = true;
                    }
                    if any {
                        fill(pm, pb, col.with_alpha(a[d as usize]));
                    }
                }
            }
        },
        7.0 * K * SC_SOFT,
    );
    let mask = mask_soft(
        fr,
        SC_SOFT,
        |m| {
            let map = fr.map(SC_SOFT);
            let mut pb = PathBuilder::new();
            for k in 0..r.kind.len() {
                if r.size[k] > SMALL_REGION {
                    for &i in &r.tiles[k] {
                        wobbly_hex(&mut pb, cx(i), cy(i), HEX_SIZE * 0.92, map);
                    }
                }
            }
            fill_mask(m, pb);
        },
        3.0 * K * SC_SOFT,
    );
    // destination-in
    for (i, &a) in mask.data.iter().enumerate() {
        for c in 0..4 {
            let v = &mut soft.data[4 * i + c];
            *v = ((*v as u32 * a as u32 + 127) / 255) as u8;
        }
    }
    soft
}
