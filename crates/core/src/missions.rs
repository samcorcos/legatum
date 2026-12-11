//! Space Missions: the repeatable late-game race for points (#1493).
//!
//! From `MISSION_TECH` (Guided Missiles) an empire may launch a mission from its capital
//! (`Action::LaunchMission`). While it runs, all the empire's Science goes into the mission
//! instead of research (after the tree is finished, instead of the Science conversion). When the
//! price is paid the mission lands: `MISSION_VP` VP for good, and the next mission costs more
//! (`price`). Missions are public. A turn in which an at-war land or sea military unit (not a
//! Scout) stands next to the launch city adds nothing; that turn's Science goes to research.
//! If the launch city is lost, or stops being the capital, the mission and everything paid into it
//! are lost. `Action::AbortMission` scraps a mission (progress lost). A mission and a Treatise
//! never run together: both take all the Science. The one-Age-per-turn rule (R2) covers Age cards
//! only: a mission can land on the same turn an Age card scores.

use crate::events::Event;
use crate::state::GameState;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// The technology that opens Space Missions.
pub const MISSION_TECH: TechId = TechId::GuidedMissiles;
/// VP for each mission landed, kept for good.
pub const MISSION_VP: u32 = 2;
/// Each mission landed raises the price of the next by this share of the base price.
pub const MISSION_STEP_PERCENT: u32 = 50;
/// The era (1-based) whose dearest technologies set the base price, at least: Modern.
const MISSION_BASE_ERA: u8 = 8;

/// A mission in flight: launched from `city`, `paid` of `price` Science in so far. The price is
/// fixed at launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mission {
    pub city: CityId,
    pub price: u32,
    pub paid: u32,
}

/// The base price: the empire's current era's three dearest technologies at list price (the
/// 2 VP Treatise's price), Modern at least, scaled like the Age cards' prices.
fn base_price(state: &GameState, p: PlayerId) -> u32 {
    let era = crate::objectives::era_of(state, p).max(MISSION_BASE_ERA);
    let mut costs: Vec<i32> = crate::eras::TECHS
        .iter()
        .filter(|t| t.era + 1 == era)
        .map(|t| t.cost)
        .collect();
    costs.sort_unstable_by(|a, b| b.cmp(a));
    let raw = costs.iter().take(3).sum::<i32>().max(0) as u64;
    let scale = u64::from(state.setup.rule_experiments.objective_scale_percent());
    (raw * scale / 100) as u32
}

/// What the empire's next mission costs in Science: the base price plus `MISSION_STEP_PERCENT`
/// of it for every mission already landed.
pub fn price(state: &GameState, p: PlayerId) -> u32 {
    let base = u64::from(base_price(state, p));
    let landed = u64::from(state.player(p).missions_landed);
    let step = base * u64::from(MISSION_STEP_PERCENT) / 100;
    (base + step * landed).min(u64::from(u32::MAX)) as u32
}

/// Why `p` can't launch a mission now, or `None`.
pub fn launch_blocker(state: &GameState, p: PlayerId) -> Option<String> {
    let player = state.player(p);
    if !player.techs.contains(&MISSION_TECH) {
        return Some(format!(
            "Research {} to launch Space Missions",
            crate::data::tech_name(MISSION_TECH)
        ));
    }
    if player.mission.is_some() {
        return Some("A Space Mission is already under way".into());
    }
    if player.treatise.is_some() {
        return Some("Not while you are paying a Treatise".into());
    }
    if state.capital_of(p).is_none() {
        return Some("You need a capital to launch from".into());
    }
    None
}

/// Start a mission from the capital at today's price.
pub fn launch(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let Some(city) = state.capital_of(p).map(|c| c.id) else {
        return;
    };
    let price = price(state, p);
    state.player_mut(p).mission = Some(Mission {
        city,
        price,
        paid: 0,
    });
    events.push(Event::MissionLaunched {
        player: p,
        city,
        price,
        number: state.player(p).missions_landed.saturating_add(1),
    });
}

/// Why `p` can't abort, or `None`.
pub fn abort_blocker(state: &GameState, p: PlayerId) -> Option<String> {
    state
        .player(p)
        .mission
        .is_none()
        .then(|| "No Space Mission is under way".into())
}

/// Scrap the mission; what was paid is lost.
pub fn abort(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    if let Some(m) = state.player_mut(p).mission.take() {
        events.push(Event::MissionLost {
            player: p,
            city: m.city,
            paid: m.paid,
            why: MissionLoss::Aborted,
        });
    }
}

/// True when the mission's launch city is no longer `p`'s capital (captured, razed, sold or the
/// capital moved).
fn launch_city_lost(state: &GameState, p: PlayerId, m: &Mission) -> bool {
    !state
        .cities
        .get(&m.city)
        .is_some_and(|c| c.owner == p && c.is_capital)
}

/// True when an at-war land or sea military unit (not a Scout) stands next to the city.
pub fn besieged(state: &GameState, city: CityId) -> bool {
    let Some(c) = state.cities.get(&city) else {
        return false;
    };
    state.units.values().any(|u| {
        u.pos.distance(c.pos) == 1
            && u.kind != UnitKind::Scout
            && crate::data::unit_stats(u.kind).military
            && crate::rules::is_threat(state, c.owner, u.owner)
    })
}

/// Drop a mission whose launch city is gone. Called each turn before research.
pub fn check_lost(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let Some(m) = state.player(p).mission else {
        return;
    };
    if launch_city_lost(state, p, &m) {
        state.player_mut(p).mission = None;
        events.push(Event::MissionLost {
            player: p,
            city: m.city,
            paid: m.paid,
            why: MissionLoss::LaunchCityLost,
        });
    }
}

/// Feed this turn's Science (and anything banked) to the mission unless it is besieged. Returns
/// true when the Science was taken (research then waits).
pub fn feed(state: &mut GameState, p: PlayerId, science: i32, events: &mut Vec<Event>) -> bool {
    let Some(m) = state.player(p).mission else {
        return false;
    };
    if besieged(state, m.city) {
        events.push(Event::MissionHalted {
            player: p,
            city: m.city,
        });
        return false;
    }
    let player = state.player_mut(p);
    let banked = player.science_stored.max(0);
    player.science_stored -= banked;
    let mut m = m;
    m.paid = m
        .paid
        .saturating_add(science.max(0) as u32)
        .saturating_add(banked as u32);
    if m.paid >= m.price {
        let over = (m.paid - m.price) as i32;
        player.mission = None;
        player.missions_landed = player.missions_landed.saturating_add(1);
        player.science_stored = crate::validation::add_stored(player.science_stored, over);
        let number = player.missions_landed;
        events.push(Event::MissionLanded {
            player: p,
            city: m.city,
            number,
            vp: MISSION_VP,
        });
    } else {
        player.mission = Some(m);
    }
    true
}

/// Why a mission was lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionLoss {
    /// Its owner scrapped it.
    Aborted,
    /// The launch city was captured, razed, sold or stopped being the capital.
    LaunchCityLost,
}

/// Public view of an empire's missions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionView {
    /// Missions landed so far (each worth `MISSION_VP`).
    pub landed: u8,
    /// The mission in flight, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<Mission>,
    /// True when the launch city is besieged this turn (the mission adds nothing).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub halted: bool,
}

pub fn view(state: &GameState, p: PlayerId) -> MissionView {
    let player = state.player(p);
    MissionView {
        landed: player.missions_landed,
        active: player.mission,
        halted: player.mission.is_some_and(|m| besieged(state, m.city)),
    }
}

/// The owner's launch panel: price, the blocker, and turns at the current Science rate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchView {
    pub price: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    pub vp: u32,
    /// Turns to land at this turn's Science, or `None` with no Science.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<u32>,
}

pub fn launch_view(state: &GameState, p: PlayerId) -> Option<LaunchView> {
    let player = state.player(p);
    if !player.techs.contains(&MISSION_TECH) && player.missions_landed == 0 {
        return None;
    }
    let price = player.mission.map_or_else(|| price(state, p), |m| m.price);
    let paid = player.mission.map_or(0, |m| m.paid);
    let science = player.science_history.last().copied().unwrap_or(0).max(0) as u32;
    let left = price.saturating_sub(paid);
    Some(LaunchView {
        price,
        blocker: launch_blocker(state, p),
        vp: MISSION_VP,
        turns: (science > 0).then(|| left.div_ceil(science)),
    })
}
