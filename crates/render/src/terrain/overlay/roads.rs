//! Roads (`roadArt.ts`): an ink rule with vellum drawn up its middle, flowing through the edge midpoints (a tile with
//! two links is one curve, a junction a star), stopping short of a town's centre; remembered roads at 60%.

use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::super::Land;
use super::super::style::Rgba;
use super::{Overlays, View, hex_at, hex_world};

const INK: u32 = 0x2b2419;
const VELLUM: u32 = 0xf7f1e3;

/// `roadPath`: the road pieces of every explored road tile in sight (`seen`) or remembered, in CSS px.
fn path(v: &View, o: &Overlays, land: &Land, seen: bool) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    let margin = v.hex_px * 2.0;
    let side = super::CHUNK as f64 / v.dpr;
    for (i, &mask) in o.road.iter().enumerate() {
        if mask == 0 || land.visible[i] != seen {
            continue;
        }
        let hex = hex_at(i, land.w);
        let (wx, wy) = hex_world(hex);
        let c = v.at(wx, wy);
        if c.0 < -margin || c.0 > side + margin || c.1 < -margin || c.1 > side + margin {
            continue;
        }
        let city = o.town[i];
        let mids: Vec<(f64, f64)> = hex
            .neighbors()
            .iter()
            .enumerate()
            .filter(|(d, _)| mask & (1 << d) != 0)
            .map(|(_, &nb)| {
                let (nx, ny) = hex_world(nb);
                let n = v.at(nx, ny);
                ((c.0 + n.0) / 2.0, (c.1 + n.1) / 2.0)
            })
            .collect();
        if mids.len() == 2 && !city {
            pb.move_to(mids[0].0 as f32, mids[0].1 as f32);
            pb.quad_to(c.0 as f32, c.1 as f32, mids[1].0 as f32, mids[1].1 as f32);
        } else if city {
            for m in mids {
                let a = (c.0 + (m.0 - c.0) * 0.42, c.1 + (m.1 - c.1) * 0.42);
                pb.move_to(a.0 as f32, a.1 as f32);
                pb.line_to(m.0 as f32, m.1 as f32);
            }
        } else if let Some(first) = mids.first() {
            // A junction: the first two links are one stroke through the centre, whose round join the others start under.
            pb.move_to(first.0 as f32, first.1 as f32);
            pb.line_to(c.0 as f32, c.1 as f32);
            if let Some(m) = mids.get(1) {
                pb.line_to(m.0 as f32, m.1 as f32);
            }
            for m in mids.iter().skip(2) {
                pb.move_to(c.0 as f32, c.1 as f32);
                pb.line_to(m.0 as f32, m.1 as f32);
            }
        }
    }
    pb.finish()
}

/// `drawRoads` onto `out`.
pub(super) fn paint(out: &mut Pixmap, v: &View, o: &Overlays, land: &Land) {
    let w = if v.far {
        3.0
    } else {
        (v.hex_px * 0.17).max(3.4)
    };
    let inner = w - if v.far { 1.5 } else { 1.7 };
    let t = Transform::from_scale(v.dpr as f32, v.dpr as f32);
    for (seen, alpha) in [(true, 1.0), (false, 0.6)] {
        let Some(p) = path(v, o, land, seen) else {
            continue;
        };
        for (col, a, width) in [(INK, 0.82, w), (VELLUM, 0.95, inner)] {
            let mut paint = Paint::default();
            paint.set_color(Rgba::hexa(col, a * alpha).skia());
            paint.anti_alias = true;
            let stroke = Stroke {
                width: width as f32,
                // Flat ends: a round one inks a ring across the road where a seen piece meets a remembered one.
                line_cap: LineCap::Butt,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            out.stroke_path(&p, &paint, &stroke, t, None);
        }
    }
}
