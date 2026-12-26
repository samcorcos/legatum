//! Small growth: hedges along the banks between a farm's plots, and tufts of grass. `farmed` in ground.wgsl paints the
//! same plots, turned and mirrored in the same way.
use super::packets::Sight;
use crate::geom;
use legatum_core::types::Terrain;

/// The middles of the plots (`PLOTS` in ground.wgsl).
const PLOTS: [[f32; 2]; 11] = [
    [-12.9, -9.3],
    [16.5, -7.8],
    [-23.4, 7.6],
    [-7.5, 19.9],
    [9.4, -24.3],
    [8.0, 4.6],
    [-7.1, -22.7],
    [17.5, 18.0],
    [5.6, 26.9],
    [25.4, 3.7],
    [-6.9, 5.5],
];

/// `toss` in ground.wgsl: four numbers of a cell's own, from 0 up to 1.
fn toss([x, y]: [i32; 2], salt: u32) -> [f32; 4] {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(salt.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    [1, 1_597_334_677, 3_812_015_801, 958_282_723].map(|k: u32| {
        let v = h.wrapping_mul(k);
        ((v ^ (v >> 15)) >> 8) as f32 / 16_777_216.
    })
}

/// One bush: its place, half its width, its turn, and how bright it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Bush {
    pub at: [f32; 2],
    pub wide: f32,
    pub turn: f32,
    pub shade: f32,
}

/// The bushes of one farm.
pub fn bushes(col: i32, row: i32) -> Vec<Bush> {
    let luck = toss([col, row], 77);
    let (sin, cos) = ((luck[0] * 6.).floor() * std::f32::consts::FRAC_PI_3).sin_cos();
    let flip = if luck[1] < 0.5 { -1. } else { 1. };
    let [mx, my] = geom::center(col, row);
    let mut out = Vec::new();
    for (a, p) in PLOTS.iter().enumerate() {
        for (b, q) in PLOTS.iter().enumerate().skip(a + 1) {
            let pair = toss([col * 16 + a as i32, row * 16 + b as i32], 79);
            // A quarter of the banks are bare.
            if pair[0] < 0.25 {
                continue;
            }
            let half = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            let long = (q[0] - p[0]).hypot(q[1] - p[1]);
            let way = [(p[1] - q[1]) / long, (q[0] - p[0]) / long];
            for k in -16..=16 {
                let r = toss([(a * 11 + b) as i32, k], 80 + (luck[3] * 999.) as u32);
                let s = 1.9 * (k as f32 + 0.5 * (r[0] - 0.5));
                let at = [half[0] + way[0] * s, half[1] + way[1] * s];
                let own = (at[0] - p[0]).hypot(at[1] - p[1]);
                let near = |c: &[f32; 2]| (at[0] - c[0]).hypot(at[1] - c[1]) < own - 0.01;
                let edge = at[0]
                    .abs()
                    .max(0.5 * at[0].abs() + 0.866_025_4 * at[1].abs())
                    / 31.176_915;
                if edge > 0.86 || PLOTS.iter().any(near) {
                    continue;
                }
                let [x, y] = [at[0] * flip, at[1]];
                out.push(Bush {
                    at: [mx + cos * x - sin * y, my + sin * x + cos * y],
                    wide: 1.0 + 0.6 * r[1],
                    turn: r[2] * std::f32::consts::TAU,
                    shade: 0.74 + 0.16 * r[3],
                });
            }
        }
    }
    out
}

/// One tuft: its model, its place, its turn and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuft {
    pub tile: u32,
    pub model: &'static str,
    pub at: [f32; 2],
    pub turn: f32,
    pub scale: f32,
    /// By the water, green whatever the ground is.
    pub reed: bool,
}

/// The tufts of a known hex, where `clear` lets them grow.
pub fn tufts(sight: &Sight, tile: u32, clear: impl Fn([f32; 2]) -> bool) -> Vec<Tuft> {
    let [w, _] = sight.size;
    let mut out = Vec::new();
    if let Some((terrain, ..)) = sight.tile(tile) {
        // How many, how many of them dry, and how large.
        let (count, dry, size) = match terrain {
            Terrain::Grassland => (15, 0.22, 1.),
            Terrain::Hills => (17, 0.22, 1.),
            Terrain::Plains => (20, 0.55, 1.),
            Terrain::Tundra => (15, 0.70, 0.6),
            Terrain::Forest => (8, 0.22, 1.),
            Terrain::Desert => (5, 1., 1.),
            Terrain::Mountains | Terrain::Coast | Terrain::Ocean => return out,
        };
        let (col, row) = (tile as i32 % w, tile as i32 / w);
        let [mx, my] = geom::center(col, row);
        for k in 0..count {
            // Loose clumps of four or so.
            let group = toss([tile as i32, k / 4], 90);
            let own = toss([tile as i32, k], 91);
            let from = [
                62. * (group[0] - 0.5) + 12. * (own[0] - 0.5),
                66. * (group[1] - 0.5) + 12. * (own[1] - 0.5),
            ];
            let edge = from[0]
                .abs()
                .max(0.5 * from[0].abs() + 0.866_025_4 * from[1].abs())
                / 31.176_915;
            let at = [mx + from[0], my + from[1]];
            if edge > 0.9 || !clear(at) {
                continue;
            }
            let green = ["tuftA", "tuftB", "tuftC"][(group[2] * 3.) as usize];
            out.push(Tuft {
                tile,
                model: if group[3] < dry { "dryA" } else { green },
                at,
                turn: own[2] * std::f32::consts::TAU,
                scale: size * (0.8 + 0.35 * own[3]),
                reed: false,
            });
        }
    }
    out
}

/// The reeds along a hex's rivers, `river` being how far a place lies from the water. Most grow in the desert, a few on
/// open ground and none in the cold.
pub fn reeds(sight: &Sight, tile: u32, river: impl Fn([f32; 2]) -> f32) -> Vec<Tuft> {
    let share = match sight.tile(tile) {
        Some((Terrain::Desert, ..)) => 0.75,
        Some((Terrain::Plains | Terrain::Grassland | Terrain::Forest | Terrain::Hills, ..)) => 0.16,
        _ => return vec![],
    };
    let edges = sight.tile(tile).map_or(0, |t| t.2);
    let w = sight.size[0];
    let [mx, my] = geom::center(tile as i32 % w, tile as i32 / w);
    let mut out = Vec::new();
    for e in (0..6).filter(|e| edges >> e & 1 == 1) {
        let (sin, cos) = (e as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        for k in 0..60 {
            let own = toss([tile as i32, 60 * e + k], 92);
            let look = toss([tile as i32, 60 * e + k], 93);
            // They stand in beds along the bank, open ground between them.
            let bed = toss([tile as i32, 10 * e + k / 12], 94);
            let along = 34. * (bed[0] - 0.5) + 9. * (own[1] - 0.5);
            let off = 31. - 9. * own[0];
            let at = [mx + off * cos - along * sin, my + off * sin + along * cos];
            if bed[1] < share && (0.4..2.6).contains(&river(at)) {
                out.push(Tuft {
                    tile,
                    model: ["tuftA", "tuftB", "tuftC"][(look[0] * 3.) as usize],
                    at,
                    turn: look[1] * std::f32::consts::TAU,
                    scale: 1.35 * (0.8 + 0.35 * look[2]),
                    reed: true,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hedges_stand_on_banks_inside_their_own_farm() {
        for tile in 0..50 {
            let bushes = bushes(tile, 3);
            assert!((40..130).contains(&bushes.len()), "{} bushes", bushes.len());
            let [mx, my] = geom::center(tile, 3);
            assert!(
                bushes
                    .iter()
                    .all(|b| (b.at[0] - mx).hypot(b.at[1] - my) < 32.)
            );
        }
    }

    #[test]
    fn the_paint_and_the_hedges_share_their_plots() {
        let paint = include_str!("ground.wgsl");
        let start = paint.find("const PLOTS").unwrap();
        let list = &paint[start..start + paint[start..].find(';').unwrap()];
        let numbers: Vec<f32> = list[list.find('(').unwrap()..]
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|n| n.parse().ok())
            .filter(|n: &f32| *n != 2. || PLOTS.as_flattened().contains(n))
            .collect();
        assert_eq!(numbers, PLOTS.as_flattened());
    }
}
