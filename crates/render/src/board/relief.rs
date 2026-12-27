//! The shape of a hill, round the middle of its own hex: smooth, rolling humps leaning on each other, with gentle
//! folds running down their slopes. Mountains are in `peaks`.
use crate::noise::{hash3, rnd};

/// How far from its middle a hill reaches.
pub const REACH: f32 = 36.;
/// Ground this far from the middle is nearly level, for a piece to stand on, and the slope has its own shape again at
/// the second.
const STAND: [f32; 2] = [8., 21.];

type Hump = [f32; 4];
/// Four hills. Each hump is its place, its height and its reach, in hexes (centre to corner, north up).
const SHAPES: [&[Hump]; 4] = [
    &[
        [0.10, 0.16, 0.46, 0.74],
        [-0.34, -0.20, 0.33, 0.60],
        [0.40, -0.26, 0.27, 0.52],
    ],
    &[
        [-0.14, 0.14, 0.43, 0.76],
        [0.36, 0.04, 0.32, 0.56],
        [0.02, -0.40, 0.24, 0.48],
    ],
    &[
        [-0.32, 0.10, 0.40, 0.62],
        [0.34, 0.02, 0.44, 0.62],
        [0.0, -0.44, 0.18, 0.42],
    ],
    &[
        [-0.42, 0.26, 0.30, 0.52],
        [-0.02, 0.06, 0.42, 0.60],
        [0.40, -0.20, 0.31, 0.54],
    ],
];

pub struct Hill {
    /// Place, height, reach and where the folds begin, in map units.
    humps: Vec<[f32; 5]>,
    level: f32,
    salt: i32,
}

pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Smooth noise about 0, up to a half either way, with blobs one unit of (`u`, `v`) wide.
pub fn swell(u: f32, v: f32, salt: i32) -> f32 {
    let (i, j) = (u.floor(), v.floor());
    let (s, t) = (smooth(0., 1., u - i), smooth(0., 1., v - j));
    let c = |a, b| hash3(i as i32 + a, j as i32 + b, salt) as f32 - 0.5;
    (c(0, 0) * (1. - s) + c(1, 0) * s) * (1. - t) + (c(0, 1) * (1. - s) + c(1, 1) * s) * t
}

/// The higher of two heights, with a gentle rolling saddle between.
fn joined(a: f32, b: f32) -> f32 {
    let k = 1.4;
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0., 1.);
    a * (1. - h) + b * h + k * h * (1. - h)
}

impl Hill {
    pub fn new(col: i32, row: i32) -> Self {
        let r = |salt: i64| rnd(col.into(), row.into(), salt) as f32;
        let humps = SHAPES[(r(1) * 4.) as usize % 4];
        // The same shape again looks different the other way about.
        let flip = if r(2) < 0.5 { -36. } else { 36. };
        let humps = humps.iter().enumerate().map(|(k, h)| {
            let size = 0.94 + 0.12 * r(10 + k as i64);
            [
                flip * h[0],
                -36. * h[1],
                36. * h[2] * size,
                36. * h[3],
                3. * r(20 + k as i64),
            ]
        });
        let mut hill = Self {
            humps: humps.collect(),
            level: 0.,
            salt: col * 71 + row,
        };
        // The top, not the middle height, which would stand every piece in a bowl with its rim behind the grass.
        let round = (0..12).map(|k| (k as f32 * std::f32::consts::FRAC_PI_6).sin_cos());
        hill.level = round
            .map(|(s, c)| hill.slope(9. * c, 9. * s))
            .fold(0., f32::max);
        hill
    }

    fn slope(&self, x: f32, y: f32) -> f32 {
        let edge = {
            let (dx, dy) = (x.abs(), y.abs());
            1. - smooth(0.86, 1.03, dx.max(0.5 * dx + 0.866_025_4 * dy) / 31.176_915)
        };
        if edge == 0. {
            return 0.;
        }
        let mut z = 0.;
        for &[hx, hy, high, reach, turn] in &self.humps {
            let wander = |salt| 1.1 * 2. * swell(x / 18., y / 18., self.salt + salt);
            let (dx, dy) = (x - hx + wander(1), y - hy + wander(2));
            let t = (dx.hypot(1.08 * dy) / reach).min(1.);
            let bend = 0.95 * swell(x / 24., y / 24., self.salt + 3);
            let fold = 1. - (1.5 * dy.atan2(dx) + turn + 0.30 * t + bend).sin().abs();
            let along = (std::f32::consts::PI * ((t - 0.22) / 0.78).clamp(0., 1.)).sin();
            z = joined(
                z,
                high * (1. - smooth(0., 1., t)) - 0.105 * high * fold * fold * along,
            );
        }
        z.max(0.) * edge
    }

    /// How far a plain hill rises at a place from its hex's middle, nearly level where a piece stands.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let z = self.slope(x, y);
        z + 0.8 * (self.level - z) * (1. - smooth(STAND[0], STAND[1], x.hypot(y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hill_rises_ends_inside_its_hex_and_is_nearly_level_where_a_piece_stands() {
        for tile in 0..60 {
            let hill = Hill::new(tile, 7);
            let mut top = 0f32;
            for x in -40..=40 {
                for y in -40..=40 {
                    let (x, y) = (x as f32, y as f32);
                    let z = hill.at(x, y);
                    assert!(z >= 0.);
                    let out = x.abs().max(0.5 * x.abs() + 0.866 * y.abs()) / 31.177;
                    assert!(out < 1.03 || z < 6., "{z} outside its hex");
                    if x.hypot(y) < STAND[0] {
                        assert!((z - hill.level).abs() < 3., "{z} beside {}", hill.level);
                    }
                    top = top.max(z);
                }
            }
            assert!((9. ..20.).contains(&top), "{top}");
        }
    }
}
