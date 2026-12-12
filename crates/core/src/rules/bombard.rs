//! Bombarding what has no defence left (rules 141): a ranged shot or air strike on a hostile city
//! at 0 HP with nobody in it kills one population; the hit that kills its last population
//! destroys the city. A shot or strike on a barbarian camp with no unit on it destroys the camp.
//!
//! Before this, a fallen, empty city took such hits for nothing, so it could be shot at forever
//! (Civ 6's "infinite XP" target). The hits still earn no XP (`promotion::city_attack_xp` is 0 for
//! a city already at 0 HP), and nothing is carried off: no Gold, no plunder, no capture. The city
//! is simply blown up (`Event::CityRazed { bombed: true }`), so it never counts as a city taken.
//! A garrison still shields the population: while a military unit of the city's side stands in
//! it, every hit lands on that unit (`battle::target_at`). Ground shots at a fallen, empty city
//! are still held for whoever slips in (`battle::HeldShot`), so a melee unit that walks in that
//! turn captures the city whole; only the held shots that find nobody land on the population.
//!
//! Overkill carries over (rules 145): an air strike on a city at 0 HP that kills its last
//! defender with damage to spare, or lands after they are all dead, kills one population too, as
//! if the city had been empty (`battle::Carry::spill`). Before this a volley of bombers on a
//! fallen city spent itself on one wounded garrison and the rest of the damage vanished. Only
//! aircraft: a ground shot aims at a unit, and a city a melee unit can walk into must not shrink
//! under its own side's guns. The cap is the same as for an empty city: one population per
//! strike, so a city falls no faster than if it had stood empty. Capitals are not spared, as for
//! an empty city: its walls, its health and its garrison all fell first. A strike that kills the
//! garrison still earns its XP; the population lost is reported apart (`overkill`).

use super::{hostile, is_military};
use crate::events::Event;
use crate::hex::Hex;
use crate::state::GameState;
use crate::types::*;
use std::collections::BTreeMap;

/// Population one bombarding hit kills.
pub const POPULATION_PER_HIT: i32 = 1;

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

/// Kill the population the stage's bombarding hits took; a city that loses its last population
/// is destroyed. `spilled` holds the air strikes that outlasted a fallen city's defenders this
/// stage (rules 145): they count only where no defender is left standing on the tile. Runs after
/// the stage's Battle events and deaths, so the events still name the city.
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
        let lost = ((count + over) * POPULATION_PER_HIT).min(c.population.max(0));
        c.last_attacked_turn = Some(state.turn);
        if lost <= 0 {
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
            population_left: left.max(0),
            overkill: (over * POPULATION_PER_HIT).min(lost),
        });
        if left <= 0 {
            destroy_city(state, city, by, events);
        } else {
            super::cities::settle_territory(state, city, events);
        }
    }
}

/// Blow up `city` (its last population was killed by `by`'s bombardment): the city, its tiles'
/// improvements and its based aircraft are gone, as in a raze, and nothing is carried off.
fn destroy_city(state: &mut GameState, city: CityId, by: PlayerId, events: &mut Vec<Event>) {
    let Some(victim) = state.cities.get(&city) else {
        return;
    };
    let (from, at, original_capital) = (victim.owner, victim.pos, victim.original_capital);
    let prize = crate::objectives::prize_city(victim);
    let walled = crate::objectives::walled_for_capture(state, victim, by);
    super::air::lose_city_aircraft(state, city, events);
    state.cities.remove(&city);
    for t in state.map.tiles.iter_mut().filter(|t| t.city == Some(city)) {
        t.city = None;
        t.owner = None;
        t.improved = false;
        t.terrain_improvement = None;
        t.pillaged = false;
        t.landmark = None;
    }
    events.push(Event::CityRazed {
        city,
        from,
        by,
        at,
        original_capital,
        sack_gold: None,
        camp: None,
        ordered: false,
        bombed: true,
        prize,
        walled,
    });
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
