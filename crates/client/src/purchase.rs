//! Spending decisions around a city and the research: a build's Gold price, what this turn's orders spend, Byzantium's
//! Buy a city, city automation and the research goal. Mirrors `app/src/ui/productionPurchases.ts` (`quotedBuyCost`),
//! `app/src/buyCity.ts` (`myCityBuy`), `app/src/automation.ts` (`cityAutomationFocus`) and `app/src/ui/TechPanel.tsx`
//! (the goal order). Prices and legality are the core's: these read the view's quotes.

use legatum_core::view::PlayerView;
use legatum_core::{CityId, Order, ProductionItem, TechId, UnitId};

/// TS `quotedBuyCost`: the Gold price of `item` in `city` with the Settlers bought before it in `orders` (each
/// raises a Settler's price), or None when it cannot be bought (a project, a world wonder).
pub fn buy_price(
    view: &PlayerView,
    orders: &[Order],
    city: CityId,
    item: ProductionItem,
) -> Option<i32> {
    let option = view
        .cities
        .iter()
        .find(|c| c.id == city)?
        .detail
        .as_ref()?
        .options
        .iter()
        .find(|o| o.item == item)?;
    let Some(quote) = &option.buy_quote else {
        return option.buy_cost;
    };
    let before = orders
        .iter()
        .position(|o| matches!(o, Order::BuyItem { city: c, item: i } if *c == city && *i == item))
        .unwrap_or(orders.len());
    let settlers = orders[..before]
        .iter()
        .filter(|o| {
            matches!(o, Order::BuyItem { item: ProductionItem::Unit { unit }, .. } if *unit == legatum_core::UnitKind::Settler)
        })
        .count() as i32;
    Some(quote.gold_price(quote.additional_settler_production * settlers))
}

/// The Gold this turn's orders already spend, leaving out `city`'s own purchase (TS `pendingSpend`, simplified
/// for a local game whose orders the core validates): unit upgrades, other cities' purchases, gifts and a
/// city bought.
pub fn spent_elsewhere(view: &PlayerView, orders: &[Order], city: Option<CityId>) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::UpgradeUnit { unit, .. } => view
                .units
                .iter()
                .find(|u| u.id == *unit)
                .and_then(|u| {
                    u.upgrade_breakdown
                        .as_ref()
                        .map(|b| b.total)
                        .or(u.upgrade_cost)
                })
                .unwrap_or(0),
            Order::BuyItem { city: c, item } if Some(*c) != city => {
                buy_price(view, orders, *c, *item).unwrap_or(0)
            }
            Order::BuyTile { city: c, tile } if Some(*c) != city => view
                .cities
                .iter()
                .find(|x| x.id == *c)
                .and_then(|x| x.detail.as_ref())
                .and_then(|d| d.buyable_tiles.iter().find(|b| b.tile == *tile))
                .map_or(0, |b| b.price),
            Order::GiveGold { amount, .. } => *amount,
            Order::BuyCity { city: c } => my_city_buy(view, *c).map_or(0, |b| b.price),
            _ => 0,
        })
        .sum()
}

/// The Gold `orders`' aircraft upgrades cost out of `gold`, what the turn's other purchases leave. Core pays them in
/// aircraft-id order after setting a city purchase aside, and refuses one it can't pay for (TS `pendingSpend`).
pub fn aircraft_upgrades_cost(view: &PlayerView, orders: &[Order], gold: i32) -> i32 {
    let city = orders
        .iter()
        .find_map(|o| match o {
            Order::BuyCity { city } => my_city_buy(view, *city).map(|b| b.price),
            _ => None,
        })
        .filter(|price| *price <= gold)
        .unwrap_or(0);
    let mut upgrades: Vec<(UnitId, i32)> = orders
        .iter()
        .filter_map(|o| {
            let Order::UpgradeAircraft { plane, to } = o else {
                return None;
            };
            let a = view.aircraft.iter().find(|a| a.id == *plane)?;
            let option = a
                .upgrade_options
                .iter()
                .find(|o| to.is_none_or(|t| o.via == t));
            Some((*plane, option.map(|o| o.cost).or(a.upgrade_cost)?))
        })
        .collect();
    upgrades.sort_by_key(|&(plane, _)| plane);
    let mut left = gold - city;
    let mut spent = 0;
    for (_, cost) in upgrades {
        if cost <= left {
            left -= cost;
            spent += cost;
        }
    }
    spent
}

/// TS `cityAutomationFocus`: whether the city picks its own builds after this turn's edit.
pub fn city_automated(view: &PlayerView, orders: &[Order], city: CityId) -> bool {
    // Governors replace Automate, and an occupied city or a colony has none.
    if view.rule_experiments.provinces
        || view
            .cities
            .iter()
            .find(|c| c.id == city)
            .and_then(|c| c.detail.as_ref())
            .is_some_and(|d| d.occupied || d.colony)
    {
        return false;
    }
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

/// The viewer's own price for a city, as Byzantium (TS `myCityBuy`).
pub fn my_city_buy(
    view: &PlayerView,
    city: CityId,
) -> Option<&legatum_core::buy_city::CityBuyView> {
    view.city_buys
        .iter()
        .find(|b| b.city == city && b.buyer == view.me)
}

/// The research goal after this turn's edit (TS `TechPanel` `goal`).
pub fn research_goal(view: &PlayerView, orders: &[Order]) -> Option<TechId> {
    orders
        .iter()
        .rev()
        .find_map(|o| match o {
            Order::SetResearchGoal { tech } => Some(*tech),
            _ => None,
        })
        .unwrap_or(view.research.goal)
}
