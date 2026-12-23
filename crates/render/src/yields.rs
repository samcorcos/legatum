//! The Yields overlay's icons (`app/src/map/yieldIcons.ts`): each yield its icon repeated once per point, in small
//! clusters near the foot of the hex, ringed in parchment so they read on any terrain. Five or more of a kind show one
//! icon and a numeral. Zoomed out, one dot per kind; at the widest views, nothing.
//!
//! Not yet as the web: a cluster does not step aside for a neighbouring town or a city banner (`clusterOffset`), and a
//! natural wonder's "+25%" never folds into the icons (the wonder's pill always shows it, [`crate::pieces`]).

use std::sync::Arc;

use legatum_client::lens::YieldTile;
use tiny_skia::Pixmap;

use crate::pieces::art::PieceArt;
use crate::pieces::ink::{self, Align, Baseline, Ink, Pen, atlas};

/// The cluster's order, left to right (`YIELD_ORDER`).
const KINDS: [(&str, Ink); 4] = [
    ("yield-food", Ink::hex(0x4e762e)),
    ("yield-production", Ink::hex(0x965020)),
    ("yield-gold", Ink::hex(0x80620d)),
    ("yield-science", Ink::hex(0x236b92)),
];
/// `RIM.atlas`: the parchment hairline round each glyph.
const RIM: Ink = Ink::rgba(247, 241, 227, 0.92);
const NUMERAL: Ink = Ink::hex(0x2b2419);
/// `COLLAPSE_AT`.
const COLLAPSE_AT: i32 = 5;
/// `ATLAS.pen.heavy`.
const HEAVY: f64 = 2.2;

/// How a tile's yields show at a zoom (`yieldDetail`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Icons,
    Dots,
    None,
}

/// `yieldDetail`: icons from a comfortable zoom, dots zoomed out, nothing at the widest views.
pub fn detail(hex_px: f64) -> Detail {
    if hex_px >= 18.0 {
        Detail::Icons
    } else if hex_px >= 11.0 {
        Detail::Dots
    } else {
        Detail::None
    }
}

/// `yieldIconSize`.
pub fn icon_size(hex_px: f64) -> f64 {
    (hex_px * 0.36).clamp(7.0, 17.0)
}

/// The tile's four yields, food first.
pub fn values(t: &YieldTile) -> [i32; 4] {
    [
        t.yields.food,
        t.yields.production,
        t.yields.gold,
        t.yields.science,
    ]
}

/// One icon of a cluster: which kind, its centre from the cluster's centre, and a numeral for a collapsed stack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub kind: usize,
    pub x: f64,
    pub y: f64,
    pub numeral: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    pub marks: Vec<Mark>,
    pub width: f64,
    pub height: f64,
}

/// `yieldCluster` without a bonus: same-kind icons overlap like a Civ stack (1 alone, 2 side by side, 3 as a
/// triangle, 4 as a square, 5 or more one icon and a numeral). Zero or less draws nothing.
pub fn cluster(values: [i32; 4], icon: f64) -> Cluster {
    let (step, gap) = (icon * 0.68, icon * 0.2);
    let numeral_w = |v: i32| icon * (0.12 + 0.56 * v.to_string().len() as f64);
    struct Group {
        kind: usize,
        value: i32,
        collapsed: bool,
        n: i32,
        width: f64,
        height: f64,
    }
    let groups: Vec<Group> = values
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > 0)
        .map(|(kind, &value)| {
            let collapsed = value >= COLLAPSE_AT;
            let n = if collapsed { 1 } else { value };
            let cols = if n == 1 { 1.0 } else { 2.0 };
            Group {
                kind,
                value,
                collapsed,
                n,
                width: icon + (cols - 1.0) * step + if collapsed { numeral_w(value) } else { 0.0 },
                height: icon + if n > 2 { step } else { 0.0 },
            }
        })
        .collect();
    if groups.is_empty() {
        return Cluster {
            marks: Vec::new(),
            width: 0.0,
            height: 0.0,
        };
    }
    let width = groups.iter().map(|g| g.width).sum::<f64>() + gap * (groups.len() - 1) as f64;
    let height = groups.iter().map(|g| g.height).fold(0.0, f64::max);
    let mut marks = Vec::new();
    let mut left = -width / 2.0;
    for g in &groups {
        // The bottom row's centre.
        let base = height / 2.0 - icon.min(height) / 2.0;
        let at = |col: f64, row: f64, numeral: Option<i32>| Mark {
            kind: g.kind,
            x: left + icon / 2.0 + col * step,
            y: base - row * step,
            numeral,
        };
        if g.collapsed {
            marks.push(at(0.0, 0.0, Some(g.value)));
        } else {
            let spots: &[(f64, f64)] = match g.n {
                1 => &[(0.0, 0.0)],
                2 => &[(0.0, 0.0), (1.0, 0.0)],
                3 => &[(0.5, 1.0), (0.0, 0.0), (1.0, 0.0)],
                _ => &[(0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (1.0, 0.0)],
            };
            marks.extend(spots.iter().map(|&(c, r)| at(c, r, None)));
        }
        left += g.width + gap;
    }
    Cluster {
        marks,
        width,
        height,
    }
}

/// `fittedCluster` without a bonus: a crowded tile shrinks its icons (to 0.6 of their size at most) rather than spill
/// into the neighbouring hexes.
pub fn fitted(values: [i32; 4], hex_px: f64) -> (Cluster, f64) {
    let icon = icon_size(hex_px);
    let budget = hex_px * 1.2;
    let c = cluster(values, icon);
    if c.width <= budget {
        return (c, icon);
    }
    let size = (icon * budget / c.width).max(icon * 0.6);
    (cluster(values, size), size)
}

/// One tile's yields painted at `hex_px` CSS px a hex, at `dpr`, with the hex's centre at the origin (`drawYieldIcons`
/// with no covers: the cluster's foot at 0.64 of the hex radius below the centre). `heavy`: a deeper rim for the
/// Settle lens's greens. None when nothing shows at this zoom.
pub fn paint(
    art: &PieceArt,
    values: [i32; 4],
    hex_px: f64,
    heavy: bool,
    dpr: f64,
) -> Option<(Arc<Pixmap>, (f64, f64))> {
    let r = hex_px;
    match detail(r) {
        Detail::None => None,
        Detail::Dots => {
            let kinds: Vec<usize> = (0..4).filter(|&k| values[k] > 0).collect();
            if kinds.is_empty() {
                return None;
            }
            let dot = (r * 0.13).max(2.2);
            let span = (kinds.len() as f64) * dot * 2.6 + 4.0;
            let mut pen = Pen::new(-span, r * 0.55 - dot - 2.0, span, r * 0.55 + dot + 2.0, dpr);
            for (i, &k) in kinds.iter().enumerate() {
                let x = (i as f64 - (kinds.len() - 1) as f64 / 2.0) * dot * 2.6;
                pen.fill(ink::circle(x, r * 0.55, dot), KINDS[k].1);
                pen.stroke(ink::circle(x, r * 0.55, dot), RIM, atlas::THIN);
            }
            Some(pen.finish())
        }
        Detail::Icons => {
            let (c, size) = fitted(values, r);
            if c.marks.is_empty() {
                return None;
            }
            let pad = (dpr * if heavy { 1.8 } else { 1.0 }).round().max(1.0);
            let top = r * 0.64 - c.height;
            let oy = top + c.height / 2.0;
            let margin = size + 4.0;
            let mut pen = Pen::new(
                -c.width / 2.0 - margin,
                top - margin,
                c.width / 2.0 + margin,
                top + c.height + margin,
                dpr,
            );
            let px = (size * dpr).round();
            let faces = art.faces.as_ref();
            for m in &c.marks {
                let (name, fill) = KINDS[m.kind];
                let (x, y) = (m.x - size / 2.0, oy + m.y - size / 2.0);
                if let (Some(rim), Some(glyph)) =
                    (art.tinted(name, RIM, px), art.tinted(name, fill, px))
                {
                    let w = glyph.w as f64 / dpr;
                    // The rim: the glyph in parchment, stepped round it a device pixel or two (`rimmed`).
                    for a in 0..8 {
                        let t = a as f64 * std::f64::consts::FRAC_PI_4;
                        let (dx, dy) =
                            ((t.cos() * pad).round() / dpr, (t.sin() * pad).round() / dpr);
                        pen.image(&rim, x + dx, y + dy, w, w, 1.0);
                    }
                    pen.image(&glyph, x, y, w, w, 1.0);
                }
                if let (Some(n), Some(f)) = (m.numeral, faces) {
                    let (tx, ty) = (m.x + size / 2.0 + size * 0.06, oy + m.y + size * 0.18);
                    pen.text(
                        &f.sans,
                        &n.to_string(),
                        tx,
                        ty,
                        (size * 0.82).round(),
                        Align::Left,
                        Baseline::Middle,
                        NUMERAL,
                        Some((RIM, HEAVY)),
                    );
                }
            }
            Some(pen.finish())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_as_the_web_does() {
        // 2 Food side by side, 3 Production as a triangle, nothing for zero.
        let c = cluster([2, 3, 0, 0], 10.0);
        assert_eq!(c.marks.len(), 5);
        assert_eq!(c.marks.iter().filter(|m| m.kind == 0).count(), 2);
        assert!((c.height - (10.0 + 6.8)).abs() < 1e-9);
        // 5 or more: one icon and its numeral.
        let c = cluster([0, 0, 7, 0], 10.0);
        assert_eq!(
            c.marks,
            vec![Mark {
                kind: 2,
                x: c.marks[0].x,
                y: c.marks[0].y,
                numeral: Some(7)
            }]
        );
        assert!(cluster([0, 0, 0, 0], 10.0).marks.is_empty());
    }

    #[test]
    fn a_crowded_tile_shrinks_to_fit_its_hex() {
        let (c, size) = fitted([4, 4, 4, 4], 24.0);
        assert!(size < icon_size(24.0));
        assert!(c.width <= 24.0 * 1.2 + 1e-9 || size == icon_size(24.0) * 0.6);
    }

    #[test]
    fn detail_follows_the_zoom() {
        assert_eq!(detail(24.0), Detail::Icons);
        assert_eq!(detail(14.0), Detail::Dots);
        assert_eq!(detail(8.0), Detail::None);
    }
}
