//! A unit as the web map draws it (`render.ts` `drawUnit`, `sprites.ts` `drawToken`, `miniatureToken`,
//! `drawPip` and the marks around them), painted as one piece around its anchor (the unit's place on screen).
//!
//! Zoomed in: the painted miniature on a stone base washed and ringed in the owner's colour, standing in a soft
//! vellum pool, the owner's roundel at its upper left, the era plaque on a military unit's base, the health bar when
//! hurt, the rank badge, the fortified mark, the order badge of an own unit and a stack's count. Zoomed out: the class
//! roundel in the owner's colour, its rank and health.

use std::f64::consts::PI;

use legatum_client::marks::OrderMark;
use legatum_core::types::Faction;
use tiny_skia::{BlendMode, LineCap, LineJoin, Transform};

use super::art::{PieceArt, faction_slug};
use super::ink::{self, Align, Baseline, Ink, Pen, atlas as A};
use crate::noise::js_round;

/// `MINI`: the figure 20% larger in a vellum pool, its owner ring `ring` px wide.
const MINI_SCALE: f64 = 1.2;
const MINI_HALO: f32 = 0.78;
const MINI_HALO_R: f64 = 0.72;
const MINI_RING: f64 = 2.2;

/// The figure's side for token half-width `w` (`miniSide`).
pub fn mini_side(w: f64) -> f64 {
    w * 2.8 * MINI_SCALE
}

/// `plaqueHeight`.
pub fn plaque_height(w: f64) -> f64 {
    (w * 0.78).clamp(11.0, 15.0)
}

/// The era plaque's numerals and metals (`unitEra.ts`).
const ROMAN: [&str; 9] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
const ERA_METAL: [u32; 9] = [
    0xa8692a, 0x5c5853, 0xaeb9c4, 0x2f2c2a, 0xc9a23a, 0x3e4c57, 0x6b7044, 0x2f6f6a, 0xe6f0f2,
];
const DARK_METAL: [usize; 6] = [0, 1, 3, 5, 6, 7];

/// The order badge an own unit wears (`drawUnit`'s last branch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Badge {
    None,
    /// Short of a strategic resource (`ui-alert`, strong).
    Unsupplied,
    Sleep,
    Heal,
    AutoFire,
    /// On its way (`goto`).
    Move,
    /// This turn's order (`pendingMarksFor`): wins over the others.
    Order(OrderMark),
}

/// `MARK_ICON`: the icon of an order's badge.
pub fn mark_icon(mark: OrderMark) -> &'static str {
    match mark {
        OrderMark::Campaign => "mark-campaign",
        OrderMark::Explore => "unit-scout",
        OrderMark::Move => "mark-move",
        OrderMark::Sleep => "mark-sleep",
        OrderMark::Heal => "mark-heal",
        OrderMark::Skip => "mark-skip",
        OrderMark::Found => "mark-found",
        OrderMark::Disband => "ui-cross",
        OrderMark::Ranged => "unit-archer",
        OrderMark::Upgrade => "ui-trend-up",
        OrderMark::Invalid => "mark-invalid",
    }
}

/// The strength cue on an enemy the selected unit could attack: its strength in that fight against yours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chip {
    pub theirs: i32,
    pub yours: i32,
    /// Barbarians that spare the Celts: in plain ink.
    pub neutral: bool,
}

/// How a stronger/weaker comparison mark looks (`drawStrengthChip`), painted on its own piece so it is drawn after
/// all unit roundels and miniatures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StrengthLook {
    pub chip: Chip,
    /// Zoomed out: smaller (0.8×) with the direction mark only (no numeral).
    pub far: bool,
}

/// Everything that sets how a unit looks zoomed in: the key of its painted piece.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UnitLook {
    /// Token half-width in half CSS px (`Math.round(w * 2)`).
    pub q2: u32,
    /// The miniature's art slug, when painted (else the engraved counter).
    pub slug: Option<&'static str>,
    /// The engraved counter's glyph (`unitIconName`).
    pub icon: String,
    /// The owner's map colour (`mapPlayerColor`), and the ink of its roundel (`playerInk`).
    pub color: [u8; 3],
    pub ink: [u8; 3],
    pub faction: Option<Faction>,
    /// The owner's number, shown in the roundel when its faction is unknown.
    pub owner: u8,
    pub barbarian: bool,
    pub military: bool,
    /// The era plaque's index (`unitEra`).
    pub era: u8,
    /// Shown below 100.
    pub hp: i32,
    /// `rankLevel`: 0 for none.
    pub rank: u8,
    pub fortified: bool,
    pub badge: Badge,
    /// A stack of three or more shows its count on this unit.
    pub stack: u8,
    /// Standing on Coast: it rides the painted hull.
    pub embarked: bool,
}

impl UnitLook {
    pub fn q(&self) -> f64 {
        self.q2 as f64 / 2.0
    }
}

/// How a unit looks zoomed out (`drawPip` and what `draw` adds round it).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PipLook {
    pub slug: Option<&'static str>,
    pub color: [u8; 3],
    pub ink: [u8; 3],
    pub faction: Option<Faction>,
    pub barbarian: bool,
    pub military: bool,
    pub rank: u8,
    pub hp: i32,
    /// Whether this unit carries a stronger/weaker comparison mark (drawn in a later pass, in place of its rank badge).
    pub has_strength: bool,
}

/// `PIP_HALF`.
pub const PIP_HALF: f64 = 8.0;

fn rgb(c: [u8; 3]) -> Ink {
    Ink { rgb: c, a: 1.0 }
}

/// The miniature token (`miniatureToken`) with its anchor at (0, 0).
fn miniature(
    pen: &mut Pen,
    art: &crate::terrain::sprite::Sprite,
    color: Ink,
    w: f64,
    stone: Ink,
    notch: Option<Ink>,
) {
    let s = mini_side(w);
    // The token canvas's (cx, top) in anchor coordinates: its anchor is (cx, top + S / 2).
    let (cx, top) = (0.0, -s * 0.5);
    let hr = s * MINI_HALO_R;
    pen.radial(
        hr,
        &[
            (0.0, A::PLATE.alpha(MINI_HALO)),
            (0.6, A::PLATE.alpha(MINI_HALO * 0.62)),
            (1.0, A::PLATE.alpha(0.0)),
        ],
        Transform::from_row(1.0, 0.0, 0.0, 0.92, cx as f32, (top + s * 0.56) as f32),
    );
    let base_y = top + s * 0.9;
    let (rx, ry) = (s * 0.27, s * 0.09);
    let ring = MINI_RING;
    let shaded = stone.mix(A::INK, 0.46);
    pen.fill(
        ink::ellipse(
            cx + 1.0,
            base_y + 1.6,
            rx + 3.0 + ring,
            ry + 2.4 + ring * 0.4,
        ),
        A::SHADOW,
    );
    pen.fill(
        ink::ellipse(
            cx,
            base_y,
            rx + 2.4 + ring + 1.0,
            ry + 1.8 + ring * 0.4 + 0.8,
        ),
        A::INK,
    );
    pen.fill(
        ink::ellipse(cx, base_y, rx + 2.4 + ring, ry + 1.8 + ring * 0.4),
        color,
    );
    let stone_rim = ink::ellipse(cx, base_y, rx + 2.4, ry + 1.8);
    pen.fill(stone_rim.clone(), shaded.alpha(0.82));
    pen.stroke(stone_rim, A::INK, A::THIN);
    if let Some(notch) = notch {
        pen.stroke(
            ink::arc(
                cx,
                base_y,
                rx + 2.4 + ring / 2.0,
                ry + 1.8 + ring * 0.2,
                PI * 0.8,
                PI * 1.12,
            ),
            notch,
            ring + 0.6,
        );
    }
    // The figure on its own canvas, its stone shaded away from the forest floor (`source-atop`).
    let mut p = Pen::new(0.0, 0.0, s, s, pen.dpr);
    p.image(art, 0.0, 0.0, s, s, 1.0);
    p.fill_with(
        ink::ellipse(s / 2.0, s * 0.9, rx, ry * 1.15),
        shaded.alpha(0.52),
        Transform::identity(),
        BlendMode::SourceAtop,
    );
    pen.pixmap(&p.pm, cx - s / 2.0, top, s, s);
}

/// The engraved counter (`atlasToken`), while a kind has no painting.
fn counter(pen: &mut Pen, art: &PieceArt, icon: &str, color: Ink, military: bool, w: f64) {
    pen.fill(ink::rect(-w + 1.5, -w + 2.0, 2.0 * w, 2.0 * w), A::SHADOW);
    pen.fill(
        ink::rect(-w, -w, 2.0 * w, 2.0 * w),
        if military {
            A::PLATE_MILITARY
        } else {
            A::PLATE
        },
    );
    if military {
        pen.fill(ink::rect(-w, -w, 2.0 * w, 2.0 * w), color.alpha(0.78));
        let rim = (w * 0.22).max(2.8);
        pen.stroke(
            ink::rect(-w + rim / 2.0, -w + rim / 2.0, 2.0 * w - rim, 2.0 * w - rim),
            color.mix(A::INK, 0.3),
            rim,
        );
        pen.stroke(
            ink::rect(
                -w + rim + 1.0,
                -w + rim + 1.0,
                2.0 * w - 2.0 * rim - 2.0,
                2.0 * w - 2.0 * rim - 2.0,
            ),
            A::PLATE.alpha(0.55),
            A::HAIR,
        );
        let half = w * 0.56;
        pen.fill(ink::rect(-half, -half, 2.0 * half, 2.0 * half), A::PLATE);
        pen.stroke(
            ink::rect(-half, -half, 2.0 * half, 2.0 * half),
            A::INK.alpha(0.6),
            A::HAIR,
        );
    } else {
        let rim = (w * 0.15).max(2.0);
        let b = rim / 2.0 + A::THIN;
        pen.stroke(
            ink::rect(-w + b, -w + b, 2.0 * w - 2.0 * b, 2.0 * w - 2.0 * b),
            color,
            rim,
        );
    }
    pen.stroke(ink::rect(-w, -w, 2.0 * w, 2.0 * w), A::INK, A::THIN);
    let iw = if military { w * 0.92 } else { w * 1.3 };
    if let Some(ic) = art.tinted(icon, A::INK, iw * pen.dpr) {
        pen.image(&ic, -iw / 2.0, -iw / 2.0, iw, iw, 1.0);
    }
}

/// The owner's roundel (`drawPlayerNumber`) centred on (x, y).
fn roundel(pen: &mut Pen, art: &PieceArt, look: &UnitLook, x: f64, y: f64) {
    let ink_ = rgb(look.ink);
    pen.fill(ink::circle(x, y, 7.5), A::PLATE);
    pen.stroke(ink::circle(x, y, 7.5), ink_, 2.2);
    pen.stroke(ink::circle(x, y, 8.7), A::INK, A::HAIR);
    let mark = look.faction.and_then(|f| {
        art.tinted(
            &format!("faction-{}", faction_slug(f)),
            ink_,
            12.0 * pen.dpr,
        )
    });
    match mark {
        Some(m) => pen.image(&m, x - 6.0, y - 6.0, 12.0, 12.0, 1.0),
        None => {
            if let Some(f) = &art.faces {
                pen.text(
                    &f.sans,
                    &(look.owner as u32 + 1).to_string(),
                    x,
                    y + 0.5,
                    11.0,
                    Align::Center,
                    Baseline::Middle,
                    A::INK,
                    None,
                );
            }
        }
    }
}

/// `drawEraPlaque` centred on (x, y).
fn plaque(pen: &mut Pen, art: &PieceArt, era: u8, x: f64, y: f64, w: f64) {
    let e = (era as usize).min(ROMAN.len() - 1);
    let h = plaque_height(w);
    let text = ROMAN[e];
    let px = js_round(h * 0.84);
    let tw = art
        .faces
        .as_ref()
        .map_or(0.0, |f| f.display.width(text, px));
    let pw = (h * 1.05).max(tw + h * 0.6);
    let path = || ink::round_rect(x - pw / 2.0, y - h / 2.0, pw, h, 2.0);
    pen.fill_with(
        path(),
        A::SHADOW,
        Transform::from_translate(0.6, 0.9),
        BlendMode::SourceOver,
    );
    pen.fill(path(), Ink::hex(ERA_METAL[e]));
    pen.stroke(path(), A::INK, 1.0);
    if let Some(f) = &art.faces {
        let fill = if DARK_METAL.contains(&e) {
            A::LIGHT
        } else {
            A::INK
        };
        pen.text(
            &f.display,
            text,
            x,
            y + 0.6,
            px,
            Align::Center,
            Baseline::Middle,
            fill,
            None,
        );
    }
}

/// `drawTokenHealth` under a token of half-width `w`, `drop` lower for a miniature.
fn health(pen: &mut Pen, hp: i32, x: f64, y: f64, w: f64, drop: f64) {
    let f = (hp as f64 / 100.0).clamp(0.0, 1.0);
    let (bw, bh, bx, by) = (2.0 * w, 4.5, x - w, y + w * 1.04 + 3.0 + drop);
    pen.fill(ink::rect(bx, by, bw, bh), A::PAPER.alpha(0.95));
    pen.fill(ink::rect(bx, by, bw * f, bh), ink::health_color(f));
    pen.stroke(ink::rect(bx, by, bw, bh), A::INK, 0.8);
}

const RANK_PATCH: &str = "M3 1 H21 Q23 1 23 3 V30 Q23 33 20 33 H4 Q1 33 1 30 V3 Q1 1 3 1 Z";
const RANK_LAMBDA: &str = "M9 21 L12 16 L15 21";

/// `drawRankInsignia`: the cloth badge, `width` CSS px wide, top-left at (left, top).
pub fn rank_insignia(pen: &mut Pen, rank: u8, left: f64, top: f64, width: f64) {
    let k = width / 24.0;
    let local = Transform::from_row(k as f32, 0.0, 0.0, k as f32, left as f32, top as f32);
    let path = |d: &str| ink::svg_path(d).and_then(|p| p.transform(local));
    let stroke = |pen: &mut Pen, d: &str, c: Ink, lw: f64| {
        pen.stroke_dashed(path(d), c, lw * k, None, LineJoin::Round, LineCap::Round)
    };
    pen.fill(path(RANK_PATCH), A::INK);
    stroke(pen, RANK_PATCH, A::CHEVRON_EDGE, 0.8);
    let count = rank.min(3) as usize;
    let tops: &[i32] = match rank {
        1 => &[10],
        2 => &[7, 12],
        3 => &[4, 9, 14],
        _ => &[2, 7, 12],
    };
    let rockers: &[i32] = match rank {
        4 => &[22],
        5 => &[20, 25],
        6 => &[18, 23, 28],
        _ => &[],
    };
    let mut lines: Vec<String> = tops[..count.min(tops.len())]
        .iter()
        .map(|t| format!("M3 {} L12 {} L21 {}", t + 7, t, t + 7))
        .collect();
    lines.extend(
        rockers
            .iter()
            .map(|t| format!("M3 {t} Q12 {} 21 {t}", t + 4)),
    );
    for d in &lines {
        stroke(pen, d, A::CHEVRON_EDGE, 3.1);
        stroke(pen, d, A::CHEVRON, 1.35);
    }
    if rank == 6 {
        stroke(pen, RANK_LAMBDA, A::INK, 4.0);
        stroke(pen, RANK_LAMBDA, A::CHEVRON, 2.5);
    }
}

/// `farRankRect`: zoomed out, where a rank badge goes beside a roundel of half-width `half` at the origin, as (left,
/// top, width): off its upper right, over the rim and clear of the people's emblem.
fn far_rank(half: f64) -> (f64, f64, f64) {
    let width = 13.0;
    (half * 0.7, half * 0.25 - width * 34.0 / 24.0, width)
}

/// `drawBadge`: a small round badge with an icon or a label.
#[allow(clippy::too_many_arguments)]
pub fn badge(
    pen: &mut Pen,
    art: &PieceArt,
    x: f64,
    y: f64,
    r: f64,
    label: &str,
    strong: bool,
    icon: Option<&str>,
) {
    let rr = r.max(5.5);
    pen.fill(
        ink::circle(x, y, rr),
        if strong { A::RED } else { A::VELLUM },
    );
    pen.stroke(ink::circle(x, y, rr), A::INK, 1.0);
    let fg = if strong { A::VELLUM } else { A::INK };
    if let Some(icon) = icon {
        let px = rr * 1.6;
        if let Some(ic) = art.tinted(icon, fg, px * pen.dpr) {
            pen.image(&ic, x - px / 2.0, y - px / 2.0, px, px, 1.0);
        }
        return;
    }
    if let Some(f) = &art.faces {
        pen.text(
            &f.sans,
            label,
            x,
            y + 0.5,
            js_round(rr * 1.3),
            Align::Center,
            Baseline::Middle,
            fg,
            None,
        );
    }
}

/// How far below its anchor a unit's health bar drops (`drawUnit`'s `drop`).
pub fn health_drop(w: f64, mini: bool, military: bool) -> f64 {
    let mut drop = if mini { w * 0.8 } else { 0.0 };
    if mini && military {
        let s = mini_side(w);
        let py = s * 0.4 + s * 0.09 * 0.55;
        drop = drop.max(py + plaque_height(w) / 2.0 + 1.5 - (w * 1.04 + 3.0));
    }
    drop
}

/// The art a unit is painted with: its miniature (a barbarian's own raider where there is one).
pub fn figure_slug(
    art: &PieceArt,
    kind: legatum_core::types::UnitKind,
    faction: Option<Faction>,
    barbarian: bool,
) -> Option<&'static str> {
    if barbarian {
        let base = super::art::unit_art(kind)?;
        // As the web's `barbarianArtSlug`: a raider's own painting wherever `barbarian-<base>-256.png` exists.
        let own = format!("barbarian-{base}");
        if art.has_miniature(&own) {
            return Some(intern(own));
        }
        return Some(base).filter(|s| art.has_miniature(s));
    }
    super::art::unit_art_slug(kind, faction).filter(|s| art.has_miniature(s))
}

/// A slug that lives as long as the program: each distinct name is stored once, so the set stays as small as the
/// art folder.
fn intern(name: String) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(found) = names.get(name.as_str()) {
        return found;
    }
    let leaked: &'static str = Box::leak(name.into_boxed_str());
    names.insert(leaked);
    leaked
}

/// A zoomed-in unit, its anchor at (0, 0): the hull, the token, the roundel and every mark `drawUnit` adds, then
/// the stack's count.
pub fn paint_unit(art: &PieceArt, look: &UnitLook, dpr: f64) -> Pen {
    let w = look.q();
    let s = mini_side(w);
    let pad = 4f64.max((s * (MINI_HALO_R - 0.5)).ceil() + 3.0);
    let e = s / 2.0 + pad + 14.0;
    let mut pen = Pen::new(-e, -e, e, e.max(s * 1.1) + 16.0, dpr);
    let color = rgb(look.color);
    let figure = look.slug.and_then(|slug| art.miniature(slug));
    if look.embarked
        && let Some(hull) = art.miniature("transport-hull")
    {
        let hs = s * 1.15;
        pen.image(&hull, -hs / 2.0, s * 0.4 - hs * 0.48, hs, hs, 1.0);
    }
    match (&figure, look.barbarian) {
        (Some(f), true) => miniature(
            &mut pen,
            f,
            A::BARB_INK,
            w,
            A::BARB_INK,
            Some(A::BARB_BLOOD),
        ),
        (Some(f), false) => miniature(&mut pen, f, color, w, color, None),
        (None, _) => counter(&mut pen, art, &look.icon, color, look.military, w),
    }
    if !look.barbarian {
        roundel(&mut pen, art, look, -w * 0.9, -w * 0.85);
    }
    let mini = figure.is_some();
    if mini && look.military {
        let py = s * 0.4 + s * 0.09 * 0.55;
        plaque(&mut pen, art, look.era, 0.0, py, w);
    }
    if look.hp < 100 {
        health(
            &mut pen,
            look.hp,
            0.0,
            0.0,
            w,
            health_drop(w, mini, look.military),
        );
    }
    if look.military && look.rank > 0 {
        let width = (w * 0.82).clamp(16.0, 20.0);
        let height = width * 34.0 / 24.0;
        let bottom = w * 0.98 + 2.0;
        rank_insignia(
            &mut pen,
            look.rank,
            -w - width / 2.0,
            bottom - height,
            width,
        );
    }
    let bx = w * 0.95;
    if look.fortified
        && let Some(ic) = art.tinted("fortify", A::INK, 14.0 * dpr)
    {
        pen.image(&ic, bx - 5.0, w * 0.35, 12.0, 12.0, 1.0);
    }
    let by = -w * 0.85;
    match look.badge {
        Badge::None => {}
        Badge::Unsupplied => badge(&mut pen, art, bx, by, w * 0.42, "", true, Some("ui-alert")),
        Badge::Sleep => badge(
            &mut pen,
            art,
            bx,
            by,
            w * 0.38,
            "",
            false,
            Some("mark-sleep"),
        ),
        Badge::Heal => badge(
            &mut pen,
            art,
            bx,
            by,
            w * 0.38,
            "",
            false,
            Some("mark-heal"),
        ),
        Badge::AutoFire => badge(
            &mut pen,
            art,
            bx,
            by,
            w * 0.38,
            "",
            false,
            Some("mark-autofire"),
        ),
        Badge::Move => badge(
            &mut pen,
            art,
            bx,
            by,
            w * 0.38,
            "",
            false,
            Some("mark-move"),
        ),
        Badge::Order(mark) => badge(
            &mut pen,
            art,
            bx,
            by,
            w * 0.42,
            "",
            true,
            Some(mark_icon(mark)),
        ),
    }
    if look.stack > 2 {
        badge(
            &mut pen,
            art,
            -w,
            -w,
            w * 0.45,
            &look.stack.to_string(),
            true,
            None,
        );
    }
    pen
}

/// A zoomed-out unit (`drawPip`, then the far rank and health `draw` adds), its anchor at (0, 0).
pub fn paint_pip(art: &PieceArt, look: &PipLook, dpr: f64) -> Pen {
    let half = PIP_HALF;
    let mut pen = Pen::new(-24.0, -32.0, 24.0, 24.0, dpr);
    let r = half + 1.0;
    let ink_ = rgb(look.ink);
    let round = look
        .slug
        .and_then(|s| art.roundel(s, rgb(look.color), (2.0 * r * dpr).round() as u32));
    match round {
        Some(img) => {
            pen.fill(ink::circle(1.0, 1.4, r), A::SHADOW);
            pen.image(&img, -r, -r, 2.0 * r, 2.0 * r, 1.0);
            if look.barbarian {
                pen.stroke(ink::circle(0.0, 0.0, r - 1.4), A::BARB_INK, 2.8);
                pen.stroke(
                    ink::arc(0.0, 0.0, r - 1.4, r - 1.4, PI * 1.08, PI * 1.42),
                    A::BARB_BLOOD,
                    2.8,
                );
                pen.stroke(ink::circle(0.0, 0.0, r), A::INK, A::THIN);
            } else {
                pen.stroke(ink::circle(0.0, 0.0, r - 1.4), ink_, 2.6);
                pen.stroke(ink::circle(0.0, 0.0, r), A::INK, A::THIN);
                if let Some(f) = look.faction {
                    let size = (half * 1.35).max(8.0);
                    let at = (half * 0.68).max(4.0);
                    let px = (half * 1.35 * dpr).round().max(8.0);
                    if let Some(m) = art.tinted(&format!("faction-{}", faction_slug(f)), ink_, px) {
                        pen.image(&m, -at, -at, size, size, 1.0);
                    }
                }
            }
        }
        None => {
            // The parchment pip (square military, round civilian) while a kind has no roundel.
            let square = look.military || look.barbarian;
            let shape = |inset: f64| {
                if square {
                    ink::rect(
                        -half + inset,
                        -half + inset,
                        2.0 * (half - inset),
                        2.0 * (half - inset),
                    )
                } else {
                    ink::circle(0.0, 0.0, half - inset)
                }
            };
            pen.fill_with(
                shape(0.0),
                A::SHADOW,
                Transform::from_translate(1.0, 1.4),
                BlendMode::SourceOver,
            );
            pen.fill(
                shape(0.0),
                if look.barbarian {
                    A::BARB_PLATE
                } else {
                    A::PLATE
                },
            );
            let rim = if look.barbarian { 2.2 } else { 2.4 };
            pen.stroke(
                shape(rim / 2.0),
                if look.barbarian { A::BARB_INK } else { ink_ },
                rim,
            );
            pen.stroke(shape(0.0), A::INK, A::THIN);
            if look.barbarian {
                pen.fill(ink::rect(-half, -half, 2.4, 2.4), A::BARB_BLOOD);
            } else if let Some(f) = look.faction {
                let size = (half * 1.35).max(8.0);
                let px = (half * 1.35 * dpr).round().max(8.0);
                if let Some(m) = art.tinted(&format!("faction-{}", faction_slug(f)), ink_, px) {
                    pen.image(&m, -size / 2.0, -size / 2.0, size, size, 1.0);
                }
            }
        }
    }
    if look.military && look.rank > 0 {
        if look.rank >= 5 {
            pen.stroke(ink::circle(0.0, 0.0, half + 2.0), A::INK, 4.0);
            pen.stroke(ink::circle(0.0, 0.0, half + 2.0), A::CHEVRON, 2.4);
        }
        // A unit you could attack carries the strength mark there instead: it already counts promotions.
        if !look.has_strength {
            let (left, top, width) = far_rank(half);
            rank_insignia(&mut pen, look.rank, left, top, width);
        }
    }
    if look.hp < 100 {
        health(&mut pen, look.hp, 0.0, 0.0, half, 0.0);
    }
    pen
}

/// A unit's stronger/weaker comparison mark (`drawStrengthChip`), centred at (0, 0).
pub fn paint_strength(art: &PieceArt, look: &StrengthLook, dpr: f64) -> Pen {
    let scale = if look.far { 0.8 } else { 1.0 };
    let h = 14.0 * scale;
    let dir = (look.chip.theirs - look.chip.yours).signum();
    let px = js_round(11.0 * scale);
    let text = if look.far || dir == 0 {
        String::new()
    } else {
        (look.chip.theirs - look.chip.yours).abs().to_string()
    };
    let tw = match (art.faces.as_ref().map(|f| &f.sans), text.is_empty()) {
        (Some(f), false) => f.width(&text, px),
        _ => 0.0,
    };
    let tri = 8.0 * scale;
    let pw = tw + tri + if text.is_empty() { 8.0 } else { 10.0 } * scale;
    let mut pen = Pen::new(
        -pw / 2.0 - 3.0,
        -h / 2.0 - 3.0,
        pw / 2.0 + 3.0,
        h / 2.0 + 3.0,
        dpr,
    );
    strength_chip(&mut pen, art, look.chip, 0.0, 0.0, scale, look.far);
    pen
}

/// `drawStrengthChip`: an enemy's strength against your selected unit as the difference, centred at (`x`, `y`): a
/// rising red mark and "4" when it is 4 stronger, a falling green mark and "18" when it is 18 weaker, an even mark when
/// equal. `mark_only` (zoomed out) drops the number.
pub fn strength_chip(
    pen: &mut Pen,
    art: &PieceArt,
    chip: Chip,
    x: f64,
    y: f64,
    scale: f64,
    mark_only: bool,
) {
    let h = 14.0 * scale;
    let dir = (chip.theirs - chip.yours).signum();
    let color = if chip.neutral {
        A::INK
    } else if dir > 0 {
        A::BAD
    } else if dir < 0 {
        A::GOOD
    } else {
        A::INK
    };
    let px = js_round(11.0 * scale);
    let text = if mark_only || dir == 0 {
        String::new()
    } else {
        (chip.theirs - chip.yours).abs().to_string()
    };
    let face = art.faces.as_ref().map(|f| &f.sans);
    let tw = match (face, text.is_empty()) {
        (Some(f), false) => f.width(&text, px),
        _ => 0.0,
    };
    let tri = 8.0 * scale;
    let pw = tw + tri + if text.is_empty() { 8.0 } else { 10.0 } * scale;
    let left = x - pw / 2.0;
    pen.fill(
        ink::round_rect(left + 0.6, y - h / 2.0 + 1.0, pw, h, 3.0 * scale),
        A::SHADOW,
    );
    let plate = ink::round_rect(left, y - h / 2.0, pw, h, 3.0 * scale);
    pen.fill(plate.clone(), if dir == 0 { A::LIGHT } else { color });
    pen.stroke(plate, A::INK, 1.0);
    let fg = if dir == 0 { A::INK } else { A::LIGHT };
    let (tx, s) = (left + 4.0 * scale + tri / 2.0, 3.6 * scale);
    if dir > 0 {
        pen.fill(
            ink::polygon(&[(tx - s, y + s * 0.8), (tx + s, y + s * 0.8), (tx, y - s)]),
            fg,
        );
    } else if dir < 0 {
        pen.fill(
            ink::polygon(&[(tx - s, y - s * 0.8), (tx + s, y - s * 0.8), (tx, y + s)]),
            fg,
        );
    } else {
        pen.fill(ink::rect(tx - s, y - s * 0.75, 2.0 * s, s * 0.5), fg);
        pen.fill(ink::rect(tx - s, y + s * 0.25, 2.0 * s, s * 0.5), fg);
    }
    if let (Some(f), false) = (face, text.is_empty()) {
        pen.text(
            f,
            &text,
            left + 5.0 * scale + tri,
            y + 0.6,
            px,
            Align::Left,
            Baseline::Middle,
            fg,
            None,
        );
    }
}

/// `drawLockMark`: the padlock on a unit a rule holds in place, on the token's top-left shoulder, its anchor the
/// unit's (`w` its token half-width in half CSS px).
pub fn paint_lock(art: &PieceArt, w2: u32, dpr: f64) -> Pen {
    let w = w2 as f64 / 2.0;
    let (x, y, r) = (-w * 0.95, -w * 0.85, w * 0.55);
    let e = r.max(5.5) + 2.0;
    let mut pen = Pen::new(x - e, y - e, x + e, y + e, dpr);
    badge(&mut pen, art, x, y, r, "", false, Some("mark-lock"));
    pen
}

/// A target tag on the phone's map (`targetTags.ts` `drawTargetTags`): the expected result of attacking what stands
/// there. Its anchor is the tag's centre.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TagLook {
    pub text: String,
    pub tone: legatum_client::marks::TagTone,
}

/// The tag's height (`hgt`).
pub const TAG_H: f64 = 20.0;

/// The tag's text split round the marks the lettering face lacks: a lost fight's leading ▼ and a kill's trailing ✕,
/// drawn as shapes (each about the width the browser's fallback face gives them).
fn tag_parts(look: &TagLook) -> (bool, String, bool) {
    let lost = look.tone == legatum_client::marks::TagTone::Loss;
    match look.text.strip_suffix(" ✕") {
        Some(t) => (lost, t.to_string(), true),
        None if look.text == "✕" => (lost, String::new(), true),
        None => (lost, look.text.clone(), false),
    }
}

const TAG_PX: f64 = 12.0;
/// A ▼ or ✕ and the space beside it.
const TAG_MARK_W: f64 = 9.0;
const TAG_SPACE_W: f64 = 3.5;

/// The tag's width: its text's, and 12 px.
pub fn tag_width(art: &PieceArt, look: &TagLook) -> f64 {
    let (down, text, cross) = tag_parts(look);
    let tw = art
        .faces
        .as_ref()
        .map_or(0.0, |f| f.sans.width(&text, TAG_PX));
    let gap = |on: bool| {
        if on && !text.is_empty() {
            TAG_SPACE_W
        } else {
            0.0
        }
    };
    let marks = (down as u8 + cross as u8) as f64 * TAG_MARK_W + gap(down) + gap(cross);
    (tw + marks).ceil() + 12.0
}

/// `drawTargetTags` for one tag: a rounded slip, the number in 12 px bold. Damage is red, a kill is ink with ✕, a
/// fight your unit loses is paper with a red ▼, a strike an Air Defence stops is paper with ink.
pub fn paint_tag(art: &PieceArt, look: &TagLook, dpr: f64) -> Pen {
    use legatum_client::marks::TagTone;
    let w = tag_width(art, look);
    let h = TAG_H;
    let mut pen = Pen::new(
        -w / 2.0 - 2.0,
        -h / 2.0 - 2.0,
        w / 2.0 + 2.0,
        h / 2.0 + 2.0,
        dpr,
    );
    let (bg, fg, rim) = match look.tone {
        TagTone::Kill => (A::INK, A::VELLUM, A::VELLUM),
        TagTone::Loss => (A::VELLUM, A::RED, A::RED),
        TagTone::Stopped => (A::VELLUM, A::INK, A::INK),
        TagTone::Hit => (A::RED, A::VELLUM, A::VELLUM),
    };
    let slip = ink::round_rect(-w / 2.0, -h / 2.0, w, h, h / 2.0);
    pen.fill(slip.clone(), bg);
    pen.stroke(slip, rim, 1.5);
    let (down, text, cross) = tag_parts(look);
    let face = art.faces.as_ref().map(|f| &f.sans);
    let tw = face.map_or(0.0, |f| f.width(&text, TAG_PX));
    let gap = |on: bool| {
        if on && !text.is_empty() {
            TAG_SPACE_W
        } else {
            0.0
        }
    };
    let total = tw + (down as u8 + cross as u8) as f64 * TAG_MARK_W + gap(down) + gap(cross);
    let mut x = -total / 2.0;
    let y = 0.5;
    if down {
        let (cx, s) = (x + TAG_MARK_W / 2.0, 3.6);
        pen.fill(
            ink::polygon(&[(cx - s, y - s * 0.8), (cx + s, y - s * 0.8), (cx, y + s)]),
            fg,
        );
        x += TAG_MARK_W + gap(true);
    }
    if let Some(f) = face {
        pen.text(
            f,
            &text,
            x,
            y,
            TAG_PX,
            Align::Left,
            Baseline::Middle,
            fg,
            None,
        );
    }
    x += tw + gap(cross);
    if cross {
        let (cx, s) = (x + TAG_MARK_W / 2.0, 3.2);
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to((cx - s) as f32, (y - s) as f32);
        pb.line_to((cx + s) as f32, (y + s) as f32);
        pb.move_to((cx + s) as f32, (y - s) as f32);
        pb.line_to((cx - s) as f32, (y + s) as f32);
        pen.stroke_dashed(pb.finish(), fg, 1.8, None, LineJoin::Round, LineCap::Round);
    }
    pen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_rank_badge_stands_clear_of_the_peoples_emblem() {
        let (left, top, width) = far_rank(PIP_HALF);
        // `paint_pip` draws the emblem 0.68 of the half-width to each side of the centre.
        assert!(left >= PIP_HALF * 0.68);
        // The web's figures (`farRankRect` in sprites.ts, held to the same numbers by its own test).
        assert!((left - 5.6).abs() < 1e-9);
        assert!((top + 16.42).abs() < 0.01);
        assert_eq!(width, 13.0);
    }
}
