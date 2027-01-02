//! Mission trees (#3430): historical missions are how an empire scores, beside the original
//! capitals it captures. `grammar` holds the words,
//! `trees` one tree for each people, `text` the rule a player reads. This file is the engine:
//! where a mission can begin, what counts, when it scores.
//!
//! The rules in short: each Age from the Classical on has two missions, worth 1 VP each. They open
//! for everyone when the World Age begins, to an empire that has done either mission of the Age
//! before. A mission is begun in a city: what stands there already counts as done, and new effort
//! counts from that turn. An empire has two under way at most, one in each city. A human's city
//! then works on its mission by itself (`auto`). From the Industrial Age on, a mission scores
//! only while its city is held.

mod auto;
pub mod demand;
pub mod fixture;
pub(crate) use auto::{fill, wants};
pub mod grammar;
pub mod reach;
pub mod targets;
pub mod text;
pub mod trees;

pub use demand::{Ask, Demand, DemandView};
pub use grammar::*;
pub use reach::{Reach, Way};
pub use targets::{Retarget, Target, TargetView};

use crate::bitset::BitSet;
use crate::events::{Defender, Event};
use crate::hex::Hex;
use crate::state::{City, GameState};
use crate::types::*;
use crate::{data, diplomacy, goals, improvements, landmarks, roads, rules};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Which version of the trees a game's missions were begun in (`GameState::mission_edition`). A
/// record keeps its counts by the deed's place and its mission by the slot, so a game begun with
/// other trees would be misread. **Raise it whenever a tree's deeds or slots change**; a test
/// (`the_edition_changes_with_the_deeds`) fails until you do.
pub const EDITION: u32 = 7;

/// Why a saved game's missions can't be read here: they are of other trees than these.
pub fn check_edition(state: &GameState) -> Result<(), String> {
    if state.mission_edition != EDITION {
        return Err(WRONG_EDITION.into());
    }
    Ok(())
}

/// Shown to the player as it is: both apps pass on a reason that starts "This game was saved by ".
pub const WRONG_EDITION: &str = "This game was saved by another Playtest with different missions and can't continue. The file is not changed.";

/// One mission's place in its tree. `chapter` is 1..=`CHAPTERS`, `route` (left or right)
/// 1..=`ROUTES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Slot {
    pub chapter: u8,
    pub route: u8,
}

impl Slot {
    pub fn new(chapter: u8, route: u8) -> Option<Self> {
        ((1..=CHAPTERS).contains(&chapter) && (1..=ROUTES).contains(&route))
            .then_some(Self { chapter, route })
    }
    pub fn all() -> impl Iterator<Item = Slot> {
        (1..=CHAPTERS).flat_map(|chapter| (1..=ROUTES).map(move |route| Slot { chapter, route }))
    }
    /// The key of its record in `Player::missions`.
    pub fn key(self) -> u8 {
        (self.chapter - 1) * ROUTES + self.route
    }
    pub fn vp(self) -> u32 {
        MISSION_VP
    }
    /// The World Age (1-based) that opens it.
    pub fn age(self) -> u8 {
        self.chapter + 1
    }
    /// Whether it scores only while its city is held.
    pub fn held(self) -> bool {
        self.chapter >= HELD_FROM
    }
    pub fn mission(self, faction: Faction) -> &'static Mission {
        &trees::tree(faction).missions[usize::from(self.chapter - 1)][usize::from(self.route - 1)]
    }
    /// The missions of the Age before: any one of them, once done, opens this one.
    pub fn needs(self) -> impl Iterator<Item = Slot> {
        (1..=ROUTES).filter_map(move |route| Slot::new(self.chapter.wrapping_sub(1), route))
    }
    /// Whether this mission asks for the faction's Great Deed (`Deed::GreatDeed`).
    pub fn has_great_deed(self, faction: Faction) -> bool {
        self.mission(faction).deeds.contains(&Deed::GreatDeed)
    }
}

/// In-progress great-deed work that resets whenever a faction's Great Deed mission starts, moves,
/// or stops (`drop_great_deed`). Shared by core turn resolution and client order projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GreatDeedWork {
    pub tomb_work: bool,
    pub tomb_turns: u32,
    pub hajj_turns: u32,
    pub veterans_retired: u8,
    pub faction_goal_done: bool,
}

impl GreatDeedWork {
    /// Reset in-progress great-deed work when `slot` asks for `Deed::GreatDeed`.
    pub fn drop_for_slot(&mut self, faction: Faction, slot: Slot) {
        if !slot.has_great_deed(faction) {
            return;
        }
        self.tomb_work = false;
        self.tomb_turns = 0;
        if !self.faction_goal_done {
            self.hajj_turns = 0;
            self.veterans_retired = 0;
        }
    }
}

/// Why `slot` cannot start or move to `city` because of currently active missions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotCityConflict {
    AlreadyHere,
    /// `MAX_UNDER_WAY` others are under way.
    HandsFull,
    CityBusy(Slot),
}

/// Pure active-mission conflict check shared by [`city_blocker`] and [`ProjectedMissions`].
pub fn slot_city_conflict(
    slot: Slot,
    city: CityId,
    mut active_city: impl FnMut(Slot) -> Option<CityId>,
) -> Option<SlotCityConflict> {
    if active_city(slot) == Some(city) {
        return Some(SlotCityConflict::AlreadyHere);
    }
    let mut under_way = 0;
    for other in Slot::all().filter(|&s| s != slot) {
        match active_city(other) {
            Some(c) if c == city => return Some(SlotCityConflict::CityBusy(other)),
            Some(_) => under_way += 1,
            None => {}
        }
    }
    (under_way >= MAX_UNDER_WAY).then_some(SlotCityConflict::HandsFull)
}

/// Pure site eligibility check shared by core [`site_blocker`] and client order projection.
#[allow(clippy::too_many_arguments)]
pub fn site_fits(
    site: Site,
    is_capital: bool,
    population: i32,
    distance_from_capital: impl FnOnce() -> i32,
    frontier_within: impl FnOnce(i32) -> bool,
    near_terrain: impl FnOnce(fn(Terrain) -> bool) -> bool,
    on_river: impl FnOnce() -> bool,
    conquered: impl FnOnce() -> bool,
) -> bool {
    match site {
        Site::Provincial => !is_capital,
        Site::Capital => is_capital,
        Site::Frontier(n) => frontier_within(n),
        Site::Distant(n) => !is_capital && distance_from_capital() >= n,
        Site::Small(n) => population <= n,
        Site::Coastal => near_terrain(|t| matches!(t, Terrain::Coast | Terrain::Ocean)),
        Site::River => on_river(),
        Site::Highland => near_terrain(|t| matches!(t, Terrain::Hills | Terrain::Mountains)),
        Site::Conquered => conquered(),
    }
}

/// Projected Phase 1 mission & great-deed state for `Order::PursueMission` start, move, and stop
/// transitions from a [`crate::view::PlayerView`], sharing [`slot_city_conflict`] and
/// [`GreatDeedWork::drop_for_slot`] with core resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedMissions {
    faction: Faction,
    locked_or_scored: BTreeSet<Slot>,
    active: BTreeMap<Slot, CityId>,
    pub work: GreatDeedWork,
}

impl ProjectedMissions {
    /// Initialize from viewer `view.me`'s start-of-turn view.
    pub fn from_view(view: &crate::view::PlayerView, faction: Faction) -> Self {
        let me = view.players.iter().find(|p| p.id == view.me);
        let mut locked_or_scored = BTreeSet::new();
        let mut active = BTreeMap::new();
        for m in view.missions.iter().filter(|m| m.player == view.me) {
            let Some(slot) = Slot::new(m.chapter, m.route) else {
                continue;
            };
            match m.status {
                Status::Locked | Status::Scored => {
                    locked_or_scored.insert(slot);
                }
                Status::Active => {
                    if let Some(city) = m.city {
                        active.insert(slot, city);
                    }
                }
                Status::Available | Status::Lost => {}
            }
        }
        let tomb_work = view
            .actions
            .tomb
            .as_ref()
            .map_or_else(|| me.is_some_and(|p| p.tomb_work), |t| t.working);
        let tomb_turns = view
            .actions
            .tomb
            .as_ref()
            .map_or_else(|| me.map_or(0, |p| p.tomb_turns), |t| t.turns);
        let hajj_turns = me.map_or(0, |p| p.hajj_turns);
        let veterans_retired = view.actions.retire.as_ref().map_or(0, |r| r.retired);
        let faction_goal_done = me.is_some_and(|p| p.faction_goal_done);
        Self {
            faction,
            locked_or_scored,
            active,
            work: GreatDeedWork {
                tomb_work,
                tomb_turns,
                hajj_turns,
                veterans_retired,
                faction_goal_done,
            },
        }
    }

    /// Apply one `Order::PursueMission` if valid in the current
    /// projected mission state, returning `true` when the transition took effect.
    pub fn apply_order(
        &mut self,
        chapter: u8,
        route: u8,
        city: Option<CityId>,
        city_eligible: impl FnOnce(Slot, CityId) -> bool,
    ) -> bool {
        let Some(slot) = Slot::new(chapter, route) else {
            return false;
        };
        let Some(cid) = city else {
            if self.active.remove(&slot).is_none() {
                return false;
            }
            self.work.drop_for_slot(self.faction, slot);
            return true;
        };
        if self.locked_or_scored.contains(&slot)
            || slot_city_conflict(slot, cid, |s| self.active.get(&s).copied()).is_some()
            || !city_eligible(slot, cid)
        {
            return false;
        }
        self.work.drop_for_slot(self.faction, slot);
        self.active.insert(slot, cid);
        true
    }

    /// Whether a mission is under way in `city`.
    pub fn hosts(&self, city: CityId) -> bool {
        self.active.values().any(|c| *c == city)
    }

    /// Whether a mission asking for `Deed::GreatDeed` is currently active.
    pub fn great_deed_open(&self) -> bool {
        self.active.keys().any(|s| s.has_great_deed(self.faction))
    }

    /// Whether `city` may build the world wonder: a mission under way there asks for it.
    pub fn wonder_allowed(&self, city: CityId, building: BuildingKind) -> bool {
        wonder_verdict(self.faction, building, |s| {
            self.active.get(&s) == Some(&city)
        })
        .is_none()
    }
}

/// A mission an empire has begun (`Player::missions`, by `Slot::key`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionRecord {
    pub city: CityId,
    /// Kept so a lost or razed city can still be named.
    pub city_name: String,
    /// The turn it began in this city.
    pub started: u32,
    /// The city's population and the empire's Gold when it began.
    pub base_population: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub base_gold: i32,
    /// Still being worked on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub active: bool,
    /// The turn it was first completed. It opens the mission below it for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<u32>,
    /// It scores now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scoring: bool,
    /// Running or total counts, one for each deed; 0 for deeds read from the board. The most
    /// Gold saved, or the growth asked for, for a deed that stays done once reached.
    pub counts: Vec<u32>,
    /// Population already lost in each unfinished fire during this occupation.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fires: BTreeMap<CityId, u32>,
    /// The project its city ran this turn, from the cities' phase (`note_projects`) until `count`
    /// reads it, so it is never in a save between turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ran: Option<IndustryProject>,
    /// The city works on it by itself (`auto`). Off for AI empires, which plan their own builds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    /// The army has no way now to the cities it names, and its empire was told.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_off: bool,
    /// The rival cities `Take` names, in the order they were named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Target>,
    /// Who has to pay what, for a `Concession`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demand: Option<Demand>,
    /// Units on a `Voyage` or a `Tour`, and the cities each has been to since it left the
    /// mission's city. A voyage notes its own city once it is far enough out.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub travellers: BTreeMap<UnitId, BTreeSet<CityId>>,
    /// `Gift` and `Subsidy`: the Gold given to each rival team, less what that team gave this
    /// empire's team.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gifts: BTreeMap<TeamId, i32>,
    /// While it is done again elsewhere: the city it was completed in, and its name. Giving up
    /// goes back to that city, so a new city never scores without its deeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_in: Option<(CityId, String)>,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// Where a mission stands for its empire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Its Age has not begun, or the missions that open it are not done.
    Locked,
    Available,
    Active,
    Scored,
    /// Done, but its city is gone: no VP until you retake it or do the mission again elsewhere.
    Lost,
}

/// How far one deed has come. `now` is what stands there this turn for a deed that must last
/// (units present, of units needed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeedProgress {
    pub have: i32,
    pub need: i32,
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<(i32, i32)>,
    /// `Treasury` only, once some was spent: the Gold saved now, below 0 when there is less than
    /// the mission began with. `have` keeps the most ever saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<i32>,
    /// What the player can count elsewhere, now and to finish, where `have` and `need` are not it:
    /// the city's population for `Grow`, the great deed's own count for `GreatDeed`, and the hold
    /// turns or multi-step progress for `Take` (`Hold`/`Keep`/`Return`/`Triumph`) and `Concession`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<(i32, i32)>,
}

impl DeedProgress {
    fn of(have: i32, need: i32) -> Self {
        let have = have.max(0);
        Self {
            have,
            need,
            done: have >= need,
            now: None,
            saved: None,
            total: None,
        }
    }
}

pub fn record(state: &GameState, p: PlayerId, slot: Slot) -> Option<&MissionRecord> {
    state.player(p).missions.get(&slot.key())
}

pub fn status(state: &GameState, p: PlayerId, slot: Slot) -> Status {
    match record(state, p, slot) {
        Some(r) if r.active => Status::Active,
        Some(r) if r.scoring => Status::Scored,
        Some(r) if r.done.is_some() => Status::Lost,
        _ if locked(state, p, slot).is_some() => Status::Locked,
        _ => Status::Available,
    }
}

/// Why no city can begin it yet.
pub fn locked(state: &GameState, p: PlayerId, slot: Slot) -> Option<String> {
    if state.world_age < slot.age() {
        return Some(format!(
            "Opens when the {} begins",
            text::age_title(slot.age())
        ));
    }
    let faction = state.player(p).faction;
    let mut needs = slot.needs().peekable();
    // Nobody is shut out for good: an Age later the pair opens to everyone.
    let open = needs.peek().is_none()
        || state.world_age > slot.age()
        || needs.any(|s| record(state, p, s).is_some_and(|r| r.done.is_some()));
    (!open).then(|| {
        let names: Vec<String> = slot
            .needs()
            .map(|s| format!("“{}”", s.mission(faction).name))
            .collect();
        let names = names.join(" or ");
        if slot.chapter == CHAPTERS {
            format!("Finish {names} first")
        } else {
            let next = text::age_title(slot.age() + 1);
            format!("Finish {names}, or wait for the {next}")
        }
    })
}

/// One of an empire's cities, as far as choosing its home goes.
pub struct HomeCandidate {
    pub city: CityId,
    pub is_capital: bool,
    /// Its own first capital, which a capture stripped of the title.
    pub first_capital: bool,
    pub population: i32,
}

/// The city that counts as an empire's capital in mission rules: its capital; without one, its own
/// first capital while it holds it; otherwise its largest city, the lowest id on a tie. Losing a
/// capital must not close a tree, and only a new city is ever made capital again.
pub fn home_among(cities: impl Iterator<Item = HomeCandidate>) -> Option<CityId> {
    cities
        .min_by_key(|c| {
            let rank = match (c.is_capital, c.first_capital) {
                (true, _) => 0,
                (_, true) => 1,
                _ => 2,
            };
            (rank, if rank == 2 { -c.population } else { 0 }, c.city)
        })
        .map(|c| c.city)
}

/// `home_among` `p`'s cities.
pub fn home(state: &GameState, p: PlayerId) -> Option<&City> {
    let own = crate::limited_wars::owned_cities(state, p);
    home_among(own.map(|c| HomeCandidate {
        city: c.id,
        is_capital: c.is_capital,
        first_capital: c.original_capital && c.founder == p,
        population: c.population,
    }))
    .map(|id| &state.cities[&id])
}

/// `home` for the viewer.
pub fn home_in_view(view: &crate::view::PlayerView) -> Option<CityId> {
    home_among(
        view.cities
            .iter()
            .filter(|c| c.owner == view.me && c.occupied_from.is_none())
            .map(|c| HomeCandidate {
                city: c.id,
                is_capital: c.is_capital,
                first_capital: c.original_capital_of == Some(view.me),
                population: c.population,
            }),
    )
}

/// The city that stands in for the capital of an empire without one, for a mission whose rules
/// speak of the capital.
fn stand_in(state: &GameState, p: PlayerId, mission: &Mission) -> Option<CityId> {
    let named = mission
        .site
        .iter()
        .any(|s| matches!(s, Site::Capital | Site::Provincial | Site::Distant(_)))
        || mission.deeds.contains(&Deed::Road);
    home(state, p)
        .filter(|c| named && !c.is_capital)
        .map(|c| c.id)
}

/// Why `city` does not fit `site`.
fn site_blocker(state: &GameState, p: PlayerId, c: &City, site: Site) -> Option<String> {
    let map = &state.map;
    let home = home(state, p);
    let is_home = home.is_some_and(|h| h.id == c.id);
    let from_capital = || home.map_or(0, |home| home.pos.distance(c.pos));
    let fits = site_fits(
        site,
        is_home,
        c.population,
        from_capital,
        |n| frontier_distance(state, p, c, n).is_some(),
        |test| {
            c.pos
                .within_iter(1)
                .any(|h| map.get(h).is_some_and(|t| test(t.terrain)))
        },
        || map.get(c.pos).is_some_and(|t| t.river != 0),
        || state.team_of(c.founder) != state.team_of(p),
    );
    if fits {
        return None;
    }
    // Without a capital, the city that counts as one is named.
    let named = home.filter(|h| !h.is_capital).map(|h| h.name.as_str());
    let this_is_it = || match named {
        Some(name) => format!("{name} counts as your capital"),
        None => "This is your capital".into(),
    };
    Some(match site {
        Site::Distant(_) if is_home => this_is_it(),
        Site::Distant(n) => {
            let (d, from) = (from_capital(), named.unwrap_or("your capital"));
            let tiles = if d == 1 { "tile" } else { "tiles" };
            format!("Only {d} {tiles} from {from}, needs {n}")
        }
        Site::Small(n) => format!("Population {}, needs {n} or less", c.population),
        Site::Provincial => this_is_it(),
        Site::Capital => match named {
            Some(name) => format!("Only in {name}, which counts as your capital"),
            None => "Only in your capital".into(),
        },
        Site::Frontier(n) => format!("No rival land seen within {n} tiles"),
        Site::Coastal => "Not on the coast".into(),
        Site::River => "No river here".into(),
        Site::Highland => "No Hills or Mountains next to it".into(),
        Site::Conquered => "Not founded by a rival".into(),
    })
}

/// How far the nearest rival land the empire has explored lies from `c`, up to `reach` tiles.
fn frontier_distance(state: &GameState, p: PlayerId, c: &City, reach: i32) -> Option<i32> {
    let explored = &state.player(p).explored;
    c.pos
        .within_iter(reach)
        .filter(|h| {
            state.map.index(*h).is_some_and(|i| {
                explored.get(i)
                    && state.map.tiles[i]
                        .owner
                        .is_some_and(|o| !o.is_barbarian() && !state.same_team(o, p))
            })
        })
        .map(|h| h.distance(c.pos))
        .min()
}

/// Why empire `p` cannot begin the mission in `city` now, or None when the order is legal.
pub fn city_blocker(state: &GameState, p: PlayerId, slot: Slot, city: CityId) -> Option<String> {
    blocker_seeing(state, &Reach::new(state, p), slot, city)
}

/// `city_blocker` for an order. `seen` reads the state the turn began with, which the player's view
/// showed: the rival cities the mission names come from there, whatever this turn's orders changed.
fn blocker_seeing(state: &GameState, seen: &Reach, slot: Slot, city: CityId) -> Option<String> {
    let p = seen.p;
    let Some(c) = state.cities.get(&city).filter(|c| c.owner == p) else {
        return Some("No such city of yours".into());
    };
    if crate::limited_wars::is_occupied(state, c) {
        return Some(crate::limited_wars::occupied_refusal(&c.name));
    }
    if record(state, p, slot).is_some_and(|r| r.scoring && !(r.active && r.city == city)) {
        return Some("Already done".into());
    }
    let faction = state.player(p).faction;
    let conflict = slot_city_conflict(slot, city, |s| {
        record(state, p, s).filter(|r| r.active).map(|r| r.city)
    });
    if conflict == Some(SlotCityConflict::AlreadyHere) {
        return Some("Already under way here".into());
    }
    // The city's own reason first: stopping a mission would not cure it.
    unfit_seeing(state, seen, slot, c)
        .or_else(|| move_blocker(state, seen, slot, c))
        .or_else(|| {
            conflict.map(|conflict| match conflict {
                SlotCityConflict::CityBusy(other) => {
                    format!("Already has a mission: {}", other.mission(faction).name)
                }
                _ => format!("{MAX_UNDER_WAY} missions are under way: finish or stop one first"),
            })
        })
}

/// Why a mission under way elsewhere can't move to `c`: the cities it names are fixed until it is
/// stopped.
fn move_blocker(state: &GameState, seen: &Reach, slot: Slot, c: &City) -> Option<String> {
    let p = seen.p;
    let r = record(state, p, slot).filter(|r| r.active && r.city != c.id)?;
    let mission = slot.mission(state.player(p).faction);
    if let Some(Ok(quote)) = demand::preview(seen, mission) {
        let terms = |d: &Demand| (d.payer, d.ask);
        let same = r.demand.as_ref().map(terms) == Some(terms(&quote.demand));
        return (!same).then(|| {
            "It would ask for another payment here. Stop the mission first, then begin it again"
                .into()
        });
    }
    let names = targets::preview(seen, mission).ok()?;
    let ids = |t: &[Target]| t.iter().map(|t| t.city).collect::<BTreeSet<_>>();
    (ids(&names) != ids(&r.targets)).then(|| {
        "It would name other cities here. Stop the mission first, then begin it again".into()
    })
}

/// Why the city itself cannot host the mission, whatever else is under way.
pub fn unfit(state: &GameState, p: PlayerId, slot: Slot, c: &City) -> Option<String> {
    unfit_seeing(state, &Reach::new(state, p), slot, c)
}

fn unfit_seeing(state: &GameState, seen: &Reach, slot: Slot, c: &City) -> Option<String> {
    let p = seen.p;
    if state.overseas(c.pos) {
        return Some("Colonies manage their own development".into());
    }
    if c.resistance > 0 {
        return Some("Still resisting your rule".into());
    }
    let mission = slot.mission(state.player(p).faction);
    if !holds_its_work(state, p, mission, c)
        && let Some(reason) = mission
            .site
            .iter()
            .find_map(|site| site_blocker(state, p, c, *site))
    {
        return Some(reason);
    }
    if let Some(b) = mission.deeds.iter().find_map(|d| match d {
        Deed::Wonder(which) => *which,
        _ => None,
    }) && landmarks::built(state, p, b)
        && !wonder_stands(state, p, c, Some(b))
    {
        return Some(format!(
            "Your {} already stands in another city",
            data::building_name_for(state.player(p).faction, b)
        ));
    }
    if mission.deeds.contains(&Deed::GreatDeed)
        && goals::rule(state, p) == goals::GoalRule::Hajj
        && !state.player(p).faction_goal_done
        && goals::hajj_recipients(state, p).is_empty()
    {
        return Some("Needs at least one met rival who uses Gold".into());
    }
    if let Some(Err(reason)) = demand::preview(seen, mission) {
        return Some(reason);
    }
    match targets::preview(seen, mission) {
        Err(reason) => return Some(reason),
        Ok(names) => {
            if let Some(reason) = targets::stale(state, p, mission, &names) {
                return Some(reason);
            }
        }
    }
    // A city where everything is done already is welcome: the mission scores next turn. Refusing
    // it could close a wonder's mission for good, for no other city may begin that one.
    None
}

/// Whether `c` already holds what the mission asks to be built: its world wonder, or the great deed
/// that stands in a city. Such a city always fits, though the capital has moved, the border has or
/// the town has grown since.
fn holds_its_work(state: &GameState, p: PlayerId, mission: &Mission, c: &City) -> bool {
    mission.deeds.iter().any(|d| match d {
        Deed::Wonder(which) => wonder_stands(state, p, c, *which),
        Deed::GreatDeed => goals::standing_city(state, p).is_some_and(|home| home.id == c.id),
        _ => false,
    })
}

/// A mission begun in `c` now, with the names it would get.
fn fresh_record(state: &GameState, p: PlayerId, c: &City, mission: &Mission) -> MissionRecord {
    record_with(state, c, mission, &Reach::new(state, p))
}

/// The record of a mission begun in `c`. What it names comes from the state `seen` reads, which the
/// player saw.
fn record_with(state: &GameState, c: &City, mission: &Mission, seen: &Reach) -> MissionRecord {
    let p = seen.p;
    MissionRecord {
        fires: Default::default(),
        city: c.id,
        city_name: c.name.clone(),
        started: state.turn,
        base_population: c.population,
        base_gold: state.player(p).gold,
        active: true,
        done: None,
        scoring: false,
        counts: vec![0; mission.deeds.len()],
        ran: None,
        auto: state.player(p).is_human,
        cut_off: false,
        targets: targets::preview(seen, mission).unwrap_or_default(),
        demand: demand::preview(seen, mission)
            .and_then(Result::ok)
            .map(|quote| quote.demand),
        travellers: BTreeMap::new(),
        gifts: BTreeMap::new(),
        done_in: None,
    }
}

/// Why `p` cannot give this `Order::PursueMission`. `seen` is the state the turn began with.
pub fn check_order(
    state: &GameState,
    seen: &GameState,
    p: PlayerId,
    chapter: u8,
    route: u8,
    city: Option<CityId>,
    target: Option<CityId>,
) -> Result<(), String> {
    let slot = Slot::new(chapter, route).ok_or("No such mission")?;
    let mission = slot.mission(state.player(p).faction);
    if city.is_some() && matches!(targets::take(mission), Some((_, Aim::Forge, ..))) {
        let choices = targets::preview(&Reach::new(seen, p), mission)?;
        if !choices.iter().any(|t| Some(t.city) == target) {
            return Err("Choose a rival city with a Forge".into());
        }
    } else if target.is_some() {
        return Err("This order needs no target".into());
    }
    let Some(city) = city else {
        return if record(state, p, slot).is_some_and(|r| r.active) {
            Ok(())
        } else {
            Err("That mission is not under way".into())
        };
    };
    match locked(state, p, slot).or_else(|| blocker_seeing(state, &Reach::new(seen, p), slot, city))
    {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

/// Begin, move or stop a mission. The order has been checked. `seen` is the state the turn began
/// with, whose names the mission takes. `sight` is what the empire sees when
/// the order is only being planned, None when the turn resolves.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_order(
    state: &mut GameState,
    seen: &GameState,
    p: PlayerId,
    chapter: u8,
    route: u8,
    city: Option<CityId>,
    target: Option<CityId>,
    sight: Option<&BitSet>,
    events: &mut Vec<Event>,
) {
    let planning = sight.map(|v| (p, v));
    let slot = Slot::new(chapter, route).expect("checked");
    let (done, done_in) = record(state, p, slot).map_or((None, None), |r| {
        let here = || (r.city, r.city_name.clone());
        (
            r.done,
            r.done
                .and_then(|_| r.done_in.clone().or_else(|| Some(here()))),
        )
    });
    let was_hajj = crate::goals::hajj_active(state, p);
    let freed = auto::project_city(state, p, slot);
    let Some(city) = city else {
        stop(state, p, slot);
        if was_hajj && !crate::goals::hajj_active(state, p) {
            state.player_mut(p).hajj_last_paid.clear();
            events.push(Event::HajjEnded {
                player: p,
                completed: false,
            });
        }
        auto::release(state, freed, planning, events);
        return;
    };
    drop_great_deed(state, p, slot);
    let mission = slot.mission(state.player(p).faction);
    let mut fresh = record_with(state, &state.cities[&city], mission, &Reach::new(seen, p));
    if let Some(id) = target {
        fresh.targets.retain(|t| t.city == id);
    }
    fresh.done = done;
    fresh.done_in = done_in;
    let named = fresh.targets.clone();
    events.push(Event::MissionBegun {
        player: p,
        chapter,
        route,
        city,
        name: fresh.city_name.clone(),
        asks: fresh.demand.as_ref().map(|d| (d.payer, d.ask)),
    });
    let auto = fresh.auto;
    state.player_mut(p).missions.insert(slot.key(), fresh);
    let now_hajj = crate::goals::hajj_active(state, p);
    if was_hajj && mission.deeds.contains(&Deed::GreatDeed) {
        events.push(Event::HajjEnded {
            player: p,
            completed: false,
        });
        if now_hajj {
            events.push(Event::HajjStarted { player: p });
        }
    } else if !was_hajj && now_hajj {
        events.push(Event::HajjStarted { player: p });
    }
    if sight.is_none() {
        for t in named {
            events.push(Event::MissionTarget {
                player: p,
                chapter,
                route,
                city: Some(t.city),
                name: t.name,
                owner: Some(t.owner),
                old: None,
                why: Retarget::Found,
            });
        }
    }
    auto::release(state, freed, planning, events);
    if auto {
        auto::take_up(state, p, slot, sight, events);
    }
}

/// Work toward a great deed that is not done starts over with its mission.
fn drop_great_deed(state: &mut GameState, p: PlayerId, slot: Slot) {
    let player = state.player_mut(p);
    let mut work = GreatDeedWork {
        tomb_work: player.tomb_work,
        tomb_turns: player.tomb_turns,
        hajj_turns: player.hajj_turns,
        veterans_retired: player.veterans_retired,
        faction_goal_done: player.faction_goal_done,
    };
    work.drop_for_slot(player.faction, slot);
    player.tomb_work = work.tomb_work;
    player.tomb_turns = work.tomb_turns;
    player.hajj_turns = work.hajj_turns;
    if work.hajj_turns == 0 {
        player.hajj_last_paid.clear();
    }
    player.veterans_retired = work.veterans_retired;
}

/// Give up work on a mission; one completed before stays completed.
fn stop(state: &mut GameState, p: PlayerId, slot: Slot) {
    drop_great_deed(state, p, slot);
    let player = state.player_mut(p);
    if let Some(r) = player.missions.get_mut(&slot.key()) {
        if r.done.is_none() {
            // The record itself answers the chapter choice until this point.
            if player.is_human {
                player.stopped_mission_chapter = player.stopped_mission_chapter.max(slot.chapter);
            }
            player.missions.remove(&slot.key());
        } else {
            r.active = false;
            r.scoring = false;
            r.ran = None;
            if let Some((city, name)) = r.done_in.take() {
                (r.city, r.city_name) = (city, name);
            }
        }
    }
}

/// A mission is done, so its city can no longer build the other world wonders it had planned for
/// it. They leave its queue. Production already in the one under construction goes to what the
/// city builds next, as it can finish nothing there. `events` are the turn's so far: a wonder
/// started and dropped in one turn was never news.
fn drop_wonders(
    state: &mut GameState,
    p: PlayerId,
    city: CityId,
    events: &mut Vec<Event>,
    started: &mut Vec<Event>,
) {
    let Some(c) = state.cities.get(&city).filter(|c| c.owner == p) else {
        return;
    };
    let dropped: Vec<(ProductionItem, BuildingKind)> = c
        .producing
        .iter()
        .chain(&c.production_queue)
        .filter_map(|item| match item {
            ProductionItem::Wonder { building, .. } if data::is_great_work(*building) => {
                wonder_blocker(state, p, city, *building).map(|_| (*item, *building))
            }
            _ => None,
        })
        .collect();
    if dropped.is_empty() {
        return;
    }
    let gone = |item: &ProductionItem| dropped.iter().any(|(x, _)| x == item);
    events.retain(|e| {
        !matches!(e, Event::MegaprojectStarted { city: c, building, .. }
            if *c == city && dropped.iter().any(|(_, b)| b == building))
    });
    let faction = state.player(p).faction;
    let mut names: Vec<_> = dropped
        .iter()
        .map(|(_, b)| data::building_name_for(faction, *b).to_string())
        .collect();
    let last = names.pop().expect("one at least");
    let list = if names.is_empty() {
        last
    } else {
        format!("{} and {last}", names.join(", "))
    };
    let c = state.cities.get_mut(&city).expect("looked up above");
    started.push(Event::OrderFailed {
        player: p,
        reason: format!("{} skipped queued {list}: the mission is done", c.name),
    });
    c.production_queue.retain(|item| !gone(item));
    if c.producing.as_ref().is_some_and(gone) {
        c.forfeit_purchase();
        c.producing = None;
        c.governor_pick = None;
        rules::cities::advance_queue_with_planning(state, city, None, started);
    }
}

/// The units an empire has standing in or next to a city, that `test` accepts.
fn units_at(
    state: &GameState,
    p: PlayerId,
    c: &City,
    test: impl Fn(&crate::state::Unit) -> bool,
) -> i32 {
    state
        .units_of(p)
        .filter(|u| rules::is_military(u.kind) && u.pos.distance(c.pos) <= 1 && test(u))
        .count() as i32
}

/// Progress of deed `index` of a mission recorded as `r`. `sight` limits what blocks a road to
/// what the empire sees; None reads the true board (turn resolution).
fn progress(
    state: &GameState,
    p: PlayerId,
    r: &MissionRecord,
    index: usize,
    deed: Deed,
    sight: Option<&BitSet>,
) -> DeedProgress {
    progress_for_slot(state, p, None, r, index, deed, sight)
}

fn progress_for_slot(
    state: &GameState,
    p: PlayerId,
    slot: Option<Slot>,
    r: &MissionRecord,
    index: usize,
    deed: Deed,
    sight: Option<&BitSet>,
) -> DeedProgress {
    let of = DeedProgress::of;
    let counted = r.counts.get(index).copied().unwrap_or(0) as i32;
    let Some(c) = state
        .cities
        .get(&r.city)
        .filter(|c| crate::limited_wars::owns(state, p, c))
    else {
        return of(0, 1);
    };
    match deed {
        Deed::Grow(n) => {
            let grown = of((c.population - r.base_population).max(counted), n);
            DeedProgress {
                total: (!grown.done).then_some((c.population, r.base_population.saturating_add(n))),
                ..grown
            }
        }
        Deed::Build(b) => of(i32::from(data::has_building(&c.buildings, b)), 1),
        Deed::Fortify(n) => {
            let need = 1 + i32::from(n);
            let have = if c.walls_complete() {
                if c.has_constantinople_walls() {
                    need
                } else {
                    1 + i32::from(c.walls_upgrades)
                }
            } else {
                0
            };
            of(have, need)
        }
        // Joined once, it stays done when another city becomes the home; see `count`.
        Deed::Road => {
            let kept =
                counted != 0 && home(state, p).is_none_or(|h| road_mark(h) != counted as u32);
            of(i32::from(kept || joined_home(state, p, c, sight)), 1)
        }
        Deed::Garrison { units, turns } => DeedProgress {
            now: Some((units_at(state, p, c, |_| true), units)),
            ..of(counted, turns as i32)
        },
        Deed::Muster { units, .. } => of(counted, units),
        Deed::Veterans { level, units } => {
            let off = state.setup.rule_experiments.faction_rules_off;
            let faction = state.player(p).faction;
            of(
                units_at(state, p, c, |u| {
                    rules::promotion::level_for_rules(off, faction, u.xp) >= level
                }),
                units,
            )
        }
        Deed::Peace(turns) => of(counted, turns as i32),
        Deed::Friends(n) => of(friends(state, p), n.min(rival_teams(state, p)).max(1)),
        Deed::Found(n) | Deed::Work(_, n) | Deed::Buy(n) => of(counted, n as i32),
        // How far it is stands in `MissionView::demand`.
        Deed::Concession(_) => {
            let done = r.demand.as_ref().is_some_and(|d| d.done);
            let step = r.demand.as_ref().filter(|d| !d.done).map_or(0, |d| {
                i32::from(!demand::held(state, p, slot, d).0.is_empty())
            });
            DeedProgress {
                total: (!done).then_some((step, 2)),
                ..of(i32::from(done), 1)
            }
        }
        // How far each city is stands beside its name (`MissionView::targets`).
        Deed::Take { cities, terms, .. } => {
            let taken = of(
                (r.targets.iter().filter(|t| t.done).count() as i32).min(cities.into()),
                cities.into(),
            );
            let total = if taken.done || cities != 1 {
                None
            } else {
                match terms {
                    Terms::Taken => None,
                    Terms::Hold(n) if n > 1 => {
                        let held = r
                            .targets
                            .iter()
                            .filter_map(|t| t.taken.map(|since| state.turn.saturating_sub(since)))
                            .max()
                            .unwrap_or(0);
                        Some(((held as i32).min(n as i32 - 1), n as i32))
                    }
                    Terms::Hold(_) => None,
                    Terms::Keep | Terms::Return => {
                        let step = i32::from(r.targets.iter().any(|t| t.taken.is_some()));
                        Some((step, 2))
                    }
                    Terms::Triumph => {
                        let step = r
                            .targets
                            .iter()
                            .filter(|t| t.taken.is_some())
                            .map(|t| {
                                let foe = state.player(t.owner).alive && state.at_war(p, t.owner);
                                if foe { 1 } else { 2 }
                            })
                            .max()
                            .unwrap_or(0);
                        Some((step, 3))
                    }
                }
            };
            DeedProgress { total, ..taken }
        }
        Deed::Ring(n) => {
            let closed = r.targets.iter().any(|t| t.ringed);
            let (have, need) = targets::ring_now(state, p, r, n);
            DeedProgress {
                done: closed,
                ..of(if closed { need } else { have.min(need - 1) }, need)
            }
        }
        Deed::Rout { units, .. } => of(counted, units as i32),
        Deed::Encamp { units, turns } => DeedProgress {
            now: Some((units_encamped(state, p), units)),
            ..of(counted, turns as i32)
        },
        Deed::Tribute(n) | Deed::Subsidy(n) => of(counted, n),
        Deed::Voyage(_) => of(counted, 2),
        Deed::Tour(n) => of(counted, n + 1),
        Deed::Link(n) => of(
            crate::limited_wars::owned_cities(state, p)
                .filter(|o| o.id != c.id && joined(state, p, c.pos, o.pos, sight))
                .count() as i32,
            n,
        ),
        Deed::Raid(n) | Deed::Raze(n) => of(counted, n as i32),
        Deed::Gift(n) => of(counted, n),
        Deed::Abroad { units, turns } => DeedProgress {
            now: Some((units_abroad(state, p), units)),
            ..of(counted, turns as i32)
        },
        Deed::Treasury(n) => {
            let now = saved(state, p, r);
            DeedProgress {
                saved: (now < counted).then_some(now),
                ..of(now.max(counted), n)
            }
        }
        Deed::Improve(kind, n) => of(
            state
                .map
                .tiles
                .iter()
                .filter(|t| {
                    t.city == Some(c.id)
                        && t.improved
                        && !t.pillaged
                        && improvements::tile_kind(state, t) == Some(kind)
                })
                .count() as i32,
            n,
        ),
        // While the Celts hire their soldiers, one hire stands in for Raise the Warbands.
        Deed::GreatDeed if crate::hire::on(state, p) => of(counted, 1),
        Deed::GreatDeed => {
            let met = goals::met(state, p);
            DeedProgress {
                total: if met {
                    None
                } else {
                    great_deed_total(state, p)
                },
                ..of(i32::from(met), 1)
            }
        }
        Deed::Wonder(which) => of(i32::from(wonder_stands(state, p, c, which)), 1),
    }
}

/// How far the great deed is, for one that counts something. A Colonia's meter is a veteran's level,
/// which is not the deed, and the rest are only built or not. A tomb that stands in lost hands is
/// retaken, not built again, so it has no turns to count (`PlayerView::royal_tombs` names its city).
fn great_deed_total(state: &GameState, p: PlayerId) -> Option<(i32, i32)> {
    use goals::GoalRule::{Factories, Hajj, Hoard, ImperialGranaries, Retire, Tomb, Wild};
    if !matches!(
        goals::rule(state, p),
        Hoard | ImperialGranaries | Factories | Wild | Retire | Tomb | Hajj
    ) || goals::tomb_city(state, p).is_some()
    {
        return None;
    }
    goals::view(state, p).map(|v| (v.value, v.target))
}

/// Gold in the treasury above what was there when the mission began.
fn saved(state: &GameState, p: PlayerId, r: &MissionRecord) -> i32 {
    state.player(p).gold.saturating_sub(r.base_gold)
}

/// Gold the empire did not earn (a prize, a deal, Gold per turn from a deal) does not fill a hoard: every hoard under way
/// starts that much higher.
pub(crate) fn unearned(state: &mut GameState, p: PlayerId, amount: i32) {
    for r in state.player_mut(p).missions.values_mut() {
        if r.active {
            r.base_gold = r.base_gold.saturating_add(amount);
        }
    }
}

/// Each mission under way remembers the project its city runs this turn. Called when the cities'
/// yields are fixed, before any of them can finish a build and turn to a project.
pub(crate) fn note_projects(state: &mut GameState) {
    let cities = &state.cities;
    for p in &mut state.players {
        for r in p.missions.values_mut().filter(|r| r.active) {
            r.ran = cities
                .get(&r.city)
                .filter(|c| c.owner == p.id && c.resistance == 0)
                .and_then(|c| match c.producing {
                    Some(ProductionItem::Project { project }) => Some(project),
                    _ => None,
                });
        }
    }
}

/// Whether a world wonder `p` built, `which` or any, stands on the land of `city`.
fn wonder_stands(state: &GameState, p: PlayerId, city: &City, which: Option<BuildingKind>) -> bool {
    (city
        .pos
        .within_iter(crate::capital_supply::reach_of(state, city)))
    .any(|h| {
        (state.map.get(h).and_then(|t| t.landmark)).is_some_and(|l| {
            l.of == p
                && l.city == city.id
                && data::is_great_work(l.building)
                && which.is_none_or(|b| b == l.building)
        })
    })
}

/// Why `city` cannot build the world wonder `building`: a mission must ask for it there.
pub fn wonder_blocker(
    state: &GameState,
    p: PlayerId,
    city: CityId,
    building: BuildingKind,
) -> Option<String> {
    let faction = state.player(p).faction;
    wonder_verdict(faction, building, |slot| {
        record(state, p, slot).filter(|r| r.active).map(|r| r.city) == Some(city)
    })
}

/// Static eligibility for technology cards and starting technology grants.
pub(crate) fn wonder_slots(faction: Faction, building: BuildingKind) -> impl Iterator<Item = Slot> {
    Slot::all().filter(move |slot| {
        slot.mission(faction)
            .deeds
            .iter()
            .any(|d| matches!(d, Deed::Wonder(which) if which.is_none_or(|b| b == building)))
    })
}

/// `wonder_blocker` over any source of what is under way in the city (`legatum_client` projects
/// its own).
pub fn wonder_verdict(
    faction: Faction,
    building: BuildingKind,
    mut under_way_here: impl FnMut(Slot) -> bool,
) -> Option<String> {
    let mut asked = None;
    for slot in wonder_slots(faction, building) {
        if under_way_here(slot) {
            return None;
        }
        asked = Some(slot.mission(faction).name);
    }
    Some(match asked {
        Some(name) => format!("Begin the mission “{name}” in this city first"),
        None => "None of your missions asks for this wonder".into(),
    })
}

/// Whether a road joins `c` to the empire's home. The home itself needs none.
fn joined_home(state: &GameState, p: PlayerId, c: &City, sight: Option<&BitSet>) -> bool {
    home(state, p).is_some_and(|h| h.id == c.id || joined(state, p, c.pos, h.pos, sight))
}

/// How `Deed::Road` counts the home its city was joined to: never 0.
fn road_mark(home: &City) -> u32 {
    home.id.0.saturating_add(1)
}

fn joined(state: &GameState, p: PlayerId, a: Hex, b: Hex, sight: Option<&BitSet>) -> bool {
    let link = match sight {
        Some(v) => roads::connected_unblocked_visible(state, p, a, b, v),
        None => roads::connected_unblocked(state, p, a, b),
    };
    matches!(link, roads::RoadLinkStatus::Connected { .. })
}

/// Military units of `p` on land of another team it has Open Borders or an Alliance with.
fn units_abroad(state: &GameState, p: PlayerId) -> i32 {
    state
        .units_of(p)
        .filter(|u| {
            rules::is_military(u.kind)
                && state.map.get(u.pos).and_then(|t| t.owner).is_some_and(|o| {
                    !o.is_barbarian()
                        && !state.same_team(o, p)
                        && (state.borders_open(p, o) || state.allied(p, o))
                })
        })
        .count() as i32
}

/// Military units of `p` on land of empires it is at War with.
fn units_encamped(state: &GameState, p: PlayerId) -> i32 {
    state
        .units_of(p)
        .filter(|u| rules::is_military(u.kind) && on_enemy_land(state, p, u.pos))
        .count() as i32
}

fn on_enemy_land(state: &GameState, p: PlayerId, at: Hex) -> bool {
    state
        .map
        .get(at)
        .and_then(|t| t.owner)
        .is_some_and(|o| !o.is_barbarian() && state.at_war(p, o))
}

/// Gold a rival paid at once in a treaty that ended a War. Called as it is paid: the treaties
/// take effect after missions are counted.
pub(crate) fn tribute(state: &mut GameState, to: PlayerId, amount: i32) {
    let faction = state.player(to).faction;
    for slot in Slot::all() {
        let deeds = slot.mission(faction).deeds;
        let Some(i) = deeds.iter().position(|d| matches!(d, Deed::Tribute(_))) else {
            continue;
        };
        let missions = &mut state.player_mut(to).missions;
        if let Some(r) = missions.get_mut(&slot.key()).filter(|r| r.active) {
            r.counts.resize(deeds.len(), 0);
            r.counts[i] = r.counts[i].saturating_add(amount.max(0) as u32);
        }
    }
}

/// Other teams still in the game: nobody can befriend more than these.
fn rival_teams(state: &GameState, p: PlayerId) -> i32 {
    let team = state.team_of(p);
    let teams: BTreeSet<TeamId> = state
        .players
        .iter()
        .filter(|q| q.alive && q.team != team)
        .map(|q| q.team)
        .collect();
    teams.len() as i32
}

/// Other living teams with Open Borders or an Alliance with `p`'s.
fn friends(state: &GameState, p: PlayerId) -> i32 {
    let team = state.team_of(p);
    let allies = diplomacy::allied_teams(state, team);
    let mut teams: BTreeSet<TeamId> = allies.into_iter().collect();
    for q in state.players.iter().filter(|q| q.alive && q.team != team) {
        if state.borders_open(p, q.id) {
            teams.insert(q.team);
        }
    }
    teams.retain(|t| state.team_alive(*t));
    teams.len() as i32
}

fn at_war_with_anyone(state: &GameState, p: PlayerId) -> bool {
    state
        .players
        .iter()
        .any(|q| q.alive && !state.same_team(p, q.id) && state.at_war(p, q.id))
}

/// Whether the people's own great deed (`goals`) can be worked on now: only while a mission that
/// asks for it is under way.
pub fn great_deed_open(state: &GameState, p: PlayerId) -> bool {
    great_deed_city(state, p).is_some()
}

/// The city where `p`'s active `GreatDeed` mission is under way, if any.
pub fn great_deed_city(state: &GameState, p: PlayerId) -> Option<CityId> {
    if p.is_barbarian() {
        return None;
    }
    let faction = state.player(p).faction;
    Slot::all().find_map(|s| {
        s.has_great_deed(faction)
            .then(|| record(state, p, s).filter(|r| r.active).map(|r| r.city))
            .flatten()
    })
}

/// `great_deed_open` for viewer `view.me`.
pub fn great_deed_allowed(view: &crate::view::PlayerView, faction: Faction) -> bool {
    view.missions.iter().any(|m| {
        m.player == view.me
            && m.status == Status::Active
            && Slot::new(m.chapter, m.route).is_some_and(|s| s.has_great_deed(faction))
    })
}

/// Why the building behind a people's great deed cannot be built now.
pub fn great_deed_blocker(state: &GameState, p: PlayerId) -> Option<String> {
    if great_deed_open(state, p) {
        return None;
    }
    let faction = state.player(p).faction;
    Some(match Slot::all().find(|s| s.has_great_deed(faction)) {
        Some(s) => format!("Begin the mission “{}” first", s.mission(faction).name),
        None => "None of your missions asks for this".into(),
    })
}

fn owned(state: &GameState, p: PlayerId, city: CityId) -> bool {
    (state.cities.get(&city)).is_some_and(|c| crate::limited_wars::owns(state, p, c))
}

/// Whether the city this mission was first done in is back, so there is no need to do it again.
fn recovered(state: &GameState, p: PlayerId, r: &MissionRecord) -> bool {
    (r.done_in.as_ref()).is_some_and(|(city, _)| owned(state, p, *city))
}

/// Whether a mission under way goes on at the end of this turn, as far as its own cities decide it.
fn goes_on(state: &GameState, p: PlayerId, r: &MissionRecord) -> bool {
    r.active && owned(state, p, r.city) && !recovered(state, p, r)
}

pub(crate) fn can_burn(state: &GameState, c: &City) -> bool {
    let p = c.owner;
    let legal = crate::limited_wars::legal_owner(state, c);
    !c.original_capital
        && !legal.is_barbarian()
        && !state.same_team(p, legal)
        && (c.founder.is_barbarian() || !state.same_team(p, c.founder))
        && state.at_war(p, legal)
}

/// Called for each actual loss before diplomacy, including the last population.
pub(crate) fn note_fire(state: &mut GameState, city: CityId) {
    let c = &state.cities[&city];
    let p = c.owner;
    if !can_burn(state, c) {
        return;
    }
    let last = c.population == 1;
    let player = state.player_mut(p);
    for slot in Slot::all() {
        let Some(r) = player.missions.get_mut(&slot.key()).filter(|r| r.active) else {
            continue;
        };
        let Some(i) = slot
            .mission(player.faction)
            .deeds
            .iter()
            .position(|d| matches!(d, Deed::Raze(_)))
        else {
            continue;
        };
        let losses = r.fires.entry(city).or_default();
        *losses = losses.saturating_add(1);
        if last {
            r.counts.resize(slot.mission(player.faction).deeds.len(), 0);
            r.counts[i] = r.counts[i].saturating_add(*losses);
            r.fires.remove(&city);
        }
        break;
    }
}

/// End of turn: count, complete and update missions after changes in ownership.
pub(crate) fn update(state: &mut GameState, events: &mut Vec<Event>) {
    let players: Vec<(PlayerId, Faction)> = state
        .players
        .iter()
        .filter(|p| !p.missions.is_empty())
        .map(|p| (p.id, p.faction))
        .collect();
    let mut news = Vec::new();
    // What the cities start below. Kept apart from `events`, which `count` has read by then.
    let mut started = Vec::new();
    let mut running = BTreeSet::new();
    for (p, faction) in players {
        let counted = demand::follow(state, p, events);
        let claims = rout_claims(state, p, faction, events);
        for slot in Slot::all() {
            let Some(r) = record(state, p, slot) else {
                continue;
            };
            if r.active && recovered(state, p, r) {
                let (city, freed) = (r.city, auto::project_city(state, p, slot));
                stop(state, p, slot);
                auto::release(state, freed, None, &mut started);
                drop_wonders(state, p, city, events, &mut started);
            }
            let mut r = record(state, p, slot).expect("still there").clone();
            let freed = auto::project_city(state, p, slot);
            let owned = owned(state, p, r.city);
            // The city of a mission done this turn.
            let mut done = None;
            if r.active {
                if !owned {
                    news.push(Event::MissionLost {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        name: r.city_name.clone(),
                        vp: 0,
                    });
                    stop(state, p, slot);
                    continue;
                }
                let mission = slot.mission(faction);
                r.fires.retain(|city, _| {
                    state
                        .cities
                        .get(city)
                        .is_some_and(|c| c.owner == p && can_burn(state, c))
                });
                let own_kills: Vec<Event> = events
                    .iter()
                    .filter(|e| {
                        !matches!(e, Event::UnitDestroyed { unit, .. }
                            if claims.get(unit).is_some_and(|by| *by != slot))
                    })
                    .cloned()
                    .collect();
                let seen = if claims.is_empty() {
                    &*events
                } else {
                    &own_kills
                };
                count(state, p, &mut r, mission, seen);
                let before: Vec<CityId> = r
                    .targets
                    .iter()
                    .filter(|t| t.done)
                    .map(|t| t.city)
                    .collect();
                let spent = demand::spent(&counted, slot, mission);
                let lost = targets::tend(state, p, &mut r, mission, events, &spent);
                // Written down at once, so moving the mission cannot name the same city again.
                for t in &r.targets {
                    if t.done && !before.contains(&t.city) {
                        let war = targets::war_with(state, p, t.owner);
                        state.player_mut(p).mission_cities.insert(t.city, war);
                    }
                }
                let off = r
                    .demand
                    .as_ref()
                    .and_then(|d| demand::impossible(state, p, d).map(|why| (d.payer, why)));
                if off.is_some() || targets::short(&r, mission) {
                    news.push(Event::MissionCancelled {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        lost: lost.into_iter().map(|(t, why)| (t.name, why)).collect(),
                        payer: off,
                    });
                    stop(state, p, slot);
                    auto::release(state, freed, None, &mut started);
                    continue;
                }
                for (t, why) in lost {
                    news.push(Event::MissionTarget {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        city: None,
                        name: String::new(),
                        owner: None,
                        old: Some(t.name),
                        why,
                    });
                }
                // Said once each time the way closes. An AI empire reads it from its view.
                if state.player(p).is_human {
                    let reach = Reach::new(state, p);
                    let cut = targets::cut_off(&reach, &r, mission)
                        || (r.demand.as_ref()).is_some_and(|d| demand::cut_off(&reach, slot, d));
                    if cut && !r.cut_off {
                        news.push(Event::MissionCutOff {
                            player: p,
                            chapter: slot.chapter,
                            route: slot.route,
                        });
                    }
                    r.cut_off = cut;
                }
                // Never on the turn it begins: a rival gets to see it under way.
                let complete = r.started < state.turn
                    && mission
                        .deeds
                        .iter()
                        .enumerate()
                        .all(|(i, d)| progress(state, p, &r, i, *d, None).done);
                if complete {
                    done = Some(r.city);
                    let again = r.done.is_some();
                    // A great deed that stands in a city of its own is what rivals march on.
                    if mission.deeds.contains(&Deed::GreatDeed)
                        && let Some(c) = goals::standing_city(state, p)
                    {
                        (r.city, r.city_name) = (c.id, c.name.clone());
                    }
                    r.done.get_or_insert(state.turn);
                    r.active = false;
                    r.scoring = true;
                    r.counts.clear();
                    r.fires.clear();
                    r.targets.clear();
                    r.demand = None;
                    r.cut_off = false;
                    r.travellers.clear();
                    r.gifts.clear();
                    r.done_in = None;
                    let prize = (!again).then(|| award(state, p, r.city, mission.prize));
                    news.push(Event::MissionCompleted {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        city: r.city,
                        name: r.city_name.clone(),
                        vp: slot.vp(),
                        again,
                        prize,
                    });
                }
            } else if slot.held() && r.done.is_some() && r.scoring != owned {
                r.scoring = owned;
                news.push(if owned {
                    Event::MissionCompleted {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        city: r.city,
                        name: r.city_name.clone(),
                        vp: slot.vp(),
                        again: true,
                        prize: None,
                    }
                } else {
                    Event::MissionLost {
                        player: p,
                        chapter: slot.chapter,
                        route: slot.route,
                        name: r.city_name.clone(),
                        vp: slot.vp(),
                    }
                });
            }
            let over = !r.active;
            state.player_mut(p).missions.insert(slot.key(), r);
            if over {
                auto::release(state, freed, None, &mut started);
                if let Some(city) = done {
                    drop_wonders(state, p, city, events, &mut started);
                }
            } else {
                running.extend(freed);
            }
        }
    }
    auto::tend(state, &running, &mut started);
    events.extend(started);
    // Mission prizes arrive after the road phase. Lay these roads once all
    // missions have been judged, so player order cannot affect their deeds.
    for event in &news {
        if let Event::MissionCompleted {
            city,
            prize:
                Some(Prize::Building {
                    building: BuildingKind::Roadworks,
                }),
            ..
        } = event
        {
            roads::extend_from(state, *city, true);
        }
    }
    events.extend(news);
}

/// What a prize costs to produce: the Gold given when it can't be handed over.
fn prize_price(faction: Faction, prize: Prize) -> i32 {
    match prize {
        Prize::Gold { amount } | Prize::Food { amount } => amount,
        Prize::Units { unit, count } => data::unit_stats_for(faction, unit).cost * i32::from(count),
        Prize::Building { building } => data::building_stats_for(faction, building).cost,
    }
}

/// Hand a prize over in `city` and return what was given: the prize, or its price in Gold when
/// the city has the building already or no tile near it can take the units. An empire that uses no
/// Gold gets Food for it (`rules::gold_as_food_target`). Gold stops at the treasury cap.
fn award(state: &mut GameState, p: PlayerId, city: CityId, prize: Prize) -> Prize {
    let faction = state.player(p).faction;
    let in_gold = |state: &mut GameState| {
        let price = prize_price(faction, prize);
        let at = state.cities[&city].pos;
        if let Some(reward) = rules::gold_as_food_target(state, p, at, price) {
            rules::credit_food_reward(state, reward);
            return Prize::Food {
                amount: reward.food,
            };
        }
        let player = state.player_mut(p);
        let before = player.gold;
        player.gold = crate::validation::credit_gold(before, price);
        let amount = player.gold - before;
        unearned(state, p, amount);
        Prize::Gold { amount }
    };
    match prize {
        Prize::Gold { .. } | Prize::Food { .. } => in_gold(state),
        Prize::Building { building } => {
            let c = state.cities.get_mut(&city).expect("the mission's city");
            if data::has_building(&c.buildings, building) {
                return in_gold(state);
            }
            crate::economy::install_building(c, building);
            prize
        }
        Prize::Units { unit, count } => {
            let center = state.cities[&city].pos;
            let mut tiles: Vec<Hex> = center
                .within_iter(2)
                .filter(|h| rules::cities::can_spawn_at(state, p, *h, unit))
                .collect();
            tiles.sort_by_key(|h| (h.distance(center), *h));
            if tiles.len() < usize::from(count) {
                return in_gold(state);
            }
            for h in &tiles[..usize::from(count)] {
                crate::game::spawn_unit(state, p, unit, *h);
            }
            prize
        }
    }
}

/// Whether `p` had a part this turn in fighting `unit`: a kill by somebody else is not its deed.
/// `by` asks for one of its units of that class; a city's own shot is of none.
fn fought(
    state: &GameState,
    events: &[Event],
    p: PlayerId,
    unit: UnitId,
    by: Option<UnitClass>,
) -> bool {
    // A unit that fell in the same fight is known by its own end.
    let kind = |id: UnitId| {
        state.units.get(&id).map(|u| u.kind).or_else(|| {
            events.iter().find_map(|e| match e {
                Event::UnitDestroyed {
                    unit, unit_kind, ..
                } if *unit == id => Some(*unit_kind),
                _ => None,
            })
        })
    };
    let ours = |id: Option<UnitId>| {
        by.is_none_or(|class| id.and_then(kind).and_then(data::unit_class) == Some(class))
    };
    events.iter().any(|e| match e {
        Event::Battle {
            attacker,
            attacker_owner,
            defender,
            air_strike,
            ..
        } => match defender {
            Defender::Unit {
                unit: hit, owner, ..
            } => {
                // An aircraft is not among the units on the map, so its class is read here.
                let struck = if *air_strike {
                    by.is_none_or(|class| class == UnitClass::Air)
                } else {
                    ours(attacker.unit())
                };
                (*attacker_owner == p && *hit == unit && struck)
                    || (*owner == p && *attacker == unit && ours(Some(*hit)))
            }
            Defender::City { owner, .. } => *owner == p && *attacker == unit && by.is_none(),
        },
        _ => false,
    })
}

/// The rival unit whose end `e` tells, if it counts for a `Rout` begun in `c`. Scouts never do.
fn routed(
    state: &GameState,
    events: &[Event],
    p: PlayerId,
    c: &City,
    e: &Event,
    by: Option<UnitClass>,
    place: Place,
) -> Option<UnitId> {
    let Event::UnitDestroyed {
        unit,
        owner,
        unit_kind,
        at,
        ..
    } = e
    else {
        return None;
    };
    let counts = !owner.is_barbarian()
        && !state.same_team(p, *owner)
        && *unit_kind != UnitKind::Scout
        && rules::is_military(*unit_kind)
        && placed(state, p, c, *owner, *at, place)
        && fought(state, events, p, *unit, by);
    counts.then_some(*unit)
}

/// One destroyed unit never pays for two missions: which mission each one counts for when two
/// under way ask for a `Rout`, the one begun first until it has enough.
fn rout_claims(
    state: &GameState,
    p: PlayerId,
    faction: Faction,
    events: &[Event],
) -> BTreeMap<UnitId, Slot> {
    let mut under_way: Vec<_> = Slot::all()
        .filter_map(|s| {
            let r = record(state, p, s).filter(|r| r.active)?;
            let deeds = s.mission(faction).deeds.iter().enumerate();
            let (i, units, by, place) = deeds.into_iter().find_map(|(i, d)| match *d {
                Deed::Rout { units, by, place } => Some((i, units, by, place)),
                _ => None,
            })?;
            let left = units.saturating_sub(r.counts.get(i).copied().unwrap_or(0));
            Some((r.started, s, state.cities.get(&r.city)?, left, by, place))
        })
        .collect();
    let mut claims = BTreeMap::new();
    if under_way.len() < 2 {
        return claims;
    }
    under_way.sort_by_key(|(started, slot, ..)| (*started, slot.key()));
    for e in events {
        for (_, slot, c, left, by, place) in &mut under_way {
            if *left > 0
                && let Some(unit) = routed(state, events, p, c, e, *by, *place)
            {
                *left -= 1;
                claims.insert(unit, *slot);
                break;
            }
        }
    }
    claims
}

/// Whether a unit of `owner` destroyed `at` fell in the right place for a `Rout` begun in `c`.
fn placed(
    state: &GameState,
    p: PlayerId,
    c: &City,
    owner: PlayerId,
    at: Hex,
    place: Place,
) -> bool {
    let land = state.map.get(at).and_then(|t| t.owner);
    match place {
        Place::Anywhere => true,
        Place::Home => at.distance(c.pos) <= HOME_RANGE,
        // The War may have ended this very turn, so the dead unit's own land counts as it is.
        Place::TheirLand => {
            land.is_some_and(|o| state.same_team(o, owner)) || on_enemy_land(state, p, at)
        }
    }
}

/// Whether `to` was at War with an empire this turn while `p` is at Peace with both. A War that
/// ends the very turn the Gold arrives still counts.
fn fights_for_us(state: &GameState, p: PlayerId, to: PlayerId, events: &[Event]) -> bool {
    let ended = |q: PlayerId| {
        events.iter().any(|e| {
            matches!(e, Event::PeaceEstablished { relation }
                if relation.between(state.team_of(to), state.team_of(q)))
        })
    };
    !state.at_war(p, to)
        && state.players.iter().any(|q| {
            q.alive
                && !state.same_team(p, q.id)
                && !state.same_team(to, q.id)
                && (state.at_war(to, q.id) || ended(q.id))
                && !state.at_war(p, q.id)
        })
}

/// Follow the units that left the mission's city: `note` marks where each has been.
fn travel(
    state: &GameState,
    p: PlayerId,
    r: &mut MissionRecord,
    c: &City,
    note: impl Fn(&crate::state::Unit, &mut BTreeSet<CityId>),
) {
    r.travellers.retain(|u, _| state.units.contains_key(u));
    for u in state.units_of(p) {
        if u.pos.distance(c.pos) <= 1 {
            r.travellers.entry(u.id).or_default();
        }
        if let Some(been) = r.travellers.get_mut(&u.id) {
            note(u, been);
        }
    }
}

/// The most cities one traveller has been to (`stops` at most), and one more when it is back.
fn travelled(state: &GameState, r: &MissionRecord, c: &City, n: u32, stops: u32) -> u32 {
    let best = r.travellers.iter().map(|(u, been)| {
        let seen = been.len() as u32;
        let back = state.units[u].pos.distance(c.pos) <= 1;
        seen.min(stops) + u32::from(seen >= stops && back)
    });
    // The journey stays done once made.
    if n > stops {
        n
    } else {
        best.max().unwrap_or(0)
    }
}

/// A unit unlocked ahead of the empire's era counts too. The era is zero-based.
pub fn qualifies_for_muster(unit: UnitKind, class: UnitClass, era: u8) -> bool {
    data::unit_class(unit) == Some(class) && data::unit_era_tier(unit) >= era
}

/// Walk back from the present era. A free technology can fall between a purchase
/// and production, and ordinary research happens after both. EraEntered is one-based.
fn trained(
    state: &GameState,
    events: &[Event],
    p: PlayerId,
    city: CityId,
    class: UnitClass,
) -> u32 {
    let mut era = state.era_of(p);
    let mut total = 0;
    for event in events.iter().rev() {
        match *event {
            Event::EraEntered {
                player,
                era: entered,
                ..
            } if player == p => {
                era = entered.saturating_sub(2);
            }
            Event::ProductionCompleted {
                city: at,
                owner,
                item: item @ ProductionItem::Unit { unit },
            } if at == city && owner == p && qualifies_for_muster(unit, class, era) => {
                let rules = &state.setup.rule_experiments;
                total += crate::economy::units_made(rules, state.player(p).faction, item) as u32;
            }
            _ => {}
        }
    }
    total
}

/// Add this turn to the deeds that are counted. A run that has reached its target stays reached.
fn count(
    state: &GameState,
    p: PlayerId,
    r: &mut MissionRecord,
    mission: &Mission,
    events: &[Event],
) {
    let c = &state.cities[&r.city];
    // Treaties are made after every gift, and `diplomacy::move_deal_gold` keeps their Gold out of
    // the hoard itself.
    let treaties = events
        .iter()
        .position(|e| matches!(e, Event::ProposalAccepted { .. }))
        .unwrap_or(events.len());
    let gifts = &events[..treaties];
    // Gold a gift brought in was not earned, so the hoard starts that much higher.
    for e in gifts {
        if let Event::GoldGiven { to, amount, .. } = e
            && *to == p
        {
            r.base_gold = r.base_gold.saturating_add(*amount);
        }
    }
    r.counts.resize(mission.deeds.len(), 0);
    for (i, deed) in mission.deeds.iter().enumerate() {
        let n = r.counts[i];
        let run = |target: u32, holds: bool| match (n >= target, holds) {
            (true, _) => n,
            (false, true) => n + 1,
            (false, false) => 0,
        };
        let seen = |test: &dyn Fn(&Event) -> bool| events.iter().filter(|e| test(e)).count() as u32;
        r.counts[i] = match *deed {
            Deed::Garrison { units, turns } => run(turns, units_at(state, p, c, |_| true) >= units),
            Deed::Peace(turns) => run(turns, !at_war_with_anyone(state, p)),
            Deed::Abroad { units, turns } => run(turns, units_abroad(state, p) >= units),
            Deed::Rout { by, place, .. } => {
                n + seen(&|e| routed(state, events, p, c, e, by, place).is_some())
            }
            Deed::Encamp { units, turns } => run(turns, units_encamped(state, p) >= units),
            Deed::Voyage(tiles) => {
                travel(state, p, r, c, |u, been| {
                    if u.pos.distance(c.pos) >= tiles {
                        been.insert(c.id);
                    }
                });
                travelled(state, r, c, n, 1)
            }
            Deed::Tour(cities) => {
                travel(state, p, r, c, |u, been| {
                    let here = crate::limited_wars::owned_cities(state, p)
                        .find(|o| o.id != c.id && o.pos.distance(u.pos) <= 1);
                    been.extend(here.map(|o| o.id));
                });
                travelled(state, r, c, n, cities as u32)
            }
            Deed::Buy(_) => {
                n + seen(&|e| {
                    matches!(e, Event::CityBought { buyer, seller, .. }
                        if *buyer == p && !state.same_team(p, *seller))
                })
            }
            Deed::Raid(_) => {
                n + seen(&|e| matches!(e, Event::TilePillaged { raider, .. } if *raider == p))
            }
            Deed::GreatDeed if crate::hire::on(state, p) => {
                n + seen(&|e| matches!(e, Event::SoldierHired { player, .. } if *player == p))
            }
            // Two rivals who swap the same Gold have given nothing.
            Deed::Gift(_) | Deed::Subsidy(_) => {
                let team = state.team_of(p);
                let subsidy = matches!(deed, Deed::Subsidy(_));
                // Gold paid in a deal buys something, so it is no gift; Gold that comes back in
                // one still undoes a gift.
                for (i, e) in events.iter().enumerate() {
                    let Event::GoldGiven { from, to, amount } = e else {
                        continue;
                    };
                    if *from == p && i >= treaties {
                        continue;
                    }
                    let (giver, taker) = (state.team_of(*from), state.team_of(*to));
                    let (rival, change) = if *from == p && taker != team {
                        if subsidy && !fights_for_us(state, p, *to, events) {
                            continue;
                        }
                        (taker, *amount)
                    } else if taker == team && giver != team {
                        (giver, -*amount)
                    } else {
                        continue;
                    };
                    let net = r.gifts.entry(rival).or_insert(0);
                    *net = net.saturating_add(change);
                }
                r.gifts
                    .values()
                    .fold(0, |sum: u32, net| sum.saturating_add((*net).max(0) as u32))
            }
            Deed::Found(_) => {
                n + seen(&|e| matches!(e, Event::CityFounded { owner, .. } if *owner == p))
            }
            Deed::Treasury(need) => n.max(saved(state, p, r).clamp(0, need) as u32),
            // Trained or bought in this city: a prize or a unit from elsewhere is not.
            Deed::Muster { class, .. } => n + trained(state, events, p, r.city, class),
            // Once reached it stays, whatever hunger or a new Settler takes away.
            Deed::Grow(need) => {
                if c.population - r.base_population >= need {
                    need as u32
                } else {
                    n
                }
            }
            Deed::Work(project, _) => {
                let ran = r.ran.is_some_and(|ran| {
                    ran == project
                        || (ran == IndustryProject::Grow && project == IndustryProject::Food)
                });
                n + u32::from(ran)
            }
            // The home it is joined to. When the home moves, the road built to the old one still
            // counts; a road cut while the home stays does not.
            Deed::Road => match home(state, p).map(road_mark) {
                Some(mark) if joined_home(state, p, c, None) => mark,
                Some(mark) if mark == n => 0,
                _ => n,
            },
            _ => n,
        };
    }
    r.ran = None;
}

/// Whether some empire's finished mission scores only while it holds `city`.
pub(crate) fn scores_for_holding(state: &GameState, city: CityId) -> bool {
    state.players.iter().any(|p| {
        Slot::all().any(|slot| {
            slot.held() && record(state, p.id, slot).is_some_and(|r| r.scoring && r.city == city)
        })
    })
}

/// VP from missions, for `scoring::each_vp`.
pub(crate) fn each_vp(state: &GameState, p: PlayerId, mut add: impl FnMut(VpSource, u32)) {
    for slot in Slot::all() {
        if record(state, p, slot).is_some_and(|r| r.scoring) {
            add(
                VpSource::Mission {
                    chapter: slot.chapter,
                    route: slot.route,
                },
                slot.vp(),
            );
        }
    }
}

/// Sites with a shared forecast. A site with saved progress gets its own option.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionWonder {
    pub option: crate::view::ProductionOption,
    pub other_sites: Vec<crate::view::WonderPreview>,
}

/// What the people's own great deed would open if its mission began this turn, for a full view of a
/// mission some city can begin. A screen lays it over the view once the mission is ordered, so the
/// landmark or the action can be ordered with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeedPreview {
    pub chapter: u8,
    pub route: u8,
    pub actions: crate::rules::actions::ActionsView,
    /// Any city may build the landmark, not only the mission's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub builds: Vec<DeedBuild>,
}

/// A city's choices of the great deed's landmark, or what the landmark still needs there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeedBuild {
    pub city: CityId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<MissionWonder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<crate::view::UnavailableOption>,
}

/// The state with the great deed's mission begun, when a city of `p` can begin it now. Which city
/// makes no difference to what it opens.
pub(crate) fn with_great_deed(
    state: &GameState,
    p: PlayerId,
    missions: &[MissionView],
    visible: &BitSet,
) -> Option<(Slot, GameState)> {
    let (slot, city) = missions.iter().find_map(|m| {
        let slot = Slot::new(m.chapter, m.route)?;
        let opens = m.player == p
            && matches!(m.status, Status::Available | Status::Lost)
            && slot.has_great_deed(state.player(p).faction);
        // `deeds` also marks a city that only another mission of yours keeps busy.
        let city = opens.then(|| m.cities.iter().find(|c| !c.deeds.is_empty()))??;
        Some((slot, city.city))
    })?;
    let mut begun = state.clone();
    let (chapter, route, city) = (slot.chapter, slot.route, Some(city));
    apply_order(
        &mut begun,
        state,
        p,
        chapter,
        route,
        city,
        None,
        Some(visible),
        &mut Vec::new(),
    );
    Some((slot, begun))
}

/// One of the viewer's cities as a place for a mission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionCity {
    /// Choices if the player starts or moves this mission here, in full views only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wonders: Vec<MissionWonder>,
    pub city: CityId,
    /// Why it cannot begin here. Omitted when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// Where each deed would stand on the first turn. Also given when only another mission of
    /// yours stands in the way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deeds: Vec<DeedProgress>,
    /// What the city would build first for it, by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ProductionItem>,
    /// The rival cities the mission would name if it began here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetView>,
}

/// A mission as `PlayerView` shows it. The static part (names, history, rules) is
/// `text::catalog`. Rivals' missions list only what is under way or done, without progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionView {
    /// Index of the Muster deed and its current unit requirements, for its owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muster: Option<(usize, String)>,
    pub player: PlayerId,
    pub chapter: u8,
    pub route: u8,
    pub status: Status,
    /// Why it is locked, or why no city can begin it: too few rival cities near by to name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// Its city: always for your team, for a rival only where you have explored the city's tile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<CityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_name: Option<String>,
    /// The turn it began, or for a finished one the turn it was first done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u32>,
    /// Done once already. Its prize comes only the first time, so doing it again gives only VP.
    /// A rival's that is under way does not say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prize_given: bool,
    /// The use of this building in a later mission. Show only with an actual building payout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prize_use: Option<String>,
    /// The rival cities it names. Public, as far as you know the city and have met its owner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetView>,
    /// The payment it asks for, for a `Concession`: before it begins, what it would ask for now.
    /// Public once begun, to those who have met both empires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demand: Option<DemandView>,
    /// Your own units on its `Voyage` or `Tour`, with the cities each has been to since it left.
    /// A voyage notes the mission's own city once the unit is far enough out.
    /// A list, since a view inside a tagged request can't be read back with numbers as keys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub travellers: Vec<(UnitId, BTreeSet<CityId>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deeds: Vec<DeedProgress>,
    /// What its city builds next for it, by itself. Your own missions only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ProductionItem>,
    /// The city that counts as your capital while you have none (`home`), on your own missions
    /// whose rules speak of the capital.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stand_in: Option<CityId>,
    /// Your own cities, best placed first, for a mission you can begin or move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<MissionCity>,
}

/// Only the newest unlocked pair asks for a choice. Starting either answers for good.
/// A stopped mission has no record. All other starts are visible in the tree.
pub(crate) fn chapter_to_choose(
    player: &crate::state::Player,
    missions: &[MissionView],
) -> Option<u8> {
    if !player.is_human || !player.alive {
        return None;
    }
    let mut newest = 0;
    let mut started = player.stopped_mission_chapter;
    for m in missions
        .iter()
        .filter(|m| m.player == player.id && m.status != Status::Locked)
    {
        newest = newest.max(m.chapter);
        if m.status != Status::Available {
            started = started.max(m.chapter);
        }
    }
    (newest > started).then_some(newest)
}

pub fn views(state: &GameState, me: PlayerId, visible: &BitSet) -> Vec<MissionView> {
    let team = state.team_of(me);
    let reach = Reach::new(state, me);
    let mut out = Vec::new();
    for q in &state.players {
        let (own, ours) = (q.id == me, q.team == team);
        for slot in Slot::all() {
            let status = status(state, q.id, slot);
            let r = record(state, q.id, slot);
            if r.is_none() && !own {
                continue;
            }
            let mission = slot.mission(q.faction);
            let known_city = r.filter(|r| {
                ours || state.cities.get(&r.city).is_some_and(|c| {
                    state
                        .map
                        .index(c.pos)
                        .is_some_and(|i| state.player(me).explored.get(i))
                })
            });
            let deeds = match r {
                Some(r) if r.active && ours => mission
                    .deeds
                    .iter()
                    .enumerate()
                    .map(|(i, d)| {
                        progress_for_slot(state, q.id, Some(slot), r, i, *d, Some(visible))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let open = matches!(status, Status::Available | Status::Active | Status::Lost);
            out.push(MissionView {
                muster: if own && open {
                    text::muster(state, me, mission)
                } else {
                    None
                },
                player: q.id,
                chapter: slot.chapter,
                route: slot.route,
                status,
                blocker: match status {
                    Status::Locked => locked(state, q.id, slot),
                    // It names the same cities whichever city hosts it.
                    Status::Available | Status::Lost if own => {
                        let unpaid = demand::preview(&reach, mission).and_then(Result::err);
                        unpaid.or_else(|| targets::preview(&reach, mission).err())
                    }
                    _ => None,
                },
                city: known_city.map(|r| r.city),
                city_name: known_city.map(|r| r.city_name.clone()),
                since: r.map(|r| {
                    if r.active {
                        r.started
                    } else {
                        r.done.unwrap_or(r.started)
                    }
                }),
                prize_given: r.is_some_and(|r| r.done.is_some() && (ours || !r.active)),
                prize_use: r
                    .filter(|r| own && r.scoring && r.done == state.turn.checked_sub(1))
                    .and_then(|r| text::prize_use(state, me, slot, r.city, visible)),
                next: r
                    .filter(|r| own && r.active && r.auto)
                    .and_then(|r| auto::next_item(state, q.id, r, mission, Some(visible), &[])),
                targets: r
                    .filter(|r| r.active)
                    .and_then(|r| {
                        let (_, aim, _, _) = targets::take(mission)?;
                        Some(targets::views(
                            state,
                            me,
                            q.id,
                            aim,
                            &r.targets,
                            own.then_some(&reach),
                        ))
                    })
                    .unwrap_or_default(),
                demand: match r.filter(|r| r.active) {
                    Some(r) => (r.demand.as_ref()).and_then(|d| {
                        demand::view(state, me, q.id, Some(slot), d, own.then_some(&reach))
                    }),
                    None if own && open => demand::preview_view(&reach, mission),
                    None => None,
                },
                travellers: r
                    .filter(|r| own && r.active)
                    .map(|r| r.travellers.clone().into_iter().collect())
                    .unwrap_or_default(),
                deeds,
                stand_in: own.then(|| stand_in(state, me, mission)).flatten(),
                cities: if own && open {
                    host_cities(&reach, slot, mission, visible)
                } else {
                    Vec::new()
                },
            });
        }
    }
    out
}

/// Every city of `p` with its reason or its starting progress: those that can host it first,
/// then by how much is already in place.
fn host_cities(reach: &Reach, slot: Slot, mission: &Mission, visible: &BitSet) -> Vec<MissionCity> {
    let (state, p) = (reach.state, reach.p);
    let mut out: Vec<(i32, MissionCity)> = state
        .cities_of(p)
        .map(|c| {
            let blocker = blocker_seeing(state, reach, slot, c.id);
            let mut next = None;
            let mut targets = Vec::new();
            // Another mission in the way does not hide where the deeds stand: stopping that one
            // this turn frees the city.
            let here = record(state, p, slot).is_some_and(|r| r.active && r.city == c.id);
            let fits = blocker.is_none()
                || (!here
                    && !crate::limited_wars::is_occupied(state, c)
                    && unfit_seeing(state, reach, slot, c).is_none()
                    && move_blocker(state, reach, slot, c).is_none());
            let deeds: Vec<DeedProgress> = if fits {
                let fresh = record_with(state, c, mission, reach);
                if let Some((_, aim, _, _)) = targets::take(mission) {
                    targets = targets::views(state, p, p, aim, &fresh.targets, Some(reach));
                }
                if fresh.auto {
                    next = auto::next_item(state, p, &fresh, mission, Some(visible), &[]);
                }
                mission
                    .deeds
                    .iter()
                    .enumerate()
                    .map(|(i, d)| {
                        let mut at =
                            progress_for_slot(state, p, Some(slot), &fresh, i, *d, Some(visible));
                        // Moving here starts the tomb or the veterans over (`drop_great_deed`).
                        if *d == Deed::GreatDeed
                            && matches!(
                                goals::rule(state, p),
                                goals::GoalRule::Tomb | goals::GoalRule::Retire
                            )
                        {
                            at.total = at.total.map(|(_, need)| (0, need));
                        }
                        at
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let ready = deeds
                .iter()
                .map(|d| (d.have.min(d.need) * 100) / d.need.max(1))
                .sum::<i32>();
            let rank = if blocker.is_some() { -1 } else { ready };
            (
                rank,
                MissionCity {
                    wonders: Vec::new(),
                    city: c.id,
                    blocker,
                    deeds,
                    next,
                    targets,
                },
            )
        })
        .collect();
    out.sort_by_key(|(rank, c)| (-*rank, c.city));
    out.into_iter().map(|(_, c)| c).collect()
}

#[cfg(test)]
mod tests;
