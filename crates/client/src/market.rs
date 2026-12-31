//! What the world market screen asks before an order (TS `app/src/market.ts`): the Gold for an amount, what a standing
//! sale sells, and what an army costs. Every price comes from `legatum_core::market`, and other empires' orders this turn
//! don't change it.

use legatum_core::data;
use legatum_core::economy;
use legatum_core::experiments::FactionRuleSet;
use legatum_core::industry::SupplyKind;
use legatum_core::market::{
    DOUBLING, MAX_Q, MOST_A_TURN, buy_price, buy_total, sell_price, sell_total, standing_sale,
};
use legatum_core::{Faction, PlayerView, UnitKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum MarketAsk {
    /// Buying or selling `amount` by hand.
    Trade {
        kind: SupplyKind,
        q: i64,
        amount: i32,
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

/// A price past the highest there is has no meaning, and one so far down is 0.
fn price_at(price: fn(SupplyKind, i64) -> i64, kind: SupplyKind, q: i64) -> i64 {
    price(kind, q.clamp(-1_000 * DOUBLING, MAX_Q))
}

/// The Gold for buying `amount` this turn. None when the view has no price for it.
pub fn purchase_price(view: &PlayerView, kind: SupplyKind, amount: i32) -> Option<i32> {
    let row = view.market.iter().find(|row| row.kind == kind)?;
    buy_total(kind, row.q, amount)
}

pub fn answer(ask: MarketAsk) -> MarketAnswer {
    match ask {
        MarketAsk::Trade { kind, q, amount } => {
            let amount = amount.clamp(0, MOST_A_TURN);
            MarketAnswer::Trade {
                cost: buy_total(kind, q, amount),
                price_after_buying: price_at(buy_price, kind, q + i64::from(amount)),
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
            let by_hand = by_hand.clamp(0, MOST_A_TURN);
            let sold = standing_sale(kind, q, by_hand, offered);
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

    fn trade(q: i64, amount: i32) -> MarketAnswer {
        answer(MarketAsk::Trade {
            kind: SupplyKind::Machines,
            q,
            amount,
        })
    }

    #[test]
    fn a_trade_is_priced_as_the_engine_prices_it() {
        let kind = SupplyKind::Machines;
        assert_eq!(
            trade(30, 40),
            MarketAnswer::Trade {
                cost: buy_total(kind, 30, 40),
                price_after_buying: buy_price(kind, 70),
                receipt: sell_total(kind, 30, 40),
                price_after_selling: sell_price(kind, -10),
            }
        );
    }

    #[test]
    fn an_amount_nobody_can_pay_for_has_no_cost() {
        assert!(matches!(
            trade(MAX_Q, 50),
            MarketAnswer::Trade { cost: None, .. }
        ));
    }

    #[test]
    fn a_standing_sale_comes_after_the_hand_sale_and_shares_its_limit() {
        let kind = SupplyKind::Iron;
        let standing = |by_hand| {
            answer(MarketAsk::Standing {
                kind,
                q: 0,
                by_hand,
                offered: 500,
            })
        };
        let whole = sell_total(kind, 0, MOST_A_TURN);
        assert_eq!(
            standing(0),
            MarketAnswer::Standing {
                sold: MOST_A_TURN,
                gold: whole
            }
        );
        assert_eq!(
            standing(30),
            MarketAnswer::Standing {
                sold: MOST_A_TURN - 30,
                gold: whole - sell_total(kind, 0, 30)
            }
        );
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
