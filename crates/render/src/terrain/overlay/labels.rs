//! Sea, range and region names (`labels.ts` `computeLabels`, lettered as `sprites.ts` `drawLabel` letters them and
//! placed as `render.ts` `draw` places them: seas first, then ranges, then regions, none over another).
//!
//! The faces are the app's own (`@fontsource` Cormorant 500 italic for seas, Libre Franklin 600 for the rest), read
//! from their WOFF files: the same faces as the WOFF2 files the web loads (one `@font-face` lists both). Glyphs are
//! rasterized by `ab_glyph`, not by Chromium's font stack, so their edges differ a little from the web's.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use legatum_core::types::Terrain;
use legatum_core::view::PlayerView;
use tiny_skia::Pixmap;

use super::super::raster::Image;
use super::super::sprite::Sprite;
use super::{View, canvas};
use crate::noise::{center_x, center_y, js_round, neighbor_index};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sea,
    Range,
    Land,
}

/// One name on the map (`MapLabel`): world position, radians.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Feature {
    Sea,
    Range,
    Forest,
    Desert,
    Tundra,
    Hills,
    Open,
}

impl Feature {
    fn name(self) -> &'static str {
        match self {
            Feature::Sea => "Sea",
            Feature::Range => "Range",
            Feature::Forest => "Forest",
            Feature::Desert => "Desert",
            Feature::Tundra => "Tundra",
            Feature::Hills => "Hills",
            Feature::Open => "Open",
        }
    }

    fn outer(self) -> [&'static str; 4] {
        match self {
            Feature::Sea => [
                "The {D} Sea",
                "The {D} Gulf",
                "The {D} Straits",
                "The {D} Deep",
            ],
            Feature::Range => [
                "The {D} Mountains",
                "The {D} Range",
                "The {D} Heights",
                "The {D} Peaks",
            ],
            Feature::Forest => [
                "The {D} Forest",
                "The {D} Woods",
                "The {D} Woodlands",
                "The {D} Wilds",
            ],
            Feature::Desert => [
                "The {D} Desert",
                "The {D} Sands",
                "The {D} Dunes",
                "The {D} Drylands",
            ],
            Feature::Tundra => [
                "The {D} Tundra",
                "The {D} Wastes",
                "The {D} Snowfields",
                "The {D} Barrens",
            ],
            Feature::Hills => [
                "The {D} Hills",
                "The {D} Uplands",
                "The {D} Ridges",
                "The {D} Highlands",
            ],
            Feature::Open => [
                "The {D} Plains",
                "The {D} Steppe",
                "The {D} Lowlands",
                "The {D} Grasslands",
            ],
        }
    }

    fn middle(self) -> [&'static str; 4] {
        match self {
            Feature::Sea => [
                "The Inner Sea",
                "The Middle Sea",
                "The Great Gulf",
                "The Middle Straits",
            ],
            Feature::Range => [
                "The Central Mountains",
                "The Great Divide",
                "The High Passes",
                "The Middle Range",
            ],
            Feature::Forest => [
                "The Great Forest",
                "The Central Woods",
                "The Deep Forest",
                "The Middle Woodlands",
            ],
            Feature::Desert => [
                "The Great Desert",
                "The Open Desert",
                "The Central Sands",
                "The Inner Drylands",
            ],
            Feature::Tundra => [
                "The Great Tundra",
                "The Cold Plain",
                "The Central Wastes",
                "The Inner Snowfields",
            ],
            Feature::Hills => [
                "The Central Hills",
                "The High Country",
                "The Middle Uplands",
                "The Inner Ridges",
            ],
            Feature::Open => [
                "The Great Plain",
                "The Heartland",
                "The Central Steppe",
                "The Middle Lowlands",
            ],
        }
    }
}

const COMPASS: [&str; 9] = [
    "North-Western",
    "Northern",
    "North-Eastern",
    "Western",
    "",
    "Eastern",
    "South-Western",
    "Southern",
    "South-Eastern",
];

/// `hashString` (noise.ts): FNV-1a over UTF-16 code units.
fn hash_string(s: &str) -> u32 {
    s.encode_utf16()
        .fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619))
}

fn third(i: usize, n: usize) -> usize {
    (((i as f64 + 0.5) * 3.0) / n as f64).floor().min(2.0) as usize
}

/// `placeName`.
fn place_name(f: Feature, gx: usize, gy: usize, nx: usize, ny: usize, salt: u32) -> Option<String> {
    let sector = third(gy, ny) * 3 + third(gx, nx);
    let mut rank = 0;
    'rows: for y in 0..=gy {
        for x in 0..nx {
            if y == gy && x >= gx {
                break 'rows;
            }
            if third(y, ny) * 3 + third(x, nx) == sector {
                rank += 1;
            }
        }
    }
    let list = if sector == 4 { f.middle() } else { f.outer() };
    if rank >= list.len() {
        return None;
    }
    let turn = (salt ^ hash_string(f.name())) as u64;
    let k = ((turn + sector as u64 * 2 + rank as u64) % list.len() as u64) as usize;
    Some(list[k].replace("{D}", COMPASS[sector]))
}

/// `computeLabels`.
pub(super) fn compute(view: &PlayerView) -> Vec<Label> {
    let (w, h) = (view.width as usize, view.height as usize);
    let (wi, hi) = (view.width, view.height);
    let tiles = &view.tiles;
    let seats: Vec<String> = view
        .players
        .iter()
        .map(|p| format!("{}/{:?}", p.name, p.faction))
        .collect();
    let salt = hash_string(&format!("{w}x{h}|{}", seats.join("|")));
    let (cw, chh) = (12usize, 9usize);
    let (nx, ny) = (w.div_ceil(cw), h.div_ceil(chh));
    let mut used: Vec<String> = Vec::new();
    let mut out: Vec<Label> = Vec::new();
    let city_tiles: Vec<(i32, i32)> = view.cities.iter().map(|c| c.pos.to_offset()).collect();
    let blocked = |col: i64, row: i64| {
        (-2..=2i64).any(|dr| {
            (-2..=2i64).any(|dc| city_tiles.contains(&((col + dc) as i32, (row + dr) as i32)))
        })
    };
    let near = |out: &[Label], x: f64, y: f64, kind: Kind, d: f64| {
        out.iter()
            .any(|l| l.kind == kind && (l.x - x).hypot(l.y - y) < d)
    };
    #[allow(clippy::too_many_arguments)]
    fn letter(
        out: &mut Vec<Label>,
        used: &mut Vec<String>,
        name: Option<String>,
        kind: Kind,
        x: f64,
        y: f64,
        angle: f64,
    ) {
        let Some(name) = name else { return };
        if used.contains(&name) {
            return;
        }
        used.push(name.clone());
        let text = if kind == Kind::Sea {
            name
        } else {
            name.to_uppercase()
        };
        out.push(Label {
            text,
            kind,
            x,
            y,
            angle,
        });
    }
    let mountains = |i: usize| tiles[i].explored && tiles[i].terrain == Some(Terrain::Mountains);
    // Ranges: connected runs of explored mountains, lettered along their spine.
    let mut seen = vec![false; w * h];
    for i in 0..w * h {
        if seen[i] || !mountains(i) {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![i];
        seen[i] = true;
        while let Some(j) = stack.pop() {
            comp.push(j);
            for e in 0..6 {
                let Some(nb) = neighbor_index(j, e, wi, hi) else {
                    continue;
                };
                if seen[nb] || !mountains(nb) {
                    continue;
                }
                seen[nb] = true;
                stack.push(nb);
            }
        }
        if comp.len() < 4 {
            continue;
        }
        let n = comp.len() as f64;
        let (mut cx, mut cy) = (0.0, 0.0);
        for &j in &comp {
            cx += center_x(j, wi);
            cy += center_y(j, wi);
        }
        cx /= n;
        cy /= n;
        let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
        for &j in &comp {
            let (dx, dy) = (center_x(j, wi) - cx, center_y(j, wi) - cy);
            sxx += dx * dx;
            syy += dy * dy;
            sxy += dx * dy;
        }
        let mut angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        let pi = std::f64::consts::PI;
        if angle > pi / 2.0 {
            angle -= pi;
        }
        if angle < -pi / 2.0 {
            angle += pi;
        }
        if angle.abs() > 1.2 {
            angle = angle.signum() * 1.2;
        }
        if ((sxx + syy) / n).sqrt() < 45.0 {
            continue;
        }
        let col = js_round(cx / (36.0 * 3f64.sqrt())) as i64;
        let row = js_round(cy / 54.0) as i64;
        if blocked(col, row) || near(&out, cx, cy, Kind::Range, 360.0) {
            continue;
        }
        let gx = ((col as f64 / cw as f64).floor().max(0.0) as usize).min(nx - 1);
        let gy = ((row as f64 / chh as f64).floor().max(0.0) as usize).min(ny - 1);
        let name = place_name(Feature::Range, gx, gy, nx, ny, salt);
        letter(&mut out, &mut used, name, Kind::Range, cx, cy, angle);
    }
    for gy in 0..ny {
        for gx in 0..nx {
            let mut total = 0usize;
            let (mut water, mut land) = (Vec::new(), Vec::new());
            // Each land kind's count in the order first seen (Mountains apart from Hills, lettered as Hills).
            let mut counts: Vec<(Feature, bool, usize)> = Vec::new();
            for r in gy * chh..h.min((gy + 1) * chh) {
                for c in gx * cw..w.min((gx + 1) * cw) {
                    let i = r * w + c;
                    total += 1;
                    let t = &tiles[i];
                    let Some(ter) = t.terrain.filter(|_| t.explored) else {
                        continue;
                    };
                    if matches!(ter, Terrain::Ocean | Terrain::Coast) {
                        water.push(i);
                        continue;
                    }
                    land.push(i);
                    let key = match ter {
                        Terrain::Forest => (Feature::Forest, false),
                        Terrain::Desert => (Feature::Desert, false),
                        Terrain::Tundra => (Feature::Tundra, false),
                        Terrain::Hills => (Feature::Hills, false),
                        Terrain::Mountains => (Feature::Hills, true),
                        _ => (Feature::Open, false),
                    };
                    match counts.iter_mut().find(|e| (e.0, e.1) == key) {
                        Some(e) => e.2 += 1,
                        None => counts.push((key.0, key.1, 1)),
                    }
                }
            }
            let centroid = |idx: &[usize]| {
                let (mut x, mut y) = (0.0, 0.0);
                for &i in idx {
                    x += center_x(i, wi);
                    y += center_y(i, wi);
                }
                (x / idx.len() as f64, y / idx.len() as f64)
            };
            // Seas: a cell mostly of explored water, named on its most open water near the middle.
            if water.len() >= 16 && water.len() as f64 >= total as f64 * 0.45 {
                let c = centroid(&water);
                let mut best = water[0];
                let mut bs = f64::NEG_INFINITY;
                for &i in &water {
                    let (col, row) = ((i % w) as i64, (i / w) as i64);
                    let mut around = 0;
                    for dr in -1..=1i64 {
                        for dc in -2..=2i64 {
                            let k = (row + dr) * w as i64 + col + dc;
                            if k >= 0 && water.contains(&(k as usize)) {
                                around += 1;
                            }
                        }
                    }
                    let score =
                        around as f64 * 40.0 - (center_x(i, wi) - c.0).hypot(center_y(i, wi) - c.1);
                    if score > bs {
                        bs = score;
                        best = i;
                    }
                }
                let (x, y) = (center_x(best, wi), center_y(best, wi));
                if !near(&out, x, y, Kind::Sea, 420.0) {
                    let name = place_name(Feature::Sea, gx, gy, nx, ny, salt);
                    letter(&mut out, &mut used, name, Kind::Sea, x, y, 0.0);
                }
            }
            // Regions: open land with no city in the way.
            if land.len() >= 30 && land.len() as f64 >= total as f64 * 0.5 {
                let mut sorted = counts.clone();
                sorted.sort_by_key(|e| std::cmp::Reverse(e.2));
                let feature = sorted[0].0;
                let mid = centroid(&land);
                let mut anchor = land[0];
                let mut bd = f64::INFINITY;
                for &i in &land {
                    let d = (center_x(i, wi) - mid.0).hypot(center_y(i, wi) - mid.1);
                    if d < bd {
                        bd = d;
                        anchor = i;
                    }
                }
                let (x, cy) = (center_x(anchor, wi), center_y(anchor, wi));
                let y = cy + 20.0;
                if !blocked((anchor % w) as i64, (anchor / w) as i64)
                    && !near(&out, x, y, Kind::Land, 480.0)
                    && !near(&out, x, y, Kind::Range, 320.0)
                {
                    let name = place_name(feature, gx, gy, nx, ny, salt);
                    letter(&mut out, &mut used, name, Kind::Land, x, y, 0.0);
                }
            }
        }
    }
    out
}

/// A WOFF 1.0 file as the sfnt (TrueType or OpenType) it packs.
pub(crate) fn sfnt_from_woff(woff: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |o: usize| Some(u32::from_be_bytes(woff.get(o..o + 4)?.try_into().ok()?));
    let u16_at = |o: usize| Some(u16::from_be_bytes(woff.get(o..o + 2)?.try_into().ok()?));
    if woff.get(0..4)? != b"wOFF" {
        return None;
    }
    let flavor = u32_at(4)?;
    let n = u16_at(12)? as usize;
    let mut tables = Vec::with_capacity(n);
    for k in 0..n {
        let e = 44 + 20 * k;
        let (tag, off, comp) = (u32_at(e)?, u32_at(e + 4)? as usize, u32_at(e + 8)? as usize);
        let (orig, sum) = (u32_at(e + 12)? as usize, u32_at(e + 16)?);
        let raw = woff.get(off..off + comp)?;
        let data = if comp < orig {
            miniz_oxide::inflate::decompress_to_vec_zlib(raw).ok()?
        } else {
            raw.to_vec()
        };
        tables.push((tag, sum, data));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&(n as u16).to_be_bytes());
    let (mut p2, mut lg) = (1u16, 0u16);
    while (p2 as usize) * 2 <= n {
        p2 *= 2;
        lg += 1;
    }
    out.extend_from_slice(&(p2 * 16).to_be_bytes());
    out.extend_from_slice(&lg.to_be_bytes());
    out.extend_from_slice(&((n as u16) * 16 - p2 * 16).to_be_bytes());
    let mut off = 12 + 16 * n;
    for (tag, sum, data) in &tables {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&(off as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        off += data.len().div_ceil(4) * 4;
    }
    for (_, _, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    Some(out)
}

/// A name lettered on its own canvas (`drawLabel`'s cached sprite), and its size in CSS px.
pub(super) struct Lettered {
    sprite: Sprite,
    w: f64,
    h: f64,
}

type LetterKey = (String, u32, u64);

/// The two faces the names are lettered in, and the names lettered so far (by text, size and device scale).
pub struct Fonts {
    sea: FontVec,
    land: FontVec,
    cache: Mutex<HashMap<LetterKey, Arc<Lettered>>>,
}

impl Fonts {
    /// The faces beside a `terrain/` folder: `<terrain>/fonts` (an app bundle), else the checkout's
    /// `app/node_modules/@fontsource/*/files`. None when either is missing: the map is then unlettered.
    pub fn locate(terrain: &Path) -> Option<Fonts> {
        let find = |family: &str, file: &str| -> Option<FontVec> {
            let candidates: [PathBuf; 2] = [
                terrain.join("fonts").join(file),
                terrain
                    .join("../../node_modules/@fontsource")
                    .join(family)
                    .join("files")
                    .join(file),
            ];
            let bytes = candidates.iter().find_map(|p| std::fs::read(p).ok())?;
            FontVec::try_from_vec(sfnt_from_woff(&bytes)?).ok()
        };
        Some(Fonts {
            sea: find("cormorant", "cormorant-latin-500-italic.woff")?,
            land: find("libre-franklin", "libre-franklin-latin-600-normal.woff")?,
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// `drawLabel`'s sprite for a name at `px` CSS px, lettered at `dpr`.
    fn lettered(&self, kind: Kind, text: &str, px: u32, dpr: f64) -> Arc<Lettered> {
        let key = (format!("{kind:?}|{text}"), px, dpr.to_bits());
        if let Some(l) = self.cache.lock().expect("labels").get(&key) {
            return l.clone();
        }
        let font = if kind == Kind::Sea {
            &self.sea
        } else {
            &self.land
        };
        let pxf = px as f64;
        let track = if kind == Kind::Sea {
            pxf * 0.3
        } else {
            pxf * 0.6
        };
        // A CSS font size is the em; ab_glyph scales by the ascent-to-descent height.
        let em = |size: f64| {
            let u = font.units_per_em().unwrap_or(1000.0) as f64;
            let height = (font.ascent_unscaled() - font.descent_unscaled()) as f64;
            PxScale::from((size * height / u) as f32)
        };
        let measure = font.as_scaled(em(pxf));
        let chars: Vec<char> = text.chars().collect();
        let adv: Vec<f64> = chars
            .iter()
            .map(|&c| measure.h_advance(font.glyph_id(c)) as f64)
            .collect();
        let w = adv.iter().map(|a| a + track).sum::<f64>() - track;
        let (cw, ch) = (w + 8.0, pxf * 1.6);
        let iw = ((cw * dpr).ceil() as usize).max(1);
        let ih = ((ch * dpr).ceil() as usize).max(1);
        let mut img = Image::new(iw, ih);
        let (col, alpha) = if kind == Kind::Sea {
            ([40.0, 70.0, 78.0], 0.75)
        } else {
            ([70.0, 52.0, 28.0], 0.55)
        };
        let scale = em(pxf * dpr);
        let mut x = 4.0;
        for (k, &c) in chars.iter().enumerate() {
            let at = point((x * dpr) as f32, (pxf * 1.12 * dpr) as f32);
            if let Some(og) =
                font.outline_glyph(font.glyph_id(c).with_scale_and_position(scale, at))
            {
                let b = og.px_bounds();
                og.draw(|gx, gy, cov| {
                    let (px_, py_) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                    if px_ < 0 || py_ < 0 || px_ >= iw as i64 || py_ >= ih as i64 {
                        return;
                    }
                    let a = (cov.clamp(0.0, 1.0) as f64) * alpha;
                    let i = 4 * (py_ as usize * iw + px_ as usize);
                    let d = &mut img.data[i..i + 4];
                    let keep = 1.0 - a;
                    for q in 0..3 {
                        d[q] = (col[q] * a + d[q] as f64 * keep).round().min(255.0) as u8;
                    }
                    d[3] = (255.0 * a + d[3] as f64 * keep).round().min(255.0) as u8;
                });
            }
            x += adv[k] + track;
        }
        let l = Arc::new(Lettered {
            sprite: Sprite::from_image(img),
            w: cw,
            h: ch,
        });
        self.cache.lock().expect("labels").insert(key, l.clone());
        l
    }
}

/// The names `draw`'s lettering pass keeps at `zoom` CSS px per world px (`dpr` device px per CSS px), in its order
/// (seas, then ranges, then regions, none over another or over `avoid`, in world units), each with its lettering and
/// its box in world units. It depends on the zoom alone, not on the pan, so every chunk of a level keeps the same.
pub(super) fn kept<'a>(
    zoom: f64,
    dpr: f64,
    labels: &'a [Label],
    fonts: &Fonts,
    avoid: &[[f64; 4]],
) -> Vec<(&'a Label, Arc<Lettered>, [f64; 4])> {
    let lscale = (zoom / 0.9).sqrt().clamp(0.8, 1.35);
    let rank = |k: Kind| match k {
        Kind::Sea => 0,
        Kind::Range => 1,
        Kind::Land => 2,
    };
    let mut sorted: Vec<&Label> = labels.iter().collect();
    sorted.sort_by_key(|l| rank(l.kind));
    // CSS px boxes (x, y, w, h) at this zoom, from the world origin.
    let avoid: Vec<[f64; 4]> = avoid
        .iter()
        .map(|c| {
            [
                c[0] * zoom,
                c[1] * zoom,
                (c[2] - c[0]) * zoom,
                (c[3] - c[1]) * zoom,
            ]
        })
        .collect();
    let clear = |r: [f64; 4], others: &[[f64; 4]]| {
        others.iter().all(|o| {
            r[0] + r[2] + 4.0 <= o[0]
                || o[0] + o[2] + 4.0 <= r[0]
                || r[1] + r[3] + 2.0 <= o[1]
                || o[1] + o[3] + 2.0 <= r[1]
        })
    };
    let mut kept: Vec<[f64; 4]> = Vec::new();
    let mut out = Vec::new();
    for l in sorted {
        let px = js_round((if l.kind == Kind::Sea { 20.0 } else { 13.0 }) * lscale) as u32;
        let sp = fonts.lettered(l.kind, &l.text, px, dpr);
        let (x, y) = (l.x * zoom, l.y * zoom);
        let (cos, sin) = (l.angle.cos().abs(), l.angle.sin().abs());
        let (bw, bh) = (sp.w * cos + sp.h * sin, sp.w * sin + sp.h * cos);
        let rect = [x - bw / 2.0, y - bh / 2.0, bw, bh];
        if !clear(rect, &kept) || !clear(rect, &avoid) {
            continue;
        }
        kept.push(rect);
        let world = [
            rect[0] / zoom,
            rect[1] / zoom,
            (rect[0] + rect[2]) / zoom,
            (rect[1] + rect[3]) / zoom,
        ];
        out.push((l, sp, world));
    }
    out
}

/// Paint the names [`kept`] at the chunk's zoom (`avoid`: zoomed out, the city seals and their names; world units).
pub(super) fn paint(
    out: &mut Pixmap,
    v: &View,
    labels: &[Label],
    fonts: &Fonts,
    avoid: &[[f64; 4]],
) {
    if labels.is_empty() {
        return;
    }
    let side = super::CHUNK as f64 / v.dpr;
    let d = v.dpr;
    for (l, sp, _) in kept(v.zoom, d, labels, fonts, avoid) {
        let (x, y) = v.at(l.x, l.y);
        let (cos, sin) = (l.angle.cos().abs(), l.angle.sin().abs());
        let (bw, bh) = (sp.w * cos + sp.h * sin, sp.w * sin + sp.h * cos);
        let rect = [x - bw / 2.0, y - bh / 2.0, bw, bh];
        if rect[0] > side || rect[1] > side || rect[0] + rect[2] < 0.0 || rect[1] + rect[3] < 0.0 {
            continue;
        }
        if l.angle == 0.0 {
            let (x0, y0) = ((x - sp.w / 2.0) * d, (y - sp.h / 2.0) * d);
            let rows = (0.0, sp.sprite.h as f64);
            canvas(out).draw(&sp.sprite, rows, x0, y0, sp.w * d, sp.h * d, 1.0, false);
        } else {
            rotated(
                out,
                &sp.sprite,
                (x * d, y * d),
                (sp.w * d, sp.h * d),
                l.angle,
            );
        }
    }
}

/// `translate(x, y); rotate(angle); drawImage(sp, -w / 2, -h / 2, w, h)` in device px, sampled bilinearly.
fn rotated(out: &mut Pixmap, sp: &Sprite, (x, y): (f64, f64), (w, h): (f64, f64), angle: f64) {
    let img = sp.base();
    let (cos, sin) = (angle.cos(), angle.sin());
    let reach = (w.hypot(h) / 2.0).ceil() + 1.0;
    let n = super::CHUNK as i64;
    let (x0, x1) = (
        ((x - reach).floor() as i64).max(0),
        ((x + reach).ceil() as i64).min(n),
    );
    let (y0, y1) = (
        ((y - reach).floor() as i64).max(0),
        ((y + reach).ceil() as i64).min(n),
    );
    let (kx, ky) = (img.w as f64 / w, img.h as f64 / h);
    let tex = |u: i64, v: i64, c: usize| -> f64 {
        if u < 0 || v < 0 || u >= img.w as i64 || v >= img.h as i64 {
            0.0
        } else {
            img.data[4 * (v as usize * img.w + u as usize) + c] as f64
        }
    };
    let data = out.data_mut();
    for py in y0..y1 {
        for px in x0..x1 {
            let (dx, dy) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
            // Into the label's own frame, then its texels.
            let (lx, ly) = (
                dx * cos + dy * sin + w / 2.0,
                -dx * sin + dy * cos + h / 2.0,
            );
            if lx < -1.0 || ly < -1.0 || lx > w + 1.0 || ly > h + 1.0 {
                continue;
            }
            let (u, v) = (lx * kx - 0.5, ly * ky - 0.5);
            let (fu, fv) = (u.floor(), v.floor());
            let (tu, tv) = (u - fu, v - fv);
            let (iu, iv) = (fu as i64, fv as i64);
            let mut s = [0f64; 4];
            for (c, sc) in s.iter_mut().enumerate() {
                let top = tex(iu, iv, c) * (1.0 - tu) + tex(iu + 1, iv, c) * tu;
                let bot = tex(iu, iv + 1, c) * (1.0 - tu) + tex(iu + 1, iv + 1, c) * tu;
                *sc = top * (1.0 - tv) + bot * tv;
            }
            if s[3] <= 0.0 {
                continue;
            }
            let i = 4 * (py as usize * super::CHUNK + px as usize);
            let keep = 1.0 - s[3] / 255.0;
            for c in 0..4 {
                data[i + c] = (s[c] + data[i + c] as f64 * keep).round().min(255.0) as u8;
            }
        }
    }
}
