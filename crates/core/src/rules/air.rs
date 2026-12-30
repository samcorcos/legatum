//! The Modern and Future air layer (era overhaul phase A2, `UnitClass::Air`).
//!
//! Aircraft live in a city's hangar (`GameState::aircraft`, two slots or three after Stealth
//! Technology), never on a map tile: they are not garrison, cannot be attacked on a tile, never
//! capture, and are lost with their city. One order per aircraft per turn:
//! - `Order::AirStrike`: strike a visible enemy unit or city within `data::BOMBER_RANGE` (Bomber)
//!   or `data::FIGHTER_STRIKE_RANGE` (Fighter, its own strength, no city bonus) of its city. It
//!   resolves in the ranged phase with no retaliation, like any shot.
//! - `Order::Rebase`: move to any other own city's hangar with room, at any distance, at the end of
//!   the ranged phase (the aircraft cannot strike that turn).
//! - `Order::AirRecon`: scout any tile within the aircraft's strike range of its city: the tiles
//!   within `data::RECON_RADIUS` of it are in the team's sight for the next turn only, so a strike
//!   can be ordered then. Recorded in `settle_recon`, the last step of the ranged phase; the
//!   aircraft has used its order (no strike that turn) but a Fighter still guards. A strike scouts
//!   its target the same way, so a follow-up strike needs no separate Recon.
//! - `Order::UpgradeAircraft`: upgrade a based aircraft to its newest researched form (a Biplane
//!   to a Fighter or a Bomber, the player's choice; a Fighter or Bomber to its Stealth form).
//! - `Order::AirHeal`: stand down for repairs instead of covering raids.
//!
//! Fighters on Air Superiority automatically duel one-on-one over raids in reach. Each
//! combatant is spent for the turn. Only unpaired guards can intercept a Bomber, which
//! never fires back. A Fighter with a valid strike cannot also provide automatic cover.
//!
//! An Air Defence (`BuildingKind::AirDefence`, the Modern era) intercepts a strike on its own
//! city's tile the same way, one strike per turn, with no hangar slot: a Jet Fighter's strength
//! (`AIR_DEFENCE_INTERCEPTOR`) takes the Fighter's place in the duel, and it takes no damage
//! (a building is not shot down). A strike on that tile meets the Air Defence before any Fighter.
//! Stealth Bombers pass it as they pass every Fighter but a Stealth Fighter.
//!
//! Resolution reuses the unit machinery: an aircraft that acts this turn becomes a temporary map
//! unit at its city for the ranged phase (same id, `rules::is_military` is false for aircraft so it
//! is never a garrison or target) and is written back to the hangar afterwards.

mod superiority;

use super::{battle, hostile};
use crate::data;
use crate::events::Event;
use crate::game::unit_with_id;
use crate::hex::Hex;
use crate::orders::Order;
use crate::state::{AirRecon, Aircraft, GameState};
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

/// The interceptor an Air Defence fields in a duel: a Jet Fighter's stats at full HP, standing in
/// its city for the ranged phase. It is neither a hangar aircraft nor harmed by the duel.
pub const AIR_DEFENCE_INTERCEPTOR: UnitKind = UnitKind::JetFighter;

const NO_SUCH_AIRCRAFT: &str = "No such aircraft of yours";

/// The aircraft in `city`'s hangar.
pub fn hangar(state: &GameState, city: CityId) -> impl Iterator<Item = &Aircraft> {
    state.aircraft.iter().filter(move |a| a.city == city)
}

pub fn find(state: &GameState, id: UnitId) -> Option<&Aircraft> {
    state.aircraft.iter().find(|a| a.id == id)
}

/// The owner of an aircraft: the owner of its city.
pub fn owner_of(state: &GameState, plane: &Aircraft) -> Option<PlayerId> {
    state.cities.get(&plane.city).map(|c| c.owner)
}

/// Why `city` cannot base another aircraft now (its hangar is full).
pub fn hangar_blocker(state: &GameState, city: CityId) -> Option<String> {
    let cap = state.cities.get(&city).map_or(data::AIR_BASE_CAP, |c| {
        data::air_base_cap(&state.player(c.owner).techs)
    });
    (hangar(state, city).count() >= cap)
        .then(|| format!("The hangar is full: a city bases {} aircraft", cap))
}

/// A new aircraft completed in `city`'s hangar.
pub fn base_new(state: &mut GameState, city: CityId, kind: UnitKind) {
    let id = state.alloc_unit_id();
    let owner = state.cities[&city].owner;
    let xp = super::promotion::starting_xp(state, owner, kind);
    state.aircraft.push(Aircraft {
        id,
        kind,
        city,
        hp: data::UNIT_HP,
        xp,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
}

/// The aircraft of a city that falls or is razed are lost with it.
pub fn lose_city_aircraft(state: &mut GameState, city: CityId, events: &mut Vec<Event>) {
    let Some(c) = state.cities.get(&city) else {
        return;
    };
    let (owner, at) = (c.owner, c.pos);
    let lost: Vec<Aircraft> = state
        .aircraft
        .iter()
        .filter(|a| a.city == city)
        .cloned()
        .collect();
    state.aircraft.retain(|a| a.city != city);
    for a in lost {
        events.push(Event::UnitDestroyed {
            unit: a.id,
            owner,
            unit_kind: a.kind,
            at,
            unit_name: a.name,
        });
    }
}

pub(super) fn mission_plane(order: &Order) -> Option<UnitId> {
    match *order {
        Order::AirStrike { plane, .. }
        | Order::Rebase { plane, .. }
        | Order::AirHeal { plane }
        | Order::AirRecon { plane, .. }
        | Order::UpgradeAircraft { plane, .. } => Some(plane),
        _ => None,
    }
}

/// A disband and an air mission compete for the same aircraft's turn.
pub(super) fn first_air_orders(orders: &[Order]) -> impl Iterator<Item = (usize, UnitId, &Order)> {
    let mut seen = BTreeSet::new();
    orders.iter().enumerate().filter_map(move |(index, order)| {
        let plane = match *order {
            Order::DisbandUnit { unit } => unit,
            _ => mission_plane(order)?,
        };
        seen.insert(plane).then_some((index, plane, order))
    })
}

/// Apply `player`'s Phase 2 air rebases and aircraft upgrades to `state` in deterministic
/// aircraft-id order, matching `resolve_air_actions`. Shared by `projected_raze_lost_aircraft`.
pub(crate) fn project_air_orders(
    state: &mut GameState,
    player: PlayerId,
    orders: &[Order],
    visible: &crate::bitset::BitSet,
) {
    let mut rebases = BTreeMap::new();
    let mut upgrades = BTreeMap::new();
    for (_, plane, order) in first_air_orders(orders) {
        match *order {
            Order::Rebase { to, .. } => {
                rebases.insert(plane, to);
            }
            Order::UpgradeAircraft { to, .. } => {
                upgrades.insert(plane, to);
            }
            _ => {}
        }
    }
    for (plane, to) in rebases {
        if validate_rebase(state, player, plane, to, &mut BTreeMap::new()).is_ok()
            && let Some(a) = find_mut(state, plane)
        {
            a.city = to;
        }
    }
    for (plane, via) in upgrades {
        if let Ok((to, cost)) = validate_upgrade(
            state,
            player,
            plane,
            via,
            crate::resources::ViewSupply::planning_with_visible(state, player, visible).as_ref(),
        ) {
            state.player_mut(player).gold -= cost;
            if let Some(a) = find_mut(state, plane) {
                a.kind = to;
            }
        }
    }
}

/// Check `player`'s air orders. The caller projects valid same-turn surprise wars into `state`
/// before checking strikes, as it does for ranged attacks.
///
/// Upgrades are checked against `economy`, the state after this list's valid unit and city
/// orders (`validate_orders` in `rules`): resolution pays for them in the ranged phase, after
/// unit upgrades and city purchases, in aircraft-id order. Each valid upgrade is applied to
/// `economy` in that same order, so the Gold and supply a second upgrade sees are what is left
/// after the first, and an order resolution would refuse is refused here.
pub fn validate_orders(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
    economy: GameState,
) -> Vec<crate::orders::OrderError> {
    let evacuated: BTreeSet<(PlayerId, UnitId)> = BTreeSet::new();
    validate_orders_with_evacuations(state, player, orders, economy, &evacuated)
}

pub(crate) fn validate_orders_with_evacuations(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
    mut economy: GameState,
    evacuated: &BTreeSet<(PlayerId, UnitId)>,
) -> Vec<crate::orders::OrderError> {
    let mut errors = Vec::new();
    let mut acted = BTreeSet::new();
    let mut vision = None;
    let mut rebases: Vec<(UnitId, CityId, usize)> = Vec::new();
    let mut upgrades: Vec<(UnitId, Option<UnitKind>, usize)> = Vec::new();
    for (index, order) in orders.iter().enumerate() {
        if let Order::DisbandUnit { unit } = order {
            // Disbands are validated in the unit phase, before purchases.
            acted.insert(*unit);
            continue;
        }
        let Some(plane) = mission_plane(order) else {
            continue;
        };
        let owned = own_plane(state, player, plane).is_ok();
        if owned && acted.contains(&plane) {
            errors.push(crate::orders::OrderError {
                index,
                message: format!(
                    "Your {} already has an order this turn (one per aircraft)",
                    find(state, plane).map_or("aircraft", |a| crate::data::unit_name_for(
                        state.player(player).faction,
                        a.kind
                    ))
                ),
            });
            continue;
        }
        if evacuated.contains(&(player, plane)) {
            // Already validated and applied (or rejected) during same-turn raze evacuation.
            acted.insert(plane);
            continue;
        }
        let result = match order {
            Order::AirStrike { target, .. } => {
                validate_strike(state, player, plane, *target, &mut vision)
            }
            Order::Rebase { to, .. } => {
                if owned {
                    acted.insert(plane);
                }
                rebases.push((plane, *to, index));
                continue;
            }
            Order::AirHeal { .. } => own_plane(state, player, plane).map(|_| ()),
            Order::AirRecon { target, .. } => validate_recon(state, player, plane, *target),
            Order::UpgradeAircraft { to, .. } => {
                // Resolution takes the first order for each aircraft, so this one holds it.
                if owned {
                    acted.insert(plane);
                }
                upgrades.push((plane, *to, index));
                continue;
            }
            _ => unreachable!(),
        };
        if let Err(message) = result {
            errors.push(crate::orders::OrderError { index, message });
        } else {
            acted.insert(plane);
        }
    }
    let mut need_sort = false;
    if !rebases.is_empty() {
        need_sort = true;
        rebases.sort();
        for (plane, to, index) in rebases {
            match validate_rebase(&economy, player, plane, to, &mut BTreeMap::new()) {
                Ok(()) => {
                    if let Some(a) = find_mut(&mut economy, plane) {
                        a.city = to;
                    }
                }
                Err(message) => errors.push(crate::orders::OrderError { index, message }),
            }
        }
    }
    if !upgrades.is_empty() {
        need_sort = true;
        upgrades.sort();
        for (plane, via, index) in upgrades {
            match validate_upgrade(
                &economy,
                player,
                plane,
                via,
                crate::resources::ViewSupply::planning(&economy, player).as_ref(),
            ) {
                Ok((to, cost)) => {
                    economy.player_mut(player).gold -= cost;
                    if let Some(a) = find_mut(&mut economy, plane) {
                        a.kind = to;
                    }
                }
                Err(message) => errors.push(crate::orders::OrderError { index, message }),
            }
        }
    }
    if need_sort {
        errors.sort_by_key(|e| e.index);
    }
    errors
}

/// The form this aircraft upgrades to along the line `via` (None: the default line) and its
/// Gold price.
pub fn upgrade_price(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
    via: Option<UnitKind>,
) -> Result<(UnitKind, i32), String> {
    let (aircraft, city) = own_plane(state, player, plane)?;
    if crate::limited_wars::is_occupied(state, city) {
        return Err(format!(
            "{} is occupied and cannot upgrade aircraft",
            city.name
        ));
    }
    if let Some(choice) = via
        && !data::upgrade_choices(aircraft.kind).contains(&choice)
    {
        return Err(format!(
            "{} cannot upgrade to {}",
            data::unit_name(aircraft.kind),
            data::unit_name(choice)
        ));
    }
    let (to, _, price) = super::units::upgrade_plan_via(state, player, aircraft.kind, via)
        .ok_or_else(|| {
            let next = via.or(data::unit_stats(aircraft.kind).upgrades_to);
            match next.and_then(|n| data::unit_requires(state.setup.rule_experiments, n)) {
                Some(tech) => format!(
                    "{} needs {}",
                    data::unit_name(aircraft.kind),
                    data::tech_name(tech)
                ),
                None => format!("{} has no upgrade", data::unit_name(aircraft.kind)),
            }
        })?;
    Ok((to, price.total))
}

fn validate_upgrade(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
    via: Option<UnitKind>,
    supply: Option<&crate::resources::ViewSupply>,
) -> Result<(UnitKind, i32), String> {
    let (to, cost) = upgrade_price(state, player, plane, via)?;
    if state.player(player).gold < cost {
        return Err(format!(
            "Not enough Gold to upgrade to {}: costs {cost}",
            data::unit_name(to)
        ));
    }
    let rules = state.setup.rule_experiments;
    let (aircraft, _) = own_plane(state, player, plane)?;
    // The hangar assembles new planes locally, but an upgrade keeps the plane's empire supply.
    if rules.industry {
        if let Some(reason) = crate::industry::upgrade_supply_check::<String>(
            state,
            player,
            aircraft.id,
            aircraft.kind,
            false,
            to,
            |_| 0,
            supply,
        ) {
            return Err(reason);
        }
    } else if let Some(need) = crate::resources::unit_need_in(rules, to)
        && crate::resources::unit_need_in(rules, aircraft.kind) != Some(need)
        && let Some(reason) = crate::resources::shortage_after_with_supply::<String>(
            state, player, need, None, 0, supply,
        )
    {
        return Err(reason);
    }
    Ok((to, cost))
}

pub(super) fn own_plane(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
) -> Result<(&Aircraft, &crate::state::City), String> {
    let a = find(state, plane).ok_or_else(|| NO_SUCH_AIRCRAFT.to_string())?;
    let city = state
        .cities
        .get(&a.city)
        .filter(|c| c.owner == player)
        .ok_or_else(|| NO_SUCH_AIRCRAFT.to_string())?;
    Ok((a, city))
}

fn validate_strike(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
    target: Hex,
    vision: &mut Option<crate::bitset::BitSet>,
) -> Result<(), String> {
    let (a, city) = own_plane(state, player, plane)?;
    let stats = data::unit_stats(a.kind);
    if stats.ranged <= 0 {
        return Err(format!("{} cannot strike", data::unit_name(a.kind)));
    }
    let dist = city.pos.distance(target);
    if dist < 1 || (!data::has_unlimited_air_range(a.kind) && dist > stats.range) {
        return Err(format!(
            "target is out of range: {dist} tiles from {}, range {}",
            city.name, stats.range
        ));
    }
    battle::check_visible(state, player, target, vision)?;
    match battle::target_at(state, player, target) {
        Ok(_) => Ok(()),
        // Rules 141: an empty barbarian camp can be blown up from the air.
        Err(_) if super::bombard::empty_camp_at(state, player, target).is_some() => Ok(()),
        Err(reason) => Err(reason),
    }
}

/// A Recon needs an own aircraft and a tile on the map within its strike range of its city (the
/// same reach as its strike, seen or not: scouting is how a target becomes seen).
fn validate_recon(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
    target: Hex,
) -> Result<(), String> {
    if find(state, plane).is_none()
        && let Some(unit) = state.units.get(&plane).filter(|u| u.owner == player)
    {
        return Err(format!(
            "{} is not an aircraft: only aircraft can scout from the air",
            data::unit_name(unit.kind)
        ));
    }
    let (a, city) = own_plane(state, player, plane)?;
    let range = data::unit_stats(a.kind).range;
    let dist = city.pos.distance(target);
    if state.map.index(target).is_none() {
        return Err("that tile is off the map".to_string());
    }
    if dist < 1 {
        return Err(format!("pick a tile away from {}", city.name));
    }
    if !data::has_unlimited_air_range(a.kind) && dist > range {
        return Err(format!(
            "target is out of range: {dist} tiles from {}, range {range}",
            city.name
        ));
    }
    Ok(())
}

/// The turn's reconnaissance, the last step of the ranged phase (after strikes, rebases and
/// upgrades; each valid strike then records its own reveal): each valid `Order::AirRecon` records a reveal of its target for the next turn
/// (`visibility::add_recon_sight`: live only when `state.turn` is one past the recorded turn, so
/// nothing changes this turn's movement or fire). Reveals older than the turn just played are
/// dropped here.
fn settle_recon(
    state: &mut GameState,
    mut recons: Vec<(UnitId, PlayerId, Hex)>,
    events: &mut Vec<Event>,
) {
    let turn = state.turn;
    state
        .air_recons
        .retain(|r| r.turn.saturating_add(1) >= turn);
    recons.sort();
    for (plane, player, target) in recons {
        match validate_recon(state, player, plane, target) {
            Ok(()) => record_reveal(state, player, target),
            Err(reason) => events.push(Event::OrderFailed {
                player,
                reason: format!("Recon by aircraft {} failed: {reason}", plane.0),
            }),
        }
    }
}

/// Record a reveal of `target` for `owner` next turn (`visibility::add_recon_sight`), once.
fn record_reveal(state: &mut GameState, owner: PlayerId, target: Hex) {
    let recon = AirRecon {
        owner,
        target,
        turn: state.turn,
    };
    if !state.air_recons.contains(&recon) {
        state.air_recons.push(recon);
    }
}

pub(crate) fn validate_rebase(
    state: &GameState,
    player: PlayerId,
    plane: UnitId,
    to: CityId,
    rebased_into: &mut BTreeMap<CityId, usize>,
) -> Result<(), String> {
    let (_, from) = own_plane(state, player, plane)?;
    let dest = state
        .cities
        .get(&to)
        .filter(|c| c.owner == player)
        .ok_or_else(|| "aircraft rebase only to your own cities".to_string())?;
    if dest.id == from.id {
        return Err("it is already based there".into());
    }
    if dest.razing && dest.population <= 1 {
        return Err(format!("{} is being razed this turn", dest.name));
    }
    if crate::limited_wars::is_occupied(state, dest) {
        return Err(format!(
            "{} is occupied and cannot base incoming aircraft",
            dest.name
        ));
    }
    let added = rebased_into.entry(to).or_default();
    let cap = data::air_base_cap(&state.player(player).techs);
    if hangar(state, to).count() + *added >= cap {
        return Err(format!("{}'s hangar is full ({} aircraft)", dest.name, cap));
    }
    *added += 1;
    Ok(())
}

/// The ranged phase with its air part: interceptions, then every strike that stands joins the
/// unit orders in `battle::resolve_ranged` (one stage, no retaliation); afterwards aircraft return
/// to their hangars and the turn's rebases happen.
pub fn resolve_ranged_phase(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    ranged: Vec<(PlayerId, UnitId, Hex)>,
    events: &mut Vec<Event>,
) -> Vec<battle::HeldShot> {
    let evacuated: BTreeSet<(PlayerId, UnitId)> = BTreeSet::new();
    resolve_ranged_phase_with_evacuations(state, orders, ranged, &evacuated, events)
}

pub(crate) fn resolve_ranged_phase_with_evacuations(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    ranged: Vec<(PlayerId, UnitId, Hex)>,
    evacuated: &BTreeSet<(PlayerId, UnitId)>,
    events: &mut Vec<Event>,
) -> Vec<battle::HeldShot> {
    let has_air_orders = orders.values().any(|list| {
        list.iter().any(|o| {
            matches!(
                o,
                Order::AirStrike { .. }
                    | Order::Rebase { .. }
                    | Order::AirHeal { .. }
                    | Order::AirRecon { .. }
                    | Order::UpgradeAircraft { .. }
            )
        })
    });
    if !has_air_orders && state.aircraft.is_empty() && evacuated.is_empty() {
        let held = battle::resolve_ranged(state, &ranged, events);
        if !state.air_recons.is_empty() {
            let turn = state.turn;
            state
                .air_recons
                .retain(|r| r.turn.saturating_add(1) >= turn);
        }
        return held;
    }
    let mut busy = BTreeSet::new();
    let held = resolve_air_actions(state, orders, ranged, evacuated, &mut busy, events);
    heal_resting(state, &busy);
    held
}

/// How much a based aircraft regains on a turn it rests (no order, no interception): the same
/// as a ground unit resting in its own territory, with Mass Mobilisation's bonus.
pub fn resting_heal(state: &GameState, plane: &Aircraft) -> crate::types::Breakdown {
    let mut result = crate::types::Breakdown::default();
    let Some(owner) = owner_of(state, plane) else {
        return result;
    };
    result.add("Resting in its hangar", data::HEAL_TERRITORY);
    if state
        .player(owner)
        .techs
        .contains(&TechId::MassMobilisation)
    {
        result.add("Mass Mobilisation", data::MASS_MOBILISATION_HOME_HEAL);
    }
    if plane.promotions.contains(&VeteranPerk::GroundCrew) {
        result.add("Ground Crew", super::promotion::GROUND_CREW_HEAL);
    }
    result
}

/// Aircraft at rest (including AirHeal) that fought no interception heal in their hangar, as a
/// resting ground unit does (rules 135). Before, an aircraft regained health only on a level-up.
fn heal_resting(state: &mut GameState, busy: &BTreeSet<UnitId>) {
    let heals: Vec<(UnitId, i32)> = state
        .aircraft
        .iter()
        .filter(|a| !busy.contains(&a.id) && a.hp < data::UNIT_HP)
        .map(|a| (a.id, resting_heal(state, a).total))
        .collect();
    for (id, heal) in heals {
        if let Some(a) = find_mut(state, id) {
            a.hp = (a.hp + heal).min(data::UNIT_HP);
        }
    }
}

/// `busy` collects aircraft with a non-healing order or an engagement, so they cannot rest.
fn resolve_air_actions(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    mut ranged: Vec<(PlayerId, UnitId, Hex)>,
    evacuated: &BTreeSet<(PlayerId, UnitId)>,
    busy: &mut BTreeSet<UnitId>,
    events: &mut Vec<Event>,
) -> Vec<battle::HeldShot> {
    let mut strikes = Vec::new();
    let mut rebases = Vec::new();
    let mut upgrades = Vec::new();
    let mut recons = Vec::new();
    let mut healing = BTreeSet::new();
    let mut seen = evacuated.clone();
    for (player, list) in orders {
        for order in list.iter() {
            match order {
                Order::DisbandUnit { unit } => {
                    seen.insert((*player, *unit));
                }
                Order::AirStrike { plane, target } if seen.insert((*player, *plane)) => {
                    strikes.push((*plane, *player, *target));
                }
                Order::Rebase { plane, to } if seen.insert((*player, *plane)) => {
                    rebases.push((*plane, *player, *to));
                }
                Order::AirHeal { plane } if seen.insert((*player, *plane)) => {
                    match own_plane(state, *player, *plane) {
                        Ok(_) => {
                            healing.insert(*plane);
                        }
                        Err(reason) => events.push(Event::OrderFailed {
                            player: *player,
                            reason,
                        }),
                    }
                }
                Order::AirRecon { plane, target } if seen.insert((*player, *plane)) => {
                    recons.push((*plane, *player, *target));
                }
                Order::UpgradeAircraft { plane, to } if seen.insert((*player, *plane)) => {
                    upgrades.push((*plane, *player, *to));
                }
                _ => {}
            }
        }
    }
    busy.extend(seen.iter().filter_map(|&(player, plane)| {
        (!healing.contains(&plane) && own_plane(state, player, plane).is_ok()).then_some(plane)
    }));
    if strikes.is_empty() && rebases.is_empty() && upgrades.is_empty() {
        let held = battle::resolve_ranged(state, &ranged, events);
        settle_recon(state, recons, events);
        return held;
    }
    strikes.sort();
    let mut vision: BTreeMap<TeamId, Option<crate::bitset::BitSet>> = BTreeMap::new();
    let mut ghosts: BTreeSet<UnitId> = BTreeSet::new();
    // Validate all strikes before interception so a valid Fighter strike uses its order
    // even when that Fighter's id comes after the incoming striker's id.
    let valid_strikes: Vec<_> = strikes
        .into_iter()
        .filter(|(plane, player, target)| {
            let v = vision.entry(state.team_of(*player)).or_default();
            if let Err(reason) = validate_strike(state, *player, *plane, *target, v) {
                events.push(Event::OrderFailed {
                    player: *player,
                    reason: format!("Air strike by aircraft {} failed: {reason}", plane.0),
                });
                false
            } else {
                true
            }
        })
        .collect();
    // A strike scouts its target like a Recon, landed or intercepted: the crew saw the area.
    let struck: Vec<(PlayerId, Hex)> = valid_strikes
        .iter()
        .map(|(_, player, target)| (*player, *target))
        .collect();
    let mut used_fighters: BTreeSet<UnitId> = valid_strikes
        .iter()
        .filter(|(plane, _, _)| find(state, *plane).is_some_and(|a| data::is_fighter(a.kind)))
        .map(|(plane, _, _)| *plane)
        .collect();
    used_fighters.extend(healing);
    let mut raids = Vec::new();
    let mut duels = Vec::new();
    let mut defences: BTreeSet<CityId> = BTreeSet::new();
    let mut defence_units: BTreeSet<UnitId> = BTreeSet::new();
    for (plane, player, target) in valid_strikes {
        let striker_kind = find(state, plane).map(|a| a.kind);
        let defence = if striker_kind == Some(UnitKind::StealthBomber) {
            None
        } else {
            air_defence_at(state, player, target, &defences)
        };
        if let Some((city, owner)) = defence {
            defences.insert(city);
            let id = state.alloc_unit_id();
            let pos = state.cities[&city].pos;
            let interceptor = unit_with_id(state, id, owner, AIR_DEFENCE_INTERCEPTOR, pos);
            state.units.insert(id, interceptor);
            defence_units.insert(id);
            duels.push((plane, id, target));
        } else {
            raids.push((plane, player, target));
        }
        ghost(state, plane, &mut ghosts);
    }
    superiority::allocate(state, raids, used_fighters, &mut duels, &mut ranged);
    if !duels.is_empty() {
        let mut fights = Vec::new();
        let mut returning = Vec::new();
        for (plane, fighter, target) in duels {
            let battery = defence_units.contains(&fighter);
            if !battery {
                // Both temporary units fight over the raid, never at a hidden air base.
                for id in [plane, fighter] {
                    ghost(state, id, &mut ghosts);
                    let unit = state.units.get_mut(&id).expect("aircraft in flight");
                    returning.push((id, unit.pos));
                    unit.pos = target;
                }
            }
            let mut fight = battle::plan_fight(
                state,
                plane,
                battle::Target::Unit(fighter),
                if battery {
                    battle::FightKind::Melee
                } else {
                    battle::FightKind::Meeting
                },
            );
            if battery || data::is_bomber(state.units[&plane].kind) {
                fight.damage_to_defender = 0;
            } else {
                // Equal aircraft deal 50. Add rather than multiply so a veteran's
                // strength advantage does not also multiply this bonus.
                const DOGFIGHT_DAMAGE_BONUS: i32 = 20;
                fight.damage_to_defender += DOGFIGHT_DAMAGE_BONUS;
                fight.damage_to_attacker += DOGFIGHT_DAMAGE_BONUS;
            }
            fights.push(fight);
        }
        battle::apply_fights(state, &fights, events);
        // An airborne temporary unit must not grant ground shooters sight at the target.
        for (id, home) in returning {
            if let Some(unit) = state.units.get_mut(&id) {
                unit.pos = home;
            }
        }
        for id in &defence_units {
            state.units.remove(id);
        }
    }
    let held = battle::resolve_ranged(state, &ranged, events);
    // Back to the hangars: survivors keep their wounds; the destroyed are gone.
    busy.extend(ghosts.iter().copied());
    for id in ghosts {
        match state.units.remove(&id) {
            Some(u) => {
                if let Some(a) = state.aircraft.iter_mut().find(|a| a.id == id) {
                    a.hp = u.hp;
                    a.xp = u.xp;
                }
            }
            None => state.aircraft.retain(|a| a.id != id),
        }
    }
    rebases.sort();
    for (plane, player, to) in rebases {
        let ok = validate_rebase(state, player, plane, to, &mut BTreeMap::new());
        let (from, kind) = match find(state, plane) {
            Some(a) if ok.is_ok() => (a.city, a.kind),
            _ => {
                if let Err(reason) = ok {
                    events.push(Event::OrderFailed {
                        player,
                        reason: format!("Rebase of aircraft {} failed: {reason}", plane.0),
                    });
                }
                continue;
            }
        };
        if let Some(a) = state.aircraft.iter_mut().find(|a| a.id == plane) {
            a.city = to;
        }
        events.push(Event::AircraftRebased {
            plane,
            owner: player,
            kind,
            from,
            to,
        });
    }
    upgrades.sort();
    for (plane, player, via) in upgrades {
        match validate_upgrade(state, player, plane, via, None) {
            Ok((to, cost)) => {
                state.player_mut(player).gold -= cost;
                find_mut(state, plane).expect("validated aircraft").kind = to;
                events.push(Event::UnitUpgraded {
                    unit: plane,
                    owner: player,
                    to,
                    gold: cost,
                });
            }
            Err(reason) => events.push(Event::OrderFailed {
                player,
                reason: format!("Upgrade of aircraft {} failed: {reason}", plane.0),
            }),
        }
    }
    settle_recon(state, recons, events);
    for (owner, target) in struck {
        record_reveal(state, owner, target);
    }
    held
}

/// The city whose Air Defence meets a strike by `player` on `target`: a city standing on that tile
/// with an Air Defence, hostile to the striker, that has not intercepted yet this turn.
pub fn air_defence_at(
    state: &GameState,
    player: PlayerId,
    target: Hex,
    used: &BTreeSet<CityId>,
) -> Option<(CityId, PlayerId)> {
    state
        .cities
        .values()
        .find(|c| {
            c.pos == target
                && !used.contains(&c.id)
                && data::has_building(&c.buildings, BuildingKind::AirDefence)
                && hostile(state, player, c.owner)
        })
        .map(|c| (c.id, c.owner))
}

fn find_mut(state: &mut GameState, id: UnitId) -> Option<&mut Aircraft> {
    state.aircraft.iter_mut().find(|a| a.id == id)
}

/// A temporary map unit for an aircraft that acts this turn (same id, at its city).
fn ghost(state: &mut GameState, plane: UnitId, ghosts: &mut BTreeSet<UnitId>) {
    if !ghosts.insert(plane) {
        return;
    }
    let a = find(state, plane).expect("validated aircraft").clone();
    let city = &state.cities[&a.city];
    let (owner, pos) = (city.owner, city.pos);
    let mut u = unit_with_id(state, a.id, owner, a.kind, pos);
    u.hp = a.hp;
    u.xp = a.xp;
    // Its veteran perks fight with it, and a plane shot down is reported by its name. Its record
    // stays in the hangar (`battle_record::record` updates it there after the turn).
    u.promotions = a.promotions;
    u.name = a.name;
    state.units.insert(a.id, u);
}

#[cfg(test)]
mod tests {
    use super::super::promotion;
    use super::super::test_support::*;
    use super::*;
    use crate::rules::resolve_tactical_turn;

    const P0: PlayerId = PlayerId(0);
    const P1: PlayerId = PlayerId(1);

    /// Two empires, P0's city at (3,4) with a Scout for sight, P1's city at (7,4).
    fn arena() -> (GameState, CityId, CityId) {
        let mut s = game(&[0, 1]);
        let a = city(&mut s, 0, hex(3, 4), 3);
        let b = city(&mut s, 1, hex(7, 4), 3);
        (s, a, b)
    }

    /// The air check alone, with nothing else in the order list spending first.
    fn validate_orders(
        s: &GameState,
        player: PlayerId,
        orders: &[Order],
    ) -> Vec<crate::orders::OrderError> {
        super::validate_orders(s, player, orders, s.clone())
    }

    fn strike(plane: UnitId, at: Hex) -> BTreeMap<PlayerId, Vec<Order>> {
        orders(0, vec![Order::AirStrike { plane, target: at }])
    }

    fn plane_hp(s: &GameState, id: UnitId) -> Option<i32> {
        find(s, id).map(|a| a.hp)
    }

    #[test]
    fn reciprocal_raids_pair_once_and_both_bombers_pass() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        unit(&mut s, 1, UnitKind::Scout, hex(4, 5));
        for city in [a, b] {
            base_new(&mut s, city, UnitKind::Bomber);
            base_new(&mut s, city, UnitKind::Fighter);
        }
        let [our_bomber, our_fighter, their_bomber, their_fighter] =
            std::array::from_fn(|i| s.aircraft[i].id);
        let mut raids = strike(our_bomber, hex(7, 4));
        raids.insert(
            P1,
            vec![Order::AirStrike {
                plane: their_bomber,
                target: hex(3, 4),
            }],
        );
        let (quiet, _) = resolve_tactical_turn(&s, &BTreeMap::new());
        assert_eq!(plane_hp(&quiet, our_fighter), Some(100));
        assert_eq!(plane_hp(&quiet, their_fighter), Some(100));
        let (next, events) = resolve_tactical_turn(&s, &raids);
        for id in [our_fighter, their_fighter] {
            assert_eq!(plane_hp(&next, id), Some(50));
        }
        for city in [a, b] {
            assert!(next.cities[&city].hp < s.cities[&city].hp, "{events:?}");
        }
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(
                    e,
                    Event::Battle {
                        air_strike: true,
                        ranged: false,
                        ..
                    }
                ))
                .count(),
            1
        );
        // Neither the order of the hangar list nor the order of the players can buy a second fight.
        s.aircraft.reverse();
        assert_eq!(resolve_tactical_turn(&s, &raids).1, events);
    }

    #[test]
    fn one_duel_per_pair_and_only_spare_guards_intercept() {
        for (escorts, guards) in [(1usize, 5usize), (5, 1), (2, 2), (2, 3)] {
            let (mut s, a, b) = arena();
            unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
            base_new(&mut s, a, UnitKind::Bomber);
            let bomber = s.aircraft[0].id;
            let west = [
                a,
                city(&mut s, 0, hex(5, 1), 2),
                city(&mut s, 0, hex(5, 7), 2),
            ];
            let east = [
                b,
                city(&mut s, 1, hex(9, 1), 2),
                city(&mut s, 1, hex(9, 7), 2),
            ];
            for i in 0..escorts {
                base_new(&mut s, west[i.div_ceil(2)], UnitKind::Fighter);
            }
            for i in 0..guards {
                base_new(&mut s, east[i / 2], UnitKind::Fighter);
            }
            let (next, _) = resolve_tactical_turn(&s, &strike(bomber, hex(7, 4)));
            let lands = escorts >= guards;
            assert_eq!(next.cities[&b].hp < 200, lands);
            assert_eq!(plane_hp(&next, bomber) == Some(100), lands);
            let fighters: Vec<_> = next
                .aircraft
                .iter()
                .filter(|f| f.kind == UnitKind::Fighter)
                .collect();
            assert_eq!(fighters.len(), escorts + guards);
            assert_eq!(
                fighters.iter().filter(|f| f.hp == 50).count(),
                2 * escorts.min(guards)
            );
            assert!(fighters.iter().all(|f| f.hp == 50 || f.hp == 100));
        }
    }

    #[test]
    fn air_heal_stands_down_even_under_attack_and_respects_ownership() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let (bomber, guard) = (s.aircraft[0].id, s.aircraft[1].id);
        s.aircraft[1].hp = 50;
        let heal = Order::AirHeal { plane: guard };
        assert!(validate_orders(&s, P1, std::slice::from_ref(&heal)).is_empty());
        assert_eq!(
            validate_orders(&s, P0, std::slice::from_ref(&heal)).len(),
            1
        );
        assert_eq!(
            validate_orders(&s, P1, &[heal.clone(), heal.clone()]).len(),
            1
        );
        for owner in [P0, P1] {
            let mut os = strike(bomber, hex(7, 4));
            os.entry(owner).or_default().push(heal.clone());
            let (next, _) = resolve_tactical_turn(&s, &os);
            assert_eq!(
                plane_hp(&next, guard),
                Some(if owner == P1 { 70 } else { 50 })
            );
            assert_eq!(next.cities[&b].hp < 200, owner == P1);
        }
    }

    #[test]
    fn aircraft_disband_checks_ownership_and_conflicts_in_order() {
        let (mut s, home, enemy) = arena();
        let destination = city(&mut s, 0, hex(6, 2), 2);
        base_new(&mut s, home, UnitKind::Fighter);
        base_new(&mut s, enemy, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let rival = s.aircraft[1].id;
        let disband = Order::DisbandUnit { unit: plane };
        let validate = |os: &[Order]| crate::rules::validate_orders(&s, P0, os);
        assert!(validate(std::slice::from_ref(&disband)).is_empty());
        let foreign = Order::DisbandUnit { unit: rival };
        assert_eq!(
            validate(std::slice::from_ref(&foreign)),
            validate(&[Order::DisbandUnit {
                unit: UnitId(u32::MAX)
            }])
        );
        let (next, events) =
            crate::rules::resolve_turn(&s, &orders(0, vec![disband.clone(), foreign]));
        assert!(find(&next, plane).is_none());
        assert!(find(&next, rival).is_some());
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::UnitDisbanded { unit, owner, reason }
            if *unit == plane && *owner == P0 && reason == "Disbanded by order"))
                .count(),
            1
        );
        let rebase = Order::Rebase {
            plane,
            to: destination,
        };
        for other in [
            rebase.clone(),
            Order::AirRecon {
                plane,
                target: hex(4, 4),
            },
            Order::AirStrike {
                plane,
                target: hex(7, 4),
            },
            Order::UpgradeAircraft { plane, to: None },
            disband.clone(),
        ] {
            let errors = validate(&[disband.clone(), other.clone()]);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].index, 1);
            assert!(
                validate(&[other, disband.clone()])
                    .iter()
                    .any(|e| e.index == 1)
            );
        }
        let (kept, _) = crate::rules::resolve_turn(&s, &orders(0, vec![rebase, disband]));
        assert_eq!(find(&kept, plane).unwrap().city, destination);
    }

    #[test]
    fn aircraft_disband_frees_capacity_and_supply_before_purchases_and_raze() {
        let (mut s, home, _) = arena();
        let source = city(&mut s, 0, hex(6, 2), 1);
        s.cities.get_mut(&source).unwrap().founder = P1;
        s.cities.get_mut(&source).unwrap().original_capital = false;
        s.player_mut(P0)
            .techs
            .extend([TechId::AirPower, TechId::Combustion]);
        s.player_mut(P0).gold = 5000;
        let tile = s.map.get_mut(hex(3, 5)).unwrap();
        tile.owner = Some(P0);
        tile.city = Some(home);
        tile.resource = Some(crate::resources::Resource::Oil);
        tile.improved = true;
        base_new(&mut s, home, UnitKind::Fighter);
        base_new(&mut s, home, UnitKind::Fighter);
        base_new(&mut s, source, UnitKind::Bomber);
        let scrapped = s.aircraft[0].id;
        let bomber = s.aircraft[2].id;
        let disband = Order::DisbandUnit { unit: scrapped };
        let buy = Order::BuyItem {
            city: home,
            item: crate::ProductionItem::Unit {
                unit: UnitKind::Fighter,
            },
        };
        let view = crate::view::player_view(&s, P0);
        let oil = view
            .supply
            .iter()
            .find(|r| r.resource == crate::resources::Resource::Oil)
            .unwrap();
        assert_eq!(oil.supplied.total, oil.used.total);
        assert!(hangar_blocker(&s, home).is_some());
        assert!(!crate::rules::validate_orders(&s, P0, std::slice::from_ref(&buy)).is_empty());
        assert!(crate::rules::validate_orders(&s, P0, &[buy.clone(), disband.clone()]).is_empty());
        let rebase = Order::Rebase {
            plane: bomber,
            to: home,
        };
        let raze = Order::Raze {
            city: source,
            razing: true,
        };
        for (os, expected) in [
            (vec![rebase.clone(), disband.clone(), raze.clone()], vec![]),
            (vec![buy, disband, rebase, raze.clone()], vec![bomber]),
            (vec![Order::DisbandUnit { unit: bomber }, raze], vec![]),
        ] {
            assert_eq!(
                super::super::cities::projected_raze_lost_aircraft(&s, P0, source, &os),
                expected
            );
            let (next, events) = crate::rules::resolve_turn(&s, &orders(0, os));
            let losses: Vec<_> = events
                .iter()
                .filter_map(|e| match e {
                    Event::UnitDestroyed { unit, at, .. } if *at == s.cities[&source].pos => {
                        Some(*unit)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(losses, expected);
            assert_eq!(hangar(&next, home).count(), 2);
        }
    }

    #[test]
    fn rejected_air_orders_on_rival_or_missing_ids_say_the_same_thing() {
        let (mut s, own_city, rival_city) = arena();
        let rival_land = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        base_new(&mut s, rival_city, UnitKind::Bomber);
        let rival_plane = s.aircraft[0].id;
        let missing = UnitId(u32::MAX);

        for plane in [rival_land, rival_plane, missing] {
            let air_orders = [
                Order::AirRecon {
                    plane,
                    target: hex(4, 4),
                },
                Order::AirStrike {
                    plane,
                    target: hex(6, 4),
                },
                Order::Rebase {
                    plane,
                    to: own_city,
                },
                Order::UpgradeAircraft { plane, to: None },
            ];
            for order in air_orders {
                let errors = validate_orders(&s, P0, std::slice::from_ref(&order));
                assert_eq!(errors.len(), 1, "{order:?}: {errors:?}");
                assert_eq!(errors[0].message, NO_SUCH_AIRCRAFT, "{order:?}");
            }

            let duplicate_orders = [
                Order::UpgradeAircraft { plane, to: None },
                Order::AirStrike {
                    plane,
                    target: hex(6, 4),
                },
            ];
            let errors = validate_orders(&s, P0, &duplicate_orders);
            assert_eq!(errors.len(), 2, "{plane:?}: {errors:?}");
            assert!(
                errors.iter().all(|e| e.message == NO_SUCH_AIRCRAFT),
                "{plane:?}: {errors:?}"
            );
            assert!(
                errors.iter().all(|e| {
                    !e.message.contains("already has an order")
                        && !e.message.contains("Bomber")
                        && !e.message.contains("Spearman")
                }),
                "{plane:?}: {errors:?}"
            );
        }

        let scout = unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        let errors = validate_orders(
            &s,
            P0,
            &[Order::AirRecon {
                plane: scout,
                target: hex(6, 4),
            }],
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("is not an aircraft"),
            "{errors:?}"
        );
    }

    #[test]
    fn a_rivals_air_order_cannot_take_the_owners_aircraft() {
        let (mut s, rival_city, owner_city) = arena();
        let owner_destination = city(&mut s, 1, hex(10, 4), 3);
        base_new(&mut s, owner_city, UnitKind::Bomber);
        let plane = s.aircraft[0].id;

        for rival_order in [
            Order::AirRecon {
                plane,
                target: hex(4, 4),
            },
            Order::AirStrike {
                plane,
                target: hex(4, 4),
            },
            Order::Rebase {
                plane,
                to: rival_city,
            },
            Order::UpgradeAircraft { plane, to: None },
            Order::AirHeal { plane },
        ] {
            let mut os = orders(0, vec![rival_order]);
            os.insert(
                P1,
                vec![Order::Rebase {
                    plane,
                    to: owner_destination,
                }],
            );
            let (next, events) = resolve_tactical_turn(&s, &os);
            assert_eq!(find(&next, plane).map(|a| a.city), Some(owner_destination));
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        Event::AircraftRebased { plane: p, owner, from, to, .. }
                            if *p == plane && *owner == P1 && *from == owner_city && *to == owner_destination
                    ))
                    .count(),
                1,
                "{events:?}"
            );
            let failed: Vec<_> = events
                .iter()
                .filter_map(|e| match e {
                    Event::OrderFailed { player, .. } => Some(*player),
                    _ => None,
                })
                .collect();
            assert_eq!(failed, vec![P0], "{events:?}");
        }

        let (mut s, _, owner_city) = arena();
        let victim = unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 1, UnitKind::Scout, hex(7, 5));
        base_new(&mut s, owner_city, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let mut os = orders(
            0,
            vec![Order::AirRecon {
                plane,
                target: hex(3, 4),
            }],
        );
        os.insert(
            P1,
            vec![Order::AirStrike {
                plane,
                target: hex(6, 4),
            }],
        );
        let (next, events) = resolve_tactical_turn(&s, &os);
        assert!(next.units.get(&victim).is_none_or(|u| u.hp < 100));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Battle { ranged: true, attacker, .. }
                if attacker.unit() == Some(plane)
        )));
        let failed: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::OrderFailed { player, reason } => Some((*player, reason)),
                _ => None,
            })
            .collect();
        assert_eq!(failed.len(), 1, "{events:?}");
        assert_eq!(failed[0].0, P0, "{events:?}");
        assert!(failed[0].1.contains(NO_SUCH_AIRCRAFT), "{events:?}");
    }

    #[test]
    fn a_rivals_air_order_cannot_take_an_evacuated_aircraft() {
        let (mut s, _, home) = arena();
        let source = city(&mut s, 1, hex(10, 4), 1);
        {
            let c = s.cities.get_mut(&source).unwrap();
            c.founder = P0;
            c.original_capital = false;
            c.is_capital = false;
        }
        base_new(&mut s, source, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let owner_orders = vec![
            Order::Rebase { plane, to: home },
            Order::Raze {
                city: source,
                razing: true,
            },
        ];
        let rival_orders = vec![Order::AirRecon {
            plane,
            target: hex(3, 5),
        }];

        let owner_errors = crate::validate_orders(&s, P1, &owner_orders);
        assert!(owner_errors.is_empty(), "{owner_errors:?}");
        let rival_errors = crate::validate_orders(&s, P0, &rival_orders);
        assert_eq!(rival_errors.len(), 1, "{rival_errors:?}");
        assert_eq!(rival_errors[0].message, NO_SUCH_AIRCRAFT);

        let mut os = orders(0, rival_orders);
        os.insert(P1, owner_orders);
        let (next, events) = crate::resolve_turn(&s, &os);
        assert!(!next.cities.contains_key(&source));
        assert_eq!(find(&next, plane).map(|a| a.city), Some(home));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(
                    e,
                    Event::AircraftRebased { plane: p, owner, from, to, .. }
                        if *p == plane && *owner == P1 && *from == source && *to == home
                ))
                .count(),
            1,
            "{events:?}"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::CityRazed { city, ordered: true, .. } if *city == source
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == plane)),
            "{events:?}"
        );
        let failed: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::OrderFailed { player, reason } => Some((*player, reason)),
                _ => None,
            })
            .collect();
        assert_eq!(failed.len(), 1, "{events:?}");
        assert_eq!(failed[0].0, P0, "{events:?}");
        assert!(failed[0].1.contains(NO_SUCH_AIRCRAFT), "{events:?}");
    }

    #[test]
    fn hangar_aircraft_count_toward_army_strength_with_the_same_formula() {
        let (mut s, city, _) = arena();
        let before = crate::scoring::army_strength(&s, P0);
        base_new(&mut s, city, UnitKind::Bomber);
        let plane = &s.aircraft[0];
        let stats = data::unit_stats(plane.kind);
        let expected =
            crate::army::combat_value(stats.strength, stats.ranged, plane.hp, 0, false, 0);
        assert_eq!(crate::army::aircraft_value(&s, plane), expected);
        assert_eq!(crate::scoring::army_strength(&s, P0), before + expected);
        assert_eq!(
            crate::army::breakdown(&s, P0).last().unwrap().value,
            expected
        );
        // A veteran's parts add up to its value too.
        s.aircraft[0].xp = 500;
        let line = crate::army::breakdown(&s, P0).pop().unwrap();
        assert!(line.level > 0 && line.promotion_bonus > 0);
        assert_eq!(line.full_health, line.value);
        assert_eq!(
            line.combat_strength,
            stats.strength.max(stats.ranged) + line.promotion_bonus
        );
    }

    #[test]
    fn a_bomber_strikes_an_enemy_unit_in_range_with_no_retaliation() {
        let (mut s, a, _b) = arena();
        let victim = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        assert!(validate_orders(&s, P0, &strike(plane, hex(6, 4))[&P0]).is_empty());
        let (next, events) = resolve_tactical_turn(&s, &strike(plane, hex(6, 4)));
        assert!(
            next.units.get(&victim).is_none_or(|u| u.hp < 100),
            "the strike landed"
        );
        assert_eq!(
            plane_hp(&next, plane),
            Some(100),
            "the attacker took no damage"
        );
        assert!(
            next.units
                .values()
                .all(|u| !crate::data::is_aircraft(u.kind)),
            "aircraft never stay on the map"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: true, .. }))
        );
    }

    #[test]
    fn industry_bomber_missing_both_materials_loses_one_quarter_once() {
        let (mut s, a, _) = arena();
        s.setup.rule_experiments.industry = true;
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        crate::resources::update_supply(&mut s, &mut Vec::new());
        let lost = crate::resources::unsupplied_penalty(data::unit_stats(UnitKind::Bomber).ranged);
        for both in [true, false] {
            if !both {
                s.player_mut(P0)
                    .industry_supply
                    .retain(|r| r.material == crate::ManufacturedGood::Munitions);
            }
            let view = crate::view::player_view(&s, P0);
            let aircraft = &view.aircraft[0];
            assert_eq!(aircraft.also_unsupplied.is_some(), both);
            assert_eq!(
                aircraft
                    .also_unsupplied
                    .or(aircraft.unsupplied_manufactured),
                Some(crate::ManufacturedGood::Munitions)
            );
            let penalty = |b: &crate::Breakdown| {
                b.parts
                    .iter()
                    .filter(|(label, _)| label.contains("supply"))
                    .map(|(_, v)| *v)
                    .collect::<Vec<_>>()
            };
            let forecast =
                crate::forecast::forecast_air_strike(&view, aircraft.id, hex(6, 4)).unwrap();
            assert_eq!(penalty(&forecast.attacker_strength), [-lost]);
            let (_, events) = resolve_tactical_turn(&s, &strike(aircraft.id, hex(6, 4)));
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::Battle { attacker_strength, .. }
                if penalty(attacker_strength) == [-lost]))
            );
        }
    }

    #[test]
    fn an_oil_short_bomber_has_the_same_visible_strength_penalty_in_forecast_and_combat() {
        let (mut s, a, _) = arena();
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        crate::resources::update_supply(&mut s, &mut Vec::new());
        let view = crate::view::player_view(&s, P0);
        for aircraft in &view.aircraft {
            assert_eq!(aircraft.unsupplied, Some(crate::resources::Resource::Oil));
            let forecast =
                crate::forecast::forecast_air_strike(&view, aircraft.id, hex(6, 4)).unwrap();
            assert!(
                forecast
                    .attacker_strength
                    .parts
                    .iter()
                    .any(|(label, loss)| label == "No Oil supply" && *loss < 0)
            );
        }
        let (_, events) = resolve_tactical_turn(&s, &strike(plane, hex(6, 4)));
        assert!(events.iter().any(|e| matches!(e, Event::Battle { attacker_strength, .. }
            if attacker_strength.parts.iter().any(|(label, loss)| label == "No Oil supply" && *loss < 0))));
    }

    #[test]
    fn a_strike_needs_range_sight_war_and_a_bomber_and_each_plane_acts_once() {
        let (mut s, a, _b) = arena();
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 1, UnitKind::Spearman, hex(13, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Fighter);
        let (bomber, fighter) = (s.aircraft[0].id, s.aircraft[1].id);
        let errs = |os: Vec<Order>| validate_orders(&s, P0, &os);
        // Out of range (the Bomber reaches 8 hexes from its city).
        assert!(
            !errs(vec![Order::AirStrike {
                plane: bomber,
                target: hex(13, 4)
            }])
            .is_empty()
        );
        // Nothing there.
        assert!(
            !errs(vec![Order::AirStrike {
                plane: bomber,
                target: hex(5, 5)
            }])
            .is_empty()
        );
        // A Fighter strikes, but only 5 hexes from its city.
        assert!(
            errs(vec![Order::AirStrike {
                plane: fighter,
                target: hex(6, 4)
            }])
            .is_empty()
        );
        assert!(
            !errs(vec![Order::AirStrike {
                plane: fighter,
                target: hex(9, 4)
            }])
            .is_empty(),
            "a Fighter reaches {} hexes, this target is 6 away",
            crate::data::FIGHTER_STRIKE_RANGE
        );
        // An order for a rival's aircraft is rejected.
        assert!(
            !validate_orders(
                &s,
                P1,
                &[Order::AirStrike {
                    plane: bomber,
                    target: hex(3, 5)
                }]
            )
            .is_empty()
        );
        // One order per aircraft.
        assert_eq!(
            errs(vec![
                Order::AirStrike {
                    plane: bomber,
                    target: hex(6, 4)
                },
                Order::AirStrike {
                    plane: bomber,
                    target: hex(6, 4)
                },
            ])
            .len(),
            1
        );
    }

    #[test]
    fn a_resting_aircraft_heals_in_its_hangar_and_a_busy_one_does_not() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let (rest, striker, fighter) = (s.aircraft[0].id, s.aircraft[1].id, s.aircraft[2].id);
        for a in s.aircraft.iter_mut() {
            a.hp = 25;
        }
        // No order: +20, as a ground unit resting at home.
        let (next, _) = resolve_tactical_turn(&s, &BTreeMap::new());
        for id in [rest, striker, fighter] {
            assert_eq!(plane_hp(&next, id), Some(25 + data::HEAL_TERRITORY));
        }
        assert_eq!(
            resting_heal(&s, find(&s, rest).unwrap()).total,
            data::HEAL_TERRITORY
        );
        // A strike uses the turn, and so does the interception it meets.
        let (next, _) = resolve_tactical_turn(&s, &strike(striker, hex(7, 4)));
        assert_eq!(plane_hp(&next, rest), Some(25 + data::HEAL_TERRITORY));
        assert!(plane_hp(&next, striker).is_none_or(|hp| hp <= 25));
        assert!(plane_hp(&next, fighter).is_none_or(|hp| hp <= 25));
        // A rebase or a recon uses the turn too.
        let other = city(&mut s, 0, hex(3, 1), 2);
        let (next, _) = resolve_tactical_turn(
            &s,
            &orders(
                0,
                vec![
                    Order::Rebase {
                        plane: rest,
                        to: other,
                    },
                    Order::AirRecon {
                        plane: striker,
                        target: hex(6, 4),
                    },
                ],
            ),
        );
        assert_eq!(plane_hp(&next, rest), Some(25));
        assert_eq!(plane_hp(&next, striker), Some(25));
        // Mass Mobilisation adds its home bonus, and health stops at full.
        s.player_mut(P0).techs.insert(TechId::MassMobilisation);
        s.aircraft[0].hp = 95;
        assert_eq!(
            resting_heal(&s, find(&s, rest).unwrap()).total,
            data::HEAL_TERRITORY + data::MASS_MOBILISATION_HOME_HEAL
        );
        let (next, _) = resolve_tactical_turn(&s, &BTreeMap::new());
        assert_eq!(plane_hp(&next, rest), Some(data::UNIT_HP));
        assert_eq!(
            plane_hp(&next, striker),
            Some(25 + data::HEAL_TERRITORY + data::MASS_MOBILISATION_HOME_HEAL)
        );
    }

    #[test]
    fn a_bomber_hits_a_city_and_an_enemy_fighter_intercepts_the_first_strike_only() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let (first, second) = (s.aircraft[0].id, s.aircraft[1].id);
        let fighter = s.aircraft[2].id;
        let os = orders(
            0,
            vec![
                Order::AirStrike {
                    plane: second,
                    target: hex(7, 4),
                },
                Order::AirStrike {
                    plane: first,
                    target: hex(7, 4),
                },
            ],
        );
        let (next, events) = resolve_tactical_turn(&s, &os);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Battle {
                air_strike: true,
                ..
            }
        )));
        // The lowest-id Bomber was intercepted. It cannot shoot back.
        let duel = events.iter().find_map(|e| match e {
            Event::Battle {
                attacker,
                defender: crate::events::Defender::Unit { unit, .. },
                ranged: false,
                damage_to_attacker,
                damage_to_defender,
                ..
            } if attacker.unit() == Some(first) && *unit == fighter => {
                Some((*damage_to_attacker, *damage_to_defender))
            }
            _ => None,
        });
        let (taken, dealt) = duel.expect("the Fighter met the first Bomber");
        assert!(taken > 0);
        assert_eq!(dealt, 0);
        assert!(plane_hp(&next, first).is_none_or(|hp| hp < 100));
        assert_eq!(plane_hp(&next, fighter), Some(100));
        assert!(
            next.air_contacts[&crate::PlayerId(0)]
                .iter()
                .any(|c| c.owner == crate::PlayerId(1)
                    && c.kind == Some(UnitKind::Fighter)
                    && c.turn == s.turn)
        );
        assert!(
            next.air_contacts[&crate::PlayerId(1)]
                .iter()
                .any(|c| c.owner == crate::PlayerId(0) && c.kind.is_none() && c.turn == s.turn)
        );
        // The second Bomber's strike landed on the city: one interception per Fighter per turn.
        assert!(next.cities[&b].hp < 200);
        assert_eq!(plane_hp(&next, second), Some(100));
        // A Fighter within its guard radius of the target protects it; one farther away does not.
        let mut far = s.clone();
        far.aircraft.retain(|p| p.kind != UnitKind::Fighter);
        let c = city(&mut far, 1, hex(11, 9), 2);
        assert!(
            hex(11, 9).distance(hex(7, 4)) > crate::data::fighter_guard_radius(UnitKind::Fighter)
        );
        base_new(&mut far, c, UnitKind::Fighter);
        let (hit, _) = resolve_tactical_turn(&far, &strike(first, hex(7, 4)));
        assert!(
            hit.cities[&b].hp < 200,
            "a Fighter too far from the target cannot intercept"
        );
    }

    #[test]
    fn only_stealth_fighters_intercept_stealth_bombers() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::StealthBomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let bomber = s.aircraft[0].id;
        let (ordinary, events) = resolve_tactical_turn(&s, &strike(bomber, hex(7, 4)));
        assert!(ordinary.cities[&b].hp < s.cities[&b].hp);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: false, .. }))
        );
        s.aircraft[1].kind = UnitKind::StealthFighter;
        let (guarded, events) = resolve_tactical_turn(&s, &strike(bomber, hex(7, 4)));
        assert_eq!(guarded.cities[&b].hp, s.cities[&b].hp);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: false, .. }))
        );
    }

    #[test]
    fn an_air_defence_meets_one_strike_a_turn_on_its_city_and_a_stealth_bomber_passes_it() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::StealthBomber);
        let (first, second, stealth) = (s.aircraft[0].id, s.aircraft[1].id, s.aircraft[2].id);
        s.cities
            .get_mut(&b)
            .unwrap()
            .buildings
            .insert(BuildingKind::AirDefence);
        let hangar_before = s.aircraft.len();
        let city_hp = s.cities[&b].hp;
        // The battery stops one Bomber. Neither the building nor hangar aircraft take damage.
        let (met, events) = resolve_tactical_turn(&s, &strike(first, hex(7, 4)));
        assert_eq!(met.cities[&b].hp, city_hp, "the strike did not land");
        let duel = events.iter().find_map(|e| match e {
            Event::Battle {
                attacker,
                defender: crate::events::Defender::Unit { unit_kind, .. },
                ranged: false,
                damage_to_attacker,
                damage_to_defender,
                ..
            } if attacker.unit() == Some(first) => {
                Some((*unit_kind, *damage_to_attacker, *damage_to_defender))
            }
            _ => None,
        });
        let (kind, taken, dealt) = duel.expect("the Air Defence met the strike");
        assert_eq!(kind, super::AIR_DEFENCE_INTERCEPTOR);
        assert!(taken > 0, "the Bomber takes damage");
        assert_eq!(dealt, 0, "the Air Defence takes none");
        assert!(plane_hp(&met, first).is_none_or(|hp| hp < 100));
        assert_eq!(
            met.aircraft.len(),
            hangar_before - usize::from(plane_hp(&met, first).is_none())
        );
        assert!(
            met.units
                .values()
                .all(|u| u.kind != super::AIR_DEFENCE_INTERCEPTOR),
            "the interceptor leaves no unit on the map"
        );
        // Two Bombers: one interception a turn, the second strike lands.
        let both = orders(
            0,
            vec![
                Order::AirStrike {
                    plane: first,
                    target: hex(7, 4),
                },
                Order::AirStrike {
                    plane: second,
                    target: hex(7, 4),
                },
            ],
        );
        let (two, _) = resolve_tactical_turn(&s, &both);
        assert!(two.cities[&b].hp < city_hp, "the second strike landed");
        // A Stealth Bomber passes the Air Defence exactly as it passes an ordinary Fighter.
        let (passed, events) = resolve_tactical_turn(&s, &strike(stealth, hex(7, 4)));
        assert!(passed.cities[&b].hp < city_hp);
        assert_eq!(plane_hp(&passed, stealth), Some(100));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: false, .. }))
        );
        // A strike on a tile beside the city is not met: the Air Defence guards its own city only.
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        let (beside, _) = resolve_tactical_turn(&s, &strike(first, hex(6, 4)));
        assert!(
            !beside
                .units
                .values()
                .any(|u| u.kind == UnitKind::Spearman && u.hp == 100),
            "the strike on the tile beside the city landed"
        );
        assert_eq!(plane_hp(&beside, first), Some(100));
    }

    #[test]
    fn the_forecast_of_a_strike_on_a_city_with_an_air_defence_shows_the_duel_but_not_for_stealth() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::StealthBomber);
        let (bomber, stealth) = (s.aircraft[0].id, s.aircraft[1].id);
        let forecast = |s: &GameState, plane: UnitId| {
            let view = crate::player_view(s, P0);
            crate::forecast_attack_mode(&view, plane, hex(7, 4), crate::AttackMode::Ranged)
                .expect("a forecast")
        };
        assert!(
            forecast(&s, bomber).air_defence.is_none(),
            "no Air Defence yet"
        );
        s.cities
            .get_mut(&b)
            .unwrap()
            .buildings
            .insert(BuildingKind::AirDefence);
        let f = forecast(&s, bomber);
        let duel = f.air_defence.expect("the forecast shows the Air Defence");
        assert!(duel.expected_damage_to_attacker > 0);
        assert!(duel.interceptor_strength > 0 && duel.striker_strength > 0);
        // Each strength comes with the parts it is made of.
        let sum = |parts: &[(String, i32)]| parts.iter().map(|p| p.1).sum::<i32>();
        assert_eq!(sum(&duel.interceptor_parts), duel.interceptor_strength);
        assert_eq!(sum(&duel.striker_parts), duel.striker_strength);
        assert!(forecast(&s, stealth).air_defence.is_none());
    }

    #[test]
    fn the_forecast_of_a_strike_is_the_ranged_math_from_the_hangar() {
        let (mut s, a, b) = arena();
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let view = crate::player_view(&s, P0);
        let f = crate::forecast_attack_mode(&view, plane, hex(6, 4), crate::AttackMode::Ranged)
            .expect("a forecast");
        assert_eq!(
            f.attacker_strength.total,
            crate::data::unit_stats(UnitKind::Bomber).ranged
        );
        assert!(
            f.ranged && f.expected_damage_to_attacker == 0 && f.expected_damage_to_defender > 0
        );
        // Out of range and a rival's plane have none.
        assert!(
            crate::forecast_attack_mode(&view, plane, hex(11, 4), crate::AttackMode::Ranged)
                .is_none()
        );
        base_new(&mut s, b, UnitKind::Fighter);
        let view = crate::player_view(&s, P0);
        let rival = s.aircraft[1].id;
        assert!(
            crate::forecast_attack_mode(&view, rival, hex(6, 4), crate::AttackMode::Ranged)
                .is_none()
        );
        // Your own Fighter: its own strength, only within its short strike range.
        base_new(&mut s, a, UnitKind::Fighter);
        let view = crate::player_view(&s, P0);
        let mine = s.aircraft[2].id;
        let f = crate::forecast_attack_mode(&view, mine, hex(6, 4), crate::AttackMode::Ranged)
            .expect("a Fighter forecast");
        assert_eq!(f.attacker_strength.total, crate::data::era_scaled(58, 6));
        assert!(f.ranged && f.expected_damage_to_defender > 0);
        assert!(
            crate::forecast_attack_mode(&view, mine, hex(8, 4), crate::AttackMode::Ranged)
                .is_none(),
            "5 hexes is a Bomber's reach, not a Fighter's"
        );
    }

    #[test]
    fn a_fighter_hits_units_without_a_city_bonus_and_a_striking_fighter_does_not_intercept() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        let victim = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
        unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
        base_new(&mut s, a, UnitKind::Fighter);
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let (mine, bomber, guard) = (s.aircraft[0].id, s.aircraft[1].id, s.aircraft[2].id);
        // The Fighter strikes a unit in its short range with no retaliation (no enemy Fighter on guard).
        let mut calm = s.clone();
        calm.aircraft.retain(|p| p.id != guard);
        let (next, events) = resolve_tactical_turn(&calm, &strike(mine, hex(5, 5)));
        assert!(next.units.get(&victim).is_none_or(|u| u.hp < 100));
        assert_eq!(
            plane_hp(&next, mine),
            Some(100),
            "the attacker took no damage"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: true, .. }))
        );
        // An enemy Fighter on guard meets a Fighter's strike too, within its 4 hexes: it is an air strike.
        let (met_f, _) = resolve_tactical_turn(&s, &strike(mine, hex(5, 5)));
        assert!(
            met_f.units.get(&victim).is_none_or(|u| u.hp == 100),
            "intercepted: the strike did not land"
        );
        // The idle friendly Fighter now engages the guard, opening a way for the Bomber.
        let (met, _) = resolve_tactical_turn(&s, &strike(bomber, hex(7, 4)));
        assert!(plane_hp(&met, guard).is_none_or(|hp| hp < 100));
        assert_eq!(
            plane_hp(&met, mine),
            Some(50),
            "the escort traded damage with the guard"
        );
        assert!(met.cities[&b].hp < 200);
        // A striking Fighter cannot also intercept that turn.
        let mut both = strike(bomber, hex(7, 4));
        both.insert(
            P1,
            vec![Order::AirStrike {
                plane: guard,
                target: hex(6, 4),
            }],
        );
        let (busy, _) = resolve_tactical_turn(&s, &both);
        assert!(
            busy.cities[&b].hp < 200,
            "a striking Fighter is not on guard"
        );
    }

    #[test]
    fn aircraft_ignore_line_of_sight_but_ground_shooters_do_not() {
        let (mut s, a, _b) = arena();
        let victim = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(6, 5));
        for h in [hex(4, 4), hex(5, 4)] {
            set_terrain(&mut s, h, Terrain::Forest);
        }
        set_terrain(&mut s, hex(5, 5), Terrain::Hills);
        let terrain = |h: Hex| s.map.get(h).map(|t| t.terrain);
        assert!(
            !crate::los::ranged_clear(UnitKind::Archer, hex(3, 4), hex(6, 4), terrain),
            "the forest blocks a ground shooter"
        );
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, a, UnitKind::Fighter);
        let (bomber, fighter) = (s.aircraft[0].id, s.aircraft[1].id);
        for plane in [bomber, fighter] {
            let order = Order::AirStrike {
                plane,
                target: hex(6, 4),
            };
            let errors = validate_orders(&s, P0, std::slice::from_ref(&order));
            assert!(
                errors.is_empty(),
                "validation ignores line of sight: {errors:?}"
            );
        }
        let (next, events) = resolve_tactical_turn(&s, &strike(bomber, hex(6, 4)));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. })),
            "{events:?}"
        );
        assert!(
            next.units.get(&victim).is_none_or(|u| u.hp < 100),
            "the strike landed over the forest"
        );
        // The forecast reads the same table.
        let view = crate::view::player_view(&s, P0);
        assert!(crate::forecast::forecast_air_strike(&view, bomber, hex(6, 4)).is_some());
        assert!(crate::forecast::forecast_air_strike(&view, fighter, hex(6, 4)).is_some());
    }

    fn at_peace(s: &mut GameState) {
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = crate::diplomacy::RelationState::Peace;
        }
    }

    #[test]
    fn a_strike_on_the_turn_war_is_declared_resolves_like_a_ground_attack() {
        let (mut s, a, _b) = arena();
        at_peace(&mut s);
        let victim = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let hit = Order::AirStrike {
            plane,
            target: hex(6, 4),
        };
        let war = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        // At Peace with no declaration: both validation and resolution refuse it.
        let plain = orders(0, vec![hit.clone()]);
        assert!(!crate::validate_orders(&s, P0, &plain[&P0]).is_empty());
        let (kept, events) = crate::rules::resolve_turn(&s, &plain);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
        assert_eq!(kept.units[&victim].hp, 100);
        // With the declaration in the same list the strike is valid and lands this turn.
        let surprise = orders(0, vec![war.clone(), hit.clone()]);
        assert!(crate::validate_orders(&s, P0, &surprise[&P0]).is_empty());
        let (next, events) = crate::rules::resolve_turn(&s, &surprise);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. })),
            "{events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: true, attacker, .. } if attacker.unit() == Some(plane)))
        );
        assert!(next.units.get(&victim).is_none_or(|u| u.hp < 100));
        // Fighters use the same order availability as Bombers.
        base_new(&mut s, a, UnitKind::Fighter);
        let fighter_hit = Order::AirStrike {
            plane: s.aircraft[1].id,
            target: hex(6, 4),
        };
        assert!(!crate::validate_orders(&s, P0, std::slice::from_ref(&fighter_hit)).is_empty());
        assert!(crate::validate_orders(&s, P0, &[war.clone(), fighter_hit]).is_empty());
        // The declaration comes first or last in the list: the same war opens before the ranged phase.
        let reversed = orders(0, vec![hit, war]);
        assert!(crate::validate_orders(&s, P0, &reversed[&P0]).is_empty());
    }

    #[test]
    fn a_fighter_with_an_invalid_strike_still_intercepts() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        base_new(&mut s, b, UnitKind::Fighter);
        let (bomber, fighter) = (s.aircraft[0].id, s.aircraft[1].id);
        let mut os = strike(bomber, hex(7, 4));
        os.insert(
            P1,
            vec![Order::AirStrike {
                plane: fighter,
                target: hex(1, 4), // Six tiles away; a Fighter can strike only five.
            }],
        );
        let (next, events) = resolve_tactical_turn(&s, &os);
        assert_eq!(next.cities[&b].hp, 200, "the Bomber strike was intercepted");
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrderFailed { player, reason }
                if *player == P1 && reason.contains("out of range")
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Battle {
                attacker,
                defender: crate::events::Defender::Unit { unit, .. },
                ranged: false,
                ..
            } if attacker.unit() == Some(bomber) && *unit == fighter
        )));
    }

    #[test]
    fn rebasing_moves_a_plane_to_a_city_with_room_within_range() {
        let (mut s, a, _b) = arena();
        let c = city(&mut s, 0, hex(8, 8), 2);
        base_new(&mut s, a, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        let os = orders(0, vec![Order::Rebase { plane, to: c }]);
        assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
        let (next, events) = resolve_tactical_turn(&s, &os);
        assert_eq!(find(&next, plane).map(|p| p.city), Some(c));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::AircraftRebased { to, .. } if *to == c))
        );
        // Not to a rival's city, and not into a full hangar.
        let rival = Order::Rebase { plane, to: _b };
        assert!(!validate_orders(&s, P0, &[rival]).is_empty());
        base_new(&mut s, c, UnitKind::Bomber);
        base_new(&mut s, c, UnitKind::Bomber);
        assert!(!validate_orders(&s, P0, &os[&P0]).is_empty());
    }

    #[test]
    fn rebasing_works_at_any_distance() {
        let (mut s, a, _b) = arena();
        let far = city(&mut s, 0, hex(3, 60), 2);
        assert!(s.cities[&a].pos.distance(s.cities[&far].pos) > 50);
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let os = orders(0, vec![Order::Rebase { plane, to: far }]);
        assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
        let (next, _) = resolve_tactical_turn(&s, &os);
        assert_eq!(find(&next, plane).map(|p| p.city), Some(far));
    }

    #[test]
    fn duplicate_rebase_does_not_reserve_an_extra_hangar_slot() {
        let (mut s, a, _enemy) = arena();
        let other = city(&mut s, 0, hex(4, 5), 2);
        let x = city(&mut s, 0, hex(8, 8), 2);
        base_new(&mut s, a, UnitKind::Fighter);
        base_new(&mut s, other, UnitKind::Bomber);
        let (plane_a, plane_b) = (s.aircraft[0].id, s.aircraft[1].id);
        let orders = vec![
            Order::Rebase {
                plane: plane_a,
                to: x,
            },
            Order::Rebase {
                plane: plane_a,
                to: x,
            },
            Order::Rebase {
                plane: plane_b,
                to: x,
            },
        ];
        let errors = validate_orders(&s, P0, &orders);
        assert_eq!(
            errors.len(),
            1,
            "only the duplicate should fail: {errors:?}"
        );
        assert_eq!(errors[0].index, 1);
        assert!(errors[0].message.contains("already has an order"));

        let (next, events) = crate::rules::resolve_turn(&s, &self::orders(0, orders));
        let in_x: BTreeSet<_> = next
            .aircraft
            .iter()
            .filter(|plane| plane.city == x)
            .map(|plane| plane.id)
            .collect();
        assert_eq!(in_x, BTreeSet::from([plane_a, plane_b]));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::AircraftRebased { to, .. } if *to == x))
                .count(),
            2
        );
    }

    #[test]
    fn a_hangar_holds_two_and_aircraft_are_lost_with_their_city() {
        let (mut s, a, _b) = arena();
        assert!(hangar_blocker(&s, a).is_none());
        base_new(&mut s, a, UnitKind::Fighter);
        base_new(&mut s, a, UnitKind::Bomber);
        assert!(hangar_blocker(&s, a).is_some());
        let item = ProductionItem::Unit {
            unit: UnitKind::Bomber,
        };
        assert!(crate::rules::cities::spawn_tile(&s, P0, hex(3, 4), UnitKind::Bomber).is_none());
        assert!(crate::economy::placement_blocker(&s, &s.cities[&a], item).is_some());
        let mut events = Vec::new();
        lose_city_aircraft(&mut s, a, &mut events);
        assert!(s.aircraft.is_empty());
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn aircraft_are_not_a_garrison_or_upkeep() {
        let (mut s, a, _b) = arena();
        unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
        assert_eq!(crate::economy::upkeep(&s, P0), 0, "two free land units");
        base_new(&mut s, a, UnitKind::Fighter);
        assert!(!crate::rules::is_military(UnitKind::Fighter));
        assert!(!crate::data::pays_upkeep(UnitKind::Bomber));
        assert_eq!(crate::economy::upkeep_unit_count(&s, P0), 2);
        assert_eq!(
            crate::economy::upkeep(&s, P0),
            0,
            "the Fighter has no Gold bill"
        );
        let v = crate::player_view(&s, P0);
        assert_eq!(v.aircraft.len(), 1);
        assert!(
            crate::player_view(&s, P1).aircraft.is_empty(),
            "rivals never see them"
        );
        unit(&mut s, 0, UnitKind::Spearman, hex(5, 4));
        assert_eq!(
            crate::economy::upkeep(&s, P0),
            data::military_upkeep(s.player(P0).faction),
            "the third land unit pays"
        );
    }

    fn xp_of(s: &GameState, id: UnitId) -> u32 {
        find(s, id).expect("the aircraft survived").xp
    }

    fn stats(s: &GameState, kind: UnitKind) -> data::UnitStats {
        data::unit_stats_for(s.player(P0).faction, kind)
    }

    #[test]
    fn a_strike_on_a_unit_or_a_city_earns_the_ground_unit_xp() {
        let (mut s, a, b) = arena();
        let victim = unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let (next, _) = resolve_tactical_turn(&s, &strike(plane, hex(6, 4)));
        let died = !next.units.contains_key(&victim);
        assert_eq!(
            xp_of(&next, plane),
            promotion::unit_fight_xp(
                stats(&s, UnitKind::Bomber).ranged,
                stats(&s, UnitKind::Spearman).strength,
                died,
                true,
                true
            )
        );
        assert!(xp_of(&next, plane) > 0);

        let (next, _) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        assert_eq!(
            xp_of(&next, plane),
            promotion::city_attack_xp(s.cities[&b].hp, next.cities[&b].hp)
        );
    }

    /// Rules 141: a strike on a fallen city with nobody in it kills one population, and earns no
    /// XP; the strike on its last population destroys it.
    #[test]
    fn a_strike_on_an_empty_fallen_city_kills_population_then_destroys_it() {
        let (mut s, a, b) = arena();
        city(&mut s, 1, hex(11, 0), 1);
        unit(&mut s, 0, UnitKind::Scout, hex(6, 4));
        s.cities.get_mut(&b).unwrap().hp = 0;
        s.cities.get_mut(&b).unwrap().population = 2;
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let (next, events) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        assert_eq!(next.cities[&b].population, 1, "{events:#?}");
        assert_eq!(xp_of(&next, plane), xp_of(&s, plane));
        let mut s2 = next.clone();
        s2.turn += 1;
        let (next, events) = resolve_tactical_turn(&s2, &strike(plane, hex(7, 4)));
        assert!(!next.cities.contains_key(&b), "{events:#?}");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityRazed { bombed: true, .. }))
        );
    }

    /// Rules 141: an empty barbarian camp can be blown up from the air, for no Gold.
    #[test]
    fn a_strike_destroys_an_empty_camp_for_no_gold() {
        let (mut s, a, _) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 2));
        s.setup.barbarians = true;
        let mut barb = super::super::barbarians::BarbarianState::default();
        barb.camps.push(super::super::barbarians::Camp {
            id: 7,
            pos: hex(5, 1),
            founded_turn: 0,
            guard: None,
            scout: None,
            raiders: Vec::new(),
            scout_report: None,
            raid: None,
            next_raid_turn: 0,
            next_spawn_turn: 100,
            rite: None,
            plunder: 0,
        });
        s.barbarians = Some(barb);
        crate::visibility::update_explored(&mut s);
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let gold = s.players[0].gold;
        let view = crate::view::player_view(&s, P0);
        let f = crate::forecast::forecast_air_strike(&view, plane, hex(5, 1)).expect("forecast");
        assert!(f.bombard.is_some_and(|b| b.camp && b.destroys));
        let (next, events) = resolve_tactical_turn(&s, &strike(plane, hex(5, 1)));
        assert!(
            next.barbarians.as_ref().unwrap().camps.is_empty(),
            "{events:#?}"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::BarbarianCampCleared {
                camp: 7,
                gold: 0,
                bombed: true,
                ..
            }
        )));
        assert_eq!(next.players[0].gold, gold);
    }

    /// A garrison killed by the strike's overflow (`battle::carried_damage`, rules 27) is no
    /// fight of its own: the plane earns the city-attack XP, as any ground attacker would.
    #[test]
    fn a_garrison_killed_by_a_strikes_overflow_earns_the_city_attack_xp() {
        let (mut s, a, b) = arena();
        s.cities.get_mut(&b).unwrap().hp = 1;
        let garrison = unit(&mut s, 1, UnitKind::Spearman, hex(7, 4));
        s.units.get_mut(&garrison).unwrap().hp = 1;
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let (next, _) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        assert!(
            !next.units.contains_key(&garrison),
            "the overflow killed it"
        );
        assert_eq!(
            xp_of(&next, plane),
            promotion::city_attack_xp(1, next.cities[&b].hp)
        );
        assert!(xp_of(&next, plane) > 0);
    }

    #[test]
    fn an_interception_gives_both_aircraft_xp() {
        let (mut s, a, b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        base_new(&mut s, a, UnitKind::Fighter);
        base_new(&mut s, b, UnitKind::Fighter);
        let (striker, guard) = (s.aircraft[0].id, s.aircraft[1].id);
        let (next, events) = resolve_tactical_turn(&s, &strike(striker, hex(6, 4)));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { ranged: false, .. })),
            "the guard met the striker"
        );
        let strength = stats(&s, UnitKind::Fighter).strength;
        assert_eq!(
            xp_of(&next, striker),
            promotion::unit_fight_xp(strength, strength, false, false, true)
        );
        assert_eq!(
            xp_of(&next, guard),
            promotion::unit_fight_xp(strength, strength, false, false, true)
        );
    }

    #[test]
    fn aircraft_level_up_at_the_ground_thresholds_and_announce_it() {
        let (mut s, a, _b) = arena();
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        let first = promotion::threshold(1).unwrap();
        let (fresh, _) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        let gain = xp_of(&fresh, plane);
        s.aircraft[0].xp = first - gain - 1;
        let (next, events) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::UnitPromoted { .. }))
        );
        assert_eq!(crate::player_view(&next, P0).aircraft[0].level, 0);
        s.aircraft[0].xp = first - gain;
        let (next, events) = resolve_tactical_turn(&s, &strike(plane, hex(7, 4)));
        assert!(events.iter().any(|e| matches!(e, Event::UnitPromoted {
            unit, level: 1, unit_kind: UnitKind::Fighter, ..
        } if *unit == plane)));
        let view = &crate::player_view(&next, P0).aircraft[0];
        assert_eq!((view.level, view.xp), (1, first));
        assert_eq!(view.xp_next, promotion::threshold(2));
    }

    #[test]
    fn the_level_bonus_is_in_the_forecast_and_the_resolved_strike_alike() {
        let (mut s, a, _b) = arena();
        unit(&mut s, 1, UnitKind::Spearman, hex(6, 4));
        unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
        base_new(&mut s, a, UnitKind::Bomber);
        let plane = s.aircraft[0].id;
        let target = hex(6, 4);
        let plain =
            crate::forecast::forecast_air_strike(&crate::player_view(&s, P0), plane, target)
                .unwrap()
                .attacker_strength;
        s.aircraft[0].xp = promotion::threshold(3).unwrap();
        let view = crate::player_view(&s, P0);
        let forecast = crate::forecast::forecast_air_strike(&view, plane, target).unwrap();
        let bonus = forecast.attacker_strength.total - plain.total;
        assert!(bonus > 0);
        assert!(
            forecast
                .attacker_strength
                .parts
                .iter()
                .any(|(label, value)| label == "Level 3: +30%" && *value == bonus)
        );
        let (_, events) = resolve_tactical_turn(&s, &strike(plane, target));
        let resolved = events
            .iter()
            .find_map(|e| match e {
                Event::Battle {
                    air_strike: true,
                    attacker_strength,
                    ..
                } => Some(attacker_strength),
                _ => None,
            })
            .expect("the strike");
        assert_eq!(resolved, &forecast.attacker_strength);
    }

    #[test]
    fn xp_is_kept_through_a_rebase_and_the_stealth_upgrade() {
        let (mut s, a, _b) = arena();
        let c = city(&mut s, 0, hex(8, 8), 2);
        base_new(&mut s, a, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        s.aircraft[0].xp = 50;
        let os = orders(0, vec![Order::Rebase { plane, to: c }]);
        let (next, _) = resolve_tactical_turn(&s, &os);
        assert_eq!(find(&next, plane).map(|p| (p.city, p.xp)), Some((c, 50)));

        s.player_mut(P0).techs.extend([
            TechId::JetEngines,
            TechId::StealthTechnology,
            TechId::AutonomousSystems,
        ]);
        let mine = s.map.get_mut(hex(4, 5)).unwrap();
        mine.resource = Some(crate::resources::Resource::Silicon);
        mine.improved = true;
        mine.owner = Some(P0);
        mine.city = Some(a);
        s.player_mut(P0).gold = 10_000;
        let os = orders(0, vec![Order::UpgradeAircraft { plane, to: None }]);
        let (next, events) = resolve_tactical_turn(&s, &os);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitUpgraded { .. }))
        );
        let upgraded = find(&next, plane).unwrap();
        assert_eq!((upgraded.kind, upgraded.xp), (UnitKind::StealthFighter, 50));
    }

    /// Two Fighters in `a` that can each upgrade to a Stealth Fighter, with Silicon for both.
    fn two_fighters_ready_for_stealth() -> (GameState, CityId, UnitId, UnitId, i32) {
        let (mut s, a, _b) = arena();
        base_new(&mut s, a, UnitKind::Fighter);
        base_new(&mut s, a, UnitKind::Fighter);
        let (p1, p2) = (s.aircraft[0].id, s.aircraft[1].id);
        s.player_mut(P0).techs.extend([
            TechId::JetEngines,
            TechId::StealthTechnology,
            TechId::AutonomousSystems,
        ]);
        let silicon = crate::resources::Resource::Silicon;
        for h in hex(3, 4).neighbors() {
            if crate::resources::spare(&s, P0, silicon, None) >= 2 {
                break;
            }
            let t = s.map.get_mut(h).unwrap();
            t.resource = Some(silicon);
            t.improved = true;
            t.owner = Some(P0);
            t.city = Some(a);
        }
        assert!(crate::resources::spare(&s, P0, silicon, None) >= 2);
        let (to, price) = upgrade_price(&s, P0, p1, None).unwrap();
        assert_eq!(to, UnitKind::StealthFighter);
        assert_eq!(upgrade_price(&s, P0, p2, None).unwrap().1, price);
        (s, a, p1, p2, price)
    }

    #[test]
    fn a_second_aircraft_upgrade_is_checked_against_the_gold_the_first_leaves() {
        let (mut s, _a, p1, p2, price) = two_fighters_ready_for_stealth();
        s.player_mut(P0).gold = 2 * price - 1;
        let up = |plane| Order::UpgradeAircraft { plane, to: None };
        // Resolution pays in aircraft-id order, so the lower id is upgraded whatever the list
        // order, and the other order is the one refused.
        let os = vec![up(p2), up(p1)];
        let errors = crate::validate_orders(&s, P0, &os);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].index, 0);
        assert!(errors[0].message.contains("Not enough Gold"), "{errors:?}");
        let (next, events) = resolve_tactical_turn(&s, &orders(0, os));
        assert_eq!(find(&next, p1).unwrap().kind, UnitKind::StealthFighter);
        assert_eq!(find(&next, p2).unwrap().kind, UnitKind::Fighter);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { .. }))
        );
        // With Gold for both, both pass.
        s.player_mut(P0).gold = 2 * price;
        assert!(crate::validate_orders(&s, P0, &[up(p2), up(p1)]).is_empty());
        // With Silicon for only one, the second is refused for supply.
        let silicon = crate::resources::Resource::Silicon;
        let spare_base = city(&mut s, 0, hex(8, 8), 2);
        while crate::resources::spare(&s, P0, silicon, None) > 1 {
            base_new(&mut s, spare_base, UnitKind::StealthFighter);
        }
        let os = vec![up(p1), up(p2)];
        let errors = crate::validate_orders(&s, P0, &os);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].index, 1);
        let (next, _) = resolve_tactical_turn(&s, &orders(0, os));
        assert_eq!(find(&next, p1).unwrap().kind, UnitKind::StealthFighter);
        assert_eq!(find(&next, p2).unwrap().kind, UnitKind::Fighter);
    }

    #[test]
    fn an_aircraft_upgrade_sees_the_gold_a_city_purchase_spent() {
        let (mut s, a, p1, _p2, price) = two_fighters_ready_for_stealth();
        let buy = Order::BuyItem {
            city: a,
            item: ProductionItem::Unit {
                unit: UnitKind::Scout,
            },
        };
        s.player_mut(P0).gold = 10_000;
        let (buy_errors, after) = super::super::cities::validate_city_orders_projected(
            &s,
            P0,
            std::slice::from_ref(&buy),
        );
        assert!(buy_errors.is_empty(), "{buy_errors:?}");
        let cost = 10_000 - after.player(P0).gold;
        assert!(cost > 0);
        let up = Order::UpgradeAircraft {
            plane: p1,
            to: None,
        };
        s.player_mut(P0).gold = cost + price - 1;
        assert!(crate::validate_orders(&s, P0, std::slice::from_ref(&up)).is_empty());
        let errors = crate::validate_orders(&s, P0, &[buy.clone(), up.clone()]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].index, 1);
        assert!(errors[0].message.contains("Not enough Gold"), "{errors:?}");
        let (next, _) = crate::resolve_turn(&s, &orders(0, vec![buy.clone(), up.clone()]));
        assert_eq!(find(&next, p1).unwrap().kind, UnitKind::Fighter);
        s.player_mut(P0).gold = cost + price;
        assert!(crate::validate_orders(&s, P0, &[buy, up]).is_empty());
    }

    #[test]
    fn spartan_aircraft_start_at_level_one_and_old_aircraft_load_without_xp() {
        let (mut s, a, _b) = arena();
        base_new(&mut s, a, UnitKind::Fighter);
        assert_eq!(s.aircraft[0].xp, 0);
        s.players[0].faction = Faction::Sparta;
        base_new(&mut s, a, UnitKind::Bomber);
        assert_eq!(s.aircraft[1].xp, promotion::threshold(1).unwrap());
        let old: Aircraft =
            serde_json::from_str(r#"{"id":7,"kind":"Bomber","city":1,"hp":60}"#).unwrap();
        assert_eq!((old.xp, old.hp), (0, 60));
        assert!(!serde_json::to_string(&old).unwrap().contains("xp"));
    }

    #[test]
    fn same_turn_rebase_evacuates_aircraft_before_voluntary_city_raze_in_either_order() {
        let (mut s, home, _enemy) = arena();
        let captured = city(&mut s, 0, hex(6, 2), 1);
        {
            let c = s.cities.get_mut(&captured).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        base_new(&mut s, captured, UnitKind::JetBomber);
        let plane = s.aircraft[0].id;

        let rebase = Order::Rebase { plane, to: home };
        let raze = Order::Raze {
            city: captured,
            razing: true,
        };

        for perm in [vec![rebase.clone(), raze.clone()], vec![raze, rebase]] {
            let errors = crate::validate_orders(&s, P0, &perm);
            assert!(errors.is_empty(), "expected valid bundle, got {errors:?}");

            let (next, events) = crate::resolve_turn(&s, &orders(0, perm));
            assert!(!next.cities.contains_key(&captured), "city should be razed");
            assert_eq!(
                next.aircraft.len(),
                1,
                "aircraft must not be lost or duplicated"
            );
            assert_eq!(find(&next, plane).unwrap().city, home);
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        Event::AircraftRebased { plane: p, from, to, .. }
                            if *p == plane && *from == captured && *to == home
                    ))
                    .count(),
                1,
                "expected exactly one AircraftRebased event: {events:?}"
            );
            assert!(events.iter().any(|e| matches!(
                e,
                Event::CityRazed { city, ordered: true, .. } if *city == captured
            )));
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == plane)),
                "evacuated aircraft must not emit UnitDestroyed"
            );
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::OrderFailed { .. })),
                "expected no OrderFailed events: {events:?}"
            );
        }
    }

    #[test]
    fn same_turn_raze_destroys_aircraft_when_evacuation_is_absent_full_or_to_razed_city() {
        // 1. Aircraft with no Rebase order is still destroyed when the city is razed.
        let (mut s, home, _enemy) = arena();
        let cap_a = city(&mut s, 0, hex(6, 2), 1);
        let cap_b = city(&mut s, 0, hex(8, 2), 1);
        for cid in [cap_a, cap_b] {
            let c = s.cities.get_mut(&cid).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        base_new(&mut s, cap_a, UnitKind::JetBomber);
        let p_stay = s.aircraft[0].id;
        let (next, events) = crate::resolve_turn(
            &s,
            &orders(
                0,
                vec![Order::Raze {
                    city: cap_a,
                    razing: true,
                }],
            ),
        );
        assert!(find(&next, p_stay).is_none());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == p_stay))
        );

        // 2. Two aircraft competing for 1 free slot in `home`: lower ID evacuates, higher ID fails
        //    validation and burns with `cap_a`, never overfilling the hangar.
        base_new(&mut s, home, UnitKind::Fighter); // 1 of 2 slots taken
        base_new(&mut s, cap_a, UnitKind::JetFighter);
        let p_low = p_stay;
        let p_high = s.aircraft.last().unwrap().id;
        assert!(p_low < p_high);
        let contested = vec![
            Order::Rebase {
                plane: p_high,
                to: home,
            },
            Order::Rebase {
                plane: p_low,
                to: home,
            },
            Order::Raze {
                city: cap_a,
                razing: true,
            },
        ];
        let errors = crate::validate_orders(&s, P0, &contested);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].index, 0);
        assert!(errors[0].message.contains("hangar is full"), "{errors:?}");
        let (next, events) = crate::resolve_turn(&s, &orders(0, contested));
        assert_eq!(hangar(&next, home).count(), data::AIR_BASE_CAP);
        assert_eq!(find(&next, p_low).unwrap().city, home);
        assert!(find(&next, p_high).is_none());
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrderFailed { reason, .. } if reason.contains("hangar is full")
        )));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == p_high))
        );

        // 3. Rebase into a destination city ALSO being razed this turn fails in both raze orders,
        //    and the aircraft burns with its source city.
        for both_razed in [
            vec![
                Order::Raze {
                    city: cap_a,
                    razing: true,
                },
                Order::Rebase {
                    plane: p_low,
                    to: cap_b,
                },
                Order::Raze {
                    city: cap_b,
                    razing: true,
                },
            ],
            vec![
                Order::Raze {
                    city: cap_b,
                    razing: true,
                },
                Order::Rebase {
                    plane: p_low,
                    to: cap_b,
                },
                Order::Raze {
                    city: cap_a,
                    razing: true,
                },
            ],
        ] {
            let errors = crate::validate_orders(&s, P0, &both_razed);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].index, 1);
            assert!(
                errors[0].message.contains("is being razed this turn"),
                "{errors:?}"
            );
            let (next, events) = crate::resolve_turn(&s, &orders(0, both_razed));
            assert!(find(&next, p_low).is_none());
            assert!(events.iter().any(|e| matches!(
                e,
                Event::OrderFailed { reason, .. } if reason.contains("is being razed this turn")
            )));
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == p_low))
            );
        }

        // 4. Rebase from a surviving city into a city being razed this turn also fails validation.
        let home_plane = hangar(&s, home).next().unwrap().id;
        let into_razed = vec![
            Order::Rebase {
                plane: home_plane,
                to: cap_a,
            },
            Order::Raze {
                city: cap_a,
                razing: true,
            },
        ];
        let errors = crate::validate_orders(&s, P0, &into_razed);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].index, 0);
        assert!(
            errors[0].message.contains("is being razed this turn"),
            "{errors:?}"
        );
    }

    #[test]
    fn projected_raze_lost_aircraft_matches_evacuation_capacity_and_contention() {
        let (mut s, home, _enemy) = arena();
        let cap_a = city(&mut s, 0, hex(6, 2), 1);
        let cap_b = city(&mut s, 0, hex(8, 2), 1);
        for cid in [cap_a, cap_b] {
            let c = s.cities.get_mut(&cid).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        base_new(&mut s, cap_a, UnitKind::JetBomber);
        let p_a1 = s.aircraft.last().unwrap().id;

        let check = |state: &GameState, city: CityId, queued: &[Order], expected: &[UnitId]| {
            let from_state =
                crate::rules::cities::projected_raze_lost_aircraft(state, P0, city, queued);
            assert_eq!(from_state, expected, "state projection mismatch");
        };

        // (a) Successful evacuation to a destination with hangar room -> 0 aircraft lost,
        //     even before Order::Raze is added to `orders` (prospective confirm dialog).
        let rebase_home = vec![Order::Rebase {
            plane: p_a1,
            to: home,
        }];
        check(&s, cap_a, &rebase_home, &[]);

        // (b) Failed evacuation to a full destination city -> aircraft reported as lost!
        base_new(&mut s, home, UnitKind::Fighter);
        base_new(&mut s, home, UnitKind::Bomber);
        assert_eq!(hangar(&s, home).count(), data::AIR_BASE_CAP);
        check(&s, cap_a, &rebase_home, &[p_a1]);

        // (c) Competing departures from the same city to a destination with 1 free slot:
        //     lower ID evacuates, higher ID is reported as lost!
        s.aircraft.pop(); // home now has 1 aircraft -> 1 slot left
        base_new(&mut s, cap_a, UnitKind::JetFighter);
        let p_a2 = s.aircraft.last().unwrap().id;
        assert!(p_a1 < p_a2);
        let competing = vec![
            Order::Rebase {
                plane: p_a2,
                to: home,
            },
            Order::Rebase {
                plane: p_a1,
                to: home,
            },
        ];
        check(&s, cap_a, &competing, &[p_a2]);

        // (d) Competing departure from another city resolves in deterministic aircraft-id order:
        //     `p_a1 < p_b`, so `p_a1` claims the last slot in `home` and only `p_a2` is lost.
        base_new(&mut s, cap_b, UnitKind::Biplane);
        let p_b = s.aircraft.last().unwrap().id;
        let other_raze_first = vec![
            Order::Raze {
                city: cap_b,
                razing: true,
            },
            Order::Rebase {
                plane: p_b,
                to: home,
            },
            Order::Rebase {
                plane: p_a1,
                to: home,
            },
        ];
        check(&s, cap_a, &other_raze_first, &[p_a2]);

        // (e) Rebase into a destination city that is also being razed fails -> aircraft lost.
        let to_razed = vec![
            Order::Raze {
                city: cap_b,
                razing: true,
            },
            Order::Rebase {
                plane: p_a1,
                to: cap_b,
            },
        ];
        check(&s, cap_a, &to_razed, &[p_a1, p_a2]);
    }

    #[test]
    fn projected_raze_lost_aircraft_accounts_for_settler_purchase_dropping_pop_to_one() {
        let (mut s, _home, _enemy) = arena();
        let source = city(&mut s, 0, hex(6, 2), 2);
        {
            let c = s.cities.get_mut(&source).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        s.player_mut(P0).gold = 5000;
        base_new(&mut s, source, UnitKind::Bomber);
        let bomber = s.aircraft.last().unwrap().id;
        let buy_settler = Order::BuyItem {
            city: source,
            item: crate::ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        };
        let queued = vec![
            buy_settler,
            Order::Raze {
                city: source,
                razing: true,
            },
        ];
        // Without buying a Settler, pop 2 survives the first tick -> 0 aircraft lost.
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &[]),
            Vec::<UnitId>::new()
        );
        // With Settler purchase dropping pop 2 -> 1, the raze tick destroys the city and bomber!
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &queued),
            vec![bomber]
        );
        let (next, events) = crate::resolve_turn(&s, &orders(0, queued));
        assert!(!next.cities.contains_key(&source));
        assert!(find(&next, bomber).is_none());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == bomber))
        );
    }

    #[test]
    fn rebase_chain_from_full_base_matches_validation_and_resolution() {
        // B starts full (2/2). Lower-ID plane leaves B -> C, freeing a slot for higher-ID plane
        // evacuating doomed pop-1 city A -> B. Both validate_orders and resolve_turn must accept.
        let (mut s, city_b, _enemy) = arena();
        let city_a = city(&mut s, 0, hex(6, 2), 1);
        let city_c = city(&mut s, 0, hex(8, 2), 2);
        {
            let c = s.cities.get_mut(&city_a).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        base_new(&mut s, city_b, UnitKind::Fighter);
        let p_leave = s.aircraft.last().unwrap().id;
        base_new(&mut s, city_b, UnitKind::Fighter);
        base_new(&mut s, city_a, UnitKind::Bomber);
        let p_evac = s.aircraft.last().unwrap().id;
        assert!(p_leave < p_evac);
        assert_eq!(hangar(&s, city_b).count(), data::AIR_BASE_CAP);

        let chain = vec![
            Order::Rebase {
                plane: p_evac,
                to: city_b,
            },
            Order::Rebase {
                plane: p_leave,
                to: city_c,
            },
            Order::Raze {
                city: city_a,
                razing: true,
            },
        ];
        let errors = crate::validate_orders(&s, P0, &chain);
        assert!(errors.is_empty(), "chain must validate cleanly: {errors:?}");
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, city_a, &chain),
            Vec::<UnitId>::new()
        );
        let (next, _) = crate::resolve_turn(&s, &orders(0, chain));
        assert!(!next.cities.contains_key(&city_a));
        assert_eq!(find(&next, p_leave).unwrap().city, city_c);
        assert_eq!(find(&next, p_evac).unwrap().city, city_b);
    }

    /// The royal tomb takes the city's Production, but a Settler already paid for still completes and
    /// takes its citizen (#2788).
    #[test]
    fn projected_raze_lost_aircraft_counts_a_covered_settler_while_the_tomb_is_built() {
        for covered in [true, false] {
            let (mut s, _home, _enemy) = arena();
            s.player_mut(P0).faction = crate::Faction::Egypt;
            s.player_mut(P0).tomb_work = true;
            crate::missions::fixture::begin_great_deed(&mut s, P0);
            let source = city(&mut s, 0, hex(6, 2), 2);
            base_new(&mut s, source, UnitKind::Bomber);
            let bomber = s.aircraft.last().unwrap().id;
            let settler = crate::ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            let cost = crate::economy::city_production_cost(&s, &s.cities[&source], settler);
            {
                let c = s.cities.get_mut(&source).unwrap();
                c.founder = P1;
                c.original_capital = false;
                c.resistance = 0;
                c.producing = Some(settler);
                c.production_stored = if covered { cost } else { cost - 1 };
            }
            let raze = vec![Order::Raze {
                city: source,
                razing: true,
            }];
            let (next, _) = crate::resolve_turn(&s, &orders(0, raze.clone()));
            let lost: Vec<UnitId> = find(&next, bomber)
                .is_none()
                .then_some(bomber)
                .into_iter()
                .collect();
            assert_eq!(lost.is_empty(), !covered);
            assert_eq!(
                crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &raze),
                lost,
                "covered: {covered}"
            );
        }
    }

    /// A queued Royal Tomb Build or Pause resolves before cities, so raze
    /// forecasts must match the resolved turn (#2810).
    #[test]
    fn projected_raze_lost_aircraft_matches_queued_tomb_build_and_pause() {
        for (start_working, order_build) in [(false, true), (true, false)] {
            let (mut s, _home, _enemy) = arena();
            s.player_mut(P0).faction = crate::Faction::Egypt;
            s.player_mut(P0).tomb_work = start_working;
            let source = city(&mut s, 0, hex(6, 2), 2);
            crate::missions::fixture::begin_great_deed(&mut s, P0);
            base_new(&mut s, source, UnitKind::Bomber);
            let bomber = s.aircraft.last().unwrap().id;
            let settler = crate::ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            let cost = crate::economy::city_production_cost(&s, &s.cities[&source], settler);
            {
                let c = s.cities.get_mut(&source).unwrap();
                c.founder = P1;
                c.original_capital = false;
                c.resistance = 0;
                c.producing = Some(settler);
                // 1 short of cost: finishes when tomb is paused, waits when tomb is built.
                c.production_stored = cost - 1;
            }
            let turn_orders = vec![
                Order::Action {
                    action: crate::orders::Action::Tomb { build: order_build },
                },
                Order::Raze {
                    city: source,
                    razing: true,
                },
            ];
            let (next, _) = crate::resolve_turn(&s, &orders(0, turn_orders.clone()));
            let lost: Vec<UnitId> = find(&next, bomber)
                .is_none()
                .then_some(bomber)
                .into_iter()
                .collect();
            // Build stops production -> Settler waits -> pop stays 2 -> bomber survives.
            // Pause restores production -> Settler completes -> pop drops to 1 -> raze destroys bomber.
            assert_eq!(lost.is_empty(), order_build);
            assert_eq!(
                crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &turn_orders),
                lost,
                "start_working={start_working}, order_build={order_build}"
            );
        }
    }

    #[test]
    fn projected_raze_lost_aircraft_matches_queued_aircraft_purchase() {
        let (mut s, home, _enemy) = arena();
        let source = city(&mut s, 0, hex(6, 2), 1);
        {
            let c = s.cities.get_mut(&source).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        // Unlock Fighter (AirPower) and supply Oil so `home` can legally buy a Fighter.
        s.player_mut(P0).techs.insert(TechId::AirPower);
        s.player_mut(P0).techs.insert(TechId::Combustion);
        let oil_tile = hex(3, 5);
        {
            let t = s.map.get_mut(oil_tile).unwrap();
            t.owner = Some(P0);
            t.city = Some(home);
            t.resource = Some(crate::resources::Resource::Oil);
            t.improved = true;
        }
        s.player_mut(P0).gold = 5000;

        // `home` holds 1 aircraft (1 of 2 hangar slots used); `source` holds a Bomber.
        base_new(&mut s, home, UnitKind::Biplane);
        base_new(&mut s, source, UnitKind::Bomber);
        let bomber_id = s.aircraft.last().unwrap().id;
        assert_eq!(hangar(&s, home).count(), 1);

        let fighter_buy = Order::BuyItem {
            city: home,
            item: crate::ProductionItem::Unit {
                unit: UnitKind::Fighter,
            },
        };
        assert!(
            crate::economy::buy_blocker(
                &s,
                &s.cities[&home],
                crate::ProductionItem::Unit {
                    unit: UnitKind::Fighter,
                }
            )
            .is_none(),
            "Fighter purchase in destination city must be legal"
        );

        let queued = vec![
            fighter_buy,
            Order::Rebase {
                plane: bomber_id,
                to: home,
            },
        ];

        // Legal Fighter purchase fills `home`'s 2nd hangar slot -> Bomber cannot evacuate and is lost
        //.
        let from_state =
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &queued);
        assert_eq!(from_state, vec![bomber_id], "state projection mismatch");

        // When treasury cannot afford the Fighter purchase, `home` retains its 2nd hangar slot
        // -> Bomber evacuates cleanly.
        s.player_mut(P0).gold = 0;
        let from_state_poor =
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &queued);
        assert_eq!(from_state_poor, Vec::<UnitId>::new());
    }

    #[test]
    fn projected_raze_lost_aircraft_matches_resolution_after_unit_disband_and_purchase() {
        let (mut s, home, _enemy) = arena();
        let source = city(&mut s, 0, hex(6, 2), 1);
        {
            let c = s.cities.get_mut(&source).unwrap();
            c.founder = P1;
            c.original_capital = false;
            c.resistance = 0;
        }
        // One improved Oil deposit supplies exactly 3 Oil (2 base + 1 mine).
        s.player_mut(P0).techs.insert(TechId::AirPower);
        s.player_mut(P0).techs.insert(TechId::Combustion);
        let oil_tile = hex(3, 5);
        {
            let t = s.map.get_mut(oil_tile).unwrap();
            t.owner = Some(P0);
            t.city = Some(home);
            t.resource = Some(crate::resources::Resource::Oil);
            t.improved = true;
        }
        s.player_mut(P0).gold = 5000;

        // Allocate all 3 Oil: 1 Fighter in `home`, 1 Bomber in `source`, and 1 Tank on the map.
        base_new(&mut s, home, UnitKind::Fighter);
        base_new(&mut s, source, UnitKind::Bomber);
        let bomber_id = s.aircraft.last().unwrap().id;
        let tank_id = unit(&mut s, 0, UnitKind::Tank, hex(2, 4));
        assert_eq!(hangar(&s, home).count(), 1);
        let view_base = crate::view::player_view(&s, P0);
        let oil_supply = view_base
            .supply
            .iter()
            .find(|r| r.resource == crate::resources::Resource::Oil)
            .expect("Oil supply entry");
        assert_eq!(
            oil_supply.supplied.total - oil_supply.used.total,
            0,
            "all 3 Oil must be allocated before disbanding the Tank"
        );

        let fighter_buy = Order::BuyItem {
            city: home,
            item: crate::ProductionItem::Unit {
                unit: UnitKind::Fighter,
            },
        };
        let without_disband = vec![
            fighter_buy.clone(),
            Order::Rebase {
                plane: bomber_id,
                to: home,
            },
            Order::Raze {
                city: source,
                razing: true,
            },
        ];
        // Without disbanding the Tank, Oil is exhausted -> Fighter purchase fails -> Bomber evacuates.
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &without_disband),
            Vec::<UnitId>::new()
        );
        let (resolved_without, _) = crate::rules::resolve_turn(&s, &orders(0, without_disband));
        assert!(
            resolved_without.aircraft.iter().any(|a| a.id == bomber_id),
            "without disband, Bomber must evacuate cleanly"
        );

        // With Tank disband -> Fighter purchase -> Bomber rebase -> source raze:
        // unit phase frees 1 Oil, Fighter fills `home`'s 2nd hangar slot, evacuation fails,
        // and actual resolution destroys the Bomber. The projection must match.
        let with_disband = vec![
            Order::DisbandUnit { unit: tank_id },
            fighter_buy,
            Order::Rebase {
                plane: bomber_id,
                to: home,
            },
            Order::Raze {
                city: source,
                razing: true,
            },
        ];
        let from_state =
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, source, &with_disband);
        let (resolved_with, _) = crate::rules::resolve_turn(&s, &orders(0, with_disband));
        assert!(
            !resolved_with.aircraft.iter().any(|a| a.id == bomber_id),
            "actual turn resolution must destroy the Bomber when Tank disband enables the Fighter purchase"
        );
        assert_eq!(hangar(&resolved_with, home).count(), 2);
        assert_eq!(
            from_state,
            vec![bomber_id],
            "the projection must match resolution"
        );
    }

    fn wide_arena() -> (GameState, CityId) {
        let seats = [(Faction::Switzerland, 0), (Faction::Switzerland, 1)];
        let mut s = crate::rules::test_support::war_game(7, 40, 16, &seats);
        let a = city(&mut s, 0, hex(2, 8), 3);
        (s, a)
    }

    #[test]
    fn stealth_bomber_strikes_visible_enemy_anywhere_on_the_map() {
        let (mut s, a) = wide_arena();
        base_new(&mut s, a, UnitKind::StealthBomber);
        let plane = s.aircraft[0].id;
        let far = hex(35, 8);
        assert!(s.cities[&a].pos.distance(far) > 25);
        let target = unit(&mut s, 1, UnitKind::Infantry, far);
        // Spot the distant target with a Scout so visibility is satisfied.
        unit(&mut s, 0, UnitKind::Scout, hex(34, 8));
        let view = crate::player_view(&s, P0);
        let forecast = crate::forecast_attack_mode(&view, plane, far, crate::AttackMode::Ranged);
        assert!(
            forecast.is_some_and(|f| f.ranged && f.expected_damage_to_defender > 0),
            "forecast should succeed for long-range Stealth Bomber strike"
        );
        let os = orders(0, vec![Order::AirStrike { plane, target: far }]);
        assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
        let (next, _) = resolve_tactical_turn(&s, &os);
        let hp_after = next.units.get(&target).map_or(0, |u| u.hp);
        assert!(
            hp_after < s.units[&target].hp,
            "target should take damage from long-range Stealth Bomber strike"
        );
    }

    #[test]
    fn stealth_bomber_cannot_strike_unseen_enemy_far_away() {
        let (mut s, a) = wide_arena();
        base_new(&mut s, a, UnitKind::StealthBomber);
        let plane = s.aircraft[0].id;
        let far = hex(35, 8);
        assert!(s.cities[&a].pos.distance(far) > 25);
        unit(&mut s, 1, UnitKind::Infantry, far);
        let os = vec![Order::AirStrike { plane, target: far }];
        let errors = validate_orders(&s, P0, &os);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.to_lowercase().contains("see")
                || errors[0].message.to_lowercase().contains("visib"),
            "expected visibility error, got: {errors:?}"
        );
    }

    #[test]
    fn stealth_bomber_recons_anywhere_on_the_map() {
        let (mut s, a) = wide_arena();
        base_new(&mut s, a, UnitKind::StealthBomber);
        let plane = s.aircraft[0].id;
        let far = hex(35, 8);
        assert!(s.cities[&a].pos.distance(far) > 25);
        let os = orders(0, vec![Order::AirRecon { plane, target: far }]);
        assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
        let (next, _) = resolve_tactical_turn(&s, &os);
        assert!(
            crate::visibility::visible_tiles(&next, next.team_of(P0))
                .get(next.map.index(far).unwrap()),
            "Stealth Bomber recon should reveal a distant tile next turn"
        );
    }

    #[test]
    fn stealth_fighter_intercepts_long_range_stealth_bomber_strike() {
        let (mut s, a) = wide_arena();
        base_new(&mut s, a, UnitKind::StealthBomber);
        let bomber = s.aircraft[0].id;
        let far = hex(35, 8);
        assert!(s.cities[&a].pos.distance(far) > 25);
        let target = unit(&mut s, 1, UnitKind::Infantry, far);
        unit(&mut s, 0, UnitKind::Scout, hex(34, 8));
        let enemy_base = city(&mut s, 1, hex(37, 8), 2);
        assert!(
            s.cities[&enemy_base].pos.distance(far)
                <= data::fighter_guard_radius(UnitKind::StealthFighter)
        );
        base_new(&mut s, enemy_base, UnitKind::StealthFighter);
        let fighter = s.aircraft[1].id;
        let os = orders(
            0,
            vec![Order::AirStrike {
                plane: bomber,
                target: far,
            }],
        );
        assert!(validate_orders(&s, P0, &os[&P0]).is_empty());
        let (next, _) = resolve_tactical_turn(&s, &os);
        assert_eq!(
            next.units[&target].hp, s.units[&target].hp,
            "intercepted long-range Stealth Bomber strike should not damage ground target"
        );
        assert!(
            find(&next, bomber).is_none_or(|p| p.hp < data::UNIT_HP)
                && plane_hp(&next, fighter) == Some(data::UNIT_HP),
            "Stealth Bomber cannot shoot back"
        );
    }

    #[test]
    fn jet_bomber_strike_and_recon_range_boundaries() {
        let mut s = game(&[0, 1]);
        s.map = crate::state::Map::new(26, 8, Terrain::Grassland);
        let base_hex = hex(2, 4);
        let a = city(&mut s, 0, base_hex, 2);
        base_new(&mut s, a, UnitKind::JetBomber);
        let jet = s.aircraft[0].id;

        // Place spotters and enemy targets at distances 16 and 17 from base_hex (2, 4).
        let d16 = hex(18, 4);
        let d17 = hex(19, 4);
        assert_eq!(base_hex.distance(d16), 16);
        assert_eq!(base_hex.distance(d17), 17);

        // Spotter gives team 0 live vision of both targets without changing aircraft passive sight.
        unit(&mut s, 0, UnitKind::Scout, hex(18, 3));
        unit(&mut s, 1, UnitKind::Spearman, d16);
        unit(&mut s, 1, UnitKind::Spearman, d17);
        crate::visibility::update_explored(&mut s);

        // Jet Bomber: distance 16 succeeds for AirStrike and AirRecon; distance 17 is refused.
        assert!(
            crate::validate_orders(
                &s,
                P0,
                &[Order::AirStrike {
                    plane: jet,
                    target: d16
                }]
            )
            .is_empty(),
            "Jet Bomber strikes at distance 16"
        );
        assert!(
            !crate::validate_orders(
                &s,
                P0,
                &[Order::AirStrike {
                    plane: jet,
                    target: d17
                }]
            )
            .is_empty(),
            "Jet Bomber cannot strike at distance 17"
        );
        assert!(
            crate::validate_orders(
                &s,
                P0,
                &[Order::AirRecon {
                    plane: jet,
                    target: d16
                }]
            )
            .is_empty(),
            "Jet Bomber recons at distance 16"
        );
        assert!(
            !crate::validate_orders(
                &s,
                P0,
                &[Order::AirRecon {
                    plane: jet,
                    target: d17
                }]
            )
            .is_empty(),
            "Jet Bomber cannot recon at distance 17"
        );
    }

    #[test]
    fn long_range_bombers_still_meet_air_defence_and_fighter_interception() {
        // 1. Air Defence intercepts a Jet Bomber striking at max range (16), city takes 0 damage.
        let mut s = game(&[0, 1]);
        s.map = crate::state::Map::new(26, 8, Terrain::Grassland);
        let base_hex = hex(2, 4);
        let target_city_hex = hex(18, 4);
        assert_eq!(base_hex.distance(target_city_hex), 16);
        let a = city(&mut s, 0, base_hex, 2);
        let b = city(&mut s, 1, target_city_hex, 2);
        s.cities
            .get_mut(&b)
            .unwrap()
            .buildings
            .insert(BuildingKind::AirDefence);
        base_new(&mut s, a, UnitKind::JetBomber);
        let jet = s.aircraft[0].id;
        unit(&mut s, 0, UnitKind::Scout, hex(18, 3));

        let city_hp_before = s.cities[&b].hp;
        let (met, events) = resolve_tactical_turn(&s, &strike(jet, target_city_hex));
        assert_eq!(
            met.cities[&b].hp, city_hp_before,
            "Air Defence must block Jet Bomber strike at distance 16"
        );
        let intercepted = events.iter().any(|e| {
            matches!(
                e,
                Event::Battle {
                    attacker,
                    defender: crate::events::Defender::Unit { unit_kind, .. },
                    ranged: false,
                    damage_to_attacker,
                    ..
                } if attacker.unit() == Some(jet)
                    && *unit_kind == super::AIR_DEFENCE_INTERCEPTOR
                    && *damage_to_attacker > 0
            )
        });
        assert!(
            intercepted,
            "Air Defence must intercept Jet Bomber at distance 16: {events:?}"
        );

        // 2. Jet Fighter intercepts Jet Bomber at distance 16 within guard radius 6, not at 7.
        for (guard_dist, should_intercept) in [(6, true), (7, false)] {
            let mut s = game(&[0, 1]);
            s.map = crate::state::Map::new(28, 8, Terrain::Grassland);
            let base_hex = hex(2, 4);
            let target_hex = hex(18, 4);
            let guard_city_hex = hex(18 + guard_dist, 4);
            assert_eq!(base_hex.distance(target_hex), 16);
            assert_eq!(target_hex.distance(guard_city_hex), guard_dist);
            let a = city(&mut s, 0, base_hex, 2);
            let b = city(&mut s, 1, guard_city_hex, 2);
            base_new(&mut s, a, UnitKind::JetBomber);
            base_new(&mut s, b, UnitKind::JetFighter);
            let jet = s.aircraft[0].id;
            unit(&mut s, 0, UnitKind::Scout, hex(18, 3));
            let victim = unit(&mut s, 1, UnitKind::Infantry, target_hex);

            let (met, _) = resolve_tactical_turn(&s, &strike(jet, target_hex));
            let victim_damaged = met.units.get(&victim).is_none_or(|u| u.hp < data::UNIT_HP);
            assert_eq!(
                victim_damaged, !should_intercept,
                "Jet Fighter guard_dist={guard_dist} intercept={should_intercept}"
            );
        }

        // 3. Stealth Fighter intercepts Stealth Bomber at distance 20 within guard radius 7, not at 8.
        for (guard_dist, should_intercept) in [(7, true), (8, false)] {
            let mut s = game(&[0, 1]);
            s.map = crate::state::Map::new(32, 8, Terrain::Grassland);
            let base_hex = hex(2, 4);
            let target_hex = hex(22, 4);
            let guard_city_hex = hex(22 + guard_dist, 4);
            assert_eq!(base_hex.distance(target_hex), 20);
            assert_eq!(target_hex.distance(guard_city_hex), guard_dist);
            let a = city(&mut s, 0, base_hex, 2);
            let b = city(&mut s, 1, guard_city_hex, 2);
            base_new(&mut s, a, UnitKind::StealthBomber);
            base_new(&mut s, b, UnitKind::StealthFighter);
            let stealth = s.aircraft[0].id;
            unit(&mut s, 0, UnitKind::Scout, hex(22, 3));
            let victim = unit(&mut s, 1, UnitKind::Infantry, target_hex);

            let (met, _) = resolve_tactical_turn(&s, &strike(stealth, target_hex));
            let victim_damaged = met.units.get(&victim).is_none_or(|u| u.hp < data::UNIT_HP);
            assert_eq!(
                victim_damaged, !should_intercept,
                "Stealth Fighter guard_dist={guard_dist} intercept={should_intercept}"
            );
        }
    }

    #[test]
    fn projected_raze_lost_aircraft_accounts_for_completing_settler_production() {
        let mut s = game(&[0, 1]);
        let _home = city(&mut s, 0, hex(2, 2), 3);
        let _enemy_cap = city(&mut s, 1, hex(12, 2), 3);
        let target = city(&mut s, 1, hex(7, 5), 2);
        crate::rules::battle::capture_city(&mut s, target, P0, &mut Vec::new());
        {
            let c = s.cities.get_mut(&target).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Settler,
            });
            // 1 production away from completing this turn before process_razing.
            c.production_stored = 500;
        }
        base_new(&mut s, target, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        let raze_orders = vec![Order::Raze {
            city: target,
            razing: true,
        }];

        // Both core state preview and PlayerView preview must predict the Fighter is lost
        // because the completing Settler drops population 2 -> 1 before process_razing.
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, target, &raze_orders),
            vec![plane]
        );

        // Actual turn resolution must match: Settler completes (2 -> 1), then raze destroys
        // the city (1 -> 0) and its based Fighter.
        let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, raze_orders)]));
        assert!(!next.cities.contains_key(&target));
        assert!(next.aircraft.iter().all(|a| a.id != plane));
    }

    #[test]
    fn incoming_rebase_into_size_two_razing_city_completing_settler_matches_previews_and_resolution()
     {
        let mut s = game(&[0, 1]);
        let home = city(&mut s, 0, hex(2, 2), 3);
        let _enemy_cap = city(&mut s, 1, hex(12, 2), 3);
        let target = city(&mut s, 1, hex(7, 5), 2);
        crate::rules::battle::capture_city(&mut s, target, P0, &mut Vec::new());
        {
            let c = s.cities.get_mut(&target).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Settler,
            });
            c.production_stored = 500;
        }
        // Fighter starts at `_home`, NOT at `target`, and queues a Phase 2 Rebase into `target`.
        base_new(&mut s, home, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        let turn_orders = vec![
            Order::Rebase { plane, to: target },
            Order::Raze {
                city: target,
                razing: true,
            },
        ];

        // Phase 2 Rebase runs BEFORE Phase 6 Settler production, so the Fighter lands in `target`,
        // then the Settler drops pop 2 -> 1, then raze destroys `target` (1 -> 0) and the Fighter!
        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, target, &turn_orders),
            vec![plane]
        );
        let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, turn_orders)]));
        assert!(!next.cities.contains_key(&target));
        assert!(next.aircraft.iter().all(|a| a.id != plane));
    }

    #[test]
    fn ordered_settler_completion_escalates_cost_and_avoids_false_aircraft_loss() {
        for faction in [Faction::Switzerland, Faction::Sparta] {
            let mut s = game(&[0, 1]);
            s.players[0].faction = faction;
            let home = city(&mut s, 0, hex(2, 2), 3);
            let _enemy_cap = city(&mut s, 1, hex(12, 2), 3);
            let target = city(&mut s, 1, hex(7, 5), 2);
            crate::rules::battle::capture_city(&mut s, target, P0, &mut Vec::new());
            let settler = ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            let initial_cost = crate::economy::production_cost(&s, P0, settler);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.producing = Some(settler);
                h.production_stored = initial_cost - 1;
            }
            {
                let c = s.cities.get_mut(&target).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.producing = Some(settler);
                c.production_stored = initial_cost - 1;
            }
            base_new(&mut s, target, UnitKind::Fighter);
            let plane = s.aircraft[0].id;
            let raze_orders = vec![Order::Raze {
                city: target,
                razing: true,
            }];

            // Case 1: Both `home` (lower CityId) and `target` produce Settlers at `cost - 1`.
            // `home` completes first, spawning a live Settler and escalating `target`'s Settler
            // cost so `target` does NOT finish its Settler this turn and survives at pop 1!
            assert_eq!(
                crate::rules::cities::projected_raze_lost_aircraft(&s, P0, target, &raze_orders),
                Vec::<UnitId>::new(),
                "{faction:?}: state preview must not falsely predict Fighter loss"
            );
            let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, raze_orders.clone())]));
            assert!(
                next.cities.contains_key(&target),
                "{faction:?}: target must survive at pop 1 when home's Settler escalates cost"
            );
            assert!(next.aircraft.iter().any(|a| a.id == plane));

            // Case 2: Single completion (`home` is NOT building a Settler) still finishes `target`'s
            // Settler (pop 2 -> 1), so raze destroys `target` and `[plane]`.
            s.cities.get_mut(&home).unwrap().producing = None;
            assert_eq!(
                crate::rules::cities::projected_raze_lost_aircraft(&s, P0, target, &raze_orders),
                vec![plane],
                "{faction:?}: single completion must predict Fighter loss"
            );
            let (next_single, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, raze_orders)]));
            assert!(!next_single.cities.contains_key(&target));
            assert!(next_single.aircraft.iter().all(|a| a.id != plane));
        }
    }

    #[test]
    fn military_science_settler_discount_matches_view_preview_and_resolution() {
        let mut s = game(&[0, 1]);
        s.players[0].faction = Faction::Switzerland;
        s.player_mut(P0).techs.insert(TechId::MilitaryScience);
        let home = city(&mut s, 0, hex(2, 2), 3);
        let _enemy_cap = city(&mut s, 1, hex(12, 2), 3);
        let target = city(&mut s, 1, hex(7, 5), 2);
        crate::rules::battle::capture_city(&mut s, target, P0, &mut Vec::new());
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let initial_cost = crate::economy::production_cost(&s, P0, settler);
        // With MilitaryScience (90% discount), 2-city Settler steps 108 -> 153 (+45, not +50).
        // Put `home` at `initial_cost - 1` (completes first) and `target` at `initial_cost + 44`
        // (so with 1+ production, `target` reaches >= 153 and ALSO completes!).
        {
            let h = s.cities.get_mut(&home).unwrap();
            h.producing = Some(settler);
            h.production_stored = initial_cost - 1;
        }
        {
            let c = s.cities.get_mut(&target).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.producing = Some(settler);
            c.production_stored = initial_cost + 44;
        }
        base_new(&mut s, target, UnitKind::Fighter);
        let plane = s.aircraft[0].id;
        let raze_orders = vec![Order::Raze {
            city: target,
            razing: true,
        }];

        assert_eq!(
            crate::rules::cities::projected_raze_lost_aircraft(&s, P0, target, &raze_orders),
            vec![plane]
        );
        let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, raze_orders)]));
        assert!(!next.cities.contains_key(&target));
        assert!(next.aircraft.iter().all(|a| a.id != plane));
    }

    #[test]
    fn projected_raze_lost_aircraft_accounts_for_r6_hangar_workshop_and_upgrade_fallback() {
        use crate::resources::Resource;
        use crate::state::BankedProduction;

        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let rifleman = ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };

        // Case 1: Incoming plane fills 2/2 hangar, deferring Fighter build so banked Settler
        // finishes and razing destroys BOTH planes; without resident Fighter both survive.
        for (label, with_resident, expect_loss) in [
            ("case1: incoming fills hangar -> both lost", true, true),
            ("case1 control: no resident Fighter -> safe", false, false),
        ] {
            let mut s = game(&[0, 1]);
            s.players[0].faction = Faction::Russia;
            for t in crate::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(P0).techs.insert(t.id);
            }
            s.player_mut(P0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8), 2);
            let home = city(&mut s, 0, hex(2, 2), 2);
            let dest = city(&mut s, 1, hex(8, 2), 2);
            crate::rules::battle::capture_city(&mut s, dest, P0, &mut Vec::new());
            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(P0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            let settler_cost = crate::economy::production_cost(&s, P0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = settler_cost - 1;
            }
            base_new(&mut s, home, UnitKind::Fighter);
            let incoming = s.aircraft.last().unwrap().id;
            let resident = with_resident.then(|| {
                base_new(&mut s, dest, UnitKind::Fighter);
                s.aircraft.last().unwrap().id
            });
            crate::visibility::update_explored(&mut s);
            crate::validation::check_state(&s).expect("fixture valid");

            let orders = vec![
                Order::SetProductionQueue {
                    city: dest,
                    queue: vec![fighter, settler],
                },
                Order::Rebase {
                    plane: incoming,
                    to: dest,
                },
            ];
            assert!(
                crate::validate_orders(&s, P0, &orders).is_empty(),
                "{label}"
            );
            let lost = crate::rules::cities::projected_raze_lost_aircraft(&s, P0, dest, &orders);
            let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
            let destroyed =
                !next.cities.contains_key(&dest) && next.aircraft.iter().all(|a| a.id != incoming);
            assert_eq!(destroyed, expect_loss, "{label}");
            let mut expected = if expect_loss {
                vec![incoming, resident.unwrap()]
            } else {
                vec![]
            };
            expected.sort();
            assert_eq!(lost, expected, "{label}");
        }

        // Case 2: Earlier city completes Workshop and advances queue to EarlyTank reserving last
        // Oil; controls: Workshop progress 0 OR improved Oil.
        for (label, workshop_ready, oil_improved, expect_loss) in [
            (
                "case2: Workshop advances to EarlyTank -> burns",
                true,
                false,
                true,
            ),
            (
                "case2 control: Workshop progress 0 -> safe",
                false,
                false,
                false,
            ),
            ("case2 control: improved Oil -> safe", true, true, false),
        ] {
            let mut s = game(&[0, 1]);
            s.players[0].faction = Faction::Russia;
            for t in crate::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(P0).techs.insert(t.id);
            }
            s.player_mut(P0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8), 2);
            let home = city(&mut s, 0, hex(2, 2), 2);
            let dest = city(&mut s, 1, hex(8, 2), 3);
            crate::rules::battle::capture_city(&mut s, dest, P0, &mut Vec::new());
            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(P0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = oil_improved;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(P0);
                t.city = Some(dest);
            }
            let settler_cost = crate::economy::production_cost(&s, P0, settler);
            let workshop_cost = crate::economy::production_cost(&s, P0, workshop);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.producing = Some(workshop);
                h.production_stored = if workshop_ready { workshop_cost - 1 } else { 0 };
                h.production_queue = vec![early_tank];
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            base_new(&mut s, home, UnitKind::Fighter);
            let plane = s.aircraft.last().unwrap().id;
            crate::visibility::update_explored(&mut s);
            crate::validation::check_state(&s).expect("fixture valid");

            let orders = vec![
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
                Order::Rebase { plane, to: dest },
            ];
            assert!(
                crate::validate_orders(&s, P0, &orders).is_empty(),
                "{label}"
            );
            let lost = crate::rules::cities::projected_raze_lost_aircraft(&s, P0, dest, &orders);
            let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
            let destroyed =
                !next.cities.contains_key(&dest) && next.aircraft.iter().all(|a| a.id != plane);
            assert_eq!(destroyed, expect_loss, "{label}");
            assert_eq!(
                lost,
                if expect_loss { vec![plane] } else { vec![] },
                "{label}"
            );
        }

        // Case 3: Three competing UpgradeUnit orders fall back Infantry, Rifleman, Rifleman
        // taking Oil + both Coal; controls: omit or disband 3rd Spearman.
        #[derive(Clone, Copy)]
        enum Third {
            Upgrade,
            Omit,
            Disband,
        }
        for (label, third, expect_loss) in [
            (
                "case3: 3 upgrades consume Oil + 2 Coal -> burns",
                Third::Upgrade,
                true,
            ),
            (
                "case3 control: omit 3rd upgrade -> safe",
                Third::Omit,
                false,
            ),
            (
                "case3 control: disband 3rd Spearman -> safe",
                Third::Disband,
                false,
            ),
        ] {
            let mut s = game(&[0, 1]);
            s.players[0].faction = Faction::Russia;
            for t in crate::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(P0).techs.insert(t.id);
            }
            s.player_mut(P0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8), 2);
            let home = city(&mut s, 0, hex(2, 2), 2);
            let dest = city(&mut s, 1, hex(8, 2), 3);
            crate::rules::battle::capture_city(&mut s, dest, P0, &mut Vec::new());
            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(P0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            {
                let t = s.map.get_mut(hex(2, 3)).unwrap();
                t.owner = Some(P0);
                t.city = Some(home);
                t.resource = Some(Resource::Coal);
                t.improved = false;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(P0);
                t.city = Some(dest);
            }
            let settler_cost = crate::economy::production_cost(&s, P0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![rifleman, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let s1 = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, hex(1, 2));
            let s2 = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, hex(2, 3));
            let s3 = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, hex(2, 1));
            base_new(&mut s, home, UnitKind::Fighter);
            let plane = s.aircraft.last().unwrap().id;
            crate::visibility::update_explored(&mut s);
            crate::validation::check_state(&s).expect("fixture valid");

            let mut orders = vec![
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
                Order::UpgradeUnit { unit: s1 },
                Order::UpgradeUnit { unit: s2 },
            ];
            match third {
                Third::Upgrade => orders.push(Order::UpgradeUnit { unit: s3 }),
                Third::Disband => orders.push(Order::DisbandUnit { unit: s3 }),
                Third::Omit => {}
            }
            orders.push(Order::Rebase { plane, to: dest });
            assert!(
                crate::validate_orders(&s, P0, &orders).is_empty(),
                "{label}"
            );
            let lost = crate::rules::cities::projected_raze_lost_aircraft(&s, P0, dest, &orders);
            let (next, _) = crate::resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
            let destroyed =
                !next.cities.contains_key(&dest) && next.aircraft.iter().all(|a| a.id != plane);
            assert_eq!(destroyed, expect_loss, "{label}");
            assert_eq!(
                lost,
                if expect_loss { vec![plane] } else { vec![] },
                "{label}"
            );
        }
    }
}
