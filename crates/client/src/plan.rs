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
use legatum_core::view::{CityDetail, CityView, PlayerView, ResearchView, UnitView};
use legatum_core::{
    CityDisposition, CityDispositionChoice, CityId, Hex, Order, ProductionItem, ProvinceProgramme,
    StandingOrder, TechId, UnitId,
};
use serde::{Deserialize, Serialize};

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
/// aircraft, released garrisons, refused builds and blocked queue heads, the Royal Tomb and
/// final-turn razes, and automation previews.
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
