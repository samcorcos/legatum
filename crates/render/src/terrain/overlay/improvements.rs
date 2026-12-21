//! Improvement paintings (`improvementArt.ts` `drawImprovements`): the improvements not drawn into the land as fields
//! or pieces (fishing boats, aquaculture, mines off hills, mills off forest, anything pillaged), each clipped to its
//! hex, kept clear of the towns beside it (`improvementLayout`), feathered at the rim, with a soft pocket under a unit
//! resting on it, and a pillaged one charred and crossed out.

use std::sync::Arc;

use tiny_skia::{FillRule, LineCap, Mask, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use super::super::Land;
use super::super::geom::corners;
use super::super::raster::Image;
use super::super::sprite::{Canvas, Sprite};
use super::super::style::Rgba;
use super::{OverlayArt, Overlays, View};
use crate::noise::{center_x, center_y};

const ART_MIN: f64 = 22.0;
const ART_SPAN_W: f64 = 0.92;
const ART_SPAN_H: f64 = 0.8;
const MIN_IMPROVEMENT_SCALE: f64 = 0.5;
const SQRT3_2: f64 = 0.866_025_403_784_438_6;

/// A screen rect (CSS px).
#[derive(Clone, Copy, Debug)]
pub(super) struct R {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn hex_half_width_at(dy: f64, r: f64) -> f64 {
    let a = dy.abs();
    if a >= r {
        return 0.0;
    }
    let full = r * SQRT3_2 * 0.94;
    if a <= r * 0.5 {
        full
    } else {
        full * ((r - a) / (r * 0.5))
    }
}

fn overlaps(a: R, b: R, gap: f64) -> bool {
    a.x + a.w + gap > b.x && a.x - gap < b.x + b.w && a.y + a.h + gap > b.y && a.y - gap < b.y + b.h
}

fn bounds(x: f64, y: f64, size: f64) -> R {
    let (w, h) = (size * ART_SPAN_W, size * ART_SPAN_H);
    R {
        x: x - w / 2.0,
        y: y - h / 2.0,
        w,
        h,
    }
}

/// `improvementLayout`: where and how big the painting goes so it keeps clear of `covers`, or none.
fn layout(x: f64, y: f64, r: f64, covers: &[R], full: f64) -> Option<(f64, f64, f64)> {
    if covers.is_empty() {
        return Some((x, y, full));
    }
    let gap = 2.0;
    let clear = |cx: f64, cy: f64, size: f64| {
        let b = bounds(cx, cy, size);
        !covers.iter().any(|&c| overlaps(b, c, gap))
    };
    if clear(x, y, full) {
        return Some((x, y, full));
    }
    let (top, bot) = (y - r * 0.92, y + r * 0.94);
    let hex_box = R {
        x: x - r,
        y: top,
        w: r * 2.0,
        h: bot - top,
    };
    let near: Vec<R> = covers
        .iter()
        .copied()
        .filter(|&c| overlaps(hex_box, c, gap))
        .collect();
    let min_size = full.min(r * 1.7 * MIN_IMPROVEMENT_SCALE);
    let mut best: Option<(f64, f64, f64)> = None;
    let mut ys0 = vec![top];
    ys0.extend(near.iter().map(|c| top.max(c.y + c.h + gap)));
    let mut ys1 = vec![bot];
    ys1.extend(near.iter().map(|c| bot.min(c.y - gap)));
    let mut bands = Vec::new();
    for &y0 in &ys0 {
        for &y1 in &ys1 {
            if y1 - y0 > 4.0 {
                bands.push((y0, y1));
            }
        }
    }
    for (y0, y1) in bands {
        let cy = (y0 + y1) / 2.0;
        let hw = (r * 0.35).max(hex_half_width_at(cy - y, r));
        let h = y1 - y0;
        let mut spans = vec![(x - hw, x + hw)];
        for c in &near {
            if y1 + gap <= c.y || y0 - gap >= c.y + c.h {
                continue;
            }
            let mut next = Vec::new();
            for &(lx, rx) in &spans {
                if rx + gap <= c.x || lx - gap >= c.x + c.w {
                    next.push((lx, rx));
                    continue;
                }
                let right = lx.max(c.x + c.w + gap);
                if rx - right > 4.0 {
                    next.push((right, rx));
                }
                let left = rx.min(c.x - gap);
                if left - lx > 4.0 {
                    next.push((lx, left));
                }
            }
            spans = next;
            if spans.is_empty() {
                break;
            }
        }
        for (lx, rx) in spans {
            let w = rx - lx;
            if w <= 4.0 {
                continue;
            }
            let cx = (lx + rx) / 2.0;
            let s = full
                .min((h - 0.5) / ART_SPAN_H)
                .min((w - 0.5) / ART_SPAN_W)
                .min(full);
            if s < min_size || best.is_some_and(|b| s <= b.2) {
                continue;
            }
            if clear(cx, cy, s) {
                best = Some((cx, cy, s));
            }
        }
    }
    best
}

/// `featherProfile`: the rim feather of a painting (inner and outer radius, fraction of the half width).
fn feather_profile(stem: &str) -> Option<(f64, f64)> {
    match stem {
        "aquaculture" | "fishing-boats" => None,
        _ => Some((0.64, 0.94)),
    }
}

/// A canvas radial gradient's alpha at `t` between its stops.
fn stops(t: f64, s: &[(f64, f64)]) -> f64 {
    if t <= s[0].0 {
        return s[0].1;
    }
    for p in s.windows(2) {
        if t <= p[1].0 {
            let f = (t - p[0].0) / (p[1].0 - p[0].0);
            return p[0].1 + (p[1].1 - p[0].1) * f;
        }
    }
    s[s.len() - 1].1
}

/// Multiply every pixel of `img` by `f(px, py)` (pixel centres), as a canvas `destination-in` / `-out` fill does.
fn mask_by(img: &mut Image, f: impl Fn(f64, f64) -> f64) {
    for y in 0..img.h {
        for x in 0..img.w {
            let k = f(x as f64 + 0.5, y as f64 + 0.5).clamp(0.0, 1.0);
            if k >= 1.0 {
                continue;
            }
            let i = 4 * (y * img.w + x);
            for c in 0..4 {
                img.data[i + c] = (img.data[i + c] as f64 * k).round() as u8;
            }
        }
    }
}

impl OverlayArt {
    /// `improvementImage` for a drawn device width: the 64 or 128 px file or the master, rim feathered.
    fn improvement(&self, stem: &str, device: f64) -> Option<Arc<Sprite>> {
        let key = if device <= 80.0 {
            format!("{stem}-64")
        } else if device <= 128.0 {
            format!("{stem}-128")
        } else {
            stem.to_string()
        };
        let Some((r0, r1)) = feather_profile(stem) else {
            return self.improvements.get(&key);
        };
        if let Some(v) = self.feathered.lock().expect("feathered").get(&key) {
            return v.clone();
        }
        let made = self.improvements.get(&key).map(|sp| {
            let mut img = sp.base().clone();
            let (w, h) = (img.w as f64, img.h as f64);
            let (cx, cy, rx, ry) = (w * 0.5, h * 0.5, w * 0.5, h * 0.46);
            mask_by(&mut img, |x, y| {
                let d = ((x - cx) / rx).hypot((y - cy) / ry);
                if d >= r1 {
                    0.0
                } else {
                    stops(
                        (d - r0) / (r1 - r0),
                        &[(0.0, 1.0), (0.65, 0.68), (1.0, 0.0)],
                    )
                }
            });
            Arc::new(Sprite::from_image(img))
        });
        self.feathered
            .lock()
            .expect("feathered")
            .insert(key, made.clone());
        made
    }
}

/// A premultiplied scratch the size of a device box, drawn into with a canvas's coordinates.
struct Scratch {
    pm: Pixmap,
    ox: i32,
    oy: i32,
}

impl Scratch {
    fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Scratch> {
        let n = super::CHUNK as f64;
        let (ax, ay) = (x0.floor().max(0.0), y0.floor().max(0.0));
        let (bx, by) = (x1.ceil().min(n), y1.ceil().min(n));
        if bx <= ax || by <= ay {
            return None;
        }
        Some(Scratch {
            pm: Pixmap::new((bx - ax) as u32, (by - ay) as u32)?,
            ox: ax as i32,
            oy: ay as i32,
        })
    }

    /// Lay the scratch over `out`, times the clip `mask` and `alpha`, then clear it.
    fn flush(&mut self, out: &mut Pixmap, mask: &Mask, alpha: f32) {
        let k = (alpha * 255.0).round() as u32;
        for (p, m) in self
            .pm
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.data())
        {
            let f = *m as u32 * k;
            for c in p.iter_mut() {
                *c = ((*c as u32 * f + 32512) / 65025) as u8;
            }
        }
        out.draw_pixmap(
            self.ox,
            self.oy,
            self.pm.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        self.pm.fill(tiny_skia::Color::TRANSPARENT);
    }

    fn canvas(&mut self) -> Canvas<'_> {
        let (w, h) = (self.pm.width() as usize, self.pm.height() as usize);
        Canvas {
            data: self.pm.data_mut(),
            w,
            y0: 0,
            h,
        }
    }
}

/// `drawImprovements` onto `out`.
pub(super) fn paint(
    out: &mut Pixmap,
    v: &View,
    o: &Overlays,
    art: &OverlayArt,
    land: &Land,
    tiles: &[usize],
) {
    let r = v.hex_px;
    if r < ART_MIN {
        return;
    }
    let size = r * 1.7;
    let dpr = v.dpr;
    // `mapCovers`: the banners as they stand at this zoom, then the painted towns.
    let covers: Vec<R> = o
        .banner_covers(v.level)
        .iter()
        .chain(&o.covers)
        .map(|c| {
            let (x0, y0) = v.at(c[0], c[1]);
            let (x1, y1) = v.at(c[2], c[3]);
            R {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            }
        })
        .collect();
    for &i in tiles {
        let Some(imp) = &o.imp[i] else { continue };
        let (x, y) = v.at(center_x(i, land.w), center_y(i, land.w));
        let full = size * art.improvement_scale(imp.stem);
        let Some(img) = art.improvement(imp.stem, full * dpr) else {
            continue;
        };
        let Some((ax, ay, ds)) = layout(x, y, r, &covers, full) else {
            continue;
        };
        let alpha =
            (if land.visible[i] { 0.92 } else { 0.64 }) * if imp.pillaged { 0.52 } else { 1.0 };
        let rc = r * 0.97;
        let Some(mut sc) = Scratch::new(
            (x - rc) * dpr - 1.0,
            (y - rc) * dpr - 1.0,
            (x + rc) * dpr + 1.0,
            (y + rc) * dpr + 1.0,
        ) else {
            continue;
        };
        let (ox, oy) = (sc.ox as f64, sc.oy as f64);
        // `clipHex` at 0.97 of the radius.
        let mut pb = PathBuilder::new();
        for (k, c) in corners().iter().enumerate() {
            let (px, py) = (
                ((x + rc * c[0]) * dpr - ox) as f32,
                ((y + rc * c[1]) * dpr - oy) as f32,
            );
            if k == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        pb.close();
        let Some(hex) = pb.finish() else { continue };
        let mut mask = Mask::new(sc.pm.width(), sc.pm.height()).expect("mask");
        mask.fill_path(&hex, FillRule::Winding, true, Transform::identity());
        let n = o.units[i];
        let (bx, by) = ((ax - ds / 2.0) * dpr - ox, (ay - ds / 2.0) * dpr - oy);
        if n > 0 {
            let pocket = under_unit(
                &img,
                ds,
                dpr,
                x - (ax - ds / 2.0),
                y - (ay - ds / 2.0),
                r,
                n,
                o.town[i],
            );
            sc.canvas().draw(
                &pocket,
                (0.0, pocket.h as f64),
                bx,
                by,
                ds * dpr,
                ds * dpr,
                1.0,
                false,
            );
        } else {
            sc.canvas().draw(
                &img,
                (0.0, img.h as f64),
                bx,
                by,
                ds * dpr,
                ds * dpr,
                1.0,
                false,
            );
        }
        sc.flush(out, &mask, alpha as f32);
        if imp.pillaged {
            let t = Transform::from_row(dpr as f32, 0.0, 0.0, dpr as f32, -ox as f32, -oy as f32);
            let mut paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            paint.set_color(
                Rgba {
                    r: 42.0 / 255.0,
                    g: 22.0 / 255.0,
                    b: 16.0 / 255.0,
                    a: 0.34,
                }
                .skia(),
            );
            if let Some(rect) = Rect::from_xywh(
                (x - size / 2.0) as f32,
                (y - size / 2.0) as f32,
                size as f32,
                size as f32,
            ) {
                sc.pm.fill_rect(rect, &paint, t, None);
            }
            sc.flush(out, &mask, alpha as f32);
            paint.set_color(
                Rgba {
                    r: 180.0 / 255.0,
                    g: 48.0 / 255.0,
                    b: 32.0 / 255.0,
                    a: 0.85,
                }
                .skia(),
            );
            let s = (ds / 1.7) * 0.28;
            let mut pb = PathBuilder::new();
            pb.move_to((ax - s) as f32, (ay - s) as f32);
            pb.line_to((ax + s) as f32, (ay + s) as f32);
            pb.move_to((ax + s) as f32, (ay - s) as f32);
            pb.line_to((ax - s) as f32, (ay + s) as f32);
            if let Some(p) = pb.finish() {
                let stroke = Stroke {
                    width: (r * 0.055).max(1.5) as f32,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                };
                sc.pm.stroke_path(&p, &paint, &stroke, t, None);
            }
            sc.flush(out, &mask, alpha as f32);
        }
    }
}

/// `drawFeatheredUnderUnit`'s scratch: the painting at its drawn size with a soft elliptical pocket cut under the
/// unit counter (`counterFootprint`). `tx, ty` is the hex centre from the painting's corner (CSS px).
#[allow(clippy::too_many_arguments)]
fn under_unit(
    img: &Sprite,
    ds: f64,
    dpr: f64,
    tx: f64,
    ty: f64,
    r: f64,
    units: u16,
    city: bool,
) -> Sprite {
    let px = ((ds * dpr).ceil() as usize).max(2);
    let mut scratch = Image::new(px, px);
    {
        let mut cv = Canvas {
            data: &mut scratch.data,
            w: px,
            y0: 0,
            h: px,
        };
        cv.draw(
            img,
            (0.0, img.h as f64),
            0.0,
            0.0,
            ds * dpr,
            ds * dpr,
            1.0,
            false,
        );
    }
    // `counterFootprint`.
    let tw = (r * 0.44).clamp(8.0, 18.0);
    let wide = units > 1;
    let pad = 1.38;
    let half_w = tw * if wide { 2.3 } else { 1.0 } * pad;
    let half_h = tw * if wide { 1.0 + 0.3 } else { 1.0 } * pad;
    let drop = if city { r * 0.3 } else { 0.0 };
    let (fx, fy, fw, fh) = (-half_w, -half_h + drop, half_w * 2.0, half_h * 2.0);
    let (cx, cy) = ((tx + fx + fw / 2.0) * dpr, (ty + fy + fh / 2.0) * dpr);
    let (rx, ry) = ((fw * 0.56).max(1.0) * dpr, (fh * 0.56).max(1.0) * dpr);
    mask_by(&mut scratch, |x, y| {
        let d = ((x - cx) / rx).hypot((y - cy) / ry);
        if d >= 1.15 {
            1.0
        } else {
            1.0 - stops((d - 0.45) / 0.7, &[(0.0, 1.0), (0.7, 0.85), (1.0, 0.0)])
        }
    });
    Sprite::from_image(scratch)
}
