//! What stands on the painted land, drawn into the chunks as the web map's `TerrainCache` draws it in the default look
//! (organic terrain with the tree library): the ground glyphs (`drawGlyphs`: a lone tree or dune accent on open
//! ground, `groundTerrain.ts`, and the snow marks on tundra; forests, hills and mountains are the woods and the
//! relief instead), the woods (`drawForest`, `forest.ts` `drawTree`, with Lumber Mills among their trees,
//! `millPieces.ts`) and the loose improvement pieces (`drawLoosePieces`: mines, quarries, pastures, saltpetre works,
//! oil wells and quartz mines, `minePieces.ts` and its siblings).

use legatum_core::types::Terrain;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

use super::art::{Library, Piece, PieceSets};
use super::sprite::{Canvas, premul};
use super::style::{self, K};
use crate::forest::{TREE_H, Tree};
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index, rnd};

/// Improvement codes (`IMP_*` in terrain.ts) beyond the ones with a painted ground.
pub const IMP_LUMBER: u8 = 4;
pub const IMP_MINE: u8 = 5;
pub const IMP_QUARRY: u8 = 6;
pub const IMP_DEEP_MINE: u8 = 8;
pub const IMP_DEEP_QUARRY: u8 = 9;
pub const IMP_SALTPETRE: u8 = 10;
pub const IMP_OIL: u8 = 11;
pub const IMP_QUARTZ: u8 = 12;
use super::{IMP_PASTURE, IMP_RANCH};

/// How far a sawmill steps sideways, away from a city banner (`BANNER_SHIFT`).
const BANNER_SHIFT: f64 = HEX_SIZE * 0.22;

fn r(a: usize, b: i64, s: i64) -> f64 {
    rnd(a as i64, b, s)
}

/// The ground accent of an open tile (`groundFeature`): about one tile in ten, off centre, apart from its neighbours.
/// (x, y, size) in mockup units and whether it is the dune.
pub(crate) fn ground_feature(t: Terrain, c: i64, rr: i64) -> Option<(f64, f64, f64, bool)> {
    let k = match t {
        Terrain::Grassland => 0,
        Terrain::Plains => 1,
        Terrain::Desert => 2,
        _ => return None,
    };
    let salt = 901 + k;
    let score = rnd(c, rr, salt);
    if score >= 0.2 {
        return None;
    }
    let near: [(i64, i64); 6] = if rr & 1 == 1 {
        [(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)]
    } else {
        [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)]
    };
    if near
        .iter()
        .any(|&(dc, dr)| rnd(c + dc, rr + dr, salt) < score)
    {
        return None;
    }
    let angle = rnd(c, rr, 902) * std::f64::consts::PI * 2.0;
    let radius = 15.0 + rnd(c, rr, 903) * 4.0;
    let dune = t == Terrain::Desert;
    Some((
        angle.cos() * radius,
        angle.sin() * radius,
        if dune { 29.0 } else { 27.0 },
        dune,
    ))
}

/// The chunk being painted.
pub struct View {
    pub x0: f64,
    pub y0: f64,
    /// Device px per world px.
    pub s: f64,
    /// CSS px per world px the chunk is drawn for.
    pub zoom: f64,
    pub w: i32,
    pub h: i32,
}

impl View {
    fn dev(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x0) * self.s, (y - self.y0) * self.s)
    }
}

/// What the sprite layers read per tile.
pub struct Tiles<'a> {
    pub explored: &'a [bool],
    pub visible: &'a [bool],
    pub terrain: &'a [Option<Terrain>],
    pub imp: &'a [u8],
    pub city: &'a (dyn Fn(usize) -> bool + Sync),
}

impl Tiles<'_> {
    /// A hex just above a city (the city is its SE or SW neighbour) steps its sawmill or pieces away from the banner (`millShift`).
    fn shift(&self, v: &View, i: usize) -> f64 {
        banner_shift(i, v.w, v.h, self.city)
    }
}

/// `millShift` in `app/src/map/terrain.ts`: that step for one hex.
pub(crate) fn banner_shift(i: usize, w: i32, h: i32, is_city: &dyn Fn(usize) -> bool) -> f64 {
    let city = |e: usize| neighbor_index(i, e, w, h).is_some_and(is_city);
    if city(1) {
        -BANNER_SHIFT
    } else if city(2) {
        BANNER_SHIFT
    } else {
        0.0
    }
}

/// `drawGlyphs` in the default look: ground accents and tundra snow, on explored tiles without a city or organic art.
pub fn draw_glyphs(out: &mut Pixmap, lib: &Library, v: &View, t: &Tiles, tiles: &[usize]) {
    let mut snow = [PathBuilder::new(), PathBuilder::new()];
    let mut any_snow = [false, false];
    let n = out.width() as usize;
    let mut canvas = Canvas {
        w: n,
        y0: 0,
        h: out.height() as usize,
        data: out.data_mut(),
    };
    for &i in tiles {
        let Some(terrain) = t.terrain[i] else {
            continue;
        };
        if !t.explored[i] || (t.city)(i) || super::regions::organic_kind(Some(terrain)).is_some() {
            continue;
        }
        let (c, rr) = ((i as i32 % v.w) as i64, (i as i32 / v.w) as i64);
        let op = if t.visible[i] { 1.0 } else { style::FOG_GLYPH };
        let (cx, cy) = (center_x(i, v.w), center_y(i, v.w));
        match terrain {
            Terrain::Grassland | Terrain::Plains | Terrain::Desert => {
                let Some((fx, fy, size, dune)) = ground_feature(terrain, c, rr) else {
                    continue;
                };
                let sp = if dune {
                    &lib.accent_dune
                } else {
                    &lib.accent_tree
                };
                let (x, y) = v.dev(cx + (fx - size / 2.0) * K, cy + (fy - size / 2.0) * K);
                let d = size * K * v.s;
                canvas.draw(sp, (0.0, sp.h as f64), x, y, d, d, op * 0.72, false);
            }
            Terrain::Tundra => {
                let k = !t.visible[i] as usize;
                any_snow[k] = true;
                for j in 0..3 {
                    let ox = (r(c as usize, rr, 60 + j) - 0.5) * 27.0 * 1.1;
                    let oy = (r(c as usize, rr, 70 + j) - 0.5) * 27.0 * 0.9;
                    let rx = 4.0 + r(c as usize, rr, 80 + j) * 4.0;
                    let (x, y) = v.dev(cx + ox * K, cy + oy * K);
                    let (a, b) = (rx * K * v.s, 1.6 * K * v.s);
                    if let Some(rect) = Rect::from_xywh(
                        (x - a) as f32,
                        (y - b) as f32,
                        (2.0 * a) as f32,
                        (2.0 * b) as f32,
                    ) {
                        snow[k].push_oval(rect);
                    }
                }
            }
            _ => {}
        }
    }
    for (k, pb) in snow.into_iter().enumerate() {
        if !any_snow[k] {
            continue;
        }
        if let Some(path) = pb.finish() {
            let op = if k == 0 { 1.0 } else { style::FOG_GLYPH };
            let mut p = Paint::default();
            p.set_color(style::SNOW.with_alpha(style::SNOW.a * op).skia());
            p.anti_alias = true;
            out.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// `millTreeRole`: what one of a mill hex's trees becomes, by its offset from the hex centre.
fn mill_role(dx: f64, dy: f64, pick: f64, shift: f64) -> u8 {
    if ((dx - shift) / 1.35).hypot(dy) < HEX_SIZE * 0.26 {
        return 0; // cleared
    }
    if (dx / 1.35).hypot(dy) < HEX_SIZE * 0.66 && pick < 0.5 {
        return 1; // logs
    }
    2
}

/// `millTreePick` and `millTreeRole` for a tree of a mill hex: its role, and which log stack it may become. Keyed by the
/// tree's position, so another placing draws the same mill.
pub(crate) fn mill_tree(tr: &Tree, w: i32, shift: f64) -> (u8, usize) {
    let (ix, iy) = (
        crate::noise::js_round(tr.x * 4.0) as i64,
        crate::noise::js_round(tr.y * 4.0) as i64,
    );
    let (dx, dy) = (tr.x - center_x(tr.tile, w), tr.y - center_y(tr.tile, w));
    let log = (rnd(ix, iy, 313) * 8.0).floor() as usize;
    (mill_role(dx, dy, rnd(ix, iy, 311), shift), log)
}

/// Precomputed, foot-sorted sawmills for a chunk's tiles.
pub fn forest_mills(lib: &Library, v: &View, t: &Tiles, tiles: &[usize]) -> Vec<(f64, usize, f64)> {
    if !super::bakes_fields(v.zoom) {
        return Vec::new();
    }
    let mut mills: Vec<(f64, usize, f64)> = tiles
        .iter()
        .filter(|&&i| t.imp[i] == IMP_LUMBER && t.terrain[i] == Some(Terrain::Forest))
        .map(|&i| {
            let saw = &lib.sawmills[i % lib.sawmills.len()];
            (
                center_y(i, v.w) + saw.h * 0.4,
                i,
                center_x(i, v.w) + t.shift(v, i),
            )
        })
        .collect();
    mills.sort_by(|a, b| a.0.total_cmp(&b.0));
    mills
}

/// `drawForest`: the trees anchored on the chunk's tiles, back to front, with each Lumber Mill's sawmill among them.
pub fn draw_forest(
    out: &mut Canvas,
    lib: &Library,
    v: &View,
    t: &Tiles,
    trees: &[Tree],
    picked: &[usize],
    tiles: &[usize],
) {
    let mills = forest_mills(lib, v, t, tiles);
    draw_forest_with_mills(out, lib, v, t, trees, picked, &mills);
}

/// [`draw_forest`] using a precomputed sawmill list (shared across parallel row bands).
pub fn draw_forest_with_mills(
    out: &mut Canvas,
    lib: &Library,
    v: &View,
    t: &Tiles,
    trees: &[Tree],
    picked: &[usize],
    mills: &[(f64, usize, f64)],
) {
    let far = v.zoom * 36.0 < 22.0;
    let bakes = super::bakes_fields(v.zoom);
    let mill_wood =
        |i: usize| bakes && t.imp[i] == IMP_LUMBER && t.terrain[i] == Some(Terrain::Forest);
    let fog = |i: usize| if t.visible[i] { 1.0 } else { style::FOG_GLYPH };
    let shadow = premul([46, 52, 30], 0.2);
    let band_top = out.y0 as f64;
    let band_bot = (out.y0 + out.h) as f64;
    let piece = |out: &mut Canvas, p: &Piece, x: f64, y: f64, alpha: f32| {
        let top = (y - p.h - v.y0) * v.s;
        let bot = (y + p.h * 0.14 - v.y0) * v.s + 1.0;
        if bot < band_top || top > band_bot {
            return;
        }
        let (dx, dy) = v.dev(x + p.w * 0.06, y - p.h * 0.06);
        out.ellipse(
            dx,
            dy,
            p.w * 0.55 * v.s,
            p.h * 0.2 * v.s,
            shadow.map(|c| c * alpha),
        );
        let (x, y) = v.dev(x - p.w / 2.0, y - p.h);
        out.draw(
            &p.sprite,
            (0.0, p.sprite.h as f64),
            x,
            y,
            p.w * v.s,
            p.h * v.s,
            alpha,
            false,
        );
    };
    let draw_mill = |out: &mut Canvas, (foot, i, x): (f64, usize, f64)| {
        piece(out, &lib.sawmills[i % lib.sawmills.len()], x, foot, fog(i));
    };
    let mut next = 0;
    for &k in picked {
        let tr = &trees[k];
        while next < mills.len() && mills[next].0 <= tr.y {
            draw_mill(out, mills[next]);
            next += 1;
        }
        let alpha = fog(tr.tile);
        if mill_wood(tr.tile) {
            let (role, log) = mill_tree(tr, v.w, t.shift(v, tr.tile));
            if role == 0 {
                continue;
            }
            if role == 1 {
                piece(
                    out,
                    &lib.logs[log % lib.logs.len()],
                    tr.x,
                    tr.y + 1.0,
                    alpha,
                );
                continue;
            }
        }
        draw_tree(out, lib, v, tr, far, alpha);
    }
    while next < mills.len() {
        draw_mill(out, mills[next]);
        next += 1;
    }
}

/// `drawTree`: one tree, its trunk foot at (x, y). Far views draw half the trees, larger.
fn draw_tree(out: &mut Canvas, lib: &Library, v: &View, tr: &Tree, far: bool, alpha: f32) {
    if far && tr.rank > 0.5 {
        return;
    }
    let hgt = TREE_H * tr.scale * if far { 1.25 } else { 1.0 };
    let y_top = (tr.y + hgt * 0.02 - hgt - v.y0) * v.s;
    let y_bot = (tr.y + hgt * 0.13 - v.y0) * v.s + 1.0;
    if y_bot < out.y0 as f64 || y_top > (out.y0 + out.h) as f64 {
        return;
    }
    let set = if hgt * v.s > 44.0 {
        &lib.trees_large
    } else {
        &lib.trees_small
    };
    let Some(sp) = set.get(tr.group).and_then(|g| g.get(tr.sprite)) else {
        return;
    };
    let (sx, sy) = v.dev(tr.x + hgt * 0.12, tr.y + hgt * 0.02);
    out.ellipse(
        sx,
        sy,
        hgt * 0.34 * v.s,
        hgt * 0.11 * v.s,
        premul([46, 52, 30], 0.2 * alpha),
    );
    // The sprites' trunks stand about one texel above the bottom edge.
    let (x, y) = v.dev(tr.x - hgt / 2.0, tr.y + hgt * 0.02 - hgt);
    out.draw(
        sp,
        (0.0, sp.h as f64),
        x,
        y,
        hgt * v.s,
        hgt * v.s,
        alpha,
        tr.flip,
    );
}

/// A placed piece: which sprite, and its foot as an offset from the hex centre (world units).
type Spot<'a> = (&'a Piece, f64, f64);

fn pick(list: &[Piece], tile: usize, k: i64, salt: i64) -> &Piece {
    &list[((r(tile, k, salt) * list.len() as f64).floor() as usize) % list.len()]
}

const PI: f64 = std::f64::consts::PI;

/// `mineLayout`: the working above the centre, two or three spoil heaps, two details.
fn mine_layout(s: &PieceSets, tile: usize, shift: f64, upgraded: bool) -> Vec<Spot<'_>> {
    let flip = if r(tile, 9, 400) < 0.5 { -1.0 } else { 1.0 };
    let mut out = vec![(
        pick(&s.a, tile, 0, 401),
        shift - flip * HEX_SIZE * 0.05,
        -HEX_SIZE * 0.08,
    )];
    let angles = [0.25, 0.75, 0.5];
    let heaps = if upgraded || r(tile, 1, 402) < 0.5 {
        3
    } else {
        2
    };
    for k in 0..heaps {
        let a = PI * angles[k as usize] + (r(tile, k, 403) - 0.5) * 0.35;
        let rr = HEX_SIZE * (0.3 + r(tile, k, 404) * 0.14);
        out.push((
            pick(&s.b, tile, k, 405),
            shift + flip * a.cos() * rr * 1.2,
            a.sin() * rr * 0.7,
        ));
    }
    if !s.c.is_empty() {
        for k in 0..2 {
            let a = PI * (1.1 + 0.8 * k as f64) + (r(tile, k, 406) - 0.5) * 0.5;
            let rr = HEX_SIZE * (0.32 + r(tile, k, 407) * 0.1);
            out.push((
                pick(&s.c, tile, k, 408),
                shift - flip * a.cos() * rr * 1.2,
                a.sin() * rr * 0.7 + HEX_SIZE * 0.1,
            ));
        }
    }
    out
}

/// `quarryLayout`: a cut face, two block stacks (three when deep), one working.
fn quarry_layout(s: &PieceSets, tile: usize, shift: f64, upgraded: bool) -> Vec<Spot<'_>> {
    let flip = if r(tile, 9, 450) < 0.5 { -1.0 } else { 1.0 };
    let mut out = vec![(
        pick(&s.a, tile, 0, 451),
        shift - flip * HEX_SIZE * 0.08,
        -HEX_SIZE * 0.06,
    )];
    for k in 0..2 {
        let a = PI * (0.22 + 0.52 * k as f64) + (r(tile, k, 453) - 0.5) * 0.35;
        let rr = HEX_SIZE * (0.31 + r(tile, k, 454) * 0.11);
        out.push((
            pick(&s.b, tile, k, 455),
            shift + flip * a.cos() * rr * 1.15,
            a.sin() * rr * 0.68 + HEX_SIZE * 0.04,
        ));
    }
    let wa = PI * (1.25 + r(tile, 2, 456) * 0.45);
    let wr = HEX_SIZE * (0.32 + r(tile, 3, 457) * 0.09);
    out.push((
        pick(&s.c, tile, 0, 458),
        shift - flip * wa.cos() * wr * 1.15,
        wa.sin() * wr * 0.65 + HEX_SIZE * 0.08,
    ));
    if upgraded {
        let a = PI * 0.48 + (r(tile, 4, 459) - 0.5) * 0.25;
        let rr = HEX_SIZE * (0.36 + r(tile, 4, 460) * 0.08);
        out.push((
            pick(&s.b, tile, 2, 461),
            shift + flip * a.cos() * rr * 1.15,
            a.sin() * rr * 0.68 + HEX_SIZE * 0.06,
        ));
    }
    out
}

/// `pastureLayout`: a pen, a shelter or a detail, a detail; a Ranch always shows a shelter.
fn pasture_layout(s: &PieceSets, tile: usize, shift: f64, upgraded: bool) -> Vec<Spot<'_>> {
    let flip = if r(tile, 9, 500) < 0.5 { -1.0 } else { 1.0 };
    let mut out = vec![(
        pick(&s.a, tile, 0, 501),
        shift - flip * HEX_SIZE * 0.06,
        HEX_SIZE * 0.06,
    )];
    let with_shelter = !s.b.is_empty() && r(tile, 4, 502) < 0.5;
    let a1 = PI * (0.18 + r(tile, 1, 503) * 0.25);
    let r1 = HEX_SIZE * (0.34 + r(tile, 1, 504) * 0.08);
    let first = if with_shelter {
        pick(&s.b, tile, 0, 505)
    } else {
        pick(&s.c, tile, 0, 506)
    };
    out.push((
        first,
        shift + flip * a1.cos() * r1 * 1.12,
        a1.sin() * r1 * 0.65 + HEX_SIZE * 0.04,
    ));
    let a2 = PI * (0.72 + r(tile, 2, 507) * 0.24);
    let r2 = HEX_SIZE * (0.33 + r(tile, 2, 508) * 0.08);
    let n = s.c.len();
    let d_idx = ((r(tile, 0, 506) * n as f64).floor() as usize
        + 1
        + (r(tile, 2, 509) * (n.saturating_sub(1)).max(1) as f64).floor() as usize)
        % n;
    let second = if with_shelter {
        pick(&s.c, tile, 1, 510)
    } else {
        &s.c[d_idx]
    };
    out.push((
        second,
        shift + flip * a2.cos() * r2 * 1.12,
        a2.sin() * r2 * 0.65 + HEX_SIZE * 0.08,
    ));
    if upgraded && !with_shelter && !s.b.is_empty() {
        let a3 = PI * (1.28 + r(tile, 3, 511) * 0.28);
        let r3 = HEX_SIZE * (0.31 + r(tile, 3, 512) * 0.07);
        out.push((
            pick(&s.b, tile, 0, 505),
            shift - flip * a3.cos() * r3 * 1.12,
            a3.sin() * r3 * 0.62 + HEX_SIZE * 0.04,
        ));
    }
    out
}

/// The shared shape of the saltpetre, oil and quartz layouts: an anchor, one building to a flank, two details.
struct Works {
    salt: i64,
    anchor: (f64, f64),
    side: (f64, f64, f64, f64),
    details: [f64; 2],
    jitter: f64,
    detail_r: f64,
    /// Saltpetre picks its first detail from the first two and its second from the rest.
    saltpetre: bool,
}

fn works_layout<'a>(s: &'a PieceSets, tile: usize, shift: f64, w: &Works) -> Vec<Spot<'a>> {
    let b = w.salt;
    let flip = if r(tile, 9, b) < 0.5 { -1.0 } else { 1.0 };
    let mut out = vec![(
        pick(&s.a, tile, 0, b + 1),
        shift - flip * HEX_SIZE * w.anchor.0,
        HEX_SIZE * w.anchor.1,
    )];
    let (a0, a1, r0, dy) = w.side;
    let sa = PI * (a0 + r(tile, 1, b + 2) * a1);
    let sr = HEX_SIZE * (r0 + r(tile, 1, b + 3) * 0.08);
    out.push((
        pick(&s.b, tile, 0, b + 4),
        shift + flip * sa.cos() * sr * 1.12,
        sa.sin() * sr * dy + HEX_SIZE * if w.saltpetre { 0.04 } else { 0.06 },
    ));
    let n = s.c.len();
    let (first, second) = if w.saltpetre {
        let f = (r(tile, 2, b + 5) * 2.0).floor() as usize % n;
        let sc =
            (2 + (r(tile, 3, b + 6) * (n.saturating_sub(2)).max(1) as f64).floor() as usize) % n;
        (f, sc)
    } else {
        let f = (r(tile, 2, b + 5) * n as f64).floor() as usize % n;
        let sc =
            (f + 1 + (r(tile, 3, b + 6) * (n.saturating_sub(1)).max(1) as f64).floor() as usize)
                % n;
        (f, sc)
    };
    for (k, idx) in [first, second].into_iter().enumerate() {
        let a = PI * w.details[k] + (r(tile, k as i64, b + 7) - 0.5) * w.jitter;
        let rr = HEX_SIZE * (0.32 + r(tile, k as i64, b + 8) * w.detail_r);
        out.push((
            &s.c[idx],
            shift + flip * a.cos() * rr * 1.12,
            a.sin() * rr * 0.66 + HEX_SIZE * 0.08,
        ));
    }
    out
}

/// The pieces a tile draws at this level (`loosePieceLayout`).
fn layout<'a>(lib: &'a Library, t: &Tiles, i: usize, shift: f64) -> Vec<Spot<'a>> {
    match t.imp[i] {
        IMP_MINE | IMP_DEEP_MINE if t.terrain[i] == Some(Terrain::Hills) => {
            mine_layout(&lib.mine, i, shift, t.imp[i] == IMP_DEEP_MINE)
        }
        IMP_QUARRY | IMP_DEEP_QUARRY => {
            quarry_layout(&lib.quarry, i, shift, t.imp[i] == IMP_DEEP_QUARRY)
        }
        IMP_PASTURE | IMP_RANCH => pasture_layout(&lib.pasture, i, shift, t.imp[i] == IMP_RANCH),
        IMP_SALTPETRE => works_layout(
            &lib.saltpetre,
            i,
            shift,
            &Works {
                salt: 550,
                anchor: (0.08, -0.04),
                side: (0.16, 0.2, 0.33, 0.65),
                details: [0.68, 1.15],
                jitter: 0.28,
                detail_r: 0.09,
                saltpetre: true,
            },
        ),
        IMP_OIL => works_layout(
            &lib.oil,
            i,
            shift,
            &Works {
                salt: 600,
                anchor: (0.08, 0.02),
                side: (0.16, 0.22, 0.33, 0.65),
                details: [0.7, 1.18],
                jitter: 0.28,
                detail_r: 0.09,
                saltpetre: false,
            },
        ),
        IMP_QUARTZ => works_layout(
            &lib.quartz,
            i,
            shift,
            &Works {
                salt: 700,
                anchor: (0.1, 0.04),
                side: (0.14, 0.22, 0.34, 0.64),
                details: [0.72, 1.18],
                jitter: 0.26,
                detail_r: 0.08,
                saltpetre: false,
            },
        ),
        _ => Vec::new(),
    }
}

/// Collect and back-to-front sort loose improvement pieces for a chunk once (shared across parallel row bands).
pub fn collect_pieces<'a>(
    lib: &'a Library,
    v: &View,
    t: &Tiles,
    tiles: &[usize],
    sight: bool,
) -> Vec<(f64, f64, &'a Piece)> {
    if !super::bakes_fields(v.zoom) {
        return Vec::new();
    }
    let mut spots: Vec<(f64, f64, &Piece)> = Vec::new();
    for &i in tiles {
        if t.visible[i] != sight {
            continue;
        }
        let (cx, cy) = (center_x(i, v.w), center_y(i, v.w));
        for (p, dx, dy) in layout(lib, t, i, t.shift(v, i)) {
            spots.push((cx + dx, cy + dy, p));
        }
    }
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    spots
}

/// Draw pieces precomputed by [`collect_pieces`], clipped to `out`'s row band.
pub fn draw_collected_pieces(
    out: &mut Canvas,
    v: &View,
    spots: &[(f64, f64, &Piece)],
    sight: bool,
) {
    let alpha = if sight { 1.0 } else { style::FOG_GLYPH };
    for &(x, y, p) in spots {
        let (dx, dy) = v.dev(x - p.w / 2.0, y - p.h);
        out.draw(
            &p.sprite,
            (0.0, p.sprite.h as f64),
            dx,
            dy,
            p.w * v.s,
            p.h * v.s,
            alpha,
            false,
        );
    }
}

/// `drawLoosePieces`: the improvement pieces of the tiles in sight (or remembered, `sight` false), back to front.
pub fn draw_pieces(
    out: &mut Canvas,
    lib: &Library,
    v: &View,
    t: &Tiles,
    tiles: &[usize],
    sight: bool,
) {
    let spots = collect_pieces(lib, v, t, tiles, sight);
    draw_collected_pieces(out, v, &spots, sight);
}
