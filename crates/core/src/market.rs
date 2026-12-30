//! The world market (maintainer, 2026-12-30, #4202; `docs/design/decisions/2026-12/30-world-market.md`):
//! any strategic resource or good can be bought or sold for Gold, at a price that only trades move.
//!
//! - **Price.** Each material stores `q`, the net units bought from the market so far
//!   (`GameState::market`). The middle price is base × 2^(q / 60). A trade is priced at the average
//!   over the move it causes: buyers pay [`BUY_PERCENT`], sellers get [`SELL_PERCENT`].
//! - **No free Gold.** The middle value of a move is `curve(to) - curve(from)`, one stored function
//!   of `q`, so the values of any sequence of moves that ends where it began add up to exactly 0.
//!   Purchases cost more than that value and round up; sales pay less and round down.
//! - **Clearing.** [`settle`] nets every order for a material at the end of the turn.
//! - **Not the works' reserve.** `stockpile::reserve` is what an empire's own works leave alone.
//!   `Player::sell_above` is what the market leaves alone. Neither changes the other. The sale comes
//!   first, so a `sell_above` below the reserve can leave the works nothing to use.
//!
//! Direct deals (`diplomacy`) never touch `q`.

use crate::diplomacy;
use crate::events::{BuyShort, Event, SellShort};
use crate::industry::SupplyKind;
use crate::orders::{Order, OrderError};
use crate::resources;
use crate::rng;
use crate::state::GameState;
use crate::stockpile;
use crate::types::*;
use crate::validation::{MAX_GOLD, MAX_STORED, credit_gold};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Net units bought that double the price.
pub const DOUBLING: i64 = 60;
/// Buyers pay this percent of the middle price, and sellers get [`SELL_PERCENT`].
pub const BUY_PERCENT: u128 = 120;
pub const SELL_PERCENT: u128 = 80;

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

/// The area under 2^(x / 60) from minus infinity to `r`, for `r` in 0..60:
/// 60 / ln 2 × 2^(r / 60), in units of 2^-[`SCALE`]. Whole doublings shift it ([`curve`]).
#[rustfmt::skip]
const CURVE: [u64; DOUBLING as usize] = [
    95_175_598_367_531, 96_281_485_550_963, 97_400_222_524_502, 98_531_958_595_520,
    99_676_844_806_252, 100_835_033_953_962, 102_006_680_611_333, 103_191_941_147_093,
    104_390_973_746_891, 105_603_938_434_403, 106_830_997_092_689, 108_072_313_485_803,
    109_328_053_280_642, 110_598_384_069_061, 111_883_475_390_241, 113_183_498_753_309,
    114_498_627_660_236, 115_829_037_628_986, 117_174_906_216_946, 118_536_413_044_617,
    119_913_739_819_593, 121_307_070_360_807, 122_716_590_623_065, 124_142_488_721_865,
    125_584_954_958_501, 127_044_181_845_461, 128_520_364_132_121, 130_013_698_830_736,
    131_524_385_242_731, 133_052_624_985_306, 134_598_622_018_337, 136_162_582_671_600,
    137_744_715_672_309, 139_345_232_172_968, 140_964_345_779_560, 142_602_272_580_045,
    144_259_231_173_207, 145_935_442_697_825, 147_631_130_862_187, 149_346_521_973_946,
    151_081_844_970_322, 152_837_331_448_659, 154_613_215_697_332, 156_409_734_727_015,
    158_227_128_302_315, 160_065_638_973_769, 161_925_512_110_213, 163_806_995_931_536,
    165_710_341_541_800, 167_635_802_962_756, 169_583_637_167_747, 171_554_104_116_000,
    173_547_466_787_326, 175_563_991_217_211, 177_603_946_532_327, 179_667_604_986_445,
    181_755_241_996_774, 183_867_136_180_717, 186_003_569_393_055, 188_164_826_763_562,
];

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

    /// The most units, up to `want`, whose [`Self::cost`] is at most `gold`.
    fn affordable(self, gold: i64, want: i64) -> i64 {
        if gold < 1 {
            return 0;
        }
        let units = (gold as u128 * self.den * 100).checked_div(self.num * BUY_PERCENT);
        units.map_or(want, |n| n.min(want as u128) as i64)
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

/// The Gold for buying `amount` if nobody else trades. None when it is more than anyone can hold.
pub fn buy_total(kind: SupplyKind, q: i64, amount: i32) -> Option<i32> {
    let amount = i64::from(amount.clamp(0, MAX_STORED));
    let gold = Rate::over(kind, q, amount)?.cost(amount);
    (gold <= i64::from(MAX_GOLD)).then_some(gold as i32)
}

/// The Gold from selling `amount` by hand if nobody else trades.
pub fn sell_total(kind: SupplyKind, q: i64, amount: i32) -> i32 {
    let amount = i64::from(amount.clamp(0, MAX_STORED));
    Rate::over(kind, q.min(MAX_Q), -amount)
        .map_or(0, |r| r.receipt(amount).min(i64::from(MAX_GOLD)) as i32)
}

/// Net units of `kind` bought from the market so far: the `q` the price functions take.
pub fn traded(state: &GameState, kind: SupplyKind) -> i64 {
    state.market.get(&kind).copied().unwrap_or(0)
}

/// The technology that reveals a raw resource, or that opens the building that makes a good.
pub fn needs(state: &GameState, p: PlayerId, kind: SupplyKind) -> Option<TechId> {
    let rules = state.setup.rule_experiments;
    match kind.as_resource() {
        Some(r) => resources::revealed_by(rules, r),
        None => {
            let works = stockpile::works_that_make(kind);
            rules
                .building_stats_for(state.player(p).faction, works)
                .requires
        }
    }
}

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
    let promised = kind
        .as_resource()
        .map_or(0, |r| diplomacy::promised(state, p, r));
    (stockpile::free(state, p, kind, None) - promised).max(0)
}

/// Check a `MarketBuy`, `MarketSell` or `SetSellAbove` on its own. `ordered` holds the materials
/// this list already buys or sells by hand: one such order each. Other orders pass.
pub(crate) fn check_order(
    state: &GameState,
    p: PlayerId,
    order: &Order,
    ordered: &mut BTreeSet<SupplyKind>,
) -> Result<(), String> {
    let (kind, amount) = match *order {
        Order::MarketBuy { kind, amount, .. } | Order::MarketSell { kind, amount } => {
            (kind, amount)
        }
        // Clearing a rule is always allowed.
        Order::SetSellAbove { above: None, .. } => return Ok(()),
        Order::SetSellAbove {
            kind,
            above: Some(above),
        } => {
            if let Some(reason) = blocker(state, p, kind) {
                return Err(reason);
            }
            return if (0..=MAX_STORED).contains(&above) {
                Ok(())
            } else {
                Err("You can't keep that amount.".into())
            };
        }
        _ => return Ok(()),
    };
    if let Some(reason) = blocker(state, p, kind) {
        return Err(reason);
    }
    let name = kind.name();
    if amount < 1 {
        return Err(format!("Trade at least 1 {name}."));
    }
    if let Order::MarketBuy { max_gold, .. } = *order {
        if max_gold < 1 {
            return Err("Any purchase costs at least 1 Gold.".into());
        }
        if amount > MAX_STORED - stockpile::held(state.player(p), kind) {
            return Err(format!("You can't store that much {name}."));
        }
    }
    if !ordered.insert(kind) {
        return Err(format!(
            "You already have an order to buy or sell {name} this turn."
        ));
    }
    Ok(())
}

/// Check a list's purchases and sales by hand (`SetSellAbove` is a city-phase setting,
/// `rules::cities`). `state` is what the list's unit and city orders leave. `refused` are the orders
/// already turned down, which spend nothing. Also returns the Gold the valid purchases may spend.
pub(crate) fn validate_orders(
    start: &GameState,
    state: &GameState,
    p: PlayerId,
    orders: &[Order],
    refused: &BTreeSet<usize>,
) -> (Vec<OrderError>, i32) {
    let mut errors = Vec::new();
    let mut committed = 0;
    if !orders
        .iter()
        .any(|o| matches!(o, Order::MarketBuy { .. } | Order::MarketSell { .. }))
    {
        return (errors, committed);
    }
    // What the list's other orders give away after the city phase.
    let valid = || {
        orders
            .iter()
            .enumerate()
            .filter(|(i, _)| !refused.contains(i))
            .map(|(_, o)| o)
    };
    let gold_out: i64 = valid()
        .map(|o| i64::from(gold_after_cities(start, p, o)))
        .sum();
    let mut gold = (i64::from(state.player(p).gold) - gold_out).max(0) as i32;
    let mut ordered = BTreeSet::new();
    for (index, order) in orders.iter().enumerate() {
        let result = match *order {
            Order::MarketBuy { max_gold, .. } => check_order(state, p, order, &mut ordered)
                .and_then(|()| {
                    if max_gold > gold {
                        return Err(format!("You have {gold} Gold left to spend."));
                    }
                    gold -= max_gold;
                    committed += max_gold;
                    Ok(())
                }),
            Order::MarketSell { kind, amount } => check_order(state, p, order, &mut ordered)
                .and_then(|()| {
                    let given: i32 = valid()
                        .flat_map(|o| diplomacy::resources_given(start, o))
                        .filter(|&(r, _)| SupplyKind::from_resource(r) == Some(kind))
                        .map(|(_, n)| n)
                        .sum();
                    let left = (can_sell(state, p, kind) - given).max(0);
                    if amount > left {
                        return Err(format!("You have {left} {} free to sell.", kind.name()));
                    }
                    Ok(())
                }),
            _ => Ok(()),
        };
        if let Err(message) = result {
            errors.push(OrderError { index, message });
        }
    }
    (errors, committed)
}

/// Gold `order` pays after the city phase and before the market. A new offer pays nothing until the
/// other side accepts it.
fn gold_after_cities(start: &GameState, p: PlayerId, order: &Order) -> i32 {
    match order {
        Order::GiveGold { amount, .. } => *amount,
        Order::BuyCity { city } => crate::buy_city::price(start, p, *city),
        Order::ProposeTreaty { .. } => 0,
        _ => start.diplomacy.as_ref().map_or(0, |d| {
            diplomacy::order_cost(start, d, start.team_of(p), order, start.turn + 1)
        }),
    }
}

/// One empire's purchase: at most `want` units for at most `gold`.
#[derive(Clone, Copy)]
struct Bid {
    want: i64,
    gold: i64,
}

/// The largest total purchase that the buyers can pay for at the average price it makes, with
/// `supply` units sold in the same turn. A larger total never lowers that price, so a binary search
/// finds it.
fn largest_purchase(kind: SupplyKind, q: i64, bids: &[Bid], supply: i64) -> i64 {
    let fits = |total: i64| {
        Rate::over(kind, q, total - supply).is_some_and(|rate| {
            let paid_for: i64 = bids.iter().map(|b| rate.affordable(b.gold, b.want)).sum();
            paid_for >= total
        })
    };
    largest(bids.iter().map(|b| b.want).sum(), fits)
}

/// The most of `offered` that standing sales can sell beside `by_hand` units sold by hand, with both
/// the last unit and the average paying at least 1 Gold. More supply never raises the net move, so
/// a binary search finds it.
fn largest_standing_sale(
    kind: SupplyKind,
    q: i64,
    bids: &[Bid],
    by_hand: i64,
    offered: i64,
) -> i64 {
    largest(offered, |total| {
        let supply = by_hand + total;
        let net = largest_purchase(kind, q, bids, supply) - supply;
        let pays = |rate: Option<Rate>| rate.is_some_and(Rate::sells_for_a_gold);
        pays(Rate::over(kind, q, net)) && pays(Rate::over(kind, q + net, 0))
    })
}

/// The largest number in `1..=most` that fits, when every smaller one does too; 0 if none does.
fn largest(most: i64, fits: impl Fn(i64) -> bool) -> i64 {
    let (mut low, mut high) = (0, most);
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

/// Share `total` in proportion to `caps`, rounding down. The units left over go one each to those
/// still below their cap, in the order `draw` puts them.
fn share(total: i64, caps: &[i64], draw: impl FnOnce(&[usize]) -> Vec<usize>) -> Vec<i64> {
    let sum: i64 = caps.iter().sum();
    if sum == 0 {
        return vec![0; caps.len()];
    }
    let mut out: Vec<i64> = caps
        .iter()
        .map(|&cap| (i128::from(total) * i128::from(cap) / i128::from(sum)) as i64)
        .collect();
    let left = (total - out.iter().sum::<i64>()) as usize;
    if left > 0 {
        let below: Vec<usize> = (0..caps.len()).filter(|&i| out[i] < caps[i]).collect();
        for i in draw(&below).into_iter().take(left) {
            out[i] += 1;
        }
    }
    out
}

/// End of turn: settle every empire's orders and standing sales, one material at a time.
///
/// `rules::resolve_turn` calls this after `diplomacy::resolve_boundary` (and limited wars'
/// settlements) and before `stockpile::collect`:
/// - After the city phase, so what a build has set aside is no longer free, and bought goods can't
///   be used in the turn they were ordered.
/// - After deals, so an agreed deal takes its materials and Gold first. A sale is then capped at
///   what is still free and not promised in an open offer, and a purchase at the Gold in the
///   treasury. Nothing is sold twice. Gold from this turn's sales pays for nothing this turn.
/// - Before `collect`, so an empire can sell all it saw in stock before its works use any, as with
///   deals. Goods bought are returned instead of stored: the caller adds them after `collect`, so
///   the works don't use them before their owner has seen them arrive.
///
/// With limited wars, scoring comes after this; otherwise the game may already be over, and then
/// nothing trades.
#[must_use]
pub(crate) fn settle(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Vec<(PlayerId, SupplyKind, i32)> {
    let mut arriving = Vec::new();
    if state.finished {
        return arriving;
    }
    let mut buys = BTreeMap::new();
    let mut sales = BTreeMap::new();
    for (&p, list) in orders {
        let mut ordered = BTreeSet::new();
        for order in list.iter().filter(|_| state.player(p).alive) {
            match *order {
                Order::MarketBuy { .. } | Order::MarketSell { .. } => {}
                _ => continue,
            }
            if let Err(reason) = check_order(state, p, order, &mut ordered) {
                events.push(Event::OrderFailed { player: p, reason });
                continue;
            }
            match *order {
                Order::MarketBuy {
                    kind,
                    amount,
                    max_gold,
                } => {
                    buys.insert((kind, p), (amount, max_gold));
                }
                Order::MarketSell { kind, amount } => {
                    sales.insert((kind, p), amount);
                }
                _ => {}
            }
        }
    }
    let mut purse: BTreeMap<PlayerId, i32> = state.players.iter().map(|p| (p.id, p.gold)).collect();
    for kind in SupplyKind::ALL {
        settle_one(
            state,
            kind,
            &buys,
            &sales,
            &mut purse,
            &mut arriving,
            events,
        );
    }
    arriving
}

struct Seller {
    player: PlayerId,
    /// Ordered by hand, and how much of that is in stock.
    asked: i32,
    by_hand: i32,
    /// What the standing rule offers on top.
    standing: i32,
}

fn sellers(
    state: &GameState,
    kind: SupplyKind,
    buys: &BTreeMap<(SupplyKind, PlayerId), (i32, i32)>,
    sales: &BTreeMap<(SupplyKind, PlayerId), i32>,
) -> Vec<Seller> {
    state
        .players
        .iter()
        .filter(|p| p.alive)
        .filter_map(|p| {
            let asked = sales.get(&(kind, p.id)).copied().unwrap_or(0);
            // Ordering a purchase pauses the standing sale, even if none of it is filled.
            let rule = p.sell_above.get(&kind).copied();
            let rule = rule.filter(|_| !buys.contains_key(&(kind, p.id)));
            if asked == 0 && rule.is_none() {
                return None;
            }
            let stock = can_sell(state, p.id, kind);
            let by_hand = asked.min(stock);
            Some(Seller {
                player: p.id,
                asked,
                by_hand,
                standing: rule.map_or(0, |above| (stock - by_hand - above).max(0)),
            })
        })
        .collect()
}

fn settle_one(
    state: &mut GameState,
    kind: SupplyKind,
    buys: &BTreeMap<(SupplyKind, PlayerId), (i32, i32)>,
    sales: &BTreeMap<(SupplyKind, PlayerId), i32>,
    purse: &mut BTreeMap<PlayerId, i32>,
    arriving: &mut Vec<(PlayerId, SupplyKind, i32)>,
    events: &mut Vec<Event>,
) {
    let sellers = sellers(state, kind, buys, sales);
    // (buyer, the most Gold it allowed) beside what it can really pay.
    let buyers: Vec<(PlayerId, i32)> = buys
        .iter()
        .filter(|((k, _), _)| *k == kind)
        .map(|(&(_, p), &(_, max_gold))| (p, max_gold))
        .collect();
    let bids: Vec<Bid> = buyers
        .iter()
        .map(|&(p, max_gold)| Bid {
            want: i64::from(buys[&(kind, p)].0),
            gold: i64::from(max_gold.min(purse[&p])),
        })
        .collect();
    if sellers.is_empty() && buyers.is_empty() {
        return;
    }
    let q = traded(state, kind);
    let by_hand: i64 = sellers.iter().map(|s| i64::from(s.by_hand)).sum();
    let offers: Vec<i64> = sellers.iter().map(|s| i64::from(s.standing)).collect();
    let standing = largest_standing_sale(kind, q, &bids, by_hand, offers.iter().sum());
    let supply = by_hand + standing;
    let bought = largest_purchase(kind, q, &bids, supply);
    let net = bought - supply;
    let rate = Rate::over(kind, q, net).expect("a total that buyers can pay for has a price");

    let draw = |side: u64, players: Vec<PlayerId>| {
        let state = &*state;
        move |below: &[usize]| -> Vec<usize> {
            let below: Vec<PlayerId> = below.iter().map(|&i| players[i]).collect();
            let parts = [
                u64::from(state.turn),
                rng::purpose::MARKET,
                kind as u64,
                side,
            ];
            rng::seeded_order(state.dice_seed(), &parts, &below)
                .into_iter()
                .map(|p| players.iter().position(|q| *q == p).expect("a trader"))
                .collect()
        }
    };
    let caps: Vec<i64> = bids
        .iter()
        .map(|b| rate.affordable(b.gold, b.want))
        .collect();
    let got = share(bought, &caps, draw(0, buyers.iter().map(|b| b.0).collect()));
    let sold = share(
        standing,
        &offers,
        draw(1, sellers.iter().map(|s| s.player).collect()),
    );

    for (s, sold_by_rule) in sellers.iter().zip(sold) {
        let filled = s.by_hand + sold_by_rule as i32;
        // A rule that finds no buyer at 1 Gold a unit is no news: the market view says so.
        if filled == 0 && s.asked == 0 {
            continue;
        }
        let asked = s.asked + s.standing;
        let gold = rate.receipt(i64::from(filled)).min(i64::from(MAX_GOLD)) as i32;
        stockpile::add(state, s.player, kind, -filled);
        let p = state.player_mut(s.player);
        p.gold = credit_gold(p.gold, gold);
        events.push(Event::MarketSold {
            player: s.player,
            kind,
            asked,
            filled,
            standing: sold_by_rule as i32,
            gold,
            short: (filled < asked).then_some(if s.by_hand < s.asked {
                SellShort::Stock
            } else {
                SellShort::Price
            }),
        });
    }
    for (i, &(p, max_gold)) in buyers.iter().enumerate() {
        let (bid, filled) = (bids[i], got[i]);
        let gold = rate.cost(filled) as i32;
        state.player_mut(p).gold -= gold;
        *purse.get_mut(&p).expect("a player") -= gold;
        if filled > 0 {
            arriving.push((p, kind, filled as i32));
        }
        let short = (filled < bid.want).then_some(if bid.gold < i64::from(max_gold) {
            BuyShort::Treasury
        } else {
            BuyShort::Limit
        });
        // Named only when their buying is what cut this purchase.
        let crowded = short.is_some() && largest_purchase(kind, q, &[bid], supply) > filled;
        events.push(Event::MarketBought {
            player: p,
            kind,
            asked: bid.want as i32,
            filled: filled as i32,
            gold,
            max_gold,
            short,
            rivals: buyers
                .iter()
                .enumerate()
                .filter(|&(j, _)| crowded && j != i && got[j] > 0)
                .map(|(_, b)| b.0)
                .collect(),
            unmet_rivals: false,
        });
    }
    if q + net == 0 {
        state.market.remove(&kind);
    } else {
        state.market.insert(kind, q + net);
    }
}

/// What a standing sale does at the end of this turn if nobody else trades.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingSale {
    /// "Sell everything above this."
    pub above: i32,
    /// What it offers now.
    pub offered: i32,
    /// What sells: less than `offered` when more would pay under 1 Gold a unit.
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
                    let sold = largest_standing_sale(kind, q, &[], 0, i64::from(offered)) as i32;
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
