//! Where the map is looked at from: a world point at the centre of the screen and a zoom.

use crate::geom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World point shown at the centre of the viewport.
    pub center: [f32; 2],
    /// Screen pixels per world pixel.
    pub zoom: f32,
}

pub const MIN_ZOOM: f32 = 0.15;
pub const MAX_ZOOM: f32 = 3.0;

impl Camera {
    /// The whole map, centred, fitted inside a `vw` x `vh` viewport.
    pub fn fit(map_w: i32, map_h: i32, vw: f32, vh: f32) -> Camera {
        let [x0, y0, x1, y1] = geom::map_bounds(map_w, map_h);
        let zoom = (vw / (x1 - x0))
            .min(vh / (y1 - y0))
            .clamp(MIN_ZOOM, MAX_ZOOM);
        Camera {
            center: [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
            zoom,
        }
    }

    /// Centred on the tile at offset (`col`, `row`).
    pub fn on_tile(col: i32, row: i32, zoom: f32) -> Camera {
        Camera {
            center: geom::center(col, row),
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
        }
    }

    /// Column-major 4x4 matrix taking world pixels to clip space for a `vw` x `vh` viewport.
    pub fn matrix(&self, vw: f32, vh: f32) -> [[f32; 4]; 4] {
        let sx = 2.0 * self.zoom / vw;
        let sy = -2.0 * self.zoom / vh;
        [
            [sx, 0.0, 0.0, 0.0],
            [0.0, sy, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-self.center[0] * sx, -self.center[1] * sy, 0.0, 1.0],
        ]
    }

    /// The world point under screen point (`sx`, `sy`), top-left origin.
    pub fn screen_to_world(&self, sx: f32, sy: f32, vw: f32, vh: f32) -> [f32; 2] {
        [
            self.center[0] + (sx - vw / 2.0) / self.zoom,
            self.center[1] + (sy - vh / 2.0) / self.zoom,
        ]
    }

    /// The screen point (top-left origin) world point (`x`, `y`) is drawn at.
    pub fn world_to_screen(&self, x: f32, y: f32, vw: f32, vh: f32) -> [f32; 2] {
        [
            (x - self.center[0]) * self.zoom + vw / 2.0,
            (y - self.center[1]) * self.zoom + vh / 2.0,
        ]
    }

    /// The tile under screen point (`sx`, `sy`) (a tap), in axial coordinates. May be off the map.
    pub fn hex_at(&self, sx: f32, sy: f32, vw: f32, vh: f32) -> legatum_core::hex::Hex {
        let [x, y] = self.screen_to_world(sx, sy, vw, vh);
        let (c, r) = geom::tile_at(x, y);
        legatum_core::hex::Hex::from_offset(c, r)
    }

    /// Move the map with a finger: the world point under the finger follows it.
    pub fn pan_by(&mut self, dx_screen: f32, dy_screen: f32) {
        self.center[0] -= dx_screen / self.zoom;
        self.center[1] -= dy_screen / self.zoom;
    }

    /// Zoom by `factor` keeping the world point under screen point (`sx`, `sy`) fixed (a pinch).
    pub fn zoom_at(&mut self, factor: f32, sx: f32, sy: f32, vw: f32, vh: f32) {
        let before = self.screen_to_world(sx, sy, vw, vh);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.screen_to_world(sx, sy, vw, vh);
        self.center[0] += before[0] - after[0];
        self.center[1] += before[1] - after[1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_point_under_the_fingers() {
        let mut cam = Camera {
            center: [500.0, 300.0],
            zoom: 1.0,
        };
        let before = cam.screen_to_world(100.0, 80.0, 800.0, 600.0);
        cam.zoom_at(1.7, 100.0, 80.0, 800.0, 600.0);
        let after = cam.screen_to_world(100.0, 80.0, 800.0, 600.0);
        assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3);
    }

    /// A tap anywhere well inside a tile picks that tile, at every zoom and pan.
    #[test]
    fn a_tap_picks_the_tile_under_it_at_every_zoom() {
        use legatum_core::hex::Hex;
        let (vw, vh) = (1170.0, 2532.0);
        let mut checked = 0;
        for &zoom in &[MIN_ZOOM, 0.4, 0.9, 1.0, 1.7, 2.6, MAX_ZOOM] {
            for &(pan_c, pan_r) in &[(0, 0), (37, 21), (79, 49)] {
                let cam = Camera::on_tile(pan_c, pan_r, zoom);
                for r in (pan_r - 12).max(0)..pan_r + 12 {
                    for c in (pan_c - 12).max(0)..pan_c + 12 {
                        let hex = Hex::from_offset(c, r);
                        let [wx, wy] = geom::hex_center(hex);
                        let [sx, sy] = cam.world_to_screen(wx, wy, vw, vh);
                        assert_eq!(
                            cam.hex_at(sx, sy, vw, vh),
                            hex,
                            "centre of {c},{r} at {zoom}"
                        );
                        // Points toward each corner, 85% of the way to the inscribed circle.
                        let inner = geom::HEX_SIZE * 0.866 * 0.85 * zoom;
                        for k in 0..6 {
                            let d = geom::corner_dir(k);
                            let (px, py) = (sx + d[0] * inner, sy + d[1] * inner);
                            assert_eq!(cam.hex_at(px, py, vw, vh), hex, "near {c},{r} at {zoom}");
                            let back = cam.screen_to_world(px, py, vw, vh);
                            let again = cam.world_to_screen(back[0], back[1], vw, vh);
                            assert!((again[0] - px).abs() < 0.01 && (again[1] - py).abs() < 0.01);
                        }
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 1500, "{checked} tiles");
    }

    #[test]
    fn matrix_puts_the_centre_at_the_origin() {
        let cam = Camera {
            center: [123.0, 45.0],
            zoom: 2.0,
        };
        let m = cam.matrix(640.0, 480.0);
        let x = m[0][0] * 123.0 + m[3][0];
        let y = m[1][1] * 45.0 + m[3][1];
        assert!(x.abs() < 1e-5 && y.abs() < 1e-5);
    }
}
