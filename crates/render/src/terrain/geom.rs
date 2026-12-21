//! Hex outlines as the web map traces them (`grid.ts` `hexPath`, `tilesInRect`; terrain.ts `wobblyHex`), in world
//! coordinates mapped to a layer's pixels by `map` (so paths are built in f64 and handed to tiny-skia in pixels).

use std::sync::OnceLock;

use tiny_skia::PathBuilder;

use crate::noise::{HEX_SIZE, HEX_W, ROW_H, js_round, rnd};

/// Corner k (0..5) at angle 60k - 30 degrees, unit radius. Edge e runs from corner e to e + 1.
pub fn corners() -> &'static [[f64; 2]; 6] {
    static C: OnceLock<[[f64; 2]; 6]> = OnceLock::new();
    C.get_or_init(|| {
        std::array::from_fn(|k| {
            let a = ((60.0 * k as f64 - 30.0) * std::f64::consts::PI) / 180.0;
            [a.cos(), a.sin()]
        })
    })
}

/// World to layer pixels.
pub trait Map: Fn(f64, f64) -> (f32, f32) + Copy {}
impl<T: Fn(f64, f64) -> (f32, f32) + Copy> Map for T {}

pub fn hex_path(pb: &mut PathBuilder, cx: f64, cy: f64, rad: f64, ccw: bool, map: impl Map) {
    let c = corners();
    let at = |k: usize| map(cx + c[k][0] * rad, cy + c[k][1] * rad);
    let order: [usize; 6] = if ccw {
        [5, 4, 3, 2, 1, 0]
    } else {
        [0, 1, 2, 3, 4, 5]
    };
    let (x, y) = at(order[0]);
    pb.move_to(x, y);
    for &k in &order[1..] {
        let (x, y) = at(k);
        pb.line_to(x, y);
    }
    pb.close();
}

/// A hex outline with every corner and edge point nudged by noise keyed to its world position, so two hexes sharing
/// an edge trace the same wobbly line and biome boundaries stop following the grid.
pub fn wobbly_hex(pb: &mut PathBuilder, cx: f64, cy: f64, size: f64, map: impl Map) {
    let a_amp = HEX_SIZE * 0.36;
    let nudge = |x: f64, y: f64| {
        let kx = js_round(x / 3.0) as i64 + 5000;
        let ky = js_round(y / 3.0) as i64 + 5000;
        (
            x + (rnd(kx, ky, 71) - 0.5) * a_amp,
            y + (rnd(kx, ky, 72) - 0.5) * a_amp,
        )
    };
    let k = size / HEX_SIZE;
    let c = corners();
    for e in 0..6 {
        let (a, b) = (c[e], c[(e + 1) % 6]);
        let (ax, ay) = (cx + a[0] * HEX_SIZE, cy + a[1] * HEX_SIZE);
        let (bx, by) = (cx + b[0] * HEX_SIZE, cy + b[1] * HEX_SIZE);
        for q in 0..4 {
            let t = q as f64 / 4.0;
            let (px, py) = nudge(ax + (bx - ax) * t, ay + (by - ay) * t);
            let (x, y) = map(cx + (px - cx) * k, cy + (py - cy) * k);
            if e == 0 && q == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
    }
    pb.close();
}

/// Tile indices whose hex may overlap the world rect.
pub fn tiles_in_rect(x0: f64, y0: f64, x1: f64, y1: f64, w: i32, h: i32) -> Vec<usize> {
    let r0 = ((y0 - HEX_SIZE) / ROW_H).floor().max(0.0) as i32;
    let r1 = (((y1 + HEX_SIZE) / ROW_H).ceil() as i32).min(h - 1);
    let c0 = (x0 / HEX_W - 1.0).floor().max(0.0) as i32;
    let c1 = ((x1 / HEX_W + 0.5).ceil() as i32).min(w - 1);
    let mut out = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            out.push((r * w + c) as usize);
        }
    }
    out
}

/// Below this many pixels per hex radius the map is zoomed out (`isFar`).
pub fn is_far(hex_px: f64) -> bool {
    hex_px < 22.0
}
