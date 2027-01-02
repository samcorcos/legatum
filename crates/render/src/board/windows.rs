//! Towers never hide a piece. A town of tall buildings opens a soft round window wherever one of them stands between the eye
//! and a unit (windows.wgsl). Here the board finds, for each such town in view, the few pieces it could hide: the shader
//! asks about those alone, and a town that hides nothing is drawn as any other model is.

/// A town with nothing higher than this hides no piece: the lowest, a tank, still shows over it. No town before the skylines
/// of the late ages is as high.
pub const TALL: f32 = 16.;
/// The most windows in one frame (`windows` in light.wgsl), and in one town.
pub const MOST: usize = 64;
const EACH: usize = 12;
/// How far a window's soft edge goes, by its radius, as in windows.wgsl.
const EDGE: f32 = 1.5;

/// A piece on the board: its foot, how wide its base is and how high it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: [f32; 3],
    pub base: f32,
    pub high: f32,
}

/// A town of tall buildings: the middle of its ground, how far it reaches and how high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tall {
    pub tile: u32,
    pub at: [f32; 3],
    pub reach: f32,
    pub high: f32,
}

/// The windows of one frame.
#[derive(Default)]
pub struct Windows {
    /// The ball round each piece: its middle and its radius. A town's lie together.
    pub balls: Vec<[f32; 4]>,
    /// For each town with any: where they begin, and how many.
    towns: Vec<(u32, [u16; 2])>,
}

impl Windows {
    pub fn find(eye: [f32; 3], towns: &[Tall], pieces: &[Piece]) -> Self {
        let mut all = Self::default();
        for town in towns {
            let mut own: Vec<_> = (pieces.iter())
                .filter_map(|p| Some((hidden(eye, town, p)?, ball(eye, p))))
                .collect();
            // Those deepest behind the town first, if there are too many.
            own.sort_by(|a, b| a.0.total_cmp(&b.0));
            own.truncate(EACH.min(MOST - all.balls.len()));
            if !own.is_empty() {
                let span = [all.balls.len(), own.len()].map(|n| n as u16);
                all.towns.push((town.tile, span));
                all.balls.extend(own.into_iter().map(|o| o.1));
            }
        }
        all
    }

    /// Where a town's windows begin, and how many it has.
    pub fn of(&self, tile: u32) -> [u16; 2] {
        let own = self.towns.iter().find(|t| t.0 == tile);
        own.map_or([0; 2], |t| t.1)
    }

    /// As the shader has them.
    pub fn rows(&self) -> [[f32; 4]; MOST] {
        let mut rows = [[0.; 4]; MOST];
        rows[..self.balls.len()].copy_from_slice(&self.balls);
        rows
    }
}

/// The way over the ground from a piece to the eye, how far that is, and how far the line of sight climbs with each unit.
fn sight(eye: [f32; 3], [x, y, z]: [f32; 3]) -> ([f32; 2], f32) {
    let [dx, dy] = [eye[0] - x, eye[1] - y];
    let far = dx.hypot(dy).max(1e-3);
    ([dx / far, dy / far], (eye[2] - z) / far)
}

/// A ball that shows the piece from head to foot, as large as the eye sees it: seen from above, a tall one is no wider than its
/// base.
fn ball(eye: [f32; 3], p: &Piece) -> [f32; 4] {
    let (_, climb) = sight(eye, p.at);
    let long = climb.hypot(1.);
    let shows = 0.5 * p.high / long + p.base * climb / long;
    let [x, y, z] = p.at;
    [x, y, z + 0.5 * p.high, shows.max(p.base)]
}

/// How high a line of sight to the piece is over the foot of the town where it leaves the town's ground on the piece's side, if
/// the town is high enough there to touch its window.
fn hidden(eye: [f32; 3], town: &Tall, p: &Piece) -> Option<f32> {
    let ([a, b], climb) = sight(eye, p.at);
    let [dx, dy] = [town.at[0] - p.at[0], town.at[1] - p.at[1]];
    let (along, off) = (dx * a + dy * b, dx * b - dy * a);
    let reach = town.reach + EDGE * ball(eye, p)[3];
    let half = (reach * reach - off * off).max(0.).sqrt();
    if half == 0. || along + half <= 0. {
        return None;
    }
    // From the near rim of its base, the lowest of it that shows.
    let over = p.at[2] + climb * ((along - half).max(0.) - p.base) - town.at[2];
    (over < town.high).then_some(over)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::View;

    const TOWN: Tall = Tall {
        tile: 7,
        at: [500., 500., 0.],
        reach: 60.,
        high: 69.,
    };

    fn piece(x: f32, y: f32) -> Piece {
        Piece {
            at: [500. + x, 500. + y, 0.],
            base: 10.8,
            high: 43.,
        }
    }

    fn eye(lean: f32, turn: f32) -> [f32; 3] {
        let view = View::new([500., 500.], 1.25, lean, turn, [1440., 900.]);
        view.unwrap().eye_at()
    }

    fn opens(lean: f32, turn: f32, piece: Piece) -> bool {
        Windows::find(eye(lean, turn), &[TOWN], &[piece]).of(7) == [0, 1]
    }

    #[test]
    fn a_town_opens_for_what_is_behind_it_and_in_it_alone() {
        // North is behind.
        assert!(opens(50., 0., piece(0., -62.)));
        assert!(opens(50., 0., piece(0., 0.)));
        assert!(!opens(50., 0., piece(0., 110.)), "before it");
        assert!(!opens(50., 0., piece(130., 0.)), "beside it");
        assert!(!opens(50., 0., piece(0., -190.)), "far behind it");
        assert!(opens(20., 0., piece(0., -190.)), "but not from so low");
        assert!(opens(50., 180., piece(0., 62.)), "from the other side");
        assert!(!opens(90., 0., piece(0., -110.)), "from straight above");
    }

    /// Whatever the shader would open for is on the list: a town never hides a piece because the board left it out.
    #[test]
    fn no_piece_a_tower_could_hide_is_left_out() {
        for (lean, turn) in [20., 35., 50., 70., 90.]
            .map(|l| [0., 40., 200.].map(|t| (l, t)))
            .concat()
        {
            let eye = eye(lean, turn);
            for k in 0..900 {
                let p = piece((k % 30) as f32 * 14. - 203., (k / 30) as f32 * 14. - 203.);
                let [x, y, z, r] = ball(eye, &p);
                // Points on a full round tower as wide as the town, before the piece and near its line of sight.
                let hides = (0..40 * 12).any(|n| {
                    let (sin, cos) = ((n % 40) as f32 * std::f32::consts::TAU / 40.).sin_cos();
                    let q = glam::vec3(
                        TOWN.at[0] + TOWN.reach * cos,
                        TOWN.at[1] + TOWN.reach * sin,
                        4. + (n / 40) as f32 * 5.9,
                    );
                    let way = (q - glam::Vec3::from(eye)).normalize();
                    let to = glam::vec3(x, y, z) - glam::Vec3::from(eye);
                    let off = (to - way * to.dot(way)).length();
                    let before = (x - q.x) * way.x + (y - q.y) * way.y;
                    before > 0. && off < r
                });
                let found = Windows::find(eye, &[TOWN], &[p]).balls.len() == 1;
                assert!(found || !hides, "{lean} {turn} {p:?}");
            }
        }
    }

    #[test]
    fn a_crowd_never_overruns_the_list() {
        let towns: Vec<_> = (0..9).map(|tile| Tall { tile, ..TOWN }).collect();
        let pieces: Vec<_> = (0..40).map(|k| piece(k as f32 - 20., -62.)).collect();
        let all = Windows::find(eye(50., 0.), &towns, &pieces);
        assert_eq!(all.balls.len(), MOST);
        let mut next = 0;
        for tile in 0..9 {
            let [from, count] = all.of(tile).map(usize::from);
            assert!(count <= EACH && (count == 0 || from == next), "{tile}");
            next += count;
        }
        assert_eq!(next, MOST);
        assert_eq!(all.of(99), [0; 2]);
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        assert!(include_str!("light.wgsl").contains(&format!("windows: array<vec4f,{MOST}>")));
        assert!(include_str!("windows.wgsl").contains(&format!("smoothstep(1.,{EDGE},off)")));
        // Town windows own `Solid.packed.w` exclusively (never overwritten by units or bit-flagged).
        let packed_w_writes = include_str!("models.wgsl")
            .lines()
            .filter(|l| l.contains(".packed.w ="))
            .count();
        assert_eq!(packed_w_writes, 1, "only stood() should write packed.w");
        const { assert!(MOST <= 0x7fff && EACH <= 0x7fff) };
    }
}
