//! Which pages of the painted ground a view needs. Ground is painted once, in square pages of five finenesses, and kept
//! until something on it changes or its place is needed. This module only decides. `ground` paints.
use super::land::{MARGIN, Rect};
use crate::view::View;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// Texels along a page's side, with a rim all round that holds its neighbours' paint, so that filtering never sees an edge.
pub const PAGE: u32 = 256;
pub const RIM: u32 = 8;
pub const INNER: u32 = PAGE - 2 * RIM;
/// Texels to a map unit at the finest. Each next level has half as many.
pub const FINEST: f32 = 10.;
pub const LEVELS: usize = 5;
/// Units of the page grid beyond the land's own left and top.
pub const LEAD: f32 = MARGIN + 16.;
/// A page's place is one of these across, down and deep.
pub const GRID: [u32; 3] = [8, 8, 10];
const PLACES: usize = (GRID[0] * GRID[1] * GRID[2]) as usize;
/// Pages painted in one go, which is also how many the sheet they are painted on holds.
pub const EACH: usize = 32;

/// Pages painted in one picture while the map is shown, at this many screen pixels to a CSS pixel. A page takes an integrated
/// chip about 3 ms, so a full sheet holds a picture up for a tenth of a second. A sharper screen needs more pages for the same
/// ground, and with fewer it would stay soft for longer. Ground with no paint at all does not wait.
pub fn shown(density: f32) -> usize {
    ((14. * density) as usize).clamp(14, EACH)
}

/// Finer pages painted in one picture while the view zooms. Coarser pages already cover the ground during a zoom,
/// so painting a full batch every frame holds the graphics chip back for little gain while outer ground is still moving past.
pub fn zooming(density: f32) -> usize {
    ((2. * density) as usize).clamp(2, 6)
}

/// How far ahead of a moving view its ground is painted: what it covers in this many pictures, at most so many CSS pixels at the
/// aim, in so many steps.
const PICTURES: f32 = 24.;
const LEAD_PIXELS: f32 = 480.;
const STEPS: usize = 8;

/// Fineness, column and row.
pub type Key = (usize, i32, i32);

/// Map units along a page's side.
pub fn side(level: usize) -> f32 {
    INNER as f32 / FINEST * (1 << level) as f32
}

/// A page's left and top on the map.
pub fn corner(k: Key) -> [f32; 2] {
    [k.1, k.2].map(|v| v as f32 * side(k.0) - LEAD)
}

/// A hill's or a mountain's middle, and how much larger than flat ground its paint shows.
pub type Slope = ([f32; 2], f32);

#[derive(Default)]
pub struct Pages {
    /// Where each painted page lies, and when it was last wanted.
    have: HashMap<Key, (u32, u64)>,
    /// Places given up again.
    free: Vec<u32>,
    /// Pages whose paint is out of date. No frame shows them.
    stale: BTreeSet<Key>,
    want: Vec<Key>,
    asked: Option<(View, f32)>,
    /// Whether a page lies wholly on land the seat does not know.
    bare: BTreeMap<Key, bool>,
    now: u64,
    /// The last frame painted something in sight, so the next may have more.
    busy: bool,
    /// The shader has yet to be told where the pages lie.
    moved: bool,
    ahead: Ahead,
}

/// What a moving view will show next. Painted only once it is in sight, new ground comes in batches that hold a picture up for
/// as long as four others take.
#[derive(Default)]
struct Ahead {
    /// Map units the aim moved in the last picture, smoothed, across and down.
    pace: [f32; 2],
    /// How far the aim has come, and at how far each set of pages will be in sight.
    gone: f32,
    sets: VecDeque<(f32, Vec<Key>)>,
}

impl Ahead {
    /// The view has moved. Gives back the views to look at ahead, and when each will be reached.
    fn follow(&mut self, old: &View, new: &View) -> Vec<(f32, View)> {
        let step = [0, 1].map(|i| new.aim[i] - old.aim[i]);
        let (long, pace) = (step[0].hypot(step[1]), self.pace[0].hypot(self.pace[1]));
        let lead = LEAD_PIXELS / new.zoom;
        let same = View {
            aim: new.aim,
            ..*old
        } == *new;
        // A view that turns, zooms or jumps shows what nobody can tell beforehand.
        if !same || long == 0. || long > lead {
            *self = Self::default();
            return vec![];
        }
        // Less than 45 degrees off still counts as straight on.
        let along = (step[0] * self.pace[0] + step[1] * self.pace[1]) / (long * pace);
        if pace == 0. || along < std::f32::consts::FRAC_1_SQRT_2 {
            *self = Self {
                pace: step,
                ..Self::default()
            };
        }
        self.pace = [0, 1].map(|i| self.pace[i] + (step[i] - self.pace[i]) / 4.);
        self.gone += long;
        while self.sets.front().is_some_and(|s| s.0 <= self.gone) {
            self.sets.pop_front();
        }
        // A slow view has the time to paint its ground later, and may turn back before it gets there.
        let reach = lead.min(PICTURES * self.pace[0].hypot(self.pace[1]));
        let each = reach / STEPS as f32;
        let mut last = self.sets.back().map_or(self.gone, |s| s.0);
        let mut views = vec![];
        while last + each <= self.gone + reach && views.len() < 3 {
            last += each;
            let far = (last - self.gone) / long;
            let aim = [0, 1].map(|i| new.aim[i] + step[i] * far);
            views.push((last, View { aim, ..*new }));
        }
        views
    }
}

impl Pages {
    /// Start over on another map.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// This part of the map looks different now.
    pub fn change(&mut self, [x0, y0, x1, y1]: Rect) {
        self.asked = None;
        self.ahead = Ahead::default();
        let touches = |k: &Key| {
            let ([x, y], side) = (corner(*k), side(k.0));
            let rim = RIM as f32 * side / INNER as f32;
            x - rim < x1 && x + side + rim > x0 && y - rim < y1 && y + side + rim > y0
        };
        self.stale.extend(self.have.keys().filter(|k| touches(k)));
        self.bare.retain(|k, _| !touches(k));
    }

    /// The pages to paint for this view, and the place of each: coarse ones first, so there is always some paint. Paint that
    /// is out of date and not among them goes, or it would show land as it was. `density` is device pixels to a CSS pixel,
    /// `bounds` the land's own rectangle, `slopes` the steep hexes a view has in sight. While the view moves steadily, pages it
    /// will come to are among them.
    pub fn next(
        &mut self,
        view: &View,
        density: f32,
        bounds: Rect,
        slopes: impl Fn(&View) -> Vec<Slope>,
        bare: impl Fn(Rect) -> bool,
        most: usize,
    ) -> Vec<(Key, u32)> {
        let moving = self.asked != Some((*view, density));
        if moving {
            let known = &mut self.bare;
            let mut seen_from = |view: &View| {
                let mut want = wanted(view, density, bounds, slopes(view).into_iter());
                want.retain(|&k| {
                    !*known.entry(k).or_insert_with(|| {
                        let ([x, y], side) = (corner(k), side(k.0));
                        bare([x, y, x + side, y + side])
                    })
                });
                want
            };
            self.want = seen_from(view);
            match self.asked {
                // What is in sight may take every place there is.
                Some((old, sharp)) if sharp == density && self.want.len() < PLACES => {
                    for (at, next) in self.ahead.follow(&old, view) {
                        let mut set = seen_from(&next);
                        // Coarse ones first here too.
                        set.reverse();
                        self.ahead.sets.push_back((at, set));
                    }
                }
                _ => self.ahead = Ahead::default(),
            }
            if self.want.len() > PLACES {
                // Only as many as there is room for, or a fine page keeps a coarse one out and its ground stays bare. The
                // finest farthest from the middle go: a coarser page shows there instead.
                let away = |k: &Key| {
                    let ([x, y], half) = (corner(*k), side(k.0) / 2.);
                    (x + half - view.aim[0]).hypot(y + half - view.aim[1])
                };
                self.want
                    .sort_unstable_by(|a, b| b.0.cmp(&a.0).then(away(a).total_cmp(&away(b))));
                self.want.truncate(PLACES);
                self.want.sort_unstable();
            }
            self.asked = Some((*view, density));
        }
        self.now += 1;
        let now = self.now;
        let mut list: Vec<Key> = Vec::new();
        let mut finer: Vec<Key> = Vec::new();
        let mut more = false;
        for &k in self.want.iter().rev() {
            let held = self.have.get_mut(&k).map(|page| page.1 = now).is_some();
            if held && !self.stale.contains(&k) {
                continue;
            }
            // The coarsest come first and are never held back, so no ground is bare. Nor is a page that is out of date, or ground
            // that stood there sharp would go soft for longer when it changes.
            let full = k.0 + 1 == LEVELS || held;
            if full {
                if list.len() < EACH {
                    list.push(k);
                } else {
                    more = true;
                }
            } else {
                finer.push(k);
            }
        }
        if !finer.is_empty() {
            let room = most.saturating_sub(list.len());
            if room < finer.len() {
                if room > 0 {
                    // Paint the ground nearest the middle of the view first so a zoom sharpens what stays in sight.
                    let away = |k: &Key| {
                        let ([x, y], half) = (corner(*k), side(k.0) / 2.);
                        let [dx, dy] = [x + half - view.aim[0], y + half - view.aim[1]];
                        dx * dx + dy * dy
                    };
                    finer.sort_unstable_by(|a, b| {
                        b.0.cmp(&a.0)
                            .then(away(a).total_cmp(&away(b)))
                            .then(a.cmp(b))
                    });
                }
                more = true;
            }
            list.extend(finer.into_iter().take(room));
        }
        self.busy = !list.is_empty() || more;
        if moving {
            // As far ahead as there is room for beside what is in sight, and so many a picture that each is ready in time.
            let (pace, mut due, mut soon) = (self.ahead.pace, vec![], 0);
            let pace = pace[0].hypot(pace[1]).max(1e-3);
            let mut all: BTreeSet<Key> = self.want.iter().copied().collect();
            let sets = self.ahead.sets.iter();
            for (at, k) in sets.flat_map(|(at, set)| set.iter().map(move |k| (at, k))) {
                if all.len() == PLACES {
                    break;
                }
                if !all.insert(*k) {
                    continue;
                }
                let held = self.have.get_mut(k).map(|page| page.1 = now).is_some();
                if !held || self.stale.contains(k) {
                    due.push(*k);
                    let pictures = ((at - self.ahead.gone) / pace).floor().max(1.);
                    soon = soon.max((due.len() as f32 / pictures).ceil() as usize);
                }
            }
            due.truncate(soon.min(most).saturating_sub(list.len()));
            list.extend(due);
        }
        for k in std::mem::take(&mut self.stale) {
            if !list.contains(&k)
                && let Some((place, _)) = self.have.remove(&k)
            {
                self.free.push(place);
                self.moved = true;
            }
        }
        let mut idle = Vec::new();
        if self.have.len() + list.len() > PLACES {
            idle.extend(
                self.have
                    .iter()
                    .filter(|(_, p)| p.1 < now)
                    .map(|(k, p)| (p.1, *k)),
            );
            idle.sort_unstable_by(|a, b| b.cmp(a));
        }
        let mut out = Vec::new();
        for k in list {
            let place = if let Some(page) = self.have.get(&k) {
                page.0
            } else if let Some(place) = self.free.pop() {
                place
            } else if self.have.len() < PLACES {
                self.have.len() as u32
            } else {
                let (_, old) = idle
                    .pop()
                    .expect("no more is wanted than there is room for");
                self.have.remove(&old).map_or(0, |p| p.0)
            };
            self.have.insert(k, (place, now));
            out.push((k, place));
        }
        self.moved |= !out.is_empty();
        out
    }

    /// Whether the last frame was seen from here too, and nothing it showed has changed.
    pub fn still(&self, view: &View, density: f32) -> bool {
        self.asked == Some((*view, density))
    }

    /// Whether the view changed zoom since the last frame at the same pixel density.
    pub fn zooming_view(&self, view: &View, density: f32) -> bool {
        self.asked
            .is_some_and(|(old, sharp)| sharp == density && (old.zoom - view.zoom).abs() > 1e-4)
    }

    /// Whether another frame may have pages in sight to paint, seen from where the last one was. It ends though more is in
    /// sight than there is room for.
    pub fn waiting(&self) -> bool {
        self.busy
    }

    /// Whether [`Self::places`] has changed since this was last asked.
    pub fn moved(&mut self) -> bool {
        std::mem::take(&mut self.moved)
    }

    /// Every painted page and its place.
    pub fn places(&self) -> impl Iterator<Item = (Key, u32)> + '_ {
        self.have.iter().map(|(k, p)| (*k, p.0))
    }
}

/// Every page a view shows, finest first, with all the coarser ones over it.
fn wanted(
    view: &View,
    density: f32,
    bounds: Rect,
    slopes: impl Iterator<Item = Slope>,
) -> Vec<Key> {
    let eye = view.camera();
    let depth = view.depth() * density;
    // The fineness that gives a pixel its own texel, along the longer way unless the ground is seen very flat. It is a
    // little finer than the shader asks for, so rounding never finds a page missing.
    let level = |[x, y]: [f32; 2], z: f32, more: f32| {
        let away = (eye[0] - x).hypot(eye[1] - y).hypot(eye[2] - z);
        let minor = away / depth;
        let foot = minor.max(minor * away / (eye[2] - z).max(1.) / 8.);
        ((FINEST * foot).log2() - more)
            .floor()
            .clamp(0., LEVELS as f32 - 1.) as usize
    };
    let cell = |v: f32, l: usize| ((v + LEAD) / side(l)).floor() as i32;
    let mut want = Vec::new();
    let mut last = [None; 2];
    for y in 0..=96 {
        for x in 0..=64 {
            let screen = [view.size[0] * x as f32 / 64., view.size[1] * y as f32 / 96.];
            for (z, last) in [0., 12.].into_iter().zip(&mut last) {
                let Some(p) = view.level(screen, z) else {
                    continue;
                };
                if p[0] < bounds[0] || p[0] > bounds[2] || p[1] < bounds[1] || p[1] > bounds[3] {
                    continue;
                }
                let l = level(p, z, 0.12);
                let key = Some((l, cell(p[0], l), cell(p[1], l)));
                if key != *last {
                    *last = key;
                    want.extend(key);
                }
            }
        }
    }
    for (at, more) in slopes {
        for l in level(at, 10., more)..=level(at, 10., 0.05) {
            for y in cell(at[1] - 36., l)..=cell(at[1] + 36., l) {
                for x in cell(at[0] - 36., l)..=cell(at[0] + 36., l) {
                    want.push((l, x, y));
                }
            }
        }
    }
    want.sort_unstable();
    want.dedup();
    for l in 1..LEVELS {
        for n in 0..want.len() {
            let k = want[n];
            if k.0 == l - 1 {
                want.push((l, k.1 >> 1, k.2 >> 1));
            }
        }
        want.sort_unstable();
        want.dedup();
    }
    want
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rect = [-40., -40., 3050., 1720.];

    fn view(x: f32, zoom: f32, lean: f32) -> View {
        View::new([x, 700.], zoom, lean, 0., [1440., 900.]).unwrap()
    }

    fn settle(pages: &mut Pages, v: &View) -> usize {
        for frame in 0..200 {
            let list = pages.next(v, 2., BOUNDS, |_| vec![], |_| false, EACH);
            if list.is_empty() {
                return frame;
            }
        }
        panic!("never done");
    }

    #[test]
    fn a_still_view_is_painted_once() {
        let mut pages = Pages::default();
        let v = view(900., 1.25, 50.);
        assert!(settle(&mut pages, &v) > 1);
        assert!(
            pages
                .next(&v, 2., BOUNDS, |_| vec![], |_| false, EACH)
                .is_empty()
        );
    }

    #[test]
    fn every_page_has_its_own_place_and_the_coarser_ones_over_it() {
        let mut pages = Pages::default();
        for n in 0..12 {
            settle(&mut pages, &view(300. + 200. * n as f32, 1.25, 20.));
        }
        let places: BTreeSet<u32> = pages.places().map(|p| p.1).collect();
        assert_eq!(places.len(), pages.have.len());
        assert!(places.iter().all(|&p| p < PLACES as u32) && places.len() == PLACES);
        for &(l, x, y) in &pages.want {
            assert!(l + 1 == LEVELS || pages.have.contains_key(&(l + 1, x >> 1, y >> 1)));
        }
    }

    #[test]
    fn more_than_there_is_room_for_still_leaves_no_ground_bare() {
        // Hills everywhere ask for more fine pages than there are places.
        let hills = || (0..900).map(|n| ([(n % 40 * 60) as f32 + 300., (n / 40 * 60) as f32], 3.));
        let mut pages = Pages::default();
        for lean in [90., 70., 50., 35.] {
            let v = view(1500., 0.62, lean);
            assert!(wanted(&v, 2., BOUNDS, hills()).len() > PLACES);
            let mut next = || pages.next(&v, 2., BOUNDS, |_| hills().collect(), |_| false, EACH);
            assert!((0..200).any(|_| next().is_empty()), "never done");
            assert!(next().is_empty());
            let held = |&(l, x, y): &Key| {
                (l..LEVELS).any(|to| pages.have.contains_key(&(to, x >> (to - l), y >> (to - l))))
            };
            assert!(
                wanted(&v, 2., BOUNDS, hills()).iter().all(held),
                "at {lean}"
            );
        }
    }

    #[test]
    fn a_change_repaints_only_what_it_touches() {
        let mut pages = Pages::default();
        let v = view(900., 1.25, 50.);
        settle(&mut pages, &v);
        let before: BTreeMap<_, _> = pages.places().collect();
        pages.change([900., 700., 960., 760.]);
        let list = pages.next(&v, 2., BOUNDS, |_| vec![], |_| false, EACH);
        assert!((4..40).contains(&list.len()), "{}", list.len());
        assert!(list.iter().all(|(k, place)| before[k] == *place));
        assert!(
            pages
                .next(&v, 2., BOUNDS, |_| vec![], |_| false, EACH)
                .is_empty()
        );
        assert!(!pages.waiting());
    }

    #[test]
    fn no_frame_shows_paint_that_is_out_of_date() {
        let mut pages = Pages::default();
        for lean in [90., 50., 25.] {
            let v = view(900., 1.25, lean);
            settle(&mut pages, &v);
            pages.change(BOUNDS);
            let mut fresh = BTreeSet::new();
            loop {
                let list = pages.next(&v, 2., BOUNDS, |_| vec![], |_| false, EACH);
                fresh.extend(list.iter().map(|p| p.0));
                assert!(pages.places().all(|(k, _)| fresh.contains(&k)));
                // Until its own paint comes, all the ground in sight has a coarser one.
                let held = |&(l, x, y): &Key| {
                    (l..LEVELS).any(|to| fresh.contains(&(to, x >> (to - l), y >> (to - l))))
                };
                assert!(pages.want.iter().all(held), "at {lean}");
                if list.is_empty() {
                    break;
                }
            }
        }
    }

    #[test]
    fn paint_that_is_out_of_date_and_out_of_sight_is_gone() {
        let mut pages = Pages::default();
        settle(&mut pages, &view(900., 2.5, 50.));
        let far = view(900., 0.62, 50.);
        settle(&mut pages, &far);
        let before = pages.have.len();
        pages.change([800., 600., 1000., 800.]);
        settle(&mut pages, &far);
        assert!(pages.moved() && !pages.moved() && pages.stale.is_empty());
        let near = |k: &Key| corner(*k)[0] < 1000. && corner(*k)[0] + side(k.0) > 800.;
        let old = pages.have.keys().filter(|k| k.0 == 0 && near(k));
        assert!(old.count() < before - pages.have.len());
        // The places it leaves are used again.
        settle(&mut pages, &view(900., 2.5, 50.));
        let places: BTreeSet<u32> = pages.places().map(|p| p.1).collect();
        assert_eq!(places.len(), pages.have.len());
        assert_eq!(
            places.len() + pages.free.len(),
            1 + *places.last().unwrap() as usize
        );
    }

    /// The pages in sight that each picture of a steady pan over land with some hills paints, and all it paints.
    fn pan(step: f32, pictures: usize) -> Vec<(usize, usize)> {
        let hills = |v: &View| {
            let sees = v.sees();
            let all = (0..1200).filter(|n| n * 7 % 15 == 0);
            let all = all.map(|n| ([(n % 50 * 62) as f32, (n / 50 * 54) as f32], 0.8));
            all.filter(|h: &Slope| sees([h.0[0], h.0[1], 10.], 45.))
                .collect::<Vec<_>>()
        };
        let mut pages = Pages::default();
        let at = |n: usize| view(700. + step * n as f32, 1.25, 50.);
        let mut one = |n: usize| pages.next(&at(n), 1., BOUNDS, hills, |_| false, shown(1.));
        while !one(0).is_empty() {}
        let painted = (1..=pictures).map(|n| {
            let list = one(n);
            let now = wanted(&at(n), 1., BOUNDS, hills(&at(n)).into_iter());
            let seen = list.iter().filter(|p| now.binary_search(&p.0).is_ok());
            (seen.count(), list.len())
        });
        painted.collect()
    }

    #[test]
    fn a_steady_pan_paints_its_ground_before_it_is_in_sight_and_a_little_at_a_time() {
        for step in [6., 14., 24.] {
            let painted = pan(step, 80);
            // Nothing tells the first pictures where the view is going.
            let (early, rest) = painted.split_at(8);
            let late: usize = rest.iter().map(|p| p.0).sum();
            let most = rest.iter().map(|p| p.1).max().unwrap();
            let all: usize = rest.iter().map(|p| p.1).sum();
            assert!(
                late * 5 <= all,
                "{step}: {late} of {all} late, {early:?} {rest:?}"
            );
            assert!(most <= shown(1.), "{step}: {most} at once");
        }
    }

    #[test]
    fn a_jump_leaves_no_ground_bare_and_paints_the_rest_a_little_at_a_time() {
        let mut pages = Pages::default();
        while !pages
            .next(
                &view(400., 1.25, 50.),
                1.,
                BOUNDS,
                |_| vec![],
                |_| false,
                shown(1.),
            )
            .is_empty()
        {}
        let v = view(2400., 1.25, 50.);
        let hills = |_: &View| {
            (0..60)
                .map(|n| {
                    (
                        [2000. + (n % 10 * 62) as f32, 500. + (n / 10 * 54) as f32],
                        2.2,
                    )
                })
                .collect()
        };
        let mut painted = vec![];
        loop {
            let list = pages.next(&v, 1., BOUNDS, hills, |_| false, shown(1.));
            if list.is_empty() {
                break;
            }
            painted.push(list.len());
            for &(l, x, y) in &pages.want {
                let over = (l..LEVELS)
                    .any(|up| pages.have.contains_key(&(up, x >> (up - l), y >> (up - l))));
                assert!(over, "bare ground at {:?}", (l, x, y));
            }
        }
        assert!(
            painted.len() > 3 && painted[1..].iter().all(|&n| n <= shown(1.)),
            "{painted:?}"
        );
    }

    #[test]
    fn a_view_that_sways_paints_little_beyond_what_it_shows() {
        let at = |n: usize| {
            let (sin, cos) = (n as f32 / 40.).sin_cos();
            View {
                aim: [1200. + 48. * sin, 700. + 24. * cos],
                ..view(0., 1.25, 50.)
            }
        };
        let mut pages = Pages::default();
        let mut one = |n: usize| pages.next(&at(n), 1., BOUNDS, |_| vec![], |_| false, EACH);
        while !one(0).is_empty() {}
        let painted: BTreeSet<Key> = (1..500).flat_map(&mut one).map(|p| p.0).collect();
        let shown = |n| wanted(&at(n), 1., BOUNDS, std::iter::empty());
        let first: BTreeSet<Key> = shown(0).into_iter().collect();
        let needed: BTreeSet<Key> = (1..500)
            .flat_map(shown)
            .filter(|k| !first.contains(k))
            .collect();
        let beyond = painted.difference(&needed).count();
        assert!(
            beyond * 2 <= needed.len(),
            "{beyond} beyond the {} needed",
            needed.len()
        );
    }

    #[test]
    fn a_view_that_stops_paints_no_more() {
        let mut pages = Pages::default();
        let at = |n: usize| view(700. + 14. * n as f32, 1.25, 50.);
        let mut one = |n: usize| {
            let list = pages.next(&at(n), 1., BOUNDS, |_| vec![], |_| false, EACH);
            (list.len(), pages.waiting())
        };
        while one(0).1 {}
        let ahead = (1..20).filter(|&n| matches!(one(n), (1.., false))).count();
        assert!(
            ahead > 0,
            "pages ahead are painted without asking for another picture"
        );
        while one(19).1 {}
        assert_eq!(one(19), (0, false));
    }

    #[test]
    fn unknown_land_is_never_painted() {
        let mut pages = Pages::default();
        assert!(
            pages
                .next(&view(900., 1., 50.), 2., BOUNDS, |_| vec![], |_| true, EACH)
                .is_empty()
        );
    }

    #[test]
    fn zooming_paints_near_the_aim_first_and_leaves_no_ground_bare() {
        let mut pages = Pages::default();
        let start = view(900., 1.25, 50.);
        while !pages
            .next(&start, 1., BOUNDS, |_| vec![], |_| false, EACH)
            .is_empty()
        {}
        assert!(!pages.zooming_view(&start, 1.));
        let closer = view(900., 3.0, 50.);
        assert!(pages.zooming_view(&closer, 1.));
        let batch = pages.next(&closer, 1., BOUNDS, |_| vec![], |_| false, zooming(1.));
        assert_eq!(batch.len(), zooming(1.));
        assert!(pages.waiting());
        let dist = |k: Key| {
            let ([x, y], half) = (corner(k), side(k.0) / 2.);
            (x + half - closer.aim[0]).hypot(y + half - closer.aim[1])
        };
        let picked: BTreeSet<Key> = batch.iter().map(|p| p.0).collect();
        let max_level = picked.iter().map(|k| k.0).max().unwrap();
        let farthest_picked = picked
            .iter()
            .filter(|k| k.0 == max_level)
            .map(|&k| dist(k))
            .fold(0f32, f32::max);
        let nearest_unpicked = pages
            .want
            .iter()
            .copied()
            .filter(|k| k.0 == max_level && !pages.have.contains_key(k))
            .map(dist)
            .fold(f32::MAX, f32::min);
        assert!(
            farthest_picked <= nearest_unpicked + 1e-3,
            "picked {farthest_picked} > unpicked {nearest_unpicked}"
        );
    }

    #[test]
    fn zero_budget_defers_finer_pages_without_dropping_waiting() {
        let mut pages = Pages::default();
        let start = view(900., 1.25, 50.);
        while !pages
            .next(&start, 1., BOUNDS, |_| vec![], |_| false, EACH)
            .is_empty()
        {}
        let closer = view(900., 3.5, 50.);
        let list = pages.next(&closer, 1., BOUNDS, |_| vec![], |_| false, 0);
        assert!(list.is_empty());
        assert!(
            pages.waiting(),
            "deferred finer pages must still ask for a redraw"
        );
        let next = pages.next(&closer, 1., BOUNDS, |_| vec![], |_| false, zooming(1.));
        assert_eq!(next.len(), zooming(1.));
    }
}
