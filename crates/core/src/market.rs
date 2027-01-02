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
//!   move is worth. With at most [`MOST_A_TURN`] each a turn, four of them gain at most
//!   2^(3 × 50 / 360) = 1.33, and the margin between the two prices is 1.35.
//! - **Public.** Everyone sees who traded what in the last [`NEWS_TURNS`] turns ([`MarketNews`]),
//!   without the name of an empire they have not met.
//!
//! Direct deals (`diplomacy`) never touch `q`.

use crate::diplomacy;
use crate::events::Event;
use crate::experiments::FactionRule;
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
pub const BUY_PERCENT: u128 = 115;
pub const SELL_PERCENT: u128 = 85;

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

/// How many turns of trades the market shows.
pub const NEWS_TURNS: u32 = 20;

/// How many turns of upkeep and payments standing purchases leave in the treasury: this turn's and the
/// next one's. Nothing bought now can be sold before both are paid.
pub const RESERVE_TURNS: i32 = 2;

/// How many new units from each city the reserve has room for: one a turn.
pub const RESERVE_RECRUITS: i32 = 2;

/// One empire's trade in one turn (`GameState::market_trades`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    pub turn: u32,
    pub player: PlayerId,
    pub kind: SupplyKind,
    /// Units bought, or sold when negative.
    pub amount: i32,
}

/// A standing purchase: buy enough to have `keep` free, at `price` Gold a unit or less.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuyRule {
    pub keep: i32,
    pub price: i32,
}

/// `Player::buy_rules`.
pub type BuyRules = BTreeMap<SupplyKind, BuyRule>;

impl BuyRule {
    pub(crate) fn check(self) -> Result<(), String> {
        if !(1..=MAX_STORED).contains(&self.keep) {
            return Err("You can't keep that amount.".into());
        }
        if !(1..=MAX_GOLD).contains(&self.price) {
            return Err("Pay at least 1 Gold each.".into());
        }
        Ok(())
    }
}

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
        standing: false,
    });
}

/// Check a `SetSellAbove` or a `SetStandingBuy`. Other orders pass.
pub(crate) fn check_rule(state: &GameState, p: PlayerId, order: &Order) -> Result<(), String> {
    // Clearing a rule is always allowed.
    let (kind, rule) = match *order {
        Order::SetSellAbove {
            kind,
            above: Some(above),
        } => (
            kind,
            ((0..=MAX_STORED).contains(&above).then_some(()))
                .ok_or_else(|| "You can't keep that amount.".into()),
        ),
        Order::SetStandingBuy {
            kind,
            rule: Some(rule),
        } => (kind, rule.check()),
        _ => return Ok(()),
    };
    blocker(state, p, kind).map_or(rule, Err)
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

/// Check a list's sales by hand (`MarketBuy` and the standing rules are city-phase orders,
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

/// How many units a standing purchase buys of the `missing`, for how much: as many as cost at most
/// `price` Gold each on average, within the turn's limit and `gold`.
pub fn standing_purchase(
    kind: SupplyKind,
    q: i64,
    missing: i32,
    price: i32,
    gold: i32,
) -> (i32, i32) {
    (1..=missing.min(MOST_A_TURN))
        .filter_map(|n| Some((n, buy_total(kind, q, n)?)))
        .rfind(|&(n, cost)| cost <= gold && i64::from(cost) <= i64::from(price) * i64::from(n))
        .unwrap_or((0, 0))
}

/// The least a standing sale leaves: never what the standing purchase would buy back.
pub(crate) fn kept(above: i32, buy: Option<BuyRule>) -> i32 {
    buy.map_or(above, |rule| above.max(rule.keep))
}

/// What an empire has promised and not yet signed: Gold paid once, and Gold each turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pledge {
    pub gold: i32,
    pub a_turn: i32,
}

impl Pledge {
    fn new(gold: i32, a_turn: i32) -> Self {
        Self {
            gold: gold.max(0),
            a_turn: a_turn.max(0),
        }
    }

    fn plus(self, other: Self) -> Self {
        Self {
            gold: self.gold.saturating_add(other.gold),
            a_turn: self.a_turn.saturating_add(other.a_turn),
        }
    }

    /// What `p` pays under `offer`, its own or one that it accepts.
    fn offer(offer: &diplomacy::PeaceProposal, p: PlayerId) -> Self {
        let side = if offer.proposer == p { 1 } else { -1 };
        let peace = offer.settlement.as_ref().and_then(|s| s.concession);
        Self::new(side * offer.gold, side * offer.gold_per_turn).plus(Self::peace(peace, p))
    }

    fn peace(c: Option<crate::concessions::Concession>, p: PlayerId) -> Self {
        c.filter(|c| c.payer == p)
            .map_or_else(Self::default, |c| Self::new(c.gold, c.gold_per_turn))
    }

    /// The open offers of `p`.
    fn open(state: &GameState, p: PlayerId) -> Self {
        (state.diplomacy.iter())
            .flat_map(|d| &d.proposals)
            .filter(|o| o.proposer == p)
            .map(|o| Self::offer(o, p))
            .fold(Self::default(), Self::plus)
    }

    /// The orders and open offers of `p`, apart from what it has already paid. `start` is the turn's
    /// first state.
    fn all(start: &GameState, p: PlayerId, orders: &[Order]) -> Self {
        let offer = |id: diplomacy::ProposalId| {
            (start.diplomacy.iter().flat_map(|d| &d.proposals)).find(|o| o.id == id)
        };
        let ordered = orders.iter().map(|order| match order {
            Order::GiveGold { amount, .. } => Self::new(*amount, 0),
            Order::ProposeTreaty {
                gold,
                gold_per_turn,
                ..
            } => Self::new(*gold, *gold_per_turn),
            Order::ProposeSettlement { concession, .. } => Self::peace(*concession, p),
            Order::BreakTreaty { .. } | Order::DeclareWar { .. } => {
                let cost = (start.diplomacy.as_ref()).map_or(0, |d| {
                    diplomacy::order_cost(start, d, start.team_of(p), order, start.turn + 1)
                });
                Self::new(cost, 0)
            }
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => offer(*proposal).map_or_else(Self::default, |o| Self::offer(o, p)),
            Order::WithdrawProposal { proposal } => offer(*proposal)
                .filter(|o| o.proposer == p)
                .map_or_else(Self::default, |o| {
                    let was = Self::offer(o, p);
                    Self {
                        gold: -was.gold,
                        a_turn: -was.a_turn,
                    }
                }),
            _ => Self::default(),
        });
        ordered.fold(Self::open(start, p), Self::plus)
    }
}

/// The Gold standing purchases leave in the treasury of `p`: [`RESERVE_TURNS`] turns of its upkeep,
/// with [`RESERVE_RECRUITS`] new units from each city, and of what it pays each turn under deals and
/// Peace. It counts no income, so no order of the turn can make it too small for what `p` has now.
pub fn upkeep_reserve(state: &GameState, p: PlayerId) -> i32 {
    let recruits = state.cities_of(p).count() as i32 * RESERVE_RECRUITS;
    let units = crate::economy::upkeep_unit_count(state, p) as i32 + recruits;
    let upkeep = crate::economy::upkeep_breakdown_with_military(state, p, units).total;
    let owed = state.diplomacy.as_ref().map_or(0, |d| {
        let peace = (crate::concessions::gold_due(state, d).into_iter())
            .filter(|&(i, _)| d.concessions[i].terms.payer == p)
            .map(|(_, gold)| gold);
        let deals = (d.gpt_deals.iter())
            .filter(|g| g.from == p && g.turns_left > 0)
            .map(|g| g.gold_per_turn);
        peace.chain(deals).fold(0, i32::saturating_add)
    });
    upkeep.saturating_add(owed).saturating_mul(RESERVE_TURNS)
}

/// The Gold behind an empire's standing purchases (`StockPlan::gold`). The app writes this turn's
/// orders into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldPlan {
    /// The treasury once the turn's purchases are paid.
    pub start: i32,
    /// What gifts and offers take from it or may take.
    pub promised: Pledge,
    /// [`upkeep_reserve`].
    pub reserve: i32,
    /// Each later turn's income, as things stand.
    pub income: i32,
    /// Whether the empire earns interest on its treasury (Switzerland), however little it holds now.
    pub interest: bool,
}

impl GoldPlan {
    pub(crate) fn of(state: &GameState, p: PlayerId, income: i32) -> Self {
        Self {
            start: state.player(p).gold,
            promised: Pledge::open(state, p),
            reserve: upkeep_reserve(state, p),
            income,
            interest: state.player(p).faction == Faction::Switzerland
                && !(state.setup.rule_experiments).rule_off(FactionRule::SwissInterest),
        }
    }

    /// What standing purchases can spend of `gold`. A turn's income can be spent from the next turn on.
    /// Nothing, while an empire that earns interest offers Gold each turn: a purchase can lower the
    /// interest, and the deal is signed only if the income still covers it.
    pub(crate) fn spare(&self, gold: i32) -> i32 {
        let Pledge {
            gold: once,
            a_turn: each,
        } = self.promised;
        if self.interest && each > 0 {
            return 0;
        }
        gold.saturating_sub(once)
            .saturating_sub(each.saturating_mul(RESERVE_TURNS))
            .saturating_sub(self.reserve)
            .max(0)
    }
}

/// What an empire sells of one material this turn, already out of its stockpile.
pub(crate) struct Sale {
    amount: i32,
    standing: i32,
    gold: i32,
}

/// The turn's sales, from [`trade`] until [`settle`] pays for them.
pub(crate) type Sales = BTreeMap<(SupplyKind, PlayerId), Sale>;

/// Take every hand order and standing sale out of the stockpiles, and pay for every standing purchase,
/// at the price the turn began with.
///
/// `rules::resolve_turn` calls this once the turn's purchases and upgrades are paid, on the same
/// state [`validate_orders`] checks. So a sale brings what its ticket said, and a build that starts
/// later in the turn waits instead of taking what was sold.
///
/// Standing purchases spend only Gold that is there now ([`Pledge`], [`upkeep_reserve`]), so nothing
/// that happens later in the turn can change what they buy. Nothing is traded in a game that is over.
pub(crate) fn trade(
    start: &GameState,
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> Sales {
    let mut sales = Sales::default();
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
                left.saturating_sub(hand)
                    .saturating_sub(kept(above, player.buy_rules.get(&kind).copied()))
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
        let by_hand: BTreeSet<SupplyKind> = by_hand.into_keys().collect();
        buy_by_rule(start, state, p, list, &by_hand, events);
    }
    sales
}

/// The standing purchases of `p`. `sold`: what it sells by hand, which pauses the rule for it.
fn buy_by_rule(
    start: &GameState,
    state: &mut GameState,
    p: PlayerId,
    orders: &[Order],
    sold: &BTreeSet<SupplyKind>,
    events: &mut Vec<Event>,
) {
    if state.player(p).buy_rules.is_empty() {
        return;
    }
    let plan = GoldPlan {
        start: state.player(p).gold,
        promised: Pledge::all(start, p, orders),
        ..GoldPlan::of(start, p, 0)
    };
    let mut spare = plan.spare(plan.start);
    for (kind, rule) in state.player(p).buy_rules.clone() {
        let player = state.player(p);
        if sold.contains(&kind) || player.arriving.contains_key(&kind) {
            continue;
        }
        let free = can_sell(state, p, kind).saturating_sub(given(start, orders, kind));
        let room = MAX_STORED - stockpile::held(player, kind);
        let missing = (rule.keep - free.max(0)).min(room);
        let (amount, gold) =
            standing_purchase(kind, traded(state, kind), missing, rule.price, spare);
        if amount == 0 {
            continue;
        }
        spare -= gold;
        let player = state.player_mut(p);
        player.gold -= gold;
        player.arriving.insert(kind, amount);
        events.push(Event::MarketBought {
            player: p,
            kind,
            amount,
            gold,
            standing: true,
        });
    }
}

/// End of turn: pay for the turn's sales, then move each price by all its trades.
///
/// `rules::resolve_turn` calls this once everything else is paid, and before `stockpile::collect`,
/// which stores what was bought.
pub(crate) fn settle(state: &mut GameState, sales: &Sales, events: &mut Vec<Event>) {
    let turn = state.turn;
    let mut news = std::mem::take(&mut state.market_trades);
    news.retain(|t| t.turn + NEWS_TURNS > turn);
    let old = news.len();
    let mut record = |player, kind, amount| {
        news.push(Trade {
            turn,
            player,
            kind,
            amount,
        });
    };
    for player in &state.players {
        for (&kind, &amount) in &player.arriving {
            record(player.id, kind, amount);
        }
    }
    for (&(kind, p), sale) in sales {
        let player = state.player_mut(p);
        // An empire that fell this turn sells nothing.
        if !player.alive {
            continue;
        }
        record(p, kind, -sale.amount);
        player.gold = credit_gold(player.gold, sale.gold);
        events.push(Event::MarketSold {
            player: p,
            kind,
            amount: sale.amount,
            standing: sale.standing,
            gold: sale.gold,
        });
    }
    let mut net: BTreeMap<SupplyKind, i64> = BTreeMap::new();
    for trade in &news[old..] {
        *net.entry(trade.kind).or_default() += i64::from(trade.amount);
    }
    state.market_trades = news;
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

/// One turn's trades of one material, for everyone to read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketNews {
    pub turn: u32,
    /// The price of one unit before and after them, in hundredths of Gold ([`buy_price`]).
    pub from: i64,
    pub to: i64,
    /// Who bought how much, or sold when negative. An empire the viewer has not met has no name.
    pub trades: Vec<(Option<PlayerId>, i32)>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standing_buy: Option<BuyRule>,
    /// The turns it was traded in, newest first, back to [`NEWS_TURNS`] turns ago.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub news: Vec<MarketNews>,
}

/// The news of `kind` that `p` may read: an empire it has not met has no name.
fn news(state: &GameState, p: PlayerId, kind: SupplyKind) -> Vec<MarketNews> {
    let mine = state.player(p).team;
    news_naming(state, kind, |other| {
        let team = state.player(other).team;
        team == mine || state.diplomacy.as_ref().is_none_or(|d| d.met(mine, team))
    })
}

/// The news with every trader named, for the view that hides nothing (`view::observer_view_for`).
pub(crate) fn name_every_trader(state: &GameState, rows: &mut [MarketView]) {
    for row in rows {
        row.news = news_naming(state, row.kind, |_| true);
    }
}

fn news_naming(
    state: &GameState,
    kind: SupplyKind,
    known: impl Fn(PlayerId) -> bool,
) -> Vec<MarketNews> {
    let mut after = traded(state, kind);
    let mut news: Vec<MarketNews> = Vec::new();
    let trades: Vec<&Trade> = (state.market_trades.iter())
        .filter(|t| t.kind == kind)
        .collect();
    for day in trades.chunk_by(|a, b| a.turn == b.turn).rev() {
        let before = after - day.iter().map(|t| i64::from(t.amount)).sum::<i64>();
        // Sorted by what the reader sees, so the order says nothing about who is unnamed.
        let mut trades: Vec<_> = (day.iter())
            .map(|t| (known(t.player).then_some(t.player), t.amount))
            .collect();
        trades.sort_unstable();
        news.push(MarketNews {
            turn: day[0].turn,
            from: buy_price(kind, before),
            to: buy_price(kind, after),
            trades,
        });
        after = before;
    }
    news
}

/// Every material the game has, in `SupplyKind` order.
pub fn views(state: &GameState, p: PlayerId) -> Vec<MarketView> {
    let industry = state.setup.rule_experiments.industry;
    let player = state.player(p);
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
                    let offered =
                        (can_sell - kept(above, player.buy_rules.get(&kind).copied())).max(0);
                    let sold = standing_sale(kind, q, 0, offered);
                    StandingSale {
                        above,
                        offered,
                        sold,
                        gold: sell_total(kind, q, sold),
                    }
                }),
                standing_buy: player.buy_rules.get(&kind).copied(),
                news: news(state, p, kind),
            }
        })
        .collect()
}
