//! Limited wars (Beta, `RuleExperiments::limited_wars`): how the AI settles a War's cities.
//!
//! Every choice compares a treaty with what happens if nobody signs (`Outlook::default_cities`):
//! each side keeps what it occupies when the War runs out. A city is worth `city_value`; conquest
//! points past the coalition's line cost `POINT_COST` each. So a winner returns the cities that
//! would unite its neighbours, and a loser signs when that brings cities home.
//!
//! Nothing here is reached unless `DiplomacyView::limited` is set.
use crate::scripted::Planner;
use legatum_core::diplomacy::{PeaceProposal, TreatyKind};
use legatum_core::limited_wars::{CONQUEST_TARGET, ClaimView, WEARY_PER_TURN, WarFront};
use legatum_core::view::{CityView, PlayerView};
use legatum_core::{CityId, Order, PlayerId, TeamId};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Weariness of either side from which an AI looks for a settlement.
const OFFER_AT: i32 = 30;
/// Weariness from which an AI signs a Peace that moves no city.
const TIRED_AT: i32 = 60;
/// An army this strong against theirs (percent) expects to retake a city.
const CAN_RETAKE: i32 = 100;
/// What one conquest point at or past the coalition's line costs, in city value.
const POINT_COST: i32 = 25;

/// One side's reading of a War's possible ends.
struct Outlook<'a> {
    front: &'a WarFront,
    /// The side reading it.
    team: TeamId,
    points: i32,
    weariness: i32,
    /// The occupied cities that change owner if nobody signs, as this side expects.
    default_cities: BTreeSet<CityId>,
}

impl Planner<'_> {
    fn war_front(&self, enemy: TeamId) -> Option<&WarFront> {
        self.view()
            .diplomacy
            .limited
            .as_ref()?
            .wars
            .iter()
            .find(|w| w.enemy == enemy)
    }

    fn settled_value(&self, city: CityId) -> i32 {
        self.view()
            .cities
            .iter()
            .find(|c| c.id == city)
            .map_or(11, |c| {
                10 + c.population + 30 * i32::from(c.original_capital)
            })
    }

    fn outlook<'a>(&self, front: &'a WarFront, team: TeamId) -> Outlook<'a> {
        let v = self.view();
        let mine = team == v.team;
        let mut default_cities: BTreeSet<CityId> = front
            .cities
            .iter()
            .filter(|c| c.kept)
            .map(|c| c.city)
            .collect();
        let weariness = if mine {
            front.mine.total
        } else {
            front.theirs.total
        };
        let balance = self.war_balance(front.enemy);
        let stronger = if mine {
            balance >= CAN_RETAKE
        } else {
            balance <= 100 * 100 / CAN_RETAKE
        };
        if front.ends_turn.is_none() && stronger && weariness < TIRED_AT {
            // Time enough to win the best lost city back.
            let best = front
                .cities
                .iter()
                .filter(|c| occupied(c) && v.team_of(c.legal) == team)
                .max_by_key(|c| (self.settled_value(c.city), Reverse(c.city)));
            if let Some(best) = best {
                default_cities.remove(&best.city);
            }
        }
        let points = v.diplomacy.limited.as_ref().map_or(0, |l| {
            l.conquests
                .iter()
                .find(|c| c.team == team)
                .map_or(0, |c| c.at_signing)
        });
        Outlook {
            front,
            team,
            points,
            weariness,
            default_cities,
        }
    }

    /// What `cities` changing owner is worth to the outlook's side.
    fn terms_value(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> i32 {
        let v = self.view();
        let mut value = 0;
        let mut points = o.points;
        for c in o.front.cities.iter().filter(|c| cities.contains(&c.city)) {
            let worth = self.settled_value(c.city);
            if v.team_of(c.legal) == o.team {
                // A city nobody has taken is given up only for twice its worth.
                value -= if occupied(c) { worth } else { 2 * worth };
            } else {
                value += worth;
                points += c.points;
            }
        }
        let over = |p: i32| (p - (CONQUEST_TARGET - 1)).max(0);
        value - POINT_COST * (over(points) - over(o.points))
    }

    fn accepts(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> bool {
        let v = self.view();
        let asked: i32 = o
            .front
            .cities
            .iter()
            .filter(|c| cities.contains(&c.city) && !occupied(c) && v.team_of(c.legal) == o.team)
            .map(|c| 2 * self.settled_value(c.city))
            .sum();
        if asked > 0 {
            // Weariness buys no city the enemy never took: only cities coming home do.
            let home: i32 = o
                .front
                .cities
                .iter()
                .filter(|c| {
                    v.team_of(c.legal) == o.team
                        && o.default_cities.contains(&c.city)
                        && !cities.contains(&c.city)
                })
                .map(|c| self.settled_value(c.city))
                .sum();
            if asked > home {
                return false;
            }
        }
        // Never sign away survival, unless waiting out the deadline costs it too.
        let default = o.front.ends_turn.is_some().then_some(&o.default_cities);
        let lost_anyway = default.is_some_and(|d| {
            self.takes_last_capital(o, d) || self.doomed(o, d).len() == self.alive(o.team).count()
        });
        if !lost_anyway {
            let spared = default.map_or_else(BTreeSet::new, |d| self.doomed(o, d));
            if self.takes_last_capital(o, cities) || !self.doomed(o, cities).is_subset(&spared) {
                return false;
            }
        }
        self.terms_value(o, cities) + o.weariness / 5 >= self.terms_value(o, &o.default_cities)
    }

    fn alive(&self, team: TeamId) -> impl Iterator<Item = PlayerId> + '_ {
        let players = self.view().players.iter();
        players
            .filter(move |p| p.alive && p.team == team)
            .map(|p| p.id)
    }

    /// The empires on the outlook's side that these terms leave with no city: each falls alone,
    /// whatever its teammates still own.
    fn doomed(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> BTreeSet<PlayerId> {
        let v = self.view();
        let legal = |c: &CityView| c.occupied_from.unwrap_or(c.owner);
        self.alive(o.team)
            .filter(|p| {
                let lost = |c: &CityView| legal(c) == *p && loses(v, o, cities, c.id);
                let owns_after = |c: &CityView| {
                    let gained = c.owner == *p && self.lawful(c) != o.team;
                    (gained && cities.contains(&c.id)) || (legal(c) == *p && !lost(c))
                };
                // One that gives nothing up has cities we can't see.
                v.cities.iter().any(lost) && !v.cities.iter().any(owns_after)
            })
            .collect()
    }

    fn lawful(&self, c: &CityView) -> TeamId {
        self.view().team_of(c.occupied_from.unwrap_or(c.owner))
    }

    /// Whether these terms leave the other side the only team holding an original capital of its
    /// own, which wins it the game (`scoring::holds_own_capital`).
    fn takes_last_capital(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> bool {
        let v = self.view();
        let other = if o.team == v.team {
            o.front.enemy
        } else {
            v.team
        };
        let after = |c: &CityView| match self.lawful(c) {
            legal if !cities.contains(&c.id) => legal,
            legal if legal == o.team => other,
            legal if legal == other => o.team,
            legal => legal,
        };
        // Any member's capital counts for its team. An unseen one stands while its empire lives.
        let holds = |team: TeamId| {
            v.players.iter().filter(|p| p.team == team).any(|p| {
                let capital = v
                    .cities
                    .iter()
                    .find(|c| c.original_capital_of == Some(p.id));
                capital.map_or(p.alive, |c| after(c) == team)
            })
        };
        holds(other)
            && !v
                .players
                .iter()
                .any(|p| p.alive && p.team != other && holds(p.team))
    }

    /// The best settlement for us that the enemy should sign too: for each side, its most valuable
    /// occupations first.
    fn best_settlement(&self, front: &WarFront) -> Option<Vec<CityId>> {
        let (v, enemy) = (self.view(), front.enemy);
        let (us, them) = (
            self.outlook(front, v.team),
            self.outlook(front, front.enemy),
        );
        let ranked = |holder: TeamId| -> Vec<CityId> {
            let mut held: Vec<&ClaimView> = front
                .cities
                .iter()
                .filter(|c| occupied(c) && v.team_of(c.holder) == holder)
                .collect();
            held.sort_by_key(|c| (Reverse(self.settled_value(c.city)), c.city));
            held.into_iter().map(|c| c.city).collect()
        };
        let (ours, theirs) = (ranked(v.team), ranked(front.enemy));
        // It volunteers no conquest that would unite the neighbours, unless that wins the game.
        let points = v.diplomacy.limited.as_ref().map_or(0, |l| {
            let ours = l.conquests.iter().find(|c| c.team == v.team);
            ours.map_or(0, |c| c.at_answer)
        });
        let unites = |cities: &BTreeSet<CityId>| {
            let gained: i32 = front
                .cities
                .iter()
                .filter(|c| cities.contains(&c.city) && v.team_of(c.legal) == enemy)
                .map(|c| c.points)
                .sum();
            gained > 0
                && points + gained >= CONQUEST_TARGET
                && !self.takes_last_capital(&them, cities)
        };
        let mut best = None;
        for i in 0..=ours.len() {
            for j in 0..=theirs.len() {
                let cities: BTreeSet<CityId> =
                    ours[..i].iter().chain(&theirs[..j]).copied().collect();
                if unites(&cities) || !self.accepts(&us, &cities) || !self.accepts(&them, &cities) {
                    continue;
                }
                let key = (self.terms_value(&us, &cities), Reverse(cities.len()));
                if best
                    .as_ref()
                    .is_none_or(|(old, _): &(_, BTreeSet<CityId>)| key > *old)
                {
                    best = Some((key, cities));
                }
            }
        }
        best.map(|(_, cities)| cities.into_iter().collect())
    }

    /// Peace would hand the War to a team about to win, or to the runaway the others fight.
    fn settlement_vetoed(&self, enemy: TeamId) -> bool {
        crate::hold::rival_hold_of(self.view(), enemy).is_some()
            || self.runaway_refuses_peace(enemy)
    }

    /// The answer to a Peace offer that settles cities, or any offer once we are tired. `None`
    /// leaves the ordinary Peace judgement in charge.
    pub(crate) fn settlement_answer(&self, p: &PeaceProposal, other: TeamId) -> Option<bool> {
        let front = self
            .war_front(other)
            .filter(|_| p.kind == TreatyKind::Peace)?;
        let s = p.settlement.as_ref()?;
        let cities: BTreeSet<CityId> = s.cities.iter().copied().collect();
        // Terms naming a city we can't place are not terms we understand.
        let known = cities
            .iter()
            .all(|id| front.cities.iter().any(|c| c.city == *id) || self.owns(*id));
        // Our own list holds no city of ours they merely ask for: the offer's claims do.
        let mut front = front.clone();
        for c in &s.claims {
            if !front.cities.iter().any(|known| known.city == c.city) {
                front.cities.push(ClaimView {
                    city: c.city,
                    name: String::new(),
                    legal: c.legal,
                    holder: c.holder,
                    points: 2,
                    kept: false,
                    waived: false,
                });
            }
        }
        let o = self.outlook(&front, self.view().team);
        if s.claims.is_empty() {
            let asks_nothing = p.gold >= 0
                && p.gold_per_turn >= 0
                && p.food_per_turn >= 0
                && p.resources.iter().all(|r| r.amount >= 0);
            // A quote is answered next turn, one turn wearier.
            let wait = p.created_turn.saturating_sub(self.view().turn) as i32;
            let tired = o.weariness + wait * WEARY_PER_TURN >= TIRED_AT;
            return (asks_nothing && tired && !self.settlement_vetoed(other)).then_some(true);
        }
        Some(known && !self.settlement_vetoed(other) && self.accepts(&o, &cities))
    }

    /// Whether an offer we won't sign is better left open than declined: while it stands, `other`
    /// keeps less when the War runs out.
    pub(crate) fn settlement_left_open(&self, p: &PeaceProposal, other: TeamId) -> bool {
        p.kind == TreatyKind::Peace
            && self.war_front(other).is_some_and(|front| {
                front
                    .cities
                    .iter()
                    .any(|c| c.waived && self.view().team_of(c.holder) == other)
            })
    }

    fn owns(&self, city: CityId) -> bool {
        self.ctx.own_cities.iter().any(|c| c.id == city)
    }

    /// The settlement to offer `enemy` this turn.
    pub(crate) fn settlement_offer(&self, enemy: TeamId) -> Option<Order> {
        let v = self.view();
        let front = self.war_front(enemy)?;
        if v.diplomacy
            .proposals
            .iter()
            .any(|p| v.diplomacy.counterparty(p, v.team) == enemy)
            || !crate::diplomacy::offer_slot_open(v, enemy)
            || crate::diplomacy::recently_refused(v, enemy, TreatyKind::Peace)
            || !v.diplomacy.actions.iter().any(|a| {
                a.blocked_reason.is_none()
                    && matches!(a.order, Order::ProposeTreaty { to, kind: TreatyKind::Peace, .. } if to == enemy)
            })
            || self.settlement_vetoed(enemy)
        {
            return None;
        }
        let lost = front
            .cities
            .iter()
            .any(|c| occupied(c) && v.team_of(c.legal) == v.team);
        let any = front.cities.iter().any(occupied);
        let wanted = if any {
            front.ends_turn.is_some()
                || front.mine.total.max(front.theirs.total) >= OFFER_AT
                || (lost && self.war_balance(enemy) < CAN_RETAKE)
        } else {
            front.mine.total >= TIRED_AT
        };
        if !wanted {
            return None;
        }
        let cities = if any {
            self.best_settlement(front)?
        } else {
            Vec::new()
        };
        Some(Order::ProposeSettlement { to: enemy, cities })
    }
}

/// Whether these terms take city `id` from the outlook's side.
fn loses(v: &PlayerView, o: &Outlook, cities: &BTreeSet<CityId>, id: CityId) -> bool {
    cities.contains(&id)
        && o.front
            .cities
            .iter()
            .any(|c| c.city == id && v.team_of(c.legal) == o.team)
}

fn occupied(c: &ClaimView) -> bool {
    c.legal != c.holder
}
