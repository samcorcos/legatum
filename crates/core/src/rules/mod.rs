//! Simultaneous turn resolution (see plans/first-playable.md for the fixed phase order).
//!
//! `resolve_turn` runs the phases in order. Unit phases live in [`units`] (orders, ruins,
//! founding conflicts, elimination, healing), [`battle`] (combat, ranged phase, city capture)
//! and [`movement`] (simultaneous intent resolution); city, research and border phases live in
//! [`cities`].

use crate::data;
use crate::events::Event;
use crate::hex::Hex;
use crate::orders::{Order, OrderError};
use crate::scoring;
use crate::state::GameState;
use crate::types::{CityId, Faction, PlayerId, TeamId, UnitId, UnitKind};
use crate::visibility;
use std::collections::{BTreeMap, BTreeSet};

pub mod actions;
#[cfg(test)]
mod after_combat_tests;
pub mod air;
#[cfg(test)]
mod air_promotion_tests;
pub mod barbarians;
pub mod battle;
pub mod battle_record;
pub mod bombard;
pub mod cities;
pub mod city_names;
#[cfg(test)]
mod foreign_orders_tests;
pub mod gifts;
pub mod movement;
pub mod occupation;
#[cfg(test)]
mod occupation_tests;
pub mod promotion;
pub mod siege;
pub mod units;

/// Hostility is separate from permanent team identity.
pub fn hostile(state: &GameState, a: PlayerId, b: PlayerId) -> bool {
    state.at_war(a, b)
}

/// Whether `other` is a threat to `observer`: hostile, except that barbarians threaten nothing
/// of the Celts (`barbarians::spares`). Everything automatic or advisory on `observer`'s behalf
/// (a walled city's shot, a sleeper's wake-up, alarms and warnings) asks this, never `hostile`.
/// Orders that attack are `hostile`: the Celts may still fight barbarians when they choose to.
pub fn is_threat(state: &GameState, observer: PlayerId, other: PlayerId) -> bool {
    hostile(state, observer, other)
        && !(other.is_barbarian() && barbarians::spares(state, observer))
}

/// An armed unit on the map: aircraft are armed but based in hangars, never a garrison, a target
/// on a tile or a defender (`rules::air`).
pub fn is_military(kind: UnitKind) -> bool {
    data::unit_stats(kind).military && !data::is_aircraft(kind)
}

/// Where a one-off Gold reward goes for an empire that uses no Gold (the Inca, rules 144): the
/// same amount as Food, one Food per Gold, into its city nearest
/// `at` (ties to the lowest city id). `None` for any other empire, a zero reward, or no city.
pub fn gold_as_food_target(
    state: &GameState,
    player: PlayerId,
    at: Hex,
    gold: i32,
) -> Option<crate::events::FoodReward> {
    food_target(state, player, at, gold, |_| true)
}

fn food_target(
    state: &GameState,
    player: PlayerId,
    at: Hex,
    gold: i32,
    eligible: impl Fn(&crate::state::City) -> bool,
) -> Option<crate::events::FoodReward> {
    if gold <= 0
        || !data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(player).faction,
        )
    {
        return None;
    }
    let city = crate::limited_wars::owned_cities(state, player)
        .filter(|c| eligible(c))
        .min_by_key(|c| (c.pos.distance(at), c.id))?;
    Some(crate::events::FoodReward {
        city: Some(city.id),
        food: gold,
    })
}

/// Pay a `gold_as_food_target` reward into its city's Food store.
pub fn credit_food_reward(state: &mut GameState, reward: crate::events::FoodReward) {
    if let Some(c) = reward.city.and_then(|id| state.cities.get_mut(&id)) {
        c.food_stored = crate::validation::add_stored(c.food_stored, reward.food);
    }
}

/// Teams that `team`'s valid surprise War declarations put at War at the start of turn resolution
/// (before ranged fire and movement): each valid surprise target plus the direct defensive allies
/// that [`crate::diplomacy::DiplomacyState::declare_wars`] joins immediately against `team`.
/// Delayed declarations (such as Alliance breaches) and optional offensive calls are excluded.
fn surprise_war_teams(state: &GameState, team: TeamId, declared: &BTreeSet<TeamId>) -> Vec<TeamId> {
    let Some(diplomacy) = &state.diplomacy else {
        return Vec::new();
    };
    if state.finished {
        return Vec::new();
    }
    let alive = |t| state.team_alive(t);
    let mut at_war_now = BTreeSet::new();
    for &target in declared {
        if !diplomacy
            .relation(team, target)
            .is_some_and(|r| crate::diplomacy::surprise_war(r, state.turn))
        {
            continue;
        }
        at_war_now.insert(target);
        let (joins, _calls) = diplomacy.declare_wars(alive, team, target, false);
        for join in joins {
            if join.enemy == team {
                at_war_now.insert(join.team);
            }
        }
    }
    at_war_now.into_iter().collect()
}

pub(crate) struct PreCityUnitProjection {
    pub(crate) errors: Vec<OrderError>,
    pub(crate) diplomacy_errors: Vec<OrderError>,
    pub(crate) ranged_state: Option<GameState>,
    pub(crate) after_units: Option<GameState>,
    /// Units on the map validly ordered to disband: they leave after combat.
    pub(crate) disbanding: Vec<UnitId>,
}

/// Validate unit-phase orders and project the pre-city `GameState` (after valid aircraft disbands,
/// upgrades, and Siege purchases update treasury, unit roster, and strategic supply).
/// Shared by [`validate_orders`] and [`cities::projected_raze_lost_aircraft`]. `state` is `given`
/// carrying what the player's deals deliver (`deal_start`); proposals are checked against `given`,
/// by the rule resolution uses.
pub(crate) fn project_unit_orders_before_cities(
    given: &GameState,
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
) -> PreCityUnitProjection {
    let mut errors = Vec::new();
    let mut promoted = BTreeSet::new();
    let mut promoted_state: Option<GameState> = None;
    // Veteran promotions are free actions that resolve first in `apply_unit_orders`; validate
    // and project them before other unit orders so e.g. `SleepUnit { until_healed: true }` and
    // movement checks see the post-promotion perks (promotion healing already applied on level-up).
    for (index, order) in orders.iter().enumerate() {
        let Order::PromoteUnit { unit, perk } = order else {
            continue;
        };
        if let Err(message) = promotion::check_promote(state, player, *unit, *perk) {
            errors.push(OrderError { index, message });
        } else if !promoted.insert(*unit) {
            errors.push(OrderError {
                index,
                message: format!("Unit {} already has a promotion order this turn", unit.0),
            });
        } else {
            let proj = promoted_state.get_or_insert_with(|| state.clone());
            if let Some(u) = proj.units.get_mut(unit) {
                u.promotions.push(*perk);
            } else if let Some(a) = proj.aircraft.iter_mut().find(|a| a.id == *unit) {
                a.promotions.push(*perk);
            }
        }
    }
    let unit_state = promoted_state.as_ref().unwrap_or(state);
    let mut renamed = BTreeSet::new();
    for (index, order) in orders.iter().enumerate() {
        let Order::RenameUnit { unit, name } = order else {
            continue;
        };
        if let Err(message) = promotion::check_rename(unit_state, player, *unit, name) {
            errors.push(OrderError { index, message });
        } else if !renamed.insert(*unit) {
            errors.push(OrderError {
                index,
                message: format!("Unit {} already has a rename order this turn", unit.0),
            });
        }
    }
    let mut acted = BTreeSet::new();
    let mut vision = None;
    let mut views = units::OrderCheckViews::default();
    let diplomacy_errors = crate::diplomacy::validate_orders(given, player, orders);
    let mut gold = unit_state.player(player).gold;
    // An attack ordered with this turn's valid War declaration may target that team's land.
    let declared: BTreeSet<TeamId> =
        units::declared_wars(state, &BTreeMap::from([(player, orders)]))
            .into_iter()
            .filter_map(|(team, other)| (team == state.team_of(player)).then_some(other))
            .collect();
    // Resolution opens valid surprise wars — including direct defensive allies — before ranged
    // fire and movement. Validate ranged, pillage, air, and movement orders against that same
    // relationship snapshot without leaking projected wars into disband/upgrade/city state.
    let team = state.team_of(player);
    let at_war_now = surprise_war_teams(state, team, &declared);
    let mut ranged_state = None;
    if !at_war_now.is_empty() {
        let mut projected = unit_state.clone();
        if let Some(d) = &mut projected.diplomacy {
            for relation in &mut d.relations {
                if (relation.a == team && at_war_now.contains(&relation.b))
                    || (relation.b == team && at_war_now.contains(&relation.a))
                {
                    relation.state = crate::diplomacy::RelationState::War;
                }
            }
        }
        ranged_state = Some(projected);
    }
    // Upgrades, Siege, and disbands mutate a lazy projected state in exact list order, matching
    // `resolve_units` (including resources freed by earlier upgrades or removed Siege) so later
    // upgrades, purchases, and city builds see the exact resulting gold, supply, and unit forms.
    let mut projected: Option<GameState> = None;
    let mut disbanding = Vec::new();
    for (index, order) in orders.iter().enumerate() {
        if units::order_unit(order).is_none() {
            if let Some(plane) = air::mission_plane(order)
                && air::own_plane(unit_state, player, plane).is_ok()
            {
                acted.insert(plane);
            }
            continue;
        }
        let result = units::validate_unit_order(
            if matches!(order, Order::RangedAttack { .. } | Order::Pillage { .. }) {
                ranged_state.as_ref().unwrap_or(unit_state)
            } else {
                unit_state
            },
            player,
            order,
            &declared,
            &at_war_now,
            &mut acted,
            &mut gold,
            &mut projected,
            &mut vision,
            &mut views,
        );
        match (result, order) {
            (Err(message), _) => errors.push(OrderError { index, message }),
            (Ok(()), Order::DisbandUnit { unit }) => disbanding.push(*unit),
            _ => {}
        }
    }
    let after_units = projected;
    PreCityUnitProjection {
        errors,
        diplomacy_errors,
        ranged_state,
        after_units,
        disbanding,
    }
}

/// Check a player's orders without applying them or revealing unexplored terrain.
/// Movement validation uses the player's knowledge; resolution checks the actual map.
pub fn validate_orders(state: &GameState, player: PlayerId, orders: &[Order]) -> Vec<OrderError> {
    let known = (player.0 as usize) < state.players.len();
    if !known || !state.player(player).alive {
        let message = if known {
            "your empire has been eliminated"
        } else {
            "no such player"
        };
        return (0..orders.len())
            .map(|index| OrderError {
                index,
                message: message.into(),
            })
            .collect();
    }

    let carried = crate::deal_start::DealStart::planned(state, player);
    let (given, state) = (state, &*carried);
    let PreCityUnitProjection {
        mut errors,
        diplomacy_errors,
        ranged_state,
        after_units,
        ..
    } = project_unit_orders_before_cities(given, state, player, orders);
    // The city check also projects the state after the valid unit and city orders, which aircraft
    // upgrades (paid later, in the ranged phase) spend from.
    let (city_errors, after_cities, evacuated) = cities::validate_city_orders_with_evacuations(
        after_units.as_ref().unwrap_or(state),
        player,
        orders,
    );
    errors.extend(city_errors);
    errors.extend(actions::validate_actions(state, player, orders));
    errors.extend(gifts::validate_gifts(state, player, orders));
    // A city offer is paid after the turn's purchases, so it sees the Gold they leave.
    errors.extend(crate::buy_city::validate_orders(
        &after_cities,
        player,
        orders,
    ));
    // An air strike resolves in the same ranged phase, so it sees the same surprise wars.
    let (air_errors, after_upgrades) = air::validate_orders_with_evacuations(
        ranged_state.as_ref().unwrap_or(state),
        player,
        orders,
        after_cities,
        &evacuated,
    );
    errors.extend(air_errors);
    // An aircraft upgrade takes its materials before the market sells any.
    let refused = errors.iter().chain(&diplomacy_errors).map(|e| e.index);
    let market_errors =
        crate::market::validate_orders(state, &after_upgrades, player, orders, &refused.collect());
    errors.extend(market_errors);
    errors.extend(diplomacy_errors);
    if orders
        .iter()
        .any(|o| matches!(o, Order::SetCampaign { .. }))
    {
        errors.extend(crate::campaigns::edited(&crate::player_view(given, player), orders).1);
    }
    if orders.iter().any(|o| matches!(o, Order::SetWarGoal { .. })) {
        errors.extend(crate::war_goals::current(&crate::player_view(given, player), orders).1);
    }
    for (index, o) in orders.iter().enumerate() {
        if matches!(
            o,
            Order::CampaignReport { .. } | Order::WarGoalReport { .. }
        ) {
            errors.push(OrderError {
                index,
                message: "Only the host can resolve campaigns".into(),
            });
        }
    }
    errors.sort_by_key(|e| e.index);
    errors
}

/// Orders from players that exist and are alive, in player-id order.
fn live_orders<'a>(
    state: &GameState,
    orders: &'a BTreeMap<PlayerId, Vec<Order>>,
) -> BTreeMap<PlayerId, &'a [Order]> {
    orders
        .iter()
        .filter(|(p, _)| (p.0 as usize) < state.players.len() && state.player(**p).alive)
        .map(|(p, os)| (*p, os.as_slice()))
        .collect()
}

/// Phases 1 (unit part) to 3: reset, unit orders, ranged attacks, movement and combat.
/// City orders are applied by the caller between unit orders and ranged attacks.
fn unit_phases_before_cities(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> units::UnitPlan {
    units::reset_turn(state);
    units::apply_unit_orders(state, orders, events)
}

/// Units bought this turn (`Order::BuyItem`, ids from `first_new` on) that appeared beside
/// their city because its garrison held the tile, with that city: they back it up this turn
/// (`movement::resolve_movement_with_standby`). Only melee-capable land military units: a
/// ranged unit supports a city only when it is ordered in. Trained units appear after combat (phase 6), so only purchases arrive in time.
fn bought_standby(state: &GameState, first_new: u32) -> BTreeMap<UnitId, CityId> {
    state
        .units
        .values()
        .filter(|u| {
            u.id.0 >= first_new
                && is_military(u.kind)
                && data::attacks_in_melee(u.kind)
                && state.city_at(u.pos).is_none()
        })
        .filter_map(|u| {
            state
                .cities
                .values()
                .find(|c| {
                    c.owner == u.owner
                        && c.last_purchase_turn == Some(state.turn)
                        && c.pos.distance(u.pos) == 1
                })
                .map(|c| (u.id, c.id))
        })
        .collect()
}

/// Resolve one turn from every player's orders. Invalid orders are skipped (and reported as
/// events), never fatal. Returns the next state and the turn report.
pub fn resolve_turn(
    state: &GameState,
    orders: &BTreeMap<PlayerId, Vec<Order>>,
) -> (GameState, Vec<Event>) {
    let (next, events, _) = resolve_turn_with_upkeep(state, orders);
    (next, events)
}

/// [`resolve_turn`], also returning the Gold each empire was charged for its Alliances this turn
/// (only those charged), for the simulator's telemetry.
pub fn resolve_turn_with_upkeep(
    state: &GameState,
    orders: &BTreeMap<PlayerId, Vec<Order>>,
) -> (GameState, Vec<Event>, BTreeMap<PlayerId, i32>) {
    if state.turn >= u32::MAX - crate::validation::COUNTER_HEADROOM
        || state.next_unit_id >= u32::MAX - crate::validation::COUNTER_HEADROOM
        || state.next_city_id >= u32::MAX - crate::validation::COUNTER_HEADROOM
    {
        return (state.clone(), Vec::new(), BTreeMap::new());
    }
    let mut s = state.clone();
    let mut events = Vec::new();
    if s.finished {
        return (s, events, BTreeMap::new());
    }
    let held_before = scoring::Holders::of(state);
    let turn_start: crate::flat_map::FlatMap<UnitId, Hex> =
        state.units.values().map(|u| (u.id, u.pos)).collect();
    // A landmark already in starting sight pays through this first turn's visible report.
    crate::wonders::discover(&mut s, &mut events);
    // A coalition pact that is due launches now: its members' declarations join their orders.
    let orders = live_orders(&s, orders);
    if s.setup.rule_experiments.campaigns {
        for (&p, os) in &orders {
            if let Some(Order::CampaignReport { groups }) = os
                .iter()
                .rev()
                .find(|o| matches!(o, Order::CampaignReport { .. }))
            {
                s.player_mut(p).campaigns.clone_from(groups);
            }
            if let Some(Order::WarGoalReport { goal }) = os
                .iter()
                .rev()
                .find(|o| matches!(o, Order::WarGoalReport { .. }))
            {
                s.player_mut(p).war_goal.clone_from(goal);
            }
        }
    }
    let launched = crate::diplomacy::pact::launch(&mut s, &orders, &mut events);
    let orders = launched.as_ref().map_or(orders, |o| live_orders(&s, o));

    visibility::remember_threats(&mut s);
    let resource_sources = crate::resources::source_counts(&s);
    // 0. Surprise wars at plain Peace begin now, before ranged fire and movement (G20).
    let surprise = crate::diplomacy::declare_surprise_wars(&mut s, &orders, &mut events);
    // 1. Orders (barbarians choose their moves from the same start-of-turn state).
    let barbarian = barbarians::plan_turn(&mut s, &mut events);
    let mut plan = unit_phases_before_cities(&mut s, &orders, &mut events);
    plan.ranged.extend(barbarian.shots);
    plan.pillage.extend(barbarian.pillage);
    let mut sleeping_threats = units::sleeping_threats(&s);
    // A surprise declaration makes an already-visible army a new threat: its units are not in
    // the baseline, so they wake sleepers in the first movement round.
    for (id, contacts) in &mut sleeping_threats {
        let team = s.team_of(s.units[id].owner);
        contacts.retain(|enemy| {
            let other = s.team_of(s.units[enemy].owner);
            !surprise.contains(&crate::diplomacy::pair(team, other))
        });
    }
    // Same-turn bids on one tile are tried in their line of succession, not by empire id.
    let first_bought_unit = s.next_unit_id;
    let mut evacuated: BTreeSet<(PlayerId, UnitId)> = BTreeSet::new();
    match cities::defer_contested_tile_buys(&s, &orders) {
        None => {
            for (p, os) in &orders {
                cities::apply_city_orders_with_evacuations(
                    &mut s,
                    state,
                    *p,
                    os,
                    &mut evacuated,
                    &mut events,
                );
            }
        }
        Some((kept, deferred)) => {
            for (p, os) in &kept {
                cities::apply_city_orders_with_evacuations(
                    &mut s,
                    state,
                    *p,
                    os,
                    &mut evacuated,
                    &mut events,
                );
            }
            for lost in deferred {
                cities::settle_deferred_tile_buy(&mut s, state, lost, &mut evacuated, &mut events);
            }
        }
    }
    let standby = bought_standby(&s, first_bought_unit);
    for (p, os) in &orders {
        actions::apply_actions(&mut s, *p, os, &mut events);
    }
    // Reserve Gold for city purchases before gifts and upkeep so a validated purchase forecast
    // holds even under negative net income; transfer and seller payout settle after diplomacy.
    let reserved_city_buys = crate::buy_city::reserve_orders(state, &mut s, &orders, &mut events);
    // 2. Ranged attacks.
    let held = air::resolve_ranged_phase_with_evacuations(
        &mut s,
        &orders,
        std::mem::take(&mut plan.ranged),
        &evacuated,
        &mut events,
    );
    let sales = crate::market::take_sales(state, &mut s, &orders, &mut events);
    // 3-4. Movement rounds with combat (held shots at fallen cities fire at whoever enters).
    let initial_public_dirty = s.turn == 1
        || orders.values().any(|os| {
            os.iter().any(|o| {
                matches!(
                    o,
                    Order::BuyTile { .. } | Order::Raze { .. } | Order::Action { .. }
                )
            })
        });
    let byzantine_capitals = crate::buy_city::capitals(&s);
    movement::resolve_movement_with_standby_dirty(
        &mut s,
        &plan.automation_paths,
        &plan.awaiting_war,
        &mut sleeping_threats,
        Some(movement::TurnStart::Flat(&turn_start)),
        held,
        &standby,
        true,
        initial_public_dirty,
        &mut events,
    );
    occupation::return_unrelieved(&mut s, &mut events);
    barbarians::clear_camps(&mut s, &mut events);
    // 4.5. Pillaging: surviving raiders pillage their tile before cities/supply resolve.
    units::resolve_pillage(&mut s, &plan.pillage, &mut events);
    // 4.6. The fall of Constantinople, once every army stands where it ends the turn: a town
    // entered this turn is its captor's, and no Settler can found a city for a fallen Byzantium.
    crate::buy_city::collapse(&mut s, &byzantine_capitals, &mut events);
    // 5. Found cities.
    for settler in units::found_city_candidates(&s, &plan.found, &mut events) {
        let owner = s.units[&settler].owner;
        if let Err(reason) = cities::found_city(&mut s, settler, &mut events) {
            let founder = if s.player(owner).faction == Faction::Rome
                && s.units[&settler].kind != UnitKind::Settler
            {
                "Roman founder"
            } else {
                "Settler"
            };
            events.push(Event::OrderFailed {
                player: owner,
                reason: format!("{founder} {} could not found a city: {reason}", settler.0),
            });
        }
    }
    // Successful founding consumes the settler. A surviving, still-owned settler in this
    // plan received an OrderFailed, whether from site validation or a simultaneous clash.
    // Remember only the attempted location, not any information about the hidden cause.
    for (player, settler) in &plan.found {
        if let Some(unit) = s.units.get(settler).filter(|u| u.owner == *player) {
            let pos = unit.pos;
            s.player_mut(*player).failed_city_sites.insert(pos);
        }
    }
    units::check_elimination(&mut s, &mut events);
    // What a player gives up leaves only after combat, so it cannot be used to dodge a loss.
    units::leave_disbanded(&mut s, &plan.disband, &mut events);
    gifts::apply_gifts(&mut s, &orders, &mut events);
    units::heal_and_fortify(&mut s);
    if s.setup.rule_experiments.campaigns {
        for p in &mut s.players {
            for g in &mut p.campaigns {
                g.recovering.clear();
            }
        }
    }
    units::wake_healed(&mut s, &mut events);
    units::finish_automation(&mut s, &plan);
    // 6-10. Cities (including city healing), gold and upkeep, research, borders.
    let cities::CityPhase {
        production,
        alliance_upkeep,
    } = cities::process_cities_recorded(&mut s, &mut events);
    cities::process_research(&mut s, state, &mut events);
    // Empires entering the same era this turn: the first is drawn, not the lowest id.
    crate::eras::draw_same_turn_firsts(&mut s, &mut events);
    cities::process_borders(&mut s, &mut events);
    crate::roads::extend(&mut s, &mut events);
    crate::roads::extend_roadworks_after_production(&mut s, &events);
    crate::resources::announce(&resource_sources, &s, &mut events);
    let need_seen_mid = units::has_sleeping_units(&s);
    let seen_mid = visibility::update_explored_and_seen(&mut s, need_seen_mid, true);
    crate::wonders::discover(&mut s, &mut events);
    units::wake_threatened_sleepers_with_sight(
        &mut s,
        &mut sleeping_threats,
        seen_mid.as_ref(),
        &mut events,
    );
    // 10.5. Byzantine city purchases and gradual razing settle before scoring:
    // - `boundary_war_pairs` evaluates the authoritative diplomacy boundary result so any
    //   same-turn War declaration or accepted Call to Arms vetoes reserved purchases, though
    //   `diplomacy::resolve_boundary` itself only runs below.
    // - Legal purchases transfer ownership and clear `city.razing`, cancelling that turn's tick.
    // - `cities::process_razing` ticks remaining razing cities before `scoring` evaluates final
    //   capitals, wonders, and goal holdings.
    // Snapshot pre-sale state only when a city purchase is pending, so diplomacy funding gates
    // (breach cost, deal Gold/GPT/resources) are identical in both `boundary_war_pairs` and
    // `diplomacy::resolve_boundary` (a city sale can never fund a breach war or paid alliance
    // that should veto it).
    let had_city_buys = !reserved_city_buys.is_empty();
    let pre_sale = had_city_buys.then(|| s.clone());
    let boundary_wars = match &pre_sale {
        Some(snap) => crate::diplomacy::boundary_war_pairs(state, snap, &orders),
        None => BTreeSet::new(),
    };
    crate::buy_city::settle_orders(&mut s, reserved_city_buys, &boundary_wars, &mut events);
    let raze_outcome = cities::process_razing(&mut s, &mut events);
    if raze_outcome.destroyed {
        units::check_elimination(&mut s, &mut events);
    }
    // 11. Diplomacy, then settlements, then stockpiles, then scoring: a treaty moves cities, so
    // victory is judged once, after them, and coalition dissolution sees final VP standings.
    let sight_shares = |st: &GameState| -> Vec<(crate::TeamId, crate::TeamId)> {
        st.diplomacy
            .as_ref()
            .map(|d| {
                d.relations
                    .iter()
                    .filter(|r| crate::diplomacy::shares_sight(r))
                    .map(|r| (r.a, r.b))
                    .collect()
            })
            .unwrap_or_default()
    };
    let sight_before = sight_shares(&s);
    let dealt = crate::concessions::Dealt::before(&s);
    crate::diplomacy::resolve_boundary(state, &mut s, &orders, pre_sale.as_ref(), &mut events);
    let settled = crate::limited_wars::settle(state, &mut s, &mut events);
    crate::market::settle(&mut s, &sales, &mut events);
    crate::stockpile::collect(&mut s, &dealt, &mut events);
    scoring::update(&mut s, &mut events, &held_before);
    crate::diplomacy::pact::finalize(&mut s, &mut events);
    // Sync standing regular Walls after both research (era advances) and late ownership transfers
    // (city purchases), so the newly returned planning view and the next turn's combat both see
    // the owner's current era tier immediately.
    let walls_changed = cities::scale_walls_to_era(&mut s);
    // Before sight is settled: an attack reveal shows where its attacker ended the turn.
    occupation::leave_foreign_cities(&mut s, &mut events);
    // An attack reveal lasts one planning turn.
    visibility::settle_attack_reveals(&mut s, true);
    // Newly allied sight must enter observation memory before its sources can disappear.
    // update_explored records borrowed tiles without awarding native exploration credit.
    let need_seen_end = units::has_sleeping_units(&s);
    let public_end_dirty =
        had_city_buys || raze_outcome.ticked || raze_outcome.destroyed || walls_changed || settled;
    let sight_changed = sight_before != sight_shares(&s);
    let seen_end = if public_end_dirty || sight_changed {
        let seen = visibility::update_explored_and_seen_incremental(
            &mut s,
            need_seen_end,
            public_end_dirty,
            seen_mid.as_ref(),
        );
        crate::wonders::discover(&mut s, &mut events);
        seen
    } else {
        seen_mid
    };
    // A declaration makes an already-visible peaceful army a new threat. Reuse the
    // movement baseline so re-slept units still accept enemies they already knew.
    units::wake_threatened_sleepers_with_sight(
        &mut s,
        &mut sleeping_threats,
        seen_end.as_ref(),
        &mut events,
    );
    barbarians::end_of_turn(state, &mut s, &mut events);
    crate::diplomacy::prune_grown_over(&mut s);
    // Peace and expanding borders can strand units; no displacement, but old fortification
    // cannot remain active in territory where fortifying is forbidden, and a heal order
    // that can no longer heal where the unit stands ends immediately.
    let closed: Vec<_> = s
        .units
        .values()
        .filter(|u| !s.unit_in_open_land(u))
        .map(|u| u.id)
        .collect();
    for id in closed {
        s.units.get_mut(&id).expect("unit").fortify = 0;
    }
    units::wake_unhealable(&mut s, &mut events);
    occupation::clear_released(&mut s);
    occupation::hold_locked_units(&mut s);
    crate::provinces::reconcile(&mut s, &mut events);
    crate::provinces::schedule(&mut s, None, &mut events);
    battle_record::record(&mut s, &events);
    remember_air_contacts(state, &mut s, &events);
    if s.setup.rule_experiments.campaigns {
        for event in &events {
            // When Byzantium falls there is no Peace: the planner says the city was taken.
            if let Event::WarSettled {
                ceded,
                returned,
                fallen: None,
                ..
            } = event
            {
                crate::campaigns::settled(
                    &mut s,
                    ceded,
                    "The city was ceded under the Peace terms.",
                );
                crate::campaigns::settled(&mut s, returned, "The city returned to its owner.");
            }
            if let Event::CityRazed { city, from, by, .. } = *event {
                let before = state.cities.get(&city);
                let legal = before.map(|c| crate::limited_wars::legal_owner(state, c));
                let holder = before.map(|c| c.owner);
                let parties = [Some(from), Some(by), legal, holder];
                crate::campaigns::destroyed(&mut s, city, &parties);
            }
            if let Event::CityCaptured { city, to, .. } = *event
                && let Some(c) = s.cities.get(&city)
                && c.owner != to
                && state.cities.get(&city).is_some_and(|before| {
                    before.owner != c.owner && before.occupied_from == Some(c.owner)
                })
                && let Some(g) = s
                    .player_mut(to)
                    .campaigns
                    .iter_mut()
                    .find(|g| g.city == city && g.stopped.is_none())
            {
                g.stopped = Some("City liberated.".into());
            }
        }
    }
    crate::history::record(state, &mut s, &events, &production);
    s.turn = s.turn.checked_add(1).expect("turn has headroom");
    (s, events, alliance_upkeep)
}

/// Resolve a tactical arena turn using the game's unit phases, without economy, research,
/// borders, diplomacy updates, or victory scoring. The caller supplies an already hostile
/// state and owns its tactical end condition. This is useful for short combat studies; every
/// attack and move still runs through the ordinary order and battle resolvers.
pub fn resolve_tactical_turn(
    state: &GameState,
    orders: &BTreeMap<crate::PlayerId, Vec<Order>>,
) -> (GameState, Vec<Event>) {
    let mut s = state.clone();
    let mut events = Vec::new();
    if s.turn < u32::MAX - crate::validation::COUNTER_HEADROOM {
        tactical_phases(&mut s, orders, true, &mut events);
        battle_record::record(&mut s, &events);
        remember_air_contacts(state, &mut s, &events);
        s.turn += 1;
    }
    (s, events)
}

/// [`resolve_tactical_turn`] in place, for a playout read only for its units, cities and map,
/// which end the same. Nothing `visibility::update_explored` records (explored tiles, tile memory,
/// threats, air and first contacts, barbarians' memory) is updated, nor battle records. Over
/// several turns this is safe only where no rule needs them, as in the joint-tactics arena (every
/// tile explored, no barbarians, all at war).
pub fn play_tactical_turn(state: &mut GameState, orders: &BTreeMap<crate::PlayerId, Vec<Order>>) {
    if state.turn < u32::MAX - crate::validation::COUNTER_HEADROOM {
        tactical_phases(state, orders, false, &mut Vec::new());
        state.turn += 1;
    }
}

fn tactical_phases(
    s: &mut GameState,
    orders: &BTreeMap<crate::PlayerId, Vec<Order>>,
    remember: bool,
    events: &mut Vec<Event>,
) {
    let turn_start: crate::flat_map::FlatMap<UnitId, Hex> =
        s.units.values().map(|u| (u.id, u.pos)).collect();
    let orders = live_orders(s, orders);
    let mut plan = unit_phases_before_cities(s, &orders, events);
    let mut sleeping_threats = units::sleeping_threats(s);
    let held = air::resolve_ranged_phase(s, &orders, std::mem::take(&mut plan.ranged), events);
    let byzantine_capitals = crate::buy_city::capitals(s);
    movement::resolve_movement_with_standby_dirty(
        s,
        &plan.automation_paths,
        &plan.awaiting_war,
        &mut sleeping_threats,
        Some(movement::TurnStart::Flat(&turn_start)),
        held,
        &BTreeMap::new(),
        remember,
        remember,
        events,
    );
    occupation::return_unrelieved(s, events);
    if !plan.pillage.is_empty() {
        units::resolve_pillage(s, &plan.pillage, events);
    }
    crate::buy_city::collapse(s, &byzantine_capitals, events);
    if !plan.found.is_empty() {
        let _ = units::found_city_candidates(s, &plan.found, events);
    }
    units::leave_disbanded(s, &plan.disband, events);
    units::heal_and_fortify(s);
    units::wake_healed(s, events);
    units::finish_automation(s, &plan);
    visibility::settle_attack_reveals(s, remember);
}

/// Keep only aircraft facts in a battle report visible to a participating or sighted team.
/// Rival hangars, technology and battles outside sight remain private.
fn remember_air_contacts(before: &GameState, after: &mut GameState, events: &[Event]) {
    let mut sights = BTreeMap::new();
    for event in events {
        let Event::Battle {
            attacker_owner,
            defender,
            at,
            air_strike,
            ..
        } = event
        else {
            continue;
        };
        let defender_owner = match defender {
            crate::events::Defender::Unit { owner, .. }
            | crate::events::Defender::City { owner, .. } => *owner,
        };
        let defending_air = match defender {
            crate::events::Defender::Unit {
                owner, unit_kind, ..
            } if data::is_aircraft(*unit_kind) => Some((*owner, *unit_kind)),
            _ => None,
        };
        if !air_strike && defending_air.is_none() {
            continue;
        }
        // Battle reports reach the participants and any team that saw the battle tile before
        // or after resolution. Use that same visibility boundary for remembered air facts.
        let observers: Vec<_> = after
            .players
            .iter()
            .filter(|p| {
                p.team == before.team_of(*attacker_owner)
                    || p.team == before.team_of(defender_owner)
                    || before.map.index(*at).is_some_and(|i| {
                        let (start, end) = sights.entry(p.team).or_insert_with(|| {
                            (
                                visibility::visible_tiles(before, p.team),
                                visibility::visible_tiles(after, p.team),
                            )
                        });
                        start.get(i) || end.get(i)
                    })
            })
            .map(|p| p.id)
            .collect();
        for observer in observers {
            if *air_strike {
                // The public Battle report identifies an air strike, but not a rival striker's
                // kind when its hangar is hidden. Do not turn a private roster read into intel.
                remember_air_contact(after, observer, *attacker_owner, None, before.turn, None);
            }
            if let Some((owner, kind)) = defending_air {
                remember_air_contact(after, observer, owner, Some(kind), before.turn, None);
            }
        }
    }
}

pub(crate) fn remember_air_contact(
    state: &mut GameState,
    observer: PlayerId,
    owner: PlayerId,
    kind: Option<UnitKind>,
    turn: u32,
    city: Option<crate::CityId>,
) {
    if state.same_team(observer, owner) {
        return;
    }
    let team = state.team_of(observer);
    let recipients: Vec<_> = state
        .players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| p.id)
        .collect();
    for id in recipients {
        let contacts = state.air_contacts.entry(id).or_default();
        if let Some(contact) = contacts
            .iter_mut()
            .find(|c| c.owner == owner && c.kind == kind)
        {
            if city.is_some() || contact.turn < turn {
                contact.city = city;
            }
            contact.turn = turn;
        } else {
            contacts.push(crate::state::AirContact {
                owner,
                kind,
                turn,
                city,
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::hex::Hex;
    use crate::state::{City, GameSetup, Map, PlayerSetup};
    use crate::types::*;

    /// An all-grassland game with one AI empire per (faction, team) and no units or cities.
    /// Every foreign team starts at War, as the tactical tests expect.
    pub fn war_game(seed: u64, width: i32, height: i32, seats: &[(Faction, u8)]) -> GameState {
        let setup = GameSetup {
            seed,
            width,
            height,
            players: seats
                .iter()
                .enumerate()
                .map(|(i, &(faction, team))| PlayerSetup {
                    name: format!("P{i}"),
                    faction,
                    team: TeamId(team),
                    is_human: false,
                    difficulty: crate::AiDifficulty::Normal,
                    search: false,
                    experimental: false,
                })
                .collect(),
            turn_limit: Some(150),
            legacy_all_war: false,
            ai_alliances: false,
            barbarians: false,
            rule_experiments: Default::default(),
            deals: false,
            industry: false,
        };
        let mut state =
            crate::game::blank_game(&setup, Map::new(width, height, Terrain::Grassland));
        for relation in &mut state.diplomacy.as_mut().unwrap().relations {
            relation.state = crate::diplomacy::RelationState::War;
        }
        state
    }

    /// A small `war_game` with a Swiss empire on each of the given teams.
    pub fn game(teams: &[u8]) -> GameState {
        let seats: Vec<_> = teams.iter().map(|t| (Faction::Switzerland, *t)).collect();
        war_game(7, 12, 10, &seats)
    }

    pub fn hex(col: i32, row: i32) -> Hex {
        Hex::from_offset(col, row)
    }

    /// Gives `player` every technology of the eras before `era`, so `era` is their current era
    /// and its techs pass the research gate (`eras::researchable`).
    pub fn know_eras_before(s: &mut GameState, player: PlayerId, era: u8) {
        s.player_mut(player).techs.extend(
            TechId::ALL
                .into_iter()
                .filter(|t| crate::eras::era_of_tech(*t) < era),
        );
    }

    /// Everyone at Peace and met, with one road through every city. An empire without one founds it.
    pub fn join_by_road(s: &mut GameState) {
        let d = s.diplomacy.as_mut().unwrap();
        d.contacts = None;
        for r in &mut d.relations {
            r.state = crate::diplomacy::RelationState::Peace;
        }
        for p in 0..s.players.len() as u8 {
            if s.cities_of(PlayerId(p)).next().is_none() {
                let free = |h: &Hex| s.map.get(*h).unwrap().owner.is_none();
                let at = s.map.hexes().find(free).expect("room for a city");
                city(s, p, at, 1);
            }
        }
        let cities: Vec<Hex> = s.cities.values().map(|c| c.pos).collect();
        crate::roads::connect(&mut s.map, cities[0], &cities[1..]);
    }

    /// `cities::process_research` at the prices of `s` itself.
    pub fn process_research(s: &mut GameState, events: &mut Vec<Event>) {
        let start = s.clone();
        cities::process_research(s, &start, events);
    }

    pub fn set_terrain(s: &mut GameState, h: Hex, t: Terrain) {
        s.map.get_mut(h).unwrap().terrain = t;
    }

    pub fn unit(s: &mut GameState, owner: u8, kind: UnitKind, at: Hex) -> UnitId {
        crate::game::spawn_unit(s, PlayerId(owner), kind, at)
    }

    /// Fills `player`'s stockpiles with exactly `held` and nothing else.
    pub fn stock(s: &mut GameState, player: PlayerId, held: &[(crate::industry::SupplyKind, i32)]) {
        s.player_mut(player).stock = held.iter().copied().filter(|(_, n)| *n > 0).collect();
    }

    /// What `player`'s stockpile of `kind` gains or loses at the end of this turn.
    pub fn income(s: &GameState, player: PlayerId, kind: crate::industry::SupplyKind) -> i32 {
        crate::stockpile::income(s, player)
            .get(&kind)
            .map_or(0, |row| row.total)
    }

    pub fn goto(s: &mut GameState, u: UnitId, to: Hex) {
        s.units.get_mut(&u).unwrap().goto = Some(to);
    }

    /// A size-1 city with nothing stored, built or damaged. It isn't on any map yet.
    pub fn bare_city(id: CityId, owner: PlayerId, pos: Hex, capital: bool) -> City {
        City {
            last_attacked_turn: None,
            id,
            owner,
            founder: owner,
            name: format!("City {}", id.0),
            pos,
            population: 1,
            food_stored: 0,
            production_stored: 0,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_banked: Vec::new(),
            production_queue_notified: Default::default(),
            last_purchase_turn: None,
            buildings: Default::default(),
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            hp: data::CITY_HP,
            grown_tiles: Vec::new(),
            tiles_claimed: 0,
            is_capital: capital,
            original_capital: capital,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            governor_pick: None,
            forge_declined: false,
        }
    }

    /// Insert a city directly, owning its radius-1 tiles.
    pub fn city(s: &mut GameState, owner: u8, at: Hex, pop: i32) -> CityId {
        let id = s.alloc_city_id();
        let first = !s.cities.values().any(|c| c.founder == PlayerId(owner));
        s.cities.insert(
            id,
            City {
                population: pop,
                food_stored: 5,
                production_stored: 7,
                ..bare_city(id, PlayerId(owner), at, first)
            },
        );
        for h in at.within(1) {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(PlayerId(owner));
                t.city = Some(id);
            }
        }
        id
    }

    /// `captor` takes `city` and keeps it in a Peace: theirs by law, still in resistance.
    pub fn annex(s: &mut GameState, city: CityId, captor: PlayerId) {
        super::battle::capture_city(s, city, captor, &mut Vec::new());
        s.cities.get_mut(&city).expect("kept").occupied_from = None;
    }

    /// A city with Walls: only walled cities fire (city strike).
    pub fn walled_city(s: &mut GameState, owner: u8, at: Hex, pop: i32) -> CityId {
        let id = city(s, owner, at, pop);
        s.cities
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        id
    }

    /// The shots and the movement of one turn, before anyone heals.
    fn fights(
        state: &GameState,
        orders: &BTreeMap<PlayerId, Vec<Order>>,
    ) -> (GameState, Vec<Event>, units::UnitPlan) {
        let mut s = state.clone();
        let mut events = Vec::new();
        let turn_start: BTreeMap<UnitId, Hex> =
            state.units.values().map(|u| (u.id, u.pos)).collect();
        let orders = live_orders(&s, orders);
        let plan = unit_phases_before_cities(&mut s, &orders, &mut events);
        let mut sleeping_threats = units::sleeping_threats(&s);
        let held = air::resolve_ranged_phase(&mut s, &orders, plan.ranged.clone(), &mut events);
        movement::resolve_movement_with_paths(
            &mut s,
            &plan.automation_paths,
            &plan.awaiting_war,
            &mut sleeping_threats,
            Some(&turn_start),
            held,
            &mut events,
        );
        (s, events, plan)
    }

    /// The turn's fights without its healing: what a forecast of them is about.
    pub fn resolve_fights(state: &GameState, orders: &BTreeMap<PlayerId, Vec<Order>>) -> GameState {
        fights(state, orders).0
    }

    /// Every unit phase of `resolve_turn`, skipping the city/research/border/scoring calls
    /// (owned by rules-cities) and founding (only conflict filtering runs). Elimination is
    /// skipped too, so test empires need no cities; it is tested directly.
    pub fn resolve_units(
        state: &GameState,
        orders: &BTreeMap<PlayerId, Vec<Order>>,
    ) -> (GameState, Vec<Event>) {
        let (mut s, mut events, plan) = fights(state, orders);
        occupation::return_unrelieved(&mut s, &mut events);
        let _ = units::found_city_candidates(&s, &plan.found, &mut events);
        units::leave_disbanded(&mut s, &plan.disband, &mut events);
        units::heal_and_fortify(&mut s);
        units::wake_healed(&mut s, &mut events);
        units::finish_automation(&mut s, &plan);
        battle_record::record(&mut s, &events);
        s.turn += 1;
        (s, events)
    }

    pub fn no_orders() -> BTreeMap<PlayerId, Vec<Order>> {
        BTreeMap::new()
    }

    pub fn orders(p: u8, os: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
        let mut m = BTreeMap::new();
        m.insert(PlayerId(p), os);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::types::*;

    #[test]
    fn tactical_turn_matches_full_turn_unit_phases() {
        let mut s = game(&[0, 1]);
        let attacker = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let _defender = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        // Keep both empires alive in the full resolver, which also processes elimination.
        crate::rules::test_support::city(&mut s, 0, hex(1, 1), 1);
        crate::rules::test_support::city(&mut s, 1, hex(10, 8), 1);
        let os = orders(
            0,
            vec![Order::MoveUnit {
                unit: attacker,
                to: hex(5, 4),
            }],
        );
        let (tactical, tactical_events) = resolve_tactical_turn(&s, &os);
        let (full, full_events) = resolve_turn(&s, &os);
        assert_eq!(tactical.units, full.units);
        let battles = |events: Vec<Event>| {
            events
                .into_iter()
                .filter(|e| matches!(e, Event::Battle { .. }))
                .collect::<Vec<_>>()
        };
        assert_eq!(battles(tactical_events), battles(full_events));
    }

    #[test]
    fn tactical_turn_matches_full_turn_city_assault() {
        let mut s = game(&[0, 1]);
        let city = walled_city(&mut s, 1, hex(5, 5), 3);
        unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
        let siege = unit(&mut s, 0, UnitKind::Archer, hex(3, 5));
        crate::rules::test_support::city(&mut s, 0, hex(1, 1), 1);
        let os = orders(
            0,
            vec![
                Order::RangedAttack {
                    unit: siege,
                    target: hex(5, 5),
                },
                Order::MoveUnit {
                    unit: spearman,
                    to: hex(5, 5),
                },
            ],
        );
        let (tactical, tactical_events) = resolve_tactical_turn(&s, &os);
        let (full, full_events) = resolve_turn(&s, &os);
        let mut played = s.clone();
        play_tactical_turn(&mut played, &os);
        assert_eq!(full.units[&siege].attack_revealed_at, Some(hex(3, 5)));
        assert_eq!(
            played.units[&siege].attack_revealed_at,
            Some(hex(3, 5)),
            "a playout keeps the sight for the next turn too"
        );
        assert_eq!(tactical.units, full.units);
        assert_eq!(tactical.cities[&city].hp, full.cities[&city].hp);
        let battles = |events: Vec<Event>| {
            events
                .into_iter()
                .filter(|e| matches!(e, Event::Battle { .. }))
                .collect::<Vec<_>>()
        };
        assert_eq!(battles(tactical_events), battles(full_events));
    }

    fn errors(s: &GameState, p: u8, os: &[Order]) -> Vec<(usize, String)> {
        validate_orders(s, PlayerId(p), os)
            .into_iter()
            .map(|e| (e.index, e.message))
            .collect()
    }

    #[test]
    fn validate_accepts_good_unit_orders() {
        let mut s = game(&[0, 1]);
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let settler = unit(&mut s, 0, UnitKind::Settler, hex(3, 3));
        let scout = unit(&mut s, 0, UnitKind::Scout, hex(6, 6));
        let os = vec![
            Order::MoveUnit {
                unit: spearman,
                to: hex(8, 2),
            },
            Order::FoundCity { unit: settler },
            Order::SkipUnit { unit: scout },
        ];
        assert!(errors(&s, 0, &os).is_empty());
    }

    #[test]
    fn move_validation_does_not_reveal_unknown_terrain_or_connectivity() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Athens;
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(1, 4));
        let target = hex(9, 4);
        let order = Order::MoveUnit {
            unit: spearman,
            to: target,
        };
        let original_view = crate::player_view(&s, PlayerId(0));
        assert_eq!(original_view.tile(target).unwrap().terrain, None);
        for terrain in [Terrain::Grassland, Terrain::Ocean, Terrain::Mountains] {
            set_terrain(&mut s, target, terrain);
            assert_eq!(crate::player_view(&s, PlayerId(0)), original_view);
            assert!(errors(&s, 0, std::slice::from_ref(&order)).is_empty());
            if terrain != Terrain::Grassland {
                let (_, events) = resolve_turn(&s, &orders(0, vec![order.clone()]));
                let reasons: Vec<_> = events
                    .iter()
                    .filter_map(|event| match event {
                        Event::OrderFailed {
                            player: PlayerId(0),
                            reason,
                        } => Some(reason.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(reasons, [format!("Move of unit {} failed", spearman.0)]);
            }
        }

        set_terrain(&mut s, target, Terrain::Grassland);
        // Even a known destination must not disclose a wall in unexplored territory.
        let index = s.map.index(target).unwrap();
        s.player_mut(PlayerId(0)).explored.set(index);
        let original_view = crate::player_view(&s, PlayerId(0));
        for row in 0..s.map.height {
            set_terrain(&mut s, hex(6, row), Terrain::Mountains);
        }
        assert_eq!(crate::player_view(&s, PlayerId(0)), original_view);
        assert!(errors(&s, 0, std::slice::from_ref(&order)).is_empty());
        let (_, events) = resolve_turn(&s, &orders(0, vec![order.clone()]));
        assert!(events.contains(&Event::OrderFailed {
            player: PlayerId(0),
            reason: format!("Move of unit {} failed", spearman.0),
        }));

        // Once the wall is known, its connectivity is legitimate validation feedback.
        for row in 0..s.map.height {
            let index = s.map.index(hex(6, row)).unwrap();
            s.player_mut(PlayerId(0)).explored.set(index);
        }
        assert!(errors(&s, 0, &[order])[0].1.contains("reach"));
    }

    #[test]
    fn validate_rejects_bad_unit_orders() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Athens;
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let enemy = unit(&mut s, 1, UnitKind::Spearman, hex(9, 8));
        let archer = unit(&mut s, 0, UnitKind::Archer, hex(5, 5));
        set_terrain(&mut s, hex(10, 2), Terrain::Mountains);
        // Wall off the corner (11, 0) with mountains.
        for h in hex(11, 0).neighbors() {
            if s.map.contains(h) {
                set_terrain(&mut s, h, Terrain::Mountains);
            }
        }
        let os = vec![
            Order::MoveUnit {
                unit: enemy,
                to: hex(8, 8),
            }, // 0: not ours
            Order::MoveUnit {
                unit: UnitId(999),
                to: hex(1, 1),
            }, // 1: missing
            Order::MoveUnit {
                unit: spearman,
                to: hex(40, 40),
            }, // 2: off map
            Order::SkipUnit { unit: spearman }, // 3: second action for soldier
            Order::FoundCity { unit: archer },  // 4: not a settler
        ];
        let e = errors(&s, 0, &os);
        assert_eq!(
            e.iter().map(|x| x.0).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4]
        );
        assert!(e[3].1.contains("one"), "{}", e[3].1);

        let s2 = s.clone();
        let mut s3 = s.clone();
        let other = unit(&mut s3, 0, UnitKind::Spearman, hex(3, 3));
        // Terrain/connectivity errors are available only for known tiles.
        for index in 0..s3.map.len() {
            s3.player_mut(PlayerId(0)).explored.set(index);
        }
        let e = errors(
            &s3,
            0,
            &[
                Order::MoveUnit {
                    unit: spearman,
                    to: hex(10, 2),
                }, // impassable
                Order::MoveUnit {
                    unit: other,
                    to: hex(11, 0),
                }, // unreachable
            ],
        );
        assert_eq!(e.len(), 2);
        assert!(e[0].1.contains("impassable"), "{}", e[0].1);
        assert!(e[1].1.contains("reach"), "{}", e[1].1);

        // Ranged: non-ranged unit, out of range, no enemy there.
        let e = errors(
            &s2,
            0,
            &[
                Order::RangedAttack {
                    unit: spearman,
                    target: hex(3, 2),
                },
                Order::RangedAttack {
                    unit: archer,
                    target: hex(9, 8),
                },
            ],
        );
        assert_eq!(e.len(), 2);
        let mut s4 = s2.clone();
        let _friend = unit(&mut s4, 0, UnitKind::Spearman, hex(6, 5));
        let e = errors(
            &s4,
            0,
            &[Order::RangedAttack {
                unit: archer,
                target: hex(6, 5),
            }],
        );
        assert_eq!(e.len(), 1, "cannot shoot a friendly tile");
        let _foe = unit(&mut s4, 1, UnitKind::Spearman, hex(7, 5));
        assert!(
            errors(
                &s4,
                0,
                &[Order::RangedAttack {
                    unit: archer,
                    target: hex(7, 5)
                }]
            )
            .is_empty()
        );
    }

    #[test]
    fn validate_upgrade_rules() {
        let mut s = game(&[0, 1]);
        let spearman = unit(&mut s, 0, UnitKind::Phalangite, hex(2, 2));
        let scout = unit(&mut s, 0, UnitKind::Scout, hex(2, 3));
        let up = |u| vec![Order::UpgradeUnit { unit: u }];
        // No tech, no territory, no gold.
        let e = errors(&s, 0, &up(spearman));
        assert!(e[0].1.contains("Feudalism"), "{}", e[0].1);
        s.player_mut(PlayerId(0)).techs.insert(TechId::Feudalism);
        let e = errors(&s, 0, &up(spearman));
        assert!(e[0].1.contains("territory"), "{}", e[0].1);
        city(&mut s, 0, hex(2, 2), 1);
        let e = errors(&s, 0, &up(spearman));
        assert!(e[0].1.contains("Gold"), "{}", e[0].1);
        s.player_mut(PlayerId(0)).gold = 84;
        assert!(errors(&s, 0, &up(spearman)).is_empty());
        assert_eq!(errors(&s, 0, &up(scout)).len(), 1, "scouts cannot upgrade");
        // Running gold: two upgrades need 168.
        let second = unit(&mut s, 0, UnitKind::Phalangite, hex(3, 2));
        let e = errors(
            &s,
            0,
            &[
                Order::UpgradeUnit { unit: spearman },
                Order::UpgradeUnit { unit: second },
            ],
        );
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].0, 1);
    }

    #[test]
    fn validate_eliminated_player_rejects_everything() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Scout, hex(1, 1));
        s.player_mut(PlayerId(0)).alive = false;
        assert_eq!(errors(&s, 0, &[Order::SkipUnit { unit: u }]).len(), 1);
        assert_eq!(errors(&s, 9, &[Order::SkipUnit { unit: u }]).len(), 1);
    }

    #[test]
    fn finished_game_is_unchanged() {
        let mut s = game(&[0, 1]);
        s.finished = true;
        let (next, events) = resolve_turn(&s, &no_orders());
        assert_eq!(next, s);
        assert!(events.is_empty());
    }

    /// A busy skirmish: movement, meeting engagements, ranged fire, captures, ruins.
    fn skirmish() -> (GameState, BTreeMap<PlayerId, Vec<Order>>) {
        let mut s = game(&[0, 1, 2]);
        set_terrain(&mut s, hex(5, 5), Terrain::Hills);
        set_terrain(&mut s, hex(6, 4), Terrain::Forest);
        s.map.get_mut(hex(7, 7)).unwrap().ruin = true;
        city(&mut s, 2, hex(9, 2), 3);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 5));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(8, 5));
        let c = unit(&mut s, 2, UnitKind::Spearman, hex(5, 8));
        let r = unit(&mut s, 0, UnitKind::Archer, hex(3, 4));
        let st = unit(&mut s, 1, UnitKind::Settler, hex(7, 6));
        let sc = unit(&mut s, 2, UnitKind::Scout, hex(9, 7));
        let _g = unit(&mut s, 2, UnitKind::Spearman, hex(9, 2));
        for (u, to) in [
            (b, hex(2, 5)),
            (c, hex(5, 2)),
            (st, hex(1, 9)),
            (sc, hex(7, 7)),
        ] {
            goto(&mut s, u, to);
        }
        let mut orders = BTreeMap::new();
        orders.insert(
            PlayerId(0),
            vec![
                Order::MoveUnit {
                    unit: a,
                    to: hex(9, 2),
                },
                Order::SkipUnit { unit: r },
            ],
        );
        (s, orders)
    }

    #[test]
    fn unit_phases_are_deterministic() {
        let (s, orders) = skirmish();
        let run = |mut st: GameState| {
            let mut hashes = Vec::new();
            let mut all = Vec::new();
            for turn in 0..6 {
                let os = if turn == 0 {
                    orders.clone()
                } else {
                    no_orders()
                };
                let (next, ev) = resolve_units(&st, &os);
                hashes.push(next.hash());
                all.extend(ev);
                st = next;
            }
            (hashes, all)
        };
        let (h1, e1) = run(s.clone());
        let (h2, e2) = run(s);
        assert_eq!(h1, h2);
        assert_eq!(e1, e2);
        assert!(
            e1.iter().any(|e| matches!(e, Event::Battle { .. })),
            "the skirmish should involve combat"
        );
    }

    /// Full turn through rules-cities and scoring.
    #[test]
    fn full_turn_resolves_and_is_deterministic() {
        let (s, orders) = skirmish();
        let (a, ea) = resolve_turn(&s, &orders);
        let (b, eb) = resolve_turn(&s, &orders);
        assert_eq!(a.hash(), b.hash());
        assert_eq!(ea, eb);
        assert_eq!(a.turn, s.turn + 1);
    }

    /// Simple scripted orders for a real game: found on turn 1, then wander toward a
    /// seed-derived target (explores, meets enemies, fights).
    fn scripted_orders(s: &GameState) -> BTreeMap<PlayerId, Vec<Order>> {
        let mut out: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for u in s.units.values() {
            let os = out.entry(u.owner).or_default();
            if u.kind == UnitKind::Settler {
                os.push(Order::FoundCity { unit: u.id });
            } else if u.goto.is_none() {
                let mut rng =
                    crate::rng::Rng::derive(s.setup.seed, &[s.turn as u64, 99, u.id.0 as u64]);
                let target = crate::hex::Hex::from_offset(
                    rng.range(0, (s.map.width - 1) as i64) as i32,
                    rng.range(0, (s.map.height - 1) as i64) as i32,
                );
                if validate_orders(
                    s,
                    u.owner,
                    &[Order::MoveUnit {
                        unit: u.id,
                        to: target,
                    }],
                )
                .is_empty()
                {
                    os.push(Order::MoveUnit {
                        unit: u.id,
                        to: target,
                    });
                }
            }
        }
        for c in s.cities.values() {
            let os = out.entry(c.owner).or_default();
            if c.producing.is_none() {
                os.push(Order::SetProduction {
                    city: c.id,
                    item: ProductionItem::Unit {
                        unit: UnitKind::Spearman,
                    },
                });
            }
        }
        for (p, os) in out.iter_mut() {
            let bad: BTreeSet<usize> = validate_orders(s, *p, os)
                .into_iter()
                .map(|e| e.index)
                .collect();
            let kept: Vec<Order> = os
                .iter()
                .enumerate()
                .filter(|(i, _)| !bad.contains(i))
                .map(|(_, o)| o.clone())
                .collect();
            *os = kept;
        }
        out
    }

    #[test]
    fn full_games_run_deterministically() {
        let setup = crate::state::GameSetup::all_ai(11);
        let play = || {
            let mut s = crate::game::new_game(&setup);
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                r.state = crate::diplomacy::RelationState::War;
            }
            let mut hashes = Vec::new();
            let mut battles = 0;
            for _ in 0..40 {
                let os = scripted_orders(&s);
                let (next, events) = resolve_turn(&s, &os);
                battles += events
                    .iter()
                    .filter(|e| matches!(e, Event::Battle { .. }))
                    .count();
                // Invariant: at most one military and one civilian unit per tile, one team.
                let mut seen: BTreeMap<(crate::hex::Hex, bool), PlayerId> = BTreeMap::new();
                for u in next.units.values() {
                    let prev = seen.insert((u.pos, is_military(u.kind)), u.owner);
                    assert!(prev.is_none(), "two units of a class on {:?}", u.pos);
                }
                for u in next.units.values() {
                    for v in next.units_at(u.pos) {
                        assert!(
                            !hostile(&next, u.owner, v.owner),
                            "enemies share {:?}",
                            u.pos
                        );
                    }
                    assert!(next.unit_step_cost(u, u.pos).is_some());
                }
                hashes.push(next.hash());
                s = next;
            }
            (hashes, battles, s)
        };
        let (h1, b1, end) = play();
        let (h2, _, _) = play();
        assert_eq!(h1, h2);
        assert!(!end.cities.is_empty());
        assert!(b1 > 0, "40 turns of wandering should produce some combat");
    }

    #[test]
    #[ignore]
    fn bench_resolve_turn_120_turns() {
        let setup = crate::state::GameSetup::all_ai(11);
        let mut s = crate::game::new_game(&setup);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = crate::diplomacy::RelationState::War;
        }
        // Pre-compute scripted orders per turn? No, orders depend on state, so just time resolve_turn.
        let mut total_ns: u128 = 0;
        let mut late_ns: u128 = 0;
        let mut total_events: usize = 0;
        let mut combined_hash: u64 = 0xcbf29ce484222325;
        let turns = 120usize;
        for t in 0..turns {
            let os = scripted_orders(&s);
            let t0 = std::time::Instant::now();
            let (next, events) = resolve_turn(&s, &os);
            let dt = t0.elapsed().as_nanos();
            total_ns += dt;
            if t >= 40 {
                late_ns += dt;
            }
            total_events += events.len();
            combined_hash ^= next.hash();
            combined_hash = combined_hash.wrapping_mul(0x100000001b3);
            s = next;
        }
        let avg_ms = (total_ns as f64) / 1e6 / (turns as f64);
        let late_ms = (late_ns as f64) / 1e6 / ((turns - 40) as f64);
        eprintln!(
            "BENCH 6p Standard ({turns} turns): avg={avg_ms:.3} ms/turn, late(40..120)={late_ms:.3} ms/turn, units={}, cities={}, events={total_events}, final_hash={:#018x}, combined_hash={:#018x}",
            s.units.len(),
            s.cities.len(),
            s.hash(),
            combined_hash,
        );
    }
}
