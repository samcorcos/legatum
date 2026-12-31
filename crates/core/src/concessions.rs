//! What a beaten empire pays for its cities (issue 4506). A Peace that returns occupied cities may
//! also name one payer and one recipient: Gold at once, one strategic resource a turn, or both.
//!
//! - The recipient returns at least one city it occupies to the payer in the same Peace.
//! - The rate is at most [`RATE_PER_CITY`] for each city handed back, and at most the base
//!   output of the deposits both know in the cities the payer owns after the Peace
//!   ([`Allowance::rate_cap`]), less what it already owes others.
//! - It runs for [`TURNS`] collections, the first on the turn the Peace is signed. A short turn is
//!   not made up later. War between the two teams, or the fall of either empire, ends it.
//! - No road is needed. It costs the recipient's team [`points`], far fewer than a city does.
//!
//! `DiplomacyState::concessions` keeps what was promised and what arrived ([`Record`]).

use crate::diplomacy::{
    DiplomacyState, MAX_DEAL_GOLD, MAX_DEAL_RESOURCE, ProposalId, ResourceTerm,
};
use crate::events::Event;
use crate::industry::SupplyKind;
use crate::limited_wars::{Claim, ClaimView, Settlement, legal_owner};
use crate::orders::Order;
use crate::resources::{self, Resource};
use crate::state::{City, GameState};
use crate::types::{CityId, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How many turns a resource is paid.
pub const TURNS: u32 = 30;
/// Turns a finished agreement stays in the ledger.
pub const REMEMBERED: u32 = 10;
/// The share of the payer's Gold an imposed Peace can take, as a divisor.
pub const IMPOSED_GOLD_DIVISOR: i32 = 2;
/// The most Gold an imposed Peace takes for each city handed back.
pub const IMPOSED_GOLD_PER_CITY: i32 = 100;
/// The most of a resource a turn for each city handed back.
pub const RATE_PER_CITY: i32 = 4;
/// Conquest points (quarters of a city) for a payment, and for a harsh one: more than
/// [`HARSH_GOLD`], [`HARSH_RATE`] or more a turn, or Gold and a resource together.
pub const POINTS: i32 = 1;
pub const HARSH_POINTS: i32 = 2;
pub const HARSH_GOLD: i32 = 200;
pub const HARSH_RATE: i32 = 3;

/// Why a payment without a city handed back is refused.
pub const NEEDS_A_RETURN: &str =
    "The empire that is paid must hand back a city it occupies to the one that pays";

/// The payment in a Peace that returns cities (`Settlement::concession`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concession {
    pub payer: PlayerId,
    pub recipient: PlayerId,
    /// Paid once. Exact in a signed Peace, the most that can be taken in an imposed one.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub gold: i32,
    /// Paid each turn for [`TURNS`] turns; the amount is positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ResourceTerm>,
}

/// One agreement as it is carried out: what was promised, and what the recipient got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub proposal: ProposalId,
    /// The War that this Peace ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub war: Option<u32>,
    /// The turn at whose end it was signed or imposed: the first collection.
    pub signed_turn: u32,
    #[serde(flatten)]
    pub terms: Concession,
    /// The payer's cities that the recipient handed back.
    pub returned: Vec<CityId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imposed: bool,
    /// The Gold that changed hands.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub gold_paid: i32,
    /// What arrived at each collection so far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paid: Vec<i32>,
    /// The turn it ended: paid out, or cancelled with collections left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u32>,
}

impl Record {
    /// The resource still being paid, a turn.
    fn stream(&self) -> Option<ResourceTerm> {
        self.terms.resource.filter(|_| self.ended.is_none())
    }

    pub fn received(&self) -> i32 {
        self.paid.iter().sum()
    }

    /// Collections still to come.
    pub fn left(&self) -> u32 {
        self.stream().map_or(0, |_| {
            TURNS.saturating_sub(u32::try_from(self.paid.len()).unwrap_or(TURNS))
        })
    }
}

/// The cities `c.recipient` hands back to `c.payer` under these terms.
pub fn returned(s: &Settlement, c: &Concession) -> Vec<CityId> {
    s.claims
        .iter()
        .filter(|claim| claim.legal == c.payer && claim.holder == c.recipient)
        .filter(|claim| !s.cities.contains(&claim.city))
        .map(|claim| claim.city)
        .collect()
}

/// The conquest points the recipient's team gets for a payment of `gold` at once and `rate` a turn.
pub fn points(gold: i32, rate: i32) -> i32 {
    if gold <= 0 && rate <= 0 {
        0
    } else if gold > HARSH_GOLD || rate >= HARSH_RATE || (gold > 0 && rate > 0) {
        HARSH_POINTS
    } else {
        POINTS
    }
}

impl Concession {
    pub fn rate(&self) -> i32 {
        self.resource.map_or(0, |t| t.amount)
    }
}

/// The strategic deposits in `city`'s land that both empires know of.
fn known_in(
    state: &GameState,
    city: CityId,
    [a, b]: [PlayerId; 2],
    out: &mut BTreeMap<Resource, i32>,
) {
    let rules = state.setup.rule_experiments;
    for (i, tile) in state.map.tiles.iter().enumerate() {
        let Some(resource) = tile.resource.filter(|r| resources::is_strategic(*r)) else {
            continue;
        };
        let known = |p: PlayerId| {
            let p = state.player(p);
            resources::known_to(rules, resource, &p.techs) && p.explored.get(i)
        };
        if tile.city == Some(city) && known(a) && known(b) {
            *out.entry(resource).or_default() += 1;
        }
    }
}

/// What limits a payment: the cities it is for, and the payer's known deposits after the Peace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowance {
    /// Cities handed back to the payer by the recipient.
    pub returned: i32,
    /// Deposits both know in the cities the payer owns after the Peace.
    pub deposits: i32,
    /// What the payer owes others of it a turn already.
    pub owed: i32,
}

impl Allowance {
    /// The most of the resource a turn, whatever is built on the deposits.
    pub fn rate_cap(self) -> i32 {
        let output = self.deposits.saturating_mul(resources::SUPPLY_PER_DEPOSIT);
        (output - self.owed)
            .min(self.returned.saturating_mul(RATE_PER_CITY))
            .clamp(0, MAX_DEAL_RESOURCE)
    }
}

/// The most Gold an imposed Peace may ask for `returned` cities.
pub fn imposed_gold_request(returned: i32) -> i32 {
    returned
        .saturating_mul(IMPOSED_GOLD_PER_CITY)
        .clamp(0, MAX_DEAL_GOLD)
}

/// The most Gold an imposed Peace takes from a treasury for `returned` cities.
pub fn imposed_gold_cap(treasury: i32, returned: i32) -> i32 {
    (treasury.max(0) / IMPOSED_GOLD_DIVISOR).min(imposed_gold_request(returned))
}

/// What else is agreed while a payment is judged: the treaties in force, the cities other
/// settlements took this turn, and what this turn's other orders promise of each resource.
#[derive(Clone, Copy)]
pub(crate) struct Books<'a> {
    pub diplomacy: Option<&'a DiplomacyState>,
    pub promised: &'a BTreeSet<CityId>,
    pub pending: &'a BTreeMap<Resource, i32>,
}

pub(crate) const NO_CITIES: &BTreeSet<CityId> = &BTreeSet::new();
pub(crate) const NONE_PENDING: &BTreeMap<Resource, i32> = &BTreeMap::new();

impl<'a> Books<'a> {
    /// The treaties `state` holds and nothing else.
    pub(crate) fn of(state: &'a GameState) -> Books<'a> {
        Books {
            diplomacy: state.diplomacy.as_ref(),
            promised: NO_CITIES,
            pending: NONE_PENDING,
        }
    }
}

fn no_gold(state: &GameState, p: PlayerId) -> bool {
    crate::data::no_gold_rules(
        state.setup.rule_experiments.faction_rules_off,
        state.player(p).faction,
    )
}

/// Who owns `c` by law once these terms take effect; `None` if another settlement took it.
fn owner_after(
    state: &GameState,
    proposer: PlayerId,
    s: &Settlement,
    promised: &BTreeSet<CityId>,
    c: &City,
) -> Option<PlayerId> {
    if promised.contains(&c.id) {
        None
    } else if !s.cities.contains(&c.id) {
        Some(legal_owner(state, c))
    } else if c.occupied_from.is_some() {
        Some(c.owner)
    } else {
        Some(proposer)
    }
}

/// What limits a payment of `resource` under these terms. A city a third empire's army holds pays
/// nobody, so its land does not count.
pub(crate) fn allowance(
    state: &GameState,
    proposer: PlayerId,
    s: &Settlement,
    c: &Concession,
    resource: Resource,
    books: Books,
) -> Allowance {
    let sides = [c.payer, c.recipient].map(|p| state.team_of(p));
    let mut known = BTreeMap::new();
    for city in state
        .cities
        .values()
        .filter(|city| !city.owner.is_barbarian())
    {
        if owner_after(state, proposer, s, books.promised, city) == Some(c.payer)
            && (city.occupied_from.is_none() || sides.contains(&state.team_of(city.owner)))
        {
            known_in(state, city.id, [c.payer, c.recipient], &mut known);
        }
    }
    Allowance {
        returned: i32::try_from(returned(s, c).len()).unwrap_or(i32::MAX),
        deposits: known.get(&resource).copied().unwrap_or(0),
        owed: owed_in(state, books.diplomacy, c.payer, resource)
            + books.pending.get(&resource).copied().unwrap_or(0),
    }
}

/// Why `c` can't be part of a Peace on terms `s` from `proposer` to team `to`. Whether the payer
/// has the Gold is not asked here ([`short`]).
pub(crate) fn check(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    s: &Settlement,
    c: &Concession,
    books: Books,
) -> Result<(), String> {
    if !state.setup.deals {
        return Err(crate::diplomacy::DEALS_OFF.into());
    }
    let from = state.team_of(proposer);
    let party = |p: PlayerId| {
        state
            .players
            .get(usize::from(p.0))
            .filter(|q| q.id == p && q.alive && (q.team == from || q.team == to))
    };
    let (Some(payer), Some(recipient)) = (party(c.payer), party(c.recipient)) else {
        return Err("The payment must be between the two sides of this Peace".into());
    };
    if payer.team == recipient.team {
        return Err("The payment must be between the two sides of this Peace".into());
    }
    if payer.team == from && payer.id != proposer {
        return Err("Only the empire that pays can offer its Gold and resources".into());
    }
    let cities = returned(s, c);
    if cities.is_empty() {
        return Err(NEEDS_A_RETURN.into());
    }
    if !(0..=MAX_DEAL_GOLD).contains(&c.gold) {
        return Err(format!("A Peace can ask for at most {MAX_DEAL_GOLD} Gold"));
    }
    if c.gold == 0 && c.resource.is_none() {
        return Err("Name the Gold or the resource to be paid".into());
    }
    if c.gold > 0 && (no_gold(state, c.payer) || no_gold(state, c.recipient)) {
        return Err(crate::data::INCA_NO_GOLD_REASON.into());
    }
    if let Some(term) = c.resource {
        let name = resources::name(term.resource);
        if !resources::is_strategic(term.resource) {
            return Err(format!("{name} is not a strategic resource"));
        }
        let rules = state.setup.rule_experiments;
        if [payer, recipient]
            .into_iter()
            .any(|p| !resources::known_to(rules, term.resource, &p.techs))
        {
            return Err(format!("Both empires must have revealed {name}"));
        }
        let cap = allowance(state, proposer, s, c, term.resource, books).rate_cap();
        if term.amount < 1 || term.amount > cap {
            return Err(if cap == 0 {
                format!(
                    "They can't promise any {name}: no spare deposits that both empires know of"
                )
            } else {
                format!("This Peace can ask for 1 to {cap} {name} a turn")
            });
        }
    }
    for p in [c.payer, c.recipient] {
        let owns = |city| owner_after(state, proposer, s, books.promised, city) == Some(p);
        if !state.cities.values().any(owns) {
            return Err("An empire left with no city can't pay or be paid".into());
        }
    }
    Ok(())
}

/// The payment an imposed Peace takes as things stand: spending or losses since it was ordered lower
/// it, and never undo the Peace. The Gold is still the most that can be taken.
pub(crate) fn imposed(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    s: &Settlement,
    c: Concession,
    books: Books,
) -> Option<Concession> {
    let resource = c.resource.and_then(|t| {
        let cap = allowance(state, proposer, s, &c, t.resource, books).rate_cap();
        let amount = t.amount.min(cap);
        (amount > 0).then_some(ResourceTerm { amount, ..t })
    });
    let c = Concession { resource, ..c };
    check(state, proposer, to, s, &c, books).ok().map(|()| c)
}

/// The resource `player` promises for cities with `o`, or why it can't on top of what this turn's
/// other orders promise (`pending`).
pub(crate) fn promised_by(
    state: &GameState,
    player: PlayerId,
    o: &Order,
    pending: &BTreeMap<Resource, i32>,
) -> Result<Option<ResourceTerm>, String> {
    let (proposer, to, s) = match o {
        Order::ProposeSettlement {
            to,
            cities,
            concession: Some(c),
            ..
        } if c.payer == player => {
            let mut s = crate::limited_wars::terms(state, player, *to, cities)?;
            s.concession = Some(*c);
            (player, *to, s)
        }
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => {
            let mut open = state.diplomacy.iter().flat_map(|d| &d.proposals);
            let Some(p) = open.find(|p| p.id == *proposal) else {
                return Ok(None);
            };
            let Some(s) = p.settlement.clone() else {
                return Ok(None);
            };
            (p.proposer, p.to, s)
        }
        _ => return Ok(None),
    };
    let Some(c) = s.concession.filter(|c| c.payer == player) else {
        return Ok(None);
    };
    let books = Books {
        pending,
        ..Books::of(state)
    };
    check(state, proposer, to, &s, &c, books).map(|()| c.resource)
}

/// The Gold `player` has not promised in its open offers.
pub fn uncommitted_gold(state: &GameState, player: PlayerId) -> i32 {
    let promised: i32 = state.diplomacy.as_ref().map_or(0, |d| {
        d.proposals
            .iter()
            .filter(|p| p.proposer == player)
            .map(|p| p.gold.max(0) + offered_gold(p.settlement.as_ref(), player))
            .fold(0, i32::saturating_add)
    });
    state.player(player).gold.saturating_sub(promised).max(0)
}

/// The Gold `player` pays under `s`.
pub(crate) fn offered_gold(s: Option<&Settlement>, player: PlayerId) -> i32 {
    s.and_then(|s| s.concession)
        .filter(|c| c.payer == player)
        .map_or(0, |c| c.gold)
}

/// Why a signed payment can't be made in full from `state`'s treasuries.
pub(crate) fn short(state: &GameState, c: &Concession) -> Option<String> {
    let payer = state.player(c.payer);
    (!payer.alive || payer.gold < c.gold).then(|| {
        format!(
            "{} could not pay {} Gold",
            crate::data::faction_name(payer.faction),
            c.gold
        )
    })
}

/// What each agreement delivers at the end of this turn as things stand, in the order of
/// `DiplomacyState::concessions`: from the payer's fresh output and free stock, the oldest
/// agreement first, and never more than the recipient can store. What a payer itself receives this
/// turn pays nobody.
pub(crate) fn transfers(state: &GameState) -> Vec<i32> {
    let Some(d) = &state.diplomacy else {
        return Vec::new();
    };
    let mut out = vec![0; d.concessions.len()];
    let mut order: Vec<usize> = (0..d.concessions.len())
        .filter(|&i| live(state, d, &d.concessions[i]))
        .collect();
    order.sort_by_key(|&i| (d.concessions[i].signed_turn, d.concessions[i].proposal));
    let mut spare: BTreeMap<(PlayerId, SupplyKind), i32> = BTreeMap::new();
    let mut room: BTreeMap<(PlayerId, SupplyKind), i32> = BTreeMap::new();
    for i in order {
        let r = &d.concessions[i];
        let Some(term) = r.stream() else { continue };
        let Some(kind) = SupplyKind::from_resource(term.resource) else {
            continue;
        };
        let fresh = |p| crate::stockpile::raw_income(state, p, term.resource);
        let (from, to) = (r.terms.payer, r.terms.recipient);
        let spare = spare
            .entry((from, kind))
            .or_insert_with(|| crate::stockpile::free(state, from, kind, None) + fresh(from));
        let room = room.entry((to, kind)).or_insert_with(|| {
            crate::validation::MAX_STORED
                - crate::stockpile::held(state.player(to), kind)
                - fresh(to)
        });
        let paid = term.amount.min(*spare).min(*room).max(0);
        *spare -= paid;
        *room -= paid;
        out[i] = paid;
    }
    out
}

fn live(state: &GameState, d: &DiplomacyState, r: &Record) -> bool {
    d.contract_live(state, r.terms.payer, r.terms.recipient, r.left())
}

/// What `p` has promised to pay of `resource` a turn.
pub(crate) fn owed(state: &GameState, p: PlayerId, resource: Resource) -> i32 {
    owed_in(state, state.diplomacy.as_ref(), p, resource)
}

fn owed_in(state: &GameState, d: Option<&DiplomacyState>, p: PlayerId, resource: Resource) -> i32 {
    d.map_or(0, |d| {
        d.concessions
            .iter()
            .filter(|r| r.terms.payer == p && live(state, d, r))
            .filter_map(Record::stream)
            .filter(|t| t.resource == resource)
            .map(|t| t.amount)
            .sum()
    })
}

/// What limits the payments of one empire for the cities another holds, for the peace table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentView {
    pub payer: PlayerId,
    pub recipient: PlayerId,
    /// Known deposits in each city on the table whose fate the terms decide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<(CityId, BTreeMap<Resource, i32>)>,
    /// Known deposits in the payer's other cities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub elsewhere: BTreeMap<Resource, i32>,
    /// What the payer owes others a turn already.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owed: BTreeMap<Resource, i32>,
}

impl PaymentView {
    /// What limits a payment of `resource` if `cities` of the listed `claims` change owner, on
    /// terms from `proposer`: the same rule as [`allowance`].
    pub fn allowance(
        &self,
        claims: &[ClaimView],
        cities: &BTreeSet<CityId>,
        proposer: PlayerId,
        resource: Resource,
    ) -> Allowance {
        let at = |known: &BTreeMap<Resource, i32>| known.get(&resource).copied().unwrap_or(0);
        let owner = |c: &ClaimView| {
            if !cities.contains(&c.city) {
                c.legal
            } else if c.holder != c.legal {
                c.holder
            } else {
                proposer
            }
        };
        let kept: i32 = claims
            .iter()
            .filter(|c| owner(c) == self.payer)
            .filter_map(|c| self.cities.iter().find(|(id, _)| *id == c.city))
            .map(|(_, known)| at(known))
            .sum();
        Allowance {
            returned: self.returned(claims, cities),
            deposits: at(&self.elsewhere) + kept,
            owed: at(&self.owed),
        }
    }

    /// How many cities the recipient hands back to the payer.
    pub fn returned(&self, claims: &[ClaimView], cities: &BTreeSet<CityId>) -> i32 {
        let back = claims.iter().filter(|c| {
            c.legal == self.payer && c.holder == self.recipient && !cities.contains(&c.city)
        });
        i32::try_from(back.count()).unwrap_or(i32::MAX)
    }
}

/// One row for each empire that could pay for a city the other's army holds. `on_table` are the
/// cities the terms can move.
pub(crate) fn payment_views(
    state: &GameState,
    occupied: &[Claim],
    on_table: &BTreeSet<CityId>,
) -> Vec<PaymentView> {
    if !state.setup.deals {
        return Vec::new();
    }
    let pairs: BTreeSet<(PlayerId, PlayerId)> =
        occupied.iter().map(|c| (c.legal, c.holder)).collect();
    pairs
        .into_iter()
        .map(|(payer, recipient)| {
            let sides = [payer, recipient].map(|p| state.team_of(p));
            let mut cities = Vec::new();
            let mut elsewhere = BTreeMap::new();
            for c in state.cities.values().filter(|c| !c.owner.is_barbarian()) {
                if on_table.contains(&c.id) {
                    let mut known = BTreeMap::new();
                    known_in(state, c.id, [payer, recipient], &mut known);
                    if !known.is_empty() {
                        cities.push((c.id, known));
                    }
                } else if legal_owner(state, c) == payer
                    && (c.occupied_from.is_none() || sides.contains(&state.team_of(c.owner)))
                {
                    known_in(state, c.id, [payer, recipient], &mut elsewhere);
                }
            }
            let owed = Resource::STRATEGIC
                .into_iter()
                .map(|r| (r, owed(state, payer, r)))
                .filter(|(_, n)| *n > 0)
                .collect();
            PaymentView {
                payer,
                recipient,
                cities,
                elsewhere,
                owed,
            }
        })
        .collect()
}

/// End of turn: write down what [`transfers`] measured, after `stockpile::collect` moved it.
pub(crate) fn record(state: &mut GameState, paid: &[i32], events: &mut Vec<Event>) {
    let turn = state.turn;
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    for (r, &paid) in d.concessions.iter_mut().zip(paid) {
        if r.left() == 0 {
            continue;
        }
        let term = r.stream().expect("collections are left");
        r.paid.push(paid);
        events.push(Event::ConcessionDelivered {
            proposal: r.proposal,
            from: r.terms.payer,
            to: r.terms.recipient,
            resource: term.resource,
            due: term.amount,
            paid,
            left: r.left(),
        });
        if r.left() == 0 {
            r.ended = Some(turn);
        }
    }
    d.concessions
        .retain(|r| r.ended.is_none_or(|end| turn < end + REMEMBERED));
    state.diplomacy = Some(d);
}

/// Before anything is collected: War between the two teams or the fall of either empire ends an
/// agreement, and nobody inherits it.
pub(crate) fn cancel_lapsed(state: &mut GameState, events: &mut Vec<Event>) {
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    let dead: Vec<usize> = (0..d.concessions.len())
        .filter(|&i| d.concessions[i].left() > 0 && !live(state, &d, &d.concessions[i]))
        .collect();
    for i in dead {
        let r = &mut d.concessions[i];
        let left = r.left();
        let resource = r.stream().expect("collections are left").resource;
        r.ended = Some(state.turn);
        events.push(Event::ConcessionCancelled {
            proposal: r.proposal,
            from: r.terms.payer,
            to: r.terms.recipient,
            resource,
            left,
        });
    }
    state.diplomacy = Some(d);
}
