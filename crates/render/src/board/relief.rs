//! The shape of the hills: humps that run on over the sides of their hexes, so that hills beside each other are one range
//! and no two look the same. Mountains are in `peaks`.
use super::geom;
use crate::noise::{self, hash3, rnd};
use std::f32::consts::{PI, TAU};

/// Ground this far from the middle of a hex is nearly level, for a piece to stand on, and the slope has its own shape
/// again at the second.
const STAND: [f32; 2] = [8., 23.];
/// From a hex's middle to its side.
const SIDE: f32 = geom::HEX_W / 2.;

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

/// Which way the ridges run here: one slow bend for the whole country.
fn run(x: f32, y: f32) -> f32 {
    2.4 * swell(x / 260., y / 260., 91) - 0.5
}

/// Its middle, which way it runs, its height, and how far it reaches along that way and across it.
struct Hump {
    at: [f32; 2],
    way: [f32; 2],
    high: f32,
    long: [f32; 2],
    salt: i32,
}

impl Hump {
    fn new(at: [f32; 2], bend: f32, high: f32, long: [f32; 2]) -> Self {
        let (s, c) = (run(at[0], at[1]) + bend).sin_cos();
        Self {
            at,
            way: [c, s],
            high,
            long,
            salt: (at[0] * 3. + at[1]) as i32,
        }
    }

    /// `turn` bends its spurs a little on their way down.
    fn at(&self, x: f32, y: f32, turn: f32) -> f32 {
        let (dx, dy) = (x - self.at[0], y - self.at[1]);
        let along = (dx * self.way[0] + dy * self.way[1]) / self.long[0];
        let across = (dy * self.way[0] - dx * self.way[1]) / self.long[1];
        let t = along.hypot(across);
        if t >= 1. {
            return 0.;
        }
        // Spurs and hollows run down from the top all round. They only take away, so that it reaches no further.
        let far = dx.hypot(dy) + 0.01;
        let (a, b) = (dx / far + turn, dy / far - turn);
        let spur =
            swell(1.25 * a, 1.25 * b, self.salt) + 0.22 * swell(2.9 * a, 2.9 * b, self.salt + 1);
        let t = (t * (1. + 0.5 * (0.5 - spur).max(0.) * smooth(0.1, 0.7, t))).min(1.);
        self.high * (1. - t * t) * (1. - t * t)
    }
}

/// The humps a hill brings: those round its own middle, and those over the sides it shares with a later hill.
fn humps(tile: usize, [w, h]: [i32; 2], hill: impl Fn(usize) -> bool) -> Vec<Hump> {
    let middle = |t: usize| geom::center(t as i32 % w, t as i32 / w);
    let [cx, cy] = middle(tile);
    let r = |salt: i64| rnd((tile as i32 % w).into(), (tile as i32 / w).into(), salt) as f32;
    let spot = |a: f32, far: f32| [cx + far * a.cos(), cy + far * a.sin()];
    let first = TAU * r(1);
    let mut all = vec![Hump::new(
        spot(first, 3. + 9. * r(2)),
        0.9 * (r(3) - 0.5),
        10. + 5.5 * r(4),
        [33. + 9. * r(5), 23. + 6. * r(6)],
    )];
    // One shoulder or two.
    for k in 0..1 + (r(7) * 2.) as i64 {
        let a = first + PI * (0.62 + 0.76 * r(10 + k)) + 1.9 * k as f32;
        all.push(Hump::new(
            spot(a, 13. + 9. * r(12 + k)),
            1.4 * (r(14 + k) - 0.5),
            6. + 4. * r(16 + k),
            [28. + 9. * r(18 + k), 20. + 6. * r(20 + k)],
        ));
    }
    for e in 0..6 {
        let next = noise::neighbor_index(tile, e, w, h);
        let k = 30 + 5 * e as i64;
        // Here and there a valley runs between two hills instead.
        let Some(next) = next.filter(|&n| n > tile && hill(n) && r(k) > 0.22) else {
            continue;
        };
        let [ox, oy] = middle(next);
        let slide = 0.42 * (r(k + 1) - 0.5);
        all.push(Hump::new(
            [
                (cx + ox) / 2. - slide * (oy - cy),
                (cy + oy) / 2. + slide * (ox - cx),
            ],
            r(k + 2) - 0.5,
            7.5 + 6. * r(k + 3),
            [33. + 8. * r(k + 4), 22. + 7. * r(k + 4)],
        ));
    }
    all
}

/// How far outside a hex a place is, from the hex's middle.
fn outside(x: f32, y: f32) -> f32 {
    let (x, y) = (x.abs(), y.abs());
    let over = (0.5 * x - 0.866_025_4 * y).min(0.);
    let (x, y) = (x - over, y + 1.732_050_8 * over);
    let half = geom::HEX_SIZE / 2.;
    (x - SIDE)
        .hypot(y - y.clamp(-half, half))
        .copysign(x - SIDE)
}

/// The land of one hill's hex.
pub struct Hill {
    middle: [f32; 2],
    /// Its own and its neighbours'.
    humps: Vec<Hump>,
    /// The middles of the hexes beside it that are no hills.
    ends: Vec<[f32; 2]>,
    level: f32,
}

impl Hill {
    /// `hill` says which hexes the seat knows to be hills. It asks only about those beside this one.
    pub fn new(tile: usize, size: [i32; 2], hill: impl Fn(usize) -> bool) -> Self {
        let [w, h] = size;
        let middle = geom::center(tile as i32 % w, tile as i32 / w);
        let mut near = vec![tile];
        let mut ends = Vec::new();
        for e in 0..6 {
            match noise::neighbor_index(tile, e, w, h).filter(|&n| hill(n)) {
                Some(next) => near.push(next),
                None => {
                    let (s, c) = (e as f32 * PI / 3.).sin_cos();
                    ends.push([middle[0] + geom::HEX_W * c, middle[1] + geom::HEX_W * s]);
                }
            }
        }
        // In the order of the map, so that hexes add up what they share alike.
        near.sort_unstable();
        let all = near
            .iter()
            .flat_map(|&t| humps(t, size, |n| near.contains(&n)));
        let mut hill = Self {
            middle,
            humps: all.collect(),
            ends,
            level: 0.,
        };
        // The top, not the middle height, which would stand every piece in a bowl with its rim behind the grass.
        let round = (0..12).map(|k| (k as f32 * PI / 6.).sin_cos());
        hill.level = round
            .map(|(s, c)| hill.slope(middle[0] + STAND[0] * c, middle[1] + STAND[0] * s))
            .fold(0., f32::max);
        hill
    }

    /// How high its middle stands.
    pub fn level(&self) -> f32 {
        self.level
    }

    fn slope(&self, x: f32, y: f32) -> f32 {
        // It comes down before a hex that is no hill, on a line that wanders. Over a shorter way it ends in a straight fold.
        let stray = 15. * swell(x / 17., y / 17., 92) + 4. * swell(x / 7., y / 7., 93);
        let mut share = 1.;
        for [a, b] in &self.ends {
            share *= smooth(0.5, 15., outside(x - a, y - b) + stray.min(0.));
        }
        if share == 0. {
            return 0.;
        }
        // Places wander, so that no hump is an oval.
        let wander = |salt| 9. * swell(x / 17., y / 17., salt);
        let (u, v) = (x + wander(94), y + wander(95));
        let turn = 0.5 * swell(u / 13., v / 13., 97);
        let mut sum = 0.;
        for hump in &self.humps {
            let z = hump.at(u, v, turn);
            sum += z * z * z.sqrt();
        }
        let body = 0.95 * sum.powf(1. / 2.5);
        let bumps = 1.2 * swell(x / 11., y / 11., 98) + 0.4 * swell(x / 5., y / 5., 99);
        ((body + bumps * smooth(2., 7., body)) * share).max(0.)
    }

    /// How far the hills rise at a place on the map in this hex, nearly level where a piece stands.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let z = self.slope(x, y);
        let far = (x - self.middle[0]).hypot(y - self.middle[1]);
        let z = z + 0.8 * (self.level - z) * (1. - smooth(STAND[0], STAND[1], far));
        // Nothing round a wide base may rise far over it.
        let over = (z - self.level).max(0.);
        z - over * over / (over + 0.6) * (1. - smooth(14., SIDE, far))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [i32; 2] = [9, 9];

    fn hills(is: impl Fn(usize) -> bool) -> Vec<Option<Hill>> {
        let all = 0..(SIZE[0] * SIZE[1]) as usize;
        all.map(|t| is(t).then(|| Hill::new(t, SIZE, &is)))
            .collect()
    }

    #[test]
    fn a_hill_rises_and_is_nearly_level_where_a_piece_stands() {
        for hill in hills(|t| t % 5 != 0).iter().flatten() {
            let mut top = 0f32;
            for x in -30..=30 {
                for y in -30..=30 {
                    let (x, y) = (x as f32, y as f32);
                    let z = hill.at(hill.middle[0] + x, hill.middle[1] + y);
                    assert!(z >= 0.);
                    // The widest base.
                    assert!(x.hypot(y) > 20. || z < hill.level + 1.);
                    if x.hypot(y) < STAND[0] {
                        assert!((z - hill.level).abs() < 3., "{z} beside {}", hill.level);
                    }
                    top = top.max(z);
                }
            }
            assert!((9. ..20.).contains(&top), "{top}");
        }
    }

    #[test]
    fn hills_run_on_over_the_side_they_share_and_come_down_before_any_other() {
        let mut saddles = Vec::new();
        for map in 0..40 {
            let all = hills(|t| rnd(map, t as i64, 5) < 0.6);
            for (tile, hill) in all.iter().enumerate() {
                let Some(hill) = hill else { continue };
                for e in 0..6 {
                    let next = noise::neighbor_index(tile, e, SIZE[0], SIZE[1]);
                    let next = next.and_then(|n| all[n].as_ref());
                    let (s, c) = (e as f32 * PI / 3.).sin_cos();
                    let mut top = 0f32;
                    for k in -18..=18 {
                        let k = k as f32;
                        let x = hill.middle[0] + SIDE * c - k * s;
                        let y = hill.middle[1] + SIDE * s + k * c;
                        let z = hill.at(x, y);
                        let other = next.map_or(0., |n| n.at(x, y));
                        assert!((z - other).abs() < 0.05, "{z} meets {other}");
                        top = top.max(z);
                    }
                    saddles.extend(next.map(|_| top));
                }
            }
        }
        // Between most hills the land stays high.
        let high = saddles.iter().filter(|z| **z > 6.).count();
        assert!(high * 3 > saddles.len() * 2, "{high} of {}", saddles.len());
    }
}
