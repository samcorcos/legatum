//! The world map (the phone's minimap): the whole map at small scale from the viewer's knowledge only, as the web
//! draws it (`app/src/map/minimapView.ts`: `minimapLayout`, `drawMinimapBase`, `drawMinimapOverlay`). Unexplored
//! tiles stay blank, remembered ones are dimmed, foreign units show only where the viewer sees now. Painted on the
//! CPU into one image; the base (terrain, fog and borders) is kept until the view changes, and the marks (units,
//! cities, goal cities, scouts, then the alarm rings and the map's view) are drawn over a copy of it.

use std::sync::Arc;

use legatum_core::hex::{DIRECTIONS, Hex};
use legatum_core::types::{Automation, CityId, Terrain, UnitKind};
use legatum_core::view::PlayerView;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Rect, Stroke, StrokeDash, Transform};

pub use tiny_skia::Pixmap;

use crate::geom::HEX_SIZE;
use crate::palette::Rgba;
use crate::scene::Owners;

const SQRT3: f32 = 1.732_050_8;

/// The minimap's ink (`INK` in `app/src/map/Minimap.tsx`): outlines for contrast on any terrain.
pub const DARK: Rgba = crate::palette::hex(0x2b2419);
pub const LIGHT: Rgba = crate::palette::hex(0xfffaf0);
/// The alarm rings: a city under attack, and an army closing on one.
pub const ATTACK: Rgba = crate::palette::hex(0xc1271b);
pub const APPROACH: Rgba = crate::palette::hex(0xb8651d);
/// The house gilt (`CAPITAL_GILT`): goal cities.
pub const GILT: Rgba = crate::palette::hex(0xc9a227);

/// How the whole map fits the box (TS `MinimapLayout`): world px to CSS px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub scale: f32,
    pub min_x: f32,
    pub min_y: f32,
    /// The minimap's size in CSS px (the map's aspect ratio, inside the box).
    pub w: f32,
    pub h: f32,
}

impl Layout {
    /// TS `minimapLayout`: fit the map's tile area (half a hex of margin) into `max_w` x `max_h` CSS px.
    pub fn fit(width: i32, height: i32, max_w: f32, max_h: f32) -> Layout {
        let hw = HEX_SIZE * SQRT3;
        let (min_x, min_y) = (-HEX_SIZE, -HEX_SIZE);
        let max_x = hw * (width.max(1) as f32 - 0.5) + HEX_SIZE;
        let max_y = HEX_SIZE * 1.5 * (height.max(1) as f32 - 1.0) + HEX_SIZE;
        let (ww, wh) = (max_x - min_x, max_y - min_y);
        let max_w = if max_w.is_finite() {
            max_w.max(0.0)
        } else {
            0.0
        };
        let max_h = if max_h.is_finite() {
            max_h.max(0.0)
        } else {
            0.0
        };
        let scale = (max_w / ww).min(max_h / wh);
        Layout {
            scale,
            min_x,
            min_y,
            w: (ww * scale).round(),
            h: (wh * scale).round(),
        }
    }

    pub fn to_mini(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.min_x) * self.scale, (y - self.min_y) * self.scale)
    }

    /// TS `miniToWorld`, the point clamped to the minimap first (as the web's pointer handler does).
    pub fn to_world(&self, mx: f32, my: f32) -> [f32; 2] {
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return [self.min_x, self.min_y];
        }
        let mx = if mx.is_finite() {
            mx.clamp(0.0, self.w)
        } else {
            0.0
        };
        let my = if my.is_finite() {
            my.clamp(0.0, self.h)
        } else {
            0.0
        };
        [mx / self.scale + self.min_x, my / self.scale + self.min_y]
    }
}

/// TS `hexToPixel` at `HEX_SIZE`.
fn pixel(h: Hex) -> (f32, f32) {
    (
        HEX_SIZE * SQRT3 * (h.q as f32 + h.r as f32 / 2.0),
        HEX_SIZE * 1.5 * h.r as f32,
    )
}

/// TS `mixHexColors`: each channel mixed and rounded.
fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let c = |i: usize| (a[i] as f32 * (1.0 - k) + b[i] as f32 * k).round() as u8;
    [c(0), c(1), c(2), 255]
}

/// `MAP_STYLES.atlas.pal`.
fn pal(t: Terrain) -> Rgba {
    crate::palette::terrain(t)
}

fn paint(c: Rgba, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], (c[3] as f32 * alpha).round() as u8);
    p.anti_alias = true;
    p
}

/// TS `traceCanvasHex`: corners at 60i - 30 degrees.
fn hex_path(cx: f32, cy: f32, r: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for i in 0..6 {
        let a = (60.0 * i as f32 - 30.0).to_radians();
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

fn corner(cx: f32, cy: f32, r: f32, i: usize) -> (f32, f32) {
    let a = (60.0 * i as f32 - 30.0).to_radians();
    (cx + r * a.cos(), cy + r * a.sin())
}

/// TS `edgeCorners`: the corners bounding the edge toward neighbour `dir`.
fn edge_corners(dir: usize) -> (usize, usize) {
    let facing = [0, -60, -120, 180, 120, 60][dir];
    let c0 = ((facing / 60 + 6) % 6) as usize;
    (c0, (c0 + 1) % 6)
}

fn stroke(width: f32, dash: Option<Vec<f32>>) -> Stroke {
    Stroke {
        width,
        dash: dash.and_then(|d| StrokeDash::new(d, 0.0)),
        ..Stroke::default()
    }
}

/// What the marks layer needs besides the view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MiniMarks {
    /// Own cities under attack (red) or with an army closing (amber, dashed).
    pub alarms: Vec<(CityId, bool)>,
    /// The main map's view in world px: centre x, y, then width and height.
    pub viewport: Option<[f32; 4]>,
}

/// The minimap of one view at one size: the base is painted once, the marks over a copy of it.
pub struct Minimap {
    pub layout: Layout,
    dpr: f32,
    base: Arc<Pixmap>,
    view: Arc<PlayerView>,
}

impl Minimap {
    /// Paint the base of `view` fitted into `max_w` x `max_h` CSS px at `dpr` device px per CSS px. None if the
    /// image would be empty.
    pub fn new(view: Arc<PlayerView>, max_w: f32, max_h: f32, dpr: f32) -> Option<Minimap> {
        if !dpr.is_finite()
            || dpr <= 0.0
            || !max_w.is_finite()
            || !max_h.is_finite()
            || max_w <= 0.0
            || max_h <= 0.0
        {
            return None;
        }
        let layout = Layout::fit(view.width, view.height, max_w, max_h);
        let (pw, ph) = (
            (layout.w * dpr).round() as u32,
            (layout.h * dpr).round() as u32,
        );
        let mut base = Pixmap::new(pw, ph)?;
        let owners = Owners::of(&view);
        paint_base(&mut base, &view, &layout, dpr, &owners);
        paint_view_marks(&mut base, &view, &layout, dpr, &owners);
        Some(Minimap {
            layout,
            dpr,
            base: Arc::new(base),
            view,
        })
    }

    /// Whether this minimap was painted from `view` at this size.
    pub fn is_for(&self, view: &Arc<PlayerView>, max_w: f32, max_h: f32, dpr: f32) -> bool {
        Arc::ptr_eq(&self.view, view)
            && self.dpr == dpr
            && self.layout == Layout::fit(view.width, view.height, max_w, max_h)
    }

    /// The finished image: the base with the marks over it (premultiplied RGBA, device px).
    pub fn draw(&self, marks: &MiniMarks) -> Pixmap {
        let mut out = (*self.base).clone();
        paint_dynamic_marks(&mut out, &self.view, &self.layout, self.dpr, marks);
        out
    }
}

fn tile_at(view: &PlayerView, h: Hex) -> Option<&legatum_core::view::TileView> {
    let (c, r) = h.to_offset();
    if c < 0 || r < 0 || c >= view.width || r >= view.height {
        return None;
    }
    view.tiles.get((r * view.width + c) as usize)
}

/// TS `drawMinimapBase`: terrain, fog and territory.
fn paint_base(pm: &mut Pixmap, view: &PlayerView, l: &Layout, dpr: f32, owners: &Owners) {
    let t = Transform::from_scale(dpr, dpr);
    // Unexplored: the look's blank-map colour, a shade deeper so the minimap reads apart from its panel.
    let blank = mix(
        crate::palette::UNEXPLORED,
        crate::palette::hex(0x6b5a3a),
        0.12,
    );
    if let Some(rect) = Rect::from_xywh(0.0, 0.0, l.w, l.h) {
        pm.fill_rect(rect, &paint(blank, 1.0), t, None);
    }
    let r = HEX_SIZE * l.scale;
    let fog_tint = crate::palette::hex(0xf5eedb);
    let tiles: Vec<(Hex, Terrain, bool, Option<legatum_core::PlayerId>)> = view
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, tile)| {
            let terrain = tile.terrain.filter(|_| tile.explored)?;
            let w = view.width.max(1) as usize;
            let h = Hex::from_offset((i % w) as i32, (i / w) as i32);
            Some((h, terrain, !tile.visible, tile.owner))
        })
        .collect();
    // Atlas's pastel palette is deepened a little so small hexes still read against the paper. Slightly oversized
    // hexes hide hairline seams between neighbours.
    for &(h, terrain, dim, _) in &tiles {
        let own = mix(pal(terrain), crate::palette::hex(0x4a3920), 0.14);
        let fill = if dim { mix(own, fog_tint, 0.34) } else { own };
        let (x, y) = pixel(h);
        let (x, y) = l.to_mini(x, y);
        if let Some(p) = hex_path(x, y, r + 0.35) {
            pm.fill_path(&p, &paint(fill, 1.0), FillRule::Winding, t, None);
        }
    }
    // Territory: a wash in the owner's colour, then a solid edge where the owner changes.
    for &(h, _, dim, owner) in &tiles {
        let Some(owner) = owner else { continue };
        let (x, y) = pixel(h);
        let (x, y) = l.to_mini(x, y);
        if let Some(p) = hex_path(x, y, r + 0.35) {
            let a = if dim { 0.3 } else { 0.42 };
            pm.fill_path(
                &p,
                &paint(owners.color(owner), a),
                FillRule::Winding,
                t,
                None,
            );
        }
    }
    let mut edge = stroke((r * 0.42).max(1.1), None);
    edge.line_cap = LineCap::Round;
    for &(h, _, _, owner) in &tiles {
        let Some(owner) = owner else { continue };
        let (x, y) = pixel(h);
        let (x, y) = l.to_mini(x, y);
        let mut pb = PathBuilder::new();
        for (d, dir) in DIRECTIONS.iter().enumerate() {
            let n = tile_at(view, Hex::new(h.q + dir.q, h.r + dir.r));
            if n.is_some_and(|n| n.explored && n.owner == Some(owner)) {
                continue;
            }
            let (a, b) = edge_corners(d);
            let (ax, ay) = corner(x, y, r * 0.86, a);
            let (bx, by) = corner(x, y, r * 0.86, b);
            pb.move_to(ax, ay);
            pb.line_to(bx, by);
        }
        if let Some(p) = pb.finish() {
            pm.stroke_path(&p, &paint(owners.color(owner), 1.0), &edge, t, None);
        }
    }
}

fn circle(x: f32, y: f32, r: f32) -> Option<tiny_skia::Path> {
    PathBuilder::from_circle(x, y, r)
}

fn rect_path(x: f32, y: f32, w: f32, h: f32) -> Option<tiny_skia::Path> {
    Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect)
}

/// Static view marks (units, cities, capitals, goal cities, scouts): baked once into [`Minimap::base`] since they
/// depend only on `view`, not on per-frame camera/alarm [`MiniMarks`].
fn paint_view_marks(pm: &mut Pixmap, view: &PlayerView, l: &Layout, dpr: f32, owners: &Owners) {
    let t = Transform::from_scale(dpr, dpr);
    let at = |h: Hex| {
        let (x, y) = pixel(h);
        l.to_mini(x, y)
    };
    let dot = |pm: &mut Pixmap, x: f32, y: f32, radius: f32, fill: Rgba, line: Rgba, width: f32| {
        if let Some(p) = circle(x, y, radius) {
            pm.fill_path(&p, &paint(fill, 1.0), FillRule::Winding, t, None);
            pm.stroke_path(&p, &paint(line, 1.0), &stroke(width, None), t, None);
        }
    };
    let me = view.me;
    let visible = |h: Hex| tile_at(view, h).is_some_and(|t| t.visible);
    let explored = |h: Hex| tile_at(view, h).is_some_and(|t| t.explored);
    // TS `minimapUnits`: your own units, and others' on tiles in sight now.
    let units: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == me || visible(u.pos))
        .collect();
    let scout = |u: &legatum_core::view::UnitView| {
        u.owner == me && (u.kind == UnitKind::Scout || u.automation == Some(Automation::Explore))
    };
    // Foreign units first, then own units, then cities on top, then your scouts above all.
    for u in units.iter().filter(|u| u.owner != me) {
        let (x, y) = at(u.pos);
        dot(pm, x, y, 2.2, owners.color(u.owner), DARK, 1.0);
    }
    for u in units.iter().filter(|u| u.owner == me && !scout(u)) {
        let (x, y) = at(u.pos);
        dot(pm, x, y, 2.8, owners.color(u.owner), LIGHT, 1.3);
    }
    let me_player = view.players.iter().find(|p| p.id == me);
    let known: Vec<_> = view.cities.iter().filter(|c| explored(c.pos)).collect();
    for c in &known {
        let (x, y) = at(c.pos);
        let capital = c.original_capital;
        let size = if capital { 4.6 } else { 3.6 };
        // Cities are squares, so they never read as units; capitals carry a frame.
        if let Some(p) = rect_path(x - size, y - size, size * 2.0, size * 2.0) {
            pm.fill_path(
                &p,
                &paint(owners.color(c.owner), 1.0),
                FillRule::Winding,
                t,
                None,
            );
            pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(1.4, None), t, None);
        }
        if capital {
            // The frame wears the founder's colour over a dark rule; dashed once you have scored it.
            let founder = c.original_capital_of.unwrap_or(c.owner);
            let scored =
                me_player.is_some_and(|p| p.capitals_taken.iter().any(|(id, _)| *id == c.id));
            let f = size + 2.2;
            if let Some(p) = rect_path(x - f, y - f, f * 2.0, f * 2.0) {
                let under = if scored { 4.0 } else { 3.2 };
                pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(under, None), t, None);
                let (width, dash) = if scored {
                    (2.4, Some(vec![3.4, 2.4]))
                } else {
                    (1.6, None)
                };
                pm.stroke_path(
                    &p,
                    &paint(owners.color(founder), 1.0),
                    &stroke(width, dash),
                    t,
                    None,
                );
            }
        }
    }
    // Rome's Colonia and Egypt's tomb: public wherever they stand, a gilt ring round the holder's square.
    for g in view.colonias.iter().chain(view.royal_tombs.iter()) {
        let (x, y) = at(g.at);
        if !known.iter().any(|c| c.id == g.city)
            && let Some(p) = rect_path(x - 3.6, y - 3.6, 7.2, 7.2)
        {
            pm.fill_path(
                &p,
                &paint(owners.color(g.holder), 1.0),
                FillRule::Winding,
                t,
                None,
            );
            pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(1.4, None), t, None);
        }
        if let Some(p) = circle(x, y, 7.4) {
            pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(3.4, None), t, None);
            pm.stroke_path(&p, &paint(GILT, 1.0), &stroke(1.8, None), t, None);
        }
    }
    for u in units.iter().filter(|u| scout(u)) {
        let (x, y) = at(u.pos);
        // A diamond in white with the owner's rim: the one shape to look for.
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - 4.4);
        pb.line_to(x + 4.4, y);
        pb.line_to(x, y + 4.4);
        pb.line_to(x - 4.4, y);
        pb.close();
        if let Some(p) = pb.finish() {
            pm.fill_path(&p, &paint(LIGHT, 1.0), FillRule::Winding, t, None);
            pm.stroke_path(
                &p,
                &paint(owners.color(u.owner), 1.0),
                &stroke(1.8, None),
                t,
                None,
            );
            pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(0.8, None), t, None);
        }
    }
}

/// Dynamic per-frame minimap overlay (alarm rings and viewport box).
fn paint_dynamic_marks(
    pm: &mut Pixmap,
    view: &PlayerView,
    l: &Layout,
    dpr: f32,
    marks: &MiniMarks,
) {
    let t = Transform::from_scale(dpr, dpr);
    let at = |h: Hex| {
        let (x, y) = pixel(h);
        l.to_mini(x, y)
    };
    let explored = |h: Hex| tile_at(view, h).is_some_and(|t| t.explored);
    // The alarm rings last, so no goal ring or scout hides one; a dark keyline round a light halo, so a ring reads
    // by its shape as well as its red or amber. Round a capital's frame or a gilt goal ring it is
    // wider, so both show.
    // Red goes over amber where two rings cross.
    if !marks.alarms.is_empty() {
        let mut ringed: Vec<_> = view
            .cities
            .iter()
            .filter(|c| explored(c.pos))
            .filter_map(|c| {
                let &(_, attack) = marks.alarms.iter().find(|(id, _)| *id == c.id)?;
                Some((attack, c))
            })
            .collect();
        ringed.sort_by_key(|(attack, _)| *attack);
        for (attack, c) in ringed {
            let (x, y) = at(c.pos);
            let mut goals = view.colonias.iter().chain(view.royal_tombs.iter());
            let framed = c.original_capital || goals.any(|g| g.city == c.id);
            let ring = if framed { 11.6 } else { 8.1 };
            if let Some(p) = circle(x, y, ring) {
                pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(6.6, None), t, None);
                pm.stroke_path(&p, &paint(LIGHT, 1.0), &stroke(4.5, None), t, None);
                let (ink, dash) = if attack {
                    (ATTACK, None)
                } else {
                    (APPROACH, Some(vec![3.0, 2.0]))
                };
                pm.stroke_path(&p, &paint(ink, 1.0), &stroke(2.4, dash), t, None);
            }
        }
    }
    if let Some([cx, cy, vw, vh]) = marks.viewport {
        let (ax, ay) = l.to_mini(cx - vw / 2.0, cy - vh / 2.0);
        let (bx, by) = l.to_mini(cx + vw / 2.0, cy + vh / 2.0);
        let (x, y) = (ax.max(1.0), ay.max(1.0));
        let (w, h) = ((l.w - 1.0).min(bx) - x, (l.h - 1.0).min(by) - y);
        if w > 0.0
            && h > 0.0
            && let Some(p) = rect_path(x, y, w, h)
        {
            pm.stroke_path(&p, &paint(DARK, 1.0), &stroke(3.0, None), t, None);
            pm.stroke_path(&p, &paint(LIGHT, 1.0), &stroke(1.5, None), t, None);
        }
    }
}
