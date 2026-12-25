//! The shape of a hill, round the middle of its own hex: humps leaning on each other, with folds running down them and
//! low outcrops let into the slope. Mountains are in `peaks`.
use super::scatter;
use crate::noise::{hash3, rnd};

/// How far from its middle a hill reaches.
pub const REACH: f32 = 36.;
/// Ground this far from the middle is nearly level, for a piece to stand on, and the slope has its own shape again at
/// the second.
const STAND: [f32; 2] = [8., 21.];

type Hump = [f32; 4];
type Rock = [f32; 3];
/// Four hills. Each hump is its place, its height and its reach, and each rock its place and half its length, in hexes
/// (centre to corner, north up).
const SHAPES: [(&[Hump], &[Rock]); 4] = [
    (
        &[
            [0.10, 0.16, 0.46, 0.74],
            [-0.34, -0.20, 0.33, 0.60],
            [0.40, -0.26, 0.27, 0.52],
        ],
        &[
            [0.42, 0.02, 0.17],
            [-0.36, -0.38, 0.13],
            [0.44, -0.46, 0.10],
            [-0.14, 0.42, 0.09],
        ],
    ),
    (
        &[
            [-0.14, 0.14, 0.43, 0.76],
            [0.36, 0.04, 0.32, 0.56],
            [0.02, -0.40, 0.24, 0.48],
        ],
        &[
            [-0.36, -0.14, 0.16],
            [0.46, -0.14, 0.13],
            [-0.46, 0.10, 0.10],
            [0.10, -0.58, 0.09],
        ],
    ),
    (
        &[
            [-0.32, 0.10, 0.40, 0.62],
            [0.34, 0.02, 0.44, 0.62],
            [0.0, -0.44, 0.18, 0.42],
        ],
        &[
            [0.38, -0.24, 0.17],
            [-0.42, -0.14, 0.12],
            [0.60, 0.12, 0.10],
        ],
    ),
    (
        &[
            [-0.42, 0.26, 0.30, 0.52],
            [-0.02, 0.06, 0.42, 0.60],
            [0.40, -0.20, 0.31, 0.54],
        ],
        &[
            [0.06, -0.40, 0.16],
            [0.50, -0.40, 0.12],
            [-0.52, 0.12, 0.11],
            [-0.12, 0.44, 0.09],
        ],
    ),
];

struct Slab {
    at: [f32; 2],
    long: f32,
    wide: f32,
    way: [f32; 2],
    /// How high its foot lies: level, so that it is buried uphill and stands clear downhill.
    foot: f32,
    /// Worn flat faces: which way each leans, how steeply, and how high it starts.
    faces: [[f32; 4]; 4],
}

pub struct Hill {
    /// Place, height, reach and where the folds begin, in map units.
    humps: Vec<[f32; 5]>,
    slabs: Vec<Slab>,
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

/// The higher of two heights, with a narrow valley between.
fn joined(a: f32, b: f32) -> f32 {
    let k = 0.65;
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0., 1.);
    a * (1. - h) + b * h + k * h * (1. - h)
}

impl Hill {
    /// `roads` holds a bit for each side a road leaves by. No rock lies in its way.
    pub fn new(col: i32, row: i32, roads: u8) -> Self {
        let r = |salt: i64| rnd(col.into(), row.into(), salt) as f32;
        let (humps, rocks) = SHAPES[(r(1) * 4.) as usize % 4];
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
            slabs: vec![],
            level: 0.,
            salt: col * 71 + row,
        };
        // The top, not the middle height, which would stand every piece in a bowl with its rim behind the grass.
        let round = (0..12).map(|k| (k as f32 * std::f32::consts::FRAC_PI_6).sin_cos());
        hill.level = round
            .map(|(s, c)| hill.slope(9. * c, 9. * s))
            .fold(0., f32::max);
        for (k, rock) in rocks.iter().enumerate() {
            let k = 40 + 40 * k as i64;
            let (x, y, long) = (flip * rock[0], -36. * rock[1], 36. * rock[2]);
            let first = hill.slabs.len();
            for n in 0..4 {
                let q = |salt| r(k + 9 * n + salt);
                let (sin, cos) = (std::f32::consts::TAU * q(0)).sin_cos();
                let (out, long) = if n == 0 {
                    (0., long)
                } else {
                    (long * (0.55 + 0.7 * q(1)), long * (0.42 + 0.32 * q(2)))
                };
                let at = [x + out * cos, y + out * sin * 0.8];
                let way = (std::f32::consts::PI * q(3)).sin_cos();
                let faces = std::array::from_fn(|f| {
                    let f = f as i64;
                    let (s, c) = (std::f32::consts::TAU * r(k + 9 * n + 200 + f)).sin_cos();
                    [
                        c,
                        s,
                        0.35 + 0.65 * r(k + 9 * n + 300 + f),
                        0.72 + 0.33 * r(k + 9 * n + 400 + f),
                    ]
                });
                hill.slabs.push(Slab {
                    at,
                    long,
                    wide: long * (0.6 + 0.25 * q(4)),
                    way: [way.1, way.0],
                    foot: hill.shape(at[0], at[1]) - 0.10 * long,
                    faces,
                });
            }
            let clear = |s: &Slab| scatter::from_road(s.at, roads) > s.long + scatter::ROAD;
            if !hill.slabs[first..].iter().all(clear) {
                hill.slabs.truncate(first);
            }
        }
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
            let wander = |salt| 1.8 * 2. * swell(x / 14., y / 14., self.salt + salt);
            let (dx, dy) = (x - hx + wander(1), y - hy + wander(2));
            let t = (dx.hypot(1.08 * dy) / reach).min(1.);
            let bend = 1.6 * swell(x / 21., y / 21., self.salt + 3);
            let fold = 1. - (1.5 * dy.atan2(dx) + turn + 0.35 * t + bend).sin().abs();
            let along = (std::f32::consts::PI * ((t - 0.22) / 0.78).clamp(0., 1.)).sin();
            z = joined(
                z,
                high * (1. - smooth(0., 1., t)) - 0.187 * high * fold * fold * along,
            );
        }
        z.max(0.) * edge
    }

    /// The grass, level where a piece stands.
    fn shape(&self, x: f32, y: f32) -> f32 {
        let z = self.slope(x, y);
        z + 0.8 * (self.level - z) * (1. - smooth(STAND[0], STAND[1], x.hypot(y)))
    }

    /// How far the land rises at a place from the hex's middle, and how much of it is bare rock.
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let grass = self.shape(x, y);
        let mut lift = 0f32;
        for s in &self.slabs {
            let (dx, dy) = (x - s.at[0], y - s.at[1]);
            if dx.abs().max(dy.abs()) > 1.2 * s.long {
                continue;
            }
            let u = (dx * s.way[0] + dy * s.way[1]) / s.long;
            let v = (dy * s.way[0] - dx * s.way[1]) / s.wide;
            let q = (u.abs().powf(2.6) + v.abs().powf(2.6)).powf(1. / 2.6);
            if q >= 1. {
                continue;
            }
            let mut top = 0.5 * s.long * (1. - q.powf(2.2)).sqrt();
            for [c, sin, steep, start] in s.faces {
                top = top.min(0.5 * s.long * start - steep * s.long * (u * c + v * sin) * 0.62);
            }
            lift = lift.max((s.foot + top.max(0.) - grass).clamp(0., 0.62 * s.long));
        }
        // Clear of the place where a piece stands.
        lift *= smooth(STAND[0], STAND[0] + 2., x.hypot(y));
        [grass + lift, smooth(0.15, 0.6, lift)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hill_rises_ends_inside_its_hex_and_is_nearly_level_where_a_piece_stands() {
        for tile in 0..60 {
            let hill = Hill::new(tile, 7, 0);
            let (mut top, mut rocks) = (0f32, 0);
            for x in -40..=40 {
                for y in -40..=40 {
                    let (x, y) = (x as f32, y as f32);
                    let [z, rock] = hill.at(x, y);
                    assert!(z >= 0. && (0. ..=1.).contains(&rock));
                    let out = x.abs().max(0.5 * x.abs() + 0.866 * y.abs()) / 31.177;
                    assert!(out < 1.03 || z < 6., "{z} outside its hex");
                    if x.hypot(y) < STAND[0] {
                        assert!((z - hill.level).abs() < 3., "{z} beside {}", hill.level);
                    }
                    (top, rocks) = (top.max(z), rocks + usize::from(rock > 0.5));
                }
            }
            let paved = Hill::new(tile, 7, 0b1001);
            assert!((-31..=31).all(|x| paved.at(x as f32, 0.)[1] == 0.));
            assert!((9. ..20.).contains(&top), "{top}");
            assert!((60..900).contains(&rocks), "{rocks} units of rock");
        }
    }
}
