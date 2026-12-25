//! How far things keep clear of the roads.
use crate::geom::{HEX_SIZE, HEX_W};

/// Half the width of a road (`roads.rs`).
pub(super) const ROAD: f32 = 0.085 * HEX_SIZE;

fn distance([x, y]: [f32; 2], [ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6);
    let t = t.clamp(0., 1.);
    (x - ax - t * dx).hypot(y - ay - t * dy)
}

/// How far a place lies from the middle of a tile's own road, both counted from the tile's middle. The road runs as
/// the 2D map draws it: a bend through the edges' middles, or a star where three or more meet.
pub(super) fn from_road(at: [f32; 2], road: u8) -> f32 {
    let gate = |e: usize| {
        let a = e as f32 * std::f32::consts::FRAC_PI_3;
        [0.5 * HEX_W * a.cos(), 0.5 * HEX_W * a.sin()]
    };
    let gates: Vec<_> = (0..6).filter(|e| road >> e & 1 == 1).map(gate).collect();
    if let [a, b] = gates[..] {
        let on = |k: u8| {
            let t = f32::from(k) / 6.;
            [0, 1].map(|i| (1. - t) * (1. - t) * a[i] + t * t * b[i])
        };
        return (0..6)
            .map(|k| distance(at, on(k), on(k + 1)))
            .fold(f32::MAX, f32::min);
    }
    gates
        .iter()
        .map(|&g| distance(at, [0.; 2], g))
        .fold(f32::MAX, f32::min)
}
