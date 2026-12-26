//! A small canvas-2D look-alike over a tiny-skia pixmap, for the pieces the web map draws on cached canvases
//! (`app/src/map/sprites.ts`): fills, strokes, gradients, images and text, in CSS px from an origin, scaled by the
//! device pixel ratio as the web's `canvas(w, h, dpr)` does. Skia draws the web's canvas, so tiny-skia (its port)
//! draws the same shapes with the same edges.

use std::collections::HashMap;
use std::sync::Arc;

use ab_glyph::{Font, FontVec, GlyphId, OutlineCurve};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, Paint, Path,
    PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, Rect, SpreadMode, Stroke, StrokeDash,
    Transform,
};

use crate::terrain::sprite::{Canvas, Sprite};

/// An sRGB colour and its alpha (0..1), as a CSS `rgba()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub rgb: [u8; 3],
    pub a: f32,
}

impl Ink {
    pub const fn hex(rgb: u32) -> Ink {
        Ink {
            rgb: [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8],
            a: 1.0,
        }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Ink {
        Ink { rgb: [r, g, b], a }
    }

    /// `rgba(c, a)`.
    pub fn alpha(self, a: f32) -> Ink {
        Ink { rgb: self.rgb, a }
    }

    /// `#rrggbb` mixed toward `to` by `t`, each channel rounded (`mixInk`, `mapPlayerTint`).
    pub fn mix(self, to: Ink, t: f64) -> Ink {
        let part = |i: usize| (self.rgb[i] as f64 * (1.0 - t) + to.rgb[i] as f64 * t).round() as u8;
        Ink {
            rgb: [part(0), part(1), part(2)],
            a: 1.0,
        }
    }

    pub fn color(self) -> Color {
        Color::from_rgba(
            self.rgb[0] as f32 / 255.0,
            self.rgb[1] as f32 / 255.0,
            self.rgb[2] as f32 / 255.0,
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(Color::TRANSPARENT)
    }

    /// A stable key for caches.
    pub fn key(self) -> u32 {
        (self.rgb[0] as u32) << 24
            | (self.rgb[1] as u32) << 16
            | (self.rgb[2] as u32) << 8
            | (self.a * 255.0).round() as u32
    }
}

/// The atlas look's inks (`ATLAS` in `app/src/map/style.ts`).
pub mod atlas {
    use super::Ink;
    pub const INK: Ink = Ink::hex(0x2b2419);
    pub const INK2: Ink = Ink::hex(0x5b503f);
    pub const PAPER: Ink = Ink::hex(0xf2ead8);
    pub const VELLUM: Ink = Ink::hex(0xf7f1e3);
    pub const RULE: Ink = Ink::hex(0x9d8c6c);
    pub const RED: Ink = Ink::hex(0x9a3322);
    pub const LIGHT: Ink = Ink::hex(0xfbf6ea);
    pub const SHADOW: Ink = Ink::rgba(50, 38, 20, 0.28);
    pub const GROWTH: Ink = Ink::hex(0x4e762e);
    pub const PRODUCTION: Ink = Ink::hex(0x965020);
    pub const CHEVRON: Ink = Ink::hex(0xf2cf62);
    pub const CHEVRON_EDGE: Ink = Ink::hex(0xe9c35a);
    pub const TRACK: Ink = Ink::hex(0xdfd2b5);
    /// `ATLAS.seat`.
    pub const UMBER: Ink = Ink::hex(0x3b2a1a);
    pub const PLATE: Ink = Ink::hex(0xf7f1e3);
    pub const PLATE_MILITARY: Ink = Ink::hex(0xe9dfc6);
    /// `ATLAS.barb`.
    pub const BARB_PLATE: Ink = Ink::hex(0xd8cdb3);
    pub const BARB_INK: Ink = Ink::hex(0x2b2419);
    pub const BARB_BLOOD: Ink = Ink::hex(0x9a3322);
    /// `ATLAS.pen`.
    pub const HAIR: f64 = 0.6;
    pub const THIN: f64 = 1.0;
    pub const LINE: f64 = 1.5;
    /// The gilt of a scoring seal's ring (`CAPITAL_GILT`).
    pub const GILT: Ink = Ink::hex(0xc9a227);
    /// `WALLS_TRACK`, `WALLS_STONE` (`siegeMark.ts`).
    pub const WALLS_TRACK: Ink = Ink::hex(0x4a3b2a);
    pub const WALLS_STONE: Ink = Ink::hex(0xa39a8a);
    /// `ATLAS.tone.good`, `ATLAS.tone.bad`: the strength cue's weaker and stronger enemy, and a target tag's damage.
    pub const GOOD: Ink = Ink::hex(0x2f7a2b);
    pub const BAD: Ink = Ink::hex(0xd6362b);
}

/// `healthColor`.
pub fn health_color(f: f64) -> Ink {
    let f = f.clamp(0.0, 1.0);
    Ink::hex(if f > 0.6 {
        0x3f9b3a
    } else if f > 0.3 {
        0xe0a526
    } else {
        0xd6362b
    })
}

/// A face and its metrics, for text drawn as outlines (the web's `fillText` and `strokeText`).
pub struct Face {
    font: FontVec,
    upem: f64,
    /// Pairs set closer or wider than their advances, in font units.
    kerns: HashMap<(GlyphId, GlyphId), i16>,
}

impl Face {
    pub fn new(font: FontVec) -> Face {
        let upem = font.units_per_em().unwrap_or(1000.0) as f64;
        let kerns = kerning(&font);
        Face { font, upem, kerns }
    }

    /// Each glyph of `text` with where it starts, and where the last one ends (font units), kerned as Chromium's
    /// canvas kerns by default.
    fn set(&self, text: &str) -> (Vec<(GlyphId, f64)>, f64) {
        let mut out: Vec<(GlyphId, f64)> = Vec::with_capacity(text.len());
        let mut pen = 0.0;
        for c in text.chars() {
            let id = self.font.glyph_id(c);
            if let Some(&(last, _)) = out.last() {
                pen += self.kerns.get(&(last, id)).copied().unwrap_or(0) as f64;
            }
            out.push((id, pen));
            pen += self.font.h_advance_unscaled(id) as f64;
        }
        (out, pen)
    }

    /// `measureText(text).width` at `px`.
    pub fn width(&self, text: &str, px: f64) -> f64 {
        let mut pen = 0.0;
        let mut last: Option<GlyphId> = None;
        for c in text.chars() {
            let id = self.font.glyph_id(c);
            if let Some(prev) = last {
                pen += self.kerns.get(&(prev, id)).copied().unwrap_or(0) as f64;
            }
            pen += self.font.h_advance_unscaled(id) as f64;
            last = Some(id);
        }
        pen * px / self.upem
    }

    /// The ascent and descent (positive) at `px`.
    fn metrics(&self, px: f64) -> (f64, f64) {
        let k = px / self.upem;
        (
            self.font.ascent_unscaled() as f64 * k,
            -self.font.descent_unscaled() as f64 * k,
        )
    }

    /// The outlines of `text` with its baseline's left end at (x, y), `px` CSS px per em, `scale` device px per CSS
    /// px, as a path in device px.
    fn path(&self, text: &str, x: f64, y: f64, px: f64, ts: Transform) -> Option<Path> {
        let k = px / self.upem;
        let mut pb = PathBuilder::new();
        for (id, start) in self.set(text).0 {
            let pen = x + start * k;
            if let Some(o) = self.font.outline(id) {
                let at = |p: ab_glyph::Point| {
                    let mut q =
                        Point::from_xy((pen + p.x as f64 * k) as f32, (y - p.y as f64 * k) as f32);
                    ts.map_point(&mut q);
                    q
                };
                let mut last: Option<Point> = None;
                for curve in &o.curves {
                    let (start, end) = match curve {
                        OutlineCurve::Line(a, b) => (*a, *b),
                        OutlineCurve::Quad(a, _, b) => (*a, *b),
                        OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
                    };
                    let s = at(start);
                    if last.is_none_or(|l| (l.x - s.x).abs() > 1e-4 || (l.y - s.y).abs() > 1e-4) {
                        if last.is_some() {
                            pb.close();
                        }
                        pb.move_to(s.x, s.y);
                    }
                    match curve {
                        OutlineCurve::Line(_, b) => {
                            let b = at(*b);
                            pb.line_to(b.x, b.y);
                        }
                        OutlineCurve::Quad(_, c1, b) => {
                            let (c1, b) = (at(*c1), at(*b));
                            pb.quad_to(c1.x, c1.y, b.x, b.y);
                        }
                        OutlineCurve::Cubic(_, c1, c2, b) => {
                            let (c1, c2, b) = (at(*c1), at(*c2), at(*b));
                            pb.cubic_to(c1.x, c1.y, c2.x, c2.y, b.x, b.y);
                        }
                    }
                    last = Some(at(end));
                }
                if last.is_some() {
                    pb.close();
                }
            }
        }
        pb.finish()
    }
}

/// The face's kerning pairs (its GPOS `kern` feature; `ab_glyph` reads only the old `kern` table, which these faces
/// do not have) among the letters, figures and signs the map is lettered in.
fn kerning(font: &FontVec) -> HashMap<(GlyphId, GlyphId), i16> {
    use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
    let mut out = HashMap::new();
    let Some(gpos) = ttf_parser::Face::parse(font.as_slice(), 0)
        .ok()
        .and_then(|f| f.tables().gpos)
    else {
        return out;
    };
    let Some(kern) = gpos.features.find(ttf_parser::Tag::from_bytes(b"kern")) else {
        return out;
    };
    let pairs: Vec<PairAdjustment> = kern
        .lookup_indices
        .into_iter()
        .filter_map(|i| gpos.lookups.get(i))
        .flat_map(|l| l.subtables.into_iter::<PositioningSubtable>())
        .filter_map(|s| match s {
            PositioningSubtable::Pair(p) => Some(p),
            _ => None,
        })
        .collect();
    let glyphs: Vec<GlyphId> = (' '..='\u{ff}')
        .chain(['\u{2212}'])
        .map(|c| font.glyph_id(c))
        .filter(|g| g.0 != 0)
        .collect();
    for &a in &glyphs {
        for &b in &glyphs {
            let (first, second) = (ttf_parser::GlyphId(a.0), ttf_parser::GlyphId(b.0));
            // The first subtable that speaks of the pair settles it.
            let found = pairs.iter().find_map(|p| {
                let at = p.coverage().get(first)?;
                match p {
                    PairAdjustment::Format1 { sets, .. } => sets.get(at)?.get(second),
                    PairAdjustment::Format2 {
                        classes, matrix, ..
                    } => matrix.get((classes.0.get(first), classes.1.get(second))),
                }
            });
            if let Some((v, _)) = found
                && v.x_advance != 0
            {
                out.insert((a, b), v.x_advance);
            }
        }
    }
    out
}

/// The two faces the pieces are lettered in: Cormorant 700 (`FONTS.atlas.display`) and Libre Franklin 700
/// (`FONTS.atlas.sans`).
pub struct Faces {
    pub display: Face,
    pub sans: Face,
}

/// Where a line of text sits on its `y` (`textBaseline`).
#[derive(Clone, Copy, PartialEq)]
pub enum Baseline {
    Alphabetic,
    Middle,
}

/// Where a line of text sits on its `x` (`textAlign`).
#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
}

/// A canvas in CSS px: `origin` is the device pixel CSS (0, 0) falls on, `dpr` device px per CSS px.
pub struct Pen {
    pub pm: Pixmap,
    pub origin: (f64, f64),
    pub dpr: f64,
}

pub fn circle(cx: f64, cy: f64, r: f64) -> Option<Path> {
    ellipse(cx, cy, r, r)
}

pub fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Option<Path> {
    if rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    PathBuilder::from_oval(Rect::from_xywh(
        (cx - rx) as f32,
        (cy - ry) as f32,
        (2.0 * rx) as f32,
        (2.0 * ry) as f32,
    )?)
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Option<Path> {
    Some(PathBuilder::from_rect(Rect::from_xywh(
        x as f32, y as f32, w as f32, h as f32,
    )?))
}

/// An open elliptical arc from `a0` to `a1` radians (clockwise on screen), as `ctx.ellipse(..., a0, a1)`.
pub fn arc(cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let n = (((a1 - a0).abs() / std::f64::consts::TAU) * 96.0)
        .ceil()
        .max(4.0) as usize;
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f64 / n as f64;
        let (x, y) = ((cx + rx * a.cos()) as f32, (cy + ry * a.sin()) as f32);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.finish()
}

/// `ctx.roundRect(x, y, w, h, r)`.
pub fn round_rect(x: f64, y: f64, w: f64, h: f64, r: f64) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0) as f32;
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    // A quarter circle's cubic handle.
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// A closed polygon.
pub fn polygon(pts: &[(f64, f64)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(x as f32, y as f32);
        } else {
            pb.line_to(x as f32, y as f32);
        }
    }
    pb.close();
    pb.finish()
}

/// An SVG path's `M`, `L`, `H`, `V`, `Q` and `Z` commands (absolute), as the rank badges are written.
pub fn svg_path(d: &str) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let toks: Vec<&str> = d.split_whitespace().collect();
    let mut i = 0;
    let (mut x, mut y) = (0f32, 0f32);
    let num = |s: &str| s.parse::<f32>().unwrap_or(0.0);
    while i < toks.len() {
        let t = toks[i];
        let (cmd, rest) = t.split_at(1);
        let mut args: Vec<f32> = Vec::new();
        if !rest.is_empty() {
            args.push(num(rest));
        }
        let need = match cmd {
            "M" | "L" => 2,
            "H" | "V" => 1,
            "Q" => 4,
            _ => 0,
        };
        while args.len() < need {
            i += 1;
            args.push(num(toks[i]));
        }
        match cmd {
            "M" => {
                (x, y) = (args[0], args[1]);
                pb.move_to(x, y);
            }
            "L" => {
                (x, y) = (args[0], args[1]);
                pb.line_to(x, y);
            }
            "H" => {
                x = args[0];
                pb.line_to(x, y);
            }
            "V" => {
                y = args[0];
                pb.line_to(x, y);
            }
            "Q" => {
                pb.quad_to(args[0], args[1], args[2], args[3]);
                (x, y) = (args[2], args[3]);
            }
            "Z" => pb.close(),
            _ => {}
        }
        i += 1;
    }
    pb.finish()
}

/// Maximum single side (device px) of an offscreen [`Pen`] canvas.
pub(crate) const MAX_PEN_DIM: u32 = 16_384;
/// Maximum pixel area (`w * h`) of an offscreen [`Pen`] canvas (256 MiB RGBA), matching
/// `8192 * 8192` for square canvases while letting wide/thin sprites (such as campaign arrows at
/// max zoom) paint completely without clipping.
pub(crate) const MAX_PEN_PIXELS: u64 = 64 * 1024 * 1024;

impl Pen {
    /// Unclamped device-pixel canvas layout `(ox, oy, w, h, dpr)` for CSS bounds `x0..x1`,
    /// `y0..y1` at `dpr`.
    pub(crate) fn canvas_layout(
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        dpr: f64,
    ) -> (f64, f64, u64, u64, f64) {
        let dpr = if dpr.is_finite() && dpr > 0.0 {
            dpr
        } else {
            1.0
        };
        let finite_origin = |v: f64| {
            if v.is_finite() && v > 0.0 && v <= 1e9 {
                v
            } else {
                0.0
            }
        };
        let ox = finite_origin((-x0 * dpr).ceil());
        let oy = finite_origin((-y0 * dpr).ceil());
        let dim = |v: f64| -> u64 {
            if !v.is_finite() || v <= 1.0 {
                1
            } else if v >= u64::MAX as f64 {
                u64::MAX
            } else {
                v as u64
            }
        };
        let w = dim((ox + x1 * dpr).ceil());
        let h = dim((oy + y1 * dpr).ceil());
        (ox, oy, w, h, dpr)
    }

    /// A canvas covering CSS `x0..x1`, `y0..y1` around the origin, at `dpr`. The origin falls on a whole device
    /// pixel, so a piece drawn at a whole device pixel lands where the web's does.
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64, dpr: f64) -> Pen {
        let (ox, oy, raw_w, raw_h, dpr) = Self::canvas_layout(x0, y0, x1, y1, dpr);
        let mut w = raw_w.min(u64::from(MAX_PEN_DIM)) as u32;
        let mut h = raw_h.min(u64::from(MAX_PEN_DIM)) as u32;
        let pixels = u64::from(w) * u64::from(h);
        if pixels > MAX_PEN_PIXELS {
            let scale = (MAX_PEN_PIXELS as f64 / pixels as f64).sqrt();
            w = ((w as f64 * scale).floor() as u32).max(1);
            h = ((h as f64 * scale).floor() as u32).max(1);
        }
        Pen {
            pm: Pixmap::new(w, h).expect("piece size"),
            origin: (ox, oy),
            dpr,
        }
    }

    /// CSS px to device px.
    pub fn ts(&self) -> Transform {
        Transform::from_row(
            self.dpr as f32,
            0.0,
            0.0,
            self.dpr as f32,
            self.origin.0 as f32,
            self.origin.1 as f32,
        )
    }

    pub fn fill(&mut self, path: Option<Path>, ink: Ink) {
        self.fill_with(path, ink, Transform::identity(), BlendMode::SourceOver);
    }

    pub fn fill_with(&mut self, path: Option<Path>, ink: Ink, local: Transform, blend: BlendMode) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color(ink.color());
        paint.anti_alias = true;
        paint.blend_mode = blend;
        let ts = self.ts().pre_concat(local);
        self.pm
            .fill_path(&path, &paint, FillRule::Winding, ts, None);
    }

    pub fn stroke(&mut self, path: Option<Path>, ink: Ink, width: f64) {
        self.stroke_dashed(path, ink, width, None, LineJoin::Miter, LineCap::Butt);
    }

    pub fn stroke_dashed(
        &mut self,
        path: Option<Path>,
        ink: Ink,
        width: f64,
        dash: Option<&[f32]>,
        join: LineJoin,
        cap: LineCap,
    ) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color(ink.color());
        paint.anti_alias = true;
        let stroke = Stroke {
            width: width as f32,
            line_join: join,
            line_cap: cap,
            dash: dash.and_then(|d| StrokeDash::new(d.to_vec(), 0.0)),
            ..Default::default()
        };
        self.pm.stroke_path(&path, &paint, &stroke, self.ts(), None);
    }

    /// A circle filled with a radial gradient of `stops` (offset, ink) about its centre, drawn under `local`.
    pub fn radial(&mut self, r: f64, stops: &[(f32, Ink)], local: Transform) {
        let Some(path) = circle(0.0, 0.0, r) else {
            return;
        };
        let stops = stops
            .iter()
            .map(|&(o, ink)| GradientStop::new(o, ink.color()))
            .collect();
        let Some(shader) = RadialGradient::new(
            Point::from_xy(0.0, 0.0),
            0.0,
            Point::from_xy(0.0, 0.0),
            r as f32,
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Default::default()
        };
        self.pm.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            self.ts().pre_concat(local),
            None,
        );
    }

    /// `drawImage(sp, x, y, w, h)` (CSS px) at `alpha`, as Chromium shrinks: from the nearest mip level.
    pub fn image(&mut self, sp: &Sprite, x: f64, y: f64, w: f64, h: f64, alpha: f32) {
        let d = self.dpr;
        let (ox, oy) = self.origin;
        let (pw, ph) = (self.pm.width() as usize, self.pm.height() as usize);
        let mut c = Canvas {
            data: self.pm.data_mut(),
            w: pw,
            y0: 0,
            h: ph,
        };
        c.draw(
            sp,
            (0.0, sp.h as f64),
            ox + x * d,
            oy + y * d,
            w * d,
            h * d,
            alpha,
            false,
        );
    }

    /// `drawImage(canvas, x, y, w, h)` of another device-px canvas, bilinear.
    pub fn pixmap(&mut self, pm: &Pixmap, x: f64, y: f64, w: f64, h: f64) {
        let ts = self.ts().pre_concat(Transform::from_row(
            (w / pm.width() as f64) as f32,
            0.0,
            0.0,
            (h / pm.height() as f64) as f32,
            x as f32,
            y as f32,
        ));
        self.pm.draw_pixmap(
            0,
            0,
            pm.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            ts,
            None,
        );
    }

    /// `fillText` in `face` at `px`; `halo` strokes it first (`strokeText`, round joins) in that ink and width.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        face: &Face,
        text: &str,
        x: f64,
        y: f64,
        px: f64,
        align: Align,
        base: Baseline,
        ink: Ink,
        halo: Option<(Ink, f64)>,
    ) {
        let x = match align {
            Align::Left => x,
            Align::Center => x - face.width(text, px) / 2.0,
        };
        let y = match base {
            Baseline::Alphabetic => y,
            Baseline::Middle => {
                let (a, d) = face.metrics(px);
                // As Chromium does: the middle of the em box, the ascent and descent scaled to fill one em.
                y + px * (a - d) / (a + d) / 2.0
            }
        };
        let Some(path) = face.path(text, x, y, px, self.ts()) else {
            return;
        };
        if let Some((h, w)) = halo {
            let mut paint = Paint::default();
            paint.set_color(h.color());
            paint.anti_alias = true;
            let stroke = Stroke {
                width: (w * self.dpr) as f32,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            self.pm
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
        let mut paint = Paint::default();
        paint.set_color(ink.color());
        paint.anti_alias = true;
        self.pm.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    /// The finished piece with the transparent margin cut away (one clear pixel kept on every side, so a GPU
    /// sampler never reads past its edge), and where the origin falls in it.
    pub fn finish(self) -> (Arc<Pixmap>, (f64, f64)) {
        let (w, h) = (self.pm.width() as usize, self.pm.height() as usize);
        let data = self.pm.data();
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
        for (y, row) in data.chunks_exact(4 * w).enumerate() {
            let pixels = row.as_chunks::<4>().0;
            let Some(first) = pixels.iter().position(|p| p[3] != 0) else {
                continue;
            };
            let last = pixels.iter().rposition(|p| p[3] != 0).unwrap_or(first);
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
            y0 = y0.min(y);
            y1 = y + 1;
        }
        if x0 >= x1 {
            return (Arc::new(Pixmap::new(1, 1).expect("1px")), (0.0, 0.0));
        }
        let (cx0, cy0) = (x0.saturating_sub(1), y0.saturating_sub(1));
        let (cw, ch) = (x1 + 1 - cx0, y1 + 1 - cy0);
        let mut out = Pixmap::new(cw as u32, ch as u32).expect("piece");
        let od = out.data_mut();
        for y in y0..y1 {
            let src = &data[4 * (y * w + x0)..4 * (y * w + x1)];
            let at = 4 * ((y - cy0) * cw + (x0 - cx0));
            od[at..at + src.len()].copy_from_slice(src);
        }
        (
            Arc::new(out),
            (self.origin.0 - cx0 as f64, self.origin.1 - cy0 as f64),
        )
    }

    /// Finish a `(tile_w + 2) x (tile_h + 2)` scratch tile whose owned non-overlapping interior
    /// is `[1..w - 1) x [1..h - 1)` and whose 1 px outer ring holds painted neighboring texels for
    /// seamless bilinear filtering across internal tile joins.
    ///
    /// Clears any border in `clear_edges` (`[left, top, right, bottom]`, set on exterior edges of
    /// the full virtual canvas) so the full sprite always keeps a transparent outer rim. Trims
    /// away empty margins while keeping a 1 px gutter around the returned owned interior
    /// `(ix0, iy0, ix1, iy1)` (in scratch-pixmap coordinates, within `1..w - 1` and `1..h - 1`),
    /// returning `None` when no owned pixel can sample a non-zero texel. Keeps `self.pm` reusable.
    pub(crate) fn finish_tile(
        &mut self,
        clear_edges: [bool; 4],
    ) -> Option<(Pixmap, (u32, u32, u32, u32))> {
        let (w, h) = (self.pm.width() as usize, self.pm.height() as usize);
        if w < 3 || h < 3 {
            return None;
        }
        {
            let data = self.pm.data_mut();
            if clear_edges[0] {
                for y in 0..h {
                    let i = 4 * (y * w);
                    data[i..i + 4].fill(0);
                }
            }
            if clear_edges[1] {
                data[0..4 * w].fill(0);
            }
            if clear_edges[2] {
                for y in 0..h {
                    let i = 4 * (y * w + (w - 1));
                    data[i..i + 4].fill(0);
                }
            }
            if clear_edges[3] {
                data[4 * ((h - 1) * w)..4 * (h * w)].fill(0);
            }
        }
        let data = self.pm.data();
        let (mut nz_x0, mut nz_y0, mut nz_x1, mut nz_y1) = (w, h, 0usize, 0usize);
        for (y, row) in data.chunks_exact(4 * w).enumerate() {
            let pixels = row.as_chunks::<4>().0;
            let Some(first) = pixels.iter().position(|p| p[3] != 0) else {
                continue;
            };
            let last = pixels.iter().rposition(|p| p[3] != 0).unwrap_or(first);
            nz_x0 = nz_x0.min(first);
            nz_x1 = nz_x1.max(last + 1);
            nz_y0 = nz_y0.min(y);
            nz_y1 = y + 1;
        }
        if nz_x0 >= nz_x1 {
            return None;
        }
        // Keep every owned interior pixel within 1 px of any non-zero texel so both internal
        // tile joins and the outer 0.5 px bilinear AA fringe match a single continuous canvas.
        let ix0 = nz_x0.saturating_sub(1).max(1);
        let iy0 = nz_y0.saturating_sub(1).max(1);
        let ix1 = (nz_x1 + 1).min(w - 1);
        let iy1 = (nz_y1 + 1).min(h - 1);
        if ix0 >= ix1 || iy0 >= iy1 {
            return None;
        }
        let out_w = (ix1 - ix0) + 2;
        let out_h = (iy1 - iy0) + 2;
        let mut out = Pixmap::new(out_w as u32, out_h as u32).expect("piece");
        let od = out.data_mut();
        let src_x0 = ix0 - 1;
        let src_y0 = iy0 - 1;
        for y in 0..out_h {
            let sy = src_y0 + y;
            let src = &data[4 * (sy * w + src_x0)..4 * (sy * w + src_x0 + out_w)];
            let dst = &mut od[4 * (y * out_w)..4 * ((y + 1) * out_w)];
            dst.copy_from_slice(src);
        }
        Some((out, (ix0 as u32, iy0 as u32, ix1 as u32, iy1 as u32)))
    }
}

#[cfg(test)]
mod tests {
    /// The widths are Chromium's `measureText` in the same faces (px, with its default kerning).
    #[test]
    fn text_is_as_wide_as_the_browser_sets_it() {
        let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/public/terrain");
        let art = super::super::PieceArt::locate(std::path::Path::new(art));
        let faces = art.faces.unwrap();
        for (face, text, px, web) in [
            (&faces.sans, "Destroyed", 18.0, 89.945),
            (&faces.sans, "Shot down", 12.0, 61.020),
            (&faces.sans, "\u{2212}24", 12.0, 22.992),
            (&faces.display, "Destroyed", 18.0, 71.910),
        ] {
            let ours = face.width(text, px);
            assert!((ours - web).abs() < 0.01, "{text}: {ours}, the web {web}");
        }
    }

    #[test]
    fn pen_new_handles_non_finite_and_oversized_bounds() {
        use super::{MAX_PEN_DIM, MAX_PEN_PIXELS, Pen};

        for (x0, y0, x1, y1, dpr) in [
            (0.0, 0.0, f64::NAN, 1.0, 1.0),
            (0.0, 0.0, 1.0, f64::NAN, 1.0),
            (f64::NAN, 0.0, 1.0, 1.0, 1.0),
            (0.0, f64::NAN, 1.0, 1.0, 1.0),
            (f64::NEG_INFINITY, 0.0, 1.0, 1.0, 1.0),
            (0.0, f64::NEG_INFINITY, 1.0, 1.0, 1.0),
            (0.0, 0.0, f64::INFINITY, 1.0, 1.0),
            (0.0, 0.0, 1.0, f64::INFINITY, 1.0),
            (0.0, 0.0, 10.0, 10.0, f64::NAN),
            (0.0, 0.0, 10.0, 10.0, f64::INFINITY),
            (0.0, 0.0, 10.0, 10.0, 0.0),
            (0.0, 0.0, 10.0, 10.0, -2.0),
        ] {
            let pen = Pen::new(x0, y0, x1, y1, dpr);
            assert!(pen.pm.width() >= 1 && pen.pm.height() >= 1);
            assert!(pen.origin.0.is_finite() && pen.origin.1.is_finite());
            assert!(pen.dpr.is_finite() && pen.dpr > 0.0);
        }

        let wide = Pen::new(-20.0, -100.0, 4200.0, 100.0, 2.0);
        assert_eq!(wide.pm.width(), 8440);
        assert_eq!(wide.pm.height(), 400);

        let huge = Pen::new(0.0, 0.0, 50_000.0, 50_000.0, 1.0);
        assert!(huge.pm.width() <= MAX_PEN_DIM && huge.pm.height() <= MAX_PEN_DIM);
        assert!(u64::from(huge.pm.width()) * u64::from(huge.pm.height()) <= MAX_PEN_PIXELS);
    }
}
