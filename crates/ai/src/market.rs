//! The world market (#4202, `docs/design/decisions/2026-12/30-world-market.md`): how the AI buys
//! what it lacks and sells what it has no use for. Every people and every level plays it.
//!
//! There is one value for a material: the uses it pays for (`supply_value`), in Gold at what Gold
//! is worth to this empire now ([`Purse`]). The AI buys while that is more than the price and sells
//! while it is less. Its memory of what it traded ([`Trades`]) keeps it from selling what it bought,
//! and prices a direct deal as if the deal had moved the market.

use crate::supply::Stock;
use crate::supply_value::{self, ArmsDemand, SupplyDemandCache};
use legatum_core::concessions::Concession;
use legatum_core::diplomacy::PeaceProposal;
use legatum_core::market::{MOST_A_TURN, MarketView, base_price, buy_total, sell_total};
use legatum_core::stockpile::StockpileView;
use legatum_core::{Order, PlayerView, SupplyKind};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// The AI trades in lots of this many units.
pub(crate) const LOT: i32 = 10;

/// The most the AI trades of one material at a time, and the most it holds that it bought and has
/// not used. The price moves far less over this many units than the market's margin, so a rival who
/// bought just before the AI and sold just after gains nothing.
pub(crate) const MOST: i32 = MOST_A_TURN;

/// The most Gold a direct deal for `amount` may cost: what the last units bought from the market
/// cost, with the `imports` the AI still holds counted as if they had come back. A rival who raises
/// the price first is paid no more than the rise cost it.
pub(crate) fn most_to_pay(row: &MarketView, imports: i32, amount: i32) -> i32 {
    buy_total(row.kind, row.q - i64::from(imports + amount), amount)
        .map_or(i32::MAX, |gold| (gold - 1).max(0))
}

/// The least Gold a direct deal for `amount` may bring, with the `exports` the AI has not made
/// again counted as if they had come from the market.
pub(crate) fn least_to_take(view: &PlayerView, kind: SupplyKind, exports: i32, amount: i32) -> i32 {
    let sale = row(view, kind).map_or(0, |row| {
        sell_total(kind, row.q + i64::from(exports + amount), amount) + 1
    });
    sale.max(floor(kind, amount))
}

/// What stock with no use is worth: half its first price. Only trades move prices, so a price
/// that others pushed lower is a reason to wait.
fn floor(kind: SupplyKind, amount: i32) -> i32 {
    (base_price(kind) * amount + 1) / 2
}

pub(crate) fn row(view: &PlayerView, kind: SupplyKind) -> Option<&MarketView> {
    view.market.iter().find(|m| m.kind == kind)
}

/// What the AI traded of one material, and what it needs to tell next turn how that went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Position {
    /// Bought or bartered for and not used since.
    imports: i32,
    /// Sold and not made again since.
    exports: i32,
    /// The stock when this turn's orders were given, and what its works were to make.
    held: i32,
    made: i32,
    /// What those orders sold, offered to a partner, and may have bought.
    sold: i32,
    offered: i32,
    bought: i32,
}

/// The AI's trades in each material. Only materials with something to remember have an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trades(BTreeMap<SupplyKind, Position>);

impl Trades {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn imports(&self, kind: SupplyKind) -> i32 {
        self.0.get(&kind).map_or(0, |p| p.imports)
    }

    pub(crate) fn exports(&self, kind: SupplyKind) -> i32 {
        self.0.get(&kind).map_or(0, |p| p.exports)
    }

    /// Read last turn's trades and uses off the stock: what it holds beyond what its land paid was
    /// bought, what is missing was used.
    ///
    /// Stockpiles are filled after every change of land that turn, so what the deposits pay now is
    /// what they paid then. Works may have come or gone since, so imported goods count as used only
    /// when the stock falls.
    pub(crate) fn observe(&mut self, view: &PlayerView) {
        for s in view.stockpiles.iter() {
            let Some(p) = self.0.get_mut(&s.kind) else {
                continue;
            };
            let (paid, made) = match s.kind.as_resource() {
                Some(_) => (comes_in(s), comes_in(s)),
                None => (0, p.made.min(comes_in(s))),
            };
            let change = s.held + p.sold - p.held - paid;
            // An offer of ours that was signed took stock as well.
            let signed = (-change).clamp(0, p.offered);
            *p = Position {
                imports: (p.imports + change + signed)
                    .min(s.held)
                    .clamp(0, p.imports + p.bought),
                exports: (p.exports + p.sold + signed - made).max(0),
                held: s.held,
                made: comes_in(s),
                ..Position::default()
            };
        }
        self.0.retain(|_, p| p.imports > 0 || p.exports > 0);
    }

    /// Remember what `orders` buy and sell, to read the result next turn.
    pub(crate) fn record(&mut self, view: &PlayerView, orders: &[Order]) {
        for s in view.stockpiles.iter() {
            let deals = Deals::of(view, orders, s.kind);
            let (mut sold, mut bought) = (deals.sold, deals.bought);
            for order in orders {
                match *order {
                    Order::MarketSell { kind, amount } if kind == s.kind => sold += amount,
                    Order::MarketBuy { kind, amount, .. } if kind == s.kind => bought += amount,
                    _ => {}
                }
            }
            if sold > 0 || bought > 0 || deals.offered > 0 || self.0.contains_key(&s.kind) {
                let p = self.0.entry(s.kind).or_default();
                *p = Position {
                    held: s.held,
                    made: comes_in(s),
                    sold,
                    offered: deals.offered,
                    bought,
                    ..*p
                };
            }
        }
    }
}

/// What comes in of a material each turn.
fn comes_in(s: &StockpileView) -> i32 {
    s.income.parts.iter().map(|(_, n)| (*n).max(0)).sum()
}

/// What direct deals move of one material: signed by this turn's orders, or in our own offers.
#[derive(Default)]
struct Deals {
    sold: i32,
    bought: i32,
    offered: i32,
    /// The part of `offered` that this turn's orders add.
    newly: i32,
}

impl Deals {
    fn of(view: &PlayerView, orders: &[Order], kind: SupplyKind) -> Self {
        let mut out = Self::default();
        let term = |resources: &[legatum_core::diplomacy::ResourceTerm]| -> i32 {
            resources
                .iter()
                .filter(|t| t.resource == kind)
                .map(|t| t.amount)
                .sum()
        };
        // What we give at once for cities in a Peace, or, below zero, get.
        let lump = |c: Option<Concession>| -> i32 {
            let term = c
                .filter(|c| c.at_once)
                .and_then(|c| Some((c, c.resource?.lump()?)));
            term.filter(|(_, t)| t.resource == kind)
                .map_or(0, |(c, t)| match view.me {
                    me if me == c.payer => t.amount,
                    me if me == c.recipient => -t.amount,
                    _ => 0,
                })
        };
        let peace = |p: &PeaceProposal| lump(p.settlement.as_ref().and_then(|s| s.concession));
        for p in view.diplomacy.proposals.iter() {
            if p.proposer == view.me {
                let n = term(&p.resources) + peace(p);
                out.offered += n.max(0);
                out.bought += (-n).max(0);
            }
        }
        for order in orders {
            match order {
                Order::ProposeTreaty { resources, .. } => {
                    let n = term(resources);
                    out.offered += n.max(0);
                    out.newly += n.max(0);
                    out.bought += (-n).max(0);
                }
                Order::ProposeSettlement { concession, .. } => {
                    let n = lump(*concession);
                    out.offered += n.max(0);
                    out.newly += n.max(0);
                    out.bought += (-n).max(0);
                }
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } => {
                    let offer = view.diplomacy.proposals.iter().find(|p| p.id == *proposal);
                    let n = offer.map_or(0, |p| term(&p.resources) - peace(p));
                    out.bought += n.max(0);
                    out.sold += (-n).max(0);
                }
                _ => {}
            }
        }
        out
    }
}

/// What Gold is to the empire this turn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Purse {
    /// Gold the market leaves alone.
    pub(crate) reserve: i32,
    /// `Planner::gold_worth_percent`.
    pub(crate) percent: i32,
}

/// Gold for a use worth one Production per turn: what the AI pays, and what it takes instead. Over
/// the 30 turns a use is counted for, at the tile score's rate of 1.5 Gold per Production, it is
/// worth 45. The AI pays a little less and asks a little more, so it never buys and sells one use
/// in the same state.
const BUY_GOLD_PER_PPT: i64 = 40;
const SELL_GOLD_PER_PPT: i64 = 50;

impl Purse {
    /// The most Gold worth paying for uses worth `milli` thousandths of a Production per turn.
    pub(crate) fn bid(self, milli: i32) -> i32 {
        let gold = i64::from(milli) * BUY_GOLD_PER_PPT * i64::from(self.percent) / 100_000;
        gold.min(i64::from(legatum_core::validation::MAX_GOLD)) as i32
    }

    /// The least Gold worth taking for giving those uses up.
    pub(crate) fn ask(self, milli: i32) -> i32 {
        let gold =
            (i64::from(milli) * SELL_GOLD_PER_PPT * i64::from(self.percent) + 99_999) / 100_000;
        gold.min(i64::from(legatum_core::validation::MAX_GOLD)) as i32
    }
}

/// This turn's market orders, given every other order of the turn.
pub(crate) fn plan(
    view: &PlayerView,
    orders: &[Order],
    trades: &Trades,
    purse: Purse,
    arms: ArmsDemand,
) -> Vec<Order> {
    let open: Vec<&MarketView> = view.market.iter().filter(|m| m.blocked.is_none()).collect();
    if open.is_empty() || view.finished {
        return Vec::new();
    }
    let offered_gold: i32 = view
        .diplomacy
        .proposals
        .iter()
        .filter(|p| p.proposer == view.me)
        .map(|p| {
            let pay = crate::payment::ours(p.settlement.as_ref(), view.me);
            p.gold.max(0) + pay.map_or(0, |c| c.gold)
        })
        .sum();
    let mut gold = view.economy.gold
        - crate::air::planned_gold_spent(view, orders)
        - offered_gold
        - purse.reserve;
    let stock = Stock::after(view, orders);
    let demand = &SupplyDemandCache::new(arms);
    let era_lag_munitions = supply_value::has_era_lag_munitions_upgrades(view);
    let iron_scarce_or_expensive = stock.free_soon(SupplyKind::Iron) < 20
        || row(view, SupplyKind::Iron).is_some_and(|iron| {
            buy_total(SupplyKind::Iron, iron.q, LOT)
                .is_some_and(|cost| cost * 4 > base_price(SupplyKind::Iron) * LOT * 5)
        })
        || view
            .industry
            .as_ref()
            .is_some_and(|ind| ind.munitions_cities.is_empty());
    let mut out = Vec::new();
    let mut wanted = Vec::new();
    for m in open {
        let deals = Deals::of(view, orders, m.kind);
        // The stock leaves out what our older offers promise.
        let already = deals.bought - deals.sold - deals.newly;
        let milli = |n| supply_value::lump_milli_cached(view, demand, m.kind, already, n);
        // The first lot is what the next use lacks.
        let first = supply_value::next_use_lacks(view, demand, m.kind, already);
        let room = MOST - trades.imports(m.kind) - deals.bought;
        // In Industry mode, allow buying finished Munitions directly up to 20 when Munitions
        // are low and Iron is scarce/expensive (or no Munitions Works stands yet), so
        // Industrial armies do not starve while Forges/Iron bottlenecks clear.
        let munitions_topup = if view.rule_experiments.industry
            && m.kind == SupplyKind::Munitions
            && iron_scarce_or_expensive
            && (era_lag_munitions
                || supply_value::unmet_kind_cached(view, demand, SupplyKind::Munitions) > 0)
        {
            (20 - (stock.free(SupplyKind::Munitions) + already)).clamp(0, room.max(0))
        } else {
            0
        };
        let eval_buy = |n: i32| {
            let cost = buy_total(m.kind, m.q, n)?;
            let base_worth = purse.bid(milli(n));
            let direct_worth = if munitions_topup > 0 {
                let capped = n.min(munitions_topup);
                (i64::from(base_price(SupplyKind::Munitions))
                    * 2
                    * i64::from(capped)
                    * i64::from(purse.percent)
                    / 100)
                    .min(i64::from(legatum_core::validation::MAX_GOLD)) as i32
            } else {
                0
            };
            let worth = base_worth.max(direct_worth).min(gold);
            (worth >= cost).then_some((worth - cost, Reverse(m.kind), n))
        };
        let best = (first..=room)
            .step_by(LOT as usize)
            .chain((munitions_topup > 0).then_some(munitions_topup))
            .filter_map(eval_buy)
            .max();
        if let Some(best) = best {
            wanted.push(best);
            continue;
        }
        // Hold back Niter / Munitions needed by era_lag >= 2 combat upgrades (plus missing
        // MunitionsWorks inputs), while still allowing genuine surplus above that reserve to sell.
        let upgrade_reserve = supply_value::era_lag_munitions_reserve(view, m.kind);
        let spare = stock.free(m.kind) - deals.newly - trades.imports(m.kind) - upgrade_reserve;
        let sold = (LOT..=spare.min(MOST))
            .step_by(LOT as usize)
            .take_while(|&n| {
                let lot = |of: &dyn Fn(i32) -> i32| of(n) - of(n - LOT);
                let price = lot(&|n| sell_total(m.kind, m.q, n));
                price >= lot(&|n| purse.ask(milli(-n))).max(floor(m.kind, LOT))
            })
            .last();
        if let Some(amount) = sold {
            let kind = m.kind;
            out.push(Order::MarketSell { kind, amount });
        }
    }
    // The best bargains first, while the Gold lasts.
    wanted.sort_unstable_by(|a, b| b.cmp(a));
    for (_, Reverse(kind), amount) in wanted {
        let cost = row(view, kind).and_then(|m| buy_total(kind, m.q, amount));
        let Some(cost) = cost.filter(|&cost| cost <= gold) else {
            continue;
        };
        gold -= cost;
        out.push(Order::MarketBuy { kind, amount });
    }
    out
}
