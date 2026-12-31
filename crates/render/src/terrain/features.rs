//! Placement of ground accents and sawmills on the board.

use crate::forest::Tree;
use crate::noise::{HEX_SIZE, center_x, center_y, neighbor_index, rnd};
use legatum_core::types::Terrain;

/// How far a sawmill steps sideways, away from a city banner (`BANNER_SHIFT`).
const BANNER_SHIFT: f64 = HEX_SIZE * 0.22;

/// The ground accent of an open tile (`groundFeature`): about one tile in ten, off centre, apart from its neighbours.
/// (x, y, size) in mockup units and whether it is the dune.
pub(crate) fn ground_feature(t: Terrain, c: i64, rr: i64) -> Option<(f64, f64, f64, bool)> {
    let k = match t {
        Terrain::Grassland => 0,
        Terrain::Plains => 1,
        Terrain::Desert => 2,
        _ => return None,
    };
    let salt = 901 + k;
    let score = rnd(c, rr, salt);
    if score >= 0.2 {
        return None;
    }
    let near: [(i64, i64); 6] = if rr & 1 == 1 {
        [(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)]
    } else {
        [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)]
    };
    if near
        .iter()
        .any(|&(dc, dr)| rnd(c + dc, rr + dr, salt) < score)
    {
        return None;
    }
    let angle = rnd(c, rr, 902) * std::f64::consts::PI * 2.0;
    let radius = 15.0 + rnd(c, rr, 903) * 4.0;
    let dune = t == Terrain::Desert;
    Some((
        angle.cos() * radius,
        angle.sin() * radius,
        if dune { 29.0 } else { 27.0 },
        dune,
    ))
}
/// `millShift` in `app/src/map/terrain.ts`: the shift away from a city banner.
pub(crate) fn banner_shift(i: usize, w: i32, h: i32, is_city: &dyn Fn(usize) -> bool) -> f64 {
    let city = |e: usize| neighbor_index(i, e, w, h).is_some_and(is_city);
    if city(1) {
        -BANNER_SHIFT
    } else if city(2) {
        BANNER_SHIFT
    } else {
        0.0
    }
}

/// `millTreeRole`: what one of a mill hex's trees becomes, by its offset from the hex centre.
fn mill_role(dx: f64, dy: f64, pick: f64, shift: f64) -> u8 {
    if ((dx - shift) / 1.35).hypot(dy) < HEX_SIZE * 0.26 {
        return 0; // cleared
    }
    if (dx / 1.35).hypot(dy) < HEX_SIZE * 0.66 && pick < 0.5 {
        return 1; // logs
    }
    2
}

/// `millTreePick` and `millTreeRole` for a tree of a mill hex: its role, and which log stack it may become. Keyed by the
/// tree's position, so another placing draws the same mill.
pub(crate) fn mill_tree(tr: &Tree, w: i32, shift: f64) -> (u8, usize) {
    let (ix, iy) = (
        crate::noise::js_round(tr.x * 4.0) as i64,
        crate::noise::js_round(tr.y * 4.0) as i64,
    );
    let (dx, dy) = (tr.x - center_x(tr.tile, w), tr.y - center_y(tr.tile, w));
    let log = (rnd(ix, iy, 313) * 8.0).floor() as usize;
    (mill_role(dx, dy, rnd(ix, iy, 311), shift), log)
}
