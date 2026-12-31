//! What a `Deed::Concession` asks a rival to pay in the Peace (issue 4507, `crate::concessions`).
//!
//! - **Before the mission begins** the choice follows the game: each turn the view shows the rival
//!   and the payment it would ask for (`preview`), from what the empire can see.
//! - **Once begun** both are fixed ([`Demand`]). The empire's own army must fight that rival, take one
//!   of its cities, and give that city back in the Peace that ends the War and brings the payment:
//!   100 Gold, or the first turn's resource in full.
//! - A Peace that falls short ends the attempt, not the mission: another War can still do it. The
//!   mission is cancelled only when that rival falls, becomes an ally, or has lost for good the
//!   deposits it was to pay from ([`impossible`]).

use super::*;
use crate::concessions::{self, RATE_PER_CITY};
use crate::diplomacy::ResourceTerm;
use crate::industry::{self, SupplyKind};
use crate::resources::{self, Resource};
use crate::stockpile;
use std::cmp::Reverse;

/// The Gold a mission asks for at once.
pub const GOLD: i32 = concessions::IMPOSED_GOLD_PER_CITY;
/// The Gold a rival needs for an imposed Peace to bring `GOLD` for one city.
pub const IMPOSED_NEEDS: i32 = GOLD * concessions::IMPOSED_GOLD_DIVISOR;

/// Who has to pay what, and how far the War has come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    pub payer: PlayerId,
    /// This much each turn, or `GOLD` at once if None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ResourceTerm>,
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

/// A rival that could be asked, and the nearest of its cities the army can get to.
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
    let quote = |payer: Payer, resource, lacks, output| Quote {
        demand: Demand {
            payer: payer.id,
            resource,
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
                    quote(
                        payer,
                        Some(ResourceTerm { resource, amount }),
                        lacks,
                        output,
                    )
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
        Want::Resource | Want::Gold => with_gold.min_by_key(|q| (q.far, q.id)),
        // Every treasury is public.
        Want::Richest => with_gold
            .filter(|q| state.player(q.id).gold >= GOLD)
            .min_by_key(|q| (Reverse(state.player(q.id).gold), q.far, q.id)),
    };
    match (found, want) {
        (Some(payer), _) => Ok(quote(*payer, None, 0, 0)),
        (None, Want::Richest) => Err(format!("No rival you can reach has {GOLD} Gold")),
        (None, _) => Err("No rival you can reach could pay you".into()),
    }
}

/// Whether both have revealed `resource`, which a payment needs and every trade offer shows.
fn both_know(state: &GameState, p: PlayerId, payer: PlayerId, resource: Resource) -> bool {
    let rules = state.setup.rule_experiments;
    [p, payer]
        .iter()
        .all(|q| resources::known_to(rules, resource, &state.player(*q).techs))
}

/// What the deposits `p` knows on `payer`'s own land bring it a turn: the ones it has seen
/// working count their Mine. With `at_best`, as if every one of them worked, which is all a
/// lost War or a raid can take away for a time. Land under occupation still counts: it may come
/// home in the Peace.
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
            (crate::limited_wars::legal_owner(state, city) == payer).then(|| {
                let centre = state.map.index(city.pos) == Some(i);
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
        .filter(|r| r.terms.payer == payer && state.same_team(r.terms.recipient, p) && r.left() > 0)
        .filter_map(|r| r.terms.resource)
        .filter(|t| t.resource == resource)
        .map(|t| t.amount)
        .sum()
}

/// The resources `p` is short of for one use of something it could build or upgrade to now, the
/// greatest shortage first. A unit whose goods are in stock lacks nothing.
fn shortages(state: &GameState, p: PlayerId) -> Vec<(Resource, i32)> {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let era = state.era_of(p);
    let mut kinds: BTreeSet<SupplyKind> = BTreeSet::new();
    for item in data::production_items() {
        let needs = industry::item_supply_kinds(rules, &player.techs, item);
        if needs.iter().all(|k| kinds.contains(k)) {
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
            kinds.extend(needs);
        }
    }
    // Goods it has none of are made from these.
    let free = |kind| stockpile::free(state, p, kind, None).max(0);
    let mut lacks: BTreeSet<SupplyKind> = BTreeSet::new();
    let mut open: Vec<SupplyKind> = kinds.into_iter().collect();
    while let Some(kind) = open.pop() {
        if free(kind) < stockpile::COST && lacks.insert(kind) {
            open.extend(stockpile::made_from(player, kind));
        }
    }
    let mut out: Vec<(Resource, i32)> = (Resource::STRATEGIC.into_iter())
        .filter_map(|r| {
            let kind = SupplyKind::from_resource(r).filter(|k| lacks.contains(k))?;
            Some((r, stockpile::COST - free(kind)))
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
    } else if d
        .resource
        .is_some_and(|t| output(state, p, d.payer, t.resource, true) < t.amount)
    {
        Some(Retarget::Barren)
    } else {
        None
    }
}

/// Whether the army has no way now to any city of the payer's it knows. With one taken already it
/// needs none.
pub(super) fn cut_off(reach: &Reach, d: &Demand) -> bool {
    let (state, p) = (reach.state, reach.p);
    !d.done && d.taken.is_empty() && approach(state, p, reach, d.payer).is_none()
}

/// The nearest known city of `payer`'s the army can get to.
fn approach(state: &GameState, p: PlayerId, reach: &Reach, payer: PlayerId) -> Option<CityId> {
    (state.cities.values())
        .filter(|c| c.owner == payer && crate::limited_wars::legal_owner(state, c) == payer)
        .filter(|c| targets::rival_city(state, p, c, Aim::Nearest))
        .filter_map(|c| Some((targets::distance(reach, c)?, c.id)))
        .min()
        .map(|(_, city)| city)
}

/// End of turn, before any mission is judged: what this turn's battles, captures and Peace did for
/// the payment `p` is after. A city that pays for it is credited at once, so no other mission counts
/// it in the same War, and one already counted never pays (`Player::mission_cities`).
pub(super) fn follow(state: &mut GameState, p: PlayerId, events: &[Event]) {
    let faction = state.player(p).faction;
    let asked = |s: &Slot| want(s.mission(faction)).is_some();
    for slot in Slot::all().filter(asked) {
        let Some(r) = record(state, p, slot).filter(|r| r.active && r.started < state.turn) else {
            continue;
        };
        let Some(mut d) = r.demand.clone().filter(|d| !d.done) else {
            continue;
        };
        let order = (r.started, slot.key());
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
        let paid = d.fought.then(|| paying_city(state, p, &d, order)).flatten();
        if let Some(city) = paid {
            d.done = true;
            state.player_mut(p).mission_cities.insert(city, war);
        }
        if !state.at_war(p, d.payer) {
            // Nothing done in one War counts in the next.
            (d.war, d.fought) = (None, false);
            d.taken.clear();
        }
        let r = state.player_mut(p).missions.get_mut(&slot.key());
        r.expect("still there").demand = Some(d);
    }
}

/// The city that went home in a Peace of this turn's that paid what `d` asks for.
fn paying_city(state: &GameState, p: PlayerId, d: &Demand, order: (u32, u8)) -> Option<CityId> {
    let ledger = state.diplomacy.iter().flat_map(|d| &d.concessions);
    let signed = ledger.filter(|r| {
        (r.signed_turn, r.war) == (state.turn, d.war)
            && (r.terms.payer, r.terms.recipient) == (d.payer, p)
    });
    let paid = signed.filter(|r| match d.resource {
        None => r.gold_paid >= GOLD,
        Some(t) => {
            r.terms.resource.is_some_and(|c| c.resource == t.resource)
                && r.terms.rate() >= t.amount
                && r.paid.first().is_some_and(|first| *first >= t.amount)
        }
    });
    let used = &state.player(p).mission_cities;
    paid.flat_map(|r| &r.returned).copied().find(|city| {
        d.taken.contains(city)
            && used.get(city) != d.war.as_ref()
            && !older_return(state, p, *city, order)
    })
}

/// Whether a mission begun before `order` waits for this city to go home (`Terms::Return`): one
/// Peace pays the older mission only.
fn older_return(state: &GameState, p: PlayerId, city: CityId, order: (u32, u8)) -> bool {
    let faction = state.player(p).faction;
    Slot::all().any(|s| {
        targets::take(s.mission(faction)).is_some_and(|(.., terms)| terms == Terms::Return)
            && record(state, p, s).is_some_and(|r| {
                r.active
                    && (r.started, s.key()) < order
                    && (r.targets.iter()).any(|t| t.city == city && t.taken.is_some() && !t.done)
            })
    })
}

/// A payment a mission asks for, as a player sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandView {
    pub payer: PlayerId,
    /// The resource it has to pay each turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ResourceTerm>,
    /// The Gold it has to pay at once.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold: i32,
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
    /// Your army has fought the payer in this War.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fought: bool,
    /// The payer's cities your army took in this War and still holds, that can pay for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<CityId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// What a mission not begun yet would ask for.
pub(super) fn preview_view(reach: &Reach, mission: &Mission) -> Option<DemandView> {
    let quote = preview(reach, mission)?.ok()?;
    let mut view = view(reach.state, reach.p, reach.p, &quote.demand, Some(reach))?;
    (view.lacks, view.output) = (quote.lacks, quote.output);
    Some(view)
}

/// The payment `of`'s mission asks for, if `viewer` may know of it: its own team, the payer's, and
/// whoever has met both. `reach` gives the way, on the viewer's own missions.
pub(super) fn view(
    state: &GameState,
    viewer: PlayerId,
    of: PlayerId,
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
    let city = reach
        .filter(|_| !d.done)
        .and_then(|r| approach(state, of, r, d.payer));
    let used = &state.player(of).mission_cities;
    let pays = |city: &CityId| {
        used.get(city) != d.war.as_ref()
            && (state.cities.get(city))
                .is_some_and(|c| c.owner == of && c.occupied_from == Some(d.payer))
    };
    Some(DemandView {
        payer: d.payer,
        resource: d.resource,
        gold: if d.resource.is_some() { 0 } else { GOLD },
        lacks: 0,
        output: 0,
        city,
        way: reach
            .zip(city)
            .and_then(|(r, city)| targets::way(r, &state.cities[&city])),
        fought: ours && d.fought,
        taken: if ours {
            d.taken.iter().copied().filter(pays).collect()
        } else {
            Vec::new()
        },
        done: ours && d.done,
    })
}
