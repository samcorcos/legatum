//! What the AI asks and pays for a city handed back in a Peace (`legatum_core::concessions`).
//!
//! Everything is counted in Gold: [`GOLD_PER_VALUE`] for a point of city value, the price of a deal
//! for a resource (`deals.rs`; not the world market's, which moves with every trade). The payer's budget (`Planner::payment_budget`) is what signing saves
//! it over waiting for the War's end, and never more than most of the worth of the cities it gets
//! back. Any mix within the budget will do. The side that is paid picks the mix worth most to it,
//! after what the payment's conquest points cost (`settlement::package_value`).
//!
//! A resource paid each turn lasts as long as the Peace. Both sides count the turns under the truce
//! in full, and those after it by how likely the payer is to go on ([`Planner::turns_paid`]): one
//! that has the stronger side can end them with a War. A lump is certain, but
//! costs its payer twice as much: goods of later turns are not in its hands yet ([`LATER_PERCENT`]).
//!
//! Both sides price what the payer gives by one rule ([`Planner::giving_cost`]), so a winner asks for
//! what the loser would sign.
//!
//! One test says what a payer can and should pay ([`Purse`]): for an offer on the table, the quote of
//! one, a counter-offer and what the peace table fills in.
use crate::scripted::Planner;
use crate::settlement::{Outlook, occupied};
use legatum_core::concessions::{
    Concession, HARSH_GOLD, HARSH_POINTS, POINTS, PaymentView, TURNS, Term, imposed_gold_cap,
    imposed_lump_request,
};
use legatum_core::diplomacy::{MAX_DEAL_GOLD, MAX_DEAL_RESOURCE, PEACE_TRUCE_TURNS, PeaceProposal};
use legatum_core::industry::SupplyKind;
use legatum_core::limited_wars::{CONQUEST_TARGET, Settlement};
use legatum_core::missions::DemandView;
use legatum_core::resources::Resource;
use legatum_core::stockpile::COST;
use legatum_core::{CityId, Order, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The Gold a point of city value is worth: a town of six people is 16 points.
pub(crate) const GOLD_PER_VALUE: i32 = 20;
/// The most a payer gives, in percent of the worth of the cities that brings home for good.
const BUDGET_PERCENT: i32 = 75;
/// What a payment each turn is worth to its recipient beside a sure one: it may fall short.
const RECEIPT_PERCENT: i32 = 90;
/// What goods of later turns cost their payer beside goods in hand: it can plan around them.
const LATER_PERCENT: i32 = 50;
/// How likely the turns after the truce are to be paid, by the recipient's side's army as a percent
/// of the payer's: `(at least, percent)`.
const KEPT_AFTER_TRUCE: [(i32, i32); 3] = [(150, 90), (100, 60), (60, 30)];
const KEPT_BY_THE_STRONGER: i32 = 10;
/// The most that ending a payment adds to the score of a War (`diplomacy.rs`), and the Gold a point
/// stands for: as for a bounty.
const RELIEF_MOST: i32 = 40;
const RELIEF_GOLD: i32 = 20;
/// What each `COST` of a resource its payer has to spare is worth at the peace table, to either side.
const SPARE_GOLD: i32 = 40;
/// What we take it to be worth to a rival that runs short, whose own needs are hidden, and what we
/// take one to pay for it.
const THEIR_ASK_GOLD: i32 = 75;
const THEIR_BID_GOLD: i32 = 40;

/// The parts of a payment that are already settled; the rest may be filled in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locks {
    /// Exactly this much Gold, none included.
    #[serde(default)]
    pub gold: Option<i32>,
    #[serde(default)]
    pub resource: Option<LockedResource>,
}

/// A resource to be paid: once, or each turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goods {
    pub resource: Resource,
    pub amount: i32,
    #[serde(default)]
    pub at_once: bool,
}

impl Goods {
    pub fn of(c: &Concession) -> Option<Goods> {
        c.resource.map(|t| Goods {
            resource: t.resource,
            amount: t.amount,
            at_once: c.at_once,
        })
    }

    /// The payment of `gold` with `goods`, if it is one.
    fn with(
        goods: Option<Goods>,
        gold: i32,
        [payer, recipient]: [PlayerId; 2],
    ) -> Option<Concession> {
        (gold > 0 || goods.is_some()).then_some(Concession {
            payer,
            recipient,
            gold,
            resource: goods.map(|g| Term {
                resource: g.resource,
                amount: g.amount,
            }),
            at_once: goods.is_some_and(|g| g.at_once),
        })
    }
}

/// Exactly this resource in this amount and form, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockedResource {
    None,
    Term(Goods),
}

impl Locks {
    fn allows(&self, term: Option<Goods>) -> bool {
        match self.resource {
            None => true,
            Some(LockedResource::None) => term.is_none(),
            Some(LockedResource::Term(t)) => term == Some(t),
        }
    }
}

/// A choice of resource, and the most Gold that can go with it. `(None, 0)` is no payment at all, and
/// `(None, most)` some Gold alone.
pub type GoldLimit = (Option<Goods>, i32);

/// The resources that can be asked for: none, then every amount of each kind both know, a turn up to
/// what the deposits allow, and at once up to what the payer has (`stock`), or to what an imposed Peace
/// may take of it.
pub fn choices(
    row: &PaymentView,
    claims: &[legatum_core::limited_wars::ClaimView],
    cities: &BTreeSet<CityId>,
    proposer: PlayerId,
    stock: &BTreeMap<SupplyKind, i32>,
    imposed: bool,
    locks: &Locks,
) -> Vec<Option<Goods>> {
    let mut out = vec![None];
    let returned = row.returned(claims, cities);
    for resource in Resource::STRATEGIC.into_iter().filter(|_| returned > 0) {
        let rate = row.allowance(claims, cities, proposer, resource).rate_cap();
        let most = if imposed {
            imposed_lump_request(returned)
        } else {
            MAX_DEAL_RESOURCE
        };
        let has = SupplyKind::from_resource(resource).and_then(|kind| stock.get(&kind));
        let has = has.copied().unwrap_or(0);
        for (at_once, cap) in [(false, rate), (true, has.min(most))] {
            out.extend((1..=cap).map(|amount| {
                Some(Goods {
                    resource,
                    amount,
                    at_once,
                })
            }));
        }
    }
    out.retain(|g| locks.allows(*g));
    out
}

/// What one side can and should pay the other on given terms: made once, then asked about any
/// payment.
pub(crate) struct Purse {
    pair: [PlayerId; 2],
    /// The most to pay, in Gold and goods together (`Planner::payment_budget`).
    budget: i32,
    /// The Gold at hand for it.
    gold: i32,
    /// The most of each resource a turn, and at once, less what is promised already.
    pub(crate) rates: BTreeMap<Resource, i32>,
    lumps: BTreeMap<SupplyKind, i32>,
}

/// What `me` pays under `s`.
pub(crate) fn ours(s: Option<&Settlement>, me: PlayerId) -> Option<Concession> {
    s.and_then(|s| s.concession).filter(|c| c.payer == me)
}

/// `n`, or the largest there is.
fn to_i32(n: i64) -> i32 {
    n.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl Planner<'_> {
    fn treasury(&self, p: PlayerId) -> i32 {
        let v = self.view();
        let of = v.players.iter().find(|q| q.id == p);
        of.map_or(0, |q| q.gold.max(0))
    }

    fn uses_gold(&self, p: PlayerId) -> bool {
        let v = self.view();
        let off = v.rule_experiments.faction_rules_off;
        !legatum_core::data::no_gold_rules(off, v.faction_of(p))
    }

    /// The usual conquest points `c` brings `team` (`Position::weight` comes on top).
    pub(crate) fn payment_points(&self, team: TeamId, c: &Concession) -> i32 {
        if self.view().team_of(c.recipient) == team {
            c.points()
        } else {
            0
        }
    }

    /// How many of the `TURNS` payments both sides count on, in hundredths: those under the truce, and
    /// a share of the rest. A payer whose side is the stronger, allies included, can end them.
    pub(crate) fn turns_paid(&self, payer: PlayerId, recipient: PlayerId) -> i32 {
        let v = self.view();
        let ours = v.team_of(recipient) == v.team;
        let rival = v.team_of(if ours { payer } else { recipient });
        let balance = self.war_balance(rival);
        let ahead = if ours {
            balance
        } else {
            100 * 100 / balance.max(1)
        };
        let kept = (KEPT_AFTER_TRUCE.iter()).find(|(least, _)| ahead >= *least);
        let kept = kept.map_or(KEPT_BY_THE_STRONGER, |(_, percent)| *percent);
        let (all, sure) = (TURNS as i32, PEACE_TRUCE_TURNS as i32);
        100 * sure + kept * (all - sure)
    }

    /// How much of the resource `g` brings in the end, as far as both sides count on it.
    pub(crate) fn amount_paid(&self, payer: PlayerId, recipient: PlayerId, g: Goods) -> i32 {
        if g.at_once {
            g.amount
        } else {
            let turns = i64::from(self.turns_paid(payer, recipient));
            to_i32(i64::from(g.amount) * turns / 100)
        }
    }

    /// What a War on `other` adds to its score by ending what we pay it each turn: nothing until
    /// our side is as strong as theirs.
    pub(crate) fn relief(&self, other: TeamId) -> i32 {
        let v = self.view();
        let owed = v.diplomacy.concessions.iter().filter(|r| {
            r.terms.payer == v.me && v.team_of(r.terms.recipient) == other && r.left() > 0
        });
        let cost: i64 = owed
            .filter_map(|r| {
                let t = r.terms.resource?;
                let left = 100 * r.left() as i32;
                Some(i64::from(
                    self.stream_cost(v.me, t.resource, t.amount, left),
                ))
            })
            .sum();
        if cost == 0 || self.war_balance(other) < 100 {
            return 0;
        }
        to_i32(cost / i64::from(RELIEF_GOLD)).min(RELIEF_MOST)
    }

    /// The Gold, the stock and the output a payment of ours takes, so nothing else this turn promises
    /// them.
    pub(crate) fn commit_payment(&mut self, c: Option<Concession>) {
        let Some(c) = c.filter(|c| c.payer == self.view().me) else {
            return;
        };
        self.gold_left -= c.gold;
        if let Some(t) = c.resource {
            let promised = if c.at_once {
                SupplyKind::from_resource(t.resource)
                    .map(|kind| self.resource_committed.entry(kind).or_insert(0))
            } else {
                Some(self.rates_committed.entry(t.resource).or_insert(0))
            };
            if let Some(promised) = promised {
                *promised += t.amount;
            }
        }
    }

    /// What `payer` could hand over at once, as the table shows it.
    fn stock_of(&self, payer: PlayerId) -> BTreeMap<SupplyKind, i32> {
        let v = self.view();
        let stock = v.diplomacy.spare_supply.get(&payer);
        let mut stock = stock.cloned().unwrap_or_default();
        if payer == v.me {
            for (kind, n) in &mut stock {
                *n = self.available_resource(*kind);
            }
        }
        stock
    }

    fn short_of(&self, team: TeamId, resource: Resource) -> bool {
        SupplyKind::from_resource(resource).is_some_and(|kind| self.runs_short_of(team, kind))
    }

    /// The Gold `t` from `payer` costs it.
    fn giving_cost(&self, payer: PlayerId, recipient: PlayerId, t: Goods) -> i32 {
        if !t.at_once {
            let turns = self.turns_paid(payer, recipient);
            return self.stream_cost(payer, t.resource, t.amount, turns);
        }
        let price = self.goods_price(payer, t.resource);
        if payer == self.view().me {
            self.resource_give_gold(t.resource, t.amount, price)
        } else {
            (t.amount * price + COST - 1) / COST
        }
    }

    /// The least Gold each `COST` of a resource costs its payer: goods to spare, or, for a rival that
    /// shows it has none, goods it needs. What we need ourselves is counted from our own plans.
    fn goods_price(&self, payer: PlayerId, resource: Resource) -> i32 {
        let v = self.view();
        let spare = v.diplomacy.spare_supply.get(&payer);
        let kind = SupplyKind::from_resource(resource);
        let spare = spare
            .zip(kind)
            .and_then(|(s, k)| s.get(&k))
            .copied()
            .unwrap_or(0);
        if payer != v.me && spare < COST {
            THEIR_ASK_GOLD
        } else {
            SPARE_GOLD
        }
    }

    /// The Gold `rate` of its output costs `payer` for `turns` (in hundredths): never less than goods
    /// to spare, and for us the uses that income would have paid for.
    fn stream_cost(&self, payer: PlayerId, resource: Resource, rate: i32, turns: i32) -> i32 {
        let price = i64::from(self.goods_price(payer, resource) * LATER_PERCENT);
        let turns = i64::from(turns);
        let spare = i64::from(rate) * turns * price / i64::from(100 * 100 * COST);
        let used = if payer == self.view().me {
            i64::from(self.resource_income_gold(resource, rate)) * turns / i64::from(100 * TURNS)
        } else {
            0
        };
        to_i32(spare.max(used))
    }

    /// What `c` is worth in Gold to `team`: less than nothing if it pays.
    pub(crate) fn payment_worth(&self, team: TeamId, c: &Concession) -> i32 {
        let v = self.view();
        if v.team_of(c.payer) == team {
            let goods = Goods::of(c).map_or(0, |t| self.giving_cost(c.payer, c.recipient, t));
            return -(c.gold + goods);
        }
        let goods = Goods::of(c).map_or(0, |t| {
            let all = self.amount_paid(c.payer, c.recipient, t);
            let worth = if c.recipient == v.me {
                i64::from(self.resource_want_gold(t.resource, all))
            } else if self.short_of(team, t.resource) {
                i64::from(all) * i64::from(THEIR_BID_GOLD) / i64::from(COST)
            } else {
                0
            };
            to_i32(if t.at_once {
                worth
            } else {
                worth * i64::from(RECEIPT_PERCENT) / 100
            })
        });
        c.gold + goods
    }

    /// The most the outlook's side should pay for these terms, in Gold and goods together. It would
    /// sign them for nothing (`accepts`). A city it expects to win back is worth no payment.
    pub(crate) fn payment_budget(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        payer: PlayerId,
        recipient: PlayerId,
    ) -> i32 {
        let home: i32 = (o.front.cities.iter())
            .filter(|c| c.legal == payer && c.holder == recipient && !cities.contains(&c.city))
            .filter(|c| o.default_cities.contains(&c.city))
            .map(|c| self.settled_value(c.city))
            .sum();
        let saved = self.package_value(o, cities, None) - self.waiting(o, cities);
        saved
            .min(home * GOLD_PER_VALUE * BUDGET_PERCENT / 100)
            .max(0)
    }

    /// Whether the cities a mission of ours took are worth what it asks for them: a payer gives at
    /// most `BUDGET_PERCENT` of their worth.
    pub(crate) fn worth_the_payment(&self, d: &DemandView) -> bool {
        let home: i32 = d.taken.iter().map(|c| self.settled_value(*c)).sum();
        let goods = d.resource.map(|t| Goods {
            resource: t.resource,
            amount: t.amount,
            at_once: false,
        });
        let asked = d.gold + goods.map_or(0, |g| self.giving_cost(d.payer, self.view().me, g));
        home * GOLD_PER_VALUE * BUDGET_PERCENT / 100 >= asked
    }

    /// The Gold `payer` has for a deal: our own less what we keep and offer others, a rival's whole
    /// treasury.
    fn payable_gold(&self, payer: PlayerId) -> i32 {
        let v = self.view();
        let free = if payer == v.me {
            let open = v.diplomacy.proposals.iter().filter(|p| p.proposer == v.me);
            let offered = open
                .map(|p| p.gold.max(0) + ours(p.settlement.as_ref(), v.me).map_or(0, |c| c.gold));
            self.deal_gold() - offered.sum::<i32>()
        } else {
            self.treasury(payer)
        };
        free.clamp(0, MAX_DEAL_GOLD)
    }

    /// What the outlook's side can and should pay on terms it would sign for nothing. `None` if it
    /// should pay nothing at all, or no city comes back for it.
    pub(crate) fn peace_purse(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        pair: [PlayerId; 2],
    ) -> Option<Purse> {
        let v = self.view();
        let [payer, recipient] = pair;
        let row = (o.front.payments.iter()).find(|r| [r.payer, r.recipient] == pair)?;
        let claims = &o.front.cities;
        if row.returned(claims, cities) == 0 || self.arms_a_winner(o.team, v.team_of(recipient)) {
            return None;
        }
        let ours = payer == v.me;
        // The row may count a city we give up that no army holds. The game checks an offer we answer,
        // but not beside what we promised this turn.
        let gives_free =
            (claims.iter()).any(|c| c.legal == payer && !occupied(c) && cities.contains(&c.city));
        let rate = |resource: Resource| {
            let mut limits = row.allowance(claims, cities, o.asker, resource);
            if ours {
                let promised = self.rates_committed.get(&resource).copied().unwrap_or(0);
                if promised > 0 && gives_free {
                    return 0;
                }
                limits.owed += promised;
            }
            limits.rate_cap()
        };
        let rates = Resource::STRATEGIC.into_iter().map(|r| (r, rate(r)));
        Some(Purse {
            pair,
            budget: self.payment_budget(o, cities, payer, recipient),
            gold: if self.uses_gold(payer) && self.uses_gold(recipient) {
                self.payable_gold(payer)
            } else {
                0
            },
            rates: rates.collect(),
            lumps: self.stock_of(payer),
        })
    }

    /// The most Gold the payer would add to deliveries of `term`, `None` if those alone are more than
    /// it can or should pay.
    pub(crate) fn gold_on_top(&self, purse: &Purse, term: Option<Goods>) -> Option<i32> {
        let goods = match term {
            None => 0,
            Some(t) => {
                let most = if t.at_once {
                    let kind = SupplyKind::from_resource(t.resource);
                    kind.and_then(|kind| purse.lumps.get(&kind))
                } else {
                    purse.rates.get(&t.resource)
                };
                if most.is_none_or(|most| t.amount > *most) {
                    return None;
                }
                let [payer, recipient] = purse.pair;
                self.giving_cost(payer, recipient, t)
            }
        };
        let left = purse.budget - goods;
        (left >= 0).then(|| left.min(purse.gold))
    }

    /// Whether the outlook's side can and should pay `c`.
    pub(crate) fn can_pay(&self, o: &Outlook, cities: &BTreeSet<CityId>, c: &Concession) -> bool {
        self.peace_purse(o, cities, [c.payer, c.recipient])
            .and_then(|purse| self.gold_on_top(&purse, Goods::of(c)))
            .is_some_and(|most| c.gold <= most)
    }

    /// Whether our team would help `other` win by paying it, however good the terms.
    fn arms_a_winner(&self, team: TeamId, other: TeamId) -> bool {
        let v = self.view();
        if team != v.team {
            return false;
        }
        crate::hold::rival_hold_of(v, other).is_some()
            || (v.standings.iter())
                .any(|s| s.team == other && (s.victory_hold.is_some() || s.vp + 2 >= s.target))
            || v.diplomacy.pact.as_ref().is_some_and(|p| p.target == other)
    }

    /// The payment worth most to the outlook's side, which is paid, among `limits`: for equal worth
    /// the fewest conquest points, then the most Gold, then the first resource. `Some(None)` is no
    /// payment, `None` that nothing fits the locks.
    pub(crate) fn best_payment(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        pair: [PlayerId; 2],
        limits: &[GoldLimit],
        locks: &Locks,
        allowed: impl Fn(i32) -> bool,
    ) -> Option<Option<Concession>> {
        // Only the points decide what the cities are worth beside a payment.
        let value = [0, POINTS, HARSH_POINTS].map(|points| {
            let points = if self.view().team_of(pair[1]) == o.team {
                points
            } else {
                0
            };
            self.value_at(o, cities, points)
        });
        self.best_by(pair, limits, locks, allowed, |c, points| {
            let paid = c.map_or(0, |c| {
                self.payment_worth(o.team, c) + self.mission_worth(o.team, cities, c)
            });
            value[(points / POINTS) as usize] + paid
        })
        .map(|(_, c)| c)
    }

    /// The payment among `limits` that `worth` puts first, given its usual conquest points, and what
    /// it is worth.
    fn best_by(
        &self,
        pair: [PlayerId; 2],
        limits: &[GoldLimit],
        locks: &Locks,
        allowed: impl Fn(i32) -> bool,
        worth: impl Fn(Option<&Concession>, i32) -> i32,
    ) -> Option<(i32, Option<Concession>)> {
        let mut best = None;
        for (order, (resource, most)) in limits.iter().enumerate() {
            let amounts = match locks.gold {
                Some(gold) => vec![gold],
                // More Gold is worth more, until it costs more points: at the first, and past
                // `HARSH_GOLD`.
                None => vec![0, HARSH_GOLD.min(*most), *most],
            };
            for gold in amounts.into_iter().filter(|g| g <= most) {
                // No payment at all has a row of its own.
                if gold == 0 && resource.is_none() && *most > 0 {
                    continue;
                }
                let c = Goods::with(*resource, gold, pair);
                let points = c.map_or(0, |c| c.points());
                if !allowed(points) {
                    continue;
                }
                let worth = worth(c.as_ref(), points);
                let key = (worth, Reverse(points), gold, Reverse(order));
                if best.as_ref().is_none_or(|(old, _)| key > *old) {
                    best = Some((key, c));
                }
            }
        }
        best.map(|((worth, ..), c)| (worth, c))
    }

    /// The same for a player who asks what else they can get: never a payment that takes their own
    /// team over the coalition's line, unless the cities and what is locked already do. The flag says
    /// that the line ruled out one that pays them more.
    pub(crate) fn best_below_line(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        pair: [PlayerId; 2],
        limits: &[GoldLimit],
        locks: &Locks,
        answered: bool,
    ) -> Option<(Option<Concession>, bool)> {
        let v = self.view();
        let limited = v.diplomacy.limited.as_ref()?;
        let crosses = |points: i32| {
            limited
                .forecast(v.team_of(pair[0]), v.team, v.me, cities, points, answered)
                .is_some_and(|f| f.after >= CONQUEST_TARGET)
        };
        let crosses = [0, POINTS, HARSH_POINTS].map(crosses);
        let crosses = |points: i32| crosses[(points / POINTS) as usize];
        // What is locked costs at least this much, whatever is added.
        let least = self.best_by(pair, limits, locks, |_| true, |_, points| -points)?;
        let free = crosses(-least.0);
        let kept = self.best_payment(o, cities, pair, limits, locks, |points| {
            free || !crosses(points)
        })?;
        let paid = |c: Option<&Concession>| c.map_or(0, |c| self.payment_worth(o.team, c));
        let held = !free
            && self
                .best_by(pair, limits, locks, crosses, |c, _| paid(c))
                .is_some_and(|(most, _)| most > paid(kept.as_ref()));
        Some((kept, held))
    }

    /// The payments to try with these cities, from the side of `us`, which makes the offer: none, the
    /// best we can ask, and the least that would win the other side over.
    pub(crate) fn payments(
        &self,
        us: &Outlook,
        them: &Outlook,
        cities: &BTreeSet<CityId>,
    ) -> Vec<Option<Concession>> {
        let v = self.view();
        let mut out = vec![None];
        let fallen = self.cityless(&self.ceded(us.front, cities, v.me));
        for row in &us.front.payments {
            let pair = [row.payer, row.recipient];
            let returned = row.returned(&us.front.cities, cities);
            if returned == 0 || pair.iter().any(|p| fallen.contains(p)) {
                continue;
            }
            let terms = choices(
                row,
                &us.front.cities,
                cities,
                v.me,
                &self.stock_of(row.payer),
                us.front.impose,
                &Locks::default(),
            );
            if v.team_of(row.recipient) == v.team {
                let terms = self.wanted(pair, terms);
                let limits = if us.front.impose {
                    self.imposed_limits(pair, returned, terms)
                } else if self.accepts(them, cities, None)
                    && let Some(purse) = self.peace_purse(them, cities, pair)
                {
                    let most = |t| Some((t, self.gold_on_top(&purse, t)?));
                    terms.into_iter().filter_map(most).collect()
                } else {
                    continue;
                };
                out.extend(
                    self.best_payment(us, cities, pair, &limits, &Locks::default(), |_| true),
                );
            } else if row.payer == v.me && !self.accepts(them, cities, None) {
                out.push(self.least_payment(us, them, cities, pair, terms));
            }
        }
        out.dedup();
        out
    }

    /// `terms` without the resources that are worth nothing to `recipient`, on our side, however much of
    /// them it gets. What a mission of ours asks for is worth having.
    fn wanted(
        &self,
        [payer, recipient]: [PlayerId; 2],
        terms: Vec<Option<Goods>>,
    ) -> Vec<Option<Goods>> {
        let v = self.view();
        let any = |resource| {
            if recipient == v.me {
                self.mission_wants(payer, resource)
                    || self.resource_want_gold(resource, MAX_DEAL_RESOURCE * TURNS as i32) > 0
            } else {
                self.short_of(v.team, resource)
            }
        };
        let useful: BTreeSet<Resource> = (Resource::STRATEGIC.into_iter())
            .filter(|r| any(*r))
            .collect();
        let keep = |t: &Option<Goods>| t.is_none_or(|t| useful.contains(&t.resource));
        terms.into_iter().filter(keep).collect()
    }

    /// What an imposed Peace may take with each choice of resource.
    pub(crate) fn imposed_limits(
        &self,
        [payer, recipient]: [PlayerId; 2],
        returned: i32,
        terms: Vec<Option<Goods>>,
    ) -> Vec<GoldLimit> {
        let most = if self.uses_gold(payer) && self.uses_gold(recipient) {
            imposed_gold_cap(self.treasury(payer), returned)
        } else {
            0
        };
        let nothing = terms.contains(&None).then_some((None, 0));
        let mut limits: Vec<GoldLimit> = terms.into_iter().map(|t| (t, most)).collect();
        limits.extend(nothing.filter(|_| most > 0));
        limits
    }

    /// The cheapest payment for us that makes the other side sign: Gold alone, or a resource with as
    /// little Gold as it takes.
    fn least_payment(
        &self,
        us: &Outlook,
        them: &Outlook,
        cities: &BTreeSet<CityId>,
        pair: [PlayerId; 2],
        terms: Vec<Option<Goods>>,
    ) -> Option<Concession> {
        if self.sound(them, cities) == Some(false) {
            return None;
        }
        let purse = self.peace_purse(us, cities, pair)?;
        let least = self.waiting(them, cities);
        let value = [POINTS, HARSH_POINTS].map(|points| self.value_at(them, cities, points));
        let with = |t: Option<Goods>| {
            let most = self.gold_on_top(&purse, t)?;
            // The least Gold in each step of points that makes up what is missing.
            [(0, 0), (1, HARSH_GOLD), (HARSH_GOLD + 1, MAX_DEAL_GOLD)]
                .into_iter()
                .find_map(|(from, to)| {
                    let c = Goods::with(t, from, pair)?;
                    let value = value[(c.points() / POINTS - 1) as usize];
                    let missing = least - value - self.payment_worth(them.team, &c);
                    let gold = from + missing.max(0);
                    (gold <= to.min(most)).then_some(Concession { gold, ..c })
                })
        };
        terms
            .into_iter()
            .filter_map(with)
            .max_by_key(|c| (self.payment_worth(us.team, c), c.resource.is_none()))
    }

    /// The most Gold we would pay `p`'s proposer with each choice of resource, if we get the cities it
    /// returns: only the choices we could sign. Empty if we refuse the cities themselves.
    pub(crate) fn payment_limits(
        &self,
        p: &PeaceProposal,
        recipient: PlayerId,
        terms: &[Option<Goods>],
    ) -> Vec<GoldLimit> {
        let v = self.view();
        let pair = [v.me, recipient];
        let Some(s) = &p.settlement else {
            return Vec::new();
        };
        let cities: BTreeSet<CityId> = s.cities.iter().copied().collect();
        // Whether they would give the cities back anyway can depend on asking a payment for them, so
        // terms with one and without are judged apart.
        let limits = |pay: Option<Concession>| {
            let mut p = p.clone();
            p.settlement.as_mut()?.concession = pay;
            let front = self.offered_front(&p, p.from)?;
            let o = self.outlook(&front, v.team, p.created_turn, p.proposer);
            if !self.open_to(&p, p.from) || !self.accepts(&o, &cities, None) {
                return None;
            }
            if pay.is_none() {
                return Some(vec![(None, 0)]);
            }
            let purse = self.peace_purse(&o, &cities, pair)?;
            let most = |t: &Option<Goods>| Some((*t, self.gold_on_top(&purse, *t)?));
            let some = |(t, most): &GoldLimit| t.is_some() || *most > 0;
            Some(terms.iter().filter_map(most).filter(some).collect())
        };
        let mut out = limits(Goods::with(None, 1, pair)).unwrap_or_default();
        if terms.contains(&None) {
            out.extend(limits(None).unwrap_or_default());
        }
        out
    }

    /// Whether we are the one to answer `p`: the empire that pays answers for itself, else our
    /// team's speaker answers.
    pub(crate) fn answers(&self, p: &PeaceProposal) -> bool {
        let v = self.view();
        let concession = p.settlement.as_ref().and_then(|s| s.concession);
        match concession.filter(|c| v.team_of(c.payer) == v.team) {
            None => self.settles_for_team(),
            Some(c) if c.payer != v.me => false,
            // Our speaker may sign another enemy's Peace this turn, and the two could ruin us.
            Some(_) => {
                self.settles_for_team()
                    || !v.diplomacy.proposals.iter().any(|q| {
                        q.id != p.id && q.settlement.is_some() && q.needs.contains(&v.team)
                    })
            }
        }
    }

    /// Our answer to a Peace that asks us for too much: the same cities, for what we can pay.
    pub(crate) fn counter_payment(&self, p: &PeaceProposal, other: TeamId) -> Option<Order> {
        let v = self.view();
        let s = p.settlement.as_ref()?;
        let asked = s.concession.filter(|c| c.payer == v.me)?;
        let front = &self.offered_front(p, other)?;
        let last = front.ends_turn.is_some_and(|t| t <= v.turn);
        let ours_to_offer = s.claims.iter().all(|c| c.legal != c.holder);
        if last || !ours_to_offer || !self.settles_for_team() || self.settlement_vetoed(other) {
            return None;
        }
        let cities: BTreeSet<CityId> = s.cities.iter().copied().collect();
        let o = self.outlook(front, v.team, v.turn + 1, v.me);
        if !self.accepts(&o, &cities, None) {
            return None;
        }
        // The most of the resource they asked for that we can pay, then Gold up to what they asked.
        let less = Goods::of(&asked).into_iter().flat_map(|t| {
            let amounts = (1..=t.amount).rev();
            amounts.map(move |amount| Some(Goods { amount, ..t }))
        });
        let pair = [asked.payer, asked.recipient];
        let purse = self.peace_purse(&o, &cities, pair)?;
        let (resource, most) = less
            .chain([None])
            .find_map(|t| Some((t, self.gold_on_top(&purse, t)?)))?;
        let c = Goods::with(resource, asked.gold.min(most), pair)?;
        Some(Order::ProposeSettlement {
            to: other,
            cities: s.cities.clone(),
            impose: false,
            concession: Some(c),
        })
    }

    /// Remember what a Peace we signed or offered `enemy` this turn pays us.
    pub(crate) fn note_payment(&mut self, enemy: TeamId, c: Option<Concession>) {
        self.payments.insert(enemy, c);
    }

    /// The usual conquest points of the payment our Peace with `enemy` may bring us.
    pub(crate) fn paid_points(&self, enemy: TeamId) -> i32 {
        let v = self.view();
        let pay = self.payments.get(&enemy).copied().unwrap_or_else(|| {
            let mut open = v.diplomacy.proposals.iter();
            let ours = open.find(|p| p.from == v.team && p.to == enemy)?;
            ours.settlement.as_ref()?.concession
        });
        pay.map_or(0, |c| self.payment_points(v.team, &c))
    }
}
