//! Sprites drawn into a chunk the way a canvas `drawImage` with `imageSmoothingQuality = 'high'` draws them: a
//! premultiplied mip chain, its nearest level sampled bilinearly when shrinking (Skia's mipmaps as Chromium uses
//! them), bilinear when growing, with antialiased edges where the box falls between pixels. Plus the two analytic
//! shapes the sprite layers draw with them: the soft ellipse under a tree or a piece, and a round-capped segment (a
//! river's stroke).

use super::raster::{Image, Px, load, over, scale, store};

/// A premultiplied image and its halvings (2x2 box), level 0 first.
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    levels: Vec<Image>,
}

impl Sprite {
    /// From straight-alpha RGBA bytes.
    pub fn from_straight(w: usize, h: usize, rgba: &[u8]) -> Sprite {
        Sprite::from_image(Image::from_straight(w, h, rgba))
    }

    /// From a premultiplied image.
    pub fn from_image(img: Image) -> Sprite {
        let (w, h) = (img.w, img.h);
        let mut levels = vec![img];
        loop {
            let prev = levels.last().expect("level 0");
            if prev.w < 2 || prev.h < 2 {
                break;
            }
            let (nw, nh) = (prev.w / 2, prev.h / 2);
            let mut next = Image::new(nw, nh);
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| {
                            prev.data[((2 * y + dy) * prev.w + 2 * x + dx) * 4 + c] as u32
                        };
                        next.data[(y * nw + x) * 4 + c] =
                            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
            levels.push(next);
        }
        Sprite { w, h, levels }
    }

    /// The full-size image.
    pub fn base(&self) -> &Image {
        &self.levels[0]
    }

    /// Pixel-to-texel steps of level `l` along one axis into `out`: for each device pixel from `p0` (`out.len()` of
    /// them), the two texels to blend and the weight of the second. `start` and `step` are in base texels; texels
    /// clamp to `lo..hi` (base).
    #[allow(clippy::too_many_arguments)]
    fn fill_axis(
        &self,
        l: usize,
        horizontal: bool,
        start: f64,
        step: f64,
        lo: f64,
        hi: f64,
        out: &mut [(u32, u32, f32)],
    ) {
        let img = &self.levels[l];
        let (len, base) = if horizontal {
            (img.w, self.w)
        } else {
            (img.h, self.h)
        };
        let k = len as f64 / base as f64;
        let (min, max) = (
            ((lo * k).floor() as isize).max(0),
            (((hi * k).ceil() as isize) - 1)
                .min(len as isize - 1)
                .max(0),
        );
        for (i, dst) in out.iter_mut().enumerate() {
            let t = (start + (i as f64 + 0.5) * step).clamp(lo, hi) * k - 0.5;
            let f = t.floor();
            let a = (f as isize).clamp(min, max) as u32;
            let b = (f as isize + 1).clamp(min, max) as u32;
            *dst = (a, b, (t - f) as f32);
        }
    }
}

/// A band of a canvas: premultiplied RGBA bytes, `w` px wide, rows `y0..y0 + h` of the whole (drawing is clipped to
/// them, so bands of one canvas can be drawn on different threads).
pub struct Canvas<'a> {
    pub data: &'a mut [u8],
    pub w: usize,
    pub y0: usize,
    pub h: usize,
}

/// Bilinear blend of four texels of `img`, 0..1 premultiplied.
#[inline(always)]
fn bilerp(img: &Image, (xa, xb, tx): (u32, u32, f32), (ya, yb, ty): (u32, u32, f32)) -> Px {
    let d = &img.data;
    let (ra, rb) = (ya as usize * img.w, yb as usize * img.w);
    let (i00, i01, i10, i11) = (
        4 * (ra + xa as usize),
        4 * (ra + xb as usize),
        4 * (rb + xa as usize),
        4 * (rb + xb as usize),
    );
    if (d[i00 + 3] | d[i01 + 3] | d[i10 + 3] | d[i11 + 3]) == 0 {
        return [0.0; 4];
    }
    let mut out = [0f32; 4];
    for c in 0..4 {
        let top = d[i00 + c] as f32 + (d[i01 + c] as f32 - d[i00 + c] as f32) * tx;
        let bot = d[i10 + c] as f32 + (d[i11 + c] as f32 - d[i10 + c] as f32) * tx;
        out[c] = (top + (bot - top) * ty) * (1.0 / 255.0);
    }
    out
}

/// How much of the unit pixel [p, p + 1) the span [a, b) covers.
#[inline(always)]
fn span_cover(p: f64, a: f64, b: f64) -> f32 {
    ((p + 1.0).min(b) - p.max(a)).clamp(0.0, 1.0) as f32
}

impl Canvas<'_> {
    /// The rows of this band that the span [a, b) touches.
    fn rows(&self, a: f64, b: f64) -> (usize, usize) {
        let end = self.y0 + self.h;
        (
            (a.floor().max(0.0) as usize).clamp(self.y0, end),
            (b.ceil().max(0.0) as usize).clamp(self.y0, end),
        )
    }

    /// `drawImage(sp, sx, sy0, sp.w, sy1 - sy0, x, y, w, h)` at `alpha`: rows `sy0..sy1` of the sprite (base texels)
    /// into the device box (x, y, w, h); `flip` mirrors it left to right.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        sp: &Sprite,
        rows: (f64, f64),
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        alpha: f32,
        flip: bool,
    ) {
        if w <= 0.0 || h <= 0.0 || alpha <= 0.0 {
            return;
        }
        let (r0, r1) = rows;
        let xa = (x.floor().max(0.0) as usize).min(self.w);
        let xb = ((x + w).ceil().max(0.0) as usize).min(self.w);
        let (ya, yb) = self.rows(y, y + h);
        if xa >= xb || ya >= yb {
            return;
        }
        // Texels per device pixel, and the mip levels to blend between.
        let (su, sv) = (sp.w as f64 / w, (r1 - r0) / h);
        let per = su.max(sv);
        // Skia's mipmapped downscale as Chromium asks for it: the nearest level at or above the size (floor of the
        // level of detail), sampled bilinearly; a canvas probe matches this far better than a trilinear blend.
        let lod = if per > 1.0 { per.log2() } else { 0.0 };
        let l0 = (lod.floor() as usize).min(sp.levels.len() - 1);
        let (nx, ny) = (xb - xa, yb - ya);
        let (ustart, ustep) = if flip {
            (sp.w as f64 - (xa as f64 - x) * su, -su)
        } else {
            ((xa as f64 - x) * su, su)
        };
        let vstart = r0 + (ya as f64 - y) * sv;
        let fw = sp.w as f64;
        const STACK: usize = 128;
        let mut ax_stack = [(0u32, 0u32, 0.0f32); STACK];
        let mut ax_heap;
        let ax0: &mut [(u32, u32, f32)] = if nx <= STACK {
            &mut ax_stack[..nx]
        } else {
            ax_heap = vec![(0u32, 0u32, 0.0f32); nx];
            &mut ax_heap
        };
        sp.fill_axis(l0, true, ustart, ustep, 0.0, fw, ax0);

        let mut ay_stack = [(0u32, 0u32, 0.0f32); STACK];
        let mut ay_heap;
        let ay0: &mut [(u32, u32, f32)] = if ny <= STACK {
            &mut ay_stack[..ny]
        } else {
            ay_heap = vec![(0u32, 0u32, 0.0f32); ny];
            &mut ay_heap
        };
        sp.fill_axis(l0, false, vstart, sv, r0, r1, ay0);

        let mut cx_stack = [0.0f32; STACK];
        let mut cx_heap;
        let cx: &mut [f32] = if nx <= STACK {
            &mut cx_stack[..nx]
        } else {
            cx_heap = vec![0.0f32; nx];
            &mut cx_heap
        };
        for (i, dst) in cx.iter_mut().enumerate() {
            *dst = span_cover((xa + i) as f64, x, x + w) * alpha;
        }
        let img0 = &sp.levels[l0];
        let width = self.w;
        let lines = &mut self.data[(ya - self.y0) * width * 4..(yb - self.y0) * width * 4];
        for (j, line) in lines.chunks_mut(width * 4).enumerate() {
            let py = ya + j;
            let cy = span_cover(py as f64, y, y + h);
            if cy <= 0.0 {
                continue;
            }
            let ay = ay0[j];
            for i in 0..nx {
                let cov = cx[i] * cy;
                if cov <= 0.0 {
                    continue;
                }
                let s = bilerp(img0, ax0[i], ay);
                if s[3] <= 0.0 {
                    continue;
                }
                let k = xa + i;
                let d = load(line, k);
                store(line, k, over(d, scale(s, cov)));
            }
        }
    }

    /// Fill an axis-aligned ellipse (device px) with a premultiplied colour.
    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, col: Px) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let xa = ((cx - rx - 1.0).floor().max(0.0) as usize).min(self.w);
        let xb = ((cx + rx + 1.0).ceil().max(0.0) as usize).min(self.w);
        let (ya, yb) = self.rows(cy - ry - 1.0, cy + ry + 1.0);
        if xa >= xb || ya >= yb {
            return;
        }
        let (irx2, iry2) = (1.0 / (rx * rx), 1.0 / (ry * ry));
        for py in ya..yb {
            let dy = py as f64 + 0.5 - cy;
            for px in xa..xb {
                let dx = px as f64 + 0.5 - cx;
                let f = dx * dx * irx2 + dy * dy * iry2 - 1.0;
                let g = 2.0 * ((dx * irx2).powi(2) + (dy * iry2).powi(2)).sqrt();
                let d = if g > 1e-9 { f / g } else { -1.0 };
                // A thin ellipse never covers more of a pixel than its own height (or width).
                let cov = ((0.5 - d).clamp(0.0, 1.0) * (2.0 * rx.min(ry)).min(1.0)) as f32;
                if cov <= 0.0 {
                    continue;
                }
                let k = (py - self.y0) * self.w + px;
                let dst = load(self.data, k);
                store(self.data, k, over(dst, scale(col, cov)));
            }
        }
    }

    /// Stroke the segment a-b with round caps, `r` px either side, in a premultiplied colour.
    pub fn capsule(&mut self, a: (f64, f64), b: (f64, f64), r: f64, col: Px) {
        let xa = ((a.0.min(b.0) - r - 1.0).floor().max(0.0) as usize).min(self.w);
        let xb = ((a.0.max(b.0) + r + 1.0).ceil().max(0.0) as usize).min(self.w);
        let (ya, yb) = self.rows(a.1.min(b.1) - r - 1.0, a.1.max(b.1) + r + 1.0);
        if xa >= xb || ya >= yb {
            return;
        }
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let l2 = ex * ex + ey * ey;
        for py in ya..yb {
            let y = py as f64 + 0.5;
            for px in xa..xb {
                let x = px as f64 + 0.5;
                let t = if l2 > 0.0 {
                    (((x - a.0) * ex + (y - a.1) * ey) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (qx, qy) = (a.0 + ex * t - x, a.1 + ey * t - y);
                let d = (qx * qx + qy * qy).sqrt();
                // The share of the pixel's width inside the band |d| < r.
                let cov = ((d + 0.5).min(r) - (d - 0.5).max(-r)).clamp(0.0, 1.0) as f32;
                if cov <= 0.0 {
                    continue;
                }
                let k = (py - self.y0) * self.w + px;
                let dst = load(self.data, k);
                store(self.data, k, over(dst, scale(col, cov)));
            }
        }
    }
}

/// A straight-alpha colour as a premultiplied pixel, times `alpha`.
pub fn premul(rgb: [u8; 3], a: f32) -> Px {
    let s = a / 255.0;
    [rgb[0] as f32 * s, rgb[1] as f32 * s, rgb[2] as f32 * s, a]
}
