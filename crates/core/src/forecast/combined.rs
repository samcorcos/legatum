//! Wave-based combined combat forecast against a visible hostile field unit (#953).
//!
//! Models Legatum's simultaneous turn waves (`rules::air::resolve_ranged_phase`,
//! `rules::battle::resolve_ranged`, and `rules::movement`):
//!
//! 1. **Wave 1 (Ranged / Air / Automatic City Fire):** All surviving air strikes, ranged shots,
//!    and automatic friendly city fire plan from the same start-of-turn snapshot, with no
//!    retaliation. Automatic friendly city fire is reported separately when visible information
//!    establishes that the city targets this unit. Visible automatic hostile city fire against
//!    participating melee attackers is also applied before Wave 2 contact.
//! 2. **Wave 2 (Melee, by contact round):** Runs only if the target survives Wave 1
//!    (`hp_after_ranged > 0`). Melee attackers are grouped by the movement round in which they
//!    reach the stationary target. Each round plans from the defender's remaining HP after earlier
//!    rounds and each attacker's post-Wave-1 HP (attackers destroyed by visible pre-contact city
//!    fire do not fight). The defender's single counterattack (`split_counterattacks`) is shared
//!    only among living attackers making contact in the first melee contact round; later rounds
//!    meet the wounded defender with no further counterattack, or skip if the target already fell.
//!
//! Strictly viewer-scoped (`&PlayerView` only): never inspects hidden aircraft, rival orders, or
//! unseen tiles/units. Scoped to hostile visible field units; enemy cities keep
//! [`super::forecast_city_assault`].

use super::{
    AttackMode, city_strike_target, forecast_air_strike, forecast_attack_mode,
    forecast_city_strike, is_enemy,
};
use crate::combat;
use crate::hex::Hex;
use crate::types::*;
use crate::view::{PlayerView, UnitView};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

fn is_zero(v: &i32) -> bool {
    *v == 0
}

/// Attack kind for one of the viewer's attacks targeting a visible hostile field unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CombinedAttackKind {
    Air,
    Ranged,
    Melee,
}

/// One of the viewer's attacks on the target tile (queued order or hovered candidate).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CombinedAttackInput {
    pub unit: UnitId,
    pub kind: CombinedAttackKind,
    /// Confirmed movement waypoints for a queued `MoveUnitPath` melee order (empty for direct
    /// `MoveUnit`, ranged/air, or hovered attacks). When present, arrival round follows these
    /// waypoints step-by-step instead of re-pathing directly from the unit's current tile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<Hex>,
    /// Stop instead of rerouting when `path` becomes blocked partway (`Order::MoveUnitPath`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_on_block: bool,
}

/// The duel at the start of this melee round, before sharing the counterattack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeleeContact {
    pub attacker_strength: Breakdown,
    pub defender_strength: Breakdown,
    pub defender_hp: i32,
    pub win_chance: u32,
    /// Health this attacker would lose to the entire reply against it.
    pub full_reply: i32,
}

/// One of the viewer's units participating in the combined forecast.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombinedAttacker {
    pub unit: UnitId,
    pub kind: UnitKind,
    pub attack_kind: CombinedAttackKind,
    pub hp: i32,
    /// Damage this attack deals to the target in its wave (0 when melee is skipped after the
    /// target already fell or when the attacker fell to visible pre-contact city fire).
    pub damage_to_defender: i32,
    /// Counterattack damage this unit takes in its melee contact round (0 for air/ranged, when
    /// the target already fell, or in later contact rounds after the defender's counterattack was
    /// spent).
    pub damage_to_attacker: i32,
    /// Damage this unit takes from visible hostile Wave 1 city fire before melee contact.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage_before_contact: i32,
    /// Only present for melee units that actually fight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<MeleeContact>,
    /// True when visible hostile Wave 1 city fire destroys this melee attacker before it can make
    /// contact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub killed_before_contact: bool,
    /// True when this melee attacker does not fight the target because an earlier wave or contact
    /// round already destroyed it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped_after_lethal_volley: bool,
}

/// Automatic friendly city fire that targets this unit in Wave 1 (`rules::battle::resolve_ranged`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombinedCityFire {
    pub city: CityId,
    pub city_name: String,
    pub damage: i32,
}

/// Wave-based combined forecast against a visible hostile field unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombinedUnitForecast {
    pub defender: UnitId,
    pub defender_owner: PlayerId,
    pub defender_kind: UnitKind,
    pub defender_hp: i32,
    /// Target HP left after Wave 1 (air strikes, ranged shots, and automatic city fire from the
    /// common start-of-turn snapshot).
    pub hp_after_ranged: i32,
    /// Target HP left after Wave 1 + Wave 2 (melee contact rounds against the surviving target).
    pub hp_after: i32,
    /// Total raw damage dealt by the viewer's air + ranged units in Wave 1.
    pub ranged_damage: i32,
    /// Total damage dealt by automatic friendly city fire in Wave 1 (reported separately).
    pub city_fire_damage: i32,
    /// Total raw damage dealt by the viewer's melee units in Wave 2 (0 if Wave 1 was lethal).
    pub melee_damage: i32,
    /// True if Wave 1 alone destroys the target.
    pub killed_in_ranged: bool,
    /// True if the combined waves destroy the target (assuming it stays in reach).
    pub killed: bool,
    /// Total counterattack damage dealt across melee attackers in the first contact round (0 if
    /// no melee contact occurs).
    pub total_reply: i32,
    /// Participating viewer attacks in wave order (Air, Ranged, Melee by contact round).
    pub attacks: Vec<CombinedAttacker>,
    /// Friendly cities whose automatic ranged-phase fire targets this unit from visible information.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub city_fire: Vec<CombinedCityFire>,
    /// When the target is destroyed and at least one surviving viewer melee attacker can occupy
    /// `target`, the unit that moves in first under same-owner entry priority (on a visible
    /// barbarian camp, non-Scout before Scout, then lowest unit id; otherwise lowest unit id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entrant: Option<UnitId>,
}

/// Whether `h` holds a visible same-team military unit (other than `u`) that stays put on `h`
/// through Wave 1 and round-1 movement, so `u` crosses it in an atomic hop (`rules::movement` /
/// `path::hop`) rather than stepping onto `h` as a normal round.
fn crossable_friendly_military(
    view: &PlayerView,
    u: &UnitView,
    target: Hex,
    h: Hex,
    unit_hp: &BTreeMap<UnitId, i32>,
    departing: &BTreeSet<UnitId>,
) -> bool {
    if h == target {
        return false;
    }
    let my_team = view
        .players
        .iter()
        .find(|p| p.id == u.owner)
        .map(|p| p.team);
    view.units.iter().any(|o| {
        o.pos == h
            && o.id != u.id
            && o.military
            && unit_hp.get(&o.id).copied().unwrap_or(o.hp) > 0
            && !departing.contains(&o.id)
            && (o.owner == u.owner
                || my_team.is_some()
                    && view
                        .players
                        .iter()
                        .find(|p| p.id == o.owner)
                        .map(|p| p.team)
                        == my_team)
    })
}

/// Movement cost for `u` stepping from `from` to `to`, using `PlayerView::unit_step_cost_from`
/// (and `mountain_attack_cost` for a peak attack) on explored tiles only.
fn step_move_cost(view: &PlayerView, u: &UnitView, from: Hex, to: Hex, target: Hex) -> Option<i32> {
    let tile = view.tile(to)?;
    if to == target && view.can_attack_peak(u.owner, u.kind, to) {
        return view.mountain_attack_cost(u, from, to);
    }
    if !tile.explored {
        return None;
    }
    view.unit_step_cost_from(u, from, to)
}

/// Whether `next` holds a visible hostile unit or city (excluding units destroyed in Wave 1),
/// matching `BIT_HOSTILE` in `rules::movement`.
fn hostile_at(view: &PlayerView, next: Hex, unit_hp: &BTreeMap<UnitId, i32>) -> bool {
    view.units.iter().any(|o| {
        o.pos == next && unit_hp.get(&o.id).copied().unwrap_or(o.hp) > 0 && is_enemy(view, o.owner)
    }) || view
        .cities
        .iter()
        .any(|c| c.pos == next && is_enemy(view, c.owner))
}

/// Whether `next` holds a visible non-friendly unit or city that blocks stepping onto `next`
/// (excluding units destroyed in Wave 1). Hostile civilians block intermediate tiles on the way to
/// another target, matching `RoundOcc::bits_for` and `enemy_on_route` in `rules::movement`.
fn blocked_by_other(
    view: &PlayerView,
    owner: PlayerId,
    next: Hex,
    unit_hp: &BTreeMap<UnitId, i32>,
) -> bool {
    view.units.iter().any(|o| {
        o.pos == next
            && unit_hp.get(&o.id).copied().unwrap_or(o.hp) > 0
            && !view.same_team(owner, o.owner)
            && !view.allied(owner, o.owner)
    }) || view
        .cities
        .iter()
        .any(|c| c.pos == next && !view.same_team(owner, c.owner) && !view.allied(owner, c.owner))
}

/// Exact melee arrival round for an explicit path (e.g. a queued `MoveUnitPath` waypoint route),
/// using only tiles explored in `view`, `path::border_step`, `rules::movement::can_step`, and
/// atomic friendly hops (`path::crossing_end` / `path::path_turns`).
/// Returns `(arrival_round, round_positions)` where `round_positions[r - 1]` is the unit's tile
/// at the start of movement round `r` (so `round_positions[0] == u.pos` and the last entry is the
/// pre-contact origin hex from which the unit attacks `target`).
pub(super) fn melee_arrival_round_for_path(
    view: &PlayerView,
    u: &UnitView,
    target: Hex,
    path: &[Hex],
    unit_hp: &BTreeMap<UnitId, i32>,
    departing: &BTreeSet<UnitId>,
) -> Option<(usize, Vec<Hex>)> {
    let start_moves = view.next_turn_moves(u, u.pos);
    if start_moves <= 0 || path.is_empty() {
        return None;
    }
    let map = view.tiles.terrain_map(view.width, view.height);
    let open = |h: Hex| {
        view.tile(h)
            .is_some_and(|t| view.passage_allowed(u.owner, u.kind, t.owner))
    };
    let exits = (!open(u.pos)).then(|| view.exit_distances_for(map, u.owner, open));
    let mut cur = u.pos;
    let mut rem = start_moves;
    let mut positions = vec![u.pos];
    let mut round = 0usize;
    let mut i = 0usize;

    while i < path.len() {
        if rem <= 0 {
            return None;
        }
        // Atomic hop across any contiguous run of visible stationary same-team military units,
        // matching `rules::movement` / `path::path_turns`.
        let end = crate::path::crossing_end(&path[i..], |h| {
            crossable_friendly_military(view, u, target, h, unit_hp, departing)
        })
        .map_or(i, |k| i + k);
        // A hop needs an unobstructed landing tile; it cannot jump directly onto an enemy target.
        if end > i && path[end] == target {
            return None;
        }

        let mut prev = cur;
        let mut hop_cost = 0i32;
        for (step_idx, &next) in path[i..=end].iter().enumerate() {
            if prev.distance(next) != 1 {
                return None;
            }
            if !crate::path::border_step(map, prev, next, open, exits.as_deref()) {
                return None;
            }
            let step_cost = step_move_cost(view, u, prev, next, target)?;
            // Enemy/neutral units and cities block intermediate tiles and hop landings (only a
            // non-hop final step may enter `target`).
            let entering_target = end == i && step_idx == 0 && next == target;
            if !entering_target && blocked_by_other(view, u.owner, next, unit_hp) {
                return None;
            }
            hop_cost += step_cost;
            prev = next;
        }

        let affordable = if end == i {
            crate::rules::movement::can_step(rem, u.max_moves, hop_cost)
        } else {
            rem >= hop_cost
        };
        if !affordable {
            return None;
        }

        round += 1;
        let landing = path[end];
        if landing == target {
            // Units cannot launch melee attacks directly from closed foreign territory
            // (`rules::movement`: `attacks_from_closed`).
            if !open(cur) {
                return None;
            }
            return Some((round, positions));
        }
        rem = (rem - hop_cost).max(0);
        cur = landing;
        positions.push(cur);
        i = end + 1;
    }
    None
}

struct TrackedMover {
    unit: UnitId,
    view_idx: usize,
    is_attacker: bool,
    pos: Hex,
    moves_left: i32,
    max_moves: i32,
    confirmed_path: Option<Vec<Hex>>,
    stop_on_block: bool,
    cursor: usize,
    goto: Hex,
    stopped: bool,
    positions: Vec<Hex>,
    arrival_round: Option<usize>,
}

#[derive(Clone, Copy)]
enum SimIntent {
    Attack,
    Move {
        to: Hex,
        cost: i32,
        steps_consumed: usize,
    },
}

struct MovementSimResult {
    /// Arrival round per melee attacker that reached `target` this turn.
    arrivals: BTreeMap<UnitId, usize>,
    /// Start-of-round position history for every tracked mover (attackers and automatically
    /// withdrawing friendly units), where `positions[r - 1]` is the tile at the start of round `r`.
    positions: BTreeMap<UnitId, Vec<Hex>>,
}

/// Simulate Wave 2 melee approaches together with automatic closed-land withdrawals
/// (`rules::movement::exit_plans`) round by round in unit-id order, using `path::border_step`,
/// `path::route_around_friends_on_grid_scaled_dir_cost`, `path::hop`, and `rules::movement::can_step`.
fn simulate_melee_movement(
    view: &PlayerView,
    target: Hex,
    melee_inputs: &[(UnitId, Vec<Hex>, bool)],
    unit_hp: &BTreeMap<UnitId, i32>,
    departing: &BTreeSet<UnitId>,
    staying: &BTreeSet<UnitId>,
) -> MovementSimResult {
    let map = view.tiles.terrain_map(view.width, view.height);
    let railways = view.research.known.contains(&TechId::Railways);
    let open = |owner: PlayerId, kind: UnitKind, h: Hex| -> bool {
        view.tile(h)
            .is_some_and(|t| view.passage_allowed(owner, kind, t.owner))
    };

    let mut exits_cache: Option<Vec<i32>> = None;
    let exit_plans = crate::rules::movement::exit_plans(view);
    let mut movers: Vec<TrackedMover> = Vec::new();
    let mut attacker_ids: BTreeSet<UnitId> = BTreeSet::new();

    for (unit_id, path, stop_on_block) in melee_inputs {
        let Some((view_idx, u)) = view.units.iter().enumerate().find(|(_, u)| {
            u.id == *unit_id
                && u.owner == view.me
                && u.military
                && u.max_moves > 0
                && crate::data::attacks_in_melee(u.kind)
        }) else {
            continue;
        };
        if u.pos == target || unit_hp.get(&u.id).copied().unwrap_or(u.hp) <= 0 {
            continue;
        }
        let start_moves = view.next_turn_moves(u, u.pos);
        if start_moves <= 0 {
            continue;
        }
        // A direct attack from closed land fails `check_exit` and falls back to automatic exit.
        let direct_from_closed = !open(u.owner, u.kind, u.pos)
            && ((path.is_empty() && u.pos.distance(target) == 1) || path.first() == Some(&target));
        if direct_from_closed {
            continue;
        }
        attacker_ids.insert(u.id);
        movers.push(TrackedMover {
            unit: u.id,
            view_idx,
            is_attacker: true,
            pos: u.pos,
            moves_left: start_moves,
            max_moves: u.max_moves,
            confirmed_path: (!path.is_empty()).then(|| path.clone()),
            stop_on_block: *stop_on_block,
            cursor: 0,
            goto: target,
            stopped: false,
            positions: Vec::new(),
            arrival_round: None,
        });
    }

    // Idle friendly military units in closed land withdraw automatically along `exit_plans(view)`.
    // Units attacking this target, listed in `departing` (accepted move order), or listed in
    // `staying` (accepted DisbandUnit order, which clears `goto` before movement and removes the
    // unit only after combat) do not follow the default automatic exit.
    for (unit_id, plan) in exit_plans {
        if attacker_ids.contains(&unit_id)
            || departing.contains(&unit_id)
            || staying.contains(&unit_id)
            || plan.path.is_empty()
        {
            continue;
        }
        let Some((view_idx, u)) = view.units.iter().enumerate().find(|(_, u)| {
            u.id == unit_id
                && u.owner == view.me
                && u.military
                && u.max_moves > 0
                && unit_hp.get(&u.id).copied().unwrap_or(u.hp) > 0
        }) else {
            continue;
        };
        let start_moves = view.next_turn_moves(u, u.pos);
        if start_moves <= 0 {
            continue;
        }
        let fallback_goto = *plan.path.last().expect("non-empty exit path");
        let (confirmed_path, stop_on_block, goto) = if plan.keep_route {
            (
                (!u.path.is_empty()).then(|| u.path.clone()),
                u.path_stop_on_block,
                u.goto.unwrap_or(fallback_goto),
            )
        } else {
            (Some(plan.path), true, fallback_goto)
        };
        movers.push(TrackedMover {
            unit: u.id,
            view_idx,
            is_attacker: false,
            pos: u.pos,
            moves_left: start_moves,
            max_moves: u.max_moves,
            confirmed_path,
            stop_on_block,
            cursor: 0,
            goto,
            stopped: false,
            positions: Vec::new(),
            arrival_round: None,
        });
    }

    movers.sort_by_key(|m| m.unit);
    let tracked_ids: BTreeSet<UnitId> = movers.iter().map(|m| m.unit).collect();

    // Max rounds is bounded by total moves + waiting rounds across movers.
    let max_rounds = (movers
        .iter()
        .map(|m| m.moves_left.max(0) as usize)
        .sum::<usize>()
        + 4)
    .clamp(8, 64);

    for round in 1..=max_rounds {
        if !movers.iter().any(|m| !m.stopped && m.moves_left > 0) {
            break;
        }
        for m in &mut movers {
            m.positions.push(m.pos);
        }

        // Snapshot stationary vs leaving friendly military occupancy at the start of `round`.
        let mut stationary_friends: BTreeMap<Hex, UnitId> = BTreeMap::new();
        let mut leaving_friends: BTreeSet<Hex> = BTreeSet::new();
        let mut charging_friends: BTreeSet<Hex> = BTreeSet::new();
        let mut allied_cities: BTreeSet<Hex> = BTreeSet::new();
        for c in view.cities.iter() {
            if !view.same_team(view.me, c.owner) && view.allied(view.me, c.owner) {
                allied_cities.insert(c.pos);
            }
        }
        for o in view.units.iter() {
            if !o.military
                || unit_hp.get(&o.id).copied().unwrap_or(o.hp) <= 0
                || tracked_ids.contains(&o.id)
            {
                continue;
            }
            if view.same_team(view.me, o.owner) {
                if departing.contains(&o.id) && !staying.contains(&o.id) {
                    if round == 1 {
                        leaving_friends.insert(o.pos);
                    }
                } else {
                    stationary_friends.insert(o.pos, o.id);
                }
            } else if view.allied(view.me, o.owner) {
                stationary_friends.insert(o.pos, o.id);
            }
        }
        for m in &movers {
            let attacking_in_place = m.is_attacker
                && !m.stopped
                && m.moves_left > 0
                && m.pos.distance(target) == 1
                && m.confirmed_path
                    .as_ref()
                    .is_none_or(|p| p.get(m.cursor) == Some(&target));
            if attacking_in_place {
                charging_friends.insert(m.pos);
            }
            if m.stopped || m.moves_left <= 0 || attacking_in_place {
                stationary_friends.insert(m.pos, m.unit);
            } else {
                leaving_friends.insert(m.pos);
            }
        }

        let mut reserved_hard: BTreeSet<Hex> = BTreeSet::new();
        let mut reserved_soft: BTreeSet<Hex> = BTreeSet::new();
        let mut intents: Vec<Option<SimIntent>> = vec![None; movers.len()];

        for mi in 0..movers.len() {
            if movers[mi].stopped || movers[mi].moves_left <= 0 {
                continue;
            }
            let u = &view.units[movers[mi].view_idx];
            let m_pos = movers[mi].pos;
            let m_goto = movers[mi].goto;
            let m_unit = movers[mi].unit;
            let m_moves = movers[mi].moves_left;
            let m_max_moves = movers[mi].max_moves;
            let is_attacker = movers[mi].is_attacker;
            let in_closed = !open(u.owner, u.kind, m_pos);
            let exits = if in_closed {
                Some(
                    exits_cache
                        .get_or_insert_with(|| {
                            view.exit_distances_for(map, view.me, |h| {
                                open(view.me, UnitKind::Scout, h)
                            })
                        })
                        .as_slice(),
                )
            } else {
                None
            };

            let edge_ok_cost = |a: Hex, b: Hex| -> Option<i32> {
                if !crate::path::border_step(map, a, b, |h| open(u.owner, u.kind, h), exits) {
                    return None;
                }
                step_move_cost(view, u, a, b, m_goto)
            };
            let blocked_tile = |h: Hex| -> bool {
                blocked_by_other(view, u.owner, h, unit_hp)
                    || (m_pos.distance(h) == 1 && reserved_hard.contains(&h))
            };
            let passable_tile = |h: Hex| -> bool {
                h != m_pos
                    && h != m_goto
                    && (allied_cities.contains(&h)
                        || stationary_friends.get(&h).is_some_and(|&id| id != m_unit))
            };
            let risky_tile = |h: Hex| -> bool { h != m_pos && leaving_friends.contains(&h) };
            let soft_tile =
                |h: Hex| -> bool { m_pos.distance(h) == 1 && reserved_soft.contains(&h) };
            let start_bonus = |h: Hex| map.turn_start_bonus(h, &view.rule_experiments, railways);

            // Check confirmed waypoints against the same validity test as `rules::movement::next_step`.
            // When blocked partway, stop if `stop_on_block` is set; otherwise clear the confirmed
            // path and fall back to dynamic routing around the block.
            let mut chosen_route: Option<(Vec<Hex>, bool)> = None;
            if let Some(ref p) = movers[mi].confirmed_path {
                let rem_path = &p[movers[mi].cursor..];
                let confirmed_ok = rem_path.last() == Some(&m_goto)
                    && rem_path.first().is_some_and(|&first| {
                        let is_charging = first != m_goto && charging_friends.contains(&first);
                        m_pos.distance(first) == 1
                            && edge_ok_cost(m_pos, first).is_some()
                            && (first == m_goto || !blocked_tile(first))
                            && (first == m_goto
                                || is_charging
                                || !passable_tile(first)
                                || crate::path::crossing_faults_with_bonus(
                                    rem_path,
                                    m_pos,
                                    edge_ok_cost,
                                    blocked_tile,
                                    passable_tile,
                                    m_max_moves,
                                    start_bonus,
                                )
                                .is_empty())
                    });
                if confirmed_ok {
                    chosen_route = Some((rem_path.to_vec(), true));
                } else if movers[mi].stop_on_block {
                    movers[mi].stopped = true;
                    continue;
                } else {
                    movers[mi].confirmed_path = None;
                }
            }

            if chosen_route.is_none() {
                struct SimCost<F>(F);
                impl<F: Fn(usize, usize) -> Option<i32>> crate::path::IndexedCost for SimCost<F> {
                    #[inline(always)]
                    fn edge_cost(&self, ai: usize, bi: usize, _dir: usize) -> Option<i32> {
                        (self.0)(ai, bi)
                    }
                }
                let cost_fn =
                    SimCost(|ai: usize, bi: usize| edge_ok_cost(map.hex_at(ai), map.hex_at(bi)));
                let route = crate::path::route_around_friends_on_grid_scaled_dir_cost(
                    map.width,
                    map.height,
                    map.has_roads(),
                    railways,
                    m_pos,
                    m_goto,
                    &cost_fn,
                    |bi| {
                        let t = &map.tiles[bi];
                        (t.is_road(), !t.terrain.is_land())
                    },
                    |bi| blocked_tile(map.hex_at(bi)),
                    |bi| passable_tile(map.hex_at(bi)),
                    |_| false,
                    |bi| risky_tile(map.hex_at(bi)),
                    (m_moves, m_max_moves),
                    |bi| soft_tile(map.hex_at(bi)),
                );
                // Match `rules::movement::next_step`: an attacker never walks away from its
                // target to go around hostile units/cities blocking the closer tiles in front.
                let closer = m_pos.distance(m_goto);
                let held = is_attacker
                    && route
                        .as_ref()
                        .and_then(|r| r.first())
                        .is_some_and(|step| step.distance(m_goto) > closer)
                    && m_pos.neighbors().into_iter().any(|nb| {
                        nb.distance(m_goto) < closer
                            && hostile_at(view, nb, unit_hp)
                            && edge_ok_cost(m_pos, nb).is_some()
                    });
                if !held && let Some(r) = route {
                    chosen_route = Some((r, false));
                }
            }

            let declared = chosen_route.and_then(|(route, is_confirmed)| {
                let first = *route.first()?;
                if first != m_goto && blocked_tile(first) {
                    return None;
                }
                let is_charging =
                    is_confirmed && first != m_goto && charging_friends.contains(&first);
                if first != m_goto && passable_tile(first) && !is_charging {
                    if let Some(k) = crate::path::crossing_end(&route, passable_tile) {
                        let mut prev = m_pos;
                        let mut total = Some(0i32);
                        for &h in &route[..=k] {
                            if prev.distance(h) != 1 {
                                total = None;
                                break;
                            }
                            let Some(c) = edge_ok_cost(prev, h) else {
                                total = None;
                                break;
                            };
                            total = total.map(|acc| acc + c);
                            prev = h;
                        }
                        if let Some(hop_cost) = total {
                            let landing = route[k];
                            let foe = blocked_by_other(view, u.owner, landing, unit_hp);
                            if !foe && hop_cost <= m_moves {
                                return Some(SimIntent::Move {
                                    to: landing,
                                    cost: hop_cost,
                                    steps_consumed: if is_confirmed { k + 1 } else { 0 },
                                });
                            } else if !foe && hop_cost <= m_max_moves + start_bonus(m_pos) {
                                // Affordable next turn: wait on `m_pos` without rerouting.
                                return None;
                            }
                        }
                    }
                    // No valid hop landing (e.g. enemy beyond): plain step into the friend,
                    // which fails in advance and stops.
                    let cost = edge_ok_cost(m_pos, first)?;
                    return crate::rules::movement::can_step(m_moves, m_max_moves, cost).then_some(
                        SimIntent::Move {
                            to: first,
                            cost,
                            steps_consumed: if is_confirmed { 1 } else { 0 },
                        },
                    );
                }
                let cost = edge_ok_cost(m_pos, first)?;
                if !crate::rules::movement::can_step(m_moves, m_max_moves, cost) {
                    return None;
                }
                if is_attacker && first == target {
                    (!in_closed).then_some(SimIntent::Attack)
                } else {
                    Some(SimIntent::Move {
                        to: first,
                        cost,
                        steps_consumed: if is_confirmed { 1 } else { 0 },
                    })
                }
            });

            match declared {
                Some(intent) => {
                    if let SimIntent::Move { to, cost, .. } = intent
                        && !reserved_hard.contains(&to)
                        && !reserved_soft.contains(&to)
                    {
                        let attacks_from_next = is_attacker && to.distance(target) == 1;
                        let pass_through = to != m_goto && m_moves > cost && !attacks_from_next;
                        if pass_through {
                            reserved_soft.insert(to);
                        } else {
                            reserved_hard.insert(to);
                        }
                    }
                    intents[mi] = Some(intent);
                }
                None => {
                    movers[mi].stopped = true;
                }
            }
        }

        // Phase 5: resolve advances. Lowest unit id wins contested tiles; chains depend on the
        // occupant vacating its tile.
        let mut can_advance = vec![false; movers.len()];
        let mut claimed: BTreeSet<Hex> = BTreeSet::new();
        let mut waiting: Vec<usize> = Vec::new();
        for (mi, intent) in intents.iter().enumerate() {
            if let Some(SimIntent::Move { to, .. }) = *intent {
                if claimed.insert(to) {
                    can_advance[mi] = true;
                } else {
                    waiting.push(mi);
                }
            }
        }
        // Fail any move onto a stationary friend or a non-advancing tracked mover (fixpoint).
        loop {
            let mut changed = false;
            for mi in 0..movers.len() {
                if !can_advance[mi] {
                    continue;
                }
                let Some(SimIntent::Move { to, .. }) = intents[mi] else {
                    continue;
                };
                if allied_cities.contains(&to) {
                    can_advance[mi] = false;
                    changed = true;
                    continue;
                }
                if let Some(&stat_id) = stationary_friends.get(&to)
                    && stat_id != movers[mi].unit
                    && !tracked_ids.contains(&stat_id)
                {
                    can_advance[mi] = false;
                    changed = true;
                    continue;
                }
                if let Some(occ_idx) = movers
                    .iter()
                    .position(|o| o.pos == to && o.unit != movers[mi].unit)
                    && !can_advance[occ_idx]
                {
                    can_advance[mi] = false;
                    if !movers[occ_idx].stopped
                        && !matches!(intents[occ_idx], Some(SimIntent::Attack))
                    {
                        waiting.push(mi);
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        let mut any_progress = false;
        for (mi, intent) in intents.iter().enumerate() {
            match *intent {
                Some(SimIntent::Attack) => {
                    movers[mi].arrival_round = Some(round);
                    movers[mi].stopped = true;
                    any_progress = true;
                }
                Some(SimIntent::Move {
                    to,
                    cost,
                    steps_consumed,
                }) => {
                    if can_advance[mi] {
                        movers[mi].pos = to;
                        movers[mi].moves_left = (movers[mi].moves_left - cost).max(0);
                        movers[mi].cursor += steps_consumed;
                        if movers[mi].moves_left == 0
                            || (!movers[mi].is_attacker && movers[mi].pos == movers[mi].goto)
                        {
                            movers[mi].stopped = true;
                        }
                        any_progress = true;
                    } else if !waiting.contains(&mi) {
                        movers[mi].stopped = true;
                    }
                }
                None => {}
            }
        }
        if !any_progress {
            break;
        }
    }

    let mut arrivals = BTreeMap::new();
    let mut positions = BTreeMap::new();
    for m in movers {
        if m.is_attacker
            && let Some(round) = m.arrival_round
        {
            arrivals.insert(m.unit, round);
        }
        if !m.positions.is_empty() {
            positions.insert(m.unit, m.positions);
        }
    }
    MovementSimResult {
        arrivals,
        positions,
    }
}

/// Whether `att`, starting in closed foreign territory, can legally leave closed land and make
/// melee contact with `target` in the same turn.
pub(super) fn can_leave_closed_and_attack(view: &PlayerView, att: &UnitView, target: Hex) -> bool {
    let start_moves = view.next_turn_moves(att, att.pos);
    if start_moves <= 0 || att.pos.distance(target) > start_moves {
        return false;
    }
    let sim = simulate_melee_movement(
        view,
        target,
        &[(att.id, Vec::new(), false)],
        &BTreeMap::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    sim.arrivals.contains_key(&att.id)
}

/// Forecast the combined wave outcome of `attacks` (queued + optional hovered candidate) and
/// automatic friendly city fire against the visible hostile field unit at `target`.
///
/// Deduplicates `attacks` by `UnitId` with last-entry-wins semantics so a hovered replacement order
/// for an already-queued unit is counted once. Returns `None` if `target` holds a known enemy city
/// (use [`super::forecast_city_assault`]), has no visible hostile military unit, or has zero legal
/// reachable attacks/city fire.
pub fn forecast_combined_attack(
    view: &PlayerView,
    target: Hex,
    attacks: &[CombinedAttackInput],
) -> Option<CombinedUnitForecast> {
    forecast_combined_attack_with_staying(view, target, attacks, &[], &[])
}

/// Like [`forecast_combined_attack`], but also accepts `departing`: viewer units with an accepted
/// non-attack move order away from their starting tiles this turn, so friendly-hop timing does not
/// treat vacating tiles as stationary occupancy and closed-land units with their own move order do
/// not follow the default automatic exit.
pub fn forecast_combined_attack_with_departing(
    view: &PlayerView,
    target: Hex,
    attacks: &[CombinedAttackInput],
    departing: &[UnitId],
) -> Option<CombinedUnitForecast> {
    forecast_combined_attack_with_staying(view, target, attacks, departing, &[])
}

/// Like [`forecast_combined_attack_with_departing`], also accepting `staying`: viewer units that
/// remain stationary on their starting tiles through movement without following automatic
/// closed-land exits (for example, units with a queued `Order::DisbandUnit`, which clears their
/// automatic exit before movement and removes them only after combat).
pub fn forecast_combined_attack_with_staying(
    view: &PlayerView,
    target: Hex,
    attacks: &[CombinedAttackInput],
    departing: &[UnitId],
    staying: &[UnitId],
) -> Option<CombinedUnitForecast> {
    // Scoped to hostile visible field units; enemy cities keep `forecast_city_assault`.
    if view
        .cities
        .iter()
        .any(|c| c.pos == target && is_enemy(view, c.owner))
    {
        return None;
    }
    let defender = view
        .units
        .iter()
        .find(|u| u.pos == target && is_enemy(view, u.owner) && u.military && u.hp > 0)?;

    // Deduplicate by unit id (last entry wins so a hovered replacement order counts once).
    let mut dedup: Vec<CombinedAttackInput> = Vec::with_capacity(attacks.len());
    for inp in attacks {
        if let Some(pos) = dedup.iter().position(|e| e.unit == inp.unit) {
            dedup[pos] = inp.clone();
        } else {
            dedup.push(inp.clone());
        }
    }

    // Visible automatic hostile city fire during Wave 1 against any visible unit: computed before
    // Wave 2 movement so units destroyed in Wave 1 neither trigger friendly hops nor fight/grant
    // adjacency bonuses (such as Spartan phalanx) in Wave 2.
    let mut incoming_city_fire: BTreeMap<UnitId, i32> = BTreeMap::new();
    let mut unit_hp: BTreeMap<UnitId, i32> = BTreeMap::new();
    for city in view.cities.iter().filter(|c| is_enemy(view, c.owner)) {
        let Some(hit_id) = city_strike_target(view, city) else {
            continue;
        };
        if let Some(u) = view.units.iter().find(|u| u.id == hit_id)
            && let Some(cs) = forecast_city_strike(view, city, u, u.pos)
        {
            *incoming_city_fire.entry(hit_id).or_default() += cs.damage;
        }
    }
    for (&id, &dmg) in &incoming_city_fire {
        if let Some(u) = view.units.iter().find(|u| u.id == id) {
            unit_hp.insert(id, (u.hp - dmg).max(0));
        }
    }

    // Friendly units leaving their starting tile in round 1 (from queued non-attack moves or
    // multi-step melee approaches in `dedup`) are NOT stationary occupancy for atomic hops.
    let staying_set: BTreeSet<UnitId> = staying.iter().copied().collect();
    let mut departing_set: BTreeSet<UnitId> = departing.iter().copied().collect();
    for inp in &dedup {
        if inp.kind == CombinedAttackKind::Melee
            && let Some(u) = view
                .units
                .iter()
                .find(|u| u.id == inp.unit && u.owner == view.me && u.military && u.max_moves > 0)
        {
            let steps_out = if let Some(&first) = inp.path.first() {
                first != target
            } else {
                u.pos.distance(target) > 1
            };
            if steps_out {
                departing_set.insert(u.id);
            }
        }
    }

    // Partition valid, reachable-this-turn viewer attacks into waves: Air, Ranged, and Melee
    // grouped by movement arrival round.
    let mut wave_air: Vec<(UnitId, UnitKind, i32, i32)> = Vec::new();
    let mut wave_ranged: Vec<(UnitId, UnitKind, i32, i32)> = Vec::new();
    let mut melee_inputs: Vec<(UnitId, Vec<Hex>, bool)> = Vec::new();
    let mut killed_melee_inputs: Vec<(UnitId, Vec<Hex>, bool)> = Vec::new();

    for inp in dedup {
        match inp.kind {
            CombinedAttackKind::Air => {
                let Some(plane) = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == inp.unit && a.owner == view.me)
                else {
                    continue;
                };
                let Some(bf) = forecast_air_strike(view, inp.unit, target) else {
                    continue;
                };
                let raw = combat::damage(
                    bf.attacker_strength.total,
                    bf.defender_strength.total,
                    combat::ROLL_MIN,
                );
                wave_air.push((plane.id, plane.kind, plane.hp, raw));
            }
            CombinedAttackKind::Ranged => {
                let Some(u) = view.units.iter().find(|u| {
                    u.id == inp.unit && u.owner == view.me && u.military && u.max_moves > 0
                }) else {
                    continue;
                };
                let Some(bf) = forecast_attack_mode(view, inp.unit, target, AttackMode::Ranged)
                else {
                    continue;
                };
                if !bf.ranged {
                    continue;
                }
                let raw = combat::damage(
                    bf.attacker_strength.total,
                    bf.defender_strength.total,
                    combat::ROLL_MIN,
                );
                wave_ranged.push((u.id, u.kind, u.hp, raw));
            }
            CombinedAttackKind::Melee => {
                let Some(u) = view.units.iter().find(|u| {
                    u.id == inp.unit
                        && u.owner == view.me
                        && u.military
                        && u.max_moves > 0
                        && crate::data::attacks_in_melee(u.kind)
                }) else {
                    continue;
                };
                if unit_hp.get(&u.id).copied().unwrap_or(u.hp) <= 0 {
                    killed_melee_inputs.push((u.id, inp.path, inp.stop_on_block));
                } else {
                    melee_inputs.push((u.id, inp.path, inp.stop_on_block));
                }
            }
        }
    }

    let sim = simulate_melee_movement(
        view,
        target,
        &melee_inputs,
        &unit_hp,
        &departing_set,
        &staying_set,
    );
    let mut melee_by_round: BTreeMap<usize, Vec<UnitId>> = BTreeMap::new();
    let mut melee_positions: BTreeMap<UnitId, Vec<Hex>> = sim.positions;
    let mut melee_count = 0usize;

    // Keep melee attackers in input order within each contact round.
    for (unit_id, _, _) in &melee_inputs {
        if let Some(&arrival_round) = sim.arrivals.get(unit_id) {
            melee_by_round
                .entry(arrival_round)
                .or_default()
                .push(*unit_id);
            melee_count += 1;
        }
    }
    // Report melee attackers killed by Wave 1 city fire if they would otherwise have reached
    // `target` this turn, without letting them occupy tiles or block living units in movement.
    for (unit_id, path, stop_on_block) in killed_melee_inputs {
        let mut alive_hp = unit_hp.clone();
        if let Some(u) = view.units.iter().find(|u| u.id == unit_id) {
            alive_hp.insert(unit_id, u.hp);
        }
        let solo = simulate_melee_movement(
            view,
            target,
            &[(unit_id, path, stop_on_block)],
            &alive_hp,
            &departing_set,
            &staying_set,
        );
        if let Some(&arrival_round) = solo.arrivals.get(&unit_id) {
            melee_by_round
                .entry(arrival_round)
                .or_default()
                .push(unit_id);
            if let Some(pos) = solo.positions.get(&unit_id) {
                melee_positions.insert(unit_id, pos.clone());
            }
            melee_count += 1;
        }
    }

    // Automatic friendly city fire in Wave 1: only viewer-owned walled cities whose visible
    // lowest-(hp, id) target in range 1..=2 is this defender.
    let mut city_fire: Vec<CombinedCityFire> = Vec::new();
    for city in view.cities.iter().filter(|c| c.owner == view.me) {
        if city_strike_target(view, city) != Some(defender.id) {
            continue;
        }
        if let Some(cs) = forecast_city_strike(view, city, defender, target) {
            city_fire.push(CombinedCityFire {
                city: city.id,
                city_name: city.name.clone(),
                damage: cs.damage,
            });
        }
    }
    city_fire.sort_by_key(|c| c.city);

    let total_sources = wave_air.len() + wave_ranged.len() + melee_count + city_fire.len();
    if total_sources == 0 {
        return None;
    }

    // Wave 1: Air + Ranged + Automatic City Fire from the common start-of-turn snapshot.
    let mut out_attacks: Vec<CombinedAttacker> =
        Vec::with_capacity(wave_air.len() + wave_ranged.len() + melee_count);
    let mut ranged_damage = 0i32;

    for (unit, kind, hp, raw) in wave_air {
        ranged_damage += raw;
        out_attacks.push(CombinedAttacker {
            unit,
            kind,
            attack_kind: CombinedAttackKind::Air,
            hp,
            damage_to_defender: raw,
            damage_to_attacker: 0,
            damage_before_contact: 0,
            contact: None,
            killed_before_contact: false,
            skipped_after_lethal_volley: false,
        });
    }
    for (unit, kind, hp, raw) in wave_ranged {
        ranged_damage += raw;
        out_attacks.push(CombinedAttacker {
            unit,
            kind,
            attack_kind: CombinedAttackKind::Ranged,
            hp,
            damage_to_defender: raw,
            damage_to_attacker: 0,
            damage_before_contact: 0,
            contact: None,
            killed_before_contact: false,
            skipped_after_lethal_volley: false,
        });
    }

    let city_fire_damage: i32 = city_fire.iter().map(|c| c.damage).sum();
    let hp_after_ranged = (defender.hp - ranged_damage - city_fire_damage).max(0);
    let killed_in_ranged = hp_after_ranged == 0;

    // Wave 2: Melee resolved round-by-round in arrival-round order.
    let mut melee_damage = 0i32;
    let mut total_reply = 0i32;
    let mut current_hp = hp_after_ranged;
    let mut counterattack_spent = false;
    let is_camp = view
        .barbarian_camps
        .iter()
        .any(|c| c.visible && c.pos == target);
    let mut entrant: Option<UnitId> = None;
    let pick_entrant = |round_ids: &[UnitId], unit_hp: &BTreeMap<UnitId, i32>| -> Option<UnitId> {
        round_ids
            .iter()
            .copied()
            .filter(|id| {
                view.units.iter().any(|u| {
                    u.id == *id
                        && unit_hp.get(id).copied().unwrap_or(u.hp) > 0
                        && !view.can_attack_peak(u.owner, u.kind, target)
                })
            })
            .min_by_key(|id| {
                let is_scout = view
                    .units
                    .iter()
                    .find(|u| u.id == *id)
                    .is_some_and(|u| u.kind == UnitKind::Scout);
                (is_camp && is_scout, *id)
            })
    };

    for (&round, round_ids) in &melee_by_round {
        if current_hp == 0 {
            // Target already fell in Wave 1 or an earlier melee contact round.
            for &id in round_ids {
                if let Some(u) = view.units.iter().find(|u| u.id == id) {
                    let pre_dmg = incoming_city_fire
                        .get(&u.id)
                        .copied()
                        .unwrap_or(0)
                        .min(u.hp);
                    out_attacks.push(CombinedAttacker {
                        unit: u.id,
                        kind: u.kind,
                        attack_kind: CombinedAttackKind::Melee,
                        hp: u.hp,
                        damage_to_defender: 0,
                        damage_to_attacker: 0,
                        damage_before_contact: pre_dmg,
                        contact: None,
                        killed_before_contact: pre_dmg >= u.hp,
                        skipped_after_lethal_volley: true,
                    });
                }
            }
            // Only a Wave 1 ranged/air/city-fire kill leaves later melee rounds to enter: if an
            // earlier melee contact round killed the defender and its attackers died, later-round
            // pursuers cancel via `movement::void_pursuit` rather than advancing.
            if entrant.is_none() && killed_in_ranged {
                entrant = pick_entrant(round_ids, &unit_hp);
            }
            continue;
        }

        // Snapshot for this contact round: defender at current_hp, surviving units at their
        // current HP, known casualties (from Wave 1 or earlier melee counterattacks) removed from
        // the unit list, and each melee attacker advanced to its known position at the start of
        // this round (its pre-contact origin hex for units making contact now) so positional
        // modifiers like `phalanx_neighbour` reflect the actual contact geometry.
        let mut round_view = view.clone();
        let mut units: Vec<UnitView> = Vec::with_capacity(view.units.len());
        for mut u in view.units.iter().cloned() {
            if u.id == defender.id {
                u.hp = current_hp;
            } else {
                if let Some(&hp) = unit_hp.get(&u.id) {
                    if hp <= 0 {
                        continue;
                    }
                    u.hp = hp;
                }
                if let Some(positions) = melee_positions.get(&u.id)
                    && let Some(&pos_now) =
                        positions.get((round - 1).min(positions.len().saturating_sub(1)))
                {
                    u.pos = pos_now;
                }
            }
            units.push(u);
        }
        round_view.units = units.into();

        struct PlannedMelee {
            unit: UnitId,
            kind: UnitKind,
            start_hp: i32,
            hp_before_round: i32,
            pre_contact_dmg: i32,
            contact: MeleeContact,
            raw_to_def: i32,
            raw_reply: i32,
        }
        let mut planned: Vec<PlannedMelee> = Vec::with_capacity(round_ids.len());
        let mut fell_before_contact: Vec<(UnitId, UnitKind, i32, i32)> = Vec::new();

        for &id in round_ids {
            let Some(orig_u) = view.units.iter().find(|u| u.id == id) else {
                continue;
            };
            let pre_contact_dmg = incoming_city_fire
                .get(&id)
                .copied()
                .unwrap_or(0)
                .min(orig_u.hp);
            let hp_now = unit_hp.get(&id).copied().unwrap_or(orig_u.hp);
            if hp_now <= 0 {
                fell_before_contact.push((orig_u.id, orig_u.kind, orig_u.hp, pre_contact_dmg));
                continue;
            }
            let Some(bf) = forecast_attack_mode(&round_view, id, target, AttackMode::Melee) else {
                continue;
            };
            let raw_to_def = combat::damage(
                bf.attacker_strength.total,
                bf.defender_strength.total,
                combat::ROLL_MIN,
            );
            let raw_reply = combat::damage(
                bf.defender_strength.total,
                bf.attacker_strength.total,
                combat::ROLL_MIN,
            );
            planned.push(PlannedMelee {
                unit: orig_u.id,
                kind: orig_u.kind,
                start_hp: orig_u.hp,
                hp_before_round: hp_now,
                pre_contact_dmg,
                contact: MeleeContact {
                    attacker_strength: bf.attacker_strength,
                    defender_strength: bf.defender_strength,
                    defender_hp: bf.defender_hp,
                    win_chance: bf.win_chance,
                    full_reply: bf.expected_damage_to_attacker,
                },
                raw_to_def,
                raw_reply,
            });
        }

        for (unit, kind, hp, pre_contact_dmg) in fell_before_contact {
            out_attacks.push(CombinedAttacker {
                unit,
                kind,
                attack_kind: CombinedAttackKind::Melee,
                hp,
                damage_to_defender: 0,
                damage_to_attacker: 0,
                damage_before_contact: pre_contact_dmg,
                contact: None,
                killed_before_contact: true,
                skipped_after_lethal_volley: false,
            });
        }

        if planned.is_empty() {
            continue;
        }

        // Shared counterattack (`rules::battle::split_counterattacks`): defender counterattacks
        // once per turn, in the first round where living melee attackers make contact, computed
        // against that round's strongest attacker (highest attack strength, then lowest id) and
        // split evenly among that round's attackers with the remainder to the strongest.
        let strongest_idx = planned
            .iter()
            .enumerate()
            .max_by_key(|(_, m)| (m.contact.attacker_strength.total, Reverse(m.unit)))
            .map(|(i, _)| i)
            .expect("nonempty planned melee");
        let shared_reply = if counterattack_spent {
            0
        } else {
            counterattack_spent = true;
            planned[strongest_idx].raw_reply
        };
        let n = planned.len() as i32;
        let mut round_damage = 0i32;

        for (i, m) in planned.into_iter().enumerate() {
            let share = (shared_reply / n
                + if i == strongest_idx {
                    shared_reply % n
                } else {
                    0
                })
            .min(m.hp_before_round);
            unit_hp.insert(m.unit, (m.hp_before_round - share).max(0));
            round_damage += m.raw_to_def;
            total_reply += share;
            out_attacks.push(CombinedAttacker {
                unit: m.unit,
                kind: m.kind,
                attack_kind: CombinedAttackKind::Melee,
                hp: m.start_hp,
                damage_to_defender: m.raw_to_def,
                damage_to_attacker: share,
                damage_before_contact: m.pre_contact_dmg,
                contact: Some(m.contact),
                killed_before_contact: false,
                skipped_after_lethal_volley: false,
            });
        }

        melee_damage += round_damage;
        current_hp = (current_hp - round_damage).max(0);
        if entrant.is_none() && current_hp == 0 {
            entrant = pick_entrant(round_ids, &unit_hp);
        }
    }

    let hp_after = current_hp;
    Some(CombinedUnitForecast {
        defender: defender.id,
        defender_owner: defender.owner,
        defender_kind: defender.kind,
        defender_hp: defender.hp,
        hp_after_ranged,
        hp_after,
        ranged_damage,
        city_fire_damage,
        melee_damage,
        killed_in_ranged,
        killed: hp_after == 0,
        total_reply,
        attacks: out_attacks,
        city_fire,
        entrant,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Order;
    use crate::data::KESHIG_KIND;
    use crate::game::spawn_unit;
    use crate::rules::resolve_tactical_turn;
    use crate::state::GameState;
    use crate::view::player_view;
    use crate::view::tests::{P0, P2, add_city, at, test_state};
    use crate::visibility;
    use std::collections::BTreeMap;

    fn flat_state(f0: Faction, f1: Faction) -> GameState {
        let mut s = test_state(16, 16);
        s.player_mut(P0).faction = f0;
        s.player_mut(P2).faction = f1;
        s
    }

    fn view0(s: &mut GameState) -> PlayerView {
        visibility::update_explored(s);
        player_view(s, P0)
    }

    fn spawn(s: &mut GameState, owner: PlayerId, kind: UnitKind, pos: Hex, hp: i32) -> UnitId {
        let id = spawn_unit(s, owner, kind, pos);
        s.units.get_mut(&id).unwrap().hp = hp;
        id
    }

    fn spawn_city(s: &mut GameState, owner: PlayerId, pos: Hex, walls: bool) -> CityId {
        let id = add_city(s, owner, pos, 3);
        if walls {
            s.cities
                .get_mut(&id)
                .unwrap()
                .buildings
                .insert(BuildingKind::Walls);
        }
        id
    }

    #[test]
    fn four_keshigs_vs_31hp_musketman_single_ranged_wave_matches_resolver_oracle() {
        let mut s = flat_state(Faction::Mongols, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Musketman, target, 31);
        let k1 = spawn(&mut s, P0, KESHIG_KIND, at(5, 6), 100);
        let k2 = spawn(&mut s, P0, KESHIG_KIND, at(7, 6), 100);
        let k3 = spawn(&mut s, P0, KESHIG_KIND, at(6, 5), 100);
        let k4 = spawn(&mut s, P0, KESHIG_KIND, at(6, 7), 100);

        let view = view0(&mut s);
        let inputs = [k1, k2, k3, k4].map(|unit| CombinedAttackInput {
            unit,
            kind: CombinedAttackKind::Ranged,
            path: Vec::new(),
            stop_on_block: false,
        });
        let f = forecast_combined_attack(&view, target, &inputs).expect("combined forecast");

        assert_eq!(f.defender, defender);
        assert_eq!(f.defender_hp, 31);
        assert_eq!(f.attacks.len(), 4);
        assert!(f.killed_in_ranged);
        assert!(f.killed);
        assert_eq!(f.hp_after_ranged, 0);
        assert_eq!(f.hp_after, 0);
        assert_eq!(f.melee_damage, 0);
        assert_eq!(f.total_reply, 0);
        // All 4 shots plan from the same 31-HP snapshot, so each deals identical damage.
        let d0 = f.attacks[0].damage_to_defender;
        assert!(
            d0 > 0 && d0 < 31,
            "single Keshig should not one-shot 31 health: {d0}"
        );
        assert!(f.attacks.iter().all(|a| a.damage_to_defender == d0));
        assert_eq!(f.ranged_damage, d0 * 4);

        // Tactical resolver oracle: defender is destroyed in the ranged wave.
        let orders_p0: Vec<Order> = [k1, k2, k3, k4]
            .into_iter()
            .map(|unit| Order::RangedAttack { unit, target })
            .collect();
        let mut map = BTreeMap::new();
        map.insert(P0, orders_p0);
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert!(!oracle.units.contains_key(&defender));
    }

    #[test]
    fn mixed_ranged_and_melee_nonlethal_volley_carries_damage_into_melee_matching_oracle() {
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let archer = spawn(&mut s, P0, UnitKind::Archer, at(4, 6), 100);
        let m1 = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 100);
        let m2 = spawn(&mut s, P0, UnitKind::Spearman, at(7, 6), 100);

        let view = view0(&mut s);
        let inputs = [
            CombinedAttackInput {
                unit: archer,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: m2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view, target, &inputs).expect("combined forecast");

        assert!(!f.killed_in_ranged);
        assert!(f.hp_after_ranged > 0 && f.hp_after_ranged < 100);
        assert!(f.melee_damage > 0);
        assert!(f.total_reply > 0);
        assert!(f.attacks.iter().all(|a| !a.skipped_after_lethal_volley));

        // Oracle check: resolve_tactical_turn matches defender HP after and both melee replies!
        let orders_p0 = vec![
            Order::RangedAttack {
                unit: archer,
                target,
            },
            Order::MoveUnit {
                unit: m1,
                to: target,
            },
            Order::MoveUnit {
                unit: m2,
                to: target,
            },
        ];
        let mut map = BTreeMap::new();
        map.insert(P0, orders_p0);
        let (oracle, _) = resolve_tactical_turn(&s, &map);

        let oracle_def_hp = oracle.units.get(&defender).map_or(0, |u| u.hp);
        assert_eq!(f.hp_after, oracle_def_hp);
        assert_eq!(f.killed, oracle_def_hp == 0);
        for a in f
            .attacks
            .iter()
            .filter(|a| a.attack_kind == CombinedAttackKind::Melee)
        {
            let oracle_hp = oracle.units.get(&a.unit).map_or(0, |u| u.hp);
            assert_eq!(a.hp - a.damage_to_attacker, oracle_hp);
        }
    }

    #[test]
    fn mixed_ranged_and_melee_lethal_volley_leaves_zero_melee_damage_and_reply() {
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Archer, target, 20);
        let a1 = spawn(&mut s, P0, UnitKind::Archer, at(4, 6), 100);
        let m1 = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 100);

        let view = view0(&mut s);
        let inputs = [
            CombinedAttackInput {
                unit: a1,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view, target, &inputs).expect("combined forecast");

        assert!(f.killed_in_ranged);
        assert!(f.killed);
        assert_eq!(f.hp_after_ranged, 0);
        assert_eq!(f.hp_after, 0);
        assert_eq!(f.melee_damage, 0);
        assert_eq!(f.total_reply, 0);
        let melee_row = f.attacks.iter().find(|a| a.unit == m1).expect("melee row");
        assert!(melee_row.skipped_after_lethal_volley);
        assert_eq!(melee_row.damage_to_defender, 0);
        assert_eq!(melee_row.damage_to_attacker, 0);

        // Oracle check: defender dies in ranged wave, melee takes 0 damage.
        let orders_p0 = vec![
            Order::RangedAttack { unit: a1, target },
            Order::MoveUnit {
                unit: m1,
                to: target,
            },
        ];
        let mut map = BTreeMap::new();
        map.insert(P0, orders_p0);
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert!(!oracle.units.contains_key(&defender));
        assert_eq!(oracle.units[&m1].hp, 100);
    }

    #[test]
    fn automatic_city_fire_is_reported_separately_and_respects_lowest_hp_selection() {
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let city = spawn_city(&mut s, P0, at(5, 6), true);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 80);
        let archer = spawn(&mut s, P0, UnitKind::Archer, at(4, 6), 100);

        let inputs = [CombinedAttackInput {
            unit: archer,
            kind: CombinedAttackKind::Ranged,
            path: Vec::new(),
            stop_on_block: false,
        }];
        // Case A: defender is the only (hence weakest) enemy in range -> city fires at it.
        let view_a = view0(&mut s);
        let fa = forecast_combined_attack(&view_a, target, &inputs).expect("forecast A");
        assert_eq!(fa.city_fire.len(), 1);
        assert_eq!(fa.city_fire[0].city, city);
        assert!(fa.city_fire_damage > 0);
        assert_eq!(
            fa.hp_after_ranged,
            (80 - fa.ranged_damage - fa.city_fire_damage).max(0)
        );

        // Oracle check for Case A:
        let orders_p0 = vec![Order::RangedAttack {
            unit: archer,
            target,
        }];
        let mut map = BTreeMap::new();
        map.insert(P0, orders_p0);
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), fa.hp_after);

        // Case B: a weaker visible enemy in range 2 draws the automatic shot instead.
        let _weaker = spawn(&mut s, P2, UnitKind::Spearman, at(5, 7), 40);
        let view_b = view0(&mut s);
        let fb = forecast_combined_attack(&view_b, target, &inputs).expect("forecast B");
        assert!(fb.city_fire.is_empty());
        assert_eq!(fb.city_fire_damage, 0);
        assert_eq!(fb.hp_after_ranged, (80 - fb.ranged_damage).max(0));
    }

    #[test]
    fn queued_replacement_counts_unit_once_and_unreachable_attacks_are_excluded() {
        let mut s = flat_state(Faction::Mongols, Faction::Germany);
        let target = at(6, 6);
        let _defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let keshig = spawn(&mut s, P0, KESHIG_KIND, at(5, 6), 100);
        let far_spear = spawn(&mut s, P0, UnitKind::Spearman, at(1, 1), 100);
        let far_archer = spawn(&mut s, P0, UnitKind::Archer, at(1, 2), 100);

        let view = view0(&mut s);
        // Keshig already queued Melee, hovered Ranged replaces it; far units cannot reach this turn.
        let inputs = [
            CombinedAttackInput {
                unit: keshig,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: far_spear,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: far_archer,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: keshig,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view, target, &inputs).expect("combined forecast");
        assert_eq!(f.attacks.len(), 1);
        assert_eq!(f.attacks[0].unit, keshig);
        assert_eq!(f.attacks[0].attack_kind, CombinedAttackKind::Ranged);
        assert_eq!(f.melee_damage, 0);
    }

    #[test]
    fn unseen_state_invariance_and_enemy_city_exclusion() {
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let _defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let a1 = spawn(&mut s, P0, UnitKind::Archer, at(5, 6), 100);
        let m1 = spawn(&mut s, P0, UnitKind::Spearman, at(6, 5), 100);
        let inputs = [
            CombinedAttackInput {
                unit: a1,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];

        let base = forecast_combined_attack(&view0(&mut s), target, &inputs).expect("base");

        // Add hidden enemy units far in the fog (out of P0's vision): forecast must be identical.
        spawn(&mut s, P2, UnitKind::Spearman, at(14, 14), 10);
        spawn(&mut s, P2, UnitKind::Knight, at(15, 14), 100);
        let with_hidden =
            forecast_combined_attack(&view0(&mut s), target, &inputs).expect("with hidden");
        assert_eq!(base, with_hidden);

        // Enemy city on target returns None (cities keep `forecast_city_assault`).
        spawn_city(&mut s, P2, target, false);
        assert!(forecast_combined_attack(&view0(&mut s), target, &inputs).is_none());
    }

    #[test]
    fn staggered_melee_contact_rounds_match_resolver_oracle() {
        // Case A: Round-1 attacker wounds defender and takes the full unsplit counterattack;
        // Round-2 attacker (2 tiles away) meets the wounded defender with 0 counterattack.
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let r1 = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 100);
        let r2 = spawn(&mut s, P0, UnitKind::Horseman, at(8, 6), 100);

        let view = view0(&mut s);
        let inputs = [
            CombinedAttackInput {
                unit: r1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: r2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view, target, &inputs).expect("staggered forecast");
        let a1 = f.attacks.iter().find(|a| a.unit == r1).expect("round 1");
        let a2 = f.attacks.iter().find(|a| a.unit == r2).expect("round 2");
        assert!(a1.damage_to_attacker > 0);
        assert_eq!(a2.damage_to_attacker, 0);
        assert_eq!(f.total_reply, a1.damage_to_attacker);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: r1,
                    to: target,
                },
                Order::MoveUnit {
                    unit: r2,
                    to: target,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&r1).map_or(0, |u| u.hp),
            a1.damage_to_attacker
        );
        assert_eq!(oracle.units.get(&r2).map_or(0, |u| u.hp), 100);

        // Case B: Round-1 attacker destroys a low-health defender; Round-2 attacker is skipped.
        let mut s2 = flat_state(Faction::Rome, Faction::Germany);
        let def2 = spawn(&mut s2, P2, UnitKind::Spearman, target, 20);
        let m1 = spawn(&mut s2, P0, UnitKind::Spearman, at(5, 6), 100);
        let m2 = spawn(&mut s2, P0, UnitKind::Horseman, at(8, 6), 100);
        let f2 = forecast_combined_attack(
            &view0(&mut s2),
            target,
            &[
                CombinedAttackInput {
                    unit: m1,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: m2,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("lethal round 1 forecast");
        assert!(f2.killed);
        let b1 = f2.attacks.iter().find(|a| a.unit == m1).expect("m1");
        let b2 = f2.attacks.iter().find(|a| a.unit == m2).expect("m2");
        assert!(b1.damage_to_defender >= 20);
        assert_eq!(b2.damage_to_defender, 0);
        assert_eq!(b2.damage_to_attacker, 0);
        assert!(b2.skipped_after_lethal_volley);

        let mut map2 = BTreeMap::new();
        map2.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: m1,
                    to: target,
                },
                Order::MoveUnit {
                    unit: m2,
                    to: target,
                },
            ],
        );
        let (oracle2, _) = resolve_tactical_turn(&s2, &map2);
        assert!(!oracle2.units.contains_key(&def2));
        assert_eq!(
            100 - oracle2.units.get(&m1).map_or(0, |u| u.hp),
            b1.damage_to_attacker
        );
        assert_eq!(oracle2.units.get(&m2).map_or(0, |u| u.hp), 100);
    }

    #[test]
    fn pre_contact_enemy_city_fire_wounds_and_kills_melee_attackers_matching_oracle() {
        // Case A: Visible enemy walled city wounds m1 in Wave 1 before Wave 2 melee contact.
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let _enemy_city = spawn_city(&mut s, P2, at(4, 6), true);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let m1 = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 60);
        let m2 = spawn(&mut s, P0, UnitKind::Spearman, at(7, 6), 100);

        let inputs = [
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: m2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view0(&mut s), target, &inputs)
            .expect("wounded pre-contact forecast");
        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: m1,
                    to: target,
                },
                Order::MoveUnit {
                    unit: m2,
                    to: target,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);

        // Case B: Visible enemy walled city destroys a low-health m1 in Wave 1 before melee,
        // so m1 deals 0 melee damage and m2 takes the full unsplit counterattack.
        let mut s2 = flat_state(Faction::Rome, Faction::Germany);
        let _enemy_city2 = spawn_city(&mut s2, P2, at(4, 6), true);
        let def2 = spawn(&mut s2, P2, UnitKind::Spearman, target, 100);
        let low = spawn(&mut s2, P0, UnitKind::Spearman, at(5, 6), 5);
        let healthy = spawn(&mut s2, P0, UnitKind::Spearman, at(7, 6), 100);

        let f2 = forecast_combined_attack(
            &view0(&mut s2),
            target,
            &[
                CombinedAttackInput {
                    unit: low,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: healthy,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("killed pre-contact forecast");
        let a_low = f2.attacks.iter().find(|a| a.unit == low).expect("low");
        let a_healthy = f2
            .attacks
            .iter()
            .find(|a| a.unit == healthy)
            .expect("healthy");
        assert_eq!(a_low.damage_to_defender, 0);
        assert_eq!(a_low.damage_to_attacker, 0);
        assert!(a_low.contact.is_none());
        assert_eq!(
            a_healthy.contact.as_ref().unwrap().full_reply,
            a_healthy.damage_to_attacker
        );
        assert!(a_healthy.damage_to_defender > 0);
        assert_eq!(f2.total_reply, a_healthy.damage_to_attacker);

        let mut map2 = BTreeMap::new();
        map2.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: low,
                    to: target,
                },
                Order::MoveUnit {
                    unit: healthy,
                    to: target,
                },
            ],
        );
        let (oracle2, _) = resolve_tactical_turn(&s2, &map2);
        assert!(!oracle2.units.contains_key(&low));
        assert_eq!(oracle2.units.get(&def2).map_or(0, |u| u.hp), f2.hp_after);
        assert_eq!(
            100 - oracle2.units.get(&healthy).map_or(0, |u| u.hp),
            a_healthy.damage_to_attacker
        );
    }

    #[test]
    fn confirmed_detour_path_delays_melee_contact_round_matching_oracle() {
        // Both attackers start adjacent to the stationary target, but `detour` has a confirmed
        // 2-step MoveUnitPath ([at(7, 5), target]). The resolver resolves `direct` in round 1
        // (taking the full unsplit counterattack) and `detour` in round 2 (meeting the wounded
        // defender with 0 counterattack).
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let direct = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 100);
        let detour_pos = at(7, 6);
        let detour = spawn(&mut s, P0, UnitKind::Horseman, detour_pos, 100);
        let detour_mid = detour_pos
            .neighbors()
            .into_iter()
            .find(|&h| h.distance(target) == 1)
            .expect("common neighbor");
        let detour_path = vec![detour_mid, target];

        let view = view0(&mut s);
        let inputs = [
            CombinedAttackInput {
                unit: direct,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: detour,
                kind: CombinedAttackKind::Melee,
                path: detour_path.clone(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view, target, &inputs).expect("detour forecast");
        let a_direct = f.attacks.iter().find(|a| a.unit == direct).expect("direct");
        let a_detour = f.attacks.iter().find(|a| a.unit == detour).expect("detour");
        assert!(a_direct.damage_to_attacker > 0);
        assert_eq!(a_detour.damage_to_attacker, 0);
        assert_eq!(f.total_reply, a_direct.damage_to_attacker);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: direct,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: detour,
                    to: target,
                    path: detour_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&direct).map_or(0, |u| u.hp),
            a_direct.damage_to_attacker
        );
        assert_eq!(oracle.units.get(&detour).map_or(0, |u| u.hp), 100);
    }

    #[test]
    fn spartan_pre_contact_hoplite_casualty_removes_phalanx_bonus_matching_oracle() {
        // Two adjacent Spartan Hoplites (Spearmen) attack the same enemy. A visible enemy walled
        // city destroys the low-health Hoplite in Wave 1 before melee contact; removing that
        // casualty from the post-volley unit list ensures `phalanx_neighbour` does not grant the
        // surviving Hoplite a phalanx bonus.
        let mut s = flat_state(Faction::Sparta, Faction::Germany);
        let target = at(6, 6);
        let _enemy_city = spawn_city(&mut s, P2, at(4, 6), true);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let doomed = spawn(&mut s, P0, UnitKind::Spearman, at(5, 6), 5);
        let survivor = spawn(&mut s, P0, UnitKind::Spearman, at(6, 5), 100);

        let inputs = [
            CombinedAttackInput {
                unit: doomed,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: survivor,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let f = forecast_combined_attack(&view0(&mut s), target, &inputs)
            .expect("spartan pre-contact forecast");
        let a_doomed = f.attacks.iter().find(|a| a.unit == doomed).expect("doomed");
        let a_survivor = f
            .attacks
            .iter()
            .find(|a| a.unit == survivor)
            .expect("survivor");
        assert_eq!(a_doomed.damage_to_defender, 0);
        assert_eq!(a_doomed.damage_to_attacker, 0);
        assert!(a_doomed.killed_before_contact);
        assert_eq!(a_doomed.damage_before_contact, 5);
        assert!(!a_survivor.killed_before_contact);
        assert_eq!(a_survivor.damage_before_contact, 0);
        assert!(a_survivor.damage_to_defender > 0);
        assert_eq!(f.total_reply, a_survivor.damage_to_attacker);

        // Compare against a lone Spartan Hoplite with no phalanx neighbour: damage must match
        // identically, proving the Wave-1 casualty did not grant a phalanx bonus.
        let mut s_lone = flat_state(Faction::Sparta, Faction::Germany);
        let _def_lone = spawn(&mut s_lone, P2, UnitKind::Spearman, target, 100);
        let lone = spawn(&mut s_lone, P0, UnitKind::Spearman, at(6, 5), 100);
        let f_lone = forecast_combined_attack(
            &view0(&mut s_lone),
            target,
            &[CombinedAttackInput {
                unit: lone,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            }],
        )
        .expect("lone spartan forecast");
        assert_eq!(a_survivor.damage_to_defender, f_lone.melee_damage);
        assert_eq!(a_survivor.damage_to_attacker, f_lone.total_reply);

        // Tactical resolver oracle must match both defender HP and surviving Hoplite HP.
        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: doomed,
                    to: target,
                },
                Order::MoveUnit {
                    unit: survivor,
                    to: target,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert!(!oracle.units.contains_key(&doomed));
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&survivor).map_or(0, |u| u.hp),
            a_survivor.damage_to_attacker
        );
    }

    #[test]
    fn later_melee_round_updates_pre_contact_position_for_phalanx_matching_oracle() {
        let target = at(6, 6);
        let direct_pos = at(5, 6);
        let detour_start = at(7, 6);
        let detour_mid = detour_start
            .neighbors()
            .into_iter()
            .find(|&h| h.distance(target) == 1 && h.distance(direct_pos) >= 2)
            .expect("detour mid adjacent to target and detour_start, not direct_pos");
        let detour_path = vec![detour_mid, target];

        // Case A (leaving phalanx): stationary Hoplite stands adjacent to detour_start, not
        // detour_mid. At turn start `detour` has a phalanx neighbour, but after stepping to
        // detour_mid in round 1 it attacks in round 2 without phalanx support.
        let leave_buddy_pos = detour_start
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != detour_mid
                    && h.distance(detour_mid) >= 2
                    && h.distance(direct_pos) >= 2
                    && h.distance(target) >= 2
            })
            .expect("leave buddy hex");
        let mut s_leave = flat_state(Faction::Sparta, Faction::Germany);
        let def_a = spawn(&mut s_leave, P2, UnitKind::Spearman, target, 100);
        let dir_a = spawn(&mut s_leave, P0, UnitKind::Spearman, direct_pos, 100);
        let det_a = spawn(&mut s_leave, P0, UnitKind::Spearman, detour_start, 100);
        let _buddy_a = spawn(&mut s_leave, P0, UnitKind::Spearman, leave_buddy_pos, 100);

        let f_leave = forecast_combined_attack(
            &view0(&mut s_leave),
            target,
            &[
                CombinedAttackInput {
                    unit: dir_a,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: det_a,
                    kind: CombinedAttackKind::Melee,
                    path: detour_path.clone(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("leave phalanx forecast");

        let mut map_a = BTreeMap::new();
        map_a.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: dir_a,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: det_a,
                    to: target,
                    path: detour_path.clone(),
                    stop_on_block: false,
                },
            ],
        );
        let (oracle_a, _) = resolve_tactical_turn(&s_leave, &map_a);
        assert_eq!(
            oracle_a.units.get(&def_a).map_or(0, |u| u.hp),
            f_leave.hp_after
        );

        // Case B (gaining phalanx): stationary Hoplite stands adjacent to detour_mid, not
        // detour_start. `detour` gains phalanx support at detour_mid before round-2 contact,
        // dealing strictly more damage than Case A.
        let gain_buddy_pos = detour_mid
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != detour_start
                    && h.distance(detour_start) >= 2
                    && h.distance(direct_pos) >= 2
                    && h.distance(target) >= 2
            })
            .expect("gain buddy hex");
        let mut s_gain = flat_state(Faction::Sparta, Faction::Germany);
        let def_b = spawn(&mut s_gain, P2, UnitKind::Spearman, target, 100);
        let dir_b = spawn(&mut s_gain, P0, UnitKind::Spearman, direct_pos, 100);
        let det_b = spawn(&mut s_gain, P0, UnitKind::Spearman, detour_start, 100);
        let _buddy_b = spawn(&mut s_gain, P0, UnitKind::Spearman, gain_buddy_pos, 100);

        let f_gain = forecast_combined_attack(
            &view0(&mut s_gain),
            target,
            &[
                CombinedAttackInput {
                    unit: dir_b,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: det_b,
                    kind: CombinedAttackKind::Melee,
                    path: detour_path.clone(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("gain phalanx forecast");

        let d_leave = f_leave
            .attacks
            .iter()
            .find(|a| a.unit == det_a)
            .expect("det_a")
            .damage_to_defender;
        let d_gain = f_gain
            .attacks
            .iter()
            .find(|a| a.unit == det_b)
            .expect("det_b")
            .damage_to_defender;
        assert!(
            d_gain > d_leave,
            "gaining phalanx at pre-contact waypoint should deal more damage ({d_gain} > {d_leave})"
        );

        let mut map_b = BTreeMap::new();
        map_b.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: dir_b,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: det_b,
                    to: target,
                    path: detour_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle_b, _) = resolve_tactical_turn(&s_gain, &map_b);
        assert_eq!(
            oracle_b.units.get(&def_b).map_or(0, |u| u.hp),
            f_gain.hp_after
        );
    }

    #[test]
    fn first_round_counterattack_hoplite_casualty_removes_phalanx_bonus_in_round_two() {
        // A low-health Spartan Hoplite attacks in round 1 and is destroyed by the defender's
        // counterattack. A second Spartan Hoplite arrives in round 2 onto a hex adjacent to where
        // the fallen Hoplite stood: because the round-1 casualty is removed from the round-2
        // snapshot, the round-2 Hoplite must NOT receive a phantom phalanx bonus.
        let target = at(6, 6);
        let r1_pos = at(5, 6);
        let r2_mid = r1_pos
            .neighbors()
            .into_iter()
            .find(|&h| h.distance(target) == 1)
            .expect("common neighbor of r1_pos and target");
        let r2_start = r2_mid
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target && h != r1_pos && h.distance(r1_pos) >= 2 && h.distance(target) == 2
            })
            .expect("r2 start 2 steps from target via r2_mid");
        let r2_path = vec![r2_mid, target];

        let mut s = flat_state(Faction::Sparta, Faction::Germany);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let doomed_r1 = spawn(&mut s, P0, UnitKind::Spearman, r1_pos, 5);
        let second_r2 = spawn(&mut s, P0, UnitKind::Spearman, r2_start, 100);

        let f = forecast_combined_attack(
            &view0(&mut s),
            target,
            &[
                CombinedAttackInput {
                    unit: doomed_r1,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: second_r2,
                    kind: CombinedAttackKind::Melee,
                    path: r2_path.clone(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("counterattack casualty forecast");

        let a1 = f.attacks.iter().find(|a| a.unit == doomed_r1).expect("r1");
        let a2 = f.attacks.iter().find(|a| a.unit == second_r2).expect("r2");
        assert_eq!(a1.damage_to_attacker, 5);
        assert_eq!(a2.damage_to_attacker, 0);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: doomed_r1,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: second_r2,
                    to: target,
                    path: r2_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert!(!oracle.units.contains_key(&doomed_r1));
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(oracle.units.get(&second_r2).map_or(0, |u| u.hp), 100);
    }

    #[test]
    fn friendly_hop_over_stationary_unit_shares_round_two_contact_matching_oracle() {
        // Horseman at (3,6) hops over a stationary friendly Spearman at (4,6) to (5,6) in round 1
        // and attacks the defender at (6,6) in round 2 — making contact in the SAME round 2 as a
        // second Horseman approaching from (8,6) through (7,6). Both share the defender's single
        // counterattack in round 2.
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let hopper = spawn(&mut s, P0, UnitKind::Horseman, at(3, 6), 100);
        let _stationary = spawn(&mut s, P0, UnitKind::Spearman, at(4, 6), 100);
        let partner = spawn(&mut s, P0, UnitKind::Horseman, at(8, 6), 100);
        let hop_path = vec![at(4, 6), at(5, 6), target];
        let partner_path = vec![at(7, 6), target];

        // Confirmed MoveUnitPath forecast:
        let f = forecast_combined_attack(
            &view0(&mut s),
            target,
            &[
                CombinedAttackInput {
                    unit: hopper,
                    kind: CombinedAttackKind::Melee,
                    path: hop_path.clone(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("friendly hop forecast");

        let a_hop = f.attacks.iter().find(|a| a.unit == hopper).expect("hopper");
        let a_partner = f
            .attacks
            .iter()
            .find(|a| a.unit == partner)
            .expect("partner");
        assert!(a_hop.damage_to_attacker > 0);
        assert!(a_partner.damage_to_attacker > 0);
        assert_eq!(
            f.total_reply,
            a_hop.damage_to_attacker + a_partner.damage_to_attacker
        );

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnitPath {
                    unit: hopper,
                    to: target,
                    path: hop_path,
                    stop_on_block: false,
                },
                Order::MoveUnitPath {
                    unit: partner,
                    to: target,
                    path: partner_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&hopper).map_or(0, |u| u.hp),
            a_hop.damage_to_attacker
        );
        assert_eq!(
            100 - oracle.units.get(&partner).map_or(0, |u| u.hp),
            a_partner.damage_to_attacker
        );
    }

    #[test]
    fn departing_friend_does_not_trigger_hop_matching_oracle() {
        // Same setup as `friendly_hop_over_stationary_unit_shares_round_two_contact_matching_oracle`,
        // except the friendly Spearman at (4,6) has a queued move out to (4,5). Because (4,6) is
        // vacating in round 1, the Horseman at (3,6) steps onto (4,6) in round 1, (5,6) in round 2,
        // and attacks (6,6) in round 3 — after `partner` already took the full counterattack in
        // round 2.
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let hopper = spawn(&mut s, P0, UnitKind::Horseman, at(3, 6), 100);
        let departing_friend = spawn(&mut s, P0, UnitKind::Spearman, at(4, 6), 100);
        let partner = spawn(&mut s, P0, UnitKind::Horseman, at(8, 6), 100);
        let hop_path = vec![at(4, 6), at(5, 6), target];
        let partner_path = vec![at(7, 6), target];

        let f = forecast_combined_attack_with_departing(
            &view0(&mut s),
            target,
            &[
                CombinedAttackInput {
                    unit: hopper,
                    kind: CombinedAttackKind::Melee,
                    path: hop_path.clone(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
                    stop_on_block: false,
                },
            ],
            &[departing_friend],
        )
        .expect("departing friend forecast");

        let a_hop = f.attacks.iter().find(|a| a.unit == hopper).expect("hopper");
        let a_partner = f
            .attacks
            .iter()
            .find(|a| a.unit == partner)
            .expect("partner");
        assert_eq!(a_hop.damage_to_attacker, 0);
        assert!(a_partner.damage_to_attacker > 0);
        assert_eq!(f.total_reply, a_partner.damage_to_attacker);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnitPath {
                    unit: hopper,
                    to: target,
                    path: hop_path,
                    stop_on_block: false,
                },
                Order::MoveUnit {
                    unit: departing_friend,
                    to: at(4, 5),
                },
                Order::MoveUnitPath {
                    unit: partner,
                    to: target,
                    path: partner_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&hopper).map_or(0, |u| u.hp),
            a_hop.damage_to_attacker
        );
        assert_eq!(
            100 - oracle.units.get(&partner).map_or(0, |u| u.hp),
            a_partner.damage_to_attacker
        );
    }

    #[test]
    fn wave_one_city_fire_killed_friend_does_not_trigger_hop_matching_oracle() {
        // Same setup, except the friend at (4,6) is low-health and destroyed by visible Wave 1
        // hostile city fire before movement starts. Because (4,6) is empty before movement,
        // `hopper` advances step-by-step and arrives in round 3 (taking 0 reply), matching oracle.
        let mut s = flat_state(Faction::Rome, Faction::Germany);
        let target = at(6, 6);
        let _enemy_city = spawn_city(&mut s, P2, at(4, 4), true);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let hopper = spawn(&mut s, P0, UnitKind::Horseman, at(3, 6), 100);
        let doomed_friend = spawn(&mut s, P0, UnitKind::Spearman, at(4, 6), 5);
        let partner = spawn(&mut s, P0, UnitKind::Horseman, at(8, 6), 100);
        let hop_path = vec![at(4, 6), at(5, 6), target];
        let partner_path = vec![at(7, 6), target];

        let f = forecast_combined_attack(
            &view0(&mut s),
            target,
            &[
                CombinedAttackInput {
                    unit: hopper,
                    kind: CombinedAttackKind::Melee,
                    path: hop_path.clone(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("wave-1 killed friend forecast");

        let a_hop = f.attacks.iter().find(|a| a.unit == hopper).expect("hopper");
        let a_partner = f
            .attacks
            .iter()
            .find(|a| a.unit == partner)
            .expect("partner");
        assert_eq!(a_hop.damage_to_attacker, 0);
        assert!(a_partner.damage_to_attacker > 0);
        assert_eq!(f.total_reply, a_partner.damage_to_attacker);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnitPath {
                    unit: hopper,
                    to: target,
                    path: hop_path,
                    stop_on_block: false,
                },
                Order::MoveUnitPath {
                    unit: partner,
                    to: target,
                    path: partner_path,
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert!(!oracle.units.contains_key(&doomed_friend));
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);
        assert_eq!(
            100 - oracle.units.get(&hopper).map_or(0, |u| u.hp),
            a_hop.damage_to_attacker
        );
        assert_eq!(
            100 - oracle.units.get(&partner).map_or(0, |u| u.hp),
            a_partner.damage_to_attacker
        );
    }

    #[test]
    fn combined_forecast_supports_currency_coast_embarkation_and_blocks_without_currency_or_on_ocean()
     {
        let mut s = flat_state(Faction::Germany, Faction::Rome);
        let target = Hex::new(6, 6);
        let coast_approach = Hex::new(7, 6);
        let ocean_tile = Hex::new(6, 7);
        s.map.get_mut(target).unwrap().terrain = Terrain::Coast;
        s.map.get_mut(coast_approach).unwrap().terrain = Terrain::Coast;
        s.map.get_mut(ocean_tile).unwrap().terrain = Terrain::Ocean;

        let sp1 = spawn(&mut s, P0, UnitKind::Spearman, Hex::new(5, 6), 100);
        let sp2 = spawn(&mut s, P0, UnitKind::Spearman, Hex::new(8, 6), 100);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        s.player_mut(P2).techs.insert(TechId::Currency);

        let inputs = [
            CombinedAttackInput {
                unit: sp1,
                kind: CombinedAttackKind::Melee,
                path: vec![],
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: sp2,
                kind: CombinedAttackKind::Melee,
                path: vec![],
                stop_on_block: false,
            },
        ];

        // Without Sailing (even with Currency), neither land Spearman can enter Coast.
        s.player_mut(P0).techs.insert(TechId::Currency);
        assert!(
            forecast_combined_attack(&view0(&mut s), target, &inputs).is_none(),
            "land units without Sailing must not forecast melee attacks into Coast"
        );

        // With Sailing, both Spearmen (adjacent + 2-step Coast route) get a combined forecast
        // that matches the tactical turn oracle.
        s.player_mut(P0).techs.insert(TechId::Sailing);
        let v = view0(&mut s);
        let f = forecast_combined_attack(&v, target, &inputs)
            .expect("Sailing Spearmen should get combined forecast against embarked Coast target");
        assert_eq!(f.attacks.len(), 2);
        assert!(f.melee_damage > 0);

        // Explicit Coast waypoint paths must also succeed with Sailing.
        let f_explicit = forecast_combined_attack(
            &v,
            target,
            &[
                CombinedAttackInput {
                    unit: sp1,
                    kind: CombinedAttackKind::Melee,
                    path: vec![target],
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: sp2,
                    kind: CombinedAttackKind::Melee,
                    path: vec![coast_approach, target],
                    stop_on_block: false,
                },
            ],
        )
        .expect("explicit Coast paths with Sailing should succeed");
        assert_eq!(f_explicit.hp_after, f.hp_after);
        assert_eq!(f_explicit.total_reply, f.total_reply);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: sp1,
                    to: target,
                },
                Order::MoveUnit {
                    unit: sp2,
                    to: target,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(oracle.units.get(&defender).map_or(0, |u| u.hp), f.hp_after);

        // Ocean remains impassable even with Currency.
        let mut s_ocean = flat_state(Faction::Germany, Faction::Rome);
        s_ocean.player_mut(P0).techs.insert(TechId::Currency);
        s_ocean.map.get_mut(ocean_tile).unwrap().terrain = Terrain::Ocean;
        let o1 = spawn(&mut s_ocean, P0, UnitKind::Spearman, Hex::new(5, 7), 100);
        let o2 = spawn(&mut s_ocean, P0, UnitKind::Spearman, Hex::new(7, 7), 100);
        spawn(&mut s_ocean, P2, UnitKind::Spearman, ocean_tile, 100);
        assert!(
            forecast_combined_attack(
                &view0(&mut s_ocean),
                ocean_tile,
                &[
                    CombinedAttackInput {
                        unit: o1,
                        kind: CombinedAttackKind::Melee,
                        path: vec![],
                        stop_on_block: false,
                    },
                    CombinedAttackInput {
                        unit: o2,
                        kind: CombinedAttackKind::Melee,
                        path: vec![],
                        stop_on_block: false,
                    },
                ],
            )
            .is_none(),
            "Ocean tiles must remain impassable in combined forecasts even with Currency"
        );
    }

    #[test]
    fn combined_forecast_pathless_prefers_land_over_coast_matching_phalanx_and_oracle() {
        let mut s = flat_state(Faction::Sparta, Faction::Rome);
        s.player_mut(P0).techs.insert(TechId::Sailing);
        let hoplite_pos = Hex::new(4, 4);
        let coast_mid = Hex::new(4, 5);
        let land_mid = Hex::new(5, 4);
        let ally_pos = Hex::new(6, 4);
        let target = Hex::new(5, 5);
        let archer_pos = Hex::new(5, 7);
        s.map.get_mut(coast_mid).unwrap().terrain = Terrain::Coast;

        let hoplite = spawn(&mut s, P0, UnitKind::Spearman, hoplite_pos, 100);
        spawn(&mut s, P0, UnitKind::Spearman, ally_pos, 100);
        let archer = spawn(&mut s, P0, UnitKind::Archer, archer_pos, 100);
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);

        let v = view0(&mut s);
        let pathless = forecast_combined_attack(
            &v,
            target,
            &[
                CombinedAttackInput {
                    unit: archer,
                    kind: CombinedAttackKind::Ranged,
                    path: vec![],
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![],
                    stop_on_block: false,
                },
            ],
        )
        .expect("pathless combined forecast");

        let explicit_land = forecast_combined_attack(
            &v,
            target,
            &[
                CombinedAttackInput {
                    unit: archer,
                    kind: CombinedAttackKind::Ranged,
                    path: vec![],
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![land_mid, target],
                    stop_on_block: false,
                },
            ],
        )
        .expect("explicit land combined forecast");

        let explicit_coast = forecast_combined_attack(
            &v,
            target,
            &[
                CombinedAttackInput {
                    unit: archer,
                    kind: CombinedAttackKind::Ranged,
                    path: vec![],
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![coast_mid, target],
                    stop_on_block: false,
                },
            ],
        )
        .expect("explicit coast combined forecast");

        assert!(
            explicit_coast.melee_damage > 0,
            "explicit Coast path with Sailing must still attack"
        );
        assert!(
            explicit_land.melee_damage > explicit_coast.melee_damage,
            "land approach via (5,4) must gain phalanx support over Coast (4,5)"
        );
        assert_eq!(pathless.hp_after, explicit_land.hp_after);
        assert_eq!(pathless.melee_damage, explicit_land.melee_damage);
        assert_eq!(pathless.total_reply, explicit_land.total_reply);

        let mut map = BTreeMap::new();
        map.insert(
            P0,
            vec![
                Order::RangedAttack {
                    unit: archer,
                    target,
                },
                Order::MoveUnit {
                    unit: hoplite,
                    to: target,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &map);
        assert_eq!(
            oracle.units.get(&defender).map_or(0, |u| u.hp),
            pathless.hp_after
        );
    }

    #[test]
    fn combined_forecast_and_resolution_agree_on_unbridged_one_sided_and_bridged_river_edges() {
        // Two-move Spearman at (4,5) crossing river edge (4,5)-(5,5) to attack target at (6,5).
        // Unbridged and one-sided-road both cost 2 moves to cross onto (5,5), stopping before
        // contact; roads on both sides bridge the river (cost 1), allowing the attack on (6,5).
        for (name, road_a, road_b, can_reach) in [
            ("unbridged", 0u8, 0u8, false),
            ("one-sided-road", 0u8, 1u8, false),
            ("bridged", 1u8, 1u8, true),
        ] {
            let mut s = flat_state(Faction::Germany, Faction::Rome);
            let start = Hex::new(4, 5);
            let mid = Hex::new(5, 5);
            let target = Hex::new(6, 5);
            let dir = start.direction_to(mid).unwrap();
            s.map.get_mut(start).unwrap().river |= 1 << dir;
            s.map.get_mut(mid).unwrap().river |= 1 << ((dir + 3) % 6);
            s.map.get_mut(start).unwrap().road = road_a;
            s.map.get_mut(mid).unwrap().road = road_b;

            let attacker = spawn(&mut s, P0, UnitKind::Spearman, start, 100);
            let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
            let v = view0(&mut s);

            let forecast = forecast_combined_attack(
                &v,
                target,
                &[CombinedAttackInput {
                    unit: attacker,
                    kind: CombinedAttackKind::Melee,
                    path: vec![mid, target],
                    stop_on_block: false,
                }],
            );
            let mut map = BTreeMap::new();
            map.insert(
                P0,
                vec![Order::MoveUnitPath {
                    unit: attacker,
                    to: target,
                    path: vec![mid, target],
                    stop_on_block: false,
                }],
            );
            let (oracle, _) = resolve_tactical_turn(&s, &map);
            let resolved_hp = oracle.units.get(&defender).map_or(0, |u| u.hp);
            if can_reach {
                let f = forecast.unwrap_or_else(|| panic!("{name}: bridged crossing should reach"));
                assert_eq!(
                    f.hp_after, resolved_hp,
                    "{name}: forecast must match resolved health on bridged river"
                );
                assert!(
                    resolved_hp < 100,
                    "{name}: bridged attacker must deal damage"
                );
            } else {
                assert!(
                    forecast.is_none(),
                    "{name}: unbridged/one-sided-road river crossing must not forecast contact"
                );
                assert_eq!(
                    resolved_hp, 100,
                    "{name}: unbridged/one-sided-road attacker must stop before contact"
                );
            }
        }
    }

    #[test]
    fn combined_ranged_forecast_includes_units_that_fired_on_previous_turn() {
        // Regression for #1462: after a unit fires or fights, `GameState` (and `PlayerView`) holds
        // `moves_left == 0` until `rules::units::reset_turn` refreshes it at the start of the next
        // turn's resolution. Combined ranged forecasts must still include all 3 units.
        let mut s = flat_state(Faction::Mongols, Faction::Celts);
        let target = Hex::new(6, 5);
        let k1 = spawn(&mut s, P0, KESHIG_KIND, Hex::new(5, 5), 100);
        let k2 = spawn(&mut s, P0, KESHIG_KIND, Hex::new(4, 6), 100);
        let k3 = spawn(&mut s, P0, KESHIG_KIND, Hex::new(6, 4), 100);
        let def = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let decoy = spawn(&mut s, P2, UnitKind::Spearman, Hex::new(5, 6), 100);

        // Turn 1: all 3 Keshigs fire at the decoy so turn resolution leaves them with moves_left = 0.
        let mut turn1_orders = BTreeMap::new();
        turn1_orders.insert(
            P0,
            vec![
                Order::RangedAttack {
                    unit: k1,
                    target: Hex::new(5, 6),
                },
                Order::RangedAttack {
                    unit: k2,
                    target: Hex::new(5, 6),
                },
                Order::RangedAttack {
                    unit: k3,
                    target: Hex::new(5, 6),
                },
            ],
        );
        let (mut s2, _) = resolve_tactical_turn(&s, &turn1_orders);
        let _ = decoy;
        for uid in [k1, k2, k3] {
            assert_eq!(
                s2.units[&uid].moves_left, 0,
                "unit {uid:?} should have moves_left == 0 after firing on previous turn"
            );
        }

        // Turn 2 planning: all 3 Keshigs now target `def` at `target`.
        let v = view0(&mut s2);
        let inputs = [
            CombinedAttackInput {
                unit: k1,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: k2,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: k3,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let forecast = forecast_combined_attack(&v, target, &inputs)
            .expect("combined ranged forecast must include units with moves_left == 0");
        assert_eq!(forecast.attacks.len(), 3, "all 3 Keshigs must be included");

        let mut turn2_orders = BTreeMap::new();
        turn2_orders.insert(
            P0,
            vec![
                Order::RangedAttack { unit: k1, target },
                Order::RangedAttack { unit: k2, target },
                Order::RangedAttack { unit: k3, target },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s2, &turn2_orders);
        let resolved_hp = oracle.units.get(&def).map_or(0, |u| u.hp);
        assert_eq!(
            forecast.hp_after, resolved_hp,
            "combined ranged forecast must match next turn's resolved health"
        );
    }

    #[test]
    fn combined_melee_forecast_includes_units_with_zero_moves_left_from_previous_turn() {
        // Same simultaneous-turn invariant for melee charges (including multi-step approaches).
        let mut s = flat_state(Faction::Germany, Faction::Rome);
        let target = Hex::new(6, 5);
        let a1 = spawn(&mut s, P0, UnitKind::Spearman, Hex::new(5, 5), 100);
        let a2 = spawn(&mut s, P0, UnitKind::Spearman, Hex::new(4, 6), 100);
        let def = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        // Simulate both units having exhausted their movement on the previous turn.
        s.units.get_mut(&a1).unwrap().moves_left = 0;
        s.units.get_mut(&a2).unwrap().moves_left = 0;

        let v = view0(&mut s);
        let forecast = forecast_combined_attack(
            &v,
            target,
            &[
                CombinedAttackInput {
                    unit: a1,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: a2,
                    kind: CombinedAttackKind::Melee,
                    path: vec![Hex::new(5, 6), target],
                    stop_on_block: false,
                },
            ],
        )
        .expect("combined melee forecast must include units with moves_left == 0");
        assert_eq!(forecast.attacks.len(), 2, "both Spearmen must be included");

        let mut orders = BTreeMap::new();
        orders.insert(
            P0,
            vec![
                Order::MoveUnit {
                    unit: a1,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: a2,
                    to: target,
                    path: vec![Hex::new(5, 6), target],
                    stop_on_block: false,
                },
            ],
        );
        let (oracle, _) = resolve_tactical_turn(&s, &orders);
        let resolved_hp = oracle.units.get(&def).map_or(0, |u| u.hp);
        assert_eq!(
            forecast.hp_after, resolved_hp,
            "combined melee forecast must match next turn's resolved health"
        );
    }

    /// 3-player flat state with full diplomacy: P0 at War with P2 and at Peace (closed borders)
    /// with P1. Faraway Settlers keep all players alive through full `resolve_turn`.
    fn closed_border_state() -> GameState {
        use crate::diplomacy::RelationState;
        use crate::game::blank_game;
        use crate::state::Map;
        use crate::view::tests::P1;

        let mut setup = crate::GameSetup::all_ai(77);
        setup.width = 16;
        setup.height = 16;
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
            p.faction = Faction::Germany;
        }
        let mut s = blank_game(&setup, Map::new(16, 16, Terrain::Grassland));
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = if r.between(TeamId(0), TeamId(2)) {
                RelationState::War
            } else {
                RelationState::Peace
            };
        }
        for p in &mut s.players {
            p.gold = 10_000;
        }
        add_city(&mut s, P0, at(1, 1), 1);
        add_city(&mut s, P1, at(14, 1), 1);
        add_city(&mut s, P2, at(14, 14), 1);
        s
    }

    fn explore_all(s: &mut GameState) {
        let n = s.map.len();
        for p in &mut s.players {
            for i in 0..n {
                p.explored.set(i);
            }
        }
        visibility::update_explored(s);
    }

    fn resolve_and_check_battles(
        s: &GameState,
        orders_p0: Vec<Order>,
        defender: UnitId,
        forecast: Option<&CombinedUnitForecast>,
        label: &str,
    ) {
        let mut map = BTreeMap::new();
        map.insert(P0, orders_p0.clone());
        let (resolved, events) = crate::rules::resolve_turn(s, &map);

        let mut actual_attackers: BTreeMap<UnitId, (i32, i32)> = BTreeMap::new();
        for ev in &events {
            if let crate::events::Event::Battle {
                attacker: crate::events::Attacker::Unit(att_id),
                defender: crate::events::Defender::Unit { unit: def, .. },
                damage_to_defender,
                damage_to_attacker,
                ..
            } = ev
                && *def == defender
            {
                let e = actual_attackers.entry(*att_id).or_default();
                e.0 += *damage_to_defender;
                e.1 += *damage_to_attacker;
            }
        }
        let leveled = events
            .iter()
            .any(|e| matches!(e, crate::events::Event::UnitPromoted { .. }));

        match forecast {
            None => {
                assert!(
                    actual_attackers.is_empty(),
                    "{label}: forecast was None but resolution had battles: {actual_attackers:?}\norders={orders_p0:?}\nunits={:?}\nresolved_units={:?}",
                    s.units
                        .values()
                        .map(|u| (
                            u.id,
                            u.owner,
                            u.kind,
                            u.pos,
                            s.map.get(u.pos).and_then(|t| t.owner)
                        ))
                        .collect::<Vec<_>>(),
                    resolved
                        .units
                        .values()
                        .map(|u| (u.id, u.owner, u.kind, u.pos, u.hp))
                        .collect::<Vec<_>>(),
                );
            }
            Some(f) => {
                let pred_attackers: BTreeMap<UnitId, (i32, i32)> = f
                    .attacks
                    .iter()
                    .filter(|a| !a.skipped_after_lethal_volley && !a.killed_before_contact)
                    .map(|a| (a.unit, (a.damage_to_defender, a.damage_to_attacker)))
                    .collect();
                let map_dump: Vec<_> = s
                    .units
                    .values()
                    .find(|u| u.id == defender)
                    .map(|d| d.pos.within(3))
                    .into_iter()
                    .flatten()
                    .filter_map(|h| {
                        let t = s.map.get(h)?;
                        (t.owner.is_some() || t.terrain != Terrain::Grassland)
                            .then_some((h, t.terrain, t.owner))
                    })
                    .collect();
                assert_eq!(
                    pred_attackers.keys().copied().collect::<Vec<_>>(),
                    actual_attackers.keys().copied().collect::<Vec<_>>(),
                    "{label}: attacker set mismatch (pred={pred_attackers:?}, actual={actual_attackers:?})\norders={orders_p0:?}\nunits={:?}\nmap_special={map_dump:?}\nresolved_units={:?}",
                    s.units
                        .values()
                        .map(|u| (
                            u.id,
                            u.owner,
                            u.kind,
                            u.pos,
                            s.map.get(u.pos).and_then(|t| t.owner)
                        ))
                        .collect::<Vec<_>>(),
                    resolved
                        .units
                        .values()
                        .map(|u| (u.id, u.owner, u.kind, u.pos, u.hp))
                        .collect::<Vec<_>>(),
                );
                let pred_def_dmg: i32 = f.ranged_damage + f.melee_damage + f.city_fire_damage;
                let actual_def_dmg: i32 = actual_attackers.values().map(|(d, _)| *d).sum();
                assert_eq!(
                    pred_def_dmg, actual_def_dmg,
                    "{label}: total raw defender damage mismatch"
                );
                let actual_reply: i32 = actual_attackers.values().map(|(_, r)| *r).sum();
                assert_eq!(f.total_reply, actual_reply, "{label}: total reply mismatch");
                if !leveled {
                    let resolved_def_hp = resolved.units.get(&defender).map_or(0, |u| u.hp);
                    assert_eq!(
                        f.hp_after, resolved_def_hp,
                        "{label}: defender health mismatch (pred={}, actual={resolved_def_hp})",
                        f.hp_after
                    );
                }
                for a in &f.attacks {
                    if a.attack_kind == CombinedAttackKind::Melee && !leveled {
                        let expected_hp =
                            (a.hp - a.damage_before_contact - a.damage_to_attacker).max(0);
                        let actual_hp = resolved.units.get(&a.unit).map_or(0, |u| u.hp);
                        assert_eq!(
                            expected_hp, actual_hp,
                            "{label}: attacker {:?} health mismatch (pred={expected_hp}, actual={actual_hp})",
                            a.unit
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn closed_land_attacker_leaving_and_attacking_same_turn_matches_resolve_turn() {
        use crate::view::tests::P1;

        // Case 1a: Attacker starts in P1's closed territory, steps onto open tile `exit_tile` in
        // round 1, and attacks P2's field unit at `target` in round 2 — both alone and alongside
        // an open-land attacker, and for both MoveUnit and explicit MoveUnitPath.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let open_pos = at(7, 6);
        let exit_tile = at(9, 6);
        let closed_start = at(10, 6);
        s.map.get_mut(closed_start).unwrap().owner = Some(P1);

        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let open_att = spawn(&mut s, P0, UnitKind::Spearman, open_pos, 100);
        let closed_att = spawn(&mut s, P0, UnitKind::Spearman, closed_start, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        // Single-unit melee forecast must include the unit starting in closed land when it can
        // leave closed land and reach the target this turn.
        assert!(
            forecast_attack_mode(&view, closed_att, target, AttackMode::Melee).is_some(),
            "closed-land melee attacker that can exit and attack this turn must have a forecast"
        );

        // Alone (pathless MoveUnit):
        let solo_forecast = forecast_combined_attack(
            &view,
            target,
            &[CombinedAttackInput {
                unit: closed_att,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            }],
        )
        .expect("solo closed-land attacker forecast");
        assert_eq!(solo_forecast.attacks.len(), 1);
        assert_eq!(solo_forecast.attacks[0].unit, closed_att);
        let solo_orders = vec![Order::MoveUnit {
            unit: closed_att,
            to: target,
        }];
        assert!(crate::validate_orders(&s, P0, &solo_orders).is_empty());
        resolve_and_check_battles(&s, solo_orders, defender, Some(&solo_forecast), "solo");

        // Combined with open-land attacker (both MoveUnit and explicit MoveUnitPath):
        for explicit in [false, true] {
            let path = if explicit {
                vec![exit_tile, target]
            } else {
                Vec::new()
            };
            let forecast = forecast_combined_attack(
                &view,
                target,
                &[
                    CombinedAttackInput {
                        unit: open_att,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
                        stop_on_block: false,
                    },
                    CombinedAttackInput {
                        unit: closed_att,
                        kind: CombinedAttackKind::Melee,
                        path: path.clone(),
                        stop_on_block: false,
                    },
                ],
            )
            .expect("combined forecast with closed-land attacker");
            assert_eq!(
                forecast.attacks.len(),
                2,
                "both open and closed-land attackers must be counted (explicit={explicit})"
            );
            let orders = vec![
                Order::MoveUnit {
                    unit: open_att,
                    to: target,
                },
                if explicit {
                    Order::MoveUnitPath {
                        unit: closed_att,
                        to: target,
                        path,
                        stop_on_block: false,
                    }
                } else {
                    Order::MoveUnit {
                        unit: closed_att,
                        to: target,
                    }
                },
            ];
            assert!(crate::validate_orders(&s, P0, &orders).is_empty());
            resolve_and_check_battles(
                &s,
                orders,
                defender,
                Some(&forecast),
                if explicit { "explicit" } else { "pathless" },
            );
        }
    }

    #[test]
    fn closed_land_direct_attack_blocked_but_open_detour_and_deep_horseman_match_resolve_turn() {
        use crate::view::tests::P1;

        // Case 1b: Unit starts in closed land adjacent to open `target`.
        // - Direct pathless MoveUnit is blocked (`attacks_from_closed`) and refused by validation.
        // - Explicit MoveUnitPath stepping out to open `open_side` first, then attacking `target`,
        //   is accepted and strikes in round 2.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let closed_adj = at(9, 6);
        let open_side = closed_adj
            .neighbors()
            .into_iter()
            .find(|&h| h.distance(target) == 1)
            .expect("common open neighbor");
        s.map.get_mut(closed_adj).unwrap().owner = Some(P1);

        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let attacker = spawn(&mut s, P0, UnitKind::Spearman, closed_adj, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        assert!(
            forecast_attack_mode(&view, attacker, target, AttackMode::Melee).is_none(),
            "direct melee attack from adjacent closed land must be rejected"
        );
        assert!(
            forecast_combined_attack(
                &view,
                target,
                &[CombinedAttackInput {
                    unit: attacker,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                }],
            )
            .is_none()
        );
        assert!(
            !crate::validate_orders(
                &s,
                P0,
                &[Order::MoveUnit {
                    unit: attacker,
                    to: target,
                }]
            )
            .is_empty()
        );

        let detour_path = vec![open_side, target];
        let detour_orders = vec![Order::MoveUnitPath {
            unit: attacker,
            to: target,
            path: detour_path.clone(),
            stop_on_block: false,
        }];
        assert!(crate::validate_orders(&s, P0, &detour_orders).is_empty());
        let detour_forecast = forecast_combined_attack(
            &view,
            target,
            &[CombinedAttackInput {
                unit: attacker,
                kind: CombinedAttackKind::Melee,
                path: detour_path,
                stop_on_block: false,
            }],
        )
        .expect("explicit exit-then-attack forecast");
        resolve_and_check_battles(
            &s,
            detour_orders,
            defender,
            Some(&detour_forecast),
            "adjacent closed detour",
        );

        // Case 1c: Two tiles deep in closed land.
        // Spearman (2 moves) cannot leave closed land and still attack; Horseman (4 moves) can.
        let mut s2 = closed_border_state();
        let target2 = at(6, 6);
        let exit_open = at(7, 6);
        let closed_ring1 = at(8, 6);
        let closed_ring2 = at(9, 6);
        // Make all neighbors of closed_ring2 closed so it is strictly 2 steps from open land.
        for h in closed_ring2.within(1) {
            if h != exit_open && h != target2 {
                s2.map.get_mut(h).unwrap().owner = Some(P1);
            }
        }
        s2.map.get_mut(closed_ring1).unwrap().owner = Some(P1);

        let def2 = spawn(&mut s2, P2, UnitKind::Spearman, target2, 100);
        let slow = spawn(&mut s2, P0, UnitKind::Spearman, closed_ring2, 100);
        // Spotter keeps `def2` in sight (3 tiles away from `closed_ring2`).
        spawn(&mut s2, P0, UnitKind::Scout, at(5, 6), 100);
        explore_all(&mut s2);
        let v_slow = player_view(&s2, P0);
        assert!(forecast_attack_mode(&v_slow, slow, target2, AttackMode::Melee).is_none());
        let f_slow = forecast_combined_attack(
            &v_slow,
            target2,
            &[CombinedAttackInput {
                unit: slow,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            }],
        );
        assert!(f_slow.is_none());
        resolve_and_check_battles(
            &s2,
            vec![Order::MoveUnit {
                unit: slow,
                to: target2,
            }],
            def2,
            None,
            "deep closed spearman",
        );

        s2.units.get_mut(&slow).unwrap().kind = UnitKind::Horseman;
        s2.units.get_mut(&slow).unwrap().moves_left = 4;
        explore_all(&mut s2);
        let v_fast = player_view(&s2, P0);
        assert!(forecast_attack_mode(&v_fast, slow, target2, AttackMode::Melee).is_some());
        let f_fast = forecast_combined_attack(
            &v_fast,
            target2,
            &[CombinedAttackInput {
                unit: slow,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            }],
        )
        .expect("deep closed horseman forecast");
        resolve_and_check_battles(
            &s2,
            vec![Order::MoveUnit {
                unit: slow,
                to: target2,
            }],
            def2,
            Some(&f_fast),
            "deep closed horseman",
        );
    }

    #[test]
    fn idle_friend_withdrawing_onto_detour_same_round_blocks_higher_id_attacker_matching_resolve_turn()
     {
        use crate::view::tests::P1;

        // Case 2a: Front attacker `front` strikes `target` directly. Rear attacker `rear` must
        // detour through `detour` because `blocked_tile` is closed land. An idle lower-ID friend
        // `withdrawer` in closed land automatically withdraws onto `detour` in round 1 (stopping
        // there), preventing `rear` from reaching `target` this turn.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let front_pos = at(7, 6);
        let rear_pos = at(9, 5);
        // Common neighbors of rear_pos=(9,5) and target=(8,6):
        let shared: Vec<Hex> = rear_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target) == 1)
            .collect();
        assert_eq!(shared.len(), 2);
        let blocked_tile = shared[0];
        let detour = shared[1];
        // Pick a tile adjacent to `detour` (not target, not rear_pos, not blocked_tile) for the
        // idle friend, and surround it with P1 closed land so its sole automatic exit is `detour`.
        let withdrawer_pos = detour
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != rear_pos
                    && h != blocked_tile
                    && h != front_pos
                    && h.distance(target) >= 2
            })
            .expect("withdrawer start tile");
        s.map.get_mut(blocked_tile).unwrap().owner = Some(P1);
        s.map.get_mut(withdrawer_pos).unwrap().owner = Some(P1);
        for nb in withdrawer_pos.neighbors() {
            if nb != detour && nb != target && nb != rear_pos && nb != front_pos {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        // Also close the remaining neighbor of rear_pos that isn't detour so rear cannot go
        // around in 2 moves, making `detour` strictly required.
        for nb in rear_pos.neighbors() {
            if nb != detour && nb != target {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s.map.get_mut(rear_pos).unwrap().owner = None;
        s.map.get_mut(detour).unwrap().owner = None;
        s.map.get_mut(target).unwrap().owner = None;
        s.map.get_mut(front_pos).unwrap().owner = None;

        // Spawn `withdrawer` BEFORE `rear` so withdrawer.id < rear.id.
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let withdrawer = spawn(&mut s, P0, UnitKind::Spearman, withdrawer_pos, 100);
        let front = spawn(&mut s, P0, UnitKind::Spearman, front_pos, 100);
        let rear = spawn(&mut s, P0, UnitKind::Spearman, rear_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        let w_view = view.units.iter().find(|u| u.id == withdrawer).unwrap();
        assert_eq!(
            w_view.exit_path.as_deref(),
            Some(&[detour][..]),
            "idle friend must automatically withdraw onto `detour`"
        );

        for explicit in [false, true] {
            let path = if explicit {
                vec![detour, target]
            } else {
                Vec::new()
            };
            let inputs = [
                CombinedAttackInput {
                    unit: front,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: rear,
                    kind: CombinedAttackKind::Melee,
                    path: path.clone(),
                    stop_on_block: explicit,
                },
            ];
            let forecast = forecast_combined_attack(&view, target, &inputs)
                .expect("front attacker still reaches");
            assert_eq!(
                forecast.attacks.len(),
                1,
                "withdrawing friend on detour must exclude rear attacker (explicit={explicit})"
            );
            assert_eq!(forecast.attacks[0].unit, front);
            let orders = vec![
                Order::MoveUnit {
                    unit: front,
                    to: target,
                },
                if explicit {
                    Order::MoveUnitPath {
                        unit: rear,
                        to: target,
                        path: path.clone(),
                        stop_on_block: true,
                    }
                } else {
                    Order::MoveUnit {
                        unit: rear,
                        to: target,
                    }
                },
            ];
            resolve_and_check_battles(
                &s,
                orders,
                defender,
                Some(&forecast),
                "same-round withdrawal onto detour",
            );
        }
    }

    #[test]
    fn idle_friend_withdrawing_in_round_one_blocks_lower_id_horseman_in_round_two_matching_resolve_turn()
     {
        use crate::view::tests::P1;

        // Case 2b: Lower-ID Horseman `horse` starts 3 tiles from `target` (step1 -> detour -> target).
        // Higher-ID idle friend `withdrawer` starts in closed land with `exit_path = [detour]`.
        // In round 1, `horse` moves to `step1` while `withdrawer` simultaneously withdraws onto
        // `detour` and stops there. In round 2, `withdrawer` is stationary on `detour` (adjacent
        // to `target`), so `horse` cannot land on `detour` or hop onto enemy `target`.
        let mut s = closed_border_state();
        let target = at(6, 6);
        let front_pos = at(5, 6);
        let detour = at(7, 6);
        let step1 = at(8, 6);
        let horse_start = at(9, 6);
        let withdrawer_pos = at(7, 5);

        // Close all other neighbors of `target` reachable from `step1`, and surround
        // `withdrawer_pos` with closed land except `detour` so `withdrawer` exits strictly onto
        // `detour` (1 step).
        for nb in step1.neighbors() {
            if nb != detour && nb != horse_start {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        for nb in withdrawer_pos.neighbors() {
            if nb != detour {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s.map.get_mut(withdrawer_pos).unwrap().owner = Some(P1);
        for open in [target, front_pos, detour, step1, horse_start] {
            s.map.get_mut(open).unwrap().owner = None;
        }
        // Block the remaining neighbors of `detour`? No: `target` is only reachable from `step1`
        // via `detour` because all other neighbors of `step1` (except `horse_start`) are closed!

        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        // Spawn `horse` BEFORE `withdrawer` so horse.id < withdrawer.id!
        let horse = spawn(&mut s, P0, UnitKind::Horseman, horse_start, 100);
        let front = spawn(&mut s, P0, UnitKind::Spearman, front_pos, 100);
        let withdrawer = spawn(&mut s, P0, UnitKind::Spearman, withdrawer_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        let w_view = view.units.iter().find(|u| u.id == withdrawer).unwrap();
        assert_eq!(
            w_view.exit_path.as_deref(),
            Some(&[detour][..]),
            "higher-ID friend must withdraw onto `detour` in round 1"
        );

        for explicit in [false, true] {
            let path = if explicit {
                vec![step1, detour, target]
            } else {
                Vec::new()
            };
            let inputs = [
                CombinedAttackInput {
                    unit: front,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: path.clone(),
                    stop_on_block: false,
                },
            ];
            let forecast =
                forecast_combined_attack(&view, target, &inputs).expect("front still attacks");
            assert_eq!(
                forecast.attacks.len(),
                1,
                "round-1 withdrawal onto detour must block lower-ID horseman in round 2 (explicit={explicit})"
            );
            assert_eq!(forecast.attacks[0].unit, front);

            let orders = vec![
                Order::MoveUnit {
                    unit: front,
                    to: target,
                },
                if explicit {
                    Order::MoveUnitPath {
                        unit: horse,
                        to: target,
                        path,
                        stop_on_block: false,
                    }
                } else {
                    Order::MoveUnit {
                        unit: horse,
                        to: target,
                    }
                },
            ];
            resolve_and_check_battles(
                &s,
                orders,
                defender,
                Some(&forecast),
                "round-2 block by higher-ID round-1 withdrawer",
            );
        }
        // Case 2c: Column withdrawal blocking an attacker behind it in closed land:
        // lower-ID `lead_withdrawer` at `c1` (dist 1 closed) exits onto `open_exit` and stops
        // there in round 1, blocking the higher-ID Horseman at `c2` (dist 2 closed) behind it.
        let mut s3 = closed_border_state();
        let target3 = at(6, 6);
        let front3_pos = at(5, 6);
        let c2 = at(9, 6);
        let c1 = at(8, 6);
        let open_exit = at(7, 6);
        for h in c2.within(1) {
            if h != open_exit && h != target3 && h != front3_pos {
                s3.map.get_mut(h).unwrap().owner = Some(P1);
            }
        }
        s3.map.get_mut(c1).unwrap().owner = Some(P1);
        for h in [target3, front3_pos, open_exit] {
            s3.map.get_mut(h).unwrap().owner = None;
        }
        let def3 = spawn(&mut s3, P2, UnitKind::Spearman, target3, 100);
        let front3 = spawn(&mut s3, P0, UnitKind::Spearman, front3_pos, 100);
        // Lower-ID withdrawer exits `c1 -> open_exit` (stopping on `open_exit` in round 1!),
        // blocking the higher-ID Horseman starting in closed land at `c2` behind it.
        let lead_withdrawer = spawn(&mut s3, P0, UnitKind::Spearman, c1, 100);
        let behind_horse = spawn(&mut s3, P0, UnitKind::Horseman, c2, 100);
        explore_all(&mut s3);

        let view3 = player_view(&s3, P0);
        let forecast3 = forecast_combined_attack(
            &view3,
            target3,
            &[
                CombinedAttackInput {
                    unit: front3,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: behind_horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .expect("front3 attacks");
        let orders3 = vec![
            Order::MoveUnit {
                unit: front3,
                to: target3,
            },
            Order::MoveUnit {
                unit: behind_horse,
                to: target3,
            },
        ];
        let _ = lead_withdrawer;
        resolve_and_check_battles(
            &s3,
            orders3,
            def3,
            Some(&forecast3),
            "column withdrawer blocking closed-land horseman",
        );

        // Case 2d: Enemy walled city kills low-HP idle friend in closed land during Wave 1 before
        // movement, so it never withdraws onto `detour` and the rear attacker reaches `target`.
        let mut s4 = closed_border_state();
        let target4 = at(8, 6);
        let front4_pos = at(7, 6);
        let rear4_pos = at(9, 5);
        let shared4: Vec<Hex> = rear4_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target4) == 1)
            .collect();
        let blocked4 = shared4[0];
        let detour4 = shared4[1];
        let w4_pos = detour4
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target4
                    && h != rear4_pos
                    && h != blocked4
                    && h != front4_pos
                    && h.distance(target4) >= 2
            })
            .expect("w4 start");
        let enemy_city_pos = w4_pos
            .within(2)
            .into_iter()
            .find(|&h| {
                h != w4_pos
                    && h != detour4
                    && h.distance(target4) >= 3
                    && h.distance(rear4_pos) >= 3
                    && h.distance(front4_pos) >= 3
                    && s4.map.contains(h)
            })
            .expect("enemy city in range of w4 only");
        let ec = add_city(&mut s4, P2, enemy_city_pos, 3);
        s4.cities
            .get_mut(&ec)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        for nb in w4_pos.neighbors() {
            if nb != detour4 && nb != enemy_city_pos {
                s4.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        for nb in rear4_pos.neighbors() {
            if nb != detour4 && nb != target4 {
                s4.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s4.map.get_mut(blocked4).unwrap().owner = Some(P1);
        s4.map.get_mut(w4_pos).unwrap().owner = Some(P1);
        for open in [target4, front4_pos, detour4, rear4_pos] {
            s4.map.get_mut(open).unwrap().owner = None;
        }
        let def4 = spawn(&mut s4, P2, UnitKind::Spearman, target4, 100);
        let doomed_w = spawn(&mut s4, P0, UnitKind::Spearman, w4_pos, 5);
        let front4 = spawn(&mut s4, P0, UnitKind::Spearman, front4_pos, 100);
        let rear4 = spawn(&mut s4, P0, UnitKind::Spearman, rear4_pos, 100);
        explore_all(&mut s4);

        let view4 = player_view(&s4, P0);
        let _ = doomed_w;
        let forecast4 = forecast_combined_attack(
            &view4,
            target4,
            &[
                CombinedAttackInput {
                    unit: front4,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: rear4,
                    kind: CombinedAttackKind::Melee,
                    path: vec![detour4, target4],
                    stop_on_block: true,
                },
            ],
        )
        .expect("both attackers reach after city fire kills withdrawer");
        assert_eq!(
            forecast4.attacks.len(),
            2,
            "Wave-1 city-fire casualty must not withdraw onto detour"
        );
        resolve_and_check_battles(
            &s4,
            vec![
                Order::MoveUnit {
                    unit: front4,
                    to: target4,
                },
                Order::MoveUnitPath {
                    unit: rear4,
                    to: target4,
                    path: vec![detour4, target4],
                    stop_on_block: true,
                },
            ],
            def4,
            Some(&forecast4),
            "wave-1 killed withdrawer leaves detour clear",
        );
    }

    #[test]
    fn closed_land_friend_with_queued_move_elsewhere_does_not_block_detour_matching_resolve_turn() {
        use crate::view::tests::P1;

        // A friend in closed land has two legal adjacent open exits: `detour` (which `exit_plans`
        // picks as its default automatic exit) and `other_exit` (away from the battle). When the
        // player queues an accepted MoveUnit onto `other_exit` and lists the friend in `departing`,
        // it must not be simulated as withdrawing onto `detour` and blocking the rear attacker.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let front_pos = at(7, 6);
        let rear_pos = at(9, 5);
        let shared: Vec<Hex> = rear_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target) == 1)
            .collect();
        assert_eq!(shared.len(), 2);
        let blocked_tile = shared[0];
        let detour = shared[1];
        let friend_pos = detour
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != rear_pos
                    && h != blocked_tile
                    && h != front_pos
                    && h.distance(target) >= 2
            })
            .expect("friend start tile");
        let other_exit = friend_pos
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != detour
                    && h != target
                    && h != rear_pos
                    && h != blocked_tile
                    && h != front_pos
                    && h.distance(target) >= 3
            })
            .expect("alternate open exit");

        for nb in friend_pos.neighbors() {
            if nb != detour && nb != other_exit {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        for nb in rear_pos.neighbors() {
            if nb != detour && nb != target {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s.map.get_mut(blocked_tile).unwrap().owner = Some(P1);
        s.map.get_mut(friend_pos).unwrap().owner = Some(P1);
        for open in [target, front_pos, rear_pos, detour, other_exit] {
            s.map.get_mut(open).unwrap().owner = None;
        }
        // Make `other_exit` Hills so `exit_plans` deterministically prefers `detour` (Grassland)
        // as the default automatic exit while `other_exit` remains a valid 1-step MoveUnit exit.
        s.map.get_mut(other_exit).unwrap().terrain = Terrain::Hills;

        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let friend = spawn(&mut s, P0, UnitKind::Spearman, friend_pos, 100);
        let front = spawn(&mut s, P0, UnitKind::Spearman, front_pos, 100);
        let rear = spawn(&mut s, P0, UnitKind::Spearman, rear_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        assert_eq!(
            view.units
                .iter()
                .find(|u| u.id == friend)
                .unwrap()
                .exit_path
                .as_deref(),
            Some(&[detour][..]),
            "default automatic exit must target `detour`"
        );

        let inputs = [
            CombinedAttackInput {
                unit: front,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: rear,
                kind: CombinedAttackKind::Melee,
                path: vec![detour, target],
                stop_on_block: true,
            },
        ];
        // Idle friend (empty `departing`) blocks `rear`:
        let idle_forecast = forecast_combined_attack(&view, target, &inputs).expect("front hits");
        assert_eq!(idle_forecast.attacks.len(), 1);

        // Ordered friend (`departing = &[friend]`) moves to `other_exit`, leaving `detour` clear:
        let ordered_forecast =
            forecast_combined_attack_with_departing(&view, target, &inputs, &[friend])
                .expect("both attackers hit");
        assert_eq!(
            ordered_forecast.attacks.len(),
            2,
            "friend with accepted move elsewhere must not withdraw onto detour"
        );
        let orders = vec![
            Order::MoveUnit {
                unit: friend,
                to: other_exit,
            },
            Order::MoveUnit {
                unit: front,
                to: target,
            },
            Order::MoveUnitPath {
                unit: rear,
                to: target,
                path: vec![detour, target],
                stop_on_block: true,
            },
        ];
        assert!(crate::validate_orders(&s, P0, &orders).is_empty());
        resolve_and_check_battles(
            &s,
            orders,
            defender,
            Some(&ordered_forecast),
            "closed-land friend with queued move elsewhere",
        );
    }

    #[test]
    fn enemy_civilian_blocks_intermediate_melee_path_matching_resolve_turn() {
        use crate::view::tests::P1;

        // Enemy Settler on the only open intermediate tile between `attacker` and `defender`
        // blocks both pathless `MoveUnit` and explicit `MoveUnitPath`, matching `resolve_turn`.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let att_pos = at(9, 5);
        let shared: Vec<Hex> = att_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target) == 1)
            .collect();
        assert_eq!(shared.len(), 2);
        let mid = shared[0];
        let alt_mid = shared[1];
        for nb in att_pos.neighbors() {
            if nb != mid {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let _enemy_civ = spawn(&mut s, P2, UnitKind::Settler, mid, 100);
        let attacker = spawn(&mut s, P0, UnitKind::Spearman, att_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        for path in [Vec::new(), vec![mid, target]] {
            let forecast = forecast_combined_attack(
                &view,
                target,
                &[CombinedAttackInput {
                    unit: attacker,
                    kind: CombinedAttackKind::Melee,
                    path: path.clone(),
                    stop_on_block: !path.is_empty(),
                }],
            );
            assert!(
                forecast.is_none(),
                "enemy civilian on intermediate tile must block melee reach (path={path:?})"
            );
            let orders = vec![if path.is_empty() {
                Order::MoveUnit {
                    unit: attacker,
                    to: target,
                }
            } else {
                Order::MoveUnitPath {
                    unit: attacker,
                    to: target,
                    path,
                    stop_on_block: true,
                }
            }];
            resolve_and_check_battles(&s, orders, defender, None, "blocked by enemy civilian");
        }

        // Open a second intermediate neighbor so pathless `MoveUnit` detours around the enemy
        // civilian while explicit `MoveUnitPath` through the civilian remains blocked.
        s.map.get_mut(alt_mid).unwrap().owner = None;
        explore_all(&mut s);
        let view2 = player_view(&s, P0);
        let detour_forecast = forecast_combined_attack(
            &view2,
            target,
            &[CombinedAttackInput {
                unit: attacker,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            }],
        )
        .expect("pathless move detours around enemy civilian");
        resolve_and_check_battles(
            &s,
            vec![Order::MoveUnit {
                unit: attacker,
                to: target,
            }],
            defender,
            Some(&detour_forecast),
            "detour around enemy civilian",
        );
    }

    #[test]
    fn randomized_field_battles_with_closed_land_withdrawals_match_resolve_turn() {
        use crate::view::tests::P1;

        // Deterministic PRNG (xorshift64) testing 400 randomized field-battle layouts with
        // closed-land territory, attackers starting in closed land, idle friends withdrawing
        // automatically, friends with accepted move orders elsewhere, nearby enemy civilians,
        // mixed unit kinds (Spearman, Horseman, Archer, Keshig), stationary friends, and
        // randomized unit-ID ordering.
        let mut rng: u64 = 0x5234_2027_0102_cafe;
        let mut next_u64 = || -> u64 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let mut next_usize = |n: usize| -> usize { (next_u64() as usize) % n };

        let target = at(8, 8);
        let ring1: Vec<Hex> = target.neighbors().into_iter().collect();
        let ring2: Vec<Hex> = target
            .within(2)
            .into_iter()
            .filter(|&h| h.distance(target) == 2)
            .collect();
        let ring3: Vec<Hex> = target
            .within(3)
            .into_iter()
            .filter(|&h| h.distance(target) == 3)
            .collect();
        let arena: Vec<Hex> = target
            .within(4)
            .into_iter()
            .filter(|&h| h != target)
            .collect();

        let mut cases_with_closed_attacker = 0usize;
        let mut cases_with_withdrawer = 0usize;
        let mut cases_with_ordered_friend = 0usize;
        let mut cases_with_disbanded_friend = 0usize;
        let mut cases_with_explicit_path = 0usize;
        let mut cases_with_enemy_civilian = 0usize;
        let mut cases_with_actual_battle = 0usize;

        for trial in 0..400 {
            let mut s = closed_border_state();
            // Randomly mark 20%–50% of nearby tiles (excluding `target` most of the time) as P1's
            // closed territory.
            let closed_pct = 20 + next_usize(31);
            for &h in &arena {
                if next_usize(100) < closed_pct {
                    s.map.get_mut(h).unwrap().owner = Some(P1);
                }
            }
            if next_usize(10) == 0 {
                // Occasionally put the defender itself inside P1's closed territory.
                s.map.get_mut(target).unwrap().owner = Some(P1);
            }
            // Add occasional hills to test movement-cost and border interactions.
            for &h in &arena {
                if next_usize(6) == 0 {
                    s.map.get_mut(h).unwrap().terrain = Terrain::Hills;
                }
            }

            let def_kind =
                [UnitKind::Spearman, UnitKind::Pikeman, UnitKind::Horseman][next_usize(3)];
            let defender = spawn(&mut s, P2, def_kind, target, 100);
            let mut used: BTreeSet<Hex> = BTreeSet::from([target]);

            // Occasionally place a nearby enemy civilian (Settler) on ring1/ring2 so enemy
            // civilian blocking is continuously fuzz-tested.
            let mut has_enemy_civ = false;
            if next_usize(3) == 0 {
                let civ_pool: Vec<Hex> = ring1
                    .iter()
                    .chain(ring2.iter())
                    .copied()
                    .filter(|h| !used.contains(h))
                    .collect();
                if !civ_pool.is_empty() {
                    let pos = civ_pool[next_usize(civ_pool.len())];
                    used.insert(pos);
                    spawn(&mut s, P2, UnitKind::Settler, pos, 100);
                    has_enemy_civ = true;
                }
            }

            // Decide unit slots (attackers + friends) in randomized spawn order so both
            // friend.id < attacker.id and friend.id > attacker.id occur naturally.
            let n_attackers = 1 + next_usize(3);
            let n_friends = next_usize(3);
            let mut roles: Vec<bool> = Vec::with_capacity(n_attackers + n_friends);
            roles.resize(n_attackers, true);
            roles.resize(n_attackers + n_friends, false);
            // Fisher-Yates shuffle.
            for i in (1..roles.len()).rev() {
                let j = next_usize(i + 1);
                roles.swap(i, j);
            }

            let mut candidate_orders: Vec<(UnitId, Option<CombinedAttackKind>, Order)> = Vec::new();
            let mut has_closed_att = false;
            let mut idle_friends: Vec<UnitId> = Vec::new();
            let mut ordered_friend_dests: BTreeSet<Hex> = BTreeSet::new();

            for is_attacker in roles {
                if is_attacker {
                    let kind_pick = next_usize(10);
                    let (kind, attack_kind) = match kind_pick {
                        0..=4 => (UnitKind::Spearman, CombinedAttackKind::Melee),
                        5..=7 => (UnitKind::Horseman, CombinedAttackKind::Melee),
                        8 => (UnitKind::Archer, CombinedAttackKind::Ranged),
                        _ => (
                            KESHIG_KIND,
                            if next_usize(2) == 0 {
                                CombinedAttackKind::Ranged
                            } else {
                                CombinedAttackKind::Melee
                            },
                        ),
                    };
                    let pool: &[Hex] = if attack_kind == CombinedAttackKind::Ranged {
                        if next_usize(2) == 0 { &ring1 } else { &ring2 }
                    } else if kind == UnitKind::Horseman {
                        match next_usize(3) {
                            0 => &ring1,
                            1 => &ring2,
                            _ => &ring3,
                        }
                    } else if next_usize(3) == 0 {
                        &ring1
                    } else {
                        &ring2
                    };
                    let free: Vec<Hex> =
                        pool.iter().copied().filter(|h| !used.contains(h)).collect();
                    if free.is_empty() {
                        continue;
                    }
                    let pos = free[next_usize(free.len())];
                    used.insert(pos);
                    let uid = spawn(&mut s, P0, kind, pos, 100);
                    if s.map.get(pos).unwrap().owner == Some(P1) {
                        has_closed_att = true;
                    }
                    let order = if attack_kind == CombinedAttackKind::Ranged {
                        Order::RangedAttack { unit: uid, target }
                    } else if pos.distance(target) >= 2 && next_usize(3) == 0 {
                        // Occasionally supply an explicit MoveUnitPath (either rerouting or
                        // stop_on_block) to fuzz blocked-explicit-path parity against resolve_turn.
                        let mut built_path: Option<Vec<Hex>> = None;
                        if pos.distance(target) == 2 {
                            let mids: Vec<Hex> = pos
                                .neighbors()
                                .into_iter()
                                .filter(|&h| {
                                    h.distance(target) == 1
                                        && s.map.contains(h)
                                        && s.map.get(h).unwrap().owner.is_none()
                                })
                                .collect();
                            if !mids.is_empty() {
                                built_path = Some(vec![mids[next_usize(mids.len())], target]);
                            }
                        } else if pos.distance(target) == 3 {
                            let step1s: Vec<Hex> = pos
                                .neighbors()
                                .into_iter()
                                .filter(|&h| {
                                    h.distance(target) == 2
                                        && s.map.contains(h)
                                        && s.map.get(h).unwrap().owner.is_none()
                                })
                                .collect();
                            if !step1s.is_empty() {
                                let s1 = step1s[next_usize(step1s.len())];
                                let step2s: Vec<Hex> = s1
                                    .neighbors()
                                    .into_iter()
                                    .filter(|&h| {
                                        h.distance(target) == 1
                                            && s.map.contains(h)
                                            && s.map.get(h).unwrap().owner.is_none()
                                    })
                                    .collect();
                                if !step2s.is_empty() {
                                    built_path =
                                        Some(vec![s1, step2s[next_usize(step2s.len())], target]);
                                }
                            }
                        }
                        if let Some(path) = built_path {
                            Order::MoveUnitPath {
                                unit: uid,
                                to: target,
                                path,
                                stop_on_block: next_usize(2) == 0,
                            }
                        } else {
                            Order::MoveUnit {
                                unit: uid,
                                to: target,
                            }
                        }
                    } else {
                        Order::MoveUnit {
                            unit: uid,
                            to: target,
                        }
                    };
                    candidate_orders.push((uid, Some(attack_kind), order));
                } else {
                    // Place a friendly Spearman in ring1..ring2 (preferring closed land so
                    // automatic withdrawals and queued-exit moves happen frequently).
                    let mut closed_candidates: Vec<Hex> = ring1
                        .iter()
                        .chain(ring2.iter())
                        .copied()
                        .filter(|h| !used.contains(h) && s.map.get(*h).unwrap().owner == Some(P1))
                        .collect();
                    if closed_candidates.is_empty() {
                        closed_candidates = ring1
                            .iter()
                            .chain(ring2.iter())
                            .copied()
                            .filter(|h| !used.contains(h))
                            .collect();
                    }
                    if closed_candidates.is_empty() {
                        continue;
                    }
                    let pos = closed_candidates[next_usize(closed_candidates.len())];
                    used.insert(pos);
                    let fid = spawn(&mut s, P0, UnitKind::Spearman, pos, 100);
                    // Sometimes queue an explicit MoveUnit to a safe open neighbor outside
                    // ring1..ring2 (so it departs away from the battle instead of using its
                    // default automatic exit).
                    let safe_dests: Vec<Hex> = pos
                        .neighbors()
                        .into_iter()
                        .filter(|&h| {
                            s.map.contains(h)
                                && h.distance(target) >= 3
                                && !used.contains(&h)
                                && !ordered_friend_dests.contains(&h)
                                && s.map.get(h).unwrap().owner.is_none()
                                && s.map.get(h).unwrap().city.is_none()
                        })
                        .collect();
                    let friend_roll = next_usize(4);
                    if friend_roll == 0 && !safe_dests.is_empty() {
                        let dest = safe_dests[next_usize(safe_dests.len())];
                        ordered_friend_dests.insert(dest);
                        candidate_orders.push((
                            fid,
                            None,
                            Order::MoveUnit {
                                unit: fid,
                                to: dest,
                            },
                        ));
                    } else if friend_roll == 1 {
                        candidate_orders.push((fid, None, Order::DisbandUnit { unit: fid }));
                    } else {
                        idle_friends.push(fid);
                    }
                }
            }

            explore_all(&mut s);
            let raw_orders: Vec<Order> =
                candidate_orders.iter().map(|(_, _, o)| o.clone()).collect();
            let errors = crate::validate_orders(&s, P0, &raw_orders);
            let refused: BTreeSet<usize> = errors.iter().map(|e| e.index).collect();

            let mut accepted_orders: Vec<Order> = Vec::new();
            let mut inputs: Vec<CombinedAttackInput> = Vec::new();
            let mut ordered_departing: Vec<UnitId> = Vec::new();
            let mut ordered_staying: Vec<UnitId> = Vec::new();
            let mut trial_has_explicit_path = false;
            for (idx, (uid, kind, order)) in candidate_orders.into_iter().enumerate() {
                if refused.contains(&idx) {
                    continue;
                }
                match kind {
                    Some(attack_kind) => {
                        let (path, stop_on_block) = match &order {
                            Order::MoveUnitPath {
                                path,
                                stop_on_block,
                                ..
                            } => {
                                trial_has_explicit_path = true;
                                (path.clone(), *stop_on_block)
                            }
                            _ => (Vec::new(), false),
                        };
                        inputs.push(CombinedAttackInput {
                            unit: uid,
                            kind: attack_kind,
                            path,
                            stop_on_block,
                        });
                    }
                    None => match &order {
                        Order::DisbandUnit { .. } => ordered_staying.push(uid),
                        _ => ordered_departing.push(uid),
                    },
                }
                accepted_orders.push(order);
            }

            let view = player_view(&s, P0);
            // Forecasts are viewer-scoped: skip layouts where Hills/distance hide `defender` from
            // P0 at turn start.
            if !view.units.iter().any(|u| u.id == defender) {
                continue;
            }
            let has_idle_withdrawer = idle_friends.iter().any(|&fid| {
                view.units
                    .iter()
                    .find(|u| u.id == fid)
                    .is_some_and(|u| u.exit_path.as_ref().is_some_and(|p| !p.is_empty()))
            });
            if has_closed_att && !inputs.is_empty() {
                cases_with_closed_attacker += 1;
            }
            if has_idle_withdrawer && !inputs.is_empty() {
                cases_with_withdrawer += 1;
            }
            if !ordered_departing.is_empty() && !inputs.is_empty() {
                cases_with_ordered_friend += 1;
            }
            if !ordered_staying.is_empty() && !inputs.is_empty() {
                cases_with_disbanded_friend += 1;
            }
            if trial_has_explicit_path && !inputs.is_empty() {
                cases_with_explicit_path += 1;
            }
            if has_enemy_civ && !inputs.is_empty() {
                cases_with_enemy_civilian += 1;
            }

            let forecast = forecast_combined_attack_with_staying(
                &view,
                target,
                &inputs,
                &ordered_departing,
                &ordered_staying,
            );
            if forecast.is_some() {
                cases_with_actual_battle += 1;
            }
            resolve_and_check_battles(
                &s,
                accepted_orders,
                defender,
                forecast.as_ref(),
                &format!("random trial {trial}"),
            );
        }

        assert!(
            cases_with_closed_attacker >= 30,
            "fuzz test should cover many closed-land attackers (got {cases_with_closed_attacker})"
        );
        assert!(
            cases_with_withdrawer >= 30,
            "fuzz test should cover many automatic withdrawals (got {cases_with_withdrawer})"
        );
        assert!(
            cases_with_ordered_friend >= 20,
            "fuzz test should cover many ordered friend moves (got {cases_with_ordered_friend})"
        );
        assert!(
            cases_with_disbanded_friend >= 20,
            "fuzz test should cover many disbanded friends (got {cases_with_disbanded_friend})"
        );
        assert!(
            cases_with_explicit_path >= 30,
            "fuzz test should cover many explicit paths (got {cases_with_explicit_path})"
        );
        assert!(
            cases_with_enemy_civilian >= 30,
            "fuzz test should cover many enemy civilians (got {cases_with_enemy_civilian})"
        );
        assert!(
            cases_with_actual_battle >= 80,
            "fuzz test should cover many active battles (got {cases_with_actual_battle})"
        );
    }

    #[test]
    fn disbanded_friend_in_closed_land_does_not_withdraw_and_stays_stationary_matching_resolve_turn()
     {
        use crate::view::tests::P1;

        // Part A: A closed-land friend whose default automatic exit targets `detour` has a queued
        // `Order::DisbandUnit`. In `resolve_turn`, `DisbandUnit` clears its `goto` before movement
        // and only removes the unit after combat (`units::leave_disbanded`), so it never walks
        // onto `detour` and does not block `rear`.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let front_pos = at(7, 6);
        let rear_pos = at(9, 5);
        let shared: Vec<Hex> = rear_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target) == 1)
            .collect();
        assert_eq!(shared.len(), 2);
        let blocked_tile = shared[0];
        let detour = shared[1];
        let friend_pos = detour
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != rear_pos
                    && h != blocked_tile
                    && h != front_pos
                    && h.distance(target) >= 2
            })
            .expect("friend start tile");
        for nb in friend_pos.neighbors() {
            if nb != detour {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        for nb in rear_pos.neighbors() {
            if nb != detour && nb != target {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s.map.get_mut(blocked_tile).unwrap().owner = Some(P1);
        s.map.get_mut(friend_pos).unwrap().owner = Some(P1);
        for open in [target, front_pos, rear_pos, detour] {
            s.map.get_mut(open).unwrap().owner = None;
        }
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let friend = spawn(&mut s, P0, UnitKind::Spearman, friend_pos, 100);
        let front = spawn(&mut s, P0, UnitKind::Spearman, front_pos, 100);
        let rear = spawn(&mut s, P0, UnitKind::Spearman, rear_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        assert_eq!(
            view.units
                .iter()
                .find(|u| u.id == friend)
                .unwrap()
                .exit_path
                .as_deref(),
            Some(&[detour][..]),
            "idle friend must target `detour` when not disbanding"
        );
        let inputs = [
            CombinedAttackInput {
                unit: front,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: rear,
                kind: CombinedAttackKind::Melee,
                path: vec![detour, target],
                stop_on_block: true,
            },
        ];
        // Without `staying`, the idle friend is assumed to withdraw onto `detour`, blocking `rear`.
        let idle = forecast_combined_attack(&view, target, &inputs).expect("front hits");
        assert_eq!(idle.attacks.len(), 1);

        // With `staying = &[friend]`, the disbanding friend stays on `friend_pos` through movement
        // and leaves `detour` open for `rear`.
        let disbanding =
            forecast_combined_attack_with_staying(&view, target, &inputs, &[], &[friend])
                .expect("both attackers hit");
        assert_eq!(
            disbanding.attacks.len(),
            2,
            "disbanded friend in closed land must not withdraw onto detour"
        );
        let orders = vec![
            Order::DisbandUnit { unit: friend },
            Order::MoveUnit {
                unit: front,
                to: target,
            },
            Order::MoveUnitPath {
                unit: rear,
                to: target,
                path: vec![detour, target],
                stop_on_block: true,
            },
        ];
        assert!(crate::validate_orders(&s, P0, &orders).is_empty());
        resolve_and_check_battles(
            &s,
            orders,
            defender,
            Some(&disbanding),
            "disbanded closed-land friend leaves detour clear",
        );

        // Part B: A disbanded friend in closed land remains stationary on its starting tile during
        // movement (removed only after combat), so a Horseman behind it hops over it onto open
        // land in round 1 and shares round-2 contact with a partner — rather than treating it as
        // vacating in round 1 (which would delay contact to round 3).
        let mut s2 = closed_border_state();
        let target2 = at(6, 6);
        let open_adj = at(7, 6);
        let friend2_pos = at(8, 6);
        let horse_pos = at(9, 6);
        let partner_pos = at(4, 6);
        for h in horse_pos.within(1) {
            if h != open_adj && h != target2 {
                s2.map.get_mut(h).unwrap().owner = Some(P1);
            }
        }
        for nb in friend2_pos.neighbors() {
            if nb != open_adj && nb != target2 {
                s2.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s2.map.get_mut(friend2_pos).unwrap().owner = Some(P1);
        s2.map.get_mut(horse_pos).unwrap().owner = Some(P1);
        for open in [target2, open_adj, partner_pos, at(5, 6)] {
            s2.map.get_mut(open).unwrap().owner = None;
        }
        let def2 = spawn(&mut s2, P2, UnitKind::Spearman, target2, 100);
        let friend2 = spawn(&mut s2, P0, UnitKind::Spearman, friend2_pos, 100);
        let horse = spawn(&mut s2, P0, UnitKind::Horseman, horse_pos, 100);
        let partner = spawn(&mut s2, P0, UnitKind::Horseman, partner_pos, 100);
        explore_all(&mut s2);

        let view2 = player_view(&s2, P0);
        let inputs2 = [
            CombinedAttackInput {
                unit: horse,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
            CombinedAttackInput {
                unit: partner,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
                stop_on_block: false,
            },
        ];
        let disband_hop =
            forecast_combined_attack_with_staying(&view2, target2, &inputs2, &[], &[friend2])
                .expect("both horsemen reach in round 2");
        assert_eq!(disband_hop.attacks.len(), 2);
        let h_row = disband_hop
            .attacks
            .iter()
            .find(|a| a.unit == horse)
            .expect("horse row");
        let p_row = disband_hop
            .attacks
            .iter()
            .find(|a| a.unit == partner)
            .expect("partner row");
        assert!(
            h_row.damage_to_attacker > 0 && p_row.damage_to_attacker > 0,
            "hopping over stationary disbanded friend must share round-2 counterattack"
        );
        let orders2 = vec![
            Order::DisbandUnit { unit: friend2 },
            Order::MoveUnit {
                unit: horse,
                to: target2,
            },
            Order::MoveUnit {
                unit: partner,
                to: target2,
            },
        ];
        assert!(crate::validate_orders(&s2, P0, &orders2).is_empty());
        resolve_and_check_battles(
            &s2,
            orders2,
            def2,
            Some(&disband_hop),
            "disbanded closed-land friend stays stationary for atomic hop",
        );
    }

    #[test]
    fn blocked_explicit_path_reroutes_unless_stop_on_block_is_set_matching_resolve_turn() {
        use crate::view::tests::P1;

        // Part A: Blocked on step 1 by a lower-ID idle friend withdrawing onto `detour`, while an
        // alternate open tile `alt_detour` also connects `rear_pos` to `target`. With
        // `stop_on_block: false`, `rear` reroutes via `alt_detour` and attacks; with
        // `stop_on_block: true`, `rear` stops without attacking.
        let mut s = closed_border_state();
        let target = at(8, 6);
        let front_pos = at(7, 6);
        let rear_pos = at(9, 5);
        let shared: Vec<Hex> = rear_pos
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target) == 1)
            .collect();
        assert_eq!(shared.len(), 2);
        let alt_detour = shared[0];
        let detour = shared[1];
        let withdrawer_pos = detour
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target
                    && h != rear_pos
                    && h != alt_detour
                    && h != front_pos
                    && h.distance(target) >= 2
            })
            .expect("withdrawer start tile");
        for nb in withdrawer_pos.neighbors() {
            if nb != detour {
                s.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s.map.get_mut(withdrawer_pos).unwrap().owner = Some(P1);
        for open in [target, front_pos, rear_pos, detour, alt_detour] {
            s.map.get_mut(open).unwrap().owner = None;
        }
        let defender = spawn(&mut s, P2, UnitKind::Spearman, target, 100);
        let withdrawer = spawn(&mut s, P0, UnitKind::Spearman, withdrawer_pos, 100);
        let front = spawn(&mut s, P0, UnitKind::Spearman, front_pos, 100);
        let rear = spawn(&mut s, P0, UnitKind::Spearman, rear_pos, 100);
        explore_all(&mut s);

        let view = player_view(&s, P0);
        assert_eq!(
            view.units
                .iter()
                .find(|u| u.id == withdrawer)
                .unwrap()
                .exit_path
                .as_deref(),
            Some(&[detour][..])
        );
        for stop_on_block in [false, true] {
            let path = vec![detour, target];
            let forecast = forecast_combined_attack(
                &view,
                target,
                &[
                    CombinedAttackInput {
                        unit: front,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
                        stop_on_block: false,
                    },
                    CombinedAttackInput {
                        unit: rear,
                        kind: CombinedAttackKind::Melee,
                        path: path.clone(),
                        stop_on_block,
                    },
                ],
            )
            .expect("front always reaches");
            assert_eq!(
                forecast.attacks.len(),
                if stop_on_block { 1 } else { 2 },
                "step-1 blocked explicit path must {} (stop_on_block={stop_on_block})",
                if stop_on_block { "stop" } else { "reroute" }
            );
            let orders = vec![
                Order::MoveUnit {
                    unit: front,
                    to: target,
                },
                Order::MoveUnitPath {
                    unit: rear,
                    to: target,
                    path,
                    stop_on_block,
                },
            ];
            assert!(crate::validate_orders(&s, P0, &orders).is_empty());
            resolve_and_check_battles(
                &s,
                orders,
                defender,
                Some(&forecast),
                &format!("step-1 blocked explicit path (stop_on_block={stop_on_block})"),
            );
        }

        // Part B: Blocked partway in round 2! Lower-ID Horseman starts 3 tiles away with explicit
        // path `[step1, mid2, target]`. In round 1, the Horseman advances onto `step1` while a
        // higher-ID idle closed-land friend simultaneously withdraws onto `mid2` and stops there.
        // An open alternate neighbor `alt_mid2` connects `step1` and `target`.
        // With `stop_on_block: false`, the Horseman reroutes via `alt_mid2` in round 2 and strikes
        // `target` in round 3; with `stop_on_block: true`, it stops at `step1`.
        let mut s2 = closed_border_state();
        let target2 = at(6, 6);
        let front2_pos = at(5, 6);
        let step1 = target2
            .within(2)
            .into_iter()
            .find(|&h| {
                h.distance(target2) == 2
                    && h.distance(front2_pos) >= 2
                    && h.neighbors()
                        .into_iter()
                        .filter(|&n| n.distance(target2) == 1 && n != front2_pos)
                        .count()
                        == 2
            })
            .expect("step1 at distance 2 from target2 with two open shared neighbors");
        let step1_shared: Vec<Hex> = step1
            .neighbors()
            .into_iter()
            .filter(|&h| h.distance(target2) == 1 && h != front2_pos)
            .collect();
        assert_eq!(step1_shared.len(), 2);
        let mid2 = step1_shared[0];
        let alt_mid2 = step1_shared[1];
        let horse_start = step1
            .neighbors()
            .into_iter()
            .find(|&h| h.distance(target2) == 3 && h != mid2 && h != alt_mid2)
            .expect("horse start 3 tiles from target via step1");
        let w2_pos = mid2
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != target2
                    && h != step1
                    && h != alt_mid2
                    && h != front2_pos
                    && h != horse_start
                    && h.distance(target2) >= 2
            })
            .expect("withdrawer start adjacent to mid2");
        for nb in w2_pos.neighbors() {
            if nb != mid2 {
                s2.map.get_mut(nb).unwrap().owner = Some(P1);
            }
        }
        s2.map.get_mut(w2_pos).unwrap().owner = Some(P1);
        for open in [target2, front2_pos, horse_start, step1, mid2, alt_mid2] {
            s2.map.get_mut(open).unwrap().owner = None;
        }
        let def2 = spawn(&mut s2, P2, UnitKind::Spearman, target2, 100);
        let horse = spawn(&mut s2, P0, UnitKind::Horseman, horse_start, 100);
        let front2 = spawn(&mut s2, P0, UnitKind::Spearman, front2_pos, 100);
        let w2 = spawn(&mut s2, P0, UnitKind::Spearman, w2_pos, 100);
        explore_all(&mut s2);

        let view2 = player_view(&s2, P0);
        assert_eq!(
            view2
                .units
                .iter()
                .find(|u| u.id == w2)
                .unwrap()
                .exit_path
                .as_deref(),
            Some(&[mid2][..])
        );
        for stop_on_block in [false, true] {
            let path = vec![step1, mid2, target2];
            let forecast = forecast_combined_attack(
                &view2,
                target2,
                &[
                    CombinedAttackInput {
                        unit: front2,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
                        stop_on_block: false,
                    },
                    CombinedAttackInput {
                        unit: horse,
                        kind: CombinedAttackKind::Melee,
                        path: path.clone(),
                        stop_on_block,
                    },
                ],
            )
            .expect("front2 always reaches");
            assert_eq!(
                forecast.attacks.len(),
                if stop_on_block { 1 } else { 2 },
                "round-2 blocked explicit path must {} (stop_on_block={stop_on_block})",
                if stop_on_block { "stop" } else { "reroute" }
            );
            let orders = vec![
                Order::MoveUnit {
                    unit: front2,
                    to: target2,
                },
                Order::MoveUnitPath {
                    unit: horse,
                    to: target2,
                    path,
                    stop_on_block,
                },
            ];
            assert!(crate::validate_orders(&s2, P0, &orders).is_empty());
            resolve_and_check_battles(
                &s2,
                orders,
                def2,
                Some(&forecast),
                &format!("round-2 blocked explicit path (stop_on_block={stop_on_block})"),
            );
        }

        // Part C: A standing confirmed route (`u.path`) whose intermediate tile was later blocked
        // by an enemy civilian (with an open alternate tile `alt_detour`) reroutes when
        // `stop_on_block: false` and stops when `stop_on_block: true`.
        for stop_on_block in [false, true] {
            let mut s3 = closed_border_state();
            let def3 = spawn(&mut s3, P2, UnitKind::Spearman, target, 100);
            let _enemy_civ = spawn(&mut s3, P2, UnitKind::Settler, detour, 100);
            let att3 = spawn(&mut s3, P0, UnitKind::Spearman, rear_pos, 100);
            let path = vec![detour, target];
            {
                let u = s3.units.get_mut(&att3).unwrap();
                u.goto = Some(target);
                u.path = path.clone();
                u.path_stop_on_block = stop_on_block;
            }
            explore_all(&mut s3);
            let view3 = player_view(&s3, P0);
            let forecast = forecast_combined_attack(
                &view3,
                target,
                &[CombinedAttackInput {
                    unit: att3,
                    kind: CombinedAttackKind::Melee,
                    path,
                    stop_on_block,
                }],
            );
            assert_eq!(
                forecast.is_some(),
                !stop_on_block,
                "standing explicit path through enemy civilian (stop_on_block={stop_on_block})"
            );
            resolve_and_check_battles(
                &s3,
                Vec::new(),
                def3,
                forecast.as_ref(),
                &format!(
                    "standing explicit path through enemy civilian (stop_on_block={stop_on_block})"
                ),
            );
        }
    }

    #[test]
    fn combined_forecast_entrant_matches_camp_and_open_tile_priority() {
        let mut s = flat_state(Faction::Rome, Faction::India);
        s.setup.barbarians = true;
        s.barbarians = Some(crate::rules::barbarians::BarbarianState::default());
        let camp_pos = Hex::new(6, 5);
        let guard = spawn(
            &mut s,
            PlayerId::BARBARIAN,
            UnitKind::Spearman,
            camp_pos,
            45,
        );
        s.barbarians
            .as_mut()
            .unwrap()
            .camps
            .push(crate::rules::barbarians::Camp {
                id: 0,
                pos: camp_pos,
                founded_turn: s.turn,
                guard: Some(guard),
                scout: None,
                raiders: Vec::new(),
                scout_report: None,
                raid: None,
                next_raid_turn: 0,
                next_spawn_turn: s.turn + 100,
                rite: None,
                plunder: 0,
            });
        // Scout has the lower ID, Horseman has the higher ID.
        let scout = spawn(&mut s, P0, UnitKind::Scout, camp_pos.neighbor(0), 100);
        let horse = spawn(&mut s, P0, UnitKind::Horseman, camp_pos.neighbor(3), 100);
        assert!(scout < horse);

        let v = view0(&mut s);
        let fc = forecast_combined_attack(
            &v,
            camp_pos,
            &[
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .unwrap();
        assert!(fc.killed);
        assert_eq!(
            fc.entrant,
            Some(horse),
            "Horseman enters visible camp ahead of lower-ID Scout"
        );

        // If Horseman dies to counterattack, surviving Scout is the entrant.
        s.units.get_mut(&horse).unwrap().hp = 1;
        s.units.get_mut(&guard).unwrap().hp = 25;
        let v_dead = view0(&mut s);
        let fc_dead = forecast_combined_attack(
            &v_dead,
            camp_pos,
            &[
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .unwrap();
        assert!(fc_dead.killed);
        assert_eq!(fc_dead.entrant, Some(scout));

        // Different arrival rounds: Scout arrives round 1 and kills guard; Horseman arrives round 2.
        s.units.get_mut(&horse).unwrap().hp = 100;
        s.units.get_mut(&horse).unwrap().pos = camp_pos.neighbor(3).neighbor(3);
        s.units.get_mut(&guard).unwrap().hp = 10;
        let v_rounds = view0(&mut s);
        let fc_rounds = forecast_combined_attack(
            &v_rounds,
            camp_pos,
            &[
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .unwrap();
        assert!(fc_rounds.killed);
        assert_eq!(fc_rounds.entrant, Some(scout));

        // Ranged wave kills guard while Scout and Horseman both arrive in round 1: Horseman enters.
        s.units.get_mut(&horse).unwrap().pos = camp_pos.neighbor(3);
        s.units.get_mut(&guard).unwrap().hp = 15;
        let archer = spawn(
            &mut s,
            P0,
            UnitKind::Archer,
            camp_pos.neighbor(1).neighbor(1),
            100,
        );
        let v_ranged = view0(&mut s);
        let fc_ranged = forecast_combined_attack(
            &v_ranged,
            camp_pos,
            &[
                CombinedAttackInput {
                    unit: archer,
                    kind: CombinedAttackKind::Ranged,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .unwrap();
        assert!(fc_ranged.killed_in_ranged);
        assert_eq!(fc_ranged.entrant, Some(horse));

        // Remove camp (ordinary open tile): lowest ID (Scout) enters first.
        s.barbarians.as_mut().unwrap().camps.clear();
        s.units.get_mut(&guard).unwrap().hp = 45;
        let v_open = view0(&mut s);
        let fc_open = forecast_combined_attack(
            &v_open,
            camp_pos,
            &[
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                    stop_on_block: false,
                },
            ],
        )
        .unwrap();
        assert!(fc_open.killed);
        assert_eq!(fc_open.entrant, Some(scout));
    }

    #[test]
    fn combined_forecast_entrant_is_none_after_mutual_kill_in_earlier_melee_round() {
        // When an earlier melee attacker kills a camp guard and dies in the same round, a
        // later-round pursuer drops its pursuit (`movement::void_pursuit`) and does not enter.
        for (early_kind, late_kind) in [
            (UnitKind::Scout, UnitKind::Horseman),
            (UnitKind::Horseman, UnitKind::Scout),
        ] {
            let mut s = flat_state(Faction::Rome, Faction::India);
            s.setup.barbarians = true;
            s.barbarians = Some(crate::rules::barbarians::BarbarianState::default());
            add_city(&mut s, P0, at(0, 0), 1);
            add_city(&mut s, P2, at(14, 14), 1);
            let camp_pos = Hex::new(6, 5);
            let guard = spawn(
                &mut s,
                PlayerId::BARBARIAN,
                UnitKind::Spearman,
                camp_pos,
                10,
            );
            s.barbarians
                .as_mut()
                .unwrap()
                .camps
                .push(crate::rules::barbarians::Camp {
                    id: 0,
                    pos: camp_pos,
                    founded_turn: s.turn,
                    guard: Some(guard),
                    scout: None,
                    raiders: Vec::new(),
                    scout_report: None,
                    raid: None,
                    next_raid_turn: 0,
                    next_spawn_turn: s.turn + 100,
                    rite: None,
                    plunder: 0,
                });
            // Early unit starts adjacent at 1 HP (kills guard, dies to counterattack in round 1);
            // late unit starts 2 tiles away (arrives round 2).
            let early = spawn(&mut s, P0, early_kind, camp_pos.neighbor(0), 1);
            let late = spawn(&mut s, P0, late_kind, camp_pos.neighbor(3).neighbor(3), 100);
            let v = view0(&mut s);
            let fc = forecast_combined_attack(
                &v,
                camp_pos,
                &[
                    CombinedAttackInput {
                        unit: early,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
                        stop_on_block: false,
                    },
                    CombinedAttackInput {
                        unit: late,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
                        stop_on_block: false,
                    },
                ],
            )
            .unwrap();
            assert!(fc.killed, "{early_kind:?} + {late_kind:?}: guard must fall");
            assert_eq!(
                fc.entrant, None,
                "{early_kind:?} mutual kill + late {late_kind:?}: nobody enters"
            );

            let mut orders = BTreeMap::new();
            orders.insert(
                P0,
                vec![
                    Order::MoveUnit {
                        unit: early,
                        to: camp_pos,
                    },
                    Order::MoveUnit {
                        unit: late,
                        to: camp_pos,
                    },
                ],
            );
            let (next, _) = crate::rules::resolve_turn(&s, &orders);
            assert!(!next.units.contains_key(&guard));
            assert!(!next.units.contains_key(&early));
            assert_ne!(
                next.units[&late].pos, camp_pos,
                "late {late_kind:?} must not enter after early {early_kind:?} mutual kill"
            );
            assert!(
                next.barbarians
                    .as_ref()
                    .unwrap()
                    .camp_at(camp_pos)
                    .is_some(),
                "camp must remain uncleared when nobody enters"
            );
        }
    }
}
