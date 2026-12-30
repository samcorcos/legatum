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
//! movement without a replacement. A city taken back for
//! a friend goes home at once there too (`freed_for`). One retaken by the civ it was taken from carries no record.
//!
//! The same condition freezes the city itself (`city_freeze`): no Production progress and no
//! purchases or hires until Peace with that civ or its elimination. Food, Gold, Science and
//! growth are untouched (unlike capture resistance, which zeroes every yield).

use crate::events::{Event, GuardExit};
use crate::hex::Hex;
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

/// Only a military death on the tile triggers a return. A city may already be empty
/// (for example after the fall of Constantinople or an upkeep disband). Snapshot the
/// candidates before transfers can move civilians or emit more destruction events.
pub(super) fn return_unrelieved(state: &mut GameState, events: &mut Vec<Event>) {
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
    for (city, _, to, _) in fallen {
        give_back(state, city, to, None, events);
    }
}

/// Whom `captor` frees `city` for by taking it (Limited wars only): the captor's teammate or ally
/// it was taken from, alive and still at War with the holder. The resolver, forecasts and views
/// all ask this, so it is the gate for all of #4135. A captor merely at Peace with that empire
/// captures the city as before, and `limited_wars::settle` returns it at the end of the turn.
pub fn freed_for(state: &GameState, city: &City, captor: PlayerId) -> Option<PlayerId> {
    let home = city_freeze(state, city).filter(|_| crate::limited_wars::enabled(state))?;
    (captor != home && (state.same_team(captor, home) || state.allied(captor, home)))
        .then_some(home)
}

/// `city` goes back to `home` whole: no sack, resistance, lost people or reward. `by` is the
/// empire whose army walked in to free it, and stays as a guard (`make_way`); None when the
/// occupying garrison fell and nobody took its place.
pub(super) fn give_back(
    state: &mut GameState,
    city: CityId,
    home: PlayerId,
    by: Option<PlayerId>,
    events: &mut Vec<Event>,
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
    events.push(Event::CityLiberated {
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

/// Limited wars: whether `unit` guards `city` with its owner's own soldiers. Any other empire's
/// soldier in a city freed it (allied units can't stop in cities), so it shares the city's fights.
pub fn garrisons(state: &GameState, city: &City, unit: &Unit) -> bool {
    super::is_military(unit.kind)
        && (unit.owner == city.owner || crate::limited_wars::enabled(state))
}

/// The guards: soldiers of another team standing in a city, with that city.
fn guards(state: &GameState) -> Vec<(UnitId, CityId)> {
    if !crate::limited_wars::enabled(state) {
        return Vec::new();
    }
    state
        .units
        .values()
        .filter(|u| super::is_military(u.kind) && !u.owner.is_barbarian())
        .filter_map(|u| {
            let c = state.city_at(u.pos)?;
            (!state.same_team(u.owner, c.owner)).then_some((u.id, c.id))
        })
        .collect()
}

/// Whether `attacker` can fight the city but not the guard in it: they are at Peace, or it is a
/// barbarian and the guard is Celtic.
fn shielded_from(state: &GameState, guard: UnitId, city: CityId, attacker: PlayerId) -> bool {
    let guard = state.units[&guard].owner;
    super::hostile(state, attacker, state.cities[&city].owner)
        && (!super::hostile(state, attacker, guard)
            || (attacker.is_barbarian() && super::barbarians::spares(state, guard)))
}

/// `guard` leaves `city` for the nearest free tile it may stand on, keeping any orders to march.
/// With no such tile anywhere it is disbanded, so the city can always fall.
fn step_out(
    state: &mut GameState,
    guard: UnitId,
    city: CityId,
    why: GuardExit,
    events: &mut Vec<Event>,
) {
    let goto = state.units[&guard].goto;
    let to = crate::buy_city::nearest_outside(state, guard);
    report_exit(state, guard, city, to, why, events);
    match to {
        Some(to) => {
            crate::buy_city::put(state, guard, to, events);
            state.units.get_mut(&guard).expect("guard").goto = goto.filter(|g| *g != to);
        }
        None => super::battle::destroy_unit(state, guard, events),
    }
}

fn report_exit(
    state: &GameState,
    guard: UnitId,
    city: CityId,
    to: Option<Hex>,
    why: GuardExit,
    events: &mut Vec<Event>,
) {
    let (u, c) = (&state.units[&guard], &state.cities[&city]);
    events.push(Event::GuardLeft {
        unit: guard,
        owner: u.owner,
        unit_kind: u.kind,
        city,
        city_owner: c.owner,
        to,
        why,
    });
}

/// The ranged phase: a guard steps aside before the first shot at its city by an empire that may
/// not shoot the guard. `shots` are this turn's legal ones.
pub(super) fn step_aside_from_shots(
    state: &mut GameState,
    shots: &[(PlayerId, Hex)],
    events: &mut Vec<Event>,
) {
    for (guard, city) in guards(state) {
        let at = state.cities[&city].pos;
        if shots
            .iter()
            .any(|(p, target)| *target == at && shielded_from(state, guard, city, *p))
        {
            step_out(state, guard, city, GuardExit::Attacked, events);
        }
    }
}

/// Each movement round, before anyone steps. The guard keeps the city until its player moves it,
/// except that it steps aside for an assault by an empire it may not fight, and changes places
/// with a soldier of the city's team that steps in from the next tile.
pub(super) fn make_way(
    state: &mut GameState,
    stopped: &mut std::collections::BTreeSet<UnitId>,
    events: &mut Vec<Event>,
) {
    for (guard, city) in guards(state) {
        let at = state.cities[&city].pos;
        // Everyone stepping onto the city's tile this round.
        let entering: Vec<(UnitId, i32)> = state
            .units
            .values()
            .filter(|u| {
                u.goto == Some(at)
                    && u.pos.distance(at) == 1
                    && u.path.first().is_none_or(|h| *h == at)
                    && super::is_military(u.kind)
                    && !stopped.contains(&u.id)
                    && state.unit_in_open_land(u)
            })
            .filter_map(|u| {
                let cost = state.unit_edge_cost(u, u.pos, at)?;
                super::movement::can_step(u.moves_left, state.unit_moves_of(u), cost)
                    .then_some((u.id, cost))
            })
            .collect();
        if entering
            .iter()
            .any(|(u, _)| shielded_from(state, guard, city, state.units[u].owner))
        {
            step_out(state, guard, city, GuardExit::Attacked, events);
            continue;
        }
        // A guard on its way out needs no relief.
        if state.units[&guard].goto.is_some() {
            continue;
        }
        let owner = state.cities[&city].owner;
        for (relief, cost) in entering {
            if !state.same_team(state.units[&relief].owner, owner) {
                continue;
            }
            let outside = state.units[&relief].pos;
            if let Some(why) = relief_blocker(state, relief, at, true) {
                stopped.insert(relief);
                events.push(Event::MoveBlocked {
                    unit: relief,
                    owner: state.units[&relief].owner,
                    at: outside,
                    toward: at,
                    reason: why,
                });
                continue;
            }
            report_exit(
                state,
                guard,
                city,
                Some(outside),
                GuardExit::Relieved,
                events,
            );
            crate::buy_city::put(state, guard, outside, events);
            let left = state.units[&relief].moves_left - cost;
            crate::buy_city::put(state, relief, at, events);
            let u = state.units.get_mut(&relief).expect("relief");
            u.moves_left = left.max(0);
            u.acted = true;
            break;
        }
    }
}

/// Why `relief` cannot change places with the guard in the city at `to`; None if it can, or if
/// nobody guards that city for its team. `now` also counts who stands on its tile, which can
/// still change before it moves.
pub(super) fn relief_blocker(
    state: &GameState,
    relief: UnitId,
    to: Hex,
    now: bool,
) -> Option<String> {
    let r = &state.units[&relief];
    if r.pos.distance(to) != 1 || !super::is_military(r.kind) {
        return None;
    }
    let (guard, city) = guards(state)
        .into_iter()
        .find(|(_, c)| state.cities[c].pos == to)?;
    if !state.same_team(state.cities[&city].owner, r.owner) {
        return None;
    }
    let g = &state.units[&guard];
    let crowd = now
        && state
            .units_at(r.pos)
            .any(|u| u.id != relief && !state.same_team(u.owner, g.owner));
    if !crowd && crate::buy_city::may_stand(state, g, r.pos) {
        return None;
    }
    Some(format!(
        "{}'s {} guards {} and can't change places with this unit here{}",
        state.player(g.owner).name,
        crate::data::unit_name_for(state.made_by(g), g.kind),
        state.cities[&city].name,
        if crowd {
            ": the tile is shared"
        } else {
            ". Enter from another tile"
        },
    ))
}

/// End of turn, after diplomacy: only allies may stand in each other's cities, so a guard whose
/// Alliance is over leaves for the nearest land open to it. A Settler taken with a city never
/// stays there: allied units can't stop in cities.
pub(super) fn leave_foreign_cities(state: &mut GameState, events: &mut Vec<Event>) {
    if !crate::limited_wars::enabled(state) {
        return;
    }
    for (guard, city) in guards(state) {
        if !state.allied(state.units[&guard].owner, state.cities[&city].owner) {
            step_out(state, guard, city, GuardExit::AllianceEnded, events);
        }
    }
    let civilians: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| !super::is_military(u.kind))
        .filter(|u| {
            state
                .city_at(u.pos)
                .is_some_and(|c| !state.same_team(c.owner, u.owner))
        })
        .map(|u| u.id)
        .collect();
    for id in civilians {
        if let Some(to) = crate::buy_city::nearest_outside(state, id) {
            crate::buy_city::put(state, id, to, events);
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
/// city it frees or retakes, as in `battle::capture_city`, or a Byzantine capital, whose fall
/// settles it the same turn). For the views and forecasts.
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
        && !crate::buy_city::falls_with(state, city)
        && city
            .occupied_from
            .is_none_or(|prev| state.team_of(me) != state.team_of(prev)))
    .then(|| crate::limited_wars::legal_owner(state, city))
    .filter(|legal| *legal == city.owner || state.at_war(me, *legal))
}
