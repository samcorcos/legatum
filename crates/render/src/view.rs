//! Where the tabletop is looked at from. The one sum that turns a point on the board into a point on the screen and
//! back: the renderer draws with it, and the browser and the native apps ask it.
//!
//! The board: x runs east, y south, z up, in the map's world units (`geom`). The screen: CSS pixels from the top left.

use crate::geom;
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};

/// Degrees down from the horizon.
pub const LOWEST: f32 = 20.;
pub const NORMAL: f32 = 50.;
pub const STRAIGHT_DOWN: f32 = 90.;
/// How far the lens sees along the screen's longer side, in degrees.
pub const LENS: f32 = 39.6;
/// The drawn ground is nowhere higher, or deeper, than this.
pub const HIGHEST: f32 = 72.;
pub const DEEPEST: f32 = -12.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The point of the board, at z = 0, in the middle of the screen.
    pub aim: [f32; 2],
    /// Screen pixels to a world unit at the aim, the 2D map's zoom.
    pub zoom: f32,
    pub lean: f32,
    /// Which way is up on the screen: degrees clockwise from north.
    pub turn: f32,
    pub lens: f32,
    pub size: [f32; 2],
}

/// A point on the ground, and its hex as an offset column and row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub at: [f32; 2],
    pub tile: [i32; 2],
}

struct Eye {
    at: Vec3,
    ahead: Vec3,
    right: Vec3,
    up: Vec3,
    /// Screen pixels from the eye to the picture.
    depth: f32,
}

impl View {
    /// None for numbers no view can have. The lean is kept within its limits.
    pub fn new(aim: [f32; 2], zoom: f32, lean: f32, turn: f32, size: [f32; 2]) -> Option<Self> {
        let all = [aim[0], aim[1], zoom, lean, turn, size[0], size[1]];
        let sound =
            all.iter().all(|v| v.is_finite()) && zoom > 0. && size[0] >= 1. && size[1] >= 1.;
        sound.then(|| Self {
            aim,
            zoom,
            lean: lean.clamp(LOWEST, STRAIGHT_DOWN),
            turn: turn.rem_euclid(360.),
            lens: LENS,
            size,
        })
    }

    fn eye(&self) -> Eye {
        // Exactly straight down, so that no rounding tips the board.
        let (sin, cos) = if self.lean >= STRAIGHT_DOWN {
            (1., 0.)
        } else {
            self.lean.to_radians().sin_cos()
        };
        let (east, north) = self.turn.to_radians().sin_cos();
        let ground = vec3(east, -north, 0.);
        let depth = self.size[0].max(self.size[1]) / 2. / (self.lens / 2.).to_radians().tan();
        let ahead = ground * cos - Vec3::Z * sin;
        Eye {
            at: vec3(self.aim[0], self.aim[1], 0.) - ahead * (depth / self.zoom),
            ahead,
            right: vec3(north, east, 0.),
            up: ground * sin + Vec3::Z * cos,
            depth,
        }
    }

    /// The eye's own place over the board, for light and for what stands in the way.
    pub fn eye_at(&self) -> [f32; 3] {
        self.eye().at.into()
    }

    /// Screen pixels from the eye to the picture: a thing one unit wide and `d` away shows this many over `d` wide.
    pub fn depth(&self) -> f32 {
        self.eye().depth
    }

    /// From the board to clip space, depth 0 to 1.
    pub fn matrix(&self) -> Mat4 {
        let eye = self.eye();
        let [w, h] = self.size;
        let away = eye.depth / self.zoom;
        // The lowest view still stands well above the highest peak at every zoom the map allows. The far end takes in
        // the largest board from there.
        let (near, far) = (away * 0.1, away * 4. + 12_000.);
        let deep = far / (far - near);
        let row = |axis: Vec3, by: f32| (axis * by).extend(-axis.dot(eye.at) * by);
        let z = row(eye.ahead, 1.);
        Mat4::from_cols(
            row(eye.right, 2. * eye.depth / w),
            row(eye.up, 2. * eye.depth / h),
            z * deep - Vec4::W * (near * deep),
            z,
        )
        .transpose()
    }

    /// Where a point of the board shows on the screen. None behind the eye.
    pub fn project(&self, p: [f32; 3]) -> Option<[f32; 2]> {
        let eye = self.eye();
        let to = Vec3::from(p) - eye.at;
        let deep = to.dot(eye.ahead);
        (deep > 0.).then(|| {
            [
                self.size[0] / 2. + eye.right.dot(to) * eye.depth / deep,
                self.size[1] / 2. - eye.up.dot(to) * eye.depth / deep,
            ]
        })
    }

    /// The board's point at height `z` under a point of the screen. None at or above the horizon.
    pub fn level(&self, [px, py]: [f32; 2], z: f32) -> Option<[f32; 2]> {
        let eye = self.eye();
        let to = eye.ahead * eye.depth + eye.right * (px - self.size[0] / 2.)
            - eye.up * (py - self.size[1] / 2.);
        let at = eye.at;
        (to.z < 0. && at.z > z).then(|| (at + to * ((z - at.z) / to.z)).truncate().into())
    }

    /// The first ground a line of sight meets, on a board of `size` hexes with the drawn ground's own `height`.
    pub fn pick(
        &self,
        screen: [f32; 2],
        size: [i32; 2],
        height: impl Fn(f32, f32) -> f32,
    ) -> Option<Pick> {
        let top = Vec2::from(self.level(screen, HIGHEST)?);
        let foot = Vec2::from(self.level(screen, DEEPEST)?);
        let under = |t: f32| {
            let p = top.lerp(foot, t);
            HIGHEST + (DEEPEST - HIGHEST) * t <= height(p.x, p.y)
        };
        let steps = (top.distance(foot) / 1.5).ceil().clamp(64., 4096.);
        let hit = (1..steps as u32)
            .map(|n| n as f32 / steps)
            .find(|&t| under(t))
            .unwrap_or(1.);
        let (mut above, mut below) = (hit - 1. / steps, hit);
        for _ in 0..16 {
            let middle = (above + below) / 2.;
            if under(middle) {
                below = middle;
            } else {
                above = middle;
            }
        }
        let p = top.lerp(foot, below);
        let (col, row) = geom::tile_at(p.x, p.y);
        ((0..size[0]).contains(&col) && (0..size[1]).contains(&row)).then_some(Pick {
            at: p.into(),
            tile: [col, row],
        })
    }

    /// The aim that puts the board's point `to`, at height `z`, under a point of the screen, for a drag or a zoom that
    /// holds what is under the pointer.
    pub fn aim_for(&self, to: [f32; 2], z: f32, screen: [f32; 2]) -> Option<[f32; 2]> {
        let under = Vec2::from(self.level(screen, z)?);
        Some((vec2(self.aim[0], self.aim[1]) + Vec2::from(to) - under).into())
    }

    /// Whether anything within `radius` of a point of the board can show.
    pub fn sees(&self) -> impl Fn([f32; 3], f32) -> bool + use<> {
        let m = self.matrix();
        let w = m.row(3);
        let sides = [
            w + m.row(0),
            w - m.row(0),
            w + m.row(1),
            w - m.row(1),
            m.row(2),
            w - m.row(2),
        ]
        .map(|p| p / p.truncate().length());
        move |p, radius| {
            let p = Vec3::from(p).extend(1.);
            sides.iter().all(|side| side.dot(p) > -radius)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    const SIZE: [f32; 2] = [1440., 900.];
    const LEANS: [f32; 6] = [90., 89.9, 70., 50., 35., 20.];

    fn views() -> Vec<View> {
        let mut all = Vec::new();
        for lean in LEANS {
            for turn in [0., 30., 90., 180., 270., 333.] {
                for size in [SIZE, [390., 844.]] {
                    for zoom in [0.28, 0.62, 1.25, 2.4] {
                        all.push(View::new([900., 700.], zoom, lean, turn, size).unwrap());
                    }
                }
            }
        }
        all
    }

    fn close(a: [f32; 2], b: [f32; 2], within: f32) -> bool {
        (a[0] - b[0]).abs() < within && (a[1] - b[1]).abs() < within
    }

    #[test]
    fn straight_down_is_the_flat_map() {
        let view = View::new([900., 700.], 1.25, 90., 0., SIZE).unwrap();
        let flat = Camera {
            center: view.aim,
            zoom: view.zoom,
        };
        for [x, y] in [[900., 700.], [640., 520.], [1300., 1010.]] {
            let a = view.project([x, y, 0.]).unwrap();
            let b = flat.world_to_screen(x, y, SIZE[0], SIZE[1]);
            assert!(close(a, b, 0.02), "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_hex_at_the_aim_is_as_wide_as_on_the_flat_map() {
        for view in views() {
            let [x, y] = view.aim;
            let (sin, cos) = view.turn.to_radians().sin_cos();
            let a = view.project([x - cos, y - sin, 0.]).unwrap();
            let b = view.project([x + cos, y + sin, 0.]).unwrap();
            assert!((b[0] - a[0] - 2. * view.zoom).abs() < 0.01, "{view:?}");
            assert!((b[1] - a[1]).abs() < 0.01, "{view:?}");
            let middle = view.size.map(|s| s / 2.);
            assert!(close(view.project([x, y, 0.]).unwrap(), middle, 0.01));
        }
    }

    #[test]
    fn north_is_up_until_the_view_turns_and_a_tower_rises() {
        for lean in LEANS {
            let at = |turn, p| {
                let view = View::new([0., 0.], 1., lean, turn, SIZE).unwrap();
                view.project(p).unwrap()
            };
            assert!(at(0., [0., -50., 0.])[1] < 450., "north is up");
            assert!(at(0., [50., 0., 0.])[0] > 720., "east is right");
            assert!(at(90., [50., 0., 0.])[1] < 450., "facing east, east is up");
            assert!(at(90., [0., 50., 0.])[0] > 720., "and south is right");
            if lean < 89. {
                assert!(at(0., [0., 0., 20.])[1] < 450., "a tower rises");
            }
        }
    }

    #[test]
    fn the_matrix_and_the_projection_agree() {
        for view in views() {
            for p in [[900., 700., 0.], [860., 640., 30.], [1000., 800., -5.]] {
                let clip = view.matrix() * Vec3::from(p).extend(1.);
                let at = [
                    (clip.x / clip.w + 1.) / 2. * view.size[0],
                    (1. - clip.y / clip.w) / 2. * view.size[1],
                ];
                assert!(close(at, view.project(p).unwrap(), 0.05), "{view:?}");
                let deep = clip.z / clip.w;
                assert!((0. ..=1.).contains(&deep), "{deep} {view:?}");
            }
        }
    }

    #[test]
    fn a_pick_gives_back_the_point_and_its_hex() {
        for view in views() {
            for (col, row) in [(14, 13), (13, 12), (15, 14), (12, 13)] {
                let [x, y] = geom::center(col, row);
                for (dx, dy) in [(0., 0.), (25., 0.), (-14., 20.), (0., -28.)] {
                    let p = [x + dx, y + dy];
                    let screen = view.project([p[0], p[1], 0.]).unwrap();
                    let pick = view.pick(screen, [44, 26], |_, _| 0.).unwrap();
                    assert!(close(pick.at, p, 0.1), "{pick:?} {p:?} {view:?}");
                    assert_eq!(pick.tile, [col, row]);
                }
            }
        }
    }

    /// A hill hides what is behind it, and picking follows the hill that is drawn.
    #[test]
    fn a_pick_stops_at_the_first_ground_in_the_way() {
        let hill = |x: f32, y: f32| 40. * (-((x - 900.).powi(2) + (y - 700.).powi(2)) / 200.).exp();
        for view in views() {
            let screen = view.project([900., 700., 40.]).unwrap();
            let pick = view.pick(screen, [44, 26], hill).unwrap();
            assert!(close(pick.at, [900., 700.], 1.5), "{pick:?} {view:?}");
        }
        let low = View::new([900., 700.], 1.25, 20., 0., SIZE).unwrap();
        let behind = low.project([900., 660., 0.]).unwrap();
        let pick = low.pick(behind, [44, 26], hill).unwrap();
        assert!(pick.at[1] > 690., "the hill is in the way: {pick:?}");
    }

    #[test]
    fn nothing_is_picked_off_the_board() {
        let view = View::new([0., 0.], 1., 20., 0., [400., 1200.]).unwrap();
        assert_eq!(view.pick([200., 0.], [10, 10], |_, _| 0.), None);
        let view = View::new([-500., 0.], 1., 50., 0., SIZE).unwrap();
        assert_eq!(view.pick([720., 450.], [10, 10], |_, _| 0.), None);
    }

    #[test]
    fn a_drag_keeps_the_point_under_the_pointer() {
        for mut view in views() {
            let middle = view.size.map(|s| s / 2.);
            let held = view.level([middle[0] - 60., middle[1] + 90.], 0.).unwrap();
            let to = [middle[0] + 40., middle[1] - 30.];
            view.aim = view.aim_for(held, 0., to).unwrap();
            let at = view.project([held[0], held[1], 0.]).unwrap();
            assert!(close(at, to, 0.1), "{at:?} {to:?} {view:?}");
        }
    }

    #[test]
    fn what_shows_is_seen_and_what_is_behind_is_not() {
        for view in views() {
            let sees = view.sees();
            assert!(sees([900., 700., 0.], 1.));
            let [x, y] = view.level([1., view.size[1] - 1.], 0.).unwrap();
            assert!(sees([x, y, 0.], 1.), "{view:?}");
            let eye = view.eye_at();
            let behind = [2. * eye[0] - 900., 2. * eye[1] - 700., 2. * eye[2]];
            assert!(!sees(behind, 1.), "{view:?}");
        }
    }

    #[test]
    fn a_view_keeps_its_limits() {
        assert_eq!(View::new([0., 0.], 1., 5., 0., SIZE).unwrap().lean, LOWEST);
        assert_eq!(View::new([0., 0.], 1., 95., -30., SIZE).unwrap().turn, 330.);
        assert_eq!(View::new([0., 0.], 0., 50., 0., SIZE), None);
        assert_eq!(View::new([f32::NAN, 0.], 1., 50., 0., SIZE), None);
    }
}
