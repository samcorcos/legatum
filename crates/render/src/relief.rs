//! Shaded relief for Mountains and Hills: a procedural height field per connected highland, lit from the
//! north-west and stood up in the towns' oblique view, baked into an RGBA patch per highland. A port of the web
//! map's `app/src/map/relief.ts`; it must stay in step with it until the web map uses this Rust code
//! (plans/native-client.md phase 3). Maths runs in f64 and buffers in f32, as the JS does, so the pixels match.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use legatum_core::types::Terrain;

use crate::noise::{HEX_SIZE, center_x, center_y, js_round, nearest_tile, neighbor_index, rnd};

/// Pixels per world unit of a patch.
pub const RELIEF_SCALE: f64 = 2.0;
/// Texels of the rock detail tile per world unit.
pub const ROCK_DETAIL_TEXELS: u32 = 4;
/// How far relief reaches past the outer hex centres (world units).
const REACH: f64 = HEX_SIZE * 1.75;
const S: f64 = HEX_SIZE;
const RIDGE_PROFILE: f64 = 1.35;
/// World px a full-height peak rises on screen.
const LIFT: f64 = S * 0.82;
const TILE: usize = 256;

/// One highland's baked relief.
pub struct ReliefPatch {
    /// World position of pixel (0, 0).
    pub x0: f32,
    pub y0: f32,
    /// Size in pixels.
    pub w: u32,
    pub h: u32,
    pub scale: f32,
    /// Unpremultiplied RGBA.
    pub rgba: Vec<u8>,
    /// Where the rock is (white, alpha = mountain coverage): the rock detail is cut to it.
    pub rock: Vec<u8>,
    /// The tiles the patch is built from.
    pub tiles: Vec<usize>,
}

type TerrainAt<'a> = &'a dyn Fn(usize) -> Option<Terrain>;

fn is_high(t: Option<Terrain>) -> bool {
    matches!(t, Some(Terrain::Mountains | Terrain::Hills))
}

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A `Uint8ClampedArray` store: clamp, round half to even, NaN to 0.
fn u8c(v: f64) -> u8 {
    if v.is_nan() {
        0
    } else {
        v.clamp(0.0, 255.0).round_ties_even() as u8
    }
}

/// Noise tiles by (cell, octaves, seed, ridged).
type TileCache = Mutex<HashMap<(u32, u32, i64, bool), Arc<Vec<f32>>>>;

/// A periodic noise tile: `fbm` sums value-noise octaves, `ridge` sums (1 - |2v - 1|)^2 per octave.
fn tile(cell: u32, oct: u32, seed: i64, ridge: bool) -> Arc<Vec<f32>> {
    static TILES: OnceLock<TileCache> = OnceLock::new();
    let cache = TILES.get_or_init(Default::default);
    if let Some(t) = cache.lock().unwrap().get(&(cell, oct, seed, ridge)) {
        return t.clone();
    }
    let mut t = vec![0f32; TILE * TILE];
    let mut norm = 0.0;
    let mut a = 1.0f64;
    for o in 0..oct {
        let c = cell as f64 / 2f64.powi(o as i32);
        let lat = js_round(TILE as f64 / c) as i64;
        let s = seed + o as i64 * 13;
        for y in 0..TILE {
            let fy = (y as f64 / TILE as f64) * lat as f64;
            let yi = fy.floor();
            let mut v = fy - yi;
            v = v * v * (3.0 - 2.0 * v);
            let yi = yi as i64;
            for x in 0..TILE {
                let fx = (x as f64 / TILE as f64) * lat as f64;
                let xi = fx.floor();
                let mut u = fx - xi;
                u = u * u * (3.0 - 2.0 * u);
                let xi = xi as i64;
                let va = rnd(xi % lat, yi % lat, s);
                let vb = rnd((xi + 1) % lat, yi % lat, s);
                let vc = rnd(xi % lat, (yi + 1) % lat, s);
                let vd = rnd((xi + 1) % lat, (yi + 1) % lat, s);
                let n = va + (vb - va) * u + (vc - va) * v + (va - vb - vc + vd) * u * v;
                let add = if ridge {
                    a * (1.0 - (2.0 * n - 1.0).abs()).powi(2)
                } else {
                    a * n
                };
                let p = y * TILE + x;
                t[p] = (t[p] as f64 + add) as f32;
            }
        }
        norm += a;
        a *= if ridge { 0.55 } else { 0.5 };
    }
    for v in &mut t {
        *v = (*v as f64 / norm) as f32;
    }
    let t = Arc::new(t);
    cache
        .lock()
        .unwrap()
        .insert((cell, oct, seed, ridge), t.clone());
    t
}

/// A sampler of a tile whose base lattice spacing is `cell` world units, at world points.
struct Field {
    t: Arc<Vec<f32>>,
    k: f64,
}

impl Field {
    fn new(cell: u32, oct: u32, seed: i64, ridge: bool) -> Field {
        let k = TILE as f64 / js_round(TILE as f64 / cell as f64) / cell as f64;
        Field {
            t: tile(cell, oct, seed, ridge),
            k,
        }
    }
    fn at(&self, x: f64, y: f64) -> f64 {
        const M: i32 = TILE as i32 - 1;
        let (fx, fy) = (x * self.k, y * self.k);
        let (xi, yi) = (fx.floor(), fy.floor());
        let (u, v) = (fx - xi, fy - yi);
        let (x0, y0) = (
            (xi as i64 as i32 & M) as usize,
            (yi as i64 as i32 & M) as usize,
        );
        let (x1, y1) = ((x0 + 1) & M as usize, (y0 + 1) & M as usize);
        let t = &self.t;
        let a = t[y0 * TILE + x0] as f64;
        let b = t[y0 * TILE + x1] as f64;
        let c = t[y1 * TILE + x0] as f64;
        let d = t[y1 * TILE + x1] as f64;
        a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
    }
}

struct Fields {
    edge: Field,
    warp_x: Field,
    warp_y: Field,
    crest: Field,
    gully_x: Field,
    gully_y: Field,
    gully: Field,
    grain: Field,
    fine: Field,
}

fn fields() -> &'static Fields {
    static F: OnceLock<Fields> = OnceLock::new();
    F.get_or_init(|| Fields {
        edge: Field::new(22, 3, 12, false),
        warp_x: Field::new(45, 3, 51, false),
        warp_y: Field::new(45, 3, 52, false),
        crest: Field::new(55, 3, 10, true),
        gully_x: Field::new(20, 2, 61, false),
        gully_y: Field::new(20, 2, 62, false),
        gully: Field::new(18, 2, 70, true),
        grain: Field::new(6, 2, 9, false),
        fine: Field::new(3, 3, 77, false),
    })
}

/// In-place separable box blur, three passes (close to a Gaussian of the given sigma, in pixels).
fn blur(f: &mut [f32], w: usize, h: usize, sigma: f64) {
    let r = js_round(sigma * 0.87).max(1.0) as i64;
    let (wi, hi) = (w as i64, h as i64);
    let div = (2 * r + 1) as f64;
    let mut tmp = vec![0f32; w.max(h)];
    for _ in 0..3 {
        for y in 0..h {
            let o = y * w;
            let row = |x: i64| f[o + x.clamp(0, wi - 1) as usize] as f64;
            let mut acc = 0.0;
            for x in -r..=r {
                acc += row(x);
            }
            for x in 0..wi {
                tmp[x as usize] = (acc / div) as f32;
                acc += row(x + r + 1) - row(x - r);
            }
            f[o..o + w].copy_from_slice(&tmp[..w]);
        }
        for x in 0..w {
            let col = |f: &[f32], y: i64| f[y.clamp(0, hi - 1) as usize * w + x] as f64;
            let mut acc = 0.0;
            for y in -r..=r {
                acc += col(f, y);
            }
            for y in 0..hi {
                tmp[y as usize] = (acc / div) as f32;
                acc += col(f, y + r + 1) - col(f, y - r);
            }
            for y in 0..h {
                f[y * w + x] = tmp[y];
            }
        }
    }
}

/// Connected highlands (Mountains and Hills together, explored only), each sorted, in order of their first tile.
pub fn highlands(w: i32, h: i32, terrain_at: TerrainAt) -> Vec<Vec<usize>> {
    let n = (w * h) as usize;
    let mut seen = vec![false; n];
    let mut out = Vec::new();
    for i in 0..n {
        if seen[i] || !is_high(terrain_at(i)) {
            continue;
        }
        let mut comp = Vec::new();
        let mut stack = vec![i];
        seen[i] = true;
        while let Some(j) = stack.pop() {
            comp.push(j);
            for e in 0..6 {
                if let Some(k) = neighbor_index(j, e, w, h)
                    && !seen[k]
                    && is_high(terrain_at(k))
                {
                    seen[k] = true;
                    stack.push(k);
                }
            }
        }
        comp.sort_unstable();
        out.push(comp);
    }
    out
}

/// Every highland's relief patch.
pub fn build_relief(w: i32, h: i32, terrain_at: TerrainAt) -> Vec<ReliefPatch> {
    highlands(w, h, terrain_at)
        .into_iter()
        .map(|t| build_relief_patch(w, h, terrain_at, t))
        .collect()
}

/// One highland's patch.
pub fn build_relief_patch(w: i32, h: i32, terrain_at: TerrainAt, tiles: Vec<usize>) -> ReliefPatch {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &i in &tiles {
        let (x, y) = (center_x(i, w), center_y(i, w));
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let k = RELIEF_SCALE;
    let x0 = (min_x - REACH).floor();
    let y0 = (min_y - REACH).floor();
    let pw = ((max_x + REACH - x0) * k).ceil() as usize;
    let ph = ((max_y + REACH - y0) * k).ceil() as usize;
    let n = pw * ph;
    let nf = fields();
    let wx = |px: usize| x0 + (px as f64 + 0.5) / k;
    let wy = |py: usize| y0 + (py as f64 + 0.5) / k;
    let neighbours = |i: usize| (0..6).filter_map(move |e| neighbor_index(i, e, w, h));

    // Per pixel: the irregular region masks, and whether its nearest tile is a highland or touches one.
    let mut reg_m = vec![0f32; n];
    let mut reg_h = vec![0f32; n];
    let mut keep = vec![0f32; n];
    let mut reach = vec![false; (w * h) as usize];
    for &i in &tiles {
        reach[i] = true;
        for j in neighbours(i) {
            reach[j] = true;
        }
    }
    let mut live = vec![false; n];
    for py in 0..ph {
        let y = wy(py);
        for px in 0..pw {
            let p = py * pw + px;
            let x = wx(px);
            let i = nearest_tile(x, y, w, h);
            if !reach[i] {
                continue;
            }
            let t = terrain_at(i);
            let (dx, dy) = (x - center_x(i, w), y - center_y(i, w));
            let d = (dx * dx + dy * dy).sqrt();
            let edge = nf.edge.at(x, y);
            if t == Some(Terrain::Mountains) && d < S * (0.95 + 0.4 * edge) {
                reg_m[p] = 1.0;
            }
            if t == Some(Terrain::Hills) && d < S * (0.92 + 0.3 * edge) {
                reg_h[p] = 1.0;
            }
            // Relief never reaches into water or the unknown.
            keep[p] = if matches!(t, None | Some(Terrain::Ocean | Terrain::Coast)) {
                0.0
            } else {
                1.0
            };
            live[p] = true;
        }
    }
    blur(&mut keep, pw, ph, 2.0 * k);

    // Mountains: a peak per tile and a ridge to each neighbouring peak, on a warped plane so ridges bend.
    let mut peaks: Vec<(usize, f64, f64, f64)> = Vec::new();
    for &i in &tiles {
        if terrain_at(i) != Some(Terrain::Mountains) {
            continue;
        }
        let (c, r) = ((i as i32 % w) as i64, (i as i32 / w) as i64);
        let lone = !neighbours(i).any(|j| terrain_at(j) == Some(Terrain::Mountains));
        let jit = if lone { 0.12 } else { 1.0 };
        peaks.push((
            i,
            center_x(i, w) + (rnd(c, r, 1) - 0.5) * S * 0.45 * jit,
            center_y(i, w) + (rnd(c, r, 2) - 0.5) * S * 0.35 * jit,
            if lone {
                0.86 + 0.14 * rnd(c, r, 3)
            } else {
                0.8 + 0.2 * rnd(c, r, 3)
            },
        ));
    }
    let peak_of: HashMap<usize, usize> = peaks.iter().enumerate().map(|(k, p)| (p.0, k)).collect();
    let mut warp_x = vec![0f32; n];
    let mut warp_y = vec![0f32; n];
    for py in 0..ph {
        for px in 0..pw {
            let p = py * pw + px;
            if !live[p] {
                continue;
            }
            let (x, y) = (wx(px), wy(py));
            warp_x[p] = (x + (nf.warp_x.at(x, y) - 0.5) * S * 0.6) as f32;
            warp_y[p] = (y + (nf.warp_y.at(x, y) - 0.5) * S * 0.6) as f32;
        }
    }
    // Each pixel keeps the crest it is highest under: its height, how far down that crest's flank it is (0 at the
    // crest, 1 at the foot) and where along the crest it sits, so spurs can run down the flanks.
    let mut bb = vec![0f32; n];
    let mut dd_ = vec![0f32; n];
    let mut aa = vec![0f32; n];
    let rr = S * 1.3;
    type F2<'a> = &'a dyn Fn(f64, f64) -> f64;
    let mut stamp =
        |bx0: f64, by0: f64, bx1: f64, by1: f64, f: F2, rad: f64, along: F2, dist: F2| {
            let m = S * 0.5;
            let ax = ((bx0 - m - x0) * k).floor().max(0.0) as i64;
            let bx = ((bx1 + m - x0) * k).ceil().min(pw as f64 - 1.0) as i64;
            let ay = ((by0 - m - y0) * k).floor().max(0.0) as i64;
            let by = ((by1 + m - y0) * k).ceil().min(ph as f64 - 1.0) as i64;
            for py in ay..=by {
                for px in ax..=bx {
                    let p = py as usize * pw + px as usize;
                    if !live[p] {
                        continue;
                    }
                    let (x, y) = (warp_x[p] as f64, warp_y[p] as f64);
                    let v = f(x, y);
                    if v > bb[p] as f64 {
                        bb[p] = v as f32;
                        aa[p] = along(x, y) as f32;
                        dd_[p] = (dist(x, y) / rad).min(1.0) as f32;
                    }
                }
            }
        };
    // Crests join neighbouring peaks along a spanning tree (level links first, so ranges run long), never in a
    // closed triangle, whose inside would be one flat face.
    let mut crest_links: HashMap<usize, Vec<usize>> = HashMap::new();
    {
        let mut parent: HashMap<usize, usize> = peaks.iter().map(|p| (p.0, p.0)).collect();
        let find = |parent: &HashMap<usize, usize>, mut a: usize| {
            while parent[&a] != a {
                a = parent[&a];
            }
            a
        };
        let mut edges: Vec<(f64, usize, usize)> = Vec::new();
        for &(i, ..) in &peaks {
            for e in 0..6 {
                if let Some(j) = neighbor_index(i, e, w, h)
                    && j > i
                    && peak_of.contains_key(&j)
                {
                    edges.push((
                        if e == 0 || e == 3 {
                            0.0
                        } else {
                            1.0 + rnd(i as i64, j as i64, 41)
                        },
                        i,
                        j,
                    ));
                }
            }
        }
        edges.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i, j) in edges {
            let (a, b) = (find(&parent, i), find(&parent, j));
            if a == b {
                continue;
            }
            parent.insert(a, b);
            crest_links.entry(i).or_default().push(j);
        }
    }
    // Shoulders: two lower summits leaning off each peak, so no mountain is a lone cone.
    for &(i, px, py, ht) in &peaks {
        let (c, r) = ((i as i32 % w) as i64, (i as i32 / w) as i64);
        for q in 0..2i64 {
            let ang = (rnd(c, r, 140 + q) + q as f64 * 0.5) * std::f64::consts::PI * 2.0;
            let off = S * (0.3 + 0.2 * rnd(c, r, 150 + q));
            let sx = px + ang.cos() * off;
            let sy = py + ang.sin() * off * 0.8;
            let sh = ht * (0.55 + 0.2 * rnd(c, r, 160 + q));
            let rs = rr * 0.7;
            stamp(
                sx - rs,
                sy - rs,
                sx + rs,
                sy + rs,
                &|x, y| {
                    let qq = ((x - sx) * (x - sx) + (y - sy) * (y - sy)) / (rs * rs);
                    if qq >= 1.0 {
                        0.0
                    } else {
                        sh * (1.0 - qq.sqrt()).powf(RIDGE_PROFILE)
                    }
                },
                rs,
                &|x, y| (y - sy).atan2(x - sx) * rs * 0.6 + 50.0 * q as f64 + 20.0,
                &|x, y| ((x - sx) * (x - sx) + (y - sy) * (y - sy)).sqrt(),
            );
        }
    }
    for &(i, px, py, ht) in &peaks {
        stamp(
            px - rr,
            py - rr,
            px + rr,
            py + rr,
            &|x, y| {
                let q = ((x - px) * (x - px) + (y - py) * (y - py)) / (rr * rr);
                if q >= 1.0 {
                    0.0
                } else {
                    ht * (1.0 - q.sqrt()).powf(RIDGE_PROFILE)
                }
            },
            rr,
            &|x, y| (y - py).atan2(x - px) * rr * 0.6,
            &|x, y| ((x - px) * (x - px) + (y - py) * (y - py)).sqrt(),
        );
        for &j in crest_links.get(&i).map(Vec::as_slice).unwrap_or(&[]) {
            let (_, qx, qy, qh) = peaks[peak_of[&j]];
            let (vx, vy) = (qx - px, qy - py);
            let l = vx * vx + vy * vy;
            let len = l.sqrt();
            let rr2 = rr * 0.95;
            let t_at = |x: f64, y: f64| (((x - px) * vx + (y - py) * vy) / l).clamp(0.0, 1.0);
            let sd = |x: f64, y: f64| {
                let t = t_at(x, y);
                let (ex, ey) = (x - px - t * vx, y - py - t * vy);
                (ex * ex + ey * ey).sqrt()
            };
            stamp(
                px.min(qx) - rr2,
                py.min(qy) - rr2,
                px.max(qx) + rr2,
                py.max(qy) + rr2,
                &|x, y| {
                    let t = t_at(x, y);
                    let d = sd(x, y) / rr2;
                    if d >= 1.0 {
                        0.0
                    } else {
                        (ht * (1.0 - t) + qh * t)
                            * (0.9 - 0.32 * (t * std::f64::consts::PI).sin())
                            * (1.0 - d).powf(RIDGE_PROFILE)
                    }
                },
                rr2,
                &|x, y| t_at(x, y) * len + i as f64 * 7.3,
                &sd,
            );
        }
    }

    // Hills: anisotropic rolling ridges blended by a smooth max, so clusters form uplands with real valleys.
    let mut dome_h = reg_h;
    blur(&mut dome_h, pw, ph, 0.34 * S * k);
    let mut bh = vec![0f32; n];
    for &i in &tiles {
        if terrain_at(i) != Some(Terrain::Hills) {
            continue;
        }
        let (c, r) = ((i as i32 % w) as i64, (i as i32 / w) as i64);
        let count: i64 = if rnd(c, r, 9) > 0.35 { 2 } else { 3 };
        for q in 0..count {
            let ang = (q as f64 / count as f64 + rnd(c, r, 10) * 0.65) * std::f64::consts::PI * 2.0;
            let rad = if q == 0 {
                S * (0.14 + 0.24 * rnd(c, r, 14))
            } else {
                S * (0.42 + 0.22 * rnd(c, r, 15 + q))
            };
            let hx = center_x(i, w) + ang.cos() * rad + (rnd(c, r, 11 + q) - 0.5) * S * 0.28;
            let hy = center_y(i, w) + ang.sin() * rad * 0.85 + (rnd(c, r, 21 + q) - 0.5) * S * 0.24;
            let amp = (if q == 0 { 0.86 } else { 0.64 }) + 0.26 * rnd(c, r, 30 + q);
            let rot = (rnd(c, r, 40 + q) - 0.5) * 1.25;
            let (ca, sa) = (rot.cos(), rot.sin());
            let sx = S * (0.50 + 0.22 * rnd(c, r, 50 + q));
            let sy = S * (0.28 + 0.12 * rnd(c, r, 60 + q));
            let span = sx.max(sy) * 2.5;
            let ax = ((hx - span - x0) * k).floor().max(0.0) as i64;
            let bx = ((hx + span - x0) * k).ceil().min(pw as f64 - 1.0) as i64;
            let ay = ((hy - span - y0) * k).floor().max(0.0) as i64;
            let by = ((hy + span - y0) * k).ceil().min(ph as f64 - 1.0) as i64;
            for py in ay..=by {
                for px in ax..=bx {
                    let (x, y) = (wx(px as usize), wy(py as usize));
                    let rx0 = x - hx + (nf.warp_x.at(x * 0.9, y * 0.9) - 0.5) * S * 0.22;
                    let ry0 = y - hy + (nf.warp_y.at(x * 0.9, y * 0.9) - 0.5) * S * 0.22;
                    let dx = (rx0 * ca + ry0 * sa) / sx;
                    let dy = (-rx0 * sa + ry0 * ca) / sy;
                    let mnd = amp * (-(dx * dx + dy * dy) * 1.25).exp();
                    let idx = py as usize * pw + px as usize;
                    let prev = bh[idx] as f64;
                    bh[idx] = (prev.max(mnd) + prev.min(mnd) * 0.16) as f32;
                }
            }
        }
    }

    // Heights and coverage.
    let mut ht = vec![0f32; n];
    let mut a_m = vec![0f32; n];
    let mut a_h = vec![0f32; n];
    let mut hm = vec![0f32; n];
    blur(&mut reg_m, pw, ph, 2.5 * k);
    for py in 0..ph {
        for px in 0..pw {
            let p = py * pw + px;
            let b = bb[p] as f64;
            let dome = dome_h[p] as f64;
            if b < 0.001 && dome < 0.01 {
                continue;
            }
            let (x, y) = (wx(px), wy(py));
            let val = nf.gully.at(
                x + (nf.gully_x.at(x, y) - 0.5) * 30.0,
                y + (nf.gully_y.at(x, y) - 0.5) * 30.0,
            );
            // Spurs: ribs running down each flank, valleys between them deepening toward the foot.
            let dd = dd_[p] as f64;
            let spur = nf.gully.at(
                aa[p] as f64 * 0.9 + 14.0 * nf.warp_x.at(x * 1.7, y * 1.7),
                dd * rr * 0.3 + 40.0,
            );
            let m = b
                * (1.0 - 0.42 * dd.powf(0.8) * (1.0 - spur).powf(1.3))
                * (0.8 + 0.25 * val + 0.2 * nf.crest.at(x, y))
                + 0.015 * nf.grain.at(x, y) * smooth(0.05, 0.2, b);
            let hill_interior = smooth(0.16, 0.64, dome) * (1.0 - reg_m[p] as f64);
            hm[p] = (m * (1.0 - 0.62 * hill_interior)) as f32;
            a_m[p] = (smooth(0.03, 0.26, b) * keep[p] as f64 * (1.0 - 0.88 * hill_interior)) as f32;
            let hb = (bh[p] as f64).min(1.1) * smooth(0.08, 0.46, dome);
            a_h[p] = (smooth(0.14, 0.52, dome) * keep[p] as f64 * (1.0 - a_m[p] as f64)) as f32;
            ht[p] = (hm[p] as f64
                + hb * (0.38 + 0.055 * val + 0.018 * nf.grain.at(x, y)) * (1.0 - a_m[p] as f64))
                as f32;
        }
    }
    blur(&mut hm, pw, ph, 0.3 * k);

    // Light from the upper left: limestone crests and sepia faces above olive hills.
    let (lx, ly, lz) = (-0.68f64, 0.12f64, 0.72f64);
    let ln = (lx * lx + ly * ly + lz * lz).sqrt();
    let flat = lz / ln;
    let g = S * 1.2 * k / 2.0;
    let mut rgba = vec![0u8; n * 4];
    let mut rock = vec![0u8; n * 4];
    for py in 0..ph {
        for px in 0..pw {
            let p = py * pw + px;
            let (am, ah) = (a_m[p] as f64, a_h[p] as f64);
            if am < 0.004 && ah < 0.004 {
                continue;
            }
            let hx = (ht[py * pw + (px + 1).min(pw - 1)] as f64
                - ht[py * pw + px.saturating_sub(1)] as f64)
                * g;
            let hy = (ht[(py + 1).min(ph - 1) * pw + px] as f64
                - ht[py.saturating_sub(1) * pw + px] as f64)
                * g;
            let nl = (hx * hx + hy * hy + 1.0).sqrt();
            let lit = (-hx * lx - hy * ly + lz) / nl / ln - flat;
            let (x, y) = (wx(px), wy(py));
            let (mut r, mut gg, mut b, a);
            if am >= ah {
                let fine = 0.95 + 0.1 * nf.fine.at(x, y);
                // The feathered foot keeps only a little of the shading, so a shade side never smudges the grass.
                let lift = (1.0
                    + (((1.0 + 0.66 * (lit * 1.8).tanh()) * (1.0 + 0.14 * hm[p] as f64))
                        .min(1.36)
                        - 1.0)
                        * smooth(0.18, 0.78, am))
                    * fine;
                let warm = lit > 0.0;
                r = 155.0 * lift * if warm { 1.05 } else { 0.94 };
                gg = 141.0 * lift * if warm { 1.03 } else { 0.95 };
                b = 117.0 * lift * if warm { 1.0 } else { 0.97 };
                // Broken scree near the crest, with pale snow in the upper, lit pockets.
                let snow_line = 0.64 + 0.18 * nf.crest.at(x, y);
                let snow = smooth(snow_line, snow_line + 0.18, hm[p] as f64)
                    * 0.86
                    * smooth(-0.2, 0.18, lit);
                r = r * (1.0 - snow) + 240.0 * snow;
                gg = gg * (1.0 - snow) + 236.0 * snow;
                b = b * (1.0 - snow) + 226.0 * snow;
                // A faint engraved hatch in the shade.
                let hatch = 0.5 + 0.5 * ((x * 0.6 + y * 0.8) * 1.3).sin();
                let shade = 1.0 - 0.08 * hatch * smooth(0.02, 0.3, -lit);
                r *= shade;
                gg *= shade;
                b *= shade;
                a = am;
            } else {
                // Grassy rolling hills: warm sunlit NW slopes and soft olive SE shadows.
                let f = (lit * 2.7).tanh();
                let a0;
                if f >= 0.0 {
                    (r, gg, b, a0) = (234.0, 224.0, 170.0, f * 0.68);
                } else {
                    (r, gg, b, a0) = (98.0, 96.0, 58.0, -f * 0.58);
                }
                let tint = 0.30 * (1.0 - a0);
                let opacity = tint + a0;
                r = (r * a0 + 160.0 * tint) / opacity;
                gg = (gg * a0 + 153.0 * tint) / opacity;
                b = (b * a0 + 104.0 * tint) / opacity;
                a = opacity * ah;
            }
            let o = p * 4;
            rgba[o] = u8c(r);
            rgba[o + 1] = u8c(gg);
            rgba[o + 2] = u8c(b);
            rgba[o + 3] = u8c(a * 255.0);
            rock[o..o + 3].fill(255);
            rock[o + 3] = u8c(am * 255.0);
        }
    }
    project(&rgba, &rock, &ht, pw, ph, k, x0, y0, tiles)
}

/// Stand the relief up in the towns' oblique view: each pixel rises by its height, nearer (lower) ground hides
/// what stands behind it, and the steep faces this exposes fill down to the ground in front. A ridge seen
/// against land well behind it gets a faint darker edge, so silhouettes read at a distance.
#[allow(clippy::too_many_arguments)]
fn project(
    rgba: &[u8],
    rock: &[u8],
    ht: &[f32],
    pw: usize,
    ph: usize,
    k: f64,
    x0: f64,
    y0: f64,
    tiles: Vec<usize>,
) -> ReliefPatch {
    let lp = (LIFT * k).ceil() as usize;
    let oh = ph + lp;
    let mut out = vec![0u8; pw * oh * 4];
    let mut orock = vec![0u8; pw * oh * 4];
    let mut src = vec![-1i64; pw * oh];
    // Rows are stepped at a quarter pixel with height and colour blended between them, so a steep slope fills from
    // its own samples instead of stretching one pixel's colour down a face.
    const SUB: usize = 4;
    let lerp = |a: u8, b: u8, t: f64| a as f64 + (b as f64 - a as f64) * t;
    for px in 0..pw {
        let mut top = oh as i64;
        for s4 in (0..=(ph - 1) * SUB).rev() {
            let fy = s4 as f64 / SUB as f64;
            let py = fy.floor() as usize;
            let t = fy - py as f64;
            let p = py * pw + px;
            let pn = (py + 1).min(ph - 1) * pw + px;
            let (i, j) = (p * 4, pn * 4);
            let a = lerp(rgba[i + 3], rgba[j + 3], t);
            if a < 0.5 {
                continue;
            }
            let hgt = ht[p] as f64 + (ht[pn] as f64 - ht[p] as f64) * t;
            let sy = js_round(fy + lp as f64 - hgt * lp as f64) as i64;
            if sy >= top {
                continue;
            }
            let span = (top - sy) as f64;
            for y in sy.max(0)..top {
                let q = y as usize * pw + px;
                let o = q * 4;
                // A face still taller than a pixel darkens a little toward its foot.
                let sh = if span > 1.0 {
                    1.0 - 0.13 * ((y - sy) as f64 / span)
                } else {
                    1.0
                };
                for ch in 0..3 {
                    out[o + ch] = u8c(lerp(rgba[i + ch], rgba[j + ch], t) * sh);
                }
                out[o + 3] = u8c(a);
                orock[o..o + 3].fill(255);
                orock[o + 3] = u8c(lerp(rock[i + 3], rock[j + 3], t));
                src[q] = py as i64;
            }
            top = sy;
        }
    }
    // Silhouette: the top pixel of a face that stands well in front of what shows above it.
    let gap = 5.0 * k;
    for y in 1..oh {
        for x in 0..pw {
            let q = y * pw + x;
            let (a, b) = (src[q], src[q - pw]);
            if a < 0 || out[q * 4 + 3] < 40 || (ht[a as usize * pw + x] as f64) < 0.08 {
                continue;
            }
            if b >= 0 && ((a - b) as f64) < gap {
                continue;
            }
            let o = q * 4;
            // Rocky ridges keep a crisp cut edge; grassy hill crests get a soft rim.
            let rock_edge = smooth(0.4, 0.8, orock[o + 3] as f64 / 255.0);
            let edge = 0.10 + 0.30 * rock_edge;
            out[o] = u8c(out[o] as f64 * (1.0 - edge));
            out[o + 1] = u8c(out[o + 1] as f64 * (1.0 - edge));
            out[o + 2] = u8c(out[o + 2] as f64 * (1.0 - edge * 0.95));
        }
    }
    ReliefPatch {
        x0: x0 as f32,
        y0: (y0 - lp as f64 / k) as f32,
        w: pw as u32,
        h: oh as u32,
        scale: k as f32,
        rgba: out,
        rock: orock,
        tiles,
    }
}

/// A seamless rock detail tile (white with fine dark strata, cracks and grit), RGBA, multiplied over the relief's
/// rock at device resolution: the relief gives the form, this gives the engraving-fine surface.
pub fn rock_detail_tile(size: u32) -> Vec<u8> {
    let strata = tile(9, 3, 301, true);
    let crack = tile(5, 2, 302, true);
    let grit = tile(2, 2, 303, false);
    let wob = tile(14, 2, 304, false);
    let at = |t: &[f32], x: f64, y: f64| {
        const M: i32 = TILE as i32 - 1;
        t[(y.floor() as i64 as i32 & M) as usize * TILE + (x.floor() as i64 as i32 & M) as usize]
            as f64
    };
    let size = size as usize;
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f64 / size as f64) * TILE as f64;
            let v = (y as f64 / size as f64) * TILE as f64;
            // Strata run roughly level, bent by a slow wobble; cracks cut across; grit speckles.
            let sv = at(&strata, u * 0.35, v * 1.6 + at(&wob, u, v) * 40.0);
            let line = smooth(0.82, 0.97, sv);
            let cr = smooth(0.9, 0.99, at(&crack, u, v));
            let g = at(&grit, u, v);
            let val = 1.0 - 0.32 * line - 0.25 * cr - 0.1 * smooth(0.55, 0.9, g);
            let o = (y * size + x) * 4;
            out[o] = u8c(255.0 * val);
            out[o + 1] = u8c(255.0 * val * 0.99);
            out[o + 2] = u8c(255.0 * val * 0.96);
            out[o + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::hash3;

    fn terrain(ch: u8) -> Option<Terrain> {
        match ch {
            b'O' => Some(Terrain::Ocean),
            b'C' => Some(Terrain::Coast),
            b'G' => Some(Terrain::Grassland),
            b'P' => Some(Terrain::Plains),
            b'F' => Some(Terrain::Forest),
            b'H' => Some(Terrain::Hills),
            b'M' => Some(Terrain::Mountains),
            _ => None,
        }
    }

    fn map(rows: &[&'static str]) -> (i32, i32, impl Fn(usize) -> Option<Terrain>) {
        let w = rows[0].len();
        let rows: Vec<&'static str> = rows.to_vec();
        (w as i32, rows.len() as i32, move |i: usize| {
            terrain(rows[i / w].as_bytes()[i % w])
        })
    }

    fn alpha_at(p: &ReliefPatch, x: f64, y: f64) -> u8 {
        let px = ((x - p.x0 as f64) * p.scale as f64).floor();
        let py = ((y - p.y0 as f64) * p.scale as f64).floor();
        if px < 0.0 || py < 0.0 || px >= p.w as f64 || py >= p.h as f64 {
            return 0;
        }
        p.rgba[(py as usize * p.w as usize + px as usize) * 4 + 3]
    }

    #[test]
    fn relief_covers_highlands_and_never_water() {
        // A lone mountain and a three-tile hill cluster on a grass island in the sea.
        let (w, h, at) = map(&[
            "OOOOOOOOOO",
            "OOOOOOOOOO",
            "OOGGGGGGOO",
            "OOGMGGHHOO",
            "OOGGGGHGOO",
            "OOGGGGGGOO",
            "OOOOOOOOOO",
            "OOOOOOOOOO",
        ]);
        let ps = build_relief(w, h, &at);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0].tiles, vec![33]);
        assert_eq!(ps[1].tiles, vec![36, 37, 46]);
        let land: Vec<usize> = (0..(w * h) as usize)
            .filter(|&i| at(i) != Some(Terrain::Ocean))
            .collect();
        let (lx0, lx1) = land
            .iter()
            .map(|&i| center_x(i, w))
            .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let ly1 = land
            .iter()
            .map(|&i| center_y(i, w))
            .fold(f64::MIN, f64::max);
        for p in &ps {
            // Most of each highland hex carries relief.
            for &i in &p.tiles {
                let (cx, cy) = (center_x(i, w), center_y(i, w));
                let pts: Vec<(f64, f64)> = (0..100)
                    .map(|k| {
                        (
                            cx + (k % 10) as f64 * 5.0 - 22.5,
                            cy + (k / 10) as f64 * 5.0 - 22.5,
                        )
                    })
                    .collect();
                let lit = pts.iter().filter(|&&(x, y)| alpha_at(p, x, y) > 0).count();
                assert!(lit > 60, "tile {i}: only {lit}/100 points carry relief");
            }
            // Relief only rises (never falls) when stood up, so the open sea beside and below the island stays clear.
            for py in 0..p.h {
                for px in 0..p.w {
                    let x = p.x0 as f64 + (px as f64 + 0.5) / p.scale as f64;
                    let y = p.y0 as f64 + (py as f64 + 0.5) / p.scale as f64;
                    if x < lx0 - S || x > lx1 + S || y > ly1 + S {
                        assert_eq!(
                            p.rgba[(py * p.w + px) as usize * 4 + 3],
                            0,
                            "relief in the sea at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    /// Golden values from the web's relief.ts run under node on the same map: every byte of every patch and
    /// of the rock detail tile matched when this was ported (2026-12-20).
    #[test]
    fn relief_matches_web_golden() {
        let (w, h, at) = map(&[
            "OOOOOOOOOO",
            "OCCGGGGGPO",
            "OCGMGGGGPO",
            "OCGGGGGFPO",
            "OCGGGGHHPO",
            "OCGHGGH?PO",
            "OCMMMGGGPO",
            "OOOOOOOOOO",
        ]);
        let ps = build_relief(w, h, &at);
        let sum = |v: &[u8]| v.iter().map(|&b| b as u64).sum::<u64>();
        let got: Vec<_> = ps
            .iter()
            .map(|p| {
                (
                    p.x0,
                    p.y0,
                    p.w,
                    p.h,
                    p.tiles.clone(),
                    sum(&p.rgba),
                    sum(&p.rock),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (124.0, 15.0, 253, 312, vec![23], 12_269_331, 27_502_261),
                (
                    311.0,
                    123.0,
                    377,
                    420,
                    vec![46, 47, 56],
                    37_897_949,
                    68_687_820
                ),
                (
                    61.0,
                    177.0,
                    503,
                    420,
                    vec![53, 62, 63, 64],
                    41_307_337,
                    83_860_228
                ),
            ]
        );
        let px = |x: usize, y: usize| ps[2].rgba[(y * 503 + x) * 4..(y * 503 + x) * 4 + 4].to_vec();
        assert_eq!(px(200, 250), [76, 70, 60, 255]);
        assert_eq!(px(250, 300), [120, 111, 94, 255]);
        assert_eq!(px(100, 200), [0, 0, 0, 0]);
        assert_eq!(px(300, 180), [204, 195, 143, 131]);
        assert_eq!(px(400, 350), [138, 127, 108, 9]);
        assert_eq!(sum(&rock_detail_tile(64)), 4_061_204);
    }

    #[test]
    fn relief_hash_matches_js() {
        // From node: the web's hash3 and rnd.
        assert_eq!(rnd(3, 4, 5), 0.9919770788401365);
        assert_eq!(rnd(-2, 7, 0), 0.06462725531309843);
        assert_eq!(rnd(100, 200, 821), 0.9052594925742596);
        assert_eq!(hash3(-5, 123_456_789, 7), 0.350640042219311);
    }
}

/// A highland's patch depends on its tiles, their terrain and the explored ring round it (`reliefSig`).
fn relief_sig(
    w: i32,
    h: i32,
    terrain_at: TerrainAt,
    tiles: &[usize],
) -> Vec<(usize, Option<Terrain>)> {
    let mut ring: Vec<usize> = tiles
        .iter()
        .flat_map(|&i| (0..6).filter_map(move |e| neighbor_index(i, e, w, h)))
        .collect();
    ring.sort_unstable();
    ring.dedup();
    tiles
        .iter()
        .chain(ring.iter())
        .map(|&i| (i, terrain_at(i)))
        .collect()
}

/// Built patches kept between views, so a turn rebuilds only the highlands whose land changed.
#[derive(Clone, Default)]
pub struct ReliefCache {
    patches: HashMap<Vec<(usize, Option<Terrain>)>, Arc<ReliefPatch>>,
}

impl ReliefCache {
    /// Every highland's patch for this map, reusing unchanged ones and dropping ones no longer wanted.
    pub fn update(
        &mut self,
        w: i32,
        h: i32,
        terrain_at: &(dyn Fn(usize) -> Option<Terrain> + Sync),
    ) -> Vec<Arc<ReliefPatch>> {
        let wanted: Vec<_> = highlands(w, h, terrain_at)
            .into_iter()
            .map(|tiles| (relief_sig(w, h, terrain_at, &tiles), tiles))
            .collect();
        // Build new highlands on every core: each patch is independent (the web builds them in a worker).
        let missing: Vec<usize> = (0..wanted.len())
            .filter(|&k| !self.patches.contains_key(&wanted[k].0))
            .collect();
        let build = |k: usize| (k, build_relief_patch(w, h, terrain_at, wanted[k].1.clone()));
        // The browser's WebAssembly cannot start threads.
        #[cfg(target_arch = "wasm32")]
        let built: Vec<(usize, ReliefPatch)> = missing.iter().map(|&k| build(k)).collect();
        #[cfg(not(target_arch = "wasm32"))]
        let built: Vec<(usize, ReliefPatch)> = std::thread::scope(|scope| {
            let threads = std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .min(missing.len().max(1));
            let jobs: Vec<_> = (0..threads)
                .map(|t| {
                    let (build, missing) = (&build, &missing);
                    scope.spawn(move || {
                        missing
                            .iter()
                            .skip(t)
                            .step_by(threads)
                            .map(|&k| build(k))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|j| j.join().expect("relief worker"))
                .collect()
        });
        let mut fresh: HashMap<usize, Arc<ReliefPatch>> =
            built.into_iter().map(|(k, p)| (k, Arc::new(p))).collect();
        let mut out = Vec::new();
        let mut keep = HashMap::new();
        for (k, (sig, _)) in wanted.into_iter().enumerate() {
            let patch = match self.patches.remove(&sig) {
                Some(p) => p,
                None => fresh.remove(&k).expect("built above"),
            };
            out.push(patch.clone());
            keep.insert(sig, patch);
        }
        self.patches = keep;
        out
    }
}
