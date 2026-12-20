//! Integer hashes and offset-grid helpers shared by the map art (relief, forests). A port of the web map's
//! `app/src/map/noise.ts` (`hash3`, `rnd`) and `app/src/map/grid.ts` (centres, nearest tile, neighbours); it must
//! stay in step with them until the web map uses this Rust code (plans/native-client.md phase 3).

/// A hex's radius in world units.
pub const HEX_SIZE: f64 = 36.0;
/// A hex's width (pointy-top) in world units.
pub const HEX_W: f64 = HEX_SIZE * 1.732_050_807_568_877_2;
/// Rows step this far down in world units.
pub const ROW_H: f64 = HEX_SIZE * 1.5;

/// The web's `hash3`: `Math.imul` is a wrapping i32 multiply and `>>>` an unsigned shift. Stable 0..1.
pub fn hash3(i: i32, j: i32, s: i32) -> f64 {
    let mut h = i
        .wrapping_mul(374_761_393)
        .wrapping_add(j.wrapping_mul(668_265_263))
        .wrapping_add(s.wrapping_mul(982_451_653));
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    h ^= ((h as u32) >> 16) as i32;
    (h as u32) as f64 / 4_294_967_296.0
}

/// Stable 0..1 per (a, b, salt), the web's `rnd`.
pub fn rnd(a: i64, b: i64, s: i64) -> f64 {
    // JS adds in doubles, then `Math.imul` truncates to i32: wrapping i64 arithmetic then `as i32` is the same.
    hash3((a * 7 + 13) as i32, (b * 11 + 5) as i32, (s + 101) as i32)
}

/// Neighbour across edge e (E, SE, SW, W, NW, NE) as (dc, dr), by row parity: the web map's order, not the
/// engine's `DIRECTIONS`.
pub const DIRS: [[(i32, i32); 6]; 2] = [
    [(1, 0), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1)],
    [(1, 0), (1, 1), (0, 1), (-1, 0), (0, -1), (1, -1)],
];

/// The tile across edge `e` of tile `i`, or None off the map.
pub fn neighbor_index(i: usize, e: usize, w: i32, h: i32) -> Option<usize> {
    let c = i as i32 % w;
    let r = i as i32 / w;
    let (dc, dr) = DIRS[(r & 1) as usize][e];
    let (nc, nr) = (c + dc, r + dr);
    (nc >= 0 && nr >= 0 && nc < w && nr < h).then(|| (nr * w + nc) as usize)
}

/// World x of tile `i`'s centre (odd-r rows).
pub fn center_x(i: usize, w: i32) -> f64 {
    let c = i as i32 % w;
    let r = i as i32 / w;
    HEX_W * (c as f64 + 0.5 * (r & 1) as f64)
}

/// World y of tile `i`'s centre.
pub fn center_y(i: usize, w: i32) -> f64 {
    ROW_H * (i as i32 / w) as f64
}

/// JS `Math.round`: halves round up.
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// The tile whose hex contains the point, clamped into the map.
pub fn nearest_tile(x: f64, y: f64, w: i32, h: i32) -> usize {
    let r0 = js_round(y / ROW_H) as i32;
    let mut best = 0;
    let mut bd = f64::INFINITY;
    for dr in -1..=1 {
        let r = (r0 + dr).clamp(0, h - 1);
        let c0 = js_round(x / HEX_W - 0.5 * (r & 1) as f64) as i32;
        for dc in -1..=1 {
            let c = (c0 + dc).clamp(0, w - 1);
            let cx = HEX_W * (c as f64 + 0.5 * (r & 1) as f64);
            let cy = ROW_H * r as f64;
            let d = (cx - x) * (cx - x) + (cy - y) * (cy - y);
            if d < bd {
                bd = d;
                best = (r * w + c) as usize;
            }
        }
    }
    best
}
