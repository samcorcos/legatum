//! Team diplomacy: Peace, Alliance or War. Orders are checked against P(t), then applied only
//! after R(t)'s scoring.
//!
//! Calls to arms: allies defend each other at once
//! and join each other's wars by choice. When a team declares War on your ally, you are at War
//! with it too, the same turn (`start_war_effects`); when your ally declares War, you get a
//! `WarCall` to join or decline, and declining keeps the Alliance and the Peace
//! (`check_call_answer`, `resolve_boundary`). Alliances cost Gold per turn
//! (`economy::treaty_upkeep`). Peace needs only its two teams and ends only their war.
//! An Alliance that would put a member at war
//! with its own ally is refused (`alliance_conflict`).

pub mod coalition;
pub mod pact;

use crate::{Event, GameState, Order, OrderError, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProposalId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationState {
    Peace,
    War,
    Alliance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TreatyKind {
    #[default]
    Peace,
    Alliance,
    /// Deals (rules 61, `GameSetup::deals`): each team's units may enter the other's land at
    /// Peace. No vision, no war duties, no upkeep; either side ends it for free
    /// (`Agreement::OpenBorders`), and War or an Alliance ends it.
    OpenBorders,
    /// Deals (rules 107, `GameSetup::deals`): standalone exchange of Gold, 30-turn Gold per turn,
    /// and/or 30-turn strategic resource supply leases with no diplomatic-state change.
    Trade,
}
impl TreatyKind {
    /// Gold each empire pays per turn. An Alliance adds one per owned city;
    /// `upkeep_for_cities` is the actual price shown in forecasts and income.
    pub fn upkeep(self) -> i32 {
        match self {
            Self::Alliance => 1,
            Self::Peace | Self::OpenBorders | Self::Trade => 0,
        }
    }
    pub fn upkeep_for_cities(self, cities: usize) -> i32 {
        match self {
            Self::Alliance => self.upkeep() * cities.max(1) as i32,
            Self::Peace | Self::OpenBorders | Self::Trade => 0,
        }
    }
    /// Gold the leaving empire pays to break the treaty inside its protected window (0 for
    /// Peace).
    pub fn breach_cost(self) -> i32 {
        match self {
            Self::Alliance => 120,
            Self::Peace | Self::OpenBorders | Self::Trade => 0,
        }
    }
}
/// Turns of guaranteed peace after a war ends in a Peace treaty.
pub const PEACE_TRUCE_TURNS: u32 = 10;
/// Turns after an Alliance activates during which leaving it (or declaring war on the ally)
/// costs the breach Gold and counts as a betrayal.
pub const ALLIANCE_PROTECTED_TURNS: u32 = 10;
/// Turns a betrayed team refuses Alliance offers from its betrayer.
pub const BETRAYAL_TURNS: u32 = 20;
/// Turns a team must wait after a declined or expired Peace offer before sending another.
pub const PEACE_OFFER_COOLDOWN_TURNS: u32 = 10;
/// Turns a team must wait after a declined or expired non-Peace treaty offer (Open Borders,
/// Alliance or Trade) before sending another.
pub const DEAL_OFFER_COOLDOWN_TURNS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Agreement {
    /// An Alliance.
    Security,
    /// Open Borders (deals, rules 61).
    OpenBorders,
}

/// Why a deal is refused in a game without them (`GameSetup::deals` off).
pub const DEALS_OFF: &str = "Deals are off in this game";
/// The most Gold one offer may carry either way.
pub const MAX_DEAL_GOLD: i32 = 999;
/// The most Gold per turn one offer may carry either way.
/// Turns an offer stands after the one it is made on.
pub(crate) const OFFER_TURNS: u32 = 3;
pub const MAX_DEAL_GPT: i32 = 999;
pub const MAX_DEAL_FOOD: i32 = 999;
pub const FOOD_DEAL_TURNS: u32 = crate::data::RESOURCE_DEAL_TURNS;
const FOOD_SHORTFALL: &str = "Insufficient connected Food surplus to complete the deal";
pub const NO_TRADE_ROUTE: &str = "Trade requires a road connection that avoids enemy territory";
/// The most supply of one strategic resource an offer may lease either way.
pub const MAX_DEAL_RESOURCE: i32 = 99;
/// Strategic resource leases with at most this many turns left can be renewed atomically between
/// the same supplier and buyer without requiring duplicate export capacity (#3691).
pub const LEASE_RENEWAL_WINDOW: u32 = 5;
pub use crate::data::{GPT_DEAL_TURNS, RESOURCE_DEAL_TURNS};

/// The terms of an active Alliance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityTreaty {
    pub id: u32,
    pub started_turn: u32,
    /// First planning turn in which leaving costs nothing and is no betrayal.
    pub protected_until: u32,
    /// Public reason for this alliance, not a separate coalition or military obligation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coalition_target: Option<TeamId>,
}

/// A public record: `by` left an Alliance with `against` inside its protected window, or
/// declared war on it while allied. `against` refuses Alliance offers from `by` until `until`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Betrayal {
    pub by: TeamId,
    pub against: TeamId,
    pub turn: u32,
    pub until: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relation {
    pub a: TeamId,
    pub b: TeamId,
    pub state: RelationState,
    pub effective_turn: u32,
    /// First planning turn in which War may take effect; protection ends before its resolution.
    pub guarantee_until: u32,
    pub version: u32,
    #[serde(default)]
    pub security: Option<SecurityTreaty>,
    pub war_id: Option<u32>,
    /// Both teams for mutual declarations (there is then no defender).
    pub declarers: Vec<TeamId>,
}

impl Relation {
    pub fn between(&self, a: TeamId, b: TeamId) -> bool {
        (self.a, self.b) == pair(a, b)
    }
}

/// Whether `team`'s war with `enemy` is one an ally brought it into: an ally on its side is at war
/// with `enemy` in the same war, and `team` did not declare it.
pub fn joined_war(relations: &[Relation], team: TeamId, enemy: TeamId) -> bool {
    let Some(war) = relations
        .iter()
        .find(|r| r.between(team, enemy) && r.state == RelationState::War && r.war_id.is_some())
    else {
        return false;
    };
    !war.declarers.contains(&team)
        && side_of(relations, team).iter().any(|x| {
            *x != team
                && relations.iter().any(|r| {
                    r.between(*x, enemy) && r.state == RelationState::War && r.war_id == war.war_id
                })
        })
}

/// Whether `team` is the defender in the war relation `r`: its enemy declared it (and `team` did
/// not). A war `team` declared or joined by a call is not one it defends.
pub fn defender_in(r: &Relation, team: TeamId) -> bool {
    let enemy = if r.a == team { r.b } else { r.a };
    r.declarers.contains(&enemy) && !r.declarers.contains(&team)
}

/// A war that begins for `team` because its side meets `enemy`'s side (see `NewWar` users).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NewWar {
    pub team: TeamId,
    pub enemy: TeamId,
}

/// The teams joined with `team` by Alliances, directly or through other Alliances (itself
/// included): one side in every war.
pub fn side_of(relations: &[Relation], team: TeamId) -> BTreeSet<TeamId> {
    side_without(relations, team, None)
}

/// `side_of` as if the Alliance between the `cut` pair did not exist.
fn side_without(
    relations: &[Relation],
    team: TeamId,
    cut: Option<(TeamId, TeamId)>,
) -> BTreeSet<TeamId> {
    let mut side = BTreeSet::from([team]);
    let mut frontier = vec![team];
    while let Some(t) = frontier.pop() {
        for r in relations.iter().filter(|r| {
            r.state == RelationState::Alliance
                && (r.a == t || r.b == t)
                && !cut.is_some_and(|(a, b)| r.between(a, b))
        }) {
            let other = if r.a == t { r.b } else { r.a };
            if side.insert(other) {
                frontier.push(other);
            }
        }
    }
    side
}

/// Every side of two or more teams, each ascending, in ascending order of its first team.
pub fn alliance_sides(relations: &[Relation]) -> Vec<Vec<TeamId>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for r in relations
        .iter()
        .filter(|r| r.state == RelationState::Alliance)
    {
        for t in [r.a, r.b] {
            if seen.contains(&t) {
                continue;
            }
            let side = side_of(relations, t);
            seen.extend(side.iter().copied());
            out.push(side.into_iter().collect::<Vec<_>>());
        }
    }
    out.sort();
    out
}

pub fn pair(a: TeamId, b: TeamId) -> (TeamId, TeamId) {
    (a.min(b), a.max(b))
}

/// The relation between two teams. New games list every pair of teams 0..n in order, so the
/// pair's place is known; any other list is searched.
#[inline]
pub fn relation_between(relations: &[Relation], a: TeamId, b: TeamId) -> Option<&Relation> {
    let (a, b) = pair(a, b);
    let teams = match relations.len() {
        0 => return None,
        1 => return relations.first().filter(|r| r.between(a, b)),
        3 => 3,
        6 => 4,
        10 => 5,
        15 => 6,
        21 => 7,
        28 => 8,
        36 => 9,
        45 => 10,
        55 => 11,
        66 => 12,
        78 => 13,
        len => (1 + 8 * len).isqrt().div_ceil(2),
    };
    let (i, j) = (usize::from(a.0), usize::from(b.0));
    let place = (i < j && j < teams).then(|| i * (2 * teams - i - 1) / 2 + j - i - 1);
    place
        .and_then(|p| relations.get(p))
        .filter(|r| r.between(a, b))
        .or_else(|| relations.iter().find(|r| r.between(a, b)))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeaceProposal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<DecisionExplanation>,
    pub id: ProposalId,
    #[serde(default)]
    pub kind: TreatyKind,
    pub from: TeamId,
    pub to: TeamId,
    pub proposer: PlayerId,
    pub created_turn: u32,
    pub respond_by: u32,
    pub relation_version: u32,
    /// Deals (rules 61): Gold that changes hands when the treaty takes effect. Positive: the
    /// proposing empire pays it to the other team's accepting empire; negative: the accepting
    /// empire pays its absolute value to the proposer. Omitted when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold: i32,
    /// Deals: Gold per turn paid for `GPT_DEAL_TURNS` turns once the treaty takes effect.
    /// Same sign convention as `gold`. Omitted when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold_per_turn: i32,
    /// Positive to supply Food, negative to request it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub food_per_turn: i32,
    /// Deals: strategic resource supply leased for `RESOURCE_DEAL_TURNS` turns once the deal takes
    /// effect. Positive: proposer supplies recipient; negative: recipient supplies proposer.
    /// Omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<ResourceTerm>,
    /// Peace only: the teams that have agreed so far, the proposer first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consents: Vec<TeamId>,
    /// Limited wars (Beta), Peace only: which cities change owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settlement: Option<crate::limited_wars::Settlement>,
    /// Filled in views only: the teams whose answer is still awaited (always empty in the saved
    /// state, where it is derived from the two parties and their consents).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<TeamId>,
    /// Filled in views and Peace events only: the two teams bound by this Peace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_teams: Vec<TeamId>,
}

/// One strategic resource supply term in a diplomatic offer. Positive `amount`: proposer supplies
/// recipient for `RESOURCE_DEAL_TURNS` turns; negative `amount`: recipient supplies proposer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ResourceTerm {
    pub resource: crate::resources::Resource,
    pub amount: i32,
}

/// An active Gold-per-turn transfer from a signed diplomatic deal (`GPT_DEAL_TURNS` turns).
/// Paid during each economy phase while both empires are alive and not at War; cancelled
/// immediately if War breaks out between their teams or either empire is eliminated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveGptDeal {
    pub from: PlayerId,
    pub to: PlayerId,
    pub gold_per_turn: i32,
    pub turns_left: u32,
}

/// Food promised each turn. A broken road suspends delivery without extending the term.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveFoodDeal {
    pub from: PlayerId,
    pub to: PlayerId,
    pub food_per_turn: i32,
    pub turns_left: u32,
}

/// An active strategic resource supply lease from a signed diplomatic deal (`RESOURCE_DEAL_TURNS`
/// turns). Transfers supply from `from` to `to` while both empires are alive and not at War.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveResourceDeal {
    pub from: PlayerId,
    pub to: PlayerId,
    pub resource: crate::resources::Resource,
    pub amount: i32,
    pub turns_left: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupersededOrder {
    pub team: TeamId,
    pub player: PlayerId,
    pub order: Order,
    pub winner: PlayerId,
    pub winner_order: Order,
    pub reported_turn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeaceCooldown {
    pub from: TeamId,
    pub to: TeamId,
    pub retry_turn: u32,
    #[serde(default)]
    pub kind: TreatyKind,
}

/// Planning turns an ally's call to arms stays open: the turn it appears and the next. A call
/// nobody answers lapses: the team stays allied and at Peace with the target.
pub const CALL_WINDOW_TURNS: u32 = 2;

/// A call to arms: `ally` declared war on `target` (or was already at war with it when the
/// Alliance was signed), and `team`, its ally, may join that war or decline. Joining is an order
/// (`Order::RespondToProposal` with the call's id) that resolves at the turn boundary like a
/// declaration and puts `team` at War with `target`. Declining, or letting the window lapse,
/// keeps the Alliance and the Peace with `target`, with no betrayal and no penalty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarCall {
    /// Shares the proposal id counter, so an id names one offer or one call.
    pub id: ProposalId,
    pub team: TeamId,
    pub ally: TeamId,
    pub target: TeamId,
    pub created_turn: u32,
    pub respond_by: u32,
    /// Versions of the Alliance (`team`, `ally`) and of the war (`ally`, `target`) when the
    /// call was made: a change in either voids it.
    pub alliance_version: u32,
    pub war_version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<DiplomaticReply>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub betrayals: Vec<Betrayal>,
    #[serde(default)]
    pub next_treaty_id: u32,
    pub relations: Vec<Relation>,
    pub proposals: Vec<PeaceProposal>,
    pub next_proposal_id: u32,
    pub next_war_id: u32,
    pub superseded: Vec<SupersededOrder>,
    pub peace_cooldowns: Vec<PeaceCooldown>,
    /// Team pairs (lower id first) that have met: one side's own units or cities saw a unit,
    /// city or owned tile of the other (`visibility::contact_pairs`, recorded by
    /// `visibility::update_explored`). Contact is permanent and mutual. An Alliance needs it;
    /// Peace and War don't. `None` only in saves from before the contact rule:
    /// there every pair counts as met, so those games continue unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<BTreeSet<(TeamId, TeamId)>>,
    /// Open calls to arms.
    #[serde(default)]
    pub calls: Vec<WarCall>,
    /// Team pairs (lower id first) with Open Borders (deals, rules 61): each may enter the
    /// other's land at Peace (`GameState::passage_allowed`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub open_borders: BTreeSet<(TeamId, TeamId)>,
    /// Units that stood on open land as another empire claimed it, and the tile. They never walked
    /// in, so they don't hold up their owner's War (`units_inside`) until they move.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub grown_over: BTreeMap<crate::UnitId, crate::Hex>,
    /// Active Gold-per-turn obligations from signed deals, in deterministic insertion order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gpt_deals: Vec<ActiveGptDeal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub food_deals: Vec<ActiveFoodDeal>,
    /// Active strategic resource supply leases from signed deals, in deterministic insertion order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_deals: Vec<ActiveResourceDeal>,
    /// The coalition pact against the race leader, if one has formed (rules 97, `pact`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pact: Option<pact::CoalitionPact>,
    /// Limited wars (Beta): war tolls and conquest points.
    #[serde(
        default,
        skip_serializing_if = "crate::limited_wars::LimitedWars::is_empty"
    )]
    pub limited: crate::limited_wars::LimitedWars,
    /// What one player's running deals deliver at the start of the turn, on the copy a view or a
    /// plan works on (`deal_start`). Never set on the game itself, and never saved.
    #[serde(skip)]
    pub(crate) deal_start: Option<std::sync::Arc<crate::deal_start::DealStart>>,
}

/// Why an accepted Alliance fell through: it starts a War one side can't begin yet
/// (`units_inside`).
const ALLIANCE_WAR_WAITS: &str = "This Alliance would start a War that can't begin yet";
/// Why a pending offer ended: one of the two teams declared War on the other.
pub const WAR_ENDS_OFFERS: &str = "War was declared";
/// Why an offer ended when the empire it was made to sent its own terms instead (rules 178).
pub const COUNTERED: &str = "A counter-offer replaced it";

/// Limited wars: a Peace with other terms can't leave occupied cities unsettled.
const SETTLE_CITIES_FIRST: &str =
    "While cities are occupied, a Peace offer decides only who owns them";

/// Why an Alliance can't be offered or accepted yet. Clients name the empire.
pub const NOT_MET: &str = "You haven't met this empire yet: offers need contact first (see one of their units, cities or borders)";

impl DiplomacyState {
    pub fn new(teams: impl Iterator<Item = TeamId>) -> Self {
        let teams: Vec<_> = teams.collect::<BTreeSet<_>>().into_iter().collect();
        let mut relations = Vec::new();
        for (i, &a) in teams.iter().enumerate() {
            for &b in &teams[i + 1..] {
                relations.push(Relation {
                    a,
                    b,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 0,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                });
            }
        }
        Self {
            replies: Vec::new(),
            betrayals: Vec::new(),
            next_treaty_id: 0,
            relations,
            proposals: Vec::new(),
            next_proposal_id: 0,
            next_war_id: 0,
            superseded: Vec::new(),
            peace_cooldowns: Vec::new(),
            contacts: Some(BTreeSet::new()),
            calls: Vec::new(),
            open_borders: BTreeSet::new(),
            grown_over: BTreeMap::new(),
            gpt_deals: Vec::new(),
            food_deals: Vec::new(),
            resource_deals: Vec::new(),
            pact: None,
            limited: Default::default(),
            deal_start: None,
        }
    }

    /// An Alliance in force from turn 1 (`GameSetup::ai_alliances`), as if signed on the first
    /// turn: the pair has met, the 10-turn protected window runs from turn 1, and it carries no
    /// coalition target. Later it behaves like any other Alliance.
    pub fn start_alliance(&mut self, a: TeamId, b: TeamId) {
        self.meet(a, b);
        self.next_treaty_id += 1;
        let security = SecurityTreaty {
            id: self.next_treaty_id,
            started_turn: 1,
            protected_until: 1 + ALLIANCE_PROTECTED_TURNS,
            coalition_target: None,
        };
        if let Some(r) = self.relations.iter_mut().find(|r| r.between(a, b)) {
            r.state = RelationState::Alliance;
            r.effective_turn = 1;
            r.version += 1;
            r.war_id = None;
            r.declarers.clear();
            r.security = Some(security);
        }
    }

    /// Record that two teams have met (normally done by `visibility::update_explored`).
    pub fn meet(&mut self, a: TeamId, b: TeamId) {
        if let Some(contacts) = self.contacts.as_mut().filter(|_| a != b) {
            contacts.insert(pair(a, b));
        }
    }

    /// Every pair of these teams has met: for fixtures and scenarios that start in contact.
    pub fn meet_all(&mut self, teams: &[TeamId]) {
        for (i, a) in teams.iter().enumerate() {
            for b in &teams[i + 1..] {
                self.meet(*a, *b);
            }
        }
    }

    /// Whether two teams have met. In saves from before the contact rule every pair has.
    pub fn met(&self, a: TeamId, b: TeamId) -> bool {
        a == b
            || self
                .contacts
                .as_ref()
                .is_none_or(|c| c.contains(&pair(a, b)))
    }

    /// Whether `a` and `b` have Open Borders (deals, rules 61).
    pub fn borders_open(&self, a: TeamId, b: TeamId) -> bool {
        a != b && self.open_borders.contains(&pair(a, b))
    }

    pub fn relation(&self, a: TeamId, b: TeamId) -> Option<&Relation> {
        relation_between(&self.relations, a, b)
    }

    /// The side `team` fights on: itself and everyone it is allied with.
    pub fn side(&self, team: TeamId) -> BTreeSet<TeamId> {
        side_of(&self.relations, team)
    }

    /// Whether the two teams are at War.
    pub fn at_war(&self, a: TeamId, b: TeamId) -> bool {
        self.relation(a, b)
            .is_some_and(|r| r.state == RelationState::War)
    }

    /// A blocked road suspends an obligation. War between the parties or
    /// elimination cancels it immediately, even before boundary cleanup can
    /// remove the record without disturbing the order of earlier sales.
    pub(crate) fn contract_live(
        &self,
        state: &GameState,
        from: PlayerId,
        to: PlayerId,
        turns_left: u32,
    ) -> bool {
        turns_left > 0
            && state.player(from).alive
            && state.player(to).alive
            && !self.at_war(state.team_of(from), state.team_of(to))
    }

    /// Both teams must agree to either kind of proposal.
    pub fn required_teams(&self, p: &PeaceProposal) -> BTreeSet<TeamId> {
        self.peace_parties(p.from, p.to)
    }

    /// A Peace binds exactly the two teams named in its proposal.
    pub fn peace_parties(&self, a: TeamId, b: TeamId) -> BTreeSet<TeamId> {
        BTreeSet::from([a, b])
    }

    /// The teams `team` is directly allied with.
    pub fn partners(&self, team: TeamId) -> Vec<TeamId> {
        self.relations
            .iter()
            .filter(|r| r.state == RelationState::Alliance && (r.a == team || r.b == team))
            .map(|r| if r.a == team { r.b } else { r.a })
            .collect()
    }

    /// The open call to arms with this id, if any.
    pub fn call(&self, id: ProposalId) -> Option<&WarCall> {
        self.calls.iter().find(|c| c.id == id)
    }

    /// Calls-to-arms rules: the wars an Alliance between `a` and `b` carries each into at once
    /// (those where its partner is the defender: the enemy declared them) and the calls it
    /// raises (wars its partner declared or joined). Both lists are sorted.
    pub fn alliance_wars(
        &self,
        alive: impl Fn(TeamId) -> bool,
        a: TeamId,
        b: TeamId,
    ) -> (Vec<NewWar>, Vec<NewWar>) {
        let (mut joins, mut calls) = (BTreeSet::new(), BTreeSet::new());
        for (partner, new) in [(a, b), (b, a)] {
            for r in self
                .relations
                .iter()
                .filter(|r| r.state == RelationState::War && (r.a == partner || r.b == partner))
            {
                let enemy = if r.a == partner { r.b } else { r.a };
                if !alive(enemy)
                    || enemy == new
                    || self.at_war(new, enemy)
                    || self.side(new).contains(&enemy)
                {
                    continue;
                }
                let war = NewWar { team: new, enemy };
                if defender_in(r, partner) {
                    joins.insert(war);
                } else {
                    calls.insert(war);
                }
            }
        }
        (joins.into_iter().collect(), calls.into_iter().collect())
    }

    /// Calls-to-arms rules: what a declaration by `a` against `t` brings besides the pair
    /// itself: the allies of `t` who join at once (against `a`), and the calls `a`'s allies
    /// get (against `t`). `breach` is a war on a direct ally, whose Alliance ends first.
    pub fn declare_wars(
        &self,
        alive: impl Fn(TeamId) -> bool,
        a: TeamId,
        t: TeamId,
        breach: bool,
    ) -> (Vec<NewWar>, Vec<NewWar>) {
        let cut = breach.then_some((a, t));
        let direct = |team: TeamId| -> Vec<TeamId> {
            self.relations
                .iter()
                .filter(|r| {
                    r.state == RelationState::Alliance
                        && (r.a == team || r.b == team)
                        && !cut.is_some_and(|(x, y)| r.between(x, y))
                })
                .map(|r| if r.a == team { r.b } else { r.a })
                .collect()
        };
        let side_a = side_without(&self.relations, a, cut);
        let mut joins: Vec<NewWar> = direct(t)
            .into_iter()
            .filter(|x| alive(*x) && *x != a && !side_a.contains(x) && !self.at_war(*x, a))
            .map(|x| NewWar { team: x, enemy: a })
            .collect();
        let mut calls: Vec<NewWar> = direct(a)
            .into_iter()
            .filter(|y| alive(*y) && *y != t && !self.at_war(*y, t))
            .map(|y| NewWar { team: y, enemy: t })
            .collect();
        joins.sort();
        calls.sort();
        (joins, calls)
    }

    /// The teams whose answer a proposal still waits for (never the proposer).
    pub fn awaiting(&self, p: &PeaceProposal) -> Vec<TeamId> {
        self.required_teams(p)
            .into_iter()
            .filter(|t| *t != p.from && !p.consents.contains(t))
            .collect()
    }

    /// Whom `team` is dealing with in this proposal: the other named team.
    pub fn counterparty(&self, p: &PeaceProposal, team: TeamId) -> TeamId {
        if team == p.from { p.to } else { p.from }
    }

    /// Why a war between `a` and `t` can't begin: an Alliance chain still binds them (declaring
    /// war on a direct ally ends that one Alliance first).
    pub fn declare_conflict(
        &self,
        state: &GameState,
        a: TeamId,
        t: TeamId,
        breach: bool,
    ) -> Option<String> {
        let cut = breach.then_some((a, t));
        side_without(&self.relations, a, cut).contains(&t).then(|| {
            format!(
                "You can't declare War on {} inside your Alliance: leave it first",
                // `t` can be an ally's ally the declarer hasn't met.
                empire_label_seen(state, self, &[a], t)
            )
        })
    }

    /// Why an Alliance between `a` and `b` is refused: it would make some empire fight beside a
    /// team it is at war with. `reader` is the team that reads the reason, which calls it "you";
    /// `None` for a report line that both sides read.
    pub fn alliance_conflict(
        &self,
        state: &GameState,
        a: TeamId,
        b: TeamId,
        reader: Option<TeamId>,
    ) -> Option<String> {
        let (sa, sb) = (self.side(a), self.side(b));
        sa.iter().find_map(|&x| {
            sb.iter().find(|&&y| self.at_war(x, y)).map(|&y| {
                // A team either side hasn't met stays unnamed (first-contact rule).
                let seen = |t| {
                    if reader == Some(t) {
                        "you".to_string()
                    } else {
                        empire_label_seen(state, self, &[a, b], t)
                    }
                };
                let first = seen(x);
                format!(
                    "{} {} at War with {}: end that War before this Alliance",
                    capitalized(&first),
                    if reader == Some(x) || plural_name(&first) {
                        "are"
                    } else {
                        "is"
                    },
                    seen(y)
                )
            })
        })
    }

    /// Why a set of new wars can't begin in planning turn `effective`: a team it would drag in
    /// holds a guaranteed peace with its new enemy.
    /// `viewers` are the teams that read the reason: a team one of them hasn't met stays unnamed.
    pub fn join_blocked(
        &self,
        state: &GameState,
        viewers: &[TeamId],
        effective: u32,
        wars: &[NewWar],
    ) -> Option<String> {
        wars.iter().find_map(|w| {
            let r = self.relation(w.team, w.enemy)?;
            (effective < r.guarantee_until).then(|| {
                format!(
                    "{} would join this War, but their Peace with {} holds through turn {}",
                    capitalized(&empire_label_seen(state, self, viewers, w.team)),
                    empire_label_seen(state, self, viewers, w.enemy),
                    r.guarantee_until - 1
                )
            })
        })
    }

    /// The betrayal that makes `against` refuse Alliance offers from `by` in planning turn
    /// `turn`, if any.
    pub fn refusal(&self, by: TeamId, against: TeamId, turn: u32) -> Option<&Betrayal> {
        self.betrayals
            .iter()
            .rev()
            .find(|b| b.by == by && b.against == against && turn < b.until)
    }
}

/// The team that waives the Alliance between `a` and `b` its upkeep this turn, if any: a team
/// either ally is at War with that is close to winning (`scoring::near_victory`). The lowest such
/// team id is named. Sam, 2026-11-22 (via the Fable review).
pub fn upkeep_waived_by(state: &GameState, a: TeamId, b: TeamId) -> Option<TeamId> {
    state.teams().into_iter().find(|&t| {
        t != a
            && t != b
            && (state.teams_at_war(a, t) || state.teams_at_war(b, t))
            && crate::scoring::near_victory(state, t)
    })
}

impl GameState {
    pub fn at_war(&self, a: PlayerId, b: PlayerId) -> bool {
        self.teams_at_war(self.team_of(a), self.team_of(b))
    }

    pub fn teams_at_war(&self, a: TeamId, b: TeamId) -> bool {
        if a == TeamId::BARBARIAN || b == TeamId::BARBARIAN {
            return a != b;
        }
        a != b
            && self.diplomacy.as_ref().is_none_or(|d| {
                d.relation(a, b)
                    .is_some_and(|r| r.state == RelationState::War)
            })
    }

    /// Whether the two empires' teams have Open Borders (deals, rules 61).
    pub fn borders_open(&self, a: PlayerId, b: PlayerId) -> bool {
        self.diplomacy
            .as_ref()
            .is_some_and(|d| d.borders_open(self.team_of(a), self.team_of(b)))
    }

    pub fn allied(&self, a: PlayerId, b: PlayerId) -> bool {
        self.diplomacy.as_ref().is_some_and(|d| {
            d.relation(self.team_of(a), self.team_of(b))
                .is_some_and(|r| r.state == RelationState::Alliance)
        })
    }

    /// Whether `mover`'s unit of `kind` may stand in land owned by `land_owner`: unowned land,
    /// its own team's, an enemy's (War), an ally's, an Open Borders partner's (deals), or land
    /// its faction crosses at Peace
    /// or the
    /// land of a Yam Relay Station's holder, which is open to every empire's units, military
    /// included (`goals::holds_open_road`). This is the single passage rule.
    pub fn passage_allowed(
        &self,
        mover: PlayerId,
        _kind: crate::UnitKind,
        land_owner: Option<PlayerId>,
    ) -> bool {
        land_owner.is_none_or(|o| {
            self.same_team(mover, o)
                || self.at_war(mover, o)
                || (!mover.is_barbarian()
                    && (self.allied(mover, o)
                        || self.borders_open(mover, o)
                        || crate::goals::holds_open_road(self, o)))
        })
    }

    pub fn shares_vision(&self, a: PlayerId, b: PlayerId) -> bool {
        self.same_team(a, b) || self.allied(a, b)
    }

    /// `passage_allowed` for an existing unit, wherever it stands.
    pub fn unit_in_open_land(&self, u: &crate::state::Unit) -> bool {
        self.passage_allowed(u.owner, u.kind, self.map.get(u.pos).and_then(|t| t.owner))
    }

    pub fn team_alive(&self, team: TeamId) -> bool {
        self.players.iter().any(|p| p.team == team && p.alive)
    }
}

pub fn is_diplomatic(order: &Order) -> bool {
    matches!(
        order,
        Order::DeclareWar { .. }
            | Order::ProposeTreaty { .. }
            | Order::ProposeSettlement { .. }
            | Order::RespondToProposal { .. }
            | Order::WithdrawProposal { .. }
            | Order::BreakTreaty { .. }
    )
}

/// Ordinary orders compete per counterparty. Each call gets its own answer,
/// even when several calls come from the same ally or concern the same war.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct OrderSlot {
    other: TeamId,
    call: Option<ProposalId>,
}

fn other_team(state: &GameState, team: TeamId, order: &Order) -> Result<TeamId, String> {
    order_slot(state, team, order).map(|slot| slot.other)
}

/// Never reveal whether a guessed private proposal ID exists for another pair.
fn order_slot(state: &GameState, team: TeamId, order: &Order) -> Result<OrderSlot, String> {
    let other = match order {
        Order::DeclareWar { against, .. } => *against,
        Order::BreakTreaty { with, .. } => *with,
        Order::ProposeTreaty { to, .. } | Order::ProposeSettlement { to, .. } => *to,
        Order::RespondToProposal { proposal, .. } | Order::WithdrawProposal { proposal } => {
            let d = state.diplomacy.as_ref();
            if let Some(call) = d
                .and_then(|d| d.call(*proposal))
                .filter(|c| c.team == team && matches!(order, Order::RespondToProposal { .. }))
            {
                return Ok(OrderSlot {
                    other: call.ally,
                    call: Some(call.id),
                });
            }
            let p = d
                .and_then(|d| {
                    d.proposals
                        .iter()
                        .find(|p| p.id == *proposal && d.required_teams(p).contains(&team))
                })
                .ok_or("No such proposal for your team")?;
            d.expect("found above").counterparty(p, team)
        }
        _ => return Err("Not a diplomatic order".into()),
    };
    Ok(OrderSlot { other, call: None })
}

/// The teams `team` is allied with.
pub fn allied_teams(state: &GameState, team: TeamId) -> Vec<TeamId> {
    state.diplomacy.as_ref().map_or_else(Vec::new, |d| {
        d.relations
            .iter()
            .filter(|r| r.state == RelationState::Alliance && (r.a == team || r.b == team))
            .map(|r| if r.a == team { r.b } else { r.a })
            .collect()
    })
}

/// The teams `order` puts `team` at War with by its own choice: the target of a declaration or
/// of an accepted call with the defenders who join it at once, or the enemies a new ally brings.
/// Automatic defence of an existing ally is nobody's order, so it never appears here.
fn chosen_enemies(
    state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    order: &Order,
) -> Vec<TeamId> {
    let alive = |t| state.team_alive(t);
    let war = |target, breach| {
        let (joins, _) = d.declare_wars(alive, team, target, breach);
        std::iter::once(target)
            .chain(joins.into_iter().map(|w| w.team))
            .collect()
    };
    let alliance = |a, b| {
        let (joins, _) = d.alliance_wars(alive, a, b);
        joins
            .into_iter()
            .filter(|w| w.team == team)
            .map(|w| w.enemy)
            .collect()
    };
    match order {
        Order::DeclareWar { against, breach } => war(*against, *breach),
        Order::ProposeTreaty {
            to,
            kind: TreatyKind::Alliance,
            ..
        } => alliance(team, *to),
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => {
            if let Some(call) = d.call(*proposal) {
                war(call.target, false)
            } else {
                d.proposals
                    .iter()
                    .find(|p| p.id == *proposal && p.kind == TreatyKind::Alliance)
                    .map_or_else(Vec::new, |p| alliance(p.from, p.to))
            }
        }
        _ => Vec::new(),
    }
}

/// The one check behind "you can't declare War while you have units in their territory": every
/// unit of `team`, civilians and teammates' units included, that stands in land of a team
/// `order` would put it at War with. It reads only the team's own units and the ground under
/// them, so its answer never tells the team anything it can't see.
pub fn units_inside(
    state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    order: &Order,
) -> Vec<crate::UnitId> {
    let enemies = chosen_enemies(state, d, team, order);
    if enemies.is_empty() {
        return Vec::new();
    }
    state
        .units
        .values()
        .filter(|u| {
            !u.owner.is_barbarian()
                && state.team_of(u.owner) == team
                && d.grown_over.get(&u.id) != Some(&u.pos)
                && land_team(state, u.pos).is_some_and(|t| enemies.contains(&t))
        })
        .map(|u| u.id)
        .collect()
}

fn land_team(state: &GameState, at: crate::Hex) -> Option<TeamId> {
    let owner = state.map.get(at)?.owner?;
    (!owner.is_barbarian()).then(|| state.team_of(owner))
}

/// The units of `player`'s team that hold up `order` (`units_inside`) and why, in the player's
/// words. None when no unit does.
fn held_up(
    state: &GameState,
    d: &DiplomacyState,
    player: PlayerId,
    order: &Order,
) -> Option<(Vec<crate::UnitId>, String)> {
    let team = state.team_of(player);
    let units = units_inside(state, d, team, order);
    let land = |id: &crate::UnitId| land_team(state, state.units[id].pos);
    let target = match order {
        Order::DeclareWar { against, .. } => Some(*against),
        Order::RespondToProposal { proposal, .. } => d.call(*proposal).map(|c| c.target),
        _ => None,
    };
    let act = match order {
        Order::DeclareWar { .. } => "declare War",
        _ if target.is_some() => "join this War",
        _ => "sign this Alliance",
    };
    // One land is named, the target's if any unit is in it, with whose units stand there.
    let first = land(units.first()?)?;
    let named = target
        .filter(|t| units.iter().any(|id| land(id) == Some(*t)))
        .unwrap_or(first);
    let owners = || {
        let there = units.iter().filter(|id| land(id) == Some(named));
        there.map(|id| state.units[id].owner)
    };
    let who = match (owners().any(|o| o == player), owners().any(|o| o != player)) {
        (true, true) => "you and your teammate have",
        (true, false) => "you have",
        _ => "your teammate has",
    };
    let reason = if target == Some(named) {
        format!("You can't {act} while {who} units in their territory")
    } else {
        let other = empire_label_seen(state, d, &[team], named);
        let why = if target.is_some() {
            "would defend them"
        } else {
            "would be your enemy"
        };
        format!(
            "You can't {act} while {who} units in {} territory: {other} {why}",
            possessive_of(&other)
        )
    };
    Some((units, reason))
}

/// Open land at `tile` is about to become `owner`'s: the units of other teams standing on it
/// didn't walk in (`DiplomacyState::grown_over`). Land that already has an owner is walked into.
pub(crate) fn grow_over(state: &mut GameState, tile: crate::Hex, owner: PlayerId) {
    if state.map.get(tile).is_none_or(|t| t.owner.is_some()) {
        return;
    }
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    for u in state.units.values().filter(|u| u.pos == tile) {
        if !u.owner.is_barbarian() && !state.same_team(u.owner, owner) {
            d.grown_over.insert(u.id, tile);
        }
    }
    state.diplomacy = Some(d);
}

/// End of turn: forget the units in `DiplomacyState::grown_over` that are gone or have moved, and
/// those whose land is no longer another team's.
pub(crate) fn prune_grown_over(state: &mut GameState) {
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    d.grown_over.retain(|id, at| {
        state.units.get(id).is_some_and(|u| {
            u.pos == *at && land_team(state, *at).is_some_and(|t| t != state.team_of(u.owner))
        })
    });
    state.diplomacy = Some(d);
}

pub fn check_order(state: &GameState, player: PlayerId, order: &Order) -> Result<(), String> {
    check_terms(state, player, order)?;
    match (state.diplomacy.as_ref()).and_then(|d| held_up(state, d, player, order)) {
        Some((_, reason)) => Err(reason),
        None => Ok(()),
    }
}

/// `check_order` without the units inside (`units_inside`): only what every empire may know.
fn check_terms(state: &GameState, player: PlayerId, order: &Order) -> Result<(), String> {
    let d = state
        .diplomacy
        .as_ref()
        .ok_or("Legacy game: permanent war")?;
    let team = state.team_of(player);
    let other = other_team(state, team, order)?;
    if other == team {
        return Err("Permanent teammates cannot negotiate or declare war".into());
    }
    if !state.team_alive(team) || !state.team_alive(other) {
        return Err("Both teams must survive to complete diplomacy".into());
    }
    let r = d.relation(team, other).ok_or("No such team")?;
    let effective = state.turn + 1;
    let alive = |t| state.team_alive(t);
    match order {
        Order::DeclareWar { breach, .. } => {
            if r.state == RelationState::War {
                return Err("Already at War".into());
            }
            check_guarantee(state.turn, r, state, other)?;
            if r.state == RelationState::Alliance {
                if !breach {
                    return Err(format!(
                        "You are allied with {}: leave the Alliance first, or betray it",
                        empire_label(state, other)
                    ));
                }
                afford(
                    state,
                    player,
                    leave_cost(r, effective),
                    "Breaking the Alliance",
                )?;
            }
            if let Some(reason) = d.declare_conflict(state, team, other, *breach) {
                return Err(reason);
            }
            let (wars, _) = d.declare_wars(alive, team, other, *breach);
            // Plain-Peace declarations are surprise wars: defensive allies join now, not
            // at the next boundary. The last protected resolution still belongs to Peace.
            let join_turn = if surprise_war(r, state.turn) {
                state.turn
            } else {
                effective
            };
            if let Some(reason) = d.join_blocked(state, &[team], join_turn, &wars) {
                return Err(reason);
            }
        }
        Order::BreakTreaty {
            agreement: Agreement::OpenBorders,
            ..
        } => {
            if !state.setup.deals {
                return Err(DEALS_OFF.into());
            }
            if !d.borders_open(team, other) {
                return Err("No Open Borders to end".into());
            }
        }
        Order::BreakTreaty { .. } => {
            if r.state != RelationState::Alliance {
                return Err("No Alliance to leave".into());
            }
            afford(
                state,
                player,
                leave_cost(r, effective),
                "Breaking the Alliance",
            )?;
        }
        Order::ProposeTreaty {
            kind,
            gold,
            gold_per_turn,
            food_per_turn,
            resources,
            ..
        } => {
            if (*gold != 0
                || *gold_per_turn != 0
                || *food_per_turn != 0
                || *kind == TreatyKind::OpenBorders
                || *kind == TreatyKind::Trade
                || !resources.is_empty())
                && !state.setup.deals
            {
                return Err(DEALS_OFF.into());
            }
            if (*gold != 0 || *gold_per_turn != 0)
                && (crate::data::no_gold_rules(
                    state.setup.rule_experiments.faction_rules_off,
                    state.player(player).faction,
                ) || state.players.iter().any(|q| {
                    q.team == other
                        && q.alive
                        && crate::data::no_gold_rules(
                            state.setup.rule_experiments.faction_rules_off,
                            q.faction,
                        )
                }))
            {
                return Err(crate::data::INCA_NO_GOLD_REASON.into());
            }
            if !(-MAX_DEAL_GOLD..=MAX_DEAL_GOLD).contains(gold) {
                return Err(format!("An offer can carry at most {MAX_DEAL_GOLD} Gold"));
            }
            if !(-MAX_DEAL_GPT..=MAX_DEAL_GPT).contains(gold_per_turn) {
                return Err(format!(
                    "An offer can carry at most {MAX_DEAL_GPT} Gold/turn"
                ));
            }
            if !(-MAX_DEAL_FOOD..=MAX_DEAL_FOOD).contains(food_per_turn) {
                return Err(format!(
                    "An offer can carry at most {MAX_DEAL_FOOD} Food/turn"
                ));
            }
            if *kind == TreatyKind::Trade
                && *food_per_turn == 0
                && *gold == 0
                && *gold_per_turn == 0
                && resources.is_empty()
            {
                return Err(
                    "A trade offer needs Gold, Gold a turn, Food or a strategic resource".into(),
                );
            }
            check_kind_in(d, r, *kind)?;
            if *kind == TreatyKind::Peace
                && crate::limited_wars::enabled(state)
                && (*gold != 0
                    || *gold_per_turn != 0
                    || *food_per_turn != 0
                    || !resources.is_empty())
                && !crate::limited_wars::occupations(state, team, other).is_empty()
            {
                return Err(SETTLE_CITIES_FIRST.into());
            }
            if *kind == TreatyKind::Peace && crate::limited_wars::last_turn(state, team, other) {
                return Err(crate::limited_wars::TOO_LATE.into());
            }
            if *gold > 0 {
                afford(state, player, *gold, "This offer")?;
            }
            if *gold_per_turn > 0 {
                afford_gpt(state, player, *gold_per_turn, "This offer")?;
            }
            if (*kind == TreatyKind::OpenBorders || *kind == TreatyKind::Trade)
                && !d.met(team, other)
            {
                return Err(NOT_MET.into());
            }
            if requires_route(*kind, *gold, *gold_per_turn, *food_per_turn, resources) {
                check_trade_route(state, player, other, *food_per_turn, resources, true, &[])?;
            }
            if *kind == TreatyKind::Alliance {
                check_alliance(d, state, team, other, state.turn, Some(team))?;
                if let Some(b) = d.refusal(team, other, effective) {
                    return Err(refusal_reason(state, b));
                }
            }
            // Their open offer to us is no bar: ours is a counter-offer and replaces it.
            if d.proposals.iter().any(|p| p.from == team && p.to == other) {
                return Err("You already have an open offer with them".into());
            }
        }
        Order::ProposeSettlement { cities, impose, .. } => {
            check_kind_in(d, r, TreatyKind::Peace)?;
            crate::limited_wars::check_settlement(state, player, other, cities)?;
            if *impose {
                let blocker = crate::limited_wars::impose_blocker(state, player, other, cities);
                // Nobody has to answer, so neither the last turn nor an open offer is a bar.
                return blocker.map_or(Ok(()), |reason| Err(reason.into()));
            }
            if crate::limited_wars::last_turn(state, team, other) {
                return Err(crate::limited_wars::TOO_LATE.into());
            }
            if d.proposals.iter().any(|p| p.from == team && p.to == other) {
                return Err("You already have an open offer with them".into());
            }
        }
        Order::RespondToProposal {
            proposal, accept, ..
        } if d.call(*proposal).is_some() => {
            let call = d.call(*proposal).expect("matched above");
            check_call_answer(state, d, team, call, *accept)?;
        }
        Order::RespondToProposal { proposal, .. } | Order::WithdrawProposal { proposal } => {
            let p = d
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .expect("checked above");
            if let Order::RespondToProposal {
                explanation: Some(e),
                ..
            } = order
                && (e.reasons.len() > 12 || e.reasons.iter().any(|r| r.len() > 160))
            {
                return Err("Diplomatic explanation is too long".into());
            }
            let withdraw = matches!(order, Order::WithdrawProposal { .. });
            if (withdraw && p.from != team) || (!withdraw && !d.awaiting(p).contains(&team)) {
                return Err("Your team cannot take that action on this proposal".into());
            }
            if state.turn < p.created_turn || state.turn > p.respond_by {
                return Err("Proposal is outside its response window".into());
            }
            let rp = d.relation(p.from, p.to).ok_or("No such team")?;
            if p.relation_version != rp.version {
                return Err("Proposal no longer matches the relationship".into());
            }
            check_kind_in(d, rp, p.kind)?;
            let accept = matches!(order, Order::RespondToProposal { accept: true, .. });
            if accept && let Some(reason) = crate::limited_wars::stale(state, p, &BTreeSet::new()) {
                return Err(reason);
            }
            if accept && p.kind == TreatyKind::Alliance {
                check_alliance(d, state, p.from, p.to, state.turn, Some(team))?;
            }
            if accept
                && (p.kind == TreatyKind::OpenBorders || p.kind == TreatyKind::Trade)
                && !d.met(p.from, p.to)
            {
                return Err(NOT_MET.into());
            }
            if accept && p.gold < 0 {
                afford(state, player, -p.gold, "Accepting this offer")?;
            }
            if accept && p.gold_per_turn < 0 {
                afford_gpt(state, player, -p.gold_per_turn, "Accepting this offer")?;
            }
            if accept && !p.resources.is_empty() {
                check_resource_terms_accept(state, player, p)?;
            }
            if accept
                && requires_route(
                    p.kind,
                    p.gold,
                    p.gold_per_turn,
                    p.food_per_turn,
                    &p.resources,
                )
            {
                let market = trade_market(state, p.from, p.to);
                if !crate::roads::commercial_connected_visible(&market, p.proposer, player, player)
                {
                    return Err(NO_TRADE_ROUTE.into());
                }
                if p.food_per_turn < 0
                    && available_food(&market, player, p.proposer, true, &[]) < -p.food_per_turn
                {
                    return Err("Insufficient connected Food surplus to accept this offer".into());
                }
            }
        }
        _ => return Err("Not a diplomatic order".into()),
    }
    Ok(())
}

/// Why the call can no longer be answered, as of planning turn `turn` (a call is void when a
/// team died, the Alliance or the war changed, or the team is already at war with the target).
fn call_void_reason(state: &GameState, d: &DiplomacyState, call: &WarCall) -> Option<String> {
    let label = |t| empire_label_seen(state, d, &[call.team], t);
    if ![call.team, call.ally, call.target]
        .into_iter()
        .all(|t| state.team_alive(t))
    {
        return Some("A team was eliminated".into());
    }
    if !d
        .relation(call.team, call.ally)
        .is_some_and(|r| r.state == RelationState::Alliance && r.version == call.alliance_version)
    {
        return Some(format!("The Alliance with {} ended", label(call.ally)));
    }
    if !d
        .relation(call.ally, call.target)
        .is_some_and(|r| r.state == RelationState::War && r.version == call.war_version)
    {
        return Some(format!(
            "{} War on {} ended",
            capitalized(&possessive_of(&label(call.ally))),
            label(call.target)
        ));
    }
    if d.at_war(call.team, call.target) {
        return Some(format!("Already at War with {}", label(call.target)));
    }
    None
}

/// Why `team` cannot join `call` in the checked turn: the war on its ally's enemy
/// would break any guaranteed Peace, or the target is also its ally (leave that Alliance first).
fn call_join_blocked(
    state: &GameState,
    d: &DiplomacyState,
    call: &WarCall,
    effective: u32,
) -> Option<String> {
    let label = |t| empire_label_seen(state, d, &[call.team], t);
    let r = d.relation(call.team, call.target)?;
    if d.side(call.team).contains(&call.target) {
        let target = label(call.target);
        return Some(format!(
            "{} {}: leave that Alliance first, or decline",
            capitalized(&target),
            if plural_name(&target) {
                "are also your allies"
            } else {
                "is also your ally"
            }
        ));
    }
    if effective < r.guarantee_until {
        return Some(format!(
            "Your Peace with {} holds through turn {}",
            label(call.target),
            r.guarantee_until - 1
        ));
    }
    let (wars, _) = d.declare_wars(|team| state.team_alive(team), call.team, call.target, false);
    d.join_blocked(state, &[call.team], effective, &wars)
}

/// A team's answer to a call to arms is valid: it is the team called, the window is open, the call
/// still stands, and a Join breaks no guaranteed Peace or Alliance.
fn check_call_answer(
    state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    call: &WarCall,
    accept: bool,
) -> Result<(), String> {
    if call.team != team {
        return Err("Your team cannot take that action on this call".into());
    }
    if state.turn < call.created_turn || state.turn > call.respond_by {
        return Err("The call to arms is outside its response window".into());
    }
    if let Some(reason) = call_void_reason(state, d, call) {
        return Err(reason);
    }
    if accept && let Some(reason) = call_join_blocked(state, d, call, state.turn) {
        return Err(reason);
    }
    Ok(())
}

/// The rules an Alliance between `a` and `b` must meet: they have met, nobody on one side is at
/// war with anybody on the other, and no team it would carry into a war holds a guaranteed
/// peace with the new enemy. `reader`: see `alliance_conflict`.
fn check_alliance(
    d: &DiplomacyState,
    state: &GameState,
    a: TeamId,
    b: TeamId,
    effective: u32,
    reader: Option<TeamId>,
) -> Result<(), String> {
    if !d.met(a, b) {
        return Err(NOT_MET.into());
    }
    if d.side(a).contains(&b) {
        return Err("You are already on the same side through an ally".into());
    }
    if let Some(reason) = d.alliance_conflict(state, a, b, reader) {
        return Err(reason);
    }
    let (wars, _) = d.alliance_wars(|t| state.team_alive(t), a, b);
    match d.join_blocked(state, &[a, b], effective, &wars) {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

pub fn validate_orders(state: &GameState, player: PlayerId, orders: &[Order]) -> Vec<OrderError> {
    let mut pledged = false;
    let mut errors: Vec<OrderError> = orders
        .iter()
        .enumerate()
        .filter_map(|(index, o)| match o {
            Order::Coalition { against, join } => {
                let result = if std::mem::replace(&mut pledged, true) {
                    Err("One coalition order per turn".to_string())
                } else {
                    pact::check_pledge(state, player, *against, *join)
                };
                result.err().map(|message| OrderError { index, message })
            }
            _ => None,
        })
        .collect();
    errors.extend(validate_treaty_orders(state, player, orders));
    errors.sort_by_key(|e| e.index);
    errors
}

fn validate_treaty_orders(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
) -> Vec<OrderError> {
    let mut seen = BTreeSet::new();
    let mut food_committed = Vec::new();
    let mut gpt_committed = 0_i32;
    let gpt_cap = available_gpt(state, player);
    let mut resource_committed: BTreeMap<crate::resources::Resource, i32> = BTreeMap::new();
    orders
        .iter()
        .enumerate()
        .filter(|(_, o)| is_diplomatic(o))
        .filter_map(|(index, o)| {
            let result = check_order(state, player, o).and_then(|()| {
                let slot = order_slot(state, state.team_of(player), o)?;
                if !seen.insert(slot) {
                    let message = if slot.call.is_some() {
                        "One answer per call to arms per turn"
                    } else {
                        "One diplomatic order per other team per turn"
                    };
                    return Err(message.into());
                }
                let out_gpt = match o {
                    Order::ProposeTreaty { gold_per_turn, .. } => (*gold_per_turn).max(0),
                    Order::RespondToProposal {
                        proposal,
                        accept: true,
                        ..
                    } => state
                        .diplomacy
                        .as_ref()
                        .and_then(|d| d.proposals.iter().find(|p| p.id == *proposal))
                        .map_or(0, |p| (-p.gold_per_turn).max(0)),
                    _ => 0,
                };
                if out_gpt > 0 {
                    let next_gpt = gpt_committed.saturating_add(out_gpt);
                    if next_gpt > gpt_cap {
                        return Err(format!(
                            "Your offers promise {next_gpt} Gold a turn; your income is only {gpt_cap}"
                        ));
                    }
                }
                let out_resources: Vec<(crate::resources::Resource, i32)> = match o {
                    Order::ProposeTreaty { to, resources, .. } => resources
                        .iter()
                        .filter(|t| t.amount > 0)
                        .map(|t| {
                            let credit = state
                                .players
                                .iter()
                                .filter(|q| q.team == *to && q.alive)
                                .map(|q| {
                                    crate::resources::renewal_credit(
                                        state,
                                        player,
                                        q.id,
                                        t.resource,
                                        Some(player),
                                    )
                                })
                                .max()
                                .unwrap_or(0);
                            (t.resource, (t.amount - credit).max(0))
                        })
                        .filter(|&(_, extra)| extra > 0)
                        .collect(),
                    Order::RespondToProposal {
                        proposal,
                        accept: true,
                        ..
                    } => state
                        .diplomacy
                        .as_ref()
                        .and_then(|d| d.proposals.iter().find(|p| p.id == *proposal))
                        .map(|p| {
                            p.resources
                                .iter()
                                .filter(|t| t.amount < 0)
                                .map(|t| {
                                    let credit = crate::resources::renewal_credit(
                                        state,
                                        player,
                                        p.proposer,
                                        t.resource,
                                        Some(player),
                                    );
                                    (t.resource, (-t.amount - credit).max(0))
                                })
                                .filter(|&(_, extra)| extra > 0)
                                .collect()
                        })
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                for &(res, amt) in &out_resources {
                    let cap = available_resource_for_new_deal(state, player, res);
                    let next_total = resource_committed
                        .get(&res)
                        .copied()
                        .unwrap_or(0)
                        .saturating_add(amt);
                    if next_total > cap {
                        return Err(format!(
                            "Your {} offers add up to {next_total}, more than your {cap} spare {}",
                            crate::resources::name(res),
                            crate::resources::name(res)
                        ));
                    }
                }
                match o {
                    Order::ProposeTreaty { to, food_per_turn, resources, .. } if *food_per_turn > 0 => {
                        let buyer = check_trade_route(
                            state, player, *to, *food_per_turn, resources, true, &food_committed,
                        )?;
                        food_committed.push((buyer, *food_per_turn));
                    }
                    Order::RespondToProposal { proposal, accept: true, .. } => {
                        if let Some(p) = state.diplomacy.as_ref().and_then(|d| {
                            d.proposals.iter().find(|p| p.id == *proposal && p.food_per_turn < 0)
                        }) {
                            // Only the actual proposer can receive the accepter's Food.
                            let market = trade_market(state, p.from, p.to);
                            let spare = available_food(
                                &market, player, p.proposer, true, &food_committed,
                            );
                            if spare < -p.food_per_turn {
                                return Err(
                                    "Insufficient connected Food surplus to accept this offer".into(),
                                );
                            }
                            food_committed.push((p.proposer, -p.food_per_turn));
                        }
                    }
                    _ => {}
                }
                if out_gpt > 0 {
                    gpt_committed = gpt_committed.saturating_add(out_gpt);
                }
                for (res, amt) in out_resources {
                    resource_committed
                        .entry(res)
                        .and_modify(|v| *v = v.saturating_add(amt))
                        .or_insert(amt);
                }
                Ok(())
            });
            result.err().map(|message| OrderError { index, message })
        })
        .collect()
}

/// Exact Gold costs and earliest boundary. `cost` is the one-off Gold payment from the ordering
/// empire (the cost of breaking an Alliance inside its protected window); `upkeep` is the Gold per turn each empire on both
/// teams pays while a signed Alliance lasts. `betrayal` marks orders that leave an Alliance
/// inside its protected window or declare war on an ally.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomaticAction {
    pub order: Order,
    pub effective_turn: u32,
    pub cost: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub upkeep: i32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub betrayal: bool,
    /// The wars this action starts besides the one it names: for an Alliance, every war either
    /// side brings the other into; for a declaration, the allies on both sides who join.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_wars: Vec<NewWar>,
    /// The calls to arms this action raises (calls-to-arms rules): for a declaration, the
    /// allies asked to join; for an Alliance, the wars either partner already fights as the
    /// aggressor, each asked of the other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<NewWar>,
    /// Peace: the other teams whose agreement the whole Peace still needs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_agree: Vec<TeamId>,
    pub blocked_reason: Option<String>,
}
fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// An order your team can't give until these units leave the land they stand in
/// (`units_inside`): your own and your teammates', never anyone else's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitsInside {
    pub order: Order,
    pub units: Vec<crate::UnitId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedDiplomaticOrder {
    pub player: PlayerId,
    pub order: Order,
}

/// Planning orders are supplied by the host, not saved in canonical state. Share only this
/// team's diplomacy, never military orders or another team's unannounced declaration.
pub fn with_pending<'a>(
    view: &mut crate::PlayerView,
    orders: impl Iterator<Item = (PlayerId, &'a [Order])>,
) {
    view.diplomacy.queued = orders
        .filter(|(p, _)| view.team_of(*p) == view.team)
        .flat_map(|(player, os)| {
            os.iter()
                .filter(|o| is_diplomatic(o))
                .map(move |order| QueuedDiplomaticOrder {
                    player,
                    order: order.clone(),
                })
        })
        .collect();
    view.diplomacy.queued.sort_by_key(|q| q.player);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyView {
    #[serde(default)]
    pub replies: Vec<DiplomaticReply>,
    #[serde(default)]
    pub coalition: Option<coalition::CoalitionView>,
    /// The coalition pact against the race leader (rules 97): standing, or open to start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pact: Option<pact::PactView>,
    /// Limited wars (Beta): conquest points, weariness and the cities each War could settle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limited: Option<crate::limited_wars::LimitedWarsView>,
    #[serde(default)]
    pub exploration: coalition::ExplorationView,
    /// Public: every betrayal still refusing Alliances, for every team's row.
    #[serde(default)]
    pub betrayals: Vec<Betrayal>,
    /// The teams an Alliance with this one would cost no upkeep this turn, each with the team close
    /// to winning that waives it (`upkeep_waived_by`). `DiplomaticAction::upkeep` stays the ordinary price.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upkeep_waivers: Vec<(TeamId, TeamId)>,
    pub queued: Vec<QueuedDiplomaticOrder>,
    pub legacy: bool,
    pub relations: Vec<Relation>,
    /// Every Alliance side of two or more teams (public, derived from `relations`).
    #[serde(default)]
    pub alliances: Vec<Vec<TeamId>>,
    pub proposals: Vec<PeaceProposal>,
    /// Calls to arms waiting for this team's answer.
    #[serde(default)]
    pub calls: Vec<WarCall>,
    /// The calls-to-arms rules apply (Alliances cost Gold; allies defend at once; an ally's own
    /// war is a call). False in older saves.
    pub superseded: Vec<SupersededOrder>,
    pub peace_cooldowns: Vec<PeaceCooldown>,
    /// Other teams this team has met (see `DiplomacyState::contacts`), ascending.
    #[serde(default)]
    pub met: Vec<TeamId>,
    /// Public: every team pair (lower id first) with Open Borders (deals, rules 61).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_borders: Vec<(TeamId, TeamId)>,
    /// Active Gold-per-turn obligations involving this team.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gpt_deals: Vec<ActiveGptDeal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub food_deals: Vec<ActiveFoodDeal>,
    /// Active strategic resource supply leases involving this team.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource_deals: Vec<ActiveResourceDeal>,
    /// Currently effective strategic resource lease deliveries involving `me`, as signed
    /// `(counterparty, resource, delta)` (`+delivered` for inbound imports, `-delivered` for
    /// outbound exports) — capped by supplier deposits and levies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effective_resource_transfers: Vec<(PlayerId, crate::resources::Resource, i32)>,
    /// Known road connections. For enemies this only describes trade bundled with a Peace.
    #[serde(default)]
    pub commercial_partners: Vec<PlayerId>,
    /// Partners in a running deal of the viewer's (goods, Gold a turn or Food) whom no open road
    /// reaches now, on the true map: the viewer is told that nothing passes, never why or where.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_partners: Vec<PlayerId>,
    /// Buyers whose Food from the viewer is fixed at `effective_food_transfers` this turn, because
    /// the viewer's known roads say another amount.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub food_sent_fixed: Vec<PlayerId>,
    /// The most Gold a turn that the check on an offer lets the viewer promise. It goes by known
    /// roads, so with a Gold deal running it can differ from income, and an offer keeps to the
    /// lower one. Sent whenever the viewer has such a deal, never by whether the two differ: that
    /// would say something about the partner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_gpt_cap: Option<i32>,
    /// Own uncommitted Food deliverable to each partner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exportable_food: Vec<(PlayerId, i32)>,
    /// Signed deliveries involving this empire, positive for imports.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effective_food_transfers: Vec<(PlayerId, i32)>,
    /// Public spare strategic resource supply per met living empire (mutually revealed resources
    /// only, populated when `GameSetup::deals` is on).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spare_supply: BTreeMap<PlayerId, BTreeMap<crate::resources::Resource, i32>>,
    /// Renewal-inclusive exportable spare per met supplier with an expiring lease (`turns_left <=
    /// LEASE_RENEWAL_WINDOW`) to `me`, for mutually revealed resources. Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renewable_import_spare: BTreeMap<PlayerId, BTreeMap<crate::resources::Resource, i32>>,
    /// Extra export capacity `me` unlocks specifically when renewing expiring leases to each met
    /// buyer (`turns_left <= LEASE_RENEWAL_WINDOW`). Omitted when empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub renewable_export_credit: BTreeMap<PlayerId, BTreeMap<crate::resources::Resource, i32>>,
    /// Deals are on in this game (`GameSetup::deals`): Gold, GPT and strategic resource leases in
    /// offers, gifts to met empires not at War, Open Borders and standalone Trade.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deals: bool,
    pub actions: Vec<DiplomaticAction>,
    /// The actions blocked only by your team's units in the wrong land, and those units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units_inside: Vec<UnitsInside>,
}

impl DiplomacyView {
    /// The side `team` fights on: itself and everyone it is allied with.
    pub fn side(&self, team: TeamId) -> BTreeSet<TeamId> {
        side_of(&self.relations, team)
    }

    /// Whom `team` is dealing with in proposal `p`.
    pub fn counterparty(&self, p: &PeaceProposal, team: TeamId) -> TeamId {
        if team == p.from { p.to } else { p.from }
    }
}

/// Lightweight diplomacy view for `ViewDetail::Map` and `tactical_view`: carries only the
/// relation state and open-borders set needed for war/alliance/border checks, skipping
/// proposals, diplomatic actions, coalition exploration, and deal/supply tables.
pub(crate) fn tactical_view(state: &GameState) -> DiplomacyView {
    let (legacy, relations, open_borders) = match &state.diplomacy {
        None => (true, Vec::new(), Vec::new()),
        Some(d) => (
            false,
            d.relations.clone(),
            d.open_borders.iter().copied().collect(),
        ),
    };
    DiplomacyView {
        replies: Vec::new(),
        coalition: None,
        pact: None,
        limited: None,
        exploration: coalition::ExplorationView {
            native_land: 0,
            borrowed_current: 0,
        },
        betrayals: Vec::new(),
        upkeep_waivers: Vec::new(),
        queued: Vec::new(),
        legacy,
        relations,
        alliances: Vec::new(),
        proposals: Vec::new(),
        calls: Vec::new(),
        superseded: Vec::new(),
        peace_cooldowns: Vec::new(),
        met: Vec::new(),
        open_borders,
        gpt_deals: Vec::new(),
        food_deals: Vec::new(),
        resource_deals: Vec::new(),
        effective_resource_transfers: Vec::new(),
        commercial_partners: Vec::new(),
        blocked_partners: Vec::new(),
        food_sent_fixed: Vec::new(),
        offer_gpt_cap: None,
        exportable_food: Vec::new(),
        effective_food_transfers: Vec::new(),
        spare_supply: BTreeMap::new(),
        renewable_import_spare: BTreeMap::new(),
        renewable_export_credit: BTreeMap::new(),
        deals: false,
        actions: Vec::new(),
        units_inside: Vec::new(),
    }
}

pub fn view(state: &GameState, me: PlayerId) -> DiplomacyView {
    view_detail(state, me, true)
}

/// Viewer-independent diplomacy facts for one fixed `GameState`, cached on `PublicView` so
/// building all seats' views computes coalition/pact targets, near-victory teams, resource
/// transfers, and exportable spare supply once per turn instead of per seat.
#[derive(Debug)]
pub(crate) struct PublicDiplomacy {
    coalition: Option<coalition::CoalitionView>,
    pact_target: Option<TeamId>,
    near_victory_teams: Vec<TeamId>,
    exportable_spare: BTreeMap<PlayerId, [i32; crate::resources::Resource::ALL.len()]>,
}

impl PublicDiplomacy {
    pub(crate) fn new(state: &GameState) -> Self {
        let Some(d) = &state.diplomacy else {
            return Self {
                coalition: None,
                pact_target: None,
                near_victory_teams: Vec::new(),
                exportable_spare: BTreeMap::new(),
            };
        };
        let coalition = coalition::from_state(state);
        let pact_target = if d.pact.is_none() {
            pact::pact_target(state)
        } else {
            None
        };
        let near_victory_teams = state
            .teams()
            .into_iter()
            .filter(|&t| crate::scoring::near_victory(state, t))
            .collect();
        let exportable_spare = if state.setup.deals && d.resource_deals.is_empty() {
            crate::resources::exportable_spare_all(state, &[])
        } else {
            BTreeMap::new()
        };
        Self {
            coalition,
            pact_target,
            near_victory_teams,
            exportable_spare,
        }
    }
}

/// Like [`view`], skipping `coalition::exploration` (a UI-only sight tally never read by AI
/// brains) when `full` is false (`view::ViewDetail::Decisions`).
pub(crate) fn view_detail(state: &GameState, me: PlayerId, full: bool) -> DiplomacyView {
    let carried = crate::deal_start::DealStart::carried(state, me);
    view_detail_with_public(state, &carried, me, full, None, None)
}

/// The partners the known roads reach, and the Food `me` can offer each of them.
fn food_offers(
    state: &GameState,
    d: &DiplomacyState,
    me: PlayerId,
    sight: &crate::roads::CommercialSight,
) -> (Vec<PlayerId>, Vec<(PlayerId, i32)>) {
    let team = state.team_of(me);
    let mut commercial_partners = Vec::new();
    let mut exportable_food = Vec::new();
    if state.setup.deals && state.cities_of(me).any(|c| state.map.is_road(c.pos)) {
        let mut base_batch: Option<crate::food::ExportBatch> = None;
        for q in state
            .players
            .iter()
            .filter(|q| q.alive && q.team != team && d.met(team, q.team))
        {
            if !state.cities_of(q.id).any(|c| state.map.is_road(c.pos)) {
                continue;
            }
            let market = trade_market(state, team, q.team);
            if crate::roads::commercial_connected_with_sight(&market, me, q.id, sight) {
                commercial_partners.push(q.id);
                let amt = match &market {
                    std::borrow::Cow::Borrowed(_) => {
                        let batch = base_batch.get_or_insert_with(|| {
                            let reservations = pending_food_reservations(state, me, sight);
                            crate::food::ExportBatch::new(state, me, Some(me), &reservations, sight)
                        });
                        batch.exportable_to(state, sight, q.id)
                    }
                    std::borrow::Cow::Owned(m) => {
                        let reservations = pending_food_reservations(m, me, sight);
                        crate::food::exportable_with_reservations_and_sight(
                            m,
                            me,
                            q.id,
                            Some(me),
                            &reservations,
                            sight,
                        )
                    }
                };
                debug_assert_eq!(
                    amt,
                    available_food(&market, me, q.id, true, &[]),
                    "cached exportable food"
                );
                exportable_food.push((q.id, amt));
            }
        }
    }
    (commercial_partners, exportable_food)
}

/// A seat's own delivered leases, positive for imports and negative for exports.
pub(crate) fn signed_leases(
    me: PlayerId,
    transfers: &[(PlayerId, PlayerId, crate::resources::Resource, i32, u32)],
) -> Vec<(PlayerId, crate::resources::Resource, i32)> {
    transfers
        .iter()
        .filter_map(|&(from, to, resource, delivered, _)| {
            if delivered <= 0 {
                None
            } else if to == me {
                Some((from, resource, delivered))
            } else if from == me {
                Some((to, resource, -delivered))
            } else {
                None
            }
        })
        .collect()
}

pub(crate) fn view_detail_with_public(
    given: &GameState,
    state: &GameState,
    me: PlayerId,
    full: bool,
    public: Option<&PublicDiplomacy>,
    visible: Option<&crate::bitset::BitSet>,
) -> DiplomacyView {
    let team = state.team_of(me);
    let Some(d) = &state.diplomacy else {
        return DiplomacyView {
            replies: Vec::new(),
            coalition: None,
            pact: None,
            limited: None,
            exploration: if full {
                coalition::exploration(state, me)
            } else {
                coalition::ExplorationView {
                    native_land: 0,
                    borrowed_current: 0,
                }
            },
            betrayals: Vec::new(),
            upkeep_waivers: Vec::new(),
            queued: Vec::new(),
            legacy: true,
            relations: Vec::new(),
            alliances: Vec::new(),
            proposals: Vec::new(),
            calls: Vec::new(),
            superseded: Vec::new(),
            peace_cooldowns: Vec::new(),
            met: Vec::new(),
            open_borders: Vec::new(),
            gpt_deals: Vec::new(),
            food_deals: Vec::new(),
            resource_deals: Vec::new(),
            effective_resource_transfers: Vec::new(),
            commercial_partners: Vec::new(),
            blocked_partners: Vec::new(),
            food_sent_fixed: Vec::new(),
            offer_gpt_cap: None,
            exportable_food: Vec::new(),
            effective_food_transfers: Vec::new(),
            spare_supply: BTreeMap::new(),
            renewable_import_spare: BTreeMap::new(),
            renewable_export_credit: BTreeMap::new(),
            deals: false,
            actions: Vec::new(),
            units_inside: Vec::new(),
        };
    };
    let proposals: Vec<_> = d
        .proposals
        .iter()
        .filter(|p| d.required_teams(p).contains(&team))
        .map(|p| PeaceProposal {
            needs: d.awaiting(p),
            required_teams: if p.kind == TreatyKind::Peace {
                d.required_teams(p).into_iter().collect()
            } else {
                Vec::new()
            },
            ..p.clone()
        })
        .collect();
    let mut orders = Vec::new();
    for other in state
        .teams()
        .into_iter()
        .filter(|t| *t != team && state.team_alive(*t))
    {
        orders.push(Order::DeclareWar {
            against: other,
            breach: false,
        });
        orders.push(Order::DeclareWar {
            against: other,
            breach: true,
        });
        orders.push(Order::BreakTreaty {
            with: other,
            agreement: Agreement::Security,
        });
        for kind in [TreatyKind::Peace, TreatyKind::Alliance] {
            orders.push(Order::ProposeTreaty {
                to: other,
                kind,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            });
        }
        // Deals: listed only in games with them, so other games' views are unchanged.
        if state.setup.deals {
            orders.push(Order::ProposeTreaty {
                to: other,
                kind: TreatyKind::OpenBorders,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            });
            orders.push(Order::BreakTreaty {
                with: other,
                agreement: Agreement::OpenBorders,
            });
        }
    }
    for p in &proposals {
        if p.needs.contains(&team) {
            for accept in [true, false] {
                orders.push(Order::RespondToProposal {
                    proposal: p.id,
                    accept,
                    explanation: None,
                });
            }
        } else if p.from == team {
            orders.push(Order::WithdrawProposal { proposal: p.id });
        }
    }
    let calls: Vec<WarCall> = d.calls.iter().filter(|c| c.team == team).cloned().collect();
    for c in &calls {
        for accept in [true, false] {
            orders.push(Order::RespondToProposal {
                proposal: c.id,
                accept,
                explanation: None,
            });
        }
    }
    let effective = state.turn + 1;
    let mut inside = Vec::new();
    let actions = orders
        .into_iter()
        .map(|order| {
            let effective_turn = match &order {
                Order::DeclareWar { against, .. } => {
                    d.relation(team, *against).map_or(effective, |r| {
                        if surprise_war(r, state.turn) {
                            state.turn
                        } else {
                            effective.max(r.guarantee_until)
                        }
                    })
                }
                Order::ProposeTreaty { .. } => state.turn + 2,
                _ => effective,
            };
            let blocked_reason = if state.finished {
                Some("The game has ended".into())
            } else if !state.player(me).alive {
                Some("Your empire has been eliminated".into())
            } else if let Err(reason) = check_terms(given, me, &order) {
                Some(reason)
            } else {
                (given.diplomacy.as_ref())
                    .and_then(|d| held_up(given, d, me, &order))
                    .map(|(units, reason)| {
                        let order = order.clone();
                        inside.push(UnitsInside { order, units });
                        reason
                    })
            };
            let cost = order_cost(state, d, team, &order, effective);
            let (new_wars, calls, also_agree) = action_effects(state, d, team, &order);
            let upkeep = signed_kind(d, &order)
                .upkeep_for_cities(crate::limited_wars::owned_cities(state, me).count());
            let betrayal = betrays_in(state, d, team, &order, effective);
            DiplomaticAction {
                order,
                effective_turn,
                cost,
                upkeep,
                betrayal,
                new_wars,
                calls,
                also_agree,
                blocked_reason,
            }
        })
        .collect();
    let upkeep_waivers = match public {
        Some(pub_dip) => state
            .teams()
            .into_iter()
            .filter(|&t| t != team && state.team_alive(t))
            .filter_map(|t| {
                let waiver = pub_dip.near_victory_teams.iter().copied().find(|&n| {
                    n != team && n != t && (state.teams_at_war(team, n) || state.teams_at_war(t, n))
                })?;
                Some((t, waiver))
            })
            .collect(),
        None => state
            .teams()
            .into_iter()
            .filter(|&t| t != team && state.team_alive(t))
            .filter_map(|t| Some((t, upkeep_waived_by(state, team, t)?)))
            .collect(),
    };
    // Once a lease exists, hidden blockers may affect its deliveries. Never
    // share authoritative transfer counts across different viewers.
    let transfers = crate::resources::effective_resource_transfers_visible(state, me);
    let carried = d.deal_start.is_some();
    let effective_resource_transfers = signed_leases(me, &transfers);
    let spare_from = |state: &GameState, transfers: &[_]| match public {
        Some(pub_dip) => {
            let visible_spare;
            let spare = if d.resource_deals.is_empty() {
                &pub_dip.exportable_spare
            } else {
                visible_spare = crate::resources::exportable_spare_all(state, transfers);
                &visible_spare
            };
            let viewer_techs = &state.player(me).techs;
            state
                .players
                .iter()
                .filter_map(|p| {
                    if !p.alive {
                        return None;
                    }
                    if p.team != team && !d.met(team, p.team) {
                        return None;
                    }
                    let counts = spare.get(&p.id)?;
                    let mut s = BTreeMap::new();
                    for r in crate::resources::Resource::STRATEGIC {
                        if crate::resources::known_to(state.setup.rule_experiments, r, viewer_techs)
                            && crate::resources::known_to(state.setup.rule_experiments, r, &p.techs)
                        {
                            s.insert(r, counts[r as usize]);
                        }
                    }
                    (!s.is_empty()).then_some((p.id, s))
                })
                .collect()
        }
        None => state
            .players
            .iter()
            .filter_map(|p| {
                let s = crate::resources::public_spare_supply(state, me, p.id);
                (!s.is_empty()).then_some((p.id, s))
            })
            .collect(),
    };
    let mut spare_supply = BTreeMap::new();
    let mut renewable_import_spare: BTreeMap<PlayerId, BTreeMap<crate::resources::Resource, i32>> =
        BTreeMap::new();
    let mut renewable_export_credit: BTreeMap<PlayerId, BTreeMap<crate::resources::Resource, i32>> =
        BTreeMap::new();
    if state.setup.deals {
        spare_supply = spare_from(state, &transfers);
        if carried {
            // An offer is checked by the known roads, and can't promise what isn't there.
            let known = crate::resources::effective_resource_transfers_visible(given, me);
            for (p, counts) in spare_from(given, &known) {
                for (r, most) in counts {
                    if let Some(n) = spare_supply.get_mut(&p).and_then(|s| s.get_mut(&r)) {
                        *n = most.min(*n);
                    }
                }
            }
        }
        let me_techs = &state.player(me).techs;
        for deal in &d.resource_deals {
            if deal.turns_left == 0
                || deal.turns_left > LEASE_RENEWAL_WINDOW
                || !d.contract_live(state, deal.from, deal.to, deal.turns_left)
            {
                continue;
            }
            if deal.to == me && deal.from != me {
                let s = state.player(deal.from);
                if (s.team == team || d.met(team, s.team))
                    && crate::resources::known_to(
                        state.setup.rule_experiments,
                        deal.resource,
                        me_techs,
                    )
                    && crate::resources::known_to(
                        state.setup.rule_experiments,
                        deal.resource,
                        &s.techs,
                    )
                {
                    let mut cap = crate::resources::renewable_exportable_spare(
                        state,
                        deal.from,
                        me,
                        deal.resource,
                        Some(me),
                    );
                    if carried {
                        cap = cap.min(crate::resources::renewable_exportable_spare(
                            given,
                            deal.from,
                            me,
                            deal.resource,
                            Some(me),
                        ));
                    }
                    renewable_import_spare
                        .entry(deal.from)
                        .or_default()
                        .insert(deal.resource, cap);
                }
            } else if deal.from == me && deal.to != me {
                let b = state.player(deal.to);
                if (b.team == team || d.met(team, b.team))
                    && crate::resources::known_to(
                        state.setup.rule_experiments,
                        deal.resource,
                        me_techs,
                    )
                    && crate::resources::known_to(
                        state.setup.rule_experiments,
                        deal.resource,
                        &b.techs,
                    )
                {
                    let mut credit = crate::resources::renewal_credit(
                        state,
                        me,
                        deal.to,
                        deal.resource,
                        Some(me),
                    );
                    if carried {
                        credit = credit.min(crate::resources::renewal_credit(
                            given,
                            me,
                            deal.to,
                            deal.resource,
                            Some(me),
                        ));
                    }
                    if credit > 0 {
                        renewable_export_credit
                            .entry(deal.to)
                            .or_default()
                            .insert(deal.resource, credit);
                    }
                }
            }
        }
    }
    let shared_sight = ((state.setup.deals
        && state.cities_of(me).any(|c| state.map.is_road(c.pos)))
        || !d.food_deals.is_empty())
    .then(|| match visible {
        Some(vis) => crate::roads::CommercialSight::with_visible(state, me, vis.clone()),
        None => crate::roads::CommercialSight::new(state, Some(me)),
    });
    let (commercial_partners, mut exportable_food) = shared_sight
        .as_ref()
        .map(|sight| food_offers(given, d, me, sight))
        .unwrap_or_default();
    if carried && let Some(sight) = &shared_sight {
        for (q, most) in food_offers(state, d, me, sight).1 {
            for offer in exportable_food.iter_mut().filter(|o| o.0 == q) {
                offer.1 = offer.1.min(most);
            }
        }
    }
    let effective_food_transfers = if d.food_deals.is_empty() {
        Vec::new()
    } else {
        let transfers = match &shared_sight {
            Some(sight) => crate::food::effective_food_transfers_with_sight(state, me, sight),
            None => crate::food::effective_food_transfers_visible(state, me),
        };
        transfers
            .into_iter()
            .filter_map(|(from, to, amount)| {
                if amount <= 0 {
                    None
                } else if from == me {
                    Some((to, -amount))
                } else if to == me {
                    Some((from, amount))
                } else {
                    None
                }
            })
            .collect()
    };
    DiplomacyView {
        replies: d
            .replies
            .iter()
            .filter(|r| r.proposal.from == team || r.proposal.to == team)
            .cloned()
            .collect(),
        coalition: match public {
            Some(pub_dip) => pub_dip.coalition.clone(),
            None => coalition::from_state(state),
        },
        pact: pact::view_with_target(state, d, me, public.map(|p| p.pact_target)),
        limited: crate::limited_wars::view(state, me),
        exploration: if full {
            coalition::exploration(state, me)
        } else {
            coalition::ExplorationView {
                native_land: 0,
                borrowed_current: 0,
            }
        },
        betrayals: d
            .betrayals
            .iter()
            .filter(|b| effective < b.until)
            .cloned()
            .collect(),
        upkeep_waivers,
        queued: Vec::new(),
        legacy: false,
        relations: d.relations.clone(),
        alliances: alliance_sides(&d.relations),
        proposals,
        calls,
        superseded: d
            .superseded
            .iter()
            .filter(|s| s.team == team)
            .cloned()
            .collect(),
        peace_cooldowns: d
            .peace_cooldowns
            .iter()
            .filter(|c| c.from == team || c.to == team)
            .cloned()
            .collect(),
        met: state
            .teams()
            .into_iter()
            .filter(|t| *t != team && d.met(team, *t))
            .collect(),
        open_borders: d.open_borders.iter().copied().collect(),
        gpt_deals: d
            .gpt_deals
            .iter()
            .filter(|g| state.team_of(g.from) == team || state.team_of(g.to) == team)
            .cloned()
            .collect(),
        commercial_partners,
        blocked_partners: blocked_partners(state, d, me),
        food_sent_fixed: crate::deal_start::DealStart::of(state, Some(me))
            .map_or_else(Vec::new, |s| s.food_sent_fixed()),
        offer_gpt_cap: (d.gpt_deals.iter())
            .any(|g| g.turns_left > 0 && (g.from == me || g.to == me))
            .then(|| available_gpt(given, me)),
        exportable_food,
        effective_food_transfers,
        food_deals: d
            .food_deals
            .iter()
            .filter(|g| state.team_of(g.from) == team || state.team_of(g.to) == team)
            .cloned()
            .collect(),
        resource_deals: d
            .resource_deals
            .iter()
            .filter(|r| state.team_of(r.from) == team || state.team_of(r.to) == team)
            .cloned()
            .collect(),
        effective_resource_transfers,
        spare_supply,
        renewable_import_spare,
        renewable_export_credit,
        deals: state.setup.deals,
        actions,
        units_inside: inside,
    }
}

/// What an action brings besides its own effect: the wars it starts (`DiplomaticAction::new_wars`),
/// the calls to arms it raises (`DiplomaticAction::calls`) and, for a Peace, the other teams that
/// still have to agree.
fn action_effects(
    state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    order: &Order,
) -> (Vec<NewWar>, Vec<NewWar>, Vec<TeamId>) {
    let alive = |t| state.team_alive(t);
    match order {
        Order::DeclareWar { against, breach } => {
            let (joins, calls) = d.declare_wars(alive, team, *against, *breach);
            (joins, calls, Vec::new())
        }
        Order::ProposeTreaty {
            to,
            kind: TreatyKind::Alliance,
            ..
        } => {
            let (joins, calls) = d.alliance_wars(alive, team, *to);
            (joins, calls, Vec::new())
        }
        Order::ProposeTreaty {
            to,
            kind: TreatyKind::Peace,
            ..
        } => (
            Vec::new(),
            Vec::new(),
            d.peace_parties(team, *to)
                .into_iter()
                .filter(|t| *t != team && *t != *to && alive(*t))
                .collect(),
        ),
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => {
            if let Some(call) = d.call(*proposal) {
                let (joins, _) = d.declare_wars(alive, team, call.target, false);
                return (joins, Vec::new(), Vec::new());
            }
            d.proposals.iter().find(|p| p.id == *proposal).map_or(
                (Vec::new(), Vec::new(), Vec::new()),
                |p| match p.kind {
                    TreatyKind::Alliance => {
                        let (joins, calls) = d.alliance_wars(alive, p.from, p.to);
                        (joins, calls, Vec::new())
                    }
                    TreatyKind::Peace => (
                        Vec::new(),
                        Vec::new(),
                        d.awaiting(p)
                            .into_iter()
                            .filter(|t| *t != team && alive(*t))
                            .collect(),
                    ),
                    TreatyKind::OpenBorders | TreatyKind::Trade => {
                        (Vec::new(), Vec::new(), Vec::new())
                    }
                },
            )
        }
        _ => (Vec::new(), Vec::new(), Vec::new()),
    }
}

/// Surprise war (G20, Civ 6): a declaration against a team at plain Peace (past any guaranteed
/// Peace turns) takes effect in the turn it is ordered. War on an ally takes effect next turn.
pub fn surprise_war(r: &Relation, turn: u32) -> bool {
    r.state == RelationState::Peace && turn >= r.guarantee_until
}

/// Whether `order` takes `team`'s one ordinary order to `other` this turn (an ally's call has a
/// slot of its own).
fn ordinary_order_to(state: &GameState, team: TeamId, other: TeamId, order: &Order) -> bool {
    is_diplomatic(order)
        && order_slot(state, team, order).is_ok_and(|s| s.other == other && s.call.is_none())
}

/// The ordinary order that will count for `team` toward `other`, as `chosen_orders` picks it.
fn chosen_order_to<'a>(
    state: &GameState,
    orders: &BTreeMap<PlayerId, &'a [Order]>,
    team: TeamId,
    other: TeamId,
) -> Option<(PlayerId, &'a Order)> {
    (orders.iter())
        .filter(|(p, _)| state.team_of(**p) == team)
        .flat_map(|(p, os)| os.iter().map(|o| (*p, o)))
        .find(|(_, o)| ordinary_order_to(state, team, other, o))
}

/// The winning diplomatic order for each team and slot, as `resolve_boundary` picks
/// it: lower PlayerId first, then submission order.
fn chosen_orders(
    state: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
) -> BTreeMap<(TeamId, OrderSlot), (PlayerId, Order)> {
    let mut chosen = BTreeMap::new();
    for (&player, os) in orders {
        let team = state.team_of(player);
        for order in os.iter().filter(|o| is_diplomatic(o)) {
            if let Ok(slot) = order_slot(state, team, order) {
                chosen
                    .entry((team, slot))
                    .or_insert_with(|| (player, order.clone()));
            }
        }
    }
    chosen
}

/// Start of resolution, before ranged fire and movement: every valid surprise declaration
/// (`surprise_war`) begins War now, so attacks in the same order lists resolve this turn.
/// Returns the pairs now at War; the boundary skips their declarations.
pub fn declare_surprise_wars(
    state: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    events: &mut Vec<Event>,
) -> BTreeSet<(TeamId, TeamId)> {
    let mut declarations: BTreeMap<(TeamId, TeamId), Vec<TeamId>> = BTreeMap::new();
    let Some(d) = state.diplomacy.as_ref() else {
        return BTreeSet::new();
    };
    if state.finished {
        return BTreeSet::new();
    }
    for ((team, OrderSlot { other, .. }), (player, order)) in chosen_orders(state, orders) {
        if matches!(order, Order::DeclareWar { .. })
            && check_order(state, player, &order).is_ok()
            && d.relation(team, other)
                .is_some_and(|r| surprise_war(r, state.turn))
        {
            declarations
                .entry(pair(team, other))
                .or_default()
                .push(team);
        }
    }
    let turn = state.turn;
    let mut d = state.diplomacy.take().expect("checked above");
    for (&(a, b), declarers) in &mut declarations {
        declarers.sort();
        declarers.dedup();
        d.next_war_id += 1;
        d.meet(a, b);
        let r = d
            .relations
            .iter_mut()
            .find(|r| r.between(a, b))
            .expect("validated pair");
        r.state = RelationState::War;
        r.effective_turn = turn;
        r.guarantee_until = 0;
        r.version += 1;
        r.war_id = Some(d.next_war_id);
        r.declarers = declarers.clone();
        events.push(Event::WarDeclared {
            relation: r.clone(),
        });
    }
    for (&(a, b), declarers) in &declarations {
        for &declarer in declarers {
            let victim = if declarer == a { b } else { a };
            record_gpt_war_betrayal(&mut d, state, declarer, victim, turn, events);
            start_war_effects(
                &mut d,
                state,
                turn,
                turn + 1,
                declarer,
                victim,
                true,
                events,
            );
        }
    }
    end_warring_alliances(&mut d, state, turn, events);
    close_lapsed_borders(&mut d, state, turn, events);
    cancel_lapsed_gpt_deals_in(&mut d, state);
    cancel_lapsed_resource_deals_in(&mut d, state);
    state.diplomacy = Some(d);
    declarations.into_keys().collect()
}

/// Put `x` and `y` at War in war `war_id`, begun by `declarers`.
fn set_war(
    d: &mut DiplomacyState,
    x: TeamId,
    y: TeamId,
    turn: u32,
    war_id: Option<u32>,
    declarers: Vec<TeamId>,
) -> Option<Relation> {
    d.meet(x, y);
    let r = d.relations.iter_mut().find(|r| r.between(x, y))?;
    r.security = None;
    r.state = RelationState::War;
    r.effective_turn = turn;
    r.guarantee_until = 0;
    r.version += 1;
    r.war_id = war_id;
    r.declarers = declarers;
    Some(r.clone())
}

/// Calls-to-arms rules: a war has begun between `aggressor` and `victim` in turn `turn`. The
/// victim's allies are at War with the aggressor at once, in the same war. With `with_calls`, the
/// aggressor's allies get a call to arms against the victim (`created_turn` is the planning turn
/// they first see it in); a team that joins by answering a call raises none of its own.
#[allow(clippy::too_many_arguments)]
fn start_war_effects(
    d: &mut DiplomacyState,
    state: &GameState,
    turn: u32,
    created_turn: u32,
    aggressor: TeamId,
    victim: TeamId,
    with_calls: bool,
    events: &mut Vec<Event>,
) {
    let (joins, calls) = d.declare_wars(|t| state.team_alive(t), aggressor, victim, false);
    let Some(war_id) = d.relation(aggressor, victim).and_then(|r| r.war_id) else {
        return;
    };
    for NewWar { team, enemy } in joins {
        if let Some(relation) = set_war(d, team, enemy, turn, Some(war_id), vec![aggressor]) {
            events.push(Event::WarJoined {
                relation,
                team,
                ally: victim,
            });
        }
    }
    if with_calls {
        for NewWar { team, enemy } in calls {
            raise_call(d, team, aggressor, enemy, created_turn, events);
        }
    }
}

/// Ask `team` to join `ally`'s war on `target`, unless that call is already open.
fn raise_call(
    d: &mut DiplomacyState,
    team: TeamId,
    ally: TeamId,
    target: TeamId,
    created_turn: u32,
    events: &mut Vec<Event>,
) {
    if d.calls
        .iter()
        .any(|c| (c.team, c.ally, c.target) == (team, ally, target))
    {
        return;
    }
    let (Some(alliance), Some(war)) = (d.relation(team, ally), d.relation(ally, target)) else {
        return;
    };
    let (alliance_version, war_version) = (alliance.version, war.version);
    d.next_proposal_id += 1;
    let call = WarCall {
        id: ProposalId(d.next_proposal_id),
        team,
        ally,
        target,
        created_turn,
        respond_by: created_turn + CALL_WINDOW_TURNS - 1,
        alliance_version,
        war_version,
    };
    events.push(Event::CallToArms { call: call.clone() });
    d.calls.push(call);
}

/// Calls-to-arms rules: an Alliance between `a` and `b` was just signed. Each partner's wars
/// where the other defends bring the new ally in at once; the wars the partner declared or joined
/// become calls.
fn alliance_effects(
    d: &mut DiplomacyState,
    state: &GameState,
    turn: u32,
    a: TeamId,
    b: TeamId,
    events: &mut Vec<Event>,
) {
    let (joins, calls) = d.alliance_wars(|t| state.team_alive(t), a, b);
    for NewWar { team, enemy } in joins {
        let partner = if team == a { b } else { a };
        let Some(src) = d.relation(partner, enemy).cloned() else {
            continue;
        };
        if let Some(relation) = set_war(d, team, enemy, turn, src.war_id, src.declarers) {
            events.push(Event::WarJoined {
                relation,
                team,
                ally: partner,
            });
        }
    }
    for NewWar { team, enemy } in calls {
        let partner = if team == a { b } else { a };
        raise_call(d, team, partner, enemy, turn, events);
    }
}

/// A side whose members are at war with each other cannot stand: its Alliances end (only saves
/// and simultaneous orders the checks could not see get here).
fn end_warring_alliances(
    d: &mut DiplomacyState,
    state: &GameState,
    turn: u32,
    events: &mut Vec<Event>,
) {
    for side in alliance_sides(&d.relations) {
        let members: Vec<TeamId> = side.into_iter().filter(|t| state.team_alive(*t)).collect();
        if !members
            .iter()
            .any(|x| members.iter().any(|y| x < y && d.at_war(*x, *y)))
        {
            continue;
        }
        for r in d.relations.iter_mut().filter(|r| {
            r.state == RelationState::Alliance && members.contains(&r.a) && members.contains(&r.b)
        }) {
            if let Some(t) = r.security.take() {
                events.push(Event::TreatyEnded {
                    treaty_id: t.id,
                    a: r.a,
                    b: r.b,
                    effective_turn: turn,
                    reason: "Its members went to war with each other".into(),
                });
            }
            r.state = RelationState::Peace;
            r.effective_turn = turn;
            // Ending an Alliance cannot erase a still-running Peace truce.
            r.version += 1;
        }
    }
}

/// End only the named pair's war, with its own ten-turn guarantee.
fn make_peace(d: &mut DiplomacyState, a: TeamId, b: TeamId, turn: u32) -> Vec<Relation> {
    let mut changed = Vec::new();
    for r in d
        .relations
        .iter_mut()
        .filter(|r| r.between(a, b) && r.state == RelationState::War)
    {
        r.state = RelationState::Peace;
        r.security = None;
        r.effective_turn = turn;
        r.guarantee_until = turn + PEACE_TRUCE_TURNS;
        r.version += 1;
        r.war_id = None;
        r.declarers.clear();
        changed.push(r.clone());
    }
    if !changed.is_empty() {
        d.meet(a, b);
    }
    changed
}

/// Limited wars: a War nobody settled ends by itself. The caller moves the cities.
pub(crate) fn end_weary_war(
    d: &mut DiplomacyState,
    after: &mut GameState,
    a: TeamId,
    b: TeamId,
    turn: u32,
    events: &mut Vec<Event>,
) {
    for relation in make_peace(d, a, b, turn) {
        clear_breaches(after, a, b);
        events.push(Event::PeaceEstablished { relation });
    }
    for p in std::mem::take(&mut d.proposals) {
        if pair(p.from, p.to) == pair(a, b) {
            events.push(Event::ProposalInvalidated {
                proposal: proposal_for_event(d, p),
                effective_turn: turn,
                reason: "The War ended".into(),
            });
        } else {
            d.proposals.push(p);
        }
    }
}

/// Peace between two teams heals the breaches each made in the other's Walls.
fn clear_breaches(after: &mut GameState, ta: TeamId, tb: TeamId) {
    let teams: Vec<(PlayerId, TeamId)> = after.players.iter().map(|x| (x.id, x.team)).collect();
    let team_of = |p: PlayerId| {
        teams
            .iter()
            .find(|(id, _)| *id == p)
            .map_or(TeamId::BARBARIAN, |(_, t)| *t)
    };
    let clear: Vec<crate::types::CityId> = after
        .cities
        .values()
        .filter(|c| {
            c.walls_breached_by.is_some_and(|by| {
                let (o, b) = (team_of(c.owner), team_of(by));
                (o == ta && b == tb) || (o == tb && b == ta)
            })
        })
        .map(|c| c.id)
        .collect();
    for id in clear {
        if let Some(c) = after.cities.get_mut(&id) {
            c.walls_breached_by = None;
        }
    }
    for pl in &mut after.players {
        for mem in pl.tile_memory.iter_mut().flatten() {
            if let Some(cm) = mem.city.as_mut()
                && cm.walls_breached_by.is_some_and(|by| {
                    let (o, b) = (team_of(cm.owner), team_of(by));
                    (o == ta && b == tb) || (o == tb && b == ta)
                })
            {
                cm.walls_breached_by = None;
            }
        }
    }
}

/// Attach the core's current treaty parties to a report event, without storing a derived list
/// in the save. For Peace this lets every participant see who the offer would have bound.
fn proposal_for_event(d: &DiplomacyState, mut p: PeaceProposal) -> PeaceProposal {
    if p.kind == TreatyKind::Peace {
        p.required_teams = d.required_teams(&p).into_iter().collect();
    }
    p
}

/// Called with the untouched planning state and the fully scored resolution state. Neither
/// validation nor teammate priority depends on military outcomes; survival is rechecked here.
/// Compute which team pairs will be at War after `resolve_boundary` runs on `(before, after, orders)`,
/// without mutating `after` or emitting events. Used by `buy_city::settle_orders` so city purchases
/// honor the exact authoritative diplomacy result (including `DeclareWar`, accepted Call to Arms via
/// `RespondToProposal`, and superseded declarations) while `scoring` still precedes `resolve_boundary`.
pub fn boundary_war_pairs(
    before: &GameState,
    after: &GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
) -> BTreeSet<(TeamId, TeamId)> {
    if after.diplomacy.is_none() {
        return BTreeSet::new();
    }
    let mut probe = after.clone();
    resolve_boundary(before, &mut probe, orders, None, &mut Vec::new());
    probe
        .diplomacy
        .map(|d| {
            d.relations
                .into_iter()
                .filter(|r| r.state == RelationState::War)
                .map(|r| pair(r.a, r.b))
                .collect()
        })
        .unwrap_or_default()
}

pub fn resolve_boundary(
    before: &GameState,
    after: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    pre_sale: Option<&GameState>,
    events: &mut Vec<Event>,
) {
    let Some(d) = after.diplomacy.as_ref() else {
        return;
    };
    // A paid Alliance can cause a war that cuts its own road or a road required
    // by an earlier Peace. Only these coupled acceptances need a checkpoint.
    let accepting_bundle = d.proposals.iter().filter(|p| bundled_trade(p)).any(|p| {
        orders.values().flat_map(|os| os.iter()).any(|o| {
            matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == p.id)
        })
    });
    let checkpoint = accepting_bundle.then(|| after.clone());
    let start = events.len();
    let mut blocked = BTreeMap::new();
    while let Some((id, reason)) =
        resolve_boundary_pass(before, after, orders, pre_sale, events, &blocked)
    {
        // Reject one more indivisible bundle on each retry. Roll back *all*
        // consequences, including payments, calls, treaty IDs and report events.
        assert!(blocked.insert(id, reason).is_none());
        after.clone_from(checkpoint.as_ref().expect("accepted commercial treaty"));
        events.truncate(start);
    }
}

fn bundled_trade(p: &PeaceProposal) -> bool {
    matches!(p.kind, TreatyKind::Alliance | TreatyKind::Peace)
        && requires_route(
            p.kind,
            p.gold,
            p.gold_per_turn,
            p.food_per_turn,
            &p.resources,
        )
}

struct Bundle {
    id: ProposalId,
    proposer: PlayerId,
    accepter: PlayerId,
    food: Option<ActiveFoodDeal>,
    prior_sales: usize,
}

fn resolve_boundary_pass(
    before: &GameState,
    after: &mut GameState,
    orders: &BTreeMap<PlayerId, &[Order]>,
    pre_sale: Option<&GameState>,
    events: &mut Vec<Event>,
    blocked: &BTreeMap<ProposalId, &'static str>,
) -> Option<(ProposalId, &'static str)> {
    let mut funding = pre_sale.cloned();
    let mut d = after.diplomacy.take()?;
    let mut bundles: Vec<Bundle> = Vec::new();
    // Existing strategic resource leases supplied this turn; decrement before new deals are added.
    for deal in &mut d.resource_deals {
        deal.turns_left = deal.turns_left.saturating_sub(1);
    }
    d.resource_deals.retain(|deal| deal.turns_left > 0);
    for deal in &mut d.food_deals {
        deal.turns_left = deal.turns_left.saturating_sub(1);
    }
    d.food_deals.retain(|deal| deal.turns_left > 0);
    d.superseded.clear();
    let effective_turn = before.turn + 1;
    let mut chosen: BTreeMap<(TeamId, OrderSlot), (PlayerId, Order)> = BTreeMap::new();
    for (&player, os) in orders {
        let team = before.team_of(player);
        for order in os.iter().filter(|o| is_diplomatic(o)) {
            let slot = match order_slot(before, team, order) {
                Ok(slot) => slot,
                Err(reason) => {
                    events.push(Event::OrderFailed { player, reason });
                    continue;
                }
            };
            if let Some((winner, winner_order)) = chosen.get(&(team, slot)) {
                let s = SupersededOrder {
                    team,
                    player,
                    order: order.clone(),
                    winner: *winner,
                    winner_order: winner_order.clone(),
                    reported_turn: effective_turn,
                };
                events.push(Event::OrderSuperseded {
                    decision: s.clone(),
                });
                d.superseded.push(s);
            } else {
                chosen.insert((team, slot), (player, order.clone()));
            }
        }
    }
    let mut valid = Vec::new();
    for ((team, OrderSlot { other, .. }), (player, order)) in chosen {
        let result = check_order(before, player, &order).and_then(|()| {
            if after.finished {
                Err("The game ended before diplomacy could activate".into())
            } else if !after.team_alive(team) || !after.team_alive(other) {
                Err("A team was eliminated before diplomacy could activate".into())
            } else {
                Ok(())
            }
        });
        match result {
            Ok(()) => valid.push((player, team, other, order)),
            Err(reason) => events.push(Event::OrderFailed { player, reason }),
        }
    }
    end_dead_alliances(&mut d, after, effective_turn, events);
    // Peace and call responses precede Alliances. Only then can commercial
    // replies see the final wars, including automatic defensive joins.
    let sort_key = |(player, _, _, o): &(PlayerId, TeamId, TeamId, Order)| match o {
        Order::WithdrawProposal { proposal }
        | Order::RespondToProposal {
            proposal,
            accept: false,
            ..
        } => (0, proposal.0, *player),
        Order::DeclareWar { .. } | Order::BreakTreaty { .. } => (1, 0, *player),
        // Before any Peace that needs a signature.
        Order::ProposeSettlement { impose: true, .. } => (2, 0, *player),
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => {
            let phase = match d
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map(|p| p.kind)
            {
                Some(TreatyKind::Alliance) => 3,
                Some(TreatyKind::Trade | TreatyKind::OpenBorders) => 4,
                _ => 2,
            };
            (phase, proposal.0, *player)
        }
        _ => (5, 0, *player),
    };
    valid.sort_by_key(sort_key);
    // A same-turn withdrawal can erase a proposal's kind. Freeze the split
    // while all the proposals used to sort these orders still exist.
    let commerce = valid.split_off(valid.partition_point(|entry| sort_key(entry).0 < 4));
    // Close proposals before deciding which peace acceptances can veto a call.
    let closing = valid.partition_point(|(_, _, _, order)| {
        matches!(
            order,
            Order::WithdrawProposal { .. } | Order::RespondToProposal { accept: false, .. }
        )
    });
    for (player, _, _, order) in valid.drain(..closing) {
        let proposal = match &order {
            Order::WithdrawProposal { proposal } | Order::RespondToProposal { proposal, .. } => {
                *proposal
            }
            _ => unreachable!("closing proposals sorted first"),
        };
        if let Some(i) = d
            .calls
            .iter()
            .position(|c| c.id == proposal)
            .filter(|_| matches!(order, Order::RespondToProposal { .. }))
        {
            let call = d.calls.remove(i);
            events.push(Event::CallAnswered {
                call,
                joined: false,
                effective_turn,
            });
        } else if let Some(i) = d.proposals.iter().position(|p| p.id == proposal) {
            let mut p = d.proposals.remove(i);
            if let Order::RespondToProposal { explanation, .. } = &order {
                p.explanation = explanation.clone();
            }
            if matches!(order, Order::WithdrawProposal { .. }) {
                events.push(Event::ProposalWithdrawn {
                    proposal: proposal_for_event(&d, p),
                    effective_turn,
                });
            } else if let Some(reason) = crate::limited_wars::stale(after, &p, &BTreeSet::new()) {
                // The map moved under it this turn: it lapses, which is no refusal.
                events.push(Event::ProposalInvalidated {
                    proposal: proposal_for_event(&d, p),
                    effective_turn,
                    reason,
                });
            } else {
                cooldown(&mut d, &p, effective_turn);
                events.push(Event::ProposalRejected {
                    proposal: proposal_for_event(&d, p),
                    effective_turn,
                });
            }
        } else {
            events.push(Event::OrderFailed {
                player,
                reason: "The offer had already closed".into(),
            });
        }
    }
    // Apply declaration effects after treaty changes but before commerce.
    let mut began: Vec<(TeamId, TeamId)> = Vec::new();
    let mut declarations: BTreeMap<(TeamId, TeamId), Vec<TeamId>> = BTreeMap::new();
    for (_, team, other, o) in &valid {
        if matches!(o, Order::DeclareWar { .. }) {
            declarations
                .entry(pair(*team, *other))
                .or_default()
                .push(*team);
        }
    }
    let unilateral: BTreeSet<_> = valid
        .iter()
        .filter(|(_, _, _, o)| matches!(o, Order::DeclareWar { .. } | Order::BreakTreaty { .. }))
        .map(|(_, a, b, _)| pair(*a, *b))
        .collect();
    // Leaving an Alliance (or declaring war on the ally): breakers inside the protected window
    // pay and are recorded as betrayers; war on an ally is always a betrayal.
    let exit_relations = d.clone();
    let mut failed_exits = BTreeSet::new();
    for (player, team, other, o) in &valid {
        if !matches!(
            o,
            Order::DeclareWar { .. }
                | Order::BreakTreaty {
                    agreement: Agreement::Security,
                    ..
                }
        ) {
            continue;
        }
        let Some(relation) = exit_relations
            .relation(*team, *other)
            .filter(|r| r.state == RelationState::Alliance)
        else {
            continue;
        };
        // This War starts after the turn's movement, so a unit that walked in as a friend counts.
        if let Some((_, reason)) = held_up(after, &exit_relations, *player, o) {
            failed_exits.insert((*team, *other));
            events.push(Event::OrderFailed {
                player: *player,
                reason,
            });
            continue;
        }
        let treaty = relation.security.clone().expect("alliance terms");
        let cost = leave_cost(relation, effective_turn);
        let betrayal = betrays(&exit_relations, *team, o, effective_turn);
        let available_gold = funding.as_ref().unwrap_or(after).player(*player).gold;
        if available_gold < cost {
            failed_exits.insert((*team, *other));
            events.push(Event::OrderFailed {
                player: *player,
                reason: format!("Breaking the Alliance costs {cost} Gold; the treasury ran short"),
            });
            continue;
        }
        if let Some(f) = funding.as_mut() {
            f.player_mut(*player).gold -= cost;
        }
        pay(
            after,
            *player,
            cost,
            "Alliance breach",
            Some(treaty.id),
            effective_turn,
            events,
        );
        if cost > 0 {
            events.push(Event::TreatyBreached {
                treaty_id: treaty.id,
                by: *team,
                with: *other,
                player: *player,
                cost,
                effective_turn,
            });
        }
        if betrayal {
            let b = Betrayal {
                by: *team,
                against: *other,
                turn: effective_turn,
                until: effective_turn + BETRAYAL_TURNS,
            };
            d.betrayals.push(b.clone());
            events.push(Event::AllianceBetrayed { betrayal: b });
        }
        let r = d
            .relations
            .iter_mut()
            .find(|r| r.between(*team, *other))
            .unwrap();
        if r.state == RelationState::Alliance {
            r.security = None;
            r.state = RelationState::Peace;
            // Leaving an Alliance does not cancel an earlier Peace truce.
            r.effective_turn = effective_turn;
            r.version += 1;
            events.push(Event::TreatyEnded {
                treaty_id: treaty.id,
                a: r.a,
                b: r.b,
                effective_turn,
                reason: format!(
                    "{} left the Alliance",
                    crate::scoring::team_label(after, *team)
                ),
            });
        }
    }
    // The separator also runs when there are no commercial orders.
    let actions = valid
        .into_iter()
        .map(Some)
        .chain(std::iter::once(None))
        .chain(commerce.into_iter().map(Some));
    let mut replaced_leases: Vec<ReplacedExpiringLease> = Vec::new();
    // Limited wars: the cities this turn's settlements already gave away.
    let mut promised: BTreeSet<crate::types::CityId> = BTreeSet::new();
    for action in actions {
        let Some((player, team, other, order)) = action else {
            // Defenders join at once and the aggressors' allies are called.
            for (aggressor, victim) in began.drain(..) {
                start_war_effects(
                    &mut d,
                    after,
                    effective_turn,
                    effective_turn,
                    aggressor,
                    victim,
                    true,
                    events,
                );
            }
            if !bundles.is_empty() {
                // Check the last accepted bundle first. Removing it can restore
                // a route for earlier treaties. Honor the original sale order.
                let fund = funding.as_mut().unwrap_or(after);
                fund.diplomacy = Some(d.clone());
                for bundle in bundles.iter().rev() {
                    if !crate::roads::commercial_connected(fund, bundle.proposer, bundle.accepter) {
                        return Some((bundle.id, NO_TRADE_ROUTE));
                    }
                    if let Some(sale) = &bundle.food {
                        fund.diplomacy
                            .as_mut()
                            .expect("active diplomacy")
                            .food_deals
                            .truncate(bundle.prior_sales);
                        if crate::food::exportable(fund, sale.from, sale.to) < sale.food_per_turn {
                            return Some((bundle.id, FOOD_SHORTFALL));
                        }
                    }
                }
                fund.diplomacy = None;
            }
            continue;
        };
        // A settlement is a Peace offer with city terms.
        let (order, demanded) = match order {
            Order::ProposeSettlement {
                cities,
                impose: true,
                ..
            } => {
                let terms = |s| crate::limited_wars::terms(s, player, other, &cities);
                // The enemy may have won a city back since, from any army, or founded one.
                let settlement = terms(after).ok().filter(|now| {
                    terms(before).as_ref() == Ok(now)
                        && crate::limited_wars::can_dictate(after, team, other)
                });
                let Some(settlement) = settlement else {
                    events.push(Event::OrderFailed {
                        player,
                        reason: crate::limited_wars::WAR_MOVED_ON.into(),
                    });
                    continue;
                };
                promised.extend(&settlement.cities);
                d.next_proposal_id += 1;
                let p = PeaceProposal {
                    settlement: Some(crate::limited_wars::Settlement {
                        imposed: true,
                        ..settlement
                    }),
                    explanation: None,
                    id: ProposalId(d.next_proposal_id),
                    kind: TreatyKind::Peace,
                    from: team,
                    to: other,
                    proposer: player,
                    created_turn: before.turn,
                    respond_by: before.turn,
                    relation_version: d.relation(team, other).expect("validated pair").version,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: vec![team],
                    needs: Vec::new(),
                    required_teams: Vec::new(),
                };
                let ended = make_peace(&mut d, team, other, effective_turn);
                events.push(Event::ProposalAccepted {
                    proposal: proposal_for_event(&d, p),
                    effective_turn,
                });
                for relation in ended {
                    clear_breaches(after, relation.a, relation.b);
                    events.push(Event::PeaceEstablished { relation });
                }
                continue;
            }
            Order::ProposeSettlement { to, cities, .. } => (
                Order::ProposeTreaty {
                    to,
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                },
                Some(cities),
            ),
            order => (order, None),
        };
        match order {
            Order::BreakTreaty {
                agreement: Agreement::OpenBorders,
                ..
            } => {
                let (a, b) = pair(team, other);
                if d.open_borders.remove(&(a, b)) {
                    events.push(Event::BordersClosed {
                        a,
                        b,
                        effective_turn,
                        reason: format!("{} closed the borders", empire_label(after, team)),
                    });
                }
            }
            Order::BreakTreaty { .. } => {} // Ended with the exits above.
            Order::DeclareWar { breach, .. } => {
                if failed_exits.contains(&(team, other)) {
                    continue;
                }
                let Some(mut declarers) = declarations.remove(&pair(team, other)) else {
                    continue;
                };
                declarers.retain(|declarer| {
                    !failed_exits
                        .contains(&(*declarer, if *declarer == team { other } else { team }))
                });
                // A surprise war already began this turn (`declare_surprise_wars`).
                if d.relation(team, other)
                    .is_some_and(|r| r.state == RelationState::War)
                {
                    continue;
                }
                // An Alliance signed or a war joined earlier at this boundary can tie the two
                // together after all.
                if let Some(reason) = d.declare_conflict(after, team, other, breach) {
                    events.push(Event::OrderFailed { player, reason });
                    continue;
                }
                let relation = d.relation(team, other).expect("validated pair");
                if let Err(reason) = check_guarantee(effective_turn, relation, after, other) {
                    events.push(Event::OrderFailed { player, reason });
                    continue;
                }
                let (wars, _) = d.declare_wars(|t| after.team_alive(t), team, other, breach);
                if let Some(reason) = d.join_blocked(after, &[team], effective_turn, &wars) {
                    events.push(Event::OrderFailed { player, reason });
                    continue;
                }
                declarers.sort();
                d.next_war_id += 1;
                d.meet(team, other);
                let r = d
                    .relations
                    .iter_mut()
                    .find(|r| r.between(team, other))
                    .expect("validated pair");
                r.security = None;
                r.state = RelationState::War;
                r.effective_turn = effective_turn;
                r.guarantee_until = 0;
                r.version += 1;
                r.war_id = Some(d.next_war_id);
                r.declarers = declarers.clone();
                events.push(Event::WarDeclared {
                    relation: r.clone(),
                });
                for &declarer in &declarers {
                    let victim = if declarer == team { other } else { team };
                    record_gpt_war_betrayal(
                        &mut d,
                        after,
                        declarer,
                        victim,
                        effective_turn,
                        events,
                    );
                }
                began.extend(
                    declarers
                        .into_iter()
                        .map(|t| (t, if t == team { other } else { team })),
                );
            }
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => {
                if let Some(i) = d.calls.iter().position(|c| c.id == proposal) {
                    // Units that walked in this turn hold up the answer; the call stays open for
                    // the rest of its window.
                    if call_void_reason(after, &d, &d.calls[i]).is_none()
                        && let Some((_, reason)) = held_up(after, &d, player, &order)
                    {
                        events.push(Event::OrderFailed { player, reason });
                        continue;
                    }
                    let call = d.calls.remove(i);
                    let blocked = call_void_reason(after, &d, &call)
                        .or_else(|| call_join_blocked(after, &d, &call, effective_turn));
                    if let Some(reason) = blocked {
                        events.push(Event::CallLapsed {
                            call,
                            effective_turn,
                            reason,
                        });
                        continue;
                    }
                    let source = d
                        .relation(call.ally, call.target)
                        .cloned()
                        .expect("validated call");
                    if let Some(relation) = set_war(
                        &mut d,
                        call.team,
                        call.target,
                        effective_turn,
                        source.war_id,
                        vec![call.team],
                    ) {
                        events.push(Event::CallAnswered {
                            call: call.clone(),
                            joined: true,
                            effective_turn,
                        });
                        events.push(Event::WarJoined {
                            relation,
                            team: call.team,
                            ally: call.ally,
                        });
                        start_war_effects(
                            &mut d,
                            after,
                            effective_turn,
                            effective_turn,
                            call.team,
                            call.target,
                            false,
                            events,
                        );
                    }
                    continue;
                }
                let Some(i) = d.proposals.iter().position(|p| p.id == proposal) else {
                    events.push(Event::OrderFailed {
                        player,
                        reason: "The offer was withdrawn or turned down".into(),
                    });
                    continue;
                };
                let mut p = d.proposals[i].clone();
                let (p_from, p_to) = (p.from, p.to);
                if let Order::RespondToProposal { explanation, .. } = &order {
                    p.explanation = explanation.clone();
                }
                let r = d.relation(p.from, p.to).expect("validated pair");
                let overtaken = unilateral.contains(&pair(p.from, p.to));
                let reason = if let Some(&reason) = blocked.get(&p.id) {
                    Some(reason.to_owned())
                } else if overtaken || r.version != p.relation_version {
                    Some("Relationship changed or a unilateral exit was ordered".to_string())
                } else if !after.player(p.proposer).alive {
                    Some(format!("{} was eliminated", after.player(p.proposer).name))
                } else if p.kind == TreatyKind::Alliance {
                    check_alliance(&d, after, p.from, p.to, effective_turn, None)
                        .err()
                        .or_else(|| {
                            // Both sides read this reason: it doesn't say whose units, or where.
                            [p.from, p.to]
                                .into_iter()
                                .any(|t| !units_inside(after, &d, t, &order).is_empty())
                                .then(|| ALLIANCE_WAR_WAITS.to_string())
                        })
                } else if p.kind == TreatyKind::OpenBorders || p.kind == TreatyKind::Trade {
                    check_kind_in(&d, r, p.kind).err()
                } else {
                    crate::limited_wars::stale(after, &p, &promised)
                };
                // Deals: the payer must still have the Gold, GPT and spare resources after this
                // turn's purchases. A Peace pays only when it is made, below.
                let deal = deal_payment(&p, player);
                let gpt_deal = deal_gpt_payment(&p, player);
                let food_deal = food_payment(&p, player);
                let reason = reason.or_else(|| {
                    if p.kind == TreatyKind::Peace {
                        return None;
                    }
                    deal_short_at_boundary(funding.as_mut().unwrap_or(after), &mut d, &p, player)
                });
                if let Some(reason) = reason {
                    d.proposals.remove(i);
                    events.push(Event::ProposalInvalidated {
                        proposal: proposal_for_event(&d, p),
                        effective_turn,
                        reason,
                    });
                    continue;
                }
                if p.kind == TreatyKind::Peace {
                    // Only the two teams named in the offer must agree.
                    if !p.consents.contains(&team) {
                        p.consents.push(team);
                    }
                    d.proposals[i] = p.clone();
                    if d.awaiting(&p).iter().any(|t| after.team_alive(*t)) {
                        continue;
                    }
                    d.proposals.remove(i);
                    p = proposal_for_event(&d, p);
                    let short = deal_short_at_boundary(
                        funding.as_mut().unwrap_or(after),
                        &mut d,
                        &p,
                        player,
                    );
                    if let Some(reason) = short {
                        events.push(Event::ProposalInvalidated {
                            proposal: p,
                            effective_turn,
                            reason,
                        });
                        continue;
                    }
                    if bundled_trade(&p) {
                        bundles.push(Bundle {
                            id: p.id,
                            proposer: p.proposer,
                            accepter: player,
                            food: food_deal.clone(),
                            prior_sales: d.food_deals.len(),
                        });
                    }
                    if let Some(s) = &p.settlement {
                        promised.extend(&s.cities);
                    }
                    let ended = make_peace(&mut d, p.from, p.to, effective_turn);
                    // Gold the winner pays for with something else is a trade, not a tribute.
                    let pays_back = |to: PlayerId| {
                        gpt_deal.is_some_and(|(from, ..)| from == to)
                            || food_deal.iter().any(|f| f.from == to)
                            || p.resources
                                .iter()
                                .any(|r| r.amount != 0 && (r.amount > 0) == (to == p.proposer))
                    };
                    if let Some((_, to, amount)) = deal.filter(|(_, to, _)| !pays_back(*to)) {
                        crate::missions::tribute(after, to, amount);
                    }
                    let res_terms = p.resources.clone();
                    let proposer = p.proposer;
                    events.push(Event::ProposalAccepted {
                        proposal: p,
                        effective_turn,
                    });
                    move_deal_gold_with_funding(after, &mut funding, deal, events);
                    add_deal_gpt(&mut d, gpt_deal);
                    d.food_deals.extend(food_deal);
                    add_deal_resources(&mut d, proposer, player, &res_terms, &mut replaced_leases);
                    for relation in ended {
                        clear_breaches(after, relation.a, relation.b);
                        events.push(Event::PeaceEstablished { relation });
                    }
                    continue;
                }
                d.proposals.remove(i);
                if p.kind == TreatyKind::Trade {
                    let res_terms = p.resources.clone();
                    let proposer = p.proposer;
                    events.push(Event::ProposalAccepted {
                        proposal: p,
                        effective_turn,
                    });
                    move_deal_gold_with_funding(after, &mut funding, deal, events);
                    add_deal_gpt(&mut d, gpt_deal);
                    d.food_deals.extend(food_deal);
                    add_deal_resources(&mut d, proposer, player, &res_terms, &mut replaced_leases);
                    continue;
                }
                if p.kind == TreatyKind::OpenBorders {
                    let (a, b) = pair(p.from, p.to);
                    d.meet(a, b);
                    d.open_borders.insert((a, b));
                    let res_terms = p.resources.clone();
                    let proposer = p.proposer;
                    events.push(Event::ProposalAccepted {
                        proposal: p,
                        effective_turn,
                    });
                    move_deal_gold_with_funding(after, &mut funding, deal, events);
                    add_deal_gpt(&mut d, gpt_deal);
                    d.food_deals.extend(food_deal);
                    add_deal_resources(&mut d, proposer, player, &res_terms, &mut replaced_leases);
                    events.push(Event::BordersOpened {
                        a,
                        b,
                        effective_turn,
                    });
                    continue;
                }
                if bundled_trade(&p) {
                    bundles.push(Bundle {
                        id: p.id,
                        proposer: p.proposer,
                        accepter: player,
                        food: food_deal.clone(),
                        prior_sales: d.food_deals.len(),
                    });
                }
                d.next_treaty_id += 1;
                let treaty_id = d.next_treaty_id;
                let security = SecurityTreaty {
                    id: treaty_id,
                    started_turn: effective_turn,
                    protected_until: effective_turn + ALLIANCE_PROTECTED_TURNS,
                    coalition_target: coalition::target_state(before)
                        .filter(|target| *target != p.from && *target != p.to),
                };
                d.meet(p.from, p.to);
                let r = d
                    .relations
                    .iter_mut()
                    .find(|r| r.between(p.from, p.to))
                    .unwrap();
                r.state = RelationState::Alliance;
                r.effective_turn = effective_turn;
                // An Alliance does not cancel an earlier Peace truce.
                r.version += 1;
                r.war_id = None;
                r.declarers.clear();
                r.security = Some(security);
                let relation = r.clone();
                let res_terms = p.resources.clone();
                let proposer = p.proposer;
                events.push(Event::ProposalAccepted {
                    proposal: p,
                    effective_turn,
                });
                move_deal_gold_with_funding(after, &mut funding, deal, events);
                add_deal_gpt(&mut d, gpt_deal);
                d.food_deals.extend(food_deal);
                add_deal_resources(&mut d, proposer, player, &res_terms, &mut replaced_leases);
                events.push(Event::TreatyActivated { relation });
                // The next Alliance must see the wars this one brings its partners into.
                alliance_effects(&mut d, after, effective_turn, p_from, p_to, events);
            }
            Order::ProposeTreaty {
                kind,
                gold,
                gold_per_turn,
                food_per_turn,
                resources,
                ..
            } => {
                // An offer they had already made is countered below; one they made this
                // same turn went first.
                let countered = d
                    .proposals
                    .iter()
                    .find(|p| p.from == other && p.to == team && p.created_turn <= before.turn)
                    .map(|p| p.id);
                if d.proposals
                    .iter()
                    .any(|p| pair(p.from, p.to) == pair(team, other) && Some(p.id) != countered)
                {
                    events.push(Event::OrderFailed {
                        player,
                        reason: "Another offer between you went first".into(),
                    });
                    continue;
                }
                let r = d.relation(team, other).expect("validated pair");
                if check_kind_in(&d, r, kind).is_err() || unilateral.contains(&pair(team, other)) {
                    events.push(Event::OrderFailed {
                        player,
                        reason: "Relationship changed before proposal creation".into(),
                    });
                    continue;
                }
                let version = r.version;
                let commercial =
                    gold != 0 || gold_per_turn != 0 || food_per_turn != 0 || !resources.is_empty();
                if requires_route(kind, gold, gold_per_turn, food_per_turn, &resources) {
                    let fund = funding.as_mut().unwrap_or(after);
                    fund.diplomacy = Some(std::mem::replace(
                        &mut d,
                        DiplomacyState::new(std::iter::empty()),
                    ));
                    let result = check_trade_route(
                        fund,
                        player,
                        other,
                        food_per_turn,
                        &resources,
                        false,
                        &[],
                    );
                    d = fund.diplomacy.take().expect("diplomacy");
                    if let Err(reason) = result {
                        events.push(Event::OrderFailed { player, reason });
                        continue;
                    }
                }
                // Only a counter-offer that stands ends theirs, and it is not a refusal: no cooldown.
                let settlement = if kind == TreatyKind::Peace && crate::limited_wars::enabled(after)
                {
                    let cities = demanded.as_deref().unwrap_or_default();
                    let now = crate::limited_wars::terms(after, player, other, cities);
                    // Its terms were planned on the map as it stood.
                    let moved = now != crate::limited_wars::terms(before, player, other, cities);
                    match now {
                        _ if moved => {
                            events.push(Event::OrderFailed {
                                player,
                                reason: crate::limited_wars::WAR_MOVED_ON.into(),
                            });
                            continue;
                        }
                        Ok(s) if commercial && !s.claims.is_empty() => {
                            events.push(Event::OrderFailed {
                                player,
                                reason: SETTLE_CITIES_FIRST.into(),
                            });
                            continue;
                        }
                        Ok(s) => Some(s),
                        Err(reason) => {
                            events.push(Event::OrderFailed { player, reason });
                            continue;
                        }
                    }
                } else {
                    None
                };
                if let Some(i) = d.proposals.iter().position(|p| Some(p.id) == countered) {
                    let p = d.proposals.remove(i);
                    events.push(Event::ProposalInvalidated {
                        proposal: proposal_for_event(&d, p),
                        effective_turn,
                        reason: COUNTERED.into(),
                    });
                }
                d.next_proposal_id += 1;
                let mut p = PeaceProposal {
                    settlement,
                    explanation: None,
                    id: ProposalId(d.next_proposal_id),
                    kind,
                    from: team,
                    to: other,
                    proposer: player,
                    created_turn: effective_turn,
                    respond_by: before.turn + OFFER_TURNS,
                    relation_version: version,
                    gold,
                    gold_per_turn,
                    food_per_turn,
                    resources,
                    consents: if kind == TreatyKind::Peace {
                        vec![team]
                    } else {
                        Vec::new()
                    },
                    needs: Vec::new(),
                    required_teams: Vec::new(),
                };
                p.respond_by = crate::limited_wars::answer_by(&d, &p, effective_turn);
                events.push(Event::ProposalCreated {
                    proposal: proposal_for_event(&d, p.clone()),
                });
                d.proposals.push(p);
            }
            _ => unreachable!(),
        }
    }
    if !replaced_leases.is_empty() {
        // After all deals in this pass have settled, any ordinary spare still remaining on a
        // supplier funds its renewals in settlement order by restoring replaced expiring leases
        // in place into their original `resource_deals` slots (longest turns_left first, ties by
        // earliest slot), preserving cross-buyer delivery seniority and never exceeding live
        // `exportable_spare`. Compact remaining zero-amount slots once after restoration.
        let fund = funding.as_mut().unwrap_or(after);
        fund.diplomacy = Some(std::mem::replace(
            &mut d,
            DiplomacyState::new(std::iter::empty()),
        ));
        for entry in replaced_leases {
            let mut spare = crate::resources::exportable_spare(fund, entry.from, entry.resource);
            if spare <= 0 {
                continue;
            }
            for (turns_left, idx, taken) in entry.replaced.into_iter().rev() {
                if spare <= 0 {
                    break;
                }
                let live = fund
                    .diplomacy
                    .as_ref()
                    .is_some_and(|dip| dip.contract_live(fund, entry.from, entry.to, turns_left));
                if !live {
                    continue;
                }
                let restore = spare.min(taken);
                if restore <= 0 {
                    continue;
                }
                fund.diplomacy.as_mut().expect("diplomacy").resource_deals[idx].amount += restore;
                spare -= restore;
            }
        }
        d = fund.diplomacy.take().expect("diplomacy");
        d.resource_deals.retain(|deal| deal.amount > 0);
    }
    end_warring_alliances(&mut d, after, effective_turn, events);
    close_lapsed_borders(&mut d, after, effective_turn, events);
    cancel_lapsed_gpt_deals_in(&mut d, after);
    cancel_lapsed_resource_deals_in(&mut d, after);
    // Every offer between two teams whose relation changed this turn is withdrawn: a war
    // declaration (surprise or at the boundary), an Alliance left or bought peace ends them all,
    // so an answered or overtaken offer never waits in the inbox (playtest 8.9.2 alliance loop).
    for mut p in std::mem::take(&mut d.proposals) {
        p.respond_by = crate::limited_wars::answer_by(&d, &p, effective_turn);
        let changed = d
            .relation(p.from, p.to)
            .filter(|r| r.version != p.relation_version);
        let reason = if !after.team_alive(p.from) || !after.team_alive(p.to) {
            Some("A team was eliminated".to_string())
        } else if after.finished {
            Some("The game ended".to_string())
        } else if changed.is_some_and(|r| r.state == RelationState::War) {
            Some(WAR_ENDS_OFFERS.to_string())
        } else if changed.is_some() || d.relation(p.from, p.to).is_none() {
            Some("Relationship changed".to_string())
        } else if p.kind == TreatyKind::Alliance {
            // An Alliance offer that this turn made impossible (say the proposer just signed a
            // guaranteed Peace with the receiver's enemy) is withdrawn now, with the reason the
            // accept would give, so nobody is shown an offer they cannot take.
            check_alliance(&d, after, p.from, p.to, effective_turn, None).err()
        } else {
            crate::limited_wars::stale(after, &p, &promised)
        };
        if let Some(reason) = reason {
            events.push(Event::ProposalInvalidated {
                proposal: proposal_for_event(&d, p),
                effective_turn,
                reason,
            });
        } else if effective_turn > p.respond_by {
            cooldown(&mut d, &p, effective_turn);
            events.push(Event::ProposalExpired {
                proposal: proposal_for_event(&d, p),
                effective_turn,
            });
        } else {
            d.proposals.push(p);
        }
    }
    {
        let calls = std::mem::take(&mut d.calls);
        let mut open = Vec::new();
        for call in calls {
            if let Some(reason) = call_void_reason(after, &d, &call) {
                events.push(Event::CallLapsed {
                    call,
                    effective_turn,
                    reason,
                });
            } else if effective_turn > call.respond_by {
                events.push(Event::CallLapsed {
                    call,
                    effective_turn,
                    reason: "No answer: the Alliance and the Peace stand".into(),
                });
            } else {
                open.push(call);
            }
        }
        d.calls = open;
    }
    for event in events.iter() {
        let (proposal, accepted) = match event {
            Event::ProposalAccepted { proposal, .. } => (proposal, true),
            Event::ProposalRejected { proposal, .. } => (proposal, false),
            _ => continue,
        };
        if proposal.explanation.is_none() {
            continue;
        }
        d.replies.push(DiplomaticReply {
            proposal: proposal.clone(),
            accepted,
            effective_turn,
        });
    }
    // Retain a useful recent inbox history; betrayal records expire on their own.
    if d.replies.len() > 128 {
        d.replies.drain(..d.replies.len() - 128);
    }
    d.peace_cooldowns.retain(|c| c.retry_turn > effective_turn);
    d.betrayals.retain(|b| effective_turn < b.until);
    pact::resolve(before, &mut d, after, orders, events);
    after.diplomacy = Some(d);
    None
}

/// Deals: who pays whom how much Gold when `p` takes effect, accepted by `accepter` (payer,
/// receiver, amount), or `None` when the offer carries no Gold.
fn deal_payment(p: &PeaceProposal, accepter: PlayerId) -> Option<(PlayerId, PlayerId, i32)> {
    match p.gold {
        0 => None,
        g if g > 0 => Some((p.proposer, accepter, g)),
        g => Some((accepter, p.proposer, -g)),
    }
}

/// Deals: who pays whom how much Gold per turn for `GPT_DEAL_TURNS` turns when `p` takes effect,
/// accepted by `accepter` (payer, receiver, gold_per_turn), or `None` when 0.
fn deal_gpt_payment(p: &PeaceProposal, accepter: PlayerId) -> Option<(PlayerId, PlayerId, i32)> {
    match p.gold_per_turn {
        0 => None,
        g if g > 0 => Some((p.proposer, accepter, g)),
        g => Some((accepter, p.proposer, -g)),
    }
}

/// Available positive net Gold per turn an empire can commit to new GPT diplomatic deals.
pub fn available_gpt(state: &GameState, player: PlayerId) -> i32 {
    gpt_capacity(state, player, true)
}
fn gpt_capacity(state: &GameState, player: PlayerId, visible: bool) -> i32 {
    // A temporary interruption frees cash this turn but does not release the promise.
    let suspended = state.diplomacy.as_ref().map_or(0, |d| {
        d.gpt_deals
            .iter()
            .filter(|g| {
                g.from == player
                    && d.contract_live(state, g.from, g.to, g.turns_left)
                    && !(if visible {
                        crate::roads::commercial_connected_visible(state, g.from, g.to, player)
                    } else {
                        crate::roads::commercial_connected(state, g.from, g.to)
                    })
            })
            .map(|g| g.gold_per_turn)
            .fold(0_i32, i32::saturating_add)
    });
    let income = if visible {
        crate::economy::player_income_visible(state, player)
    } else {
        crate::economy::player_income(state, player)
    };
    income.gold.total.saturating_sub(suspended).max(0)
}

/// Refuse a diplomatic GPT commitment exceeding the empire's positive net Gold per turn.
fn afford_gpt(state: &GameState, player: PlayerId, gpt: i32, what: &str) -> Result<(), String> {
    let available = available_gpt(state, player);
    if available < gpt {
        return Err(if available == 0 {
            format!("{what} commits {gpt} Gold a turn; you have no spare Gold income to promise.")
        } else {
            format!("{what} commits {gpt} Gold a turn; you have {available} Gold a turn to spare.")
        });
    }
    Ok(())
}

/// Why a deal's Gold can't be paid now: "<Empire> could not pay N Gold".
/// Move deal Gold on `after` and mirror the transfer onto the pre-sale `funding` snapshot so
/// subsequent treaty acceptances in the same boundary never double-spend the same Gold.
fn move_deal_gold_with_funding(
    after: &mut GameState,
    funding: &mut Option<GameState>,
    deal: Option<(PlayerId, PlayerId, i32)>,
    events: &mut Vec<Event>,
) {
    move_deal_gold(after, deal, events);
    if let Some(f) = funding.as_mut() {
        move_deal_gold(f, deal, &mut Vec::new());
    }
}

fn deal_short(state: &GameState, deal: Option<(PlayerId, PlayerId, i32)>) -> Option<String> {
    let (payer, _, n) = deal?;
    let p = state.player(payer);
    (!p.alive || p.gold < n).then(|| {
        format!(
            "{} could not pay {n} Gold",
            crate::data::faction_name(p.faction)
        )
    })
}

/// Why a deal's GPT commitment can't be honoured now: "<Empire> could not commit N Gold/turn".
fn deal_gpt_short(state: &GameState, deal: Option<(PlayerId, PlayerId, i32)>) -> Option<String> {
    let (payer, _, n) = deal?;
    let p = state.player(payer);
    (!p.alive || gpt_capacity(state, payer, false) < n).then(|| {
        format!(
            "{} could not commit {n} Gold/turn",
            crate::data::faction_name(p.faction)
        )
    })
}

/// Move a deal's Gold (already checked by `deal_short`) and report it as a `GoldGiven`.
pub(crate) fn move_deal_gold(
    state: &mut GameState,
    deal: Option<(PlayerId, PlayerId, i32)>,
    events: &mut Vec<Event>,
) {
    let Some((from, to, amount)) = deal else {
        return;
    };
    state.player_mut(from).gold -= amount;
    state.player_mut(to).gold += amount;
    // Paid out after missions are counted, so the event comes too late for them.
    crate::missions::unearned(state, to, amount);
    events.push(Event::GoldGiven { from, to, amount });
}

/// Record a new active 30-turn GPT deal obligation upon treaty acceptance.
fn add_deal_gpt(d: &mut DiplomacyState, deal: Option<(PlayerId, PlayerId, i32)>) {
    let Some((from, to, gold_per_turn)) = deal else {
        return;
    };
    d.gpt_deals.push(ActiveGptDeal {
        from,
        to,
        gold_per_turn,
        turns_left: GPT_DEAL_TURNS,
    });
}

/// Expiring leases replaced during boundary settlement, recorded shortest-`turns_left`-first
/// (ties by latest slot index) with their stable `resource_deals` row indices so any ordinary
/// spare remaining after all same-pass deals settle restores them in place (longest-`turns_left`
/// first, ties by earliest slot) without disturbing cross-buyer delivery seniority.
struct ReplacedExpiringLease {
    from: PlayerId,
    to: PlayerId,
    resource: crate::resources::Resource,
    replaced: Vec<(u32, usize, i32)>,
}

/// Consume up to `max_take` units from expiring `(from, to, resource)` leases (shortest
/// `turns_left` first, ties by latest slot index) and return the `(turns_left, row_idx, taken)`
/// slices consumed. Zero-amount rows stay in place until end-of-pass compaction so row indices
/// remain stable for in-place restoration.
fn consume_expiring_leases(
    d: &mut DiplomacyState,
    from: PlayerId,
    to: PlayerId,
    resource: crate::resources::Resource,
    boundary_window: u32,
    max_take: i32,
) -> Vec<(u32, usize, i32)> {
    if max_take <= 0 {
        return Vec::new();
    }
    let mut expiring: Vec<(u32, std::cmp::Reverse<usize>, usize)> = d
        .resource_deals
        .iter()
        .enumerate()
        .filter(|(_, deal)| {
            deal.from == from
                && deal.to == to
                && deal.resource == resource
                && deal.amount > 0
                && deal.turns_left > 0
                && deal.turns_left <= boundary_window
        })
        .map(|(idx, deal)| (deal.turns_left, std::cmp::Reverse(idx), idx))
        .collect();
    expiring.sort_unstable();
    let mut taken_total = 0i32;
    let mut slices = Vec::new();
    for (turns_left, _, idx) in expiring {
        if taken_total >= max_take {
            break;
        }
        let take = d.resource_deals[idx].amount.min(max_take - taken_total);
        d.resource_deals[idx].amount -= take;
        taken_total += take;
        slices.push((turns_left, idx, take));
    }
    slices
}

/// Record new active 30-turn strategic resource supply leases upon deal acceptance.
/// During the settlement loop, expiring leases (`1 <= turns_left < LEASE_RENEWAL_WINDOW` after the
/// boundary tick, i.e. `2..=LEASE_RENEWAL_WINDOW` during planning; shortest `turns_left` first) for
/// `(from, to, resource)` are replaced first so ordinary spare stays available to concurrent
/// acceptances and no buyer temporarily holds uncontracted phantom imports. Once all deals in the
/// pass have settled, any leftover ordinary spare on `from` restores those replaced expiring leases
/// longest-`turns_left`-first.
fn add_deal_resources(
    d: &mut DiplomacyState,
    proposer: PlayerId,
    accepter: PlayerId,
    terms: &[ResourceTerm],
    replaced_leases: &mut Vec<ReplacedExpiringLease>,
) {
    let boundary_window = LEASE_RENEWAL_WINDOW.saturating_sub(1);
    for term in terms {
        if term.amount == 0 {
            continue;
        }
        let (from, to, amount) = if term.amount > 0 {
            (proposer, accepter, term.amount)
        } else {
            (accepter, proposer, -term.amount)
        };
        let replaced = consume_expiring_leases(d, from, to, term.resource, boundary_window, amount);
        if !replaced.is_empty() {
            replaced_leases.push(ReplacedExpiringLease {
                from,
                to,
                resource: term.resource,
                replaced,
            });
        }
        d.resource_deals.push(ActiveResourceDeal {
            from,
            to,
            resource: term.resource,
            amount,
            turns_left: RESOURCE_DEAL_TURNS,
        });
    }
}

/// Emit team-private `Event::ResourceLeaseExpiring` warnings when an actually-delivering
/// strategic resource lease reaches `LEASE_RENEWAL_WINDOW` turns left and letting all leases
/// ending within `<= LEASE_RENEWAL_WINDOW` turns lapse would leave the buyer short of current
/// demand. Non-delivering contracts (blocked road or empty supplier) never warn.
pub fn emit_expiring_lease_warnings(state: &GameState, events: &mut Vec<Event>) {
    if state.diplomacy.is_none() {
        return;
    }
    let delivered_now = crate::resources::effective_resource_transfers(state);
    if delivered_now.is_empty() {
        return;
    }
    let mut expiring_at_window: BTreeMap<(PlayerId, PlayerId, crate::resources::Resource), i32> =
        BTreeMap::new();
    let mut imported_now: BTreeMap<(PlayerId, crate::resources::Resource), i32> = BTreeMap::new();
    for &(from, buyer, resource, delivered, turns_left) in &delivered_now {
        if delivered <= 0 {
            continue;
        }
        *imported_now.entry((buyer, resource)).or_insert(0) += delivered;
        if turns_left == LEASE_RENEWAL_WINDOW {
            *expiring_at_window
                .entry((buyer, from, resource))
                .or_insert(0) += delivered;
        }
    }
    if expiring_at_window.is_empty() {
        return;
    }
    let delivered_after =
        crate::resources::effective_resource_transfers_min_turns(state, LEASE_RENEWAL_WINDOW + 1);
    let mut imported_after: BTreeMap<(PlayerId, crate::resources::Resource), i32> = BTreeMap::new();
    for &(_, buyer, resource, delivered, _) in &delivered_after {
        if delivered > 0 {
            *imported_after.entry((buyer, resource)).or_insert(0) += delivered;
        }
    }
    for ((buyer, from, resource), amount) in expiring_at_window {
        let now_total = imported_now.get(&(buyer, resource)).copied().unwrap_or(0);
        let after_total = imported_after.get(&(buyer, resource)).copied().unwrap_or(0);
        let net_loss = (now_total - after_total).max(0);
        if net_loss > 0
            && crate::resources::losing_lease_causes_shortage(state, buyer, resource, net_loss)
        {
            events.push(Event::ResourceLeaseExpiring {
                player: buyer,
                from,
                resource,
                amount,
                turns_left: LEASE_RENEWAL_WINDOW,
            });
        }
    }
}

/// Exportable spare supply of `resource` available to `player` for new outgoing deals,
/// subtracting supply already pledged in open outgoing proposals by `player`.
pub fn available_resource_for_new_deal(
    state: &GameState,
    player: PlayerId,
    resource: crate::resources::Resource,
) -> i32 {
    resource_capacity(state, player, resource, true)
}

fn resource_capacity(
    state: &GameState,
    player: PlayerId,
    resource: crate::resources::Resource,
    visible: bool,
) -> i32 {
    let viewer = visible.then_some(player);
    let pending: i32 = state.diplomacy.as_ref().map_or(0, |d| {
        d.proposals
            .iter()
            .filter(|p| p.proposer == player)
            .map(|p| {
                // Only subtract the portion of a pending outgoing offer that exceeds the
                // guaranteed renewal credit shared by every living member on `p.to`.
                let guaranteed_credit = state
                    .players
                    .iter()
                    .filter(|q| q.team == p.to && q.alive)
                    .map(|q| {
                        crate::resources::renewal_credit(state, player, q.id, resource, viewer)
                    })
                    .min()
                    .unwrap_or(0);
                let offered: i32 = p
                    .resources
                    .iter()
                    .filter(|t| t.resource == resource && t.amount > 0)
                    .map(|t| t.amount)
                    .sum();
                (offered - guaranteed_credit).max(0)
            })
            .sum()
    });
    let capacity = if visible {
        crate::resources::exportable_spare_visible(state, player, resource, player)
    } else {
        crate::resources::exportable_spare(state, player, resource)
    };
    (capacity - pending).max(0)
}

/// Enemies may only negotiate Peace. Evaluate the route that would exist if
/// just these two teams made peace, leaving every third-party blockade intact.
pub(crate) fn trade_market(
    state: &GameState,
    a: TeamId,
    b: TeamId,
) -> std::borrow::Cow<'_, GameState> {
    if !state.map.has_roads() || !state.diplomacy.as_ref().is_some_and(|d| d.at_war(a, b)) {
        return std::borrow::Cow::Borrowed(state);
    }
    let mut market = state.clone();
    make_peace(
        market.diplomacy.as_mut().expect("active war"),
        a,
        b,
        state.turn,
    );
    std::borrow::Cow::Owned(market)
}

/// Treaty talks and one-off peace reparations stay possible without a road.
/// Bundling economic terms into another treaty cannot bypass route checks.
pub fn requires_route(
    kind: TreatyKind,
    gold: i32,
    gpt: i32,
    food: i32,
    resources: &[ResourceTerm],
) -> bool {
    kind == TreatyKind::Trade
        || (kind != TreatyKind::Peace && gold != 0)
        || gpt != 0
        || food != 0
        || !resources.is_empty()
}

/// A sale cannot finance a treaty or open a route on the same boundary.
/// Check the same funding snapshot for all terms, after the last Peace consent.
fn deal_short_at_boundary(
    fund: &mut GameState,
    d: &mut DiplomacyState,
    p: &PeaceProposal,
    player: PlayerId,
) -> Option<String> {
    let deal = deal_payment(p, player);
    if let Some(error) = deal_short(fund, deal) {
        return Some(error);
    }
    if !requires_route(
        p.kind,
        p.gold,
        p.gold_per_turn,
        p.food_per_turn,
        &p.resources,
    ) {
        return None;
    }
    fund.diplomacy = Some(std::mem::replace(
        d,
        DiplomacyState::new(std::iter::empty()),
    ));
    let market = trade_market(fund, p.from, p.to);
    let error = if !crate::roads::commercial_connected(&market, p.proposer, player) {
        Some(NO_TRADE_ROUTE.to_owned())
    } else if food_payment(p, player)
        .is_some_and(|f| crate::food::exportable(&market, f.from, f.to) < f.food_per_turn)
    {
        Some(FOOD_SHORTFALL.to_owned())
    } else {
        deal_gpt_short(&market, deal_gpt_payment(p, player))
            .or_else(|| deal_resources_short(&market, p, player))
    };
    drop(market);
    *d = fund.diplomacy.take().expect("diplomacy");
    error
}

fn food_payment(p: &PeaceProposal, accepter: PlayerId) -> Option<ActiveFoodDeal> {
    let (from, to) = match p.food_per_turn {
        0 => return None,
        n if n > 0 => (p.proposer, accepter),
        _ => (accepter, p.proposer),
    };
    Some(ActiveFoodDeal {
        from,
        to,
        food_per_turn: p.food_per_turn.abs(),
        turns_left: FOOD_DEAL_TURNS,
    })
}

fn pending_food_reservations(
    state: &GameState,
    from: PlayerId,
    sight: &crate::roads::CommercialSight,
) -> Vec<(PlayerId, i32)> {
    let mut reservations = Vec::new();
    if let Some(d) = &state.diplomacy {
        for p in d
            .proposals
            .iter()
            .filter(|p| p.proposer == from && p.food_per_turn > 0)
        {
            let market = trade_market(state, p.from, p.to);
            if let Some(q) = state.players.iter().find(|q| {
                q.team == p.to
                    && q.alive
                    && crate::roads::commercial_connected_with_sight(&market, from, q.id, sight)
            }) {
                reservations.push((q.id, p.food_per_turn));
            }
        }
    }
    reservations
}

fn available_food(
    state: &GameState,
    from: PlayerId,
    to: PlayerId,
    visible: bool,
    committed: &[(PlayerId, i32)],
) -> i32 {
    // Pending sales reserve only the networks that can actually serve them.
    // A team offer has no chosen accepter yet. Use its first reachable seat,
    // then validate the exact buyer again at signing.
    let mut reservations = Vec::new();
    if let Some(d) = &state.diplomacy {
        for p in d
            .proposals
            .iter()
            .filter(|p| p.proposer == from && p.food_per_turn > 0)
        {
            let market = trade_market(state, p.from, p.to);
            if let Some(q) = state.players.iter().find(|q| {
                q.team == p.to
                    && q.alive
                    && if visible {
                        crate::roads::commercial_connected_visible(&market, from, q.id, from)
                    } else {
                        crate::roads::commercial_connected(&market, from, q.id)
                    }
            }) {
                reservations.push((q.id, p.food_per_turn));
            }
        }
    }
    reservations.extend_from_slice(committed);
    crate::food::exportable_with_reservations(
        state,
        from,
        to,
        visible.then_some(from),
        &reservations,
    )
}

fn check_trade_route(
    state: &GameState,
    player: PlayerId,
    other: TeamId,
    food: i32,
    terms: &[ResourceTerm],
    visible: bool,
    committed: &[(PlayerId, i32)],
) -> Result<PlayerId, String> {
    let market = trade_market(state, state.team_of(player), other);
    let state = market.as_ref();
    // A single counterparty must be able to sign the entire bundle.
    let eligible = check_resource_terms_propose(state, visible, player, other, terms)?;
    let mut connected = false;
    let mut matched = false;
    for q in state.players.iter().filter(|q| q.team == other && q.alive) {
        let route = if visible {
            crate::roads::commercial_connected_visible(state, player, q.id, player)
        } else {
            crate::roads::commercial_connected(state, player, q.id)
        };
        if route {
            connected = true;
            if !terms.is_empty() && !eligible.contains(&q.id) {
                continue;
            }
            matched = true;
            if food <= 0 || available_food(state, player, q.id, visible, committed) >= food {
                return Ok(q.id);
            }
        }
    }
    Err(if matched {
        "Insufficient connected Food surplus to supply this offer"
    } else if connected {
        "No single empire can supply these resources over a connected road"
    } else {
        NO_TRADE_ROUTE
    }
    .into())
}

fn check_resource_terms_propose(
    state: &GameState,
    visible: bool,
    player: PlayerId,
    other: TeamId,
    terms: &[ResourceTerm],
) -> Result<Vec<PlayerId>, String> {
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut seen = BTreeSet::new();
    let mut offered = Vec::new();
    let mut requested = Vec::new();
    let viewer = visible.then_some(player);
    let public_spare = |seller, resource| {
        crate::resources::renewable_exportable_spare(state, seller, player, resource, viewer)
    };
    let offer_avail_for = |buyer, resource| {
        resource_capacity(state, player, resource, visible)
            + crate::resources::renewal_credit(state, player, buyer, resource, viewer)
    };
    let proposer_techs = &state.player(player).techs;
    for term in terms {
        if !crate::resources::is_strategic(term.resource) {
            return Err(format!(
                "{} is not a strategic resource and cannot be traded",
                crate::resources::name(term.resource)
            ));
        }
        if term.amount == 0 {
            return Err("A strategic resource term must be non-zero".into());
        }
        if !(-MAX_DEAL_RESOURCE..=MAX_DEAL_RESOURCE).contains(&term.amount) {
            return Err(format!(
                "An offer can lease at most {MAX_DEAL_RESOURCE} of a strategic resource"
            ));
        }
        if !seen.insert(term.resource) {
            return Err(format!(
                "Duplicate {} term in the same offer",
                crate::resources::name(term.resource)
            ));
        }
        let rname = crate::resources::name(term.resource);
        if !crate::resources::known_to(state.setup.rule_experiments, term.resource, proposer_techs)
        {
            return Err(format!("You have not revealed {rname} yet"));
        }
        let other_knows = state.players.iter().any(|p| {
            p.team == other
                && p.alive
                && crate::resources::known_to(state.setup.rule_experiments, term.resource, &p.techs)
        });
        if !other_knows {
            return Err(format!(
                "{} not revealed {rname} yet",
                with_has(&empire_label(state, other))
            ));
        }
        if term.amount > 0 {
            let best_avail = state
                .players
                .iter()
                .filter(|p| {
                    p.team == other
                        && p.alive
                        && crate::resources::known_to(
                            state.setup.rule_experiments,
                            term.resource,
                            &p.techs,
                        )
                })
                .map(|p| offer_avail_for(p.id, term.resource))
                .max()
                .unwrap_or(0);
            if best_avail < term.amount {
                return Err(format!(
                    "This offer leases {} {rname}; you have {best_avail} spare {rname} to export",
                    term.amount
                ));
            }
            offered.push((term.resource, term.amount));
        } else {
            requested.push((term.resource, -term.amount));
        }
    }
    // Use public, mutually revealed spare supply (plus atomic renewal capacity for expiring
    // leases between the same pair) and require a single living member of `other` to know every
    // resource in the offer and satisfy every requested and renewed term.
    for &(res, need) in &requested {
        let best_public = state
            .players
            .iter()
            .filter(|p| {
                p.team == other
                    && p.alive
                    && crate::resources::known_to(state.setup.rule_experiments, res, &p.techs)
            })
            .map(|p| public_spare(p.id, res))
            .max()
            .unwrap_or(0);
        if best_public < need {
            let rname = crate::resources::name(res);
            return Err(format!(
                "This offer asks for {need} {rname}; {} {best_public} spare {rname} to export",
                with_has(&empire_label(state, other))
            ));
        }
    }
    let eligible: Vec<_> = state
        .players
        .iter()
        .filter(|p| {
            p.team == other
                && p.alive
                && terms.iter().all(|t| {
                    crate::resources::known_to(state.setup.rule_experiments, t.resource, &p.techs)
                })
                && requested
                    .iter()
                    .all(|&(res, need)| public_spare(p.id, res) >= need)
                && offered
                    .iter()
                    .all(|&(res, amt)| offer_avail_for(p.id, res) >= amt)
        })
        .map(|p| p.id)
        .collect();
    if eligible.is_empty() {
        return Err(format!(
            "No single empire on {} can supply all these resources: ask for fewer",
            empire_label(state, other)
        ));
    }
    Ok(eligible)
}

fn check_resource_terms_accept(
    state: &GameState,
    accepter: PlayerId,
    p: &PeaceProposal,
) -> Result<(), String> {
    let proposer_techs = &state.player(p.proposer).techs;
    let accepter_techs = &state.player(accepter).techs;
    for term in &p.resources {
        let rname = crate::resources::name(term.resource);
        if !crate::resources::known_to(state.setup.rule_experiments, term.resource, accepter_techs)
        {
            return Err(format!("You have not revealed {rname} yet"));
        }
        if !crate::resources::known_to(state.setup.rule_experiments, term.resource, proposer_techs)
        {
            return Err(format!(
                "{} not revealed {rname} yet",
                with_has(crate::data::faction_name(state.player(p.proposer).faction))
            ));
        }
        if term.amount < 0 {
            let need = -term.amount;
            let avail = available_resource_for_new_deal(state, accepter, term.resource)
                + crate::resources::renewal_credit(
                    state,
                    accepter,
                    p.proposer,
                    term.resource,
                    Some(accepter),
                );
            if avail < need {
                return Err(format!(
                    "Accepting this offer leases {need} {rname}; you have {avail} spare {rname} to export"
                ));
            }
        }
    }
    Ok(())
}

/// Why a deal's strategic resource leases cannot be honoured at resolution.
fn deal_resources_short(
    state: &GameState,
    p: &PeaceProposal,
    accepter: PlayerId,
) -> Option<String> {
    let boundary_window = LEASE_RENEWAL_WINDOW.saturating_sub(1);
    for term in &p.resources {
        if term.amount == 0 {
            continue;
        }
        let (supplier, receiver, amount) = if term.amount > 0 {
            (p.proposer, accepter, term.amount)
        } else {
            (accepter, p.proposer, -term.amount)
        };
        let sp = state.player(supplier);
        let rp = state.player(receiver);
        let rname = crate::resources::name(term.resource);
        if !sp.alive
            || !rp.alive
            || !crate::resources::known_to(state.setup.rule_experiments, term.resource, &sp.techs)
            || !crate::resources::known_to(state.setup.rule_experiments, term.resource, &rp.techs)
            || crate::resources::renewable_exportable_spare_with_window(
                state,
                supplier,
                receiver,
                term.resource,
                None,
                boundary_window,
            ) < amount
        {
            return Some(format!(
                "{} could not supply {amount} {rname}",
                crate::data::faction_name(sp.faction)
            ));
        }
    }
    None
}

/// Cancel active GPT deals when either empire is eliminated or their teams are at War.
pub(crate) fn cancel_lapsed_gpt_deals_in(d: &mut DiplomacyState, state: &GameState) {
    let mut deals = std::mem::take(&mut d.gpt_deals);
    deals.retain(|deal| d.contract_live(state, deal.from, deal.to, deal.turns_left));
    d.gpt_deals = deals;
    let mut food = std::mem::take(&mut d.food_deals);
    food.retain(|deal| d.contract_live(state, deal.from, deal.to, deal.turns_left));
    d.food_deals = food;
}

/// Cancel active strategic resource leases when either empire is eliminated or their teams are at
/// War.
pub(crate) fn cancel_lapsed_resource_deals_in(d: &mut DiplomacyState, state: &GameState) {
    let mut deals = std::mem::take(&mut d.resource_deals);
    deals.retain(|deal| d.contract_live(state, deal.from, deal.to, deal.turns_left));
    d.resource_deals = deals;
}

/// Whether `team` currently owes active net Gold-per-turn to `other`.
pub fn owes_gpt_to(state: &GameState, d: &DiplomacyState, team: TeamId, other: TeamId) -> bool {
    let net: i32 = d
        .gpt_deals
        .iter()
        .filter(|g| g.turns_left > 0)
        .map(|g| {
            let tf = state.team_of(g.from);
            let tt = state.team_of(g.to);
            if tf == team && tt == other {
                g.gold_per_turn
            } else if tf == other && tt == team {
                -g.gold_per_turn
            } else {
                0
            }
        })
        .sum();
    net > 0
}

/// Declaring War while owing active net GPT to the target is a visible betrayal (20 turns).
fn record_gpt_war_betrayal(
    d: &mut DiplomacyState,
    state: &GameState,
    declarer: TeamId,
    victim: TeamId,
    turn: u32,
    events: &mut Vec<Event>,
) {
    if !owes_gpt_to(state, d, declarer, victim) {
        return;
    }
    let until = turn + BETRAYAL_TURNS;
    if d.betrayals
        .iter()
        .any(|b| b.by == declarer && b.against == victim && b.turn == turn)
    {
        return;
    }
    let betrayal = Betrayal {
        by: declarer,
        against: victim,
        turn,
        until,
    };
    d.betrayals.push(betrayal.clone());
    events.push(Event::AllianceBetrayed { betrayal });
}

/// Cancel active GPT deals on `state` (called before economy resolution).
pub(crate) fn cancel_lapsed_gpt_deals(state: &mut GameState) {
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    cancel_lapsed_gpt_deals_in(&mut d, state);
    state.diplomacy = Some(d);
}

/// Open Borders end when the pair goes to War, signs an Alliance (which includes passage), or a
/// team is eliminated. Run after every change of relation at a boundary.
fn close_lapsed_borders(
    d: &mut DiplomacyState,
    state: &GameState,
    turn: u32,
    events: &mut Vec<Event>,
) {
    let open = std::mem::take(&mut d.open_borders);
    for (a, b) in open {
        let reason = if !state.team_alive(a) || !state.team_alive(b) {
            Some("Team eliminated")
        } else {
            match d.relation(a, b).map(|r| r.state) {
                Some(RelationState::War) | None => Some("They went to War"),
                Some(RelationState::Alliance) => {
                    Some("They signed an Alliance, which includes passage")
                }
                Some(RelationState::Peace) => None,
            }
        };
        match reason {
            Some(reason) => events.push(Event::BordersClosed {
                a,
                b,
                effective_turn: turn,
                reason: reason.into(),
            }),
            None => {
                d.open_borders.insert((a, b));
            }
        }
    }
}

fn cooldown(d: &mut DiplomacyState, p: &PeaceProposal, turn: u32) {
    if p.kind == TreatyKind::Peace && crate::limited_wars::counting_down(d, p.from, p.to) {
        return;
    }
    let wait = match p.kind {
        TreatyKind::Peace => PEACE_OFFER_COOLDOWN_TURNS,
        TreatyKind::OpenBorders | TreatyKind::Alliance | TreatyKind::Trade => {
            DEAL_OFFER_COOLDOWN_TURNS
        }
    };
    d.peace_cooldowns
        .retain(|c| (c.from, c.to, c.kind) != (p.from, p.to, p.kind));
    d.peace_cooldowns.push(PeaceCooldown {
        from: p.from,
        to: p.to,
        retry_turn: turn + wait,
        kind: p.kind,
    });
    d.peace_cooldowns.sort_by_key(|c| (c.from, c.to, c.kind));
}

/// The state in which `to` weighs a new offer from `from`: a counter-offer replaces `to`'s own
/// open offer, so what that offer had reserved is free again.
pub fn as_countered(
    state: &GameState,
    from: TeamId,
    to: TeamId,
) -> std::borrow::Cow<'_, GameState> {
    let theirs = |p: &PeaceProposal| p.from == to && p.to == from;
    if !state
        .diplomacy
        .as_ref()
        .is_some_and(|d| d.proposals.iter().any(theirs))
    {
        return std::borrow::Cow::Borrowed(state);
    }
    let mut state = state.clone();
    if let Some(d) = &mut state.diplomacy {
        d.proposals.retain(|p| !theirs(p));
    }
    std::borrow::Cow::Owned(state)
}

/// Refuse a diplomatic payment the empire cannot make from its current treasury.
fn afford(state: &GameState, player: PlayerId, cost: i32, what: &str) -> Result<(), String> {
    let gold = state.player(player).gold;
    // The Inca have no Gold, so they cannot pay their way out of an Alliance's first turns.
    if cost > 0
        && crate::data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(player).faction,
        )
    {
        return Err(format!(
            "You use no Gold, so you can't break an Alliance in its first {ALLIANCE_PROTECTED_TURNS} turns."
        ));
    }
    if gold < cost {
        return Err(format!(
            "{what} costs {cost} Gold; you have {gold} (need {} more)",
            cost - gold
        ));
    }
    Ok(())
}
/// Gold for leaving an Alliance with the exit taking effect in `effective`: the breach cost
/// inside the protected window, nothing after it.
pub fn leave_cost(r: &Relation, effective: u32) -> i32 {
    r.security
        .as_ref()
        .filter(|t| effective < t.protected_until)
        .map_or(0, |_| TreatyKind::Alliance.breach_cost())
}
/// Whether this order, taking effect in `effective`, betrays an Alliance: leaving inside the
/// protected window, or declaring war on the ally at any time.
pub fn betrays(d: &DiplomacyState, team: TeamId, o: &Order, effective: u32) -> bool {
    let other = match o {
        Order::BreakTreaty {
            with,
            agreement: Agreement::Security,
        } => *with,
        Order::DeclareWar { against, .. } => *against,
        _ => return false,
    };
    d.relation(team, other)
        .filter(|r| r.state == RelationState::Alliance)
        .and_then(|r| r.security.as_ref())
        .is_some_and(|t| matches!(o, Order::DeclareWar { .. }) || effective < t.protected_until)
}

/// Full betrayal check including war-defaulting an active net GPT obligation.
pub fn betrays_in(
    state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    o: &Order,
    effective: u32,
) -> bool {
    if betrays(d, team, o, effective) {
        return true;
    }
    matches!(o, Order::DeclareWar { against, .. } if owes_gpt_to(state, d, team, *against))
}
/// "Celts won't ally with Rome until turn 72: betrayed on turn 52".
pub fn refusal_reason(state: &GameState, b: &Betrayal) -> String {
    format!(
        "{} won't ally with {} until turn {}: betrayed on turn {}",
        empire_label(state, b.against),
        empire_label(state, b.by),
        b.until,
        b.turn
    )
}
/// The treaty an order would sign (Peace when it signs none), for its per-turn upkeep.
fn signed_kind(d: &DiplomacyState, o: &Order) -> TreatyKind {
    match o {
        Order::ProposeTreaty { kind, .. } => *kind,
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => d
            .proposals
            .iter()
            .find(|p| p.id == *proposal)
            .map_or(TreatyKind::Peace, |p| p.kind),
        _ => TreatyKind::Peace,
    }
}
fn check_guarantee(
    planning_turn: u32,
    r: &Relation,
    state: &GameState,
    other: TeamId,
) -> Result<(), String> {
    if planning_turn < r.guarantee_until {
        Err(format!(
            "Peace with {} holds through turn {}; earliest War: turn {}",
            empire_label(state, other),
            r.guarantee_until - 1,
            r.guarantee_until
        ))
    } else {
        Ok(())
    }
}
/// The faction-first empire name used by the UI; personal names distinguish duplicate factions.
pub(crate) fn empire_label(state: &GameState, team: TeamId) -> String {
    state
        .team_members(team)
        .into_iter()
        .map(|id| member_label(state, id))
        .fold(Vec::<String>::new(), |mut names, name| {
            // A permanent team of one faction reads "Germany", not "Germany & Germany".
            if !names.contains(&name) {
                names.push(name);
            }
            names
        })
        .join(" & ")
}
/// One empire's part of its team's `empire_label`.
fn member_label(state: &GameState, id: PlayerId) -> String {
    let p = state.player(id);
    let faction = crate::data::faction_name(p.faction);
    if state
        .players
        .iter()
        .any(|o| o.team != p.team && o.faction == p.faction)
    {
        format!("{faction} · {}", p.name)
    } else {
        faction.to_string()
    }
}
/// What a reader in `viewers` may call `team`: its `empire_label`, or "an unknown empire" while any
/// of them hasn't met it (first-contact rule: an unmet empire is never named).
pub(crate) fn empire_label_seen(
    state: &GameState,
    d: &DiplomacyState,
    viewers: &[TeamId],
    team: TeamId,
) -> String {
    if viewers.iter().all(|&v| d.met(v, team)) {
        empire_label(state, team)
    } else {
        "an unknown empire".into()
    }
}

/// Everyone `me` has a running deal with (goods, Gold a turn or Food).
pub(crate) fn running_deal_partners(
    state: &GameState,
    d: &DiplomacyState,
    me: PlayerId,
) -> BTreeSet<PlayerId> {
    let gold = d.gpt_deals.iter().map(|g| (g.from, g.to, g.turns_left));
    let goods = d
        .resource_deals
        .iter()
        .map(|r| (r.from, r.to, r.turns_left));
    let food = d.food_deals.iter().map(|f| (f.from, f.to, f.turns_left));
    gold.chain(goods)
        .chain(food)
        .filter(|&(from, to, left)| {
            (from == me || to == me) && d.contract_live(state, from, to, left)
        })
        .map(|(from, to, _)| if from == me { to } else { from })
        .collect()
}

/// `DiplomacyView::blocked_partners`.
fn blocked_partners(state: &GameState, d: &DiplomacyState, me: PlayerId) -> Vec<PlayerId> {
    running_deal_partners(state, d, me)
        .into_iter()
        .filter(|&p| !crate::roads::commercial_connected(state, me, p))
        .collect()
}

/// A people that reads as plural ("The Mongols win"): `app/src/plural.ts`.
pub fn plural_people(name: &str) -> bool {
    ["Mongols", "Celts", "Aztecs", "Inca", "Barbarians"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// Whether an empire's or team's name takes a plural verb (TS `pluralName`): a plural people, or several empires.
pub fn plural_name(name: &str) -> bool {
    plural_people(name) || name.contains(" & ")
}

/// "Mongols have", "Sparta has".
fn with_has(name: &str) -> String {
    format!("{name} {}", if plural_name(name) { "have" } else { "has" })
}

/// TS `possessiveOf`: "Mongols'", "Sparta's".
pub fn possessive_of(name: &str) -> String {
    if name.ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

/// A label at the start of a sentence.
fn capitalized(label: &str) -> String {
    let mut chars = label.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
fn check_kind(r: &Relation, kind: TreatyKind) -> Result<(), String> {
    match (kind, r.state) {
        (TreatyKind::Alliance, RelationState::Peace) | (TreatyKind::Peace, RelationState::War) => {
            Ok(())
        }
        (TreatyKind::Alliance, RelationState::War) => {
            Err("You or an ally are at War with them: make Peace first".into())
        }
        (TreatyKind::Alliance, RelationState::Alliance) => {
            Err("You are already allied with them".into())
        }
        (TreatyKind::Peace, _) => Err("Peace offers require War".into()),
        (TreatyKind::OpenBorders, RelationState::Peace) => Ok(()),
        (TreatyKind::OpenBorders, RelationState::War) => {
            Err("You are at War with them: make peace before Open Borders".into())
        }
        (TreatyKind::OpenBorders, RelationState::Alliance) => {
            Err("You are allied with them: an Alliance already lets your units pass".into())
        }
        (TreatyKind::Trade, RelationState::Peace | RelationState::Alliance) => Ok(()),
        (TreatyKind::Trade, RelationState::War) => {
            Err("You are at War with them: make peace before trading".into())
        }
    }
}
/// `check_kind`, plus Open Borders that are already open.
fn check_kind_in(d: &DiplomacyState, r: &Relation, kind: TreatyKind) -> Result<(), String> {
    check_kind(r, kind)?;
    if kind == TreatyKind::OpenBorders && d.borders_open(r.a, r.b) {
        return Err("You already have Open Borders with them".into());
    }
    Ok(())
}
/// The Gold an order costs the ordering empire: breaking an Alliance inside its protected window,
/// or the Gold a deal makes it pay (offering Gold, or accepting an offer that asks for Gold).
pub fn order_cost(
    _state: &GameState,
    d: &DiplomacyState,
    team: TeamId,
    o: &Order,
    effective: u32,
) -> i32 {
    match o {
        Order::BreakTreaty {
            with,
            agreement: Agreement::Security,
        }
        | Order::DeclareWar {
            against: with,
            breach: true,
        } => d
            .relation(team, *with)
            .filter(|r| r.state == RelationState::Alliance)
            .map_or(0, |r| leave_cost(r, effective)),
        Order::ProposeTreaty { gold, .. } => (*gold).max(0),
        Order::RespondToProposal {
            proposal,
            accept: true,
            ..
        } => d
            .proposals
            .iter()
            .find(|p| p.id == *proposal)
            .map_or(0, |p| (-p.gold).max(0)),
        _ => 0,
    }
}
/// Pay a diplomatic Gold cost for breaking an Alliance early. Orders and
/// activations are refused when unaffordable, so the treasury never goes negative here.
pub(crate) fn pay(
    state: &mut GameState,
    player: PlayerId,
    gold: i32,
    cause: &str,
    treaty_id: Option<u32>,
    effective_turn: u32,
    events: &mut Vec<Event>,
) {
    if gold == 0 {
        return;
    }
    state.player_mut(player).gold -= gold;
    events.push(Event::TreatyPayment {
        player,
        gold,
        cause: cause.into(),
        treaty_id,
        effective_turn,
    });
}
/// Limited wars: settlements move cities and can end an empire after the boundary has run, so end
/// the treaties and offers that no longer stand now, before anyone plans or pays for them.
pub(crate) fn tidy_after_settlements(state: &mut GameState, turn: u32, events: &mut Vec<Event>) {
    let Some(mut d) = state.diplomacy.take() else {
        return;
    };
    end_dead_alliances(&mut d, state, turn, events);
    close_lapsed_borders(&mut d, state, turn, events);
    cancel_lapsed_gpt_deals_in(&mut d, state);
    cancel_lapsed_resource_deals_in(&mut d, state);
    for p in std::mem::take(&mut d.proposals) {
        let reason = if state.team_alive(p.from) && state.team_alive(p.to) {
            // Nor can anyone sign an offer whose proposer fell or whose cities just went home.
            crate::limited_wars::stale(state, &p, &BTreeSet::new())
        } else {
            Some("A team was eliminated".into())
        };
        match reason {
            None => d.proposals.push(p),
            Some(reason) => events.push(Event::ProposalInvalidated {
                proposal: proposal_for_event(&d, p),
                effective_turn: turn,
                reason,
            }),
        }
    }
    for call in std::mem::take(&mut d.calls) {
        match call_void_reason(state, &d, &call) {
            None => d.calls.push(call),
            Some(reason) => events.push(Event::CallLapsed {
                call,
                effective_turn: turn,
                reason,
            }),
        }
    }
    state.diplomacy = Some(d);
}

/// Alliances end when either team is eliminated.
fn end_dead_alliances(
    d: &mut DiplomacyState,
    state: &GameState,
    turn: u32,
    events: &mut Vec<Event>,
) {
    for r in &mut d.relations {
        if r.state != RelationState::Alliance || (state.team_alive(r.a) && state.team_alive(r.b)) {
            continue;
        }
        let Some(t) = r.security.take() else {
            continue;
        };
        r.state = RelationState::Peace;
        r.effective_turn = turn;
        // Elimination does not change the recorded Peace truce.
        r.version += 1;
        events.push(Event::TreatyEnded {
            treaty_id: t.id,
            a: r.a,
            b: r.b,
            effective_turn: turn,
            reason: "Team eliminated".into(),
        });
    }
}

pub fn shares_sight(r: &Relation) -> bool {
    r.state == RelationState::Alliance
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionExplanation {
    pub score: Option<i32>,
    pub reasons: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomaticReply {
    pub proposal: PeaceProposal,
    pub accepted: bool,
    pub effective_turn: u32,
}
/// Explanations are a receipt, not part of a diplomatic action's legality or cost.
pub fn same_action(a: &Order, b: &Order) -> bool {
    match (a, b) {
        (
            Order::RespondToProposal {
                proposal: a,
                accept: aa,
                ..
            },
            Order::RespondToProposal {
                proposal: b,
                accept: ba,
                ..
            },
        ) => a == b && aa == ba,
        _ => a == b,
    }
}
