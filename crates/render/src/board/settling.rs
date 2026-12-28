//! What has just been built settles into place: it rises out of the ground, and comes to rest within a second.
//!
//! Only a change on a hex that was in sight on the last frame, and still is, counts as new. So nothing settles when a
//! game opens, when land comes back into sight, or when the view moves. A pack that comes late shows its model at rest.
use super::landmarks::Landmark;
use super::packets::{City, Sight};
use std::collections::{BTreeMap, BTreeSet};

/// How long one thing takes, in seconds.
const RISE: f32 = 0.7;
/// Things that come in one frame set off this far apart, and none later than the last number.
const APART: [f32; 2] = [0.09, 0.27];
/// How far below its place something starts that takes the place of something else: a share of its height, and at most
/// so many map units. More would show the old one gone.
const LOW: [f32; 2] = [0.35, 2.];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Work,
    Town,
    Wonder,
}

/// How something came to its hex.
#[derive(Clone, Debug, PartialEq)]
pub enum Came {
    /// Nothing stood there, so it comes from wholly under the ground.
    Nothing,
    /// It stands in the place of something else.
    Other,
    /// A town that keeps these of its lots. Only what is new in it moves.
    Lots(BTreeSet<usize>),
}

#[derive(Default)]
pub struct Settling {
    /// The hexes that the last frame showed in sight.
    seen: Vec<bool>,
    /// What waits for its first frame, in the order it came.
    due: Vec<((Kind, u32), Came)>,
    /// What is on its way up, and since when.
    under_way: BTreeMap<(Kind, u32), (Came, f32)>,
}

impl Settling {
    /// What comes before the next frame was there before the player looked.
    pub fn look_away(&mut self) {
        *self = Self::default();
    }

    /// Something new stands on a hex.
    pub fn add(&mut self, sight: &Option<Sight>, kind: Kind, tile: u32, from: Came) {
        let live = (sight.as_ref().and_then(|s| s.tile(tile))).is_some_and(|t| t.1);
        if live && self.seen.get(tile as usize) == Some(&true) {
            self.due.retain(|d| d.0 != (kind, tile));
            self.due.push(((kind, tile), from));
        }
    }

    /// A town that grew keeps these lots.
    pub fn keep(&mut self, tile: u32, lots: impl Iterator<Item = usize>) {
        let own = |d: &&mut ((Kind, u32), Came)| d.0 == (Kind::Town, tile) && d.1 == Came::Other;
        if let Some(due) = self.due.iter_mut().find(own) {
            due.1 = Came::Lots(lots.collect());
        }
    }

    /// How a town that has not come to rest came to its hex.
    pub fn town(&self, tile: u32) -> Option<&Came> {
        let key = (Kind::Town, tile);
        let due = self.due.iter().find(|d| d.0 == key).map(|d| &d.1);
        due.or_else(|| self.under_way.get(&key).map(|r| &r.0))
    }

    /// Start a frame at this time on the clock. What is due sets off. What no longer `stands`, or has gone out of sight, is
    /// at rest for good, and on a stopped clock all is.
    pub fn start(&mut self, now: f32, sight: Option<&Sight>, stands: impl Fn(Kind, u32) -> bool) {
        let live = |tile| sight.and_then(|s| s.tile(tile)).is_some_and(|t| t.1);
        let moves = |&(kind, tile): &(Kind, u32)| now > 0. && live(tile) && stands(kind, tile);
        self.under_way
            .retain(|key, (_, since)| moves(key) && now - *since < RISE);
        let due = std::mem::take(&mut self.due).into_iter();
        for (n, (key, from)) in due.filter(|(key, _)| moves(key)).enumerate() {
            let wait = (n as f32 * APART[0]).min(APART[1]);
            self.under_way.insert(key, (from, now + wait));
        }
        let tiles = sight.iter().flat_map(|s| &s.tiles);
        self.seen.clear();
        self.seen
            .extend(tiles.map(|t| t.is_some_and(|(_, live, _)| live)));
    }

    /// How far something so high is still below its place, or none once it is at rest.
    pub fn below(&self, kind: Kind, tile: u32, now: f32, high: f32) -> Option<f32> {
        let (from, since) = self.under_way.get(&(kind, tile))?;
        // It sets off at once, or bare earth would show first, and slows down until it rests.
        let left = (1. - (now - since) / RISE).clamp(0., 1.).powi(2);
        let deep = match from {
            Came::Other => (LOW[0] * high).min(LOW[1]),
            Came::Nothing | Came::Lots(_) => high,
        };
        Some(deep * left)
    }
}

/// Whether a town is new or has grown, in size or in age. Another people's, taken this turn, is neither.
pub fn grown(before: &[City], city: &City) -> Option<Came> {
    match before.binary_search_by_key(&city.tile, |c| c.tile) {
        Err(_) => Some(Came::Nothing),
        Ok(k) => {
            let old = &before[k];
            let more = city.tier > old.tier || city.era > old.era;
            (more && (city.id, city.faction) == (old.id, old.faction)).then_some(Came::Other)
        }
    }
}

/// Whether a wonder is new, or has come further.
pub fn raised(before: &[Landmark], mark: &Landmark) -> Option<Came> {
    // The finished one comes after its last stage.
    let stage = |l: &Landmark| if l.2 == 0 { 4 } else { l.2 };
    match before.binary_search_by_key(&mark.0, |l| l.0) {
        Ok(k) if before[k].1 == mark.1 => (stage(mark) > stage(&before[k])).then_some(Came::Other),
        Ok(_) => Some(Came::Other),
        Err(_) => Some(Came::Nothing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::types::BuildingKind::{GrandCanal, MaribDam};

    fn sight(live: [bool; 3]) -> Option<Sight> {
        let tiles = live.map(|l| format!(r#"["Plains",{l},0]"#)).join(",");
        Sight::read(&format!(
            r#"{{"format":{},"seat":0,"size":[3,1],"tiles":[{tiles}]}}"#,
            crate::board::packets::FORMAT
        ))
        .ok()
    }

    #[test]
    fn only_what_comes_on_land_that_stays_in_sight_settles() {
        let (first, then) = (sight([true, true, false]), sight([true, false, true]));
        let mut own = Settling::default();
        let all = |own: &mut Settling, s: &Option<Sight>| {
            (0..3).for_each(|t| own.add(s, Kind::Work, t, Came::Nothing));
        };
        let below = |own: &Settling, now| [0, 1, 2].map(|t| own.below(Kind::Work, t, now, 8.));
        // A game that opens.
        all(&mut own, &first);
        own.start(5., first.as_ref(), |_, _| true);
        assert_eq!(below(&own, 5.), [None; 3]);
        // The second hex goes dark, the third comes into sight.
        all(&mut own, &then);
        own.start(6., then.as_ref(), |_, _| true);
        assert_eq!(below(&own, 6.), [Some(8.), None, None]);
        let half = below(&own, 6.35)[0].unwrap();
        assert!((half - 2.).abs() < 0.01, "{half}");
        own.start(6.71, then.as_ref(), |_, _| true);
        assert_eq!(below(&own, 6.71), [None; 3]);
        // Another seat, a stopped clock, a pack still to come.
        own.look_away();
        all(&mut own, &then);
        own.start(7., then.as_ref(), |_, _| true);
        all(&mut own, &then);
        own.start(0., then.as_ref(), |_, _| true);
        all(&mut own, &then);
        own.start(8., then.as_ref(), |_, _| false);
        assert_eq!(below(&own, 8.), [None; 3]);
    }

    #[test]
    fn what_goes_out_of_sight_or_is_gone_does_not_rise_again() {
        let (light, dark) = (sight([true; 3]), sight([false, true, true]));
        let mut own = Settling::default();
        own.start(5., light.as_ref(), |_, _| true);
        (0..2).for_each(|t| own.add(&light, Kind::Work, t, Came::Nothing));
        own.start(6., light.as_ref(), |_, _| true);
        assert!(
            [0, 1]
                .iter()
                .all(|&t| own.below(Kind::Work, t, 6., 8.).is_some())
        );
        own.start(6.1, dark.as_ref(), |_, tile| tile != 1);
        own.start(6.2, light.as_ref(), |_, _| true);
        assert_eq!([0, 1].map(|t| own.below(Kind::Work, t, 6.2, 8.)), [None; 2]);
        // It goes dark before its first frame.
        own.add(&light, Kind::Work, 0, Came::Nothing);
        own.start(6.3, dark.as_ref(), |_, _| true);
        own.start(6.4, light.as_ref(), |_, _| true);
        assert_eq!(own.below(Kind::Work, 0, 6.4, 8.), None);
    }

    #[test]
    fn several_do_not_set_off_together_and_all_rest_within_a_second() {
        let s = sight([true; 3]);
        let mut own = Settling::default();
        own.start(1., s.as_ref(), |_, _| true);
        for t in 0..3 {
            own.add(&s, Kind::Wonder, t, Came::Other);
        }
        own.start(2., s.as_ref(), |_, _| true);
        let at = |now| [0, 1, 2].map(|t| own.below(Kind::Wonder, t, now, 40.).unwrap());
        assert_eq!(at(2.), [2.; 3]);
        let [a, b, c] = at(2.3);
        assert!(a < b && b < c, "{a} {b} {c}");
        const { assert!(RISE + APART[1] < 1.) };
        assert!(at(2. + RISE + APART[1]).iter().all(|&v| v < 0.01));
    }

    #[test]
    fn a_town_settles_as_it_grows_and_not_as_it_burns_shrinks_or_falls() {
        let city = |json: &str| serde_json::from_str::<City>(json).unwrap();
        let old = [city(r#"[4,7,1,2,"Rome",0,0,0]"#)];
        let now = |json| grown(&old, &city(json));
        assert_eq!(now(r#"[4,7,2,2,"Rome",0,0,0]"#), Some(Came::Other));
        assert_eq!(now(r#"[4,7,1,3,"Rome",0,0,0]"#), Some(Came::Other));
        assert_eq!(now(r#"[5,8,0,2,"Rome",0,0,0]"#), Some(Came::Nothing));
        for same in [
            r#"[4,7,0,2,"Rome",0,0,0]"#,
            r#"[4,7,1,2,"Rome",2,3,0]"#,
            r#"[4,7,1,2,"Rome",0,0,3]"#,
            r#"[4,7,1,5,"Sparta",0,0,0]"#,
        ] {
            assert_eq!(now(same), None, "{same}");
        }
    }

    #[test]
    fn a_wonder_settles_with_each_stage() {
        let old = [Landmark(4, MaribDam, 2)];
        let now = |tile, kind, stage| raised(&old, &Landmark(tile, kind, stage));
        assert_eq!(now(4, MaribDam, 3), Some(Came::Other));
        assert_eq!(now(4, MaribDam, 0), Some(Came::Other));
        assert_eq!(now(4, MaribDam, 2), None);
        assert_eq!(now(4, MaribDam, 1), None);
        assert_eq!(now(4, GrandCanal, 1), Some(Came::Other));
        assert_eq!(now(5, MaribDam, 1), Some(Came::Nothing));
    }
}
