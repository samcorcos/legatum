//! Where the map is looked at from: a world point at the centre of the screen and a zoom.

use crate::geom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World point shown at the centre of the viewport.
    pub center: [f32; 2],
    /// Screen pixels per world pixel.
    pub zoom: f32,
}

/// The web's zoom limits (`gestures.ts`), in points per world pixel, so every screen density zooms equally far.
const FAR_ZOOM: f64 = 0.28;
const NEAR_ZOOM: f64 = 2.4;

/// How far a player may zoom, in screen pixels per world pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomLimits {
    pub min: f32,
    pub max: f32,
}

impl ZoomLimits {
    /// For a `map_w` x `map_h` map on a `vw` x `vh` pixel viewport with `dpr` pixels per point. On a screen too
    /// small to show the whole map at the web's far limit, the player may zoom out until it fits.
    pub fn of(map_w: i32, map_h: i32, vw: f32, vh: f32, dpr: f64) -> ZoomLimits {
        let dpr = if dpr.is_finite() && dpr > 0.0 {
            dpr
        } else {
            1.0
        };
        let max = (NEAR_ZOOM * dpr) as f32;
        let fit = Camera::fit(map_w, map_h, vw, vh).zoom;
        let far = (FAR_ZOOM * dpr) as f32;
        let min = if fit.is_finite() && fit > 0.0 {
            far.min(fit)
        } else {
            far
        };
        ZoomLimits {
            min: min.min(max),
            max,
        }
    }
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

    /// Move the map with a finger: the world point under the finger follows it.
    pub fn pan_by(&mut self, dx_screen: f32, dy_screen: f32) {
        if !self.zoom.is_finite()
            || self.zoom <= 0.0
            || !dx_screen.is_finite()
            || !dy_screen.is_finite()
        {
            return;
        }
        self.center[0] -= dx_screen / self.zoom;
        self.center[1] -= dy_screen / self.zoom;
    }

    /// Zoom by `factor` within `limits`, keeping the world point under screen point (`sx`, `sy`) fixed (a pinch).
    pub fn zoom_at(
        &mut self,
        factor: f32,
        [sx, sy]: [f32; 2],
        [vw, vh]: [f32; 2],
        limits: ZoomLimits,
    ) {
        if !limits.min.is_finite() || !limits.max.is_finite() || limits.min <= 0.0 {
            return;
        }
        let max = limits.max.max(limits.min);
        if !self.zoom.is_finite() || self.zoom <= 0.0 {
            self.zoom = limits.min;
            return;
        }
        if !factor.is_finite() || factor <= 0.0 {
            self.zoom = self.zoom.clamp(limits.min, max);
            return;
        }
        let before = self.screen_to_world(sx, sy, vw, vh);
        self.zoom = (self.zoom * factor).max(limits.min).min(max);
        let after = self.screen_to_world(sx, sy, vw, vh);
        self.center[0] += before[0] - after[0];
        self.center[1] += before[1] - after[1];
    }

    /// Keep a `map_w` x `map_h` map in view on a `vw` x `vh` viewport (the web's `clampCamera` in `gestures.ts`): the
    /// view may pass the map's edge a little, so that an edge tile can be brought clear of the panels.
    pub fn keep_on_map(&mut self, map_w: i32, map_h: i32, vw: f32, vh: f32) {
        let [x0, y0, x1, y1] = geom::map_bounds(map_w.max(1), map_h.max(1));
        if !self.zoom.is_finite() || self.zoom <= 0.0 || !vw.is_finite() || !vh.is_finite() {
            let safe = |v: f32, lo: f32, hi: f32| {
                if v.is_finite() {
                    v.clamp(lo, hi)
                } else {
                    (lo + hi) / 2.0
                }
            };
            self.center = [safe(self.center[0], x0, x1), safe(self.center[1], y0, y1)];
            return;
        }
        let clamp = |v: f32, lo: f32, hi: f32, view: f32| {
            let past = view / 2.0 / self.zoom * 0.6 - 40.0;
            let (lo, hi) = (lo - past, hi + past);
            if !v.is_finite() || lo > hi {
                (lo + hi) / 2.0
            } else {
                v.clamp(lo, hi)
            }
        };
        self.center = [
            clamp(self.center[0], x0, x1, vw),
            clamp(self.center[1], y0, y1, vh),
        ];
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
        let limits = ZoomLimits::of(80, 50, 800.0, 600.0, 1.0);
        cam.zoom_at(1.7, [100.0, 80.0], [800.0, 600.0], limits);
        assert_eq!(cam.zoom, 1.7);
        let after = cam.screen_to_world(100.0, 80.0, 800.0, 600.0);
        assert!((before[0] - after[0]).abs() < 1e-3 && (before[1] - after[1]).abs() < 1e-3);
    }

    /// The same phone zooms equally far in points at every density, and out until the whole map fits.
    #[test]
    fn zoom_limits_are_the_same_in_points_at_every_density() {
        for dpr in [1.0, 2.0, 3.0] {
            let screen = [390.0 * dpr as f32, 844.0 * dpr as f32];
            let limits = ZoomLimits::of(80, 50, screen[0], screen[1], dpr);
            let mut cam = Camera::on_tile(40, 25, (0.9 * dpr) as f32);
            let mut pinch = |factor| {
                for _ in 0..20 {
                    cam.zoom_at(factor, [screen[0] / 2.0, 200.0], screen, limits);
                }
                cam.zoom as f64 / dpr
            };
            assert!((pinch(1.3) - 2.4).abs() < 1e-5, "closest at {dpr}x");
            let far = Camera::fit(80, 50, 390.0, 844.0).zoom as f64;
            assert!(far < 0.28, "a Standard map is wider than a phone");
            assert!((pinch(0.7) - far).abs() < 1e-5, "farthest at {dpr}x");
            // A big screen stops at the web's far limit, though the whole map would fit closer in.
            let wide = ZoomLimits::of(20, 12, 1440.0 * dpr as f32, 900.0 * dpr as f32, dpr);
            assert!((wide.min as f64 / dpr - 0.28).abs() < 1e-5);
        }
    }

    /// However far the player drags, part of the map stays on the screen, and as much of it in points at every density.
    #[test]
    fn a_drag_never_takes_the_map_off_the_screen() {
        let [x0, y0, x1, y1] = geom::map_bounds(80, 50);
        for dpr in [1.0f32, 2.0, 3.0] {
            let (vw, vh) = (390.0 * dpr, 844.0 * dpr);
            let far = ZoomLimits::of(80, 50, vw, vh, dpr as f64).min / dpr;
            for zoom in [far, 0.28, 0.9, 2.4] {
                for (dx, dy) in [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
                    let mut cam = Camera::on_tile(40, 25, zoom * dpr);
                    cam.pan_by(dx * 1e6, dy * 1e6);
                    cam.keep_on_map(80, 50, vw, vh);
                    let [left, top] = cam.world_to_screen(x0, y0, vw, vh);
                    let [right, bottom] = cam.world_to_screen(x1, y1, vw, vh);
                    // A fifth of the screen, and 40 world pixels more.
                    let (sx, sy) = (vw * 0.2 + 39.0 * cam.zoom, vh * 0.2 + 39.0 * cam.zoom);
                    let at = format!("{zoom} at {dpr}x, dragged {dx},{dy}");
                    assert!(left <= vw - sx && right >= sx, "{at}: {left}..{right}");
                    assert!(top <= vh - sy && bottom >= sy, "{at}: {top}..{bottom}");
                }
            }
        }
    }

    /// A tile at the very edge can still be centred, and a view already on the map does not move.
    #[test]
    fn keeping_to_the_map_leaves_a_tile_in_the_centre_alone() {
        for (c, r) in [(0, 0), (79, 0), (0, 49), (79, 49), (40, 25)] {
            for zoom in [0.9, 1.8, 2.7] {
                let mut cam = Camera::on_tile(c, r, zoom);
                cam.keep_on_map(80, 50, 390.0 * zoom / 0.9, 844.0 * zoom / 0.9);
                assert_eq!(cam, Camera::on_tile(c, r, zoom), "{c},{r} at {zoom}");
            }
        }
    }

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
