//! A seat's pending orders for the turn and what still needs a decision. Mirrors
//! `app/src/orders.ts` (`setUnitOrder`, `clearUnitOrder`, `pendingUnitOrder`,
//! `setProductionQueue`, `productionQueue`, `queueAfterBuild`, `effectiveProduction`,
//! `pendingResearchQueue`, `effectiveResearchQueue`, `setResearchQueue`, `unitsNeedingOrders`,
//! `nextUnitNeedingOrders`), `app/src/sweep.ts` and the 2a subset of
//! `app/src/turnFlow.ts::pendingDecisions` (units, idle cities, research).
//!
//! Orders stay pending until the turn ends; every edit goes through here so the plan keeps the
//! client's rules (one action per unit, one production plan per city, one research plan)
//! before the core validates it.

use crate::diplomacy::verb_for;
use crate::doomed::{city_fire_is_lethal, has_ranged_shot, upgrade_saves};
use crate::pickers::unit_name;
use legatum_core::data;
use legatum_core::economy::{self, BuyBlock};
use legatum_core::experiments::FactionRule;
use legatum_core::improvements;
use legatum_core::kind_set::KindSet;
use legatum_core::resources::{self, Resource};
use legatum_core::view::{
    CityView, PlayerView, ProductionOption, ResearchView, TileView, UnitView,
};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, ImprovementKind, Order, PlayerId, ProductionItem,
    ScienceConversion, StandingOrder, TechId, UnitId, UnitKind, Yields,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The unit of a unit action (TS `UNIT_ACTIONS` with `orderUnit`): None for every other order.
pub fn unit_action(order: &Order) -> Option<UnitId> {
    match order {
        Order::SetAutomation { unit, .. }
        | Order::SetAutoFire { unit, .. }
        | Order::MoveUnit { unit, .. }
        | Order::MoveUnitPath { unit, .. }
        | Order::SleepUnit { unit, .. }
        | Order::SkipUnit { unit }
        | Order::FoundCity { unit }
        | Order::DisbandUnit { unit }
        | Order::RangedAttack { unit, .. }
        | Order::UpgradeUnit { unit, .. }
        | Order::UpgradeSiege { unit, .. }
        | Order::Pillage { unit, .. } => Some(*unit),
        _ => None,
    }
}

/// TS `pendingUnitOrder`: this turn's action for `unit`, if any.
pub fn pending_unit_order(orders: &[Order], unit: UnitId) -> Option<&Order> {
    orders.iter().find(|o| unit_action(o) == Some(unit))
}

fn is_production_order(order: &Order, city: CityId) -> bool {
    matches!(order, Order::SetProduction { city: c, .. } | Order::SetProductionQueue { city: c, .. } if *c == city)
}

fn is_purchase(order: &Order, city: CityId) -> bool {
    matches!(order, Order::BuyItem { city: c, .. } | Order::BuyTile { city: c, .. } if *c == city)
}

fn is_research_order(order: &Order) -> bool {
    matches!(
        order,
        Order::SetResearch { .. } | Order::SetResearchQueue { .. }
    )
}

/// TS `productionQueue`: the city's plan after this turn's edit, or its current build and queue.
pub fn production_queue(
    orders: &[Order],
    city: CityId,
    current: Option<ProductionItem>,
    tail: &[ProductionItem],
) -> Vec<ProductionItem> {
    match orders.iter().find(|o| is_production_order(o, city)) {
        Some(Order::SetProductionQueue { queue, .. }) => queue.clone(),
        Some(Order::SetProduction { item, .. }) => vec![*item],
        _ => current.into_iter().chain(tail.iter().copied()).collect(),
    }
}

/// TS `effectiveProduction`: the active build after this turn's edit.
pub fn effective_production(
    orders: &[Order],
    city: CityId,
    current: Option<ProductionItem>,
) -> Option<ProductionItem> {
    production_queue(orders, city, current, &[])
        .first()
        .copied()
}

/// TS `queueAfterBuild`: "Build" puts the item first and replaces the current build (whose
/// progress stays banked with it); a waiting queue behind an idle city keeps its other items. A
/// building is never queued twice; Upgrade Walls may be queued once per stack left.
pub fn queue_after_build(
    queue: &[ProductionItem],
    producing: Option<ProductionItem>,
    item: ProductionItem,
) -> Vec<ProductionItem> {
    let skip = usize::from(producing.is_some() || queue.first() == Some(&item));
    let rest = &queue[skip.min(queue.len())..];
    if item
        == (ProductionItem::Building {
            building: legatum_core::BuildingKind::UpgradeWalls,
        })
    {
        let first = if queue.first() == Some(&item) {
            None
        } else {
            rest.iter().position(|q| *q == item)
        };
        return std::iter::once(item)
            .chain(
                rest.iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != first)
                    .map(|(_, q)| *q),
            )
            .collect();
    }
    // A wonder is one build on any of its tiles.
    let copy = |q: &ProductionItem| match (item, *q) {
        (ProductionItem::Building { .. } | ProductionItem::Improvement { .. }, _) => *q == item,
        (
            ProductionItem::Wonder { building, .. },
            ProductionItem::Wonder {
                building: queued, ..
            },
        ) => building == queued,
        _ => false,
    };
    std::iter::once(item)
        .chain(rest.iter().copied().filter(|q| !copy(q)))
        .collect()
}

/// TS `pendingResearchQueue`: None means no edit; an empty queue is an explicit clear.
pub fn pending_research_queue(orders: &[Order]) -> Option<Vec<TechId>> {
    match orders.iter().rev().find(|o| is_research_order(o)) {
        Some(Order::SetResearchQueue { techs }) => Some(techs.clone()),
        Some(Order::SetResearch { tech }) => Some(vec![*tech]),
        _ => None,
    }
}

/// TS `effectiveResearchQueue`.
pub fn effective_research_queue(orders: &[Order], research: &ResearchView) -> Vec<TechId> {
    pending_research_queue(orders).unwrap_or_else(|| {
        if !research.queue.is_empty() {
            research.queue.clone()
        } else {
            research.current.into_iter().collect()
        }
    })
}

/// TS `researchChosen`: a technology is queued, or a goal will fill the empty queue
/// (core `follow_research_goal`).
pub fn research_chosen(view: &PlayerView, orders: &[Order]) -> bool {
    !effective_research_queue(orders, &view.research).is_empty()
        || crate::purchase::research_goal(view, orders)
            .is_some_and(|goal| !view.research.known.contains(&goal))
}

/// One seat's pending orders (TS: `store.orders[seat]`, edited only through these methods).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub orders: Vec<Order>,
}

impl Plan {
    pub fn new(orders: Vec<Order>) -> Self {
        Self { orders }
    }

    /// TS `setUnitOrder`: replace any action for the same unit (one action per unit per turn).
    /// Refuses an order that is not a unit action.
    pub fn set_unit_order(&mut self, order: Order) -> Result<(), String> {
        let Some(unit) = unit_action(&order) else {
            return Err("not a unit action".into());
        };
        self.clear_unit_order(unit);
        self.orders.push(order);
        Ok(())
    }

    /// TS `clearUnitOrder`.
    pub fn clear_unit_order(&mut self, unit: UnitId) {
        self.orders.retain(|o| unit_action(o) != Some(unit));
    }

    /// TS `pendingUnitOrder`.
    pub fn pending_unit_order(&self, unit: UnitId) -> Option<&Order> {
        pending_unit_order(&self.orders, unit)
    }

    /// TS `setProductionQueue`: replace the city's production edit, placed before any purchase
    /// in the same city (the core checks orders in list order).
    pub fn set_production_queue(&mut self, city: CityId, queue: Vec<ProductionItem>) {
        self.orders.retain(|o| !is_production_order(o, city));
        let at = self
            .orders
            .iter()
            .position(|o| is_purchase(o, city))
            .unwrap_or(self.orders.len());
        self.orders
            .insert(at, Order::SetProductionQueue { city, queue });
    }

    /// "Build" from the picker: `item` first, the rest of the city's plan kept
    /// (`queueAfterBuild` over `productionQueue`).
    pub fn build(&mut self, view: &PlayerView, city: CityId, item: ProductionItem) {
        let detail = view
            .cities
            .iter()
            .find(|c| c.id == city)
            .and_then(|c| c.detail.as_ref());
        let producing = detail.and_then(|d| d.producing);
        let tail = detail.map_or(&[][..], |d| d.production_queue.as_slice());
        let queue = production_queue(&self.orders, city, producing, tail);
        let current = effective_production(&self.orders, city, producing);
        let next = queue_after_build(&queue, current, item);
        self.set_production_queue(city, next);
    }

    /// TS `productionQueue` for a city of the view.
    pub fn production_queue(&self, view: &PlayerView, city: CityId) -> Vec<ProductionItem> {
        let detail = view
            .cities
            .iter()
            .find(|c| c.id == city)
            .and_then(|c| c.detail.as_ref());
        production_queue(
            &self.orders,
            city,
            detail.and_then(|d| d.producing),
            detail.map_or(&[][..], |d| d.production_queue.as_slice()),
        )
    }

    /// Whether this turn's plan changes the city's production (TS `isProductionOrder` over the orders).
    pub fn production_edited(&self, city: CityId) -> bool {
        self.orders.iter().any(|o| is_production_order(o, city))
    }

    /// The tile the city buys this turn, if one is queued (TS `pendingTile`).
    pub fn buy_tile(&self, city: CityId) -> Option<Hex> {
        self.orders.iter().find_map(|o| match o {
            Order::BuyTile { city: c, tile } if *c == city => Some(*tile),
            _ => None,
        })
    }

    /// Buy `tile` this turn (`on`), or cancel it (TS `toggleBuyTile`). The city's one purchase a turn: buying drops
    /// any other purchase there. Nothing when it already is so.
    pub fn set_buy_tile(&mut self, city: CityId, tile: Hex, on: bool) {
        if on == (self.buy_tile(city) == Some(tile)) {
            return;
        }
        self.orders.retain(|o| !is_purchase(o, city));
        if on {
            self.orders.push(Order::BuyTile { city, tile });
        }
    }

    /// TS `setResearchQueue`: drops the edit when it restores the current plan.
    pub fn set_research_queue(&mut self, techs: Vec<TechId>, research: &ResearchView) {
        self.orders.retain(|o| !is_research_order(o));
        if effective_research_queue(&[], research) != techs {
            self.orders.push(Order::SetResearchQueue { techs });
        }
    }

    /// TS `effectiveResearchQueue`.
    pub fn research_queue(&self, research: &ResearchView) -> Vec<TechId> {
        effective_research_queue(&self.orders, research)
    }
}

/// TS `unitsNeedingOrders`: the viewer's units waiting for an order, by id. Resting defence
/// never suspends the cycle, only explicit standing orders; a campaign's members take orders
/// from it; a unit city fire is sure to destroy this turn is never asked, unless it can still
/// shoot or an upgrade saves it.
pub fn units_needing_orders<'v>(view: &'v PlayerView, orders: &[Order]) -> Vec<&'v UnitView> {
    let mut out: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| {
            if u.owner != view.me {
                return false;
            }
            if let Some(pending) = pending_unit_order(orders, u.id) {
                return matches!(pending, Order::SetAutomation { automation: None, path, .. } if path.is_empty());
            }
            let joined = orders.iter().rev().find_map(|o| match o {
                Order::SetCampaign { unit, city } if *unit == u.id => Some(*city),
                _ => None,
            });
            if joined.map_or(u.campaign.is_some(), |city| city.is_some()) {
                return false;
            }
            if city_fire_is_lethal(view, u) && !has_ranged_shot(view, u) && !upgrade_saves(view, u)
            {
                return false;
            }
            if u.standing_order == Some(StandingOrder::AutoFire) {
                return false;
            }
            u.needs_orders
                || (u.automation.is_none() && u.goto.is_none() && u.standing_order.is_none())
        })
        .collect();
    out.sort_by_key(|u| u.id);
    out
}

/// A place on the map for the sweep (TS `Spot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub id: u32,
    pub at: Option<Hex>,
}

fn gap(a: Option<Hex>, b: Option<Hex>) -> i32 {
    match (a, b) {
        (Some(a), Some(b)) => a.distance(b),
        _ => 0,
    }
}

/// TS `nearest` (one kind of item): the nearest to `from`, lowest id on a tie; with no `from`,
/// the start of the sweep.
pub fn nearest(items: &[Spot], from: Option<Hex>) -> Option<Spot> {
    if from.is_none() {
        return sweep_order(items).first().copied();
    }
    items
        .iter()
        .copied()
        .min_by_key(|it| (gap(it.at, from), it.id))
}

/// TS `sweepOrder`: start at the west-most item (then north-most, then lowest id), then always
/// the nearest item not yet visited.
pub fn sweep_order(items: &[Spot]) -> Vec<Spot> {
    let mut left = items.to_vec();
    let west = |it: &Spot| it.at.map_or((0, 0), |h| h.to_offset());
    left.sort_by_key(|it| (west(it), it.id));
    let mut out = Vec::with_capacity(left.len());
    if left.is_empty() {
        return out;
    }
    out.push(left.remove(0));
    while !left.is_empty() {
        let last = out[out.len() - 1];
        let next = nearest(&left, last.at).expect("items left");
        let k = left.iter().position(|it| *it == next).expect("listed");
        out.push(left.remove(k));
    }
    out
}

/// TS `sweepNext`: the item after `current` on the tour while it still waits, else the waiting
/// item nearest to where it was.
pub fn sweep_next(items: &[Spot], current: Option<Spot>, from: Option<Hex>) -> Option<Spot> {
    if let Some(current) = current {
        let tour = sweep_order(items);
        if let Some(i) = tour.iter().position(|it| *it == current) {
            return Some(tour[(i + 1) % tour.len()]);
        }
    }
    nearest(items, from)
}

/// TS `nextUnitNeedingOrders` for land and sea units (aircraft are not part of 2a): the unit
/// after `current` on the sweep, or the one nearest to it once it is answered.
pub fn next_unit_needing_orders(
    view: &PlayerView,
    orders: &[Order],
    current: Option<UnitId>,
) -> Option<UnitId> {
    let list: Vec<Spot> = units_needing_orders(view, orders)
        .iter()
        .map(|u| Spot {
            id: u.id.0,
            at: Some(u.pos),
        })
        .collect();
    let here = current.and_then(|c| list.iter().copied().find(|s| s.id == c.0));
    let from = current.and_then(|c| view.units.iter().find(|u| u.id == c).map(|u| u.pos));
    sweep_next(&list, here, from).map(|s| UnitId(s.id))
}

/// What still needs a decision this turn (the 2a subset of TS `PendingDecision`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Decision {
    /// An offer or a call to arms waiting for an answer (TS kind `diplomacy`): `id` is the proposal or call to
    /// answer, `team` the empire it is from.
    Diplomacy {
        id: legatum_core::diplomacy::ProposalId,
        team: legatum_core::TeamId,
        call: bool,
        /// The empire it is from, and what it asks in a few words ("Peace offered", "Calls you to war"): the
        /// turn button reads "Answer Sparta" over it.
        empire: String,
        what: String,
        label: String,
    },
    Unit {
        id: UnitId,
        label: String,
    },
    /// A land or sea unit with a promotion to choose, one held in a captured city included (TS kind `promotion`).
    /// An aircraft's is `Air`.
    Promotion {
        id: UnitId,
        label: String,
    },
    /// An aircraft with a target in reach and no answer yet (added by the native session, `crates/native/src/air.rs`).
    Air {
        id: UnitId,
        label: String,
    },
    City {
        id: CityId,
        label: String,
    },
    Research {
        label: String,
    },
    /// A rival's broadcast (or a captured Athenian city) left free technologies to choose (TS kind `freeTechs`).
    #[serde(rename = "free_techs")]
    FreeTechs {
        label: String,
    },
}

/// The city's automated build focus after this turn's edit (TS `cityAutomationFocus`).
fn automated(view: &PlayerView, city: CityId, orders: &[Order]) -> bool {
    match orders.iter().rev().find_map(|o| match o {
        Order::SetCityAutomation { city: c, focus, .. } if *c == city => Some(focus.is_some()),
        _ => None,
    }) {
        Some(on) => on,
        None => view
            .cities
            .iter()
            .find(|c| c.id == city)
            .and_then(|c| c.detail.as_ref())
            .is_some_and(|d| d.build_automation.is_some()),
    }
}

/// Whether another of your cities makes or queues a world wonder: the core takes one in an empire at a time.
pub fn wonder_elsewhere(view: &PlayerView, orders: &[Order], city: CityId) -> bool {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me && c.id != city)
        .filter_map(|c| Some((c.id, c.detail.as_ref()?)))
        .any(|(id, d)| {
            production_queue(orders, id, d.producing, &d.production_queue)
                .iter()
                .any(|q| legatum_core::data::is_great_work_item(*q))
        })
}

/// TS `effectiveRazing` (`app/src/razeLosses.ts`): whether `city` will actively raze this turn
/// after applying queued `Order::Raze` start/stop orders.
pub(crate) fn effective_razing(city: &CityView, orders: &[Order]) -> bool {
    let mut active = city.razing;
    for o in orders {
        if let Order::Raze { city: c, razing } = o
            && *c == city.id
        {
            active = *razing;
        }
    }
    active
}

/// Production rate for `option` after a queued Royal Tomb Build/Pause order
/// (mirrors `app/src/tombForecast.ts::cityAfterTombOrder` and `app/src/razeLosses.ts`).
fn option_production(option: &ProductionOption, tomb_stopped: bool, tomb_toggled: bool) -> i32 {
    if tomb_stopped {
        return 0;
    }
    if !tomb_toggled {
        return option.yields.total.production;
    }
    const TOMB_LABEL: &str = "The Royal Tomb: this city works on it";
    let taken = option
        .yields
        .sources
        .iter()
        .find(|s| s.label == TOMB_LABEL)
        .map_or(0, |s| s.yields.production);
    option.yields.total.production - taken
}

/// Strategic resource needed to start or own `item` for `view.me` (mirrors `resources::item_need_for`).
fn item_supply_need(view: &PlayerView, item: ProductionItem) -> Option<Resource> {
    match item {
        ProductionItem::Building { building } => {
            if view.research.known.contains(&TechId::FusionPower)
                && resources::fusion_waives(building)
            {
                None
            } else {
                resources::building_need(building)
            }
        }
        _ => resources::item_need(item),
    }
}

/// Mirrors `legatum_core::rules::cities::can_spawn_at` over a `PlayerView` with simulated unit occupancy.
fn can_spawn_at_view(
    view: &PlayerView,
    units: &[(PlayerId, Hex, bool)],
    at: Hex,
    kind: UnitKind,
) -> bool {
    let military = legatum_core::data::unit_stats(kind).military;
    let my_team = view.team_of(view.me);
    let Some(tile) = view.tile(at) else {
        return false;
    };
    tile.move_cost().is_some()
        && view.passage_allowed(view.me, kind, tile.owner)
        && !view
            .cities
            .iter()
            .any(|c| c.pos == at && view.team_of(c.owner) != my_team)
        && units
            .iter()
            .filter(|&&(_, pos, _)| pos == at)
            .all(|&(owner, _, u_mil)| view.team_of(owner) == my_team && u_mil != military)
}

/// Mirrors `legatum_core::rules::cities::spawn_tile` for non-aircraft units over a `PlayerView`.
fn spawn_tile_view(
    view: &PlayerView,
    units: &[(PlayerId, Hex, bool)],
    center: Hex,
    kind: UnitKind,
) -> Option<Hex> {
    if can_spawn_at_view(view, units, center, kind) {
        return Some(center);
    }
    let mut adjacent = center.neighbors().to_vec();
    adjacent.sort();
    adjacent
        .into_iter()
        .find(|&h| can_spawn_at_view(view, units, h, kind))
}

/// Mirrors `legatum_core::resources::tile_occupied_by_enemy` / `economy::denied_near` over a `PlayerView`.
fn tile_occupied_by_enemy_view(view: &PlayerView, at: Hex) -> bool {
    view.barbarian_camps.iter().any(|c| c.pos == at)
        || view.units.iter().any(|u| {
            u.pos == at
                && (u.owner.is_barbarian() || (u.military && crate::rel::at_war(view, u.owner)))
        })
}

/// Apply pre-city unit-phase orders (`DisbandUnit`, `UpgradeUnit`, `UpgradeSiege`) in list order
/// to strategic supply and treasury, returning validly disbanded friendly ground units, disbanded
/// friendly aircraft, and remaining gold (mirrors `legatum_core::rules::units::apply_unit_orders`
/// and shares `legatum_core::rules::units::supplied_upgrade_plan_for`).
fn project_pre_city_unit_orders(
    view: &PlayerView,
    orders: &[Order],
    faction: Faction,
    known_techs: &KindSet<TechId>,
    has_supply: bool,
    revealed: &[bool; Resource::ALL.len()],
    spare: &mut [i32; Resource::ALL.len()],
) -> (BTreeSet<UnitId>, BTreeSet<UnitId>, i32) {
    let mut acted: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded_units: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded_aircraft: BTreeSet<UnitId> = BTreeSet::new();
    let mut gold = view.economy.gold;
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);

    for order in orders {
        let Some(id) = unit_action(order) else {
            if let Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } = order
                && view
                    .aircraft
                    .iter()
                    .any(|a| a.id == *plane && a.owner == view.me)
            {
                acted.insert(*plane);
            }
            continue;
        };
        if matches!(order, Order::DisbandUnit { .. }) {
            if let Some(a) = view
                .aircraft
                .iter()
                .find(|a| a.id == id && a.owner == view.me)
            {
                if acted.insert(id) {
                    disbanded_aircraft.insert(id);
                    if has_supply && let Some(r) = resources::unit_need(a.kind) {
                        spare[r as usize] += 1;
                    }
                }
                continue;
            }
            let Some(u) = view.units.iter().find(|u| u.id == id && u.owner == view.me) else {
                continue;
            };
            if !acted.insert(id)
                || u.occupation_lock.is_some()
                || view
                    .cities
                    .iter()
                    .any(|c| c.pos == u.pos && crate::rel::allied_owner(view, c.owner))
            {
                continue;
            }
            disbanded_units.insert(id);
            if has_supply {
                if let Some(r) = resources::unit_need(u.kind) {
                    spare[r as usize] += 1;
                }
                if u.siege
                    && let Some(r) = resources::siege_need()
                {
                    spare[r as usize] += 1;
                }
            }
            continue;
        }
        let Some(u) = view.units.iter().find(|u| u.id == id && u.owner == view.me) else {
            continue;
        };
        if !acted.insert(id) {
            continue;
        }
        if view
            .cities
            .iter()
            .any(|c| c.pos == u.pos && crate::rel::allied_owner(view, c.owner))
        {
            continue;
        }
        match order {
            Order::UpgradeUnit { .. } => {
                let in_upgrade_spot = if view.tiles.is_empty() {
                    u.upgrade_to.is_some()
                } else if no_gold {
                    view.cities
                        .iter()
                        .any(|c| c.owner == view.me && c.pos == u.pos)
                } else {
                    view.tile(u.pos).is_some_and(|t| t.owner == Some(view.me))
                };
                if !in_upgrade_spot {
                    continue;
                }
                let plan = legatum_core::rules::units::supplied_upgrade_plan_for(
                    faction,
                    view.rule_experiments.faction_rules_off,
                    known_techs,
                    u.kind,
                    |need| !has_supply || (revealed[need as usize] && spare[need as usize] >= 1),
                )
                .map(|(to, _, price)| (to, price.total))
                .or_else(|| {
                    known_techs
                        .is_empty()
                        .then(|| u.upgrade_to.zip(u.upgrade_cost))
                        .flatten()
                });
                let Some((to, cost)) = plan else {
                    continue;
                };
                if gold < cost {
                    continue;
                }
                if has_supply
                    && let Some(need) = resources::unit_upgrade_need_for(u.kind, to)
                    && (!revealed[need as usize] || spare[need as usize] < 1)
                {
                    continue;
                }
                gold -= cost;
                if has_supply {
                    if let Some(old_r) = resources::unit_need(u.kind) {
                        spare[old_r as usize] += 1;
                    }
                    if let Some(new_r) = resources::unit_need(to) {
                        spare[new_r as usize] -= 1;
                    }
                    if u.siege
                        && data::built_in_siege(to)
                        && let Some(r) = resources::siege_need()
                    {
                        spare[r as usize] += 1;
                    }
                }
            }
            Order::UpgradeSiege { .. } => {
                if !u.siege
                    && let Some(offer) = u.siege_offer.as_deref()
                    && offer.blocker.is_none()
                    && gold >= offer.price.total
                {
                    if has_supply
                        && let Some(r) = resources::siege_need()
                        && (!revealed[r as usize] || spare[r as usize] < 1)
                    {
                        continue;
                    }
                    gold -= offer.price.total;
                    if has_supply && let Some(r) = resources::siege_need() {
                        spare[r as usize] -= 1;
                    }
                }
            }
            _ => {}
        }
    }

    (disbanded_units, disbanded_aircraft, gold)
}

struct SimCity<'a> {
    view: &'a CityView,
    population: i32,
    producing: Option<ProductionItem>,
    production_queue: Vec<ProductionItem>,
    production_stored: i32,
    production_banked: BTreeMap<ProductionItem, i32>,
    buildings: Vec<BuildingKind>,
    territory: Vec<Hex>,
    grown_tiles: Vec<Hex>,
    yields_dirty: bool,
}

impl<'a> SimCity<'a> {
    fn take_banked(&mut self, item: ProductionItem) -> i32 {
        self.production_banked.remove(&item).unwrap_or(0)
    }

    fn bank(&mut self, item: ProductionItem, progress: i32) {
        if progress <= 0 {
            return;
        }
        let entry = self.production_banked.entry(item).or_insert(0);
        *entry = legatum_core::validation::add_stored(*entry, progress);
    }

    fn carries_to(&self, item: ProductionItem) -> bool {
        matches!(
            (self.producing, item),
            (
                Some(ProductionItem::Unit { unit: old }),
                ProductionItem::Unit { unit: new }
            ) if data::is_newer_form(old, new)
        )
    }

    /// Mirrors `legatum_core::state::City::switch_production_for`.
    fn switch_production_for(&mut self, next: Option<ProductionItem>, egypt: bool) {
        if self.producing == next {
            return;
        }
        let upgrade = next.is_some_and(|item| self.carries_to(item));
        let previous = std::mem::replace(&mut self.producing, next);
        let mut carried = self.production_stored;
        if !upgrade
            && let Some(
                old @ (ProductionItem::Unit { .. }
                | ProductionItem::Building { .. }
                | ProductionItem::Wonder { .. }
                | ProductionItem::Improvement { .. }),
            ) = previous
        {
            self.bank(old, carried);
            carried = 0;
        }
        if egypt && matches!(next, Some(ProductionItem::Building { .. })) {
            carried = 0;
        }
        self.production_stored = carried.saturating_add(match next {
            Some(
                item @ (ProductionItem::Unit { .. }
                | ProductionItem::Building { .. }
                | ProductionItem::Wonder { .. }
                | ProductionItem::Improvement { .. }),
            ) => self.take_banked(item),
            _ => 0,
        });
    }

    fn install_building(&mut self, building: BuildingKind) {
        self.buildings
            .retain(|b| data::building_family(*b) != data::building_family(building));
        self.buildings.push(building);
    }

    fn is_idle_tier(&self, tier: BuildingKind) -> bool {
        let Some(d) = self.view.detail.as_ref() else {
            return false;
        };
        let mut at = Some(tier);
        while let Some(building) = at {
            if d.idle_buildings.iter().any(|ib| ib.building == building) {
                return true;
            }
            at = data::building_predecessor(building);
        }
        false
    }
}

#[derive(Default)]
struct SimMapEdits {
    improved_tiles: BTreeMap<Hex, (ImprovementKind, bool)>,
    new_landmarks: BTreeSet<Hex>,
}

/// Recompute a city's per-turn yields for `item` after Phase 1 purchases (`BuyItem` of a
/// building/improvement/wonder, `BuyTile`, population change, or `SetScienceConversion`),
/// mirroring `legatum_core::economy::yields_base` + `yields_for_item` using core's pure yield
/// helpers.
#[allow(clippy::too_many_arguments)]
fn sim_city_yields(
    view: &PlayerView,
    sim: &SimCity<'_>,
    item: Option<ProductionItem>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    science_conversion: ScienceConversion,
    tomb_stopped: bool,
    edits: &SimMapEdits,
) -> Yields {
    let c = sim.view;
    let Some(d) = c.detail.as_ref() else {
        return Yields::ZERO;
    };
    if d.resistance > 0 || c.occupation_lock.is_some() {
        return Yields::ZERO;
    }
    let knows = |tech: TechId| known_techs.contains(&tech);
    let center_tile = view.tile(c.pos);
    let center_terrain = center_tile
        .and_then(|t| t.terrain)
        .map(|tr| data::terrain_yields(faction, tr))
        .unwrap_or(Yields::ZERO);
    let mut total = data::CITY_CENTER_YIELDS + center_terrain;
    if center_tile.is_some_and(TileView::has_river) {
        total.food += legatum_core::rivers::RIVER_CITY_FOOD;
    }
    if let Some(tile) = center_tile
        && tile.landmark.is_none()
        && !edits.new_landmarks.contains(&c.pos)
        && let Some(r) = tile.resource
    {
        total += improvements::resource_yields(r, knows);
    }

    for &h in &sim.territory {
        if h == c.pos || h.distance(c.pos) > data::CITY_WORK_RADIUS {
            continue;
        }
        let Some(tile) = view.tile(h) else {
            continue;
        };
        if tile.blocked || tile_occupied_by_enemy_view(view, h) {
            continue;
        }
        if tile.landmark.is_some() || edits.new_landmarks.contains(&h) {
            continue;
        }
        if let Some(terrain) = tile.terrain {
            total += data::terrain_yields(faction, terrain);
            if tile.has_river() && terrain.is_land() && terrain.move_cost().is_some() {
                total.food += legatum_core::rivers::RIVER_TILE_FOOD;
            }
        }
        if let Some(&(kind, is_res)) = edits.improved_tiles.get(&h) {
            if is_res {
                if let Some(r) = tile.resource {
                    total += improvements::resource_yields(r, knows);
                }
            } else {
                total += improvements::terrain_yields(kind, knows);
            }
        } else if let Some(imp) = tile.improvement
            && !imp.pillaged
        {
            if let Some(r) = tile.resource
                && imp.kind == improvements::kind_for(r)
            {
                total += improvements::resource_yields(r, knows);
            } else {
                total += improvements::terrain_yields(imp.kind, knows);
            }
        }
    }

    let production_floor = (data::CITY_MIN_PRODUCTION - total.production).max(0);
    total.production += production_floor;
    total.science += sim.population / 2;
    if c.is_capital {
        total += Yields::new(0, 2, 0, data::CAPITAL_BASE_SCIENCE);
    }

    for &b in &sim.buildings {
        let mut tier = Some(b);
        while let Some(building) = tier {
            if !sim.is_idle_tier(building) {
                total += view
                    .rule_experiments
                    .building_stats_for(faction, building)
                    .yields;
            }
            tier = data::building_predecessor(building);
        }
    }

    let rules = view.rule_experiments;
    if faction == Faction::Germany && !rules.rule_off(FactionRule::GermanyIndustryFood) {
        let mut count = 0;
        for &built in &sim.buildings {
            let mut tier = Some(built);
            while let Some(building) = tier {
                if data::is_production_building(building) {
                    count += 1;
                }
                tier = data::building_predecessor(building);
            }
        }
        total.food -= count;
    }

    if knows(TechId::Irrigation) {
        total.food += data::IRRIGATION_FOOD;
    }
    if knows(TechId::FusionPower) {
        total.production += 5;
    }
    if knows(TechId::Philosophy) {
        total.science += 1;
    }
    if knows(TechId::CropRotation) && data::has_building(&sim.buildings, BuildingKind::Granary) {
        total.food += 1;
    }
    if knows(TechId::Guilds) && data::has_building(&sim.buildings, BuildingKind::Workshop) {
        total.production += 1;
    }
    if knows(TechId::AssemblyLine)
        && data::has_building(&sim.buildings, BuildingKind::Factory)
        && !sim.is_idle_tier(BuildingKind::Factory)
    {
        total.production += 2;
    }
    if knows(TechId::PrintingPress) && data::has_building(&sim.buildings, BuildingKind::Market) {
        total.gold += 1;
    }
    if knows(TechId::PrintingPress) && data::has_building(&sim.buildings, BuildingKind::Library) {
        total.science += 1;
    }
    if knows(TechId::Electricity) && data::has_building(&sim.buildings, BuildingKind::University) {
        total.science += 1;
    }

    if faction == Faction::India {
        if !rules.rule_off(FactionRule::IndiaFood) {
            total.food += data::INDIA_NETWORK_FOOD;
        }
        let neighbors = view
            .cities
            .iter()
            .filter(|other| {
                other.owner == view.me
                    && other.id != c.id
                    && other.pos.distance(c.pos) <= data::INDIA_NETWORK_RADIUS
            })
            .count() as i32;
        if neighbors > 0 && !rules.rule_off(FactionRule::IndiaNetwork) {
            let percent = neighbors * data::INDIA_NETWORK_PERCENT_PER_CITY;
            total.food += (total.food * percent + 50) / 100;
            total.production += (total.production * percent + 50) / 100;
        }
        if let Some(capital) = view
            .cities
            .iter()
            .find(|x| x.owner == view.me && x.is_capital)
            .filter(|_| !rules.rule_off(FactionRule::IndiaCorruption))
        {
            let beyond = (capital.pos.distance(c.pos) - data::INDIA_CAPITAL_RADIUS).max(0);
            if beyond > 0 {
                let loss = data::india_distance_loss_percent(beyond);
                total = total.percent(100 - loss);
            }
        }
        total.production = total.production.max(data::CITY_MIN_PRODUCTION);
    }

    if knows(TechId::RecursiveAi) {
        total.production += total.production * 20 / 100;
    }

    let base = total;
    for &h in &sim.territory {
        if let Some(wonder) = view.tile(h).and_then(|t| t.wonder) {
            total += wonder.bonus(base);
        }
    }

    if faction == Faction::Egypt && rules.egypt_nile() {
        if total.food > 0 {
            let pct = rules.egypt_nile_food_percent();
            total.food += (i64::from(total.food) * i64::from(pct - 100) / 100) as i32;
        }
        total.production = 0;
        if economy::egypt_nile_builds(item) {
            let surplus = total.food - data::FOOD_PER_POP * sim.population;
            if surplus > 0 {
                let pct = rules.egypt_nile_build_percent();
                total.production += (i64::from(surplus) * i64::from(pct) / 100) as i32;
            }
        }
    }
    if faction == Faction::Inca && rules.inca_mita() && total.production > 0 {
        total.production += (i64::from(total.production)
            * i64::from(data::INCA_MITA_PRODUCTION_PERCENT)
            / 100) as i32;
    }
    let decadence = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map_or(0, |p| p.decadence_percent);
    if decadence > 0 {
        total = total - economy::decadence_cut(total, decadence);
    }
    if legatum_core::eras::all_researched(known_techs)
        && science_conversion == ScienceConversion::Production
    {
        total.production += total.science / 2;
    }
    if tomb_stopped {
        total.production = 0;
    }
    total
}

/// Apply a completed or purchased tile improvement to `edits` and `spare` strategic supply.
#[allow(clippy::too_many_arguments)]
fn sim_apply_improvement(
    view: &PlayerView,
    tile: Hex,
    improvement: ImprovementKind,
    faction: Faction,
    has_supply: bool,
    revealed: &[bool; Resource::ALL.len()],
    levied: &[bool; Resource::ALL.len()],
    spare: &mut [i32; Resource::ALL.len()],
    edits: &mut SimMapEdits,
) {
    let res = view
        .tile(tile)
        .and_then(|t| t.resource)
        .filter(|r| improvements::kind_for(*r) == improvement);
    let is_res = res.is_some();
    if has_supply
        && let Some(r) = res.filter(|r| resources::is_strategic(*r))
        && revealed[r as usize]
        && !levied[r as usize]
        && !tile_occupied_by_enemy_view(view, tile)
    {
        let was_mined = view
            .tile(tile)
            .and_then(|t| t.improvement)
            .is_some_and(|imp| !imp.pillaged && imp.kind == improvement)
            || edits.improved_tiles.get(&tile).is_some_and(|&(_, was)| was);
        if !was_mined {
            spare[r as usize] +=
                resources::mine_supply_gain(faction, view.rule_experiments.faction_rules_off);
        }
    }
    edits.improved_tiles.insert(tile, (improvement, is_res));
}

/// Mirrors `legatum_core::rules::cities::next_release` on `PlayerView` + `SimCity`: prefers the
/// lowest-value unworked grown tile (beyond `CITY_WORK_RADIUS`), else the most recently claimed
/// grown tile, breaking ties toward the more recent claim.
fn sim_next_release(
    view: &PlayerView,
    sim: &SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
) -> Option<Hex> {
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);
    let knows = |t: TechId| known_techs.contains(&t);
    let held: Vec<(usize, Hex)> = sim
        .grown_tiles
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, h)| sim.territory.contains(h))
        .filter(|(_, h)| {
            !edits.new_landmarks.contains(h)
                && !view.tile(*h).is_some_and(|t| {
                    t.landmark
                        .is_some_and(|site| data::is_great_work(site.building))
                })
        })
        .collect();
    let keep_value = |h: Hex| {
        let Some(t) = view.tile(h) else {
            return 0;
        };
        let strategic = t
            .resource
            .is_some_and(|r| resources::is_strategic(r) && resources::known_to(r, known_techs));
        let mut potential = if t.landmark.is_some() || edits.new_landmarks.contains(&h) {
            Yields::ZERO
        } else {
            let terrain_y = t
                .terrain
                .map_or(Yields::ZERO, |tr| data::terrain_yields(faction, tr));
            let river_y = if t.has_river()
                && t.terrain
                    .is_some_and(|tr| tr.is_land() && tr.move_cost().is_some())
            {
                Yields::new(legatum_core::rivers::RIVER_TILE_FOOD, 0, 0, 0)
            } else {
                Yields::ZERO
            };
            let resource_y = t
                .resource
                .map_or(Yields::ZERO, |r| improvements::resource_yields(r, knows));
            terrain_y + river_y + resource_y
        };
        if no_gold {
            potential.gold = 0;
        }
        economy::tile_score(potential, legatum_core::CityFocus::Balanced)
            + if strategic { 100 } else { 0 }
    };
    held.iter()
        .filter(|(_, h)| h.distance(sim.view.pos) > data::CITY_WORK_RADIUS)
        .min_by_key(|(i, h)| (keep_value(*h), std::cmp::Reverse(*i)))
        .or(held.last())
        .map(|(_, h)| *h)
}

/// Mirrors `legatum_core::rules::cities::shrink_territory`: immediately releases excess grown
/// tiles above `population - 1` (e.g. Russian Mass Conscription), updating territory, landmark
/// buildings, and strategic supply.
#[allow(clippy::too_many_arguments)]
fn sim_shrink_territory(
    view: &PlayerView,
    sim: &mut SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    has_supply: bool,
    revealed: &[bool; Resource::ALL.len()],
    levied: &[bool; Resource::ALL.len()],
    spare: &mut [i32; Resource::ALL.len()],
    edits: &SimMapEdits,
) {
    sim.grown_tiles.retain(|h| {
        sim.territory.contains(h)
            && !edits.new_landmarks.contains(h)
            && !view.tile(*h).is_some_and(|t| {
                t.landmark
                    .is_some_and(|site| data::is_great_work(site.building))
            })
    });
    let target = (sim.population - 1).max(0) as usize;
    while sim.grown_tiles.len() > target {
        let Some(tile) = sim_next_release(view, sim, faction, known_techs, edits) else {
            break;
        };
        if let Some(t) = view.tile(tile) {
            if let Some(site) = t.landmark
                && site.city == sim.view.id
            {
                sim.buildings.retain(|b| *b != site.building);
            }
            if has_supply
                && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                && revealed[r as usize]
                && !levied[r as usize]
                && !tile_occupied_by_enemy_view(view, tile)
            {
                let mined = match edits.improved_tiles.get(&tile) {
                    Some(&(_, is_res)) => is_res,
                    None => t
                        .improvement
                        .is_some_and(|imp| !imp.pillaged && imp.kind == improvements::kind_for(r)),
                };
                spare[r as usize] -= resources::deposit_supply(
                    faction,
                    view.rule_experiments.faction_rules_off,
                    mined,
                );
            }
        }
        sim.grown_tiles.retain(|h| *h != tile);
        sim.territory.retain(|h| *h != tile);
    }
}

/// Whether `item` is permanently invalid for `sim` (mirrors `economy::production_blocker`).
#[allow(clippy::too_many_arguments)]
fn sim_item_invalid(
    view: &PlayerView,
    sim: &SimCity<'_>,
    buildings: &[BuildingKind],
    item: ProductionItem,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
    starting: bool,
) -> bool {
    let Some(d) = sim.view.detail.as_ref() else {
        return true;
    };
    let opt = d.options.iter().find(|o| o.item == item);
    let base_allowed = (!starting && d.producing == Some(item))
        || opt.is_some()
        || d.population_unlocks
            .iter()
            .any(|u| u.item == item && sim.population >= u.population)
        || (matches!(
            item,
            ProductionItem::Building { .. } | ProductionItem::Wonder { .. }
        ) && d.unavailable.iter().any(|u| {
            u.item == item
                && u.prerequisite_building
                    .is_some_and(|req| data::has_building(buildings, req))
        }))
        || matches!(
            item,
            ProductionItem::Improvement { tile, .. }
                if sim.territory.contains(&tile)
                    && !d.territory.contains(&tile)
                    && tile != sim.view.pos
                    && tile.distance(sim.view.pos) <= data::CITY_WORK_RADIUS
        );
    if !base_allowed {
        return true;
    }
    let check_building_pop =
        starting || (faction == Faction::Egypt && view.rule_experiments.egypt_construction());
    match item {
        ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        } => false,
        ProductionItem::Building { building } => {
            data::has_building(buildings, building)
                || (check_building_pop && data::building_min_population(building) > sim.population)
        }
        ProductionItem::Wonder { building, tile } => {
            data::has_building(buildings, building)
                || (check_building_pop && data::building_min_population(building) > sim.population)
                || edits.new_landmarks.contains(&tile)
                || (!d.territory.is_empty() && !sim.territory.contains(&tile))
        }
        ProductionItem::Unit { .. } => {
            let consumes_pop = opt.map_or_else(
                || economy::consumes_population_for(&view.rule_experiments, faction, item),
                |o| o.consumes_population,
            );
            consumes_pop && sim.population < data::SETTLER_MIN_POP
        }
        ProductionItem::Improvement { improvement, tile } => {
            edits.new_landmarks.contains(&tile)
                || (!d.territory.is_empty() && !sim.territory.contains(&tile))
                || edits
                    .improved_tiles
                    .get(&tile)
                    .is_some_and(|&(k, _)| k == improvement)
                || view.tile(tile).is_some_and(|t| {
                    t.landmark.is_some()
                        || t.improvement.is_some_and(|imp| {
                            !imp.pillaged
                                && t.resource
                                    .filter(|r| resources::known_to(*r, known_techs))
                                    .is_none_or(|r| imp.kind == improvements::kind_for(r))
                        })
                })
        }
        ProductionItem::Project { .. } => false,
    }
}

/// Whether `item` is temporarily placement-blocked for `sim` (mirrors `economy::placement_blocker`).
fn sim_placement_blocked(
    view: &PlayerView,
    units: &[(PlayerId, Hex, bool)],
    aircraft_counts: &BTreeMap<CityId, usize>,
    air_cap: usize,
    sim: &SimCity<'_>,
    item: ProductionItem,
) -> bool {
    let ProductionItem::Unit { unit } = item else {
        return false;
    };
    if data::is_aircraft(unit) {
        return aircraft_counts.get(&sim.view.id).copied().unwrap_or(0) >= air_cap;
    }
    if view.tiles.is_empty() {
        return sim
            .view
            .detail
            .as_ref()
            .and_then(|d| d.options.iter().find(|o| o.item == item))
            .is_some_and(|o| o.no_room);
    }
    spawn_tile_view(view, units, sim.view.pos, unit).is_none()
}

/// Whether starting `item` in `sim` is blocked by strategic supply or an idle lower building tier
/// (mirrors `legatum_core::resources::start_blocker`).
fn sim_start_supply_blocked(
    view: &PlayerView,
    sim: &SimCity<'_>,
    item: ProductionItem,
    has_supply: bool,
    revealed: &[bool; Resource::ALL.len()],
    spare: &[i32; Resource::ALL.len()],
) -> bool {
    let Some(new_need) = item_supply_need(view, item) else {
        return false;
    };
    if let ProductionItem::Building { building } = item
        && let Some(below) = data::building_predecessor(building)
        && sim.is_idle_tier(below)
    {
        return true;
    }
    if !has_supply {
        return false;
    }
    let old_need = sim.producing.and_then(|prev| item_supply_need(view, prev));
    let returned = i32::from(old_need == Some(new_need));
    !revealed[new_need as usize] || spare[new_need as usize] + returned < 1
}

/// Mirrors `legatum_core::rules::cities::advance_queue`.
#[allow(clippy::too_many_arguments)]
fn advance_sim_queue(
    view: &PlayerView,
    sim: &mut SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    units: &[(PlayerId, Hex, bool)],
    aircraft_counts: &BTreeMap<CityId, usize>,
    air_cap: usize,
    has_supply: bool,
    revealed: &[bool; Resource::ALL.len()],
    spare: &mut [i32; Resource::ALL.len()],
    edits: &SimMapEdits,
) {
    let mut skipped = Vec::new();
    let count = sim.production_queue.len();
    for _ in 0..count {
        if sim.producing.is_some() {
            break;
        }
        let item = sim.production_queue.remove(0);
        if sim_item_invalid(
            view,
            sim,
            &sim.buildings,
            item,
            faction,
            known_techs,
            edits,
            true,
        ) {
            continue;
        }
        if sim_placement_blocked(view, units, aircraft_counts, air_cap, sim, item)
            || sim_start_supply_blocked(view, sim, item, has_supply, revealed, spare)
        {
            skipped.push(item);
            continue;
        }
        if has_supply && let Some(r) = item_supply_need(view, item) {
            spare[r as usize] -= 1;
        }
        let egypt = matches!(item, ProductionItem::Building { .. })
            && faction == Faction::Egypt
            && view.rule_experiments.egypt_construction();
        sim.switch_production_for(Some(item), egypt);
    }
    skipped.append(&mut sim.production_queue);
    sim.production_queue = skipped;
}

/// TS `projectedPopulationForRaze` (`app/src/razeLosses.ts`): projected population entering this
/// turn's raze tick, accounting for pre-city disbands/upgrades (freed spawn tiles, strategic
/// supply with upgrade-target fallback, treasury, and lower live Settler count), queued city
/// orders (`SetProduction`, `SetProductionQueue`, `BuyItem`, `BuyTile`), Phase 2 air rebases and
/// aircraft upgrades (plus an optional candidate rebase `(from, to)` for `rebase_options`, kept
/// separate from ordinary idle-city forecasts), and Phase 6 ordered city completions and queue
/// advancement in city-id order (matching
/// `legatum_core::rules::cities::projected_raze_lost_aircraft`).
fn projected_population_for_raze_with_rebase(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
    candidate_rebase: Option<(CityId, CityId)>,
) -> i32 {
    if city.owner != view.me {
        return city.population;
    }

    let me_player = view.players.iter().find(|p| p.id == view.me);
    let faction = me_player.map_or(Faction::Switzerland, |p| p.faction);
    let known_techs: KindSet<TechId> = view.research.known.iter().copied().collect();
    let has_supply = !view.supply.is_empty();
    let mut revealed = [false; Resource::ALL.len()];
    let mut spare = [0i32; Resource::ALL.len()];
    for sv in view.supply.iter() {
        let idx = sv.resource as usize;
        revealed[idx] = sv.revealed;
        spare[idx] = sv.spare;
    }
    let mut levied = [false; Resource::ALL.len()];
    if let Some(levy) = me_player.and_then(|p| p.levy.as_ref()) {
        for &r in &levy.resources {
            levied[r as usize] = true;
        }
    }

    let (disbanded_units, disbanded_aircraft, mut gold) = project_pre_city_unit_orders(
        view,
        orders,
        faction,
        &known_techs,
        has_supply,
        &revealed,
        &mut spare,
    );

    let air_cap = data::air_base_cap(&known_techs);
    let has_military_science = known_techs.contains(&TechId::MilitaryScience);
    let gold_percent = if faction == Faction::Switzerland
        && !view.rule_experiments.rule_off(FactionRule::SwissCheapBuys)
    {
        data::SWISS_BUY_PERCENT
    } else {
        data::BUY_COST_PERCENT
    };
    let discount_percent = if known_techs.contains(&TechId::Banking) {
        data::BANKING_BUY_DISCOUNT_PERCENT
    } else {
        0
    };

    let mut units: Vec<(PlayerId, Hex, bool)> = view
        .units
        .iter()
        .filter(|u| !disbanded_units.contains(&u.id))
        .map(|u| (u.owner, u.pos, u.military))
        .collect();
    let mut aircraft_counts: BTreeMap<CityId, usize> = BTreeMap::new();
    let mut aircraft_city: BTreeMap<UnitId, CityId> = BTreeMap::new();
    let mut aircraft_kind: BTreeMap<UnitId, UnitKind> = BTreeMap::new();
    for a in &view.aircraft {
        if !disbanded_aircraft.contains(&a.id) {
            *aircraft_counts.entry(a.city).or_insert(0) += 1;
            if a.owner == view.me {
                aircraft_city.insert(a.id, a.city);
                aircraft_kind.insert(a.id, a.kind);
            }
        }
    }
    let initial_live_settlers = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.kind == UnitKind::Settler)
        .count() as i32;
    let mut live_settlers = view
        .units
        .iter()
        .filter(|u| {
            u.owner == view.me && u.kind == UnitKind::Settler && !disbanded_units.contains(&u.id)
        })
        .count() as i32;

    let mut own_cities: Vec<&CityView> =
        view.cities.iter().filter(|c| c.owner == view.me).collect();
    own_cities.sort_by_key(|c| c.id);
    let own_city_count = own_cities.len() as i32;
    let settler_cost = |settlers: i32| {
        let scale = (own_city_count + settlers - 1).max(0);
        economy::settler_production_cost_for(
            &view.rule_experiments,
            faction,
            has_military_science,
            scale,
        )
    };

    let mut sim_cities: BTreeMap<CityId, SimCity<'_>> = own_cities
        .iter()
        .map(|&c| {
            let mut production_banked: BTreeMap<ProductionItem, i32> = c
                .detail
                .as_ref()
                .map(|d| {
                    d.production_banked
                        .iter()
                        .map(|b| (b.item, b.progress))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(d) = c.detail.as_ref() {
                for opt in &d.options {
                    if opt.production_banked > 0 {
                        production_banked
                            .entry(opt.item)
                            .or_insert(opt.production_banked);
                    }
                }
            }
            (
                c.id,
                SimCity {
                    view: c,
                    population: c.population,
                    producing: c.detail.as_ref().and_then(|d| d.producing),
                    production_queue: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.production_queue.clone()),
                    production_stored: c.detail.as_ref().map_or(0, |d| d.production_stored),
                    production_banked,
                    buildings: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.buildings.clone()),
                    territory: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.territory.clone()),
                    grown_tiles: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.grown_tiles.clone()),
                    yields_dirty: false,
                },
            )
        })
        .collect();

    // Phase 1 city orders in list order (mirrors `validate_city_orders_with_evacuations`).
    let mut bought: BTreeSet<CityId> = BTreeSet::new();
    let mut claimed_tiles: BTreeSet<Hex> = BTreeSet::new();
    let mut edits = SimMapEdits::default();
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);
    let original_conversion = view.research.science_conversion;
    let mut effective_conversion = original_conversion;

    for order in orders {
        match order {
            Order::SetScienceConversion { to } => {
                if legatum_core::eras::all_researched(&known_techs)
                    && !(*to == ScienceConversion::Gold && no_gold)
                {
                    effective_conversion = *to;
                }
            }
            Order::SetProduction { city: cid, item } => {
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                if sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    *item,
                    faction,
                    &known_techs,
                    &edits,
                    true,
                ) {
                    continue;
                }
                if sim.producing != Some(*item) {
                    if sim_start_supply_blocked(view, sim, *item, has_supply, &revealed, &spare) {
                        continue;
                    }
                    if has_supply {
                        if let Some(old_r) =
                            sim.producing.and_then(|prev| item_supply_need(view, prev))
                        {
                            spare[old_r as usize] += 1;
                        }
                        if let Some(new_r) = item_supply_need(view, *item) {
                            spare[new_r as usize] -= 1;
                        }
                    }
                    let egypt = matches!(item, ProductionItem::Building { .. })
                        && faction == Faction::Egypt
                        && view.rule_experiments.egypt_construction();
                    sim.switch_production_for(Some(*item), egypt);
                }
                sim.production_queue.clear();
            }
            Order::SetProductionQueue { city: cid, queue } => {
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                if queue.len() > 50 {
                    continue;
                }
                let mut projected_buildings = sim.buildings.clone();
                let mut valid = true;
                for (index, &item) in queue.iter().enumerate() {
                    let continuing = index == 0 && sim.producing == Some(item);
                    if sim_item_invalid(
                        view,
                        sim,
                        &projected_buildings,
                        item,
                        faction,
                        &known_techs,
                        &edits,
                        !continuing,
                    ) {
                        valid = false;
                        break;
                    }
                    if index == 0
                        && !continuing
                        && sim_start_supply_blocked(view, sim, item, has_supply, &revealed, &spare)
                    {
                        valid = false;
                        break;
                    }
                    if let ProductionItem::Building { building }
                    | ProductionItem::Wonder { building, .. } = item
                        && building != BuildingKind::UpgradeWalls
                    {
                        projected_buildings.retain(|b| {
                            data::building_family(*b) != data::building_family(building)
                        });
                        projected_buildings.push(building);
                    }
                }
                if !valid {
                    continue;
                }
                let next = queue.first().copied();
                if sim.producing != next {
                    if has_supply {
                        if let Some(old_r) =
                            sim.producing.and_then(|prev| item_supply_need(view, prev))
                        {
                            spare[old_r as usize] += 1;
                        }
                        if let Some(new_r) = next.and_then(|item| item_supply_need(view, item)) {
                            spare[new_r as usize] -= 1;
                        }
                    }
                    let egypt = next.is_some_and(|item| {
                        matches!(item, ProductionItem::Building { .. })
                            && faction == Faction::Egypt
                            && view.rule_experiments.egypt_construction()
                    });
                    sim.switch_production_for(next, egypt);
                }
                sim.production_queue = queue.iter().skip(1).copied().collect();
            }
            Order::BuyItem { city: cid, item } => {
                if no_gold
                    || matches!(item, ProductionItem::Project { .. })
                    || economy::is_unbuyable(*item)
                {
                    continue;
                }
                if faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction()
                    && matches!(item, ProductionItem::Building { .. })
                {
                    continue;
                }
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                if bought.contains(cid)
                    || sim.view.occupation_lock.is_some()
                    || sim.view.detail.as_ref().is_some_and(|d| d.resistance > 0)
                {
                    continue;
                }
                if *item
                    == (ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    })
                    && sim.view.detail.as_ref().is_some_and(|d| d.walls_blocked)
                {
                    continue;
                }
                let opt = sim
                    .view
                    .detail
                    .as_ref()
                    .and_then(|d| d.options.iter().find(|x| x.item == *item));
                let is_settler = matches!(
                    item,
                    ProductionItem::Unit {
                        unit: UnitKind::Settler
                    }
                );
                if let Some(o) = opt {
                    if matches!(
                        o.buy_block,
                        Some(
                            BuyBlock::AlreadyBought
                                | BuyBlock::Resistance
                                | BuyBlock::NotBuyable
                                | BuyBlock::WallsNeedProduction
                                | BuyBlock::EgyptBuildingsNeedFood
                                | BuyBlock::UnderThreat
                        )
                    ) {
                        continue;
                    }
                } else if !(is_settler
                    && sim.population >= data::SETTLER_MIN_POP
                    && sim
                        .view
                        .detail
                        .as_ref()
                        .is_some_and(|d| d.unavailable.iter().any(|u| u.item == *item)))
                {
                    continue;
                }
                if sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    *item,
                    faction,
                    &known_techs,
                    &edits,
                    true,
                ) {
                    continue;
                }
                let consumes_pop = opt.map_or(is_settler, |x| x.consumes_population);
                if consumes_pop && sim.population < data::SETTLER_MIN_POP {
                    continue;
                }
                let need = item_supply_need(view, *item);
                if has_supply && let Some(r) = need {
                    let except = i32::from(sim.producing == Some(*item));
                    if !revealed[r as usize] || spare[r as usize] + except < 1 {
                        continue;
                    }
                }
                let buy_cost = if let Some(o) = opt {
                    let cost = if is_settler && live_settlers != initial_live_settlers {
                        Some(economy::buy_gold_price(
                            settler_cost(live_settlers),
                            gold_percent,
                            discount_percent,
                        ))
                    } else {
                        o.buy_cost
                    };
                    let Some(cost) = cost else {
                        continue;
                    };
                    if gold < cost {
                        continue;
                    }
                    Some(cost)
                } else {
                    None
                };
                let spawned = if let ProductionItem::Unit { unit } = *item {
                    if data::is_aircraft(unit) {
                        if aircraft_counts.get(cid).copied().unwrap_or(0) >= air_cap {
                            continue;
                        }
                        None
                    } else if !view.tiles.is_empty() {
                        let Some(h) = spawn_tile_view(view, &units, sim.view.pos, unit) else {
                            continue;
                        };
                        Some((h, data::unit_stats(unit).military))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(cost) = buy_cost {
                    gold -= cost;
                }
                bought.insert(*cid);
                if let ProductionItem::Unit { unit } = *item
                    && data::is_aircraft(unit)
                {
                    *aircraft_counts.entry(*cid).or_insert(0) += 1;
                }
                if let Some((h, military)) = spawned {
                    units.push((view.me, h, military));
                }
                let is_russia_conscription = economy::russia_conscription_applies_for(
                    &view.rule_experiments,
                    faction,
                    *item,
                );
                if consumes_pop && sim.population >= data::SETTLER_MIN_POP {
                    sim.population -= 1;
                    sim.yields_dirty = true;
                    if is_russia_conscription {
                        sim_shrink_territory(
                            view,
                            sim,
                            faction,
                            &known_techs,
                            has_supply,
                            &revealed,
                            &levied,
                            &mut spare,
                            &edits,
                        );
                    }
                }
                if is_settler {
                    live_settlers += 1;
                }
                match *item {
                    ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    } => {}
                    ProductionItem::Building { building } => {
                        sim.install_building(building);
                        sim.yields_dirty = true;
                    }
                    ProductionItem::Wonder { building, tile } => {
                        sim.install_building(building);
                        edits.new_landmarks.insert(tile);
                        sim.yields_dirty = true;
                    }
                    ProductionItem::Improvement { improvement, tile } => {
                        sim_apply_improvement(
                            view,
                            tile,
                            improvement,
                            faction,
                            has_supply,
                            &revealed,
                            &levied,
                            &mut spare,
                            &mut edits,
                        );
                        sim.yields_dirty = true;
                    }
                    _ => {}
                }
                let is_non_unit = matches!(
                    item,
                    ProductionItem::Building { .. }
                        | ProductionItem::Wonder { .. }
                        | ProductionItem::Improvement { .. }
                );
                let was_active = is_non_unit && sim.producing == Some(*item);
                if has_supply
                    && let Some(r) = need
                    && !was_active
                {
                    spare[r as usize] -= 1;
                }
                if is_non_unit {
                    if was_active {
                        sim.producing = None;
                        advance_sim_queue(
                            view,
                            sim,
                            faction,
                            &known_techs,
                            &units,
                            &aircraft_counts,
                            air_cap,
                            has_supply,
                            &revealed,
                            &mut spare,
                            &edits,
                        );
                    } else {
                        let banked = sim.take_banked(*item);
                        sim.production_stored =
                            legatum_core::validation::add_stored(sim.production_stored, banked);
                    }
                    if *item
                        == (ProductionItem::Building {
                            building: BuildingKind::UpgradeWalls,
                        })
                    {
                        if !was_active
                            && let Some(first) =
                                sim.production_queue.iter().position(|q| *q == *item)
                        {
                            sim.production_queue.remove(first);
                        }
                    } else {
                        sim.production_queue.retain(|q| *q != *item);
                    }
                }
            }
            Order::BuyTile { city: cid, tile } => {
                if no_gold || claimed_tiles.contains(tile) {
                    continue;
                }
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                if bought.contains(cid)
                    || sim.view.occupation_lock.is_some()
                    || sim
                        .view
                        .detail
                        .as_ref()
                        .is_some_and(|d| d.resistance > 0 || d.buy_tile_blocker.is_some())
                {
                    continue;
                }
                let Some(bt) = sim
                    .view
                    .detail
                    .as_ref()
                    .and_then(|d| d.buyable_tiles.iter().find(|t| t.tile == *tile))
                else {
                    continue;
                };
                if gold < bt.price {
                    continue;
                }
                gold -= bt.price;
                bought.insert(*cid);
                claimed_tiles.insert(*tile);
                if !sim.territory.contains(tile) {
                    sim.territory.push(*tile);
                }
                sim.yields_dirty = true;
                if has_supply
                    && let Some(t) = view.tile(*tile)
                    && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                    && revealed[r as usize]
                    && !levied[r as usize]
                    && !tile_occupied_by_enemy_view(view, *tile)
                {
                    let mined = t
                        .improvement
                        .is_some_and(|imp| !imp.pillaged && imp.kind == improvements::kind_for(r));
                    spare[r as usize] += resources::deposit_supply(
                        faction,
                        view.rule_experiments.faction_rules_off,
                        mined,
                    );
                }
            }
            _ => {}
        }
    }

    // Phase 2 air orders (rebases and aircraft upgrades) resolve in deterministic aircraft-id
    // order BEFORE Phase 6 city production, updating hangar occupancy and strategic supply
    // (mirrors `legatum_core::rules::air::project_air_orders`).
    {
        let mut seen_air: BTreeSet<UnitId> = BTreeSet::new();
        let mut queued_rebases: BTreeMap<UnitId, CityId> = BTreeMap::new();
        let mut queued_air_upgrades: BTreeMap<UnitId, Option<UnitKind>> = BTreeMap::new();
        for order in orders {
            match *order {
                Order::DisbandUnit { unit } => {
                    seen_air.insert(unit);
                }
                Order::Rebase { plane, to } if seen_air.insert(plane) => {
                    queued_rebases.insert(plane, to);
                }
                Order::UpgradeAircraft { plane, to } if seen_air.insert(plane) => {
                    queued_air_upgrades.insert(plane, to);
                }
                Order::AirStrike { plane, .. } | Order::AirRecon { plane, .. } => {
                    seen_air.insert(plane);
                }
                _ => {}
            }
        }
        for (plane, to) in queued_rebases {
            let Some(&from) = aircraft_city.get(&plane) else {
                continue;
            };
            if to == from {
                continue;
            }
            let Some(dest) = sim_cities.get(&to) else {
                continue;
            };
            if effective_razing(dest.view, orders) && dest.population <= 1 {
                continue;
            }
            if aircraft_counts.get(&to).copied().unwrap_or(0) >= air_cap {
                continue;
            }
            if let Some(c) = aircraft_counts.get_mut(&from) {
                *c = c.saturating_sub(1);
            }
            *aircraft_counts.entry(to).or_insert(0) += 1;
            aircraft_city.insert(plane, to);
        }
        for (plane, via) in queued_air_upgrades {
            let Some(&old_kind) = aircraft_kind.get(&plane) else {
                continue;
            };
            let Some((to, _, price)) = legatum_core::rules::units::upgrade_plan_for(
                faction,
                view.rule_experiments.faction_rules_off,
                &known_techs,
                old_kind,
                via,
            ) else {
                continue;
            };
            if gold < price.total {
                continue;
            }
            if has_supply
                && let Some(need) = resources::unit_upgrade_need_for(old_kind, to)
                && (!revealed[need as usize] || spare[need as usize] < 1)
            {
                continue;
            }
            gold -= price.total;
            if has_supply {
                if let Some(old_r) = resources::unit_need(old_kind) {
                    spare[old_r as usize] += 1;
                }
                if let Some(new_r) = resources::unit_need(to) {
                    spare[new_r as usize] -= 1;
                }
            }
            aircraft_kind.insert(plane, to);
        }
        // Prospective candidate rebase evaluated by `rebase_options` (never applied for ordinary
        // idle-city forecasts).
        if let Some((cand_from, cand_to)) = candidate_rebase
            && cand_to != cand_from
            && let Some(dest) = sim_cities.get(&cand_to)
            && !(effective_razing(dest.view, orders) && dest.population <= 1)
            && aircraft_counts.get(&cand_to).copied().unwrap_or(0) < air_cap
        {
            if let Some(c) = aircraft_counts.get_mut(&cand_from) {
                *c = c.saturating_sub(1);
            }
            *aircraft_counts.entry(cand_to).or_insert(0) += 1;
        }
    }

    // Phase 6 production in CityId order up to `city.id` (mirrors `process_city_step` and
    // `produce` in `crates/core/src/rules/cities.rs`, including non-population completions and
    // subsequent queue advancement).
    let tomb_stopped = crate::empire_lists::tomb_on(view, orders);
    let tomb_working = view.actions.tomb.as_ref().is_some_and(|t| t.working);
    let tomb_toggled = tomb_stopped != tomb_working;
    let conversion_changed = effective_conversion != original_conversion;
    let decadence_percent = me_player.map_or(0, |p| p.decadence_percent);
    let paying_food_tribute = me_player.is_some_and(|p| p.food_tribute.is_some());

    for c in &own_cities {
        if c.id > city.id {
            break;
        }
        let sim = sim_cities.get_mut(&c.id).expect("own city");
        let Some(d) = c.detail.as_ref() else {
            continue;
        };
        if d.resistance > 0 || c.occupation_lock.is_some() {
            continue;
        }
        let egypt = matches!(sim.producing, Some(ProductionItem::Building { .. }))
            && faction == Faction::Egypt
            && view.rule_experiments.egypt_construction();
        let gate_open = sim.producing.is_some_and(|item| {
            !egypt
                || !sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    item,
                    faction,
                    &known_techs,
                    &edits,
                    false,
                )
        });
        let pre_yields = if (sim.yields_dirty || conversion_changed) && !view.tiles.is_empty() {
            Some(sim_city_yields(
                view,
                sim,
                sim.producing,
                faction,
                &known_techs,
                effective_conversion,
                tomb_stopped,
                &edits,
            ))
        } else {
            None
        };
        let food = pre_yields.map_or(d.yields.total.food, |y| y.food);
        let surplus = (food - data::FOOD_PER_POP * sim.population).max(0);
        let razing = effective_razing(c, orders);
        let growth_threshold = if sim.population == c.population {
            d.growth_threshold
        } else {
            economy::decadence_growth(data::growth_threshold(sim.population), decadence_percent)
        };
        let mut grew = false;
        if !razing && d.growth_threshold > 0 && growth_threshold > 0 {
            if egypt && gate_open && food < data::FOOD_PER_POP * sim.population {
                let balance = d
                    .food_stored
                    .saturating_add(food - data::FOOD_PER_POP * sim.population);
                if balance < 0 && sim.population > 1 {
                    sim.population -= 1;
                }
            } else if !egypt || !gate_open {
                let food_total = i64::from(d.food_stored) + i64::from(food)
                    - i64::from(data::FOOD_PER_POP) * i64::from(sim.population);
                if paying_food_tribute {
                    if food_total < 0 && sim.population > 1 {
                        sim.population -= 1;
                    }
                } else {
                    let food_stored =
                        food_total.clamp(0, i64::from(legatum_core::validation::MAX_STORED)) as i32;
                    if food_stored >= growth_threshold
                        && sim.population < legatum_core::validation::MAX_POPULATION
                    {
                        sim.population += 1;
                        grew = true;
                    } else if food_total < 0 && sim.population > 1 {
                        sim.population -= 1;
                    }
                }
            }
        }
        if !egypt || (gate_open && surplus > 0) {
            if sim.producing.is_none()
                && !sim.production_queue.is_empty()
                && !d.wonder_lost.as_ref().is_some_and(|w| w.turn == view.turn)
            {
                advance_sim_queue(
                    view,
                    sim,
                    faction,
                    &known_techs,
                    &units,
                    &aircraft_counts,
                    air_cap,
                    has_supply,
                    &revealed,
                    &mut spare,
                    &edits,
                );
            }
            // Mirrors `prepare_city_production` in `crates/core/src/rules/cities.rs`: reject any
            // active build that became permanently invalid (e.g. an improvement whose tile was
            // released by conscription) and advance the queue (restoring banked progress).
            while let Some(item) = sim.producing {
                if !sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    item,
                    faction,
                    &known_techs,
                    &edits,
                    false,
                ) {
                    break;
                }
                if has_supply && let Some(old_r) = item_supply_need(view, item) {
                    spare[old_r as usize] += 1;
                }
                sim.switch_production_for(None, false);
                advance_sim_queue(
                    view,
                    sim,
                    faction,
                    &known_techs,
                    &units,
                    &aircraft_counts,
                    air_cap,
                    has_supply,
                    &revealed,
                    &mut spare,
                    &edits,
                );
            }
            // Mirrors `defer_blocked_head`: if the active build is placement-blocked and later items
            // wait in the queue, defer it so a queued item can proceed.
            if let Some(item) = sim.producing
                && !sim.production_queue.is_empty()
                && sim_placement_blocked(view, &units, &aircraft_counts, air_cap, sim, item)
            {
                if has_supply && let Some(old_r) = item_supply_need(view, item) {
                    spare[old_r as usize] += 1;
                }
                sim.switch_production_for(None, false);
                sim.production_queue.insert(0, item);
                advance_sim_queue(
                    view,
                    sim,
                    faction,
                    &known_techs,
                    &units,
                    &aircraft_counts,
                    air_cap,
                    has_supply,
                    &revealed,
                    &mut spare,
                    &edits,
                );
            }
            if let Some(producing) = sim.producing
                && !matches!(producing, ProductionItem::Project { .. })
            {
                let opt = d.options.iter().find(|x| x.item == producing);
                let prod = if egypt {
                    surplus.saturating_mul(2)
                } else if (sim.yields_dirty || conversion_changed) && !view.tiles.is_empty() {
                    sim_city_yields(
                        view,
                        sim,
                        Some(producing),
                        faction,
                        &known_techs,
                        effective_conversion,
                        tomb_stopped,
                        &edits,
                    )
                    .production
                } else if let Some(opt) = opt {
                    let mut prod = option_production(opt, tomb_stopped, tomb_toggled);
                    if conversion_changed
                        && !tomb_stopped
                        && legatum_core::eras::all_researched(&known_techs)
                    {
                        let delta = opt.yields.total.science / 2;
                        match (original_conversion, effective_conversion) {
                            (ScienceConversion::Production, to)
                                if to != ScienceConversion::Production =>
                            {
                                prod -= delta;
                            }
                            (from, ScienceConversion::Production)
                                if from != ScienceConversion::Production =>
                            {
                                prod += delta;
                            }
                            _ => {}
                        }
                    }
                    prod
                } else if !view.tiles.is_empty() {
                    sim_city_yields(
                        view,
                        sim,
                        Some(producing),
                        faction,
                        &known_techs,
                        effective_conversion,
                        tomb_stopped,
                        &edits,
                    )
                    .production
                } else if tomb_stopped {
                    0
                } else {
                    d.yields.total.production
                };
                let is_settler = producing
                    == ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    };
                let is_repair = matches!(
                    producing,
                    ProductionItem::Improvement { improvement, tile }
                        if !edits.improved_tiles.contains_key(&tile)
                            && view.tile(tile).is_some_and(|t| {
                                t.improvement
                                    .is_some_and(|imp| imp.pillaged && imp.kind == improvement)
                            })
                );
                let cost = if is_settler {
                    if live_settlers != initial_live_settlers {
                        settler_cost(live_settlers)
                    } else if let Some(opt) = opt {
                        opt.cost
                    } else {
                        settler_cost(live_settlers)
                    }
                } else if let Some(opt) = opt {
                    opt.cost
                } else if d.producing == Some(producing)
                    && let Some(cost) = d.production_cost
                {
                    cost
                } else {
                    economy::production_cost_for(
                        &view.rule_experiments,
                        faction,
                        has_military_science,
                        producing,
                        (own_city_count + live_settlers - 1).max(0),
                        is_repair,
                    )
                };
                sim.production_stored =
                    legatum_core::validation::add_stored(sim.production_stored, prod);
                if sim.production_stored >= cost {
                    let completed = match producing {
                        ProductionItem::Unit { unit } => {
                            let consumes_pop = economy::consumes_population_for(
                                &view.rule_experiments,
                                faction,
                                producing,
                            );
                            if consumes_pop && sim.population < data::SETTLER_MIN_POP {
                                false
                            } else if data::is_aircraft(unit) {
                                if aircraft_counts.get(&c.id).copied().unwrap_or(0) >= air_cap {
                                    false
                                } else {
                                    *aircraft_counts.entry(c.id).or_insert(0) += 1;
                                    true
                                }
                            } else {
                                let spawn_hex = if view.tiles.is_empty() {
                                    opt.is_none_or(|o| !o.no_room).then_some(c.pos)
                                } else {
                                    spawn_tile_view(view, &units, c.pos, unit)
                                };
                                if let Some(spawn_hex) = spawn_hex {
                                    units.push((
                                        view.me,
                                        spawn_hex,
                                        data::unit_stats(unit).military,
                                    ));
                                    if unit == UnitKind::Settler {
                                        sim.population -= 1;
                                        live_settlers += 1;
                                    } else if economy::russia_conscription_applies_for(
                                        &view.rule_experiments,
                                        faction,
                                        producing,
                                    ) {
                                        sim.population -= 1;
                                        sim_shrink_territory(
                                            view,
                                            sim,
                                            faction,
                                            &known_techs,
                                            has_supply,
                                            &revealed,
                                            &levied,
                                            &mut spare,
                                            &edits,
                                        );
                                    }
                                    true
                                } else {
                                    false
                                }
                            }
                        }
                        ProductionItem::Improvement { improvement, tile } => {
                            if sim_item_invalid(
                                view,
                                sim,
                                &sim.buildings,
                                producing,
                                faction,
                                &known_techs,
                                &edits,
                                false,
                            ) {
                                false
                            } else {
                                sim_apply_improvement(
                                    view,
                                    tile,
                                    improvement,
                                    faction,
                                    has_supply,
                                    &revealed,
                                    &levied,
                                    &mut spare,
                                    &mut edits,
                                );
                                true
                            }
                        }
                        ProductionItem::Building {
                            building: BuildingKind::UpgradeWalls,
                        } => !d.walls_blocked,
                        ProductionItem::Building {
                            building: BuildingKind::Walls | BuildingKind::WallsOfConstantinople,
                        } if d.walls_blocked => false,
                        ProductionItem::Building { building } => {
                            sim.install_building(building);
                            true
                        }
                        ProductionItem::Wonder { building, tile } => {
                            sim.install_building(building);
                            edits.new_landmarks.insert(tile);
                            true
                        }
                        ProductionItem::Project { .. } => false,
                    };
                    if completed {
                        let egypt_now = matches!(producing, ProductionItem::Building { .. })
                            && faction == Faction::Egypt
                            && view.rule_experiments.egypt_construction();
                        sim.production_stored = if egypt_now {
                            0
                        } else {
                            sim.production_stored - cost
                        };
                        sim.producing = None;
                        advance_sim_queue(
                            view,
                            sim,
                            faction,
                            &known_techs,
                            &units,
                            &aircraft_counts,
                            air_cap,
                            has_supply,
                            &revealed,
                            &mut spare,
                            &edits,
                        );
                    }
                }
            }
        }
        if grew
            && sim.producing
                == Some(ProductionItem::Project {
                    project: legatum_core::types::IndustryProject::Grow,
                })
            && !sim.production_queue.is_empty()
        {
            sim.producing = None;
            advance_sim_queue(
                view,
                sim,
                faction,
                &known_techs,
                &units,
                &aircraft_counts,
                air_cap,
                has_supply,
                &revealed,
                &mut spare,
                &edits,
            );
        }
    }

    sim_cities
        .get(&city.id)
        .map_or(city.population, |s| s.population)
}

/// TS `isRazingFinalTurn` (`app/src/razeLosses.ts`): whether `city` is projected to be destroyed
/// by razing at the end of this turn, respecting queued `Order::Raze` start/stop orders,
/// population-consuming purchases, queued rebases, and Phase 6 production.
pub(crate) fn is_razing_final_turn(view: &PlayerView, city: &CityView, orders: &[Order]) -> bool {
    is_razing_final_turn_with_rebase(view, city, orders, None)
}

/// [`is_razing_final_turn`] with an optional prospective candidate rebase `(from, to)` evaluated
/// by `rebase_options`, kept separate from ordinary idle-city forecasts.
pub(crate) fn is_razing_final_turn_with_rebase(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
    candidate_rebase: Option<(CityId, CityId)>,
) -> bool {
    if !effective_razing(city, orders) {
        return false;
    }
    projected_population_for_raze_with_rebase(view, city, orders, candidate_rebase) <= 1
}

/// The native subset of TS `pendingDecisions`: offers and calls to arms to answer, free technologies to
/// choose, units' promotions to choose, units needing orders, idle cities and an empty research queue with no goal to fill it, in the TS order (offers first; on
/// turn 1 the capital's build comes before the units). Not yet here: sieges, goals, the treasury,
/// aircraft, released garrisons, refused builds and blocked queue heads, and automation previews.
pub fn pending_decisions(view: &PlayerView, orders: &[Order]) -> Vec<Decision> {
    let alive = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .is_none_or(|p| p.alive);
    if view.finished || !alive {
        return Vec::new();
    }
    // While Egypt works on the Royal Tomb no city builds, so none asks for a build.
    let tomb = crate::empire_lists::tomb_on(view, orders);
    let mut cities: Vec<&legatum_core::view::CityView> = view
        .cities
        .iter()
        .filter(|c| {
            !tomb
                && c.owner == view.me
                && c.occupation_lock.is_none()
                && !is_razing_final_turn(view, c, orders)
                && c.detail.as_ref().is_some_and(|d| {
                    !automated(view, c.id, orders)
                        && effective_production(orders, c.id, d.producing).is_none()
                })
        })
        .collect();
    cities.sort_by_key(|c| c.id);
    let city_decisions: Vec<Decision> = cities
        .into_iter()
        .filter_map(|c| {
            let d = c.detail.as_ref()?;
            // A waiting queue head starts by itself when the turn ends, unless a wonder race was lost.
            let waiting = production_queue(orders, c.id, d.producing, &d.production_queue);
            (waiting.is_empty() || d.wonder_lost.is_some()).then(|| Decision::City {
                id: c.id,
                label: format!("Choose what {} builds", c.name),
            })
        })
        .collect();
    let units = units_needing_orders(view, orders)
        .into_iter()
        .map(|u| Decision::Unit {
            id: u.id,
            label: format!(
                "{} #{}: needs orders",
                unit_name(view, u.owner, u.kind),
                u.id.0
            ),
        });
    let mut out: Vec<Decision> = crate::diplomacy::waiting_answers(view, orders)
        .into_iter()
        .map(|w| {
            let name = crate::diplomacy::empire_name(view, w.team);
            let kind = view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == w.id)
                .map_or(legatum_core::diplomacy::TreatyKind::Peace, |p| p.kind);
            let treaty = crate::diplomacy::treaty_name(kind);
            let (what, label) = if w.call {
                (
                    "Calls you to war".to_string(),
                    format!("{name} {} you to war", verb_for(&name, "call")),
                )
            } else {
                (
                    format!("{treaty} offered"),
                    format!("{name} {} {treaty}", verb_for(&name, "offer")),
                )
            };
            Decision::Diplomacy {
                id: w.id,
                team: w.team,
                call: w.call,
                empire: name,
                what,
                label,
            }
        })
        .collect();
    // The free technologies persist until they are chosen (TS: after offers, sieges and goals, before units).
    if view.actions.free_techs.is_some() && crate::goals::ordered_free_techs(orders).is_none() {
        let n = crate::goals::free_tech_target(view);
        out.push(Decision::FreeTechs {
            label: format!(
                "Choose {n} free {}",
                if n == 1 { "technology" } else { "technologies" }
            ),
        });
    }
    let mut veterans: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.promotion_choices.is_some())
        .filter(|u| crate::unit_orders::pending_promotion(orders, u.id).is_none())
        .collect();
    veterans.sort_by_key(|u| u.id);
    out.extend(veterans.into_iter().map(|u| Decision::Promotion {
        id: u.id,
        label: format!("Promote {}", unit_name(view, u.owner, u.kind)),
    }));
    if view.turn == 1 {
        out.extend(city_decisions.iter().cloned());
    }
    out.extend(units);
    if view.turn != 1 {
        out.extend(city_decisions);
    }
    if !research_chosen(view, orders) && !view.research.available.is_empty() {
        out.push(Decision::Research {
            label: "Choose research: the queue is empty".into(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{city, game_with, hex, view_of};
    use legatum_core::diplomacy::RelationState;

    /// A city on its final raze turn burns at turn end and must not ask for production
    /// (TS `idleCitiesNeedingProduction` + `isRazingFinalTurn`), while multi-turn razes and
    /// cities with a queued Stop raze still ask.
    #[test]
    fn pending_decisions_skips_final_turn_raze_cities() {
        let mut state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        state.player_mut(PlayerId(0)).gold = 1000;
        let c = city(&mut state, 0, hex(2, 2));
        let mut view = view_of(state, 0);
        let has_city = |v: &PlayerView, orders: &[Order]| {
            pending_decisions(v, orders)
                .iter()
                .any(|d| matches!(d, Decision::City { id, .. } if *id == c))
        };

        let entry = view.cities.iter_mut().find(|x| x.id == c).unwrap();
        entry.population = 1;
        entry.razing = false;
        entry.detail.as_mut().unwrap().producing = None;
        entry.detail.as_mut().unwrap().production_queue.clear();

        // Idle pop-1 city not razing asks for production.
        assert!(has_city(&view, &[]));
        // Queued Raze start at pop 1 skips it.
        assert!(!has_city(
            &view,
            &[Order::Raze {
                city: c,
                razing: true,
            }]
        ));

        // Ongoing raze at pop 1 skips it unless Stop raze is queued.
        view.cities.iter_mut().find(|x| x.id == c).unwrap().razing = true;
        assert!(!has_city(&view, &[]));
        assert!(has_city(
            &view,
            &[Order::Raze {
                city: c,
                razing: false,
            }]
        ));

        // Multi-turn raze (pop 2) still asks unless a queued Settler purchase drops pop to 1.
        view.cities
            .iter_mut()
            .find(|x| x.id == c)
            .unwrap()
            .population = 2;
        assert!(has_city(&view, &[]));
        assert!(!has_city(
            &view,
            &[Order::BuyItem {
                city: c,
                item: ProductionItem::Unit {
                    unit: UnitKind::Settler,
                },
            }]
        ));
    }
}
