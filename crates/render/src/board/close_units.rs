//! Units seen from close by. A piece may have a second pack, `unit-<name>-close`, with a much finer mesh and its own paint. It has
//! no poses: it bends by those of `unit-<name>`, so both copies move as one. The finer pack is asked for as the view comes near
//! such a unit, the lighter copy shows until it is here, and it is let go once no such unit has been near for a while. Shadows
//! always come from the lighter copy.
//!
//! No copy is ever swapped for another that looks different. The finer mesh starts as the lighter one and its detail grows out of that as
//! the view comes nearer, and goes back in as it leaves (`growing` in models.wgsl, tools/art/tabletop/grow.py). How far goes by how large
//! the unit shows and nothing else, but for a pack that comes late: its detail starts from nothing and catches up.
//!
//! What fetches, holds and lets go of finer packs, and gets their shaders ready, is one for units and for towns. How a town shows its own
//! is in `close.rs`.
use super::models::{self, GROWN, nobody};
use super::pack::{Pack, Pictures};
use super::{Board, View, close, scale};
use std::collections::{BTreeMap, BTreeSet};
use wgpu::{Buffer, Device, Queue};

/// The pieces that have a finer pack.
pub const PIECES: [&str; 2] = ["foot", "settler"];

/// The map's zoom below which no unit shows its finer copy, however sharp the screen or low the view.
const ZOOM: f32 = 1.5;
/// Device pixels to a map unit from which the finer pack is asked for, a good way before it shows.
const ASK: f32 = 3.;
/// The same between which each of its two levels grows, the coarser one first, out of the lighter copy.
const GROWS: [f32; 3] = [4.2, 6.4, 9.6];
/// Seconds that a pack which comes late takes to grow one level, and the most of that in one frame.
const CATCHES_UP: f32 = 0.5;
const FRAME: f32 = 1. / 15.;
/// Seconds that a finer pack stays after the last unit or town that has it was near.
const LINGER: f32 = 30.;
/// The most graphics memory for all finer packs together, and for one of them.
const MOST: u64 = 128 << 20;
const ONE: u64 = 32 << 20;

/// The piece's own pack, for one of the finer ones.
pub fn light(name: &str) -> Option<&str> {
    name.strip_suffix("-close")
        .filter(|own| own.starts_with("unit-"))
}

struct Held {
    bytes: u64,
    /// Seconds since a unit or town that has it was near.
    away: f32,
    /// How much of it a unit may show, in levels: from nothing as it comes to 2.
    most: f32,
}

/// How many levels of its finer copy a unit that shows so large has grown.
fn grown(large: f32) -> f32 {
    let step = |k: usize| (large / GROWS[k]).ln() / (GROWS[k + 1] / GROWS[k]).ln();
    step(0).clamp(0., 1.) + step(1).clamp(0., 1.)
}

/// A level of the finer copy, 0 the finest, and for that how far it has grown out of the one before, then how much has grown at all
/// (`Stand::grow`).
fn level(grown: f32) -> Option<(usize, [i16; 2])> {
    let share = |v: f32| (v.clamp(0., 1.) * f32::from(GROWN)) as i16;
    let all = share(grown);
    match grown {
        ..=0. => None,
        ..=1. => Some((1, [all, all])),
        _ => Some((0, [share(grown - 1.), all])),
    }
}

pub struct CloseUnits {
    /// The packs, by the name of the lighter one, that have a finer one.
    offered: BTreeSet<String>,
    /// The units near enough to show their finer copy, by id: its pack, and how many levels of it have grown. One who goes aboard shows
    /// beside his boat, and each has its own.
    shown: BTreeMap<u32, Vec<(String, f32)>>,
    /// The finer packs to fetch now.
    wanted: Vec<String>,
    held: BTreeMap<String, Held>,
    clock: f32,
    /// Whether the shaders of the finer copies may be made, one a frame. The first picture comes first, whole.
    begun: bool,
    /// The ways to stand (`Loaded::way`) for which that is done.
    warmed: BTreeSet<usize>,
    /// While their shaders are used for the first time: the pack by whose lighter copy, and one row of nothing.
    pub warms: Option<(String, Buffer)>,
}

impl Default for CloseUnits {
    fn default() -> Self {
        Self {
            offered: PIECES.iter().map(|p| format!("unit-{p}")).collect(),
            shown: BTreeMap::new(),
            wanted: vec![],
            held: BTreeMap::new(),
            clock: 0.,
            begun: false,
            warmed: BTreeSet::new(),
            warms: None,
        }
    }
}

impl CloseUnits {
    pub fn wanted(&self) -> &[String] {
        &self.wanted
    }

    /// The level of its finer pack that a unit shows as this piece, by the name of its lighter one, and how far that has grown.
    pub fn level(&self, unit: u32, name: &str) -> Option<(usize, [i16; 2])> {
        let mut own = self.shown.get(&unit)?.iter();
        let (pack, grown) = own.find(|(pack, _)| light(pack) == Some(name))?;
        level(grown.min(self.held.get(pack)?.most))
    }

    /// Whether a pack that came late still catches up with what the view would show of it.
    pub fn rising(&self) -> bool {
        let behind =
            |(pack, grown): &(String, f32)| self.held.get(pack).is_some_and(|h| h.most < *grown);
        self.shown.values().flatten().any(behind)
    }

    /// Forget who was near, as the seat or the moment changes. Nothing is asked for before the next picture finds who is.
    pub fn look_away(&mut self) {
        self.shown.clear();
        self.wanted.clear();
    }

    /// Set room aside for a pack that has come, before it takes any. Returns those that must go for it: whichever have been away longest.
    fn hold(&mut self, name: &str, bytes: u64) -> Result<Vec<String>, String> {
        if bytes > ONE {
            return Err(format!("{bytes} bytes are too many"));
        }
        let used = |h: &Held| h.bytes;
        let mut over = (self.held.values().map(used).sum::<u64>() + bytes).saturating_sub(MOST);
        let mut away: Vec<_> = (self.held.iter()).filter(|(_, h)| h.away > 0.).collect();
        away.sort_by(|a, b| b.1.away.total_cmp(&a.1.away));
        let mut gone = vec![];
        for (oldest, h) in away {
            if over == 0 {
                break;
            }
            over = over.saturating_sub(h.bytes);
            gone.push(oldest.clone());
        }
        // One that shows stays.
        if over > 0 {
            return Err("no room beside those that show".into());
        }
        self.held.retain(|n, _| !gone.contains(n));
        self.wanted.retain(|n| n != name);
        let (away, most) = (0., 0.);
        self.held.insert(name.into(), Held { bytes, away, most });
        Ok(gone)
    }

    /// `near` has each finer pack with a unit near, and how large that shows. Returns the packs to let go of.
    fn step(&mut self, near: &BTreeMap<String, f32>, seconds: f32, on: bool) -> Vec<String> {
        // A clock that stands still counts by frames.
        let passed = (seconds - self.clock).clamp(1. / 60., 1.);
        self.clock = seconds;
        for (name, held) in &mut self.held {
            held.most = (held.most + passed.min(FRAME) / CATCHES_UP).min(2.);
            held.away = if near.contains_key(name) {
                0.
            } else {
                held.away + passed
            };
        }
        let old = |h: &Held| !on || h.away > LINGER;
        let gone: Vec<_> = (self.held.iter())
            .filter(|(_, h)| old(h))
            .map(|(name, _)| name.clone())
            .collect();
        self.held.retain(|_, h| !old(h));
        // What is near and here stays, so more is asked for only while there is room beside it.
        let used = self.held.values().filter(|h| h.away == 0.);
        let room = MOST.saturating_sub(used.map(|h| h.bytes).sum()) / ONE;
        let mut wanted: Vec<_> = (near.iter())
            .filter(|(name, _)| !self.held.contains_key(*name))
            .collect();
        wanted.sort_by(|a, b| b.1.total_cmp(a.1));
        let wanted = wanted.into_iter().take(room as usize);
        self.wanted = wanted.map(|(name, _)| name.clone()).collect();
        gone
    }
}

impl Board {
    /// The finer packs that the view asks for now. They come after everything a first picture needs.
    pub fn packs_close(&self) -> Vec<String> {
        if !self.shows_close() {
            return vec![];
        }
        self.close_units.wanted().to_vec()
    }

    /// Whether any unit or town may show its finer copy. On Low none does, and no finer pack is fetched.
    pub(super) fn shows_close(&self) -> bool {
        self.close_ups && self.high_quality()
    }

    /// Say whether a piece has a finer pack, for a test of one that is not in the game.
    pub fn offer_close(&mut self, piece: &str, has: bool) {
        let name = format!("unit-{piece}");
        if has {
            self.close_units.offered.insert(name);
        } else {
            self.close_units.offered.remove(&name);
        }
    }

    /// Find the units and towns that are near in this frame, and let go of the finer packs of those that have long been away.
    pub(super) fn close_units(
        &mut self,
        d: &Device,
        view: &View,
        density: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
    ) {
        let size = scale(view, density);
        let mut near = self.towns_close(density);
        let mut shown: BTreeMap<u32, Vec<_>> = BTreeMap::new();
        let on = self.shows_close();
        let zoomed = on && view.zoom >= ZOOM && !self.close_units.offered.is_empty();
        // One in the air keeps its lighter copy, whose loose parts are told apart (`flight::aloft`).
        let poses = self.poses.iter();
        for p in poses.filter(|p| zoomed && p.fade < 1. && p.air.is_none()) {
            let (name, piece) = self.piece(p);
            let [x, y] = p.at;
            let middle = [x, y, self.land.at(x, y) + 20.];
            if !self.close_units.offered.contains(&name)
                || self.models.find(&name).is_none()
                || !sees(middle, 60.)
            {
                continue;
            }
            let figure_scale = if self.wet(p.home) {
                1.
            } else {
                super::squad_formation(piece, self.units[p.unit].kind, self.unit_squads)
                    .figure_scale
            };
            let large = size(middle) * figure_scale;
            if large > ASK {
                let most = near.entry(format!("{name}-close")).or_insert(large);
                *most = most.max(large);
            }
            let grown = grown(large);
            if grown > 0. {
                let own = shown.entry(self.units[p.unit].id).or_default();
                own.push((format!("{name}-close"), grown));
            }
        }
        self.close_units.shown = shown;
        for name in self.close_units.step(&near, self.drawn, on) {
            self.let_go(d, &name);
        }
        // Nothing of a unit's pack shows before its shaders are ready, and they come next, whatever else is still to come.
        let (own, models) = (&mut self.close_units, &self.models);
        for (name, held) in &mut own.held {
            let way = light(name).and_then(|own| models.find(own));
            if way.is_some_and(|(_, unit)| !own.warmed.contains(&unit.way())) {
                (held.most, own.begun) = (0., true);
            }
        }
    }

    fn let_go(&mut self, d: &Device, name: &str) {
        self.leave_towns(d, name);
        self.models.let_go(d, name);
    }

    /// Get the shaders of the finer copies ready, one a frame, once the map is all there: they may not hold up its first picture, nor the
    /// first zoom. The last of these frames also uses them, in a picture nobody sees (`warm.rs`).
    pub(super) fn warm_close(&mut self, d: &Device, q: &Queue) {
        if !self.close_units.begun || !self.shows_close() {
            return;
        }
        let Some((way, name)) = self.unwarmed() else {
            return;
        };
        let name = name.to_string();
        self.rising = true;
        if self.models.ready_to_grow(d, way) {
            self.close_units.warmed.insert(way);
            self.close_units.warms = Some((name, nobody(d)));
            // The final passes of High and Low were both used as the map opened, and what grows is drawn alike in both.
            self.run_unseen(d, q, Default::default(), Default::default(), false);
            self.close_units.warms = None;
        }
    }

    /// A pack that is here and has a finer copy, whose shaders no frame has used yet, and its way to stand.
    fn unwarmed(&self) -> Option<(usize, &str)> {
        let units = self.close_units.offered.iter().map(|n| &**n);
        let mut own = units.chain(close::TOWNS.map(|(own, _)| own));
        own.find_map(|name| {
            let way = self.models.find(name)?.1.way();
            (!self.close_units.warmed.contains(&way)).then_some((way, name))
        })
    }

    /// Whether towns may show their finer copies without a wait for the shaders. If not, those come next, whatever else is still to come.
    pub(super) fn towns_warmed(&mut self) -> bool {
        self.close_units.begun |= self.shows_close();
        self.close_units.warmed.contains(&0)
    }

    /// A picture is done. While nothing here has a finer copy there is nothing to get ready, and the map stays at rest.
    pub(super) fn pictured(&mut self) {
        let waits = !self.close_units.begun && self.unwarmed().is_some();
        if waits
            && self.ground.groups.is_some()
            && self.shows_close()
            && !self.painting()
            && self.packs_wanted().is_empty()
        {
            self.close_units.begun = true;
            self.rising = true;
        }
    }

    /// Whether the shaders of the finer copies are ready, for a test.
    pub fn warmed_close(&self) -> bool {
        self.close_units.begun && self.unwarmed().is_none()
    }

    /// A finer pack has come. One that is no longer asked for, since the view or the seat has changed or it is already here, is dropped.
    pub(super) fn install_close(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        pack: Pack,
        pictures: Pictures,
    ) -> Result<(), String> {
        // The player may have gone to Low since.
        if !self.shows_close() || !self.close_units.wanted.iter().any(|n| n == name) {
            return Ok(());
        }
        let town = close::is(name);
        let bytes = if town {
            let lots = pack.grows_from.as_ref().and_then(|own| self.lots.get(own));
            close::check(&pack, lots).map_err(|e| format!("{name}: {e}"))?;
            models::weight(&pack)
        } else {
            self.models.fits_close(name, &pack)?
        };
        let gone = (self.close_units.hold(name, bytes)).map_err(|e| format!("{name}: {e}"))?;
        for name in gone {
            self.let_go(d, &name);
        }
        let done = if town {
            self.models.install(d, q, name, pack, pictures)
        } else {
            self.models.install_close(d, q, name, pack, pictures)
        };
        self.took_in = true;
        if done.is_err() {
            self.close_units.held.remove(name);
            self.close_units.wanted.push(name.into());
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(names: &[(&str, f32)]) -> BTreeMap<String, f32> {
        names.iter().map(|&(n, v)| (n.into(), v)).collect()
    }

    #[test]
    fn the_list_names_the_finer_packs_there_are() {
        let packs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/tabletop");
        let mut there: Vec<String> = std::fs::read_dir(packs)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| light(n).is_some())
            .collect();
        there.sort();
        assert_eq!(there, PIECES.map(|p: &str| format!("unit-{p}-close")));
    }

    #[test]
    fn a_pack_goes_after_a_while_away_and_is_asked_for_again() {
        let mut own = CloseUnits::default();
        let foot = near(&[("foot", 5.)]);
        assert!(own.step(&foot, 1., true).is_empty());
        assert_eq!(own.wanted(), ["foot"]);
        own.hold("foot", 9).unwrap();
        assert!(own.wanted().is_empty(), "at once, not in the next picture");
        own.step(&foot, 2., true);
        assert!(own.wanted().is_empty());
        let mut gone = vec![];
        for second in 3..=32 {
            gone.extend(own.step(&near(&[]), second as f32, true));
        }
        assert!(gone.is_empty());
        assert_eq!(own.step(&near(&[]), 33., true), ["foot"]);
        own.step(&foot, 34., true);
        assert_eq!(own.wanted(), ["foot"]);
        // Off, all go at once. A clock that stands still counts frames.
        own.hold("foot", 9).unwrap();
        assert_eq!(own.step(&near(&[]), 34., false), ["foot"]);
        own.hold("foot", 9).unwrap();
        let frames = (1..).find(|_| !own.step(&near(&[]), 0., true).is_empty());
        assert!((1700..1900).contains(&frames.unwrap()));
    }

    #[test]
    fn the_packs_never_take_more_than_their_share_of_memory() {
        let mut own = CloseUnits::default();
        let names = ["a", "b", "c", "d", "e", "f"];
        let all: Vec<_> = names.iter().zip(5..).map(|(&n, v)| (n, v as f32)).collect();
        own.step(&near(&all), 1., true);
        // The largest on the screen come first, and no more than there is room for.
        assert_eq!(own.wanted(), ["f", "e", "d", "c"]);
        for name in ["f", "e", "d", "c"] {
            assert!(own.hold(name, ONE).unwrap().is_empty());
        }
        own.step(&near(&all), 2., true);
        assert!(own.wanted().is_empty(), "nothing takes turns");
        // One more that comes all the same finds no room, and nothing goes for it.
        assert!(own.hold("a", ONE).is_err());
        assert_eq!(own.held.keys().collect::<Vec<_>>(), ["c", "d", "e", "f"]);
        assert!(own.hold("a", ONE + 1).is_err());
        // The view moves on to the others: the first ones make room as those come.
        own.step(&near(&all[..3]), 3., true);
        assert_eq!(own.wanted(), ["b", "a"]);
        let gone = own.hold("b", ONE).unwrap();
        assert!(gone.len() == 1 && gone[0] != "c", "{gone:?}");
        assert!(own.held.values().map(|h| h.bytes).sum::<u64>() <= MOST);
        // Another seat, which may not see them, asks for nothing before its own picture.
        own.look_away();
        assert!(own.wanted().is_empty() && own.shown.is_empty());
    }

    #[test]
    fn something_always_grows_and_never_by_leaps() {
        assert_eq!(level(grown(4.2)), None);
        let count = |large: f32| {
            level(grown(large)).map_or(0, |(k, [share, _])| {
                (1 - k as i32) * i32::from(GROWN) + i32::from(share)
            })
        };
        // A slow zoom from 4.2 to 9.6 device pixels to a unit, a hundredth more at each step.
        let zoom: Vec<_> = (0..84).map(|n| count(4.2 * 1.01f32.powi(n))).collect();
        assert!(
            zoom.windows(2)
                .all(|w| w[1] > w[0] && w[1] - w[0] < i32::from(GROWN) / 30)
        );
        assert_eq!(count(9.7), 2 * i32::from(GROWN));
    }

    #[test]
    fn a_pack_that_comes_late_starts_from_nothing() {
        let mut own = CloseUnits::default();
        let foot = near(&[("unit-foot-close", 9.6)]);
        own.shown
            .insert(1, vec![("unit-foot-close".into(), grown(9.6))]);
        own.step(&foot, 1., true);
        assert_eq!((own.level(1, "unit-foot"), own.rising()), (None, false));
        own.hold("unit-foot-close", 9).unwrap();
        assert_eq!((own.level(1, "unit-foot"), own.rising()), (None, true));
        let mut before = 0.;
        let mut frames = 0;
        while own.rising() {
            frames += 1;
            own.step(&foot, 1. + frames as f32 / 60., true);
            let most = own.held["unit-foot-close"].most;
            assert!(most > before && most - before < 0.05);
            before = most;
        }
        assert!((55..=62).contains(&frames), "{frames}");
        assert_eq!(own.level(1, "unit-foot"), Some((0, [GROWN; 2])));
    }

    #[test]
    fn one_who_goes_aboard_and_his_boat_each_go_by_their_own_pack() {
        let mut own = CloseUnits::default();
        let both = near(&[("unit-foot-close", 9.6), ("unit-boat-close", 9.6)]);
        let packs = ["unit-foot-close", "unit-boat-close"];
        let shown = packs.map(|p| (p.into(), grown(9.6)));
        own.shown.insert(1, shown.to_vec());
        own.step(&both, 1., true);
        let whole = Some((0, [GROWN; 2]));
        let now = |own: &CloseUnits| ["unit-foot", "unit-boat"].map(|p| own.level(1, p));
        let grow = |own: &mut CloseUnits| {
            (0..70).for_each(|_| drop(own.step(&both, 0., true)));
            assert!(!own.rising());
        };
        own.hold("unit-foot-close", 9).unwrap();
        grow(&mut own);
        assert_eq!(now(&own), [whole, None]);
        own.hold("unit-boat-close", 9).unwrap();
        assert_eq!(now(&own), [whole, None]);
        assert!(own.rising());
        grow(&mut own);
        assert_eq!(now(&own), [whole; 2]);
        assert_eq!(own.level(1, "unit-archer"), None);
    }
}
