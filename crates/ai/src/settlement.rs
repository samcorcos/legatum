//! How the AI settles a War's cities.
//!
//! Every choice compares a treaty with what happens if nobody signs (`Outlook::default_cities`):
//! each side keeps what it occupies when the War runs out. A city is worth `settled_value`. Each
//! conquest point from the coalition's line on costs `POINT_COST` times the army of the neighbours
//! who could join, as a share of the conqueror's own (`danger`), and more than any city once they
//! are as strong as it is, when a pact attacks. So a winner beside strong
//! neighbours returns cities, one beside weak ones keeps more, and a loser signs when that brings
//! cities home or it can't win them back. Points count at the weight the terms leave a side with
//! (`legatum_core::position`), so the strongest keeps less than the weakest.
//!
//! A payment for a city handed back (`payment.rs`) is weighed on the same scale: this is all the
//! war score there is, and no player sees it.
//!
//! Nothing here is reached unless `DiplomacyView::limited` is set.
use crate::analysis::{attack_power, defense_power};
use crate::diplomacy::strength;
use crate::payment::GOLD_PER_VALUE;
use crate::scripted::Planner;
use legatum_core::concessions::Concession;
use legatum_core::diplomacy::pact::{LAUNCH_PERCENT, reach_at};
use legatum_core::diplomacy::{PeaceProposal, TreatyKind};
use legatum_core::experiments::FactionRule;
use legatum_core::limited_wars::{
    CITY_POINTS, CONQUEST_TARGET, ClaimView, ConquestView, LimitedWarsView, WEARY_PER_TURN,
    WarFront,
};
use legatum_core::position::{self, Standing, weighed};
use legatum_core::view::{CityView, PlayerPublic};
use legatum_core::{CityId, Faction, Order, PlayerId, TeamId, UnitKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Cities that change owner by law, and their new owner.
pub(crate) type Titles = BTreeMap<CityId, PlayerId>;

/// One way our other Wars may settle: the cities that move, and at the end of which turn.
type Path = Vec<(u32, Titles)>;

/// Weariness of either side from which an AI looks for a settlement.
const OFFER_AT: i32 = 30;
/// Weariness from which an AI signs a Peace that moves no city.
const TIRED_AT: i32 = 60;
/// An army this strong against theirs (percent) expects to retake a city, twice as strong two.
const CAN_RETAKE: i32 = 100;
/// Weariness of either side from which the War ends too soon to retake one: ten turns are left.
const TOO_LATE_AT: i32 = 100 - 10 * WEARY_PER_TURN;
/// What a city's conquest points at or past the coalition's line cost, in city value: this much times
/// the `danger`, below the strength at which a pact attacks.
const POINT_COST: i32 = 25;
/// And from that strength on: more than any city is worth.
const WAR_COST: i32 = 100;
/// What keeping a city, or a payment, is worth on top when a mission asks for exactly that.
const MISSION_CITY: i32 = 30;

/// One side's reading of a War's possible ends.
pub(crate) struct Outlook<'a> {
    pub front: &'a WarFront,
    /// The side reading it.
    pub team: TeamId,
    /// Its conquests still remembered when these terms take effect, and when the deadline comes.
    points: i32,
    waited_points: i32,
    /// What our other Wars may still bring it by then.
    pending: Pending,
    /// The army of the neighbours a conquest would unite against it, as a percent of its own.
    danger: i32,
    weariness: i32,
    /// The occupied cities that change owner if nobody signs, as this side expects.
    pub default_cities: BTreeSet<CityId>,
    /// The turn at whose end these terms would take effect.
    at: u32,
    /// Who gets a listed city nobody took.
    asker: PlayerId,
    /// Every way our other Wars may settle meanwhile.
    paths: Vec<Path>,
}

/// What settling other Wars may bring a side: the usual conquest points, and where every empire
/// then stands.
#[derive(Clone)]
struct Pending {
    points: i32,
    standings: Vec<Standing>,
}

impl Pending {
    /// How much of its usual points `team` is counted once `moves` are made too.
    fn weight(
        &self,
        team: TeamId,
        moves: impl IntoIterator<Item = (PlayerId, Option<PlayerId>)>,
    ) -> i32 {
        position::position(&position::after(&self.standings, moves), team).weight
    }
}

/// What the Peace we plan with one enemy means for one city we occupy (`Planner::peace_plan`).
pub(crate) struct PeacePlan {
    /// The city would become ours.
    pub kept: bool,
    /// The War's last turn, once it is known.
    pub last_turn: Option<i32>,
    /// The wearier side's weariness.
    pub weariness: i32,
    /// Our conquests without this city, once it could be destroyed.
    points: i32,
    /// What its own points would count, in percent.
    weight: i32,
    /// The army of the neighbours it would unite against us, as a percent of ours.
    danger: i32,
}

impl PeacePlan {
    /// What destroying the city costs in city value, with `burning` others destroyed before it.
    pub(crate) fn conquest_cost(&self, burning: i32) -> i32 {
        let city = weighed(CITY_POINTS, self.weight);
        let before = self.points + burning * city;
        backlash(self.danger, before, before + city)
    }
}

/// What going from `before` conquest points to `after` costs in city value. The first point over the
/// coalition's line costs as much as a whole city past it.
fn backlash(danger: i32, before: i32, after: i32) -> i32 {
    let over = |p: i32| {
        if p < CONQUEST_TARGET {
            0
        } else {
            p - (CONQUEST_TARGET - CITY_POINTS)
        }
    };
    point_cost(danger) * (over(after) - over(before)) / (100 * CITY_POINTS)
}

/// A whole city's points past the coalition's line, in hundredths of city value.
fn point_cost(danger: i32) -> i32 {
    if danger >= LAUNCH_PERCENT {
        WAR_COST * 100
    } else {
        POINT_COST * danger
    }
}

impl Planner<'_> {
    /// The cities we would keep are those of the settlement we offer, else of the one we would
    /// offer now, or, if there is none the enemy should sign, those the War's end would leave us.
    /// `destroyed` is the turn that first sees the city gone. None once a Peace is signed, or if
    /// destroying the city this turn would void one on the table.
    pub(crate) fn peace_plan(
        &self,
        enemy: TeamId,
        city: CityId,
        destroyed: u32,
    ) -> Option<PeacePlan> {
        let v = self.view();
        let front = self.war_front(enemy)?;
        let offered = self.offered_cities(enemy);
        let open = offered.is_some() || self.teammate_may_settle(front);
        if self.signed.contains(&enemy) || (open && destroyed == v.turn + 1) {
            return None;
        }
        let planned = offered.or_else(|| Some(self.best_settlement(front)?.0));
        let gained: Vec<&ClaimView> = front
            .cities
            .iter()
            .filter(|c| v.team_of(c.legal) == enemy)
            .filter(|c| match &planned {
                Some(cities) => cities.contains(&c.city),
                None => c.kept && occupied(c),
            })
            .collect();
        let limited = v.diplomacy.limited.as_ref()?;
        let ours = limited.conquests.iter().find(|c| c.team == v.team);
        let end = front.ends_turn.or(front.due_turn).filter(|_| !front.waits);
        let pending = self.pending(enemy);
        let others = || gained.iter().filter(|c| c.city != city);
        let moves = others().map(|c| (c.legal, Some(c.holder)));
        let burnt = front.cities.iter().find(|c| c.city == city);
        let burnt = burnt.map(|c| (c.legal, None));
        let usual = pending.points + others().map(|c| c.points).sum::<i32>();
        Some(PeacePlan {
            kept: gained.iter().any(|c| c.city == city),
            last_turn: end.map(|t| t as i32),
            weariness: front.mine.total.max(front.theirs.total),
            points: ours.map_or(0, |c| c.remembered(destroyed))
                + weighed(usual, pending.weight(v.team, moves.clone())),
            weight: pending.weight(v.team, moves.chain(burnt)),
            danger: self.danger(front, v.team),
        })
    }

    fn open_peace(&self, from: TeamId, to: TeamId) -> Option<&PeaceProposal> {
        let mut open = self.view().diplomacy.proposals.iter();
        open.find(|p| p.kind == TreatyKind::Peace && p.from == from && p.to == to)
    }

    /// The cities that change owner in our own offer to `enemy`: this turn's, or one still open.
    fn offered_cities(&self, enemy: TeamId) -> Option<Vec<CityId>> {
        if let Some(titles) = self.settled.get(&enemy) {
            return Some(titles.keys().copied().collect());
        }
        let p = self.open_peace(self.view().team, enemy)?;
        let cities = p.settlement.iter().flat_map(|s| s.cities.iter().copied());
        Some(cities.collect())
    }

    /// A teammate could end this War this turn, by signing the enemy's offer or imposing Peace. If
    /// we play alone, we have already decided.
    fn teammate_may_settle(&self, front: &WarFront) -> bool {
        let v = self.view();
        self.alive(v.team).any(|p| p != v.me)
            && (front.impose || self.open_peace(front.enemy, v.team).is_some())
    }

    pub(crate) fn war_front(&self, enemy: TeamId) -> Option<&WarFront> {
        self.view()
            .diplomacy
            .limited
            .as_ref()?
            .wars
            .iter()
            .find(|w| w.enemy == enemy)
    }

    pub(crate) fn settled_value(&self, city: CityId) -> i32 {
        self.view()
            .cities
            .iter()
            .find(|c| c.id == city)
            .map_or(11, |c| {
                10 + c.population + 30 * i32::from(c.original_capital)
            })
    }

    pub(crate) fn outlook<'a>(
        &self,
        front: &'a WarFront,
        team: TeamId,
        at: u32,
        asker: PlayerId,
    ) -> Outlook<'a> {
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
        let balance = if mine {
            balance
        } else {
            100 * 100 / balance.max(1)
        };
        let later = front.mine.total.max(front.theirs.total);
        if front.ends_turn.is_none() && later < TOO_LATE_AT {
            // Time enough to win the best lost cities back, one for each army as big as theirs.
            let mut lost: Vec<&ClaimView> = front.cities.iter().filter(|c| occupied(c)).collect();
            lost.retain(|c| v.team_of(c.legal) == team);
            lost.sort_by_key(|c| (Reverse(self.settled_value(c.city)), c.city));
            for c in lost.iter().take((balance / CAN_RETAKE) as usize) {
                default_cities.remove(&c.city);
            }
        }
        let limited = v.diplomacy.limited.as_ref();
        let conquests = limited.and_then(|l| l.conquests.iter().find(|c| c.team == team));
        let pending = if mine {
            self.pending(front.enemy)
        } else {
            Pending {
                points: 0,
                standings: self.standings(),
            }
        };
        // Older conquests may be forgotten by the turn after this one.
        let points_at = |turn: u32| {
            let points = |c: &ConquestView| {
                if turn > v.turn {
                    c.at_answer
                } else {
                    c.at_signing
                }
            };
            conquests.map_or(0, points)
        };
        Outlook {
            front,
            team,
            points: points_at(at),
            waited_points: (front.at_deadline).map_or(points_at(at), |[ours, theirs]| {
                if mine { ours } else { theirs }
            }),
            pending,
            danger: self.danger(front, team),
            weariness,
            default_cities,
            at,
            asker,
            paths: self.paths(front.enemy, at),
        }
    }

    /// How strong the neighbours are who could unite against `team`, a side of `front`, once it
    /// conquers too much: their armies, as far as they reach it, as a percent of its own.
    fn danger(&self, front: &WarFront, team: TeamId) -> i32 {
        let v = self.view();
        let first = v.diplomacy.limited.as_ref().and_then(|l| l.first_target);
        if first == Some(team) {
            // They already come for a team this near victory, conquests or not.
            return 0;
        }
        let held = |t: TeamId| v.cities.iter().filter(move |c| v.team_of(c.owner) == t);
        let joiners = if team == v.team {
            &front.joiners
        } else {
            &front.enemy_joiners
        };
        let army: i32 = joiners
            .iter()
            .filter(|t| !v.teams_at_war(**t, team))
            .map(|t| {
                let gaps = held(*t).flat_map(|a| held(team).map(|b| a.pos.distance(b.pos)));
                // One whose near city we have never seen: call it half its army.
                let reach = match reach_at(gaps.min()) {
                    0 => 50,
                    reach => reach,
                };
                strength(v, *t) * reach / 100
            })
            .sum();
        let danger = army * 100 / strength(v, team).max(1);
        // Neighbours turn on a team near victory before they turn on a conqueror.
        if first.is_some() { danger / 2 } else { danger }
    }

    /// What `cities` changing owner is worth to the outlook's side.
    fn terms_value(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> i32 {
        self.value_with(o, cities, o.points, 0)
    }

    /// `terms_value` in Gold, with what `pay` brings or costs that side.
    pub(crate) fn package_value(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        pay: Option<&Concession>,
    ) -> i32 {
        let points = pay.map_or(0, |c| self.payment_points(o.team, c));
        // A payment that finishes a mission is worth more than what arrives.
        let ours = o.team == self.view().team;
        let mission = if ours && pay.is_some_and(|c| self.finishes_mission(cities, c)) {
            MISSION_CITY
        } else {
            0
        };
        (self.value_with(o, cities, o.points, points) + mission) * GOLD_PER_VALUE
            + pay.map_or(0, |c| self.payment_worth(o.team, c))
    }

    /// The same for a side that has `before` conquest points by then, and gets `extra` with them.
    fn value_with(&self, o: &Outlook, cities: &BTreeSet<CityId>, before: i32, extra: i32) -> i32 {
        let v = self.view();
        let mut value = 0;
        let mut points = o.pending.points + extra;
        for c in o.front.cities.iter().filter(|c| cities.contains(&c.city)) {
            let worth = self.settled_value(c.city);
            if v.team_of(c.legal) == o.team {
                // A city nobody has taken is given up only for twice its worth.
                value -= if occupied(c) { worth } else { 2 * worth };
            } else {
                value += worth;
                // A mission that asks for the land is worth more than the land.
                if o.team == v.team && self.mission_keeps(c.city) {
                    value += MISSION_CITY;
                }
                points += c.points;
            }
        }
        if points == 0 {
            return value;
        }
        let moves = LimitedWarsView::moves(o.front, cities, o.asker);
        let moves = moves.map(|(c, to)| (c.legal, Some(to)));
        let without = weighed(o.pending.points, o.pending.weight(o.team, []));
        let with = weighed(points, o.pending.weight(o.team, moves));
        value - backlash(o.danger, before + without, before + with)
    }

    /// Whether the outlook's side should agree to these terms: nothing it can't afford to lose, and
    /// at least as good for it as waiting.
    pub(crate) fn accepts(
        &self,
        o: &Outlook,
        cities: &BTreeSet<CityId>,
        pay: Option<&Concession>,
    ) -> bool {
        match pay {
            // A payer first asks whether it would sign for nothing.
            Some(c) if self.view().team_of(c.payer) == o.team => {
                self.accepts(o, cities, None) && self.can_pay(o, cities, c)
            }
            _ => self
                .sound(o, cities)
                .unwrap_or_else(|| self.package_value(o, cities, pay) >= self.waiting(o, cities)),
        }
    }

    /// What signing must be worth to the outlook's side, in Gold: the War's end if nobody signs, less
    /// what weariness adds to signing.
    pub(crate) fn waiting(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> i32 {
        // Weariness buys peace with what is already lost, never with what its own army holds.
        let returns = o.front.cities.iter().any(|c| {
            self.view().team_of(c.holder) == o.team
                && o.default_cities.contains(&c.city)
                && !cities.contains(&c.city)
        });
        let give = if returns { 0 } else { o.weariness / 5 };
        (self.value_with(o, &o.default_cities, o.waited_points, 0) - give) * GOLD_PER_VALUE
    }

    /// Whether these terms must be refused, or signed, whatever they are worth. `None` leaves it to
    /// their worth.
    fn sound(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> Option<bool> {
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
                return Some(false);
            }
        }
        // Never sign away survival or the game, however our other Wars settle, unless waiting out
        // the deadline costs it too.
        let signed = (o.at, self.ceded(o.front, cities, o.asker));
        let waited = match o.front.ends_turn.filter(|_| !o.front.waits) {
            Some(end) => (end, self.ceded(o.front, &o.default_cities, o.asker)),
            None => (o.at, Titles::new()),
        };
        let alive = self.alive(o.team).count();
        // Signing itself away wins nothing: it can fight on until the deadline.
        if o.paths
            .iter()
            .all(|path| self.fate(o, path, &signed).1.len() == alive)
        {
            return Some(false);
        }
        if o.paths.iter().any(|path| {
            let (lost, doomed) = self.fate(o, path, &waited);
            if lost || doomed.len() == alive {
                return false;
            }
            let (loses, dooms) = self.fate(o, path, &signed);
            loses || !dooms.is_subset(&doomed)
        }) {
            return Some(false);
        }
        self.wins(o, cities).then_some(true)
    }

    /// Whether these terms win the outlook's side the game as they take effect, however our other
    /// Wars settle.
    fn wins(&self, o: &Outlook, cities: &BTreeSet<CityId>) -> bool {
        let treaty = (o.at, self.ceded(o.front, cities, o.asker));
        o.paths
            .iter()
            .all(|path| self.last_capital(&Self::titles(path, &treaty, o.at)) == Some(o.team))
    }

    fn alive(&self, team: TeamId) -> impl Iterator<Item = PlayerId> + '_ {
        let players = self.view().players.iter();
        players
            .filter(move |p| p.alive && p.team == team)
            .map(|p| p.id)
    }

    /// Whose the cities of a treaty over `front` become if `cities` change owner: a city nobody
    /// took goes to `asker`.
    pub(crate) fn ceded(
        &self,
        front: &WarFront,
        cities: &BTreeSet<CityId>,
        asker: PlayerId,
    ) -> Titles {
        let listed = front.cities.iter().filter(|c| cities.contains(&c.city));
        listed
            .map(|c| (c.city, if occupied(c) { c.holder } else { asker }))
            .collect()
    }

    /// The ways our War with `other` may settle on its own, from turn `at`: a deadline comes when
    /// due, and a treaty may or may not take effect. One we signed this turn can still lapse, if its
    /// proposer withdraws it or an army takes one of its cities first.
    fn endings(&self, other: &WarFront, at: u32) -> Vec<Path> {
        let v = self.view();
        let deadline = other.ends_turn.or(other.due_turn);
        let mut settled = Vec::new();
        if let Some(end) = deadline {
            // Its holder keeps a waived city after all if it withdraws the offer that returns it.
            for withdrawn in [false, true] {
                let kept = other.cities.iter();
                let kept = kept.filter(|c| c.kept || (withdrawn && c.waived));
                let kept = kept.map(|c| c.city).collect();
                settled.push((end.max(at), self.ceded(other, &kept, v.me)));
            }
        }
        if deadline.is_none() || other.waits {
            settled.push((at, Titles::new()));
        }
        settled.extend(self.settled.get(&other.enemy).map(|t| (at, t.clone())));
        let open = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.kind == TreatyKind::Peace && p.from == v.team && p.to == other.enemy);
        for p in open {
            let cities = p.settlement.iter().flat_map(|s| s.cities.iter().copied());
            settled.push((at, self.ceded(other, &cities.collect(), p.proposer)));
        }
        let mut endings: Vec<Path> = Vec::new();
        for (turn, titles) in settled {
            let ending: Path = (!titles.is_empty())
                .then_some((turn, titles))
                .into_iter()
                .collect();
            if !endings.contains(&ending) {
                endings.push(ending);
            }
        }
        endings
    }

    fn other_wars(&self, enemy: TeamId) -> impl Iterator<Item = &WarFront> {
        let wars = self.view().diplomacy.limited.iter().flat_map(|l| &l.wars);
        wars.filter(move |w| w.enemy != enemy)
    }

    /// The rivals' capitals another rival's army holds: Peace between those two may hand each over
    /// any turn, and we can't see when.
    fn capitals_at_stake(&self) -> impl Iterator<Item = (CityId, PlayerId)> {
        let v = self.view();
        let capitals = v.cities.iter().filter(|c| c.original_capital_of.is_some());
        capitals.filter_map(|c| {
            let (legal, holder) = (v.team_of(c.occupied_from?), v.team_of(c.owner));
            let theirs = legal != v.team && holder != v.team && legal != holder;
            theirs.then_some((c.id, c.owner))
        })
    }

    /// Every combination of our other Wars' endings, and of the rivals' own.
    fn paths(&self, enemy: TeamId, at: u32) -> Vec<Path> {
        let ours = self.other_wars(enemy).map(|w| self.endings(w, at));
        let theirs = self
            .capitals_at_stake()
            .map(|(city, to)| vec![Path::new(), vec![(at, [(city, to)].into())]]);
        ours.chain(theirs)
            .fold(vec![Path::new()], |paths, endings| {
                let mut all = Vec::with_capacity(paths.len() * endings.len());
                for path in &paths {
                    all.extend(endings.iter().map(|e| [&path[..], e].concat()));
                }
                all
            })
    }

    fn standings(&self) -> Vec<Standing> {
        let limited = self.view().diplomacy.limited.as_ref();
        limited.map_or(Vec::new(), |l| l.standings.clone())
    }

    /// The most conquest points our other Wars may still bring us, and the cities that move with them.
    fn pending(&self, enemy: TeamId) -> Pending {
        let v = self.view();
        let mut points = 0;
        let mut moves = Vec::new();
        for w in self.other_wars(enemy) {
            let gain = |path: &Path| {
                let moved = |c: &ClaimView| {
                    let to = path.iter().find_map(|(_, titles)| titles.get(&c.city))?;
                    Some((c.points, c.legal, *to))
                };
                let moved: Vec<_> = w.cities.iter().filter_map(moved).collect();
                let ours = |(_, legal, to): &&(i32, PlayerId, PlayerId)| {
                    v.team_of(*legal) != v.team && v.team_of(*to) == v.team
                };
                let points: i32 = moved.iter().filter(ours).map(|(n, ..)| n).sum();
                (points, moved)
            };
            let endings = self.endings(w, v.turn);
            // The first of those worth as much, so the order of the list decides.
            let most = endings.iter().map(gain).rev().max_by_key(|(n, _)| *n);
            let (cities, moved) = most.unwrap_or_default();
            points += cities + self.paid_points(w.enemy);
            moves.extend(moved.into_iter().map(|(_, legal, to)| (legal, Some(to))));
        }
        Pending {
            points,
            standings: position::after(&self.standings(), moves),
        }
    }

    /// Every city that has changed owner by the end of `turn`.
    fn titles(path: &Path, treaty: &(u32, Titles), turn: u32) -> Titles {
        let done = path.iter().chain([treaty]).filter(|(t, _)| *t <= turn);
        done.flat_map(|(_, titles)| titles.iter().map(|(c, p)| (*c, *p)))
            .collect()
    }

    /// Whether a rival wins at some turn's end along `path` with `treaty`, and who of the
    /// outlook's side falls.
    fn fate(&self, o: &Outlook, path: &Path, treaty: &(u32, Titles)) -> (bool, BTreeSet<PlayerId>) {
        let moves = || path.iter().chain([treaty]);
        let turns: BTreeSet<u32> = moves().map(|(t, _)| *t).collect();
        let mut loses = false;
        let (mut titles, mut fallen) = (Titles::new(), BTreeSet::new());
        for turn in turns {
            for (_, moved) in moves().filter(|(t, _)| *t == turn) {
                // The Wars of an empire that has already fallen give it nothing.
                let standing = moved.iter().filter(|(_, p)| !fallen.contains(*p));
                titles.extend(standing.map(|(c, p)| (*c, *p)));
            }
            loses |= self.last_capital(&titles).is_some_and(|w| w != o.team);
            fallen.extend(self.cityless(&titles));
        }
        let v = self.view();
        fallen.retain(|p| v.team_of(*p) == o.team);
        (loses, fallen)
    }

    /// The War an offer would settle, with the cities of ours it merely asks for: our own list
    /// holds none of them.
    fn offered_front(&self, p: &PeaceProposal, other: TeamId) -> Option<WarFront> {
        let mut front = self.war_front(other)?.clone();
        for c in p.settlement.iter().flat_map(|s| &s.claims) {
            if !front.cities.iter().any(|known| known.city == c.city) {
                front.cities.push(ClaimView {
                    city: c.city,
                    name: String::new(),
                    legal: c.legal,
                    holder: c.holder,
                    points: 2 * CITY_POINTS,
                    kept: false,
                    waived: false,
                });
            }
        }
        Some(front)
    }

    /// Remember a Peace signed this turn, for the offers judged after it.
    pub(crate) fn note_signed(&mut self, p: &PeaceProposal, other: TeamId) {
        if let Some(front) = self.offered_front(p, other) {
            let cities = p.settlement.iter().flat_map(|s| s.cities.iter().copied());
            let titles = self.ceded(&front, &cities.collect(), p.proposer);
            self.settled.insert(other, titles);
            self.signed.insert(other);
            self.note_payment(other, p.settlement.as_ref().and_then(|s| s.concession));
        }
    }

    /// Remember a settlement offered this turn, or imposed, which nobody has to sign.
    pub(crate) fn note_offered(
        &mut self,
        enemy: TeamId,
        cities: &[CityId],
        pay: Option<Concession>,
        imposed: bool,
    ) {
        self.note_payment(enemy, pay);
        if let Some(front) = self.war_front(enemy) {
            let cities = cities.iter().copied().collect();
            let titles = self.ceded(front, &cities, self.view().me);
            self.settled.insert(enemy, titles);
            if imposed {
                self.signed.insert(enemy);
            }
        }
    }

    /// One AI, its first, settles for a team, so two never agree treaties that together ruin it.
    pub(crate) fn settles_for_team(&self) -> bool {
        let v = self.view();
        let mut team = v.players.iter().filter(|q| q.team == v.team);
        team.find(|q| q.alive && !q.is_human)
            .is_none_or(|q| q.id == v.me)
    }

    /// The empires left with no city: each falls alone, whatever its teammates still own.
    pub(crate) fn cityless(&self, titles: &Titles) -> BTreeSet<PlayerId> {
        let cities = &self.view().cities;
        let legal = |c: &CityView| c.occupied_from.unwrap_or(c.owner);
        let after = |c: &CityView| titles.get(&c.id).copied().unwrap_or(legal(c));
        let living = self.view().players.iter().filter(|p| p.alive);
        living
            .map(|p| p.id)
            .filter(|p| {
                // One that gives nothing up has cities we can't see.
                cities.iter().any(|c| legal(c) == *p && after(c) != *p)
                    && !cities.iter().any(|c| after(c) == *p)
            })
            .collect()
    }

    /// The only team left with an original capital of its own, if it has fought a rival: that wins
    /// it the game (`scoring::holds_own_capital`). Which capitals stand now is public.
    fn last_capital(&self, titles: &Titles) -> Option<TeamId> {
        let v = self.view();
        let stands = |p: &PlayerPublic| {
            let capital = v
                .cities
                .iter()
                .find(|c| c.original_capital_of == Some(p.id));
            let moved = capital.and_then(|c| titles.get(&c.id));
            moved.map_or(p.capital_stands, |to| v.team_of(*to) == p.team)
        };
        let teams: BTreeSet<TeamId> = v
            .players
            .iter()
            .filter(|p| self.alive(p.team).next().is_some() && stands(p))
            .map(|p| p.team)
            .collect();
        let holder = teams.first().copied().filter(|_| teams.len() == 1);
        holder.filter(|t| crate::winchance::has_fought(v, *t))
    }

    /// Whether we may impose Peace on `enemy` this turn, so its offers and its answer don't matter.
    pub(crate) fn can_impose(&self, enemy: TeamId) -> bool {
        self.war_front(enemy).is_some_and(|w| w.impose) && self.settles_for_team()
    }

    /// The best settlement for us that the enemy should sign too, or any we can impose: for each
    /// side, its most valuable occupations first, with the best payment that goes with them.
    fn best_settlement(&self, front: &WarFront) -> Option<(Vec<CityId>, Option<Concession>)> {
        let v = self.view();
        // The earliest they can sign; an imposed Peace comes this turn.
        let at = v.turn + u32::from(!front.impose);
        let (us, them) = (
            self.outlook(front, v.team, at, v.me),
            self.outlook(front, front.enemy, at, v.me),
        );
        let ranked = |holder: TeamId| -> Vec<CityId> {
            let mut held: Vec<&ClaimView> = front
                .cities
                .iter()
                .filter(|c| occupied(c) && v.team_of(c.holder) == holder)
                // One a mission asks us to give back is not claimed.
                .filter(|c| holder != v.team || !self.mission_returns(c.city))
                .collect();
            held.sort_by_key(|c| (Reverse(self.settled_value(c.city)), c.city));
            held.into_iter().map(|c| c.city).collect()
        };
        let (ours, theirs) = (ranked(v.team), ranked(front.enemy));
        // The cities worth the neighbours' anger, one by one; then every one, which may win outright.
        let mut worth = BTreeSet::new();
        for c in &ours {
            let without = self.terms_value(&us, &worth);
            worth.insert(*c);
            if self.terms_value(&us, &worth) <= without {
                worth.remove(c);
            }
        }
        let worth: Vec<CityId> = ours.iter().copied().filter(|c| worth.contains(c)).collect();
        let keeps = (0..=worth.len()).map(|n| &worth[..n]);
        let keeps = keeps.chain((1..=ours.len()).map(|n| &ours[..n]));
        let mut best = None;
        for keep in keeps {
            for j in 0..=theirs.len() {
                if front.impose && j > 0 {
                    break;
                }
                let cities: BTreeSet<CityId> = keep.iter().chain(&theirs[..j]).copied().collect();
                let wins = self.wins(&us, &cities);
                for pay in self.payments(&us, &them, &cities) {
                    let pay = pay.as_ref();
                    // An imposed win ends the game before anything else can happen.
                    let ours = (front.impose && wins) || self.accepts(&us, &cities, pay);
                    if !ours || !(front.impose || self.accepts(&them, &cities, pay)) {
                        continue;
                    }
                    let worth = self.package_value(&us, &cities, pay);
                    // Of two as good, the one that moves fewer cities, then the one that asks nothing.
                    let key = (wins, worth, Reverse(cities.len()), pay.is_none());
                    if best.as_ref().is_none_or(
                        |(old, ..): &((bool, i32, Reverse<usize>, bool), _, _)| key > *old,
                    ) {
                        best = Some((key, cities.clone(), pay.copied()));
                    }
                }
            }
        }
        best.map(|(_, cities, pay)| (cities.into_iter().collect(), pay))
    }

    /// Peace would hand the War to a team about to win (`rival_hold_of`, never lifted by
    /// collapse), a launched coalition pact target (< 8t war), or the runaway the others fight
    /// (`coalition_pact_or_hold_active` / `runaway_leads`, both lifted when any city of the team
    /// is about to fall under `team_collapsing()`).
    pub(crate) fn settlement_vetoed(&self, enemy: TeamId) -> bool {
        crate::hold::rival_hold_of(self.view(), enemy).is_some()
            || ((self.coalition_pact_or_hold_active(enemy) || self.runaway_leads(enemy))
                && !self.team_collapsing())
    }

    /// `collapsing` for the whole team: its speaker answers for every city and defender it has.
    pub(crate) fn team_collapsing(&self) -> bool {
        let v = self.view();
        let ours = |p: PlayerId| v.team_of(p) == v.team;
        // An occupied city is not its holder's to lose, and stays put when a capital falls.
        let owned = || v.cities.iter().filter(|c| c.occupied_from.is_none());
        owned().filter(|c| ours(c.owner)).any(|c| {
            // The fall of Constantinople, for whichever empire is Byzantium.
            let riders = v.faction_of(c.owner) == Faction::Byzantium
                && self.rule_on(FactionRule::ByzantiumCollapse)
                && c.is_capital
                && owned().any(|o| o.owner == c.owner && o.id != c.id);
            self.falling(c, riders, || {
                v.units
                    .iter()
                    .filter(|u| {
                        ours(u.owner)
                            && u.military
                            && u.kind != UnitKind::Scout
                            && u.pos.distance(c.pos) <= 2
                    })
                    .map(|u| defense_power(v, u).max(attack_power(v, u)))
                    .sum()
            })
        })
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
            .all(|id| front.cities.iter().any(|c| c.city == *id) || self.holds(*id));
        // We dictate our own terms instead.
        if self.can_impose(other) && !self.settlement_vetoed(other) {
            return Some(false);
        }
        // A quote is answered next turn, one turn wearier.
        let wait = p.created_turn.saturating_sub(self.view().turn);
        let front = self.offered_front(p, other)?;
        let o = self.outlook(
            &front,
            self.view().team,
            self.view().turn + wait,
            p.proposer,
        );
        if s.claims.is_empty() {
            let asks_nothing = p.gold >= 0
                && p.gold_per_turn >= 0
                && p.food_per_turn >= 0
                && p.resources.iter().all(|r| r.amount >= 0);
            let tired = o.weariness + wait as i32 * WEARY_PER_TURN >= TIRED_AT;
            return (asks_nothing && tired && !self.settlement_vetoed(other)).then_some(true);
        }
        let ours_to_say = s.concession.is_none() || self.answers(p);
        Some(
            known
                && ours_to_say
                && !self.settlement_vetoed(other)
                && self.accepts(&o, &cities, s.concession.as_ref()),
        )
    }

    /// Whether an offer we won't sign is better left open than declined: while it stands, `other`
    /// keeps less when the War runs out.
    pub(crate) fn settlement_left_open(&self, p: &PeaceProposal, other: TeamId) -> bool {
        p.kind == TreatyKind::Peace
            && self.war_front(other).is_some_and(|front| {
                front.impose
                    || front
                        .cities
                        .iter()
                        .any(|c| c.waived && self.view().team_of(c.holder) == other)
            })
    }

    /// Whether `city` is our team's: its speaker may trade a teammate's town.
    fn holds(&self, city: CityId) -> bool {
        let v = self.view();
        v.cities
            .iter()
            .any(|c| c.id == city && v.team_of(c.owner) == v.team)
    }

    /// The settlement to offer `enemy` this turn.
    pub(crate) fn settlement_offer(&self, enemy: TeamId) -> Option<Order> {
        let v = self.view();
        let front = self.war_front(enemy)?;
        let vetoed = self.settlement_vetoed(enemy);
        if !self.settles_for_team() || (vetoed && !front.impose) {
            return None;
        }
        if front.impose {
            let (cities, concession) = self.best_settlement(front)?;
            // A Peace that wins us the game helps no runaway.
            let us = self.outlook(front, v.team, v.turn, v.me);
            if vetoed && !self.wins(&us, &cities.iter().copied().collect()) {
                return None;
            }
            return Some(Order::ProposeSettlement {
                to: enemy,
                cities,
                impose: true,
                concession,
            });
        }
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
        // A mission waits for the payment this Peace could bring, and for no other Peace.
        let collects = self.mission_collects(enemy);
        if !wanted && !collects {
            return None;
        }
        let (cities, concession) = if any {
            self.best_settlement(front)?
        } else {
            (Vec::new(), None)
        };
        let kept: BTreeSet<CityId> = cities.iter().copied().collect();
        if !wanted && !concession.is_some_and(|c| self.finishes_mission(&kept, &c)) {
            return None;
        }
        Some(Order::ProposeSettlement {
            to: enemy,
            cities,
            impose: false,
            concession,
        })
    }
}

pub(crate) fn occupied(c: &ClaimView) -> bool {
    c.legal != c.holder
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first step over the line costs as much as a whole city past it, however small.
    #[test]
    fn crossing_the_line_costs_a_whole_city() {
        let danger = 80;
        let one = point_cost(danger) / 100;
        let cost = |before: i32, after: i32| backlash(danger, 100 * before, 100 * after);
        assert_eq!(cost(8, 10), 0);
        assert_eq!(cost(11, 12), one);
        assert_eq!(cost(8, 12), one);
        assert_eq!(cost(12, 16), one);
        assert_eq!(cost(8, 16), 2 * one);
        assert_eq!(cost(16, 8), -2 * one, "forgotten in time");
        // Six modest payments stay under the line, and six harsh ones reach it.
        assert_eq!((cost(0, 6), cost(0, 12)), (0, one));
        assert_eq!(backlash(0, 0, 9999), 0, "nobody to fear");
    }
}
