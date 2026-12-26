//! A city as the web map letters it (`sprites.ts` `atlasBanner`, `metersSprite`, `sealSprite`, `nameSprite`, the
//! health bar `render.ts` `draw` hangs under a hurt city's banner, and the alarm of a city under attack,
//! `siegeMark.ts`).
//!
//! Zoomed in: a vellum banner with diamond end caps, the three heads and the population on the owner's tint, the
//! faction glyph, the name in small capitals, the Walls mark with its level and upgrade pips, and an original
//! capital's star seal in place of the right end cap; under it, an own city's growth and production meters and a
//! hurt city's bar. Zoomed out: a parchment seal ringed in the owner's colour, and the name beside it. A city under
//! attack wears a wide bar with its numbers, a ring and a crossed-swords badge. The bar, the ring and the badge are
//! pieces of their own ([`BarLook`], [`AlarmLook`]): a banner faded over a unit behind it keeps them at least 78%
//! opaque (`BANNER_HEALTH_MIN_ALPHA`).

use tiny_skia::{LineCap, LineJoin};

use super::art::PieceArt;
use super::ink::{self, Align, Baseline, Face, Ink, Pen, atlas as A};
use crate::noise::js_round;

/// `MAX_WALL_UPGRADES`.
pub const MAX_WALL_UPGRADES: u8 = 5;
/// `WALL_TIER_LABEL`.
const WALL_TIER_LABEL: [&str; 10] = ["", "", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
/// `METER_BAR`.
const METER_BAR: f64 = 28.0;

/// An original capital's star (`CapitalStar`): the founder's ink, hollow while the viewer holds its point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Star {
    pub ink: [u8; 3],
    pub scored: bool,
}

/// What a city's banner and seal show (`BannerSpec`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    pub name: String,
    pub pop: Option<i32>,
    /// `mapPlayerColor` of the owner, and `mapPlayerTint(owner, 0.3)`.
    pub color: [u8; 3],
    pub tint: [u8; 3],
    pub capital: Option<Star>,
    /// `glyph-<faction>`.
    pub glyph: Option<String>,
    pub wall_tier: u8,
    pub wall_upgrades: u8,
    pub constantinople: bool,
}

/// What a meter's colour says (`BannerMeter`'s `bad` and `paused`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Normal,
    Bad,
    Paused,
}

/// One meter under an own city's banner (`BannerMeter`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Meter {
    pub growth: bool,
    /// 0..24 (`q24`).
    pub fraction24: u8,
    pub text: String,
    pub mood: Mood,
    /// The production item's icon; None draws the idle "?".
    pub icon: Option<String>,
    pub ink_icon: bool,
    /// The city builds automatically: "Auto" and the focus icon after the turns.
    pub auto: Option<(String, String)>,
}

/// The bar under a hurt city's banner: its Walls while they stand, else its health.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bar {
    pub value: i32,
    pub max: i32,
    pub walls: bool,
    pub constantinople: bool,
}

/// A zoomed-in banner block: the key of its painted piece.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BannerLook {
    /// The name's size in half CSS px (`Math.round(fs * 2)`).
    pub fs2: u32,
    pub spec: Spec,
    pub meters: Vec<Meter>,
    /// The hurt city's bar (painted as its own [`BarLook`]).
    pub bar: Option<Bar>,
    /// Under attack: the wide siege bar takes the hurt bar's place, and the meters hang under it.
    pub siege: bool,
}

/// `SIEGE_BAR_H`, `SIEGE_BAR_GAP`.
pub const SIEGE_BAR_H: f64 = 12.0;
pub const SIEGE_BAR_GAP: f64 = 2.0;
/// `siegeMark.ts`'s inks.
const SIEGE_RED: Ink = Ink::hex(0xc1271b);
const HALO: Ink = Ink::hex(0xfffaf0);
/// `POPULATION_EMBER`.
const EMBER: Ink = Ink::hex(0xb9772f);

/// Which bar hangs under a city.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarKind {
    /// A hurt city's 4 px bar under its banner.
    Hurt,
    /// The 12 px siege bar with its numbers under a banner under attack.
    Siege,
    /// The 6 px siege bar under a seal, zoomed out.
    SealSiege,
}

/// A city's bar, its anchor at the bar's top centre.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BarLook {
    pub bar: Bar,
    pub kind: BarKind,
    /// The bar's width in half CSS px.
    pub w2: u32,
    /// At 0 health with nobody inside (rules 141): the population the next hits kill, as notches.
    pub exposed: u8,
    /// The owner's name for the Walls ("Alpine Redoubt").
    pub walls_name: String,
}

/// The ring and badge of a city under attack, held still (the web's ring breathes unless motion is reduced).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlarmLook {
    /// Round a banner block of this size in half CSS px, its anchor the block's top-left.
    Banner { w2: u32, h2: u32 },
    /// Round a seal of this radius in half CSS px, its anchor the seal's centre.
    Seal { r2: u32 },
}

/// A zoomed-out city seal (`sealSprite`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SealLook {
    /// Radius in half CSS px.
    pub r2: u32,
    pub spec: Spec,
}

fn rgb(c: [u8; 3]) -> Ink {
    Ink { rgb: c, a: 1.0 }
}

/// `smallCaps`: capitals at full size, lowercase as capitals at 78%, `track` after each letter. Draws when `pen` is
/// given (with an optional halo stroked under each letter). Returns the width.
#[allow(clippy::too_many_arguments)]
fn small_caps(
    pen: Option<&mut Pen>,
    face: &Face,
    text: &str,
    x: f64,
    y: f64,
    px: f64,
    track: f64,
    ink: Ink,
    halo: Option<(Ink, f64)>,
) -> f64 {
    let mut cx = x;
    let mut pen = pen;
    for ch in text.chars() {
        let mut up_iter = ch.to_uppercase();
        let mut up_buf = [0u8; 4];
        let (up_owned, up_slice): (Option<String>, &str) = match (up_iter.next(), up_iter.next()) {
            (Some(c0), None) => (None, c0.encode_utf8(&mut up_buf)),
            (Some(c0), Some(c1)) => {
                let mut s = String::new();
                s.push(c0);
                s.push(c1);
                s.extend(up_iter);
                (Some(s), "")
            }
            (None, _) => (None, ""),
        };
        let up = up_owned.as_deref().unwrap_or(up_slice);
        let mut ch_buf = [0u8; 4];
        let lower = up != ch.encode_utf8(&mut ch_buf);
        let size = if lower { px * 0.78 } else { px };
        if let Some(p) = pen.as_deref_mut() {
            p.text(
                face,
                up,
                cx,
                y,
                size,
                Align::Left,
                Baseline::Alphabetic,
                ink,
                halo,
            );
        }
        cx += face.width(up, size) + track;
    }
    cx - x - track
}

/// `capitalSealRadius`.
pub fn capital_seal_radius(fs: f64) -> f64 {
    let q = js_round(fs * 2.0) / 2.0;
    js_round(js_round(q * 1.73) * 0.7)
}

/// `wallPipLayout`: (size, gap, count, width).
fn wall_pips(upgrades: u8, fs: f64) -> (f64, f64, usize, f64) {
    if upgrades == 0 {
        return (0.0, 0.0, 0, 0.0);
    }
    let size = js_round(fs * 0.36).max(4.0);
    let gap = js_round(fs * 0.12).max(2.0);
    let count = MAX_WALL_UPGRADES as usize;
    (
        size,
        gap,
        count,
        count as f64 * size + (count - 1) as f64 * gap,
    )
}

/// The four-point star (`STAR`).
fn star_path(x: f64, y: f64, r: f64, waist: f64) -> Option<tiny_skia::Path> {
    let k = waist * r;
    ink::polygon(&[
        (x, y - r),
        (x + k, y - k),
        (x + r, y),
        (x + k, y + k),
        (x, y + r),
        (x - k, y + k),
        (x - r, y),
        (x - k, y - k),
    ])
}

/// `drawCapitalStar`.
fn capital_star(pen: &mut Pen, star: Star, x: f64, y: f64, r: f64, plate: Ink, waist: f64) {
    if !star.scored {
        pen.fill(star_path(x, y, r, waist), rgb(star.ink));
        return;
    }
    pen.fill(star_path(x, y, r, 0.4), plate);
    pen.stroke_dashed(
        star_path(x, y, r, 0.4),
        rgb(star.ink),
        (r * 0.26).max(1.2),
        None,
        LineJoin::Round,
        LineCap::Butt,
    );
}

/// The banner plate's size: (total width, canvas height, anchor x, anchor y) in CSS px (`atlasBanner`'s sprite).
pub fn plate_size(art: &PieceArt, spec: &Spec, fs: f64) -> (f64, f64, f64, f64) {
    let l = Layout::of(art, spec, fs);
    (
        l.total_w,
        l.h + 2.0 + 2.0 * l.pad,
        l.total_w / 2.0,
        l.pad + l.h + 1.0,
    )
}

struct Layout {
    h: f64,
    name_w: f64,
    pop_s: f64,
    wall_label: Option<&'static str>,
    wall_label_w: f64,
    pips: (f64, f64, usize, f64),
    r: f64,
    pad: f64,
    w: f64,
    total_w: f64,
}

impl Layout {
    fn of(art: &PieceArt, b: &Spec, fs: f64) -> Layout {
        let h = js_round(fs * 1.73);
        let cap = 6.0;
        let name_w = art.faces.as_ref().map_or(0.0, |f| {
            small_caps(
                None,
                &f.display,
                &b.name,
                0.0,
                0.0,
                fs,
                fs * 0.06,
                A::INK,
                None,
            )
        });
        let wall_font = js_round(fs * 0.8);
        let wall_label_w_raw = |t: &str| {
            art.faces
                .as_ref()
                .map_or(0.0, |f| f.display.width(t, wall_font))
        };
        let pop_s = if b.pop.is_some() {
            js_round(h * 0.69)
        } else {
            0.0
        };
        let glyph_w = if b.glyph.is_some() {
            fs * 0.95 + 4.0
        } else {
            0.0
        };
        let wall_label = (b.wall_tier > 0).then(|| {
            WALL_TIER_LABEL
                .get(b.wall_tier as usize)
                .copied()
                .unwrap_or("")
        });
        let wall_label_w = match wall_label {
            Some(t) if !t.is_empty() => wall_label_w_raw(t) + 1.0,
            _ => 0.0,
        };
        let pips = wall_pips(
            if wall_label.is_some() {
                b.wall_upgrades.min(MAX_WALL_UPGRADES)
            } else {
                0
            },
            fs,
        );
        let wall_w = if wall_label.is_some() {
            fs * 1.05 + 4.0 + wall_label_w + if pips.3 > 0.0 { 3.0 + pips.3 } else { 0.0 }
        } else {
            0.0
        };
        let r = if b.capital.is_some() {
            capital_seal_radius(fs)
        } else {
            0.0
        };
        let pad = if b.capital.is_some() {
            (r - (h + 1.0) / 2.0).ceil().max(0.0) + 1.0
        } else {
            0.0
        };
        let inner = 4.0
            + if pop_s > 0.0 { 11.0 + pop_s + 8.0 } else { 0.0 }
            + glyph_w
            + name_w
            + wall_w
            + 8.0
            + r;
        let w = inner.ceil();
        let total_w = cap + w + if b.capital.is_some() { r + 2.0 } else { cap };
        Layout {
            h,
            name_w,
            pop_s,
            wall_label,
            wall_label_w,
            pips,
            r,
            pad,
            w,
            total_w,
        }
    }
}

/// `atlasBanner` with its anchor (the plate's bottom centre) at (`ax`, `ay`) relative to the piece's origin.
fn plate(pen: &mut Pen, art: &PieceArt, b: &Spec, fs: f64, ox: f64, oy: f64) {
    let l = Layout::of(art, b, fs);
    // Canvas coordinates of the web's banner sprite (after its `translate(0, pad)`), moved to the piece.
    let (dx, dy) = (ox, oy + l.pad);
    let h = l.h;
    let w = l.w;
    let x0 = 6.0 + dx;
    let top = dy;
    pen.fill(ink::rect(x0, top + 0.5, w, h), A::VELLUM);
    let d = h * 0.3;
    let mid = top + 0.5 + h / 2.0;
    let mut caps = vec![x0];
    if b.capital.is_none() {
        caps.push(x0 + w);
    }
    for cx in caps {
        let p = ink::polygon(&[(cx - d, mid), (cx, mid - d), (cx + d, mid), (cx, mid + d)]);
        pen.fill(p.clone(), A::VELLUM);
        pen.stroke(p, A::INK, 1.0);
    }
    pen.fill(ink::rect(x0 + 0.5, top + 1.0, w - 1.0, h - 1.0), A::VELLUM);
    pen.stroke(
        ink::rect(x0 + 0.5, top + 1.0, w - 1.0, h - 1.0),
        A::INK,
        1.0,
    );
    pen.stroke(
        ink::rect(x0 + 2.8, top + 3.3, w - 5.6, h - 5.6),
        A::RULE,
        0.6,
    );
    let mut cx = x0 + 4.0;
    if let Some(pop) = b.pop {
        pen_heads(pen, cx, mid);
        cx += 11.0;
        let ps = l.pop_s;
        let py = top + 0.5 + (h - ps) / 2.0;
        pen.fill(ink::rect(cx, py, ps, ps), rgb(b.tint));
        pen.stroke(
            ink::rect(cx + 0.5, py + 0.5, ps - 1.0, ps - 1.0),
            A::INK,
            1.0,
        );
        if let Some(f) = &art.faces {
            pen.text(
                &f.sans,
                &pop.to_string(),
                cx + ps / 2.0,
                py + ps / 2.0 + 0.5,
                js_round(fs * 0.74),
                Align::Center,
                Baseline::Middle,
                A::INK,
                None,
            );
        }
        cx += ps + 8.0;
    }
    let base = top + 0.5 + h / 2.0 + fs * 0.32;
    if let Some(glyph) = &b.glyph {
        let gw = fs * 0.95;
        if let Some(ic) = art.tinted(glyph, A::INK2, gw * pen.dpr) {
            pen.image(&ic, cx, top + 0.5 + (h - gw) / 2.0, gw, gw, 1.0);
        }
        cx += gw + 4.0;
    }
    if let Some(f) = &art.faces {
        small_caps(
            Some(pen),
            &f.display,
            &b.name,
            cx,
            base,
            fs,
            fs * 0.06,
            A::INK,
            None,
        );
    }
    if let Some(label) = l.wall_label {
        let ww = fs * 1.05;
        let wx = cx + l.name_w + 4.0;
        let icon = if b.constantinople {
            "building-wallsofconstantinople"
        } else {
            "building-walls"
        };
        if let Some(ic) = art.tinted(icon, A::INK, ww * pen.dpr) {
            pen.image(&ic, wx, top + 0.5 + (h - ww) / 2.0, ww, ww, 1.0);
        }
        if !label.is_empty()
            && let Some(f) = &art.faces
        {
            pen.text(
                &f.display,
                label,
                wx + ww + 1.0,
                top + 0.5 + h / 2.0 + 0.5,
                js_round(fs * 0.8),
                Align::Left,
                Baseline::Middle,
                A::INK,
                None,
            );
        }
        let (size, gap, count, width) = l.pips;
        if width > 0.0 {
            let built = b.wall_upgrades.min(MAX_WALL_UPGRADES) as usize;
            // Whole CSS pixels in the banner's own canvas.
            let mut px = js_round(wx - dx + ww + 1.0 + l.wall_label_w + 3.0) + dx;
            let py = js_round(0.5 + (h - size) / 2.0) + top;
            for i in 0..count {
                let c = if i < built {
                    A::INK
                } else {
                    A::INK2.alpha(0.35)
                };
                pen.fill(ink::rect(px, py, size, size), c);
                px += size + gap;
            }
        }
    }
    if let Some(star) = b.capital {
        let (sx, sy, r) = (x0 + w, mid, l.r);
        pen.fill(ink::circle(sx, sy, r), A::VELLUM);
        pen.stroke(ink::circle(sx, sy, r), A::INK, 1.2);
        pen.stroke(ink::circle(sx, sy, r - 2.8), A::GILT, 1.3);
        capital_star(pen, star, sx, sy, r * 0.62, A::VELLUM, 0.32);
    }
}

/// The three heads that label the population.
fn pen_heads(pen: &mut Pen, cx: f64, mid: f64) {
    for (dx, dy, r) in [(5.0, -3.0, 1.6), (2.5, -1.0, 1.2), (7.5, -1.0, 1.2)] {
        pen.fill(ink::circle(cx + dx, mid + dy, r), A::INK2);
    }
    pen.fill(ink::rect(cx + 1.5, mid + 1.0, 7.0, 2.5), A::INK2);
}

/// The meters strip's size (`bannerMetersSize`).
pub fn meters_size(art: &PieceArt, meters: &[Meter]) -> (f64, f64) {
    if meters.is_empty() {
        return (0.0, 0.0);
    }
    let m = |t: &str| art.faces.as_ref().map_or(0.0, |f| f.sans.width(t, 11.0));
    let total: f64 = meters
        .iter()
        .map(|mt| {
            let auto = mt
                .auto
                .as_ref()
                .map_or(0.0, |(label, _)| 6.0 + 11.0 + 1.0 + m(label).ceil());
            11.0 + 2.0 + METER_BAR + 3.0 + m(&mt.text).ceil() + auto
        })
        .sum();
    (10.0 + total + 9.0 * (meters.len() as f64 - 1.0), 16.0)
}

fn meter_widths(art: &PieceArt, meters: &[Meter]) -> Vec<f64> {
    let m = |t: &str| art.faces.as_ref().map_or(0.0, |f| f.sans.width(t, 11.0));
    meters
        .iter()
        .map(|mt| {
            let auto = mt
                .auto
                .as_ref()
                .map_or(0.0, |(label, _)| 6.0 + 11.0 + 1.0 + m(label).ceil());
            11.0 + 2.0 + METER_BAR + 3.0 + m(&mt.text).ceil() + auto
        })
        .collect()
}

/// `metersSprite` with its top-left at (x, y).
fn meters(pen: &mut Pen, art: &PieceArt, meters: &[Meter], x: f64, y: f64) {
    let widths = meter_widths(art, meters);
    let (w, h) = meters_size(art, meters);
    let (icon, gap) = (11.0, 9.0);
    pen.fill(ink::rect(x, y, w, h), A::VELLUM);
    pen.stroke(ink::rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0), A::INK, 1.0);
    let mut cx = x + 5.0;
    let mid = y + h / 2.0;
    for (i, mt) in meters.iter().enumerate() {
        let color = match mt.mood {
            Mood::Bad => A::RED,
            Mood::Paused => A::RULE,
            Mood::Normal if mt.growth => A::GROWTH,
            Mood::Normal => A::PRODUCTION,
        };
        let ic = if mt.growth {
            Some(("yield-food".to_string(), color))
        } else {
            mt.icon
                .clone()
                .map(|n| (n, if mt.ink_icon { A::INK } else { color }))
        };
        match ic {
            Some((name, c)) => match art.tinted(&name, c, icon * pen.dpr) {
                Some(s) => pen.image(&s, cx, mid - icon / 2.0, icon, icon, 1.0),
                None => pen.fill(ink::circle(cx + icon / 2.0, mid, icon / 2.0 - 1.0), c),
            },
            None => {
                pen.fill(ink::circle(cx + icon / 2.0, mid, icon / 2.0), color);
                if let Some(f) = &art.faces {
                    pen.text(
                        &f.sans,
                        "?",
                        cx + icon / 2.0,
                        mid + 0.5,
                        js_round(icon * 0.8),
                        Align::Center,
                        Baseline::Middle,
                        A::VELLUM,
                        None,
                    );
                }
            }
        }
        cx += icon + 2.0;
        let by = mid - 2.5;
        pen.fill(ink::rect(cx, by, METER_BAR, 5.0), A::TRACK);
        pen.fill(
            ink::rect(cx, by, METER_BAR * mt.fraction24 as f64 / 24.0, 5.0),
            color,
        );
        pen.stroke(
            ink::rect(cx + 0.3, by + 0.3, METER_BAR - 0.6, 4.4),
            A::RULE,
            0.6,
        );
        cx += METER_BAR + 3.0;
        if let Some(f) = &art.faces {
            let fg = if mt.mood == Mood::Bad { color } else { A::INK };
            pen.text(
                &f.sans,
                &mt.text,
                cx,
                mid + 0.5,
                11.0,
                Align::Left,
                Baseline::Middle,
                fg,
                None,
            );
            if let Some((label, auto_icon)) = &mt.auto {
                let ax = cx + f.sans.width(&mt.text, 11.0).ceil() + 6.0;
                if let Some(s) = art.tinted(auto_icon, A::INK, icon * pen.dpr) {
                    pen.image(&s, ax, mid - icon / 2.0, icon, icon, 1.0);
                }
                pen.text(
                    &f.sans,
                    label,
                    ax + icon + 1.0,
                    mid + 0.5,
                    11.0,
                    Align::Left,
                    Baseline::Middle,
                    A::INK,
                    None,
                );
            }
        }
        cx += widths[i] - (icon + 2.0 + METER_BAR + 3.0) + gap;
    }
}

/// Where the parts of a banner block sit, relative to its anchor (the plate's bottom centre, `bannerBlock`'s `y`):
/// the plate's top-left and size, and the block's cover (plate, bar and meters) as (x, y, w, h).
pub struct Block {
    pub plate: (f64, f64, f64, f64),
    pub cover: (f64, f64, f64, f64),
    /// The plate's canvas offset (top-left of the web's banner sprite).
    origin: (f64, f64),
    hurt: bool,
}

/// The room under the plate for the bar (`bannerBlock`'s `damageH`).
pub fn damage_height(look: &BannerLook) -> f64 {
    if look.siege {
        SIEGE_BAR_H + SIEGE_BAR_GAP + 3.0
    } else if look.bar.is_some() {
        6.0
    } else {
        0.0
    }
}

/// `bannerRect` and `bannerCoverLayout` for a block anchored at whole CSS px, plus the unrounded plate anchor
/// `(tax, tay)` so callers can compute the block and anchor in one [`plate_size`] pass.
pub fn block_with_anchor(art: &PieceArt, look: &BannerLook) -> (Block, f64, f64) {
    let fs = look.fs2 as f64 / 2.0;
    let (tw, th, ax, ay) = plate_size(art, &look.spec, fs);
    let (px, py) = (js_round(-ax), js_round(-ay));
    let (mw, mh) = meters_size(art, &look.meters);
    let meters_h = if mh > 0.0 { mh + 1.0 } else { 0.0 };
    let damage_h = damage_height(look);
    let mleft = if mw > 0.0 { js_round(-mw / 2.0) } else { px };
    let left = px.min(mleft);
    let right = (px + tw).max(if mw > 0.0 { mleft + mw } else { px + tw });
    (
        Block {
            plate: (px, py, tw, th),
            cover: (left, py, right - left, th + damage_h + meters_h),
            origin: (px, py),
            hurt: look.bar.is_some(),
        },
        ax,
        ay,
    )
}

/// `bannerRect` and `bannerCoverLayout` for a block anchored at whole CSS px.
pub fn block(art: &PieceArt, look: &BannerLook) -> Block {
    block_with_anchor(art, look).0
}

/// A zoomed-in banner block, its anchor at (0, 0): the plate, then the meters and the bar under it as `draw` hangs them.
pub fn paint_banner(art: &PieceArt, look: &BannerLook, dpr: f64) -> Pen {
    let fs = look.fs2 as f64 / 2.0;
    let b = block(art, look);
    let (cx, cy, cw, ch) = b.cover;
    let mut pen = Pen::new(cx - 14.0, cy - 2.0, cx + cw + 4.0, cy + ch + 24.0, dpr);
    plate(&mut pen, art, &look.spec, fs, b.origin.0, b.origin.1);
    let (_, py, _, ph) = b.plate;
    let bottom = py + ph;
    if !look.meters.is_empty() {
        let (mw, _) = meters_size(art, &look.meters);
        let top = bottom
            + if look.siege {
                SIEGE_BAR_GAP + SIEGE_BAR_H + 4.0
            } else if b.hurt {
                6.0
            } else {
                1.0
            };
        meters(&mut pen, art, &look.meters, js_round(-mw / 2.0), top);
    }
    pen
}

/// Where the bar hangs under a banner whose plate is `plate` (`Block::plate`), avoiding re-measuring the banner.
pub fn bar_spot_for_plate(
    plate: (f64, f64, f64, f64),
    look: &BannerLook,
) -> Option<(BarKind, f64, f64)> {
    let (_, py, pw, ph) = plate;
    if look.siege {
        Some((
            BarKind::Siege,
            py + ph + SIEGE_BAR_GAP,
            (pw - 8.0).clamp(64.0, 128.0),
        ))
    } else {
        look.bar
            .map(|_| (BarKind::Hurt, py + ph + 1.0, (pw - 16.0).min(72.0)))
    }
}

/// Where the bar hangs under a banner of `look` anchored at (0, 0), and how wide it is (its top centre is the
/// banner's anchor's x): the siege bar 2 px under the plate, the hurt bar 1 px under it.
pub fn bar_spot(art: &PieceArt, look: &BannerLook) -> Option<(BarKind, f64, f64)> {
    bar_spot_for_plate(block(art, look).plate, look)
}

/// `drawPopulationNotches`: the population a fallen, empty city has left, as separate pips on its empty bar.
fn notches(pen: &mut Pen, x: f64, y: f64, w: f64, h: f64, population: u8) {
    let big = h >= 6.0;
    let inset = if big { 2.0 } else { 1.0 };
    let ph = (h - inset * 2.0).max(2.0);
    let pw = if big { 4.0 } else { 3.0 };
    let gap = if big { 3.0 } else { 2.0 };
    let fits = ((w - inset * 2.0 + gap) / (pw + gap)).floor().max(0.0) as u32;
    for i in 0..(population as u32).min(fits) {
        pen.fill(
            ink::rect(x + inset + i as f64 * (pw + gap), y + inset, pw, ph),
            EMBER,
        );
    }
}

/// A city's bar, its top centre at (0, 0): the hurt bar (`draw`'s 4 px bar with the Walls icon), or the siege bar
/// (`drawSiegeBar`: halo, dark track, red or stone fill with a hard edge, ink rim and "120/200").
pub fn paint_bar(art: &PieceArt, look: &BarLook, dpr: f64) -> Pen {
    let w = look.w2 as f64 / 2.0;
    let bar = look.bar;
    let f = (bar.value as f64 / bar.max.max(1) as f64).clamp(0.0, 1.0);
    if look.kind == BarKind::Hurt {
        let mut pen = Pen::new(-w / 2.0 - 13.0, -4.0, w / 2.0 + 2.0, 9.0, dpr);
        let (bx, by) = (-w / 2.0, 0.0);
        pen.fill(
            ink::rect(bx, by, w, 4.0),
            if bar.walls { A::WALLS_TRACK } else { A::PAPER },
        );
        pen.fill(
            ink::rect(bx, by, w * f, 4.0),
            if bar.walls {
                A::WALLS_STONE
            } else {
                ink::health_color(f)
            },
        );
        if !bar.walls {
            notches(&mut pen, bx, by, w, 4.0, look.exposed);
        }
        pen.stroke(ink::rect(bx, by, w, 4.0), A::INK, 0.8);
        if bar.walls {
            let icon = if bar.constantinople {
                "building-wallsofconstantinople"
            } else {
                "building-walls"
            };
            if let Some(ic) = art.tinted(icon, A::INK, (10.0 * dpr).ceil()) {
                pen.image(&ic, bx - 11.0, by - 3.0, 10.0, 10.0, 1.0);
            }
        }
        return pen;
    }
    let text = look.kind == BarKind::Siege;
    let h = if text { SIEGE_BAR_H } else { 6.0 };
    let x = js_round(-w / 2.0);
    let mut pen = Pen::new(x - 3.0, -3.0, x + w + 3.0, h + 3.0, dpr);
    pen.fill(ink::rect(x - 1.5, -1.5, w + 3.0, h + 3.0), HALO);
    pen.fill(ink::rect(x, 0.0, w, h), A::WALLS_TRACK);
    if !bar.walls && bar.value <= 0 {
        notches(&mut pen, x, 0.0, w, h, look.exposed);
    }
    let fill = js_round(w * f);
    pen.fill(
        ink::rect(x, 0.0, fill, h),
        if bar.walls { A::WALLS_STONE } else { SIEGE_RED },
    );
    // A hard edge at the fill's end, so the remaining health is a length, not a shade.
    if f > 0.0 && f < 1.0 {
        pen.fill(ink::rect(x + fill - 1.0, 0.0, 1.5, h), HALO);
    }
    pen.stroke(ink::rect(x + 0.5, 0.5, w - 1.0, h - 1.0), A::INK, 1.0);
    if text && let Some(faces) = &art.faces {
        let numbers = format!("{}/{}", bar.value, bar.max);
        let named = format!("{} {numbers}", look.walls_name);
        let label = if bar.walls && faces.sans.width(&named, 10.0) <= w - 10.0 {
            named
        } else {
            numbers
        };
        pen.text(
            &faces.sans,
            &label,
            0.0,
            h / 2.0 + 0.5,
            10.0,
            Align::Center,
            Baseline::Middle,
            HALO,
            Some((A::INK, 3.0)),
        );
    }
    pen
}

/// `drawSiegeBadge`: crossed swords on a red disc with a white rim, centred at (`cx`, `cy`).
fn siege_badge(pen: &mut Pen, art: &PieceArt, cx: f64, cy: f64, r: f64) {
    pen.fill(ink::circle(cx, cy, r + 2.0), HALO);
    pen.fill(ink::circle(cx, cy, r), SIEGE_RED);
    pen.stroke(ink::circle(cx, cy, r), A::INK, 1.0);
    let size = js_round(r * 1.5);
    if let Some(ic) = art.tinted("ui-siege", HALO, size * pen.dpr) {
        pen.image(&ic, cx - size / 2.0, cy - size / 2.0, size, size, 1.0);
    }
}

/// The alarm of a city under attack (`drawSiegeRing` or `drawSiegeSealRing` held still, then `drawSiegeBadge`): a
/// white halo under a red ring round the banner block or the seal, and the badge on its corner.
pub fn paint_alarm(art: &PieceArt, look: &AlarmLook, dpr: f64) -> Pen {
    match *look {
        AlarmLook::Banner { w2, h2 } => {
            let (w, h) = (w2 as f64 / 2.0, h2 as f64 / 2.0);
            let mut pen = Pen::new(-10.0, -15.0, w + 15.0, h + 10.0, dpr);
            let ring = ink::round_rect(-4.0, -4.0, w + 8.0, h + 8.0, 5.0);
            pen.stroke(ring.clone(), HALO, 5.5);
            pen.stroke(ring, SIEGE_RED, 3.0);
            siege_badge(&mut pen, art, w, 0.0, 11.0);
            pen
        }
        AlarmLook::Seal { r2 } => {
            let r = r2 as f64 / 2.0;
            let e = r + 4.0 + 3.0;
            let mut pen = Pen::new(-e, -e - 3.0, e + 3.0, e, dpr);
            let rr = r + 4.0;
            pen.stroke(ink::circle(0.0, 0.0, rr), HALO, 5.5);
            pen.stroke(ink::circle(0.0, 0.0, rr), SIEGE_RED, 3.0);
            siege_badge(&mut pen, art, r * 0.85, -r * 0.85, 8.0);
            pen
        }
    }
}

/// The seal's half size (`sealSprite`'s `ax`, `ay`, which are equal): `pad + q`.
pub fn seal_half(look: &SealLook) -> f64 {
    let q = look.r2 as f64 / 2.0;
    let pad = if look.spec.capital.is_some() {
        4f64.max((q * 0.95).ceil() + 1.0)
    } else {
        4.0
    };
    pad + q
}

/// `sealSprite`, centred at (0, 0).
pub fn paint_seal(art: &PieceArt, look: &SealLook, dpr: f64) -> Pen {
    let q = look.r2 as f64 / 2.0;
    let half = seal_half(look);
    let mut pen = Pen::new(-half, -half, half, half, dpr);
    let b = &look.spec;
    pen.fill(ink::circle(1.0, 1.4, q), A::SHADOW);
    pen.fill(ink::circle(0.0, 0.0, q), A::PLATE);
    let ring = (q * 0.24).max(2.2);
    pen.stroke(ink::circle(0.0, 0.0, q - ring / 2.0), rgb(b.color), ring);
    pen.stroke(ink::circle(0.0, 0.0, q), A::INK, A::THIN);
    pen.stroke(
        ink::circle(0.0, 0.0, q - ring - 0.6),
        A::INK.alpha(0.4),
        A::HAIR,
    );
    let gw = (q - ring) * 1.55;
    let glyph = b
        .glyph
        .as_ref()
        .and_then(|g| art.tinted(g, A::INK, gw * dpr));
    match (glyph, b.pop, &art.faces) {
        (Some(ic), _, _) => pen.image(&ic, -gw / 2.0, -gw / 2.0, gw, gw, 1.0),
        (None, Some(pop), Some(f)) => pen.text(
            &f.sans,
            &pop.to_string(),
            0.0,
            0.5,
            js_round(q * 0.95),
            Align::Center,
            Baseline::Middle,
            A::INK,
            None,
        ),
        _ => {}
    }
    if let Some(star) = b.capital {
        let (sx, sy, rd) = (q * 1.1, -q * 1.1, q * 0.75);
        pen.fill(ink::circle(sx, sy, rd), A::PLATE);
        pen.stroke(ink::circle(sx, sy, rd), A::INK, A::THIN);
        pen.stroke(ink::circle(sx, sy, rd - 1.5), A::GILT, 1.1);
        capital_star(&mut pen, star, sx, sy, q * 0.6, A::PLATE, 0.3);
    }
    pen
}

/// `nameSprite`'s size (w, h).
pub fn name_size(art: &PieceArt, name: &str) -> (f64, f64) {
    let px = 11.0;
    let w = art.faces.as_ref().map_or(0.0, |f| {
        small_caps(
            None,
            &f.display,
            name,
            0.0,
            0.0,
            px,
            px * 0.06,
            A::INK,
            None,
        )
    });
    (w.ceil() + 8.0, js_round(px * 1.5) + 4.0)
}

/// `nameSprite`, centred at (0, 0).
pub fn paint_name(art: &PieceArt, name: &str, dpr: f64) -> Pen {
    let (w, h) = name_size(art, name);
    let mut pen = Pen::new(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0, dpr);
    if let Some(f) = &art.faces {
        let px = 11.0;
        small_caps(
            Some(&mut pen),
            &f.display,
            name,
            4.0 - w / 2.0,
            px * 0.32,
            px,
            px * 0.06,
            A::INK,
            Some((A::VELLUM.alpha(0.9), 3.2)),
        );
    }
    pen
}

/// An own city's air wing on its banner's edge (`render.ts`, after the banners): the seat's colour on the rim, a
/// Fighter (or a Bomber when none is based there) and how many aircraft.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WingLook {
    /// `mapPlayerColor` of the viewer.
    pub rim: [u8; 3],
    pub fighter: bool,
    pub count: u32,
    /// The wing's answer this turn, as its badge's icon (`MARK_ICON`, or `fortify` for a guard).
    pub answer: Option<String>,
}

/// The wing badge, centred at (0, 0): a 12 px paper disc ringed in the seat's colour with the engraved aircraft,
/// and the count on its own parchment chip below right; the wing's answer, worn like a land unit's order badge (a red
/// disc), on the other shoulder.
pub fn paint_wing(art: &PieceArt, look: &WingLook, dpr: f64) -> Pen {
    let mut pen = Pen::new(-19.0, -17.0, 16.0, 16.0, dpr);
    pen.fill(ink::circle(0.0, 0.0, 12.0), A::PAPER);
    pen.stroke(ink::circle(0.0, 0.0, 12.0), rgb(look.rim), 1.5);
    let icon = if look.fighter {
        "unit-fighter"
    } else {
        "unit-bomber"
    };
    if let Some(ic) = art.tinted(icon, A::INK, (15.0 * dpr).ceil()) {
        pen.image(&ic, -9.5, -7.5, 15.0, 15.0, 1.0);
    }
    pen.fill(ink::circle(9.0, 9.0, 6.0), A::PAPER);
    pen.stroke(ink::circle(9.0, 9.0, 6.0), A::INK, 1.0);
    if let Some(f) = &art.faces {
        pen.text(
            &f.sans,
            &look.count.to_string(),
            9.0,
            9.5,
            9.0,
            Align::Center,
            Baseline::Middle,
            A::INK,
            None,
        );
    }
    // `drawBadge(.., x - 11, y - 9, 7, '', true, icon)`.
    if let Some(icon) = &look.answer {
        let (bx, by, r) = (-11.0, -9.0, 7.0);
        pen.fill(ink::circle(bx, by, r), A::RED);
        pen.stroke(ink::circle(bx, by, r), A::INK, 1.0);
        let px = r * 1.6;
        if let Some(ic) = art.tinted(icon, A::VELLUM, (px * dpr).ceil()) {
            pen.image(&ic, bx - px / 2.0, by - px / 2.0, px, px, 1.0);
        }
    }
    pen
}
