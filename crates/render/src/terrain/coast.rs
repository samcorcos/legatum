//! The coastline (`coastPixels` in `app/src/map/terrain.ts`): from the blurred land field, displaced by noise, a soft
//! land mask and the shoreline art (coast ink, seafoam shallows and two engraved swell lines offshore), pixel by pixel.
//! Blocks of pixels whose field values all lie on one side of the coast are settled without visiting their pixels.

use super::style::{COAST, COAST_WIDTH, K, WAVE_ALPHA, WAVE_LINE};
use super::{CHUNK, Field};
use rayon::prelude::*;

use crate::terrain::raster::{displacement_reach, displacement_tiles, probit, sample_tile};

/// The field value past which the coast formula is settled (`coastBound`).
pub fn coast_bound(ds: impl Fn(f64) -> f64, target: f64, above: bool) -> f64 {
    if if above {
        ds(1.0) < target
    } else {
        ds(0.0) > target
    } {
        return if above { 2.0 } else { -1.0 };
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        let hit = if above {
            ds(mid) >= target
        } else {
            ds(mid) > target
        };
        if hit {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    if above { hi } else { lo }
}

/// `Uint8ClampedArray` store.
#[inline]
fn u8c(v: f64) -> u8 {
    v.clamp(0.0, 255.0).round_ties_even() as u8
}

/// Paints one chunk's coast: `mask` (alpha, 0 sea .. 255 land) and `lines` (premultiplied RGBA), both CHUNK square,
/// for the chunk whose top-left is world `(x0, y0)` at `s` device px per world px.
pub fn coast_pixels(field: &Field, x0: f64, y0: f64, s: f64, mask: &mut [u8], lines: &mut [u8]) {
    mask.fill(0);
    lines.fill(0);
    let (dx, dy) = displacement_tiles();
    let f = &field.f;
    let (fw, fh, fx0, fy0) = (field.fw, field.fh, field.fx0, field.fy0);
    let g = super::G;
    let es = &field.edge_sum;
    let w1 = fw + 1;
    let inv = 1.0 / s;
    let sig = 6.5 * K;
    let p0 = probit(0.506);
    let dsc = 11.0 * K;
    let coast_w = (COAST_WIDTH * K * s).max(0.9);
    let foam_w = 4.6 * K * s;
    let r1a = 5.0 * K * s;
    let r1b = (5.8 * K * s).max(r1a + 0.6);
    let r2a = 10.0 * K * s;
    let r2b = (10.7 * K * s).max(r2a + 0.5);
    let [cr, cg, cb] = COAST.bytes().map(|v| v as f64);
    let [wr, wg, wb] = WAVE_LINE.bytes().map(|v| v as f64);
    let (fr, fg, fb) = (234.0, 243.0, 239.0);
    let wa = WAVE_ALPHA;
    let field_at = |x: f64, y: f64| -> f64 {
        let gx = (x - fx0) / g;
        let gy = (y - fy0) / g;
        let mut xi = gx.floor() as i64;
        let mut yi = gy.floor() as i64;
        let mut tx = gx - xi as f64;
        let mut ty = gy - yi as f64;
        if xi < 0 {
            xi = 0;
            tx = 0.0;
        } else if xi >= fw as i64 - 1 {
            xi = fw as i64 - 2;
            tx = 1.0;
        }
        if yi < 0 {
            yi = 0;
            ty = 0.0;
        } else if yi >= fh as i64 - 1 {
            yi = fh as i64 - 2;
            ty = 1.0;
        }
        let o = yi as usize * fw + xi as usize;
        let (a, b, c, d) = (
            f[o] as f64,
            f[o + 1] as f64,
            f[o + fw] as f64,
            f[o + fw + 1] as f64,
        );
        a + (b - a) * tx + (c - a) * ty + (a - b - c + d) * tx * ty
    };
    const B: usize = 16;
    const Q: usize = 4;
    let ds_of = |a: f64| sig * (probit(a) - p0) * s;
    let reach = coast_w.max(r1b).max(r2b).max(foam_w);
    let a_hi = coast_bound(ds_of, 0.5 + 1e-3, true);
    let a_lo = coast_bound(ds_of, -0.5 - reach - 1e-3, false);
    let half = dsc * displacement_reach();
    // Each 16-row band is painted on its own: `mask` and `lines` hold that band's rows, from row `base`.
    let fill_mask = |mask: &mut [u8], px: usize, py: usize, size: usize, base: usize| {
        for y in py - base..py - base + size {
            mask[y * CHUNK + px..y * CHUNK + px + size].fill(255);
        }
    };
    // Settles a square when every field value its pixels can read lies on one side: all land or all open sea.
    let settled = |mask: &mut [u8], px: usize, py: usize, size: usize, base: usize| -> bool {
        let cl = |v: f64, n: usize| (v.max(0.0) as usize).min(n - 1);
        let c0 = cl(((x0 + px as f64 * inv - half - fx0) / g).floor(), fw);
        let c1 = cl(
            ((x0 + (px + size) as f64 * inv + half - fx0) / g).floor() + 1.0,
            fw,
        );
        let r0 = cl(((y0 + py as f64 * inv - half - fy0) / g).floor(), fh);
        let r1 = cl(
            ((y0 + (py + size) as f64 * inv + half - fy0) / g).floor() + 1.0,
            fh,
        );
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for r in r0..=r1 {
            for &v in &f[r * fw + c0..=r * fw + c1] {
                let v = v as f64;
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        if hi <= a_lo {
            return true;
        }
        if lo < a_hi {
            return false;
        }
        fill_mask(mask, px, py, size, base);
        true
    };
    let bands = mask
        .par_chunks_mut(B * CHUNK)
        .zip(lines.par_chunks_mut(B * CHUNK * 4));
    bands.enumerate().for_each(|(band, (mask, lines))| {
        let by = band * B;
        for bx in (0..CHUNK).step_by(B) {
            let wxa = x0 + bx as f64 * inv;
            let wya = y0 + by as f64 * inv;
            let wxb = x0 + (bx + B) as f64 * inv;
            let wyb = y0 + (by + B) as f64 * inv;
            let ga = (((wxa - fx0) / g).floor() - 4.0).max(0.0) as i64;
            let gb = ((((wxb - fx0) / g).ceil() + 4.0) as i64).min(fw as i64);
            let ha = (((wya - fy0) / g).floor() - 4.0).max(0.0) as i64;
            let hb = ((((wyb - fy0) / g).ceil() + 4.0) as i64).min(fh as i64);
            let edge_cells = if gb > ga && hb > ha {
                let (ga, gb, ha, hb) = (ga as usize, gb as usize, ha as usize, hb as usize);
                es[hb * w1 + gb] - es[ha * w1 + gb] - es[hb * w1 + ga] + es[ha * w1 + ga]
            } else {
                0
            };
            if edge_cells == 0 {
                if field_at((wxa + wxb) / 2.0, (wya + wyb) / 2.0) > 0.5 {
                    fill_mask(mask, bx, by, B, by);
                }
                continue;
            }
            if settled(mask, bx, by, B, by) {
                continue;
            }
            for qy in (by..by + B).step_by(Q) {
                for qx in (bx..bx + B).step_by(Q) {
                    if settled(mask, qx, qy, Q, by) {
                        continue;
                    }
                    for y in qy..qy + Q {
                        let wy = y0 + (y as f64 + 0.5) * inv;
                        for x in qx..qx + Q {
                            let wx = x0 + (x as f64 + 0.5) * inv;
                            let ox = (sample_tile(dx, wx / 2.0, wy / 2.0) - 0.5) * dsc;
                            let oy = (sample_tile(dy, wx / 2.0, wy / 2.0) - 0.5) * dsc;
                            let a = field_at(wx + ox, wy + oy);
                            if a <= a_lo {
                                continue;
                            }
                            let k = (y - by) * CHUNK + x;
                            if a >= a_hi {
                                mask[k] = 255;
                                continue;
                            }
                            let ds = sig * (probit(a) - p0) * s;
                            let m_a = (0.5 + ds).clamp(0.0, 1.0);
                            if m_a > 0.0 {
                                mask[k] = crate::noise::js_round(m_a * 255.0) as u8;
                            }
                            if ds > 1.0 {
                                continue;
                            }
                            let c01 = |v: f64| v.clamp(0.0, 1.0);
                            let coast = c01(0.5 + ds + coast_w) - m_a;
                            let n_mod = c01(0.5 + (ox + oy) / (dsc * 0.85));
                            let foam_t = c01(1.0 + (ds + coast_w * 0.5) / foam_w) * (1.0 - m_a);
                            let foam = foam_t * foam_t * (0.18 + 0.22 * n_mod);
                            let swell_fade = 0.35 + 0.65 * n_mod;
                            let ring = ((c01(0.5 + ds + r1b) - c01(0.5 + ds + r1a)) * 0.62
                                + (c01(0.5 + ds + r2b) - c01(0.5 + ds + r2a)) * 0.3)
                                * wa
                                * swell_fade;
                            let rf_a = ring + (1.0 - ring) * foam;
                            let al = coast + (1.0 - coast) * rf_a;
                            if al <= 0.004 {
                                continue;
                            }
                            let inv_al = 1.0 / al;
                            let f_w = foam * (1.0 - ring) * (1.0 - coast);
                            let r_w = ring * (1.0 - coast);
                            // putImageData takes straight alpha; the canvas stores it premultiplied.
                            let a8 = u8c(al * 255.0) as u32;
                            let o = 4 * k;
                            for (c, v) in [
                                (cr * coast + wr * r_w + fr * f_w) * inv_al,
                                (cg * coast + wg * r_w + fg * f_w) * inv_al,
                                (cb * coast + wb * r_w + fb * f_w) * inv_al,
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                lines[o + c] = ((u8c(v) as u32 * a8 + 127) / 255) as u8;
                            }
                            lines[o + 3] = a8 as u8;
                        }
                    }
                }
            }
        }
    });
}
