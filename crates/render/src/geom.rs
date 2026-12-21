//! Hex geometry in world pixels, the same as the web map (`app/src/map/grid.ts`): pointy-top hexes
//! in odd-r offset rows, `HEX_SIZE` from centre to corner.

use legatum_core::hex::Hex;

pub const HEX_SIZE: f32 = 36.0;
/// Width of one hex (corner-to-corner across the flats).
pub const HEX_W: f32 = HEX_SIZE * 1.732_050_8;
/// Vertical distance between row centres.
pub const ROW_H: f32 = HEX_SIZE * 1.5;

/// Centre of the tile at offset (`col`, `row`).
pub fn center(col: i32, row: i32) -> [f32; 2] {
    [
        HEX_W * (col as f32 + 0.5 * (row & 1) as f32),
        ROW_H * row as f32,
    ]
}

/// Centre of a hex given in axial coordinates.
pub fn hex_center(h: Hex) -> [f32; 2] {
    let (c, r) = h.to_offset();
    center(c, r)
}

/// Unit vector to corner `k` (0..6) of a pointy-top hex, at angle 60k - 30 degrees, y down.
pub fn corner_dir(k: usize) -> [f32; 2] {
    let a = (60.0 * (k % 6) as f32 - 30.0).to_radians();
    [a.cos(), a.sin()]
}

/// The two corners bounding the edge toward neighbour direction `dir` (`legatum_core::hex::DIRECTIONS`:
/// east, then counter-clockwise on screen with y down).
pub fn edge_corners(dir: usize) -> (usize, usize) {
    let d = dir % 6;
    ((6 - d) % 6, (7 - d) % 6)
}

/// The tile (offset col, row) under world point (`x`, `y`), by axial rounding. May be off the map.
pub fn tile_at(x: f32, y: f32) -> (i32, i32) {
    // Axial fractional coordinates for pointy-top hexes, then cube rounding.
    let q = (1.732_050_8 / 3.0 * x - y / 3.0) / HEX_SIZE;
    let r = (2.0 / 3.0 * y) / HEX_SIZE;
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    Hex::new(rq as i32, rr as i32).to_offset()
}

/// World-space bounds of a `width` x `height` map: (min x, min y, max x, max y).
pub fn map_bounds(width: i32, height: i32) -> [f32; 4] {
    [
        -HEX_W * 0.5,
        -HEX_SIZE,
        HEX_W * width as f32,
        ROW_H * (height - 1).max(0) as f32 + HEX_SIZE,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_at_finds_every_centre_and_points_near_it() {
        for row in 0..12 {
            for col in 0..12 {
                let [x, y] = center(col, row);
                assert_eq!(tile_at(x, y), (col, row));
                for k in 0..6 {
                    let [dx, dy] = corner_dir(k);
                    assert_eq!(tile_at(x + dx * 30.0, y + dy * 30.0), (col, row));
                }
            }
        }
    }

    #[test]
    fn edge_corners_face_their_neighbour() {
        let h = Hex::from_offset(5, 6);
        let c = hex_center(h);
        for dir in 0..6 {
            let n = hex_center(h.neighbor(dir));
            let mid_n = [(c[0] + n[0]) / 2.0, (c[1] + n[1]) / 2.0];
            let (a, b) = edge_corners(dir);
            let (ca, cb) = (corner_dir(a), corner_dir(b));
            let mid_edge = [
                c[0] + (ca[0] + cb[0]) * HEX_SIZE / 2.0,
                c[1] + (ca[1] + cb[1]) * HEX_SIZE / 2.0,
            ];
            assert!((mid_edge[0] - mid_n[0]).abs() < 0.01, "dir {dir}");
            assert!((mid_edge[1] - mid_n[1]).abs() < 0.01, "dir {dir}");
        }
    }
}
