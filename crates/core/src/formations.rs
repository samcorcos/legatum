//! Named persistent Armies led by faction Generals (#4845).
//!
//! Core owns only the saved formation records, order validation, post-combat dissolve/remove and
//! General loss accounting (`30-give-up-after-combat.md`), and the movement-round guard that keeps
//! Army units out of cities outside their named goal. All tactical planning lives outside
//! `crates/core` (in `crates/ai/src/army_plan.rs`), and replays read recorded orders only.

use crate::{
    CityId, GameState, Hex, Order, OrderError, PlayerId, PlayerView, UnitId, UnitKind, data,
    state::{City, Unit},
    view::UnitView,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Turns on `Assault` without capturing the target city before the Army switches to holding and
/// asks once (never disbanding).
pub const STALL_TURNS: u8 = 5;

/// Number of named historical Generals per playable people (`docs/design/generals.md`).
/// When all slots are active or fallen, a new Army uses an unnamed commander (`general_slot: None`).
pub const GENERALS_PER_FACTION: u8 = 3;

/// Maximum characters allowed in a custom Army name.
pub const MAX_NAME_LEN: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FormationId(pub u32);

/// What an Army is ordered to do. Only two goals exist: Assault and Hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FormationGoal {
    /// Gather outside strike range, advance together, take `city`, then automatically switch to
    /// `Hold { city }`.
    Assault { city: CityId },
    /// Defend `city` and counter-attack enemies entering its defense zone without over-chasing.
    Hold { city: CityId },
}

impl FormationGoal {
    pub fn city(self) -> CityId {
        match self {
            Self::Assault { city } | Self::Hold { city } => city,
        }
    }
}

/// Why an Army switched to holding and asked the player once for new instructions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormationAsk {
    /// Target city was captured (or war ended); Army now holds the city.
    Finished,
    /// `STALL_TURNS` turns on Assault without taking the target city.
    Stalled,
    /// At least a third of the Army was lost since the goal was set.
    Losses,
}

/// One persistent Named Army owned by a player.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formation {
    pub id: FormationId,
    pub owner: PlayerId,
    /// Index `0..GENERALS_PER_FACTION` into the owner's historical General roster, or `None` for
    /// an unnamed commander fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub general_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Sorted unique list of land combat units assigned to this Army.
    pub units: Vec<UnitId>,
    pub goal: FormationGoal,
    /// Units currently executing a direct manual order from the player. They keep their manual
    /// order and automatically rejoin the Army once it finishes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_hand: Vec<UnitId>,
    /// Army size when the current goal was set (for loss-threshold tracking).
    #[serde(default)]
    pub starting_size: usize,
    /// Units lost since the current goal was set.
    #[serde(default)]
    pub lost: usize,
    /// Consecutive turns on `Assault` without capturing the target city.
    #[serde(default)]
    pub quiet: u8,
    /// When `Some`, the Army is holding and has asked the player once (never disbanding).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<FormationAsk>,
    /// Scheduled via `Order::DissolveArmy`; applied after combat so dissolving cannot save a
    /// General whose last unit dies this turn (`30-give-up-after-combat.md`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pending_dissolve: bool,
    /// Units scheduled via `Order::RemoveFromArmy`; applied after combat for the same reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_remove: Vec<UnitId>,
}

impl Formation {
    /// Whether this Army is actively assaulting its target city (as opposed to holding).
    pub fn assault_target(&self, v: &PlayerView) -> Option<CityId> {
        if self.ask.is_some() {
            return None;
        }
        let FormationGoal::Assault { city } = self.goal else {
            return None;
        };
        v.cities
            .iter()
            .any(|c| c.id == city && c.owner != v.me && v.at_war(v.me, c.owner))
            .then_some(city)
    }

    /// The single enemy city this Army is permitted to enter or fire upon, if any.
    /// - Active `Assault { city }`: only `city`.
    /// - `Hold { city }`: only `city` if it fell to an enemy at war (retaking the assigned city).
    /// - Stalled/Losses/Finished `Assault`: none.
    pub fn authorized_enemy_city(&self) -> Option<CityId> {
        match self.goal {
            FormationGoal::Assault { city } if self.ask.is_none() => Some(city),
            FormationGoal::Assault { .. } => None,
            FormationGoal::Hold { city } => Some(city),
        }
    }
}

/// Whether a land unit is eligible to join a Named Army: own land combat unit, not a Scout,
/// civilian, or aircraft. Units locked in an occupied city may join (they stay until relieved).
pub fn eligible(owner: PlayerId, u: &UnitView) -> bool {
    u.owner == owner && u.military && u.kind != UnitKind::Scout && !data::is_aircraft(u.kind)
}

/// Whether a unit is currently carrying out a multi-turn order from an earlier turn.
pub fn busy(u: &UnitView) -> bool {
    u.goto.is_some()
        || !u.path.is_empty()
        || u.standing_order.is_some()
        || u.automation.is_some()
        || u.attack_target.is_some()
}

/// Whether an own city at `pos` is currently threatened by a visible or recently observed enemy.
pub fn city_threat(v: &PlayerView, pos: Hex) -> bool {
    let visible_foe = v.units.iter().any(|e| {
        e.military
            && !data::is_aircraft(e.kind)
            && e.owner != v.me
            && v.at_war(v.me, e.owner)
            && !(e.owner.is_barbarian()
                && v.faction_of(v.me) == crate::Faction::Celts
                && !v
                    .rule_experiments
                    .rule_off(crate::experiments::FactionRule::CeltsBarbarianPeace))
            && e.pos.distance(pos) <= 4
    });
    if visible_foe {
        return true;
    }
    v.observed_threats.iter().any(|t| {
        t.owner != v.me
            && v.at_war(v.me, t.owner)
            && v.turn.saturating_sub(t.seen_turn) <= 1
            && t.pos.distance(pos) <= 3
    })
}

/// Nearest friendly city to the centroid of `unit_ids` (deterministic tie-break by `CityId`).
pub fn nearest_friendly_city(v: &PlayerView, unit_ids: &[UnitId]) -> Option<CityId> {
    let positions: Vec<Hex> = v
        .units
        .iter()
        .filter(|u| u.owner == v.me && unit_ids.contains(&u.id))
        .map(|u| u.pos)
        .collect();
    v.cities
        .iter()
        .filter(|c| c.owner == v.me)
        .min_by_key(|c| {
            let sum: i32 = positions.iter().map(|p| p.distance(c.pos)).sum();
            (sum, c.id)
        })
        .map(|c| c.id)
}

/// Whether a unit under an Army order is barred from entering an enemy `city`: it belongs to a
/// Formation, was not ordered by hand this turn, and `city` is neither a friendly/team city, nor
/// our own city under enemy occupation, nor authorized by its Formation's goal.
/// Checked in `rules::movement::movement_round_cached` so no route or pursuit chase can ever
/// breach the goal boundary.
pub(crate) fn barred(state: &GameState, unit: &Unit, city: &City) -> bool {
    if !state.setup.rule_experiments.formations {
        return false;
    }
    let Some(f) = state
        .player(unit.owner)
        .formations
        .iter()
        .find(|f| f.units.contains(&unit.id))
    else {
        return false;
    };
    if f.by_hand.contains(&unit.id) {
        return false;
    }
    if state.same_team(unit.owner, city.owner) || city.occupied_from == Some(unit.owner) {
        return false;
    }
    f.authorized_enemy_city() != Some(city.id)
}

/// Advance one Formation at the start of a new turn from `v`. Returns `None` if no units remain.
fn advance_one(mut f: Formation, v: &PlayerView) -> Option<Formation> {
    let live_own: BTreeSet<UnitId> = v
        .units
        .iter()
        .filter(|u| u.owner == v.me)
        .map(|u| u.id)
        .collect();
    let dead = f.units.iter().filter(|id| !live_own.contains(id)).count();
    f.lost = f.lost.saturating_add(dead);
    f.units.retain(|id| live_own.contains(id));
    if f.units.is_empty() {
        return None;
    }
    f.by_hand.retain(|id| {
        v.units
            .iter()
            .any(|u| u.id == *id && u.owner == v.me && busy(u))
    });
    f.pending_dissolve = false;
    f.pending_remove.clear();

    match f.goal {
        FormationGoal::Assault { city } => {
            let target = v.cities.iter().find(|c| c.id == city);
            match target {
                Some(c) if c.owner == v.me => {
                    // Captured: switch to Hold on this city and ask once.
                    f.goal = FormationGoal::Hold { city };
                    f.starting_size = f.units.len();
                    f.lost = 0;
                    f.quiet = 0;
                    f.ask = Some(FormationAsk::Finished);
                }
                Some(c) if v.at_war(v.me, c.owner) && !c.owner.is_barbarian() => {
                    f.quiet = f.quiet.saturating_add(1);
                    if f.ask.is_none() {
                        if f.quiet >= STALL_TURNS {
                            f.ask = Some(FormationAsk::Stalled);
                        } else if f.lost > 0 && f.lost * 3 >= f.starting_size.max(1) {
                            f.ask = Some(FormationAsk::Losses);
                        }
                    }
                }
                _ => {
                    // Target destroyed or war ended (Peace): switch to Hold on nearest friendly city.
                    if let Some(home) = nearest_friendly_city(v, &f.units) {
                        f.goal = FormationGoal::Hold { city: home };
                    }
                    f.starting_size = f.units.len();
                    f.lost = 0;
                    f.quiet = 0;
                    f.ask = Some(FormationAsk::Finished);
                }
            }
        }
        FormationGoal::Hold { city } => {
            f.quiet = 0;
            // Keep `FormationAsk::Finished` visible through this planning turn; it clears at the
            // end of the turn inside `resolve_after_combat` if the player gives no new goal.
            let exists = v.cities.iter().any(|c| c.id == city);
            if !exists && let Some(home) = nearest_friendly_city(v, &f.units) {
                f.goal = FormationGoal::Hold { city: home };
            }
        }
    }
    Some(f)
}

fn validate_goal(v: &PlayerView, goal: FormationGoal) -> Result<(), &'static str> {
    match goal {
        FormationGoal::Assault { city } => {
            let Some(c) = v.cities.iter().find(|c| c.id == city) else {
                return Err("Choose an explored city");
            };
            if c.owner == v.me || c.owner.is_barbarian() || !v.at_war(v.me, c.owner) {
                return Err("Assault requires a city of an enemy you are at war with");
            }
            Ok(())
        }
        FormationGoal::Hold { city } => {
            let Some(c) = v.cities.iter().find(|c| c.id == city) else {
                return Err("Choose an explored city");
            };
            if c.owner != v.me && c.occupied_from != Some(v.me) {
                return Err("Hold requires one of your own cities");
            }
            Ok(())
        }
    }
}

fn pick_general_slot(fallen: &[u8], formations: &[Formation]) -> Option<u8> {
    (0..GENERALS_PER_FACTION).find(|slot| {
        !fallen.contains(slot) && formations.iter().all(|f| f.general_slot != Some(*slot))
    })
}

fn sanitize_name(raw: Option<&str>, id: FormationId) -> String {
    let trimmed = raw.unwrap_or("").trim();
    if trimmed.is_empty() {
        return format!("Army {}", id.0 + 1);
    }
    trimmed.chars().take(MAX_NAME_LEN).collect()
}

/// Apply start-of-turn progression and this turn's formation orders from `v`.
/// Returns the updated formations (sorted by `FormationId`), updated `next_formation_id`, and any
/// validation errors.
pub fn current(v: &PlayerView, orders: &[Order]) -> (Vec<Formation>, u32, Vec<OrderError>) {
    let mut formations: Vec<Formation> = v
        .formations
        .iter()
        .cloned()
        .filter_map(|f| advance_one(f, v))
        .collect();
    formations.sort_by_key(|f| f.id);
    let mut next_id = v.next_formation_id;
    let mut errors = Vec::new();

    for (index, order) in orders.iter().enumerate() {
        match order {
            Order::FormArmy { units, goal, name } => {
                if !v.rule_experiments.formations {
                    errors.push(OrderError {
                        index,
                        message: "Named Armies are off".into(),
                    });
                    continue;
                }
                if units.is_empty() {
                    errors.push(OrderError {
                        index,
                        message: "An Army needs at least one land combat unit".into(),
                    });
                    continue;
                }
                if let Err(msg) = validate_goal(v, *goal) {
                    errors.push(OrderError {
                        index,
                        message: msg.into(),
                    });
                    continue;
                }
                let mut seen = BTreeSet::new();
                let mut bad = None;
                for &uid in units {
                    if !seen.insert(uid) {
                        bad = Some("List each unit once");
                        break;
                    }
                    let Some(u) = v.units.iter().find(|u| u.id == uid) else {
                        bad = Some("Choose your own land combat units");
                        break;
                    };
                    if !eligible(v.me, u) {
                        bad = Some("Only land combat units can join an Army");
                        break;
                    }
                    if formations.iter().any(|f| f.units.contains(&uid)) {
                        bad = Some("A unit can belong to only one Army");
                        break;
                    }
                }
                if let Some(msg) = bad {
                    errors.push(OrderError {
                        index,
                        message: msg.into(),
                    });
                    continue;
                }
                let id = FormationId(next_id);
                next_id = next_id.saturating_add(1);
                let general_slot = pick_general_slot(&v.fallen_generals, &formations);
                let sorted_units: Vec<UnitId> = seen.into_iter().collect();
                let by_hand = sorted_units
                    .iter()
                    .copied()
                    .filter(|uid| {
                        v.units
                            .iter()
                            .any(|u| u.id == *uid && u.owner == v.me && busy(u))
                    })
                    .collect();
                formations.push(Formation {
                    id,
                    owner: v.me,
                    general_slot,
                    name: sanitize_name(name.as_deref(), id),
                    starting_size: sorted_units.len(),
                    units: sorted_units,
                    goal: *goal,
                    by_hand,
                    lost: 0,
                    quiet: 0,
                    ask: None,
                    pending_dissolve: false,
                    pending_remove: Vec::new(),
                });
                formations.sort_by_key(|f| f.id);
            }
            Order::SetArmyGoal { formation, goal } => {
                if !v.rule_experiments.formations {
                    errors.push(OrderError {
                        index,
                        message: "Named Armies are off".into(),
                    });
                    continue;
                }
                if let Err(msg) = validate_goal(v, *goal) {
                    errors.push(OrderError {
                        index,
                        message: msg.into(),
                    });
                    continue;
                }
                let Some(f) = formations.iter_mut().find(|f| f.id == *formation) else {
                    errors.push(OrderError {
                        index,
                        message: "No such Army".into(),
                    });
                    continue;
                };
                f.goal = *goal;
                f.ask = None;
                f.quiet = 0;
                f.lost = 0;
                f.starting_size = f.units.len();
            }
            Order::ReinforceArmy { formation, units } => {
                if !v.rule_experiments.formations {
                    errors.push(OrderError {
                        index,
                        message: "Named Armies are off".into(),
                    });
                    continue;
                }
                if units.is_empty() {
                    errors.push(OrderError {
                        index,
                        message: "Choose at least one unit to reinforce the Army".into(),
                    });
                    continue;
                }
                if !formations.iter().any(|f| f.id == *formation) {
                    errors.push(OrderError {
                        index,
                        message: "No such Army".into(),
                    });
                    continue;
                }
                let mut seen = BTreeSet::new();
                let mut bad = None;
                for &uid in units {
                    if !seen.insert(uid) {
                        bad = Some("List each unit once");
                        break;
                    }
                    let Some(u) = v.units.iter().find(|u| u.id == uid) else {
                        bad = Some("Choose your own land combat units");
                        break;
                    };
                    if !eligible(v.me, u) {
                        bad = Some("Only land combat units can join an Army");
                        break;
                    }
                    if formations.iter().any(|f| f.units.contains(&uid)) {
                        bad = Some("A unit is already in an Army");
                        break;
                    }
                }
                if let Some(msg) = bad {
                    errors.push(OrderError {
                        index,
                        message: msg.into(),
                    });
                    continue;
                }
                let f = formations
                    .iter_mut()
                    .find(|f| f.id == *formation)
                    .expect("checked above");
                for uid in seen {
                    f.units.push(uid);
                    f.starting_size = f.starting_size.saturating_add(1);
                    if v.units
                        .iter()
                        .any(|u| u.id == uid && u.owner == v.me && busy(u))
                        && !f.by_hand.contains(&uid)
                    {
                        f.by_hand.push(uid);
                    }
                }
                f.units.sort();
                f.units.dedup();
            }
            Order::RemoveFromArmy { formation, units } => {
                if !v.rule_experiments.formations {
                    errors.push(OrderError {
                        index,
                        message: "Named Armies are off".into(),
                    });
                    continue;
                }
                if units.is_empty() {
                    errors.push(OrderError {
                        index,
                        message: "Choose at least one unit to remove".into(),
                    });
                    continue;
                }
                let Some(f) = formations.iter_mut().find(|f| f.id == *formation) else {
                    errors.push(OrderError {
                        index,
                        message: "No such Army".into(),
                    });
                    continue;
                };
                if units.iter().any(|uid| !f.units.contains(uid)) {
                    errors.push(OrderError {
                        index,
                        message: "Unit is not in this Army".into(),
                    });
                    continue;
                }
                for &uid in units {
                    if !f.pending_remove.contains(&uid) {
                        f.pending_remove.push(uid);
                    }
                }
                f.pending_remove.sort();
            }
            Order::DissolveArmy { formation } => {
                if !v.rule_experiments.formations {
                    errors.push(OrderError {
                        index,
                        message: "Named Armies are off".into(),
                    });
                    continue;
                }
                let Some(f) = formations.iter_mut().find(|f| f.id == *formation) else {
                    errors.push(OrderError {
                        index,
                        message: "No such Army".into(),
                    });
                    continue;
                };
                f.pending_dissolve = true;
            }
            _ => {}
        }
    }

    (formations, next_id, errors)
}

/// Apply post-combat Army survival, General loss, voluntary dissolve/remove, and Assault->Hold
/// capture transition (`30-give-up-after-combat.md`).
/// Runs after combat, elimination, and `units::leave_disbanded`.
pub(crate) fn resolve_after_combat(state: &mut GameState) {
    if !state.setup.rule_experiments.formations {
        return;
    }
    let player_count = state.players.len();
    for idx in 0..player_count {
        let pid = PlayerId(idx as u8);
        if state.players[idx].formations.is_empty() {
            continue;
        }
        let live_own: BTreeSet<UnitId> = state
            .units
            .values()
            .filter(|u| u.owner == pid)
            .map(|u| u.id)
            .collect();
        let old = std::mem::take(&mut state.players[idx].formations);
        let mut kept = Vec::with_capacity(old.len());
        let mut fallen = std::mem::take(&mut state.players[idx].fallen_generals);

        for mut f in old {
            f.units.retain(|id| live_own.contains(id));
            f.by_hand.retain(|id| f.units.contains(id));
            if f.units.is_empty() {
                // All units were destroyed/lost in combat: the General is lost for this game even
                // if the player ordered DissolveArmy or RemoveFromArmy this turn.
                if let Some(slot) = f.general_slot
                    && !fallen.contains(&slot)
                {
                    fallen.push(slot);
                }
                continue;
            }
            // At least one unit survived combat: voluntary dissolve or remove now takes effect and
            // the General returns safely to the pool.
            if f.pending_dissolve {
                continue;
            }
            if !f.pending_remove.is_empty() {
                f.units.retain(|id| !f.pending_remove.contains(id));
                f.by_hand.retain(|id| f.units.contains(id));
                f.pending_remove.clear();
            }
            if f.units.is_empty() {
                continue;
            }
            // A Finished prompt that was already visible on Hold for this full planning turn
            // clears now so the Army asks once rather than repeating every turn.
            if matches!(f.goal, FormationGoal::Hold { .. }) && f.ask == Some(FormationAsk::Finished)
            {
                f.ask = None;
            }
            if let FormationGoal::Assault { city } = f.goal
                && state.cities.get(&city).is_some_and(|c| c.owner == pid)
            {
                f.goal = FormationGoal::Hold { city };
                f.starting_size = f.units.len();
                f.lost = 0;
                f.quiet = 0;
                f.ask = Some(FormationAsk::Finished);
            }
            kept.push(f);
        }
        fallen.sort();
        fallen.dedup();
        state.players[idx].formations = kept;
        state.players[idx].fallen_generals = fallen;
    }
}

/// All unit IDs currently assigned to any active Formation of `v.me`.
pub fn all_assigned_units(v: &PlayerView) -> BTreeSet<UnitId> {
    v.formations
        .iter()
        .flat_map(|f| f.units.iter().copied())
        .collect()
}

#[cfg(test)]
#[path = "formations_tests.rs"]
mod tests;
