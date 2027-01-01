//! What has just been built comes in a puff of dust (dust.rs): the dust hides its place, and as it clears the finished thing
//! stands there. Nothing moves or is ever half there: the 3D map is a real place.
//!
//! Only a change on a hex that was in sight on the last frame, and still is, counts as new. So there is no dust when a
//! game opens, when land comes back into sight, or when the view moves. A new piece's pack may still be on its way: it has its
//! dust if it comes in time, and simply stands there if it comes later. A standing town keeps its old buildings until
//! its new pack arrives. Only then does its dust start, if the town is still in sight.
use super::landmarks::Landmark;
use super::packets::{City, Improvement, Sight, Site};
use legatum_core::types::ImprovementKind::{Aquaculture, FishingBoats};
use std::collections::{BTreeMap, BTreeSet};

/// How long the dust of one thing lasts, in seconds.
const LASTS: f32 = 1.2;
/// When it is thick enough to hide a change. Until then what stood there before still shows, or nothing.
const THICK: f32 = 0.14;
/// Things that come in one frame set off this far apart, or closer, so that none is later than the last number.
const APART: [f32; 2] = [0.05, 0.15];
/// How long something new waits for its pack. Later than this the dust would come long after what built it.
const WAIT: f32 = 2.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Work,
    Town,
    Wonder,
}

/// How something came to its hex.
#[derive(Clone, Debug, PartialEq)]
pub enum Came {
    /// It is new there, whether or not something else stood in its place.
    New,
    /// A wonder that was at this stage.
    Stage(Landmark),
    /// A town that was this one, with the same pack. Once that is here, the board tells which of its lots are new.
    Grew(City),
}

#[derive(Default)]
pub struct Settling {
    /// The hexes that the last frame showed in sight.
    seen: Vec<bool>,
    /// What waits for its first frame or its pack, in the order it came, and since when.
    due: Vec<((Kind, u32), Came, Option<f32>)>,
    /// What has its dust now, and since when.
    under_way: BTreeMap<(Kind, u32), (Came, f32)>,
}

impl Settling {
    /// What comes before the next frame was there before the player looked.
    pub fn look_away(&mut self) {
        *self = Self::default();
    }

    /// What was new on these hexes is gone, or is something else now. Its dust ends with it, also when it has yet to start.
    pub fn end(&mut self, kind: Kind, tiles: impl IntoIterator<Item = u32>) {
        for tile in tiles {
            self.due.retain(|d| d.0 != (kind, tile));
            self.under_way.remove(&(kind, tile));
        }
    }

    /// Whether there was a live view of this tile on the preceding frame.
    pub(super) fn was_seen(&self, tile: u32) -> bool {
        self.seen.get(tile as usize) == Some(&true)
    }

    /// Something new stands on a hex.
    pub fn add(&mut self, sight: &Option<Sight>, kind: Kind, tile: u32, from: Came) {
        let live = (sight.as_ref().and_then(|s| s.tile(tile))).is_some_and(|t| t.1);
        self.end(kind, [tile]);
        if live && self.was_seen(tile) {
            self.due.push(((kind, tile), from, None));
        }
    }

    /// What a town was before it grew, until [`Self::keep`].
    pub fn grew(&self, tile: u32) -> Option<&City> {
        match self.town(tile) {
            Some(Came::Grew(was)) => Some(was),
            _ => None,
        }
    }

    /// A town that grew had some lots, and has these now. If none is new, there is no dust.
    pub fn keep(&mut self, tile: u32, had: BTreeSet<usize>, has: impl IntoIterator<Item = usize>) {
        if has.into_iter().all(|lot| had.contains(&lot)) {
            self.end(Kind::Town, [tile]);
        } else if let Some(due) = self.due.iter_mut().find(|d| d.0 == (Kind::Town, tile)) {
            due.1 = Came::New;
        }
    }

    /// How a town that still has its dust came to its hex.
    pub fn town(&self, tile: u32) -> Option<&Came> {
        self.came(Kind::Town, tile)
    }

    /// How something that has its dust, or is to have it, came to its hex.
    pub fn came(&self, kind: Kind, tile: u32) -> Option<&Came> {
        let key = (kind, tile);
        let due = self.due.iter().find(|d| d.0 == key).map(|d| &d.1);
        due.or_else(|| self.under_way.get(&key).map(|r| &r.0))
    }

    /// Start a frame at this time on the clock. What is due sets off once it `stands`. What no longer does, or has gone out
    /// of sight, has no dust again, and on a stopped clock nothing has.
    pub fn start(&mut self, now: f32, sight: Option<&Sight>, stands: impl Fn(Kind, u32) -> bool) {
        let live = |tile| sight.and_then(|s| s.tile(tile)).is_some_and(|t| t.1);
        self.under_way.retain(|&(kind, tile), (_, since)| {
            now > 0. && live(tile) && stands(kind, tile) && now - *since < LASTS
        });
        let mut ready = vec![];
        for (key, from, since) in std::mem::take(&mut self.due) {
            let since = since.unwrap_or(now);
            if now <= 0. || !live(key.1) || now - since > WAIT {
                continue;
            }
            if stands(key.0, key.1) {
                ready.push((key, from));
            } else {
                self.due.push((key, from, Some(since)));
            }
        }
        let apart = APART[0].min(APART[1] / ready.len() as f32);
        for (n, (key, from)) in ready.into_iter().enumerate() {
            self.under_way.insert(key, (from, now + n as f32 * apart));
        }
        let tiles = sight.iter().flat_map(|s| &s.tiles);
        self.seen.clear();
        self.seen
            .extend(tiles.map(|t| t.is_some_and(|(_, live, _)| live)));
    }

    /// How long something new has had its dust, from 0 to 1, or none once that is gone or if it never had any.
    pub fn dust(&self, kind: Kind, tile: u32, now: f32) -> Option<f32> {
        let (_, since) = self.under_way.get(&(kind, tile))?;
        Some(((now - since) / LASTS).clamp(0., 1.))
    }

    /// Whether something new does not show yet, as its dust is still too thin.
    pub fn hidden(&self, kind: Kind, tile: u32, now: f32) -> bool {
        let way = self.under_way.get(&(kind, tile));
        way.is_some_and(|(_, since)| now - since < THICK)
    }

    /// The stage of a wonder that shows until the dust hides it, instead of the one it has reached.
    pub fn stage(&self, tile: u32, now: f32) -> Option<Landmark> {
        let key = (Kind::Wonder, tile);
        match self.under_way.get(&key)? {
            (Came::Stage(was), _) if self.hidden(key.0, tile, now) => Some(*was),
            _ => None,
        }
    }
}

/// Whether a town is new or has grown, in size or in age, or is an early one whose houses make room for Walls or move back out. Another people's, taken this turn, is neither. `pack` names the one
/// that a town is built from.
pub fn grown(before: &[City], city: &City, pack: impl Fn(&City) -> String) -> Option<Came> {
    match before.binary_search_by_key(&city.tile, |c| c.tile) {
        Err(_) => Some(Came::New),
        Ok(k) => {
            let old = &before[k];
            // Houses go, come and move then, also where as many of each kind stand.
            let moves = (super::village(city).is_some()
                || super::age(city) == super::towns::MEDIEVAL)
                && (city.walls > 0) != (old.walls > 0);
            let more = city.tier > old.tier
                || city.era > old.era
                || super::growth_stage(city) > super::growth_stage(old)
                || moves;
            let same = pack(city) == pack(old) && !moves;
            let came = if same {
                Came::Grew(old.clone())
            } else {
                Came::New
            };
            (more && (city.id, city.faction) == (old.id, old.faction)).then_some(came)
        }
    }
}

/// Whether an improvement is new. An upgrade is not: the seat is told of its own alone, so one shows or goes as well when a
/// city changes hands. Nor is one that comes to light where a camp or a tomb stood. Those at sea raise no dust.
pub fn worked(before: &[Improvement], sites: &[Site], new: &Improvement) -> Option<Came> {
    if matches!(new.kind, FishingBoats | Aquaculture) {
        return None;
    }
    match before.binary_search_by_key(&new.tile, |i| i.tile) {
        Ok(k) => (before[k].kind != new.kind).then_some(Came::New),
        Err(_) => (sites.iter().all(|s| s.tile != new.tile)).then_some(Came::New),
    }
}

/// Whether a wonder is new, or has come further.
pub fn raised(before: &[Landmark], mark: &Landmark) -> Option<Came> {
    // The finished one comes after its last stage.
    let stage = |l: &Landmark| if l.2 == 0 { 4 } else { l.2 };
    match before.binary_search_by_key(&mark.0, |l| l.0) {
        Ok(k) if before[k].1 == mark.1 => {
            (stage(mark) > stage(&before[k])).then_some(Came::Stage(before[k]))
        }
        Ok(_) => Some(Came::New),
        Err(_) => Some(Came::New),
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
            (0..3).for_each(|t| own.add(s, Kind::Work, t, Came::New));
        };
        let dust = |own: &Settling, now| [0, 1, 2].map(|t| own.dust(Kind::Work, t, now));
        let hidden = |own: &Settling, now| [0, 1, 2].map(|t| own.hidden(Kind::Work, t, now));
        // A game that opens.
        all(&mut own, &first);
        own.start(5., first.as_ref(), |_, _| true);
        assert_eq!((dust(&own, 5.), hidden(&own, 5.)), ([None; 3], [false; 3]));
        // The second hex goes dark, the third comes into sight.
        all(&mut own, &then);
        own.start(6., then.as_ref(), |_, _| true);
        assert_eq!(dust(&own, 6.), [Some(0.), None, None]);
        assert_eq!(hidden(&own, 6.), [true, false, false]);
        // It stands there, whole, well before its dust is gone.
        assert_eq!(hidden(&own, 6. + THICK + 0.01), [false; 3]);
        assert!((dust(&own, 6.6)[0].unwrap() - 0.5).abs() < 0.01);
        own.start(6.01 + LASTS, then.as_ref(), |_, _| true);
        assert_eq!(dust(&own, 6.01 + LASTS), [None; 3]);
        // Another seat, a stopped clock, a pack still to come.
        own.look_away();
        all(&mut own, &then);
        own.start(7., then.as_ref(), |_, _| true);
        all(&mut own, &then);
        own.start(0., then.as_ref(), |_, _| true);
        all(&mut own, &then);
        own.start(8., then.as_ref(), |_, _| false);
        assert_eq!((dust(&own, 8.), hidden(&own, 8.)), ([None; 3], [false; 3]));
    }

    #[test]
    fn what_goes_out_of_sight_or_is_gone_has_no_dust_again() {
        let (light, dark) = (sight([true; 3]), sight([false, true, true]));
        let mut own = Settling::default();
        own.start(5., light.as_ref(), |_, _| true);
        (0..2).for_each(|t| own.add(&light, Kind::Work, t, Came::New));
        own.start(6., light.as_ref(), |_, _| true);
        assert!(
            [0, 1]
                .iter()
                .all(|&t| own.dust(Kind::Work, t, 6.).is_some())
        );
        own.start(6.1, dark.as_ref(), |_, tile| tile != 1);
        own.start(6.2, light.as_ref(), |_, _| true);
        assert_eq!([0, 1].map(|t| own.dust(Kind::Work, t, 6.2)), [None; 2]);
        assert!(!own.hidden(Kind::Work, 0, 6.2));
        // It goes dark before its first frame.
        own.add(&light, Kind::Work, 0, Came::New);
        own.start(6.3, dark.as_ref(), |_, _| true);
        own.start(6.4, light.as_ref(), |_, _| true);
        assert_eq!(own.dust(Kind::Work, 0, 6.4), None);
    }

    #[test]
    fn what_waits_for_its_pack_has_its_dust_if_it_comes_in_time() {
        let (light, dark) = (sight([true; 3]), sight([false; 3]));
        // How old its dust is when its pack comes, after this last frame without it.
        let comes = |without: f32, sight: &Option<Sight>, now| {
            let mut own = Settling::default();
            own.start(5., light.as_ref(), |_, _| true);
            own.add(&light, Kind::Wonder, 1, Came::New);
            own.start(6., light.as_ref(), |_, _| false);
            own.start(without, sight.as_ref(), |_, _| false);
            assert_eq!(own.dust(Kind::Wonder, 1, without), None);
            own.start(now, light.as_ref(), |_, _| true);
            own.dust(Kind::Wonder, 1, now)
        };
        assert_eq!(comes(6.1, &light, 6.2), Some(0.));
        assert_eq!(comes(6.1, &light, 7.9), Some(0.));
        assert_eq!(comes(6.1, &light, 8.1), None);
        assert_eq!(comes(6.1, &dark, 6.2), None);
        assert_eq!(comes(0., &light, 6.2), None);
    }

    #[test]
    fn dust_ends_with_what_it_was_for() {
        let light = sight([true; 3]);
        let mut own = Settling::default();
        own.start(5., light.as_ref(), |_, _| true);
        // One is on its way, one waits for its pack, and one is on another hex.
        own.add(&light, Kind::Work, 0, Came::New);
        own.start(6., light.as_ref(), |_, _| true);
        own.add(&light, Kind::Town, 1, Came::New);
        own.add(&light, Kind::Town, 2, Came::New);
        own.start(6.1, light.as_ref(), |kind, _| kind == Kind::Work);
        own.end(Kind::Work, [0]);
        own.end(Kind::Town, [1]);
        assert_eq!(own.town(1), None);
        own.start(6.2, light.as_ref(), |_, _| true);
        assert_eq!(own.dust(Kind::Work, 0, 6.2), None);
        assert_eq!(own.dust(Kind::Town, 1, 6.2), None);
        assert!(own.dust(Kind::Town, 2, 6.2).is_some());
    }

    #[test]
    fn several_do_not_set_off_together_and_all_stand_within_half_a_second() {
        let s = sight([true; 3]);
        let kinds = [Kind::Work, Kind::Town, Kind::Wonder];
        let many = || kinds.iter().flat_map(|&k| (0..3).map(move |t| (k, t)));
        let mut own = Settling::default();
        own.start(1., s.as_ref(), |_, _| true);
        many().for_each(|(k, t)| own.add(&s, k, t, Came::New));
        own.start(2., s.as_ref(), |_, _| true);
        let age: Vec<_> = many().map(|(k, t)| own.dust(k, t, 2.3).unwrap()).collect();
        assert!(age.is_sorted_by(|a, b| a > b), "{age:?}");
        const { assert!(THICK + APART[1] < 0.5) };
        let last = 2.01 + THICK + APART[1];
        assert!(many().all(|(k, t)| !own.hidden(k, t, last)));
        own.start(2.01 + LASTS + APART[1], s.as_ref(), |_, _| true);
        assert!(many().all(|(k, t)| own.dust(k, t, last).is_none()));
    }

    #[test]
    fn a_wonder_keeps_its_old_stage_until_the_dust_hides_it() {
        let s = sight([true; 3]);
        let mut own = Settling::default();
        own.start(1., s.as_ref(), |_, _| true);
        let was = Landmark(0, MaribDam, 3);
        own.add(&s, Kind::Wonder, 0, Came::Stage(was));
        own.start(2., s.as_ref(), |_, _| true);
        assert_eq!(own.stage(0, 2.), Some(was));
        assert_eq!(own.stage(0, 2.01 + THICK), None);
        assert!(own.dust(Kind::Wonder, 0, 2.01 + THICK).is_some());
    }

    #[test]
    fn a_town_has_dust_as_it_grows_and_not_as_it_burns_shrinks_or_falls() {
        let city = |json: &str| serde_json::from_str::<City>(json).unwrap();
        let old = [city(r#"[4,7,1,2,"Rome",0,0,0]"#)];
        // The third age has other packs.
        let pack = |c: &City| (c.era > 2).to_string();
        let now = |json| grown(&old, &city(json), pack);
        let grew = Some(Came::Grew(old[0].clone()));
        assert_eq!(now(r#"[4,7,2,2,"Rome",0,0,0]"#), grew);
        assert_eq!(now(r#"[4,7,1,3,"Rome",0,0,0]"#), Some(Came::New));
        assert_eq!(now(r#"[5,8,0,2,"Rome",0,0,0]"#), Some(Came::New));
        for same in [
            r#"[4,7,0,2,"Rome",0,0,0]"#,
            r#"[4,7,1,2,"Rome",2,3,0]"#,
            r#"[4,7,1,2,"Rome",0,0,3]"#,
            r#"[4,7,1,5,"Sparta",0,0,0]"#,
        ] {
            assert_eq!(now(same), None, "{same}");
        }
    }

    /// Its houses make room for them, and move back out.
    #[test]
    fn an_early_town_has_dust_as_its_walls_come_and_go_and_not_as_they_are_finished() {
        let city = |walls: u8, era: u8| {
            let row = format!(r#"[4,7,1,{era},"Rome",{walls},0,0]"#);
            serde_json::from_str::<City>(&row).unwrap()
        };
        for era in [1, 3] {
            let now = |was, is| grown(&[city(was, era)], &city(is, era), |_| String::new());
            for (was, is) in [(0, 2), (0, 5), (2, 0), (5, 0)] {
                assert_eq!(now(was, is), Some(Came::New), "{was} {is}");
            }
            assert_eq!((now(5, 1), now(1, 2)), (None, None));
        }
        let later = grown(&[city(2, 2)], &city(0, 2), |_| String::new());
        assert_eq!(later, None, "nothing moves in a later age");
    }

    #[test]
    fn a_town_that_grew_has_dust_only_if_a_lot_is_new() {
        let light = sight([true; 3]);
        let was: City = serde_json::from_str(r#"[1,7,0,1,"Rome",0,0,0]"#).unwrap();
        let mut own = Settling::default();
        own.start(5., light.as_ref(), |_, _| true);
        for (has, came) in [(vec![2, 3], None), (vec![3, 4], Some(Came::New))] {
            own.add(&light, Kind::Town, 1, Came::Grew(was.clone()));
            assert_eq!(own.grew(1), Some(&was));
            own.keep(1, [2, 3].into(), has);
            assert_eq!((own.town(1), own.grew(1)), (came.as_ref(), None));
        }
    }

    #[test]
    fn an_improvement_has_dust_when_it_is_built_and_not_as_its_upgrade_shows_or_goes() {
        let work = |tile: u32, kind: &str, upgraded: bool, pillaged: bool| {
            let row = serde_json::json!({"tile": tile, "kind": kind, "upgraded": upgraded, "pillaged": pillaged});
            serde_json::from_value::<Improvement>(row).unwrap()
        };
        let camp = serde_json::json!({"tile": 7, "kind": "Camp"});
        let camp = [serde_json::from_value::<Site>(camp).unwrap()];
        let old = [work(4, "Mine", true, false), work(5, "Mine", false, false)];
        let now = |new| worked(&old, &camp, &new);
        // A city taken by another people, and one taken from them. Then a raid, and a camp cleared from old works.
        assert_eq!(now(work(4, "Mine", false, false)), None);
        assert_eq!(now(work(5, "Mine", true, false)), None);
        assert_eq!(now(work(5, "Mine", false, true)), None);
        assert_eq!(now(work(7, "Farm", false, false)), None);
        assert_eq!(now(work(5, "Farm", false, false)), Some(Came::New));
        assert_eq!(now(work(6, "Mine", false, false)), Some(Came::New));
        assert_eq!(now(work(6, "FishingBoats", false, false)), None);
    }

    #[test]
    fn a_wonder_has_dust_at_each_stage() {
        let old = [Landmark(4, MaribDam, 2)];
        let now = |tile, kind, stage| raised(&old, &Landmark(tile, kind, stage));
        assert_eq!(now(4, MaribDam, 3), Some(Came::Stage(old[0])));
        assert_eq!(now(4, MaribDam, 0), Some(Came::Stage(old[0])));
        assert_eq!(now(4, MaribDam, 2), None);
        assert_eq!(now(4, MaribDam, 1), None);
        assert_eq!(now(4, GrandCanal, 1), Some(Came::New));
        assert_eq!(now(5, MaribDam, 1), Some(Came::New));
    }
}
