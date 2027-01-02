//! What a `Deed::Concession` asks a rival to pay in the Peace (issue 4507, `crate::concessions`).
//!
//! - **Before the mission begins** the choice follows the game: each turn the view shows the rival
//!   and the payment it would ask for (`preview`), from what the empire can see.
//! - **Once begun** both are fixed ([`Demand`]). The empire's own army must fight that rival, take one
//!   of its cities, and give that city back in the Peace that ends the War and brings the payment
//!   ([`Ask`]). Gold counts when the Peace is made: 100 paid at once, or 5 a turn promised. A resource
//!   counts when the first turn's delivery arrives in full, on the turn of the Peace.
//! - A Peace that falls short ends the attempt, not the mission: another War can still do it. The
//!   mission is cancelled only when that rival falls, becomes an ally, or has lost for good the
//!   deposits it was to pay from ([`impossible`]).

use super::*;
use crate::concessions::{self, Concession, GOLD_RATE_PER_CITY, RATE_PER_CITY, Record, Term};
use crate::industry::{self, Cost, SupplyKind};
use crate::resources::{self, Resource};
use crate::stockpile;
use std::cmp::Reverse;

/// The Gold a mission asks for at once.
pub const GOLD: i32 = concessions::IMPOSED_GOLD_PER_CITY;
/// The Gold a mission asks for each turn: what a Peace can take for one city, whatever the rival has.
pub const GOLD_RATE: i32 = GOLD_RATE_PER_CITY;

/// What a mission asks a rival to pay: a resource each turn, or Gold in one of the ways named.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// This much each turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<Term>,
    /// This much Gold at once will do.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold: i32,
    /// This much Gold each turn will do.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold_per_turn: i32,
}

impl Ask {
    fn gold(want: Want) -> Ask {
        Ask {
            resource: None,
            gold: if want == Want::Gold { GOLD } else { 0 },
            gold_per_turn: GOLD_RATE,
        }
    }

    fn goods(term: Term) -> Ask {
        Ask {
            resource: Some(term),
            ..Ask::default()
        }
    }

    /// Whether `gold` at once and the terms of a Peace are at least this.
    pub fn met(&self, gold: i32, terms: &Concession) -> bool {
        if let Some(t) = self.resource {
            return terms.resource.is_some_and(|c| c.resource == t.resource)
                && terms.rate() >= t.amount;
        }
        (self.gold > 0 && gold >= self.gold)
            || (self.gold_per_turn > 0 && terms.gold_per_turn >= self.gold_per_turn)
    }
}

/// Who has to pay what, and how far the War has come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    pub payer: PlayerId,
    #[serde(flatten)]
    pub ask: Ask,
    /// The War the next two belong to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub war: Option<u32>,
    /// The empire's own army has fought the payer in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fought: bool,
    /// The payer's cities that army took in it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub taken: BTreeSet<CityId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// What a mission begun now would ask for, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub demand: Demand,
    /// The nearest city of the payer's that the army can get to.
    pub city: CityId,
    /// How much of the resource the empire lacks for one use.
    pub lacks: i32,
    /// What the payer's known deposits bring it a turn, less what it owes the empire's team.
    pub output: i32,
}

pub(super) fn want(mission: &Mission) -> Option<(usize, Want)> {
    (mission.deeds.iter().enumerate()).find_map(|(i, d)| match *d {
        Deed::Concession(want) => Some((i, want)),
        _ => None,
    })
}

/// A payment mission stores its demand from the turn it starts until it finishes.
pub(crate) fn missing_demand(player: &crate::state::Player) -> bool {
    Slot::all().any(|slot| {
        player
            .missions
            .get(&slot.key())
            .is_some_and(|r| r.active && r.demand.is_none())
            && want(slot.mission(player.faction)).is_some()
    })
}

/// What `mission` would ask for if it began now, or why nobody can be asked. `None` for a mission
/// that asks for no payment.
pub(super) fn preview(reach: &Reach, mission: &Mission) -> Option<Result<Quote, String>> {
    let (_, want) = want(mission)?;
    let found = reach.quotes.borrow().get(mission.name).cloned();
    Some(found.unwrap_or_else(|| {
        let quote = choose(reach, want);
        reach
            .quotes
            .borrow_mut()
            .insert(mission.name, quote.clone());
        quote
    }))
}

/// A rival that could be asked, and the nearest of its cities the army can get to and give back.
#[derive(Clone, Copy)]
struct Payer {
    id: PlayerId,
    city: CityId,
    far: (u32, u32),
}

fn choose(reach: &Reach, want: Want) -> Result<Quote, String> {
    let (state, p) = (reach.state, reach.p);
    if !state.setup.deals || state.diplomacy.is_none() {
        return Err(crate::diplomacy::DEALS_OFF.into());
    }
    let mut known = false;
    let mut payers: BTreeMap<PlayerId, Payer> = BTreeMap::new();
    for c in state.cities.values() {
        // It is taken from the payer's own army.
        let id = c.owner;
        if crate::limited_wars::legal_owner(state, c) != id
            || !targets::nameable(state, p, c, Aim::Nearest)
            || !targets::returnable(state, c)
        {
            continue;
        }
        known = true;
        if let Some(far) = targets::distance(reach, c) {
            let city = c.id;
            let here = Payer { id, city, far };
            let near = payers.entry(id).or_insert(here);
            if (far, city) < (near.far, near.city) {
                *near = here;
            }
        }
    }
    if payers.is_empty() {
        return Err(if known {
            "No known route to a rival that could pay".into()
        } else {
            "Needs a rival city you have found. Explore to find one".into()
        });
    }
    let quote = |payer: Payer, ask, lacks, output| Quote {
        demand: Demand {
            payer: payer.id,
            ask,
            war: None,
            fought: false,
            taken: BTreeSet::new(),
            done: false,
        },
        city: payer.city,
        lacks,
        output,
    };
    if want == Want::Resource {
        let supplier = shortages(state, p)
            .into_iter()
            .find_map(|(resource, lacks)| {
                let supply = |payer: &Payer| {
                    let output = output(state, p, payer.id, resource, false)
                        - owed(state, p, payer.id, resource);
                    let amount = output.min(RATE_PER_CITY);
                    (amount > 0 && both_know(state, p, payer.id, resource))
                        .then_some((*payer, amount, output))
                };
                let nearest = (payers.values().filter_map(supply))
                    .min_by_key(|(payer, amount, _)| (payer.far, Reverse(*amount), payer.id));
                nearest.map(|(payer, amount, output)| {
                    quote(payer, Ask::goods(Term { resource, amount }), lacks, output)
                })
            });
        if let Some(supplier) = supplier {
            return Ok(supplier);
        }
    }
    let off = state.setup.rule_experiments.faction_rules_off;
    let uses_gold = |q: PlayerId| !data::no_gold_rules(off, state.player(q).faction);
    let with_gold = payers.values().filter(|q| uses_gold(p) && uses_gold(q.id));
    let found = match want {
        Want::Resource | Want::Gold | Want::Tribute => with_gold.min_by_key(|q| (q.far, q.id)),
        // Every treasury is public, and what a rival earns is not.
        Want::Richest => with_gold.min_by_key(|q| (Reverse(state.player(q.id).gold), q.far, q.id)),
    };
    found
        .map(|payer| quote(*payer, Ask::gold(want), 0, 0))
        .ok_or_else(|| "No rival you can reach could pay you".into())
}

/// Whether both have revealed `resource`, which a payment needs and every trade offer shows.
fn both_know(state: &GameState, p: PlayerId, payer: PlayerId, resource: Resource) -> bool {
    let rules = state.setup.rule_experiments;
    [p, payer]
        .iter()
        .all(|q| resources::known_to(rules, resource, &state.player(*q).techs))
}

/// What the deposits `p` knows on `payer`'s own land bring it a turn: the ones it has seen
/// working count their Mine. A city a third empire's army holds pays nobody, as in the Peace itself
/// (`concessions::allowance`). One `p`'s own army holds may come home in it. With `at_best`, as if
/// every deposit worked and every occupied city were free again, which is all a lost War or a raid
/// can take away for a time.
///
/// Of a city `p` has not found it knows only who holds the land, so nothing more is read.
fn output(
    state: &GameState,
    p: PlayerId,
    payer: PlayerId,
    resource: Resource,
    at_best: bool,
) -> i32 {
    let rules = state.setup.rule_experiments;
    let (me, faction) = (state.player(p), state.player(payer).faction);
    if !resources::known_to(rules, resource, &me.techs) {
        return 0;
    }
    (state.map.tiles.iter().enumerate())
        .filter(|(i, t)| t.resource == Some(resource) && me.explored.get(*i))
        .filter_map(|(i, t)| {
            let city = state.cities.get(&t.city?)?;
            let known = crate::limited_wars::knows_city(state, p, city);
            let theirs = if known {
                let free = city.occupied_from.is_none()
                    || state.same_team(city.owner, payer)
                    || state.same_team(city.owner, p);
                crate::limited_wars::legal_owner(state, city) == payer && (at_best || free)
            } else {
                // Somebody's army may hold it for a time.
                t.owner == Some(payer) || at_best && t.owner.is_some_and(|q| !state.same_team(q, p))
            };
            theirs.then(|| {
                let centre = known && state.map.index(city.pos) == Some(i);
                let mined = at_best || centre || concessions::works_as_seen(me, i, resource);
                resources::deposit_supply(faction, rules.faction_rules_off, mined)
            })
        })
        .sum()
}

/// What `payer` owes `p`'s own team of it already. What it owes others is not public.
fn owed(state: &GameState, p: PlayerId, payer: PlayerId, resource: Resource) -> i32 {
    let ledger = state.diplomacy.iter().flat_map(|d| &d.concessions);
    ledger
        .filter(|r| r.terms.payer == payer && state.same_team(r.terms.recipient, p))
        .filter_map(Record::stream)
        .filter(|t| t.resource == resource)
        .map(|t| t.amount)
        .sum()
}

/// The resources `p` is short of for one use of something it could build or upgrade to now, the
/// greatest shortage first. A works makes its goods from nothing, so only its own cost counts here.
fn shortages(state: &GameState, p: PlayerId) -> Vec<(Resource, i32)> {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let era = state.era_of(p);
    let mut most: BTreeMap<SupplyKind, i32> = BTreeMap::new();
    for item in data::production_items() {
        let costs = industry::item_costs(rules, player.faction, &player.techs, item);
        let known = |c: &Cost| most.get(&c.kind).is_some_and(|n| *n >= c.amount);
        if costs.iter().all(known) {
            continue;
        }
        let open = match item {
            // Any city could train it, or a unit be upgraded to it, whatever the city lacks.
            ProductionItem::Unit { .. } => {
                data::available_to_player_for(rules, player.faction, era, item)
                    && data::item_requires_for_rules(rules, item)
                        .is_none_or(|t| player.techs.contains(&t))
            }
            _ => crate::limited_wars::owned_cities(state, p)
                .any(|c| crate::economy::can_produce(state, c, item)),
        };
        if open {
            for Cost { kind, amount } in costs {
                let n = most.entry(kind).or_default();
                *n = amount.max(*n);
            }
        }
    }
    let mut out: Vec<(Resource, i32)> = (Resource::STRATEGIC.into_iter())
        .filter_map(|r| {
            let kind = SupplyKind::from_resource(r)?;
            let lacks = most.get(&kind)? - stockpile::free(state, p, kind, None).max(0);
            (lacks > 0).then_some((r, lacks))
        })
        .collect();
    // Of two as short, the order of `STRATEGIC`.
    out.sort_by_key(|(_, n)| Reverse(*n));
    out
}

/// Why the mission can never be done any more, or None. Low Gold, a shortage that is over, a raid, a truce or a
/// closed border never end it.
pub(super) fn impossible(state: &GameState, p: PlayerId, d: &Demand) -> Option<Retarget> {
    if d.done {
        None
    } else if !state.player(d.payer).alive {
        Some(Retarget::Fallen)
    } else if state.allied(p, d.payer) {
        Some(Retarget::Allied)
    } else if (d.ask.resource)
        .is_some_and(|t| output(state, p, d.payer, t.resource, true) < t.amount)
    {
        Some(Retarget::Barren)
    } else {
        None
    }
}

/// Whether the army has no way now to any city of the payer's it knows. Holding one that can pay, it
/// needs none.
pub(super) fn cut_off(reach: &Reach, slot: Slot, d: &Demand) -> bool {
    let (state, p) = (reach.state, reach.p);
    !d.done
        && held(state, p, Some(slot), d).0.is_empty()
        && approach(state, p, reach, d.payer).is_none()
}

/// The nearest known city of `payer`'s the army can get to.
fn approach(state: &GameState, p: PlayerId, reach: &Reach, payer: PlayerId) -> Option<CityId> {
    approaches(state, p, reach, payer).first().copied()
}

/// Every known city of `payer`'s the army can get to and give back, the nearest first.
pub(super) fn approaches(
    state: &GameState,
    p: PlayerId,
    reach: &Reach,
    payer: PlayerId,
) -> Vec<CityId> {
    let mut found: Vec<_> = (state.cities.values())
        .filter(|c| c.owner == payer && crate::limited_wars::legal_owner(state, c) == payer)
        .filter(|c| targets::rival_city(state, p, c, Aim::Nearest))
        .filter(|c| targets::returnable(state, c))
        .filter_map(|c| Some((targets::distance(reach, c)?, c.id)))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, city)| city).collect()
}

/// The payer's cities `p`'s army holds now that can pay for `slot`'s mission, and those that a
/// mission begun earlier waits to give back, whichever of them this one took.
pub(super) fn held(
    state: &GameState,
    p: PlayerId,
    slot: Option<Slot>,
    d: &Demand,
) -> (BTreeSet<CityId>, BTreeSet<CityId>) {
    let here = |city: &CityId| {
        (state.cities.get(city)).is_some_and(|c| c.owner == p && c.occupied_from == Some(d.payer))
    };
    let mut claimed = slot
        .map(|s| older_claims(state, p, s, d.payer))
        .unwrap_or_default();
    claimed.retain(here);
    let used = &state.player(p).mission_cities;
    let pays = |c: &CityId| here(c) && used.get(c) != d.war.as_ref() && !claimed.contains(c);
    (d.taken.iter().copied().filter(pays).collect(), claimed)
}

/// The cities of `payer`'s that missions of `p` begun before `slot`'s took and wait to give back.
fn older_claims(state: &GameState, p: PlayerId, slot: Slot, payer: PlayerId) -> BTreeSet<CityId> {
    let faction = state.player(p).faction;
    let order = |s: Slot| record(state, p, s).map(|r| (r.started, s.key()));
    Slot::all()
        .filter(|s| order(*s) < order(slot))
        .filter_map(|s| Some((record(state, p, s).filter(|r| goes_on(state, p, r))?, s)))
        .flat_map(|(r, s)| targets::waiting(state, p, r, s.mission(faction), payer, &[]))
        .collect()
}

/// What a mission under way waits for from a Peace with one empire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waits {
    pub slot: Slot,
    pub started: u32,
    /// The cities it took that count once they go home.
    pub cities: BTreeSet<CityId>,
    /// For a mission that asks for a payment, whether this Peace brings it.
    pub paid: Option<bool>,
}

/// The one mission that a paying Peace counts for, of all that wait for a city in `returned`: the one
/// begun first. The others have to take a city again. None if it pays no mission: then each counts
/// for itself. Scoring, the card and the AI all ask this.
pub fn counts_for(waits: &[Waits], returned: &[CityId]) -> Option<Slot> {
    let due = |w: &&Waits| w.paid != Some(false) && returned.iter().any(|c| w.cities.contains(c));
    let paying = waits.iter().filter(due).any(|w| w.paid.is_some());
    (waits.iter().filter(due).filter(|_| paying))
        .min_by_key(|w| (w.started, w.slot.key()))
        .map(|w| w.slot)
}

/// What the missions of `view.me` wait for from a Peace with these terms.
pub fn waits(view: &crate::view::PlayerView, terms: &Concession) -> Vec<Waits> {
    let faction = view.faction_of(view.me);
    let ours = view
        .missions
        .iter()
        .filter(|m| m.player == view.me && m.status == Status::Active);
    ours.filter_map(|m| {
        let slot = Slot::new(m.chapter, m.route)?;
        let (cities, paid) = match &m.demand {
            Some(d) if d.payer != terms.payer || d.done => return None,
            Some(d) => (
                d.taken.iter().copied().collect(),
                Some(d.fought && d.ask.met(terms.gold, terms)),
            ),
            None if targets::settled_by_peace(slot.mission(faction)) => {
                let triumph = targets::triumph(slot.mission(faction));
                let taken = |t: &&TargetView| {
                    t.owner == terms.payer
                        && t.taken.is_some()
                        && !t.done
                        && (!triumph || victor_stands(view, t))
                };
                let cities = m.targets.iter().filter(taken).map(|t| t.city);
                (cities.collect(), None)
            }
            None => return None,
        };
        Some(Waits {
            slot,
            started: m.since?,
            cities,
            paid,
        })
    })
    .collect()
}

/// `targets::victor_stands`, as the player sees it.
fn victor_stands(view: &crate::view::PlayerView, t: &TargetView) -> bool {
    let city = view.cities.iter().find(|c| c.id == t.city);
    view.units.iter().any(|u| {
        let there = |c: &crate::view::CityView| c.owner == view.me && u.pos.distance(c.pos) <= 1;
        Some(u.id) == t.captor || u.owner == view.me && u.military && city.is_some_and(there)
    })
}

/// What this turn's paying Peace counted for.
pub(super) struct Counted {
    slot: Slot,
    returned: Vec<CityId>,
    /// The city the payment was for, if it counted for the payment.
    city: Option<CityId>,
}

/// The cities that `slot`'s mission can't count any more, since this turn's Peace counted for another.
pub(super) fn spent(counted: &[Counted], slot: Slot, mission: &Mission) -> Vec<CityId> {
    let others = counted.iter().filter(|c| c.slot != slot);
    if targets::settled_by_peace(mission) {
        others.flat_map(|c| c.returned.clone()).collect()
    } else {
        others.filter_map(|c| c.city).collect()
    }
}

/// End of turn, before any mission is judged: what this turn's battles, captures and Peace did for
/// the payment `p` is after, and which mission a Peace that brings one counts for (`counts_for`). A
/// city already counted in the same War never pays (`Player::mission_cities`).
pub(super) fn follow(state: &mut GameState, p: PlayerId, events: &[Event]) -> Vec<Counted> {
    let faction = state.player(p).faction;
    let asked: Vec<Slot> = Slot::all()
        .filter(|s| want(s.mission(faction)).is_some())
        .filter(|s| record(state, p, *s).is_some_and(|r| r.active && r.started < state.turn))
        .collect();
    for slot in &asked {
        let r = record(state, p, *slot).expect("still there");
        let Some(mut d) = r.demand.clone().filter(|d| !d.done) else {
            continue;
        };
        // A Peace wipes the War's number, so what was done in the War that has just ended still counts
        // for the payment it brought.
        let war = match d.war {
            Some(war) if !state.at_war(p, d.payer) => war,
            _ => targets::war_with(state, p, d.payer),
        };
        if d.war != Some(war) {
            (d.war, d.fought) = (Some(war), false);
            d.taken.clear();
        }
        for e in events {
            match e {
                Event::Battle {
                    attacker_owner: a,
                    defender: Defender::Unit { owner: b, .. } | Defender::City { owner: b, .. },
                    damage_to_attacker,
                    damage_to_defender,
                    ..
                } => {
                    d.fought |= ((*a, *b) == (p, d.payer) || (*a, *b) == (d.payer, p))
                        && damage_to_attacker + damage_to_defender > 0;
                }
                Event::CityCaptured { city, from, to, .. } if (*from, *to) == (d.payer, p) => {
                    d.taken.insert(*city);
                }
                _ => {}
            }
        }
        demand_mut(state, p, *slot).clone_from(&d);
    }
    let ledger = state.diplomacy.iter().flat_map(|d| &d.concessions);
    let signed: Vec<Record> = ledger
        .filter(|r| r.signed_turn == state.turn && r.terms.recipient == p)
        .cloned()
        .collect();
    let mut counted = Vec::new();
    for peace in signed {
        let waits: Vec<Waits> = Slot::all()
            .filter_map(|s| waiting(state, p, s, &peace, events))
            .collect();
        let Some(slot) = counts_for(&waits, &peace.returned) else {
            continue;
        };
        let of = waits.iter().find(|w| w.slot == slot).expect("one of them");
        let city = (of.paid.is_some())
            .then(|| {
                peace
                    .returned
                    .iter()
                    .copied()
                    .find(|c| of.cities.contains(c))
            })
            .flatten();
        if let Some(city) = city {
            demand_mut(state, p, slot).done = true;
            let war = peace.war.unwrap_or(0);
            state.player_mut(p).mission_cities.insert(city, war);
        }
        counted.push(Counted {
            slot,
            returned: peace.returned,
            city,
        });
    }
    for slot in asked {
        let payer = demand_mut(state, p, slot).payer;
        if !state.at_war(p, payer) {
            // Nothing done in one War counts in the next.
            let d = demand_mut(state, p, slot);
            (d.war, d.fought) = (None, false);
            d.taken.clear();
        }
    }
    counted
}

fn demand_mut(state: &mut GameState, p: PlayerId, slot: Slot) -> &mut Demand {
    let r = state.player_mut(p).missions.get_mut(&slot.key());
    let d = r.and_then(|r| r.demand.as_mut());
    d.expect("a mission for a payment keeps its demand while under way")
}

/// What `slot`'s mission waits for from the Peace in this record, on the turn it is made.
fn waiting(
    state: &GameState,
    p: PlayerId,
    slot: Slot,
    peace: &Record,
    events: &[Event],
) -> Option<Waits> {
    let r = record(state, p, slot).filter(|r| goes_on(state, p, r) && r.started < state.turn)?;
    let mission = slot.mission(state.player(p).faction);
    let (cities, paid) = match &r.demand {
        Some(d) if d.done || d.payer != peace.terms.payer || d.war != peace.war => return None,
        Some(d) => {
            let used = &state.player(p).mission_cities;
            let fresh = |c: &CityId| used.get(c) != d.war.as_ref();
            let arrived = d.ask.resource.is_none_or(|t| {
                let first = peace.paid.first();
                first.is_some_and(|first| *first >= t.amount)
            });
            (
                d.taken.iter().copied().filter(fresh).collect(),
                Some(d.fought && arrived && d.ask.met(peace.gold_paid, &peace.terms)),
            )
        }
        None => (
            targets::waiting(state, p, r, mission, peace.terms.payer, events),
            None,
        ),
    };
    Some(Waits {
        slot,
        started: r.started,
        cities,
        paid,
    })
}

/// A payment a mission asks for, as a player sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandView {
    pub payer: PlayerId,
    #[serde(flatten)]
    pub ask: Ask,
    /// Before the mission begins, and only for a resource: what you lack of it for one use, and
    /// what the payer's deposits bring a turn as far as you know.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lacks: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub output: i32,
    /// The nearest of the payer's cities your army can get to, and the way. Your own missions only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<CityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
    /// Every known city of the payer's your army can get to. Your own missions only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reach: Vec<CityId>,
    /// Your army has fought the payer in this War.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fought: bool,
    /// The payer's cities your army took in this War and still holds, that can pay for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<CityId>,
    /// The payer's cities you hold that a mission begun earlier waits to give back, whichever
    /// mission took them: a Peace that returns one counts for that mission.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed: Vec<CityId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// What a mission not begun yet would ask for.
pub(super) fn preview_view(reach: &Reach, mission: &Mission) -> Option<DemandView> {
    let quote = preview(reach, mission)?.ok()?;
    let mut view = view(
        reach.state,
        reach.p,
        reach.p,
        None,
        &quote.demand,
        Some(reach),
    )?;
    (view.lacks, view.output) = (quote.lacks, quote.output);
    Some(view)
}

/// The payment `of`'s mission asks for, if `viewer` may know of it: its own team, the payer's, and
/// whoever has met both. `slot` is the mission under way, and `reach` gives the way, on the viewer's
/// own missions.
pub(super) fn view(
    state: &GameState,
    viewer: PlayerId,
    of: PlayerId,
    slot: Option<Slot>,
    d: &Demand,
    reach: Option<&Reach>,
) -> Option<DemandView> {
    let ours = state.same_team(viewer, of);
    let met = |other| {
        let teams = (state.team_of(viewer), state.team_of(other));
        (state.diplomacy.as_ref()).is_none_or(|d| d.met(teams.0, teams.1))
    };
    if !ours && !state.same_team(viewer, d.payer) && !(met(d.payer) && met(of)) {
        return None;
    }
    let ways = reach
        .filter(|_| !d.done)
        .map(|r| approaches(state, of, r, d.payer));
    let ways = ways.unwrap_or_default();
    let city = ways.first().copied();
    let (taken, claimed) = slot
        .filter(|_| ours && !d.done)
        .map(|s| held(state, of, Some(s), d))
        .unwrap_or_default();
    Some(DemandView {
        payer: d.payer,
        ask: d.ask,
        lacks: 0,
        output: 0,
        city,
        way: reach
            .zip(city)
            .and_then(|(r, city)| targets::way(r, &state.cities[&city])),
        reach: ways,
        fought: ours && d.fought,
        taken: taken.into_iter().collect(),
        claimed: claimed.into_iter().collect(),
        done: ours && d.done,
    })
}
