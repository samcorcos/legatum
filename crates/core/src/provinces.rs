//! Provinces (#4107): an empire runs its first five cities by hand. Every later city joins a
//! province, a group of up to five neighbouring cities whose governor develops them (`governor`).
//! Once an empire has a province, the player may also give those five to provinces, and take
//! cities back (#4846, #5373).
//!
//! Each empire's hand-run cities and provinces are two lists on `Player`. `reconcile` brings them
//! up to date with who holds which city, so founding, capture, purchase, settlement, Peace and
//! destruction need no hooks of their own.

use crate::economy;
use crate::events::Event;
use crate::hex::Hex;
use crate::orders::Order;
use crate::state::{City, GameState, Player};
use crate::types::*;
use crate::{governor, limited_wars};
use serde::{Deserialize, Serialize};

/// The most cities an empire runs by hand: its first five, until it gives one away.
pub const HAND_RUN_CITIES: usize = 5;
/// The most cities one province holds.
pub const PROVINCE_CITIES: usize = 5;
/// A new city joins a province with a city this near, in hexes.
pub const JOIN_RANGE: i32 = 6;
/// What the governor picks is built this much faster, in percent.
pub const GOVERNOR_BOOST_PERCENT: i32 = 10;

/// What a province's governor puts first (`Order::SetProvinceFocus`). It never excludes the rest.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum ProvinceFocus {
    #[default]
    Balanced,
    Food,
    Industry,
    Gold,
    Science,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Province {
    /// Unique within its empire and never reused.
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub focus: ProvinceFocus,
    /// Sorted, never empty after `reconcile`.
    pub cities: Vec<CityId>,
}

/// One empire's hand-run cities and provinces (`Player::provinces`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Provinces {
    /// At most `HAND_RUN_CITIES`. A city an enemy took stays here until the war is settled, so its
    /// place is kept for its return.
    pub hand_run: Vec<CityId>,
    pub provinces: Vec<Province>,
    pub next_id: u32,
    /// A hand-run city was lost for good and the player has not answered the offer to replace it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub offer: bool,
}

impl Provinces {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn of(&self, city: CityId) -> Option<&Province> {
        self.provinces.iter().find(|p| p.cities.contains(&city))
    }

    /// The nearest province with room for a city at `pos` (ties: the older province).
    fn joining(&self, pos: Hex, at: impl Fn(CityId) -> Option<Hex>) -> Option<u32> {
        self.provinces
            .iter()
            .filter(|p| p.cities.len() < PROVINCE_CITIES)
            .filter_map(|p| {
                let near = p.cities.iter().filter_map(|c| at(*c));
                let d = near.map(|c| c.distance(pos)).min()?;
                (d <= JOIN_RANGE).then_some((d, p.id))
            })
            .min()
            .map(|(_, id)| id)
    }
}

/// Where a city founded at some tile would go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Joins {
    /// One of the cities run by hand.
    HandRun,
    Province {
        id: u32,
        name: String,
    },
    /// `name` is None when the province will be named after the new city.
    NewProvince {
        name: Option<String>,
    },
}

/// The owner's view of their own provinces (`PlayerView::provinces`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProvincesView {
    pub hand_run: Vec<CityId>,
    pub provinces: Vec<Province>,
    /// The name the next new province takes, None when the list has run out.
    pub next_name: Option<String>,
    /// Bordering province cities offered by the post-loss card, largest first. Empty when no
    /// offer is pending; any province city can still be taken in its own panel.
    pub replacements: Vec<CityId>,
    /// Ask the player about `replacements` now. After a no, any province city can still be taken
    /// in its own panel.
    pub offer: bool,
    /// Once the empire has formed a province: any hand-run city may join a province, and any
    /// province city may fill an empty hand-run place, bordering or not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free_choice: bool,
}

impl ProvincesView {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether `own` may move cities between the player's own hands and provinces: once the empire has
/// formed a province, staying open even if that province later ends.
fn free_choice(own: &Provinces) -> bool {
    own.next_id > 0
}

/// The province `city` belongs to, if a governor runs it for its present owner.
pub fn province_of<'a>(state: &'a GameState, city: &City) -> Option<&'a Province> {
    if city.owner.is_barbarian() {
        return None;
    }
    state.player(city.owner).provinces.of(city.id)
}

/// Whether the governor picked what `city` would be making with `item` active.
pub fn boosted(city: &City, item: Option<ProductionItem>) -> bool {
    item.is_some() && item == city.governor_pick && item == city.producing
}

/// What the governor's boost adds to `production` (or to the surplus Food of Egypt's Grow), rounded up so a small city gains too.
pub fn boost(production: i32) -> i32 {
    (production.max(0) * GOVERNOR_BOOST_PERCENT + 99) / 100
}

/// Whether the owner's own military unit garrisons `city`.
pub fn city_garrisoned(state: &GameState, city: &City) -> bool {
    state
        .units_at(city.pos)
        .any(|u| crate::rules::is_military(u.kind) && u.owner == city.owner)
}

/// The next name on the empire's list that none of its own provinces bears. Another empire of the
/// same people may use the same names: skipping those would tell the player about unseen provinces.
fn next_name(faction: Faction, own: &Provinces) -> Option<String> {
    crate::province_names::names(faction)
        .iter()
        .find(|n| !own.provinces.iter().any(|p| p.name == **n))
        .map(|n| n.to_string())
}

/// Put `city` in the nearest province with room, or in a new one.
fn join(state: &GameState, own: &mut Provinces, city: &City, events: &mut Vec<Event>) {
    if let Some(found) = own.joining(city.pos, |c| state.cities.get(&c).map(|c| c.pos)) {
        let p = own.provinces.iter_mut().find(|p| p.id == found);
        let p = p.expect("found above");
        p.cities.push(city.id);
        p.cities.sort();
        return;
    }
    let name = next_name(state.player(city.owner).faction, own)
        .unwrap_or_else(|| format!("Province of {}", city.name));
    events.push(Event::ProvinceFormed {
        owner: city.owner,
        city: city.id,
        name: name.clone(),
        at: city.pos,
    });
    own.provinces.push(Province {
        id: own.next_id,
        name,
        focus: ProvinceFocus::Balanced,
        cities: vec![city.id],
    });
    own.next_id += 1;
}

/// Bring every empire's lists up to date with the cities it owns.
pub(crate) fn reconcile(state: &mut GameState, events: &mut Vec<Event>) {
    for i in 0..state.players.len() {
        let me = state.players[i].id;
        if me.is_barbarian() {
            continue;
        }
        let mut own = std::mem::take(&mut state.players[i].provinces);
        let owns = |c: CityId| {
            let city = state.cities.get(&c)?;
            (limited_wars::owns(state, me, city) && !state.overseas(city.pos)).then_some(city)
        };
        // A place is kept while the war that took the city can still give it back.
        let before = own.hand_run.len();
        own.hand_run.retain(|c| {
            owns(*c).is_some()
                || (state.players[i].alive
                    && state.cities.get(c).is_some_and(|city| {
                        limited_wars::legal_owner(state, city) == me || state.at_war(me, city.owner)
                    }))
        });
        // Only a player still running all five is offered a replacement; anyone who gave a city
        // away or already runs fewer than five can still take any province city back in its panel.
        if own.hand_run.len() < before && before == HAND_RUN_CITIES {
            own.offer = true;
        }
        for p in &mut own.provinces {
            p.cities.retain(|c| owns(*c).is_some());
        }
        own.provinces.retain(|p| !p.cities.is_empty());

        let unplaced: Vec<&City> = state
            .cities
            .values()
            .filter(|c| owns(c.id).is_some())
            .filter(|c| !own.hand_run.contains(&c.id) && own.of(c.id).is_none())
            .collect();
        for city in unplaced {
            if own.provinces.is_empty() && own.hand_run.len() < HAND_RUN_CITIES {
                own.hand_run.push(city.id);
                continue;
            }
            join(state, &mut own, city, events);
        }
        if own.provinces.is_empty() || own.hand_run.len() >= HAND_RUN_CITIES {
            own.offer = false;
        }
        state.players[i].provinces = own;
    }
    // A pick belongs to the governor who made it: a city run by hand has none.
    let stale: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| c.governor_pick.is_some() && province_of(state, c).is_none())
        .map(|c| c.id)
        .collect();
    for id in stale {
        state.cities.get_mut(&id).expect("listed").governor_pick = None;
    }
}

/// Bordering province cities offered by the post-loss card: their land touches a city still run by
/// hand. Largest first, then the older city.
pub fn replacements(state: &GameState, player: PlayerId) -> Vec<CityId> {
    let own = &state.player(player).provinces;
    if own.provinces.is_empty() || own.hand_run.len() >= HAND_RUN_CITIES {
        return Vec::new();
    }
    let by_hand = |c: CityId| {
        own.hand_run.contains(&c) && state.cities.get(&c).is_some_and(|c| c.owner == player)
    };
    let mut touching = std::collections::BTreeSet::new();
    for (i, t) in state.map.tiles.iter().enumerate() {
        let Some(city) = t.city.filter(|c| own.of(*c).is_some()) else {
            continue;
        };
        if !touching.contains(&city)
            && state
                .map
                .hex_at(i)
                .neighbors()
                .iter()
                .any(|n| state.map.get(*n).and_then(|t| t.city).is_some_and(by_hand))
        {
            touching.insert(city);
        }
    }
    let mut out: Vec<&City> = touching
        .iter()
        .filter_map(|c| state.cities.get(c))
        .collect();
    out.sort_by_key(|c| (std::cmp::Reverse(c.population), c.id));
    out.into_iter().map(|c| c.id).collect()
}

pub fn view(state: &GameState, player: PlayerId) -> ProvincesView {
    let own = &state.player(player).provinces;
    let replacements = if own.offer {
        replacements(state, player)
    } else {
        Vec::new()
    };
    ProvincesView {
        hand_run: own.hand_run.clone(),
        provinces: own.provinces.clone(),
        next_name: next_name(state.player(player).faction, own),
        offer: own.offer && !replacements.is_empty(),
        free_choice: free_choice(own),
        replacements,
    }
}

/// Where a city the viewer founds at `pos` would go, for the Settler's preview, or where the
/// hand-run city standing there would if it joined a province. None overseas, where colonies run themselves.
pub fn joins(view: &crate::view::PlayerView, pos: Hex) -> Option<Joins> {
    if view.overseas(pos) {
        return None;
    }
    let own = Provinces {
        hand_run: view.provinces.hand_run.clone(),
        provinces: view.provinces.provinces.clone(),
        ..Default::default()
    };
    let standing = (view.cities.iter()).any(|c| c.pos == pos && own.hand_run.contains(&c.id));
    if !standing && own.provinces.is_empty() && own.hand_run.len() < HAND_RUN_CITIES {
        return Some(Joins::HandRun);
    }
    let at = |c: CityId| view.cities.iter().find(|v| v.id == c).map(|v| v.pos);
    Some(match own.joining(pos, at) {
        Some(id) => Joins::Province {
            id,
            name: own
                .provinces
                .iter()
                .find(|p| p.id == id)
                .map_or_else(String::new, |p| p.name.clone()),
        },
        None => Joins::NewProvince {
            name: view.provinces.next_name.clone(),
        },
    })
}

pub fn is_province_order(order: &Order) -> bool {
    matches!(
        order,
        Order::SetProvinceFocus { .. }
            | Order::JoinProvince { .. }
            | Order::RunByHand { .. }
            | Order::DeclineForge { .. }
    )
}

pub fn check_order(state: &GameState, player: PlayerId, order: &Order) -> Result<(), String> {
    let own = &state.player(player).provinces;
    match *order {
        Order::SetProvinceFocus { province, .. } => {
            if !own.provinces.iter().any(|p| p.id == province) {
                return Err("No such province of yours".into());
            }
        }
        Order::JoinProvince { city } => {
            if !free_choice(own) {
                return Err("Your own cities may join provinces once you have a province".into());
            }
            let held = |c: &City| limited_wars::owns(state, player, c);
            if !own.hand_run.contains(&city) || !state.cities.get(&city).is_some_and(held) {
                return Err("You do not run that city yourself".into());
            }
        }
        Order::RunByHand { city: Some(city) } => {
            if own.hand_run.len() >= HAND_RUN_CITIES {
                return Err(format!("You already run {HAND_RUN_CITIES} cities yourself"));
            }
            if own.of(city).is_none() {
                return Err("That city is not in one of your provinces".into());
            }
        }
        Order::DeclineForge { city } if own.of(city).is_none() => {
            return Err("That city is not in one of your provinces".into());
        }
        _ => {}
    }
    Ok(())
}

/// Apply an already-checked province order.
pub fn apply_order(
    state: &mut GameState,
    player: PlayerId,
    order: &Order,
    events: &mut Vec<Event>,
) {
    let own = &mut state.player_mut(player).provinces;
    match *order {
        Order::SetProvinceFocus { province, focus } => {
            if let Some(p) = own.provinces.iter_mut().find(|p| p.id == province) {
                p.focus = focus;
            }
        }
        Order::JoinProvince { city } => {
            let mut own = std::mem::take(own);
            own.offer = false;
            own.hand_run.retain(|c| *c != city);
            join(state, &mut own, &state.cities[&city], events);
            state.player_mut(player).provinces = own;
            // The build under way and the queue go on. A project would never end, so it stops
            // and the governor takes over.
            let c = state.cities.get_mut(&city).expect("checked");
            if matches!(c.producing, Some(ProductionItem::Project { .. })) {
                c.switch_production(None);
            }
        }
        Order::RunByHand { city } => {
            own.offer = false;
            let Some(city) = city else { return };
            for p in &mut own.provinces {
                p.cities.retain(|c| *c != city);
            }
            own.provinces.retain(|p| !p.cities.is_empty());
            own.hand_run.push(city);
            // The build under way goes on, at normal speed. A governor's project ends, so the
            // city asks what to make.
            let c = state.cities.get_mut(&city).expect("checked");
            let project = matches!(c.producing, Some(ProductionItem::Project { .. }));
            if project && c.governor_pick == c.producing {
                c.switch_production(None);
            }
            c.governor_pick = None;
        }
        Order::DeclineForge { city } => {
            state.cities.get_mut(&city).expect("checked").forge_declined = true;
        }
        _ => {}
    }
}

/// Whether the governor asks to build a Forge in `city`: it could start one now, and the player
/// has neither refused nor lined one up.
pub(crate) fn asks_forge(state: &GameState, city: &City) -> bool {
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    province_of(state, city).is_some()
        && !city.forge_declined
        && city.resistance == 0
        && !city.razing
        && city.producing != Some(forge)
        && !city.production_queue.contains(&forge)
        && economy::production_blocker(state, city, forge, true).is_none()
        && crate::stockpile::start_check::<economy::Blocked>(state, city, forge).is_none()
}

/// Give every idle province city its governor's pick, in `CityId` order. Work the player queued
/// or a mission asks for comes first. A project the governor chose is reconsidered each turn.
pub(crate) fn schedule(
    state: &mut GameState,
    planning: Option<(PlayerId, &crate::bitset::BitSet)>,
    events: &mut Vec<Event>,
) {
    if state.setup.rule_experiments.colonies {
        crate::colonies::schedule(state, planning);
    }
    let ids: Vec<(CityId, ProvinceFocus)> = state
        .players
        .iter()
        .filter(|p| planning.is_none_or(|(me, _)| me == p.id))
        .flat_map(|p: &Player| &p.provinces.provinces)
        .flat_map(|p| p.cities.iter().map(|c| (*c, p.focus)))
        .collect();
    let mut wonders = None;
    let mut denials: Option<(PlayerId, Vec<crate::hex::Hex>)> = None;
    for (id, focus) in ids {
        let Some(c) = state.cities.get(&id) else {
            continue;
        };
        let project = matches!(c.producing, Some(ProductionItem::Project { .. }));
        let idle = c.producing.is_none() || (project && c.producing == c.governor_pick);
        if !idle || !governor::at_work(state, c) {
            continue;
        }
        if let Some(work) = crate::missions::wants(state, id, planning) {
            // The mission's work starts now, so its project counts this turn.
            let c = state.cities.get_mut(&id).expect("listed");
            c.governor_pick = None;
            if c.producing != Some(work) {
                c.switch_production_for(None, false);
                crate::missions::fill(state, id, planning, events);
            }
            continue;
        }
        let pick = if !c.production_queue.is_empty() {
            None
        } else {
            let ws = wonders.get_or_insert_with(|| crate::economy::map_wonders(state));
            let owner_denials = match &mut denials {
                Some((owner, list)) if *owner == c.owner => list.as_slice(),
                slot => {
                    *slot = Some((c.owner, crate::economy::denial_sources(state, c.owner)));
                    slot.as_ref().expect("just set").1.as_slice()
                }
            };
            let squatted = crate::economy::denied_near_from(state, c, owner_denials);
            governor::choose_cached(state, c, focus, None, &squatted, Some(ws))
        };
        let egypt = pick.is_some_and(|item| crate::rules::cities::egypt_building(state, c, item));
        let c = state.cities.get_mut(&id).expect("listed");
        c.switch_production_for(pick, egypt);
        c.governor_pick = pick;
    }
}

#[cfg(test)]
#[path = "provinces_tests.rs"]
mod tests;
