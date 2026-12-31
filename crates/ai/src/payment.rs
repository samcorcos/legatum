//! What the AI asks and pays for a city handed back in a Peace (`legatum_core::concessions`).
//!
//! Everything is counted in Gold: [`GOLD_PER_VALUE`] for a point of city value, the price of a deal
//! for a resource (`deals.rs`). The payer's budget (`Planner::payment_budget`) is what signing saves
//! it over waiting for the War's end, and never more than most of the worth of the cities it gets
//! back. Any mix within the budget will do. The side that is paid picks the mix worth most to it,
//! after what the payment's conquest points cost (`settlement::package_value`).
use crate::scripted::Planner;
use crate::settlement::Outlook;
use legatum_core::concessions::{
    self, Concession, HARSH_GOLD, PaymentView, TURNS, imposed_gold_cap,
};
use legatum_core::diplomacy::{MAX_DEAL_GOLD, PeaceProposal, ResourceTerm};
use legatum_core::resources::Resource;
use legatum_core::stockpile::COST;
use legatum_core::{CityId, Order, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// The Gold a point of city value is worth: a town of six people is 16 points.
pub(crate) const GOLD_PER_VALUE: i32 = 20;
/// The most a payer gives, in percent of the worth of the cities that brings home for good.
const BUDGET_PERCENT: i32 = 75;
/// What a promise of deliveries is worth to its recipient: War or a shortage may stop them.
const RECEIPT_PERCENT: i32 = 80;
/// What we take a rival to ask for each `COST` of a resource, and to pay when it runs short. Its own
/// needs are hidden.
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

/// Exactly this resource at this rate, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockedResource {
    None,
    Term(ResourceTerm),
}

impl Locks {
    fn allows(&self, term: Option<ResourceTerm>) -> bool {
        match self.resource {
            None => true,
            Some(LockedResource::None) => term.is_none(),
            Some(LockedResource::Term(t)) => term == Some(t),
        }
    }
}

/// A choice of resource, and the most Gold that can go with it.
pub type GoldLimit = (Option<ResourceTerm>, i32);

/// The resources worth asking for: none, then every kind both know at each rate the deposits allow,
/// in steps of four past four.
pub fn choices(
    row: &PaymentView,
    claims: &[legatum_core::limited_wars::ClaimView],
    cities: &BTreeSet<CityId>,
    proposer: PlayerId,
    locks: &Locks,
) -> Vec<Option<ResourceTerm>> {
    let mut out = vec![None];
    for resource in Resource::STRATEGIC {
        let cap = row.allowance(claims, cities, proposer, resource).rate_cap();
        let steps = (1..=cap).filter(|n| {
            let locked = locks.allows(Some(ResourceTerm {
                resource,
                amount: *n,
            }));
            *n <= 4 || n % 4 == 0 || *n == cap || (locks.resource.is_some() && locked)
        });
        out.extend(steps.map(|amount| Some(ResourceTerm { resource, amount })));
    }
    out.retain(|t| locks.allows(*t));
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

    /// The conquest points `c` brings `team`.
    pub(crate) fn payment_points(&self, team: TeamId, c: &Concession) -> i32 {
        if self.view().team_of(c.recipient) == team {
            concessions::points(c.gold, c.rate())
        } else {
            0
        }
    }

    /// The Gold the deliveries of `t` from `payer` cost it.
    fn giving_cost(&self, payer: PlayerId, recipient: PlayerId, t: ResourceTerm) -> i32 {
        let v = self.view();
        let all = t.amount * TURNS as i32;
        if payer == v.me {
            self.resource_ask_gold(v.team_of(recipient), t.resource, all)
        } else {
            (all * THEIR_ASK_GOLD + COST - 1) / COST
        }
    }

    /// What `c` is worth in Gold to `team`: less than nothing if it pays.
    pub(crate) fn payment_worth(&self, team: TeamId, c: &Concession) -> i32 {
        let v = self.view();
        if v.team_of(c.payer) == team {
            let goods = (c.resource).map_or(0, |t| self.giving_cost(c.payer, c.recipient, t));
            return -(c.gold + goods);
        }
        let goods = c.resource.map_or(0, |t| {
            let all = t.amount * TURNS as i32;
            if c.recipient == v.me {
                self.resource_buy_gold(t.resource, all)
            } else if self.runs_short_of(team, t.resource) {
                all * THEIR_BID_GOLD / COST
            } else {
                0
            }
        });
        c.gold + goods * RECEIPT_PERCENT / 100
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
        term: Option<ResourceTerm>,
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
        self.gold_on_top(o, cities, [c.payer, c.recipient], c.resource)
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
        [payer, recipient]: [PlayerId; 2],
        limits: &[GoldLimit],
        locks: &Locks,
    ) -> Option<Option<Concession>> {
        let mut best = None;
        for (order, (resource, most)) in limits.iter().enumerate() {
            let amounts = match locks.gold {
                Some(gold) => vec![gold],
                // The points step up past `HARSH_GOLD`, so the most is not always the best.
                None => vec![0, HARSH_GOLD.min(*most), *most],
            };
            for gold in amounts.into_iter().filter(|g| g <= most) {
                let c = Concession {
                    payer,
                    recipient,
                    gold,
                    resource: *resource,
                };
                let c = (gold > 0 || resource.is_some()).then_some(c);
                let points = c.map_or(0, |c| concessions::points(c.gold, c.rate()));
                let worth = self.package_value(o, cities, c.as_ref());
                let key = (worth, Reverse(points), gold, Reverse(order));
                if best.as_ref().is_none_or(|(old, _)| key > *old) {
                    best = Some((key, c));
                }
            }
        }
        best.map(|(_, c)| c)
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
            let terms = choices(row, &us.front.cities, cities, v.me, &Locks::default());
            if v.team_of(row.recipient) == v.team {
                let limits = if us.front.impose {
                    self.imposed_limits(pair, returned, terms)
                } else if self.accepts(them, cities, None) {
                    let most = |t| Some((t, self.gold_on_top(them, cities, pair, t)?));
                    terms.into_iter().filter_map(most).collect()
                } else {
                    continue;
                };
                out.extend(self.best_payment(us, cities, pair, &limits, &Locks::default()));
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
        terms: Vec<Option<ResourceTerm>>,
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
        terms: Vec<Option<ResourceTerm>>,
    ) -> Option<Concession> {
        let [payer, recipient] = pair;
        let with = |resource, gold| Concession {
            payer,
            recipient,
            gold,
            resource,
        };
        terms
            .into_iter()
            .filter_map(|t| {
                let most = self.gold_on_top(us, cities, pair, t)?;
                let short = |gold: i32| {
                    let c = with(t, gold);
                    let c = (gold > 0 || t.is_some()).then_some(c);
                    self.waiting(them, cities) - self.package_value(them, cities, c.as_ref())
                };
                // What is still missing without Gold, then again if that much costs them a point more.
                let first = short(0).clamp(0, MAX_DEAL_GOLD);
                let gold = (first + short(first).max(0)).min(MAX_DEAL_GOLD);
                let c = with(t, gold);
                let fits = gold <= most && (gold > 0 || t.is_some());
                (fits && self.accepts(them, cities, Some(&c))).then_some(c)
            })
            .max_by_key(|c| (self.payment_worth(us.team, c), c.resource.is_none()))
    }

    /// The most Gold we would pay `p`'s proposer with each choice of resource, if we get the cities it
    /// returns: only the choices we could sign. Empty if we refuse the cities themselves.
    pub(crate) fn payment_limits(
        &self,
        p: &PeaceProposal,
        recipient: PlayerId,
        terms: &[Option<ResourceTerm>],
    ) -> Vec<GoldLimit> {
        let v = self.view();
        let pair = [v.me, recipient];
        let with = |resource, gold| {
            let mut p = p.clone();
            let s = p.settlement.as_mut()?;
            s.concession = Some(Concession {
                payer: v.me,
                recipient,
                gold,
                resource,
            });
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
        let rates = asked.resource.into_iter().flat_map(|t| {
            (1..=t.amount)
                .rev()
                .map(move |amount| Some(ResourceTerm { amount, ..t }))
        });
        let pair = [asked.payer, asked.recipient];
        let (resource, most) = rates
            .chain([None])
            .find_map(|t| Some((t, self.gold_on_top(&o, &cities, pair, t)?)))?;
        let c = Concession {
            gold: asked.gold.min(most),
            resource,
            ..asked
        };
        (c.gold > 0 || c.resource.is_some()).then(|| Order::ProposeSettlement {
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

    /// The conquest points of the payment our Peace with `enemy` may bring us.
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
