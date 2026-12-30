//! Where the map is looked at from: a world point at the centre of the screen and a zoom.

use crate::geom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World point shown at the centre of the viewport.
    pub center: [f32; 2],
    /// Screen pixels per world pixel.
    pub zoom: f32,
}

impl Camera {
    /// The whole map, centred, fitted inside a `vw` x `vh` viewport.
    pub fn fit(map_w: i32, map_h: i32, vw: f32, vh: f32) -> Camera {
        let [x0, y0, x1, y1] = geom::map_bounds(map_w.max(1), map_h.max(1));
        let vw = if vw.is_finite() { vw.max(0.0) } else { 0.0 };
        let vh = if vh.is_finite() { vh.max(0.0) } else { 0.0 };
        let zoom = (vw / (x1 - x0)).min(vh / (y1 - y0));
        Camera {
            center: [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
            zoom,
        }
    }

    /// Centred on the tile at offset (`col`, `row`).
    pub fn on_tile(col: i32, row: i32, zoom: f32) -> Camera {
        Camera {
            center: geom::center(col, row),
            zoom,
        }
    }

    /// Column-major 4x4 matrix taking world pixels to clip space for a `vw` x `vh` viewport.
    pub fn matrix(&self, vw: f32, vh: f32) -> [[f32; 4]; 4] {
        if !self.zoom.is_finite()
            || self.zoom <= 0.0
            || !vw.is_finite()
            || vw <= 0.0
            || !vh.is_finite()
            || vh <= 0.0
            || !self.center[0].is_finite()
            || !self.center[1].is_finite()
        {
            return [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
        }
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
        if !self.zoom.is_finite()
            || self.zoom <= 0.0
            || !sx.is_finite()
            || !sy.is_finite()
            || !vw.is_finite()
            || !vh.is_finite()
            || !self.center[0].is_finite()
            || !self.center[1].is_finite()
        {
            return [
                if self.center[0].is_finite() {
                    self.center[0]
                } else {
                    0.0
                },
                if self.center[1].is_finite() {
                    self.center[1]
                } else {
                    0.0
                },
            ];
        }
        [
            self.center[0] + (sx - vw / 2.0) / self.zoom,
            self.center[1] + (sy - vh / 2.0) / self.zoom,
        ]
    }

    /// The screen point (top-left origin) world point (`x`, `y`) is drawn at.
    pub fn world_to_screen(&self, x: f32, y: f32, vw: f32, vh: f32) -> [f32; 2] {
        if !self.zoom.is_finite()
            || !x.is_finite()
            || !y.is_finite()
            || !vw.is_finite()
            || !vh.is_finite()
            || !self.center[0].is_finite()
            || !self.center[1].is_finite()
        {
            return [0.0, 0.0];
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tap anywhere well inside a tile picks that tile, at every zoom and pan.
    #[test]
    fn a_tap_picks_the_tile_under_it_at_every_zoom() {
        use legatum_core::hex::Hex;
        let (vw, vh) = (1170.0, 2532.0);
        let mut checked = 0;
        for &zoom in &[0.15, 0.4, 0.9, 1.0, 1.7, 2.6, 7.2] {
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
