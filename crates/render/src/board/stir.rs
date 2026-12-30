//! Which parts of the screen can change while only the clock runs on. The camera is still and so is every unit's place, so the
//! last frame is right wherever nothing sways, swims, flows or burns, and where no shadow of such a thing falls. `Board::draw`
//! draws only the squares marked here again.
//!
//! A mark may be too wide, never too narrow: what is left out keeps the last frame's pixels.
use super::fish::from_middle;
use super::land::{Land, SEA};
use super::light::{self, SUN};
use super::models::Stand;
use super::pack::{Model, Pack};
use crate::geom;
use crate::view::View;
use glam::{Mat4, Vec3, Vec4, vec3};
use std::collections::BTreeMap;
use std::ops::Range;

/// Device pixels along a square's side. Contact shade is worked out at half size, so half of it is whole too.
pub const SQUARE: u32 = 16;
/// How far past its own outline a thing may still touch a pixel, and paint its neighbours by the blur of the stored paint.
const EDGE: f32 = 3.;
/// Map units along the side of the pieces that a hex with water or crops on it is marked in.
const PIECE: f32 = 8.;
/// How far round what moves the contact shade is worked out again, in map units, and the most it is in pixels (`contact` in
/// finish.wgsl). It reaches 11 units in all, but past this what one thing's sway changes is less than a screen can show.
const REACH: f32 = 4.;
const WIDEST: f32 = 150.;
/// The same for a shadow: its own soft edge (`light::SOFTEST`), and a little more.
const SOFT: f32 = light::SOFTEST + 0.8;
/// How high the parts are that a figure is marked in, at its own size.
const SLAB: f32 = 12.;
/// What goes no farther than this between any two poses stands still, in map units: a hundredth of a pixel or so.
const STILL: f32 = 0.004;
/// Room for a corner that hangs on two bones and so may lie between their boxes.
const BETWEEN: Vec3 = Vec3::splat(0.4);
/// The land's lowest place is looked up in blocks of so many units.
const BLOCK: usize = 32;

/// A box: the place it goes by, half its sides, the way it is turned (as `Stand::turn`), and its lowest and highest from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f32; 3],
    pub half: [f32; 2],
    pub turn: f32,
    pub low: f32,
    pub high: f32,
}

/// The lowest and the highest corner of a box round something that moves in a model.
pub type Part = [[f32; 3]; 2];

impl Body {
    /// Something round that stands on its foot.
    pub fn standing(at: [f32; 3], wide: f32, high: f32) -> Self {
        Self {
            at,
            half: [wide; 2],
            turn: 0.,
            low: 0.,
            high,
        }
    }

    pub fn ball(at: [f32; 3], radius: f32) -> Self {
        Self {
            low: -radius,
            ..Self::standing(at, radius, radius)
        }
    }

    /// Part of a model where it stands.
    pub fn part(stand: &Stand, [low, high]: Part) -> Self {
        let s = stand.scale;
        let middle = [0, 1].map(|k| (low[k] + high[k]) / 2. * s);
        let (sin, cos) = stand.turn.sin_cos();
        let [x, y, z] = stand.at;
        Self {
            at: [
                x + middle[0] * cos - middle[1] * sin,
                y + middle[0] * sin + middle[1] * cos,
                z,
            ],
            half: [0, 1].map(|k| (high[k] - low[k]) / 2. * s),
            turn: stand.turn,
            low: low[2] * s,
            high: high[2] * s,
        }
    }

    fn corners(&self, more: f32) -> impl Iterator<Item = Vec3> + Clone + use<> {
        let ([x, y, z], [a, b], low, high) = (self.at, self.half, self.low, self.high);
        let (sin, cos) = self.turn.sin_cos();
        (0..8).map(move |k| {
            let side = |bit: i32, far: f32| if k & bit == 0 { -far } else { far };
            let (a, b) = (side(1, a + more), side(2, b + more));
            vec3(
                x + a * cos - b * sin,
                y + a * sin + b * cos,
                z + if k & 4 == 0 { low } else { high },
            )
        })
    }
}

/// What may change by itself in a still view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// Its look alone: water, or a fire's light.
    Look(Body),
    /// It moves, but casts no shadow.
    Shape(Body),
    /// It moves, and its shadow with it.
    Moves(Body),
    /// It moves a little in its place, too little to shade anything else by, and its shadow with it.
    Sways(Body),
    /// The smoke and fire over a roof (`roof` in campfire.wgsl).
    Smoke([f32; 3]),
}

/// A solid thing as a frame had it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub stand: Stand,
    /// Its pack, and its model there ([`key`]).
    pub model: (usize, u32),
    /// How far it may reach in anything it does: over the ground, down and up.
    pub most: [f32; 3],
}

impl Stood {
    /// Mark it. `parts` are those of its model that move while it only stands or is worked, if it does no more than that.
    pub fn mark(&self, parts: Option<&Vec<Part>>, to: &mut Vec<Mark>) {
        if let Some(parts) = parts {
            let part = |&p: &Part| Mark::Moves(Body::part(&self.stand, p));
            return to.extend(parts.iter().map(part));
        }
        let ([wide, low, high], s) = (self.most, self.stand.scale);
        to.push(Mark::Moves(Body {
            low: low * s,
            ..Body::standing(self.stand.at, wide * s, high * s)
        }));
    }
}

/// What a model of a pack goes by here.
pub fn key(model: &Model) -> u32 {
    model.levels[0].indices.start
}

/// What a still view needs to know of the frames before.
#[derive(Default)]
pub struct Still {
    /// Whether anything but the clock has changed since the last frame.
    pub changed: bool,
    /// Whether every frame is drawn whole. Only a test asks for that.
    pub whole: bool,
    /// The last frame's view, size and clock.
    pub last: Option<(View, [u32; 2], f32)>,
    /// How many frames in a row nothing but the clock has changed. The first of them is still drawn whole, and kept.
    pub frames: u32,
    /// What moves all the time, for as long as the view is still.
    pub steady: Squares,
    /// The solid things of the last frame, and those that go along the roads.
    pub stands: Vec<Stood>,
    pub travellers: Vec<Stood>,
    /// The lowest place in each block of land, as far as it has been asked for.
    pub lowest: Vec<Option<f32>>,
    /// How much of the last frame was drawn, from 0 to 1.
    pub drawn: f32,
}

impl Still {
    /// Begin a frame. Whether it differs from the last only by the clock, as far as can be told so early.
    pub fn begin(&mut self, view: View, size: [u32; 2], seconds: f32) -> bool {
        let last = self.last.replace((view, size, seconds));
        let same = last.is_some_and(|l| (l.0, l.1) == (view, size) && l.2 > 0. && seconds > 0.);
        !std::mem::take(&mut self.changed) && same && !self.whole
    }
}

/// The marked squares: in the first bit where the picture may change, in the second where what stands there may, which moves
/// the contact shade round it.
#[derive(Clone, Default, PartialEq)]
pub struct Squares {
    across: usize,
    marks: Vec<u8>,
}

const PICTURE: u8 = 1;
const SHAPE: u8 = 2;

impl Squares {
    fn new(size: [u32; 2]) -> Self {
        let [w, h] = size.map(|v| v.div_ceil(SQUARE) as usize);
        Self {
            across: w,
            marks: vec![0; w * h],
        }
    }

    fn down(&self) -> usize {
        self.marks.len() / self.across.max(1)
    }

    pub fn add(&mut self, other: &Self) {
        for (a, b) in self.marks.iter_mut().zip(&other.marks) {
            *a |= b;
        }
    }

    /// Mark all within so many squares of one whose shape may change.
    fn spread(&mut self, far: usize) {
        let (w, h) = (self.across, self.down());
        // First along each row, then down each column.
        let mut rows = vec![false; w * h];
        for y in 0..h {
            for x in (0..w).filter(|x| self.marks[y * w + x] & SHAPE != 0) {
                rows[y * w + x.saturating_sub(far)..=y * w + (x + far).min(w - 1)].fill(true);
            }
        }
        for y in 0..h {
            for from in y.saturating_sub(far)..=(y + far).min(h - 1) {
                for x in 0..w {
                    self.marks[y * w + x] |= PICTURE * u8::from(rows[from * w + x]);
                }
            }
        }
    }

    /// The marked squares as rectangles in clip space, over a target `size` pixels large whose squares are `side` pixels wide.
    pub fn parts(&self, size: [u32; 2], side: u32) -> Vec<[f32; 4]> {
        let [w, h] = size.map(|v| v as f32);
        let mut out = vec![];
        for (y, row) in self.marks.chunks(self.across.max(1)).enumerate() {
            let mut x = 0;
            while x < row.len() {
                let run = row[x..].iter().take_while(|&&m| m & PICTURE != 0).count();
                if run > 0 {
                    let left = 2. * (x as u32 * side) as f32 / w - 1.;
                    let right = 2. * ((x + run) as u32 * side) as f32 / w - 1.;
                    let top = 1. - 2. * (y as u32 * side) as f32 / h;
                    let foot = 1. - 2. * ((y as u32 + 1) * side) as f32 / h;
                    out.push([left, top, right, foot]);
                }
                x += run + 1;
            }
        }
        out
    }

    /// The share of the squares where the picture may change.
    pub fn share(&self) -> f32 {
        let marked = self.marks.iter().filter(|&&m| m & PICTURE != 0).count();
        marked as f32 / self.marks.len().max(1) as f32
    }
}

/// Marks what moves in one still view.
pub struct Stir<'a> {
    land: &'a Land,
    view: Mat4,
    half: [f32; 2],
    /// The lowest place in each block of land, once it has been asked for.
    lowest: Vec<Option<f32>>,
    /// How near the eye the nearest thing on the screen comes that moves.
    nearest: f32,
    squares: Squares,
}

impl<'a> Stir<'a> {
    /// `lowest` is what [`Self::done`] gave back for the same land, or empty.
    pub fn new(land: &'a Land, view: &View, size: [u32; 2], mut lowest: Vec<Option<f32>>) -> Self {
        let blocks = land.grid.map(|n| n.div_ceil(BLOCK));
        lowest.resize(blocks[0] * blocks[1], None);
        Self {
            land,
            view: view.matrix(),
            half: size.map(|v| v as f32 / 2.),
            lowest,
            nearest: f32::MAX,
            squares: Squares::new(size),
        }
    }

    /// Mark the rectangle on the screen that holds all these places.
    fn mark(&mut self, places: impl Iterator<Item = Vec3>, what: u8) {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        let mut near = f32::MAX;
        for p in places {
            let q = self.view * p.extend(1.);
            // Behind the eye, or all but: anywhere on the screen.
            if q.w < 1e-3 {
                (low, high, near) = ([f32::MIN; 2], [f32::MAX; 2], 0.);
                break;
            }
            near = near.min(q.w);
            let at = [
                (q.x / q.w + 1.) * self.half[0],
                (1. - q.y / q.w) * self.half[1],
            ];
            for k in 0..2 {
                low[k] = low[k].min(at[k]);
                high[k] = high[k].max(at[k]);
            }
        }
        let many = [self.squares.across, self.squares.down()];
        let range = |k: usize| -> Range<usize> {
            let square = |v: f32| (v / SQUARE as f32).floor();
            let from = square(low[k] - EDGE).max(0.) as usize;
            let to = (square(high[k] + EDGE) + 1.).clamp(0., many[k] as f32) as usize;
            from..to
        };
        let (across, down) = (range(0), range(1));
        if across.is_empty() || down.is_empty() {
            return;
        }
        if what & SHAPE != 0 {
            self.nearest = self.nearest.min(near);
        }
        for y in down {
            for m in &mut self.squares.marks[y * many[0]..][across.clone()] {
                *m |= what;
            }
        }
    }

    pub fn put(&mut self, mark: &Mark) {
        match *mark {
            Mark::Look(body) => self.look(body),
            Mark::Shape(body) => self.body(body),
            Mark::Moves(body) => {
                self.body(body);
                self.shadow(body);
            }
            Mark::Sways(body) => {
                self.look(body);
                self.shadow(body);
            }
            Mark::Smoke(at) => self.facing(at, [-15., 27.], [-2., 39.]),
        }
    }

    /// The squares marked, with those that contact shade changes in. A thing a map unit wide and one away from the eye shows
    /// `scale` device pixels.
    pub fn done(mut self, scale: f32) -> (Squares, Vec<Option<f32>>) {
        if self.nearest < f32::MAX {
            // It darkens only what lies within its reach, which may be so much nearer to the eye.
            let pixels = scale / (self.nearest - REACH).max(1.);
            let wide = (REACH * pixels).min(WIDEST);
            // 8: its blur, and the filter that lays it on.
            self.squares
                .spread(((wide + 8.) / SQUARE as f32).ceil() as usize);
        }
        (self.squares, self.lowest)
    }

    /// Something whose look changes. Its shape doesn't.
    fn look(&mut self, body: Body) {
        self.mark(body.corners(0.), PICTURE);
    }

    /// Something that moves.
    fn body(&mut self, body: Body) {
        self.mark(body.corners(0.), PICTURE | SHAPE);
    }

    /// Something flat that faces the eye: its place, then how far it goes right and up on the screen, in map units.
    fn facing(&mut self, at: [f32; 3], right: [f32; 2], up: [f32; 2]) {
        let axis = |k| self.view.row(k).truncate().normalize();
        let (x, y) = (axis(0), axis(1));
        let at = Vec3::from(at);
        let corners = (0..4).map(move |k| at + x * right[k & 1] + y * up[k >> 1]);
        self.mark(corners, PICTURE);
    }

    /// The shadow of something that moves, wherever it may fall.
    fn shadow(&mut self, body: Body) {
        // From its top along the light down to the lowest ground on the way.
        let top = body.at[2] + body.high;
        let long = |floor: f32| ((top - floor) / SUN.z).max(0.);
        let most = long(crate::view::DEEPEST);
        let way = -SUN;
        let far = |along: f32| {
            let reach = body.half[0].hypot(body.half[1]) + SOFT;
            let ends = [0, 1].map(|k| [body.at[k], body.at[k] + way[k] * along]);
            ends.map(|[a, b]| [a.min(b) - reach, a.max(b) + reach])
        };
        let [[x0, x1], [y0, y1]] = far(most);
        let floor = self.lowest([x0, y0, x1, y1]);
        // A place counts as near a shadow across the light, which on level ground is farther along it.
        let more = 0.53 * SOFT / SUN.z;
        let (from, to) = (-more, long(floor) + more);
        // In short pieces, for what runs aslant would mark a wide rectangle.
        let pieces = ((to - from) / 9.).ceil().max(1.);
        let corners = body.corners(SOFT);
        for k in 0..pieces as usize {
            let ends = [k, k + 1].map(|k| way * (from + (to - from) * k as f32 / pieces));
            let both = ends.into_iter().flat_map(|by| {
                let corners = corners.clone();
                corners.map(move |c| c + by)
            });
            self.mark(both, PICTURE);
        }
    }

    /// The lowest ground in a part of the map.
    fn lowest(&mut self, [x0, y0, x1, y1]: super::land::Rect) -> f32 {
        let blocks = self.land.grid.map(|n| n.div_ceil(BLOCK));
        let block = |v: f32, k: usize| {
            let at = ((v + super::land::MARGIN) / BLOCK as f32).max(0.) as usize;
            at.min(blocks[k].saturating_sub(1))
        };
        let mut floor = f32::MAX;
        for j in block(y0, 1)..=block(y1, 1) {
            for i in block(x0, 0)..=block(x1, 0) {
                let Some(held) = self.lowest.get_mut(j * blocks[0] + i) else {
                    return SEA;
                };
                floor = floor.min(*held.get_or_insert_with(|| {
                    let part = |k: usize| k * BLOCK..=(k + 1) * BLOCK;
                    part(j)
                        .flat_map(|j| part(i).map(move |i| (i, j)))
                        .map(|(i, j)| self.land.sample(i, j))
                        .fold(f32::MAX, f32::min)
                }));
            }
        }
        floor
    }

    /// The ground of a hex, all of it or only by its water.
    pub fn ground(&mut self, tile: u32, all: bool) {
        let width = self.land.width();
        let [x, y] = geom::center(tile as i32 % width, tile as i32 / width);
        let half = PIECE / 2.;
        let many = (geom::HEX_SIZE / PIECE).ceil() as i32;
        for j in -many..many {
            for i in -many..many {
                let [a, b] = [i, j].map(|k| (k as f32 + 0.5) * PIECE);
                // Out of its hex altogether.
                if from_middle([a, b]) > geom::HEX_W / 2. + half * 1.42 {
                    continue;
                }
                let part = [x + a - half, y + b - half, x + a + half, y + b + half];
                if !all && !self.land.wet(part) {
                    continue;
                }
                let corners = [[0, 1], [2, 1], [0, 3], [2, 3]].map(|[i, j]| [part[i], part[j]]);
                let heights = corners.map(|[x, y]| self.land.at(x, y));
                let middle = self.land.at(x + a, y + b);
                let low = heights.iter().copied().fold(middle, f32::min) - 1.5;
                let high = heights.iter().copied().fold(middle, f32::max) + 1.5;
                let places = corners
                    .into_iter()
                    .flat_map(move |[x, y]| [vec3(x, y, low), vec3(x, y, high)]);
                self.mark(places, PICTURE);
            }
        }
    }
}

/// The boxes that hold what moves in a model while it stands in some of its pack's poses, at its own size. None where the poses
/// don't tell.
pub fn parts(pack: &Pack, model: &Model, rows: Range<usize>) -> Option<Vec<Part>> {
    let bend = pack.bend.as_ref()?;
    let many = bend.bones as usize;
    let slab = |z: f32| (z / SLAB).floor() as i32;
    let grown = |to: &mut (Vec3, Vec3), p: Vec3| *to = (to.0.min(p), to.1.max(p));
    let none = (Vec3::MAX, Vec3::MIN);
    // Whatever hangs on a bone goes where the bone does. In slabs, or a box round a slanting spear would hold much else.
    let mut held: BTreeMap<(usize, i32), (Vec3, Vec3)> = BTreeMap::new();
    for i in model.levels.iter().flat_map(|l| l.corners.clone()) {
        let corner = pack.corners.get(i as usize)?;
        let at = Vec3::from(corner.position);
        let mut hang = |bone: u8| {
            let to = held.entry((bone.into(), slab(at.z))).or_insert(none);
            grown(to, at);
        };
        match bend.holds.get(i as usize) {
            Some(hold) => (0..4)
                .filter(|&k| hold.shares[k] > 0)
                .for_each(|k| hang(hold.bones[k])),
            // `Pack::round`: it names its own part, and 0 stands still.
            None => Some(corner.extra[3] & 127)
                .filter(|&k| k > 0)
                .into_iter()
                .for_each(hang),
        }
    }
    let mut out: BTreeMap<i32, (Vec3, Vec3)> = BTreeMap::new();
    for ((bone, _), (low, high)) in held {
        let (mut all, mut first, mut far) = (none, [Vec3::ZERO; 8], 0_f32);
        for row in rows.clone() {
            let m = bend.poses.get((row * many + bone) * 12..)?.get(..12)?;
            for (k, first) in first.iter_mut().enumerate() {
                let pick = |bit: usize, i: usize| if k & bit == 0 { low[i] } else { high[i] };
                let p = vec3(pick(1, 0), pick(2, 1), pick(4, 2)).extend(1.);
                let p = Vec3::from([0, 4, 8].map(|i| Vec4::from_slice(&m[i..]).dot(p)));
                if row == rows.start {
                    *first = p;
                }
                far = far.max(first.distance(p));
                grown(&mut all, p);
            }
        }
        if far > STILL {
            let to = out.entry(slab((all.0.z + all.1.z) / 2.)).or_insert(none);
            grown(to, all.0 - BETWEEN);
            grown(to, all.1 + BETWEEN);
        }
    }
    Some(
        out.into_values()
            .map(|(a, b)| [a.into(), b.into()])
            .collect(),
    )
}

/// The stencil of all that is drawn into the picture: only where [`super::finish::Finish`] has let it.
pub fn stencil() -> wgpu::StencilState {
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        ..Default::default()
    };
    wgpu::StencilState {
        front: face,
        back: face,
        read_mask: 1,
        write_mask: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View::new([0.; 2], 1., 50., 0., [320., 160.]).unwrap()
    }

    fn marked(squares: &Squares) -> Vec<usize> {
        let marks = squares.marks.iter().enumerate();
        marks
            .filter(|(_, m)| **m & PICTURE != 0)
            .map(|(k, _)| k)
            .collect()
    }

    #[test]
    fn a_change_of_shape_spreads_and_a_change_of_look_does_not() {
        let mut squares = Squares::new([160, 80]);
        assert_eq!((squares.across, squares.down()), (10, 5));
        squares.marks[2 * 10 + 5] = PICTURE | SHAPE;
        squares.marks[9] = PICTURE;
        squares.spread(1);
        let round = [14, 15, 16, 24, 25, 26, 34, 35, 36];
        assert_eq!(marked(&squares), [&[9][..], &round].concat());
        // At a corner it stops at the edge.
        let mut squares = Squares::new([160, 80]);
        squares.marks[0] = PICTURE | SHAPE;
        squares.spread(2);
        assert_eq!(marked(&squares), [0, 1, 2, 10, 11, 12, 20, 21, 22]);
        assert!((squares.share() - 9. / 50.).abs() < 1e-6);
    }

    /// Side by side they are one rectangle. The last may go past the edge, where nothing is drawn.
    #[test]
    fn the_marked_squares_become_rectangles() {
        let mut squares = Squares::new([40, 32]);
        assert_eq!(squares.across, 3);
        for k in [1, 2, 3] {
            squares.marks[k] = PICTURE;
        }
        let parts = squares.parts([40, 32], SQUARE);
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        assert_eq!(parts.len(), 2);
        assert!(near(parts[0], [-0.2, 1., 1.4, 0.]), "{parts:?}");
        assert!(near(parts[1], [-1., 0., -0.2, -1.]), "{parts:?}");
        // The shades are half as large, and so are their squares.
        assert_eq!(squares.parts([20, 16], SQUARE / 2), parts);
    }

    #[test]
    fn only_what_is_on_the_screen_is_marked() {
        let land = Land::default();
        let look = |mark: Mark| {
            let mut stir = Stir::new(&land, &view(), [320, 160], vec![]);
            stir.put(&mark);
            marked(&stir.done(1.).0).len()
        };
        let small = |x| Body::standing([x, 0., 0.], 4., 30.);
        assert_eq!(look(Mark::Look(small(5000.))), 0);
        let [seen, stands, moves] = [Mark::Look, Mark::Shape, Mark::Moves]
            .map(|mark: fn(Body) -> Mark| look(mark(small(0.))));
        assert!((1..=12).contains(&seen), "{seen}");
        assert!(seen < stands && stands < moves, "{seen} {stands} {moves}");
    }

    #[test]
    fn a_frame_is_like_the_last_only_if_nothing_but_a_running_clock_changed() {
        let mut still = Still::default();
        let size = [320, 160];
        assert!(!still.begin(view(), size, 1.), "the first");
        assert!(still.begin(view(), size, 1.1));
        still.changed = true;
        assert!(!still.begin(view(), size, 1.2));
        assert!(still.begin(view(), size, 1.3));
        assert!(!still.begin(view(), [640, 320], 1.4), "another size");
        let turned = View::new([0.; 2], 1., 50., 9., [320., 160.]).unwrap();
        assert!(!still.begin(turned, [640, 320], 1.5), "another view");
        assert!(!still.begin(turned, [640, 320], 0.), "the clock stops");
        assert!(!still.begin(turned, [640, 320], 1.6), "and runs again");
        assert!(still.begin(turned, [640, 320], 1.7));
    }

    /// Of a soldier who only breathes his base keeps still, and all that moves lies within what is marked.
    #[test]
    fn a_figure_is_marked_where_it_moves() {
        let pack = Pack::read(&crate::board::pack::files("unit-foot")).unwrap();
        let model = pack.models.values().next().unwrap();
        let bend = pack.bend.as_ref().unwrap();
        let rows = bend.poses.len() / (bend.bones as usize * 12);
        let rows = rows - 12..rows;
        let parts = parts(&pack, model, rows.clone()).unwrap();
        assert!((1..8).contains(&parts.len()), "{parts:?}");
        let place = |i: usize, row: usize| {
            let (hold, at) = (bend.holds[i], Vec3::from(pack.corners[i].position));
            let on = |k: usize| {
                let from = (row * bend.bones as usize + usize::from(hold.bones[k])) * 12;
                let m = &bend.poses[from..from + 12];
                let to = [0, 4, 8].map(|i| Vec4::from_slice(&m[i..]).dot(at.extend(1.)));
                Vec3::from(to) * f32::from(hold.shares[k]) / 255.
            };
            (0..4).filter(|&k| hold.shares[k] > 0).map(on).sum::<Vec3>()
        };
        let mut still = 0;
        for i in model.levels[0].corners.clone().map(|i| i as usize) {
            let first = place(i, rows.start);
            for row in rows.clone() {
                let p = place(i, row);
                if p.distance(first) < 0.02 {
                    still += usize::from(row > rows.start);
                    continue;
                }
                let within = |[low, high]: &Part| {
                    p.cmpge(Vec3::from(*low)).all() && p.cmple(Vec3::from(*high)).all()
                };
                assert!(parts.iter().any(within), "{p} in {parts:?}");
            }
        }
        assert!(still > 0);
    }
}
