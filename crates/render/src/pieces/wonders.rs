//! A natural wonder's bonus on its tile (`drawWonderBadges` in `app/src/map/wonderArt.ts`): zoomed in, "+25%" and the
//! yield's icon on a parchment pill; zoomed out, the wonder's seal with a pip in the yield's colour.
//!
//! The pill keeps clear of banners and towns, and of a unit resting on the tile where it can. The native map draws no
//! tile yields yet, so the web's other case (the bonus folded into the yield icons) does not arise here.

use legatum_core::types::Yields;
use legatum_core::view::PlayerView;
use legatum_core::wonders::Wonder;

use super::art::PieceArt;
use super::fx::PieceFx;
use super::ink::{self, Align, Baseline, Ink, Pen, atlas as A};
use super::layout::{CssCamera, FAR_HEX_PX, HEX_SIZE, Piece, Placed, Rect, token_half};
use crate::terrain::overlay::town_cover;
use crate::terrain::towns::CityArt;

/// The badge's size. The web shrinks it to 10 px as the map zooms out; no text on a phone goes under 12.
const FONT: f64 = 12.0;
const ICON: f64 = FONT * 1.05;
const HEIGHT: f64 = FONT * 1.5;
const TEXT: &str = "+25%";

/// The yield a wonder raises, as its icon and ink (`YIELD_FILL` in `yieldIcons.ts`).
fn mark(yields: Boost) -> (&'static str, Ink) {
    match yields {
        Boost::Food => ("yield-food", Ink::hex(0x4e762e)),
        Boost::Production => ("yield-production", Ink::hex(0x965020)),
        Boost::Gold => ("yield-gold", Ink::hex(0x80620d)),
        Boost::Science => ("yield-science", Ink::hex(0x236b92)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Boost {
    Food,
    Production,
    Gold,
    Science,
}

/// Which yield the rules raise for a wonder.
pub fn boost(w: Wonder) -> Boost {
    let b = w.bonus(Yields::new(4, 4, 4, 4));
    if b.food > 0 {
        Boost::Food
    } else if b.production > 0 {
        Boost::Production
    } else if b.gold > 0 {
        Boost::Gold
    } else {
        Boost::Science
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WonderLook {
    pub boost: Boost,
    /// Zoomed out: the seal and its pip.
    pub far: bool,
}

/// The pill's width in CSS px.
fn width(art: &PieceArt) -> f64 {
    let text = art
        .faces
        .as_ref()
        .map_or(FONT * 0.66 * TEXT.len() as f64, |f| {
            f.sans.width(TEXT, FONT)
        });
    FONT * 0.6 + text + FONT * 0.15 + ICON
}

/// `clusterShift` (`yieldIcons.ts`): how far a box slides sideways off the covers it grazes, a quarter hex at most.
fn shift(x: f64, top: f64, w: f64, h: f64, r: f64, covers: &[Rect]) -> f64 {
    const GAP: f64 = 4.0;
    let mut dx = 0.0;
    for &(cx, cy, cw, ch) in covers {
        if top >= cy + ch || top + h <= cy {
            continue;
        }
        let (left, right) = (x + dx - w / 2.0, x + dx + w / 2.0);
        if right + GAP <= cx || left - GAP >= cx + cw {
            continue;
        }
        dx += if x < cx + cw / 2.0 {
            cx - GAP - right
        } else {
            cx + cw + GAP - left
        };
    }
    dx.clamp(-r * 0.25, r * 0.25)
}

/// `wonderBadgeAt`: the pill's centre for a tile centred at (`x`, `cy`) with hex radius `r`, and whether a unit's
/// counter still covers it there. The top of the hex first, then the bottom, a little above the top, the middle:
/// the first clear of `hard` (banners, towns) and `soft` (counters), else clear of `hard`, else the least covered.
fn badge_at(x: f64, cy: f64, r: f64, w: f64, hard: &[Rect], soft: &[Rect]) -> (f64, f64, bool) {
    let dy = -r * 0.38;
    let pad = (r * 0.12).max(4.0);
    let grow = |c: &Rect| (c.0 - pad, c.1 - pad, c.2 + pad * 2.0, c.3 + pad * 2.0);
    let hard: Vec<Rect> = hard.iter().map(grow).collect();
    let soft: Vec<Rect> = soft.iter().map(grow).collect();
    let covered = |covers: &[Rect], b: Rect| -> f64 {
        covers
            .iter()
            .map(|c| {
                ((c.0 + c.2).min(b.0 + b.2) - c.0.max(b.0)).max(0.0)
                    * ((c.1 + c.3).min(b.1 + b.3) - c.1.max(b.1)).max(0.0)
            })
            .sum()
    };
    let slots = [dy, -dy, dy * 1.5, 0.0].map(|dy| {
        let (y, top) = (cy + dy, cy + dy - HEIGHT / 2.0);
        let bx = x + shift(x, top, w, HEIGHT, r, &hard);
        let b = (bx - w / 2.0, top, w, HEIGHT);
        (bx, y, covered(&hard, b), covered(&soft, b))
    });
    // The first of the least (`min_by` keeps the first of equals), as the web's stable sorts pick.
    let clear = slots.iter().filter(|s| s.2 == 0.0);
    let pick = clear
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .or_else(|| slots.iter().min_by(|a, b| a.2.total_cmp(&b.2)))
        .expect("four slots");
    (pick.0, pick.1, pick.3 > 0.0)
}

/// Every known wonder's badge on screen: those that go under the units, then those a counter would hide, which go over
/// them. `banners` are the city banners' covers. `wonder_tiles`, when provided, avoids scanning all tiles.
pub(super) fn place(
    view: &PlayerView,
    art: &PieceArt,
    towns: Option<&CityArt>,
    cam: CssCamera,
    banners: &[Rect],
    fx: Option<&PieceFx>,
    wonder_tiles: Option<&[usize]>,
) -> (Vec<Placed>, Vec<Placed>) {
    let (mut under, mut over) = (Vec::new(), Vec::new());
    if view.width <= 0 || view.height <= 0 {
        return (under, over);
    }
    if let Some(indices) = wonder_tiles
        && indices.is_empty()
    {
        return (under, over);
    }
    let hex_px = HEX_SIZE * cam.zoom;
    let far = hex_px < FAR_HEX_PX;
    let w = width(art);
    let mut visit = |i: usize| {
        let t = &view.tiles[i];
        let Some(wonder) = t.wonder.filter(|_| t.explored) else {
            return;
        };
        let (c, r) = (i as i32 % view.width, i as i32 / view.width);
        let (x, y) = cam.screen(crate::geom::center(c, r));
        if x < -90.0 || x > cam.w + 90.0 || y < -90.0 || y > cam.h + 90.0 {
            return;
        }
        let mut badge = Placed {
            piece: Piece::Wonder(WonderLook {
                boost: boost(wonder),
                far,
            }),
            x,
            y,
            alpha: if t.visible { 1.0 } else { 0.78 },
            snap_css: false,
        };
        if far {
            under.push(badge);
            return;
        }
        let tile = legatum_core::hex::Hex::from_offset(c, r);
        let mut hard = banners.to_vec();
        // A town reaches its neighbours' hexes and no further.
        for city in view.cities.iter().filter(|c| c.pos.distance(tile) <= 2) {
            if let Some(b) = towns.and_then(|art| town_cover(view, art, city)) {
                let (x0, y0) = cam.screen([b.0[0] as f32, b.0[1] as f32]);
                let (x1, y1) = cam.screen([b.0[2] as f32, b.0[3] as f32]);
                hard.push((x0, y0, x1 - x0, y1 - y0));
            }
        }
        let half = token_half(hex_px);
        let soft: Vec<Rect> = view
            .units
            .iter()
            .filter(|u| u.pos == tile)
            .map(|u| {
                let (x, y) = match fx.and_then(|fx| fx.unit_at(u.id)).map(|p| cam.at(p)) {
                    Some(p) => (p.x, p.y),
                    None => (x, y),
                };
                (x - half, y - half, half * 2.0, half * 2.0)
            })
            .collect();
        let (bx, by, hidden) = badge_at(x, y, hex_px, w, &hard, &soft);
        (badge.x, badge.y) = (bx, by);
        if hidden { &mut over } else { &mut under }.push(badge);
    };
    match wonder_tiles {
        Some(indices) => {
            for &i in indices {
                visit(i);
            }
        }
        None => {
            for i in 0..view.tiles.len() {
                visit(i);
            }
        }
    }
    (under, over)
}

/// The badge centred at (0, 0) (`drawPill`), or the far seal and its pip (`drawFarWonder`).
pub fn paint(art: &PieceArt, look: &WonderLook, dpr: f64) -> Pen {
    const EDGE: Ink = Ink::hex(0x564932);
    let (icon, ink) = mark(look.boost);
    if look.far {
        let mut pen = Pen::new(-9.0, -13.0, 13.0, 9.0, dpr);
        pen.fill(ink::circle(0.0, 0.0, 7.0), Ink::hex(0xf3ead4));
        pen.stroke(ink::circle(0.0, 0.0, 7.0), EDGE, 1.3);
        let star: Vec<(f64, f64)> = (0..8)
            .map(|k| {
                let (sin, cos) = (std::f64::consts::FRAC_PI_4 * k as f64).sin_cos();
                let r = if k % 2 == 0 { 5.0 } else { 2.2 };
                (sin * r, -cos * r)
            })
            .collect();
        pen.fill(ink::polygon(&star), Ink::hex(0x55776d));
        pen.fill(ink::circle(7.0, -7.0, 3.6), ink);
        pen.stroke(ink::circle(7.0, -7.0, 3.6), A::VELLUM, 1.2);
        return pen;
    }
    let w = width(art);
    let (left, top) = (-w / 2.0, -HEIGHT / 2.0);
    let mut pen = Pen::new(left - 2.0, top - 2.0, -left + 2.0, -top + 2.0, dpr);
    let pill = || ink::round_rect(left, top, w, HEIGHT, HEIGHT / 2.0);
    pen.fill(pill(), Ink::rgba(247, 241, 227, 0.95));
    pen.stroke(pill(), EDGE, A::THIN);
    if let Some(f) = &art.faces {
        pen.text(
            &f.sans,
            TEXT,
            left + FONT * 0.3,
            FONT * 0.04,
            FONT,
            Align::Left,
            Baseline::Middle,
            A::INK,
            None,
        );
    }
    if let Some(ic) = art.tinted(icon, ink, ICON * dpr) {
        let x = left + w - ICON - FONT * 0.3;
        pen.image(&ic, x, -ICON / 2.0, ICON, ICON, 1.0);
    }
    pen
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 43.2;
    const W: f64 = 52.0;

    #[test]
    fn each_wonder_shows_the_yield_the_web_names() {
        let web = include_str!("../../../../app/src/wonders.ts");
        for w in Wonder::ALL {
            let row = web
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("{w:?}: {{")))
                .unwrap_or_else(|| panic!("{w:?} in wonders.ts"));
            let word = format!("yield: '{}'", format!("{:?}", boost(w)).to_lowercase());
            assert!(row.contains(&word), "{w:?}: {word} not in {row}");
        }
        assert!(web.contains("WONDER_PERCENT = 25;"));
    }

    #[test]
    fn the_pill_steps_off_banners_and_counters() {
        let top = 100.0 - R * 0.38;
        let bottom = 100.0 + R * 0.38;
        assert_eq!(badge_at(100.0, 100.0, R, W, &[], &[]), (100.0, top, false));
        // A banner across the top of the hex: the bottom.
        let banner = (40.0, 60.0, 120.0, 25.0);
        let (x, y, hidden) = badge_at(100.0, 100.0, R, W, &[banner], &[]);
        assert_eq!((x, y, hidden), (100.0, bottom, false));
        // A counter covers every slot: the first of the least covered, drawn over the unit.
        let h = token_half(R);
        let counter = (100.0 - h, 100.0 - h, 2.0 * h, 2.0 * h);
        let (_, y, hidden) = badge_at(100.0, 100.0, R, W, &[], &[counter]);
        assert_eq!((y, hidden), (100.0 - R * 0.57, true));
        // A town grazing its side: it slides away, a quarter hex at most.
        let town = (120.0, 60.0, 60.0, 80.0);
        let (x, _, _) = badge_at(100.0, 100.0, R, W, &[town], &[]);
        assert_eq!(x, 100.0 - R * 0.25);
    }
}
