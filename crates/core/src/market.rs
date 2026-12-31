//! The world market (maintainer, 2026-12-30, #4202; simpler since 2026-12-31, #4641;
//! `docs/design/decisions/2026-12/31-resources-cost-once.md`): any strategic resource or good can be
//! bought or sold for Gold, at a price that only trades move.
//!
//! - **Price.** Each material stores `q`, the net units bought from the market so far
//!   (`GameState::market`). The middle price is base × 2^(q / [`DOUBLING`]). Buyers pay
//!   [`BUY_PERCENT`] of it, sellers get [`SELL_PERCENT`].
//! - **Fixed for the turn.** An order is priced from the `q` the turn began with, at the average
//!   over the move that order alone causes. What anyone else trades never changes it, so the Gold
//!   shown is the Gold paid, and every order is filled. All of the turn's trades move `q` together
//!   at the end of the turn.
//! - **No free Gold.** The middle value of a move is `curve(to) - curve(from)`, one stored function
//!   of `q`, so one empire's round trip is worth exactly 0 before the margin. Several empires
//!   that trade together each start from the same `q`, so together they pay less than the whole
//!   move is worth. With at most [`MOST_A_TURN`] each a turn, eight of them gain at most
//!   2^(7 × 50 / 360) = 1.96, and the margin between the two prices is 2.
//!
//! Direct deals (`diplomacy`) never touch `q`.

use crate::diplomacy;
use crate::events::Event;
use crate::industry::SupplyKind;
use crate::orders::{Order, OrderError};
use crate::state::GameState;
use crate::stockpile;
use crate::types::*;
use crate::validation::{MAX_GOLD, MAX_STORED, credit_gold};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Net units bought that double the price.
pub const DOUBLING: i64 = 360;
/// Buyers pay this percent of the middle price, and sellers get [`SELL_PERCENT`].
pub const BUY_PERCENT: u128 = 150;
pub const SELL_PERCENT: u128 = 75;

/// The most of one material an empire buys or sells in a turn: enough for the largest single cost
/// (`industry::item_costs`).
pub const MOST_A_TURN: i32 = 50;

/// The highest `q` with a price. One unit there costs over 5,000 million Gold, more than every
/// treasury together can hold (`MAX_GOLD` each), so no trade reaches it and nothing overflows.
pub const MAX_Q: i64 = 30 * DOUBLING;
/// The lowest `q` a save may hold. Play can't come near it, and JavaScript reads it exactly.
pub const MIN_Q: i64 = -(1 << 53);

/// The price of a single unit counts as 0 below this many doublings (a millionth of a millionth of
/// the base price).
const LEAST_DOUBLINGS: i64 = -40;

/// `GameState::market`: `q` for each material whose price has moved.
pub type Traded = BTreeMap<SupplyKind, i64>;

/// Bits after the point in [`CURVE`].
const SCALE: u32 = 40;

/// The area under 2^(x / [`DOUBLING`]) from minus infinity to `r`, for `r` below a doubling:
/// `DOUBLING` / ln 2 × 2^(r / `DOUBLING`), in units of 2^-[`SCALE`]. Whole doublings shift it
/// ([`curve`]).
const CURVE: [u64; DOUBLING as usize] = {
    // 360 / ln 2 in units of 2^-60, and 2^(1 / 360) in units of 2^-56.
    let mut area: u128 = 598_793_089_402_994_512_128;
    let step: u128 = 72_196_468_017_800_490;
    let mut table = [0; DOUBLING as usize];
    let mut r = 0;
    while r < table.len() {
        table[r] = (area >> (60 - SCALE)) as u64;
        area = (area * step) >> 56;
        r += 1;
    }
    table
};

fn curve(q: i64) -> u128 {
    let value = u128::from(CURVE[q.rem_euclid(DOUBLING) as usize]);
    let doublings = q.div_euclid(DOUBLING);
    if doublings >= 0 {
        value << doublings
    } else {
        // So far down that the price is 0 in every unit used here.
        value
            .checked_shr(doublings.unsigned_abs().min(1 << 20) as u32)
            .unwrap_or(0)
    }
}

/// The price of a material before anyone trades it.
pub fn base_price(kind: SupplyKind) -> i32 {
    match kind {
        SupplyKind::Iron => 4,
        SupplyKind::Niter | SupplyKind::Coal | SupplyKind::Steel => 6,
        SupplyKind::Oil => 8,
        SupplyKind::Silicon => 10,
        SupplyKind::Munitions => 14,
        SupplyKind::Machines | SupplyKind::Microchips => 16,
    }
}

/// A middle price as an exact fraction of Gold per unit.
#[derive(Clone, Copy)]
struct Rate {
    num: u128,
    den: u128,
}

impl Rate {
    /// The average middle price while `q` moves by `net`; at `q` itself when `net` is 0. None above
    /// [`MAX_Q`], where nobody can pay.
    fn over(kind: SupplyKind, q: i64, net: i64) -> Option<Self> {
        let to = q + net;
        if q.max(to) > MAX_Q {
            return None;
        }
        let (area, den) = if net == 0 {
            // Halvings go below the line, so a price that has halved is exactly half.
            let one = u128::from(CURVE[0]);
            match q.div_euclid(DOUBLING) {
                0.. => (curve(q), one),
                doublings @ LEAST_DOUBLINGS..0 => (
                    u128::from(CURVE[q.rem_euclid(DOUBLING) as usize]),
                    one << doublings.unsigned_abs(),
                ),
                _ => (0, one),
            }
        } else {
            let area = curve(q.max(to)) - curve(q.min(to));
            (area, u128::from(net.unsigned_abs()) << SCALE)
        };
        Some(Self {
            num: area * base_price(kind) as u128,
            den,
        })
    }

    /// What a buyer of `amount` pays: rounded up, and at least 1 Gold.
    fn cost(self, amount: i64) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let gold = (amount as u128 * self.num * BUY_PERCENT).div_ceil(self.den * 100);
        (gold as i64).max(1)
    }

    /// What a seller of `amount` gets, rounded down.
    fn receipt(self, amount: i64) -> i64 {
        (amount.max(0) as u128 * self.num * SELL_PERCENT / (self.den * 100)) as i64
    }

    /// Whether a seller gets at least 1 Gold a unit.
    fn sells_for_a_gold(self) -> bool {
        self.num * SELL_PERCENT >= self.den * 100
    }
}

/// The price of one unit now, in hundredths of Gold: buying (rounded up).
pub fn buy_price(kind: SupplyKind, q: i64) -> i64 {
    Rate::over(kind, q.min(MAX_Q), 0).map_or(0, |r| (r.num * BUY_PERCENT).div_ceil(r.den) as i64)
}

/// The price of one unit now, in hundredths of Gold: selling (rounded down).
pub fn sell_price(kind: SupplyKind, q: i64) -> i64 {
    Rate::over(kind, q.min(MAX_Q), 0).map_or(0, |r| (r.num * SELL_PERCENT / r.den) as i64)
}

/// The Gold for buying `amount` at the start of the turn. None when it is more than anyone can hold.
pub fn buy_total(kind: SupplyKind, q: i64, amount: i32) -> Option<i32> {
    let amount = i64::from(amount.clamp(0, MAX_STORED));
    let gold = Rate::over(kind, q, amount)?.cost(amount);
    (gold <= i64::from(MAX_GOLD)).then_some(gold as i32)
}

/// The Gold from selling `amount`.
pub fn sell_total(kind: SupplyKind, q: i64, amount: i32) -> i32 {
    let amount = i64::from(amount.clamp(0, MAX_STORED));
    Rate::over(kind, q.min(MAX_Q), -amount)
        .map_or(0, |r| r.receipt(amount).min(i64::from(MAX_GOLD)) as i32)
}

/// Net units of `kind` bought from the market so far: the `q` the price functions take.
pub fn traded(state: &GameState, kind: SupplyKind) -> i64 {
    state.market.get(&kind).copied().unwrap_or(0)
}

pub use crate::stockpile::needs;

/// Why `p` can't trade `kind` at all.
pub fn blocker(state: &GameState, p: PlayerId, kind: SupplyKind) -> Option<String> {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    if crate::data::no_gold_rules(rules.faction_rules_off, player.faction) {
        return Some(crate::data::INCA_NO_GOLD_REASON.into());
    }
    if kind.as_resource().is_none() && !rules.industry {
        return Some(format!("This game has no {}.", kind.name()));
    }
    needs(state, p, kind)
        .filter(|tech| !player.techs.contains(tech))
        .map(|tech| {
            format!(
                "You need {} to trade {}.",
                crate::data::tech_name_in(rules, tech),
                kind.name()
            )
        })
}

/// What `p` can sell now: free stock its open offers don't promise.
pub fn can_sell(state: &GameState, p: PlayerId, kind: SupplyKind) -> i32 {
    diplomacy::available_resource_for_new_deal(state, p, kind)
}

fn check_amount(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    amount: i32,
) -> Result<(), String> {
    if let Some(reason) = blocker(state, p, kind) {
        return Err(reason);
    }
    if !(1..=MOST_A_TURN).contains(&amount) {
        return Err(format!("Trade 1 to {MOST_A_TURN} {} a turn.", kind.name()));
    }
    if state.player(p).arriving.contains_key(&kind) {
        return Err(already_ordered(kind));
    }
    Ok(())
}

fn already_ordered(kind: SupplyKind) -> String {
    let name = kind.name();
    format!("You already have an order to buy or sell {name} this turn.")
}

/// Why `p` can't buy `amount` now, with the Gold its earlier orders leave.
pub(crate) fn check_purchase(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    amount: i32,
) -> Result<(), String> {
    check_amount(state, p, kind, amount)?;
    let player = state.player(p);
    if amount > MAX_STORED - stockpile::held(player, kind) {
        return Err(format!("You can't store that much {}.", kind.name()));
    }
    let cost = buy_total(kind, traded(state, kind), amount);
    if cost.is_none_or(|cost| cost > player.gold) {
        let cost = cost.map_or_else(|| "too much".into(), |cost| format!("{cost} Gold"));
        let have = player.gold;
        let name = kind.name();
        return Err(format!("{amount} {name} costs {cost}: you have {have}."));
    }
    Ok(())
}

/// Pay for a purchase [`check_purchase`] allows. It arrives at the end of the turn
/// (`stockpile::collect`).
pub(crate) fn buy(
    state: &mut GameState,
    p: PlayerId,
    kind: SupplyKind,
    amount: i32,
    events: &mut Vec<Event>,
) {
    let gold = buy_total(kind, traded(state, kind), amount).expect("checked");
    let player = state.player_mut(p);
    player.gold -= gold;
    player.arriving.insert(kind, amount);
    events.push(Event::MarketBought {
        player: p,
        kind,
        amount,
        gold,
    });
}

/// Check a `SetSellAbove`. Other orders pass.
pub(crate) fn check_rule(state: &GameState, p: PlayerId, order: &Order) -> Result<(), String> {
    // Clearing a rule is always allowed.
    let Order::SetSellAbove {
        kind,
        above: Some(above),
    } = *order
    else {
        return Ok(());
    };
    if let Some(reason) = blocker(state, p, kind) {
        return Err(reason);
    }
    if !(0..=MAX_STORED).contains(&above) {
        return Err("You can't keep that amount.".into());
    }
    Ok(())
}

/// Check a sale by hand. `ordered` holds the materials this list already sells by hand, and `given`
/// is what its other orders promise in deals.
fn check_sale(
    state: &GameState,
    p: PlayerId,
    kind: SupplyKind,
    amount: i32,
    given: i32,
    ordered: &mut BTreeSet<SupplyKind>,
) -> Result<(), String> {
    check_amount(state, p, kind, amount)?;
    if !ordered.insert(kind) {
        return Err(already_ordered(kind));
    }
    let left = can_sell(state, p, kind).saturating_sub(given).max(0);
    if amount > left {
        return Err(format!("You have {left} {} free to sell.", kind.name()));
    }
    Ok(())
}

/// How much `kind` the orders give away in deals. `start` is the turn's first state.
fn given<'a>(
    start: &GameState,
    orders: impl IntoIterator<Item = &'a Order>,
    kind: SupplyKind,
) -> i32 {
    orders
        .into_iter()
        .flat_map(|o| diplomacy::resources_given(start, o))
        .filter(|&(r, _)| r == kind)
        .map(|(_, n)| n)
        .fold(0, i32::saturating_add)
}

/// Check a list's sales by hand (`MarketBuy` and `SetSellAbove` are city-phase orders,
/// `rules::cities`). `state` is what the list's unit and city orders and aircraft upgrades leave.
/// `refused` are the orders already turned down, which give nothing away.
pub(crate) fn validate_orders(
    start: &GameState,
    state: &GameState,
    p: PlayerId,
    orders: &[Order],
    refused: &BTreeSet<usize>,
) -> Vec<OrderError> {
    let mut errors = Vec::new();
    let mut ordered = BTreeSet::new();
    for (index, order) in orders.iter().enumerate() {
        let Order::MarketSell { kind, amount } = *order else {
            continue;
        };
        let kept = (orders.iter().enumerate())
            .filter(|(i, _)| !refused.contains(i))
            .map(|(_, o)| o);
        let given = given(start, kept, kind);
        let result = check_sale(state, p, kind, amount, given, &mut ordered);
        if let Err(message) = result {
            errors.push(OrderError { index, message });
        }
    }
    errors
}

/// How many of `offered` units a standing rule sells after `by_hand` more: within the turn's limit,
/// and while the last unit still brings at least 1 Gold.
pub fn standing_sale(kind: SupplyKind, q: i64, by_hand: i32, offered: i32) -> i32 {
    let most = offered.min(MOST_A_TURN - by_hand).max(0);
    let pays = |n: i32| {
        let after = q.min(MAX_Q) - i64::from(by_hand + n);
        Rate::over(kind, after, 0).is_some_and(Rate::sells_for_a_gold)
    };
    (1..=most).take_while(|&n| pays(n)).last().unwrap_or(0)
}

/// What an empire sells of one material this turn, already out of its stockpile.
pub(crate) struct Sale {
    amount: i32,
    standing: i32,
    gold: i32,
}

/// The turn's sales, from [`take_sales`] until [`settle`] pays for them.
pub(crate) type Sales = BTreeMap<(SupplyKind, PlayerId), Sale>;

/// Take every hand order and standing sale out of the stockpiles, at the price the turn began with.
///
/// `rules::resolve_turn` calls this once the turn's purchases and upgrades are paid, on the same
/// state [`validate_orders`] checks. So a sale brings what its ticket said, and a build that starts
/// later in the turn waits instead of taking what was sold.
///
/// Nothing is sold in a game that is already over.
pub(crate) fn take_sales(
    start: &GameState,
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Sales {
    let mut sales = Sales::new();
    if state.finished {
        return sales;
    }
    let players: Vec<PlayerId> = (state.players.iter().filter(|p| p.alive))
        .map(|p| p.id)
        .collect();
    for p in players {
        let list = orders.get(&p).copied().unwrap_or(&[]);
        let mut by_hand = BTreeMap::new();
        let mut ordered = BTreeSet::new();
        for order in list {
            let Order::MarketSell { kind, amount } = *order else {
                continue;
            };
            let given = given(start, list, kind);
            match check_sale(state, p, kind, amount, given, &mut ordered) {
                Ok(()) => {
                    by_hand.insert(kind, amount);
                }
                Err(reason) => events.push(Event::OrderFailed { player: p, reason }),
            }
        }
        for kind in SupplyKind::ALL {
            let player = state.player(p);
            // Buying a material pauses its rule.
            let rule = (player.sell_above.get(&kind).copied())
                .filter(|_| !player.arriving.contains_key(&kind));
            let hand = by_hand.get(&kind).copied().unwrap_or(0);
            if hand == 0 && rule.is_none() {
                continue;
            }
            let q = traded(state, kind);
            let offered = rule.map_or(0, |above| {
                let left = can_sell(state, p, kind).saturating_sub(given(start, list, kind));
                left.saturating_sub(hand).saturating_sub(above)
            });
            let standing = standing_sale(kind, q, hand, offered);
            let amount = hand + standing;
            // A rule that finds no buyer at 1 Gold a unit is no news: the market view says so.
            if amount == 0 {
                continue;
            }
            stockpile::add(state, p, kind, -amount);
            let gold = sell_total(kind, q, amount);
            let sale = Sale {
                amount,
                standing,
                gold,
            };
            sales.insert((kind, p), sale);
        }
    }
    sales
}

/// End of turn: pay for the turn's sales, then move each price by all its trades.
///
/// `rules::resolve_turn` calls this before `stockpile::collect`, which stores what was bought.
pub(crate) fn settle(state: &mut GameState, sales: &Sales, events: &mut Vec<Event>) {
    let mut net: BTreeMap<SupplyKind, i64> = BTreeMap::new();
    for player in &state.players {
        for (&kind, &amount) in &player.arriving {
            *net.entry(kind).or_default() += i64::from(amount);
        }
    }
    for (&(kind, p), sale) in sales {
        let player = state.player_mut(p);
        // An empire that fell this turn sells nothing.
        if !player.alive {
            continue;
        }
        *net.entry(kind).or_default() -= i64::from(sale.amount);
        player.gold = credit_gold(player.gold, sale.gold);
        events.push(Event::MarketSold {
            player: p,
            kind,
            amount: sale.amount,
            standing: sale.standing,
            gold: sale.gold,
        });
    }
    for (kind, net) in net {
        let q = traded(state, kind) + net;
        if q == 0 {
            state.market.remove(&kind);
        } else {
            state.market.insert(kind, q);
        }
    }
}

/// What a standing sale does this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingSale {
    /// "Sell everything above this."
    pub above: i32,
    /// What it offers now.
    pub offered: i32,
    /// What sells: less than `offered` past [`MOST_A_TURN`], or when more would pay under 1 Gold.
    pub sold: i32,
    pub gold: i32,
}

/// One material at the world market (`PlayerView::market`). [`buy_total`] and [`sell_total`] price
/// any amount from `kind` and `q`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketView {
    pub kind: SupplyKind,
    /// Why the viewer can't trade it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    /// Net units bought by everyone so far. The price doubles every [`DOUBLING`].
    pub q: i64,
    /// The price of one unit now, in hundredths of Gold.
    pub buy_price: i64,
    pub sell_price: i64,
    /// What the viewer can sell by hand: free stock its open offers don't promise.
    pub can_sell: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing: Option<StandingSale>,
}

/// Every material the game has, in `SupplyKind` order.
pub fn views(state: &GameState, p: PlayerId) -> Vec<MarketView> {
    let industry = state.setup.rule_experiments.industry;
    SupplyKind::ALL
        .into_iter()
        .filter(|kind| industry || kind.as_resource().is_some())
        .map(|kind| {
            let q = traded(state, kind);
            let can_sell = can_sell(state, p, kind);
            MarketView {
                kind,
                blocked: blocker(state, p, kind),
                q,
                buy_price: buy_price(kind, q),
                sell_price: sell_price(kind, q),
                can_sell,
                standing: state.player(p).sell_above.get(&kind).map(|&above| {
                    let offered = (can_sell - above).max(0);
                    let sold = standing_sale(kind, q, 0, offered);
                    StandingSale {
                        above,
                        offered,
                        sold,
                        gold: sell_total(kind, q, sold),
                    }
                }),
            }
        })
        .collect()
}
