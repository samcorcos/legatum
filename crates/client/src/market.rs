//! What the world market screen asks before an order (TS `app/src/market.ts`): the Gold for an amount
//! and what a standing rule trades. Every price comes from `legatum_core::market`, and other empires' orders this turn
//! don't change it.

use legatum_core::PlayerView;
use legatum_core::industry::SupplyKind;
use legatum_core::market::{
    MOST_A_TURN, buy_price, buy_total, sell_total, standing_purchase, standing_sale,
};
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
    /// "Keep at least N, for up to `price` Gold each", with `missing` to buy and `gold` to spend.
    StandingBuy {
        kind: SupplyKind,
        q: i64,
        missing: i32,
        price: i32,
        gold: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MarketAnswer {
    Trade {
        /// The Gold for buying all of it; none when it is more than anyone can hold.
        cost: Option<i32>,
        receipt: i32,
        /// The price of one unit at `q`, in hundredths of Gold (`MarketView::buy_price`).
        price: i64,
    },
    Standing {
        sold: i32,
        /// For what the rule sells, beside the hand sale.
        gold: i32,
    },
    StandingBuy {
        bought: i32,
        gold: i32,
        /// The Gold for a single unit.
        one: Option<i32>,
    },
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
                receipt: sell_total(kind, q, amount),
                price: buy_price(kind, q),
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
        MarketAsk::StandingBuy {
            kind,
            q,
            missing,
            price,
            gold,
        } => {
            let (bought, spent) = standing_purchase(kind, q, missing, price, gold);
            MarketAnswer::StandingBuy {
                bought,
                gold: spent,
                one: buy_total(kind, q, 1),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::market::MAX_Q;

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
                receipt: sell_total(kind, 30, 40),
                price: buy_price(kind, 30),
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
}
