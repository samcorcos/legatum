//! Occupation lock (user proposal 2026-11-09; a rule in every game since rules 31).
//!
//! The lock belongs to the city. `battle::capture_city` records the civ the city was taken from
//! (`City::occupied_from`). A military unit inside a city its owner captured cannot leave it or
//! shoot out of it while its owner is at war with that civ; Peace, or that civ's elimination,
//! releases it. The unit can only fortify, heal, and defend itself. Peace or the civ's elimination
//! also clears the record for good (`clear_released`): a later war with that civ neither locks nor
//! freezes the city (user, 2026-11-11). A locked unit is held automatically (`hold_locked_units`):
//! it is never in the order cycle, because nothing it could be asked is a move or attack. If it
//! dies, a replacement can move in and becomes locked. Only in Limited Wars (Beta) does the city return after
//! movement without a replacement. A city retaken by the civ (or team) it was taken from carries no record.
//!
//! The same condition freezes the city itself (`city_freeze`): no Production progress and no
//! purchases or hires until Peace with that civ or its elimination. Food, Gold, Science and
//! growth are untouched (unlike capture resistance, which zeroes every yield).

use crate::state::{City, GameState, Unit};
use crate::types::{PlayerId, StandingOrder, UnitId};

/// The city that holds `unit` and the civ it was taken from, while the lock applies.
pub fn lock<'a>(state: &'a GameState, unit: &Unit) -> Option<(&'a City, PlayerId)> {
    if !super::is_military(unit.kind) {
        return None;
    }
    let city = state.city_at(unit.pos).filter(|c| c.owner == unit.owner)?;
    let from = city.occupied_from?;
    (state.player(from).alive && state.at_war(unit.owner, from)).then_some((city, from))
}

/// Only a military death on the tile triggers a return. A city may already be empty
/// (for example after the fall of Constantinople or an upkeep disband). Snapshot the
/// candidates before transfers can move civilians or emit more destruction events.
pub(super) fn return_unrelieved(state: &mut GameState, events: &mut Vec<crate::Event>) {
    use crate::Event;
    if !crate::limited_wars::enabled(state) {
        return;
    }
    let mut fallen = std::collections::BTreeSet::new();
    for event in events.iter() {
        if let Event::UnitDestroyed {
            at,
            owner,
            unit_kind,
            ..
        } = event
            && super::is_military(*unit_kind)
            && let Some(c) = state.city_at(*at)
            && c.owner == *owner
            && crate::limited_wars::is_occupied(state, c)
            && let Some(to) = city_freeze(state, c)
            && !crate::provinces::city_garrisoned(state, c)
        {
            fallen.insert((c.id, c.owner, to, c.pos));
        }
    }
    for (city, from, to, at) in fallen {
        crate::limited_wars::note_hangar(state, city, to);
        super::air::lose_city_aircraft(state, city, events);
        crate::limited_wars::send_home(state, city, events).expect("occupied city");
        let slight = crate::data::never_walls(
            state.setup.rule_experiments.faction_rules_off,
            state.player(to).faction,
        );
        let c = state.cities.get_mut(&city).expect("returned city");
        c.walls_breached_by = None;
        if slight {
            super::battle::destroy_walls(c);
        }
        events.push(Event::CityLiberated { city, from, to, at });
    }
}

/// End of turn, after diplomacy has resolved: drop the record on every city whose owner is not at
/// war with the recorded civ, or whose recorded civ is dead. Runs every turn boundary, so a Peace
/// is always seen before any later declaration can take effect. A fresh capture is at war, so it
/// is never cleared the turn it is set.
pub fn clear_released(state: &mut GameState) {
    let released: Vec<_> = state
        .cities
        .values()
        .filter(|c| {
            c.occupied_from
                .is_some_and(|from| !(state.player(from).alive && state.at_war(c.owner, from)))
        })
        .map(|c| c.id)
        .collect();
    for id in released {
        state.cities.get_mut(&id).expect("city").occupied_from = None;
    }
}

/// End of turn: every locked unit is put on `Sleep` (fortify) and leaves the order cycle, so the
/// lock never shows up as a decision (user, 2026-11-11: "they're just automatically fortified";
/// 2026-11-29: locked units hold civilians at bay and cannot shoot out, even if ranged). Any
/// existing `AutoFire` is downgraded to `Sleep`; a unit already healing keeps `Heal`. A route or
/// attack target left over from before the capture is dropped.
pub fn hold_locked_units(state: &mut GameState) {
    let locked: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| lock(state, u).is_some())
        .map(|u| u.id)
        .collect();
    for id in locked {
        let u = state.units.get_mut(&id).expect("locked unit");
        if u.standing_order.is_none() || u.standing_order == Some(StandingOrder::AutoFire) {
            u.standing_order = Some(StandingOrder::Sleep);
        }
        u.goto = None;
        u.path.clear();
        u.path_stop_on_block = false;
        u.attack_target = None;
        u.needs_orders = false;
    }
}

/// The army that burned down the city it occupied at `at` is free again, and asks for orders.
pub(super) fn release_garrison(state: &mut GameState, at: crate::Hex, owner: PlayerId) {
    for u in state.units.values_mut() {
        if u.pos == at
            && u.owner == owner
            && super::is_military(u.kind)
            && u.standing_order == Some(StandingOrder::Sleep)
        {
            u.standing_order = None;
            u.needs_orders = true;
        }
    }
}

/// The civ whose war freezes `city`'s Production, purchases and hires.
pub fn city_freeze(state: &GameState, city: &City) -> Option<PlayerId> {
    let from = city.occupied_from?;
    (state.player(from).alive && state.at_war(city.owner, from)).then_some(from)
}

/// How long a freeze or lock against `from` lasts: "until Peace with the Mongols".
pub fn until_peace(state: &GameState, from: PlayerId) -> String {
    let name = crate::data::faction_name(state.player(from).faction);
    let the = if crate::diplomacy::plural_people(name) {
        "the "
    } else {
        ""
    };
    format!("until Peace with {the}{name}")
}

/// How long the unit in `city` is held: razing the city frees it too.
fn held_until(state: &GameState, city: &City, from: PlayerId) -> String {
    let peace = until_peace(state, from);
    if city.razing {
        format!("{peace}, or until {} is destroyed", city.name)
    } else {
        peace
    }
}

/// The refusal for a purchase or hire in a frozen city.
pub fn city_refusal(state: &GameState, city: &City) -> Option<String> {
    city_freeze(state, city).map(|from| {
        format!(
            "Occupied: {} builds and buys nothing {}",
            city.name,
            until_peace(state, from)
        )
    })
}

/// The refusal for an order that would take a locked unit out of its city.
pub fn refusal(state: &GameState, unit: &Unit) -> Option<String> {
    lock(state, unit).map(|(city, from)| {
        format!(
            "{} is garrisoning {} and cannot leave {}",
            crate::data::unit_name_for(state.made_by(unit), unit.kind),
            city.name,
            held_until(state, city, from)
        )
    })
}

/// The refusal for a ranged attack or auto-fire order by a locked unit.
pub fn ranged_refusal(state: &GameState, unit: &Unit) -> Option<String> {
    lock(state, unit).map(|(city, from)| {
        format!(
            "{} is garrisoning {}: no shooting {}",
            crate::data::unit_name_for(state.made_by(unit), unit.kind),
            city.name,
            held_until(state, city, from)
        )
    })
}

/// The civ a military unit of `me` would be locked against by ending a move in `city`: its own
/// captured city at war with the recorded civ, or a hostile city it would capture (by its legal
/// owner in the limited wars beta, and none unless at War with that empire; none for a
/// city its own team is retaking, as in `battle::capture_city`, or a Byzantine capital, whose fall
/// settles it the same turn). For the views and forecasts.
pub fn entering_lock(state: &GameState, me: PlayerId, city: &City) -> Option<PlayerId> {
    if city.owner == me {
        let from = city.occupied_from?;
        return (state.player(from).alive && state.at_war(me, from)).then_some(from);
    }
    (!city.owner.is_barbarian()
        && state.at_war(me, city.owner)
        && !crate::buy_city::falls_with(state, city)
        && city
            .occupied_from
            .is_none_or(|prev| state.team_of(me) != state.team_of(prev)))
    .then(|| crate::limited_wars::legal_owner(state, city))
    .filter(|legal| *legal == city.owner || state.at_war(me, *legal))
}
