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
use legatum_core::food;
use legatum_core::goals;
use legatum_core::improvements;
use legatum_core::industry;
use legatum_core::kind_set::KindSet;
use legatum_core::landmarks;
use legatum_core::objectives::{self, PayEffect, PayState};
use legatum_core::orders::Action;
use legatum_core::provinces::{
    self, CityDisposition, CityDispositionChoice, ImprovementMode, ProvinceProgramme,
};
use legatum_core::resources::{self, Resource};
use legatum_core::roads;
use legatum_core::view::{
    CityDetail, CityView, PlayerView, ProductionOption, ResearchView, TileView, UnitView,
};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, ImprovementKind, Order, PlayerId, ProductionItem,
    ScienceConversion, StandingOrder, TechId, UnitId, UnitKind, Yields,
};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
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
        | Order::RemoveSiege { unit }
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
    // The last one stands: a mission's queue follows the player's own (TS `missions/plan.ts`).
    match orders.iter().rfind(|o| is_production_order(o, city)) {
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
/// never suspends the cycle, only explicit standing orders; a unit city fire is sure to destroy
/// this turn is never asked, unless it can still shoot or an upgrade saves it.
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

/// Effective city automation focus (TS `cityAutomationFocus`): false for outposts and active province members.
fn automated(view: &PlayerView, city: CityId, orders: &[Order]) -> bool {
    crate::purchase::city_automated(view, orders, city)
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

/// Effective conquest disposition and voluntary-razing flag for `city` after applying queued
/// `Order::Raze` and `Order::SetCityDisposition` orders plus `resolve_unanswered_pending`
/// (`Pending` -> `Occupied` when `provinces` is enabled and unanswered).
pub(crate) fn effective_city_disposition_and_razing(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
) -> (CityDisposition, bool) {
    let provinces = view.rule_experiments.provinces;
    let mut disposition = if provinces {
        city.detail
            .as_ref()
            .map_or(CityDisposition::Annexed, |d| d.disposition)
    } else {
        CityDisposition::Annexed
    };
    let mut razing = city.razing;
    for o in orders {
        match *o {
            Order::Raze {
                city: c,
                razing: next,
            } if c == city.id => {
                razing = next;
                if next {
                    disposition = CityDisposition::Annexed;
                }
            }
            Order::SetCityDisposition {
                city: c,
                disposition: choice,
            } if c == city.id && provinces => match choice {
                CityDispositionChoice::Annex => {
                    if disposition != CityDisposition::Annexed {
                        disposition = CityDisposition::Annexed;
                        razing = false;
                    }
                }
                CityDispositionChoice::Occupy => {
                    if disposition == CityDisposition::Pending
                        && !city.is_capital
                        && city.detail.as_ref().is_none_or(|d| d.captured)
                    {
                        disposition = CityDisposition::Occupied;
                        razing = false;
                    }
                }
                CityDispositionChoice::Raze => {
                    if !razing {
                        disposition = CityDisposition::Annexed;
                        razing = true;
                    }
                }
            },
            _ => {}
        }
    }
    if provinces && disposition == CityDisposition::Pending {
        disposition = CityDisposition::Occupied;
        razing = false;
    }
    (disposition, razing)
}

/// TS `effectiveRazing` (`app/src/razeLosses.ts`): whether `city` will actively raze this turn
/// after applying queued `Order::Raze` and `Order::SetCityDisposition` orders.
pub(crate) fn effective_razing(view: &PlayerView, city: &CityView, orders: &[Order]) -> bool {
    effective_city_disposition_and_razing(view, city, orders).1
}

/// Whether `city` will remain an unannexed (`Pending` -> `Occupied` or `Occupied`) outpost after
/// applying queued disposition/raze orders (mirrors `legatum_core::provinces::is_unannexed_outpost`).
pub(crate) fn effective_unannexed_outpost(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
) -> bool {
    view.rule_experiments.provinces
        && effective_city_disposition_and_razing(view, city, orders).0 != CityDisposition::Annexed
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

/// Mirrors `legatum_core::rules::cities::can_spawn_at` over a `PlayerView` with simulated unit occupancy.
fn can_spawn_at_view(
    view: &PlayerView,
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    edits: &SimMapEdits,
    at: Hex,
    kind: UnitKind,
) -> bool {
    let military = legatum_core::data::unit_stats(kind).military;
    let my_team = view.team_of(view.me);
    let Some(tile) = view.tile(at) else {
        return false;
    };
    !edits.new_camps.contains(&at)
        && tile.move_cost().is_some()
        && view.passage_allowed(view.me, kind, tile.owner)
        && !view
            .cities
            .iter()
            .any(|c| c.pos == at && view.team_of(c.owner) != my_team)
        && units
            .iter()
            .filter(|&&(_, _, pos, _)| pos == at)
            .all(|&(_, owner, _, u_mil)| view.team_of(owner) == my_team && u_mil != military)
}

/// Mirrors `legatum_core::rules::cities::spawn_tile` for non-aircraft units over a `PlayerView`.
fn spawn_tile_view(
    view: &PlayerView,
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    edits: &SimMapEdits,
    center: Hex,
    kind: UnitKind,
) -> Option<Hex> {
    if can_spawn_at_view(view, units, edits, center, kind) {
        return Some(center);
    }
    let mut adjacent = center.neighbors().to_vec();
    adjacent.sort();
    adjacent
        .into_iter()
        .find(|&h| can_spawn_at_view(view, units, edits, h, kind))
}

fn count_spawn_tiles_view(
    view: &PlayerView,
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    edits: &SimMapEdits,
    center: Hex,
    kind: UnitKind,
) -> usize {
    std::iter::once(center)
        .chain(center.neighbors())
        .filter(|&h| can_spawn_at_view(view, units, edits, h, kind))
        .count()
}

/// Mirrors `legatum_core::resources::tile_occupied_by_enemy` / `economy::denied_near` over a `PlayerView`.
fn tile_occupied_by_enemy_view(view: &PlayerView, edits: &SimMapEdits, at: Hex) -> bool {
    edits.new_camps.contains(&at)
        || view.barbarian_camps.iter().any(|c| c.pos == at)
        || view.units.iter().any(|u| {
            u.pos == at
                && (u.owner.is_barbarian() || (u.military && crate::rel::at_war(view, u.owner)))
        })
}

struct PreCityUnitResult {
    disbanded_units: BTreeSet<UnitId>,
    disbanded_aircraft: BTreeSet<UnitId>,
    upgraded_units: BTreeMap<UnitId, (UnitKind, bool)>,
    gold: i32,
}

/// A Siege refusal about Iron only (core `siege::check`: "Siege: no Iron to spare…"), which supply
/// freed by an earlier order can clear. Territory and technology refusals have no colon.
fn is_siege_supply_blocker(blocker: &str) -> bool {
    blocker.starts_with("Siege: ")
}

/// Core `rules::siege::check_remove`'s place test: own territory outside an occupied outpost.
fn in_own_annexed_land(view: &PlayerView, pos: Hex) -> bool {
    view.tile(pos).is_some_and(|t| t.owner == Some(view.me))
        && !view.cities.iter().any(|c| {
            c.owner == view.me
                && c.detail.as_ref().is_some_and(|d| {
                    d.disposition != CityDisposition::Annexed
                        && (c.pos == pos || d.territory.contains(&pos))
                })
        })
}

/// Apply pre-city unit-phase orders (`DisbandUnit`, `UpgradeUnit`, `UpgradeSiege`) in list order
/// to strategic supply and treasury, returning validly disbanded friendly ground units, disbanded
/// friendly aircraft, upgraded unit kinds/siege state, and remaining gold (mirrors
/// `legatum_core::rules::units::apply_unit_orders` and shares
/// `legatum_core::rules::units::supplied_upgrade_plan_for`).
fn project_pre_city_unit_orders(
    view: &PlayerView,
    orders: &[Order],
    faction: Faction,
    known_techs: &KindSet<TechId>,
    outpost_suppressed: &mut BTreeSet<CityId>,
    supply: &mut SimSupply,
) -> PreCityUnitResult {
    let mut acted: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded_units: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded_aircraft: BTreeSet<UnitId> = BTreeSet::new();
    let mut upgraded_units: BTreeMap<UnitId, (UnitKind, bool)> = BTreeMap::new();
    let mut gold = view.economy.gold;
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);

    for order in orders {
        let Some(id) = unit_action(order) else {
            if let Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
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
                    supply.remove_unit(view.rule_experiments, a.kind);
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
            supply.remove_unit(view.rule_experiments, u.kind);
            if supply.has_supply && u.siege && data::SIEGE_USES_IRON {
                if supply.has_industry {
                    supply.steel_direct_used -= 1;
                } else if let Some(r) = resources::siege_need() {
                    supply.spare[r as usize] += 1;
                }
            }
            if view.rule_experiments.provinces
                && u.military
                && let Some(c) = view
                    .cities
                    .iter()
                    .find(|c| c.owner == view.me && c.pos == u.pos)
            {
                let disp = c
                    .detail
                    .as_ref()
                    .map_or(CityDisposition::Annexed, |d| d.disposition);
                let garrisoned = view.units.iter().any(|other| {
                    other.owner == view.me
                        && other.military
                        && other.pos == c.pos
                        && !disbanded_units.contains(&other.id)
                });
                sync_outpost_deposit_suppression(
                    view,
                    c.id,
                    disp,
                    garrisoned,
                    faction,
                    &SimMapEdits::default(),
                    outpost_suppressed,
                    supply,
                );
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
                let existing_covered = u.unsupplied != Some(Resource::Oil) && !u.unsupplied_steel;
                let plan = legatum_core::rules::units::supplied_upgrade_plan_for(
                    faction,
                    view.rule_experiments,
                    known_techs,
                    u.kind,
                    |to| {
                        supply.can_supply_upgrade(
                            view.rule_experiments,
                            u.kind,
                            to,
                            u.siege,
                            existing_covered,
                        )
                    },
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
                if !supply.can_supply_upgrade(
                    view.rule_experiments,
                    u.kind,
                    to,
                    u.siege,
                    existing_covered,
                ) {
                    continue;
                }
                gold -= cost;
                supply.apply_upgrade(view.rule_experiments, u.kind, to);
                if supply.has_supply && u.siege && data::built_in_siege(to) && data::SIEGE_USES_IRON
                {
                    if supply.has_industry {
                        supply.steel_direct_used -= 1;
                    } else if let Some(r) = resources::siege_need() {
                        supply.spare[r as usize] += 1;
                    }
                }
                upgraded_units.insert(id, (to, u.siege && !data::built_in_siege(to)));
            }
            Order::UpgradeSiege { .. } => {
                if !u.siege
                    && let Some(offer) = u.siege_offer.as_deref()
                    && (offer.blocker.is_none()
                        || (supply.has_supply
                            && offer
                                .blocker
                                .as_deref()
                                .is_some_and(is_siege_supply_blocker)))
                    && gold >= offer.price.total
                {
                    if supply.has_supply && data::SIEGE_USES_IRON {
                        if supply.has_industry {
                            if !supply.revealed[Resource::Iron as usize] || supply.steel_spare() < 1
                            {
                                continue;
                            }
                        } else if let Some(r) = resources::siege_need()
                            && (!supply.revealed[r as usize] || supply.spare[r as usize] < 1)
                        {
                            continue;
                        }
                    }
                    gold -= offer.price.total;
                    if supply.has_supply && data::SIEGE_USES_IRON {
                        if supply.has_industry {
                            supply.steel_direct_used += 1;
                        } else if let Some(r) = resources::siege_need() {
                            supply.spare[r as usize] -= 1;
                        }
                    }
                    upgraded_units.insert(id, (u.kind, true));
                }
            }
            Order::RemoveSiege { .. } if u.siege && in_own_annexed_land(view, u.pos) => {
                if supply.has_supply && data::SIEGE_USES_IRON {
                    if supply.has_industry {
                        supply.steel_direct_used -= 1;
                    } else if let Some(r) = resources::siege_need() {
                        supply.spare[r as usize] += 1;
                    }
                }
                upgraded_units.insert(id, (u.kind, false));
            }
            _ => {}
        }
    }

    PreCityUnitResult {
        disbanded_units,
        disbanded_aircraft,
        upgraded_units,
        gold,
    }
}

fn player_at_war_view(view: &PlayerView, a: PlayerId, b: PlayerId) -> bool {
    if a == b {
        return false;
    }
    if a.is_barbarian() || b.is_barbarian() {
        return true;
    }
    match (crate::rel::team_of(view, a), crate::rel::team_of(view, b)) {
        (Some(ta), Some(tb)) if ta != tb => view.teams_at_war(ta, tb),
        _ => false,
    }
}

fn player_is_threat_view(view: &PlayerView, observer: PlayerId, other: PlayerId) -> bool {
    if !player_at_war_view(view, observer, other) {
        return false;
    }
    if other.is_barbarian()
        && !view
            .rule_experiments
            .rule_off(FactionRule::CeltsBarbarianPeace)
        && view
            .players
            .iter()
            .find(|p| p.id == observer)
            .is_some_and(|p| p.faction == Faction::Celts)
    {
        return false;
    }
    true
}

/// Commercial road components for `(a, b)` under `view`'s start-of-turn planning visibility,
/// sharing `legatum_core::roads::commercial_components_from` with `CommercialSight::networks`.
fn commercial_components_view(
    view: &PlayerView,
    a: PlayerId,
    b: PlayerId,
    military_units: impl Iterator<Item = (PlayerId, Hex)>,
    claimed_tiles: &BTreeSet<Hex>,
    released_tiles: &BTreeSet<Hex>,
) -> Vec<Option<usize>> {
    if view.tiles.is_empty()
        || !view.tiles.iter().any(|t| t.road != 0)
        || player_at_war_view(view, a, b)
    {
        return vec![None; view.tiles.len()];
    }
    let mut closed = vec![false; view.tiles.len()];
    for (owner, pos) in military_units {
        if let Some(i) = view.index(pos)
            && view.tiles[i].road != 0
            && (player_is_threat_view(view, a, owner) || player_is_threat_view(view, b, owner))
        {
            closed[i] = true;
        }
    }
    for (i, t) in view.tiles.iter().enumerate() {
        if t.road == 0 || !t.explored {
            closed[i] = true;
            continue;
        }
        let h = Hex::from_offset((i as i32) % view.width, (i as i32) / view.width);
        let eff_owner = if claimed_tiles.contains(&h) {
            Some(view.me)
        } else if released_tiles.contains(&h) {
            None
        } else {
            t.owner
        };
        if eff_owner
            .is_some_and(|o| player_at_war_view(view, a, o) || player_at_war_view(view, b, o))
        {
            closed[i] = true;
        }
    }
    roads::commercial_components_from(
        view.width,
        view.height,
        |i| view.tiles[i].road,
        |i| closed[i],
    )
}

fn commercial_connected_partners_from_endpoints(
    view: &PlayerView,
    own_endpoint_indices: &[usize],
    partners: &BTreeSet<PlayerId>,
    military_units: &[(PlayerId, Hex)],
    claimed_tiles: &BTreeSet<Hex>,
    released_tiles: &BTreeSet<Hex>,
) -> BTreeSet<PlayerId> {
    let mut connected = BTreeSet::new();
    if own_endpoint_indices.is_empty()
        || partners.is_empty()
        || view.tiles.is_empty()
        || !view.tiles.iter().any(|t| t.road != 0)
    {
        return connected;
    }
    for &partner in partners {
        if partner == view.me
            || !view
                .players
                .iter()
                .find(|p| p.id == partner)
                .is_some_and(|p| p.alive)
            || player_at_war_view(view, view.me, partner)
        {
            continue;
        }
        let both = commercial_components_view(
            view,
            view.me,
            partner,
            military_units.iter().copied(),
            claimed_tiles,
            released_tiles,
        );
        let starts: BTreeSet<usize> = own_endpoint_indices
            .iter()
            .filter_map(|&i| both[i])
            .collect();
        if starts.is_empty() {
            continue;
        }
        let reaches = view.cities.iter().any(|c| {
            c.owner == partner
                && !c.razing
                && view
                    .index(c.pos)
                    .and_then(|i| both[i])
                    .is_some_and(|g| starts.contains(&g))
        });
        if reaches {
            connected.insert(partner);
        }
    }
    connected
}

/// Own cities that can trade by road at start of turn, as tile indices.
fn start_endpoints(view: &PlayerView) -> Vec<usize> {
    view.cities
        .iter()
        .filter(|c| {
            c.owner == view.me
                && !c.razing
                && c.detail.as_ref().is_some_and(|d| {
                    d.resistance == 0
                        && !(view.rule_experiments.provinces
                            && d.disposition != CityDisposition::Annexed)
                })
        })
        .filter_map(|c| view.index(c.pos).filter(|&i| view.tiles[i].road != 0))
        .collect()
}

/// `partners` the view's own roads reach at start of turn.
fn start_connected(
    view: &PlayerView,
    endpoints: &[usize],
    partners: &BTreeSet<PlayerId>,
) -> BTreeSet<PlayerId> {
    let military: Vec<(PlayerId, Hex)> = view
        .units
        .iter()
        .filter(|u| u.military)
        .map(|u| (u.owner, u.pos))
        .collect();
    let empty = BTreeSet::new();
    commercial_connected_partners_from_endpoints(
        view, endpoints, partners, &military, &empty, &empty,
    )
}

/// Partners in a running goods or Food deal for whom the core's word and the view's own roads
/// differ at start of turn: something out of sight cuts the road, or a road out of sight carries it.
#[derive(Clone, Default)]
struct HiddenRoads {
    /// Nothing passes. Nothing planned here can count on these deals, unless an order opens a new
    /// endpoint, and then only as an uncertain one.
    cut: BTreeSet<PlayerId>,
    /// The deals pass, for as long as the player keeps a road city.
    open: BTreeSet<PlayerId>,
}

fn hidden_roads(view: &PlayerView, endpoints: &[usize]) -> HiddenRoads {
    let me = view.me;
    let goods = view.diplomacy.resource_deals.iter();
    let food = view.diplomacy.food_deals.iter();
    let partners: BTreeSet<PlayerId> = goods
        .map(|d| (d.from, d.to, d.turns_left))
        .chain(food.map(|d| (d.from, d.to, d.turns_left)))
        .filter(|&(from, to, left)| left > 0 && (from == me || to == me))
        .map(|(from, to, _)| if from == me { to } else { from })
        .collect();
    if partners.is_empty() || view.tiles.is_empty() {
        return HiddenRoads::default();
    }
    let known = start_connected(view, endpoints, &partners);
    let (cut, open): (BTreeSet<_>, BTreeSet<_>) = partners
        .into_iter()
        .filter(|p| view.diplomacy.blocked_partners.contains(p) == known.contains(p))
        .partition(|p| known.contains(p));
    HiddenRoads { cut, open }
}

/// The partners a road out of sight still reaches after the orders so far. Their city may be one
/// the player has never seen, so none is asked for.
fn still_open(
    view: &PlayerView,
    open: &BTreeSet<PlayerId>,
    own_endpoints: &[usize],
) -> BTreeSet<PlayerId> {
    open.iter()
        .copied()
        .filter(|&p| !own_endpoints.is_empty() && !player_at_war_view(view, view.me, p))
        .collect()
}

#[derive(Clone)]
struct SimSupply {
    has_supply: bool,
    has_industry: bool,
    revealed: [bool; Resource::ALL.len()],
    levied: [bool; Resource::ALL.len()],
    spare: [i32; Resource::ALL.len()],
    supplied_total: [i32; Resource::ALL.len()],
    /// Own non-blocked, non-suppressed deposit supply only (excludes imports and synthetic Niter),
    /// matching the exportable pool in `resources::effective_resource_transfers`.
    exportable_deposits: [i32; Resource::ALL.len()],
    /// Sum of commercially connected active outgoing lease commitments per resource.
    committed_exports: [i32; Resource::ALL.len()],
    /// Eligible outgoing leases `(recipient, resource, amount)` regardless of current road link.
    outgoing_leases: Vec<(PlayerId, Resource, i32)>,
    /// Eligible incoming leases `(sender, resource) -> (initial_delivered, contract_amount)`.
    incoming_leases: BTreeMap<(PlayerId, Resource), (i32, i32)>,
    /// Unconnected incoming leases whose full contracted delivery is mathematically proven by
    /// `view.diplomacy.spare_supply[sender][resource] > 0` (when `CallTheWild` is not queued).
    proven_full_resumed: BTreeSet<(PlayerId, Resource)>,
    /// Unproven incoming leases that transitioned from disconnected to connected during this pass,
    /// mapped to their contracted upper bound.
    reconnected_uncertain: BTreeMap<(PlayerId, Resource), i32>,
    /// Bitmasks (indexed by `Resource as u8`) of strategic resources whose supply checks failed
    /// (`false`) or passed (`true`) during this pass.
    failed_checks: Cell<u16>,
    passed_checks: Cell<u16>,
    /// All counterparties appearing in `outgoing_leases` or `incoming_leases`.
    lease_partners: BTreeSet<PlayerId>,
    /// Lease counterparties commercially connected at start of turn.
    initial_connected: BTreeSet<PlayerId>,
    hidden: HiddenRoads,
    /// Own commercial road endpoints at start of turn.
    start_endpoints: BTreeSet<usize>,
    /// Lease counterparties currently commercially connected after applied orders.
    connected_partners: BTreeSet<PlayerId>,
    deposit_before_levy: [i32; Resource::ALL.len()],
    steel_supply: i32,
    steel_direct_used: i32,
    steel_reserved: i32,
    munitions_works_count: i32,
    munitions_used: i32,
    munitions_reserved: i32,
    factory_count: i32,
    machines_used: i32,
    machines_reserved: i32,
}

enum ResumedImportPolicy<'a> {
    /// Deliver `0` for every unproven reconnected incoming lease (lower bound).
    Zero,
    /// Deliver full `contract_amount` for every unproven reconnected incoming lease (upper bound).
    Full,
    /// Deliver an explicit amount per `(sender, resource)` (exhaustive intermediate check).
    Exact(&'a BTreeMap<(PlayerId, Resource), i32>),
}

impl SimSupply {
    fn from_view(
        view: &PlayerView,
        me_player: Option<&legatum_core::view::PlayerPublic>,
        has_call_the_wild: bool,
    ) -> Self {
        let has_supply = !view.supply.is_empty();
        let mut revealed = [false; Resource::ALL.len()];
        let mut spare = [0i32; Resource::ALL.len()];
        let mut supplied_total = [0i32; Resource::ALL.len()];
        let mut exportable_deposits = [0i32; Resource::ALL.len()];
        let mut committed_exports = [0i32; Resource::ALL.len()];
        let mut outgoing_leases = Vec::new();
        let mut incoming_leases: BTreeMap<(PlayerId, Resource), (i32, i32)> = BTreeMap::new();
        let mut proven_full_resumed: BTreeSet<(PlayerId, Resource)> = BTreeSet::new();
        let mut lease_partners = BTreeSet::new();
        let mut deposit_before_levy = [0i32; Resource::ALL.len()];
        for sv in view.supply.iter() {
            let idx = sv.resource as usize;
            revealed[idx] = sv.revealed;
            spare[idx] = sv.spare;
            supplied_total[idx] = sv.supplied.total;
            let dep_sum: i32 = sv.deposits.iter().map(|d| d.supply).sum();
            exportable_deposits[idx] = dep_sum;
            deposit_before_levy[idx] = dep_sum;
        }
        let mut initial_connected = BTreeSet::new();
        let start_endpoints = start_endpoints(view);
        let hidden = hidden_roads(view, &start_endpoints);
        if has_supply && me_player.is_none_or(|p| p.alive) {
            let partner_known = |other: PlayerId, r: Resource| -> bool {
                if !view.diplomacy.deals || !revealed[r as usize] {
                    true
                } else {
                    let other_team = view.team_of(other);
                    if other_team != view.team && !view.diplomacy.met.contains(&other_team) {
                        true
                    } else {
                        view.diplomacy
                            .spare_supply
                            .get(&other)
                            .is_some_and(|m| m.contains_key(&r))
                    }
                }
            };
            for deal in &view.diplomacy.resource_deals {
                if deal.turns_left == 0
                    || deal.amount <= 0
                    || !resources::is_strategic(deal.resource)
                {
                    continue;
                }
                if deal.from == view.me {
                    if !view
                        .players
                        .iter()
                        .find(|p| p.id == deal.to)
                        .is_some_and(|p| p.alive)
                        || crate::rel::at_war(view, deal.to)
                    {
                        continue;
                    }
                    if partner_known(deal.to, deal.resource) {
                        outgoing_leases.push((deal.to, deal.resource, deal.amount));
                        lease_partners.insert(deal.to);
                    }
                } else if deal.to == view.me {
                    let Some(sender) = view.players.iter().find(|p| p.id == deal.from) else {
                        continue;
                    };
                    if !sender.alive
                        || crate::rel::at_war(view, deal.from)
                        || sender
                            .levy
                            .as_ref()
                            .is_some_and(|l| l.resources.contains(&deal.resource))
                    {
                        continue;
                    }
                    if revealed[deal.resource as usize] && partner_known(deal.from, deal.resource) {
                        let entry = incoming_leases
                            .entry((deal.from, deal.resource))
                            .or_insert((0, 0));
                        entry.1 += deal.amount;
                        if !has_call_the_wild
                            && view
                                .diplomacy
                                .spare_supply
                                .get(&deal.from)
                                .and_then(|m| m.get(&deal.resource))
                                .is_some_and(|&s| s > 0)
                        {
                            proven_full_resumed.insert((deal.from, deal.resource));
                        }
                        lease_partners.insert(deal.from);
                    }
                }
            }
            for &(other, r, delta) in &view.diplomacy.effective_resource_transfers {
                if delta > 0
                    && let Some(entry) = incoming_leases.get_mut(&(other, r))
                {
                    entry.0 += delta;
                }
            }
            if !lease_partners.is_empty() {
                // A party to a running deal is told whether its road is open.
                let blocked = &view.diplomacy.blocked_partners;
                initial_connected = lease_partners.clone();
                initial_connected.retain(|p| !blocked.contains(p));
                for &(to, r, amount) in &outgoing_leases {
                    if initial_connected.contains(&to) {
                        committed_exports[r as usize] += amount;
                    }
                }
            }
        }
        if view.rule_experiments.industry && has_supply {
            let synthetic_niter = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail.as_ref().is_some_and(|d| {
                            d.resistance == 0
                                && !(view.rule_experiments.provinces
                                    && d.disposition != CityDisposition::Annexed)
                                && data::has_building(&d.buildings, BuildingKind::Factory)
                                && data::has_building(&d.buildings, BuildingKind::HaberBoschPlant)
                                && !d.idle_buildings.iter().any(|ib| {
                                    matches!(
                                        ib.building,
                                        BuildingKind::Forge | BuildingKind::Factory
                                    )
                                })
                        })
                })
                .count() as i32
                * industry::NITER_PER_PLANT;
            deposit_before_levy[Resource::Niter as usize] += synthetic_niter;
        }
        let mut levied = [false; Resource::ALL.len()];
        if let Some(levy) = me_player.and_then(|p| p.levy.as_ref()) {
            for &r in &levy.resources {
                levied[r as usize] = true;
            }
        }
        let (
            has_industry,
            steel_supply,
            steel_direct_used,
            steel_reserved,
            munitions_works_count,
            munitions_used,
            munitions_reserved,
            factory_count,
            machines_used,
            machines_reserved,
        ) = if let Some(iv) = view.industry.as_ref() {
            (
                view.rule_experiments.industry,
                iv.steel_supply,
                iv.steel_direct_used,
                iv.steel_reserved,
                iv.munitions_cities.len() as i32 * industry::MUNITIONS_PER_WORKS,
                iv.munitions_used,
                iv.munitions_reserved,
                iv.factory_cities.len() as i32 * industry::MACHINES_PER_FACTORY,
                iv.machines_used,
                iv.machines_reserved,
            )
        } else if view.rule_experiments.industry && has_supply {
            let techs: KindSet<TechId> = view.research.known.iter().copied().collect();
            let working_forges = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail.as_ref().is_some_and(|d| {
                            d.resistance == 0
                                && !(view.rule_experiments.provinces
                                    && d.disposition != CityDisposition::Annexed)
                                && data::has_building(&d.buildings, BuildingKind::Forge)
                                && !industry::steel_diverted_for(
                                    d.producing,
                                    data::has_building(&d.buildings, BuildingKind::HaberBoschPlant),
                                )
                                && resources::idle_tier_with(
                                    view.rule_experiments,
                                    &techs,
                                    BuildingKind::Forge,
                                    |b| d.idle_buildings.iter().any(|ib| ib.building == b),
                                )
                                .is_none()
                        })
                })
                .count() as i32;
            let working_mw = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail.as_ref().is_some_and(|d| {
                            d.resistance == 0
                                && !(view.rule_experiments.provinces
                                    && d.disposition != CityDisposition::Annexed)
                                && data::has_building(&d.buildings, BuildingKind::MunitionsWorks)
                        })
                })
                .count() as i32;
            let working_factories = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail.as_ref().is_some_and(|d| {
                            d.resistance == 0
                                && !(view.rule_experiments.provinces
                                    && d.disposition != CityDisposition::Annexed)
                                && data::has_building(&d.buildings, BuildingKind::Factory)
                                && resources::idle_tier_with(
                                    view.rule_experiments,
                                    &techs,
                                    BuildingKind::Factory,
                                    |b| d.idle_buildings.iter().any(|ib| ib.building == b),
                                )
                                .is_none()
                        })
                })
                .count() as i32;
            let s_used = view
                .units
                .iter()
                .filter(|u| u.owner == view.me)
                .map(|u| {
                    i32::from(industry::unit_steel_need(u.kind))
                        + i32::from(u.siege && data::SIEGE_USES_IRON)
                })
                .sum();
            let mun_used = view
                .units
                .iter()
                .filter(|u| u.owner == view.me && industry::unit_munitions_need(u.kind))
                .count() as i32;
            let mach_used = view
                .units
                .iter()
                .filter(|u| u.owner == view.me && industry::unit_machines_need(u.kind))
                .count() as i32
                + view
                    .aircraft
                    .iter()
                    .filter(|a| a.owner == view.me && industry::unit_machines_need(a.kind))
                    .count() as i32;
            let s_res = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail
                            .as_ref()
                            .and_then(|d| d.producing)
                            .is_some_and(industry::item_steel_need)
                })
                .count() as i32;
            let mun_res = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail
                            .as_ref()
                            .and_then(|d| d.producing)
                            .is_some_and(industry::item_munitions_need)
                })
                .count() as i32;
            let mach_res = view
                .cities
                .iter()
                .filter(|c| {
                    c.owner == view.me
                        && c.detail
                            .as_ref()
                            .and_then(|d| d.producing)
                            .is_some_and(industry::item_machines_need)
                })
                .count() as i32;
            (
                true,
                working_forges * industry::STEEL_PER_FORGE,
                s_used,
                s_res,
                working_mw * industry::MUNITIONS_PER_WORKS,
                mun_used,
                mun_res,
                working_factories * industry::MACHINES_PER_FACTORY,
                mach_used,
                mach_res,
            )
        } else {
            (false, 0, 0, 0, 0, 0, 0, 0, 0, 0)
        };
        Self {
            has_supply,
            has_industry,
            revealed,
            levied,
            spare,
            supplied_total,
            exportable_deposits,
            committed_exports,
            outgoing_leases,
            incoming_leases,
            proven_full_resumed,
            reconnected_uncertain: BTreeMap::new(),
            failed_checks: Cell::new(0),
            passed_checks: Cell::new(0),
            lease_partners,
            connected_partners: initial_connected.clone(),
            hidden,
            start_endpoints: start_endpoints.into_iter().collect(),
            initial_connected,
            deposit_before_levy,
            steel_supply,
            steel_direct_used,
            steel_reserved,
            munitions_works_count,
            munitions_used,
            munitions_reserved,
            factory_count,
            machines_used,
            machines_reserved,
        }
    }

    fn record_check(&self, r: Resource, supplied: bool) {
        let bit = 1u16 << (r as u8);
        if supplied {
            self.passed_checks.set(self.passed_checks.get() | bit);
        } else {
            self.failed_checks.set(self.failed_checks.get() | bit);
        }
    }

    fn steel_committed(&self) -> i32 {
        self.steel_direct_used + self.steel_reserved + self.machines_used + self.machines_reserved
    }

    fn steel_for_machines(&self) -> i32 {
        (self.steel_supply - self.steel_direct_used - self.steel_reserved).max(0)
    }

    fn machines_supply(&self) -> i32 {
        self.factory_count
            .min(self.steel_for_machines())
            .min(self.supplied_total[Resource::Oil as usize])
    }

    fn machines_spare(&self) -> i32 {
        self.machines_supply() - self.machines_used - self.machines_reserved
    }

    fn munitions_spare(&self) -> i32 {
        let mw_spare = self.munitions_works_count - self.munitions_used - self.munitions_reserved;
        mw_spare
            .min(self.spare[Resource::Niter as usize])
            .min(self.spare[Resource::Coal as usize])
    }

    fn steel_spare(&self) -> i32 {
        (self.steel_supply - self.steel_committed()).max(0)
    }

    fn reserve_item(
        &mut self,
        rules: legatum_core::experiments::RuleExperiments,
        techs: &KindSet<TechId>,
        item: ProductionItem,
        diverts_steel: bool,
    ) {
        if !self.has_supply {
            return;
        }
        for r in resources::item_supply_resources_with(rules, techs, item)
            .into_iter()
            .flatten()
        {
            self.spare[r as usize] -= 1;
        }
        if self.has_industry {
            if industry::item_steel_need(item) {
                self.steel_reserved += 1;
            }
            if industry::item_munitions_need(item) {
                self.munitions_reserved += 1;
            }
            if industry::item_machines_need(item) {
                self.machines_reserved += 1;
            }
            if item == industry::PLANT && diverts_steel {
                self.steel_supply -= industry::STEEL_PER_FORGE;
            }
        }
    }

    fn release_item(
        &mut self,
        rules: legatum_core::experiments::RuleExperiments,
        techs: &KindSet<TechId>,
        item: ProductionItem,
        releases_steel: bool,
    ) {
        if !self.has_supply {
            return;
        }
        for r in resources::item_supply_resources_with(rules, techs, item)
            .into_iter()
            .flatten()
        {
            self.spare[r as usize] += 1;
        }
        if self.has_industry {
            if industry::item_steel_need(item) {
                self.steel_reserved -= 1;
            }
            if industry::item_munitions_need(item) {
                self.munitions_reserved -= 1;
            }
            if industry::item_machines_need(item) {
                self.machines_reserved -= 1;
            }
            if item == industry::PLANT && releases_steel {
                self.steel_supply += industry::STEEL_PER_FORGE;
            }
        }
    }

    fn add_unit(&mut self, rules: legatum_core::experiments::RuleExperiments, unit: UnitKind) {
        if !self.has_supply {
            return;
        }
        for r in resources::unit_supply_resources_in(rules, unit)
            .into_iter()
            .flatten()
        {
            self.spare[r as usize] -= 1;
        }
        if self.has_industry {
            if industry::unit_steel_need(unit) {
                self.steel_direct_used += 1;
            }
            if industry::unit_munitions_need(unit) {
                self.munitions_used += 1;
            }
            if industry::unit_machines_need(unit) {
                self.machines_used += 1;
            }
        }
    }

    fn remove_unit(&mut self, rules: legatum_core::experiments::RuleExperiments, unit: UnitKind) {
        if !self.has_supply {
            return;
        }
        for r in resources::unit_supply_resources_in(rules, unit)
            .into_iter()
            .flatten()
        {
            self.spare[r as usize] += 1;
        }
        if self.has_industry {
            if industry::unit_steel_need(unit) {
                self.steel_direct_used -= 1;
            }
            if industry::unit_munitions_need(unit) {
                self.munitions_used -= 1;
            }
            if industry::unit_machines_need(unit) {
                self.machines_used -= 1;
            }
        }
    }

    fn apply_upgrade(
        &mut self,
        rules: legatum_core::experiments::RuleExperiments,
        from: UnitKind,
        to: UnitKind,
    ) {
        self.remove_unit(rules, from);
        self.add_unit(rules, to);
    }

    fn complete_item(
        &mut self,
        item: ProductionItem,
        resisting: bool,
        had_factory: bool,
        factory_idle: bool,
        factory_online: bool,
    ) {
        if !self.has_industry {
            return;
        }
        if industry::item_steel_need(item) {
            self.steel_reserved -= 1;
            self.steel_direct_used += 1;
        }
        if industry::item_munitions_need(item) {
            self.munitions_reserved -= 1;
            self.munitions_used += 1;
        }
        if industry::item_machines_need(item) {
            self.machines_reserved -= 1;
            self.machines_used += 1;
        }
        if item
            == (ProductionItem::Building {
                building: BuildingKind::Forge,
            })
            && !resisting
            && !factory_idle
        {
            self.steel_supply += industry::STEEL_PER_FORGE;
        }
        if item
            == (ProductionItem::Building {
                building: BuildingKind::MunitionsWorks,
            })
            && !resisting
        {
            self.munitions_works_count += industry::MUNITIONS_PER_WORKS;
        }
        if item
            == (ProductionItem::Building {
                building: BuildingKind::Factory,
            })
            && !resisting
            && !had_factory
            && !factory_idle
        {
            self.factory_count += industry::MACHINES_PER_FACTORY;
        }
        if item == industry::PLANT && factory_online {
            self.add_synthetic_niter(industry::NITER_PER_PLANT);
        }
    }

    fn add_synthetic_niter(&mut self, delta: i32) {
        if !self.has_supply || !self.has_industry || delta == 0 {
            return;
        }
        let idx = Resource::Niter as usize;
        self.deposit_before_levy[idx] += delta;
        if !self.levied[idx] {
            self.supplied_total[idx] += delta;
            self.spare[idx] += delta;
        }
    }

    // Aircraft retain empire supply when upgrading, regardless of which city hosts them.
    fn project_air_upgrade(
        &mut self,
        view: &PlayerView,
        plane: UnitId,
        from: UnitKind,
        to: UnitKind,
    ) -> bool {
        let covered = view
            .aircraft
            .iter()
            .find(|a| a.id == plane)
            .is_none_or(|a| a.unsupplied != Some(Resource::Oil) && !a.unsupplied_steel);
        if !self.can_supply_upgrade(view.rule_experiments, from, to, false, covered) {
            return false;
        }
        self.apply_upgrade(view.rule_experiments, from, to);
        true
    }

    /// Mirrors `legatum_core::resources::upgrade_has_supply_with` (including Industry `Machines`
    /// and dual-resource Future Armour/Stealth `Silicon` + `Machines`).
    fn can_supply_upgrade(
        &self,
        rules: legatum_core::experiments::RuleExperiments,
        from: UnitKind,
        to: UnitKind,
        has_siege: bool,
        existing_covered: bool,
    ) -> bool {
        if !self.has_supply {
            return true;
        }
        if self.has_industry {
            let siege_released_steel =
                i32::from(has_siege && data::SIEGE_USES_IRON && data::built_in_siege(to));
            if industry::unit_steel_need(to) {
                return if industry::unit_steel_need(from) {
                    self.steel_supply >= 1 && existing_covered
                } else {
                    self.revealed[Resource::Iron as usize]
                        && (self.steel_spare() + siege_released_steel) >= 1
                };
            }
            if industry::unit_munitions_need(to) {
                return if industry::unit_munitions_need(from) {
                    self.revealed[Resource::Niter as usize]
                        && self.revealed[Resource::Coal as usize]
                        && self.munitions_works_count >= 1
                        && self.supplied_total[Resource::Niter as usize] >= 1
                        && self.supplied_total[Resource::Coal as usize] >= 1
                        && existing_covered
                } else {
                    let release_niter =
                        i32::from(industry::unit_direct_raw_need(from) == Some(Resource::Niter));
                    self.revealed[Resource::Niter as usize]
                        && self.revealed[Resource::Coal as usize]
                        && (self.munitions_works_count
                            - self.munitions_used
                            - self.munitions_reserved)
                            >= 1
                        && (self.spare[Resource::Niter as usize] + release_niter) >= 1
                        && self.spare[Resource::Coal as usize] >= 1
                };
            }
            if industry::unit_machines_need(to) {
                if industry::unit_machines_need(from) {
                    let oil_ok = self.revealed[Resource::Oil as usize]
                        && self.factory_count >= 1
                        && self.steel_supply >= 1
                        && self.supplied_total[Resource::Oil as usize] >= 1;
                    if self.revealed[Resource::Oil as usize] {
                        self.record_check(Resource::Oil, oil_ok);
                    }
                    if !oil_ok || !existing_covered {
                        return false;
                    }
                } else {
                    let release_steel =
                        i32::from(industry::unit_steel_need(from)) + siege_released_steel;
                    let eff_steel =
                        (self.steel_supply - self.steel_direct_used - self.steel_reserved
                            + release_steel)
                            .max(0);
                    let eff_cap = self
                        .factory_count
                        .min(eff_steel)
                        .min(self.supplied_total[Resource::Oil as usize]);
                    let oil_ok = self.revealed[Resource::Oil as usize]
                        && (eff_cap - self.machines_used - self.machines_reserved) >= 1;
                    if self.revealed[Resource::Oil as usize] {
                        self.record_check(Resource::Oil, oil_ok);
                    }
                    if !oil_ok {
                        return false;
                    }
                }
                if let Some(need) = resources::unit_upgrade_need_for(rules, from, to) {
                    let ok = self.revealed[need as usize] && self.spare[need as usize] >= 1;
                    if self.revealed[need as usize] {
                        self.record_check(need, ok);
                    }
                    return ok;
                }
                return true;
            }
        }
        resources::unit_upgrade_need_for(rules, from, to).is_none_or(|need| {
            let ok = self.revealed[need as usize] && self.spare[need as usize] >= 1;
            if self.revealed[need as usize] {
                self.record_check(need, ok);
            }
            ok
        })
    }

    /// Mirrors `legatum_core::resources::buy_check_with_supply` (including Industry `Machines`
    /// preserving any active city training reservation on unit purchases and Haber–Bosch Steel
    /// diversion).
    fn can_supply_buy(
        &self,
        view: &PlayerView,
        rules: legatum_core::experiments::RuleExperiments,
        techs: &KindSet<TechId>,
        sim: &SimCity<'_>,
        item: ProductionItem,
    ) -> bool {
        if !self.has_supply {
            return true;
        }
        if self.has_industry && item == industry::PLANT {
            return sim.has_working_factory(view, techs)
                && !industry::plant_steel_blocked(
                    self.steel_supply,
                    self.steel_committed(),
                    sim.steel_diverted(),
                    false,
                );
        }
        if self.has_industry && industry::item_steel_need(item) {
            return self.revealed[Resource::Iron as usize] && self.steel_spare() >= 1;
        }
        if self.has_industry && industry::item_munitions_need(item) {
            return self.revealed[Resource::Niter as usize]
                && self.revealed[Resource::Coal as usize]
                && self.munitions_spare() >= 1;
        }
        if self.has_industry && industry::item_machines_need(item) {
            let oil_ok = self.revealed[Resource::Oil as usize] && self.machines_spare() >= 1;
            if self.revealed[Resource::Oil as usize] {
                self.record_check(Resource::Oil, oil_ok);
            }
            if !oil_ok {
                return false;
            }
            if let Some(need) = resources::item_need_with(rules, techs, item) {
                let ok = self.revealed[need as usize] && self.spare[need as usize] >= 1;
                if self.revealed[need as usize] {
                    self.record_check(need, ok);
                }
                return ok;
            }
            return true;
        }
        let Some(r) = resources::item_need_with(rules, techs, item) else {
            return true;
        };
        let except = i32::from(sim.producing == Some(item));
        let ok = self.revealed[r as usize] && self.spare[r as usize] + except >= 1;
        if self.revealed[r as usize] {
            self.record_check(r, ok);
        }
        ok
    }

    fn add_deposit(&mut self, r: Resource, delta: i32) {
        if !self.has_supply || !self.revealed[r as usize] {
            return;
        }
        let idx = r as usize;
        let old_exportable = self.exportable_deposits[idx];
        let new_exportable = old_exportable + delta;
        self.exportable_deposits[idx] = new_exportable;
        self.deposit_before_levy[idx] += delta;
        if !self.levied[idx] {
            let old_delivered = resources::capped_outgoing_exports(
                old_exportable,
                self.committed_exports[idx],
                false,
            );
            let new_delivered = resources::capped_outgoing_exports(
                new_exportable,
                self.committed_exports[idx],
                false,
            );
            let net_delta = delta - (new_delivered - old_delivered);
            self.supplied_total[idx] += net_delta;
            self.spare[idx] += net_delta;
        }
    }

    /// Whether the orders so far gave the player a commercial endpoint it lacked at start of turn.
    fn opens_endpoint(&self, own_endpoints: &[usize]) -> bool {
        own_endpoints
            .iter()
            .any(|i| !self.start_endpoints.contains(i))
    }

    /// Update active outgoing and incoming strategic resource leases when `Order::Raze` or
    /// `Order::SetCityDisposition` changes which counterparties have a commercial road endpoint.
    fn sync_commercial_partners(
        &mut self,
        mut new_connected: BTreeSet<PlayerId>,
        own_endpoints: &[usize],
        resumed_policy: &ResumedImportPolicy<'_>,
    ) {
        // A new endpoint may lead round a hidden blocker; the start-of-turn ones do not.
        if !self.opens_endpoint(own_endpoints) {
            new_connected.retain(|p| !self.hidden.cut.contains(p));
        }
        if !self.has_supply || new_connected == self.connected_partners {
            return;
        }
        let mut new_committed = [0i32; Resource::ALL.len()];
        for &(to, r, amount) in &self.outgoing_leases {
            if new_connected.contains(&to) {
                new_committed[r as usize] += amount;
            }
        }
        for r in Resource::STRATEGIC {
            let idx = r as usize;
            let old_comm = self.committed_exports[idx];
            let next_comm = new_committed[idx];
            if old_comm != next_comm {
                self.committed_exports[idx] = next_comm;
                if self.revealed[idx] && !self.levied[idx] {
                    let old_deliv = resources::capped_outgoing_exports(
                        self.exportable_deposits[idx],
                        old_comm,
                        false,
                    );
                    let new_deliv = resources::capped_outgoing_exports(
                        self.exportable_deposits[idx],
                        next_comm,
                        false,
                    );
                    let net_delta = old_deliv - new_deliv;
                    self.supplied_total[idx] += net_delta;
                    self.spare[idx] += net_delta;
                }
            }
        }
        for (&(from, r), &(initial_delivered, contract_amount)) in &self.incoming_leases {
            let idx = r as usize;
            if !self.revealed[idx] || self.levied[idx] {
                continue;
            }
            let was_conn = self.connected_partners.contains(&from);
            let now_conn = new_connected.contains(&from);
            if was_conn == now_conn {
                continue;
            }
            let amount = if self.initial_connected.contains(&from) {
                initial_delivered
            } else if self.proven_full_resumed.contains(&(from, r))
                && !self.hidden.cut.contains(&from)
            {
                contract_amount
            } else {
                if now_conn && contract_amount > 0 {
                    self.reconnected_uncertain
                        .insert((from, r), contract_amount);
                }
                match resumed_policy {
                    ResumedImportPolicy::Zero => 0,
                    ResumedImportPolicy::Full => contract_amount,
                    ResumedImportPolicy::Exact(map) => map.get(&(from, r)).copied().unwrap_or(0),
                }
            };
            let delta = if now_conn { amount } else { -amount };
            self.supplied_total[idx] += delta;
            self.spare[idx] += delta;
        }
        self.connected_partners = new_connected;
    }

    fn apply_levy(&mut self, resources: &[Resource]) {
        for &r in resources {
            let idx = r as usize;
            if !self.levied[idx] {
                self.levied[idx] = true;
                if self.has_supply {
                    self.spare[idx] -= self.supplied_total[idx];
                    self.supplied_total[idx] = 0;
                }
            }
        }
    }
}

/// Keep `supply` synchronized with `provinces::outpost_deposits_suppressed` whenever an unannexed
/// outpost loses its last friendly military garrison or is annexed/razed.
#[allow(clippy::too_many_arguments)]
fn sync_outpost_deposit_suppression(
    view: &PlayerView,
    cid: CityId,
    disposition: CityDisposition,
    garrisoned: bool,
    faction: Faction,
    edits: &SimMapEdits,
    outpost_suppressed: &mut BTreeSet<CityId>,
    supply: &mut SimSupply,
) {
    let now_suppressed = provinces::outpost_deposits_suppressed(
        view.rule_experiments.provinces,
        disposition,
        garrisoned,
    );
    let was_suppressed = outpost_suppressed.contains(&cid);
    if now_suppressed == was_suppressed {
        return;
    }
    let sign = if now_suppressed {
        outpost_suppressed.insert(cid);
        -1
    } else {
        outpost_suppressed.remove(&cid);
        1
    };
    if !supply.has_supply {
        return;
    }
    let city_pos = view.cities.iter().find(|c| c.id == cid).map(|c| c.pos);
    for sv in &view.supply {
        for dep in &sv.deposits {
            if dep.city == Some(cid)
                && !dep.blocked
                && !edits.released_tiles.contains(&dep.hex)
                && !tile_occupied_by_enemy_view(view, edits, dep.hex)
            {
                let is_center = city_pos == Some(dep.hex);
                let mined = if is_center {
                    true
                } else if let Some(&(_, is_res)) = edits.improved_tiles.get(&dep.hex) {
                    is_res
                } else if edits.cleared_improvements.contains(&dep.hex) {
                    false
                } else {
                    dep.mined
                };
                supply.add_deposit(
                    sv.resource,
                    sign * resources::deposit_supply(
                        faction,
                        view.rule_experiments.faction_rules_off,
                        mined,
                    ),
                );
            }
        }
    }
}

#[derive(Clone)]
struct SimCity<'a> {
    view: &'a CityView,
    population: i32,
    food_stored: i32,
    disposition: CityDisposition,
    razing: bool,
    province_seat: bool,
    province_programme: Option<ProvinceProgramme>,
    province_pattern: Vec<BuildingKind>,
    province_manual_override: bool,
    producing: Option<ProductionItem>,
    production_queue: Vec<ProductionItem>,
    production_stored: i32,
    production_banked: BTreeMap<ProductionItem, i32>,
    buildings: Vec<BuildingKind>,
    walls_upgrades: u8,
    walls_damage: i32,
    territory: Vec<Hex>,
    grown_tiles: Vec<Hex>,
}

impl<'a> SimCity<'a> {
    fn is_unannexed_outpost(&self, view: &PlayerView) -> bool {
        view.rule_experiments.provinces && self.disposition != CityDisposition::Annexed
    }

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

    fn is_idle_tier(
        &self,
        rules: legatum_core::experiments::RuleExperiments,
        known_techs: &KindSet<TechId>,
        tier: BuildingKind,
    ) -> bool {
        let Some(d) = self.view.detail.as_ref() else {
            return false;
        };
        resources::idle_tier_with(rules, known_techs, tier, |building| {
            d.idle_buildings.iter().any(|ib| ib.building == building)
        })
        .is_some()
    }

    fn has_working_factory(&self, view: &PlayerView, known_techs: &KindSet<TechId>) -> bool {
        self.view.detail.as_ref().is_some_and(|d| d.resistance == 0)
            && !self.is_unannexed_outpost(view)
            && data::has_building(&self.buildings, BuildingKind::Factory)
            && !self.is_idle_tier(view.rule_experiments, known_techs, BuildingKind::Factory)
    }

    /// Mirrors `resources::factory_online` using the turn-start supply snapshot in `idle_buildings`.
    fn factory_online(&self, view: &PlayerView) -> bool {
        self.view.detail.as_ref().is_some_and(|d| {
            d.resistance == 0
                && !self.is_unannexed_outpost(view)
                && data::has_building(&self.buildings, BuildingKind::Factory)
                && !d
                    .idle_buildings
                    .iter()
                    .any(|ib| matches!(ib.building, BuildingKind::Forge | BuildingKind::Factory))
        })
    }

    fn steel_diverted(&self) -> bool {
        industry::steel_diverted_for(
            self.producing,
            data::has_building(&self.buildings, BuildingKind::HaberBoschPlant),
        )
    }

    fn can_divert_factory_steel(&self, view: &PlayerView, known_techs: &KindSet<TechId>) -> bool {
        self.has_working_factory(view, known_techs)
            && !data::has_building(&self.buildings, BuildingKind::HaberBoschPlant)
    }
}

#[derive(Clone, Default)]
struct SimMapEdits {
    improved_tiles: BTreeMap<Hex, (ImprovementKind, bool)>,
    cleared_improvements: BTreeSet<Hex>,
    new_landmarks: BTreeSet<Hex>,
    new_camps: BTreeSet<Hex>,
    released_tiles: BTreeSet<Hex>,
}

fn tile_has_intact_resource_mine(
    tile: &TileView,
    h: Hex,
    resource: Resource,
    edits: &SimMapEdits,
) -> bool {
    if let Some(&(_, is_res)) = edits.improved_tiles.get(&h) {
        is_res
    } else if edits.cleared_improvements.contains(&h) {
        false
    } else {
        tile.improvement
            .is_some_and(|imp| !imp.pillaged && imp.kind == improvements::kind_for(resource))
    }
}

fn tile_is_unowned_view(
    view: &PlayerView,
    claimed_tiles: &BTreeSet<Hex>,
    edits: &SimMapEdits,
    h: Hex,
) -> bool {
    if claimed_tiles.contains(&h) {
        return false;
    }
    if edits.released_tiles.contains(&h) {
        return true;
    }
    view.tile(h).is_some_and(|t| t.owner.is_none())
}

fn sim_tile_potential(
    view: &PlayerView,
    h: Hex,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
) -> Yields {
    let Some(t) = view.tile(h) else {
        return Yields::ZERO;
    };
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);
    let knows = |tech: TechId| known_techs.contains(&tech);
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
        let resource_y = t.resource.map_or(Yields::ZERO, |r| {
            improvements::resource_yields(view.rule_experiments, r, knows)
        });
        terrain_y + river_y + resource_y
    };
    if no_gold {
        potential.gold = 0;
    }
    potential
}

/// Count worked, unpillaged, non-center, non-landmark Farms in `sim`'s territory (mirrors
/// `legatum_core::economy::fertilizer_farms`).
fn sim_working_farms(view: &PlayerView, sim: &SimCity<'_>, edits: &SimMapEdits) -> i32 {
    let c = sim.view;
    let mut farms = 0;
    for &h in &sim.territory {
        if h == c.pos || h.distance(c.pos) > data::CITY_WORK_RADIUS {
            continue;
        }
        let Some(tile) = view.tile(h) else {
            continue;
        };
        if tile.blocked
            || tile_occupied_by_enemy_view(view, edits, h)
            || tile.landmark.is_some()
            || edits.new_landmarks.contains(&h)
        {
            continue;
        }
        let is_farm = if let Some(&(kind, _)) = edits.improved_tiles.get(&h) {
            kind == ImprovementKind::Farm
        } else if edits.cleared_improvements.contains(&h) {
            false
        } else {
            tile.improvement
                .is_some_and(|imp| !imp.pillaged && imp.kind == ImprovementKind::Farm)
        };
        if is_farm {
            farms += 1;
        }
    }
    farms
}

/// Sum a city's raw tile yields (`city center + fresh water + worked tiles + river tiles +
/// resources + improvements`) from `PlayerView` and `SimMapEdits`, matching the tile loop in
/// `legatum_core::economy::yields_base`.
fn sim_city_tile_totals(
    view: &PlayerView,
    sim: &SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
) -> Yields {
    let c = sim.view;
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
        total += improvements::resource_yields(view.rule_experiments, r, knows);
    }

    for &h in &sim.territory {
        if h == c.pos || h.distance(c.pos) > data::CITY_WORK_RADIUS {
            continue;
        }
        let Some(tile) = view.tile(h) else {
            continue;
        };
        if tile.blocked || tile_occupied_by_enemy_view(view, edits, h) {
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
                    total += improvements::resource_yields(view.rule_experiments, r, knows);
                }
            } else {
                total += improvements::terrain_yields(kind, knows);
            }
        } else if !edits.cleared_improvements.contains(&h)
            && let Some(imp) = tile.improvement
            && !imp.pillaged
        {
            if let Some(r) = tile.resource
                && imp.kind == improvements::kind_for(r)
            {
                total += improvements::resource_yields(view.rule_experiments, r, knows);
            } else {
                total += improvements::terrain_yields(imp.kind, knows);
            }
        }
    }
    total
}

/// Recompute a city's per-turn yields for `item` (with an optional extra tile-yield delta used for
/// fog-safe upper-bound checks on unrevealed deposits), delegating all post-tile and per-item
/// modifiers directly to `legatum_core::economy::city_totals_from_tiles`.
#[allow(clippy::too_many_arguments)]
fn sim_city_yields_with_tile_bonus(
    view: &PlayerView,
    sim: &SimCity<'_>,
    item: Option<ProductionItem>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    science_conversion: ScienceConversion,
    tomb_stopped: bool,
    inca_food_upkeep: i32,
    decadence_percent: i32,
    corridor_export: i32,
    edits: &SimMapEdits,
    extra_tile_yields: Yields,
) -> Yields {
    let c = sim.view;
    let Some(d) = c.detail.as_ref() else {
        return Yields::ZERO;
    };
    if d.resistance > 0 || sim.is_unannexed_outpost(view) {
        return Yields::ZERO;
    }
    let tile_totals =
        sim_city_tile_totals(view, sim, faction, known_techs, edits) + extra_tile_yields;
    let wonders: Vec<legatum_core::wonders::Wonder> = sim
        .territory
        .iter()
        .filter_map(|&h| view.tile(h).and_then(|t| t.wonder))
        .collect();
    let india_neighbors = if faction == Faction::India {
        view.cities
            .iter()
            .filter(|other| {
                other.owner == view.me
                    && other.id != c.id
                    && other.pos.distance(c.pos) <= data::INDIA_NETWORK_RADIUS
            })
            .count() as i32
    } else {
        0
    };
    let capital_distance = if matches!(faction, Faction::India | Faction::Mongols) {
        view.cities
            .iter()
            .find(|x| x.owner == view.me && x.is_capital)
            .map(|cap| cap.pos.distance(c.pos))
    } else {
        None
    };
    let fertilized_farms = if view.rule_experiments.industry
        && data::has_building(&sim.buildings, BuildingKind::FertilizerWorks)
    {
        sim_working_farms(view, sim, edits)
    } else {
        0
    };
    let inputs = economy::CityYieldInputs {
        rules: &view.rule_experiments,
        faction,
        population: sim.population,
        is_capital: c.is_capital,
        resisting: d.resistance > 0,
        occupied: c.occupation_lock.is_some(),
        buildings: &sim.buildings,
        wonders: &wonders,
        india_neighbors,
        capital_distance,
        decadence_percent,
        all_researched: legatum_core::eras::all_researched(known_techs),
        science_conversion,
        tomb_work: tomb_stopped,
        inca_food_upkeep,
        corridor_export,
        fertilized_farms,
        item,
    };
    economy::city_totals_from_tiles(
        &inputs,
        tile_totals,
        |tech| known_techs.contains(&tech),
        |building| sim.is_idle_tier(view.rule_experiments, known_techs, building),
    )
}

/// Recompute a city's per-turn yields for `item`, sharing core's `city_totals_from_tiles`.
#[allow(clippy::too_many_arguments)]
fn sim_city_yields(
    view: &PlayerView,
    sim: &SimCity<'_>,
    item: Option<ProductionItem>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    science_conversion: ScienceConversion,
    tomb_stopped: bool,
    inca_food_upkeep: i32,
    decadence_percent: i32,
    corridor_export: i32,
    edits: &SimMapEdits,
) -> Yields {
    sim_city_yields_with_tile_bonus(
        view,
        sim,
        item,
        faction,
        known_techs,
        science_conversion,
        tomb_stopped,
        inca_food_upkeep,
        decadence_percent,
        corridor_export,
        edits,
        Yields::ZERO,
    )
}

/// Component-wise maximum of two `Yields`.
fn yields_max(a: Yields, b: Yields) -> Yields {
    Yields::new(
        a.food.max(b.food),
        a.production.max(b.production),
        a.gold.max(b.gold),
        a.science.max(b.science),
    )
}

/// Component-wise minimum of two `Yields`.
fn yields_min(a: Yields, b: Yields) -> Yields {
    Yields::new(
        a.food.min(b.food),
        a.production.min(b.production),
        a.gold.min(b.gold),
        a.science.min(b.science),
    )
}

/// Lower and upper bounds `(min_delta, max_delta)` on tile-yield changes `sim` could experience
/// if unmasked (`tile.resource == None`) tiles hide deposits of `newly_revealed` (strictly
/// fog-safe: inspects only `PlayerView`). `min_delta` is `Yields::ZERO` unless `CodeOfLaws` was
/// learned in the same `ChooseFreeTechs` and a hidden deposit could pull its ring-2 claim to a
/// lower-yield tile.
#[allow(clippy::too_many_arguments)]
fn hidden_tile_yield_bounds(
    view: &PlayerView,
    sim: &SimCity<'_>,
    faction: Faction,
    newly_revealed: &[Resource],
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
    code_of_laws_claimed: Option<Hex>,
    claimed_tiles: &BTreeSet<Hex>,
) -> (Yields, Yields) {
    let knows = |tech: TechId| known_techs.contains(&tech);
    let mut min_delta = Yields::ZERO;
    let mut max_delta = Yields::ZERO;
    let c = sim.view;

    // 1. City center: automatically improves any resource on it.
    if let Some(center) = view.tile(c.pos)
        && center.resource.is_none()
        && center.landmark.is_none()
        && !edits.new_landmarks.contains(&c.pos)
        && center
            .terrain
            .is_none_or(|t| t.is_land() && t.move_cost().is_some())
    {
        let mut best = Yields::ZERO;
        for &r in newly_revealed {
            best = yields_max(
                best,
                improvements::resource_yields(view.rule_experiments, r, knows),
            );
        }
        max_delta += best;
    }

    // 2. Worked non-center tiles: only gain yield on reveal when an intact terrain improvement
    //    already matches the resource's improvement kind (e.g. a bare-Hill Mine on Iron or Coal).
    for &h in &sim.territory {
        if h == c.pos || h.distance(c.pos) > data::CITY_WORK_RADIUS {
            continue;
        }
        let Some(tile) = view.tile(h) else {
            continue;
        };
        if tile.resource.is_some()
            || tile.blocked
            || tile_occupied_by_enemy_view(view, edits, h)
            || tile.landmark.is_some()
            || edits.new_landmarks.contains(&h)
        {
            continue;
        }
        let imp_kind = if let Some(&(kind, _)) = edits.improved_tiles.get(&h) {
            Some(kind)
        } else if !edits.cleared_improvements.contains(&h) {
            tile.improvement
                .filter(|imp| !imp.pillaged)
                .map(|imp| imp.kind)
        } else {
            None
        };
        let Some(kind) = imp_kind else {
            continue;
        };
        let base_imp = improvements::terrain_yields(kind, knows);
        let mut best = Yields::ZERO;
        for &r in newly_revealed {
            if improvements::kind_for(r) == kind {
                let res_y = improvements::resource_yields(view.rule_experiments, r, knows);
                best = yields_max(
                    best,
                    Yields::new(
                        (res_y.food - base_imp.food).max(0),
                        (res_y.production - base_imp.production).max(0),
                        (res_y.gold - base_imp.gold).max(0),
                        (res_y.science - base_imp.science).max(0),
                    ),
                );
            }
        }
        max_delta += best;
    }

    // 3. If Code of Laws was also learned in the same ChooseFreeTechs, hidden deposits on unowned
    //    ring-2 tiles could alter `border_pull` and change which ring-2 tile this city claimed.
    if let Some(claimed_hex) = code_of_laws_claimed {
        let has_working_works = view.rule_experiments.industry
            && data::has_building(&sim.buildings, BuildingKind::FertilizerWorks)
            && !sim.is_idle_tier(
                view.rule_experiments,
                known_techs,
                BuildingKind::FertilizerWorks,
            );
        let tile_yield_of = |h: Hex, allow_hidden: bool| -> Yields {
            let Some(tile) = view.tile(h) else {
                return Yields::ZERO;
            };
            if tile.blocked
                || tile_occupied_by_enemy_view(view, edits, h)
                || tile.landmark.is_some()
                || edits.new_landmarks.contains(&h)
            {
                return Yields::ZERO;
            }
            let mut y = Yields::ZERO;
            if let Some(terrain) = tile.terrain {
                y += data::terrain_yields(faction, terrain);
                if tile.has_river() && terrain.is_land() && terrain.move_cost().is_some() {
                    y.food += legatum_core::rivers::RIVER_TILE_FOOD;
                }
            }
            let imp_kind = if let Some(&(kind, _)) = edits.improved_tiles.get(&h) {
                Some(kind)
            } else if !edits.cleared_improvements.contains(&h) {
                tile.improvement
                    .filter(|imp| !imp.pillaged)
                    .map(|imp| imp.kind)
            } else {
                None
            };
            if let Some(kind) = imp_kind {
                if has_working_works && kind == ImprovementKind::Farm {
                    y.food += economy::FOOD_PER_FERTILIZED_FARM;
                }
                if let Some(r) = tile.resource
                    && improvements::kind_for(r) == kind
                {
                    y += improvements::resource_yields(view.rule_experiments, r, knows);
                } else {
                    let base_imp = improvements::terrain_yields(kind, knows);
                    let mut best = base_imp;
                    if allow_hidden && tile.resource.is_none() {
                        for &r in newly_revealed {
                            if improvements::kind_for(r) == kind {
                                best = yields_max(
                                    best,
                                    improvements::resource_yields(view.rule_experiments, r, knows),
                                );
                            }
                        }
                    }
                    y += best;
                }
            }
            y
        };
        let baseline_y = tile_yield_of(claimed_hex, false);
        let mut best_swap = Yields::ZERO;
        let mut worst_swap = Yields::ZERO;
        for &h in &sim.territory {
            if h == claimed_hex {
                continue;
            }
            for n in h.neighbors() {
                if n.distance(c.pos) == 2
                    && (n == claimed_hex || tile_is_unowned_view(view, claimed_tiles, edits, n))
                {
                    let cand_max = tile_yield_of(n, true);
                    best_swap = yields_max(
                        best_swap,
                        Yields::new(
                            (cand_max.food - baseline_y.food).max(0),
                            (cand_max.production - baseline_y.production).max(0),
                            (cand_max.gold - baseline_y.gold).max(0),
                            (cand_max.science - baseline_y.science).max(0),
                        ),
                    );
                    let cand_min = tile_yield_of(n, false);
                    worst_swap = yields_min(
                        worst_swap,
                        Yields::new(
                            (cand_min.food - baseline_y.food).min(0),
                            (cand_min.production - baseline_y.production).min(0),
                            (cand_min.gold - baseline_y.gold).min(0),
                            (cand_min.science - baseline_y.science).min(0),
                        ),
                    );
                }
            }
        }
        max_delta += best_swap;
        min_delta += worst_swap;
    }

    (min_delta, max_delta)
}

/// Whether a hidden deposit of any resource in `newly_revealed` on an unmasked passable land tile
/// could invalidate `item` once revealed (`improvements::check` rejects an improvement whose kind
/// differs from `improvements::kind_for(resource)`). Strictly fog-safe: inspects only `PlayerView`.
fn reveal_could_invalidate_item(
    view: &PlayerView,
    item: ProductionItem,
    newly_revealed: &[Resource],
) -> bool {
    if newly_revealed.is_empty() {
        return false;
    }
    let ProductionItem::Improvement { improvement, tile } = item else {
        return false;
    };
    if view.tiles.is_empty() {
        return newly_revealed
            .iter()
            .any(|&r| improvements::kind_for(r) != improvement);
    }
    let Some(t) = view.tile(tile) else {
        return false;
    };
    if t.resource.is_some()
        || t.terrain
            .is_some_and(|terrain| !terrain.is_land() || terrain.move_cost().is_none())
    {
        return false;
    }
    newly_revealed
        .iter()
        .any(|&r| improvements::kind_for(r) != improvement)
}

/// Shared Phase 6 growth/starvation step (mirrors `process_city_step` in `crates/core/src/rules/cities.rs`).
#[allow(clippy::too_many_arguments)]
fn projected_city_growth(
    c: &CityView,
    d: &legatum_core::view::CityDetail,
    population: i32,
    food_stored: i32,
    food: i32,
    razing: bool,
    egypt: bool,
    gate_open: bool,
    paying_food_tribute: bool,
    decadence_percent: i32,
) -> (i32, bool) {
    let growth_threshold = if population == c.population {
        d.growth_threshold
    } else {
        economy::decadence_growth(data::growth_threshold(population), decadence_percent)
    };
    if razing || d.growth_threshold <= 0 || growth_threshold <= 0 {
        return (population, false);
    }
    if egypt && gate_open && food < data::FOOD_PER_POP * population {
        let balance = food_stored.saturating_add(food - data::FOOD_PER_POP * population);
        let next_pop = if balance < 0 && population > 1 {
            population - 1
        } else {
            population
        };
        (next_pop, false)
    } else if !egypt || !gate_open {
        let food_total = i64::from(food_stored) + i64::from(food)
            - i64::from(data::FOOD_PER_POP) * i64::from(population);
        if paying_food_tribute {
            let next_pop = if food_total < 0 && population > 1 {
                population - 1
            } else {
                population
            };
            (next_pop, false)
        } else {
            let next_stored =
                food_total.clamp(0, i64::from(legatum_core::validation::MAX_STORED)) as i32;
            if next_stored >= growth_threshold
                && population < legatum_core::validation::MAX_POPULATION
            {
                (population + 1, true)
            } else if food_total < 0 && population > 1 {
                (population - 1, false)
            } else {
                (population, false)
            }
        }
    } else {
        (population, false)
    }
}

struct RevealReachableBuilds {
    items: Vec<(ProductionItem, i32)>,
    can_be_idle: bool,
}

/// Compute every `(item, available_stored)` pair `sim_pre` could end up working on after
/// `prepare_city_production` under fog-consistent hidden deposits of `newly_revealed`, plus
/// whether `sim_pre` could end up idle (`producing == None`). Shared across earlier cities and
/// `dest`, covering both active builds and idle queues in one place.
#[allow(clippy::too_many_arguments)]
fn city_reveal_reachable_builds(
    view: &PlayerView,
    sim_pre: &SimCity<'_>,
    pop_range: (i32, i32),
    faction: Faction,
    newly_revealed: &[Resource],
    known_techs: &KindSet<TechId>,
    supply: &SimSupply,
    orders: &[Order],
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    aircraft_counts: &BTreeMap<CityId, usize>,
    air_cap: usize,
    edits: &SimMapEdits,
    empire: SimEmpireContext,
    adj_spawn_uncertain: bool,
) -> RevealReachableBuilds {
    let mut out = RevealReachableBuilds {
        items: Vec::new(),
        can_be_idle: false,
    };
    let push_candidate = |items: &mut Vec<(ProductionItem, i32)>, entry: (ProductionItem, i32)| {
        if !items.contains(&entry) {
            items.push(entry);
        }
    };

    let mut sim_min = sim_pre.clone();
    sim_min.population = pop_range.0;
    let mut sim_max = sim_pre.clone();
    sim_max.population = pop_range.1;

    let has_air_upgrade = orders
        .iter()
        .any(|o| matches!(o, Order::UpgradeAircraft { .. }));

    let walk_queue = |carry_stored: i32, out: &mut RevealReachableBuilds| {
        for &q_item in &sim_pre.production_queue {
            if sim_item_invalid(
                view,
                &sim_max,
                &sim_pre.buildings,
                sim_pre.walls_upgrades,
                sim_pre.walls_damage,
                q_item,
                faction,
                known_techs,
                edits,
                empire,
                true,
            ) {
                continue;
            }
            let need = resources::item_need_with(view.rule_experiments, known_techs, q_item);
            let needs_machines = supply.has_industry && industry::item_machines_need(q_item);
            let plant_blocked = supply.has_industry
                && q_item == industry::PLANT
                && sim_start_supply_blocked(
                    view,
                    view.rule_experiments,
                    known_techs,
                    sim_pre,
                    q_item,
                    supply,
                );
            let idle_tier_blocked = matches!(
                q_item,
                ProductionItem::Building { building }
                    if data::building_predecessor(building)
                        .is_some_and(|below| sim_pre.is_idle_tier(view.rule_experiments, known_techs, below))
            );
            let machines_impossible = needs_machines
                && supply.has_supply
                && !has_air_upgrade
                && (supply.steel_supply - supply.machines_used - supply.machines_reserved < 1
                    || (!newly_revealed.contains(&Resource::Oil) && {
                        let oil_ok =
                            supply.revealed[Resource::Oil as usize] && supply.machines_spare() >= 1;
                        if supply.revealed[Resource::Oil as usize] {
                            supply.record_check(Resource::Oil, oil_ok);
                        }
                        !oil_ok
                    }));
            let impossibly_unsupplied = idle_tier_blocked
                || machines_impossible
                || plant_blocked
                || need.is_some_and(|r| {
                    supply.has_supply && !newly_revealed.contains(&r) && !has_air_upgrade && {
                        let ok = supply.revealed[r as usize] && supply.spare[r as usize] >= 1;
                        if supply.revealed[r as usize] {
                            supply.record_check(r, ok);
                        }
                        !ok
                    }
                });
            let placement_blocked = sim_placement_blocked(
                view,
                units,
                aircraft_counts,
                air_cap,
                sim_pre,
                edits,
                q_item,
            );
            let land_unit_adj_risk = adj_spawn_uncertain
                && matches!(q_item, ProductionItem::Unit { unit } if !data::is_aircraft(unit));
            let placement_risk = placement_blocked || land_unit_adj_risk;
            let definitely_placement_blocked = placement_blocked && !land_unit_adj_risk;

            if !impossibly_unsupplied && !definitely_placement_blocked {
                let banked = sim_pre.production_banked.get(&q_item).copied().unwrap_or(0);
                let egypt_bldg = matches!(q_item, ProductionItem::Building { .. })
                    && faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction();
                let avail = if egypt_bldg {
                    banked
                } else {
                    legatum_core::validation::add_stored(carry_stored, banked)
                };
                push_candidate(&mut out.items, (q_item, avail));
            }

            let possibly_invalid = reveal_could_invalidate_item(view, q_item, newly_revealed)
                || (pop_range.0 != pop_range.1
                    && sim_item_invalid(
                        view,
                        &sim_min,
                        &sim_pre.buildings,
                        sim_pre.walls_upgrades,
                        sim_pre.walls_damage,
                        q_item,
                        faction,
                        known_techs,
                        edits,
                        empire,
                        true,
                    ));
            let definitely_supplied = !idle_tier_blocked
                && !plant_blocked
                && ((need.is_none() && !needs_machines) || !supply.has_supply);
            if !possibly_invalid && definitely_supplied && !placement_risk {
                return;
            }
        }
        out.can_be_idle = true;
    };

    if let Some(active) = sim_pre.producing {
        let active_invalid_max = sim_item_invalid(
            view,
            &sim_max,
            &sim_pre.buildings,
            sim_pre.walls_upgrades,
            sim_pre.walls_damage,
            active,
            faction,
            known_techs,
            edits,
            empire,
            false,
        );
        let active_invalid_min = if pop_range.0 != pop_range.1 {
            sim_item_invalid(
                view,
                &sim_min,
                &sim_pre.buildings,
                sim_pre.walls_upgrades,
                sim_pre.walls_damage,
                active,
                faction,
                known_techs,
                edits,
                empire,
                false,
            )
        } else {
            active_invalid_max
        };
        let active_reveal_invalid = reveal_could_invalidate_item(view, active, newly_revealed);
        let active_placement_blocked = sim_placement_blocked(
            view,
            units,
            aircraft_counts,
            air_cap,
            sim_pre,
            edits,
            active,
        );
        let land_unit_adj_risk = adj_spawn_uncertain
            && matches!(active, ProductionItem::Unit { unit } if !data::is_aircraft(unit));
        let active_placement_risk = active_placement_blocked || land_unit_adj_risk;
        let active_definitely_deferred =
            active_placement_blocked && !sim_pre.production_queue.is_empty() && !land_unit_adj_risk;

        if !active_invalid_max && !active_definitely_deferred {
            push_candidate(&mut out.items, (active, sim_pre.production_stored));
        }

        let active_can_drop = active_invalid_min || active_reveal_invalid;
        let active_can_defer = !sim_pre.production_queue.is_empty() && active_placement_risk;
        if active_can_drop || active_can_defer {
            let carry = if matches!(active, ProductionItem::Project { .. }) {
                sim_pre.production_stored
            } else {
                0
            };
            walk_queue(carry, &mut out);
        }
    } else {
        let wonder_lost_this_turn = sim_pre
            .view
            .detail
            .as_ref()
            .is_some_and(|d| d.wonder_lost.as_ref().is_some_and(|w| w.turn == view.turn));
        if wonder_lost_this_turn || sim_pre.production_queue.is_empty() {
            out.can_be_idle = true;
        } else {
            walk_queue(sim_pre.production_stored, &mut out);
        }
    }

    out
}

/// Apply a completed or purchased tile improvement to `edits` and `supply`.
fn sim_apply_improvement(
    view: &PlayerView,
    tile: Hex,
    improvement: ImprovementKind,
    faction: Faction,
    supply: &mut SimSupply,
    edits: &mut SimMapEdits,
) {
    let res = view
        .tile(tile)
        .and_then(|t| t.resource)
        .filter(|r| improvements::kind_for(*r) == improvement);
    let is_res = res.is_some();
    if let Some(r) = res.filter(|r| resources::is_strategic(*r))
        && !tile_occupied_by_enemy_view(view, edits, tile)
    {
        let was_mined = view
            .tile(tile)
            .is_some_and(|t| tile_has_intact_resource_mine(t, tile, r, edits));
        if !was_mined {
            let techs: KindSet<TechId> = view.research.known.iter().copied().collect();
            supply.add_deposit(
                r,
                resources::mine_supply_gain_for(view.rule_experiments, faction, &techs, r),
            );
        }
    }
    edits.cleared_improvements.remove(&tile);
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
        let strategic = view.tile(h).is_some_and(|t| {
            t.resource.is_some_and(|r| {
                resources::is_strategic(r)
                    && resources::known_to(view.rule_experiments, r, known_techs)
            })
        });
        economy::tile_score(
            sim_tile_potential(view, h, faction, known_techs, edits),
            legatum_core::CityFocus::Balanced,
        ) + if strategic { 100 } else { 0 }
    };
    held.iter()
        .filter(|(_, h)| h.distance(sim.view.pos) > data::CITY_WORK_RADIUS)
        .min_by_key(|(i, h)| (keep_value(*h), std::cmp::Reverse(*i)))
        .or(held.last())
        .map(|(_, h)| *h)
}

/// Mirrors `legatum_core::rules::cities::next_claim` (when `ring_filter` is `None`) and
/// `claim_code_of_laws_tile` (when `ring_filter` is `Some(2)`) on `PlayerView` + `SimCity`.
fn sim_next_claim_in_ring(
    view: &PlayerView,
    sim: &SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    claimed_tiles: &BTreeSet<Hex>,
    edits: &SimMapEdits,
    ring_filter: Option<i32>,
) -> Option<Hex> {
    let mut candidates = BTreeSet::new();
    for &h in &sim.territory {
        for n in h.neighbors() {
            if tile_is_unowned_view(view, claimed_tiles, edits, n) {
                candidates.insert(n);
            }
        }
    }
    let ring = match ring_filter {
        Some(r) => r,
        None => candidates.iter().map(|h| h.distance(sim.view.pos)).min()?,
    };
    let focus = if faction == Faction::Egypt && view.rule_experiments.egypt_nile() {
        legatum_core::CityFocus::Growth
    } else {
        economy::auto_focus_for(sim.population, sim.producing)
    };
    let is_unclaimed_deposit = |x: Hex| {
        tile_is_unowned_view(view, claimed_tiles, edits, x)
            && view.tile(x).is_some_and(|t| {
                t.resource.is_some_and(|r| {
                    resources::is_strategic(r)
                        && resources::known_to(view.rule_experiments, r, known_techs)
                })
            })
    };
    let border_pull =
        |h: Hex| {
            if is_unclaimed_deposit(h) {
                resources::BORDER_PULL_DEPOSIT
            } else if h.neighbors().into_iter().any(|n| {
                n.distance(sim.view.pos) <= data::CITY_WORK_RADIUS && is_unclaimed_deposit(n)
            }) {
                resources::BORDER_PULL_NEXT
            } else {
                0
            }
        };
    let claim_score = |h: Hex| {
        let Some(t) = view.tile(h) else {
            return 0;
        };
        economy::tile_score(
            sim_tile_potential(view, h, faction, known_techs, edits),
            focus,
        ) + legatum_core::rules::cities::CLAIM_PULL_WEIGHT * border_pull(h)
            + if t.wonder.is_some() { 200 } else { 0 }
    };
    candidates
        .into_iter()
        .filter(|h| h.distance(sim.view.pos) == ring)
        .max_by_key(|h| (claim_score(*h), std::cmp::Reverse(*h)))
}

fn sim_next_claim(
    view: &PlayerView,
    sim: &SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    claimed_tiles: &BTreeSet<Hex>,
    edits: &SimMapEdits,
) -> Option<Hex> {
    sim_next_claim_in_ring(view, sim, faction, known_techs, claimed_tiles, edits, None)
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
    supply: &mut SimSupply,
    claimed_tiles: &mut BTreeSet<Hex>,
    edits: &mut SimMapEdits,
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
            if let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                && !tile_occupied_by_enemy_view(view, edits, tile)
            {
                let mined = tile_has_intact_resource_mine(t, tile, r, edits);
                supply.add_deposit(
                    r,
                    -resources::deposit_supply(
                        faction,
                        view.rule_experiments.faction_rules_off,
                        mined,
                    ),
                );
            }
        }
        sim.grown_tiles.retain(|h| *h != tile);
        sim.territory.retain(|h| *h != tile);
        claimed_tiles.remove(&tile);
        edits.released_tiles.insert(tile);
    }
}

/// Mirrors `legatum_core::rules::cities::settle_territory` (used by Emigration and Swarm):
/// releases excess grown tiles above `population - 1`, then claims missing grown tiles up to
/// `population - 1`.
#[allow(clippy::too_many_arguments)]
fn sim_settle_territory(
    view: &PlayerView,
    sim: &mut SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    supply: &mut SimSupply,
    claimed_tiles: &mut BTreeSet<Hex>,
    edits: &mut SimMapEdits,
) {
    sim_shrink_territory(
        view,
        sim,
        faction,
        known_techs,
        supply,
        claimed_tiles,
        edits,
    );
    let target = (sim.population - 1).max(0) as usize;
    while sim.grown_tiles.len() < target {
        let Some(tile) = sim_next_claim(view, sim, faction, known_techs, claimed_tiles, edits)
        else {
            break;
        };
        sim.territory.push(tile);
        sim.grown_tiles.push(tile);
        claimed_tiles.insert(tile);
        edits.released_tiles.remove(&tile);
        if let Some(t) = view.tile(tile)
            && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
            && !tile_occupied_by_enemy_view(view, edits, tile)
        {
            let mined = tile_has_intact_resource_mine(t, tile, r, edits);
            supply.add_deposit(
                r,
                resources::deposit_supply(faction, view.rule_experiments.faction_rules_off, mined),
            );
        }
    }
}

/// Lightweight empire-wide snapshot for `SimProductionEnv` (`economy::ProductionCheckEnv`),
/// separating other-city checks from the mutable `SimCity` currently being validated.
#[derive(Clone, Copy)]
struct SimEmpireContext {
    own_great_work_done: bool,
    great_deed_allowed: bool,
    /// Which of `data::GREAT_WORKS` the city's missions let it build. All outside a missions game.
    wonders_here: [bool; data::GREAT_WORKS.len()],
    race: bool,
    other_city_building_great_work: bool,
    other_city_building_yam_relay: bool,
    other_city_building_diwan: bool,
    all_other_cities_have_market: bool,
    yam_relay_stands: bool,
    diwan_stands: bool,
    other_cities_with_library: usize,
    other_cities_with_bank: usize,
    other_cities_with_factory: usize,
}

impl SimEmpireContext {
    #[allow(clippy::too_many_arguments)]
    fn for_city(
        view: &PlayerView,
        sim_cities: &BTreeMap<CityId, SimCity<'_>>,
        cid: CityId,
        completed_great_works: &KindSet<BuildingKind>,
        completed_yam_relay: bool,
        completed_diwan: bool,
        missions: &legatum_core::missions::ProjectedMissions,
    ) -> Self {
        let wonders_here = data::GREAT_WORKS.map(|b| missions.wonder_allowed(cid, b));
        let own_great_work_done = !completed_great_works.is_empty()
            || view
                .great_works
                .iter()
                .any(|gw| gw.player == view.me && gw.completed.is_some());
        let yam_relay_stands = completed_yam_relay
            || view.courier_halls.iter().any(|h| h.of == view.me)
            || view.tiles.iter().any(|t| {
                t.landmark
                    .is_some_and(|l| l.of == view.me && l.building == BuildingKind::YamRelayStation)
            });
        let diwan_stands = completed_diwan || view.imperial_diwans.iter().any(|d| d.of == view.me);
        let mut other_city_building_great_work = false;
        let mut other_city_building_yam_relay = false;
        let mut other_city_building_diwan = false;
        let mut all_other_cities_have_market = true;
        let mut other_cities_with_library = 0usize;
        let mut other_cities_with_bank = 0usize;
        let mut other_cities_with_factory = 0usize;
        let is_yam = |item: &ProductionItem| {
            matches!(
                item,
                ProductionItem::Building {
                    building: BuildingKind::YamRelayStation
                } | ProductionItem::Wonder {
                    building: BuildingKind::YamRelayStation,
                    ..
                }
            )
        };
        let is_diwan = |item: &ProductionItem| {
            *item
                == (ProductionItem::Building {
                    building: BuildingKind::ImperialDiwan,
                })
        };
        for (&other_id, other) in sim_cities {
            if other_id == cid {
                continue;
            }
            if other.producing.is_some_and(data::is_great_work_item)
                || other
                    .production_queue
                    .iter()
                    .copied()
                    .any(data::is_great_work_item)
            {
                other_city_building_great_work = true;
            }
            if other.producing.as_ref().is_some_and(is_yam)
                || other.production_queue.iter().any(is_yam)
            {
                other_city_building_yam_relay = true;
            }
            if other.producing.as_ref().is_some_and(is_diwan)
                || other.production_queue.iter().any(is_diwan)
            {
                other_city_building_diwan = true;
            }
            if !data::has_building(&other.buildings, BuildingKind::Market) {
                all_other_cities_have_market = false;
            }
            if data::has_building(&other.buildings, BuildingKind::Library) {
                other_cities_with_library += 1;
            }
            if data::has_building(&other.buildings, BuildingKind::Bank) {
                other_cities_with_bank += 1;
            }
            if data::has_building(&other.buildings, BuildingKind::Factory) {
                other_cities_with_factory += 1;
            }
        }
        Self {
            own_great_work_done,
            great_deed_allowed: missions.great_deed_allowed(),
            wonders_here,
            race: !view.rule_experiments.missions,
            other_city_building_great_work,
            other_city_building_yam_relay,
            other_city_building_diwan,
            all_other_cities_have_market,
            yam_relay_stands,
            diwan_stands,
            other_cities_with_library,
            other_cities_with_bank,
            other_cities_with_factory,
        }
    }

    fn other_cities_with(&self, building: BuildingKind) -> usize {
        match building {
            BuildingKind::Library => self.other_cities_with_library,
            BuildingKind::Bank => self.other_cities_with_bank,
            BuildingKind::Factory => self.other_cities_with_factory,
            _ => 0,
        }
    }
}

struct SimProductionEnv<'a> {
    view: &'a PlayerView,
    sim: &'a SimCity<'a>,
    detail: &'a CityDetail,
    buildings: &'a [BuildingKind],
    walls_upgrades: u8,
    walls_damage: i32,
    faction: Faction,
    era: u8,
    known_techs: &'a KindSet<TechId>,
    edits: &'a SimMapEdits,
    empire: SimEmpireContext,
    starting: bool,
}

impl economy::ProductionCheckEnv for SimProductionEnv<'_> {
    fn rules(&self) -> legatum_core::experiments::RuleExperiments {
        self.view.rule_experiments
    }
    fn faction(&self) -> Faction {
        self.faction
    }
    fn era(&self) -> u8 {
        self.era
    }
    fn city_name(&self) -> &str {
        &self.sim.view.name
    }
    fn disposition(&self) -> CityDisposition {
        self.sim.disposition
    }
    fn population(&self) -> i32 {
        self.sim.population
    }
    fn wall_tier(&self) -> u8 {
        self.sim
            .view
            .walls_level
            .max(data::legacy_wall_tier(self.buildings))
    }
    fn walls_upgrades(&self) -> u8 {
        self.walls_upgrades
    }
    fn walls_damage(&self) -> i32 {
        self.walls_damage
    }
    fn has_constantinople_walls(&self) -> bool {
        self.buildings
            .contains(&BuildingKind::WallsOfConstantinople)
    }
    fn is_own_original_capital(&self) -> bool {
        self.detail.original_capital && !self.detail.captured
    }
    fn knows_tech(&self, tech: TechId) -> bool {
        self.known_techs.contains(&tech)
    }
    fn has_building(&self, building: BuildingKind) -> bool {
        data::has_building(self.buildings, building)
    }
    fn has_exact_building(&self, building: BuildingKind) -> bool {
        self.buildings.contains(&building)
    }
    fn has_working_factory(&self) -> bool {
        self.detail.resistance == 0
            && !self.sim.is_unannexed_outpost(self.view)
            && data::has_building(self.buildings, BuildingKind::Factory)
            && !self.sim.is_idle_tier(
                self.view.rule_experiments,
                self.known_techs,
                BuildingKind::Factory,
            )
    }
    fn has_working_farm(&self) -> bool {
        self.view.tiles.is_empty() || sim_working_farms(self.view, self.sim, self.edits) > 0
    }
    fn great_work_blocker<R: economy::Reason>(&self, building: BuildingKind) -> Option<R> {
        if self.empire.own_great_work_done
            || !data::GREAT_WORKS
                .iter()
                .zip(self.empire.wonders_here)
                .any(|(b, here)| *b == building && here)
            || (self.empire.race
                && self
                    .view
                    .great_works
                    .iter()
                    .any(|gw| gw.completed == Some(building)))
            || self.empire.other_city_building_great_work
        {
            return Some(R::word(String::new));
        }
        if let Some((required, count)) = data::great_work_requirement(building) {
            if !data::has_building(self.buildings, required) {
                return Some(R::word(String::new));
            }
            let owned = self.empire.other_cities_with(required)
                + usize::from(data::has_building(self.buildings, required));
            if owned < count {
                return Some(R::word(String::new));
            }
        }
        None
    }
    fn great_deed_blocker<R: economy::Reason>(&self) -> Option<R> {
        (!self.empire.great_deed_allowed).then(|| R::word(String::new))
    }
    fn yam_relay_blocker<R: economy::Reason>(&self) -> Option<R> {
        (self.empire.yam_relay_stands || self.empire.other_city_building_yam_relay)
            .then(|| R::word(String::new))
    }
    fn imperial_diwan_blocker<R: economy::Reason>(&self) -> Option<R> {
        (self.empire.diwan_stands
            || self.empire.other_city_building_diwan
            || !(self.empire.all_other_cities_have_market
                && data::has_building(self.buildings, BuildingKind::Market)))
        .then(|| R::word(String::new))
    }
    fn landmark_tile_blocker<R: economy::Reason>(
        &self,
        building: BuildingKind,
        tile: Hex,
    ) -> Option<R> {
        if self.view.tiles.is_empty() {
            let owned = self.detail.territory.is_empty() || self.sim.territory.contains(&tile);
            return landmarks::tile_landmark_check(
                building,
                tile,
                self.sim.view.pos,
                &self.sim.view.name,
                true,
                true,
                owned,
                self.edits.new_landmarks.contains(&tile),
            );
        }
        let t = self.view.tile(tile);
        landmarks::tile_landmark_check(
            building,
            tile,
            self.sim.view.pos,
            &self.sim.view.name,
            t.is_some(),
            t.and_then(|t| t.terrain).is_some_and(|ter| ter.is_land()),
            self.sim.territory.contains(&tile),
            self.edits.new_landmarks.contains(&tile)
                || t.is_some_and(|t| t.landmark.is_some() || t.wonder.is_some()),
        )
    }
    fn improvement_tile_blocker<R: economy::Reason>(
        &self,
        improvement: ImprovementKind,
        tile: Hex,
    ) -> Option<R> {
        let item = ProductionItem::Improvement { improvement, tile };
        if self.view.tiles.is_empty() {
            let opt = self.detail.options.iter().find(|o| o.item == item);
            let tile_in_territory = if !self.detail.territory.is_empty() {
                self.sim.territory.contains(&tile)
            } else {
                opt.is_some() || (!self.starting && self.detail.producing == Some(item))
            };
            let invalid = !tile_in_territory
                || tile == self.sim.view.pos
                || tile.distance(self.sim.view.pos) > data::CITY_WORK_RADIUS
                || self.edits.new_landmarks.contains(&tile)
                || self
                    .edits
                    .improved_tiles
                    .get(&tile)
                    .is_some_and(|&(k, _)| k == improvement);
            return invalid.then(|| R::word(String::new));
        }
        if !self.detail.territory.is_empty() {
            if !self.sim.territory.contains(&tile) {
                return Some(R::word(String::new));
            }
        } else {
            let opt = self.detail.options.iter().find(|o| o.item == item);
            if opt.is_none() && (self.starting || self.detail.producing != Some(item)) {
                return Some(R::word(String::new));
            }
        }
        if tile == self.sim.view.pos || tile.distance(self.sim.view.pos) > data::CITY_WORK_RADIUS {
            return Some(R::word(String::new));
        }
        let Some(t) = self.view.tile(tile) else {
            return Some(R::word(String::new));
        };
        let Some(terrain) = t.terrain else {
            return Some(R::word(String::new));
        };
        let has_landmark = t.landmark.is_some() || self.edits.new_landmarks.contains(&tile);
        let known_resource = t
            .resource
            .filter(|r| resources::known_to(self.view.rule_experiments, *r, self.known_techs));
        let (improved, pillaged, terrain_improvement) =
            if let Some(&(k, is_res)) = self.edits.improved_tiles.get(&tile) {
                (true, false, (!is_res).then_some(k))
            } else if self.edits.cleared_improvements.contains(&tile) {
                (false, false, None)
            } else if let Some(imp) = t.improvement {
                (true, imp.pillaged, Some(imp.kind))
            } else {
                (false, false, None)
            };
        improvements::tile_improvement_check(
            terrain,
            known_resource,
            has_landmark,
            improved,
            pillaged,
            terrain_improvement,
            improvement,
            |tech| self.known_techs.contains(&tech),
        )
    }
}

/// Whether an at-war military unit (or barbarian, except against the Celts) stands within
/// `economy::THREAT_BUY_RADIUS` tiles of `city_pos` (mirrors `economy::enemy_near_city`).
fn enemy_near_city_view(view: &PlayerView, city_pos: Hex, faction: Faction) -> bool {
    let celts_spared = faction == Faction::Celts
        && !view
            .rule_experiments
            .rule_off(FactionRule::CeltsBarbarianPeace);
    view.units.iter().any(|u| {
        u.pos.distance(city_pos) <= economy::THREAT_BUY_RADIUS
            && u.military
            && ((u.owner.is_barbarian() && !celts_spared)
                || (!u.owner.is_barbarian() && crate::rel::at_war(view, u.owner)))
    })
}

/// Whether `cid` satisfies core `missions::city_blocker`'s per-city checks (owned, no resistance,
/// and all `mission.site` rules) from `PlayerView` + projected `sim_cities`.
fn sim_mission_city_eligible(
    view: &PlayerView,
    sim_cities: &BTreeMap<CityId, SimCity<'_>>,
    me_team: Option<legatum_core::TeamId>,
    faction: Faction,
    slot: legatum_core::missions::Slot,
    cid: CityId,
) -> bool {
    let Some(sim) = sim_cities.get(&cid) else {
        return false;
    };
    if sim.view.detail.as_ref().is_some_and(|d| d.resistance > 0) {
        return false;
    }
    let mission = slot.mission(faction);
    // Core `holds_its_work`: the city with the mission's wonder or great deed always fits.
    let listed = view
        .missions
        .iter()
        .find(|m| m.player == view.me && m.chapter == slot.chapter && m.route == slot.route)
        .and_then(|m| m.cities.iter().find(|mc| mc.city == cid));
    if listed.is_some_and(|mc| {
        mission.deeds.iter().zip(&mc.deeds).any(|(d, now)| {
            use legatum_core::missions::Deed;
            now.done && matches!(d, Deed::Wonder(_) | Deed::GreatDeed)
        })
    }) {
        return true;
    }
    let home = legatum_core::missions::home_among(
        sim_cities
            .iter()
            .filter(|(_, c)| c.view.owner == view.me)
            .map(|(id, c)| legatum_core::missions::HomeCandidate {
                city: *id,
                is_capital: c.view.is_capital,
                first_capital: c.view.original_capital_of == Some(view.me),
                population: c.population,
            }),
    );
    let home_pos = home.map(|id| sim_cities[&id].view.pos);
    let player_team = |p: PlayerId| view.players.iter().find(|q| q.id == p).map(|q| q.team);
    mission.site.iter().all(|&site| {
        if view.tiles.is_empty()
            && matches!(
                site,
                legatum_core::missions::Site::Frontier(_)
                    | legatum_core::missions::Site::Coastal
                    | legatum_core::missions::Site::River
                    | legatum_core::missions::Site::Highland
            )
        {
            return view
                .missions
                .iter()
                .find(|m| m.player == view.me && m.chapter == slot.chapter && m.route == slot.route)
                .and_then(|m| m.cities.iter().find(|mc| mc.city == cid))
                .is_none_or(|mc| mc.blocker.is_none());
        }
        legatum_core::missions::site_fits(
            site,
            home == Some(cid),
            sim.population,
            || home_pos.map_or(0, |pos| pos.distance(sim.view.pos)),
            |reach| {
                sim.view.pos.within_iter(reach).any(|h| {
                    view.tile(h).is_some_and(|t| {
                        t.owner.is_some_and(|o| {
                            !o.is_barbarian() && me_team.is_none_or(|mt| player_team(o) != Some(mt))
                        })
                    })
                })
            },
            |test| {
                sim.view
                    .pos
                    .within_iter(1)
                    .any(|h| view.tile(h).and_then(|t| t.terrain).is_some_and(test))
            },
            || view.tile(sim.view.pos).is_some_and(|t| t.has_river()),
            || {
                sim.view.founder.map_or_else(
                    || sim.view.detail.as_ref().is_some_and(|d| d.captured),
                    |founder| me_team.is_none_or(|mt| player_team(founder) != Some(mt)),
                )
            },
        )
    })
}

/// Whether `item` is permanently invalid for `sim` (delegates directly to core's shared
/// `economy::production_item_check` across all `ProductionItem` variants on projected city state).
#[allow(clippy::too_many_arguments)]
fn sim_item_invalid(
    view: &PlayerView,
    sim: &SimCity<'_>,
    buildings: &[BuildingKind],
    walls_upgrades: u8,
    walls_damage: i32,
    item: ProductionItem,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    edits: &SimMapEdits,
    empire: SimEmpireContext,
    starting: bool,
) -> bool {
    let Some(detail) = sim.view.detail.as_ref() else {
        return true;
    };
    let env = SimProductionEnv {
        view,
        sim,
        detail,
        buildings,
        walls_upgrades,
        walls_damage,
        faction,
        era: legatum_core::eras::current_era(known_techs),
        known_techs,
        edits,
        empire,
        starting,
    };
    economy::production_item_check::<economy::Blocked>(&env, item, starting).is_some()
}

/// Whether `item` is temporarily placement-blocked for `sim` (mirrors `economy::placement_blocker`).
fn sim_placement_blocked(
    view: &PlayerView,
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    aircraft_counts: &BTreeMap<CityId, usize>,
    air_cap: usize,
    sim: &SimCity<'_>,
    edits: &SimMapEdits,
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
    spawn_tile_view(view, units, edits, sim.view.pos, unit).is_none()
}

/// Whether starting `item` in `sim` is blocked by strategic supply, Industry `Machines` supply,
/// Haber–Bosch Steel diversion, or an idle lower building tier (mirrors
/// `legatum_core::resources::start_check_with_supply`).
fn sim_start_supply_blocked(
    view: &PlayerView,
    rules: legatum_core::experiments::RuleExperiments,
    known_techs: &KindSet<TechId>,
    sim: &SimCity<'_>,
    item: ProductionItem,
    supply: &SimSupply,
) -> bool {
    if supply.has_industry && item == industry::PLANT {
        if !sim.has_working_factory(view, known_techs) {
            return true;
        }
        if !supply.has_supply {
            return false;
        }
        return industry::plant_steel_blocked(
            supply.steel_supply,
            supply.steel_committed(),
            sim.steel_diverted(),
            sim.producing
                .is_some_and(|p| industry::item_steel_need(p) || industry::item_machines_need(p)),
        );
    }
    if supply.has_industry && industry::item_steel_need(item) {
        if !supply.has_supply {
            return false;
        }
        let returned_steel =
            i32::from(
                sim.producing == Some(industry::PLANT)
                    && sim.can_divert_factory_steel(view, known_techs),
            ) * industry::STEEL_PER_FORGE
                + i32::from(sim.producing.is_some_and(|p| {
                    industry::item_steel_need(p) || industry::item_machines_need(p)
                }));
        return !supply.revealed[Resource::Iron as usize]
            || supply.steel_supply + returned_steel - supply.steel_committed() < 1;
    }
    if supply.has_industry && industry::item_munitions_need(item) {
        if !supply.has_supply {
            return false;
        }
        let returned_mun = i32::from(sim.producing.is_some_and(industry::item_munitions_need));
        let returned_niter = i32::from(sim.producing.is_some_and(|p| {
            resources::item_uses_resource_with(rules, known_techs, p, Resource::Niter)
        }));
        let returned_coal = i32::from(sim.producing.is_some_and(|p| {
            resources::item_uses_resource_with(rules, known_techs, p, Resource::Coal)
        }));
        let ok = supply.revealed[Resource::Niter as usize]
            && supply.revealed[Resource::Coal as usize]
            && (supply.munitions_works_count - supply.munitions_used - supply.munitions_reserved
                + returned_mun)
                >= 1
            && (supply.spare[Resource::Niter as usize] + returned_niter) >= 1
            && (supply.spare[Resource::Coal as usize] + returned_coal) >= 1;
        return !ok;
    }
    if supply.has_industry && industry::item_machines_need(item) {
        if !supply.has_supply {
            return false;
        }
        let returned_steel = i32::from(
            sim.producing == Some(industry::PLANT)
                && sim.can_divert_factory_steel(view, known_techs),
        ) * industry::STEEL_PER_FORGE
            + i32::from(sim.producing.is_some_and(industry::item_steel_need));
        let returned_machine = i32::from(sim.producing.is_some_and(industry::item_machines_need));
        let eff_machines_supply = supply
            .factory_count
            .min(supply.steel_for_machines() + returned_steel)
            .min(supply.supplied_total[Resource::Oil as usize]);
        let eff_machines_spare =
            eff_machines_supply - supply.machines_used - supply.machines_reserved
                + returned_machine;
        let oil_ok = supply.revealed[Resource::Oil as usize] && eff_machines_spare >= 1;
        if supply.revealed[Resource::Oil as usize] {
            supply.record_check(Resource::Oil, oil_ok);
        }
        if !oil_ok {
            return true;
        }
        // Future Armour/Stealth aircraft also need Silicon on top of Machines.
        if let Some(need) = resources::item_need_with(rules, known_techs, item)
            && need != Resource::Oil
        {
            let returned = i32::from(sim.producing.is_some_and(|prev| {
                resources::item_uses_resource_with(rules, known_techs, prev, need)
            }));
            let ok = supply.revealed[need as usize] && supply.spare[need as usize] + returned >= 1;
            if supply.revealed[need as usize] {
                supply.record_check(need, ok);
            }
            return !ok;
        }
        return false;
    }
    let Some(new_need) = resources::item_need_with(rules, known_techs, item) else {
        return false;
    };
    if let ProductionItem::Building { building } = item
        && let Some(below) = data::building_predecessor(building)
        && sim.is_idle_tier(rules, known_techs, below)
    {
        return true;
    }
    if !supply.has_supply {
        return false;
    }
    let returned = i32::from(sim.producing.is_some_and(|prev| {
        resources::item_uses_resource_with(rules, known_techs, prev, new_need)
    }));
    let ok = supply.revealed[new_need as usize] && supply.spare[new_need as usize] + returned >= 1;
    if supply.revealed[new_need as usize] {
        supply.record_check(new_need, ok);
    }
    !ok
}

/// Mirrors `legatum_core::rules::cities::advance_queue`.
#[allow(clippy::too_many_arguments)]
fn advance_sim_queue(
    view: &PlayerView,
    sim: &mut SimCity<'_>,
    faction: Faction,
    known_techs: &KindSet<TechId>,
    units: &[(Option<UnitId>, PlayerId, Hex, bool)],
    aircraft_counts: &BTreeMap<CityId, usize>,
    air_cap: usize,
    supply: &mut SimSupply,
    edits: &SimMapEdits,
    empire: SimEmpireContext,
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
            sim.walls_upgrades,
            sim.walls_damage,
            item,
            faction,
            known_techs,
            edits,
            empire,
            true,
        ) {
            continue;
        }
        if sim_placement_blocked(view, units, aircraft_counts, air_cap, sim, edits, item)
            || sim_start_supply_blocked(view, view.rule_experiments, known_techs, sim, item, supply)
        {
            skipped.push(item);
            continue;
        }
        let diverts_steel = sim.can_divert_factory_steel(view, known_techs);
        supply.reserve_item(view.rule_experiments, known_techs, item, diverts_steel);
        let egypt = matches!(item, ProductionItem::Building { .. })
            && faction == Faction::Egypt
            && view.rule_experiments.egypt_construction();
        sim.switch_production_for(Some(item), egypt);
    }
    skipped.append(&mut sim.production_queue);
    sim.production_queue = skipped;
}

/// Why a raze forecast cannot be settled without exposing fog-masked map state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RazeUncertainty {
    /// A queued `ChooseFreeTechs` could reveal hidden strategic deposits.
    FreeTechReveal,
    /// Reconnecting a suspended strategic-resource lease has unknown supplier capacity.
    ResumedImport,
    /// Both a free-technology reveal and a reconnected resource lease can affect the outcome.
    Both,
}

/// Fog-safe outcome of a city's end-of-turn raze tick projected from `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RazeForecast {
    /// City is guaranteed to survive this turn's raze tick under all fog-consistent states.
    Survives,
    /// City is guaranteed to be destroyed by this turn's raze tick.
    Razed,
    /// Survival (or lost aircraft list) cannot be settled without breaking fog.
    Uncertain(RazeUncertainty),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LostAircraftSig {
    existing: Vec<UnitId>,
    new_alloc_seqs: Vec<u32>,
}

struct RazePassOutcome {
    forecast: RazeForecast,
    lost_sig: Option<LostAircraftSig>,
    reconnected_uncertain: BTreeMap<(PlayerId, Resource), i32>,
    failed_checks: u16,
    passed_checks: u16,
}

/// TS `projectedPopulationForRaze` (`app/src/razeLosses.ts`) with fog-safe hidden-resource
/// uncertainty detection: projects whether `city` survives this turn's raze tick, accounting for
/// pre-city disbands/upgrades (freed spawn tiles, strategic supply with upgrade-target fallback,
/// treasury, and lower live Settler count), queued city orders (`SetProduction`,
/// `SetProductionQueue`, `BuyItem`, `BuyTile`, `SetScienceConversion`), Phase 1 validated actions
/// (`PayAgeCard` Food Tribute / Emigration / Levy / Triumph / Gold / Treatise, `Tomb`, `Swarm`,
/// `ScorchedEarth`, `RetireVeteran`, `ChooseFreeTechs` including `CodeOfLaws` claims and
/// `FusionPower` waivers, `CallTheWild`), Phase 2 air rebases and aircraft upgrades (plus an
/// optional candidate rebase `(from, to)` for `rebase_options`, kept separate from ordinary
/// idle-city forecasts), and Phase 6 pre-growth yield snapshotting plus ordered city completions
/// and queue advancement in city-id order (matching
/// `legatum_core::rules::cities::projected_raze_lost_aircraft`).
pub(crate) fn raze_forecast_with_rebase(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
    candidate_rebase: Option<(CityId, CityId)>,
) -> RazeForecast {
    raze_forecast_internal(view, city, orders, candidate_rebase, false)
}

/// Bitmask (indexed by `Resource as u8`) of strategic resources that could possibly affect any
/// city's production, queue, orders, purchases, upgrades, idle buildings, or provincial
/// scheduling in `raze_forecast_single_pass`. Excludes completely irrelevant suspended-import
/// dimensions from the bounded intermediate-delivery enumeration.
fn relevant_forecast_resources(view: &PlayerView, orders: &[Order]) -> u16 {
    let rules = view.rule_experiments;
    let techs_before: KindSet<TechId> = view.research.known.iter().copied().collect();
    let mut techs_after = techs_before.clone();
    for order in orders {
        if let Order::Action {
            action: Action::ChooseFreeTechs { techs },
        } = order
        {
            for &t in techs {
                techs_after.insert(t);
            }
        }
    }
    let mut mask = 0u16;
    let res_bit = |r: Resource| 1u16 << (r as u8);
    let item_mask = |item: ProductionItem| {
        let mut bits = 0u16;
        for techs in [&techs_before, &techs_after] {
            for r in resources::item_supply_resources_with(rules, techs, item)
                .into_iter()
                .flatten()
            {
                bits |= res_bit(r);
            }
        }
        if rules.industry && industry::item_machines_need(item) {
            bits |= res_bit(Resource::Oil);
        }
        if rules.industry && item == industry::PLANT {
            bits |= res_bit(Resource::Coal) | res_bit(Resource::Oil);
        }
        bits
    };
    let unit_mask = |unit: UnitKind| {
        let mut bits = 0u16;
        for r in resources::unit_supply_resources_in(rules, unit)
            .into_iter()
            .flatten()
        {
            bits |= res_bit(r);
        }
        if rules.industry && industry::unit_machines_need(unit) {
            bits |= res_bit(Resource::Oil);
        }
        bits
    };

    for order in orders {
        match order {
            Order::SetProduction { item, .. } | Order::BuyItem { item, .. } => {
                mask |= item_mask(*item);
            }
            Order::SetProductionQueue { queue, .. } => {
                for &item in queue {
                    mask |= item_mask(item);
                }
            }
            Order::UpgradeAircraft { plane, to } => {
                if let Some(target) = *to {
                    mask |= unit_mask(target);
                } else if let Some(a) = view.aircraft.iter().find(|a| a.id == *plane) {
                    for target in data::upgrade_choices(a.kind) {
                        mask |= unit_mask(target);
                    }
                }
            }
            Order::UpgradeUnit { unit } => {
                if let Some(u) = view.units.iter().find(|u| u.id == *unit) {
                    for target in data::upgrade_choices(u.kind) {
                        mask |= unit_mask(target);
                    }
                }
            }
            Order::SetCityAutomation {
                picked: Some(item), ..
            } => mask |= item_mask(*item),
            _ => {}
        }
    }
    for c in view.cities.iter().filter(|c| c.owner == view.me) {
        let Some(d) = c.detail.as_ref() else {
            continue;
        };
        if let Some(item) = d.producing {
            mask |= item_mask(item);
        }
        for &item in &d.production_queue {
            mask |= item_mask(item);
        }
        for ib in &d.idle_buildings {
            mask |= res_bit(ib.resource);
        }
    }
    if rules.provinces {
        let building_chain_mask = |target: BuildingKind| {
            provinces::building_chain(target)
                .into_iter()
                .fold(0u16, |acc, step| {
                    acc | item_mask(ProductionItem::Building { building: step })
                })
        };
        let mut seat_programmes: BTreeMap<CityId, ProvinceProgramme> = BTreeMap::new();
        for p in &view.provinces {
            seat_programmes.insert(p.seat, p.programme);
            for &b in &p.pattern {
                mask |= building_chain_mask(b);
            }
        }
        if !techs_before.contains(&TechId::Feudalism) && techs_after.contains(&TechId::Feudalism) {
            for c in view.cities.iter().filter(|c| c.owner == view.me) {
                if c.detail
                    .as_ref()
                    .is_some_and(|d| data::has_building(&d.buildings, BuildingKind::Roadworks))
                {
                    seat_programmes
                        .entry(c.id)
                        .or_insert(ProvinceProgramme::Develop);
                }
            }
        }
        for order in orders {
            match *order {
                Order::SetProvinceSeat { city, active: true } => {
                    seat_programmes
                        .entry(city)
                        .or_insert(ProvinceProgramme::Develop);
                }
                Order::BuyItem {
                    city,
                    item:
                        ProductionItem::Building {
                            building: BuildingKind::Roadworks,
                        },
                } => {
                    seat_programmes
                        .entry(city)
                        .or_insert(ProvinceProgramme::Develop);
                }
                Order::BuyItem {
                    city,
                    item: ProductionItem::Building { building },
                } if seat_programmes.contains_key(&city)
                    && provinces::is_pattern_building(building) =>
                {
                    mask |= building_chain_mask(building);
                }
                Order::SetProvinceProgramme { seat, programme } => {
                    seat_programmes.insert(seat, programme);
                }
                _ => {}
            }
        }
        if !seat_programmes.is_empty() {
            for (&seat_id, &programme) in &seat_programmes {
                if let Some(c) = view.cities.iter().find(|c| c.id == seat_id)
                    && let Some(d) = c.detail.as_ref()
                {
                    for b in provinces::seed_pattern_from(d.buildings.iter().copied()) {
                        mask |= building_chain_mask(b);
                    }
                }
                match programme {
                    ProvinceProgramme::Develop => {}
                    ProvinceProgramme::Industrialize => {
                        mask |= building_chain_mask(BuildingKind::Factory);
                    }
                    ProvinceProgramme::Fortify => {
                        mask |= item_mask(ProductionItem::Building {
                            building: BuildingKind::AirDefence,
                        });
                    }
                }
            }
        }
    }
    mask
}

fn raze_forecast_internal(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
    candidate_rebase: Option<(CityId, CityId)>,
    check_aircraft_list: bool,
) -> RazeForecast {
    if city.owner != view.me || !effective_razing(view, city, orders) {
        return RazeForecast::Survives;
    }

    let low = raze_forecast_single_pass(
        view,
        city,
        orders,
        candidate_rebase,
        check_aircraft_list,
        &ResumedImportPolicy::Zero,
    );
    if low.reconnected_uncertain.is_empty() {
        return low.forecast;
    }
    let uncertain_mask: u16 = low
        .reconnected_uncertain
        .keys()
        .fold(0u16, |acc, &(_, r)| acc | (1u16 << (r as u8)));
    // Every strategic supply check in the simulation is monotonically non-decreasing in supply:
    // if no check on any reconnected uncertain resource failed at delivery = 0, every higher
    // delivery executes the exact same branches as `low`.
    if low.failed_checks & uncertain_mask == 0 {
        return low.forecast;
    }

    let high = raze_forecast_single_pass(
        view,
        city,
        orders,
        candidate_rebase,
        check_aircraft_list,
        &ResumedImportPolicy::Full,
    );
    let same_outcome = |a: &RazePassOutcome, b: &RazePassOutcome| {
        a.forecast == b.forecast && (!check_aircraft_list || a.lost_sig == b.lost_sig)
    };
    let combine_uncertain = |a: RazeForecast, b: RazeForecast| {
        let has_free_tech = matches!(
            a,
            RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal | RazeUncertainty::Both)
        ) || matches!(
            b,
            RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal | RazeUncertainty::Both)
        );
        if has_free_tech {
            RazeForecast::Uncertain(RazeUncertainty::Both)
        } else {
            RazeForecast::Uncertain(RazeUncertainty::ResumedImport)
        }
    };
    if !same_outcome(&low, &high) {
        return combine_uncertain(low.forecast, high.forecast);
    }
    if matches!(low.forecast, RazeForecast::Uncertain(_)) {
        return low.forecast;
    }
    // Symmetrically, if no check on any reconnected uncertain resource passed even at full
    // contracted delivery, every lower delivery executes the exact same branches as `high`.
    let all_uncertain_mask: u16 = low
        .reconnected_uncertain
        .keys()
        .chain(high.reconnected_uncertain.keys())
        .fold(0u16, |acc, &(_, r)| acc | (1u16 << (r as u8)));
    if high.passed_checks & all_uncertain_mask == 0 {
        return low.forecast;
    }

    // Both endpoints agreed while at least one supply check flipped between 0 and full delivery
    // (e.g. a non-monotonic earlier-city vs destination interaction). Exhaustively verify all
    // intermediate integer deliveries for relevant resources up to a bounded budget; conservatively
    // mark uncertain if the Cartesian product exceeds it.
    let relevant_mask = relevant_forecast_resources(view, orders)
        | low.failed_checks
        | low.passed_checks
        | high.failed_checks
        | high.passed_checks;
    let mut domain_map = low.reconnected_uncertain.clone();
    for (&k, &cap) in &high.reconnected_uncertain {
        domain_map
            .entry(k)
            .and_modify(|v| *v = (*v).max(cap))
            .or_insert(cap);
    }
    domain_map.retain(|&(_, r), _| relevant_mask & (1u16 << (r as u8)) != 0);
    let entries: Vec<((PlayerId, Resource), i32)> = domain_map.into_iter().collect();
    const MAX_INTERMEDIATE_STATES: usize = 64;
    let mut total_states: usize = 1;
    for &(_, cap) in &entries {
        total_states = total_states.saturating_mul((cap + 1) as usize);
        if total_states > MAX_INTERMEDIATE_STATES {
            return combine_uncertain(low.forecast, high.forecast);
        }
    }
    let mut overrides: BTreeMap<(PlayerId, Resource), i32> = BTreeMap::new();
    for state_idx in 1..total_states.saturating_sub(1) {
        let mut rem = state_idx;
        overrides.clear();
        for &(key, cap) in &entries {
            let base = (cap + 1) as usize;
            let val = (rem % base) as i32;
            rem /= base;
            overrides.insert(key, val);
        }
        let mid = raze_forecast_single_pass(
            view,
            city,
            orders,
            candidate_rebase,
            check_aircraft_list,
            &ResumedImportPolicy::Exact(&overrides),
        );
        if !same_outcome(&low, &mid) {
            return combine_uncertain(low.forecast, mid.forecast);
        }
    }
    low.forecast
}

fn raze_forecast_single_pass(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
    candidate_rebase: Option<(CityId, CityId)>,
    check_aircraft_list: bool,
    resumed_policy: &ResumedImportPolicy<'_>,
) -> RazePassOutcome {
    let me_player = view.players.iter().find(|p| p.id == view.me);
    let faction = me_player.map_or(Faction::Switzerland, |p| p.faction);
    let initial_known_techs: KindSet<TechId> = view.research.known.iter().copied().collect();
    let mut known_techs = initial_known_techs.clone();
    let has_call_the_wild = orders.iter().any(|o| {
        matches!(
            o,
            Order::Action {
                action: Action::CallTheWild
            }
        )
    });
    let mut supply = SimSupply::from_view(view, me_player, has_call_the_wild);
    let food_hidden = supply.hidden.clone();
    let food_start_endpoints = supply.start_endpoints.clone();
    let mut alloc_seq: u32 = 0;
    let mut new_aircraft_at_dest: Vec<u32> = Vec::new();
    let mut outpost_suppressed: BTreeSet<CityId> = BTreeSet::new();
    if view.rule_experiments.provinces {
        for c in view.cities.iter().filter(|c| c.owner == view.me) {
            let disp = c
                .detail
                .as_ref()
                .map_or(CityDisposition::Annexed, |d| d.disposition);
            let garrisoned = view
                .units
                .iter()
                .any(|u| u.owner == view.me && u.military && u.pos == c.pos);
            if provinces::outpost_deposits_suppressed(true, disp, garrisoned) {
                outpost_suppressed.insert(c.id);
            }
        }
    }

    let pre_city = project_pre_city_unit_orders(
        view,
        orders,
        faction,
        &known_techs,
        &mut outpost_suppressed,
        &mut supply,
    );
    let disbanded_units = pre_city.disbanded_units;
    let disbanded_aircraft = pre_city.disbanded_aircraft;
    let upgraded_units = pre_city.upgraded_units;
    let mut gold = pre_city.gold;

    let mut air_cap = data::air_base_cap(&known_techs);
    let initial_has_military_science = known_techs.contains(&TechId::MilitaryScience);
    let mut has_military_science = initial_has_military_science;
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

    let mut units: Vec<(Option<UnitId>, PlayerId, Hex, bool)> = view
        .units
        .iter()
        .filter(|u| !disbanded_units.contains(&u.id))
        .map(|u| (Some(u.id), u.owner, u.pos, u.military))
        .collect();
    let mut own_units: BTreeMap<UnitId, (Hex, UnitKind, bool)> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && !disbanded_units.contains(&u.id))
        .map(|u| {
            let (kind, siege) = upgraded_units
                .get(&u.id)
                .copied()
                .unwrap_or((u.kind, u.siege));
            (u.id, (u.pos, kind, siege))
        })
        .collect();
    let mut bought_unit_kinds: Vec<UnitKind> = Vec::new();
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
    let settler_cost = |settlers: i32, mil_sci: bool| {
        let scale = (own_city_count + settlers - 1).max(0);
        economy::settler_production_cost_for(&view.rule_experiments, faction, mil_sci, scale)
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
            let prov_view = view.provinces.iter().find(|p| p.seat == c.id);
            (
                c.id,
                SimCity {
                    view: c,
                    population: c.population,
                    food_stored: c.detail.as_ref().map_or(0, |d| d.food_stored),
                    disposition: if view.rule_experiments.provinces {
                        c.detail
                            .as_ref()
                            .map_or(CityDisposition::Annexed, |d| d.disposition)
                    } else {
                        CityDisposition::Annexed
                    },
                    razing: c.razing,
                    province_seat: view.rule_experiments.provinces
                        && c.detail.as_ref().is_some_and(|d| d.province_seat),
                    province_programme: if view.rule_experiments.provinces {
                        prov_view.map(|p| p.programme)
                    } else {
                        None
                    },
                    province_pattern: if view.rule_experiments.provinces {
                        prov_view.map_or_else(Vec::new, |p| p.pattern.clone())
                    } else {
                        Vec::new()
                    },
                    province_manual_override: view.rule_experiments.provinces
                        && c.detail
                            .as_ref()
                            .is_some_and(|d| d.province_manual_override),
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
                    walls_upgrades: c.walls_upgrades,
                    walls_damage: (c.walls_max_hp - c.walls_hp).max(0),
                    territory: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.territory.clone()),
                    grown_tiles: c
                        .detail
                        .as_ref()
                        .map_or_else(Vec::new, |d| d.grown_tiles.clone()),
                },
            )
        })
        .collect();

    // Phase 1 city orders in list order (mirrors `validate_city_orders_with_manual`).
    let mut bought: BTreeSet<CityId> = BTreeSet::new();
    let mut manual_production: BTreeSet<CityId> = BTreeSet::new();
    let mut claimed_tiles: BTreeSet<Hex> = BTreeSet::new();
    let mut edits = SimMapEdits::default();
    let mut completed_great_works: KindSet<BuildingKind> = KindSet::new();
    let mut completed_yam_relay = false;
    let mut completed_diwan = false;
    let me_team = me_player.map(|p| p.team);
    let mut projected_missions =
        legatum_core::missions::ProjectedMissions::from_view(view, faction);
    let initial_tomb_working = projected_missions.work.tomb_work;
    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);
    let original_conversion = view.research.science_conversion;
    let mut effective_conversion = original_conversion;

    let activate_annexed_outpost_supply =
        |sim: &SimCity<'_>,
         known_techs: &KindSet<TechId>,
         edits: &SimMapEdits,
         outpost_suppressed: &mut BTreeSet<CityId>,
         supply: &mut SimSupply| {
            if !supply.has_supply {
                return;
            }
            for tier in resources::SUPPLY_TIERS {
                if data::has_building(&sim.buildings, tier)
                    && let Some(r) =
                        resources::building_need_with(view.rule_experiments, known_techs, tier)
                {
                    supply.spare[r as usize] -= 1;
                }
            }
            if supply.has_industry
                && data::has_building(&sim.buildings, BuildingKind::Forge)
                && !sim.is_idle_tier(view.rule_experiments, known_techs, BuildingKind::Forge)
                && !sim.steel_diverted()
            {
                supply.steel_supply += industry::STEEL_PER_FORGE;
            }
            if supply.has_industry
                && data::has_building(&sim.buildings, BuildingKind::MunitionsWorks)
            {
                supply.munitions_works_count += industry::MUNITIONS_PER_WORKS;
            }
            if supply.has_industry && sim.has_working_factory(view, known_techs) {
                supply.factory_count += industry::MACHINES_PER_FACTORY;
            }
            if supply.has_industry
                && data::has_building(&sim.buildings, BuildingKind::HaberBoschPlant)
                && sim.factory_online(view)
            {
                supply.add_synthetic_niter(industry::NITER_PER_PLANT);
            }
            sync_outpost_deposit_suppression(
                view,
                sim.view.id,
                sim.disposition,
                false,
                faction,
                edits,
                outpost_suppressed,
                supply,
            );
        };

    let sync_lease_roads = |sim_cities: &BTreeMap<CityId, SimCity<'_>>,
                            units: &[(Option<UnitId>, PlayerId, Hex, bool)],
                            claimed_tiles: &BTreeSet<Hex>,
                            edits: &SimMapEdits,
                            supply: &mut SimSupply| {
        if supply.lease_partners.is_empty() || view.tiles.is_empty() {
            return;
        }
        let own_endpoints: Vec<usize> = sim_cities
            .values()
            .filter(|sim| {
                !sim.razing
                    && sim.view.detail.as_ref().is_some_and(|d| d.resistance == 0)
                    && !sim.is_unannexed_outpost(view)
            })
            .filter_map(|sim| {
                view.index(sim.view.pos)
                    .filter(|&i| view.tiles[i].road != 0)
            })
            .collect();
        let mil: Vec<(PlayerId, Hex)> = units
            .iter()
            .filter(|&&(_, _, _, m)| m)
            .map(|&(_, o, p, _)| (o, p))
            .collect();
        let mut next_connected = commercial_connected_partners_from_endpoints(
            view,
            &own_endpoints,
            &supply.lease_partners,
            &mil,
            claimed_tiles,
            &edits.released_tiles,
        );
        next_connected.extend(
            still_open(view, &supply.hidden.open, &own_endpoints)
                .into_iter()
                .filter(|p| supply.lease_partners.contains(p)),
        );
        supply.sync_commercial_partners(next_connected, &own_endpoints, resumed_policy);
    };

    for order in orders {
        match order {
            Order::Raze { city: cid, razing } => {
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                let was_outpost = sim.is_unannexed_outpost(view);
                sim.razing = *razing;
                if *razing {
                    sim.disposition = CityDisposition::Annexed;
                    sim.province_seat = false;
                    sim.province_programme = None;
                    sim.province_pattern.clear();
                    if was_outpost {
                        activate_annexed_outpost_supply(
                            sim,
                            &known_techs,
                            &edits,
                            &mut outpost_suppressed,
                            &mut supply,
                        );
                    }
                }
                sync_lease_roads(&sim_cities, &units, &claimed_tiles, &edits, &mut supply);
            }
            Order::SetProvinceSeat { city: cid, active } if view.rule_experiments.provinces => {
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                if *active {
                    let resistance = sim.view.detail.as_ref().map_or(0, |d| d.resistance);
                    if !known_techs.contains(&TechId::Feudalism)
                        || !data::has_building(&sim.buildings, BuildingKind::Roadworks)
                        || sim.disposition != CityDisposition::Annexed
                        || resistance > 0
                        || sim.razing
                    {
                        continue;
                    }
                    if !sim.province_seat {
                        sim.province_seat = true;
                        if sim.province_programme.is_none() {
                            sim.province_programme = Some(ProvinceProgramme::Develop);
                        }
                        for b in provinces::seed_pattern_from(sim.buildings.iter().copied()) {
                            provinces::insert_pattern_building(&mut sim.province_pattern, b);
                        }
                    }
                } else {
                    sim.province_seat = false;
                    sim.province_programme = None;
                    sim.province_pattern.clear();
                }
            }
            Order::SetProvinceProgramme { seat, programme } if view.rule_experiments.provinces => {
                let Some(sim) = sim_cities.get_mut(seat) else {
                    continue;
                };
                if sim.province_seat {
                    sim.province_programme = Some(*programme);
                }
            }
            Order::SetCityProvinceOverride { city: cid, manual }
                if view.rule_experiments.provinces =>
            {
                if let Some(sim) = sim_cities.get_mut(cid) {
                    sim.province_manual_override = *manual;
                }
            }
            Order::SetCityDisposition {
                city: cid,
                disposition,
            } if view.rule_experiments.provinces => {
                let Some(sim) = sim_cities.get_mut(cid) else {
                    continue;
                };
                let was_outpost = sim.is_unannexed_outpost(view);
                match *disposition {
                    CityDispositionChoice::Annex => {
                        if sim.disposition != CityDisposition::Annexed {
                            sim.disposition = CityDisposition::Annexed;
                            sim.razing = false;
                            if was_outpost {
                                activate_annexed_outpost_supply(
                                    sim,
                                    &known_techs,
                                    &edits,
                                    &mut outpost_suppressed,
                                    &mut supply,
                                );
                            }
                        }
                    }
                    CityDispositionChoice::Occupy => {
                        if sim.disposition == CityDisposition::Pending
                            && !sim.view.is_capital
                            && sim.view.detail.as_ref().is_none_or(|d| d.captured)
                        {
                            sim.disposition = CityDisposition::Occupied;
                            sim.razing = false;
                            sim.province_seat = false;
                            sim.province_programme = None;
                            sim.province_pattern.clear();
                            if let Some(prev) = sim.producing {
                                supply.release_item(
                                    view.rule_experiments,
                                    &known_techs,
                                    prev,
                                    false,
                                );
                            }
                            sim.switch_production_for(None, false);
                            sim.production_queue.clear();
                        }
                    }
                    CityDispositionChoice::Raze => {
                        if !sim.razing {
                            sim.disposition = CityDisposition::Annexed;
                            sim.razing = true;
                            sim.province_seat = false;
                            sim.province_programme = None;
                            sim.province_pattern.clear();
                            if was_outpost {
                                activate_annexed_outpost_supply(
                                    sim,
                                    &known_techs,
                                    &edits,
                                    &mut outpost_suppressed,
                                    &mut supply,
                                );
                            }
                        }
                    }
                }
                sync_lease_roads(&sim_cities, &units, &claimed_tiles, &edits, &mut supply);
            }
            Order::SetScienceConversion { to } => {
                if legatum_core::eras::all_researched(&known_techs)
                    && !(*to == ScienceConversion::Gold && no_gold)
                {
                    effective_conversion = *to;
                }
            }
            Order::PursueMission {
                chapter,
                route,
                city,
            } if view.rule_experiments.missions => {
                projected_missions.apply_order(*chapter, *route, *city, |slot, cid| {
                    sim_mission_city_eligible(view, &sim_cities, me_team, faction, slot, cid)
                });
            }
            Order::SetProduction { city: cid, item } => {
                if !sim_cities.contains_key(cid) {
                    continue;
                }
                let empire = SimEmpireContext::for_city(
                    view,
                    &sim_cities,
                    *cid,
                    &completed_great_works,
                    completed_yam_relay,
                    completed_diwan,
                    &projected_missions,
                );
                let sim = sim_cities.get_mut(cid).expect("checked");
                if sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    sim.walls_upgrades,
                    sim.walls_damage,
                    *item,
                    faction,
                    &known_techs,
                    &edits,
                    empire,
                    true,
                ) {
                    continue;
                }
                if sim.producing != Some(*item) {
                    if sim_start_supply_blocked(
                        view,
                        view.rule_experiments,
                        &known_techs,
                        sim,
                        *item,
                        &supply,
                    ) {
                        continue;
                    }
                    let can_divert = sim.can_divert_factory_steel(view, &known_techs);
                    if let Some(prev) = sim.producing {
                        supply.release_item(view.rule_experiments, &known_techs, prev, can_divert);
                    }
                    supply.reserve_item(view.rule_experiments, &known_techs, *item, can_divert);
                    let egypt = matches!(item, ProductionItem::Building { .. })
                        && faction == Faction::Egypt
                        && view.rule_experiments.egypt_construction();
                    sim.switch_production_for(Some(*item), egypt);
                }
                sim.production_queue.clear();
                manual_production.insert(*cid);
            }
            Order::SetProductionQueue { city: cid, queue } => {
                let Some(sim) = sim_cities.get(cid) else {
                    continue;
                };
                // Core: a mission's work runs ahead of a full queue of the player's own.
                let host = view.rule_experiments.missions && projected_missions.hosts(*cid);
                let standing = sim.production_queue.len() + usize::from(sim.producing.is_some());
                if queue.len() > standing.max(50) + usize::from(host)
                    || (queue.len() > 50 && !view.rule_experiments.missions)
                {
                    continue;
                }
                let empire = SimEmpireContext::for_city(
                    view,
                    &sim_cities,
                    *cid,
                    &completed_great_works,
                    completed_yam_relay,
                    completed_diwan,
                    &projected_missions,
                );
                let sim = sim_cities.get_mut(cid).expect("checked");
                let mut projected_buildings = sim.buildings.clone();
                let mut projected_walls_upgrades = sim.walls_upgrades;
                let mut projected_walls_damage = sim.walls_damage;
                let mut work = false;
                let mut wonder_tiles = BTreeSet::new();
                let mut valid = true;
                for (index, &item) in queue.iter().enumerate() {
                    let continuing = index == 0 && sim.producing == Some(item);
                    if sim_item_invalid(
                        view,
                        sim,
                        &projected_buildings,
                        projected_walls_upgrades,
                        projected_walls_damage,
                        item,
                        faction,
                        &known_techs,
                        &edits,
                        empire,
                        !continuing,
                    ) {
                        valid = false;
                        break;
                    }
                    if index == 0
                        && !continuing
                        && sim_start_supply_blocked(
                            view,
                            view.rule_experiments,
                            &known_techs,
                            sim,
                            item,
                            &supply,
                        )
                    {
                        valid = false;
                        break;
                    }
                    if data::is_great_work_item(item) {
                        if work {
                            valid = false;
                            break;
                        }
                        work = true;
                    }
                    if let ProductionItem::Wonder { tile, .. } = item
                        && !wonder_tiles.insert(tile)
                    {
                        valid = false;
                        break;
                    }
                    match item {
                        ProductionItem::Building {
                            building: BuildingKind::UpgradeWalls,
                        } => {
                            if projected_walls_upgrades < data::MAX_WALL_UPGRADES {
                                projected_walls_upgrades += 1;
                            }
                            projected_walls_damage = 0;
                        }
                        ProductionItem::Building { building }
                        | ProductionItem::Wonder { building, .. } => {
                            projected_buildings.retain(|b| {
                                data::building_family(*b) != data::building_family(building)
                            });
                            projected_buildings.push(building);
                        }
                        _ => {}
                    }
                }
                if !valid {
                    continue;
                }
                let next = queue.first().copied();
                if sim.producing != next {
                    let can_divert = sim.can_divert_factory_steel(view, &known_techs);
                    if let Some(prev) = sim.producing {
                        supply.release_item(view.rule_experiments, &known_techs, prev, can_divert);
                    }
                    if let Some(item) = next {
                        supply.reserve_item(view.rule_experiments, &known_techs, item, can_divert);
                    }
                    let egypt = next.is_some_and(|item| {
                        matches!(item, ProductionItem::Building { .. })
                            && faction == Faction::Egypt
                            && view.rule_experiments.egypt_construction()
                    });
                    sim.switch_production_for(next, egypt);
                }
                sim.production_queue = queue.iter().skip(1).copied().collect();
                manual_production.insert(*cid);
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
                if !sim_cities.contains_key(cid) {
                    continue;
                }
                let empire = SimEmpireContext::for_city(
                    view,
                    &sim_cities,
                    *cid,
                    &completed_great_works,
                    completed_yam_relay,
                    completed_diwan,
                    &projected_missions,
                );
                let sim = sim_cities.get_mut(cid).expect("checked");
                if bought.contains(cid)
                    || sim.view.occupation_lock.is_some()
                    || sim.view.detail.as_ref().is_some_and(|d| d.resistance > 0)
                    || sim.is_unannexed_outpost(view)
                {
                    continue;
                }
                if sim.view.detail.as_ref().is_some_and(|d| {
                    d.options
                        .iter()
                        .any(|o| o.buy_block == Some(BuyBlock::AlreadyBought))
                }) {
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
                if view.rule_experiments.no_purchase_under_threat
                    && matches!(item, ProductionItem::Unit { unit } if data::unit_stats(*unit).military)
                    && (enemy_near_city_view(view, sim.view.pos, faction)
                        || opt.is_some_and(|o| o.buy_block == Some(BuyBlock::UnderThreat)))
                {
                    continue;
                }
                if sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    sim.walls_upgrades,
                    sim.walls_damage,
                    *item,
                    faction,
                    &known_techs,
                    &edits,
                    empire,
                    true,
                ) {
                    continue;
                }
                let is_settler = matches!(
                    item,
                    ProductionItem::Unit {
                        unit: UnitKind::Settler
                    }
                );
                let consumes_pop =
                    economy::consumes_population_for(&view.rule_experiments, faction, *item);
                if consumes_pop && sim.population < data::SETTLER_MIN_POP {
                    continue;
                }
                if !supply.can_supply_buy(view, view.rule_experiments, &known_techs, sim, *item) {
                    continue;
                }
                let is_repair = matches!(
                    *item,
                    ProductionItem::Improvement { improvement, tile }
                        if !edits.improved_tiles.contains_key(&tile)
                            && !edits.cleared_improvements.contains(&tile)
                            && view.tile(tile).is_some_and(|t| {
                                t.improvement
                                    .is_some_and(|imp| imp.pillaged && imp.kind == improvement)
                            })
                );
                let buy_cost = if let Some(o) = opt
                    && (!is_settler || live_settlers == initial_live_settlers)
                    && sim.walls_upgrades == sim.view.walls_upgrades
                {
                    o.buy_cost
                } else {
                    economy::buy_item_gold_cost_for(
                        &view.rule_experiments,
                        faction,
                        has_military_science,
                        sim.walls_upgrades,
                        *item,
                        (own_city_count + live_settlers - 1).max(0),
                        is_repair,
                        gold_percent,
                        discount_percent,
                    )
                };
                let Some(cost) = buy_cost else {
                    continue;
                };
                if gold < cost {
                    continue;
                }
                let spawned = if let ProductionItem::Unit { unit } = *item {
                    if data::is_aircraft(unit) {
                        if aircraft_counts.get(cid).copied().unwrap_or(0) >= air_cap {
                            continue;
                        }
                        None
                    } else if !view.tiles.is_empty() {
                        let Some(h) = spawn_tile_view(view, &units, &edits, sim.view.pos, unit)
                        else {
                            continue;
                        };
                        Some((h, data::unit_stats(unit).military))
                    } else if opt.is_some_and(|o| o.no_room) {
                        continue;
                    } else {
                        None
                    }
                } else {
                    None
                };
                gold -= cost;
                bought.insert(*cid);
                if let ProductionItem::Unit { unit } = *item {
                    bought_unit_kinds.push(unit);
                    if data::is_aircraft(unit) {
                        *aircraft_counts.entry(*cid).or_insert(0) += 1;
                        if *cid == city.id {
                            new_aircraft_at_dest.push(alloc_seq);
                        }
                    }
                    alloc_seq += 1;
                }
                if let Some((h, military)) = spawned {
                    units.push((None, view.me, h, military));
                }
                let is_russia_conscription = economy::russia_conscription_applies_for(
                    &view.rule_experiments,
                    faction,
                    *item,
                );
                if consumes_pop && sim.population >= data::SETTLER_MIN_POP {
                    sim.population -= 1;
                    if is_russia_conscription {
                        sim_shrink_territory(
                            view,
                            sim,
                            faction,
                            &known_techs,
                            &mut supply,
                            &mut claimed_tiles,
                            &mut edits,
                        );
                    }
                }
                if is_settler {
                    live_settlers += 1;
                }
                let had_factory = data::has_building(&sim.buildings, BuildingKind::Factory);
                let had_plant = data::has_building(&sim.buildings, BuildingKind::HaberBoschPlant);
                let had_working_factory = sim.has_working_factory(view, &known_techs);
                let was_producing_plant = sim.producing == Some(industry::PLANT);
                let mut check_roadworks_seat = false;
                match *item {
                    ProductionItem::Building {
                        building: BuildingKind::UpgradeWalls,
                    } => {
                        if sim.walls_upgrades < data::MAX_WALL_UPGRADES {
                            sim.walls_upgrades += 1;
                        }
                        sim.walls_damage = 0;
                    }
                    ProductionItem::Building { building } => {
                        sim.install_building(building);
                        if building == BuildingKind::ImperialDiwan {
                            completed_diwan = true;
                        }
                        if view.rule_experiments.provinces {
                            if building == BuildingKind::Roadworks
                                && !sim.province_seat
                                && !sim.razing
                                && sim.view.detail.as_ref().is_none_or(|d| d.resistance == 0)
                                && sim.disposition == CityDisposition::Annexed
                                && known_techs.contains(&TechId::Feudalism)
                            {
                                check_roadworks_seat = true;
                            } else if sim.province_seat && provinces::is_pattern_building(building)
                            {
                                provinces::insert_pattern_building(
                                    &mut sim.province_pattern,
                                    building,
                                );
                            }
                        }
                        if supply.has_industry
                            && building == BuildingKind::Forge
                            && !sim.is_idle_tier(
                                view.rule_experiments,
                                &known_techs,
                                BuildingKind::Forge,
                            )
                        {
                            supply.steel_supply += industry::STEEL_PER_FORGE;
                        }
                        if supply.has_industry && building == BuildingKind::MunitionsWorks {
                            supply.munitions_works_count += industry::MUNITIONS_PER_WORKS;
                        }
                        if supply.has_industry
                            && building == BuildingKind::Factory
                            && !had_factory
                            && !sim.is_idle_tier(
                                view.rule_experiments,
                                &known_techs,
                                BuildingKind::Factory,
                            )
                        {
                            supply.factory_count += industry::MACHINES_PER_FACTORY;
                        }
                        if supply.has_industry
                            && building == BuildingKind::HaberBoschPlant
                            && !had_plant
                        {
                            if had_working_factory && !was_producing_plant {
                                supply.steel_supply -= industry::STEEL_PER_FORGE;
                            }
                            if sim.factory_online(view) {
                                supply.add_synthetic_niter(industry::NITER_PER_PLANT);
                            }
                        }
                    }
                    ProductionItem::Wonder { building, tile } => {
                        sim.install_building(building);
                        edits.new_landmarks.insert(tile);
                        if data::is_great_work(building) {
                            completed_great_works.insert(building);
                        }
                        if building == BuildingKind::YamRelayStation {
                            completed_yam_relay = true;
                        }
                    }
                    ProductionItem::Improvement { improvement, tile } => {
                        sim_apply_improvement(
                            view,
                            tile,
                            improvement,
                            faction,
                            &mut supply,
                            &mut edits,
                        );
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
                if let ProductionItem::Unit { unit } = *item {
                    supply.add_unit(view.rule_experiments, unit);
                } else if !was_active {
                    supply.reserve_item(view.rule_experiments, &known_techs, *item, false);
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
                            &mut supply,
                            &edits,
                            empire,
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
                if check_roadworks_seat {
                    let radius =
                        provinces::province_radius_for(known_techs.contains(&TechId::Railways));
                    let seat_pos = sim_cities[cid].view.pos;
                    let has_seat_in_range = provinces::nearest_seat_from(
                        seat_pos,
                        Some(*cid),
                        radius,
                        sim_cities
                            .values()
                            .filter(|s| {
                                s.province_seat && s.disposition == CityDisposition::Annexed
                            })
                            .map(|s| (s.view.id, s.view.pos)),
                    )
                    .is_some();
                    if !has_seat_in_range {
                        let sim = sim_cities.get_mut(cid).expect("own city");
                        sim.province_seat = true;
                        if sim.province_programme.is_none() {
                            sim.province_programme = Some(ProvinceProgramme::Develop);
                        }
                        for b in provinces::seed_pattern_from(sim.buildings.iter().copied()) {
                            provinces::insert_pattern_building(&mut sim.province_pattern, b);
                        }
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
                let was_initial_outpost = view.rule_experiments.provinces
                    && sim
                        .view
                        .detail
                        .as_ref()
                        .is_some_and(|d| d.disposition != CityDisposition::Annexed);
                if bought.contains(cid)
                    || sim.view.occupation_lock.is_some()
                    || sim.is_unannexed_outpost(view)
                    || sim.view.detail.as_ref().is_some_and(|d| {
                        d.resistance > 0 || (!was_initial_outpost && d.buy_tile_blocker.is_some())
                    })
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
                edits.released_tiles.remove(tile);
                if !sim.territory.contains(tile) {
                    sim.territory.push(*tile);
                }
                if let Some(t) = view.tile(*tile)
                    && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                    && !tile_occupied_by_enemy_view(view, &edits, *tile)
                {
                    let mined = tile_has_intact_resource_mine(t, *tile, r, &edits);
                    supply.add_deposit(
                        r,
                        resources::deposit_supply(
                            faction,
                            view.rule_experiments.faction_rules_off,
                            mined,
                        ),
                    );
                }
                sync_lease_roads(&sim_cities, &units, &claimed_tiles, &edits, &mut supply);
            }
            _ => {}
        }
    }

    // Mirrors `provinces::resolve_unanswered_pending` in `rules::resolve_turn`: any city still
    // `Pending` after city orders defaults to `Occupied` before Phase 1 actions, Phase 2 air
    // orders, and Phase 6 cities.
    if view.rule_experiments.provinces {
        for sim in sim_cities.values_mut() {
            if sim.disposition == CityDisposition::Pending {
                sim.disposition = CityDisposition::Occupied;
                sim.razing = false;
                sim.province_seat = false;
                sim.province_programme = None;
                sim.province_pattern.clear();
                if let Some(prev) = sim.producing {
                    supply.release_item(view.rule_experiments, &known_techs, prev, false);
                }
                sim.switch_production_for(None, false);
                sim.production_queue.clear();
            }
        }
    }

    // Phase 1 actions resolve after purchases and before Phase 2 air orders and Phase 6 cities
    // (mirrors `legatum_core::rules::actions::apply_actions` and shares core's `ordered_unique_actions`,
    // `objectives::evaluate_pay`, `missions::ProjectedMissions`, and `goals::swarm_plan_from`).
    let great_deed_allowed = projected_missions.great_deed_allowed();
    let tomb_working = initial_tomb_working;
    let mut tomb_stopped = projected_missions.work.tomb_work;
    let mut paying_food_tribute = me_player.is_some_and(|p| p.food_tribute.is_some());
    let mut has_treatise = me_player.is_some_and(|p| p.treatise.is_some());
    let mut has_levy = me_player.is_some_and(|p| p.levy.is_some());
    let mut retired_veterans = projected_missions.work.veterans_retired;
    let mut faction_goal_done = projected_missions.work.faction_goal_done;
    let mut scorched_earth_used = false;
    let mut scored_age_this_turn = false;
    let mut code_of_laws_claimed: BTreeMap<CityId, Option<Hex>> = BTreeMap::new();

    for action in legatum_core::rules::actions::ordered_unique_actions(orders, |_| {}) {
        match action {
            Action::ChooseFreeTechs { techs } => {
                let Some(ft) = view.actions.free_techs.as_ref() else {
                    continue;
                };
                if techs.is_empty() || techs.len() > usize::from(ft.pending) {
                    continue;
                }
                let mut chosen = BTreeSet::new();
                let valid = techs.iter().all(|tech| {
                    !known_techs.contains(tech) && chosen.insert(*tech) && ft.choices.contains(tech)
                });
                if !valid {
                    continue;
                }
                let had_fusion = known_techs.contains(&TechId::FusionPower);
                for &tech in techs {
                    let first_time = known_techs.insert(tech);
                    for r in Resource::STRATEGIC {
                        if resources::known_to(view.rule_experiments, r, &known_techs) {
                            supply.revealed[r as usize] = true;
                        }
                    }
                    if first_time && tech == TechId::Feudalism && view.rule_experiments.provinces {
                        let radius =
                            provinces::province_radius_for(known_techs.contains(&TechId::Railways));
                        let candidates: Vec<CityId> = own_cities
                            .iter()
                            .filter(|c| {
                                let sim = &sim_cities[&c.id];
                                !sim.province_seat
                                    && !sim.razing
                                    && c.detail.as_ref().is_none_or(|d| d.resistance == 0)
                                    && sim.disposition == CityDisposition::Annexed
                                    && data::has_building(&sim.buildings, BuildingKind::Roadworks)
                            })
                            .map(|c| c.id)
                            .collect();
                        for cid in candidates {
                            let seat_pos = sim_cities[&cid].view.pos;
                            let has_seat_in_range = provinces::nearest_seat_from(
                                seat_pos,
                                Some(cid),
                                radius,
                                sim_cities
                                    .values()
                                    .filter(|s| {
                                        s.province_seat && s.disposition == CityDisposition::Annexed
                                    })
                                    .map(|s| (s.view.id, s.view.pos)),
                            )
                            .is_some();
                            if !has_seat_in_range {
                                let sim = sim_cities.get_mut(&cid).expect("own city");
                                sim.province_seat = true;
                                if sim.province_programme.is_none() {
                                    sim.province_programme = Some(ProvinceProgramme::Develop);
                                }
                                for b in provinces::seed_pattern_from(sim.buildings.iter().copied())
                                {
                                    provinces::insert_pattern_building(
                                        &mut sim.province_pattern,
                                        b,
                                    );
                                }
                            }
                        }
                    }
                    if first_time && tech == TechId::CodeOfLaws && !view.tiles.is_empty() {
                        let cids: Vec<CityId> = sim_cities.keys().copied().collect();
                        for cid in cids {
                            let claimed = {
                                let sim = &sim_cities[&cid];
                                sim_next_claim_in_ring(
                                    view,
                                    sim,
                                    faction,
                                    &known_techs,
                                    &claimed_tiles,
                                    &edits,
                                    Some(2),
                                )
                            };
                            code_of_laws_claimed.insert(cid, claimed);
                            if let Some(tile) = claimed {
                                let sim = sim_cities.get_mut(&cid).expect("own city");
                                if !sim.territory.contains(&tile) {
                                    sim.territory.push(tile);
                                }
                                claimed_tiles.insert(tile);
                                edits.released_tiles.remove(&tile);
                                if let Some(t) = view.tile(tile)
                                    && let Some(r) =
                                        t.resource.filter(|r| resources::is_strategic(*r))
                                    && !tile_occupied_by_enemy_view(view, &edits, tile)
                                    && (!sim.is_unannexed_outpost(view)
                                        || units.iter().any(|&(_, owner, u_pos, military)| {
                                            owner == view.me && military && u_pos == sim.view.pos
                                        }))
                                {
                                    let mined = tile_has_intact_resource_mine(t, tile, r, &edits);
                                    supply.add_deposit(
                                        r,
                                        resources::deposit_supply(
                                            faction,
                                            view.rule_experiments.faction_rules_off,
                                            mined,
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                air_cap = data::air_base_cap(&known_techs);
                has_military_science = known_techs.contains(&TechId::MilitaryScience);
                if !had_fusion && known_techs.contains(&TechId::FusionPower) && supply.has_supply {
                    let mut pre_fusion_techs = known_techs.clone();
                    pre_fusion_techs.remove(&TechId::FusionPower);
                    for sim in sim_cities.values() {
                        if !sim.is_unannexed_outpost(view) {
                            for tier in resources::SUPPLY_TIERS {
                                if data::has_building(&sim.buildings, tier)
                                    && resources::fusion_waives(tier)
                                    && let Some(r) = resources::building_need_with_techs(
                                        view.rule_experiments,
                                        false,
                                        tier,
                                    )
                                {
                                    supply.spare[r as usize] += 1;
                                }
                            }
                        }
                        if let Some(ProductionItem::Building { building }) = sim.producing
                            && resources::fusion_waives(building)
                            && let Some(r) = resources::building_need_with_techs(
                                view.rule_experiments,
                                false,
                                building,
                            )
                        {
                            supply.spare[r as usize] += 1;
                        }
                    }
                }
            }
            Action::Tomb { build } => {
                let is_tomb_rule = me_player.map_or(view.actions.tomb.is_some(), |p| {
                    p.rule() == goals::GoalRule::Tomb
                });
                let ablated = goals::goal_switch(goals::GoalRule::Tomb)
                    .is_some_and(|r| view.rule_experiments.rule_off(r));
                let standing = view.royal_tombs.iter().any(|t| t.of == view.me)
                    || view.actions.tomb.as_ref().is_some_and(|t| t.tomb.is_some());
                if is_tomb_rule
                    && !ablated
                    && great_deed_allowed
                    && *build != tomb_stopped
                    && (!*build || (!standing && !sim_cities.is_empty()))
                {
                    tomb_stopped = *build;
                }
            }
            Action::Swarm => {
                let ablated = goals::goal_switch(goals::GoalRule::Swarm)
                    .is_some_and(|r| view.rule_experiments.rule_off(r));
                if view.actions.swarm.is_none()
                    || faction_goal_done
                    || ablated
                    || !great_deed_allowed
                {
                    continue;
                }
                let spare_pop =
                    goals::spare_population_from(sim_cities.values().map(|s| s.population));
                if spare_pop < goals::AZTEC_NEW_FIRE_POPULATION {
                    continue;
                }
                let plan =
                    goals::swarm_plan_from(sim_cities.values().map(|s| (s.view.id, s.population)));
                for (cid, lost) in plan {
                    if let Some(sim) = sim_cities.get_mut(&cid) {
                        sim.population -= lost;
                        sim.food_stored = 0;
                        sim_settle_territory(
                            view,
                            sim,
                            faction,
                            &known_techs,
                            &mut supply,
                            &mut claimed_tiles,
                            &mut edits,
                        );
                    }
                }
                faction_goal_done = true;
            }
            Action::ScorchedEarth => {
                let Some(se) = view.actions.scorched_earth.as_ref() else {
                    continue;
                };
                let ablated = goals::goal_switch(goals::GoalRule::ScorchedEarth)
                    .is_some_and(|r| view.rule_experiments.rule_off(r));
                if scorched_earth_used || faction_goal_done || ablated || !great_deed_allowed {
                    continue;
                }
                let mut owned_tiles = BTreeSet::new();
                if !view.tiles.is_empty() {
                    for (i, t) in view.tiles.iter().enumerate() {
                        let h = Hex::from_offset((i as i32) % view.width, (i as i32) / view.width);
                        if t.owner == Some(view.me) && !edits.released_tiles.contains(&h) {
                            owned_tiles.insert(h);
                        }
                    }
                    for &h in &claimed_tiles {
                        owned_tiles.insert(h);
                    }
                }
                let standing = if view.tiles.is_empty() {
                    if se.blocker.is_none() {
                        goals::RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS
                    } else {
                        0
                    }
                } else {
                    owned_tiles
                        .iter()
                        .filter(|&&h| {
                            if edits.improved_tiles.contains_key(&h) {
                                true
                            } else if edits.cleared_improvements.contains(&h) {
                                false
                            } else {
                                view.tile(h)
                                    .is_some_and(|t| t.improvement.is_some_and(|imp| !imp.pillaged))
                            }
                        })
                        .count() as i32
                };
                if standing < goals::RUSSIA_SCORCHED_EARTH_MIN_IMPROVEMENTS {
                    continue;
                }
                let city_centers: BTreeSet<Hex> = sim_cities.values().map(|s| s.view.pos).collect();
                for &h in &owned_tiles {
                    let suppressed = sim_cities
                        .values()
                        .find(|s| s.territory.contains(&h))
                        .is_some_and(|s| outpost_suppressed.contains(&s.view.id));
                    if let Some(t) = view.tile(h)
                        && !city_centers.contains(&h)
                        && !suppressed
                        && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                        && !tile_occupied_by_enemy_view(view, &edits, h)
                        && tile_has_intact_resource_mine(t, h, r, &edits)
                    {
                        let techs: KindSet<TechId> = view.research.known.iter().copied().collect();
                        supply.add_deposit(
                            r,
                            -resources::mine_supply_gain_for(
                                view.rule_experiments,
                                faction,
                                &techs,
                                r,
                            ),
                        );
                    }
                    edits.improved_tiles.remove(&h);
                    edits.cleared_improvements.insert(h);
                }
                scorched_earth_used = true;
                faction_goal_done = true;
            }
            Action::RetireVeteran { unit } => {
                let Some(retire) = view.actions.retire.as_ref() else {
                    continue;
                };
                let ablated = goals::goal_switch(goals::GoalRule::Retire)
                    .is_some_and(|r| view.rule_experiments.rule_off(r));
                if faction_goal_done
                    || ablated
                    || !great_deed_allowed
                    || i32::from(retired_veterans) >= goals::SPARTA_RETIRE_COUNT
                {
                    continue;
                }
                if !retire.veterans.iter().any(|v| v.unit == *unit) {
                    continue;
                }
                let Some(&(pos, kind, siege)) = own_units.get(unit) else {
                    continue;
                };
                if !sim_cities.values().any(|s| {
                    s.view.pos == pos && data::has_building(&s.buildings, BuildingKind::Agoge)
                }) {
                    continue;
                }
                own_units.remove(unit);
                units.retain(|&(uid, _, _, _)| uid != Some(*unit));
                supply.remove_unit(view.rule_experiments, kind);
                if supply.has_supply
                    && siege
                    && let Some(r) = resources::siege_need()
                {
                    supply.spare[r as usize] += 1;
                }
                if view.rule_experiments.provinces
                    && data::unit_stats(kind).military
                    && let Some(sim) = sim_cities.values().find(|s| s.view.pos == pos)
                {
                    let garrisoned = units
                        .iter()
                        .any(|&(_, owner, u_pos, mil)| owner == view.me && mil && u_pos == pos);
                    sync_outpost_deposit_suppression(
                        view,
                        sim.view.id,
                        sim.disposition,
                        garrisoned,
                        faction,
                        &edits,
                        &mut outpost_suppressed,
                        &mut supply,
                    );
                }
                retired_veterans = retired_veterans.saturating_add(1);
                if i32::from(retired_veterans) >= goals::SPARTA_RETIRE_COUNT {
                    faction_goal_done = true;
                }
            }
            Action::CallTheWild => {
                let Some(wild) = view.actions.wild.as_ref() else {
                    continue;
                };
                let ablated = goals::goal_switch(goals::GoalRule::Wild)
                    .is_some_and(|r| view.rule_experiments.rule_off(r));
                let wild_allowed = if view.rule_experiments.missions {
                    !ablated
                        && great_deed_allowed
                        && wild
                            .called_turn
                            .is_none_or(|called| view.turn >= called + goals::WILD_COOLDOWN_TURNS)
                        && !sim_cities.is_empty()
                        && !wild.sites.is_empty()
                } else {
                    wild.blocker.is_none()
                };
                if wild_allowed {
                    for site in &wild.sites {
                        if !edits.released_tiles.contains(&site.at)
                            && !sim_cities.values().any(|s| s.view.pos == site.at)
                        {
                            let suppressed = sim_cities
                                .values()
                                .find(|s| s.territory.contains(&site.at))
                                .is_some_and(|s| outpost_suppressed.contains(&s.view.id));
                            if let Some(t) = view.tile(site.at)
                                && !suppressed
                                && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                                && !tile_occupied_by_enemy_view(view, &edits, site.at)
                            {
                                let mined = tile_has_intact_resource_mine(t, site.at, r, &edits);
                                supply.add_deposit(
                                    r,
                                    -resources::deposit_supply(
                                        faction,
                                        view.rule_experiments.faction_rules_off,
                                        mined,
                                    ),
                                );
                            }
                            edits.new_camps.insert(site.at);
                        }
                    }
                }
            }
            Action::PayAgeCard {
                era,
                units: pay_units,
            } => {
                if scored_age_this_turn || view.rule_experiments.missions {
                    continue;
                }
                let Some(prog) = view.objective_progress.iter().find(|p| p.era == *era) else {
                    continue;
                };
                let Some(obj_view) = view
                    .eras
                    .iter()
                    .find(|e| e.era == *era)
                    .and_then(|e| e.objectives.first())
                else {
                    continue;
                };
                let Some(public_price) = obj_view.price.clone() else {
                    continue;
                };
                let price = objectives::price_in_kind_for(
                    view.rule_experiments.faction_rules_off,
                    faction,
                    public_price,
                );
                let ctx = PayState {
                    era: *era,
                    entered: prog.entered,
                    era_scored: prog.era_scored,
                    card: obj_view.objective,
                    price,
                    gold,
                    has_food_tribute: paying_food_tribute,
                    has_treatise,
                    has_levy,
                    industry: view.rule_experiments.industry,
                };
                let Ok(effect) = objectives::evaluate_pay(
                    &ctx,
                    pay_units,
                    || {
                        prog.veterans
                            .iter()
                            .copied()
                            .filter(|id| {
                                own_units.contains_key(id) || aircraft_city.contains_key(id)
                            })
                            .collect()
                    },
                    |r| supply.deposit_before_levy[r as usize],
                    |rs| {
                        let rules = view.rule_experiments;
                        let mut users: Vec<(Option<UnitId>, Resource)> = Vec::new();
                        for (&uid, &(_, kind, _)) in &own_units {
                            if let Some(r) = resources::unit_need_in(rules, kind) {
                                users.push((Some(uid), r));
                            }
                            if rules.industry && legatum_core::industry::unit_machines_need(kind) {
                                users.push((Some(uid), Resource::Oil));
                            }
                        }
                        for (idx, &kind) in bought_unit_kinds.iter().enumerate() {
                            let synth = UnitId(u32::MAX - idx as u32);
                            if let Some(r) = resources::unit_need_in(rules, kind) {
                                users.push((Some(synth), r));
                            }
                            if rules.industry && legatum_core::industry::unit_machines_need(kind) {
                                users.push((Some(synth), Resource::Oil));
                            }
                        }
                        for (&aid, &kind) in &aircraft_kind {
                            if let Some(r) = resources::unit_need_in(rules, kind) {
                                users.push((Some(aid), r));
                            }
                            if rules.industry && legatum_core::industry::unit_machines_need(kind) {
                                users.push((Some(aid), Resource::Oil));
                            }
                        }
                        if rules.industry {
                            for sim in sim_cities.values() {
                                if sim.view.detail.as_ref().is_some_and(|d| d.resistance > 0)
                                    || sim.is_unannexed_outpost(view)
                                {
                                    continue;
                                }
                                for b in [
                                    BuildingKind::Forge,
                                    BuildingKind::Factory,
                                    BuildingKind::FertilizerWorks,
                                ] {
                                    if data::has_building(&sim.buildings, b)
                                        && !sim.is_idle_tier(rules, &known_techs, b)
                                        && let Some(r) =
                                            resources::building_need_with(rules, &known_techs, b)
                                    {
                                        users.push((None, r));
                                    }
                                }
                            }
                        }
                        objectives::levy_users_from(users, rs, |r| {
                            supply.deposit_before_levy[r as usize]
                        })
                    },
                    || {
                        sim_cities
                            .values()
                            .map(|s| (s.view.id, s.population))
                            .collect()
                    },
                ) else {
                    continue;
                };
                match effect {
                    PayEffect::Gold { amount } => {
                        gold -= amount as i32;
                    }
                    PayEffect::FoodTribute { .. } => {
                        paying_food_tribute = true;
                    }
                    PayEffect::Treatise { .. } => {
                        has_treatise = true;
                    }
                    PayEffect::RetireUnits { units: retired, .. } => {
                        for id in retired {
                            if let Some((pos, kind, siege)) = own_units.remove(&id) {
                                units.retain(|&(uid, _, _, _)| uid != Some(id));
                                supply.remove_unit(view.rule_experiments, kind);
                                if supply.has_supply
                                    && siege
                                    && let Some(r) = resources::siege_need()
                                {
                                    supply.spare[r as usize] += 1;
                                }
                                if view.rule_experiments.provinces
                                    && data::unit_stats(kind).military
                                    && let Some(sim) =
                                        sim_cities.values().find(|s| s.view.pos == pos)
                                {
                                    let garrisoned = units.iter().any(|&(_, owner, u_pos, mil)| {
                                        owner == view.me && mil && u_pos == pos
                                    });
                                    sync_outpost_deposit_suppression(
                                        view,
                                        sim.view.id,
                                        sim.disposition,
                                        garrisoned,
                                        faction,
                                        &edits,
                                        &mut outpost_suppressed,
                                        &mut supply,
                                    );
                                }
                            } else if let Some(from_city) = aircraft_city.remove(&id) {
                                if let Some(c) = aircraft_counts.get_mut(&from_city) {
                                    *c = c.saturating_sub(1);
                                }
                                if let Some(kind) = aircraft_kind.remove(&id) {
                                    supply.remove_unit(view.rule_experiments, kind);
                                }
                            }
                        }
                    }
                    PayEffect::Levy {
                        resources: levy_res,
                        ..
                    } => {
                        has_levy = true;
                        supply.apply_levy(&levy_res);
                    }
                    PayEffect::Emigration { plan } => {
                        for (cid, lost) in plan {
                            if let Some(sim) = sim_cities.get_mut(&cid) {
                                sim.population -= lost;
                                sim.food_stored = 0;
                                sim_settle_territory(
                                    view,
                                    sim,
                                    faction,
                                    &known_techs,
                                    &mut supply,
                                    &mut claimed_tiles,
                                    &mut edits,
                                );
                            }
                        }
                    }
                }
                scored_age_this_turn = true;
            }
            Action::Sakoku { .. } | Action::Broadcast => {}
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
                Order::AirStrike { plane, .. }
                | Order::AirHeal { plane }
                | Order::AirRecon { plane, .. } => {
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
            if (dest.razing && dest.population <= 1) || dest.is_unannexed_outpost(view) {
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
                view.rule_experiments,
                &known_techs,
                old_kind,
                via,
            ) else {
                continue;
            };
            if gold < price.total {
                continue;
            }
            if aircraft_city
                .get(&plane)
                .and_then(|cid| sim_cities.get(cid))
                .is_some_and(|sim| sim.is_unannexed_outpost(view))
            {
                continue;
            }
            if !supply.project_air_upgrade(view, plane, old_kind, to) {
                continue;
            }
            gold -= price.total;
            aircraft_kind.insert(plane, to);
        }
        // Prospective candidate rebase evaluated by `rebase_options` (never applied for ordinary
        // idle-city forecasts).
        if let Some((cand_from, cand_to)) = candidate_rebase
            && cand_to != cand_from
            && let Some(dest) = sim_cities.get(&cand_to)
            && !(dest.razing && dest.population <= 1)
            && !dest.is_unannexed_outpost(view)
            && aircraft_counts.get(&cand_to).copied().unwrap_or(0) < air_cap
        {
            if let Some(c) = aircraft_counts.get_mut(&cand_from) {
                *c = c.saturating_sub(1);
            }
            *aircraft_counts.entry(cand_to).or_insert(0) += 1;
        }
    }

    // Phase 6 provincial scheduling runs before pre-growth yield snapshotting and road-corridor
    // transfers (mirrors `provinces::schedule_member_builds_except` in `rules::cities` and shares
    // core's `provinces::choose_programme_build` / `nearest_seat_from` / `score_improvement_candidate`).
    let tomb_toggled = tomb_stopped != tomb_working;
    let conversion_changed = effective_conversion != original_conversion;
    let decadence_percent = me_player.map_or(0, |p| p.decadence_percent);
    let newly_revealed: Vec<Resource> = Resource::STRATEGIC
        .into_iter()
        .filter(|&r| {
            !resources::known_to(view.rule_experiments, r, &initial_known_techs)
                && resources::known_to(view.rule_experiments, r, &known_techs)
        })
        .collect();

    let upkeep_units: i32 = own_units
        .values()
        .filter(|&&(_, kind, _)| data::pays_upkeep(kind))
        .count() as i32
        + bought_unit_kinds
            .iter()
            .filter(|&&kind| data::pays_upkeep(kind))
            .count() as i32;
    let active_city_pops: Vec<(CityId, i32)> = own_cities
        .iter()
        .filter(|c| {
            c.detail.as_ref().is_some_and(|d| d.resistance == 0)
                && !sim_cities[&c.id].is_unannexed_outpost(view)
        })
        .map(|c| (c.id, sim_cities[&c.id].population))
        .collect();
    let initial_upkeep_units: i32 = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && data::pays_upkeep(u.kind))
        .count() as i32;
    let initial_active_city_pops: Vec<(CityId, i32)> = own_cities
        .iter()
        .filter(|c| {
            c.detail.as_ref().is_some_and(|d| {
                d.resistance == 0
                    && !(view.rule_experiments.provinces
                        && d.disposition != CityDisposition::Annexed)
            })
        })
        .map(|c| (c.id, c.population))
        .collect();

    if view.rule_experiments.provinces && !tomb_stopped {
        let radius = provinces::province_radius_for(known_techs.contains(&TechId::Railways));
        let never_walls = data::never_walls(view.rule_experiments.faction_rules_off, faction);
        let knows = |t: TechId| known_techs.contains(&t);
        for c in &own_cities {
            if manual_production.contains(&c.id) {
                continue;
            }
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            let sim = &sim_cities[&c.id];
            if sim.producing.is_some()
                || !sim.production_queue.is_empty()
                || sim.province_manual_override
                || d.wonder_lost.is_some()
                || sim.province_seat
                || sim.disposition != CityDisposition::Annexed
                || sim.razing
                || d.resistance > 0
                || c.occupation_lock.is_some()
            {
                continue;
            }
            let Some(seat_id) = provinces::nearest_seat_from(
                c.pos,
                Some(c.id),
                radius,
                sim_cities
                    .values()
                    .filter(|s| s.province_seat && s.disposition == CityDisposition::Annexed)
                    .map(|s| (s.view.id, s.view.pos)),
            ) else {
                continue;
            };
            let seat = &sim_cities[&seat_id];
            let programme = seat
                .province_programme
                .unwrap_or(ProvinceProgramme::Develop);
            let seat_pattern = seat.province_pattern.clone();
            if faction == Faction::Egypt && view.rule_experiments.egypt_nile() {
                let inca_upkeep = economy::inca_city_food_upkeep_for(
                    &view.rule_experiments,
                    faction,
                    upkeep_units,
                    active_city_pops.iter().copied(),
                    c.id,
                );
                let idle_food = if !view.tiles.is_empty() {
                    sim_city_yields(
                        view,
                        sim,
                        None,
                        faction,
                        &known_techs,
                        effective_conversion,
                        tomb_stopped,
                        inca_upkeep,
                        decadence_percent,
                        0,
                        &edits,
                    )
                    .food
                } else {
                    let empire = SimEmpireContext::for_city(
                        view,
                        &sim_cities,
                        c.id,
                        &completed_great_works,
                        completed_yam_relay,
                        completed_diwan,
                        &projected_missions,
                    );
                    let was_egypt_build = d.producing.is_some_and(|item| {
                        matches!(item, ProductionItem::Building { .. })
                            && view.rule_experiments.egypt_construction()
                            && !sim_item_invalid(
                                view,
                                sim,
                                &sim.buildings,
                                sim.walls_upgrades,
                                sim.walls_damage,
                                item,
                                faction,
                                &known_techs,
                                &edits,
                                empire,
                                false,
                            )
                    });
                    d.yields.total.food - if was_egypt_build { 0 } else { d.shared_food }
                };
                if idle_food <= data::FOOD_PER_POP * sim.population {
                    continue;
                }
            }
            let wall_tier = c.walls_level.max(data::legacy_wall_tier(&sim.buildings));
            let walls_damage = sim.walls_damage;
            let empire = SimEmpireContext::for_city(
                view,
                &sim_cities,
                c.id,
                &completed_great_works,
                completed_yam_relay,
                completed_diwan,
                &projected_missions,
            );
            let can_schedule = |item: ProductionItem| -> bool {
                if sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    sim.walls_upgrades,
                    sim.walls_damage,
                    item,
                    faction,
                    &known_techs,
                    &edits,
                    empire,
                    true,
                ) || sim_start_supply_blocked(
                    view,
                    view.rule_experiments,
                    &known_techs,
                    sim,
                    item,
                    &supply,
                ) {
                    return false;
                }
                match item {
                    ProductionItem::Improvement { improvement, tile } => {
                        let known_res = view
                            .tile(tile)
                            .and_then(|t| t.resource)
                            .filter(|r| resources::known(view.rule_experiments, *r, knows));
                        !improvements::gives_nothing_for(
                            view.rule_experiments,
                            faction,
                            knows,
                            known_res,
                            improvement,
                        ) && !tile_occupied_by_enemy_view(view, &edits, tile)
                    }
                    ProductionItem::Building {
                        building: BuildingKind::Walls | BuildingKind::UpgradeWalls,
                    } => !d.walls_blocked,
                    _ => true,
                }
            };
            let cost_of = |item: ProductionItem| -> i32 {
                economy::production_cost_for(
                    &view.rule_experiments,
                    faction,
                    has_military_science,
                    item,
                    (own_city_count + live_settlers - 1).max(0),
                    false,
                )
            };
            let best_improvement = |mode: ImprovementMode| -> Option<ProductionItem> {
                let mut candidates: Vec<(Hex, ImprovementKind, bool, Option<Resource>)> =
                    Vec::new();
                if !view.tiles.is_empty() {
                    for h in c.pos.within_iter(data::CITY_WORK_RADIUS) {
                        if h == c.pos {
                            continue;
                        }
                        let Some(t) = view.tile(h) else {
                            continue;
                        };
                        let owned_by_me = claimed_tiles.contains(&h)
                            || (t.owner == Some(view.me) && !edits.released_tiles.contains(&h));
                        if !owned_by_me || !sim.territory.contains(&h) {
                            continue;
                        }
                        let known_res = t
                            .resource
                            .filter(|r| resources::known(view.rule_experiments, *r, knows));
                        let Some(kind) = known_res
                            .map(improvements::kind_for)
                            .or_else(|| t.terrain.and_then(improvements::terrain_kind))
                        else {
                            continue;
                        };
                        let is_repair = !edits.improved_tiles.contains_key(&h)
                            && !edits.cleared_improvements.contains(&h)
                            && t.improvement
                                .is_some_and(|imp| imp.pillaged && imp.kind == kind);
                        candidates.push((h, kind, is_repair, known_res));
                    }
                } else {
                    for opt in &d.options {
                        if let ProductionItem::Improvement { improvement, tile } = opt.item {
                            candidates.push((tile, improvement, false, None));
                        }
                    }
                }
                candidates
                    .into_iter()
                    .filter_map(|(tile, improvement, is_repair, known_res)| {
                        let item = ProductionItem::Improvement { improvement, tile };
                        if !can_schedule(item) {
                            return None;
                        }
                        let key = provinces::score_improvement_candidate(
                            view.rule_experiments,
                            faction,
                            knows,
                            c.pos,
                            tile,
                            known_res,
                            improvement,
                            is_repair,
                            mode,
                        )?;
                        Some((key, item))
                    })
                    .max_by_key(|&(key, _)| key)
                    .map(|(_, item)| item)
            };
            let chosen = provinces::choose_programme_build(
                programme,
                &seat_pattern,
                |b| data::has_building(&sim.buildings, b),
                wall_tier,
                walls_damage,
                c.walls_upgrades,
                never_walls,
                can_schedule,
                cost_of,
                best_improvement,
            );
            if let Some(item) = chosen {
                supply.reserve_item(view.rule_experiments, &known_techs, item, false);
                let egypt = matches!(item, ProductionItem::Building { .. })
                    && faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction();
                sim_cities
                    .get_mut(&c.id)
                    .expect("own city")
                    .switch_production_for(Some(item), egypt);
            }
        }
    }

    // Phase 6 production in CityId order up to `city.id` (mirrors `process_cities_recorded`,
    // `process_city_step`, and `produce` in `crates/core/src/rules/cities.rs`).
    // Snapshot EVERY own city's yields ONCE before ANY city grows, starves, or produces.

    let mut pre_phase_yields: BTreeMap<CityId, Yields> = BTreeMap::new();
    let mut pre_phase_inca_upkeep: BTreeMap<CityId, i32> = BTreeMap::new();
    for c in &own_cities {
        let Some(d) = c.detail.as_ref() else {
            continue;
        };
        let sim = &sim_cities[&c.id];
        if d.resistance > 0 || sim.is_unannexed_outpost(view) {
            continue;
        }
        let inca_upkeep = economy::inca_city_food_upkeep_for(
            &view.rule_experiments,
            faction,
            upkeep_units,
            active_city_pops.iter().copied(),
            c.id,
        );
        pre_phase_inca_upkeep.insert(c.id, inca_upkeep);
        let y = if !view.tiles.is_empty() {
            sim_city_yields(
                view,
                sim,
                sim.producing,
                faction,
                &known_techs,
                effective_conversion,
                tomb_stopped,
                inca_upkeep,
                decadence_percent,
                0,
                &edits,
            )
        } else {
            let opt = sim
                .producing
                .and_then(|item| d.options.iter().find(|x| x.item == item));
            let base_y = opt.map_or(d.yields.total, |o| o.yields.total);
            let mut y = base_y;
            // Strip start-of-turn `shared_food` so `pre_phase_yields` holds local yields in both
            // branches (Egypt's valid building options already omit `shared_food` in `view.rs`).
            let item_for_shared = opt.map(|o| o.item).or(d.producing);
            let empire = SimEmpireContext::for_city(
                view,
                &sim_cities,
                c.id,
                &completed_great_works,
                completed_yam_relay,
                completed_diwan,
                &projected_missions,
            );
            let item_is_valid_egypt = item_for_shared.is_some_and(|item| {
                matches!(item, ProductionItem::Building { .. })
                    && faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction()
                    && !sim_item_invalid(
                        view,
                        sim,
                        &sim.buildings,
                        sim.walls_upgrades,
                        sim.walls_damage,
                        item,
                        faction,
                        &known_techs,
                        &edits,
                        empire,
                        false,
                    )
            });
            if !item_is_valid_egypt {
                y.food -= d.shared_food;
            }
            if let Some(o) = opt {
                y.production = option_production(o, tomb_stopped, tomb_toggled);
            } else if tomb_stopped {
                y.production = 0;
            }
            if tomb_toggled {
                const TOMB_LABEL: &str = "The Royal Tomb: this city works on it";
                if tomb_stopped {
                    let surplus = (y.food - data::FOOD_PER_POP * sim.population).max(0);
                    y.food -= surplus;
                } else {
                    let sources = opt.map_or(&d.yields.sources, |o| &o.yields.sources);
                    let taken_food = sources
                        .iter()
                        .find(|s| s.label == TOMB_LABEL)
                        .map_or(0, |s| s.yields.food);
                    y.food -= taken_food;
                }
            }
            let initial_inca = economy::inca_city_food_upkeep_for(
                &view.rule_experiments,
                faction,
                initial_upkeep_units,
                initial_active_city_pops.iter().copied(),
                c.id,
            );
            y.food -= inca_upkeep - initial_inca;
            let was_all = legatum_core::eras::all_researched(&initial_known_techs);
            let now_all = legatum_core::eras::all_researched(&known_techs);
            if !tomb_stopped && (conversion_changed || was_all != now_all) {
                let delta = y.science / 2;
                if was_all {
                    match original_conversion {
                        ScienceConversion::Food => y.food -= delta,
                        ScienceConversion::Production => y.production -= delta,
                        ScienceConversion::Gold => {}
                    }
                }
                if now_all {
                    match effective_conversion {
                        ScienceConversion::Food => y.food += delta,
                        ScienceConversion::Production => y.production += delta,
                        ScienceConversion::Gold => {}
                    }
                }
            }
            y
        };
        pre_phase_yields.insert(c.id, y);
    }

    // Mirrors `legatum_core::industry::corridor_transfers` and `process_cities_recorded`:
    // compute active road-corridor Production transfers from the post-Phase-1/2 state, then
    // conserve project output on exporting donors running Gold/Science/Food projects.
    let (corridor_in, corridor_out): (BTreeMap<CityId, i32>, BTreeMap<CityId, i32>) = if !view
        .rule_experiments
        .industry
        || tomb_stopped
    {
        (BTreeMap::new(), BTreeMap::new())
    } else if view.tiles.is_empty() {
        view.industry
            .as_ref()
            .map(|iv| industry::transfers_from_corridors(&iv.active_corridors))
            .unwrap_or_default()
    } else {
        let max_donors = supply.steel_spare() as usize;
        let has_roads = max_donors > 0 && view.tiles.iter().any(|t| t.road != 0);
        if !has_roads {
            (BTreeMap::new(), BTreeMap::new())
        } else {
            let donors: Vec<(CityId, Hex, i32)> = own_cities
                .iter()
                .filter_map(|c| {
                    let sim = &sim_cities[&c.id];
                    let working_factory = sim.has_working_factory(view, &known_techs);
                    if !working_factory || sim.steel_diverted() || c.occupation_lock.is_some() {
                        return None;
                    }
                    if !matches!(sim.producing, None | Some(ProductionItem::Project { .. })) {
                        return None;
                    }
                    let local_prod = pre_phase_yields
                        .get(&c.id)
                        .map_or(0, |y| y.production)
                        .max(0);
                    (local_prod > 0 && view.tile(c.pos).is_some_and(|t| t.road != 0))
                        .then_some((c.id, c.pos, local_prod))
                })
                .collect();
            let recipients: Vec<(CityId, Hex, BuildingKind, i32)> = own_cities
                .iter()
                .filter_map(|c| {
                    let d = c.detail.as_ref()?;
                    let sim = &sim_cities[&c.id];
                    if d.resistance > 0
                        || sim.is_unannexed_outpost(view)
                        || c.occupation_lock.is_some()
                        || !view.tile(c.pos).is_some_and(|t| t.road != 0)
                    {
                        return None;
                    }
                    let item = sim.producing?;
                    let ProductionItem::Building { building } = item else {
                        return None;
                    };
                    if !industry::is_corridor_building(building) {
                        return None;
                    }
                    let empire = SimEmpireContext::for_city(
                        view,
                        &sim_cities,
                        c.id,
                        &completed_great_works,
                        completed_yam_relay,
                        completed_diwan,
                        &projected_missions,
                    );
                    if sim_item_invalid(
                        view,
                        sim,
                        &sim.buildings,
                        sim.walls_upgrades,
                        sim.walls_damage,
                        item,
                        faction,
                        &known_techs,
                        &edits,
                        empire,
                        false,
                    ) {
                        return None;
                    }
                    let cost = if has_military_science == initial_has_military_science {
                        d.options
                            .iter()
                            .find(|x| x.item == item)
                            .map(|o| o.cost)
                            .or_else(|| {
                                (d.producing == Some(item))
                                    .then_some(d.production_cost)
                                    .flatten()
                            })
                            .unwrap_or_else(|| {
                                economy::production_cost_for(
                                    &view.rule_experiments,
                                    faction,
                                    has_military_science,
                                    item,
                                    (own_city_count + live_settlers - 1).max(0),
                                    false,
                                )
                            })
                    } else {
                        economy::production_cost_for(
                            &view.rule_experiments,
                            faction,
                            has_military_science,
                            item,
                            (own_city_count + live_settlers - 1).max(0),
                            false,
                        )
                    };
                    let local_prod = pre_phase_yields
                        .get(&c.id)
                        .map_or(0, |y| y.production)
                        .max(0);
                    let needed =
                        cost.saturating_sub(sim.production_stored.saturating_add(local_prod));
                    (needed > 0).then_some((c.id, c.pos, building, needed))
                })
                .collect();
            if donors.is_empty() || recipients.is_empty() {
                (BTreeMap::new(), BTreeMap::new())
            } else {
                let celts_spares = faction == Faction::Celts
                    && !view
                        .rule_experiments
                        .rule_off(FactionRule::CeltsBarbarianPeace);
                let mut interdicted = vec![false; view.tiles.len()];
                for &(_, owner, pos, military) in &units {
                    if military
                        && crate::rel::at_war(view, owner)
                        && !(owner.is_barbarian() && celts_spares)
                        && let Some(idx) = view.index(pos)
                    {
                        interdicted[idx] = true;
                    }
                }
                let can_cross_mountains = view.can_cross_mountains(view.me);
                let tile_allowed = |idx: usize| -> bool {
                    let t = &view.tiles[idx];
                    if !t.explored {
                        return false;
                    }
                    let h = Hex::from_offset((idx as i32) % view.width, (idx as i32) / view.width);
                    let eff_owner = if claimed_tiles.contains(&h) {
                        Some(view.me)
                    } else if edits.released_tiles.contains(&h) {
                        None
                    } else {
                        t.owner
                    };
                    roads::road_tile_passable(
                        t.road,
                        t.terrain,
                        can_cross_mountains,
                        eff_owner,
                        |o| {
                            crate::rel::team_of(view, o) == Some(view.team)
                                || (!crate::rel::at_war(view, o)
                                    && view.passage_allowed(view.me, UnitKind::Settler, Some(o)))
                        },
                    )
                };
                let corridors =
                    industry::match_corridors(max_donors, donors, recipients, |from, to| {
                        roads::connected_unblocked_from(
                            view.width,
                            view.height,
                            from,
                            to,
                            |i| view.tiles[i].road,
                            tile_allowed,
                            |i| interdicted[i],
                        )
                    });
                industry::transfers_from_corridors(&corridors)
            }
        }
    };
    if !view.tiles.is_empty() {
        for (&cid, &exported) in &corridor_out {
            if exported > 0
                && let Some(sim) = sim_cities.get(&cid)
                && matches!(
                    sim.producing,
                    Some(ProductionItem::Project { project })
                        if project != legatum_core::types::IndustryProject::Grow
                )
            {
                let inca_upkeep = pre_phase_inca_upkeep.get(&cid).copied().unwrap_or(0);
                pre_phase_yields.insert(
                    cid,
                    sim_city_yields(
                        view,
                        sim,
                        sim.producing,
                        faction,
                        &known_techs,
                        effective_conversion,
                        tomb_stopped,
                        inca_upkeep,
                        decadence_percent,
                        exported,
                        &edits,
                    ),
                );
            }
        }
    }

    // Mirrors `legatum_core::food::adjustments_visible` after `corridor_out` export conservation:
    // compute domestic road Food sharing and active Food trade deltas from post-Phase-1/2 state
    // using `view`'s planning visibility.
    let pre_phase6_completed_great_works = completed_great_works.clone();
    let pre_phase6_completed_yam_relay = completed_yam_relay;
    let pre_phase6_completed_diwan = completed_diwan;
    let compute_shared_food = |cities_map: &BTreeMap<CityId, SimCity<'_>>,
                               yields_map: &BTreeMap<CityId, Yields>,
                               units_slice: &[(Option<UnitId>, PlayerId, Hex, bool)],
                               claimed: &BTreeSet<Hex>,
                               map_edits: &SimMapEdits|
     -> BTreeMap<CityId, i32> {
        if tomb_stopped || paying_food_tribute || !me_player.is_none_or(|p| p.alive) {
            return BTreeMap::new();
        }
        if view.tiles.is_empty() {
            let mut out = BTreeMap::new();
            for c in &own_cities {
                let Some(d) = c.detail.as_ref() else {
                    continue;
                };
                if d.shared_food == 0 {
                    continue;
                }
                let sim = &cities_map[&c.id];
                let egypt = matches!(sim.producing, Some(ProductionItem::Building { .. }))
                    && faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction();
                let empire = SimEmpireContext::for_city(
                    view,
                    cities_map,
                    c.id,
                    &pre_phase6_completed_great_works,
                    pre_phase6_completed_yam_relay,
                    pre_phase6_completed_diwan,
                    &projected_missions,
                );
                let gate_open = sim.producing.is_some_and(|item| {
                    !egypt
                        || !sim_item_invalid(
                            view,
                            sim,
                            &sim.buildings,
                            sim.walls_upgrades,
                            sim.walls_damage,
                            item,
                            faction,
                            &known_techs,
                            map_edits,
                            empire,
                            false,
                        )
                });
                if !sim.razing
                    && d.resistance == 0
                    && !sim.is_unannexed_outpost(view)
                    && !(egypt && gate_open)
                {
                    out.insert(c.id, d.shared_food);
                }
            }
            return out;
        }
        if !view.tiles.iter().any(|t| t.road != 0) {
            return BTreeMap::new();
        }
        let mil = || {
            units_slice
                .iter()
                .filter(|&&(_, _, _, m)| m)
                .map(|&(_, o, p, _)| (o, p))
        };
        let own_components = commercial_components_view(
            view,
            view.me,
            view.me,
            mil(),
            claimed,
            &map_edits.released_tiles,
        );
        let mut own_sources = Vec::new();
        let mut own_endpoints = Vec::new();
        for c in &own_cities {
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            let sim = &cities_map[&c.id];
            let Some(i) = view.index(c.pos) else {
                continue;
            };
            if view.tiles[i].road == 0
                || sim.razing
                || d.resistance > 0
                || sim.is_unannexed_outpost(view)
            {
                continue;
            }
            own_endpoints.push(i);
            let Some(y) = yields_map.get(&c.id) else {
                continue;
            };
            let empire = SimEmpireContext::for_city(
                view,
                cities_map,
                c.id,
                &pre_phase6_completed_great_works,
                pre_phase6_completed_yam_relay,
                pre_phase6_completed_diwan,
                &projected_missions,
            );
            let egypt_valid = sim.producing.is_some_and(|item| {
                matches!(item, ProductionItem::Building { .. })
                    && faction == Faction::Egypt
                    && view.rule_experiments.egypt_construction()
                    && !sim_item_invalid(
                        view,
                        sim,
                        &sim.buildings,
                        sim.walls_upgrades,
                        sim.walls_damage,
                        item,
                        faction,
                        &known_techs,
                        map_edits,
                        empire,
                        false,
                    )
            });
            if !egypt_valid {
                own_sources.push((c.id, i, y.food - sim.population * data::FOOD_PER_POP));
            }
        }
        let mut deals = Vec::new();
        let open = still_open(view, &food_hidden.open, &own_endpoints);
        // What arrives now, which can be less than promised when the seller is short.
        let mut moving: BTreeMap<(PlayerId, bool), i32> = BTreeMap::new();
        for &(partner, amount) in &view.diplomacy.effective_food_transfers {
            *moving.entry((partner, amount < 0)).or_default() += amount.abs();
        }
        for deal in &view.diplomacy.food_deals {
            if deal.turns_left == 0
                || deal.food_per_turn <= 0
                || deal.from == deal.to
                || (deal.from != view.me && deal.to != view.me)
            {
                continue;
            }
            let outgoing = deal.from == view.me;
            let partner = if outgoing { deal.to } else { deal.from };
            // Cut by something out of sight: nothing ships. If an order opened another way round,
            // count the uncertain sale but not the uncertain import.
            if food_hidden.cut.contains(&partner)
                && !(outgoing
                    && own_endpoints
                        .iter()
                        .any(|i| !food_start_endpoints.contains(i)))
            {
                continue;
            }
            if !view
                .players
                .iter()
                .find(|p| p.id == partner)
                .is_some_and(|p| p.alive)
                || player_at_war_view(view, view.me, partner)
            {
                continue;
            }
            let mut amount = deal.food_per_turn;
            let sent_fixed = outgoing && view.diplomacy.food_sent_fixed.contains(&partner);
            if sent_fixed || (!outgoing && !view.diplomacy.blocked_partners.contains(&partner)) {
                let left = moving.entry((partner, outgoing)).or_default();
                amount = amount.min(*left);
                *left -= amount;
            }
            let anywhere = open.contains(&partner) || sent_fixed;
            let both = if anywhere {
                // The known roads don't explain it: any of the player's road cities may take or
                // send it (`food::Plan::ship_own`).
                let roads = view.tiles.iter().map(|t| (t.road != 0).then_some(0));
                roads.collect()
            } else {
                commercial_components_view(
                    view,
                    deal.from,
                    deal.to,
                    mil(),
                    claimed,
                    &map_edits.released_tiles,
                )
            };
            let partner_endpoints: Vec<usize> = if anywhere {
                own_endpoints.clone()
            } else {
                let cities = view.cities.iter();
                let theirs = cities.filter(|c| c.owner == partner && !c.razing);
                theirs.filter_map(|c| view.index(c.pos)).collect()
            };
            deals.push(food::ViewerFoodDeal {
                outgoing,
                amount,
                both,
                partner_endpoints,
                fixed: sent_fixed,
            });
        }
        food::viewer_adjustments_from(
            view.turn,
            food::bonus_percent_for_techs(&known_techs),
            &own_sources,
            &own_components,
            &own_endpoints,
            &deals,
        )
    };
    let shared_food_deltas = compute_shared_food(
        &sim_cities,
        &pre_phase_yields,
        &units,
        &claimed_tiles,
        &edits,
    );

    let pre_phase6_live_settlers = live_settlers;
    let pre_phase6_snapshot = (!newly_revealed.is_empty()).then(|| {
        (
            sim_cities.clone(),
            supply.clone(),
            units.clone(),
            aircraft_counts.clone(),
            edits.clone(),
            claimed_tiles.clone(),
        )
    });
    let mut earlier_settler_cities: Vec<CityId> = Vec::new();
    let mut earlier_land_spawners: BTreeSet<CityId> = BTreeSet::new();
    let mut dest_pre_step_units = None;

    for c in &own_cities {
        if c.id > city.id {
            break;
        }
        if c.id == city.id && !newly_revealed.is_empty() {
            dest_pre_step_units = Some(units.clone());
        }
        let empire = SimEmpireContext::for_city(
            view,
            &sim_cities,
            c.id,
            &completed_great_works,
            completed_yam_relay,
            completed_diwan,
            &projected_missions,
        );
        let sim = sim_cities.get_mut(&c.id).expect("own city");
        let Some(d) = c.detail.as_ref() else {
            continue;
        };
        if d.resistance > 0 || sim.is_unannexed_outpost(view) {
            continue;
        }
        let y = pre_phase_yields.get(&c.id).copied().unwrap_or(Yields::ZERO);
        let egypt = matches!(sim.producing, Some(ProductionItem::Building { .. }))
            && faction == Faction::Egypt
            && view.rule_experiments.egypt_construction();
        let gate_open = sim.producing.is_some_and(|item| {
            !egypt
                || !sim_item_invalid(
                    view,
                    sim,
                    &sim.buildings,
                    sim.walls_upgrades,
                    sim.walls_damage,
                    item,
                    faction,
                    &known_techs,
                    &edits,
                    empire,
                    false,
                )
        });
        let food = y.food;
        let shared_food = shared_food_deltas.get(&c.id).copied().unwrap_or(0);
        let harvest = food.saturating_add(shared_food);
        let surplus = (food - data::FOOD_PER_POP * sim.population).max(0);
        let razing = sim.razing;
        let (next_pop, grew) = projected_city_growth(
            c,
            d,
            sim.population,
            sim.food_stored,
            harvest,
            razing,
            egypt,
            gate_open,
            paying_food_tribute,
            decadence_percent,
        );
        sim.population = next_pop;
        if c.occupation_lock.is_none() && (!egypt || (gate_open && surplus > 0)) {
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
                    &mut supply,
                    &edits,
                    empire,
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
                    sim.walls_upgrades,
                    sim.walls_damage,
                    item,
                    faction,
                    &known_techs,
                    &edits,
                    empire,
                    false,
                ) {
                    break;
                }
                let can_divert = sim.can_divert_factory_steel(view, &known_techs);
                supply.release_item(view.rule_experiments, &known_techs, item, can_divert);
                sim.switch_production_for(None, false);
                advance_sim_queue(
                    view,
                    sim,
                    faction,
                    &known_techs,
                    &units,
                    &aircraft_counts,
                    air_cap,
                    &mut supply,
                    &edits,
                    empire,
                );
            }
            // Mirrors `defer_blocked_head`: if the active build is placement-blocked and later items
            // wait in the queue, defer it so a queued item can proceed.
            if let Some(item) = sim.producing
                && !sim.production_queue.is_empty()
                && sim_placement_blocked(view, &units, &aircraft_counts, air_cap, sim, &edits, item)
            {
                let can_divert = sim.can_divert_factory_steel(view, &known_techs);
                supply.release_item(view.rule_experiments, &known_techs, item, can_divert);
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
                    &mut supply,
                    &edits,
                    empire,
                );
            }
            if let Some(producing) = sim.producing
                && !matches!(producing, ProductionItem::Project { .. })
            {
                let opt = d.options.iter().find(|x| x.item == producing);
                // Mirrors `process_city_step` (`crates/core/src/rules/cities.rs:1403-1412`):
                // apply the pre-growth Phase 6 yield snapshot adjusted by road-corridor transfers.
                let base_prod = if egypt {
                    surplus.saturating_mul(2)
                } else {
                    y.production
                };
                let prod = base_prod
                    .saturating_add(corridor_in.get(&c.id).copied().unwrap_or(0))
                    .saturating_sub(corridor_out.get(&c.id).copied().unwrap_or(0))
                    .max(0);
                let is_settler = producing
                    == ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    };
                let is_repair = matches!(
                    producing,
                    ProductionItem::Improvement { improvement, tile }
                        if !edits.improved_tiles.contains_key(&tile)
                            && !edits.cleared_improvements.contains(&tile)
                            && view.tile(tile).is_some_and(|t| {
                                t.improvement
                                    .is_some_and(|imp| imp.pillaged && imp.kind == improvement)
                            })
                );
                let cost = if is_settler {
                    settler_cost(live_settlers, has_military_science)
                } else if has_military_science == initial_has_military_science
                    && sim.walls_upgrades == sim.view.walls_upgrades
                    && let Some(opt) = opt
                {
                    opt.cost
                } else if has_military_science == initial_has_military_science
                    && sim.walls_upgrades == sim.view.walls_upgrades
                    && d.producing == Some(producing)
                    && let Some(cost) = d.production_cost
                {
                    cost
                } else {
                    economy::city_item_production_cost_for(
                        &view.rule_experiments,
                        faction,
                        has_military_science,
                        sim.walls_upgrades,
                        producing,
                        (own_city_count + live_settlers - 1).max(0),
                        is_repair,
                    )
                };
                sim.production_stored =
                    legatum_core::validation::add_stored(sim.production_stored, prod);
                if sim.production_stored >= cost {
                    let had_factory = data::has_building(&sim.buildings, BuildingKind::Factory);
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
                                    if c.id == city.id {
                                        new_aircraft_at_dest.push(alloc_seq);
                                    }
                                    alloc_seq += 1;
                                    true
                                }
                            } else {
                                let spawn_hex = if view.tiles.is_empty() {
                                    opt.is_none_or(|o| !o.no_room).then_some(c.pos)
                                } else {
                                    spawn_tile_view(view, &units, &edits, c.pos, unit)
                                };
                                if let Some(spawn_hex) = spawn_hex {
                                    alloc_seq += 1;
                                    units.push((
                                        None,
                                        view.me,
                                        spawn_hex,
                                        data::unit_stats(unit).military,
                                    ));
                                    if c.id < city.id {
                                        earlier_land_spawners.insert(c.id);
                                    }
                                    if unit == UnitKind::Settler {
                                        sim.population -= 1;
                                        live_settlers += 1;
                                        if c.id < city.id {
                                            earlier_settler_cities.push(c.id);
                                        }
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
                                            &mut supply,
                                            &mut claimed_tiles,
                                            &mut edits,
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
                                sim.walls_upgrades,
                                sim.walls_damage,
                                producing,
                                faction,
                                &known_techs,
                                &edits,
                                empire,
                                false,
                            ) {
                                false
                            } else {
                                sim_apply_improvement(
                                    view,
                                    tile,
                                    improvement,
                                    faction,
                                    &mut supply,
                                    &mut edits,
                                );
                                true
                            }
                        }
                        ProductionItem::Building {
                            building: BuildingKind::UpgradeWalls,
                        } => {
                            if d.walls_blocked {
                                false
                            } else {
                                if sim.walls_upgrades < data::MAX_WALL_UPGRADES {
                                    sim.walls_upgrades += 1;
                                }
                                sim.walls_damage = 0;
                                true
                            }
                        }
                        ProductionItem::Building {
                            building: BuildingKind::Walls | BuildingKind::WallsOfConstantinople,
                        } if d.walls_blocked => false,
                        ProductionItem::Building { building } => {
                            sim.install_building(building);
                            if building == BuildingKind::ImperialDiwan {
                                completed_diwan = true;
                            }
                            true
                        }
                        ProductionItem::Wonder { building, tile } => {
                            sim.install_building(building);
                            edits.new_landmarks.insert(tile);
                            if data::is_great_work(building) {
                                completed_great_works.insert(building);
                            }
                            if building == BuildingKind::YamRelayStation {
                                completed_yam_relay = true;
                            }
                            true
                        }
                        ProductionItem::Project { .. } => false,
                    };
                    if completed {
                        let factory_idle = sim.is_idle_tier(
                            view.rule_experiments,
                            &known_techs,
                            BuildingKind::Factory,
                        );
                        let factory_online = sim.factory_online(view);
                        supply.complete_item(
                            producing,
                            d.resistance > 0,
                            had_factory,
                            factory_idle,
                            factory_online,
                        );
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
                            &mut supply,
                            &edits,
                            empire,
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
                &mut supply,
                &edits,
                empire,
            );
        }
    }

    let finish = |forecast: RazeForecast, pre_supply: Option<&SimSupply>| {
        let failed_checks =
            supply.failed_checks.get() | pre_supply.map_or(0, |s| s.failed_checks.get());
        let passed_checks =
            supply.passed_checks.get() | pre_supply.map_or(0, |s| s.passed_checks.get());
        let lost_sig = (check_aircraft_list && forecast == RazeForecast::Razed).then(|| {
            let mut existing: Vec<UnitId> = aircraft_city
                .iter()
                .filter_map(|(&aid, &cid)| (cid == city.id).then_some(aid))
                .collect();
            existing.sort();
            LostAircraftSig {
                existing,
                new_alloc_seqs: new_aircraft_at_dest.clone(),
            }
        });
        RazePassOutcome {
            forecast,
            lost_sig,
            reconnected_uncertain: supply.reconnected_uncertain.clone(),
            failed_checks,
            passed_checks,
        }
    };

    let base_pop = sim_cities
        .get(&city.id)
        .map_or(city.population, |s| s.population);
    let base_razed = base_pop <= 1;

    // Without newly revealed strategic resources, the masked Phase 6 projection is exact.
    let Some((
        pre_phase6_cities,
        pre_phase6_supply,
        pre_phase6_units,
        pre_phase6_aircraft_counts,
        pre_phase6_edits,
        pre_phase6_claimed_tiles,
    )) = pre_phase6_snapshot
    else {
        return finish(
            if base_razed {
                RazeForecast::Razed
            } else {
                RazeForecast::Survives
            },
            None,
        );
    };

    // Fog-safe hidden-resource uncertainty check (both directions: Survives <-> Razed).
    // When a queued ChooseFreeTechs reveals strategic resources whose hidden deposits are masked
    // in PlayerView, check whether any fog-consistent placement (including reveal-invalidated
    // improvements, hidden tile yield bonuses, supply unlocks, and earlier-city Settler
    // completions) can flip whether this razing city drops from pop 2 to pop 1.
    let Some(dest_pre) = pre_phase6_cities.get(&city.id) else {
        return finish(
            if base_razed {
                RazeForecast::Razed
            } else {
                RazeForecast::Survives
            },
            Some(&pre_phase6_supply),
        );
    };
    let Some(dest_detail) = city.detail.as_ref() else {
        return finish(
            if base_razed {
                RazeForecast::Razed
            } else {
                RazeForecast::Survives
            },
            Some(&pre_phase6_supply),
        );
    };
    // When projecting the lost aircraft list (`check_aircraft_list`), even a guaranteed raze
    // cannot return a concrete `Vec<UnitId>` if `city` has an aircraft anywhere in its effective
    // post-Phase-1 build/queue: a hidden deposit of a newly revealed strategic resource could
    // either change whether that aircraft completes in Phase 6 (even with zero new Production, e.g.
    // under Egypt's Royal Tomb, if banked progress already covers cost after a reveal invalidates
    // an earlier queued improvement) or change whether an earlier city completes a unit in Phase 6
    // (shifting `next_unit_id` and therefore the new aircraft's `UnitId`).
    let aircraft_list_uncertain = |dest_pre: &SimCity<'_>| -> bool {
        if !check_aircraft_list {
            return false;
        }
        dest_pre
            .producing
            .into_iter()
            .chain(dest_pre.production_queue.iter().copied())
            .any(|item| matches!(item, ProductionItem::Unit { unit } if data::is_aircraft(unit)))
    };
    if dest_pre.population <= 1 {
        return finish(
            if aircraft_list_uncertain(dest_pre) {
                RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
            } else {
                RazeForecast::Razed
            },
            Some(&pre_phase6_supply),
        );
    }
    if dest_pre.population != 2
        || city.occupation_lock.is_some()
        || dest_detail.resistance > 0
        || dest_pre.is_unannexed_outpost(view)
    {
        return finish(RazeForecast::Survives, Some(&pre_phase6_supply));
    }

    let settler_item = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let mut min_settlers = pre_phase6_live_settlers;
    let mut max_settlers = pre_phase6_live_settlers;
    let mut earlier_can_spawn_land: BTreeSet<CityId> = BTreeSet::new();
    let mut earlier_must_spawn_land: BTreeSet<CityId> = BTreeSet::new();

    let mut reveal_min_yields: BTreeMap<CityId, Yields> = BTreeMap::new();
    let mut reveal_max_yields: BTreeMap<CityId, Yields> = BTreeMap::new();
    let mut any_food_uncertain = false;
    if !view.tiles.is_empty() {
        for c in &own_cities {
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            let c_pre = &pre_phase6_cities[&c.id];
            if d.resistance > 0 || c_pre.is_unannexed_outpost(view) {
                continue;
            }
            let (min_delta, max_delta) = hidden_tile_yield_bounds(
                view,
                c_pre,
                faction,
                &newly_revealed,
                &known_techs,
                &pre_phase6_edits,
                code_of_laws_claimed.get(&c.id).copied().flatten(),
                &pre_phase6_claimed_tiles,
            );
            let c_inca = pre_phase_inca_upkeep.get(&c.id).copied().unwrap_or(0);
            let c_export = corridor_out.get(&c.id).copied().unwrap_or(0);
            let min_y = sim_city_yields_with_tile_bonus(
                view,
                c_pre,
                c_pre.producing,
                faction,
                &known_techs,
                effective_conversion,
                tomb_stopped,
                c_inca,
                decadence_percent,
                c_export,
                &pre_phase6_edits,
                min_delta,
            );
            let max_y = sim_city_yields_with_tile_bonus(
                view,
                c_pre,
                c_pre.producing,
                faction,
                &known_techs,
                effective_conversion,
                tomb_stopped,
                c_inca,
                decadence_percent,
                0,
                &pre_phase6_edits,
                max_delta,
            );
            if min_y.food != max_y.food {
                any_food_uncertain = true;
            }
            reveal_min_yields.insert(c.id, min_y);
            reveal_max_yields.insert(c.id, max_y);
        }
    }
    let (reveal_shared_min, reveal_shared_max) = if any_food_uncertain {
        (
            compute_shared_food(
                &pre_phase6_cities,
                &reveal_min_yields,
                &pre_phase6_units,
                &pre_phase6_claimed_tiles,
                &pre_phase6_edits,
            ),
            compute_shared_food(
                &pre_phase6_cities,
                &reveal_max_yields,
                &pre_phase6_units,
                &pre_phase6_claimed_tiles,
                &pre_phase6_edits,
            ),
        )
    } else {
        (shared_food_deltas.clone(), shared_food_deltas.clone())
    };

    for c in &own_cities {
        if c.id >= city.id {
            break;
        }
        let Some(d) = c.detail.as_ref() else {
            continue;
        };
        let c_pre = &pre_phase6_cities[&c.id];
        if d.resistance > 0 || c.occupation_lock.is_some() || c_pre.is_unannexed_outpost(view) {
            continue;
        }
        let c_egypt = matches!(c_pre.producing, Some(ProductionItem::Building { .. }))
            && faction == Faction::Egypt
            && view.rule_experiments.egypt_construction();
        let c_empire = SimEmpireContext::for_city(
            view,
            &pre_phase6_cities,
            c.id,
            &pre_phase6_completed_great_works,
            pre_phase6_completed_yam_relay,
            pre_phase6_completed_diwan,
            &projected_missions,
        );
        let c_gate_open = c_pre.producing.is_some_and(|item| {
            !c_egypt
                || !sim_item_invalid(
                    view,
                    c_pre,
                    &c_pre.buildings,
                    c_pre.walls_upgrades,
                    c_pre.walls_damage,
                    item,
                    faction,
                    &known_techs,
                    &pre_phase6_edits,
                    c_empire,
                    false,
                )
        });
        let c_razing = c_pre.razing;

        let c_adj_uncertain = own_cities.iter().any(|o| {
            o.id < c.id
                && o.pos.distance(c.pos) <= 2
                && (earlier_can_spawn_land.contains(&o.id)
                    != earlier_must_spawn_land.contains(&o.id)
                    || earlier_can_spawn_land.contains(&o.id)
                        != earlier_land_spawners.contains(&o.id))
        });

        if view.tiles.is_empty() {
            let c_reachable = city_reveal_reachable_builds(
                view,
                c_pre,
                (c_pre.population, c_pre.population),
                faction,
                &newly_revealed,
                &known_techs,
                &pre_phase6_supply,
                orders,
                &pre_phase6_units,
                &pre_phase6_aircraft_counts,
                air_cap,
                &pre_phase6_edits,
                c_empire,
                c_adj_uncertain,
            );
            if c_reachable.items.iter().any(|&(it, _)| it == settler_item) {
                max_settlers += 1;
            }
            if earlier_settler_cities.contains(&c.id)
                && !c_reachable.can_be_idle
                && !c_reachable.items.is_empty()
                && c_reachable.items.iter().all(|&(it, _)| it == settler_item)
                && !c_adj_uncertain
            {
                min_settlers += 1;
            }
            if c_reachable.items.iter().any(
                |&(it, _)| matches!(it, ProductionItem::Unit { unit } if !data::is_aircraft(unit)),
            ) {
                earlier_can_spawn_land.insert(c.id);
            }
            continue;
        }

        let c_export = corridor_out.get(&c.id).copied().unwrap_or(0);
        let c_import = corridor_in.get(&c.id).copied().unwrap_or(0);
        let min_y = reveal_min_yields
            .get(&c.id)
            .copied()
            .unwrap_or(Yields::ZERO);
        let max_y = reveal_max_yields
            .get(&c.id)
            .copied()
            .unwrap_or(Yields::ZERO);
        let base_shared = shared_food_deltas.get(&c.id).copied().unwrap_or(0);
        let lo_shared = reveal_shared_min
            .get(&c.id)
            .copied()
            .unwrap_or(0)
            .min(base_shared);
        let hi_shared = reveal_shared_max
            .get(&c.id)
            .copied()
            .unwrap_or(0)
            .max(base_shared);
        let harvest_min =
            if any_food_uncertain && min_y.food < data::FOOD_PER_POP * c_pre.population {
                min_y.food.saturating_add(lo_shared.min(0))
            } else {
                min_y.food.saturating_add(lo_shared)
            };
        let harvest_max = max_y.food.saturating_add(hi_shared);
        let (pop_min, _) = projected_city_growth(
            c,
            d,
            c_pre.population,
            c_pre.food_stored,
            harvest_min,
            c_razing,
            c_egypt,
            c_gate_open,
            paying_food_tribute,
            decadence_percent,
        );
        let (pop_max, _) = projected_city_growth(
            c,
            d,
            c_pre.population,
            c_pre.food_stored,
            harvest_max,
            c_razing,
            c_egypt,
            c_gate_open,
            paying_food_tribute,
            decadence_percent,
        );
        let min_surplus = (min_y.food - data::FOOD_PER_POP * c_pre.population).max(0);
        let max_surplus = (max_y.food - data::FOOD_PER_POP * c_pre.population).max(0);
        if c_egypt && c_gate_open && max_surplus <= 0 {
            continue;
        }
        let min_base_prod = if c_egypt && c_gate_open {
            min_surplus.saturating_mul(2)
        } else {
            min_y.production
        };
        let max_base_prod = if c_egypt && c_gate_open {
            max_surplus.saturating_mul(2)
        } else {
            max_y.production
        };
        let min_prod = min_base_prod.saturating_sub(c_export).max(0);
        let max_prod = max_base_prod.saturating_add(c_import);
        let c_reachable = city_reveal_reachable_builds(
            view,
            c_pre,
            (pop_min, pop_max),
            faction,
            &newly_revealed,
            &known_techs,
            &pre_phase6_supply,
            orders,
            &pre_phase6_units,
            &pre_phase6_aircraft_counts,
            air_cap,
            &pre_phase6_edits,
            c_empire,
            c_adj_uncertain,
        );

        let settler_blocked = sim_placement_blocked(
            view,
            &pre_phase6_units,
            &pre_phase6_aircraft_counts,
            air_cap,
            c_pre,
            &pre_phase6_edits,
            settler_item,
        );
        let max_s_cost = settler_cost(max_settlers, has_military_science);
        let min_s_cost = settler_cost(min_settlers, has_military_science);
        let can_complete_settler = pop_max >= data::SETTLER_MIN_POP
            && (!settler_blocked || c_adj_uncertain)
            && c_reachable.items.iter().any(|&(it, avail)| {
                it == settler_item
                    && legatum_core::validation::add_stored(avail, max_prod) >= max_s_cost
            });
        let must_complete_settler = !(c_egypt && c_gate_open && min_surplus <= 0)
            && pop_min >= data::SETTLER_MIN_POP
            && !settler_blocked
            && !c_adj_uncertain
            && !c_reachable.can_be_idle
            && !c_reachable.items.is_empty()
            && c_reachable.items.iter().all(|&(it, avail)| {
                it == settler_item
                    && legatum_core::validation::add_stored(avail, min_prod) >= min_s_cost
            });

        let item_cost_bounds = |item: ProductionItem| -> (i32, i32) {
            if item == settler_item {
                (min_s_cost, max_s_cost)
            } else {
                let c_lo = economy::production_cost_for(
                    &view.rule_experiments,
                    faction,
                    has_military_science,
                    item,
                    (own_city_count + min_settlers - 1).max(0),
                    false,
                );
                let c_hi = economy::production_cost_for(
                    &view.rule_experiments,
                    faction,
                    has_military_science,
                    item,
                    (own_city_count + max_settlers - 1).max(0),
                    false,
                );
                (c_lo, c_hi)
            }
        };
        let can_spawn_land = c_reachable.items.iter().any(|&(it, avail)| {
            let ProductionItem::Unit { unit } = it else {
                return false;
            };
            if data::is_aircraft(unit) {
                return false;
            }
            if economy::consumes_population_for(&view.rule_experiments, faction, it)
                && pop_max < data::SETTLER_MIN_POP
            {
                return false;
            }
            let (c_lo, _) = item_cost_bounds(it);
            let blocked = sim_placement_blocked(
                view,
                &pre_phase6_units,
                &pre_phase6_aircraft_counts,
                air_cap,
                c_pre,
                &pre_phase6_edits,
                it,
            );
            (!blocked || c_adj_uncertain)
                && legatum_core::validation::add_stored(avail, max_prod) >= c_lo
        });
        let must_spawn_land = !(c_egypt && c_gate_open && min_surplus <= 0)
            && !c_adj_uncertain
            && !c_reachable.can_be_idle
            && !c_reachable.items.is_empty()
            && c_reachable.items.iter().all(|&(it, avail)| {
                let ProductionItem::Unit { unit } = it else {
                    return false;
                };
                if data::is_aircraft(unit) {
                    return false;
                }
                if economy::consumes_population_for(&view.rule_experiments, faction, it)
                    && pop_min < data::SETTLER_MIN_POP
                {
                    return false;
                }
                let (_, c_hi) = item_cost_bounds(it);
                !sim_placement_blocked(
                    view,
                    &pre_phase6_units,
                    &pre_phase6_aircraft_counts,
                    air_cap,
                    c_pre,
                    &pre_phase6_edits,
                    it,
                ) && legatum_core::validation::add_stored(avail, min_prod) >= c_hi
            });

        if can_complete_settler {
            max_settlers += 1;
        }
        if must_complete_settler {
            min_settlers += 1;
        }
        if can_spawn_land {
            earlier_can_spawn_land.insert(c.id);
        }
        if must_spawn_land {
            earlier_must_spawn_land.insert(c.id);
        }
    }

    let dest_units = dest_pre_step_units.as_deref().unwrap_or(&pre_phase6_units);
    let extra_adj_spawners = own_cities
        .iter()
        .filter(|o| {
            o.id < city.id
                && o.pos.distance(city.pos) <= 2
                && !earlier_land_spawners.contains(&o.id)
                && earlier_can_spawn_land.contains(&o.id)
        })
        .count();
    let dest_adj_could_remove_blocker = own_cities.iter().any(|o| {
        o.id < city.id
            && o.pos.distance(city.pos) <= 2
            && earlier_land_spawners.contains(&o.id)
            && !earlier_must_spawn_land.contains(&o.id)
    });
    let dest_adj_could_add_blocker = extra_adj_spawners > 0
        && (view.tiles.is_empty()
            || count_spawn_tiles_view(
                view,
                dest_units,
                &pre_phase6_edits,
                city.pos,
                UnitKind::Settler,
            ) <= extra_adj_spawners);
    let dest_adj_uncertain = dest_adj_could_add_blocker || dest_adj_could_remove_blocker;

    let dest_empire = SimEmpireContext::for_city(
        view,
        &pre_phase6_cities,
        city.id,
        &pre_phase6_completed_great_works,
        pre_phase6_completed_yam_relay,
        pre_phase6_completed_diwan,
        &projected_missions,
    );
    let dest_reachable = city_reveal_reachable_builds(
        view,
        dest_pre,
        (2, 2),
        faction,
        &newly_revealed,
        &known_techs,
        &pre_phase6_supply,
        orders,
        dest_units,
        &pre_phase6_aircraft_counts,
        air_cap,
        &pre_phase6_edits,
        dest_empire,
        dest_adj_uncertain,
    );

    if view.tiles.is_empty() {
        if !base_razed {
            return finish(
                if dest_reachable.items.iter().any(|&(it, _)| {
                    economy::consumes_population_for(&view.rule_experiments, faction, it)
                }) {
                    RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
                } else {
                    RazeForecast::Survives
                },
                Some(&pre_phase6_supply),
            );
        }
        let has_non_pop = dest_reachable
            .items
            .iter()
            .any(|&(it, _)| !economy::consumes_population_for(&view.rule_experiments, faction, it));
        let settler_cost_could_rise = dest_reachable
            .items
            .iter()
            .any(|&(it, _)| it == settler_item)
            && max_settlers > pre_phase6_live_settlers + earlier_settler_cities.len() as i32;
        return finish(
            if dest_reachable.can_be_idle
                || has_non_pop
                || dest_adj_could_add_blocker
                || settler_cost_could_rise
                || aircraft_list_uncertain(dest_pre)
            {
                RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
            } else {
                RazeForecast::Razed
            },
            Some(&pre_phase6_supply),
        );
    }

    let (dest_min_delta, dest_max_delta) = hidden_tile_yield_bounds(
        view,
        dest_pre,
        faction,
        &newly_revealed,
        &known_techs,
        &pre_phase6_edits,
        code_of_laws_claimed.get(&city.id).copied().flatten(),
        &pre_phase6_claimed_tiles,
    );
    let dest_inca_upkeep = pre_phase_inca_upkeep.get(&city.id).copied().unwrap_or(0);
    let dest_export = corridor_out.get(&city.id).copied().unwrap_or(0);
    let dest_import = corridor_in.get(&city.id).copied().unwrap_or(0);
    let min_dest_prod = sim_city_yields_with_tile_bonus(
        view,
        dest_pre,
        dest_pre.producing,
        faction,
        &known_techs,
        effective_conversion,
        tomb_stopped,
        dest_inca_upkeep,
        decadence_percent,
        dest_export,
        &pre_phase6_edits,
        dest_min_delta,
    )
    .production
    .saturating_sub(dest_export)
    .max(0);
    let max_dest_prod = sim_city_yields_with_tile_bonus(
        view,
        dest_pre,
        dest_pre.producing,
        faction,
        &known_techs,
        effective_conversion,
        tomb_stopped,
        dest_inca_upkeep,
        decadence_percent,
        0,
        &pre_phase6_edits,
        dest_max_delta,
    )
    .production
    .saturating_add(dest_import);

    let cost_for_dest = |item: ProductionItem, settlers: i32| {
        if item == settler_item {
            settler_cost(settlers, has_military_science)
        } else {
            economy::production_cost_for(
                &view.rule_experiments,
                faction,
                has_military_science,
                item,
                (own_city_count + settlers - 1).max(0),
                false,
            )
        }
    };

    let final_forecast = if !base_razed {
        let mut uncertain = false;
        for &(cand_item, avail_stored) in &dest_reachable.items {
            if !economy::consumes_population_for(&view.rule_experiments, faction, cand_item) {
                continue;
            }
            if sim_placement_blocked(
                view,
                dest_units,
                &pre_phase6_aircraft_counts,
                air_cap,
                dest_pre,
                &pre_phase6_edits,
                cand_item,
            ) && !dest_adj_could_remove_blocker
            {
                continue;
            }
            let min_cost = cost_for_dest(cand_item, min_settlers);
            if legatum_core::validation::add_stored(avail_stored, max_dest_prod) >= min_cost {
                uncertain = true;
                break;
            }
        }
        if uncertain {
            RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
        } else {
            RazeForecast::Survives
        }
    } else if dest_reachable.can_be_idle || dest_adj_could_add_blocker {
        RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
    } else {
        let mut uncertain = false;
        for &(cand_item, avail_stored) in &dest_reachable.items {
            if !economy::consumes_population_for(&view.rule_experiments, faction, cand_item) {
                uncertain = true;
                break;
            }
            let max_cost = cost_for_dest(cand_item, max_settlers);
            if legatum_core::validation::add_stored(avail_stored, min_dest_prod) < max_cost {
                uncertain = true;
                break;
            }
        }
        if uncertain || aircraft_list_uncertain(dest_pre) {
            RazeForecast::Uncertain(RazeUncertainty::FreeTechReveal)
        } else {
            RazeForecast::Razed
        }
    };
    finish(final_forecast, Some(&pre_phase6_supply))
}

/// Fast-path check for whether `orders` contains an order that can make a prospective raze
/// forecast uncertain without exposing hidden map state:
/// - `Action::ChooseFreeTechs`: can reveal fog-masked strategic deposits on own tiles.
/// - `Order::SetCityDisposition { disposition: CityDispositionChoice::Annex, .. }` or
///   `Order::Raze { razing: false, .. }`: can restore a commercial road endpoint and resume a
///   previously suspended incoming strategic resource lease whose supplier capacity is hidden.
pub fn orders_may_make_raze_uncertain(orders: &[Order]) -> bool {
    orders.iter().any(|o| {
        matches!(
            o,
            Order::Action {
                action: Action::ChooseFreeTechs { .. }
            } | Order::SetCityDisposition {
                disposition: CityDispositionChoice::Annex,
                ..
            } | Order::Raze { razing: false, .. }
        )
    })
}

/// TS `isRazingFinalTurn` (`app/src/razeLosses.ts`): whether `city` is projected to be destroyed
/// by razing at the end of this turn, respecting queued `Order::Raze` start/stop orders,
/// population-consuming purchases, queued rebases, and Phase 6 production.
pub(crate) fn is_razing_final_turn(view: &PlayerView, city: &CityView, orders: &[Order]) -> bool {
    matches!(
        raze_forecast_with_rebase(view, city, orders, None),
        RazeForecast::Razed
    )
}

/// Whether the aircraft destroyed by prospectively razing `city` this turn cannot be settled from
/// `view` without disclosing hidden strategic deposits (revealed by `ChooseFreeTechs`) or hidden
/// supplier capacity on a reconnected suspended strategic resource lease.
///
/// Mirrors `legatum_core::rules::cities::projected_raze_lost_aircraft`'s prospective
/// `Order::Raze { city, razing: true }` and reuses `raze_forecast_with_rebase` so player-facing
/// raze-loss previews never leak fog-masked resources or deposits.
pub fn prospective_raze_is_uncertain(view: &PlayerView, orders: &[Order], city: CityId) -> bool {
    if !orders_may_make_raze_uncertain(orders) {
        return false;
    }
    let Some(c) = view
        .cities
        .iter()
        .find(|c| c.id == city && c.owner == view.me)
    else {
        return false;
    };
    let Some(detail) = c.detail.as_ref() else {
        return false;
    };
    if !c.razing && (!detail.captured || detail.raze_blocker.is_some()) {
        return false;
    }
    let mut prospective: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::Raze { city: cid, .. } if *cid == city))
        .cloned()
        .collect();
    prospective.push(Order::Raze { city, razing: true });
    matches!(
        raze_forecast_internal(view, c, &prospective, None, true),
        RazeForecast::Uncertain(_)
    )
}

/// Queued conquest disposition choice for `city`, if any (TS `pendingDispositionOrder`).
pub(crate) fn pending_disposition(orders: &[Order], city: CityId) -> Option<CityDispositionChoice> {
    orders.iter().rev().find_map(|o| match *o {
        Order::SetCityDisposition {
            city: id,
            disposition,
        } if id == city => Some(disposition),
        _ => None,
    })
}

/// True when `city` is an unannexed outpost (`Pending` or `Occupied`), which cannot build or automate.
pub(crate) fn is_unannexed_outpost(d: &CityDetail) -> bool {
    matches!(
        d.disposition,
        CityDisposition::Pending | CityDisposition::Occupied
    )
}

/// True when `city` has no unanswered `Pending` conquest disposition (TS `hasAnsweredDisposition`).
pub(crate) fn has_answered_disposition(city: &CityView, orders: &[Order]) -> bool {
    let Some(d) = city.detail.as_deref() else {
        return true;
    };
    if d.disposition != CityDisposition::Pending {
        return true;
    }
    if pending_disposition(orders, city.id).is_some() {
        return true;
    }
    orders
        .iter()
        .any(|o| matches!(*o, Order::Raze { city: id, razing } if id == city.id && razing))
}

fn effective_disposition(city: &CityView, orders: &[Order]) -> CityDisposition {
    if let Some(choice) = pending_disposition(orders, city.id) {
        return if choice == CityDispositionChoice::Occupy {
            CityDisposition::Occupied
        } else {
            CityDisposition::Annexed
        };
    }
    city.detail
        .as_deref()
        .map_or(CityDisposition::Annexed, |d| d.disposition)
}

fn effective_province_seat(city: &CityView, orders: &[Order]) -> bool {
    orders
        .iter()
        .rev()
        .find_map(|o| match *o {
            Order::SetProvinceSeat { city: id, active } if id == city.id => Some(active),
            _ => None,
        })
        .unwrap_or_else(|| city.detail.as_deref().is_some_and(|d| d.province_seat))
}

fn effective_province_override(city: &CityView, orders: &[Order]) -> bool {
    orders
        .iter()
        .rev()
        .find_map(|o| match *o {
            Order::SetCityProvinceOverride { city: id, manual } if id == city.id => Some(manual),
            _ => None,
        })
        .unwrap_or_else(|| {
            city.detail
                .as_deref()
                .is_some_and(|d| d.province_manual_override)
        })
}

fn effective_province_programme(
    seat: CityId,
    view: &PlayerView,
    orders: &[Order],
) -> ProvinceProgramme {
    orders
        .iter()
        .rev()
        .find_map(|o| match *o {
            Order::SetProvinceProgramme {
                seat: id,
                programme,
            } if id == seat => Some(programme),
            _ => None,
        })
        .or_else(|| {
            view.provinces
                .iter()
                .find(|p| p.seat == seat)
                .map(|p| p.programme)
        })
        .unwrap_or(ProvinceProgramme::Develop)
}

/// True when `city` is an Annexed member of a Province operating in abstracted Option B2 mode
/// (not manually overridden, Seat not retiring; TS `isProvinceManagedMember`).
pub(crate) fn is_province_managed_member(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
) -> bool {
    if city.owner == view.me && city.detail.as_ref().is_some_and(|d| d.colony) {
        return true;
    }
    if !view.rule_experiments.provinces || city.owner != view.me {
        return false;
    }
    let Some(d) = city.detail.as_deref() else {
        return false;
    };
    if effective_disposition(city, orders) != CityDisposition::Annexed {
        return false;
    }
    if effective_province_seat(city, orders) {
        return false;
    }
    let Some(seat_id) = d.province_of else {
        return false;
    };
    let seat_retiring = orders.iter().rev().find_map(|o| match *o {
        Order::SetProvinceSeat { city: id, active } if id == seat_id => Some(!active),
        _ => None,
    });
    if seat_retiring == Some(true) {
        return false;
    }
    !effective_province_override(city, orders)
}

/// True when core's provincial scheduler has a legal paid build ready for this idle member city
/// under its Seat's active programme and no explicit production order overrides it this turn
/// (TS `provinceWillScheduleBuild`).
pub(crate) fn province_will_schedule_build(
    view: &PlayerView,
    city: &CityView,
    orders: &[Order],
) -> bool {
    if city.owner == view.me && city.detail.as_ref().is_some_and(|d| d.colony) {
        return true;
    }
    if !is_province_managed_member(view, city, orders) {
        return false;
    }
    if orders.iter().any(|o| is_production_order(o, city.id)) {
        return false;
    }
    let Some(d) = city.detail.as_deref() else {
        return false;
    };
    let Some(seat_id) = d.province_of else {
        return false;
    };
    let programme = effective_province_programme(seat_id, view, orders);
    d.province_scheduled_programmes.contains(&programme)
}

/// The native subset of TS `pendingDecisions`: offers and calls to arms to answer, pending conquest
/// dispositions, free technologies to choose, units' promotions to choose, units needing orders,
/// idle cities and an empty research queue with no goal to fill it, in the TS order (offers first; on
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
    let mut disposition_cities: Vec<&CityView> = if view.rule_experiments.provinces {
        view.cities
            .iter()
            .filter(|c| {
                c.owner == view.me
                    && c.detail
                        .as_deref()
                        .is_some_and(|d| d.disposition == CityDisposition::Pending)
                    && !has_answered_disposition(c, orders)
            })
            .collect()
    } else {
        Vec::new()
    };
    disposition_cities.sort_by_key(|c| c.id);
    let disposition_decisions: Vec<Decision> = disposition_cities
        .into_iter()
        .map(|c| Decision::City {
            id: c.id,
            label: format!("Decide conquered city: {} (Annex, Occupy, or Raze)", c.name),
        })
        .collect();
    // While Egypt works on the Royal Tomb no city builds, so none asks for a build.
    let tomb = crate::empire_lists::tomb_on(view, orders);
    let mut cities: Vec<&legatum_core::view::CityView> = view
        .cities
        .iter()
        .filter(|c| {
            !tomb
                && c.owner == view.me
                && c.occupation_lock.is_none()
                && !province_will_schedule_build(view, c, orders)
                && !is_razing_final_turn(view, c, orders)
                && c.detail.as_ref().is_some_and(|d| {
                    !is_unannexed_outpost(d)
                        && !automated(view, c.id, orders)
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
    out.extend(disposition_decisions);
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

    #[test]
    fn air_upgrade_forecast_reserves_silicon_away_from_factory() {
        let mut state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        state.setup.industry = true;
        state.setup.rule_experiments.industry = true;
        let me = PlayerId(0);
        state.player_mut(me).techs.extend(TechId::ALL);
        let base = city(&mut state, 0, hex(2, 2));
        let industrial = city(&mut state, 0, hex(7, 4));
        city(&mut state, 1, hex(10, 8));
        economy::install_building(
            state.cities.get_mut(&industrial).unwrap(),
            BuildingKind::Factory,
        );
        for (x, r) in [
            (6, Resource::Iron),
            (7, Resource::Oil),
            (8, Resource::Silicon),
        ] {
            let t = state.map.get_mut(hex(x, 3)).unwrap();
            t.owner = Some(me);
            t.city = Some(industrial);
            t.resource = Some(r);
            t.improved = true;
        }
        legatum_core::rules::air::base_new(&mut state, base, UnitKind::JetBomber);
        resources::update_supply(&mut state, &mut Vec::new());
        let view = view_of(state, 0);
        let mut supply = SimSupply::from_view(&view, None, false);
        let silicon = Resource::Silicon as usize;
        let before = supply.spare[silicon];
        assert!(supply.project_air_upgrade(
            &view,
            view.aircraft[0].id,
            UnitKind::JetBomber,
            UnitKind::StealthBomber
        ));
        assert_eq!(supply.spare[silicon], before - 1);
    }

    /// The forecast moves one unit's Siege Iron to another exactly as the core does: list order
    /// decides, and a refused removal credits nothing.
    #[test]
    fn removed_siege_iron_goes_to_the_next_unit_in_list_order() {
        use crate::tests::unit;
        let mut state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        let me = PlayerId(0);
        let home = hex(4, 4);
        let c = city(&mut state, 0, home);
        let near = home.neighbors();
        for h in near {
            let t = state.map.get_mut(h).unwrap();
            t.owner = Some(me);
            t.city = Some(c);
        }
        state.map.get_mut(near[0]).unwrap().resource = Some(Resource::Iron);
        state
            .player_mut(me)
            .techs
            .extend([TechId::Mathematics, TechId::IronWorking]);
        let a = unit(&mut state, 0, UnitKind::Spearman, near[1]);
        let b = unit(&mut state, 0, UnitKind::Spearman, near[2]);
        // Fill the rest of the supply with Siege, so none is spare.
        state.units.get_mut(&a).unwrap().siege = true;
        while resources::spare(&state, me, Resource::Iron, None) > 0 {
            let id = unit(&mut state, 0, UnitKind::Spearman, near[3]);
            state.units.get_mut(&id).unwrap().siege = true;
        }
        let run = |state: &legatum_core::GameState, orders: &[Order]| {
            let view = view_of(state.clone(), 0);
            let mut supply = SimSupply::from_view(&view, None, false);
            let result = project_pre_city_unit_orders(
                &view,
                orders,
                Faction::Switzerland,
                &state.player(me).techs,
                &mut BTreeSet::new(),
                &mut supply,
            );
            let refused = legatum_core::rules::validate_orders(state, me, orders).len();
            (
                supply.spare[Resource::Iron as usize],
                result.upgraded_units,
                refused,
            )
        };
        let (remove, equip) = (
            Order::RemoveSiege { unit: a },
            Order::UpgradeSiege { unit: b },
        );
        let spearman = |siege| (UnitKind::Spearman, siege);

        let (spare, units, refused) = run(&state, &[remove.clone(), equip.clone()]);
        assert_eq!((spare, refused), (0, 0), "B took the Iron A gave back");
        assert_eq!(
            units,
            BTreeMap::from([(a, spearman(false)), (b, spearman(true))])
        );

        let (spare, units, refused) = run(&state, &[equip, remove.clone()]);
        assert_eq!((spare, refused), (1, 1), "B asked before the Iron was back");
        assert_eq!(units, BTreeMap::from([(a, spearman(false))]));

        state.units.get_mut(&a).unwrap().pos = hex(9, 9);
        let (spare, units, refused) = run(&state, &[remove]);
        assert_eq!((spare, refused), (0, 1), "Siege stays on outside own land");
        assert!(units.is_empty());
    }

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

    /// Under Provinces Beta (#3351, #3369), an unanswered `Pending` conquest emits a conquest
    /// disposition prompt (`Decide conquered city: ...`) rather than a production prompt, and
    /// unannexed outposts (`Pending` or `Occupied`) never emit a `Choose what ... builds` prompt
    /// — including when `Annex` is queued this turn (matching TS `idleCitiesNeedingProduction`
    /// in `app/src/ui/forecastWarnings.ts` where `isUnannexedOutpost` checks `detail.disposition`).
    #[test]
    fn pending_decisions_respects_provinces_conquest_disposition() {
        let mut state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        state.setup.rule_experiments.provinces = true;
        let _home = city(&mut state, 0, hex(2, 2));
        let outpost = city(&mut state, 0, hex(6, 2));
        {
            let c = state.cities.get_mut(&outpost).unwrap();
            c.founder = PlayerId(1);
            c.is_capital = false;
            c.original_capital = false;
            c.population = 1;
            c.resistance = 0;
            c.disposition = CityDisposition::Pending;
            c.producing = None;
            c.production_queue.clear();
        }
        let mut view = view_of(state, 0);
        let has_disposition_prompt = |v: &PlayerView, orders: &[Order]| {
            pending_decisions(v, orders).iter().any(|d| {
                matches!(
                    d,
                    Decision::City { id, label }
                        if *id == outpost && label.starts_with("Decide conquered city:")
                )
            })
        };
        let has_build_prompt = |v: &PlayerView, orders: &[Order]| {
            pending_decisions(v, orders).iter().any(|d| {
                matches!(
                    d,
                    Decision::City { id, label }
                        if *id == outpost && label.starts_with("Choose what ")
                )
            })
        };

        // Unanswered Pending emits the conquest disposition prompt, NOT a build prompt.
        assert!(has_disposition_prompt(&view, &[]));
        assert!(!has_build_prompt(&view, &[]));

        // Answering with Occupy, Raze, or Annex clears the disposition prompt; none of them emit
        // a build prompt on the same turn because `detail.disposition` is still `Pending`
        // (matching `app/src/ui/forecastWarnings.ts::idleCitiesNeedingProduction`).
        for disposition in [
            CityDispositionChoice::Occupy,
            CityDispositionChoice::Raze,
            CityDispositionChoice::Annex,
        ] {
            let orders = [Order::SetCityDisposition {
                city: outpost,
                disposition,
            }];
            assert!(!has_disposition_prompt(&view, &orders), "{disposition:?}");
            assert!(!has_build_prompt(&view, &orders), "{disposition:?}");
        }

        // Occupied outpost emits neither prompt (with or without queued Annex).
        view.cities
            .iter_mut()
            .find(|c| c.id == outpost)
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .disposition = CityDisposition::Occupied;
        assert!(!has_disposition_prompt(&view, &[]));
        assert!(!has_build_prompt(&view, &[]));
        assert!(!has_build_prompt(
            &view,
            &[Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            }]
        ));

        // Once Annexed, an idle city asks for production unless on its final raze turn.
        view.cities
            .iter_mut()
            .find(|c| c.id == outpost)
            .unwrap()
            .detail
            .as_mut()
            .unwrap()
            .disposition = CityDisposition::Annexed;
        assert!(!has_disposition_prompt(&view, &[]));
        assert!(has_build_prompt(&view, &[]));
        assert!(!has_build_prompt(
            &view,
            &[Order::Raze {
                city: outpost,
                razing: true,
            }]
        ));
    }

    /// Under Strategic Industry (#3384), converting a working Factory to a Haber–Bosch Plant
    /// (via `SetProduction` or `BuyItem`) immediately diverts its Steel so a later `SetProduction`
    /// for a `Machines`-using unit (Tank) is blocked, leaving a razing city on its completing
    /// Settler — matching `projected_raze_lost_aircraft` and `resolve_turn`.
    #[test]
    fn haber_bosch_steel_diversion_and_synthetic_niter_match_core_raze_forecast() {
        use legatum_core::state::Aircraft;
        use legatum_core::{player_view, resolve_turn};

        let p0 = PlayerId(0);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let tank = ProductionItem::Unit {
            unit: UnitKind::Tank,
        };
        let works = ProductionItem::Building {
            building: BuildingKind::FertilizerWorks,
        };

        // --- Part 1: Haber–Bosch Steel diversion blocks switching dest off Settler to Tank ---
        let build_steel_case = || {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Germany, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            s.setup.rule_experiments.industry = true;
            s.player_mut(p0).techs.extend(TechId::ALL);
            s.player_mut(p0).techs.remove(&TechId::FusionPower);
            s.player_mut(p0).gold = 5000;

            let _enemy = city(&mut s, 1, hex(10, 8));
            let factory_city = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // Give factory_city Iron, Coal, Oil (0 Niter) and a working Factory.
            let [iron_h, coal_h, oil_h, ..] = s.cities[&factory_city].pos.neighbors();
            for (h, r) in [
                (iron_h, Resource::Iron),
                (coal_h, Resource::Coal),
                (oil_h, Resource::Oil),
            ] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(factory_city);
                t.resource = Some(r);
                t.improved = true;
            }
            economy::install_building(
                s.cities.get_mut(&factory_city).unwrap(),
                BuildingKind::Factory,
            );

            // Give dest a working Factory too? No — only factory_city has a Factory so total
            // Steel supply is 1. Give dest a Factory? If dest needs a Factory to build Tank,
            // give BOTH cities a Factory (2 Steel, 2 Oil) and place 1 existing Tank (1 Machines
            // used -> 1 spare Steel). Then diverting factory_city's Steel leaves 0 spare Steel!
            let [iron2, coal2, oil2, ..] = s.cities[&dest].pos.neighbors();
            for (h, r) in [
                (iron2, Resource::Iron),
                (coal2, Resource::Coal),
                (oil2, Resource::Oil),
            ] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(dest);
                t.resource = Some(r);
                t.improved = true;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.razing = true;
                d.population = 2;
                economy::install_building(d, BuildingKind::Factory);
                d.producing = Some(settler);
            }
            // One existing Fighter consumes 1 of the 2 Machines slots, leaving exactly 1 spare Steel.
            let plane = UnitId(s.next_unit_id);
            s.next_unit_id += 1;
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: dest,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            resources::update_supply(&mut s, &mut Vec::new());
            let cost = economy::city_production_cost(&s, &s.cities[&dest], settler);
            s.cities.get_mut(&dest).unwrap().production_stored = cost - 1;
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::validation::check_state(&s)
                .expect("Steel diversion fixture must satisfy check_state");
            (s, factory_city, dest, plane)
        };

        for (label, orders_for) in [
            (
                "no plant conversion -> Tank switch succeeds -> survives",
                false,
            ),
            (
                "SetProduction(HaberBoschPlant) diverts Steel -> Tank blocked -> razed",
                true,
            ),
        ] {
            let (s, factory_city, dest, plane) = build_steel_case();
            let mut orders = Vec::new();
            if orders_for {
                orders.push(Order::SetProduction {
                    city: factory_city,
                    item: industry::PLANT,
                });
            }
            orders.push(Order::SetProduction {
                city: dest,
                item: tank,
            });
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            let client_razed = is_razing_final_turn(&view, dest_view, &orders);
            let core_lost =
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders);
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders.clone())]));
            let actually_razed = !after.cities.contains_key(&dest);
            assert_eq!(client_razed, orders_for, "{label}");
            assert_eq!(client_razed, !core_lost.is_empty(), "{label}");
            assert_eq!(client_razed, actually_razed, "{label}");
            if orders_for {
                assert_eq!(core_lost, vec![plane], "{label}");
            }
        }

        // Buying HaberBoschPlant in factory_city also diverts Steel and blocks Tank in dest.
        {
            let (s, factory_city, dest, plane) = build_steel_case();
            let orders = vec![
                Order::BuyItem {
                    city: factory_city,
                    item: industry::PLANT,
                },
                Order::SetProduction {
                    city: dest,
                    item: tank,
                },
            ];
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(is_razing_final_turn(&view, dest_view, &orders));
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders),
                vec![plane]
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(!after.cities.contains_key(&dest));
        }

        // --- Part 2: Buying HaberBoschPlant supplies synthetic Niter -> BuyItem(FertilizerWorks)
        // in an earlier pop-1 city adds +2 Food per worked Farm, making it grow to pop 2 and
        // complete its Settler, which raises the razing destination's Settler cost so it survives ---
        let build_fertilizer_case = || {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Germany, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            s.setup.rule_experiments.industry = true;
            s.player_mut(p0).techs.extend(TechId::ALL);
            s.player_mut(p0).techs.remove(&TechId::FusionPower);
            s.player_mut(p0).gold = 5000;

            let _enemy = city(&mut s, 1, hex(10, 8));
            let earlier = city(&mut s, 0, hex(2, 2));
            let factory_city = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let [iron_h, coal_h, oil_h, ..] = s.cities[&factory_city].pos.neighbors();
            for (h, r) in [
                (iron_h, Resource::Iron),
                (coal_h, Resource::Coal),
                (oil_h, Resource::Oil),
            ] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(factory_city);
                t.resource = Some(r);
                t.improved = true;
            }
            economy::install_building(
                s.cities.get_mut(&factory_city).unwrap(),
                BuildingKind::Factory,
            );
            let [iron2, coal2, ..] = s.cities[&dest].pos.neighbors();
            for (h, r) in [(iron2, Resource::Iron), (coal2, Resource::Coal)] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(dest);
                t.resource = Some(r);
                t.improved = true;
            }
            economy::install_building(s.cities.get_mut(&dest).unwrap(), BuildingKind::Factory);

            // Put 2 worked Farms on `earlier`'s neighbors and give it a Mill + Settler ready to
            // complete as soon as it grows from pop 1 to pop 2.
            let farms = s.cities[&earlier].pos.neighbors();
            for &h in &farms[..2] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(earlier);
                t.terrain = legatum_core::Terrain::Grassland;
                t.improved = true;
            }
            {
                let e = s.cities.get_mut(&earlier).unwrap();
                e.population = 1;
                economy::install_building(e, BuildingKind::Mill);
                e.producing = None;
                e.production_queue = vec![settler];
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.razing = true;
                d.population = 2;
                d.producing = Some(settler);
            }
            let plane = UnitId(s.next_unit_id);
            s.next_unit_id += 1;
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: dest,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            resources::update_supply(&mut s, &mut Vec::new());

            // Tune `earlier`'s food_stored so it falls 2 Food short of growing without
            // FertilizerWorks, and grows by +2 Food over threshold WITH FertilizerWorks (+4 Food).
            let base_food = economy::city_totals(&s, &s.cities[&earlier]).food;
            let base_surplus = base_food - data::FOOD_PER_POP * s.cities[&earlier].population;
            let threshold = economy::decadence_growth(
                data::growth_threshold(s.cities[&earlier].population),
                legatum_core::scoring::decadence_percent(&s, p0),
            );
            assert!(
                threshold > base_surplus + 2,
                "expected threshold ({threshold}) > base_surplus + 2 ({})",
                base_surplus + 2
            );
            s.cities.get_mut(&earlier).unwrap().food_stored = threshold - base_surplus - 2;

            // Both cities can finish Settler at the initial cost, while `dest` falls short if
            // `earlier` completes its Settler first and raises the cost.
            let base_cost = economy::city_production_cost(&s, &s.cities[&dest], settler);
            let earlier_prod = economy::city_totals(&s, &s.cities[&earlier]).production;
            let dest_prod = economy::city_totals(&s, &s.cities[&dest]).production;
            s.cities.get_mut(&earlier).unwrap().production_stored =
                (base_cost - earlier_prod).max(0);
            s.cities.get_mut(&dest).unwrap().production_stored = (base_cost - dest_prod).max(0);
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::validation::check_state(&s)
                .expect("Synthetic Niter/FertilizerWorks fixture must satisfy check_state");
            (s, earlier, factory_city, dest, plane)
        };

        // Without HaberBoschPlant: 0 Niter -> BuyItem(FertilizerWorks) fails -> `earlier` stays
        // pop 1 (cannot finish Settler) -> `dest` finishes Settler at base cost -> razed.
        {
            let (s, earlier, _factory_city, dest, plane) = build_fertilizer_case();
            let orders = vec![Order::BuyItem {
                city: earlier,
                item: works,
            }];
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(is_razing_final_turn(&view, dest_view, &orders));
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders),
                vec![plane]
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(!after.cities.contains_key(&dest));
        }

        // With BuyItem(HaberBoschPlant) first: +2 synthetic Niter -> BuyItem(FertilizerWorks)
        // succeeds -> `earlier` grows to pop 2 & completes Settler -> `dest` cost rises -> survives.
        {
            let (s, earlier, factory_city, dest, _plane) = build_fertilizer_case();
            let orders = vec![
                Order::BuyItem {
                    city: factory_city,
                    item: industry::PLANT,
                },
                Order::BuyItem {
                    city: earlier,
                    item: works,
                },
            ];
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(!is_razing_final_turn(&view, dest_view, &orders));
            assert!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders)
                    .is_empty()
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(after.cities.contains_key(&dest));
        }
    }

    #[test]
    fn post_annex_buy_cost_hangar_and_factory_unlock_match_core_raze_forecast() {
        use legatum_core::rules::resolve_turn;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::view::player_view;

        let p0 = PlayerId(0);
        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let factory = ProductionItem::Building {
            building: BuildingKind::Factory,
        };

        // --- Part 1: Post-Annex BuyItem(Fighter) respects exact Gold cost & hangar cap ---
        let build_outpost_case = |gold: i32, fill_outpost_hangar: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.rule_experiments.provinces = true;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = gold;

            let _enemy = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            let outpost = city(&mut s, 1, hex(2, 7));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());

            // 1 Oil deposit = 3 Oil total. 2 existing Fighters at home leave 1 spare Oil.
            {
                let t = s.map.get_mut(hex(1, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            let settler_cost = economy::production_cost(&s, p0, settler);
            {
                let o = s.cities.get_mut(&outpost).unwrap();
                o.resistance = 0;
                o.occupied_from = None;
                o.disposition = CityDisposition::Occupied;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.disposition = CityDisposition::Annexed;
                d.razing = true;
                d.population = 2;
                d.producing = None;
                d.production_queue = vec![early_tank, settler];
                d.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let cap = data::air_base_cap(&s.player(p0).techs);
            if fill_outpost_hangar {
                // Give P0 a second Oil deposit (6 Oil total). With `cap` planes at `outpost` plus
                // `5 - cap` planes across `home`/`dest` (5 planes total), spare Oil is exactly 1:
                // if BuyItem(Fighter) were wrongly allowed it would leave 0 Oil and raze `dest`.
                let t = s.map.get_mut(hex(2, 1)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            let mut add_plane = |base: CityId| {
                let id = UnitId(s.next_unit_id);
                s.next_unit_id += 1;
                s.aircraft.push(Aircraft {
                    id,
                    kind: UnitKind::Fighter,
                    city: base,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                id
            };
            add_plane(home);
            let dest_plane = add_plane(dest);
            if fill_outpost_hangar {
                for _ in 0..cap {
                    add_plane(outpost);
                }
                for _ in (cap + 2)..5 {
                    add_plane(home);
                }
            }
            resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::validation::check_state(&s)
                .expect("post-Annex buy cost fixture must satisfy check_state");
            (s, dest, outpost, dest_plane)
        };

        let fighter_buy_price = {
            let (s, _, _, _) = build_outpost_case(0, false);
            let prod = economy::production_cost(&s, p0, fighter);
            economy::buy_price_for(&s, p0, prod)
        };

        // 1a. One Gold short -> BuyItem(Fighter) fails -> 1 Oil stays free -> EarlyTank starts -> survives.
        {
            let (s, dest, outpost, _plane) = build_outpost_case(fighter_buy_price - 1, false);
            let orders = vec![
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: outpost,
                    item: fighter,
                },
            ];
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(!is_razing_final_turn(&view, dest_view, &orders));
            assert!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders)
                    .is_empty()
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(after.cities.contains_key(&dest));
        }

        // 1b. Exact Gold -> BuyItem(Fighter) succeeds -> 0 Oil left -> banked Settler completes -> razed.
        {
            let (s, dest, outpost, plane) = build_outpost_case(fighter_buy_price, false);
            let orders = vec![
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: outpost,
                    item: fighter,
                },
            ];
            let errs = legatum_core::rules::validate_orders(&s, p0, &orders);
            assert!(errs.is_empty(), "validate_orders failed: {errs:?}");
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(is_razing_final_turn(&view, dest_view, &orders));
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders),
                vec![plane]
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(!after.cities.contains_key(&dest));
        }

        // 1c. Outpost hangar full -> BuyItem(Fighter) rejected -> EarlyTank starts -> survives.
        {
            let (s, dest, outpost, _plane) = build_outpost_case(5000, true);
            let orders = vec![
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: outpost,
                    item: fighter,
                },
            ];
            let view = player_view(&s, p0);
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(!is_razing_final_turn(&view, dest_view, &orders));
            assert!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders)
                    .is_empty()
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(after.cities.contains_key(&dest));
        }

        // --- Part 2: Mid-turn BuyItem(Factory) unlocks SetProduction(Fighter) in Industry mode ---
        {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Germany, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            s.setup.rule_experiments.industry = true;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;

            let _enemy = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // 1 Oil (3 Oil) + 2 Coal (6 Coal) + 1 Iron (3 Iron). `dest` has Factory (1 Steel);
            // `home` has Forge (not Factory, so Fighter is NOT in `home`'s initial view options).
            // 1 existing Fighter at `dest` uses 1 Machine (leaving 0 spare Steel until `home` buys
            // a Factory -> 2 Steel, 1 spare Machine).
            for (h, r) in [
                (hex(1, 2), Resource::Oil),
                (hex(2, 1), Resource::Coal),
                (hex(3, 2), Resource::Coal),
                (hex(2, 3), Resource::Iron),
            ] {
                let t = s.map.get_mut(h).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(r);
                t.improved = true;
            }
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = data::building_min_population(BuildingKind::Factory).max(4);
                economy::install_building(h, BuildingKind::Forge);
            }
            economy::install_building(s.cities.get_mut(&dest).unwrap(), BuildingKind::Factory);
            let settler_cost = economy::production_cost(&s, p0, settler);
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.razing = true;
                d.population = 2;
                d.producing = None;
                d.production_queue = vec![early_tank, settler];
                d.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let dest_plane = UnitId(s.next_unit_id);
            s.next_unit_id += 1;
            s.aircraft.push(Aircraft {
                id: dest_plane,
                kind: UnitKind::Fighter,
                city: dest,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::validation::check_state(&s)
                .expect("mid-turn Factory unlock fixture must satisfy check_state");

            let view = player_view(&s, p0);
            assert!(
                !view
                    .cities
                    .iter()
                    .find(|c| c.id == home)
                    .unwrap()
                    .detail
                    .as_ref()
                    .unwrap()
                    .options
                    .iter()
                    .any(|o| o.item == fighter),
                "Fighter must NOT be in home's initial view options before Factory is bought"
            );

            // Control: buying Factory at `home` alone adds +1 Steel -> EarlyTank starts -> survives.
            let buy_only = vec![Order::BuyItem {
                city: home,
                item: factory,
            }];
            assert!(legatum_core::rules::validate_orders(&s, p0, &buy_only).is_empty());
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(!is_razing_final_turn(&view, dest_view, &buy_only));
            assert!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &buy_only)
                    .is_empty()
            );

            // Buying Factory at `home` unlocks SetProduction(Fighter), which reserves that new
            // Machine and leaves 0 Machines for EarlyTank at `dest` -> banked Settler completes -> razed.
            let orders = vec![
                Order::BuyItem {
                    city: home,
                    item: factory,
                },
                Order::SetProduction {
                    city: home,
                    item: fighter,
                },
            ];
            let errs = legatum_core::rules::validate_orders(&s, p0, &orders);
            assert!(errs.is_empty(), "validate_orders failed: {errs:?}");
            assert!(is_razing_final_turn(&view, dest_view, &orders));
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &orders),
                vec![dest_plane]
            );
            let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
            assert!(!after.cities.contains_key(&dest));
        }
    }

    /// #3695: a deal cut by something out of sight stays cut whatever is planned on the same
    /// roads. An order that opens another endpoint may lead round it, so the import is then
    /// uncertain: never counted, never ruled out, even with goods to spare at the seller.
    #[test]
    fn a_hidden_cut_reopens_only_as_uncertain_and_only_through_a_new_endpoint() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::{ActiveResourceDeal, RelationState};
        use legatum_core::{Faction, player_view};

        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let mut s = game_with(
            &[0, 1, 2],
            &[Faction::Athens, Faction::Rome, Faction::India],
            RelationState::Peace,
        );
        s.setup.deals = true;
        let (t0, t2) = (s.team_of(p0), s.team_of(PlayerId(2)));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(t0, t2) {
                r.state = RelationState::War;
            }
        }
        city(&mut s, 0, hex(1, 8));
        let seller = city(&mut s, 1, hex(10, 8));
        city(&mut s, 2, hex(10, 1));
        for p in [p0, p1] {
            let known = legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6);
            s.player_mut(p).techs.extend(known.map(|t| t.id));
        }
        for at in [hex(9, 8), hex(11, 8)] {
            let t = s.map.get_mut(at).unwrap();
            t.owner = Some(p1);
            t.city = Some(seller);
            t.resource = Some(Resource::Oil);
            t.improved = true;
        }
        legatum_core::roads::connect(&mut s.map, hex(1, 8), &[hex(10, 8)]);
        s.diplomacy
            .as_mut()
            .unwrap()
            .resource_deals
            .push(ActiveResourceDeal {
                from: p1,
                to: p0,
                resource: Resource::Oil,
                amount: 2,
                turns_left: 10,
            });
        unit(&mut s, 2, UnitKind::Spearman, hex(6, 8));
        for i in 0..s.map.len() {
            s.player_mut(p0).explored.set(i);
        }
        // Nothing on the road, but the road and the seller's city were never seen: the goods arrive,
        // and keep arriving while the player keeps a road city.
        let mut unseen = s.clone();
        unseen.units.clear();
        let tiles = unseen.map.len();
        unseen.player_mut(p0).explored = legatum_core::bitset::BitSet::new(tiles);
        legatum_core::visibility::update_explored(&mut unseen);
        let view = player_view(&unseen, p0);
        assert!(view.cities.iter().all(|c| c.owner == p0));
        assert!(view.diplomacy.blocked_partners.is_empty());
        let me = view.players.iter().find(|p| p.id == p0);
        let supply = SimSupply::from_view(&view, me, false);
        let start: Vec<usize> = supply.start_endpoints.iter().copied().collect();
        assert_eq!(supply.supplied_total[Resource::Oil as usize], 2);
        let open = BTreeSet::from([p1]);
        assert_eq!(still_open(&view, &supply.hidden.open, &start), open);
        assert!(still_open(&view, &supply.hidden.open, &[]).is_empty());

        let view = player_view(&s, p0);
        assert!(view.units.iter().all(|u| u.owner != PlayerId(2)));
        assert_eq!(view.diplomacy.blocked_partners, vec![p1]);

        let me = view.players.iter().find(|p| p.id == p0);
        let mut supply = SimSupply::from_view(&view, me, false);
        let start: Vec<usize> = supply.start_endpoints.iter().copied().collect();
        assert!(!start.is_empty());
        let oil = Resource::Oil as usize;
        let reached = BTreeSet::from([p1]);
        let zero = ResumedImportPolicy::Zero;
        supply.sync_commercial_partners(reached.clone(), &start, &zero);
        assert_eq!(supply.supplied_total[oil], 0);
        assert!(supply.reconnected_uncertain.is_empty());

        let mut wider = start;
        wider.push(view.index(hex(2, 4)).unwrap());
        supply.sync_commercial_partners(reached, &wider, &zero);
        assert_eq!(supply.supplied_total[oil], 0);
        assert_eq!(
            supply.reconnected_uncertain,
            BTreeMap::from([((p1, Resource::Oil), 2)])
        );
    }
}
