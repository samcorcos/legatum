//! What a beaten empire pays for its cities (issue 4506). A Peace that returns occupied cities may
//! also name one payer and one recipient: Gold, one strategic resource, or both, each either at once
//! or a turn at a time.
//!
//! - The recipient returns at least one city it occupies to the payer in the same Peace.
//! - At once: from the payer's free stock. An imposed Peace takes at most [`IMPOSED_LUMP_PER_CITY`]
//!   for each city handed back.
//! - A turn at a time: at most [`RATE_PER_CITY`] for each city handed back, and at most the output
//!   both can see of the deposits the payer owns after the Peace, less what it already owes others
//!   ([`Allowance::rate_cap`]). It runs for [`TURNS`] collections, the first on the turn the Peace is
//!   signed. A short turn is not made up later. War between the two teams, or the fall of either
//!   empire, ends it.
//! - What is due comes before everything started later: [`reserve`] keeps the stock it needs from
//!   new builds, purchases, upgrades and deals.
//! - Gold a turn at a time (issue 4758): at most [`GOLD_RATE_PER_CITY`] for each city handed back,
//!   which says nothing of the payer's income. It is paid with the other Gold of the turn
//!   (`economy::gold_transfers`): after upkeep and before ordinary deals. Gold is counted before a
//!   turn's treaties, so the first payment comes the turn after the Peace. An empire can offer only
//!   what its own income covers. It may accept or be given terms beyond that: nobody else is told what
//!   it earns, and what it can't pay is not owed later.
//! - No road is needed. It costs the recipient's team [`points`], far fewer than a city does.
//!
//! `DiplomacyState::concessions` keeps what was promised and what arrived ([`Record`]).

use crate::diplomacy::{
    DiplomacyState, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, ProposalId,
    ResourceTerm as DealTerm,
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
/// The most Gold a turn for each city handed back.
pub const GOLD_RATE_PER_CITY: i32 = 5;
/// The most of a resource an imposed Peace takes at once for each city handed back: what
/// [`RATE_PER_CITY`] brings while the truce lasts.
pub const IMPOSED_LUMP_PER_CITY: i32 = 40;
/// Conquest points (hundredths, before `position::Position::weight`) for a payment, and for a harsh
/// one: more than [`HARSH_GOLD`], [`HARSH_RATE`] or more a turn, more than [`HARSH_LUMP`] at once,
/// or Gold and a resource together. Gold each turn counts as all of its [`TURNS`] payments.
pub const POINTS: i32 = 100;
pub const HARSH_POINTS: i32 = 200;
pub const HARSH_GOLD: i32 = 200;
pub const HARSH_RATE: i32 = 3;
pub const HARSH_LUMP: i32 = 20;

/// Why a payment without a city handed back is refused.
pub const NEEDS_A_RETURN: &str =
    "The empire that is paid must hand back a city it occupies to the one that pays";

/// An amount of one strategic resource. Goods made from them can be traded, but no Peace asks for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub resource: Resource,
    pub amount: i32,
}

impl Term {
    /// The same amount as a deal moves it.
    pub fn lump(self) -> Option<DealTerm> {
        Some(DealTerm {
            resource: SupplyKind::from_resource(self.resource)?,
            amount: self.amount,
        })
    }
}

/// The payment in a Peace that returns cities (`Settlement::concession`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Concession {
    pub payer: PlayerId,
    pub recipient: PlayerId,
    /// Paid once. Exact in a signed Peace, the most that can be taken in an imposed one.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub gold: i32,
    /// Paid each turn for [`TURNS`] turns, in place of `gold`.
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub gold_per_turn: i32,
    /// Paid each turn for [`TURNS`] turns, or once (`at_once`); the amount is positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<Term>,
    /// The resource is paid once, from stock. In an imposed Peace the amount is then the most that
    /// can be taken, as for Gold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_once: bool,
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
    /// What arrived at each collection so far. A resource paid at once has one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paid: Vec<i32>,
    /// The Gold that arrived at each collection so far, of `terms.gold_per_turn`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gold_each: Vec<i32>,
    /// The turn it ended: paid out, or cancelled with collections left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u32>,
}

impl Record {
    /// The resource still being paid, a turn.
    pub fn stream(&self) -> Option<Term> {
        self.terms.resource.filter(|_| self.goods_left() > 0)
    }

    /// The Gold still being paid, a turn.
    pub fn gold_stream(&self) -> Option<i32> {
        (self.gold_left() > 0).then_some(self.terms.gold_per_turn)
    }

    /// The Gold the recipient can count on this turn: what came last, or what was agreed. What the
    /// payer earns is private, so it says no more than both know.
    pub(crate) fn gold_expected(&self) -> i32 {
        self.gold_stream()
            .map_or(0, |n| self.gold_each.last().copied().unwrap_or(n))
    }

    /// The conquest points it brings its recipient's team before their weight: what was paid at
    /// once, and the agreed rates.
    pub(crate) fn points(&self) -> i32 {
        let lump = if self.terms.at_once {
            self.received()
        } else {
            0
        };
        Concession {
            gold: self.gold_paid,
            ..self.terms
        }
        .points_for(lump)
    }

    pub fn received(&self) -> i32 {
        self.paid.iter().sum()
    }

    /// The Gold that was asked for, if an imposed Peace found less.
    pub(crate) fn gold_due_if_short(&self) -> i32 {
        if self.gold_paid < self.terms.gold {
            self.terms.gold
        } else {
            0
        }
    }

    fn to_come(&self, rate: i32, so_far: &[i32]) -> u32 {
        if rate == 0 || self.ended.is_some() {
            return 0;
        }
        TURNS.saturating_sub(u32::try_from(so_far.len()).unwrap_or(TURNS))
    }

    /// Collections of the material still to come.
    pub fn goods_left(&self) -> u32 {
        self.to_come(self.terms.rate(), &self.paid)
    }

    fn gold_left(&self) -> u32 {
        self.to_come(self.terms.gold_per_turn, &self.gold_each)
    }

    /// Collections still to come.
    pub fn left(&self) -> u32 {
        self.goods_left().max(self.gold_left())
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

/// The conquest points the recipient's team gets, before their weight, for `gold` in all, and a
/// resource at `rate` a turn or a `lump` of it.
pub fn points(gold: i32, rate: i32, lump: i32) -> i32 {
    let goods = rate > 0 || lump > 0;
    if gold <= 0 && !goods {
        0
    } else if gold > HARSH_GOLD || rate >= HARSH_RATE || lump > HARSH_LUMP || (gold > 0 && goods) {
        HARSH_POINTS
    } else {
        POINTS
    }
}

impl Concession {
    /// The resource a turn.
    pub fn rate(&self) -> i32 {
        self.resource
            .filter(|_| !self.at_once)
            .map_or(0, |t| t.amount)
    }

    /// The resource at once.
    pub fn lump(&self) -> i32 {
        self.resource
            .filter(|_| self.at_once)
            .map_or(0, |t| t.amount)
    }

    /// All the Gold it promises: at once, or over its [`TURNS`] turns.
    pub fn all_gold(&self) -> i32 {
        self.gold
            .saturating_add(self.gold_per_turn.saturating_mul(TURNS as i32))
    }

    /// Its conquest points before their weight, if it is paid in full. The AI, the forecast and the
    /// end of the turn all ask this.
    pub fn points(&self) -> i32 {
        self.points_for(self.lump())
    }

    /// The same if `lump` of the resource is what came at once.
    fn points_for(&self, lump: i32) -> i32 {
        points(self.all_gold(), self.rate(), lump)
    }
}

/// Whether `p` has seen the Mine of the deposit on tile `i` working.
pub(crate) fn works_as_seen(p: &crate::state::Player, i: usize, resource: Resource) -> bool {
    (p.tile_memory.get(i).and_then(Option::as_ref)).is_some_and(|m| {
        let kind = crate::improvements::kind_for(resource);
        m.improved && !m.pillaged && m.terrain_improvement.is_none_or(|k| k == kind)
    })
}

/// Each city's strategic output a turn in `payer`'s hands, as far as both empires can tell: the
/// deposits both know, and the Mines both have seen working. What only the payer knows, such as a
/// technology that adds to it, is left out.
fn known_output(
    state: &GameState,
    payer: PlayerId,
    recipient: PlayerId,
) -> BTreeMap<CityId, BTreeMap<Resource, i32>> {
    let rules = state.setup.rule_experiments;
    let both = [payer, recipient].map(|p| state.player(p));
    let mut out: BTreeMap<CityId, BTreeMap<Resource, i32>> = BTreeMap::new();
    for (i, tile) in state.map.tiles.iter().enumerate() {
        let Some((resource, city)) = tile.resource.zip(tile.city) else {
            continue;
        };
        if !resources::is_strategic(resource)
            || !both
                .iter()
                .all(|p| resources::known_to(rules, resource, &p.techs) && p.explored.get(i))
        {
            continue;
        }
        let centre = state
            .cities
            .get(&city)
            .is_some_and(|c| state.map.index(c.pos) == Some(i));
        let mine = |p: &&crate::state::Player| works_as_seen(p, i, resource);
        let mined = centre || both.iter().all(mine);
        let faction = state.player(payer).faction;
        *out.entry(city).or_default().entry(resource).or_default() +=
            resources::deposit_supply(faction, rules.faction_rules_off, mined);
    }
    out
}

/// What limits a payment a turn: the cities it is for, and the payer's known output after the Peace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowance {
    /// Cities handed back to the payer by the recipient.
    pub returned: i32,
    /// The output both can see of the cities the payer owns after the Peace.
    pub output: i32,
    /// What the payer owes others of it a turn already.
    pub owed: i32,
}

impl Allowance {
    /// The most of the resource a turn. The payer's own use doesn't lower it.
    pub fn rate_cap(self) -> i32 {
        (self.output - self.owed)
            .min(self.returned.saturating_mul(RATE_PER_CITY))
            .clamp(0, MAX_DEAL_RESOURCE)
    }
}

/// The most Gold a turn a Peace may ask for `returned` cities, signed or imposed.
pub fn gold_rate_cap(returned: i32) -> i32 {
    returned
        .saturating_mul(GOLD_RATE_PER_CITY)
        .clamp(0, MAX_DEAL_GPT)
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

/// The most of a resource an imposed Peace may ask at once for `returned` cities.
pub fn imposed_lump_request(returned: i32) -> i32 {
    returned
        .saturating_mul(IMPOSED_LUMP_PER_CITY)
        .clamp(0, MAX_DEAL_RESOURCE)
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
    let known = known_output(state, c.payer, c.recipient);
    let mut output = 0;
    for city in state
        .cities
        .values()
        .filter(|city| !city.owner.is_barbarian())
    {
        if owner_after(state, proposer, s, books.promised, city) == Some(c.payer)
            && (city.occupied_from.is_none() || sides.contains(&state.team_of(city.owner)))
        {
            let known = known.get(&city.id).and_then(|k| k.get(&resource));
            output += known.copied().unwrap_or(0);
        }
    }
    Allowance {
        returned: i32::try_from(returned(s, c).len()).unwrap_or(i32::MAX),
        output,
        owed: owed_in(state, books.diplomacy, c.payer, resource)
            + books.pending.get(&resource).copied().unwrap_or(0),
    }
}

/// Why `c` can't be part of a Peace on terms `s` from `proposer` to team `to`. Whether the payer
/// has the Gold or the stock is not asked here ([`short`]).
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
    let most = gold_rate_cap(i32::try_from(cities.len()).unwrap_or(i32::MAX));
    if !(0..=most).contains(&c.gold_per_turn) {
        return Err(format!(
            "At most {most} Gold a turn: {GOLD_RATE_PER_CITY} for each city handed back"
        ));
    }
    if c.gold > 0 && c.gold_per_turn > 0 {
        return Err("A Peace asks for Gold at once or each turn, not both".into());
    }
    if c.resource.is_none() && (c.all_gold() == 0 || c.at_once) {
        return Err("Name the Gold or the resource to be paid".into());
    }
    if c.all_gold() > 0 && (no_gold(state, c.payer) || no_gold(state, c.recipient)) {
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
        let cap = if c.at_once {
            MAX_DEAL_RESOURCE
        } else {
            allowance(state, proposer, s, c, term.resource, books).rate_cap()
        };
        if term.amount < 1 || term.amount > cap {
            return Err(if c.at_once {
                format!("A Peace can ask for 1 to {cap} {name} at once")
            } else if cap == 0 {
                format!("No deposit you both know is left to pay {name} each turn")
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
/// it, and never undo the Peace. What is paid at once is still the most that can be taken.
pub(crate) fn imposed(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    s: &Settlement,
    c: Concession,
    books: Books,
) -> Option<Concession> {
    let resource = c.resource.and_then(|t| {
        let limits = allowance(state, proposer, s, &c, t.resource, books);
        let cap = if c.at_once {
            imposed_lump_request(limits.returned)
        } else {
            limits.rate_cap()
        };
        let amount = t.amount.min(cap);
        (amount > 0).then_some(Term { amount, ..t })
    });
    let returned = i32::try_from(returned(s, &c).len()).unwrap_or(i32::MAX);
    let c = Concession {
        resource,
        at_once: c.at_once && resource.is_some(),
        gold_per_turn: c.gold_per_turn.min(gold_rate_cap(returned)),
        ..c
    };
    check(state, proposer, to, s, &c, books).ok().map(|()| c)
}

/// What `player` promises for cities with `o`, or why it can't on top of what this turn's other
/// orders promise a turn (`pending`).
pub(crate) fn promised_by(
    state: &GameState,
    player: PlayerId,
    o: &Order,
    pending: &BTreeMap<Resource, i32>,
) -> Result<Option<Concession>, String> {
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
    check(state, proposer, to, &s, &c, books).map(|()| Some(c))
}

/// What `o` hands over at once for its player's own cities: in a new offer, or by accepting one.
pub(crate) fn lump_given(state: &GameState, o: &Order) -> Option<(SupplyKind, i32)> {
    let open = |id| {
        let mut open = state.diplomacy.iter().flat_map(|d| &d.proposals);
        open.find(|p| p.id == id)
    };
    let c = match o {
        // One that pays its proposer is the other side's promise.
        Order::ProposeSettlement { to, concession, .. } => {
            let ours = |c: &Concession| {
                state
                    .players
                    .iter()
                    .any(|p| p.id == c.payer && p.team != *to)
            };
            (*concession).filter(ours)
        }
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => {
            let p = open(*proposal)?;
            let peace = p.settlement.as_ref()?.concession;
            peace.filter(|c| c.payer != p.proposer)
        }
        _ => None,
    }?;
    let t = c.resource.filter(|_| c.at_once)?;
    Some((SupplyKind::from_resource(t.resource)?, t.amount))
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

/// What the empires were paid so far at one turn's end. It pays nobody else that turn: whose order is
/// carried out first must not decide what an empire can pay.
#[derive(Clone, Debug, Default)]
pub(crate) struct Receipts {
    gold: BTreeMap<PlayerId, i32>,
    goods: BTreeMap<(PlayerId, SupplyKind), i32>,
}

impl Receipts {
    pub(crate) fn add_gold(&mut self, to: PlayerId, n: i32) {
        *self.gold.entry(to).or_default() += n;
    }

    pub(crate) fn add_goods(&mut self, to: PlayerId, resource: SupplyKind, n: i32) {
        *self.goods.entry((to, resource)).or_default() += n;
    }

    pub(crate) fn gold(&self, p: PlayerId) -> i32 {
        self.gold.get(&p).copied().unwrap_or(0)
    }

    pub(crate) fn goods(&self, p: PlayerId, resource: SupplyKind) -> i32 {
        self.goods.get(&(p, resource)).copied().unwrap_or(0)
    }
}

/// The Gold and the stock of `kind` that `p` can still take in.
pub(crate) fn room_for_gold(state: &GameState, p: PlayerId) -> i32 {
    (crate::validation::MAX_GOLD - state.player(p).gold).max(0)
}

pub(crate) fn room_for(state: &GameState, p: PlayerId, kind: SupplyKind) -> i32 {
    (crate::validation::MAX_STORED - crate::stockpile::held(state.player(p), kind)).max(0)
}

/// Why the recipient can't take in what `c` pays it at once.
pub(crate) fn no_room(state: &GameState, c: &Concession) -> Option<String> {
    let people = || crate::data::faction_name(state.player(c.recipient).faction);
    let room = room_for_gold(state, c.recipient);
    if c.gold > room {
        return Some(format!("{} has room for only {room} more Gold", people()));
    }
    let t = c.resource.filter(|_| c.at_once)?;
    let room = room_for(state, c.recipient, SupplyKind::from_resource(t.resource)?);
    (t.amount > room).then(|| {
        let name = resources::name(t.resource);
        format!("{} has room for only {room} more {name}", people())
    })
}

/// What `payer` could hand over at once of `kind`, while the treaties are out of the state (`d`).
pub(crate) fn stock_for(
    state: &GameState,
    d: Option<&DiplomacyState>,
    payer: PlayerId,
    kind: SupplyKind,
) -> i32 {
    let loose = crate::stockpile::loose(state, payer, kind, None);
    (loose - reserve_in(state, d, payer, kind)).max(0)
}

/// Why a signed payment can't be made in full from `state`'s treasuries and stocks, less what the
/// payer was itself paid this turn (`got`), or can't all be taken in.
pub(crate) fn short(
    state: &GameState,
    d: Option<&DiplomacyState>,
    c: &Concession,
    got: &Receipts,
) -> Option<String> {
    let payer = state.player(c.payer);
    let people = || crate::data::faction_name(payer.faction);
    if !payer.alive || payer.gold - got.gold(c.payer) < c.gold {
        return Some(format!("{} could not pay {} Gold", people(), c.gold));
    }
    if let Some(reason) = no_room(state, c) {
        return Some(reason);
    }
    let t = c.resource.filter(|_| c.at_once)?;
    let kind = SupplyKind::from_resource(t.resource)?;
    let own = stock_for(state, d, c.payer, kind) - got.goods(c.payer, kind);
    (own < t.amount).then(|| {
        let name = resources::name(t.resource);
        format!("{} did not have {} {name}", people(), t.amount)
    })
}

/// The stock of `kind` that new builds, purchases, upgrades and deals must leave alone: what `p` owes
/// this turn beyond what its deposits bring in.
pub(crate) fn reserve(state: &GameState, p: PlayerId, kind: SupplyKind) -> i32 {
    reserve_in(state, state.diplomacy.as_ref(), p, kind)
}

pub(crate) fn reserve_in(
    state: &GameState,
    d: Option<&DiplomacyState>,
    p: PlayerId,
    kind: SupplyKind,
) -> i32 {
    let Some(resource) = kind.as_resource() else {
        return 0;
    };
    let due = owed_in(state, d, p, resource);
    if due == 0 {
        return 0;
    }
    (due - crate::stockpile::raw_income(state, d, p, resource)).max(0)
}

/// What each agreement delivers at the end of this turn as things stand, in the order of
/// `DiplomacyState::concessions`: from the payer's fresh output and free stock, the oldest
/// agreement first, and never more than the recipient can store beside what it bought at the market. While a turn is planned nothing has
/// been dealt yet, so `dealt` is `None`.
pub(crate) fn transfers(state: &GameState, dealt: Option<&Dealt>) -> Vec<i32> {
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
        let fresh = |p| crate::stockpile::raw_income(state, Some(d), p, term.resource);
        let (from, to) = (r.terms.payer, r.terms.recipient);
        let spare = spare.entry((from, kind)).or_insert_with(|| {
            let own = crate::stockpile::loose(state, from, kind, None).max(0);
            dealt.map_or(own, |t| own.min(t.had(from, kind))) + fresh(from)
        });
        let room = room.entry((to, kind)).or_insert_with(|| {
            crate::validation::MAX_STORED
                - crate::stockpile::held(state.player(to), kind)
                - fresh(to)
                - state.player(to).arriving.get(&kind).copied().unwrap_or(0)
        });
        let paid = term.amount.min(*spare).min(*room).max(0);
        *spare -= paid;
        *room -= paid;
        out[i] = paid;
    }
    out
}

/// What the end of a turn has already settled when the payments are collected.
pub(crate) struct Dealt {
    /// Each empire's loose stock before any deal or Peace of the turn, without what it sold at the
    /// market. A payment comes from this and from fresh output, so nothing received this turn pays
    /// anyone.
    had: BTreeMap<(PlayerId, SupplyKind), i32>,
}

impl Dealt {
    pub(crate) fn before(state: &GameState) -> Dealt {
        let kinds = || {
            Resource::STRATEGIC
                .into_iter()
                .filter_map(SupplyKind::from_resource)
        };
        let loose = |p, kind| crate::stockpile::loose(state, p, kind, None).max(0);
        let had = (state.players.iter())
            .flat_map(|p| kinds().map(move |kind| ((p.id, kind), loose(p.id, kind))))
            .collect();
        Dealt { had }
    }

    fn had(&self, p: PlayerId, kind: SupplyKind) -> i32 {
        self.had.get(&(p, kind)).copied().unwrap_or(0)
    }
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
    /// Known output of each city on the table whose fate the terms decide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<(CityId, BTreeMap<Resource, i32>)>,
    /// Known output of the payer's other cities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub elsewhere: BTreeMap<Resource, i32>,
    /// What the payer owes others a turn already.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub owed: BTreeMap<Resource, i32>,
    /// The most Gold a turn you can offer ([`gold_rate_free`]). Told to the payer alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gold_free: Option<i32>,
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
            output: at(&self.elsewhere) + kept,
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

/// One row for each empire that could pay for a city the other's army holds, as `viewer` sees it: a
/// resource is named only if both empires and the viewer have revealed it. `on_table` are the cities
/// the terms can move.
pub(crate) fn payment_views(
    state: &GameState,
    viewer: PlayerId,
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
            let rules = state.setup.rule_experiments;
            let revealed = |r: Resource| {
                [payer, recipient, viewer]
                    .iter()
                    .all(|&p| resources::known_to(rules, r, &state.player(p).techs))
            };
            let mut cities = Vec::new();
            let mut elsewhere: BTreeMap<Resource, i32> = BTreeMap::new();
            let mut output = known_output(state, payer, recipient);
            // A city left with nothing to name is dropped: an empty row would tell of a hidden deposit.
            output.retain(|_, known| {
                known.retain(|&r, _| revealed(r));
                !known.is_empty()
            });
            for c in state.cities.values().filter(|c| !c.owner.is_barbarian()) {
                if on_table.contains(&c.id) {
                    cities.extend(output.remove(&c.id).map(|known| (c.id, known)));
                } else if legal_owner(state, c) == payer
                    && (c.occupied_from.is_none() || sides.contains(&state.team_of(c.owner)))
                {
                    for (resource, n) in output.remove(&c.id).into_iter().flatten() {
                        *elsewhere.entry(resource).or_default() += n;
                    }
                }
            }
            let owed = Resource::STRATEGIC
                .into_iter()
                .filter(|&r| revealed(r))
                .map(|r| (r, owed(state, payer, r)))
                .filter(|(_, n)| *n > 0)
                .collect();
            PaymentView {
                payer,
                recipient,
                cities,
                elsewhere,
                owed,
                gold_free: (payer == viewer && !no_gold(state, payer))
                    .then(|| gold_rate_free(state, payer, state.team_of(recipient))),
            }
        })
        .collect()
}

/// End of turn: write down what [`transfers`] measured, after `stockpile::collect` moved it. Both
/// sides are told of the first payment and the last, and between them when one falls short and when
/// it is full again.
pub(crate) fn record(state: &mut GameState, paid: &[i32], events: &mut Vec<Event>) {
    let turn = state.turn;
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    for (r, &paid) in d.concessions.iter_mut().zip(paid) {
        let Some(term) = r.stream() else { continue };
        let first = r.paid.is_empty();
        let was_short = r.paid.last().is_some_and(|last| *last < term.amount);
        r.paid.push(paid);
        let left = r.goods_left();
        let last = left == 0;
        if first || last || was_short != (paid < term.amount) {
            events.push(Event::ConcessionDelivered {
                proposal: r.proposal,
                from: r.terms.payer,
                to: r.terms.recipient,
                gold: if first { r.gold_paid } else { 0 },
                gold_due: if first { r.gold_due_if_short() } else { 0 },
                resource: Some(term.resource),
                due: term.amount,
                paid,
                at_once: false,
                first,
                through: Some(turn + left),
                total: last.then(|| r.received()),
            });
        }
        if r.left() == 0 {
            r.ended = Some(turn);
        }
    }
    d.concessions
        .retain(|r| r.ended.is_none_or(|end| turn < end + REMEMBERED));
    state.diplomacy = Some(d);
}

/// End of turn, as the Gold is paid: the same for Gold each turn, with one amount for each agreement
/// (`economy::gold_transfers`). A payer that has fallen, or is at War with the recipient, paid
/// nothing, and [`cancel_lapsed`] ends the agreement later this turn.
pub(crate) fn record_gold(state: &mut GameState, paid: &[i32], events: &mut Vec<Event>) {
    let turn = state.turn;
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    let running: Vec<bool> = d.concessions.iter().map(|r| live(state, &d, r)).collect();
    for ((r, &paid), running) in d.concessions.iter_mut().zip(paid).zip(running) {
        let Some(due) = r.gold_stream().filter(|_| running) else {
            continue;
        };
        let first = r.gold_each.is_empty();
        let was_short = r.gold_each.last().is_some_and(|last| *last < due);
        r.gold_each.push(paid);
        let left = r.gold_left();
        let last = left == 0;
        if first || last || was_short != (paid < due) {
            events.push(Event::ConcessionDelivered {
                proposal: r.proposal,
                from: r.terms.payer,
                to: r.terms.recipient,
                gold: 0,
                gold_due: 0,
                resource: None,
                due,
                paid,
                at_once: false,
                first,
                through: Some(turn + left),
                total: last.then(|| r.gold_each.iter().sum()),
            });
        }
        if r.left() == 0 {
            r.ended = Some(turn);
        }
    }
    state.diplomacy = Some(d);
}

/// The agreements that pay Gold this turn, the oldest first, by their place in
/// `DiplomacyState::concessions`.
pub(crate) fn gold_due(state: &GameState, d: &DiplomacyState) -> Vec<(usize, i32)> {
    let mut due: Vec<(usize, i32)> = (d.concessions.iter().enumerate())
        .filter(|(_, r)| live(state, d, r))
        .filter_map(|(i, r)| Some((i, r.gold_stream()?)))
        .collect();
    due.sort_by_key(|&(i, _)| (d.concessions[i].signed_turn, d.concessions[i].proposal));
    due
}

/// The Gold a turn `payer` can offer `enemy` in a Peace: its income once that War's weariness is
/// over, less what it promises already. Only the payer may be told.
pub(crate) fn gold_rate_free(state: &GameState, payer: PlayerId, enemy: TeamId) -> i32 {
    crate::diplomacy::gpt_capacity(state, payer, true, |income| {
        crate::limited_wars::relief(state, payer, enemy, income)
    })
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
        let ended: Vec<(Option<Resource>, u32)> = [
            r.gold_stream().map(|_| (None, r.gold_left())),
            r.stream().map(|t| (Some(t.resource), r.goods_left())),
        ]
        .into_iter()
        .flatten()
        .collect();
        r.ended = Some(state.turn);
        let fallen = [r.terms.payer, r.terms.recipient]
            .into_iter()
            .find(|p| !state.player(*p).alive);
        for (resource, left) in ended {
            events.push(Event::ConcessionCancelled {
                proposal: r.proposal,
                from: r.terms.payer,
                to: r.terms.recipient,
                resource,
                left,
                fallen,
            });
        }
    }
    state.diplomacy = Some(d);
}
