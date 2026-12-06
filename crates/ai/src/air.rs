//! The AI's air arm (era overhaul phase A2): when to base aircraft and where to strike.
//!
//! Aircraft are a hangar mechanic (`legatum_core::rules::air`): a Bomber strikes the best target
//! within eight hexes of its city every turn (no retaliation, so it always shoots when it can), and
//! the AI bases a Bomber where a war is within reach, plus a Fighter to cover its Bombers once it
//! has some. A Fighter either strikes (five hexes, units and cities) or stays on guard to intercept (one
//! order per aircraft): it guards while a rival at war that has reached the Flight era has a city
//! near enough for its Bombers to strike around this one, unless a strike is worth more than the
//! guard. Targets are scored by value: damage dealt in Production-equivalent HP (cost-weighted),
//! with a bonus for a kill and for chipping a city whose capture is in play; the forecast supplies
//! the numbers, so a Bomber prefers soft or dear targets over a wall of armour.

use legatum_core::objectives::Price;
use legatum_core::orders::Action;
use legatum_core::{AttackMode, Order, PlayerView, TechId, UnitKind, data, forecast_attack_mode};
use std::collections::BTreeMap;

mod coverage;

/// What a Fighter on guard is worth while an enemy Bomber could strike near its city, in the same
/// units as a strike's value (damage times the target's cost, per hundred).
const GUARD_VALUE: i32 = 120;

/// Whether an enemy Bomber could strike a tile an interceptor based at `city` covers: a rival at
/// war (not barbarians) in the Flight era or later with a city within its strike range plus this
/// city's interception radius. Rival hangars are hidden, so the era stands in for "has Bombers".
fn bombers_likely(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    fighter: UnitKind,
) -> bool {
    // `PlayerView::era_of` is zero-based; `data::era_index` is one-based.
    let flight = data::era_index(TechId::Flight) - 1;
    let air_power = data::era_index(TechId::AirPower) - 1;
    let jet_engines = data::era_index(TechId::JetEngines) - 1;
    view.cities.iter().any(|c| {
        let era = view.era_of(c.owner);
        // Before Air Power a rival's only aircraft is the short-ranged Biplane.
        let unlimited = era >= legatum_core::eras::LAST_ERA
            && data::has_unlimited_air_range(UnitKind::StealthBomber);
        let bomber_range = if era >= legatum_core::eras::LAST_ERA {
            data::unit_stats(UnitKind::StealthBomber).range
        } else if era >= jet_engines {
            data::JET_BOMBER_RANGE
        } else if era >= air_power {
            data::BOMBER_RANGE
        } else {
            data::BIPLANE_STRIKE_RANGE
        };
        c.owner != view.me
            && !c.owner.is_barbarian()
            && view.at_war(view.me, c.owner)
            && era >= flight
            && (unlimited
                || c.pos.distance(city.pos) <= bomber_range + data::fighter_guard_radius(fighter))
    })
}

/// Bomber and Fighter orders for this turn: one strike per Bomber at its best target in range,
/// and per Fighter a strike or none (on guard).
#[cfg(test)]
pub fn air_orders(view: &PlayerView, fighters_strike: bool) -> Vec<Order> {
    air_orders_with_commitments(view, fighters_strike, true, &[])
}

/// Plan air fire against HP still standing after the submitted ground volley and earlier planes.
#[cfg(test)]
pub fn air_orders_with_commitments(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
) -> Vec<Order> {
    air_orders_with_policy(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        0,
        false,
    )
}

#[cfg(test)]
pub(crate) fn air_orders_with_policy(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
) -> Vec<Order> {
    air_orders_with_prizes(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        defense,
        rebase,
        false,
    )
}

pub(crate) fn air_orders_with_prizes(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
    prize_guard: bool,
) -> Vec<Order> {
    let mut orders = Vec::new();
    let mut committed: BTreeMap<legatum_core::Hex, i32> = BTreeMap::new();
    if marginal_strikes {
        for order in ground_orders {
            if let Order::RangedAttack { unit, target } = order
                && let Some(f) = forecast_attack_mode(view, *unit, *target, AttackMode::Ranged)
            {
                *committed.entry(*target).or_default() += f.expected_damage_to_defender;
            }
        }
    }
    let mut gold_left = view.economy.gold - planned_gold_spent(view, ground_orders);
    let net_gold = crate::funding::projected_net_gold(view, ground_orders, 0);
    // Supply left after the ground and city orders; each upgrade below takes its share.
    let mut spare =
        (!view.supply.is_empty()).then(|| crate::supply::spare_after(view, ground_orders));
    let mut planes: Vec<_> = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me)
        .collect();
    // Upgrades resolve in aircraft id order, so they take spare supply in that order.
    planes.sort_by_key(|a| a.id);
    for plane in planes {
        if let Some((order, cost)) =
            hold_or_upgrade(view, plane, gold_left, net_gold, spare.as_mut())
        {
            gold_left -= cost;
            orders.push(order);
            continue;
        }
        let stats = data::unit_stats(plane.kind);
        if stats.ranged <= 0 || (data::is_fighter(plane.kind) && !fighters_strike) {
            continue;
        }
        let Some(city) = view.cities.iter().find(|c| c.id == plane.city) else {
            continue;
        };
        let mut best: Option<(i32, legatum_core::Hex, i32)> = None;
        let mut consider = |pos: legatum_core::Hex, worth: i32, hp: i32| {
            if !data::has_unlimited_air_range(plane.kind) && pos.distance(city.pos) > stats.range {
                return;
            }
            if let Some(f) = forecast_attack_mode(view, plane.id, pos, AttackMode::Ranged) {
                let remaining = if marginal_strikes {
                    (hp - committed.get(&pos).copied().unwrap_or_default()).max(0)
                } else {
                    hp
                };
                let damage = f.expected_damage_to_defender.min(remaining);
                let mut value = damage * worth / 100;
                if f.win_chance > 0 && (!marginal_strikes || (damage >= remaining && remaining > 0))
                {
                    value += f.win_chance as i32 * worth / 100;
                }
                if best.is_none_or(|(v, p, _)| (value, p) > (v, pos)) && value > 0 {
                    best = Some((value, pos, damage));
                }
            }
        };
        for u in view
            .units
            .iter()
            .filter(|u| u.military && view.at_war(view.me, u.owner) && !u.owner.is_barbarian())
            // A unit seen only as next turn's attacker stands on a tile this team cannot see,
            // and a strike needs a visible target.
            .filter(|u| view.tile(u.pos).is_some_and(|t| t.visible))
            .filter(|u| {
                !marginal_strikes || !view.cities.iter().any(|c| c.pos == u.pos && c.hp > 0)
            })
        {
            consider(u.pos, crate::tuned(data::unit_stats(u.kind).cost), u.hp);
        }
        // A city is worth its HP in attacking it again: the assault that follows captures it.
        for c in view
            .cities
            .iter()
            .filter(|c| view.at_war(view.me, c.owner) && c.visible)
        {
            consider(c.pos, 120, c.hp);
        }
        if let Some((value, target, damage)) = best {
            let guard = if defense > 0 {
                coverage::guard_value(
                    view,
                    city,
                    Some(plane.id),
                    &ground_orders
                        .iter()
                        .chain(orders.iter())
                        .cloned()
                        .collect::<Vec<_>>(),
                ) * defense
                    / 100
            } else if bombers_likely(view, city, plane.kind) {
                GUARD_VALUE
            } else {
                0
            };
            let guard = guard.max(if prize_guard && data::is_fighter(plane.kind) {
                coverage::prize_guard_value(view, city, Some(plane.id), &orders)
            } else {
                0
            });
            let guarding = data::is_fighter(plane.kind) && value <= guard;
            if !guarding {
                orders.push(Order::AirStrike {
                    plane: plane.id,
                    target,
                });
                *committed.entry(target).or_default() += damage;
            }
        }
    }
    if rebase {
        coverage::rebase(
            view,
            &mut orders,
            ground_orders,
            defense,
            fighters_strike,
            prize_guard,
        );
    }
    // Recon is a fallback after strikes, upgrades and useful rebases. A reconning fighter
    // still intercepts under the core rules, so this does not spend its guard coverage.
    recon_orders(view, &mut orders);
    orders
}

fn recon_orders(view: &PlayerView, orders: &mut Vec<Order>) {
    let mut revealed = std::collections::BTreeSet::new();
    for plane in view.aircraft.iter().filter(|a| a.owner == view.me) {
        if orders.iter().any(|o| {
            matches!(o,
            Order::AirStrike { plane: id, .. } | Order::AirRecon { plane: id, .. }
            | Order::Rebase { plane: id, .. } | Order::UpgradeAircraft { plane: id, .. }
            if *id == plane.id)
        }) {
            continue;
        }
        let Some(base) = view.cities.iter().find(|c| c.id == plane.city) else {
            continue;
        };
        let range = data::unit_stats(plane.kind).range;
        let mut best = None;
        let approaches: std::collections::BTreeSet<_> = view
            .cities
            .iter()
            .filter(|c| !c.owner.is_barbarian() && view.at_war(view.me, c.owner))
            .flat_map(|c| c.pos.within_iter(2))
            .collect();
        for target in approaches {
            let distance = base.pos.distance(target);
            if distance == 0
                || (!data::has_unlimited_air_range(plane.kind) && distance > range)
                || view.index(target).is_none()
            {
                continue;
            }
            // Remembered enemy cities and their approaches are public knowledge. Never
            // search hidden units or undiscovered settlements to choose a flight.
            let unseen = target
                .within_iter(data::RECON_RADIUS)
                .filter(|h| view.tile(*h).is_some_and(|t| !t.visible) && !revealed.contains(h))
                .count();
            let score = (
                unseen,
                std::cmp::Reverse(distance),
                std::cmp::Reverse(target),
            );
            if unseen > 0 && best.is_none_or(|(s, _)| score > s) {
                best = Some((score, target));
            }
        }
        if let Some((_, target)) = best {
            orders.push(Order::AirRecon {
                plane: plane.id,
                target,
            });
            revealed.extend(target.within_iter(data::RECON_RADIUS));
        }
    }
}

/// Cumulative Gold already committed by `orders` this turn, from the prices in `view`.
pub(crate) fn planned_gold_spent(view: &PlayerView, orders: &[Order]) -> i32 {
    orders
        .iter()
        .map(|order| match order {
            Order::BuyItem { city, item } => view
                .cities
                .iter()
                .find(|c| c.id == *city && c.owner == view.me)
                .and_then(|c| c.detail.as_ref())
                .and_then(|d| d.options.iter().find(|o| o.item == *item))
                .and_then(|o| o.buy_cost)
                .unwrap_or(0),
            Order::BuyTile { city, tile } => view
                .cities
                .iter()
                .find(|c| c.id == *city && c.owner == view.me)
                .and_then(|c| c.detail.as_ref())
                .and_then(|d| d.buyable_tiles.iter().find(|t| t.tile == *tile))
                .map_or(0, |t| t.price),
            Order::UpgradeUnit { unit } => view
                .units
                .iter()
                .find(|u| u.id == *unit && u.owner == view.me)
                .and_then(|u| u.upgrade_cost)
                .unwrap_or(0),
            Order::UpgradeSiege { unit } => view
                .units
                .iter()
                .find(|u| u.id == *unit && u.owner == view.me)
                .and_then(|u| u.siege_offer.as_ref())
                .map_or(0, |s| s.price.total),
            Order::UpgradeAircraft { plane, .. } => view
                .aircraft
                .iter()
                .find(|a| a.id == *plane && a.owner == view.me)
                .and_then(|a| a.upgrade_cost)
                .unwrap_or(0),
            Order::BuyCity { city } => view
                .city_buys
                .iter()
                .find(|b| b.city == *city && b.buyer == view.me)
                .map_or(0, |b| b.price),
            Order::GiveGold { amount, .. } => (*amount).max(0),
            Order::ProposeTreaty { gold, .. } => (*gold).max(0),
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map_or(0, |p| (-p.gold).max(0)),
            Order::Action {
                action: Action::PayAgeCard { era, .. },
            } => age_card_gold(view, *era),
            _ => 0,
        })
        .sum()
}

/// Gold a payment of the viewer's open Age card of `era` takes: a Tribute's price today.
/// Every other card is paid in something else.
fn age_card_gold(view: &PlayerView, era: u8) -> i32 {
    view.objective_progress
        .iter()
        .find(|p| p.era == era && p.entered && !p.era_scored)
        .and_then(|p| {
            view.eras
                .iter()
                .find(|e| e.era == era)?
                .objectives
                .iter()
                .find(|o| o.slot == p.slot)
        })
        .map_or(0, |card| match card.price {
            Some(Price::Gold { amount }) => amount as i32,
            _ => 0,
        })
}

/// Upgrade a based aircraft when the stronger range and Stealth interception are worth the
/// Gold this turn. This is the hangar counterpart of the ground planner's hold_or_upgrade.
/// The new aircraft needs a spare of its resource only when it differs from the old one's (a
/// Biplane and a Fighter both use Oil; a Stealth aircraft Silicon).
fn hold_or_upgrade(
    view: &PlayerView,
    plane: &legatum_core::view::AircraftView,
    gold_left: i32,
    net_gold: i32,
    spare: Option<&mut BTreeMap<legatum_core::resources::Resource, i32>>,
) -> Option<(Order, i32)> {
    // The engine upgrades along the default line to its newest researched form (a Biplane with
    // Stealth Technology becomes a Stealth Fighter, which needs Silicon, not Oil).
    let option = plane.upgrade_options.first()?;
    let (to, cost) = (option.to, option.cost);
    let need = crate::supply::aircraft_upgrade_need(plane, None);
    let supplied = match (&spare, need) {
        (Some(spare), Some(resource)) => spare.get(&resource).copied().unwrap_or(0) > 0,
        _ => true,
    };
    if gold_left >= cost
        && crate::funding::runway_of(gold_left - cost, net_gold)
            .is_none_or(|r| r >= crate::funding::RUNWAY_FLOOR)
        && supplied
        && (data::has_unlimited_air_range(to)
            || data::unit_stats(to).range > data::unit_stats(plane.kind).range
            || (to == UnitKind::StealthFighter
                && view.cities.iter().any(|c| view.at_war(view.me, c.owner))))
    {
        if let (Some(spare), Some(resource)) = (spare, need) {
            *spare.entry(resource).or_default() -= 1;
        }
        Some((
            Order::UpgradeAircraft {
                plane: plane.id,
                to: None,
            },
            cost,
        ))
    } else {
        None
    }
}

/// How much a city wants to base `unit` (an aircraft) now, in the production scorer's units.
/// Zero when the hangar is full or no war is within reach.
#[cfg(test)]
pub fn production_value(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
) -> i32 {
    production_value_with_policy(view, city, unit, 0, &[])
}

pub(crate) fn production_value_with_policy(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
    defense: i32,
    orders: &[Order],
) -> i32 {
    production_value_with_prizes(view, city, unit, defense, orders, false)
}

pub(crate) fn production_value_with_prizes(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
    defense: i32,
    orders: &[Order],
    prize_guard: bool,
) -> i32 {
    let me = view.me;
    let based = view
        .aircraft
        .iter()
        .filter(|a| a.owner == me && a.city == city.id)
        .count()
        + usize::from(city_builds_air(city));
    if based
        >= if view.research.known.contains(&TechId::StealthTechnology) {
            data::STEALTH_AIR_BASE_CAP
        } else {
            data::AIR_BASE_CAP
        }
    {
        return 0;
    }
    let own = |kind: UnitKind| {
        view.aircraft
            .iter()
            .filter(|a| a.owner == me && a.kind == kind)
            .count()
    };
    // One aircraft per city, so a small empire is not all hangar.
    let cities = view.cities.iter().filter(|c| c.owner == me).count();
    if own(UnitKind::Biplane)
        + own(UnitKind::Bomber)
        + own(UnitKind::JetBomber)
        + own(UnitKind::StealthBomber)
        + own(UnitKind::Fighter)
        + own(UnitKind::JetFighter)
        + own(UnitKind::StealthFighter)
        >= cities.max(1)
        && !(data::is_fighter(unit)
            && (defense > 0 && coverage::guard_value(view, city, None, orders) > 0
                || prize_guard && coverage::prize_guard_value(view, city, None, orders) > 0))
    {
        return 0;
    }
    let unlimited = data::has_unlimited_air_range(unit);
    let reach = data::unit_stats(unit).range + 1;
    let war_in_reach = view.units.iter().any(|u| {
        u.military
            && view.at_war(me, u.owner)
            && !u.owner.is_barbarian()
            && (unlimited || u.pos.distance(city.pos) <= reach)
    }) || view
        .cities
        .iter()
        .any(|c| view.at_war(me, c.owner) && (unlimited || c.pos.distance(city.pos) <= reach));
    let legacy = match unit {
        kind if data::is_bomber(kind) && war_in_reach => 1800,
        // The Machine Age's only aircraft both strikes and guards: worth basing for a war in its
        // short reach, below a Bomber.
        UnitKind::Biplane if war_in_reach => 1200,
        kind if data::is_fighter(kind)
            && own(UnitKind::Bomber) + own(UnitKind::JetBomber) + own(UnitKind::StealthBomber)
                > own(UnitKind::Fighter)
                    + own(UnitKind::JetFighter)
                    + own(UnitKind::StealthFighter) =>
        {
            900
        }
        _ => 0,
    };
    if data::is_fighter(unit) && (defense > 0 || prize_guard) {
        // Same production units as the existing 1800/900 air priorities. Defense buys
        // repeated interception of an exposed asset, independently of owning Bombers.
        let ordinary = coverage::guard_value(view, city, None, orders) * 10 * defense / 100;
        let prize = if prize_guard {
            coverage::prize_guard_value(view, city, None, orders) * 10
        } else {
            0
        };
        legacy.max(ordinary).max(prize)
    } else {
        legacy
    }
}

fn city_builds_air(city: &legatum_core::view::CityView) -> bool {
    city.detail.as_ref().is_some_and(|d| {
        matches!(d.producing, Some(legatum_core::ProductionItem::Unit { unit }) if data::is_aircraft(unit))
    })
}

/// A committed aircraft has a job when it finishes; do not count its own queue as coverage.
pub(crate) fn useful_build(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
) -> bool {
    match unit {
        kind if data::is_fighter(kind) => {
            coverage::guard_value(view, city, Some(legatum_core::UnitId(u32::MAX)), &[]) > 0
        }
        kind if data::is_bomber(kind) => {
            let unlimited = data::has_unlimited_air_range(kind);
            let range = data::unit_stats(kind).range;
            view.cities.iter().any(|c| {
                view.at_war(view.me, c.owner) && (unlimited || c.pos.distance(city.pos) <= range)
            }) || view.units.iter().any(|u| {
                u.military
                    && !u.owner.is_barbarian()
                    && view.at_war(view.me, u.owner)
                    && (unlimited || u.pos.distance(city.pos) <= range)
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::resources::SupplyView;
    use legatum_core::{Breakdown, Resource};
    use legatum_core::{Faction, PlayerId, UnitId};

    /// What the view shows for an aircraft that can upgrade along its default line to `to`.
    fn upgradable(plane: &mut legatum_core::view::AircraftView, to: UnitKind, cost: i32) {
        plane.upgrade_cost = Some(cost);
        plane.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
            via: data::unit_stats(plane.kind).upgrades_to.unwrap(),
            to,
            cost,
        }];
    }

    /// A supply row with `spare` of `resource` free.
    fn spare_of(resource: Resource, spare: i32) -> SupplyView {
        SupplyView {
            resource,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: vec![],
            used: Default::default(),
            idle: vec![],
            held: vec![],
            spare,
        }
    }

    const RIVAL: PlayerId = PlayerId(2);

    #[test]
    fn seen_flight_at_war_prices_a_guard_for_an_exposed_capital() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(12, 8), 3)
            .era_of(2, data::era_index(TechId::Flight))
            .build();
        let capital = view.cities.iter().find(|c| c.owner == ME).unwrap().clone();
        assert_eq!(coverage::prize_guard_value(&view, &capital, None, &[]), 0);
        view.players[2].era += 1;
        assert_eq!(
            coverage::prize_guard_value(&view, &capital, None, &[]),
            300,
            "a later public era proves Flight under the strict gate"
        );
        view.players[2].era -= 1;
        view.air_sightings.push(legatum_core::view::AirSighting {
            owner: RIVAL,
            kind: UnitKind::Bomber,
            city: legatum_core::CityId(2),
        });
        assert_eq!(coverage::prize_guard_value(&view, &capital, None, &[]), 300);
        assert!(
            production_value_with_prizes(&view, &capital, UnitKind::Fighter, 100, &[], true)
                > production_value_with_prizes(&view, &capital, UnitKind::Fighter, 100, &[], false)
        );
    }

    fn view_with_war() -> PlayerView {
        ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .unit(2, RIVAL, UnitKind::Spearman, off(9, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build()
    }

    fn fogged_enemy_approach() -> PlayerView {
        let mut view = view_with_war();
        view.units = vec![].into();
        for h in off(12, 8).within_iter(3) {
            if let Some(i) = view.index(h) {
                view.tiles[i].visible = false;
            }
        }
        view.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .visible = false;
        view
    }

    #[test]
    fn idle_aircraft_scouts_known_fogged_enemy_approach_in_range() {
        let view = fogged_enemy_approach();
        let orders = air_orders(&view, true);
        let [Order::AirRecon { plane, target }] = orders.as_slice() else {
            panic!("{orders:?}")
        };
        assert_eq!(*plane, UnitId(30));
        assert!((1..=data::BOMBER_RANGE).contains(&off(5, 8).distance(*target)));
        assert!(view.index(*target).is_some());
        assert!(
            target
                .within_iter(data::RECON_RADIUS)
                .any(|h| view.tile(h).is_some_and(|t| !t.visible))
        );
        assert_eq!(orders, air_orders(&view, true));
    }

    #[test]
    fn stealth_bomber_recon_reaches_distant_known_fog() {
        let mut view = ViewBuilder::new(60, 16)
            .city(1, ME, off(2, 8), 3)
            .city(2, RIVAL, off(50, 8), 3)
            .aircraft(30, UnitKind::StealthBomber, 1)
            .build();
        for tile in view.tiles.iter_mut() {
            tile.visible = false;
        }
        view.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .visible = false;
        let mut orders = Vec::new();
        recon_orders(&view, &mut orders);
        let [Order::AirRecon { plane, target }] = orders.as_slice() else {
            panic!("{orders:?}");
        };
        assert_eq!(*plane, UnitId(30));
        assert!(off(2, 8).distance(*target) > data::unit_stats(UnitKind::StealthBomber).range);
        view.aircraft[0].kind = UnitKind::Bomber;
        orders.clear();
        recon_orders(&view, &mut orders);
        assert!(
            orders.is_empty(),
            "ordinary bombers still have bounded recon reach"
        );
    }

    #[test]
    fn recon_requires_known_warring_city_and_unseen_tiles() {
        let mut view = fogged_enemy_approach();
        view.cities.retain(|c| c.owner == ME);
        assert!(air_orders(&view, true).is_empty());
        let mut view = fogged_enemy_approach();
        for tile in view.tiles.iter_mut() {
            tile.visible = true;
        }
        assert!(air_orders(&view, true).is_empty());
        let mut view = fogged_enemy_approach();
        view.diplomacy.legacy = false;
        view.diplomacy.relations = vec![Relation {
            a: view.team,
            b: view.team_of(RIVAL),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 0,
            security: None,
            war_id: None,
            declarers: vec![],
        }];
        assert!(air_orders(&view, true).is_empty());
    }

    #[test]
    fn recon_avoids_redundant_flights_and_keeps_fighters_eligible() {
        let mut view = fogged_enemy_approach();
        for tile in view.tiles.iter_mut() {
            tile.visible = true;
        }
        let target = off(9, 8);
        let index = view.index(target).unwrap();
        view.tiles[index].visible = false;
        view.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .pos = off(11, 8);
        let mut second = view.aircraft[0].clone();
        second.id = UnitId(31);
        second.kind = UnitKind::Fighter;
        view.aircraft = vec![second.clone(), view.aircraft[0].clone()];
        let mut orders = vec![];
        recon_orders(&view, &mut orders);
        assert_eq!(orders.len(), 1, "one fogged tile needs only one flight");
        assert!(matches!(
            orders[0],
            Order::AirRecon {
                plane: UnitId(31),
                ..
            }
        ));
    }

    #[test]
    fn recon_does_not_replace_a_strike_or_duplicate_a_plane_order() {
        let view = fogged_enemy_approach();
        let existing = Order::AirStrike {
            plane: UnitId(30),
            target: off(9, 8),
        };
        let mut orders = vec![existing.clone()];
        recon_orders(&view, &mut orders);
        assert_eq!(orders, vec![existing]);
        let mut orders = vec![Order::Rebase {
            plane: UnitId(30),
            to: legatum_core::CityId(2),
        }];
        recon_orders(&view, &mut orders);
        assert_eq!(orders.len(), 1);
    }

    #[test]
    fn a_bomber_strikes_the_best_target_in_range_every_turn() {
        let v = view_with_war();
        let orders = air_orders(&v, true);
        assert_eq!(
            orders,
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8)
            }]
        );
        // No strike with nothing in range.
        let mut quiet = v.clone();
        quiet.units = vec![].into();
        assert!(air_orders(&quiet, true).is_empty());
    }

    #[test]
    fn a_bomber_strikes_with_a_surprise_declaration() {
        let mut view = view_with_war();
        view.diplomacy.legacy = false;
        let against = view.team_of(RIVAL);
        view.diplomacy.relations = vec![Relation {
            a: view.team,
            b: against,
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 0,
            security: None,
            war_id: None,
            declarers: vec![],
        }];
        let declaration = [Order::DeclareWar {
            against,
            breach: false,
        }];
        let current = crate::scripted::projected_attack_view(&view, &declaration, true);
        assert_eq!(
            air_orders(&current, true),
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8),
            }]
        );
        let control = crate::scripted::projected_attack_view(&view, &declaration, false);
        assert!(air_orders(&control, true).is_empty());
    }

    #[test]
    fn two_bombers_assign_only_one_strike_to_a_certain_kill() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(2, RIVAL, UnitKind::Tank, off(9, 8))
            .unit(3, RIVAL, UnitKind::Spearman, off(9, 9))
            .aircraft(30, UnitKind::Bomber, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
        let orders = air_orders(&v, true);
        let targets: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::AirStrike { target, .. } => Some(*target),
                _ => None,
            })
            .collect();
        assert_eq!(targets.len(), 2);
        assert_eq!(targets.iter().filter(|p| **p == off(9, 8)).count(), 1);
        assert!(targets.contains(&off(9, 9)));
    }

    #[test]
    fn bomber_uses_the_ground_volleys_remaining_target_hp() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Archer, off(7, 8))
            .unit(2, RIVAL, UnitKind::Tank, off(9, 8))
            .unit(3, RIVAL, UnitKind::Spearman, off(9, 9))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
        let ground = [Order::RangedAttack {
            unit: UnitId(1),
            target: off(9, 8),
        }];
        let air = air_orders_with_commitments(&v, true, true, &ground);
        assert_eq!(
            air,
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 9)
            }]
        );
    }

    #[test]
    fn a_fighter_strikes_a_near_target_unless_enemy_bombers_are_likely() {
        // The rival's Spearman stands `soldier_x - 5` hexes from the Fighter's city (a Fighter
        // strikes 3), its city `city_x - 5` (Bombers strike 5, a Fighter intercepts 4).
        let build = |spearman_x: i32, city_x: i32, rival_era: u8| {
            ViewBuilder::new(24, 16)
                .faction(Faction::India)
                .city(1, ME, off(5, 8), 3)
                .city(2, RIVAL, off(city_x, 8), 3)
                .unit(1, ME, UnitKind::Scout, off(7, 8))
                .unit(2, RIVAL, UnitKind::Spearman, off(spearman_x, 8))
                .aircraft(30, UnitKind::Fighter, 1)
                .era_of(2, rival_era)
                .build()
        };
        let flight = data::era_index(TechId::Flight);
        let strike = |x: i32| {
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(x, 8),
            }]
        };
        assert_eq!(
            air_orders(&build(8, 16, 1), true),
            strike(8),
            "no Bombers likely: it strikes"
        );
        assert_eq!(
            air_orders(&build(8, 20, flight), true),
            strike(8),
            "a far rival does not keep it home"
        );
        assert!(
            air_orders(&build(8, 12, flight), true).is_empty(),
            "a Flight-era rival close enough for its Bombers: on guard"
        );
        assert_eq!(
            air_orders(&build(8, 12, 1), true),
            strike(8),
            "an earlier era has no Bombers"
        );
        assert!(
            air_orders(&build(11, 16, 1), true).is_empty(),
            "6 hexes is out of a Fighter's reach"
        );
        assert!(
            air_orders(&build(8, 16, 1), false).is_empty(),
            "with the gene off a Fighter never strikes"
        );
    }

    #[test]
    fn a_war_in_reach_makes_a_city_want_a_bomber_and_peace_does_not() {
        let v = view_with_war();
        let city = v
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        // The hangar already holds a plane and the empire has one city: one aircraft per city.
        assert_eq!(production_value(&v, city, UnitKind::Bomber), 0);
        let mut fresh = v.clone();
        fresh.aircraft.clear();
        let city = fresh
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(production_value(&fresh, city, UnitKind::Bomber) > 0);
        assert_eq!(
            production_value(&fresh, city, UnitKind::Fighter),
            0,
            "a Fighter covers Bombers"
        );
        // Without the legacy all-war rule and with no War relation, everyone is at peace.
        fresh.diplomacy.legacy = false;
        fresh.diplomacy.relations.clear();
        let city = fresh
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert_eq!(production_value(&fresh, city, UnitKind::Bomber), 0);
    }

    #[test]

    fn oil_demand_does_not_veto_a_valuable_bomber() {
        let mut view = view_with_war();
        view.aircraft.clear();
        view.supply = vec![SupplyView {
            resource: Resource::Oil,
            revealed_by: None,
            revealed: true,
            supplied: Breakdown {
                total: 3,
                parts: vec![],
            },
            deposits: vec![],
            used: Breakdown {
                total: 2,
                parts: vec![],
            },
            idle: vec!["Research Lab".into(), "Tank".into()],
            held: vec![],
            spare: 1,
        }];
        assert!(crate::supply_value::unmet(&view, Resource::Oil) > 0);
        let city = view
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(production_value(&view, city, UnitKind::Bomber) > 0);
    }

    #[test]
    fn stealth_bomber_targets_distant_enemy_without_rebasing_and_threatens_any_city() {
        let mut view = ViewBuilder::new(40, 16)
            .city(1, ME, off(2, 8), 3)
            .city(2, ME, off(18, 8), 3)
            .city(3, RIVAL, off(35, 8), 3)
            .era_of(2, legatum_core::eras::LAST_ERA + 1)
            .unit(10, RIVAL, UnitKind::Infantry, off(35, 7))
            .build();
        view.aircraft.push(legatum_core::view::AircraftView {
            id: UnitId(50),
            owner: ME,
            kind: UnitKind::StealthBomber,
            city: legatum_core::CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: Some(15),
            upgrade_cost: None,
            upgrade_options: vec![],
            unsupplied: None,
        });
        assert!(off(2, 8).distance(off(35, 7)) > 25);
        // Strikes distant enemy directly from home base (no rebase).
        let orders = air_orders_with_policy(&view, true, true, &[], 100, true);
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::AirStrike { plane, target }
                    if *plane == UnitId(50) && (*target == off(35, 7) || *target == off(35, 8))
            )),
            "Stealth Bomber should strike distant enemy directly: {orders:?}"
        );
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == UnitId(50))),
            "Stealth Bomber should not rebase forward when not endangered: {orders:?}"
        );
        // Distant Future-era rival threatens our distant home capital.
        let home = view
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(bombers_likely(&view, home, UnitKind::StealthFighter));
        assert!(coverage::prize_guard_value(&view, home, None, &[]) > 0);
        // Even with no visible enemy, Stealth Bomber should not rebase forward when safe.
        view.units.clear();
        for c in &mut view.cities {
            if c.owner == RIVAL {
                c.visible = false;
            }
        }
        let idle_orders = air_orders_with_policy(&view, true, true, &[], 100, true);
        assert!(
            !idle_orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == UnitId(50))),
            "idle safe Stealth Bomber should not rebase: {idle_orders:?}"
        );
    }

    #[test]
    fn multi_aircraft_upgrades_share_cumulative_runway_budget() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .gold(220)
            .build();
        view.economy.gold_per_turn.total = -10;
        for plane in &mut view.aircraft {
            upgradable(plane, UnitKind::Fighter, 100);
        }

        let orders = air_orders(&view, true);
        let upgrades: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeAircraft { plane, .. } => Some(*plane),
                _ => None,
            })
            .collect();
        assert_eq!(
            upgrades,
            vec![UnitId(30)],
            "second upgrade would leave 20 Gold (2 turns of runway < 4)"
        );

        view.economy.gold = 240;
        let orders = air_orders(&view, true);
        let upgrades: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeAircraft { plane, .. } => Some(*plane),
                _ => None,
            })
            .collect();
        assert_eq!(
            upgrades,
            vec![UnitId(30), UnitId(31)],
            "at 240 Gold both upgrades leave 40 Gold (4 turns of runway)"
        );
    }

    #[test]
    fn aircraft_upgrade_respects_prior_ground_spending_runway() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 8))
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(220)
            .build();
        view.economy.gold_per_turn.total = -10;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        view.units[0].upgrade_cost = Some(100);

        let ground_upgrade = [Order::UpgradeUnit { unit: UnitId(1) }];
        let orders = air_orders_with_commitments(&view, true, true, &ground_upgrade);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "ground upgrade leaves 120 Gold, so air upgrade would leave 20 Gold (2 turns < 4)"
        );

        let bought_item = view.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .first_mut()
            .map(|o| {
                o.buy_cost = Some(100);
                o.item
            })
            .expect("city has a production option");
        let ground_buy = [Order::BuyItem {
            city: legatum_core::CityId(1),
            item: bought_item,
        }];
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "ground BuyItem leaves 120 Gold, so air upgrade would leave 20 Gold (2 turns < 4)"
        );

        view.economy.gold = 240;
        let orders = air_orders_with_commitments(&view, true, true, &ground_upgrade);
        assert_eq!(
            orders,
            vec![Order::UpgradeAircraft {
                plane: UnitId(30),
                to: None,
            }],
            "at 240 Gold, ground + air leaves 40 Gold (4 turns of runway)"
        );
    }

    #[test]
    fn aircraft_upgrade_leaves_the_gold_a_queued_tribute_takes() {
        use legatum_core::objectives::Objective;
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(220)
            .build();
        view.economy.gold_per_turn.total = -10;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        crate::fixture::age_card(&mut view, 1, Objective::Tribute, 1, 1);
        let tribute = age_card_gold(&view, 1);
        assert!(tribute > 0, "the Tribute card has a Gold price");
        view.economy.gold = 140 + tribute;

        let pay = [Order::Action {
            action: Action::PayAgeCard {
                era: 1,
                units: Vec::new(),
            },
        }];
        assert_eq!(planned_gold_spent(&view, &pay), tribute);
        let upgrade = vec![Order::UpgradeAircraft {
            plane: UnitId(30),
            to: None,
        }];
        assert_eq!(
            air_orders_with_commitments(&view, true, true, &[]),
            upgrade,
            "without the Tribute the upgrade leaves 4 turns of runway"
        );
        view.economy.gold = 120 + tribute;
        assert!(
            air_orders_with_commitments(&view, true, true, &pay).is_empty(),
            "the Tribute leaves 120 Gold, so the upgrade would leave 20 (2 turns < 4)"
        );
        view.economy.gold = 140 + tribute;
        assert_eq!(
            air_orders_with_commitments(&view, true, true, &pay),
            upgrade,
            "140 Gold after the Tribute pays for the upgrade and 4 turns of runway"
        );
    }

    #[test]
    fn only_a_gold_priced_age_card_counts_as_gold_spent() {
        use legatum_core::objectives::Objective;
        let mut view = ViewBuilder::new(24, 16)
            .city(1, ME, off(5, 8), 3)
            .gold(500)
            .build();
        crate::fixture::age_card(&mut view, 1, Objective::Treatise, 1, 1);
        let pay = |era| {
            [Order::Action {
                action: Action::PayAgeCard {
                    era,
                    units: Vec::new(),
                },
            }]
        };
        assert_eq!(
            planned_gold_spent(&view, &pay(1)),
            0,
            "a Treatise costs Science"
        );
        assert_eq!(
            planned_gold_spent(&view, &pay(2)),
            0,
            "no open card of Age 2"
        );
        crate::fixture::age_card(&mut view, 2, Objective::Tribute, 1, 1);
        assert!(planned_gold_spent(&view, &pay(2)) > 0);
        view.objective_progress[1].era_scored = true;
        assert_eq!(
            planned_gold_spent(&view, &pay(2)),
            0,
            "a scored card takes nothing"
        );
    }

    #[test]
    fn aircraft_upgrade_respects_ground_purchase_crossing_into_deficit() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Germany)
            .city(1, ME, off(5, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 8))
            .unit(2, ME, UnitKind::Spearman, off(6, 8))
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(200)
            .build();
        view.economy.gold_per_turn.total = 0;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        let spearman = legatum_core::ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let city = view.cities[0].detail.as_mut().unwrap();
        let opt = city
            .options
            .iter_mut()
            .find(|o| o.item == spearman)
            .expect("city can buy Spearman");
        opt.buy_cost = Some(100);

        let ground_buy = [Order::BuyItem {
            city: legatum_core::CityId(1),
            item: spearman,
        }];
        assert_eq!(
            crate::funding::projected_net_gold(&view, &ground_buy, 0),
            -1,
            "buying a third military unit crosses the 2-free-unit boundary into -1 Gold/turn"
        );
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "aircraft upgrade must see the projected -1/turn deficit and preserve runway instead of spending treasury to 0"
        );

        view.economy.gold = 204;
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert_eq!(
            orders,
            vec![Order::UpgradeAircraft {
                plane: UnitId(30),
                to: None,
            }],
            "at 204 Gold, ground + air leaves 4 Gold (4 turns of runway at -1/turn)"
        );
    }

    /// The engine upgrades a Biplane to the newest researched form: with Stealth Technology a
    /// Stealth Fighter, which needs Silicon (a Fighter would need only the Oil it already holds).
    /// Each upgrade takes one spare.
    #[test]
    fn aircraft_upgrades_take_a_spare_of_the_form_they_become_one_each() {
        assert_ne!(
            legatum_core::resources::unit_need(UnitKind::Biplane),
            legatum_core::resources::unit_need(UnitKind::StealthFighter)
        );
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .gold(1000)
            .build();
        view.economy.gold_per_turn.total = 10;
        for plane in &mut view.aircraft {
            upgradable(plane, UnitKind::StealthFighter, 100);
        }
        view.supply = vec![spare_of(Resource::Silicon, 1)];
        let upgrades = |view: &PlayerView| -> Vec<UnitId> {
            air_orders(view, true)
                .into_iter()
                .filter_map(|o| match o {
                    Order::UpgradeAircraft { plane, .. } => Some(plane),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            upgrades(&view),
            vec![UnitId(30)],
            "one Silicon, one upgrade"
        );
        view.supply[0].spare = 0;
        assert!(upgrades(&view).is_empty(), "no Silicon, no upgrade");
    }

    /// One order per aircraft a turn: a plane leaving a base about to fall drops its upgrade.
    #[test]
    fn a_plane_leaving_an_endangered_base_gets_only_the_rebase() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(3, ME, off(2, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(1000)
            .build();
        view.economy.gold_per_turn.total = 10;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        let plane_orders = |view: &PlayerView| -> Vec<Order> {
            air_orders_with_policy(view, true, true, &[], 100, true)
                .into_iter()
                .filter(|o| {
                    matches!(o, Order::UpgradeAircraft { plane, .. } | Order::Rebase { plane, .. }
                        | Order::AirStrike { plane, .. } if *plane == UnitId(30))
                })
                .collect()
        };
        assert!(
            matches!(plane_orders(&view)[..], [Order::UpgradeAircraft { .. }]),
            "a safe plane upgrades"
        );
        view.cities.iter_mut().find(|c| c.id.0 == 1).unwrap().hp = 40;
        view.units.push(
            ViewBuilder::new(24, 16)
                .unit(9, RIVAL, UnitKind::Spearman, off(6, 8))
                .build()
                .units[0]
                .clone(),
        );
        let orders = plane_orders(&view);
        assert!(
            matches!(orders[..], [Order::Rebase { .. }]),
            "only the evacuation: {orders:?}"
        );
    }

    /// A unit listed only as next turn's attacker stands on a tile out of sight; no strike.
    #[test]
    fn an_air_strike_needs_a_visible_target() {
        let mut view = view_with_war();
        let target = off(9, 8);
        let i = view.index(target).unwrap();
        view.tiles[i].visible = false;
        assert!(
            !air_orders(&view, true)
                .iter()
                .any(|o| matches!(o, Order::AirStrike { target: t, .. } if *t == target))
        );
    }
}

#[cfg(test)]
mod japan_regressions;
