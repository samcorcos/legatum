//! Towns and their walls, painted into the chunks as the web map's `TerrainCache.drawTowns` paints them: a port of
//! `app/src/map/cityArt.ts` (which sprite an era and size show, the fallbacks to the nearest finished art, wall rings
//! and their footings, the ring's back half, the town clipped to the ring's court and the front half, the coastal
//! placement that steps a town inland or shows a smaller footprint) and of `drawTown`/`drawSprite`.
//!
//! The art is the web's own: `app/src/assets/cities/**` and the wall footings `app/src/assets/construction/
//! *-walls-stage1*.png`, decoded on first use. The scales are `app/src/map/cityScale.json`, built in.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use super::raster::Image;
use super::sprite::{Canvas, Sprite};
use crate::noise::{HEX_SIZE, neighbor_index};
use legatum_core::types::Terrain;

pub const CITY_ERAS: [&str; 9] = [
    "ancient",
    "classical",
    "medieval",
    "renaissance",
    "industrial",
    "machine",
    "modern",
    "contemporary",
    "future",
];
pub const CITY_TIERS: [&str; 4] = ["hamlet", "town", "city", "metropolis"];
/// World width of a 512 px city canvas at scale 1.
pub const CITY_WORLD: f64 = 92.0;
const CITY_CANVAS: f64 = 512.0;
/// The ground oval: x 18..493 of 512, resting on y 454, its middle at y 335 (`CITY_GROUND`).
const GROUND_X0: f64 = 18.0;
const GROUND_X1: f64 = 493.0;
const GROUND_BOTTOM: f64 = 454.0;
const GROUND_MIDDLE: f64 = 335.0;
/// How far a far mark sits below the hex centre (`CITY_DROP`).
const CITY_DROP: f64 = 18.0;
const WALLED_TOWN_SCALE: f64 = 0.78;
const MAX_CITY_VARIANTS: usize = 8;
const MAX_SPRAWL_SHIFT: f64 = 14.0;

/// Size tier by population: 1-3, 4-7, 8-12, 13+.
pub fn city_tier(population: i32) -> usize {
    if population >= 13 {
        3
    } else if population >= 8 {
        2
    } else if population >= 4 {
        1
    } else {
        0
    }
}

fn clamp_era(era: i64) -> usize {
    era.clamp(0, CITY_ERAS.len() as i64 - 1) as usize
}

/// The era whose ring shows a Walls level (level I the Ancient ring).
pub fn ring_era_of(level: i64) -> usize {
    clamp_era(level.max(1) - 1)
}

/// The sprite resolution for a sprite drawn about `px` device pixels wide.
fn sprite_size(px: f64) -> u32 {
    if px <= 80.0 {
        64
    } else if px <= 200.0 {
        128
    } else {
        512
    }
}

fn suffix(size: u32) -> &'static str {
    match size {
        64 => "-64",
        128 => "-128",
        _ => "",
    }
}

/// Nearest index of `0..n` to `index` that `ok` accepts, ties toward the earlier one.
fn nearest(n: usize, index: usize, ok: impl Fn(usize) -> bool) -> Option<usize> {
    for d in 0..n as isize {
        for j in [index as isize - d, index as isize + d] {
            if j >= 0 && (j as usize) < n && ok(j as usize) {
                return Some(j as usize);
            }
        }
    }
    None
}

/// `WALL_RING_DEPTH`: sized rings whose painted oval is shallower than the town art, deepened about the front edge.
fn wall_ring_depth(stem: &str) -> f64 {
    match stem {
        "ancient-walls-town" => 1.22,
        "ancient-walls-city" => 1.32,
        "ancient-walls-metropolis" => 1.22,
        "classical-walls-town" => 1.28,
        "classical-walls-city" => 1.14,
        "medieval-walls-town" => 1.14,
        "medieval-walls-city" => 1.14,
        _ => 1.0,
    }
}

type Loaded = Option<Arc<Sprite>>;

/// The town art: every file the web registers, decoded on first use, and the derived canvases (deepened rings, towns
/// fitted into rings) built once.
pub struct CityArt {
    files: HashMap<String, (PathBuf, OnceLock<Loaded>)>,
    scales: HashMap<String, f64>,
    derived: Mutex<HashMap<String, Loaded>>,
}

impl CityArt {
    /// The town art beside a `terrain/` folder: `<terrain>/../../src/assets` (the repository's `app/public/terrain`
    /// next to `app/src/assets`), else `<terrain>/cities` and `<terrain>/construction` (an app bundle).
    pub fn locate(terrain: &Path) -> Option<CityArt> {
        let repo = terrain.join("../../src/assets");
        let base = if repo.join("cities").is_dir() {
            repo
        } else {
            terrain.to_path_buf()
        };
        CityArt::load(&base.join("cities"), &base.join("construction"))
    }

    /// From the city art folder and the construction folder (wall footings).
    pub fn load(cities: &Path, construction: &Path) -> Option<CityArt> {
        fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if p.is_dir() {
                    walk(&p, &format!("{rel}{name}/"), out);
                } else if let Some(stem) = name.strip_suffix(".png") {
                    out.push((format!("{rel}{stem}"), p));
                }
            }
        }
        let mut list = Vec::new();
        walk(cities, "", &mut list);
        if list.is_empty() {
            return None;
        }
        if let Ok(rd) = std::fs::read_dir(construction) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".png")
                    && stem.contains("-walls-stage1")
                {
                    list.push((stem.replace("-walls-stage1", "-walls-footings"), e.path()));
                }
            }
        }
        let files = list
            .into_iter()
            .map(|(k, p)| (k, (p, OnceLock::new())))
            .collect();
        let json: serde_json::Value =
            serde_json::from_str(include_str!("../../../../app/src/map/cityScale.json"))
                .expect("cityScale.json");
        let global = json["globalScaleFactor"].as_f64().unwrap_or(1.0);
        let scales = json["sprites"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v["scale"].as_f64()? * global)))
                    .collect()
            })
            .unwrap_or_default();
        Some(CityArt {
            files,
            scales,
            derived: Mutex::new(HashMap::new()),
        })
    }

    fn has(&self, stem: &str, size: u32) -> bool {
        self.files.contains_key(&format!("{stem}{}", suffix(size)))
    }

    fn has_stem(&self, stem: &str) -> bool {
        self.has(stem, 128) || self.has(stem, 512)
    }

    /// `cityStem`: the sprite for an era and tier, else the nearest era with that size, then the nearest size; a
    /// numbered variant (`-v2`...) by city id.
    fn city_stem(&self, era: usize, tier: usize, city_id: i64) -> Option<String> {
        let era_has =
            |e: usize, k: usize| self.has_stem(&format!("{}-{}", CITY_ERAS[e], CITY_TIERS[k]));
        let base = if era_has(era, tier) {
            Some(format!("{}-{}", CITY_ERAS[era], CITY_TIERS[tier]))
        } else if let Some(e) = nearest(CITY_ERAS.len(), era, |e| era_has(e, tier)) {
            Some(format!("{}-{}", CITY_ERAS[e], CITY_TIERS[tier]))
        } else if let Some(k) = nearest(CITY_TIERS.len(), tier, |k| era_has(era, k)) {
            Some(format!("{}-{}", CITY_ERAS[era], CITY_TIERS[k]))
        } else {
            (0..CITY_ERAS.len())
                .flat_map(|e| (0..CITY_TIERS.len()).map(move |k| (e, k)))
                .find(|&(e, k)| era_has(e, k))
                .map(|(e, k)| format!("{}-{}", CITY_ERAS[e], CITY_TIERS[k]))
        }?;
        let mut variants = vec![base.clone()];
        for v in 2..=MAX_CITY_VARIANTS {
            let c = format!("{base}-v{v}");
            if self.has_stem(&c) {
                variants.push(c);
            }
        }
        let n = variants.len() as i64;
        Some(variants.swap_remove((((city_id % n) + n) % n) as usize))
    }

    /// `cityDrawScale(cityStem(era, tier))`: the town's drawn scale before any placement, which sets how high its
    /// banner rises (`cityBannerRise`).
    pub fn banner_scale(&self, era: usize, tier: usize) -> f64 {
        self.draw_scale(
            self.city_stem(era.min(CITY_ERAS.len() - 1), tier, 0)
                .as_deref(),
        )
    }

    /// `wallStem` with an injectable test for a ring (finished or footings).
    fn wall_stem(&self, era: usize, bastion: bool, ok: impl Fn(&str) -> bool) -> Option<String> {
        let pick = if bastion && ok("renaissance") {
            Some(3)
        } else {
            nearest(CITY_ERAS.len(), era, |e| ok(CITY_ERAS[e]))
        };
        pick.map(|e| format!("{}-walls", CITY_ERAS[e]))
    }

    /// `resolveWallRing`: the ring (or footings) a town stands in, sized to its tier where the art has one.
    fn resolve_wall_ring(
        &self,
        era: usize,
        bastion: bool,
        constantinople: bool,
        building: bool,
        tier: usize,
    ) -> Option<String> {
        let dedicated = if building {
            "constantinople-walls-footings"
        } else {
            "constantinople-walls"
        };
        let base = if constantinople && self.has_stem(dedicated) {
            Some(dedicated.to_string())
        } else if building {
            self.wall_stem(era, bastion, |n| {
                self.has_stem(&format!("{n}-walls-footings"))
            })
            .map(|s| format!("{s}-footings"))
        } else {
            self.wall_stem(era, bastion, |n| self.has_stem(&format!("{n}-walls")))
        }?;
        let sized = format!("{base}-{}", CITY_TIERS[tier]);
        Some(if self.has_stem(&sized) { sized } else { base })
    }

    /// `cityDrawScale`: the scale of a detailed town's 512 px master.
    fn draw_scale(&self, stem: Option<&str>) -> f64 {
        let Some(stem) = stem else { return 1.0 };
        // Variants (`-v2`...) share their base sprite's entry.
        let base = match stem.rfind("-v") {
            Some(k) if stem[k + 2..].chars().all(|c| c.is_ascii_digit()) && k + 2 < stem.len() => {
                &stem[..k]
            }
            _ => stem,
        };
        self.scales.get(base).copied().unwrap_or(1.0)
    }

    /// `cityImage`: the decoded sprite (and its file key) for `stem` near `size`, falling back to the other sizes.
    fn image(&self, stem: &str, size: u32) -> Option<(String, Arc<Sprite>)> {
        let order: [u32; 3] = match size {
            64 => [64, 128, 512],
            128 => [128, 512, 64],
            _ => [512, 128, 64],
        };
        let key = order
            .iter()
            .map(|&s| format!("{stem}{}", suffix(s)))
            .find(|k| self.files.contains_key(k))?;
        let (path, cell) = &self.files[&key];
        let sp = cell
            .get_or_init(|| {
                let img = image::open(path).ok()?.to_rgba8();
                let (w, h) = img.dimensions();
                Some(Arc::new(Sprite::from_straight(
                    w as usize,
                    h as usize,
                    img.as_raw(),
                )))
            })
            .clone()?;
        Some((key, sp))
    }

    fn derived(&self, key: String, make: impl FnOnce() -> Option<Image>) -> Loaded {
        if let Some(v) = self.derived.lock().expect("city art").get(&key) {
            return v.clone();
        }
        let v = make().map(|img| Arc::new(Sprite::from_image(img)));
        self.derived
            .lock()
            .expect("city art")
            .insert(key, v.clone());
        v
    }

    /// `wallImage`: a shallow ring deepened about its front ground edge.
    fn wall_image(&self, stem: &str, size: u32) -> Option<(String, Arc<Sprite>)> {
        let (key, img) = self.image(stem, size)?;
        let depth = wall_ring_depth(stem);
        if depth == 1.0 {
            return Some((key, img));
        }
        let pkey = format!("deep:{key}");
        let sp = self.derived(pkey.clone(), || {
            let n = img.w;
            let mut out = Image::new(n, n);
            let front = GROUND_BOTTOM * n as f64 / CITY_CANVAS;
            let mut c = Canvas {
                data: &mut out.data,
                w: n,
                y0: 0,
                h: n,
            };
            c.draw(
                &img,
                (0.0, img.h as f64),
                0.0,
                front * (1.0 - depth),
                n as f64,
                n as f64 * depth,
                1.0,
                false,
            );
            Some(out)
        })?;
        Some((pkey, sp))
    }

    /// `walledTown`: the town at `WALLED_TOWN_SCALE` in the ring's frame, kept to the ring's court (`courtMask`).
    fn walled_town(
        &self,
        town: &(String, Arc<Sprite>),
        ring: &(String, Arc<Sprite>),
    ) -> Option<Arc<Sprite>> {
        self.derived(format!("walled:{}|{}", ring.0, town.0), || {
            let mask = court_mask(ring.1.base())?;
            let n = ring.1.w;
            let k = n as f64 / CITY_CANVAS;
            let s = n as f64 * WALLED_TOWN_SCALE;
            let (cx, cy) = ((GROUND_X0 + GROUND_X1) / 2.0 * k, GROUND_MIDDLE * k);
            let mut out = Image::new(n, n);
            let mut c = Canvas {
                data: &mut out.data,
                w: n,
                y0: 0,
                h: n,
            };
            let t = &town.1;
            c.draw(
                t,
                (0.0, t.h as f64),
                cx - cx * WALLED_TOWN_SCALE,
                cy - cy * WALLED_TOWN_SCALE,
                s,
                s,
                1.0,
                false,
            );
            for (i, &m) in mask.iter().enumerate() {
                if m == 0 {
                    out.data[4 * i..4 * i + 4].fill(0);
                }
            }
            Some(out)
        })
    }
}

/// `courtMask`: where a town may show inside a ring (1 = allowed): the court flood-filled from the oval's centre,
/// filled row by row, every column above it, all of the front half, grown about 6 master pixels.
fn court_mask(ring: &Image) -> Option<Vec<u8>> {
    let n = ring.w;
    let k = n as f64 / CITY_CANVAS;
    let alpha = |i: usize| ring.data[4 * i + 3];
    let cut = js_round(GROUND_MIDDLE * k) as usize;
    let start = cut * n + js_round((GROUND_X0 + GROUND_X1) / 2.0 * k) as usize;
    if start >= n * n || alpha(start) >= 40 {
        return None;
    }
    let mut court = vec![0u8; n * n];
    let mut stack = vec![start];
    court[start] = 1;
    while let Some(i) = stack.pop() {
        let x = i % n;
        let cand = [
            i.checked_sub(n),
            Some(i + n),
            (x > 0).then(|| i - 1),
            (x < n - 1).then(|| i + 1),
        ];
        for j in cand.into_iter().flatten() {
            if j < n * n && court[j] == 0 && alpha(j) < 40 {
                court[j] = 1;
                stack.push(j);
            }
        }
    }
    let mut allow = vec![0u8; n * n];
    for y in 0..n {
        let row = &court[y * n..(y + 1) * n];
        if let (Some(l), Some(r)) = (
            row.iter().position(|&v| v != 0),
            row.iter().rposition(|&v| v != 0),
        ) {
            allow[y * n + l..=y * n + r].fill(1);
        }
    }
    for x in 0..n {
        if let Some(top) = (0..n).find(|&y| allow[y * n + x] != 0)
            && top > 0
        {
            for y in 0..top {
                allow[y * n + x] = 1;
            }
        }
    }
    allow[cut * n..].fill(1);
    let grow = js_round(6.0 * k).max(1.0) as usize;
    let mut out = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            let mut on = allow[y * n + x] != 0;
            let mut d = 1;
            while !on && d <= grow {
                on = (x >= d && allow[y * n + x - d] != 0)
                    || (x + d < n && allow[y * n + x + d] != 0)
                    || (y >= d && allow[(y - d) * n + x] != 0)
                    || (y + d < n && allow[(y + d) * n + x] != 0);
                d += 1;
            }
            out[y * n + x] = on as u8;
        }
    }
    Some(out)
}

fn js_round(x: f64) -> f64 {
    crate::noise::js_round(x)
}

/// A tile's wall ring (`Wall` in terrain.ts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// The ring's era (`ringEraOf` of the Walls level; level I while being built).
    pub ring: usize,
    /// Switzerland's bastioned ring.
    pub bastion: bool,
    pub constantinople: bool,
    /// Footings: Walls under construction.
    pub building: bool,
}

/// What a chunk needs to draw one town.
#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    pub id: i64,
    /// The owner's era, 0-based.
    pub era: usize,
    pub population: i32,
    pub wall: Option<Wall>,
}

const S3: f64 = 0.866_025_403_784_438_6;
/// Unit vectors of hex edges 0..5 (E, SE, SW, W, NW, NE).
const HEX_DIR_VEC: [[f64; 2]; 6] = [
    [1.0, 0.0],
    [0.5, S3],
    [-0.5, S3],
    [-1.0, 0.0],
    [-0.5, -S3],
    [0.5, -S3],
];

/// `blockedCityDirs`: edges whose neighbour is off the map or explored water or Mountains.
pub fn blocked_dirs(
    tile: usize,
    w: i32,
    h: i32,
    at: impl Fn(usize) -> (bool, Option<Terrain>),
) -> Vec<usize> {
    (0..6)
        .filter(|&e| match neighbor_index(tile, e, w, h) {
            None => true,
            Some(j) => {
                let (explored, t) = at(j);
                explored
                    && matches!(
                        t,
                        Some(Terrain::Ocean | Terrain::Coast | Terrain::Mountains)
                    )
            }
        })
        .collect()
}

/// Where a town stands in its hex (`cityPlacement`): its offset in world units and its scales.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub dx: f64,
    pub dy: f64,
    pub town_scale: f64,
    pub ring_scale: f64,
    pub fits: bool,
}

/// `placeCity`: the largest footprint tier (at most the town's own) that fits beside blocked neighbours, and its
/// placement. `has_ring` is whether the town stands in a wall ring.
pub fn place_city(
    art: &CityArt,
    era: usize,
    tier: usize,
    id: i64,
    has_ring: bool,
    blocked: &[usize],
) -> (usize, Placement) {
    let place = |t: usize| {
        city_placement(
            art.draw_scale(art.city_stem(era, t, id).as_deref()),
            has_ring,
            blocked,
        )
    };
    if !blocked.is_empty() && tier > 0 {
        for t in (0..=tier).rev() {
            let p = place(t);
            if p.fits || t == 0 {
                return (t, p);
            }
        }
    }
    (tier, place(tier))
}

/// `cityPlacement`: nudge a town off blocked neighbours (never shrinking it) and say whether it fits.
fn city_placement(base: f64, has_ring: bool, blocked: &[usize]) -> Placement {
    let ring_scale = base / WALLED_TOWN_SCALE;
    let whole = Placement {
        dx: 0.0,
        dy: 0.0,
        town_scale: base,
        ring_scale,
        fits: true,
    };
    if blocked.is_empty() {
        return whole;
    }
    let footprint = if has_ring { ring_scale } else { base };
    let k = CITY_WORLD / CITY_CANVAS;
    let rx = ((GROUND_X1 - GROUND_X0) / 2.0 + 1.0) * k;
    let ry_south = (GROUND_BOTTOM - GROUND_MIDDLE + 2.0) * k;
    let ry_north = (GROUND_MIDDLE - if has_ring { 125.0 } else { 40.0 }) * k;
    let support =
        |nx: f64, ny: f64| (rx * nx).hypot(if ny >= 0.0 { ry_south } else { ry_north } * ny);
    let apothem = HEX_SIZE * S3;
    let (mut vx, mut vy, mut max_over) = (0.0, 0.0, 0f64);
    for &e in blocked {
        let d = HEX_DIR_VEC[e];
        vx -= d[0];
        vy -= d[1];
        max_over = max_over.max(support(d[0], d[1]) * footprint - apothem);
    }
    if max_over <= 0.0 {
        return whole;
    }
    let (mut dx, mut dy) = (0.0, 0.0);
    let len = vx.hypot(vy);
    if len >= 1e-4 {
        let shift = MAX_SPRAWL_SHIFT.min(max_over);
        dx = vx / len * shift;
        dy = vy / len * shift;
    }
    let fits = blocked.iter().all(|&e| {
        let d = HEX_DIR_VEC[e];
        let avail = apothem - (dx * d[0] + dy * d[1]);
        support(d[0], d[1]) * footprint <= avail + 1e-6
    });
    Placement {
        dx,
        dy,
        fits,
        ..whole
    }
}

/// Where and how a chunk draws a town: the transform's origin is the hex centre in device px, `s` device px per world px.
pub struct TownDraw<'a> {
    pub art: &'a CityArt,
    pub s: f64,
    pub far: bool,
    pub alpha: f32,
}

impl TownDraw<'_> {
    /// `drawTown` about the hex centre (`cx`, `cy` device px).
    pub fn draw(&self, out: &mut Canvas, cx: f64, cy: f64, town: &Town, blocked: &[usize]) {
        let art = self.art;
        let era = town.era;
        let tier = city_tier(town.population);
        let has_wall = town.wall.is_some();
        let (mut display, mut town_scale, mut ring_scale) = (tier, 1.0, 1.0 / WALLED_TOWN_SCALE);
        let (mut ox, mut oy) = (cx, cy);
        if !self.far {
            let chosen = place_city(art, era, tier, town.id, has_wall, blocked);
            let (t, p) = chosen;
            display = t;
            town_scale = p.town_scale;
            ring_scale = p.ring_scale;
            ox += p.dx * self.s;
            oy += p.dy * self.s;
        }
        let stem = if self.far {
            Some(format!("marks/{}-mark", CITY_TIERS[tier]))
        } else {
            art.city_stem(era, display, town.id)
        };
        let rstem = town.wall.and_then(|w| {
            let t = if self.far { tier } else { display };
            art.resolve_wall_ring(w.ring, w.bastion, w.constantinople, w.building, t)
        });
        let drop = if self.far { CITY_DROP } else { 0.0 };
        let size = sprite_size(
            CITY_WORLD
                * self.s
                * if self.far {
                    1.0
                } else {
                    town_scale.max(ring_scale)
                },
        );
        let img = stem.as_deref().and_then(|st| art.image(st, size));
        let ring = rstem.as_deref().and_then(|r| {
            if self.far {
                art.image(r, size)
            } else {
                art.wall_image(r, size)
            }
        });
        let sprite = |out: &mut Canvas, sp: &Sprite, part: Part, scale: f64, drop: f64| {
            let k = CITY_WORLD / CITY_CANVAS;
            let size = CITY_WORLD * scale * self.s;
            let x = ox - (GROUND_X0 + GROUND_X1) / 2.0 * k * scale * self.s;
            let y = oy + (-GROUND_MIDDLE * k * scale + drop) * self.s;
            let n = sp.h as f64;
            let cut = js_round(n * GROUND_MIDDLE / CITY_CANVAS);
            let (rows, y, h) = match part {
                Part::All => ((0.0, n), y, size),
                Part::Back => ((0.0, cut + 1.0), y, size * (cut + 1.0) / n),
                Part::Front => ((cut, n), y + size * cut / n, size * (n - cut) / n),
            };
            out.draw(sp, rows, x, y, size, h, self.alpha, false);
        };
        if self.far || rstem.is_none() {
            if let Some((_, img)) = &img {
                sprite(out, img, Part::All, town_scale, drop);
            }
            if let Some((_, ring)) = &ring {
                sprite(out, ring, Part::All, 1.0, CITY_DROP);
            }
            return;
        }
        // The town stands inside its ring: the far wall behind it, the near wall in front.
        if let Some((_, r)) = &ring {
            sprite(out, r, Part::Back, ring_scale, drop);
        }
        let fitted = match (&img, &ring) {
            (Some(i), Some(r)) => art.walled_town(i, r),
            _ => None,
        };
        if let Some(f) = &fitted {
            sprite(out, f, Part::All, ring_scale, drop);
        } else if let Some((_, i)) = &img {
            sprite(out, i, Part::All, ring_scale * WALLED_TOWN_SCALE, drop);
        }
        if let Some((_, r)) = &ring {
            sprite(out, r, Part::Front, ring_scale, drop);
        }
    }
}

#[derive(Clone, Copy)]
enum Part {
    All,
    Back,
    Front,
}

/// `cityArtFootprint(CITY_WORLD * scale, 0)`: the painted town's ground oval, roofs and walls about its hex centre,
/// in world units (x0, y0, x1, y1).
pub fn footprint(scale: f64) -> [f64; 4] {
    let k = CITY_WORLD * scale / CITY_CANVAS;
    let half = (GROUND_X1 - GROUND_X0) / 2.0 * k;
    [
        -half,
        -(GROUND_MIDDLE - 190.0) * k,
        half,
        (GROUND_BOTTOM - GROUND_MIDDLE) * k,
    ]
}
