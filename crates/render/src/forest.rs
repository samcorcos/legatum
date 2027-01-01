//! Woods drawn as stands of painted trees (`terrain/library/trees`), scattered over forest land as one
//! continuous wood rather than a sprite per hex. A port of the web map's `app/src/map/forest.ts`: same jittered
//! world grid, glades, ragged fringes, stragglers and climate-chosen forest types, so the same save shows the same
//! trees on both maps. The shared fixture checks both implementations.

use crate::geom::HEX_SIZE;
use crate::noise::{center_x, center_y, nearest_tile, neighbor_index, rnd};

fn r3(a: i32, b: i32, s: i32) -> f64 {
    rnd(a as i64, b as i64, s as i64)
}
use legatum_core::types::Terrain;

/// Tree groups and how many sprites each has (`conifer-01.png` ...).
pub const GROUPS: [(&str, usize); 4] = [
    ("conifer", 12),
    ("broadleaf", 12),
    ("scrub", 12),
    ("bare", 6),
];
/// World px between tree points, and a tree's drawn height in world px.
const STEP: f64 = HEX_SIZE as f64 * 0.2;
pub const TREE_H: f64 = HEX_SIZE as f64 * 0.36;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub x: f64,
    pub y: f64,
    pub tile: usize,
    /// The tile itself is boreal or pine, before mixing at the edges.
    pub cold: bool,
    pub group: usize,
    pub sprite: usize,
    pub scale: f64,
    pub flip: bool,
    pub rank: f64,
}

/// Smooth value noise on a coarse lattice, 0..1, for slow drifts across a wood.
fn slow(x: f64, y: f64, cell: f64, salt: i32) -> f64 {
    let (fx, fy) = (x / cell, y / cell);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (ix as i32, iy as i32);
    let a = r3(ix, iy, salt);
    let b = r3(ix + 1, iy, salt);
    let c = r3(ix, iy + 1, salt);
    let d = r3(ix + 1, iy + 1, salt);
    a + (b - a) * sx + (c - a + (a - b + d - c) * sx) * sy
}

fn open(t: Terrain) -> bool {
    matches!(
        t,
        Terrain::Grassland | Terrain::Plains | Terrain::Desert | Terrain::Tundra
    )
}

const C: usize = 0;
const B: usize = 1;
const SC: usize = 2;
const BA: usize = 3;
/// Forest types: short lists of similar species (group, sprite). Boreal, pine, temperate, dry Mediterranean, scrub.
const TYPES: [&[(usize, usize)]; 5] = [
    &[(C, 0), (C, 2), (C, 5), (C, 7), (C, 9), (C, 11)],
    &[(C, 1), (C, 8), (C, 10)],
    &[
        (B, 0),
        (B, 1),
        (B, 2),
        (B, 3),
        (B, 4),
        (B, 5),
        (B, 6),
        (B, 7),
        (B, 9),
        (B, 10),
        (B, 11),
    ],
    &[(C, 3), (C, 4), (SC, 0), (SC, 1), (SC, 2)],
    &[
        (SC, 3),
        (SC, 4),
        (SC, 5),
        (SC, 6),
        (SC, 7),
        (SC, 8),
        (SC, 9),
        (SC, 10),
        (SC, 11),
        (BA, 2),
    ],
];
/// The type a wood shades into at its fringe, as an occasional accent.
const ACCENT: [usize; 5] = [1, 0, 1, 4, 3];

/// The forest type for tile `i`, read from the land within two hexes (`forestType`).
fn forest_type(i: usize, w: i32, h: i32, terrain_at: &dyn Fn(usize) -> Option<Terrain>) -> usize {
    let mut seen = vec![i];
    let mut ring = vec![i];
    for _ in 0..2 {
        let mut next = Vec::new();
        for &a in &ring {
            for e in 0..6 {
                if let Some(j) = neighbor_index(a, e, w, h)
                    && !seen.contains(&j)
                {
                    seen.push(j);
                    next.push(j);
                }
            }
        }
        ring = next;
    }
    let (mut cold, mut dry, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for &j in &seen {
        let Some(t) = terrain_at(j) else { continue };
        if matches!(t, Terrain::Ocean | Terrain::Coast) {
            continue;
        }
        n += 1.0;
        match t {
            Terrain::Tundra => cold += 1.0,
            Terrain::Mountains => cold += 0.5,
            Terrain::Hills => cold += 0.25,
            Terrain::Desert => dry += 1.0,
            Terrain::Plains => dry += 0.35,
            _ => {}
        }
    }
    let n = n.max(1.0);
    let r = (i as i32 / w) as f64;
    let lat = (r / ((h - 1).max(1)) as f64 - 0.5).abs() * 2.0;
    let cold = cold / n + (lat - 0.75).max(0.0) * 1.5;
    let dry = dry / n;
    if cold > 0.3 {
        0
    } else if cold > 0.12 && cold >= dry {
        1
    } else if dry > 0.45 {
        4
    } else if dry > 0.28 {
        3
    } else {
        2
    }
}

/// Every tree on the map, back to front (`buildForest`). `terrain_at` is None for unexplored land.
pub fn build_forest(
    w: i32,
    h: i32,
    terrain_at: &dyn Fn(usize) -> Option<Terrain>,
    is_city: &dyn Fn(usize) -> bool,
) -> Vec<Tree> {
    let mut trees = trees_on(0..(w * h) as usize, w, h, terrain_at, is_city);
    trees.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    trees
}

/// How far a tile's terrain reaches: its own trees may take the type of a neighbour, read from two tiles further.
pub const REACH: usize = 3;

/// The trees standing on these tiles, tile by tile.
pub fn trees_on(
    tiles: impl Iterator<Item = usize>,
    w: i32,
    h: i32,
    terrain_at: &dyn Fn(usize) -> Option<Terrain>,
    is_city: &dyn Fn(usize) -> bool,
) -> Vec<Tree> {
    let mut trees = Vec::new();
    let mut types = std::collections::HashMap::new();
    let r_ = HEX_SIZE as f64;
    let row_step = STEP * 0.87;
    let max_x = center_x(((w - 1).max(0)) as usize, w) + r_ * 2.0;
    let max_y = center_y(((h - 1).max(0) * w) as usize, w) + r_;
    let rows = ((max_y + r_) / row_step).ceil() as i32;
    let cols = ((max_x + r_) / STEP).ceil() as i32;
    let edge_dir = |dx: f64, dy: f64| -> usize {
        let a = dy.atan2(dx);
        // JS: ((Math.round((a / PI) * 3) % 6) + 6) % 6, with Math.round rounding halves up.
        let k = ((a / std::f64::consts::PI) * 3.0 + 0.5).floor() as i32;
        (((k % 6) + 6) % 6) as usize
    };
    for i in tiles {
        let Some(t) = terrain_at(i) else { continue };
        let city = is_city(i);
        let wood = |j: usize| terrain_at(j) == Some(Terrain::Forest);
        let near = |e| neighbor_index(i, e, w, h);
        if t != Terrain::Forest && (city || !open(t) || !(0..6).filter_map(near).any(wood)) {
            continue;
        }
        let cold = t == Terrain::Forest
            && *types
                .entry(i)
                .or_insert_with(|| forest_type(i, w, h, terrain_at))
                <= 1;
        // The grid points that can fall on this hex. What lies past the map's rim belongs to the tiles along it.
        let (col, row) = (i as i32 % w, i as i32 / w);
        let (cx, cy) = (center_x(i, w) + r_ * 0.5, center_y(i, w) + r_ * 0.5);
        let span = |c: f64, half: f64, step: f64, n: i32, first: bool, last: bool| {
            let from = ((c - half) / step - 1.0).floor() as i32;
            let to = ((c + half) / step + 2.0).ceil() as i32;
            (if first { 0 } else { from.max(0) })..(if last { n } else { to.min(n) })
        };
        let xs = span(cx, r_ * 0.87, STEP, cols, col == 0, col == w - 1);
        // At the sides every other row lies half a hex further in, and its neighbours take the corner between.
        let tall = if col == 0 || col == w - 1 { 2.0 } else { 1.0 };
        for gy in span(cy, r_ * tall, row_step, rows, row == 0, row == h - 1) {
            for gx in xs.clone() {
                let x = (gx as f64 + 0.5 * (gy & 1) as f64 + (r3(gx, gy, 811) - 0.5) * 0.9) * STEP
                    - r_ * 0.5;
                let y = (gy as f64 + (r3(gx, gy, 812) - 0.5) * 0.9) * row_step - r_ * 0.5;
                if nearest_tile(x, y, w, h) != i {
                    continue;
                }
                let dx = x - center_x(i, w);
                let dy = y - center_y(i, w);
                let d = (dx * dx + dy * dy).sqrt() / r_;
                let mut home = i;
                let mut p;
                if t == Terrain::Forest {
                    if city && d < 0.62 {
                        continue;
                    }
                    // Clumps and glades: a slow noise swings the density, so a wood is never an orchard.
                    p = 0.4 + 0.6 * (slow(x, y, r_ * 1.1, 821) * 1.7).min(1.0);
                    // The wood thins toward open land on a ragged line, not along the hex edge.
                    if d > 0.5 && near(edge_dir(dx, dy)).is_some_and(|j| !wood(j)) {
                        p *= 1.0 - (d - 0.5) * (0.6 + 0.8 * slow(x, y, r_ * 0.5, 823));
                    }
                } else if d > 0.55 {
                    // Stragglers: a few trees step out of a wood onto the open land beside it.
                    let Some(j) = near(edge_dir(dx, dy)).filter(|j| wood(*j)) else {
                        continue;
                    };
                    home = j;
                    p = (d - 0.55) * 0.9 * (0.4 + slow(x, y, r_ * 0.8, 822));
                } else {
                    continue;
                }
                if r3(gx, gy, 813) > p {
                    continue;
                }
                // The type of the hex the tree stands in, read through a slight wobble so stands meet raggedly.
                let wob = nearest_tile(
                    x + (slow(x, y, r_ * 0.7, 841) - 0.5) * r_ * 0.9,
                    y + (slow(x, y, r_ * 0.7, 842) - 0.5) * r_ * 0.9,
                    w,
                    h,
                );
                let src = if wood(wob) { wob } else { home };
                let mut ty = *types
                    .entry(src)
                    .or_insert_with(|| forest_type(src, w, h, terrain_at));
                if r3(gx, gy, 819) < 0.05 {
                    ty = ACCENT[ty];
                }
                // Within a stand one species leads; the rest of the type fills in around it.
                let list = TYPES[ty];
                let lead = (slow(x, y, r_ * 1.4, 831) * list.len() as f64 * 0.999).floor() as usize;
                let (group, sprite) = if r3(gx, gy, 814) < 0.5 {
                    list[lead]
                } else {
                    list[(r3(gx, gy, 815) * list.len() as f64).floor() as usize]
                };
                let kind = match group {
                    2 => 0.8,
                    3 => 0.95,
                    _ => 1.0,
                };
                let scale =
                    (0.75 + 0.5 * r3(gx, gy, 816)) * kind * if home == i { 1.0 } else { 0.85 };
                trees.push(Tree {
                    x,
                    y,
                    tile: i,
                    cold,
                    group,
                    sprite,
                    scale,
                    flip: r3(gx, gy, 817) < 0.5,
                    rank: r3(gx, gy, 818),
                });
            }
        }
    }
    trees
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web map's own list for several maps, which app/src/map/forest.test.ts keeps.
    #[test]
    fn plants_exactly_the_web_maps_trees() {
        let list = include_str!("../tests/fixtures/forest-web.txt");
        use crate::terrain::features::{banner_shift, ground_feature, mill_tree};

        let mut accents = String::new();
        for kind in [Terrain::Grassland, Terrain::Plains, Terrain::Desert] {
            for i in 0..64 {
                if let Some((x, y, size, dune)) = ground_feature(kind, i % 8, i / 8) {
                    let image = if dune { "dune" } else { "tree" };
                    accents.push_str(&format!("{kind:?} {i} {x:.3} {y:.3} {size} {image}\n"));
                }
            }
        }
        assert_eq!(accents, list.split_once("map ").unwrap().0);
        let mut maps = 0;
        for map in list.split("map ").skip(1) {
            let (head, rows) = map.split_once('\n').unwrap();
            let head: Vec<&str> = head.split(' ').collect();
            let [w, h] = [head[0], head[1]].map(|n| n.parse().unwrap());
            let land: Vec<_> = (head[2].bytes())
                .map(|b| {
                    Some(match b {
                        b'F' => Terrain::Forest,
                        b'G' => Terrain::Grassland,
                        b'P' => Terrain::Plains,
                        b'D' => Terrain::Desert,
                        b'T' => Terrain::Tundra,
                        b'H' => Terrain::Hills,
                        b'M' => Terrain::Mountains,
                        b'C' => Terrain::Coast,
                        b'O' => Terrain::Ocean,
                        _ => return None,
                    })
                })
                .collect();
            let cities: Vec<usize> = head[3].split(',').map(|n| n.parse().unwrap()).collect();
            let trees = build_forest(w, h, &|i| land[i], &|i| cities.contains(&i));
            assert_eq!(trees.len(), rows.lines().count(), "{w} by {h}");
            for (t, row) in trees.iter().zip(rows.lines()) {
                let web: Vec<f64> = row.split(' ').map(|n| n.parse().unwrap()).collect();
                let own = [
                    t.x,
                    t.y,
                    t.tile as f64,
                    t.group as f64,
                    t.sprite as f64,
                    t.scale,
                ]
                .into_iter()
                .chain([f64::from(u8::from(t.flip)), t.rank]);
                if w == 4 && t.tile <= 2 {
                    let shift = banner_shift(t.tile, w, h, &|i| cities.contains(&i));
                    let (role, log) = mill_tree(t, w, shift);
                    assert_eq!(&web[8..], &[shift, f64::from(role), log as f64]);
                } else {
                    assert_eq!(web.len(), 8);
                }
                assert!(
                    own.zip(&web).all(|(a, b)| (a - b).abs() < 6e-4),
                    "{t:?}: {row}"
                );
            }
            maps += 1;
        }
        assert_eq!(maps, 3);
    }
}
