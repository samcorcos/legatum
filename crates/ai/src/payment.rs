//! What the AI asks and pays for a city handed back in a Peace (`legatum_core::concessions`).
//!
//! Everything is counted in Gold: [`GOLD_PER_VALUE`] for a point of city value, the price of a deal
//! for a resource (`deals.rs`). The payer's budget (`Planner::payment_budget`) is what signing saves
//! it over waiting for the War's end, and never more than most of the worth of the cities it gets
//! back. Any mix within the budget will do. The side that is paid picks the mix worth most to it,
//! after what the payment's conquest points cost (`settlement::package_value`).
//!
//! A resource paid each turn lasts as long as the Peace. Both sides count the turns under the truce
//! in full, and those after it by how likely the payer is to go on ([`Planner::turns_paid`]): one
//! that has the stronger side can end them with a War. A lump is certain, but
//! costs its payer twice as much: goods of later turns are not in its hands yet ([`LATER_PERCENT`]).
use crate::scripted::Planner;
use crate::settlement::Outlook;
use legatum_core::concessions::{
    Concession, HARSH_GOLD, HARSH_LUMP, PaymentView, TURNS, imposed_gold_cap, imposed_lump_request,
};
use legatum_core::diplomacy::{
    MAX_DEAL_GOLD, MAX_DEAL_RESOURCE, PEACE_TRUCE_TURNS, PeaceProposal, ResourceTerm,
};
use legatum_core::limited_wars::CONQUEST_TARGET;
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
/// What we take a rival to ask for each `COST` of a resource, and to pay when it runs short. Its own
/// needs are hidden.
const THEIR_ASK_GOLD: i32 = 75;
/// The steps between larger lumps that are worth comparing.
const LUMP_STEP: i32 = 80;
const THEIR_BID_GOLD: i32 = 40;
/// What each `COST` of a resource we have to spare is worth to us at the peace table.
const SPARE_GOLD: i32 = 40;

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
            resource: goods.map(|g| ResourceTerm {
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

/// A choice of resource, and the most Gold that can go with it.
pub type GoldLimit = (Option<Goods>, i32);

/// The resources worth asking for: none, then every kind both know, at each rate the deposits allow
/// in steps of four past four, and at once in a few steps up to what the payer has (`stock`), or to
/// what an imposed Peace may take of it.
pub fn choices(
    row: &PaymentView,
    claims: &[legatum_core::limited_wars::ClaimView],
    cities: &BTreeSet<CityId>,
    proposer: PlayerId,
    stock: &BTreeMap<Resource, i32>,
    imposed: bool,
    locks: &Locks,
) -> Vec<Option<Goods>> {
    let locked = match locks.resource {
        Some(LockedResource::Term(g)) => Some(g),
        _ => None,
    };
    let mut out = vec![None];
    for resource in Resource::STRATEGIC {
        let limits = row.allowance(claims, cities, proposer, resource);
        let mut add = |at_once: bool, cap: i32, steps: &dyn Fn(i32) -> bool| {
            let form = |amount| Goods {
                resource,
                amount,
                at_once,
            };
            let wanted = (1..=cap).filter(|n| steps(*n) || *n == cap || locked == Some(form(*n)));
            out.extend(wanted.map(|n| Some(form(n))));
        };
        add(false, limits.rate_cap(), &|n| n <= 4 || n % 4 == 0);
        let most = if imposed {
            imposed_lump_request(limits.returned)
        } else {
            MAX_DEAL_RESOURCE
        };
        let has = stock.get(&resource).copied().unwrap_or(0);
        add(true, has.min(most), &|n| {
            [COST, HARSH_LUMP, 2 * HARSH_LUMP].contains(&n) || n % LUMP_STEP == 0
        });
    }
    out.retain(|g| locks.allows(*g));
    out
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
            g.amount * self.turns_paid(payer, recipient) / 100
        }
    }

    /// What a War on `other` adds to its score by ending what we pay it each turn: nothing until
    /// our side is as strong as theirs.
    pub(crate) fn relief(&self, other: TeamId) -> i32 {
        let v = self.view();
        let owed = v.diplomacy.concessions.iter().filter(|r| {
            r.terms.payer == v.me && v.team_of(r.terms.recipient) == other && r.left() > 0
        });
        let cost: i32 = owed
            .filter_map(|r| {
                let t = r.terms.resource?;
                Some(self.stream_cost(t.resource, t.amount, 100 * r.left() as i32))
            })
            .sum();
        if cost == 0 || self.war_balance(other) < 100 {
            return 0;
        }
        (cost / RELIEF_GOLD).min(RELIEF_MOST)
    }

    /// The Gold and stock a payment of ours takes, so nothing else this turn spends them.
    pub(crate) fn commit_payment(&mut self, c: Option<Concession>) {
        let Some(c) = c.filter(|c| c.payer == self.view().me) else {
            return;
        };
        self.gold_left -= c.gold;
        if let Some(t) = c.resource {
            *self.resource_committed.entry(t.resource).or_insert(0) += t.amount;
        }
    }

    /// What `payer` could hand over at once, as the table shows it.
    fn stock_of(&self, payer: PlayerId) -> BTreeMap<Resource, i32> {
        let v = self.view();
        let mut stock = v
            .diplomacy
            .spare_supply
            .get(&payer)
            .cloned()
            .unwrap_or_default();
        if payer == v.me {
            for (resource, n) in &mut stock {
                *n -= self.resource_committed.get(resource).copied().unwrap_or(0);
            }
        }
        stock
    }

    /// The Gold `t` from `payer` costs it.
    fn giving_cost(&self, payer: PlayerId, recipient: PlayerId, t: Goods) -> i32 {
        let ours = payer == self.view().me;
        if t.at_once {
            return if ours {
                self.resource_give_gold(t.resource, t.amount, SPARE_GOLD)
            } else {
                (t.amount * THEIR_ASK_GOLD + COST - 1) / COST
            };
        }
        let turns = self.turns_paid(payer, recipient);
        if ours {
            self.stream_cost(t.resource, t.amount, turns)
        } else {
            t.amount * turns * THEIR_ASK_GOLD * LATER_PERCENT / (100 * 100 * COST)
        }
    }

    /// The Gold `rate` of our own output costs us for `turns` (in hundredths): the uses that income
    /// would have paid for, and never less than goods to spare.
    fn stream_cost(&self, resource: Resource, rate: i32, turns: i32) -> i32 {
        let spare = rate * turns * SPARE_GOLD * LATER_PERCENT / (100 * 100 * COST);
        let used = self.resource_income_gold(resource, rate) * turns / (100 * TURNS as i32);
        spare.max(used)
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
                self.resource_buy_gold(t.resource, all)
            } else if self.runs_short_of(team, t.resource) {
                all * THEIR_BID_GOLD / COST
            } else {
                0
            };
            if t.at_once {
                worth
            } else {
                worth * RECEIPT_PERCENT / 100
            }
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

    /// The Gold `payer` has for a deal: our own less what we keep, a rival's whole treasury.
    fn payable_gold(&self, payer: PlayerId) -> i32 {
        let free = if payer == self.view().me {
            self.deal_gold()
        } else {
            self.treasury(payer)
        };
        free.min(MAX_DEAL_GOLD)
    }

    /// The most Gold the payer's side would add to deliveries of `term`, `None` if those alone are
    /// too much, on terms it would sign for nothing.
    pub(crate) fn gold_on_top(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        [payer, recipient]: [PlayerId; 2],
        term: Option<Goods>,
    ) -> Option<i32> {
        if self.arms_a_winner(o.team, self.view().team_of(recipient)) {
            return None;
        }
        let goods = term.map_or(0, |t| self.giving_cost(payer, recipient, t));
        let left = self.payment_budget(o, cities, payer, recipient) - goods;
        if left < 0 {
            return None;
        }
        if !self.uses_gold(payer) || !self.uses_gold(recipient) {
            return Some(0);
        }
        Some(left.min(self.payable_gold(payer)))
    }

    /// Whether the outlook's side can and should pay `c`.
    pub(crate) fn can_pay(&self, o: &Outlook, cities: &BTreeSet<CityId>, c: &Concession) -> bool {
        self.gold_on_top(o, cities, [c.payer, c.recipient], Goods::of(c))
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
        let mut best = None;
        for (order, (resource, most)) in limits.iter().enumerate() {
            let amounts = match locks.gold {
                Some(gold) => vec![gold],
                // The points step up past `HARSH_GOLD`, so the most is not always the best.
                None => vec![0, HARSH_GOLD.min(*most), *most],
            };
            for gold in amounts.into_iter().filter(|g| g <= most) {
                let c = Goods::with(*resource, gold, pair);
                let points = c.map_or(0, |c| c.points());
                if !allowed(points) {
                    continue;
                }
                let worth = self.package_value(o, cities, c.as_ref());
                let key = (worth, Reverse(points), gold, Reverse(order));
                if best.as_ref().is_none_or(|(old, _)| key > *old) {
                    best = Some((key, c));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// The same for a player who asks what else they can get: never a payment that takes their own
    /// team over the coalition's line, unless the cities and what is locked already do. The flag says
    /// that this ruled out a better one.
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
        let least = limits.iter().filter_map(|(t, most)| {
            let gold = locks.gold.unwrap_or(0);
            (gold <= *most).then(|| Goods::with(*t, gold, pair).map_or(0, |c| c.points()))
        });
        // What is locked costs at least this much, whatever is added.
        let free = crosses(least.min()?);
        let best = self.best_payment(o, cities, pair, limits, locks, |_| true)?;
        let kept = self.best_payment(o, cities, pair, limits, locks, |points| {
            free || !crosses(points)
        })?;
        Some((kept, kept != best))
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
                let limits = if us.front.impose {
                    self.imposed_limits(pair, returned, terms)
                } else if self.accepts(them, cities, None) {
                    let most = |t| Some((t, self.gold_on_top(them, cities, pair, t)?));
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
        terms.into_iter().map(|t| (t, most)).collect()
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
        terms
            .into_iter()
            .filter_map(|t| {
                let most = self.gold_on_top(us, cities, pair, t)?;
                let short = |gold: i32| {
                    let c = Goods::with(t, gold, pair);
                    self.waiting(them, cities) - self.package_value(them, cities, c.as_ref())
                };
                // What is still missing without Gold, then again if that much costs them a point more.
                let first = short(0).clamp(0, MAX_DEAL_GOLD);
                let gold = (first + short(first).max(0)).min(MAX_DEAL_GOLD);
                let c = Goods::with(t, gold, pair).filter(|_| gold <= most)?;
                self.accepts(them, cities, Some(&c)).then_some(c)
            })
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
        let with = |resource, gold| {
            let mut p = p.clone();
            let s = p.settlement.as_mut()?;
            s.concession = Goods::with(resource, gold, pair);
            Some(p)
        };
        let cities: Option<BTreeSet<CityId>> =
            (p.settlement.as_ref()).map(|s| s.cities.iter().copied().collect());
        let (Some(front), Some(cities)) = (self.war_front(p.from), cities) else {
            return Vec::new();
        };
        let o = self.outlook(front, v.team, p.created_turn, p.proposer);
        (terms.iter())
            .filter_map(|&t| {
                let most = self.gold_on_top(&o, &cities, pair, t)?;
                // The answer the whole offer would get (`settlement_answer`).
                let signs = self.settlement_answer(&with(t, most)?, p.from) == Some(true);
                signs.then_some((t, most))
            })
            .collect()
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
        let front = self.war_front(other)?;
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
        let rates = Goods::of(&asked).into_iter().flat_map(|t| {
            let step = if t.at_once { (t.amount / 10).max(1) } else { 1 };
            let amounts = (1..=t.amount).rev().step_by(step as usize);
            amounts.map(move |amount| Some(Goods { amount, ..t }))
        });
        let pair = [asked.payer, asked.recipient];
        let (resource, most) = rates
            .chain([None])
            .find_map(|t| Some((t, self.gold_on_top(&o, &cities, pair, t)?)))?;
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
