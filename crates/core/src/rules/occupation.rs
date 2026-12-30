//! Occupation lock (user proposal 2026-11-09; a rule in every game since rules 31).
//!
//! The lock belongs to the city. `battle::capture_city` records the civ the city was taken from
//! (`City::occupied_from`). A military unit inside a city its owner captured cannot leave it or
//! shoot out of it while its owner is at war with that civ; Peace, or that civ's elimination,
//! releases it. The unit can only fortify, heal, and defend itself. Peace or the civ's elimination
//! also clears the record for good (`clear_released`): a later war with that civ neither locks nor
//! freezes the city (user, 2026-11-11). A locked unit is held automatically (`hold_locked_units`):
//! it is never in the order cycle, because nothing it could be asked is a move or attack. If it
//! dies, a replacement can move in and becomes locked. In Limited wars, without relief the city goes
//! back after movement. In every game a city taken back for a friend goes home (`freed_for`), and one
//! retaken by the civ it was taken from carries no record.
//!
//! The same condition freezes the city itself (`city_freeze`): no Production progress and no
//! purchases or hires until Peace with that civ or its elimination. Food, Gold, Science and
//! growth are untouched (unlike capture resistance, which zeroes every yield).

use crate::state::{City, GameState, Unit};
use crate::types::{CityId, PlayerId, StandingOrder, UnitId};

/// The city that holds `unit` and the civ it was taken from, while the lock applies.
pub fn lock<'a>(state: &'a GameState, unit: &Unit) -> Option<(&'a City, PlayerId)> {
    if !super::is_military(unit.kind) {
        return None;
    }
    let city = state.city_at(unit.pos).filter(|c| c.owner == unit.owner)?;
    let from = city.occupied_from?;
    (state.player(from).alive && state.at_war(unit.owner, from)).then_some((city, from))
}

/// Limited wars only (Sam, 2026-12-29). Only a military death on the tile triggers a return. A city may already be empty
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
            && let Some(to) = city_freeze(state, c)
            && !crate::provinces::city_garrisoned(state, c)
        {
            fallen.insert((c.id, c.owner, to, c.pos));
        }
    }
    for (city, _, to, _) in fallen {
        give_back(state, city, to, None, events);
    }
}

/// Whom `captor` frees `city` for by taking it: the living empire it was taken from, still at War
/// with the holder, when that is the captor's ally or teammate (in Limited wars, any other empire
/// the captor is not at War with). None for the captor's own lost city. The resolver, forecasts
/// and views all ask this.
pub fn freed_for(state: &GameState, city: &City, captor: PlayerId) -> Option<PlayerId> {
    let home = city_freeze(state, city)?;
    let friend = state.same_team(captor, home)
        || state.allied(captor, home)
        || (crate::limited_wars::enabled(state) && !state.at_war(captor, home));
    (friend && captor != home && !captor.is_barbarian()).then_some(home)
}

/// `city` goes back to `home` whole: no sack, resistance, lost people or reward. `by` is the
/// empire whose army walked in to free it, and stays as a guard (`dismiss_guards`); None when the
/// occupying garrison fell and nobody took its place.
pub(super) fn give_back(
    state: &mut GameState,
    city: CityId,
    home: PlayerId,
    by: Option<PlayerId>,
    events: &mut Vec<crate::Event>,
) {
    let (from, at) = (state.cities[&city].owner, state.cities[&city].pos);
    let victor = by.unwrap_or(home);
    crate::limited_wars::note_hangar(state, city, victor);
    super::air::lose_city_aircraft(state, city, events);
    if by.is_some() {
        super::battle::destroy_garrison(state, at, victor, events);
    }
    crate::limited_wars::send_home(state, city, by.is_some(), events).expect("occupied city");
    let slight = crate::data::never_walls(
        state.setup.rule_experiments.faction_rules_off,
        state.player(home).faction,
    );
    let c = state.cities.get_mut(&city).expect("returned city");
    c.walls_breached_by = None;
    if slight {
        super::battle::destroy_walls(c);
    }
    events.push(crate::Event::CityLiberated {
        city,
        from,
        to: home,
        at,
        by,
    });
    if by.is_some() {
        super::battle::end_orders_into_city(state, at, victor);
    }
}

/// End of turn, after diplomacy: a friend's unit guards the city it freed only while its owner is
/// at War with everyone the city's owner is at War with. Otherwise it steps outside, so no enemy
/// of the city ever finds its gates held by a unit it may not attack. A unit of the city's team
/// that waits beside it with orders to go in relieves the guard: they change places.
pub fn dismiss_guards(state: &mut GameState, events: &mut Vec<crate::Event>) {
    let guards: Vec<(UnitId, bool, Option<UnitId>)> = state
        .units
        .values()
        .filter(|u| !u.owner.is_barbarian())
        .filter_map(|u| {
            let c = state.cities.get(&state.map.get(u.pos)?.city?)?;
            if c.pos != u.pos || state.same_team(c.owner, u.owner) {
                return None;
            }
            let mut enemies = state
                .players
                .iter()
                .filter(|p| p.alive && state.at_war(p.id, c.owner))
                .peekable();
            // A civilian taken with the city never stays.
            let leaves = !super::is_military(u.kind)
                || enemies.peek().is_none()
                || enemies.any(|p| !state.at_war(p.id, u.owner));
            let relief = state
                .units
                .values()
                .find(|r| {
                    r.goto == Some(c.pos)
                        && r.pos.distance(c.pos) == 1
                        && super::is_military(r.kind)
                        && super::is_military(u.kind)
                        && state.same_team(r.owner, c.owner)
                })
                .map(|r| r.id);
            Some((u.id, leaves, relief))
        })
        .collect();
    for (guard, leaves, relief) in guards {
        if let Some(relief) = relief {
            let (gates, outside) = (state.units[&guard].pos, state.units[&relief].pos);
            crate::buy_city::put(state, guard, outside, events);
            crate::buy_city::put(state, relief, gates, events);
        } else if leaves {
            crate::buy_city::step_outside(state, guard, events);
        }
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
            until_peace(state, from)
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
            until_peace(state, from)
        )
    })
}

/// The civ a military unit of `me` would be locked against by ending a move in `city`: its own
/// captured city at war with the recorded civ, or a hostile city it would capture (by its legal
/// owner in the limited wars beta, and none unless at War with that empire; none for a
/// city it frees or retakes, as in `battle::capture_city`). For the views and forecasts.
pub fn entering_lock(state: &GameState, me: PlayerId, city: &City) -> Option<PlayerId> {
    if freed_for(state, city, me).is_some() {
        return None;
    }
    if city.owner == me {
        let from = city.occupied_from?;
        return (state.player(from).alive && state.at_war(me, from)).then_some(from);
    }
    (!city.owner.is_barbarian()
        && state.at_war(me, city.owner)
        && city
            .occupied_from
            .is_none_or(|prev| state.team_of(me) != state.team_of(prev)))
    .then(|| crate::limited_wars::legal_owner(state, city))
    .filter(|legal| *legal == city.owner || state.at_war(me, *legal))
}
