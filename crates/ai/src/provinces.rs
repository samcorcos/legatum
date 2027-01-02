//! Provinces (#4107, #5371): the AI leaves its province cities to their governors, as people may.
//! Governors also build border Walls; the AI still orders units, urgent or mission Walls, wonders
//! and strategic buildings there, and its missions' work.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{BuildingKind, Order, PlayerView, ProductionItem, ProvinceFocus, TechId};

/// Economic development that the AI hands off completely to governors (`governor::develops`, read
/// from the view). Deliberately leaves out `Walls` even though `governor::may_pick` now allows
/// border Walls, so `leave_to_governors` never drops the AI's own urgent or mission Walls orders.
fn governors_work(view: &PlayerView, item: ProductionItem) -> bool {
    match item {
        ProductionItem::Building { building } => {
            legatum_core::governor::develops(building)
                && crate::supply::item_needs(view, item).is_empty()
        }
        ProductionItem::Improvement { .. } | ProductionItem::Project { .. } => true,
        ProductionItem::Unit { .. } | ProductionItem::Wonder { .. } => false,
    }
}

/// Whether `city`'s governor decides about `item`, so the AI neither orders nor buys it there.
pub(crate) fn governor_decides(view: &PlayerView, city: &CityView, item: ProductionItem) -> bool {
    city.detail.as_ref().is_some_and(|d| d.province.is_some()) && governors_work(view, item)
}

/// Whether the AI weighs a new build in this city: when it is idle or on a project, and when its
/// governor has only just started something. A governor's half-built work goes on (including Walls
/// whose bar has started, since Walls spend Production into the bar rather than `production_stored`),
/// as the AI's own does in its other cities; emergencies interrupt either.
pub(crate) fn open_to_orders(c: &CityView) -> bool {
    let Some(d) = &c.detail else {
        return false;
    };
    let walls_started = matches!(
        d.producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Walls
        })
    ) && !c.walls
        && (c.walls_hp > 0 || c.walls_level > 0);
    matches!(d.producing, None | Some(ProductionItem::Project { .. }))
        || d.governed && !walls_started && d.production_stored < d.yields.total.production.max(1)
}

impl Planner<'_> {
    /// Set each province's focus and answer the offer to replace a lost hand-run city.
    pub(crate) fn plan_provinces(&mut self) {
        let v = self.view();
        let income = v.economy.gold_per_turn.total;
        let best = (v.players.iter())
            .filter(|p| p.alive && p.team != v.team)
            .map(|p| p.advancement)
            .max()
            .unwrap_or(0);
        let behind =
            v.advancement_of(v.me) * 5 < best * 4 && v.research.known.len() < TechId::ALL.len();
        for p in &v.provinces.provinces {
            // A province earning Gold goes on until there is some to spare, so it doesn't flip.
            let enough = if p.focus == ProvinceFocus::Gold {
                10
            } else {
                0
            };
            let focus = if !self.no_gold() && income < enough {
                ProvinceFocus::Gold
            } else if behind {
                ProvinceFocus::Science
            } else {
                ProvinceFocus::Balanced
            };
            if focus != p.focus {
                self.orders.push(Order::SetProvinceFocus {
                    province: p.id,
                    focus,
                });
            }
        }
        // Last: taking a province's only city ends the province, and a focus for it would be refused.
        if let Some(city) = v
            .provinces
            .replacements
            .first()
            .filter(|_| v.provinces.offer)
        {
            self.orders.push(Order::RunByHand { city: Some(*city) });
        }
    }

    /// Whether whoever runs `c` builds `item` without an order: a governor, or a colony.
    pub(crate) fn runs_itself(&self, c: &CityView, item: ProductionItem) -> bool {
        governor_decides(self.view(), c, item)
            || c.detail.as_ref().is_some_and(|d| d.colony)
                && matches!(
                    item,
                    ProductionItem::Building { .. } | ProductionItem::Improvement { .. }
                )
    }

    /// The last word on province cities, whichever pass ordered there: drop orders for the
    /// governor's work and for the build already under way. Where such an order was meant to stop
    /// a build of the AI's own, an empty queue hands the city back, and the governor picks at
    /// once. So does a project the AI's mission no longer needs, which would never end.
    pub(crate) fn leave_to_governors(&mut self) {
        let v = self.view();
        for c in &self.ctx.own_cities {
            let Some(d) = c.detail.as_ref().filter(|d| d.province.is_some()) else {
                continue;
            };
            self.orders.retain(|o| {
                !matches!(o, Order::BuyItem { city, item }
                    if *city == c.id && governor_decides(v, c, *item))
            });
            let ordered = self.orders.iter().rev().find_map(|o| match o {
                Order::SetProduction { city, item } if *city == c.id => Some(*item),
                _ => None,
            });
            let cleared = self.orders.iter().any(|o| {
                matches!(o, Order::SetProductionQueue { city, queue }
                    if *city == c.id && queue.is_empty())
            });
            let mission = ordered.is_some_and(|i| self.mission_work.contains(&(c.id, i)));
            let own = d.producing.is_some() && !d.governed;
            let own_project = own && matches!(d.producing, Some(ProductionItem::Project { .. }));
            let hand_back = match ordered {
                // The order takes the governor's build over, at normal speed.
                Some(item) if mission && d.governed && d.producing == Some(item) => continue,
                Some(item) if d.producing == Some(item) => own_project && !mission,
                Some(item) if governors_work(v, item) && !mission => own,
                Some(_) => continue,
                None => own_project || own && cleared,
            };
            self.orders.retain(|o| {
                !matches!(o, Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                    if *city == c.id)
            });
            if hand_back {
                self.orders.push(Order::SetProductionQueue {
                    city: c.id,
                    queue: Vec::new(),
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "provinces_tests.rs"]
mod tests;
