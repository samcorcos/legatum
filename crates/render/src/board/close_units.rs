//! Units seen from close by. A piece may have a second pack, `unit-<name>-close`, with a much finer mesh and its own paint. It has
//! no poses: it bends by those of `unit-<name>`, so both copies move as one. The finer pack is asked for as the view comes near
//! such a unit, the lighter copy shows until it is here, and it is let go once no such unit has been near for a while. Shadows
//! always come from the lighter copy.
use super::{Board, View, scale};
use std::collections::{BTreeMap, BTreeSet};
use wgpu::Device;

/// The pieces that have a finer pack.
pub const PIECES: [&str; 0] = [];

/// The map's zoom below which no unit shows its finer copy, however sharp the screen or low the view.
const ZOOM: f32 = 1.5;
/// Device pixels to a map unit from which the finer pack is asked for, a good way before it shows.
const ASK: f32 = 3.2;
/// The same from which a unit shows it, and below which it goes back to the lighter copy. Between the two it keeps what it has,
/// so that nothing changes back and forth.
const SHOW: [f32; 2] = [4.2, 3.8];
/// The same for the finest of its levels.
const FINEST: [f32; 2] = [6.5, 6.];
/// Seconds that a finer pack stays after the last of its units was near.
const LINGER: f32 = 30.;
/// The most graphics memory for all finer packs together, and for one of them.
const MOST: u64 = 128 << 20;
pub const ONE: u64 = 32 << 20;

/// The piece's own pack, for one of the finer ones.
pub fn light(name: &str) -> Option<&str> {
    name.strip_suffix("-close")
        .filter(|own| own.starts_with("unit-"))
}

struct Held {
    bytes: u64,
    /// Seconds since one of its units was near.
    away: f32,
}

pub struct CloseUnits {
    /// The packs, by the name of the lighter one, that have a finer one.
    offered: BTreeSet<String>,
    /// The units that show their finer copy, by id, and whether the finest level of it.
    shown: BTreeMap<u32, bool>,
    /// The finer packs to fetch now.
    wanted: Vec<String>,
    held: BTreeMap<String, Held>,
    clock: f32,
}

impl Default for CloseUnits {
    fn default() -> Self {
        Self {
            offered: PIECES.iter().map(|p| format!("unit-{p}")).collect(),
            shown: BTreeMap::new(),
            wanted: vec![],
            held: BTreeMap::new(),
            clock: 0.,
        }
    }
}

impl CloseUnits {
    pub fn wanted(&self) -> &[String] {
        &self.wanted
    }

    /// The level of its finer pack that a unit shows.
    pub fn level(&self, unit: u32) -> Option<usize> {
        self.shown.get(&unit).map(|&finest| usize::from(!finest))
    }

    /// Note a pack that has come. Returns those that must go for it: whichever have been away longest.
    fn hold(&mut self, name: &str, bytes: u64) -> Vec<String> {
        self.held.insert(name.into(), Held { bytes, away: 0. });
        let mut gone = vec![];
        while self.held.values().map(|h| h.bytes).sum::<u64>() > MOST {
            let others = self.held.iter().filter(|(n, _)| *n != name);
            let Some(oldest) = others.max_by(|a, b| a.1.away.total_cmp(&b.1.away)) else {
                break;
            };
            let oldest = oldest.0.clone();
            self.held.remove(&oldest);
            gone.push(oldest);
        }
        gone
    }

    /// `near` has each finer pack with a unit near, and how large that shows. Returns the packs to let go of.
    fn step(&mut self, near: &BTreeMap<String, f32>, seconds: f32, on: bool) -> Vec<String> {
        // A clock that stands still counts by frames.
        let passed = (seconds - self.clock).clamp(1. / 60., 1.);
        self.clock = seconds;
        for (name, held) in &mut self.held {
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
    /// Say whether a piece has a finer pack, for a test of one that is not in the game.
    pub fn offer_close(&mut self, piece: &str, has: bool) {
        let name = format!("unit-{piece}");
        if has {
            self.close_units.offered.insert(name);
        } else {
            self.close_units.offered.remove(&name);
        }
    }

    /// Find the units that are near in this frame.
    pub(super) fn close_units(
        &mut self,
        d: &Device,
        view: &View,
        density: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
    ) {
        let size = scale(view, density);
        let (mut near, mut shown) = (BTreeMap::new(), BTreeMap::new());
        let zoomed = self.close_ups && view.zoom >= ZOOM;
        // One in the air keeps its lighter copy, whose loose parts are told apart (`flight::aloft`).
        let poses = self.poses.iter();
        for p in poses.filter(|p| zoomed && p.fade < 1. && p.air.is_none()) {
            let (name, _) = self.piece(p);
            let [x, y] = p.at;
            let middle = [x, y, self.land.at(x, y) + 20.];
            if !self.close_units.offered.contains(&name)
                || self.models.find(&name).is_none()
                || !sees(middle, 60.)
            {
                continue;
            }
            let large = size(middle);
            if large > ASK {
                let most = near.entry(format!("{name}-close")).or_insert(large);
                *most = most.max(large);
            }
            let id = self.units[p.unit].id;
            let before = self.close_units.shown.get(&id);
            if large > SHOW[usize::from(before.is_some())] {
                shown.insert(id, large > FINEST[usize::from(before == Some(&true))]);
            }
        }
        self.close_units.shown = shown;
        for name in self.close_units.step(&near, self.drawn, self.close_ups) {
            self.models.let_go(d, &name);
        }
    }

    /// A finer pack has come, and takes so many bytes of graphics memory.
    pub(super) fn hold_close(&mut self, d: &Device, name: &str, bytes: u64) {
        for name in self.close_units.hold(name, bytes) {
            self.models.let_go(d, &name);
        }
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
        own.hold("foot", 9);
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
        own.hold("foot", 9);
        assert_eq!(own.step(&near(&[]), 34., false), ["foot"]);
        own.hold("foot", 9);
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
            assert!(own.hold(name, ONE).is_empty());
        }
        own.step(&near(&all), 2., true);
        assert!(own.wanted().is_empty(), "nothing takes turns");
        // The view moves on to the others: the first ones make room as those come.
        own.step(&near(&all[..3]), 3., true);
        assert_eq!(own.wanted(), ["b", "a"]);
        let gone = own.hold("b", ONE);
        assert!(gone.len() == 1 && gone[0] != "c", "{gone:?}");
    }
}
