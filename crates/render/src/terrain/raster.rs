//! Pixel helpers for the land painter: the web map's procedural textures and fields (`app/src/map/noise.ts`: periodic
//! fbm tiles, mottle, grain, probit, `blurField`), the canvas blur, and the image operations the painter runs on
//! premultiplied RGBA8 buffers (what a canvas stores) with the canvas compositing formulas.
//!
//! Sampling follows Chrome's canvas: bilinear, texel centres at +0.5, patterns repeat, `drawImage` clamps to its
//! source and draws nothing outside its destination rectangle.

use std::sync::OnceLock;

use rayon::prelude::*;

use crate::noise::hash3;

/// A square periodic noise tile (`NoiseTile`), values stored as f32 like the web's `Float32Array`.
pub struct NoiseTile {
    pub size: usize,
    pub data: Vec<f32>,
}

/// `periodicFbm`: value noise octaves on lattices of `cells` texels, wrapping every `size`.
fn periodic_fbm(size: usize, cells: &[usize], seed: i32) -> NoiseTile {
    let mut data = vec![0f32; size * size];
    let mut norm = 0.0f64;
    let mut amp = 1.0f64;
    for (o, &cell) in cells.iter().enumerate() {
        let n = (size / cell) as i32;
        let s = seed + o as i32 * 17;
        for y in 0..size {
            let fy = y as f64 / cell as f64;
            let yi = fy.floor() as i32;
            let yf = fy - yi as f64;
            let v = yf * yf * (3.0 - 2.0 * yf);
            for x in 0..size {
                let fx = x as f64 / cell as f64;
                let xi = fx.floor() as i32;
                let xf = fx - xi as f64;
                let u = xf * xf * (3.0 - 2.0 * xf);
                let a = hash3(xi % n, yi % n, s);
                let b = hash3((xi + 1) % n, yi % n, s);
                let c = hash3(xi % n, (yi + 1) % n, s);
                let d = hash3((xi + 1) % n, (yi + 1) % n, s);
                let k = y * size + x;
                data[k] = (data[k] as f64
                    + amp * (a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v))
                    as f32;
            }
        }
        norm += amp;
        amp *= 0.5;
    }
    for v in &mut data {
        *v = (*v as f64 / norm) as f32;
    }
    NoiseTile { size, data }
}

/// `sampleTile`: bilinear sample of a periodic tile at texel coordinates.
#[inline]
pub fn sample_tile(t: &NoiseTile, x: f64, y: f64) -> f64 {
    let s = t.size as i64;
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let x0 = (xi as i64).rem_euclid(s) as usize;
    let y0 = (yi as i64).rem_euclid(s) as usize;
    let x1 = if x0 + 1 == t.size { 0 } else { x0 + 1 };
    let y1 = if y0 + 1 == t.size { 0 } else { y0 + 1 };
    let d = &t.data;
    let sz = t.size;
    let a = d[y0 * sz + x0] as f64;
    let b = d[y0 * sz + x1] as f64;
    let c = d[y1 * sz + x0] as f64;
    let e = d[y1 * sz + x1] as f64;
    a + (b - a) * fx + (c - a) * fy + (a - b - c + e) * fx * fy
}

/// The coastline displacement noise (`displacementTiles`): two channels, 256 texels, lattices 16/8/4.
pub fn displacement_tiles() -> &'static (NoiseTile, NoiseTile) {
    static TILES: OnceLock<(NoiseTile, NoiseTile)> = OnceLock::new();
    TILES.get_or_init(|| {
        (
            periodic_fbm(256, &[16, 8, 4], 11),
            periodic_fbm(256, &[16, 8, 4], 29),
        )
    })
}

/// How far from 0.5 the displacement tiles ever get (`displacementReach`).
pub fn displacement_reach() -> f64 {
    static REACH: OnceLock<f64> = OnceLock::new();
    *REACH.get_or_init(|| {
        let (dx, dy) = displacement_tiles();
        dx.data
            .iter()
            .chain(dy.data.iter())
            .fold(0.0f64, |m, &v| m.max((v as f64 - 0.5).abs()))
    })
}

/// A premultiplied RGBA8 image (what a canvas holds).
#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        Image {
            w,
            h,
            data: vec![0; w * h * 4],
        }
    }
    /// From straight-alpha RGBA bytes, premultiplied as a canvas does on upload.
    pub fn from_straight(w: usize, h: usize, rgba: &[u8]) -> Image {
        let mut data = rgba.to_vec();
        for p in data.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            if a < 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
            }
        }
        Image { w, h, data }
    }
}

/// `mottleCanvas`: low-frequency grey mottle, 256 texels, periodic, opaque.
pub fn mottle() -> &'static Image {
    static M: OnceLock<Image> = OnceLock::new();
    M.get_or_init(|| {
        let mut t = periodic_fbm(256, &[64, 32, 16, 8], 9);
        let (lo, hi) = t
            .data
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &v| {
                (lo.min(v), hi.max(v))
            });
        let k = 1.0 / (hi as f64 - lo as f64).max(1e-6);
        for v in &mut t.data {
            *v = ((*v as f64 - lo as f64) * k) as f32;
        }
        let mut img = Image::new(256, 256);
        for (i, &v) in t.data.iter().enumerate() {
            let g = crate::noise::js_round(v as f64 * 255.0) as u8;
            img.data[4 * i..4 * i + 4].copy_from_slice(&[g, g, g, 255]);
        }
        img
    })
}

/// `grainCanvas`: fine black grain with alpha, 256 px periodic, in device pixels.
pub fn grain() -> &'static Image {
    static G: OnceLock<Image> = OnceLock::new();
    G.get_or_init(|| {
        let n = 256usize;
        let raw: Vec<f32> = (0..n * n)
            .map(|k| hash3((k % n) as i32, (k / n) as i32, 4) as f32)
            .collect();
        let mut img = Image::new(n, n);
        for y in 0..n {
            for x in 0..n {
                let r = |x: usize, y: usize| raw[y * n + x] as f64;
                let v = 0.4 * r(x, y)
                    + 0.15
                        * (r((x + 1) % n, y)
                            + r(x, (y + 1) % n)
                            + r((x + n - 1) % n, y)
                            + r(x, (y + n - 1) % n));
                let a = ((v - 0.38) * 2.2).clamp(0.0, 1.0);
                img.data[4 * (y * n + x) + 3] = crate::noise::js_round(a * 255.0) as u8;
            }
        }
        img
    })
}

const PROBIT_N: usize = 4096;

fn acklam(p: f64) -> f64 {
    const A: [f64; 6] = [
        -39.69683028665376,
        220.9460984245205,
        -275.9285104469687,
        138.357751867269,
        -30.66479806614716,
        2.506628277459239,
    ];
    const B: [f64; 5] = [
        -54.47609879822406,
        161.5858368580409,
        -155.6989798598866,
        66.80131188771972,
        -13.28068155288572,
    ];
    const C: [f64; 6] = [
        -0.007784894002430293,
        -0.3223964580411365,
        -2.400758277161838,
        -2.549732539343734,
        4.374664141464968,
        2.938163982698783,
    ];
    const D: [f64; 4] = [
        0.007784695709041462,
        0.3224671290700398,
        2.445134137142996,
        3.754408661907416,
    ];
    let lo = 0.02425;
    let tail = |q: f64| {
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    if p < lo {
        return tail((-2.0 * p.ln()).sqrt());
    }
    if p > 1.0 - lo {
        return -tail((-2.0 * (1.0 - p).ln()).sqrt());
    }
    let q = p - 0.5;
    let r = q * q;
    (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
        / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
}

fn probit_lut() -> &'static [f32] {
    static LUT: OnceLock<Vec<f32>> = OnceLock::new();
    LUT.get_or_init(|| {
        (0..=PROBIT_N)
            .map(|i| acklam((i as f64 / PROBIT_N as f64).clamp(1e-5, 1.0 - 1e-5)) as f32)
            .collect()
    })
}

/// `probit`: the inverse normal CDF by the web's lookup table.
#[inline]
pub fn probit(p: f64) -> f64 {
    let lut = probit_lut();
    let f = p.clamp(0.0, 1.0) * PROBIT_N as f64;
    let i = f as usize;
    if i >= PROBIT_N {
        return lut[PROBIT_N] as f64;
    }
    let t = f - i as f64;
    lut[i] as f64 + (lut[i + 1] as f64 - lut[i] as f64) * t
}

/// `blurField`: separable gaussian blur of a scalar field in place, edges clamped, with the web's f32 kernel.
pub fn blur_field(f: &mut [f32], w: usize, h: usize, sigma: f64) {
    let r = (sigma * 3.0).ceil().max(1.0) as i64;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp() as f32)
        .collect();
    let sum: f64 = k.iter().map(|&v| v as f64).sum();
    for v in &mut k {
        *v = (*v as f64 / sum) as f32;
    }
    let blur_axis = |buf: &mut [f32], len: usize| {
        let len_i = len as i64;
        buf.par_chunks_mut(len).for_each_init(
            || vec![0.0f32; len],
            |tmp, row| {
                for (x, dst) in tmp.iter_mut().enumerate() {
                    let xi = x as i64;
                    let mut acc = 0.0f64;
                    for i in -r..=r {
                        let xx = (xi + i).clamp(0, len_i - 1) as usize;
                        acc += row[xx] as f64 * k[(i + r) as usize] as f64;
                    }
                    *dst = acc as f32;
                }
                row.copy_from_slice(tmp);
            },
        );
    };
    blur_axis(f, w);
    let mut t = transpose(f, w, h);
    blur_axis(&mut t, h);
    transpose_into(&t, f, h, w);
}

/// One blur pass over a line of `n` samples (stride `st` in `src`), into `dst` (contiguous). Outside is zero.
enum Pass {
    /// A box covering `[x - lo, x + hi]`.
    Box { lo: usize, hi: usize },
    /// A gaussian kernel of radius `r`.
    Kernel { r: usize, k: Vec<f32> },
}

/// Canvas `filter: blur(sigma)` as Skia rasterizes it: three box passes per axis for sigma >= 2 (the SVG
/// formula), a true gaussian below; transparent outside the image.
fn passes(sigma: f64) -> Vec<Pass> {
    if sigma < 2.0 {
        let r = (sigma * 3.0).ceil() as usize;
        let mut k: Vec<f32> = (0..=2 * r)
            .map(|i| {
                let d = i as f64 - r as f64;
                (-(d * d) / (2.0 * sigma * sigma)).exp() as f32
            })
            .collect();
        let s: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= s);
        return vec![Pass::Kernel { r, k }];
    }
    let d = (sigma * 3.0 * (2.0 * std::f64::consts::PI).sqrt() / 4.0 + 0.5).floor() as usize;
    if d % 2 == 1 {
        let r = d / 2;
        (0..3).map(|_| Pass::Box { lo: r, hi: r }).collect()
    } else {
        vec![
            Pass::Box {
                lo: d / 2,
                hi: d / 2 - 1,
            },
            Pass::Box {
                lo: d / 2 - 1,
                hi: d / 2,
            },
            Pass::Box {
                lo: d / 2,
                hi: d / 2,
            },
        ]
    }
}

fn run_line(src: &[f32], dst: &mut [f32], p: &Pass) {
    let n = src.len() as isize;
    match p {
        Pass::Box { lo, hi } => {
            let (lo, hi) = (*lo as isize, *hi as isize);
            let inv = 1.0 / (lo + hi + 1) as f32;
            let mut acc = 0.0f32;
            for i in 0..=hi.min(n - 1) {
                acc += src[i as usize];
            }
            for x in 0..n {
                dst[x as usize] = acc * inv;
                let add = x + hi + 1;
                let sub = x - lo;
                if add < n {
                    acc += src[add as usize];
                }
                if sub >= 0 {
                    acc -= src[sub as usize];
                }
            }
        }
        Pass::Kernel { r, k } => {
            // Tap by tap over the whole line, so the inner loop is a plain multiply-add over contiguous floats.
            let r = *r as isize;
            dst.fill(0.0);
            for (t, &kt) in k.iter().enumerate() {
                let off = t as isize - r;
                let (a, b) = ((-off).max(0), (n - off).min(n));
                if a >= b {
                    continue;
                }
                let (a, b) = (a as usize, b as usize);
                let s0 = (a as isize + off) as usize;
                for (d, &v) in dst[a..b].iter_mut().zip(&src[s0..s0 + (b - a)]) {
                    *d += kt * v;
                }
            }
        }
    }
}

/// Every row of a `w`-wide plane through the passes, in place.
fn blur_rows(plane: &mut [f32], w: usize, ps: &[Pass]) {
    plane.par_chunks_mut(w).for_each_init(
        || (vec![0f32; w], vec![0f32; w]),
        |(a, b), row| {
            a.copy_from_slice(row);
            for p in ps {
                run_line(a, b, p);
                std::mem::swap(a, b);
            }
            row.copy_from_slice(a);
        },
    );
}

/// A `w` by `h` plane transposed (cache-blocked) into `out`.
fn transpose_into(src: &[f32], out: &mut [f32], w: usize, h: usize) {
    const T: usize = 32;
    for by in (0..h).step_by(T) {
        let y_end = (by + T).min(h);
        for bx in (0..w).step_by(T) {
            let x_end = (bx + T).min(w);
            for y in by..y_end {
                let srow = &src[y * w..];
                for x in bx..x_end {
                    out[x * h + y] = srow[x];
                }
            }
        }
    }
}

/// A `w` by `h` plane transposed (cache-blocked).
fn transpose(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    transpose_into(src, &mut out, w, h);
    out
}

/// Blur planar f32 images (`w * h` each) in place: rows, then columns as the rows of the transpose,
/// reusing one scratch transpose buffer across all channels.
fn blur_planes(planes: &mut [Vec<f32>], w: usize, h: usize, sigma: f64) {
    let ps = passes(sigma);
    let mut t = vec![0f32; w * h];
    for plane in planes.iter_mut() {
        blur_rows(plane, w, &ps);
        transpose_into(plane, &mut t, w, h);
        blur_rows(&mut t, h, &ps);
        transpose_into(&t, plane, h, w);
    }
}

/// Blur `c`-channel u8 pixels (premultiplied RGBA, or a lone alpha) in place, as `blurCanvas` does on Chrome.
pub fn blur_u8(data: &mut [u8], w: usize, h: usize, c: usize, sigma: f64) {
    if sigma <= 0.3 {
        return;
    }
    let n = w * h;
    let mut planes: Vec<Vec<f32>> = match c {
        1 => vec![data.iter().map(|&v| v as f32).collect()],
        4 => {
            let mut p0 = vec![0.0f32; n];
            let mut p1 = vec![0.0f32; n];
            let mut p2 = vec![0.0f32; n];
            let mut p3 = vec![0.0f32; n];
            for (i, px) in data.as_chunks::<4>().0.iter().enumerate() {
                p0[i] = px[0] as f32;
                p1[i] = px[1] as f32;
                p2[i] = px[2] as f32;
                p3[i] = px[3] as f32;
            }
            vec![p0, p1, p2, p3]
        }
        _ => (0..c)
            .map(|ch| data.iter().skip(ch).step_by(c).map(|&v| v as f32).collect())
            .collect(),
    };
    blur_planes(&mut planes, w, h, sigma);
    match c {
        1 => {
            for (dst, &v) in data.iter_mut().zip(&planes[0]) {
                *dst = (v + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
        4 => {
            let [p0, p1, p2, p3] = planes.as_slice() else {
                unreachable!()
            };
            for (i, px) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                px[0] = (p0[i] + 0.5).clamp(0.0, 255.0) as u8;
                px[1] = (p1[i] + 0.5).clamp(0.0, 255.0) as u8;
                px[2] = (p2[i] + 0.5).clamp(0.0, 255.0) as u8;
                px[3] = (p3[i] + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
        _ => {
            for (ch, plane) in planes.iter().enumerate() {
                for (i, &v) in plane.iter().enumerate() {
                    data[i * c + ch] = (v + 0.5).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Per output pixel along one axis: the two texels to blend and the weight of the second; `ok` false where the
/// pixel lies outside a clamped (non-repeating) source.
#[derive(Clone, Default)]
pub struct Axis {
    pub i0: Vec<u32>,
    pub i1: Vec<u32>,
    pub f: Vec<f32>,
    pub ok: Vec<bool>,
}

impl Axis {
    /// Output pixel `p` samples texel coordinate `start + (p + 0.5) * step` (texel centres at +0.5), repeating.
    pub fn repeat(n: usize, size: usize, start: f64, step: f64) -> Axis {
        let mut a = Axis::with_capacity(n);
        for p in 0..n {
            let u = start + (p as f64 + 0.5) * step - 0.5;
            let fl = u.floor();
            let i0 = (fl as i64).rem_euclid(size as i64) as usize;
            let i1 = if i0 + 1 == size { 0 } else { i0 + 1 };
            a.push(i0, i1, (u - fl) as f32, true);
        }
        a
    }

    /// The same for an image drawn once (`drawImage`): edges clamp, nothing drawn outside it.
    pub fn clamp(n: usize, size: usize, start: f64, step: f64) -> Axis {
        let mut a = Axis::with_capacity(n);
        for p in 0..n {
            let c = start + (p as f64 + 0.5) * step;
            let ok = c >= 0.0 && c <= size as f64;
            let u = (c - 0.5).clamp(0.0, size as f64 - 1.0);
            let fl = u.floor();
            let i0 = fl as usize;
            let i1 = (i0 + 1).min(size - 1);
            a.push(i0, i1, (u - fl) as f32, ok);
        }
        a
    }

    fn with_capacity(n: usize) -> Axis {
        Axis {
            i0: Vec::with_capacity(n),
            i1: Vec::with_capacity(n),
            f: Vec::with_capacity(n),
            ok: Vec::with_capacity(n),
        }
    }

    fn push(&mut self, i0: usize, i1: usize, f: f32, ok: bool) {
        self.i0.push(i0 as u32);
        self.i1.push(i1 as u32);
        self.f.push(f);
        self.ok.push(ok);
    }

    /// The span of output pixels that land inside the source.
    pub fn span(&self) -> Option<(usize, usize)> {
        let a = self.ok.iter().position(|&o| o)?;
        let b = self.ok.iter().rposition(|&o| o)?;
        Some((a, b + 1))
    }
}

#[inline(always)]
fn texel(data: &[u8], k: usize) -> [f32; 4] {
    let p: &[u8; 4] = data[4 * k..4 * k + 4].try_into().expect("texel");
    [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
}

/// Bilinear sample of a premultiplied RGBA8 image, 0..1 per channel.
#[inline(always)]
pub fn bilerp4(data: &[u8], w: usize, x: &Axis, px: usize, y: &Axis, py: usize) -> [f32; 4] {
    let (x0, x1, fx) = (x.i0[px] as usize, x.i1[px] as usize, x.f[px]);
    let (y0, y1, fy) = (y.i0[py] as usize, y.i1[py] as usize, y.f[py]);
    let (r0, r1) = (y0 * w, y1 * w);
    let (a, b, c, d) = (
        texel(data, r0 + x0),
        texel(data, r0 + x1),
        texel(data, r1 + x0),
        texel(data, r1 + x1),
    );
    let s = 1.0 / 255.0;
    let (w00, w10, w01, w11) = (
        (1.0 - fx) * (1.0 - fy) * s,
        fx * (1.0 - fy) * s,
        (1.0 - fx) * fy * s,
        fx * fy * s,
    );
    std::array::from_fn(|i| a[i] * w00 + b[i] * w10 + c[i] * w01 + d[i] * w11)
}

/// Bilinear sample of a one-channel u8 image, 0..1.
#[inline(always)]
pub fn bilerp1(data: &[u8], w: usize, x: &Axis, px: usize, y: &Axis, py: usize) -> f32 {
    let (x0, x1, fx) = (x.i0[px] as usize, x.i1[px] as usize, x.f[px]);
    let (y0, y1, fy) = (y.i0[py] as usize, y.i1[py] as usize, y.f[py]);
    let a = data[y0 * w + x0] as f32;
    let b = data[y0 * w + x1] as f32;
    let c = data[y1 * w + x0] as f32;
    let d = data[y1 * w + x1] as f32;
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    (top + (bot - top) * fy) * (1.0 / 255.0)
}

/// Premultiplied 0..1 pixel ops (the canvas compositing equations).
pub type Px = [f32; 4];

#[inline(always)]
pub fn load(d: &[u8], i: usize) -> Px {
    let s = 1.0 / 255.0;
    [
        d[4 * i] as f32 * s,
        d[4 * i + 1] as f32 * s,
        d[4 * i + 2] as f32 * s,
        d[4 * i + 3] as f32 * s,
    ]
}

#[inline(always)]
pub fn store(d: &mut [u8], i: usize, p: Px) {
    for c in 0..4 {
        d[4 * i + c] = (p[c] * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
}

#[inline(always)]
pub fn scale(p: Px, a: f32) -> Px {
    [p[0] * a, p[1] * a, p[2] * a, p[3] * a]
}

/// `source-over`.
#[inline(always)]
pub fn over(dst: Px, src: Px) -> Px {
    let k = 1.0 - src[3];
    [
        src[0] + dst[0] * k,
        src[1] + dst[1] * k,
        src[2] + dst[2] * k,
        src[3] + dst[3] * k,
    ]
}

/// `multiply`.
#[inline(always)]
pub fn multiply(dst: Px, src: Px) -> Px {
    let (ia, ib) = (1.0 - src[3], 1.0 - dst[3]);
    let c = |i: usize| src[i] * ib + dst[i] * ia + src[i] * dst[i];
    [c(0), c(1), c(2), src[3] + dst[3] - src[3] * dst[3]]
}

/// `soft-light` (W3C compositing).
#[inline(always)]
pub fn soft_light(dst: Px, src: Px) -> Px {
    let (sa, da) = (src[3], dst[3]);
    if sa <= 0.0 {
        return dst;
    }
    let inv_sa = 1.0 / sa;
    let inv_da = if da > 0.0 { 1.0 / da } else { 0.0 };
    let mut out = [0f32; 4];
    for i in 0..3 {
        let cs = src[i] * inv_sa;
        let cb = dst[i] * inv_da;
        let b = if cs <= 0.5 {
            cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
        } else {
            let d = if cb <= 0.25 {
                ((16.0 * cb - 12.0) * cb + 4.0) * cb
            } else {
                cb.sqrt()
            };
            cb + (2.0 * cs - 1.0) * (d - cb)
        };
        out[i] = src[i] * (1.0 - da) + dst[i] * (1.0 - sa) + sa * da * b;
    }
    out[3] = sa + da - sa * da;
    out
}
