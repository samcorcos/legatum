//! What the world market screen asks before an order (TS `app/src/market.ts`): the Gold for an amount, what a limit
//! buys, what a standing sale sells, and what an army costs. Every price comes from `legatum_core::market`. These are figures "if nobody
//! else trades": other empires' orders this turn are hidden, so the screen says so.

use legatum_core::data;
use legatum_core::economy;
use legatum_core::experiments::FactionRuleSet;
use legatum_core::industry::SupplyKind;
use legatum_core::market::{DOUBLING, MAX_Q, buy_price, buy_total, sell_price, sell_total};
use legatum_core::validation::MAX_STORED;
use legatum_core::{Faction, UnitKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum MarketAsk {
    /// Buying or selling `amount` by hand. `limit`: the most Gold a purchase may cost.
    Trade {
        kind: SupplyKind,
        q: i64,
        amount: i32,
        limit: i32,
    },
    /// "Sell everything above N", with `offered` above N left after `by_hand` is sold by hand.
    Standing {
        kind: SupplyKind,
        q: i64,
        by_hand: i32,
        offered: i32,
    },
    /// What an army of `units` costs its empire. Units that pay no upkeep may be among them.
    Upkeep {
        faction: Faction,
        #[serde(default)]
        faction_rules_off: FactionRuleSet,
        units: Vec<UnitKind>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MarketAnswer {
    Trade {
        /// The Gold for buying all of it; none when it is more than anyone can hold.
        cost: Option<i32>,
        /// The price of one afterwards, in hundredths of Gold.
        price_after_buying: i64,
        /// How many the limit buys, and their cost.
        within_limit: i32,
        within_cost: i32,
        receipt: i32,
        price_after_selling: i64,
    },
    Standing {
        sold: i32,
        /// For what the rule sells, beside the hand sale.
        gold: i32,
    },
    Upkeep {
        gold_per_turn: i32,
    },
}

/// The largest number in `0..=most` that fits, when every smaller one does too.
fn largest(most: i32, fits: impl Fn(i32) -> bool) -> i32 {
    let (mut low, mut high) = (0, most.max(0));
    while low < high {
        let middle = low + (high - low + 1) / 2;
        if fits(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// A price past the highest there is has no meaning, and one so far down is 0.
fn price_at(price: fn(SupplyKind, i64) -> i64, kind: SupplyKind, q: i64) -> i64 {
    price(kind, q.clamp(-1_000 * DOUBLING, MAX_Q))
}

pub fn answer(ask: MarketAsk) -> MarketAnswer {
    match ask {
        MarketAsk::Trade {
            kind,
            q,
            amount,
            limit,
        } => {
            let amount = amount.clamp(0, MAX_STORED);
            let cost = |n| buy_total(kind, q, n);
            let within = largest(amount, |n| cost(n).is_some_and(|gold| gold <= limit));
            MarketAnswer::Trade {
                cost: cost(amount),
                price_after_buying: price_at(buy_price, kind, q + i64::from(amount)),
                within_limit: within,
                within_cost: cost(within).unwrap_or(0),
                receipt: sell_total(kind, q, amount),
                price_after_selling: price_at(sell_price, kind, q - i64::from(amount)),
            }
        }
        MarketAsk::Standing {
            kind,
            q,
            by_hand,
            offered,
        } => {
            let by_hand = by_hand.clamp(0, MAX_STORED);
            // The last unit sold pays the least, so it alone decides (`market::settle`).
            let sold = largest(offered.min(MAX_STORED), |n| {
                sell_price(kind, q - i64::from(by_hand) - i64::from(n)) >= 100
            });
            MarketAnswer::Standing {
                sold,
                gold: sell_total(kind, q, by_hand + sold) - sell_total(kind, q, by_hand),
            }
        }
        MarketAsk::Upkeep {
            faction,
            faction_rules_off,
            units,
        } => {
            let paying = units.into_iter().filter(|&u| data::pays_upkeep(u)).count() as i32;
            MarketAnswer::Upkeep {
                gold_per_turn: economy::army_upkeep(faction_rules_off, faction, paying),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trade(q: i64, amount: i32, limit: i32) -> MarketAnswer {
        answer(MarketAsk::Trade {
            kind: SupplyKind::Machines,
            q,
            amount,
            limit,
        })
    }

    #[test]
    fn a_limit_buys_the_most_it_pays_for() {
        let MarketAnswer::Trade {
            cost,
            within_limit,
            within_cost,
            price_after_buying,
            ..
        } = trade(0, 100, 2_000)
        else {
            panic!("a trade");
        };
        assert_eq!(cost, buy_total(SupplyKind::Machines, 0, 100));
        assert!(within_limit < 100 && within_cost <= 2_000);
        assert!(buy_total(SupplyKind::Machines, 0, within_limit + 1).unwrap() > 2_000);
        assert_eq!(price_after_buying, buy_price(SupplyKind::Machines, 100));
    }

    #[test]
    fn an_amount_nobody_can_pay_for_has_no_cost() {
        let MarketAnswer::Trade {
            cost, within_limit, ..
        } = trade(MAX_Q, 100, 1_000)
        else {
            panic!("a trade");
        };
        assert_eq!((cost, within_limit), (None, 0));
    }

    #[test]
    fn a_standing_sale_stops_at_1_gold_a_unit() {
        let kind = SupplyKind::Iron;
        let MarketAnswer::Standing { sold, gold } = answer(MarketAsk::Standing {
            kind,
            q: 0,
            by_hand: 0,
            offered: 500,
        }) else {
            panic!("a standing sale");
        };
        assert!(sell_price(kind, -i64::from(sold)) >= 100);
        assert!(sell_price(kind, -i64::from(sold) - 1) < 100);
        assert_eq!(gold, sell_total(kind, 0, sold));
        // A hand sale comes first, and leaves the rule fewer units above 1 Gold.
        let after = answer(MarketAsk::Standing {
            kind,
            q: 0,
            by_hand: 30,
            offered: 500,
        });
        assert!(matches!(after, MarketAnswer::Standing { sold: n, .. } if n == sold - 30));
    }

    #[test]
    fn an_army_costs_what_the_engine_charges_past_the_free_units() {
        let cost = |faction, spearmen: usize| {
            let mut units = vec![UnitKind::Spearman; spearmen];
            units.extend([UnitKind::Scout, UnitKind::Settler, UnitKind::Bomber]);
            let ask = MarketAsk::Upkeep {
                faction,
                faction_rules_off: FactionRuleSet::EMPTY,
                units,
            };
            let MarketAnswer::Upkeep { gold_per_turn } = answer(ask) else {
                panic!("an upkeep");
            };
            gold_per_turn
        };
        let free = data::FREE_MILITARY_UNITS as usize;
        assert_eq!((cost(Faction::Rome, 0), cost(Faction::Rome, free)), (0, 0));
        assert_eq!(cost(Faction::Rome, free + 2), 2 * data::UPKEEP_PER_UNIT);
        assert_eq!(cost(Faction::Switzerland, free + 2), 6);
        assert_eq!(cost(Faction::Inca, free + 2), 0);
    }
}
