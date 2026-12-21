//! Known map resources (`resourceIcons.ts` `drawResourceIcons`): zoomed in, the painted medallion at the top of the
//! hex (beside the token where a city banner or a neighbouring town covers the top), with the strategic red rule, the
//! pillage stroke and the dormant ring; zoomed out, a small mark whose shape and colour say which resource.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use legatum_core::resources::{Resource, is_strategic};
use tiny_skia::{
    Color, FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash, Transform,
};

use super::super::sprite::Sprite;
use super::{Files, Overlays, View, canvas};
use crate::noise::{center_x, center_y};
use crate::pieces::layout::token_half;

/// A known resource on a tile, as the medallion shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mark {
    pub res: Resource,
    pub visible: bool,
    /// `isDormant`: an own resource without its improvement, which the city panel offers.
    pub dormant: bool,
    pub pillaged: bool,
    /// An improvement stands on it, unpillaged.
    pub improved: bool,
}

/// `GAP`, `CEILING`, `STACK_CEILING`, `CITY_UNIT_DROP`, `STACK_LIFT`, `FAR_DORMANT_FADE`.
const GAP: f64 = 1.5;
const CEILING: f64 = 1.07;
const STACK_CEILING: f64 = 1.3;
const CITY_UNIT_DROP: f64 = 0.3;
const STACK_LIFT: f64 = 0.3;
const FAR_DORMANT_FADE: f32 = 0.55;
/// `ART_MIN` (`improvementDetail`).
const ART_MIN: f64 = 22.0;

/// The atlas look's inks (`INK.atlas`, `MAP_STYLES.atlas.resources`, `FAR_MARK_FILL`, `COAL_MARK`).
const EDGE: [u8; 3] = [0x24, 0x1d, 0x15];
const PAPER: [u8; 3] = [0xf1, 0xe6, 0xc9];
const RED: [u8; 3] = [0xb3, 0x39, 0x2b];
const BONUS: [u8; 3] = [0x3f, 0x8a, 0x5c];
const STRATEGIC: [u8; 3] = [0xb3, 0x39, 0x2b];
const COAL: [u8; 3] = [0x1d, 0x24, 0x33];
const COPPER: [u8; 3] = [0xd0, 0x80, 0x3b];
const NITER: [u8; 3] = [0xef, 0xe7, 0xd2];
const OIL: [u8; 3] = [0x12, 0x41, 0x3f];
const SILICON: [u8; 3] = [0xa5, 0xc4, 0xd3];

#[derive(Clone, Copy)]
struct Slot {
    dx: f64,
    dy: f64,
    radius: f64,
}

/// `medallionSlots`: top, side and stacked.
fn slots(r: f64, city: bool) -> (Slot, Slot, Slot) {
    let tw = token_half(r);
    let full = (r * 0.29).clamp(5.0, 15.0);
    let radius = 3f64.max(full.min((r * CEILING - tw - GAP) / 2.0));
    let top = Slot {
        dx: 0.0,
        dy: -(r * 0.62).max(tw + GAP + radius),
        radius,
    };
    let side_r = 3f64.max(radius.min((r * 0.95 - tw - GAP) / 2.0));
    let side = Slot {
        dx: -(tw + GAP + side_r),
        dy: if city { r * CITY_UNIT_DROP } else { 0.0 },
        radius: side_r,
    };
    let lift = if city { 0.0 } else { tw * STACK_LIFT };
    let clear = (tw + lift).max(0.85 * tw + lift + 7.5) + GAP;
    let stacked_r = 3f64.max(radius.min((r * STACK_CEILING - clear) / 2.0));
    let stacked = if city {
        top
    } else {
        Slot {
            dx: 0.0,
            dy: -(r * 0.62).max(clear + stacked_r),
            radius: stacked_r,
        }
    };
    (top, side, stacked)
}

/// A cover in CSS px: x, y, w, h.
type Cover = [f64; 4];

fn hits(x: f64, y: f64, s: &Slot, covers: &[Cover]) -> bool {
    covers.iter().any(|c| {
        x + s.dx + s.radius + GAP > c[0]
            && x + s.dx - s.radius - GAP < c[0] + c[2]
            && y + s.dy + s.radius + GAP > c[1]
            && y + s.dy - s.radius - GAP < c[1] + c[3]
    })
}

/// `pickSlot`: the top slot unless a cover hits it, then the left side slot, then its mirror on the right.
fn pick(x: f64, y: f64, top: Slot, side: Slot, covers: &[Cover]) -> Slot {
    if !hits(x, y, &top, covers) {
        return top;
    }
    if !hits(x, y, &side, covers) {
        return side;
    }
    let right = Slot {
        dx: -side.dx,
        ..side
    };
    if !hits(x, y, &right, covers) {
        right
    } else {
        top
    }
}

/// Medallions shrunk to a device size, by resource and size (None when the file will not decode).
type Sized = HashMap<(Resource, u32), Option<Arc<Sprite>>>;

/// The painted medallions (`assets/resources/<name>-{32,64,256}.png`), and their device-size copies.
pub struct ResourceArt {
    files: Files,
    /// `resourceArtSprite`: (resource, device px) to the painting shrunk to that square once.
    sized: Mutex<Sized>,
}

impl ResourceArt {
    pub fn new(files: Files) -> ResourceArt {
        ResourceArt {
            files,
            sized: Mutex::new(HashMap::new()),
        }
    }

    /// `resourceArtSprite(res, physicalPixels)`: the 32, 64 or 256 px painting drawn once into a square of
    /// `round(px)` device px.
    fn sprite(&self, res: Resource, px: f64) -> Option<Arc<Sprite>> {
        let size = (px.round() as u32).max(1);
        let key = (res, size);
        if let Some(v) = self.sized.lock().expect("resources").get(&key) {
            return v.clone();
        }
        let source = if size <= 32 {
            32
        } else if size <= 64 {
            64
        } else {
            256
        };
        let name = format!(
            "{}-{source}",
            legatum_core::resources::name(res).to_lowercase()
        );
        let made = self.files.get(&name).and_then(|src| {
            let mut pm = Pixmap::new(size, size)?;
            let n = size as f64;
            canvas(&mut pm).draw(&src, (0.0, src.h as f64), 0.0, 0.0, n, n, 1.0, false);
            let img = super::super::raster::Image {
                w: size as usize,
                h: size as usize,
                data: pm.data().to_vec(),
            };
            Some(Arc::new(Sprite::from_image(img)))
        });
        self.sized
            .lock()
            .expect("resources")
            .insert(key, made.clone());
        made
    }
}

fn paint_of(rgb: [u8; 3], alpha: f32) -> Paint<'static> {
    let mut c = Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255);
    c.set_alpha(alpha.clamp(0.0, 1.0));
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

/// Vector strokes and fills in CSS px over a device-px chunk (the web's `setTransform(dpr, …)`).
struct Pen<'a> {
    out: &'a mut Pixmap,
    t: Transform,
    alpha: f32,
}

impl Pen<'_> {
    fn fill(&mut self, path: &Path, rgb: [u8; 3]) {
        self.out.fill_path(
            path,
            &paint_of(rgb, self.alpha),
            FillRule::Winding,
            self.t,
            None,
        );
    }

    fn stroke(&mut self, path: &Path, rgb: [u8; 3], width: f64, dash: Option<f32>, round: bool) {
        let stroke = Stroke {
            width: width as f32,
            line_cap: if round { LineCap::Round } else { LineCap::Butt },
            dash: dash.and_then(|d| StrokeDash::new(vec![d, d], 0.0)),
            ..Stroke::default()
        };
        self.out
            .stroke_path(path, &paint_of(rgb, self.alpha), &stroke, self.t, None);
    }
}

fn circle(x: f64, y: f64, r: f64) -> Option<Path> {
    PathBuilder::from_circle(x as f32, y as f32, r.max(0.01) as f32)
}

fn polygon(pts: &[(f64, f64)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0 as f32, pts[0].1 as f32);
    for p in &pts[1..] {
        pb.line_to(p.0 as f32, p.1 as f32);
    }
    pb.close();
    pb.finish()
}

/// `drawFarMark`: the far-tier mark of one resource, a small shape in its colours.
fn far_mark(pen: &mut Pen, x: f64, y: f64, dot: f64, res: Resource) {
    match res {
        Resource::Iron => {
            let h = dot * 0.92;
            if let Some(rect) = tiny_skia::Rect::from_xywh(
                (x - h) as f32,
                (y - h) as f32,
                (2.0 * h) as f32,
                (2.0 * h) as f32,
            ) {
                let p = PathBuilder::from_rect(rect);
                pen.fill(&p, STRATEGIC);
                pen.stroke(&p, PAPER, 1.0, None, false);
            }
        }
        Resource::Coal => {
            if let Some(p) = circle(x, y, dot) {
                pen.fill(&p, COAL);
                let lw = (dot * 0.45).max(1.4);
                pen.stroke(&p, STRATEGIC, lw, None, false);
                if let Some(p) = circle(x, y, dot + lw / 2.0 + 0.5) {
                    pen.stroke(&p, PAPER, 1.0, None, false);
                }
            }
        }
        Resource::Copper => {
            let h = dot * 1.25;
            if let Some(p) = polygon(&[(x, y - h), (x + h, y), (x, y + h), (x - h, y)]) {
                pen.fill(&p, COPPER);
                pen.stroke(&p, BONUS, 1.2, None, false);
            }
        }
        Resource::Niter => {
            let h = dot * 1.25;
            let pts: Vec<(f64, f64)> = (0..6)
                .map(|k| {
                    let a = k as f64 * std::f64::consts::PI / 3.0;
                    (x + h * a.cos(), y + h * a.sin())
                })
                .collect();
            if let Some(p) = polygon(&pts) {
                pen.fill(&p, NITER);
                pen.stroke(&p, STRATEGIC, 1.4, None, false);
            }
        }
        Resource::Oil => {
            // A droplet: a round belly and a point above it.
            let d = dot * 1.05;
            let (cy, k) = (y + d * 0.3, 0.552_284_75 * d);
            let mut pb = PathBuilder::new();
            pb.move_to(x as f32, (y - d * 1.45) as f32);
            pb.quad_to(
                (x + d * 0.45) as f32,
                (y - d * 0.55) as f32,
                (x + d) as f32,
                cy as f32,
            );
            // arc(x, cy, d, 0, PI): clockwise on screen through the bottom.
            pb.cubic_to(
                (x + d) as f32,
                (cy + k) as f32,
                (x + k) as f32,
                (cy + d) as f32,
                x as f32,
                (cy + d) as f32,
            );
            pb.cubic_to(
                (x - k) as f32,
                (cy + d) as f32,
                (x - d) as f32,
                (cy + k) as f32,
                (x - d) as f32,
                cy as f32,
            );
            pb.quad_to(
                (x - d * 0.45) as f32,
                (y - d * 0.55) as f32,
                x as f32,
                (y - d * 1.45) as f32,
            );
            pb.close();
            if let Some(p) = pb.finish() {
                pen.fill(&p, OIL);
                pen.stroke(&p, STRATEGIC, 1.4, None, false);
            }
        }
        Resource::Silicon => {
            let (h, t) = (dot * 1.25, dot * 0.48);
            let pts = [
                (x, y - h),
                (x + t, y - h * 0.58),
                (x + t, y + h * 0.62),
                (x, y + h),
                (x - t, y + h * 0.62),
                (x - t, y - h * 0.58),
            ];
            if let Some(p) = polygon(&pts) {
                pen.fill(&p, SILICON);
                pen.stroke(&p, PAPER, 1.0, None, false);
            }
        }
        _ => {
            if let Some(p) = circle(x, y, dot) {
                pen.fill(&p, BONUS);
                pen.stroke(&p, PAPER, 1.0, None, false);
            }
        }
    }
}

/// `markImprovement`: a solid ink ring for improved (zoomed out), a dashed one for dormant.
#[allow(clippy::too_many_arguments)]
fn mark_improvement(
    pen: &mut Pen,
    x: f64,
    y: f64,
    radius: f64,
    dormant: bool,
    improved: bool,
    visible: bool,
) {
    if !dormant && !improved {
        return;
    }
    pen.alpha = if visible { 0.9 } else { 0.6 };
    if let Some(p) = circle(x, y, radius) {
        let w = if improved { 1.8 } else { 1.0 };
        pen.stroke(&p, EDGE, w, dormant.then_some(3.5), false);
    }
}

/// `drawResourceIcons` onto the chunk: `banners` and `towns` (each with its tile) are the covers in world units.
pub(super) fn paint(
    out: &mut Pixmap,
    v: &View,
    o: &Overlays,
    art: &ResourceArt,
    w: i32,
    tiles: &[usize],
) {
    if !tiles.iter().any(|&i| o.res[i].is_some()) {
        return;
    }
    let r = v.hex_px;
    let dots = r < 18.0;
    let painted = r >= ART_MIN;
    let dpr = v.dpr;
    let open = slots(r, false);
    let town = slots(r, true);
    let dot = (r * 0.15).max(2.5);
    let css = |c: &[f64; 4]| {
        let (x0, y0) = v.at(c[0], c[1]);
        let (x1, y1) = v.at(c[2], c[3]);
        [x0, y0, x1 - x0, y1 - y0]
    };
    let banners: Vec<Cover> = o.banner_covers(v.level).iter().map(css).collect();
    // `cityArtCovers` is empty zoomed out.
    let towns: Vec<(usize, Cover)> = if v.far {
        Vec::new()
    } else {
        o.cover_tiles
            .iter()
            .zip(&o.covers)
            .map(|(&t, c)| (t, css(c)))
            .collect()
    };
    let t = Transform::from_scale(dpr as f32, dpr as f32);
    // The tiles in the web's order (row by row), so overlapping medallions stack as there.
    let mut order: Vec<usize> = tiles
        .iter()
        .copied()
        .filter(|&i| o.res[i].is_some())
        .collect();
    order.sort_unstable();
    for i in order {
        let m = o.res[i].expect("resource");
        let (x, cy) = v.at(center_x(i, w), center_y(i, w));
        let base = if m.visible { 1.0 } else { 0.75 };
        let faded = m.dormant || m.pillaged;
        let ringed = m.improved && !painted;
        if dots {
            let alpha = base * if faded { FAR_DORMANT_FADE } else { 1.0 };
            let mut pen = Pen { out, t, alpha };
            far_mark(&mut pen, x, cy - r * 0.62, dot, m.res);
            mark_improvement(
                &mut pen,
                x,
                cy - r * 0.62,
                dot + 1.5,
                faded,
                ringed,
                m.visible,
            );
            continue;
        }
        let city = o.town[i];
        let (top, side, stacked) = if city { town } else { open };
        let top = if o.units[i] > 1 { stacked } else { top };
        let near: Vec<Cover> = banners
            .iter()
            .copied()
            .chain(towns.iter().filter(|(t, _)| *t != i).map(|(_, c)| *c))
            .collect();
        let p = pick(x, cy, top, side, &near);
        let (mx, my) = (x + p.dx, cy + p.dy);
        let Some(s) = art.sprite(m.res, 2.0 * p.radius * dpr) else {
            let alpha = base * if faded { FAR_DORMANT_FADE } else { 1.0 };
            let mut pen = Pen { out, t, alpha };
            far_mark(&mut pen, mx, my, p.radius * 0.85, m.res);
            mark_improvement(&mut pen, mx, my, p.radius + 2.0, faded, ringed, m.visible);
            continue;
        };
        let alpha = base
            * if faded {
                if painted { 0.62 } else { FAR_DORMANT_FADE }
            } else {
                1.0
            };
        // Drawn one for one at its CSS place: `size = s.width / dpr`.
        let size = s.w as f64;
        let (x0, y0) = (mx * dpr - size / 2.0, my * dpr - size / 2.0);
        canvas(out).draw(&s, (0.0, s.h as f64), x0, y0, size, size, alpha, false);
        let mut pen = Pen { out, t, alpha };
        // Keep the map's strategic-resource cue visible over the painted brass frame.
        if is_strategic(m.res)
            && let Some(c) = circle(mx, my, (p.radius - 0.65).max(1.0))
        {
            pen.stroke(&c, RED, (0.8 * dpr).max(0.8), None, false);
        }
        if m.pillaged {
            let rr = p.radius * 0.72;
            let mut pb = PathBuilder::new();
            pb.move_to((mx - rr) as f32, (my - rr) as f32);
            pb.line_to((mx + rr) as f32, (my + rr) as f32);
            if let Some(l) = pb.finish() {
                pen.stroke(&l, RED, (1.4 * dpr).max(1.5), None, true);
            }
        }
        mark_improvement(&mut pen, mx, my, p.radius + 2.0, faded, ringed, m.visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_follow_the_web() {
        // medallionSlots(36, false) in the web: top radius 9.92..., dy -22.32.
        let (top, side, _) = slots(36.0, false);
        let tw = token_half(36.0);
        assert!(
            (top.radius - (36.0f64 * 0.29).min((36.0 * CEILING - tw - GAP) / 2.0)).abs() < 1e-9
        );
        assert!(side.dx < 0.0);
        let (top, _, stacked) = slots(36.0, true);
        assert_eq!(top.dy, stacked.dy);
    }
}
