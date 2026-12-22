//! Sample the same world-space surface on both sides of each hex edge. Duplicate
//! edge vertices deliberately so fog changes exactly at the gameplay boundary.
use super::Vertex;
use crate::{geom, noise};
use legatum_core::{
    types::Terrain,
    view::{PlayerView, TileView},
};

const N: i32 = 6;
const STEP_X: f32 = geom::HEX_W / (2 * N) as f32;
const STEP_Y: f32 = geom::HEX_SIZE / (2 * N) as f32;

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))
}

fn noise_at(x: f32, y: f32, scale: f32) -> f32 {
    let (u, v) = (x / scale, y / scale);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (smooth(u - i as f32), smooth(v - j as f32));
    let row = |k| (1.0 - a) * noise::hash3(i, k, 91) as f32 + a * noise::hash3(i + 1, k, 91) as f32;
    (1.0 - b) * row(j) + b * row(j + 1)
}

fn albedo(t: Terrain) -> Rgb {
    match t {
        Terrain::Grassland => [0.28, 0.39, 0.105],
        Terrain::Plains => [0.55, 0.42, 0.16],
        Terrain::Coast => [0.029, 0.30, 0.34],
        Terrain::Ocean => [0.012, 0.078, 0.15],
        Terrain::Forest => [0.12, 0.245, 0.06],
        Terrain::Hills => [0.35, 0.335, 0.115],
        Terrain::Mountains => [0.32, 0.29, 0.26],
        Terrain::Desert => [0.68, 0.47, 0.21],
        Terrain::Tundra => [0.53, 0.59, 0.51],
    }
}

#[derive(Clone, Copy)]
struct Sample {
    center: [f32; 2],
    terrain: Terrain,
    river: u8,
    axis: [f32; 2],
}

// Compact crests taper more gradually along the range than across it.
// The same orientation is reused by every sample touching this highland.
fn crest(along: f32, across: f32, length: f32, breadth: f32) -> f32 {
    let a = along / length;
    let b = across / breadth;
    let t = (1.0 - a * a - b * b).max(0.0);
    t * t
}

struct Bank {
    start: [f32; 2],
    tangent: [f32; 2],
}

impl Bank {
    fn new(dir: usize) -> Self {
        let (a, b) = geom::edge_corners(dir);
        let [ax, ay] = geom::corner_dir(a);
        let [bx, by] = geom::corner_dir(b);
        Self {
            start: [ax * geom::HEX_SIZE, ay * geom::HEX_SIZE],
            tangent: [bx - ax, by - ay],
        }
    }

    fn distance_squared(&self, dx: f32, dy: f32) -> f32 {
        let [tx, ty] = self.tangent;
        let (u, v) = (dx - self.start[0], dy - self.start[1]);
        let t = (u * tx + v * ty).clamp(0.0, geom::HEX_SIZE);
        let (x, y) = (u - t * tx, v - t * ty);
        x * x + y * y
    }
}

fn surface(x: f32, y: f32, nearby: &[Sample], visibility: f32, banks: &[Bank; 6]) -> Vertex {
    let broad = noise_at(x, y, 23.0);
    let grain = noise_at(x, y, 7.5);
    let mut crags = None;
    let mut weight = 0.0;
    let mut sea = 0.0;
    let mut rise = 0.0;
    let mut nearest = f32::INFINITY;
    let mut color = [0.0; 3];
    for sample in nearby {
        let dx = x - sample.center[0];
        let dy = y - sample.center[1];
        let d2 = dx * dx + dy * dy;
        // Compact support below the closest non-neighbour's distance.
        let influence = 1.0 - d2 / 2500.0;
        if influence <= 0.0 {
            continue;
        }
        let w = influence * influence;
        weight += w;
        let mut pigment = albedo(sample.terrain);
        let [cos, sin] = sample.axis;
        let u = dx * cos + dy * sin;
        let v = dy * cos - dx * sin + 6.0 * (broad - 0.5) + 3.0 * (grain - 0.5);
        match sample.terrain {
            Terrain::Ocean | Terrain::Coast => sea += w,
            Terrain::Hills => {
                // Broken parallel ridges with a wooded, darker saddle.
                let main = crest(u + 3.0, v + 3.0, 32.0, 13.0);
                let east = crest(u - 7.0, v - 13.0 + 0.25 * u, 24.0, 12.0);
                let west = crest(u + 9.0, v + 19.0 - 0.2 * u, 20.0, 10.0);
                let relief = main + 0.86 * east + 0.65 * west;
                rise += w * (1.7 + relief * (11.0 + 2.1 * grain) + 1.1 * broad);
                pigment = mix(
                    [0.20, 0.255, 0.071],
                    [0.58, 0.42, 0.17],
                    (relief + 0.2 * grain).min(1.0),
                );
            }
            Terrain::Mountains => {
                // A long rocky spine joins unequal peaks on intersecting spurs.
                let ridge = crest(u, v, 41.0, 25.0);
                let north = crest(u + 8.0, v + 2.0, 18.0, 14.0);
                let south = crest(u - 12.0, v - 4.0, 17.0, 15.0);
                let shoulder = crest(u - 4.0, v + 13.0, 21.0, 14.0);
                // Adjacent peaks share this point's folds. No ridge noise on lowland.
                let relief = *crags.get_or_insert_with(|| {
                    let folds = (noise_at(x + 0.47 * y, y * 0.65, 12.0) * 2.0 - 1.0).abs();
                    let spur = (noise_at(y - 0.32 * x, x * 0.75, 8.0) * 2.0 - 1.0).abs();
                    1.12 - 0.27 * folds - 0.22 * spur
                });
                let summit =
                    (22.0 + 4.0 * sin) * north + (20.0 - 5.0 * sin) * south + 15.0 * shoulder;
                rise += w * (3.0 + (14.0 * ridge + summit) * relief + 3.0 * grain);
            }
            _ => {}
        }
        for (out, c) in color.iter_mut().zip(pigment) {
            *out += c * w;
        }
        let mut mask = sample.river;
        while mask != 0 {
            let dir = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            nearest = nearest.min(banks[dir % 6].distance_squared(dx, dy));
        }
    }
    let radius = 4.4 + grain;
    let river = if nearest < radius * radius {
        (1.0 - nearest.sqrt() / radius).max(0.0)
    } else {
        0.0
    };
    color = color.map(|v| v / weight);
    let coast = sea / weight;
    let wet =
        ((coast - 0.5) * 2.8 + 0.5 + (grain - 0.5) * 0.52 + (broad - 0.5) * 0.6).clamp(0.0, 1.0);
    // Reserve values above one for the river shader, independent of incision depth.
    let water = wet.max(river * 1.8);
    let beach = (1.0 - (coast - 0.42).abs() * 4.0).max(0.0);
    let elevation =
        (2.0 + 1.8 * broad + 0.9 * grain + rise / weight) * (1.0 - wet.max(river * 0.93));
    color = mix(color, [0.63, 0.49, 0.31], beach);
    color = mix(color, [0.028, 0.26, 0.31], river);
    color = mix(
        color,
        [0.80, 0.87, 0.89],
        ((elevation - 24.0 + grain * 4.0) * 0.17).clamp(0.0, 1.0),
    );
    Vertex {
        position: [x, y, elevation],
        normal: [0.0; 3],
        color: color.map(|v| v * (0.76 + 0.29 * broad + 0.19 * grain)),
        water,
        visibility,
    }
}

struct Mesh {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl Mesh {
    fn triangle(&mut self, a: u32, b: u32, c: u32) {
        let [p, q, r] = [a, b, c].map(|i| self.vertices[i as usize].position);
        let [u, v, w] = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let [x, y, z] = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let normal = [v * z - w * y, w * x - u * z, u * y - v * x];
        for i in [a, b, c] {
            let n = &mut self.vertices[i as usize].normal;
            for j in 0..3 {
                n[j] += normal[j];
            }
        }
        self.indices.extend([a, b, c]);
    }

    fn tile(&mut self, col: i32, row: i32, visibility: f32, nearby: &[Sample], banks: &[Bank; 6]) {
        // Adjacent columns are staggered by half a step. The lattice
        // coordinates stay integral until conversion to world pixels.
        let first = self.vertices.len();
        let mut previous = 0;
        for i in -N..=N {
            let half = 2 * N - i.abs();
            let start = self.vertices.len() as u32;
            for j in (-half..=half).step_by(2) {
                let x = ((col * 2 + (row & 1)) * N + i) as f32 * STEP_X;
                let y = (row * 3 * N + j) as f32 * STEP_Y;
                self.vertices.push(surface(x, y, nearby, visibility, banks));
            }
            if i > -N {
                let (long, short) = if i <= 0 {
                    (start, previous)
                } else {
                    (previous, start)
                };
                let span = half as u32 + u32::from(i > 0);
                for j in 0..span {
                    let (a, b) = (long + j, short + j);
                    if i <= 0 {
                        self.triangle(a, a + 1, b)
                    } else {
                        self.triangle(a, b, a + 1)
                    }
                    if j + 1 < span {
                        if i <= 0 {
                            self.triangle(b, a + 1, b + 1)
                        } else {
                            self.triangle(b, b + 1, a + 1)
                        }
                    }
                }
            }
            previous = start;
        }
        let end = self.vertices.len();
        for k in first..end {
            let v = &mut self.vertices[k];
            let [x, y, z] = v.normal;
            let inv = (x * x + y * y + z * z).sqrt().recip();
            v.normal = v.normal.map(|c| c * inv);
        }
        if nearby[0].terrain == Terrain::Forest {
            for k in first..end {
                let base = self.vertices[k].position;
                let [cx, cy] = nearby[0].center;
                let dx = base[0] - cx;
                let dy = base[1] - cy;
                let radius = dx * dx + dy * dy;
                let seed = |s| noise::hash3(base[0] as i32, base[1] as i32, s) as f32;
                if (100.0..720.0).contains(&radius)
                    && seed(42) < 0.39
                    && self.vertices[k].water < 0.1
                {
                    let root = [
                        base[0] + (seed(47) - 0.5) * 3.6,
                        base[1] + (seed(17) - 0.5) * 3.6,
                        base[2],
                    ];
                    self.tree(root, visibility, seed(22), seed(13));
                }
            }
        }
    }

    fn tree(&mut self, [x, y, z]: [f32; 3], visibility: f32, size: f32, tone: f32) {
        let h = 6.0 + size * 8.0;
        let conifer = tone < 0.34;
        let radius = if conifer {
            1.9 + size
        } else {
            2.6 + size * 2.2
        };
        let color = mix([0.046, 0.12, 0.026], [0.17, 0.29, 0.063], tone);
        let spokes: [_; 6] = std::array::from_fn(|j| {
            let angle = (j as f32 + tone) * std::f32::consts::TAU / 6.0;
            angle.sin_cos()
        });
        let mut ring = self.vertices.len() as u32;
        for (slice, (level, width, light)) in [
            (-0.35, 0.08, 0.25),
            (0.29, 0.11, 0.35),
            (0.48, 1.0, 0.67),
            (0.80, if conifer { 0.42 } else { 0.93 }, 1.04),
            (1.0, 0.18, 1.3),
        ]
        .into_iter()
        .enumerate()
        {
            for (j, (s, c)) in spokes.into_iter().enumerate() {
                let twig = noise::hash3(x as i32, y as i32, (j + 6 * slice) as i32) as f32;
                let reach = width * radius * (0.82 + 0.4 * twig);
                self.vertices.push(Vertex {
                    position: [
                        x + c * reach,
                        y + s * reach,
                        z + h * (level + 0.12 * (twig - 0.5)),
                    ],
                    normal: [c * width, s * width, level.max(0.0)],
                    color: if slice < 2 {
                        [0.12, 0.055, 0.026]
                    } else {
                        color.map(|v| v * light * (0.8 + 0.42 * twig))
                    },
                    water: -1.0,
                    visibility,
                });
            }
            if slice != 0 {
                for i in 0..6 {
                    let a = ring + i;
                    let b = ring + (i + 1) % 6;
                    self.indices.extend([a - 6, b - 6, a, a, b - 6, b]);
                }
            }
            ring += 6;
        }
        for i in 1..5 {
            self.indices.extend([ring - 6, ring - 6 + i, ring - 5 + i]);
        }
    }
}

pub(super) fn build(view: &PlayerView) -> (Vec<Vertex>, Vec<u32>) {
    let mesh = land(&view.tiles, view.width, view.height);
    (mesh.vertices, mesh.indices)
}

fn land(tiles: &[TileView], width: i32, height: i32) -> Mesh {
    let mut count = 0;
    let mut forests = 0;
    // Compute each tile's orientation once, including when shared by six neighbours.
    let samples: Vec<_> = tiles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let terrain = t.terrain.filter(|_| t.explored)?;
            count += 1;
            forests += usize::from(terrain == Terrain::Forest);
            let (col, row) = (i as i32 % width, i as i32 / width);
            let axis = if matches!(terrain, Terrain::Hills | Terrain::Mountains) {
                let angle = 0.24 + noise::hash3(col, row, 104) as f32 * 2.65;
                let (sin, cos) = angle.sin_cos();
                [cos, sin]
            } else {
                [1.0, 0.0]
            };
            Some(Sample {
                axis,
                center: geom::center(col, row),
                terrain,
                river: t.river,
            })
        })
        .collect();
    // Exact ground counts, plus headroom for the seeded canopy. A tree has
    // five six-vertex rings, four side bands of twelve triangles, and a cap.
    let trees = forests * 32;
    let mut mesh = Mesh {
        vertices: Vec::with_capacity(count * (3 * N * (N + 1) + 1) as usize + trees * 30),
        indices: Vec::with_capacity(count * (18 * N * N) as usize + trees * 156),
    };
    let banks = std::array::from_fn(Bank::new);
    let mut nearby = Vec::with_capacity(7);
    for (i, sample) in samples.iter().enumerate() {
        let Some(center) = sample else { continue };
        nearby.clear();
        nearby.push(*center);
        nearby.extend(
            (0..6)
                .filter_map(|e| noise::neighbor_index(i, e, width, height))
                .filter_map(|j| samples[j]),
        );
        mesh.tile(
            i as i32 % width,
            i as i32 / width,
            if tiles[i].visible { 1.0 } else { 0.5 },
            &nearby,
            &banks,
        );
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(t: Terrain) -> TileView {
        TileView {
            explored: true,
            visible: true,
            terrain: Some(t),
            ruin: false,
            wonder: None,
            landmark: None,
            wonder_found: false,
            owner: None,
            resource: None,
            improvement: None,
            road: 0,
            river: 0,
            blocked: false,
        }
    }

    #[test]
    fn unknown_inputs_cannot_change_a_remembered_surface() {
        let mut prior = tile(Terrain::Grassland);
        prior.visible = false;
        let mut hidden = tile(Terrain::Mountains);
        hidden.explored = false;
        hidden.river = 63;
        let a = land(&[prior.clone(), hidden.clone()], 2, 1);
        hidden.terrain = None;
        hidden.river = 0;
        let b = land(&[prior, hidden], 2, 1);
        assert_eq!(a.indices, b.indices);
        assert_eq!(
            bytemuck::cast_slice::<Vertex, u8>(&a.vertices),
            bytemuck::cast_slice::<Vertex, u8>(&b.vertices)
        );
        assert_eq!(a.vertices.len(), (3 * N * (N + 1) + 1) as usize);
        assert!(a.vertices.iter().all(|v| v.visibility == 0.5));
    }

    #[test]
    fn cells_are_closed_and_coast_vertices_meet() {
        let mut water = tile(Terrain::Coast);
        water.visible = false;
        let mesh = land(&[tile(Terrain::Grassland), water], 2, 1);
        assert_eq!(mesh.indices.len(), (2 * 6 * N * N * 3) as usize);
        assert!(mesh.vertices.iter().all(|v| v.normal[2] > 0.0));
        let edge = |v: &&Vertex| (v.position[0] - geom::HEX_W * 0.5).abs() < 0.001;
        let (left, right) = mesh.vertices.split_at(mesh.vertices.len() / 2);
        let pairs: Vec<_> = left
            .iter()
            .filter(edge)
            .zip(right.iter().filter(edge))
            .collect();
        assert_eq!(pairs.len(), N as usize + 1);
        for (a, b) in pairs {
            assert_eq!(a.position, b.position);
            assert_eq!(a.water, b.water);
            assert!(a.water > 0.0 && a.water < 1.0);
            assert_ne!(a.visibility, b.visibility);
        }
    }

    #[test]
    fn hill_crests_rise_above_plains_but_stay_below_the_snow_line() {
        let peak = |terrain| {
            land(&[tile(terrain)], 1, 1)
                .vertices
                .iter()
                .map(|v| v.position[2])
                .fold(0.0_f32, f32::max)
        };
        let hill = peak(Terrain::Hills);
        assert!(hill > peak(Terrain::Plains) + 6.0);
        assert!(hill < 20.0);
        assert!(peak(Terrain::Mountains) > 23.0);
    }

    #[test]
    fn river_junctions_use_nearest_bank_only() {
        let river = |mask| {
            let mut t = tile(Terrain::Grassland);
            t.river = mask;
            land(&[t], 1, 1)
        };
        let (east, north, junction) = (river(1), river(2), river(3));
        for ((a, b), both) in east
            .vertices
            .iter()
            .zip(&north.vertices)
            .zip(&junction.vertices)
        {
            assert_eq!(both.water, a.water.max(b.water));
            assert_eq!(both.position[2], a.position[2].min(b.position[2]));
        }
    }

    #[test]
    fn river_reaches_its_actual_hex_edge() {
        for dir in 0..6 {
            let mut t = tile(Terrain::Plains);
            t.river = 1 << dir;
            let mesh = land(&[t], 1, 1);
            let (a, b) = geom::edge_corners(dir);
            let [x, y] = geom::corner_dir(a);
            let [u, v] = geom::corner_dir(b);
            assert!(mesh.vertices.iter().any(|p| p.water > 1.7
                && (p.position[0] - 18.0 * (x + u)).abs() < 0.001
                && (p.position[1] - 18.0 * (y + v)).abs() < 0.001));
        }
    }
}
