//! Paintings that stand on the land: natural wonders (`wonderArt.ts` `drawWonderArt`), built wonders
//! (`landmarks.ts`) and their construction stages (`constructionFx.ts`), ruins and barbarian camps (`mapFeatures.ts`
//! art as `render.ts` places it).

use tiny_skia::{Pixmap, Transform};

use super::super::Land;
use super::super::towns::{self, Town};
use super::{OverlayArt, Overlays, View, Work, canvas};
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index};

/// `LANDMARK_REF_ZOOM`: the zoom a wonder's footprint is chosen at.
const REF_ZOOM: f64 = 0.9;
const OLD_BOX: f64 = 3.0;
const GROUND_DROP: f64 = 0.1;
const SPOTS: [[f64; 2]; 8] = [
    [0.0, 0.0],
    [-0.7, 0.0],
    [-0.7, 0.55],
    [0.7, 0.0],
    [0.7, 0.55],
    [0.0, 0.8],
    [-0.75, 0.0],
    [0.75, 0.0],
];

type Rect = [f64; 4];

/// `boxAt`: (x, y, side).
fn box_at(c: (f64, f64), hex_px: f64, spot: [f64; 2], k: f64) -> (f64, f64, f64) {
    let s = hex_px * OLD_BOX * k;
    (
        c.0 - s / 2.0 + spot[0] * hex_px * k,
        c.1 + GROUND_DROP * hex_px - s / 2.0 + spot[1] * hex_px * k,
        s,
    )
}

/// `landmarkCore` as x0, y0, x1, y1.
fn core(b: (f64, f64, f64)) -> Rect {
    let (x, y, s) = b;
    [x + s * 0.08, y + s * 0.22, x + s * 0.92, y + s * 0.9]
}

fn overlap(a: Rect, b: Rect) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0)
}

/// `landmarkBoxes` at the reference zoom: for each work (tile, slug), in the given order, its spot and world scale.
/// `covers` are the towns' footprints in world units (the web also counts every city banner; banners are not ported).
pub(super) fn place(
    works: &[(usize, String, Option<u8>)],
    covers: &[Rect],
    w: i32,
    scale: impl Fn(&str) -> f64,
) -> Vec<([f64; 2], f64)> {
    let ref_px = HEX_SIZE * REF_ZOOM;
    let mut taken: Vec<Rect> = covers.iter().map(|c| c.map(|v| v * REF_ZOOM)).collect();
    let mut order: Vec<usize> = (0..works.len()).collect();
    order.sort_by_key(|&k| works[k].0);
    let mut out = vec![([0.0, 0.0], 1.0); works.len()];
    let mut done: Vec<(usize, [f64; 2], f64)> = Vec::new();
    for k in order {
        let (tile, slug, _) = &works[k];
        if let Some(&(_, spot, kk)) = done.iter().find(|d| d.0 == *tile) {
            out[k] = (spot, kk);
            continue;
        }
        let kk = scale(slug);
        let r = (center_x(*tile, w) * REF_ZOOM, center_y(*tile, w) * REF_ZOOM);
        let covered = |b: (f64, f64, f64)| {
            let whole = [b.0, b.1, b.0 + b.2, b.1 + b.2];
            let c = core(b);
            taken
                .iter()
                .map(|&t| overlap(whole, t) + 2.0 * overlap(c, t))
                .sum::<f64>()
        };
        let mut best = SPOTS[0];
        let mut least = covered(box_at(r, ref_px, best, kk));
        for spot in &SPOTS[1..] {
            let n = covered(box_at(r, ref_px, *spot, kk));
            if n < least {
                best = *spot;
                least = n;
            }
        }
        taken.push(core(box_at(r, ref_px, best, kk)));
        done.push((*tile, best, kk));
        out[k] = (best, kk);
    }
    out
}

/// `drawWonderArt`: each natural wonder's painting, a little past its hex.
pub(super) fn paint_wonders(
    out: &mut Pixmap,
    v: &View,
    o: &Overlays,
    art: &OverlayArt,
    land: &Land,
    tiles: &[usize],
) {
    let size = v.hex_px * 2.5;
    let d = v.dpr;
    let mut cv = canvas(out);
    for &i in tiles {
        let Some(slug) = o.wonder[i] else { continue };
        let Some(img) = art.wonders.get(&format!("{slug}-b-512")) else {
            continue;
        };
        let (x, y) = v.at(center_x(i, land.w), center_y(i, land.w));
        let alpha = if land.visible[i] { 0.95 } else { 0.68 };
        cv.draw(
            &img,
            (0.0, img.h as f64),
            (x - size / 2.0) * d,
            (y - size * 0.58) * d,
            size * d,
            size * d,
            alpha,
            false,
        );
    }
}

/// The built works' paintings (`paintLandmarks`, the paintings pass).
pub(super) fn paint_works(
    out: &mut Pixmap,
    v: &View,
    works: &[Work],
    art: &OverlayArt,
    land: &Land,
) {
    let d = v.dpr;
    let mut cv = canvas(out);
    for wk in works {
        let Some(img) = art.landmark(&wk.slug) else {
            continue;
        };
        let alpha = if land.visible[wk.tile] { 1.0 } else { 0.75 };
        let (x, y, s) = box_at(
            v.at(center_x(wk.tile, land.w), center_y(wk.tile, land.w)),
            v.hex_px,
            wk.spot,
            wk.k,
        );
        cv.draw(
            &img,
            (0.0, img.h as f64),
            x * d,
            y * d,
            s * d,
            s * d,
            alpha,
            false,
        );
    }
}

/// `drawConstructionSites`: each wonder site's stage painting (or the finished work) in its footprint.
pub(super) fn paint_sites(
    out: &mut Pixmap,
    v: &View,
    sites: &[Work],
    art: &OverlayArt,
    land: &Land,
) {
    let d = v.dpr;
    let mut cv;
    for st in sites {
        cv = canvas(out);
        let alpha = if land.visible[st.tile] { 1.0 } else { 0.75 };
        // Zoomed out, or a wonder with no stage paintings: the dashed site seal.
        if v.far || !st.staged {
            let (x, y) = v.at(center_x(st.tile, land.w), center_y(st.tile, land.w));
            seal(out, v, art, &st.slug, x, y, alpha, true);
            continue;
        }
        let stage = st.stage.unwrap_or(0);
        let (x, y, s) = box_at(
            v.at(center_x(st.tile, land.w), center_y(st.tile, land.w)),
            v.hex_px,
            st.spot,
            st.k,
        );
        let img = match stage {
            1..=3 => {
                let sizes: [&str; 4] = if s > 256.0 {
                    ["", "-256", "-128", "-64"]
                } else if s > 128.0 {
                    ["-256", "", "-128", "-64"]
                } else {
                    ["-128", "-256", "", "-64"]
                };
                sizes
                    .iter()
                    .map(|sfx| format!("{}-stage{stage}{sfx}", st.slug))
                    .find(|k| art.construction.has(k))
                    .and_then(|k| art.construction.get(&k))
            }
            4 => art.landmark(&st.slug),
            _ => None,
        };
        if let Some(img) = img {
            cv.draw(
                &img,
                (0.0, img.h as f64),
                x * d,
                y * d,
                s * d,
                s * d,
                alpha,
                false,
            );
        }
    }
}

/// The far tier's seal of a work (`drawBadge`: vellum disc, gilt ring, ink rim, the work's icon) or of a site
/// (`drawConstructionSites`: a dashed gilt ring, no rim), at `alpha`.
#[allow(clippy::too_many_arguments)]
fn seal(
    out: &mut Pixmap,
    v: &View,
    art: &OverlayArt,
    icon: &str,
    x: f64,
    y: f64,
    alpha: f32,
    site: bool,
) {
    use super::super::style::Rgba;
    use tiny_skia::{FillRule, Paint, PathBuilder, Stroke, StrokeDash};
    let r = (v.hex_px * 0.5).max(7.0);
    let t = Transform::from_scale(v.dpr as f32, v.dpr as f32);
    let paint = |c: u32| {
        let mut p = Paint::default();
        p.set_color(Rgba::hexa(c, alpha).skia());
        p.anti_alias = true;
        p
    };
    let Some(disc) = PathBuilder::from_circle(x as f32, y as f32, r as f32) else {
        return;
    };
    out.fill_path(&disc, &paint(0xf7f1e3), FillRule::Winding, t, None);
    let ring = Stroke {
        width: if site {
            1.5
        } else {
            (r * 0.22).max(1.6) as f32
        },
        dash: if site {
            StrokeDash::new(vec![3.0, 2.0], 0.0)
        } else {
            None
        },
        ..Stroke::default()
    };
    out.stroke_path(&disc, &paint(0x80620d), &ring, t, None);
    if !site && let Some(rim) = PathBuilder::from_circle(x as f32, y as f32, (r + 1.0) as f32) {
        out.stroke_path(
            &rim,
            &paint(0x2b2419),
            &Stroke {
                width: 1.0,
                ..Stroke::default()
            },
            t,
            None,
        );
    }
    let g = r * 1.3;
    if let Some(img) = art.tinted(icon, (g * v.dpr).ceil()) {
        let d = v.dpr;
        canvas(out).draw(
            &img,
            (0.0, img.h as f64),
            (x - g / 2.0) * d,
            (y - g / 2.0) * d,
            g * d,
            g * d,
            alpha,
            false,
        );
    }
}

/// Zoomed out, each built work as its seal at its hex centre.
pub(super) fn paint_work_seals(
    out: &mut Pixmap,
    v: &View,
    works: &[Work],
    art: &OverlayArt,
    land: &Land,
) {
    for wk in works {
        let (x, y) = v.at(center_x(wk.tile, land.w), center_y(wk.tile, land.w));
        let alpha = if land.visible[wk.tile] { 1.0 } else { 0.75 };
        seal(out, v, art, &wk.slug, x, y, alpha, false);
    }
}

/// `clearOfTown` (cityArt.ts).
fn clear_of_town(dx: f64, dy: f64, ha: f64, hb: f64, oval: (f64, f64, f64)) -> (f64, f64, f64) {
    let (ocy, oa, ob) = oval;
    let (gap, max_push, min_scale) = (5.0, HEX_SIZE * 0.4, 0.7);
    let clear = |x: f64, y: f64, s: f64| {
        (x / (oa + ha * s + gap)).powi(2) + ((y - ocy) / (ob + hb * s + gap)).powi(2) >= 1.0
    };
    if clear(dx, dy, 1.0) {
        return (dx, dy, 1.0);
    }
    let len = dx.hypot(dy - ocy);
    let (ux, uy) = if len > 1e-6 {
        (dx / len, (dy - ocy) / len)
    } else {
        (0.0, 1.0)
    };
    let mut best = None;
    let mut cost = f64::INFINITY;
    let steps = 10;
    for i in 0..=steps {
        let s = 1.0 - (1.0 - min_scale) * i as f64 / steps as f64;
        let mut p = 0.0;
        while p <= max_push + 1e-9 {
            let (x, y) = (dx + ux * p, dy + uy * p);
            if clear(x, y, s) {
                let c = p / max_push.max(1e-6) + i as f64 / steps as f64;
                if c < cost {
                    cost = c;
                    best = Some((x, y, s));
                }
                break;
            }
            p += 0.5f64.max(max_push / 24.0);
        }
    }
    best.unwrap_or((dx + ux * max_push, dy + uy * max_push, min_scale))
}

/// `mapFeatureImage`'s file.
fn feature_key(kind: &str, far: bool, visible: bool, hex_px: f64) -> String {
    let subject = if far { "mark" } else { "b" };
    let remembered = if visible { "" } else { "-remembered" };
    let size = if far {
        64
    } else if hex_px >= 42.0 {
        512
    } else if hex_px >= 22.0 {
        128
    } else {
        64
    };
    format!("{subject}-{kind}{remembered}-{size}")
}

/// The ruins (stepping back from a town beside them) and the barbarian camps, as `draw` places them.
pub(super) fn paint_features(
    out: &mut Pixmap,
    v: &View,
    o: &Overlays,
    art: &OverlayArt,
    land: &Land,
    town_at: &[Option<Town>],
) {
    let d = v.dpr;
    let side = super::CHUNK as f64 / d;
    let r0 = if v.far {
        (v.hex_px * 0.3).max(4.0)
    } else {
        (v.hex_px * 0.88).max(9.0)
    };
    let f = towns::footprint(1.0);
    let oval = (
        (f[1] + f[3]) / 2.0,
        (f[2] - f[0]) / 2.0,
        (f[3] - f[1]) / 2.0,
    );
    let mut cv = canvas(out);
    let mut draw = |key: String, x: f64, y: f64, r: f64| {
        if x + r < 0.0 || y + r < 0.0 || x - r > side || y - r > side {
            return;
        }
        if let Some(img) = art.features.get(&key) {
            cv.draw(
                &img,
                (0.0, img.h as f64),
                (x - r) * d,
                (y - r) * d,
                2.0 * r * d,
                2.0 * r * d,
                1.0,
                false,
            );
        }
    };
    for (i, ruin) in o.ruin.iter().enumerate() {
        let Some(visible) = *ruin else { continue };
        let (rx, ry) = (center_x(i, land.w), center_y(i, land.w));
        let (mut x, mut y) = v.at(rx, ry);
        let mut r = r0;
        if !v.far {
            let k = v.hex_px / HEX_SIZE;
            let (mut ox, mut oy) = (0.0, 0.0);
            for e in 0..6 {
                let Some(j) = neighbor_index(i, e, land.w, land.h) else {
                    continue;
                };
                if !land.explored[j] || town_at[j].is_none() {
                    continue;
                }
                let half = r / k;
                let dx = rx - center_x(j, land.w) + ox;
                let dy = ry - center_y(j, land.w) + oy;
                let (nx, ny, s) = clear_of_town(dx, dy, half * 0.84, half * 0.8, oval);
                ox += nx - dx;
                oy += ny - dy;
                r *= s;
            }
            x += ox * k;
            y += oy * k;
        }
        draw(feature_key("ruin", v.far, visible, v.hex_px), x, y, r);
    }
    for &(wx, wy, visible) in &o.camps {
        let (x, y) = v.at(wx, wy);
        draw(feature_key("camp", v.far, visible, v.hex_px), x, y, r0);
    }
}
