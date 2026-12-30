//! Spending decisions the screens offer around a city and the research: buying a build with Gold, Byzantium's
//! Buy a city, city automation, the research goal and the Science conversion after the last technology.
//! Mirrors `app/src/ui/productionPurchases.ts` (`quotedBuyCost`, the local game's refusals of
//! `purchasePreviews`, `ONE_PURCHASE`), `app/src/buyCity.ts` (`myCityBuy`, `buyBlocker`, `buyChoice`,
//! `withBuy`), `app/src/automation.ts` (`cityAutomationFocus`, `setCityAutomation`),
//! `app/src/ui/TechPanel.tsx` (the goal order) and the research page's `Conversion`. Prices and legality are
//! the core's: these read the view's quotes and the session validates every order before it is kept.

use crate::deals::thousands;
use crate::founding::empire_of_player;
use crate::pickers::item_name;
use crate::report::with_the;
use legatum_core::view::PlayerView;
use legatum_core::{
    CityBuildFocus, CityId, Order, PlayerId, ProductionItem, ScienceConversion, TechId,
};
use serde::Serialize;

/// The refusal every other purchase in a city shares once it has one pending (TS `ONE_PURCHASE`).
pub const ONE_PURCHASE: &str = "One purchase per city per turn; cancel the current purchase first.";

fn is_purchase(order: &Order, city: CityId) -> bool {
    matches!(order, Order::BuyItem { city: c, .. } | Order::BuyTile { city: c, .. } if *c == city)
}

/// The item bought in `city` this turn, if any.
pub fn queued_buy(orders: &[Order], city: CityId) -> Option<ProductionItem> {
    orders.iter().find_map(|o| match o {
        Order::BuyItem { city: c, item } if *c == city => Some(*item),
        _ => None,
    })
}

/// Buy `item` in `city` this turn (`on`), or cancel it: the city's one purchase, so buying drops any other
/// purchase there (a tile). Nothing when it already is so (TS `act.buy` / `act.cancelBuy`).
pub fn set_buy_item(orders: &mut Vec<Order>, city: CityId, item: ProductionItem, on: bool) {
    if on == (queued_buy(orders, city) == Some(item)) {
        return;
    }
    orders.retain(|o| !is_purchase(o, city));
    if on {
        orders.push(Order::BuyItem { city, item });
    }
}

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

/// Buying the city's build with Gold: its price and why it can't be bought now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuyOffer {
    pub item: ProductionItem,
    pub name: String,
    /// None: it is never bought (a world wonder).
    pub price: Option<i32>,
    /// The Gold this purchase is paid from (after the turn's other spending).
    pub gold: i32,
    /// Bought at the end of this turn: a second tap cancels.
    pub queued: bool,
    /// Why it can't be bought now, in the web's words.
    pub reason: Option<String>,
}

/// TS `purchasePreviews` for one item, as a local game words it: the city's other purchase first, then the
/// Gold, then the core's own reason from the view. The session still validates the order when it is given.
pub fn buy_offer(
    view: &PlayerView,
    orders: &[Order],
    city: CityId,
    item: ProductionItem,
) -> Option<BuyOffer> {
    let c = view.cities.iter().find(|c| c.id == city)?;
    let option = c.detail.as_ref()?.options.iter().find(|o| o.item == item)?;
    let faction = view.faction_of(view.me);
    let queued = queued_buy(orders, city) == Some(item);
    let other = !queued && orders.iter().any(|o| is_purchase(o, city));
    let price = buy_price(view, orders, city, item);
    let gold = view.economy.gold - spent_elsewhere(view, orders, Some(city));
    let reason = if other {
        Some(ONE_PURCHASE.to_string())
    } else if let Some(price) = price.filter(|p| *p > gold) {
        Some(format!(
            "Costs {} Gold. You have {}.",
            thousands(price),
            thousands(gold.max(0))
        ))
    } else if let Some(b) = option
        .buy_blocker
        .clone()
        .filter(|b| !b.starts_with("Not enough Gold:"))
    {
        Some(b)
    } else if price.is_none() {
        Some(
            if item
                == (ProductionItem::Building {
                    building: legatum_core::BuildingKind::WallsOfConstantinople,
                })
            {
                "The Walls of Constantinople can't be bought.".into()
            } else {
                "World wonders can't be bought.".into()
            },
        )
    } else {
        None
    };
    Some(BuyOffer {
        item,
        name: item_name(&item, Some(faction)),
        price,
        gold,
        queued,
        reason: if queued { None } else { reason },
    })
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

/// TS `setCityAutomation`: turn the city's automation on or off, replacing any earlier edit this turn.
pub fn set_city_automation(orders: &mut Vec<Order>, city: CityId, on: bool) {
    orders.retain(|o| !matches!(o, Order::SetCityAutomation { city: c, .. } if *c == city));
    orders.push(Order::SetCityAutomation {
        city,
        focus: on.then_some(CityBuildFocus::Economy),
        picked: None,
    });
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

/// The city bought this turn, if any (TS `queuedBuy`).
pub fn queued_city_buy(orders: &[Order]) -> Option<CityId> {
    orders.iter().find_map(|o| match o {
        Order::BuyCity { city } => Some(*city),
        _ => None,
    })
}

/// Buy `city` this turn (`on`), or cancel it: one purchase per turn. Nothing when it already is so (TS `withBuy`).
pub fn set_buy_city(orders: &mut Vec<Order>, city: CityId, on: bool) {
    if on == (queued_city_buy(orders) == Some(city)) {
        return;
    }
    orders.retain(|o| !matches!(o, Order::BuyCity { .. }));
    if on {
        orders.push(Order::BuyCity { city });
    }
}

/// TS `renameSeats`: the core names players by seat ("AI 2"); name them by their empire.
fn rename_seats(view: &PlayerView, text: &str) -> String {
    let mut players: Vec<_> = view.players.iter().collect();
    players.sort_by_key(|p| std::cmp::Reverse(p.name.len()));
    let mut out = text.to_string();
    for p in players {
        if p.name.is_empty() {
            continue;
        }
        let empire = empire_of_player(view, p.id);
        let mut next = String::new();
        let mut rest = out.as_str();
        while let Some(at) = rest.find(&p.name) {
            let before_ok = rest[..at]
                .chars()
                .last()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            let after = &rest[at + p.name.len()..];
            let after_ok = after
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            next.push_str(&rest[..at]);
            next.push_str(if before_ok && after_ok {
                &empire
            } else {
                &p.name
            });
            rest = after;
        }
        next.push_str(rest);
        out = next;
    }
    out
}

/// TS `buyBlocker`: at War it names the way out; every other core reason with the empires' names.
fn buy_blocker(view: &PlayerView, owner: PlayerId, blocker: &str) -> String {
    let reason = rename_seats(view, blocker);
    if reason.contains("at War with") {
        format!(
            "Make Peace with {} to buy it",
            with_the(&empire_of_player(view, owner))
        )
    } else {
        reason.trim_end_matches('.').to_string()
    }
}

/// Byzantium's offer for a rival city (TS `buyChoice`), as its page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CityBuyOffer {
    pub city: CityId,
    pub name: String,
    /// Its owner's empire.
    pub owner: String,
    pub price: i32,
    /// The price's lines worth reading (TS `priceLines`).
    pub parts: Vec<(String, i32)>,
    /// Gold left after the turn's other orders.
    pub free: i32,
    pub queued: bool,
    /// A capital is never for sale.
    pub never: bool,
    pub reason: Option<String>,
}

/// TS `buyChoice`: what Byzantium's Buy can do for `city` now, or None for any other viewer or city.
pub fn city_buy_offer(view: &PlayerView, orders: &[Order], city: CityId) -> Option<CityBuyOffer> {
    let buy = my_city_buy(view, city)?;
    let c = view.cities.iter().find(|c| c.id == city)?;
    let mine = queued_city_buy(orders);
    let queued = mine == Some(city);
    let never = c.is_capital || c.original_capital;
    let others: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::BuyCity { .. }))
        .cloned()
        .collect();
    let free = view.economy.gold - spent_elsewhere(view, &others, None);
    let mut reason = buy
        .blocker
        .as_deref()
        .map(|b| buy_blocker(view, c.owner, b));
    if reason.is_none() && !queued {
        if let Some(other) = mine {
            let name = view
                .cities
                .iter()
                .find(|x| x.id == other)
                .map_or("another city".to_string(), |x| x.name.clone());
            reason = Some(format!("Already buying {name}: one purchase per turn"));
        } else if free < buy.price {
            reason = Some(format!(
                "Costs {} Gold. You have {}.",
                thousands(buy.price),
                thousands(free.max(0))
            ));
        }
    }
    Some(CityBuyOffer {
        city,
        name: c.name.clone(),
        owner: empire_of_player(view, c.owner),
        price: buy.price,
        parts: buy
            .breakdown
            .parts
            .iter()
            .enumerate()
            .filter(|(i, (_, v))| *i == 0 || *v != 0)
            .map(|(_, p)| p.clone())
            .collect(),
        free,
        queued,
        never,
        reason,
    })
}

/// The tech tree is finished: every technology this faction researches is known.
pub fn research_complete(view: &PlayerView) -> bool {
    let r = &view.research;
    !r.catalog.is_empty()
        && r.catalog
            .iter()
            .filter(|t| !r.skipped.contains(&t.tech))
            .all(|t| r.known.contains(&t.tech))
}

/// The Science conversion after this turn's edit.
pub fn science_conversion(view: &PlayerView, orders: &[Order]) -> ScienceConversion {
    orders
        .iter()
        .rev()
        .find_map(|o| match o {
            Order::SetScienceConversion { to } => Some(*to),
            _ => None,
        })
        .unwrap_or(view.research.science_conversion)
}

/// Choose what half the Science becomes, replacing any earlier choice this turn.
pub fn set_science_conversion(orders: &mut Vec<Order>, to: ScienceConversion) {
    orders.retain(|o| !matches!(o, Order::SetScienceConversion { .. }));
    orders.push(Order::SetScienceConversion { to });
}

/// One choice of the Science conversion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversionOption {
    pub to: ScienceConversion,
    /// "Gold", "Food", "Production".
    pub name: &'static str,
    /// What it adds a turn: half the empire's Science as Gold, or half each city's own as Food or Production.
    pub gain: i32,
    pub chosen: bool,
}

/// The research page's `Conversion`: every option with its gain, once the tree is finished.
pub fn conversion_options(view: &PlayerView, orders: &[Order]) -> Option<Vec<ConversionOption>> {
    if !research_complete(view) {
        return None;
    }
    let science = &view.economy.science_per_turn;
    let local: i32 = science
        .parts
        .iter()
        .filter(|(label, _)| {
            view.cities
                .iter()
                .any(|c| c.owner == view.me && c.name == *label)
        })
        .map(|(_, n)| n / 2)
        .sum();
    let chosen = science_conversion(view, orders);
    Some(
        [
            (ScienceConversion::Gold, "Gold", science.total / 2),
            (ScienceConversion::Food, "Food", local),
            (ScienceConversion::Production, "Production", local),
        ]
        .into_iter()
        .map(|(to, name, gain)| ConversionOption {
            to,
            name,
            gain,
            chosen: to == chosen,
        })
        .collect(),
    )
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

/// TS `setGoal`: head for `tech` (None clears it); an edit back to the standing goal is dropped.
pub fn set_research_goal(orders: &mut Vec<Order>, view: &PlayerView, tech: Option<TechId>) {
    orders.retain(|o| !matches!(o, Order::SetResearchGoal { .. }));
    if tech != view.research.goal {
        orders.push(Order::SetResearchGoal { tech });
    }
}

/// A technology the research can head for: one of a later era, not yet known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GoalTech {
    pub tech: TechId,
    pub name: String,
    pub era: u8,
    /// Its era's name, the heading it is listed under.
    pub era_name: &'static str,
    pub chosen: bool,
}

/// The technologies a research goal can name (the core's rule: a later era than the empire's), by era.
pub fn goal_techs(view: &PlayerView, orders: &[Order]) -> Vec<GoalTech> {
    let r = &view.research;
    let goal = research_goal(view, orders);
    let mut rows: Vec<GoalTech> = r
        .catalog
        .iter()
        .filter(|t| t.era > r.era && !r.known.contains(&t.tech) && !r.skipped.contains(&t.tech))
        .map(|t| GoalTech {
            tech: t.tech,
            name: legatum_core::data::tech_name_in(view.rule_experiments, t.tech).into(),
            era: t.era,
            era_name: legatum_core::data::tech_era(t.tech),
            chosen: goal == Some(t.tech),
        })
        .collect();
    rows.sort_by_key(|t| t.era);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::diplomacy::RelationState;
    use legatum_core::{BuildingKind, Faction, Hex};

    #[test]
    fn a_city_has_one_purchase_a_turn() {
        let city = CityId(3);
        let item = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let mut orders = vec![Order::BuyTile {
            city,
            tile: Hex { q: 1, r: 1 },
        }];
        let bought = vec![Order::BuyItem { city, item }];
        // Sent twice, each does what it says once.
        for on in [true, true] {
            set_buy_item(&mut orders, city, item, on);
            assert_eq!(orders, bought);
        }
        for on in [false, false] {
            set_buy_item(&mut orders, city, item, on);
            assert!(orders.is_empty());
        }
    }

    /// At War, the way out names the owner; a plural people takes "the" (TS `buyBlocker`).
    #[test]
    fn a_blocked_purchase_names_the_peace_it_needs() {
        let factions = [Faction::Byzantium, Faction::Mongols, Faction::Sparta];
        let state = crate::tests::game_with(&[0, 1, 2], &factions, RelationState::War);
        let view = crate::tests::view_of(state, 0);
        let line = |owner: u8| {
            let reason = format!("You are at War with P{owner}");
            buy_blocker(&view, PlayerId(owner), &reason)
        };
        assert_eq!(line(1), "Make Peace with the Mongols to buy it");
        assert_eq!(line(2), "Make Peace with Sparta to buy it");
    }
}
