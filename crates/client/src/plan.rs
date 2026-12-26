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
use legatum_core::view::{CityView, PlayerView, ProductionOption, ResearchView, UnitView};
use legatum_core::{
    CityId, Faction, Hex, Order, ProductionItem, StandingOrder, TechId, UnitId, UnitKind,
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

/// Production rate and turns-to-complete for `option` after a queued Royal Tomb Build/Pause order
/// (mirrors `app/src/tombForecast.ts::cityAfterTombOrder` and `app/src/razeLosses.ts`).
fn option_production_and_turns(
    option: &ProductionOption,
    resistance: i32,
    tomb_stopped: bool,
    tomb_toggled: bool,
) -> (i32, i32) {
    if tomb_stopped {
        let turns = if option.production_stored >= option.cost {
            1
        } else {
            -1
        };
        return (0, turns);
    }
    if !tomb_toggled {
        return (option.yields.total.production, option.turns);
    }
    const TOMB_LABEL: &str = "The Royal Tomb: this city works on it";
    let taken = option
        .yields
        .sources
        .iter()
        .find(|s| s.label == TOMB_LABEL)
        .map_or(0, |s| s.yields.production);
    let prod = option.yields.total.production - taken;
    let turns = if matches!(option.item, ProductionItem::Project { .. }) || resistance > 0 {
        option.turns
    } else {
        let rem = option.cost - option.production_stored;
        if rem <= 0 {
            1
        } else if prod <= 0 {
            -1
        } else {
            (rem + prod - 1) / prod
        }
    };
    (prod, turns)
}

/// Population of `city` after applying queued population-consuming `Order::BuyItem` orders.
fn pop_after_buys(city: &CityView, orders: &[Order]) -> i32 {
    let mut pop = city.population;
    for o in orders {
        let Order::BuyItem { city: c, item } = o else {
            continue;
        };
        if *c != city.id {
            continue;
        }
        let is_settler = matches!(
            item,
            ProductionItem::Unit {
                unit: UnitKind::Settler
            }
        );
        let opt = city
            .detail
            .as_ref()
            .and_then(|d| d.options.iter().find(|x| x.item == *item));
        let consumes_pop = opt.map_or(is_settler, |x| x.consumes_population);
        if consumes_pop && pop >= 2 {
            pop -= 1;
        }
    }
    pop
}

/// TS `projectedPopulationForRaze` (`app/src/razeLosses.ts`): projected population entering this
/// turn's raze tick, accounting for queued population-consuming purchases (e.g. Settler) and
/// completing population-consuming production.
fn projected_population_for_raze(view: &PlayerView, city: &CityView, orders: &[Order]) -> i32 {
    let mut pop = pop_after_buys(city, orders);
    let mut extra_settlers: i32 = orders
        .iter()
        .filter(|o| {
            matches!(
                o,
                Order::BuyItem {
                    item: ProductionItem::Unit {
                        unit: UnitKind::Settler
                    },
                    ..
                }
            )
        })
        .count() as i32;
    let tomb_stopped = crate::empire_lists::tomb_on(view, orders);
    let tomb_working = view.actions.tomb.as_ref().is_some_and(|t| t.working);
    let tomb_toggled = city.owner == view.me && tomb_stopped != tomb_working;
    let Some(d) = city.detail.as_ref() else {
        return pop;
    };
    if d.resistance > 0 || city.occupation_lock.is_some() || pop < 2 {
        return pop;
    }
    let Some(producing) = effective_production(orders, city.id, d.producing) else {
        return pop;
    };
    let Some(opt) = d.options.iter().find(|x| x.item == producing) else {
        return pop;
    };
    if !opt.consumes_population || opt.no_room || opt.resource_blocker.is_some() {
        return pop;
    }
    let is_settler = matches!(
        producing,
        ProductionItem::Unit {
            unit: UnitKind::Settler
        }
    );
    if is_settler {
        let mut own_cities: Vec<&CityView> =
            view.cities.iter().filter(|c| c.owner == view.me).collect();
        own_cities.sort_by_key(|c| c.id);
        let live_settlers = view
            .units
            .iter()
            .filter(|u| u.owner == view.me && u.kind == UnitKind::Settler)
            .count() as i32;
        let faction = view
            .players
            .iter()
            .find(|p| p.id == view.me)
            .map_or(Faction::Switzerland, |p| p.faction);
        let has_military_science = view.research.known.contains(&TechId::MilitaryScience);
        let settler_cost = |extra: i32| {
            let scale = (own_cities.len() as i32 + live_settlers + extra - 1).max(0);
            legatum_core::economy::settler_production_cost_for(
                &view.rule_experiments,
                faction,
                has_military_science,
                scale,
            )
        };
        let settler_completes =
            |o: &ProductionOption, resistance: i32, toggled: bool, extra: i32| {
                if o.no_room || o.resource_blocker.is_some() {
                    return false;
                }
                let (prod, turns) =
                    option_production_and_turns(o, resistance, tomb_stopped, toggled);
                if extra > 0 {
                    o.production_stored.saturating_add(prod) >= settler_cost(extra) && turns > 0
                } else if tomb_stopped {
                    o.production_stored >= o.cost
                } else {
                    turns == 1
                }
            };
        for other in &own_cities {
            if other.id >= city.id {
                break;
            }
            let Some(od) = other.detail.as_ref() else {
                continue;
            };
            if od.resistance > 0
                || other.occupation_lock.is_some()
                || pop_after_buys(other, orders) < 2
            {
                continue;
            }
            let Some(other_prod) = effective_production(orders, other.id, od.producing) else {
                continue;
            };
            if !matches!(
                other_prod,
                ProductionItem::Unit {
                    unit: UnitKind::Settler
                }
            ) {
                continue;
            }
            let Some(other_opt) = od.options.iter().find(|x| x.item == other_prod) else {
                continue;
            };
            let other_toggled = other.owner == view.me && tomb_stopped != tomb_working;
            if settler_completes(other_opt, od.resistance, other_toggled, extra_settlers) {
                extra_settlers += 1;
            }
        }
        if settler_completes(opt, d.resistance, tomb_toggled, extra_settlers) {
            pop -= 1;
        }
    } else {
        let (_, turns) = option_production_and_turns(opt, d.resistance, tomb_stopped, tomb_toggled);
        let completes = if tomb_stopped {
            opt.production_stored >= opt.cost
        } else {
            turns == 1
        };
        if completes {
            pop -= 1;
        }
    }
    pop
}

/// TS `isRazingFinalTurn` (`app/src/razeLosses.ts`): whether `city` is projected to be destroyed
/// by razing at the end of this turn, respecting queued `Order::Raze` start/stop orders,
/// population-consuming purchases, and completing Settler production.
pub(crate) fn is_razing_final_turn(view: &PlayerView, city: &CityView, orders: &[Order]) -> bool {
    if !effective_razing(city, orders) {
        return false;
    }
    projected_population_for_raze(view, city, orders) <= 1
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
