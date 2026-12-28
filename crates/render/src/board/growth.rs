//! Small growth: hedges along the banks between the plots of farmland, and tufts of grass. `farmed` in ground.wgsl paints
//! the same plots.
use super::packets::Sight;
use crate::geom;
use legatum_core::types::Terrain;

/// The patchwork of plots, as ground.wgsl has it: the sides of a grid's oblongs, how much of one its plot's middle strays
/// over, and which way the grid lies.
const OBLONG: [f32; 2] = [22., 14.];
const STRAY: f32 = 0.8;
const ASKEW: [f32; 2] = [0.92106, 0.38942];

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

/// Where a plot's middle lies on the grid, one to an oblong.
fn plot(cell: [i32; 2]) -> [f32; 2] {
    let r = toss(cell, 77);
    [0, 1].map(|i| cell[i] as f32 + 0.5 + STRAY * (r[i] - 0.5))
}

/// A place on the map, on the grid, and the other way about.
fn on_grid([x, y]: [f32; 2]) -> [f32; 2] {
    [
        (ASKEW[0] * x + ASKEW[1] * y) / OBLONG[0],
        (ASKEW[0] * y - ASKEW[1] * x) / OBLONG[1],
    ]
}
fn on_map([x, y]: [f32; 2]) -> [f32; 2] {
    let [x, y] = [OBLONG[0] * x, OBLONG[1] * y];
    [ASKEW[0] * x - ASKEW[1] * y, ASKEW[1] * x + ASKEW[0] * y]
}

fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How much farther off than the plot at `own` the nearest other plot lies, less than 0 on another's land. All of it is
/// measured on the grid.
fn within(at: [f32; 2], own: [f32; 2]) -> f32 {
    let [x, y] = at.map(|v| v.floor() as i32);
    let near = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| plot([x, y])));
    let others = near.filter(|&p| p != own).map(|p| apart(at, p));
    others.fold(f32::MAX, f32::min) - apart(at, own)
}

const RAGGED: f32 = 14.;

/// How far inside the farmland a place of a farm lies, as `deep_in_farmland` in ground.wgsl has it, `at` counted from its
/// hex's middle. `farms` has a bit for each side, from the east clockwise, that it shares with another farm.
fn deep(at: [f32; 2], farms: u8) -> f32 {
    let open = (0..6).filter(|e| farms >> e & 1 == 0);
    let near = open.map(|e| (1. - inside(at, e) / RAGGED).max(0.));
    RAGGED * (1. - near.map(|n| n * n).sum::<f32>().sqrt())
}

/// How far inside one side of its hex a place lies, `at` counted from the hex's middle.
fn inside(at: [f32; 2], side: usize) -> f32 {
    let (sin, cos) = (side as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
    geom::HEX_W / 2. - at[0] * cos - at[1] * sin
}

/// The bushes on one farm, where `clear` lets them grow. A hedge runs on over a side it shares with another farm (`farms`,
/// as [`deep`] has it), and each farm grows the part on its own hex.
pub fn bushes(
    col: i32,
    row: i32,
    farms: u8,
    watered: bool,
    clear: impl Fn([f32; 2]) -> bool,
) -> Vec<Bush> {
    let [mx, my] = geom::center(col, row);
    let [x, y] = on_grid([mx, my]).map(|v| v.floor() as i32);
    let bare = if watered { 0.65 } else { 0.25 };
    let mut out = Vec::new();
    for a in (y - 5..=y + 5).flat_map(|y| (x - 4..=x + 4).map(move |x| [x, y])) {
        for [i, j] in BESIDE {
            let b = [a[0] + i, a[1] + j];
            let (p, q) = (plot(a), plot(b));
            let pair = [a[0] + b[0], a[1] + b[1]];
            let half = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            let [hx, hy] = on_map(half);
            // A quarter of the banks are bare, and most of a watered farm's, whose ditches show instead.
            if (hx - mx).hypot(hy - my) > 60. || toss(pair, 79)[0] < bare {
                continue;
            }
            // The way the bank runs, one unit of the map at a time.
            let way = on_map([p[1] - q[1], q[0] - p[0]]);
            let long = way[0].hypot(way[1]);
            for k in -14..=14 {
                let r = toss([pair[0] * 32 + k, pair[1]], 80);
                let s = 1.9 * (k as f32 + 0.5 * (r[0] - 0.5)) / long;
                let at = [hx + way[0] * s, hy + way[1] * s];
                let own = [at[0] - mx, at[1] - my];
                // On its own hex, and clear of the ragged edge.
                if (0..6).any(|e| inside(own, e) < 0.)
                    || deep(own, farms) < 7.
                    || within(on_grid(at), p) < -1e-3
                    || !clear(at)
                {
                    continue;
                }
                out.push(Bush {
                    at,
                    wide: 1.0 + 0.6 * r[1],
                    turn: r[2] * std::f32::consts::TAU,
                    shade: 0.74 + 0.16 * r[3],
                });
            }
        }
    }
    out
}

/// The oblongs whose plots may share a bank with one's own, each pair of them once.
const BESIDE: [[i32; 2]; 12] = [
    [1, 0],
    [2, 0],
    [-2, 1],
    [-1, 1],
    [0, 1],
    [1, 1],
    [2, 1],
    [-2, 2],
    [-1, 2],
    [0, 2],
    [1, 2],
    [2, 2],
];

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
/// open ground and none in the cold. They stand back where the sand meets the grass, so that no blade is in the water.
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
            if bed[1] < share && (2.2..4.4).contains(&river(at)) {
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

    /// Every hex of a stretch of farmland, `of` the hexes that are farms.
    fn hedges(of: impl Fn(i32, i32) -> bool, watered: bool) -> Vec<([i32; 2], Vec<Bush>)> {
        let hexes = (2..9).flat_map(|row| (2..9).map(move |col| [col, row]));
        let farms = hexes.filter(|&[col, row]| of(col, row));
        let grow = |[col, row]: [i32; 2]| {
            let beside = |e: &usize| {
                let next = crate::noise::neighbor_index((row * 12 + col) as usize, *e, 12, 12);
                next.is_some_and(|n| of(n as i32 % 12, n as i32 / 12))
            };
            let sides = (0..6).filter(beside).fold(0, |bits, e| bits | 1 << e);
            ([col, row], bushes(col, row, sides, watered, |_| true))
        };
        farms.map(grow).collect()
    }

    fn sides(at: [f32; 2], [col, row]: [i32; 2]) -> [f32; 6] {
        let [mx, my] = geom::center(col, row);
        std::array::from_fn(|e| inside([at[0] - mx, at[1] - my], e))
    }

    #[test]
    fn hedges_stand_on_banks_inside_their_own_farm() {
        for (hex, bushes) in hedges(|col, _| col % 2 == 0, false) {
            assert!((30..150).contains(&bushes.len()), "{} bushes", bushes.len());
            for b in &bushes {
                assert!(
                    sides(b.at, hex).iter().all(|&d| d >= 0.),
                    "{b:?} off {hex:?}"
                );
                // As far from one plot's middle as from the next.
                let at = on_grid(b.at);
                let [x, y] = at.map(|v| v.floor() as i32);
                let cells = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| [x, y]));
                let mut far: Vec<_> = cells.map(|c| apart(at, plot(c))).collect();
                far.sort_by(f32::total_cmp);
                assert!(far[1] - far[0] < 2e-3, "{b:?} stands in a field");
            }
        }
        let count =
            |watered| -> usize { hedges(|_, _| true, watered).iter().map(|h| h.1.len()).sum() };
        assert!(
            count(true) * 3 < count(false) * 2,
            "hedges hide the ditches"
        );
    }

    #[test]
    fn hedges_run_on_from_farm_to_farm_and_stop_before_other_land() {
        // Two columns of farms, with other land on both sides of them.
        let farm = |col: i32, _: i32| (4..6).contains(&col);
        let grown = hedges(farm, false);
        let (mut across, mut outer) = (0, f32::MAX);
        for (hex, bushes) in &grown {
            for b in bushes {
                let own = sides(b.at, *hex);
                for (e, far) in own.into_iter().enumerate() {
                    let next =
                        crate::noise::neighbor_index((hex[1] * 12 + hex[0]) as usize, e, 12, 12)
                            .unwrap() as i32;
                    if farm(next % 12, next / 12) {
                        across += i32::from(far < 3.);
                    } else {
                        outer = outer.min(far);
                    }
                }
            }
        }
        assert!(
            across > 100,
            "only {across} bushes by the sides farms share"
        );
        assert!(outer >= 7., "a bush {outer} from other land");
        // What stands well inside does not depend on what lies beside the farm.
        let alone = bushes(5, 5, 0, false, |_| true);
        let whole = bushes(5, 5, 63, false, |_| true);
        assert!(alone.iter().all(|b| whole.contains(b)) && alone.len() < whole.len());
        // Nor are two farms alike.
        let looks = |hex: [i32; 2]| -> Vec<_> {
            let [mx, my] = geom::center(hex[0], hex[1]);
            let bushes = bushes(hex[0], hex[1], 63, false, |_| true);
            let all = bushes.iter().map(|b| [b.at[0] - mx, b.at[1] - my]);
            all.map(|at| at.map(|v| v.round() as i32)).collect()
        };
        assert_ne!(looks([4, 4]), looks([5, 4]));
    }

    #[test]
    fn the_paint_and_the_hedges_share_their_plots() {
        let paint = include_str!("ground.wgsl");
        let numbers = |name: &str| -> Vec<f32> {
            let start = paint.find(&format!("const {name} =")).unwrap() + name.len() + 8;
            let list = &paint[start..start + paint[start..].find(';').unwrap()];
            list.trim_start_matches(" vec2f")
                .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .filter_map(|n| n.parse().ok())
                .collect()
        };
        assert_eq!(numbers("OBLONG"), OBLONG);
        assert_eq!(numbers("STRAY"), [STRAY]);
        assert_eq!(numbers("ASKEW"), ASKEW);
        // The same place in its oblong for each plot's middle, and the same numbers behind it.
        assert!(paint.contains("(vec2f(cell)+.5+STRAY*(toss(cell,77u).xy-.5))"));
        assert_eq!(numbers("RAGGED"), [RAGGED]);
    }
}
