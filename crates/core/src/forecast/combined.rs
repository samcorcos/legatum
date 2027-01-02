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
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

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

/// Movement cost for `u` stepping from `from` to `to`, using the same unit-aware Coast
/// entry/exit and river crossing rules as `GameState::unit_edge_cost` (Sailing for Coast, plus Banking
/// for Ocean in Colonies, disembarking onto passable land costs 1, and
/// unbridged land-to-land river edges add +1 move unless roads exist on both sides).
fn step_move_cost(view: &PlayerView, u: &UnitView, from: Hex, to: Hex, target: Hex) -> Option<i32> {
    let tile = view.tile(to)?;
    if to == target && view.can_attack_peak(u.owner, u.kind, to) {
        return view.mountain_attack_cost(u, from, to);
    }
    if !tile.explored {
        return None;
    }
    if (view.can_embark_coast(u.owner) && tile.terrain == Some(Terrain::Coast))
        || (view.can_cross_ocean(u.owner) && tile.terrain == Some(Terrain::Ocean))
    {
        return Some(1);
    }
    let land = view.tile_move_cost_for(u.owner, to)?;
    let from_tile = view.tile(from);
    if from_tile
        .and_then(|t| t.terrain)
        .is_some_and(|t| view.rule_experiments.embarked_on(t))
    {
        return Some(1);
    }
    let bridged = from_tile.is_some_and(|t| t.road > 0) && tile.road > 0;
    let river = i32::from(!bridged && view.has_river_between(from, to));
    Some(land + river)
}

/// Exact melee arrival round for an explicit path (e.g. a queued `MoveUnitPath` waypoint route),
/// using only tiles explored in `view`, `rules::movement::can_step`, and atomic friendly hops
/// (`path::crossing_end` / `path::path_turns`).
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
            let step_cost = step_move_cost(view, u, prev, next, target)?;
            // Enemy units/cities block intermediate tiles and hop landings (only a non-hop final
            // step may enter `target`).
            let entering_target = end == i && step_idx == 0 && next == target;
            if !entering_target {
                let blocked_by_enemy = view
                    .units
                    .iter()
                    .any(|o| o.pos == next && o.military && is_enemy(view, o.owner))
                    || view
                        .cities
                        .iter()
                        .any(|c| c.pos == next && is_enemy(view, c.owner));
                if blocked_by_enemy {
                    return None;
                }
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
            return Some((round, positions));
        }
        rem = (rem - hop_cost).max(0);
        cur = landing;
        positions.push(cur);
        i = end + 1;
    }
    None
}

/// Which movement round (1-indexed step count) `u` reaches `target` for a melee attack this turn,
/// using only tiles explored in `view` and the engine's step/hop rules.
/// Returns `(arrival_round, round_positions)` where `round_positions[r - 1]` is the unit's tile
/// at the start of movement round `r`, or `None` if `u` cannot reach `target` this turn.
fn melee_arrival_round(
    view: &PlayerView,
    u: &UnitView,
    target: Hex,
    unit_hp: &BTreeMap<UnitId, i32>,
    departing: &BTreeSet<UnitId>,
) -> Option<(usize, Vec<Hex>)> {
    let start_moves = view.next_turn_moves(u, u.pos);
    if start_moves <= 0 || u.pos == target {
        return None;
    }
    // Early-out if `target` is explored-impassable for this unit (e.g. Ocean, Mountain, or Coast
    // without Currency).
    if !view.can_attack_peak(u.owner, u.kind, target) {
        view.tile_move_cost_for(u.owner, target)?;
    }
    if u.pos.distance(target) == 1 {
        let target_cost = step_move_cost(view, u, u.pos, target, target)?;
        return crate::rules::movement::can_step(start_moves, u.max_moves, target_cost)
            .then(|| (1, vec![u.pos]));
    }

    // Minimize (cost_spent, tie, steps) to match `path::find_path_by_index` /
    // `PlayerView::movement_path_with` (preferring land over Coast and roads over off-road on
    // equal-cost routes), then evaluate exact round/hop timing with `melee_arrival_round_for_path`.
    let mut best: BTreeMap<Hex, (i32, i32, usize)> = BTreeMap::new();
    let mut parent: BTreeMap<Hex, Hex> = BTreeMap::new();
    let mut heap: BinaryHeap<Reverse<(i32, i32, usize, Hex)>> = BinaryHeap::new();
    let mut best_target: Option<(i32, i32, usize, Hex)> = None;
    best.insert(u.pos, (0, 0, 0));
    heap.push(Reverse((0, 0, 0, u.pos)));

    while let Some(Reverse((cost_spent, tie, steps, cur))) = heap.pop() {
        if best
            .get(&cur)
            .is_some_and(|&b| b < (cost_spent, tie, steps))
        {
            continue;
        }
        // Every step costs at least 1, so once `cost_spent >= bc` no further expansion can beat
        // `best_target` on cost.
        if best_target.is_some_and(|(bc, _, _, _)| cost_spent >= bc) {
            break;
        }
        let rem_before = start_moves - cost_spent;
        if rem_before <= 0 {
            continue;
        }
        for next in cur.neighbors() {
            let Some(step_cost) = step_move_cost(view, u, cur, next, target) else {
                continue;
            };
            if !crate::rules::movement::can_step(rem_before, u.max_moves, step_cost) {
                continue;
            }
            let next_cost = cost_spent + step_cost;
            let next_tile = view.tile(next).expect("explored tile");
            let next_tie =
                tie + i32::from(
                    next_tile
                        .terrain
                        .is_some_and(|t| view.rule_experiments.embarked_on(t)),
                ) - i32::from(next_tile.road != 0);
            let next_steps = steps + 1;
            if next == target {
                if best_target
                    .is_none_or(|(bc, bt, bs, _)| (next_cost, next_tie, next_steps) < (bc, bt, bs))
                {
                    best_target = Some((next_cost, next_tie, next_steps, cur));
                }
                continue;
            }
            // Cannot walk through a visible enemy military unit or hostile city on the way.
            let blocked_by_enemy = view
                .units
                .iter()
                .any(|o| o.pos == next && o.military && is_enemy(view, o.owner))
                || view
                    .cities
                    .iter()
                    .any(|c| c.pos == next && is_enemy(view, c.owner));
            if blocked_by_enemy {
                continue;
            }
            let rem_after = start_moves - next_cost;
            if rem_after > 0
                && best
                    .get(&next)
                    .is_none_or(|&b| (next_cost, next_tie, next_steps) < b)
            {
                best.insert(next, (next_cost, next_tie, next_steps));
                parent.insert(next, cur);
                heap.push(Reverse((next_cost, next_tie, next_steps, next)));
            }
        }
    }
    let (_, _, _, origin) = best_target?;
    let mut route = vec![target, origin];
    let mut cur = origin;
    while cur != u.pos {
        let prev = parent.get(&cur).copied()?;
        if prev != u.pos {
            route.push(prev);
        }
        cur = prev;
    }
    route.reverse();
    melee_arrival_round_for_path(view, u, target, &route, unit_hp, departing)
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
    forecast_combined_attack_with_departing(view, target, attacks, &[])
}

/// Like [`forecast_combined_attack`], but also accepts `departing`: viewer units with queued
/// non-attack moves away from their starting tiles this turn so friendly-hop timing does not treat
/// vacating tiles as stationary occupancy.
pub fn forecast_combined_attack_with_departing(
    view: &PlayerView,
    target: Hex,
    attacks: &[CombinedAttackInput],
    departing: &[UnitId],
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
    let mut melee_by_round: BTreeMap<usize, Vec<UnitId>> = BTreeMap::new();
    let mut melee_positions: BTreeMap<UnitId, Vec<Hex>> = BTreeMap::new();
    let mut melee_count = 0usize;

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
                    u.id == inp.unit && u.owner == view.me && u.military && u.max_moves > 0
                }) else {
                    continue;
                };
                let arrival = if inp.path.is_empty() {
                    melee_arrival_round(view, u, target, &unit_hp, &departing_set)
                } else {
                    melee_arrival_round_for_path(
                        view,
                        u,
                        target,
                        &inp.path,
                        &unit_hp,
                        &departing_set,
                    )
                };
                let Some((arrival_round, positions)) = arrival else {
                    continue;
                };
                let Some(bf) = forecast_attack_mode(view, inp.unit, target, AttackMode::Melee)
                else {
                    continue;
                };
                if bf.ranged {
                    continue;
                }
                melee_by_round.entry(arrival_round).or_default().push(u.id);
                melee_positions.insert(u.id, positions);
                melee_count += 1;
            }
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
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
            },
            CombinedAttackInput {
                unit: m2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: far_spear,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
            },
            CombinedAttackInput {
                unit: far_archer,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
            },
            CombinedAttackInput {
                unit: keshig,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: m1,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: r2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: m2,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: m2,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: healthy,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
            },
            CombinedAttackInput {
                unit: detour,
                kind: CombinedAttackKind::Melee,
                path: detour_path.clone(),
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
            },
            CombinedAttackInput {
                unit: survivor,
                kind: CombinedAttackKind::Melee,
                path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: det_a,
                    kind: CombinedAttackKind::Melee,
                    path: detour_path.clone(),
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
                },
                CombinedAttackInput {
                    unit: det_b,
                    kind: CombinedAttackKind::Melee,
                    path: detour_path.clone(),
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
                },
                CombinedAttackInput {
                    unit: second_r2,
                    kind: CombinedAttackKind::Melee,
                    path: r2_path.clone(),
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
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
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
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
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
                },
                CombinedAttackInput {
                    unit: partner,
                    kind: CombinedAttackKind::Melee,
                    path: partner_path.clone(),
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
            },
            CombinedAttackInput {
                unit: sp2,
                kind: CombinedAttackKind::Melee,
                path: vec![],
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
                },
                CombinedAttackInput {
                    unit: sp2,
                    kind: CombinedAttackKind::Melee,
                    path: vec![coast_approach, target],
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
                    },
                    CombinedAttackInput {
                        unit: o2,
                        kind: CombinedAttackKind::Melee,
                        path: vec![],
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
        s.player_mut(P0).techs.insert(TechId::Currency);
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
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![],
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
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![land_mid, target],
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
                },
                CombinedAttackInput {
                    unit: hoplite,
                    kind: CombinedAttackKind::Melee,
                    path: vec![coast_mid, target],
                },
            ],
        )
        .expect("explicit coast combined forecast");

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
            },
            CombinedAttackInput {
                unit: k2,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
            },
            CombinedAttackInput {
                unit: k3,
                kind: CombinedAttackKind::Ranged,
                path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: a2,
                    kind: CombinedAttackKind::Melee,
                    path: vec![Hex::new(5, 6), target],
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
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: scout,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
                },
                CombinedAttackInput {
                    unit: horse,
                    kind: CombinedAttackKind::Melee,
                    path: Vec::new(),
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
                    },
                    CombinedAttackInput {
                        unit: late,
                        kind: CombinedAttackKind::Melee,
                        path: Vec::new(),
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
