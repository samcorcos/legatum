//! Ranged fire at what has no defence left. A shot or air strike on a hostile city at 0 HP with
//! nobody in it kills one population (rules 141), but never the last one: ranged fire stops at
//! [`POPULATION_FLOOR`], and only a melee unit can finish such a city, by taking it (#4380). A shot
//! or strike on a barbarian camp with no unit on it destroys the camp.
//!
//! The floor holds for every weapon, for any number of hits in one turn, for overkill carried past
//! a garrison, and for capitals and occupied cities alike: all of them reach the population
//! through [`apply`]. At the floor an air strike on the empty city is refused
//! ([`at_floor`], `air::validate_strike`), because it lands before anyone moves and could do nothing.
//! A ground shot stays legal: it waits for whoever slips in (`battle::HeldShot`). One that finds
//! nobody does nothing at all, even to Walls that recovered while the city stayed at 0 HP.
//!
//! The hits earn no XP (`promotion::city_attack_xp` is 0 for a city already at 0 HP). A garrison
//! still shields the population: while a military unit of the city's side stands in it, every hit
//! lands on that unit (`battle::target_at`). A melee unit that walks in that turn captures the
//! city whole; only the held shots that find nobody land on the population.
//!
//! Overkill carries over (rules 147): an air strike on a city at 0 HP that kills its last
//! defender with damage to spare, or lands after they are all dead, kills one population too, as
//! if the city had been empty (`battle::Carry::spill`). Only aircraft: a ground shot aims at a
//! unit, and a city a melee unit can walk into must not shrink under its own side's guns. A strike
//! that kills the garrison still earns its XP; the population lost is reported apart (`overkill`).

use super::{hostile, is_military};
use crate::events::Event;
use crate::hex::Hex;
use crate::state::{City, GameState};
use crate::types::*;
use std::collections::BTreeMap;

/// Population one bombarding hit kills.
pub const POPULATION_PER_HIT: i32 = 1;

/// The population ranged fire always leaves a city.
pub const POPULATION_FLOOR: i32 = 1;

/// The population `hits` bombarding hits kill in a city of `population`.
pub(crate) fn population_lost(population: i32, hits: i32) -> i32 {
    (hits * POPULATION_PER_HIT).clamp(0, (population - POPULATION_FLOOR).max(0))
}

/// The last of `hits` bombarding hits killed nobody: those before it left only the last population.
pub(crate) fn spent(population: i32, hits: i32) -> bool {
    population_lost(population, hits) == population_lost(population, hits - 1)
}

/// An air strike by `attacker` on the city at `target` could do nothing: it is at 0 HP with
/// nobody in it, and ranged fire has already killed all the population it can.
pub(crate) fn at_floor(state: &GameState, attacker: PlayerId, target: Hex) -> Option<&City> {
    state
        .city_at(target)
        .filter(|c| c.hp <= 0 && c.population <= POPULATION_FLOOR)
        .filter(|c| !garrisoned(state, c.id, attacker))
}

/// A military unit of a side hostile to `attacker` stands on `city`'s tile: it takes the hits.
pub(crate) fn garrisoned(state: &GameState, city: CityId, attacker: PlayerId) -> bool {
    let Some(c) = state.cities.get(&city) else {
        return false;
    };
    state
        .units_at(c.pos)
        .any(|u| is_military(u.kind) && hostile(state, attacker, u.owner))
}

/// The cities this stage's bombarding hits landed on: per city, the hits and the attacker who
/// landed the first of them.
pub(crate) type Hits = BTreeMap<CityId, (i32, PlayerId)>;

/// Kill the population the stage's bombarding hits took, down to [`POPULATION_FLOOR`]. `spilled`
/// holds the air strikes that outlasted a fallen city's defenders this stage (rules 147): they count
/// only where no defender is left standing on the tile. Runs after the stage's Battle events and
/// deaths, so the events still name the city. A shot that found only the last population still
/// reports that it killed nobody.
pub(crate) fn apply(state: &mut GameState, hits: &Hits, spilled: &Hits, events: &mut Vec<Event>) {
    let mut all: BTreeMap<CityId, (i32, i32, PlayerId)> = BTreeMap::new();
    for (&city, &(count, by)) in hits {
        all.insert(city, (count, 0, by));
    }
    for (&city, &(count, by)) in spilled {
        if garrisoned(state, city, by) {
            continue;
        }
        let entry = all.entry(city).or_insert((0, 0, by));
        entry.1 += count;
    }
    for (city, (count, over, by)) in all {
        let Some(c) = state.cities.get_mut(&city) else {
            continue;
        };
        let lost = population_lost(c.population, count + over);
        if lost > 0 {
            // Only a hit that did something stops the city healing, as for an ordinary hit.
            c.last_attacked_turn = Some(state.turn);
        } else if count <= 0 {
            continue;
        }
        c.population -= lost;
        let (owner, at, left) = (c.owner, c.pos, c.population);
        events.push(Event::CityBombarded {
            city,
            owner,
            by,
            at,
            population_lost: lost,
            population_left: left,
            overkill: (over * POPULATION_PER_HIT).min(lost),
        });
        if lost > 0 {
            super::cities::settle_territory(state, city, events);
        }
    }
}

/// The barbarian camp at `target` that `player` could destroy with a shot or strike: a camp with
/// no unit of any kind on its tile. Barbarians never shoot their own camps.
pub fn empty_camp_at(state: &GameState, player: PlayerId, target: Hex) -> Option<u32> {
    if player.is_barbarian() {
        return None;
    }
    let camp = state.barbarians.as_ref()?.camp_at(target)?;
    state.units_at(target).next().is_none().then_some(camp.id)
}

/// Destroy the camps struck this stage (`(attacker, owner, camp)` in order; the first strike on a
/// camp is the one that destroys it). No Gold: only a unit that walks into a camp collects it.
/// The strikers have used their turn.
pub(crate) fn destroy_camps(
    state: &mut GameState,
    strikes: &[(UnitId, PlayerId, u32)],
    events: &mut Vec<Event>,
) {
    for (unit, _, _) in strikes {
        if let Some(u) = state.units.get_mut(unit) {
            u.acted = true;
        }
    }
    let Some(mut barb) = state.barbarians.take() else {
        return;
    };
    for (unit, by, camp) in strikes {
        let Some(i) = barb.camps.iter().position(|c| c.id == *camp) else {
            continue;
        };
        let c = barb.camps.remove(i);
        events.push(Event::BarbarianCampCleared {
            camp: c.id,
            at: c.pos,
            by: *by,
            unit: Some(*unit),
            gold: 0,
            bombed: true,
            food: None,
        });
    }
    state.barbarians = Some(barb);
}

#[cfg(test)]
#[path = "bombard_tests.rs"]
mod tests;
