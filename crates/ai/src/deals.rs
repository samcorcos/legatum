//! Deals (rules 61, `GameSetup::deals`): how the AI uses Gold in offers, Gold gifts and Open
//! Borders. Everything here is reached only when `DiplomacyView::deals` is on, so games without
//! deals (simulations, the hill climb, old saves) plan exactly as before.
//!
//! - A losing AI buys a truce: its Peace offer carries a share of its treasury, and it pays a
//!   reasonable price it is asked for (`truce_offer`, `truce_cap`).
//! - A winning AI charges for Peace: it refuses a Peace that pays less than half its price and
//!   offers Peace that asks for the price (`tribute`).
//! - Coalition Gold: Normal gives a little Gold to a partner at War with the leader it fights
//!   (`plan_coalition_gift`).
//! - Open Borders with a useful, harmless neighbour at Peace, never with a threat, ended when the
//!   partner becomes one (`open_borders_score`, `borders_threat`).
//!
//! Every number is read from the AI's own view: public armies and treasuries, visible units.
use crate::diplomacy::{TreatyBudget, nearest_known, strength};
use crate::market;
use crate::market::LOT;
use crate::scripted::Planner;
use crate::supply::PLAN_TURNS;
use crate::supply_value;
use legatum_core::diplomacy::{
    MAX_DEAL_GOLD, MAX_DEAL_GPT, PeaceProposal, ProposalId, RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::industry::SMALL_COST;
use legatum_core::resources::Resource;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{
    CityId, Hex, Order, PlayerId, PlayerView, SupplyKind, TeamId, UnitId, UnitKind,
};
use std::collections::{BTreeMap, BTreeSet};

/// Typed, decisive reason why an AI refused a deal at the veto branch that rejected it.
///
/// Only public or mutual-relationship causes are represented; private AI internals (upkeep,
/// income, hidden war plans, campaign targets, threat models, mixed score refusals) return
/// `None` so callers fall back to a neutral refusal.
///
/// Callers presenting a reason to the requesting player must gate it against the requester's
/// own [`PlayerView`] via [`DealRefusalReason::text_for_requester`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DealRefusalReason {
    /// Requester betrayed the target (broken alliance or war default on a treaty).
    BrokenPact,
    /// Requester is close to winning (`near_winner` veto in Alliance scoring).
    NearVictory,
    /// Requester is the strict public VP leader (`strict_leader(0)` veto in Open Borders).
    VictoryLeader,
    /// Requester's public army is stronger than the target's and the decisive target-team city
    /// is within `NEIGHBOUR_HEXES` of the decisive requester-team anchor.
    StrongerNearbyArmy {
        target_city_id: CityId,
        target_city_owner: PlayerId,
        target_city_pos: Hex,
        requester_pos: Hex,
    },
    /// Requester has a military (non-Scout) unit within 5 hexes of one of the target player's
    /// own cities.
    ForcesNearBorders {
        target_city_id: CityId,
        target_city_owner: PlayerId,
        target_city_pos: Hex,
        unit_id: UnitId,
        unit_pos: Hex,
    },
    /// Target never pays Gold per turn for this treaty kind (Alliance or Open Borders).
    NoGptPayment,
}

impl DealRefusalReason {
    /// Plain-language refusal reason if and only if the underlying fact is verifiable from
    /// `requester`'s own fogged [`PlayerView`]. Returns `None` when the fact depends on
    /// information hidden from `requester` (such as a fogged target city) or when the
    /// requester-visible facts do not establish the stated reason.
    pub fn text_for_requester(
        self,
        requester: &PlayerView,
        target_team: TeamId,
    ) -> Option<&'static str> {
        match self {
            Self::BrokenPact => requester
                .diplomacy
                .betrayals
                .iter()
                .any(|b| b.by == requester.team && b.against == target_team)
                .then_some("They do not trust you after a broken pact."),
            Self::NearVictory => requester
                .standings
                .iter()
                .find(|s| s.team == requester.team)
                .is_some_and(|s| s.target > 0 && s.vp.saturating_mul(100) / s.target >= 60)
                .then_some("You are too close to winning."),
            Self::VictoryLeader => {
                let pct = |s: &legatum_core::view::TeamStanding| s.vp * 100 / s.target.max(1);
                let alive =
                    |team: TeamId| requester.players.iter().any(|p| p.team == team && p.alive);
                let own = requester
                    .standings
                    .iter()
                    .find(|s| s.team == requester.team && s.target > 0)?;
                let strict = alive(requester.team)
                    && requester
                        .standings
                        .iter()
                        .all(|s| s.team == requester.team || !alive(s.team) || pct(s) < pct(own));
                strict.then_some("You lead the victory race.")
            }
            Self::StrongerNearbyArmy {
                target_city_id,
                target_city_owner,
                target_city_pos,
                requester_pos,
            } => {
                let target_city_visible = requester.cities.iter().any(|c| {
                    c.id == target_city_id
                        && c.owner == target_city_owner
                        && requester.team_of(c.owner) == target_team
                        && c.pos == target_city_pos
                });
                let requester_anchor_visible = requester.cities.iter().any(|c| {
                    requester.team_of(c.owner) == requester.team && c.pos == requester_pos
                }) || requester.units.iter().any(|u| {
                    !u.owner.is_barbarian()
                        && requester.team_of(u.owner) == requester.team
                        && u.military
                        && u.kind != UnitKind::Scout
                        && u.pos == requester_pos
                });
                let near_city = target_city_pos.distance(requester_pos) <= NEIGHBOUR_HEXES;
                let stronger =
                    strength(requester, requester.team) > strength(requester, target_team);
                (target_city_visible && requester_anchor_visible && near_city && stronger)
                    .then_some("Your army nearby is too strong.")
            }
            Self::ForcesNearBorders {
                target_city_id,
                target_city_owner,
                target_city_pos,
                unit_id,
                unit_pos,
            } => {
                let target_city_visible = requester.cities.iter().any(|c| {
                    c.id == target_city_id
                        && c.owner == target_city_owner
                        && requester.team_of(c.owner) == target_team
                        && c.pos == target_city_pos
                });
                let unit_visible = requester.units.iter().any(|u| {
                    u.id == unit_id
                        && !u.owner.is_barbarian()
                        && requester.team_of(u.owner) == requester.team
                        && u.military
                        && u.kind != UnitKind::Scout
                        && u.pos == unit_pos
                });
                (target_city_visible && unit_visible && target_city_pos.distance(unit_pos) <= 5)
                    .then_some("Your forces are too close to their borders.")
            }
            Self::NoGptPayment => Some("They won't pay Gold per turn for this."),
        }
    }
}

/// Internal veto outcome from treaty or deal scoring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreatyVeto {
    Public(DealRefusalReason),
    /// Unaffordable positive-upkeep Alliance on a non-bankrupt, baseline-solvent empire.
    /// Can be rescued in `deal_response_with_veto` by at least `floor_gold`
    /// (`TREATY_RUNWAY_TURNS * upkeep`, purely public) in upfront lump-sum Gold.
    /// `base_score` is the Alliance score without the +50 unaffordable surcharge
    /// (still including ordinary upkeep).
    NeedsUpkeepFunding {
        floor_gold: i32,
        base_score: i32,
    },
    Private,
}

impl TreatyVeto {
    pub(crate) fn public_reason(self) -> Option<DealRefusalReason> {
        match self {
            Self::Public(reason) => Some(reason),
            Self::NeedsUpkeepFunding { .. } | Self::Private => None,
        }
    }
}

/// Result of asking an AI what Gold term makes a treaty offer acceptable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DealSuggestion {
    /// The AI will accept with `gold` on the offer (positive = proposer pays AI,
    /// negative = AI pays proposer, zero = no Gold). `affordable` is true when
    /// `gold <= max_payer_gold` (always true when `gold <= 0`).
    Accepted { gold: i32, affordable: bool },
    /// The AI will not accept at any Gold within `[-MAX_DEAL_GOLD..=MAX_DEAL_GOLD]`
    /// for the selected Gold-per-turn term. `reason` is an optional typed public/mutual
    /// refusal cause from the decisive veto branch.
    Refused { reason: Option<DealRefusalReason> },
    /// Very Easy's seeded inattention (`difficulty::order_lapses`) drops the response order this turn,
    /// so the AI would not answer on this turn regardless of Gold.
    NoAnswer,
    /// This AI policy does not support live deal quoting (for example custom or stub brains
    /// inheriting the default `Brain::suggest_deal_gold` implementation). Callers must show
    /// unavailable pricing rather than a refusal.
    Unavailable,
}

/// Our side's army against theirs at or below this percent: we are losing the war.
pub(crate) const LOSING_PERCENT: i32 = 70;
/// Our side's army against theirs at or above this percent (and none of our cities in danger):
/// we are winning it. 100 / 150 is below `LOSING_PERCENT`, so the side we beat reads itself as
/// losing and will pay.
pub(crate) const WINNING_PERCENT: i32 = 150;
/// A losing AI's Peace offer pays this percent of the Gold it has free...
pub(crate) const TRUCE_OFFER_PERCENT: i32 = 20;
/// ...up to this much.
pub(crate) const TRUCE_OFFER_MAX: i32 = 200;
/// A losing AI pays at most this percent of its free Gold for a Peace it is asked to pay for...
pub(crate) const TRUCE_PAY_PERCENT: i32 = 33;
/// ...and never more than this.
pub(crate) const TRUCE_PAY_MAX: i32 = 300;
/// A Normal AI fighting 2+ living rivals pays at most this percent of its spendable Gold
/// (above deficit reserve and any live Swiss VP hoard) to buy peace with a secondary rival...
pub(crate) const TWO_FRONT_TRUCE_PAY_PERCENT: i32 = 25;
/// ...and never more than this.
pub(crate) const TWO_FRONT_TRUCE_PAY_MAX: i32 = 200;
/// A winning AI asks this percent of the loser's public treasury for Peace...
pub(crate) const TRIBUTE_PERCENT: i32 = 25;
/// ...up to this much.
pub(crate) const TRIBUTE_MAX: i32 = 250;
/// Smaller sums are not worth haggling over: the offer goes out (or is judged) as plain Peace.
pub(crate) const MIN_DEAL_GOLD: i32 = 20;
/// Gold of a deal worth one point of treaty score (as `TREATY_GOLD_PER_POINT` prices upkeep).
const GOLD_PER_POINT: i32 = 10;
/// Small 1-turn drift tolerance when answering a freshly-arrived incoming Peace proposal
/// so a "What would it take?" quote from Turn T is not flipped
/// to a decline on Turn T+1 by minor treasury, strength, or border-retreat shifts (#2239).
const FRESH_PEACE_CAP_GRACE_PERCENT: i32 = 10;
const FRESH_PEACE_CAP_GRACE_MIN: i32 = 2;
const FRESH_PEACE_SCORE_GRACE: i32 = 5;
/// Turns since our last recorded attack on an enemy within which that war front is still active.
const QUIET_WAR_FIGHT_WINDOW: u32 = 5;
/// AI discount rate for 30-turn Gold per turn relative to lump-sum Gold: 80%.
/// With `GPT_DEAL_TURNS == 30`, 1 GPT over 30 turns is valued at `24` lump-sum Gold.
pub const GPT_DISCOUNT_PERCENT: i32 = 80;
/// Standalone Trade incoming GPT discount (70%: 21 lump Gold per 1 GPT over 30 turns), strictly
/// below outgoing GPT face value (100%: 30 lump Gold per 1 GPT) to block Gold ↔ GPT loan arbitrage.
pub const TRADE_INCOMING_GPT_PERCENT: i32 = 70;
/// Standalone Trade outgoing GPT valuation (100%: 30 lump Gold per 1 GPT over 30 turns).
pub const TRADE_OUTGOING_GPT_PERCENT: i32 = 100;
/// The least income a turn the AI measures its treasury by.
const SMALL_INCOME: i32 = 20;
/// The most uses of a material the AI offers to buy or sell in one deal.
const MAX_LOTS: i32 = market::MOST / LOT;
/// Friendly ask discount for an Ally (still above what the AI itself bids, `market::Purse`).
const ALLY_ASK_DISCOUNT_PERCENT: i32 = 85;
/// The most the AI pays a threat for a material, in percent of its price at the market: below
/// that, the saving is worth the Gold the threat gets.
const THREAT_PRICE_PERCENT: i32 = 80;
/// Maximum share of free Gold an AI spends on a standalone Trade (buying resources or lending).
const TRADE_PAY_PERCENT: i32 = 25;
const TRADE_PAY_MAX: i32 = 200;
/// Maximum share of available positive net GPT an AI commits to a standalone Trade.
const TRADE_GPT_PAY_PERCENT: i32 = 25;
const TRADE_GPT_PAY_MAX: i32 = 10;
/// Periodic surplus-selling cadence (turns) so AIs don't spam offers every single turn.
const TRADE_SELL_EVERY_TURNS: u32 = 3;
/// Two GPT covers one GPT of exports even at the seller's discounted bid for income.
const GRAIN_PRICE_GPT: i32 = 2;

/// Lump-sum Gold equivalent of `gold_per_turn` over `GPT_DEAL_TURNS` at the AI's 80% discount
/// rate (`10 GPT` -> `240` lump-sum Gold).
pub fn gpt_lump_equivalent(gold_per_turn: i32) -> i32 {
    gold_per_turn * (legatum_core::diplomacy::GPT_DEAL_TURNS as i32) * GPT_DISCOUNT_PERCENT / 100
}

/// Asymmetric lump-sum Gold valuation of `gpt_pays_us` for standalone `TreatyKind::Trade`:
/// incoming GPT (`> 0`) is discounted to 70% (`21` Gold/GPT), while outgoing GPT (`< 0`) is
/// priced at 100% (`30` Gold/GPT), preventing Gold ↔ GPT round-trip arbitrage.
pub fn trade_gpt_value(gpt_pays_us: i32) -> i32 {
    let pct = if gpt_pays_us >= 0 {
        TRADE_INCOMING_GPT_PERCENT
    } else {
        TRADE_OUTGOING_GPT_PERCENT
    };
    gpt_pays_us * (legatum_core::diplomacy::GPT_DEAL_TURNS as i32) * pct / 100
}
/// Coalition Gold goes out on turns divisible by this.
pub(crate) const GIFT_EVERY_TURNS: u32 = 5;
/// A coalition gift is this percent of the Gold above our reserve...
pub(crate) const GIFT_PERCENT: i32 = 10;
/// ...at most this much, and at least `MIN_GIFT`.
pub(crate) const GIFT_MAX: i32 = 50;
pub(crate) const MIN_GIFT: i32 = 10;
/// Minimum treasury kept during active war before paying mission `Deed::Gift` / `Deed::Subsidy`
/// so war chests are not drained to zero.
pub(crate) const WAR_GIFT_RESERVE: i32 = 100;
/// Open Borders score (`plan_diplomacy` sends any Peace or Alliance offer first).
const OPEN_BORDERS_SCORE: i32 = 5;
/// Gold paid for Open Borders when a mission needs a friend: an empire that gains nothing from
/// our passage refuses a free offer. Gold travels only by road, so the rest are asked for free.
const PASSAGE_GOLD: i32 = 40;
/// Slow retry cadence (turns) for outgoing 0-Gold Open Borders offers when `other` is likely to
/// refuse under public/visible `borders_threat_veto(Threat::Open)` rules, and for purchase offers
/// that `sale_likely_refused` holds back. Prime (> max 7 AI senders) so it never collides
/// permanently with `offer_slot_open`'s human-slot modulus.
pub(crate) const OPEN_BORDERS_SLOW_RETRY_TURNS: u32 = 29;
/// Turns before we repeat an Alliance offer that was refused, if nothing public has changed.
const ALLIANCE_RETRY_TURNS: u32 = 15;
/// Hexes from our nearest city within which a stronger empire is a neighbour to fear.
const NEIGHBOUR_HEXES: i32 = 10;
/// A useful partner's city lies between ours and a target no further than this.
const BETWEEN_REACH: i32 = 20;

/// Nearest `(distance, target_city, requester_pos)` pair from `v.team`'s cities to `other`'s
/// cities or units, with deterministic tie-breaking. Returns `None` if `v.team` has no cities
/// or `other` has no visible cities/units.
fn nearest_known_city_pair(v: &PlayerView, other: TeamId) -> Option<(i32, &CityView, Hex)> {
    let target_cities: Vec<&CityView> = v
        .cities
        .iter()
        .filter(|c| v.team_of(c.owner) == v.team)
        .collect();
    v.cities
        .iter()
        .filter(|c| v.team_of(c.owner) == other)
        .map(|c| (0u8, c.id.0, c.pos))
        .chain(
            v.units
                .iter()
                .filter(|u| !u.owner.is_barbarian() && v.team_of(u.owner) == other)
                .map(|u| (1u8, u.id.0, u.pos)),
        )
        .flat_map(|(kind, id, pos)| {
            target_cities
                .iter()
                .map(move |&city| (city.pos.distance(pos), city, kind, id, pos))
        })
        .min_by_key(|&(d, city, kind, id, _)| (d, city.id, kind, id))
        .map(|(d, city, _, _, pos)| (d, city, pos))
}

/// How strict a threat test is. Offering and accepting are stricter than ending, so a partner
/// near the line does not open and close its borders every few turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Threat {
    /// Refuse to open: an army stronger than ours nearby, the public leader at any score, or one
    /// military unit within five hexes of our cities.
    Open,
    /// End open borders: an army a quarter stronger than ours nearby, the leader at half its
    /// target or our diplomatic target, or three military units within three hexes.
    End,
}

/// Gold for a use worth one Production per turn, as the price of a Peace: to the side that gives it
/// up, and to the side that gets it, which counts at most [`MOST_WANT_GOLD`] for each 10. The rates of
/// ordinary deals (`market.rs`) before the treasury and the market's price change them.
const GIVE_GOLD_PER_PPT: i32 = 50;
const WANT_GOLD_PER_PPT: i32 = 40;
const MOST_WANT_GOLD: i32 = 240;

impl Planner<'_> {
    pub(crate) fn deals_on(&self) -> bool {
        self.view().diplomacy.deals
    }

    /// Our side's army as a percent of the side of `enemy` (public armies, allies included).
    pub(crate) fn war_balance(&self, enemy: TeamId) -> i32 {
        let v = self.view();
        let ours = self.war_side_strength(v.team, enemy, false);
        let theirs = self.war_side_strength(enemy, v.team, false);
        ours * 100 / theirs.max(1)
    }

    /// At War with `enemy` and losing it: its army presses one of our cities, a city is
    /// collapsing, or our side's army is at most `LOSING_PERCENT` of theirs.
    pub(crate) fn losing_war(&self, enemy: TeamId) -> bool {
        let v = self.view();
        v.teams_at_war(v.team, enemy)
            && (self.endangered_by(enemy)
                || self.collapsing()
                || self.war_balance(enemy) <= LOSING_PERCENT)
    }

    /// At War with `enemy` and winning it: our side's army is at least `WINNING_PERCENT` of
    /// theirs and none of our cities is in danger.
    pub(crate) fn winning_war(&self, enemy: TeamId) -> bool {
        let v = self.view();
        v.teams_at_war(v.team, enemy)
            && !self.endangered()
            && self.war_balance(enemy) >= WINNING_PERCENT
    }

    /// Gold we have free for deals this turn (`gold_left` already holds back what our open
    /// offers may still have to pay). On Normal, never dips into a live held Swiss VP hoard.
    pub(crate) fn deal_gold(&self) -> i32 {
        let free = self.gold_left.max(0);
        if self.difficulty == legatum_core::AiDifficulty::Normal && self.hoard_held() {
            let floor = legatum_core::goals::SWISS_HOARD_GOLD + (-self.planned_net_gold(0)).max(0);
            (free - floor).max(0)
        } else {
            free
        }
    }

    /// The Gold a turn our open offers promise.
    pub(crate) fn gpt_pending(&self) -> i32 {
        let v = self.view();
        let open = v.diplomacy.proposals.iter().filter(|p| p.proposer == v.me);
        open.map(|p| {
            let peace = crate::payment::ours(p.settlement.as_ref(), v.me);
            p.gold_per_turn.max(0) + peace.map_or(0, |c| c.gold_per_turn)
        })
        .sum()
    }

    /// Positive net Gold per turn available for new GPT deal commitments (excluding open outgoing
    /// offers, suspended contracts that can resume and commitments made this turn).
    pub(crate) fn available_gpt(&self) -> i32 {
        let v = self.view();
        let pending = self.gpt_pending();
        // The income forecast excludes payments on interrupted routes. Those
        // promises still count against our budget when the route reopens.
        let suspended = v
            .diplomacy
            .gpt_deals
            .iter()
            .filter(|g| {
                g.from == v.me && g.turns_left > 0 && v.diplomacy.blocked_partners.contains(&g.to)
            })
            .map(|g| g.gold_per_turn)
            .fold(0_i32, i32::saturating_add);
        v.economy
            .gold_per_turn
            .total
            .saturating_sub(suspended)
            .min(v.diplomacy.offer_gpt_cap.unwrap_or(i32::MAX))
            .saturating_sub(pending)
            .saturating_sub(self.gpt_committed)
            .max(0)
    }

    /// The Gold a losing AI's Peace offer carries: `TRUCE_OFFER_PERCENT` of its free Gold, at
    /// most `TRUCE_OFFER_MAX`; 0 when that is under `MIN_DEAL_GOLD`.
    pub(crate) fn truce_offer(&self) -> i32 {
        let gold = (self.deal_gold() * TRUCE_OFFER_PERCENT / 100).min(TRUCE_OFFER_MAX);
        if gold >= MIN_DEAL_GOLD { gold } else { 0 }
    }

    /// The GPT a losing AI's Peace offer carries when it lacks lump-sum Gold: `TRUCE_OFFER_PERCENT`
    /// of its available positive net GPT, capped so its discounted value stays within
    /// `TRUCE_OFFER_MAX`, or 0 when its discounted value is under `MIN_DEAL_GOLD`.
    pub(crate) fn truce_gpt_offer(&self) -> i32 {
        let unit = gpt_lump_equivalent(1).max(1);
        let gpt = (self.available_gpt() * TRUCE_OFFER_PERCENT / 100).min(TRUCE_OFFER_MAX / unit);
        if gpt_lump_equivalent(gpt) >= MIN_DEAL_GOLD {
            gpt
        } else {
            0
        }
    }

    /// The most a losing AI pays for a Peace it is asked to pay for.
    pub(crate) fn truce_cap(&self) -> i32 {
        (self.deal_gold() * TRUCE_PAY_PERCENT / 100).min(TRUCE_PAY_MAX)
    }

    /// Maximum lump-sum Gold Normal AI will pay to buy peace with a secondary rival in a
    /// two-front war (above deficit reserve and any live Swiss VP hoard, never while bankrupt).
    pub(crate) fn two_front_truce_cap(&self) -> i32 {
        if self.view().economy.bankruptcy.is_some() {
            return 0;
        }
        let spendable = (self.deal_gold() - self.deficit_reserve()).max(0);
        (spendable * TWO_FRONT_TRUCE_PAY_PERCENT / 100).min(TWO_FRONT_TRUCE_PAY_MAX)
    }

    /// Whether Normal AI in a two-front war (2+ living rivals at war) will accept a secondary
    /// rival's lump-sum Peace tribute demand to collapse the conflict back to a single front.
    pub(crate) fn pragmatic_two_front_tribute_ok(
        &self,
        other: TeamId,
        lump_cost: i32,
        gpt_cost: i32,
    ) -> bool {
        self.difficulty == legatum_core::AiDifficulty::Normal
            && gpt_cost == 0
            && lump_cost <= self.two_front_truce_cap()
            && self.view().teams_at_war(self.view().team, other)
            && !self.winning_war(other)
            && self.active_war_teams().len() >= 2
            && self.routed_plan().and_then(|p| p.kind.war_target()) != Some(other)
    }

    /// The most GPT a losing AI will commit for a Peace it is asked to pay for, respecting
    /// solvency (`available_gpt`) and the discounted `TRUCE_PAY_MAX` ceiling.
    pub(crate) fn truce_gpt_cap(&self) -> i32 {
        let unit = gpt_lump_equivalent(1).max(1);
        (self.available_gpt() * TRUCE_PAY_PERCENT / 100)
            .min(TRUCE_PAY_MAX / unit)
            .min(self.available_gpt())
    }

    /// What a winning AI asks of `enemy` for Peace: `TRIBUTE_PERCENT` of the smallest public
    /// treasury among its living empires (whichever of them accepts must afford it), at most
    /// `TRIBUTE_MAX`; 0 when that is under `MIN_DEAL_GOLD`.
    pub(crate) fn tribute(&self, enemy: TeamId) -> i32 {
        if self.no_gold() {
            return 0;
        }
        let v = self.view();
        let treasury = v
            .players
            .iter()
            .filter(|p| p.team == enemy && p.alive)
            .map(|p| p.gold)
            .min()
            .unwrap_or(0)
            .max(0);
        // A mission's tribute is asked in full, as far as the loser can pay it.
        let gold = (treasury * TRIBUTE_PERCENT / 100)
            .min(TRIBUTE_MAX)
            .max(self.mission_tribute().min(treasury));
        if gold >= MIN_DEAL_GOLD { gold } else { 0 }
    }

    /// The lump-sum Gold part of `offer_terms` (convenience for callers/tests checking lump-sum).
    #[cfg(test)]
    pub(crate) fn offer_gold(&self, to: TeamId, kind: TreatyKind) -> i32 {
        self.offer_terms(to, kind).0
    }

    /// Whether any living member of `team` uses no Gold (Inca Mit'a).
    pub(crate) fn team_has_no_gold(&self, team: TeamId) -> bool {
        let v = self.view();
        let off = v.rule_experiments.faction_rules_off;
        v.players
            .iter()
            .any(|p| p.team == team && p.alive && legatum_core::data::no_gold_rules(off, p.faction))
    }

    /// Whether every living member of `team` uses no Gold (Inca Mit'a).
    fn team_all_no_gold(&self, team: TeamId) -> bool {
        let v = self.view();
        let off = v.rule_experiments.faction_rules_off;
        let mut any_alive = false;
        for p in v.players.iter().filter(|p| p.team == team && p.alive) {
            any_alive = true;
            if !legatum_core::data::no_gold_rules(off, p.faction) {
                return false;
            }
        }
        any_alive
    }

    /// Whether either this empire (as proposer) or any living member of `other` (as recipient team)
    /// uses no Gold (Inca Mit'a), matching `crates/core/src/diplomacy.rs`'s `INCA_NO_GOLD_REASON`.
    pub(crate) fn no_gold_between(&self, other: TeamId) -> bool {
        self.no_gold() || self.team_has_no_gold(other)
    }

    /// Whether one of our own cities is genuinely about to fall to `enemy`: at <=50% HP (or
    /// Constantinople Walls <=60% on Normal) with `enemy`'s military units beside it (distance <=2,
    /// or <=3 when Byzantine Walls are failing) outweighing our local defense. Stricter than
    /// `endangered_by` so a coalition target cannot farm Peace tribute with a token probe.
    pub(crate) fn city_falling_to(&self, enemy: TeamId) -> bool {
        let v = self.view();
        if !v.teams_at_war(v.team, enemy) {
            return false;
        }
        self.ctx.own_cities.iter().any(|c| {
            let riders = self.byz_capital_riders(c) > 0;
            let byz_walls_failing = riders
                && self.difficulty == legatum_core::AiDifficulty::Normal
                && c.walls_max_hp > 0
                && c.walls_hp * 5 <= c.walls_max_hp * 3;
            let radius = if byz_walls_failing { 3 } else { 2 };
            (c.hp * 2 <= c.max_hp || byz_walls_failing)
                && self
                    .ctx
                    .enemy_units
                    .iter()
                    .filter(|e| {
                        e.military
                            && !e.owner.is_barbarian()
                            && v.team_of(e.owner) == enemy
                            && e.pos.distance(c.pos) <= radius
                    })
                    .map(|e| crate::analysis::threat_power(v, e))
                    .sum::<i32>()
                    > self.local_defense(c)
        })
    }

    /// Whether we refuse to pay Gold or GPT for Peace to `other` because `other` is the public
    /// coalition pact target (`v.diplomacy.pact`) and none of our cities is about to fall to it.
    /// Intentionally applies even when `pact.members` is empty: the view shows an empty pact
    /// against any clear public leader, and we never want to feed Peace tribute to that leader.
    /// Replies and quotes use `city_in_seen_danger` instead (`deal_response_with_veto`).
    pub(crate) fn refuses_pact_target_tribute(&self, other: TeamId) -> bool {
        self.is_pact_target(other) && !self.city_falling_to(other)
    }

    fn is_pact_target(&self, other: TeamId) -> bool {
        let pact = self.view().diplomacy.pact.as_ref();
        pact.is_some_and(|p| p.target == other)
    }

    /// Whether `other` has visible, reachable non-Scout military units exerting real local
    /// pressure against at least one of our team's cities (`pressure_5 >= city_power` or
    /// `pressure_2 * 2 >= city_power`).
    fn enemy_near_home_pressure(&self, other: TeamId) -> bool {
        let v = self.view();
        v.cities
            .iter()
            .filter(|c| !c.owner.is_barbarian() && v.team_of(c.owner) == v.team)
            .any(|c| {
                let mut pressure_5 = 0i32;
                let mut pressure_2 = 0i32;
                for u in self.ctx.enemy_units.iter().filter(|u| {
                    u.military
                        && u.kind != UnitKind::Scout
                        && !u.owner.is_barbarian()
                        && v.team_of(u.owner) == other
                }) {
                    let dist = u.pos.distance(c.pos);
                    if dist <= 5 && self.ctx.enemy_reachable(u, c.pos) {
                        let p = crate::analysis::threat_power(v, u);
                        pressure_5 += p;
                        if dist <= 2 {
                            pressure_2 += p;
                        }
                    }
                }
                let cp = crate::analysis::city_power(v, c);
                pressure_5 >= cp || pressure_2 * 2 >= cp
            })
    }

    /// Attributable damaged own city or recent recorded combat against `other`.
    fn war_front_damage_or_fight(&self, other: TeamId, war_effective_turn: u32) -> (bool, bool) {
        let v = self.view();
        let other_conflict_possible = self.active_war_teams().iter().any(|&t| t != other)
            || v.diplomacy.relations.iter().any(|r| {
                (r.a == v.team || r.b == v.team)
                    && !r.between(v.team, other)
                    && r.state == RelationState::Peace
                    && r.version >= 2
                    && v.turn.saturating_sub(r.effective_turn) <= 8
            });
        let damaged_own_city = self.ctx.own_cities.iter().any(|c| {
            (c.hp < c.max_hp || c.walls_hp < c.walls_max_hp)
                && (!other_conflict_possible
                    || self.ctx.enemy_units.iter().any(|u| {
                        u.military
                            && u.kind != UnitKind::Scout
                            && !u.owner.is_barbarian()
                            && v.team_of(u.owner) == other
                            && u.pos.distance(c.pos) <= 8
                    }))
        });
        let recent_fight = self
            .campaigns
            .plan
            .war_fights
            .get(&other)
            .is_some_and(|&turn| {
                turn >= war_effective_turn && v.turn.saturating_sub(turn) <= QUIET_WAR_FIGHT_WINDOW
            });
        (damaged_own_city, recent_fight)
    }

    /// Whether `other` exerts credible incoming military pressure on our home front (real
    /// per-city pressure, attributable damaged own city, recent recorded combat, or a city
    /// falling to `other`), independent of `ours_seen_by_them` or broad `endangered_by`.
    pub(crate) fn credible_incoming_pressure(&self, other: TeamId) -> bool {
        self.war_pressure(other) || self.city_falling_to(other)
    }

    /// `credible_incoming_pressure` without `city_falling_to`, which counts our own defenders.
    fn war_pressure(&self, other: TeamId) -> bool {
        let v = self.view();
        let Some(war) = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, other) && r.state == RelationState::War)
        else {
            return false;
        };
        let (damaged_own_city, recent_fight) =
            self.war_front_damage_or_fight(other, war.effective_turn);
        damaged_own_city || recent_fight || self.enemy_near_home_pressure(other)
    }

    /// Whether we would pay `other` for Peace, in a reply and in the price we quote: it presses us
    /// and it is really beating us. An empire with the larger army doesn't pay, nor does one that
    /// has just started this War, unless both sides can see one of its cities failing
    /// (`city_in_seen_danger`: `other` must not learn of our defenders from the price). Equal
    /// armies may pay to leave a second front (`pragmatic_two_front_tribute_ok`).
    pub(crate) fn pays_for_peace(&self, other: TeamId) -> bool {
        let v = self.view();
        self.city_in_seen_danger(other)
            || (self.war_pressure(other)
                && strength(v, v.team) <= strength(v, other)
                && !self.chose_fresh_war(other))
    }

    /// Whether our own Peace offer to `other` should carry Gold, beyond the army check: `other`
    /// itself did the harm, and if we declared this War we have badly lost it.
    fn owes_for_peace(&self, other: TeamId) -> bool {
        let v = self.view();
        let Some(war) = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, other) && r.state == RelationState::War)
        else {
            return false;
        };
        if war.declarers.contains(&v.team) && self.war_balance(other) > LOSING_PERCENT {
            return false;
        }
        // `war_front_damage_or_fight` can blame `other` for damage an earlier enemy left behind,
        // so damage counts here only with one of its units near that city.
        let hurt_by_them = self.ctx.own_cities.iter().any(|c| {
            (c.hp < c.max_hp || c.walls_hp < c.walls_max_hp)
                && self.ctx.enemy_units.iter().any(|u| {
                    u.military
                        && u.kind != UnitKind::Scout
                        && !u.owner.is_barbarian()
                        && v.team_of(u.owner) == other
                        && u.pos.distance(c.pos) <= 8
                })
        });
        hurt_by_them
            || self.war_front_damage_or_fight(other, war.effective_turn).1
            || self.enemy_near_home_pressure(other)
    }

    /// Whether the war front with `other` is quiet from `PlayerView` (and our own combat log):
    /// no real per-city reachable non-Scout pressure from `other`, no military (non-Scout) units
    /// of ours that `other` can see when our public army ratio qualifies for winning-side tribute
    /// (inside its territory or unobstructed `CITY_SIGHT` of its known cities, preventing Pillar 5
    /// fog leaks), no attributable damaged own city, and no recent recorded attacks (`war_fights`)
    /// against `other`.
    pub(crate) fn quiet_war_front(&self, other: TeamId) -> bool {
        let v = self.view();
        let Some(war) = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, other) && r.state == RelationState::War)
        else {
            return false;
        };
        let (damaged_own_city, recent_fight) =
            self.war_front_damage_or_fight(other, war.effective_turn);
        if damaged_own_city || recent_fight {
            return false;
        }
        let enemy_near_home = self.enemy_near_home_pressure(other);
        // Only count our own units that `other` can also observe (inside its territory or
        // unobstructed `CITY_SIGHT` of its known cities) so "What would it take?" quotes never
        // reveal hidden advancing armies beyond rival sight (Pillar 5), and only when our public
        // army ratio qualifies for winning-side tribute (`war_balance >= WINNING_PERCENT`).
        // Losing-side `offer_terms` and incoming `asks_us` demands separately require
        // `credible_incoming_pressure` (or previous-turn `credible_pressure_states` grace).
        let ours_seen_by_them = self.war_balance(other) >= WINNING_PERCENT
            && v.units.iter().any(|u| {
                !u.owner.is_barbarian()
                    && v.team_of(u.owner) == v.team
                    && u.military
                    && u.kind != UnitKind::Scout
                    && (v
                        .tile(u.pos)
                        .is_some_and(|t| t.owner.is_some_and(|o| v.team_of(o) == other))
                        || v.cities.iter().any(|c| {
                            !c.owner.is_barbarian()
                                && v.team_of(c.owner) == other
                                && u.pos.distance(c.pos) <= legatum_core::data::CITY_SIGHT
                                && legatum_core::los::blocker(c.pos, u.pos, |h| {
                                    v.tile(h).filter(|t| t.explored).and_then(|t| t.terrain)
                                })
                                .is_none()
                        }))
            });
        !(enemy_near_home || ours_seen_by_them)
    }

    /// The `(gold, gold_per_turn)` terms to put in our own offer of `kind` to `to`: positive pays,
    /// negative asks.
    pub(crate) fn offer_terms(&self, to: TeamId, kind: TreatyKind) -> (i32, i32) {
        if !self.deals_on() || self.no_gold_between(to) {
            return (0, 0);
        }
        if kind == TreatyKind::OpenBorders
            && self.lacks_friends()
            && self.has_trade_route(to)
            && self.deal_gold() >= PASSAGE_GOLD
        {
            return (PASSAGE_GOLD, 0);
        }
        if kind != TreatyKind::Peace {
            return (0, 0);
        }
        if self.winning_war(to) {
            if self.quiet_war_front(to) {
                return (0, 0);
            }
            (-self.tribute(to), 0)
        } else if self.losing_war(to) {
            if !self.credible_incoming_pressure(to) || self.refuses_pact_target_tribute(to) {
                return (0, 0);
            }
            let v = self.view();
            // Pay only to escape a War we are losing to this rival: its army must be the larger
            // one, and we don't pay our way out of a War we have only just started. Without a
            // reason to pay (`owes_for_peace`) the offer still goes out, with no Gold.
            if !self.city_falling_to(to)
                && (strength(v, v.team) >= strength(v, to)
                    || self.chose_fresh_war(to)
                    || !self.owes_for_peace(to))
            {
                return (0, 0);
            }
            let gold = self.truce_offer();
            if gold > 0 || !self.has_trade_route(to) {
                (gold, 0)
            } else {
                (0, self.truce_gpt_offer())
            }
        } else {
            (0, 0)
        }
    }

    /// What this AI can still put in a new deal: core's `DiplomacyView::spare_supply` less its
    /// open offers, what it has sold this turn and what it bought and has not used.
    pub(crate) fn available_resource(&self, resource: SupplyKind) -> i32 {
        let v = self.view();
        let pending: i32 = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == v.me)
            .flat_map(|p| {
                let pay = crate::payment::ours(p.settlement.as_ref(), v.me);
                let lump = pay.filter(|c| c.at_once);
                (p.resources.iter().copied()).chain(lump.and_then(|c| c.resource?.lump()))
            })
            .filter(|t| t.resource == resource && t.amount > 0)
            .map(|t| t.amount)
            .sum();
        let committed = self.resource_committed.get(&resource).copied().unwrap_or(0);
        let imports = self.campaigns.trades.imports(resource);
        (self.for_sale_by(v.me, resource) - pending - committed - imports).max(0)
    }

    fn for_sale_by(&self, player: PlayerId, resource: SupplyKind) -> i32 {
        self.view()
            .diplomacy
            .spare_supply
            .get(&player)
            .and_then(|m| m.get(&resource))
            .copied()
            .unwrap_or(0)
    }

    /// How much more Gold than usual this AI gives or asks for the same use, in percent. 100 until
    /// its free treasury is over [`PLAN_TURNS`] turns of income, then in proportion to it: a rich
    /// empire has less else to do with its Gold, so it pays more to get out of a tight spot.
    fn gold_worth_percent(&self) -> i32 {
        let v = self.view();
        let idle = i64::from(v.economy.gold) - i64::from(self.ordinary_gold_reserve());
        let usual = PLAN_TURNS * v.economy.gold_per_turn.total.max(SMALL_INCOME);
        (100 * idle / i64::from(usual)).max(100) as i32
    }

    /// What the market planner may spend and what Gold is worth to it (`market::plan`). It leaves
    /// a few turns of the army's upkeep, as the units that materials arm raise it next turn.
    pub(crate) fn purse(&self) -> market::Purse {
        market::Purse {
            reserve: self.gold_reserve().max(self.upkeep_runway()),
            percent: self.gold_worth_percent(),
        }
    }

    /// What our open offers ask for (`sign` -1) or promise (1) of `resource`.
    fn offered(&self, resource: SupplyKind, sign: i32) -> i32 {
        let v = self.view();
        v.diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == v.me)
            .flat_map(|p| p.resources.iter())
            .filter(|t| t.resource == resource)
            .map(|t| (t.amount * sign).max(0))
            .sum()
    }

    /// Production per turn, in thousandths, of the uses `amount` more of `resource` pays for (less
    /// when negative), after what this AI has bought, asked for and sold this turn. Bids and asks
    /// read the same curve at the same place, so no order of small deals beats one large one.
    fn lump_worth(&self, resource: SupplyKind, amount: i32) -> i32 {
        let settled = |m: &BTreeMap<SupplyKind, i32>| m.get(&resource).copied().unwrap_or(0);
        let already = self.offered(resource, -1) + settled(&self.resource_bought_committed)
            - settled(&self.resource_committed);
        supply_value::lump_milli_cached(self.view(), &self.supply_demand, resource, already, amount)
    }

    /// Maximum lump-sum Gold this AI pays for `amount` of `resource`: 0 when its stock and the
    /// income of the next turns cover everything it plans, and never more than the market takes.
    pub(crate) fn resource_buy_gold(&self, resource: SupplyKind, amount: i32) -> i32 {
        let bought = self.resource_bought_committed.get(&resource);
        let imports = self.campaigns.trades.imports(resource)
            + self.offered(resource, -1)
            + bought.copied().unwrap_or(0);
        let amount = amount.min(market::MOST - imports);
        if amount <= 0 {
            return 0;
        }
        let worth = |n| self.purse().bid(self.lump_worth(resource, n));
        let all = worth(amount);
        let Some(row) = market::row(self.view(), resource) else {
            return all;
        };
        // It could get any part of them at the market's price and do without the rest.
        (1..=amount)
            .map(|n| market::most_to_pay(row, imports, n).saturating_add(all - worth(n)))
            .fold(all, i32::min)
    }

    /// [`Self::resource_buy_gold`] from `other`. A threat gets our Gold only where it sells for
    /// clearly less than the market.
    fn bid_to(&self, other: TeamId, resource: SupplyKind, amount: i32) -> i32 {
        let bid = self.resource_buy_gold(resource, amount);
        match market::row(self.view(), resource) {
            Some(row) if self.borders_threat(other, Threat::Open) => {
                let price = legatum_core::market::buy_total(row.kind, row.q, amount);
                price.map_or(bid, |gold| {
                    bid.min((i64::from(gold) * i64::from(THREAT_PRICE_PERCENT) / 100) as i32)
                })
            }
            _ => bid,
        }
    }

    /// Whether this AI refuses to sell strategic resources to `other`: threats, leaders, teams
    /// holding victory, coalition/containment targets, teams fighting our living allies, or teams
    /// with an active betrayal against us.
    pub(crate) fn resource_sell_refused(&self, other: TeamId) -> bool {
        let v = self.view();
        if v.diplomacy
            .betrayals
            .iter()
            .any(|b| b.by == other && b.against == v.team && v.turn < b.until)
        {
            return true;
        }
        let near_or_holding_win = v
            .standings
            .iter()
            .any(|s| s.team == other && (s.victory_hold.is_some() || s.vp + 2 >= s.target));
        if near_or_holding_win {
            return true;
        }
        if v.diplomacy.pact.as_ref().is_some_and(|p| p.target == other)
            || self.diplomatic_target() == Some(other)
            || self.containment_target() == Some(other)
        {
            return true;
        }
        let fighting_our_ally = v.diplomacy.relations.iter().any(|r| {
            r.state == RelationState::War && (r.a == other || r.b == other) && {
                let foe = if r.a == other { r.b } else { r.a };
                v.players.iter().any(|p| p.team == foe && p.alive)
                    && v.diplomacy
                        .relations
                        .iter()
                        .any(|a| a.between(v.team, foe) && a.state == RelationState::Alliance)
            }
        });
        if fighting_our_ally {
            return true;
        }
        // Allies outside the runaway/target/betrayal checks above may buy strategic resources even
        // when they are strong neighbours; non-allies must pass the Open Borders threat check.
        let allied = v
            .diplomacy
            .relations
            .iter()
            .any(|r| r.between(v.team, other) && r.state == RelationState::Alliance);
        !allied && self.borders_threat(other, Threat::Open)
    }

    /// Minimum lump-sum Gold this AI takes from `other` for `amount` of `resource`: never less than
    /// the market pays, and always above `resource_buy_gold`, the 85% allied price included, so
    /// buying from it and selling back in one state never pays.
    pub(crate) fn resource_ask_gold(
        &self,
        other: TeamId,
        resource: SupplyKind,
        amount: i32,
    ) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let base = self.purse().ask(self.lump_worth(resource, -amount));
        let allied = self
            .view()
            .diplomacy
            .relations
            .iter()
            .any(|r| r.between(self.view().team, other) && r.state == RelationState::Alliance);
        let ask = if allied {
            (i64::from(base) * i64::from(ALLY_ASK_DISCOUNT_PERCENT) + 99) / 100
        } else {
            i64::from(base)
        } as i32;
        let sold = self.resource_committed.get(&resource);
        let exports = self.campaigns.trades.exports(resource)
            + self.offered(resource, 1)
            + sold.copied().unwrap_or(0);
        ask.max(market::least_to_take(
            self.view(),
            resource,
            exports,
            amount,
        ))
    }

    /// What `amount` of `resource` is worth to us as the price of a Peace: what we would lose by it,
    /// and never less than `floor` Gold for each 10. Nobody can trade it back and forth, so it
    /// needs no seller's margin.
    pub(crate) fn resource_give_gold(&self, resource: Resource, amount: i32, floor: i32) -> i32 {
        let up = |n: i32, by: i32| (n + by - 1) / by;
        let worth = SupplyKind::from_resource(resource)
            .map_or(0, |kind| self.lump_worth(kind, -amount) * GIVE_GOLD_PER_PPT);
        up(floor * amount, SMALL_COST).max(up(worth, 1000))
    }

    /// What `amount` of `resource` is worth to us as the price of a Peace, by the uses it pays for.
    /// It may come over 30 turns, so the world market's price and its limit on imports, which hold for
    /// what is bought in one turn, don't bound it.
    pub(crate) fn resource_want_gold(&self, resource: Resource, amount: i32) -> i32 {
        let Some(kind) = SupplyKind::from_resource(resource).filter(|_| amount > 0) else {
            return 0;
        };
        (self.lump_worth(kind, amount) * WANT_GOLD_PER_PPT / 1000)
            .min(MOST_WANT_GOLD * amount / SMALL_COST)
    }

    /// The Gold we would want for `per_turn` of our income of `resource`, over the 30 turns
    /// `supply_value` counts, by the uses it pays for.
    pub(crate) fn resource_income_gold(&self, resource: Resource, per_turn: i32) -> i32 {
        supply_value::own_loss_cached(self.view(), &self.supply_demand, resource, per_turn)
            * GIVE_GOLD_PER_PPT
    }

    /// Maximum lump-sum Gold this AI will pay out in a standalone `TreatyKind::Trade`.
    pub(crate) fn trade_lump_cap(&self) -> i32 {
        (self.deal_gold() * TRADE_PAY_PERCENT / 100).min(TRADE_PAY_MAX)
    }

    /// Maximum outgoing GPT this AI will commit in a standalone `TreatyKind::Trade`.
    pub(crate) fn trade_gpt_cap(&self) -> i32 {
        let available = self.available_gpt();
        (available * TRADE_GPT_PAY_PERCENT / 100)
            .min(TRADE_GPT_PAY_MAX)
            .min(available)
    }

    /// Whether `other` is currently our active military / invasion target: our routed war plan
    /// (`Campaign`, `Contain`, or `Snipe`), running offensive `Operation` (`Strike` or `Pin` war
    /// plan), active `Campaign`, `diplomatic_target`, or (at peace) `strike_against` / Sparta
    /// expedition target. Used to prevent lending lump Gold, committing outgoing GPT in standalone
    /// trades, sending proactive trade-buy offers, or gifting coalition Gold to a team we are
    /// preparing to invade or contain.
    pub(crate) fn is_active_invasion_target(&self, other: TeamId) -> bool {
        let v = self.view();
        if self.routed_plan().and_then(|p| p.kind.war_target()) == Some(other) {
            return true;
        }
        if self.operation().and_then(|op| op.plan().war_target()) == Some(other) {
            return true;
        }
        if self.campaigns.active.as_ref().is_some_and(|c| {
            v.cities
                .iter()
                .any(|city| city.id == c.target && v.team_of(city.owner) == other)
        }) {
            return true;
        }
        if self.diplomatic_target() == Some(other) {
            return true;
        }
        // `strike_against` and `sparta_expedition_target` do not open a second front on their own
        // (`diplomacy.rs::plan_diplomacy`), so they only mark a prospective invasion target at peace.
        if self.active_war_teams().is_empty()
            && (self.strike_against(other).is_some()
                || self.sparta_expedition_target() == Some(other))
        {
            return true;
        }
        false
    }

    /// Whether this AI hands `other` Gold or goods now for Gold or Food that arrives over 30 turns.
    pub(crate) fn loan_allowed(&self, other: TeamId) -> bool {
        let v = self.view();
        if self.endangered()
            || !self.active_war_teams().is_empty()
            || v.economy.bankruptcy.is_some()
            || self.is_active_invasion_target(other)
            || crate::diplomacy::third_party_betrayer(v, other)
        {
            return false;
        }
        !self.resource_sell_refused(other)
    }

    /// What `other` still owes this AI from signed deals, at the price of recurring payments in a
    /// `Trade`. A War cancels it.
    fn owed_by(&self, other: TeamId) -> i32 {
        let v = self.view();
        let owes = |from, to| to == v.me && v.team_of(from) == other;
        let gold: i32 = v
            .diplomacy
            .gpt_deals
            .iter()
            .filter(|d| owes(d.from, d.to))
            .map(|d| d.gold_per_turn * d.turns_left as i32)
            .sum();
        let food: i32 = v
            .diplomacy
            .food_deals
            .iter()
            .filter(|d| owes(d.from, d.to))
            .map(|d| d.food_per_turn * GRAIN_PRICE_GPT * d.turns_left as i32)
            .sum();
        trade_gpt_value(gold + food) / legatum_core::diplomacy::GPT_DEAL_TURNS as i32
    }

    /// Whether handing `other` goods worth `unpaid` Gold more than it pays now leaves it owing more
    /// than one use of `sold` costs: it could take the goods, declare War and never pay.
    fn credit_too_large(
        &self,
        other: TeamId,
        unpaid: i32,
        sold: impl Iterator<Item = SupplyKind>,
    ) -> bool {
        unpaid > 0
            && sold
                .map(|resource| self.resource_ask_gold(other, resource, LOT))
                .max()
                .is_some_and(|one_use| unpaid + self.owed_by(other) > one_use)
    }

    /// The most of `resource` a living member of `other` could sell (or `known_seller`, when
    /// evaluating a real incoming proposal).
    fn for_sale_of(
        &self,
        other: TeamId,
        known_seller: Option<PlayerId>,
        resource: SupplyKind,
    ) -> i32 {
        if let Some(seller) = known_seller {
            return self.for_sale_by(seller, resource);
        }
        self.view()
            .players
            .iter()
            .filter(|p| p.team == other && p.alive)
            .map(|p| self.for_sale_by(p.id, resource))
            .fold(0, i32::max)
    }

    /// Whether a living member of `other` knows `resource` and has too little for one use to sell.
    pub(crate) fn runs_short_of(&self, other: TeamId, resource: SupplyKind) -> bool {
        let v = self.view();
        v.players.iter().any(|p| {
            p.team == other
                && p.alive
                && v.diplomacy
                    .spare_supply
                    .get(&p.id)
                    .and_then(|m| m.get(&resource))
                    .is_some_and(|&n| n < LOT)
        })
    }

    /// Whether Gold is barred between this AI and `known_proposer` (real proposal from a bound
    /// seat) or `other` (synthetic team quote).
    fn no_gold_for_food_barter(
        &self,
        other: TeamId,
        known_proposer: Option<PlayerId>,
        has_gold_terms: bool,
    ) -> bool {
        if self.no_gold() {
            return true;
        }
        let v = self.view();
        let off = v.rule_experiments.faction_rules_off;
        if let Some(proposer) = known_proposer {
            return v.players.iter().any(|p| {
                p.id == proposer && p.alive && legatum_core::data::no_gold_rules(off, p.faction)
            });
        }
        if has_gold_terms {
            let mut any_alive = false;
            let all_no_gold = v
                .players
                .iter()
                .filter(|p| p.team == other && p.alive)
                .all(|p| {
                    any_alive = true;
                    legatum_core::data::no_gold_rules(off, p.faction)
                });
            return any_alive && all_no_gold;
        }
        self.no_gold_between(other)
    }

    /// Net lump-sum Gold value to this AI of `p.resources` (`None` = refuse outright because of
    /// invalid/duplicate terms, unrevealed resource, too little to sell, or threat/leader refusal).
    fn resource_terms_value_gold(
        &self,
        p: &PeaceProposal,
        other: TeamId,
        known_proposer: Option<PlayerId>,
    ) -> Option<i32> {
        let v = self.view();
        let mut seen = BTreeSet::new();
        let mut net = 0i32;
        for term in &p.resources {
            if term.amount == 0
                || !(-legatum_core::diplomacy::MAX_DEAL_RESOURCE
                    ..=legatum_core::diplomacy::MAX_DEAL_RESOURCE)
                    .contains(&term.amount)
                || !seen.insert(term.resource)
            {
                return None;
            }
            let signed_for_us = if p.from == other {
                term.amount
            } else {
                -term.amount
            };
            let revealed = v
                .stockpiles
                .iter()
                .any(|s| s.kind == term.resource && s.revealed);
            if !revealed {
                return None;
            }
            if signed_for_us > 0 {
                let there = self.for_sale_of(other, known_proposer, term.resource);
                net += self.bid_to(other, term.resource, signed_for_us.min(there));
            } else {
                let need = -signed_for_us;
                if self.resource_sell_refused(other)
                    || self.available_resource(term.resource) < need
                {
                    return None;
                }
                net -= self.resource_ask_gold(other, term.resource, need);
            }
        }
        Some(net)
    }

    fn has_trade_route(&self, team: TeamId) -> bool {
        let v = self.view();
        v.diplomacy
            .commercial_partners
            .iter()
            .any(|&id| v.team_of(id) == team)
    }

    /// Only pay a premium to prevent forecast starvation in roaded cities.
    /// Already delivered Food is in yields. Reserve unaccepted requests separately.
    fn food_need(&self) -> i32 {
        let v = self.view();
        let pending: i32 = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == v.me && p.food_per_turn < 0)
            .map(|p| p.food_per_turn.abs())
            .sum();
        let need: i32 = self
            .ctx
            .own_cities
            .iter()
            .filter_map(|c| {
                let d = c.detail.as_ref()?;
                let tile = &v.tiles[v.index(c.pos)?];
                (d.turns_to_starve.is_some() && tile.road != 0).then(|| {
                    (legatum_core::data::FOOD_PER_POP * c.population - d.yields.total.food).max(0)
                })
            })
            .sum();
        (need - self.food_bought - pending).max(0)
    }

    /// Maximum incoming non-starvation Food/turn this AI values for growth across roaded cities
    /// (priced at `TRADE_INCOMING_GPT_PERCENT`, strictly below outgoing Food's 100% cost so
    /// barter with no-Gold empires works without Gold↔Food arbitrage).
    fn connected_growth_food_cap(&self) -> i32 {
        let v = self.view();
        let connected = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| v.index(c.pos).is_some_and(|i| v.tiles[i].road != 0))
            .count() as i32;
        let already_imported: i32 = v
            .diplomacy
            .food_deals
            .iter()
            .filter(|d| d.to == v.me && d.turns_left > 0)
            .map(|d| d.food_per_turn)
            .sum::<i32>()
            + self.food_bought;
        ((connected * 4).clamp(0, 24) - already_imported).max(0)
    }

    /// Price exports like outgoing GPT. A life-saving import justifies a starvation premium;
    /// additional Food into connected cities carries a modest growth value strictly below export
    /// cost (`21 < 30`), enabling Inca Food-for-Oil barter without arbitrage.
    fn food_terms_value(
        &self,
        other: TeamId,
        incoming: i32,
        known_proposer: Option<PlayerId>,
        has_gold_terms: bool,
    ) -> Option<i32> {
        if incoming == 0 {
            return Some(0);
        }
        let v = self.view();
        if incoming < 0 {
            let spare = v
                .diplomacy
                .exportable_food
                .iter()
                .filter(|&&(id, _)| v.team_of(id) == other)
                .map(|&(_, amount)| amount)
                .max()
                .unwrap_or(0);
            if self.resource_sell_refused(other) || self.food_sold - incoming > spare {
                return None;
            }
            return Some(trade_gpt_value(incoming));
        }
        let starving = incoming.min(self.food_need());
        // Gold empires pay for incoming grain only to prevent starvation; when bartering with a
        // moneyless Inca empire (checked per actual proposer on real offers), connected cities
        // also accept Food for growth at 70% GPT equivalent (`21` < `30` export cost).
        let growth = if self.no_gold_for_food_barter(other, known_proposer, has_gold_terms) {
            (incoming - starving).min(self.connected_growth_food_cap())
        } else {
            0
        };
        Some(-trade_gpt_value(-GRAIN_PRICE_GPT * starving) + trade_gpt_value(growth))
    }

    /// An incoming offer's score once its Gold, discounted Gold-per-turn, and strategic
    /// resources are counted. `score` is the plain treaty's score (`None`: refused).
    pub(crate) fn deal_response_score(
        &self,
        p: &PeaceProposal,
        other: TeamId,
        score: Option<i32>,
    ) -> Option<i32> {
        self.deal_response_score_with_veto(p, other, score.ok_or(TreatyVeto::Private))
    }

    /// Live incoming deal evaluation preserving `TreatyVeto` from `response_base_score` so
    /// upfront lump-sum Gold can rescue `TreatyVeto::NeedsUpkeepFunding` through the same path
    /// as `suggest_deal_gold_with_food`.
    pub(crate) fn deal_response_score_with_veto(
        &self,
        p: &PeaceProposal,
        other: TeamId,
        base: Result<i32, TreatyVeto>,
    ) -> Option<i32> {
        // A real offer binds its proposer. A teammate's road or another
        // network's harvest cannot satisfy it. Team quotes have no proposer
        // yet and the host checks the selected pair before quoting.
        if p.from == other
            && legatum_core::diplomacy::requires_route(
                p.kind,
                p.gold,
                p.gold_per_turn,
                p.food_per_turn,
                &p.resources,
            )
        {
            let market = &self.view().diplomacy;
            if !market.commercial_partners.contains(&p.proposer)
                || (p.food_per_turn < 0
                    && !market.exportable_food.iter().any(|&(id, spare)| {
                        id == p.proposer && spare >= self.food_sold - p.food_per_turn
                    }))
            {
                return Some(-100);
            }
        }
        match self.deal_response_with_veto(p, other, base, (p.from == other).then_some(p.proposer))
        {
            Ok(s) => Some(s),
            Err(TreatyVeto::Public(DealRefusalReason::NoGptPayment)) => Some(-100),
            Err(_) if p.kind == TreatyKind::OpenBorders => Some(-100),
            Err(_) => None,
        }
    }

    /// Core stamps the arrival turn. A delayed answer one turn later also qualifies.
    /// Call only for real incoming offers, never a live price probe.
    pub(crate) fn fresh_peace_reply(&self, p: &PeaceProposal, other: TeamId) -> bool {
        p.kind == TreatyKind::Peace
            && p.from == other
            && matches!(self.view().turn.checked_sub(p.created_turn), Some(0 | 1))
    }

    /// Same evaluation as `deal_response_score`, preserving the exact `TreatyVeto` that rejected
    /// the proposal so `suggest_deal_gold` never needs a separate explanation pass.
    pub(crate) fn deal_response_with_veto(
        &self,
        p: &PeaceProposal,
        other: TeamId,
        base: Result<i32, TreatyVeto>,
        known_proposer: Option<PlayerId>,
    ) -> Result<i32, TreatyVeto> {
        let lump_pays_us = if p.from == other { p.gold } else { -p.gold };
        let gpt_pays_us = if p.from == other {
            p.gold_per_turn
        } else {
            -p.gold_per_turn
        };
        if legatum_core::diplomacy::requires_route(
            p.kind,
            p.gold,
            p.gold_per_turn,
            p.food_per_turn,
            &p.resources,
        ) && !self.has_trade_route(other)
        {
            return Ok(-100);
        }
        let grain = if p.from == other {
            p.food_per_turn
        } else {
            -p.food_per_turn
        };
        let has_gold_terms = lump_pays_us != 0 || gpt_pays_us != 0;
        let Some(food_value) = self.food_terms_value(other, grain, known_proposer, has_gold_terms)
        else {
            return Ok(-100);
        };
        // Grain can stop arriving as soon as the seller loses its harvest or
        // breaks the road. It pays for recurring outflows, and for goods handed over now only
        // where this AI gives credit. Never cash.
        let grain_credit = |outflow: i32| food_value.min((-outflow).max(0));
        let goods_net = if p.resources.is_empty() {
            0
        } else {
            let Some(val) = self.resource_terms_value_gold(p, other, known_proposer) else {
                return Ok(-100);
            };
            val
        };
        let sold = p
            .resources
            .iter()
            .filter(|t| (t.amount < 0) == (p.from == other))
            .map(|t| t.resource);
        if (gpt_pays_us > 0 || grain > 0)
            && self.credit_too_large(other, -(lump_pays_us + goods_net), sold)
        {
            return Ok(-100);
        }
        let gives_credit = lump_pays_us + goods_net >= 0 || self.loan_allowed(other);
        let goods_on_credit = if gives_credit { goods_net.min(0) } else { 0 };
        if p.kind == TreatyKind::Trade {
            if !self.deals_on() {
                return Ok(-100);
            }
            if lump_pays_us == 0 && gpt_pays_us == 0 && grain == 0 && p.resources.is_empty() {
                return Ok(-100);
            }
            if lump_pays_us < 0 {
                let lump_cost = -lump_pays_us;
                if lump_cost > self.trade_lump_cap() || lump_cost > self.deal_gold() {
                    return Ok(-100);
                }
            }
            // Cash and goods leave at once, so whatever this side's upfront terms don't cover is
            // a loan. Bundling goods worth nothing to us changes nothing.
            if !gives_credit {
                return Ok(-100);
            }
            if gpt_pays_us < 0
                && (-gpt_pays_us > self.available_gpt()
                    || -gpt_pays_us > self.trade_gpt_cap()
                    || self.is_active_invasion_target(other))
            {
                return Ok(-100);
            }
            let recurring = trade_gpt_value(gpt_pays_us);
            let outflow = recurring.min(0) + goods_on_credit;
            let net_gold = lump_pays_us + recurring + goods_net + grain_credit(outflow);
            return if net_gold >= 0 {
                Ok(net_gold / GOLD_PER_POINT)
            } else {
                Ok(-100)
            };
        }
        let recurring = gpt_lump_equivalent(gpt_pays_us);
        let outflow = recurring.min(0) + goods_on_credit;
        let pays_us = lump_pays_us + recurring + goods_net + grain_credit(outflow);
        let fresh_peace_reply = known_proposer.is_some() && self.fresh_peace_reply(p, other);
        match p.kind {
            TreatyKind::Peace => {
                if gpt_pays_us < 0 && -gpt_pays_us > self.available_gpt() {
                    return Ok(-100);
                }
                let quiet = self.quiet_war_front(other);
                let prev_front_quiet =
                    if fresh_peace_reply {
                        self.campaigns.plan.front_states.get(&other).and_then(
                            |&(turn, was_quiet)| {
                                (turn + 1 == self.view().turn).then_some(was_quiet)
                            },
                        )
                    } else {
                        None
                    };
                let was_quiet_at_quote = prev_front_quiet == Some(true);
                let was_credible_at_quote = fresh_peace_reply
                    && self
                        .campaigns
                        .plan
                        .credible_pressure_states
                        .get(&other)
                        .is_some_and(|&(turn, had_credible)| {
                            turn + 1 == self.view().turn && had_credible
                        });
                let price = if quiet || was_quiet_at_quote {
                    0
                } else {
                    self.tribute(other)
                };
                let win_pad = if fresh_peace_reply {
                    (price / 20).max(FRESH_PEACE_CAP_GRACE_MIN)
                } else {
                    0
                };
                if price > 0 && self.winning_war(other) && (pays_us + win_pad) * 2 < price {
                    return Ok(-100);
                }
                let asks_us = pays_us < 0 || lump_pays_us < 0 || gpt_pays_us < 0;
                if asks_us {
                    let seen_danger = self.city_in_seen_danger(other);
                    if (!self.pays_for_peace(other) && !was_credible_at_quote)
                        || (self.is_pact_target(other) && !seen_danger)
                    {
                        return Ok(-100);
                    }
                    // Goods given up count like the Gold they are worth.
                    let lump_cost = (-lump_pays_us).max(-(lump_pays_us + goods_net)).max(0);
                    let gpt_cost = (-gpt_pays_us).max(0);
                    let base_cap = self.truce_cap();
                    let effective_cap = if fresh_peace_reply {
                        let pad = (base_cap * FRESH_PEACE_CAP_GRACE_PERCENT / 100)
                            .max(FRESH_PEACE_CAP_GRACE_MIN);
                        (base_cap + pad).min(self.deal_gold())
                    } else {
                        base_cap
                    };
                    let losing_ok = (seen_danger || self.losing_war(other))
                        && lump_cost <= effective_cap
                        && gpt_cost <= self.truce_gpt_cap();
                    let two_front_ok =
                        self.pragmatic_two_front_tribute_ok(other, lump_cost, gpt_cost);
                    if !(losing_ok || two_front_ok) {
                        return Ok(-100);
                    }
                }
            }
            TreatyKind::Alliance => {
                if gpt_pays_us < 0 {
                    return Err(TreatyVeto::Public(DealRefusalReason::NoGptPayment));
                }
                if pays_us < 0 || lump_pays_us < 0 {
                    return Ok(-100);
                }
                // Upfront cash alone can rescue an otherwise-unaffordable Alliance for a
                // baseline-solvent empire; promised GPT, Food, and goods can fail or pause
                // if routes close or the payer goes insolvent, so they count only toward
                // value once `floor_gold` (20 * current upkeep, purely public) is paid upfront.
                if let Err(TreatyVeto::NeedsUpkeepFunding {
                    floor_gold,
                    base_score,
                }) = base
                {
                    return if lump_pays_us >= floor_gold {
                        Ok(base_score + pays_us.max(0) / GOLD_PER_POINT)
                    } else {
                        Err(TreatyVeto::Private)
                    };
                }
            }
            TreatyKind::OpenBorders => {
                if gpt_pays_us < 0 {
                    return Err(TreatyVeto::Public(DealRefusalReason::NoGptPayment));
                }
                if pays_us < 0 || lump_pays_us < 0 {
                    return Ok(-100);
                }
                if let Some(veto) = self.borders_threat_veto(other, Threat::Open) {
                    return Err(veto);
                }
                // A harmless neighbour that pays for passage is welcome even when we gain no
                // road of our own through its land.
                if pays_us > 0 {
                    return Ok(base.unwrap_or(0).max(0) + pays_us / GOLD_PER_POINT);
                }
            }
            TreatyKind::Trade => {
                if gpt_pays_us < 0 && -gpt_pays_us > self.available_gpt() {
                    return Ok(-100);
                }
            }
        }
        let grace = if fresh_peace_reply {
            FRESH_PEACE_SCORE_GRACE
        } else {
            0
        };
        base.map(|s| s + grace + pays_us.max(0) / GOLD_PER_POINT)
    }

    /// Build a non-Gold barter `Trade` offer (spare strategic resource or connected Food surplus)
    /// to acquire `qty` units of `need_res` from `other` (used by moneyless Inca or when trading
    /// with Inca). Refuses any partner blocked by `resource_sell_refused` (including pact-only
    /// targets).
    fn plan_barter_buy_order(
        &self,
        other: TeamId,
        need_res: SupplyKind,
        qty: i32,
    ) -> Option<Order> {
        if self.resource_sell_refused(other) {
            return None;
        }
        let v = self.view();
        let bid = self.bid_to(other, need_res, qty);
        if bid < MIN_DEAL_GOLD {
            return None;
        }
        // 1. Prefer strategic-for-strategic barter when we hold a spare resource `other` lacks: the
        // fewest uses of it that `other` would pay the price of `need_res` for.
        let price = self.likely_ask(need_res, qty);
        for resource in self.known_resources() {
            if resource == need_res || !self.runs_short_of(other, resource) {
                continue;
            }
            let covers = |&n: &i32| {
                market::row(v, resource).is_none_or(|row| market::most_to_pay(row, 0, n) >= price)
            };
            let given = (LOT..=self.surplus(resource).min(market::MOST))
                .step_by(LOT as usize)
                .find(covers);
            if let Some(amount) = given
                && self.resource_ask_gold(other, resource, amount) <= bid
            {
                return Some(Order::ProposeTreaty {
                    to: other,
                    kind: TreatyKind::Trade,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: vec![
                        ResourceTerm { resource, amount },
                        ResourceTerm {
                            resource: need_res,
                            amount: -qty,
                        },
                    ],
                });
            }
        }
        // 2. Otherwise barter surplus connected Food (never starving ourselves).
        if self.food_need() > 0 {
            return None;
        }
        let spare_food = v
            .diplomacy
            .exportable_food
            .iter()
            .filter(|&&(id, _)| v.team_of(id) == other)
            .map(|&(_, amt)| amt)
            .max()
            .unwrap_or(0);
        let safe_cap = (spare_food / 2).min(legatum_core::diplomacy::MAX_DEAL_FOOD);
        if safe_cap < 1 {
            return None;
        }
        let food_unit_val = trade_gpt_value(1).max(1);
        let min_useful = (price + food_unit_val - 1) / food_unit_val;
        let max_by_bid = (bid / food_unit_val).max(1);
        let food_offer = max_by_bid.min(safe_cap);
        if food_offer < min_useful {
            return None;
        }
        Some(Order::ProposeTreaty {
            to: other,
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: food_offer,
            resources: vec![ResourceTerm {
                resource: need_res,
                amount: -qty,
            }],
        })
    }

    /// The least a seller with stock to spare takes for `amount` of `resource`.
    fn likely_ask(&self, resource: SupplyKind, amount: i32) -> i32 {
        market::least_to_take(self.view(), resource, 0, amount)
    }

    /// The materials this AI knows: revealed raw resources, and goods.
    fn known_resources(&self) -> impl Iterator<Item = SupplyKind> + '_ {
        self.view()
            .stockpiles
            .iter()
            .filter(|s| s.revealed)
            .map(|s| s.kind)
    }

    /// How much of `resource` this AI can sell, in whole uses, without giving up anything it plans.
    fn surplus(&self, resource: SupplyKind) -> i32 {
        (1..=self.available_resource(resource) / LOT)
            .rev()
            .map(|lots| lots * LOT)
            .find(|&amount| self.lump_worth(resource, -amount) == 0)
            .unwrap_or(0)
    }

    /// Proactive `TreatyKind::Trade` offers when deals are enabled:
    /// 1. Seek Food for a starving city, then buy a needed strategic resource from anyone but an
    ///    enemy or an empire this AI plans to attack, threats last and only at a good price
    ///    (`bid_to`). Goods change hands at once, so a seller can't cut them off later.
    /// 2. Periodically sell what no plan needs to eligible buyers (including allies at the 85%
    ///    allied discount) who have too little for one use.
    pub(crate) fn plan_trade_offers(
        &self,
        handled: &BTreeSet<TeamId>,
    ) -> Vec<(std::cmp::Reverse<i32>, TeamId, TreatyKind, Order)> {
        let v = self.view();
        if !self.deals_on() || v.diplomacy.legacy {
            return Vec::new();
        }
        let mut out = Vec::new();
        let can_propose_to = |to: TeamId| -> bool {
            if to == v.team
                || handled.contains(&to)
                || !self.has_trade_route(to)
                || v.teams_at_war(v.team, to)
            {
                return false;
            }
            if !v.players.iter().any(|p| p.team == to && p.alive) {
                return false;
            }
            if !v.diplomacy.met.contains(&to) || !crate::diplomacy::offer_slot_open(v, to) {
                return false;
            }
            if v.diplomacy
                .proposals
                .iter()
                .any(|p| (p.from == v.team && p.to == to) || (p.from == to && p.to == v.team))
            {
                return false;
            }
            !v.diplomacy.peace_cooldowns.iter().any(|c| {
                c.from == v.team
                    && c.to == to
                    && c.kind == TreatyKind::Trade
                    && v.turn < c.retry_turn
            })
        };

        let mut teams: Vec<TeamId> = v
            .standings
            .iter()
            .map(|s| s.team)
            .filter(|&t| can_propose_to(t))
            .collect();
        teams.sort_unstable();
        teams.dedup();

        let mut sellers: Vec<TeamId> = teams
            .iter()
            .copied()
            .filter(|&t| !self.is_active_invasion_target(t))
            .collect();
        sellers.sort_by_key(|&t| self.borders_threat(t, Threat::Open));

        // 1. Seek grain without assuming knowledge of the seller's private harvest.
        // Pay per turn so a broken route also suspends our payments.
        if !self.no_gold() {
            let grain = self.food_need().min(self.trade_gpt_cap() / GRAIN_PRICE_GPT);
            if grain > 0
                && !v.diplomacy.food_deals.iter().any(|d| d.to == v.me)
                && let Some(&other) = teams
                    .iter()
                    .enumerate()
                    .filter(|&(_, &t)| {
                        !self.no_gold_between(t)
                            && !self.resource_sell_refused(t)
                            && !self.is_active_invasion_target(t)
                    })
                    // Favor nearby suppliers. Rotate equally good choices so the first
                    // seat doesn't receive every request for an unknown harvest.
                    .min_by_key(|&(i, &t)| {
                        (
                            nearest_known(v, t).unwrap_or(i32::MAX),
                            (i + v.turn as usize + usize::from(v.me.0)) % teams.len(),
                        )
                    })
                    .map(|(_, team)| team)
            {
                out.push((
                    std::cmp::Reverse(25),
                    other,
                    TreatyKind::Trade,
                    Order::ProposeTreaty {
                        to: other,
                        kind: TreatyKind::Trade,
                        gold: 0,
                        gold_per_turn: grain * GRAIN_PRICE_GPT,
                        food_per_turn: -grain,
                        resources: vec![],
                    },
                ));
            }
            for resource in self.known_resources() {
                if self.resource_buy_gold(resource, LOT) < MIN_DEAL_GOLD {
                    continue;
                }
                let mut sent_for_resource = false;
                for &other in &sellers {
                    if self.sale_likely_refused(other) && !self.slow_retry_turn(other) {
                        continue;
                    }
                    let lots = (self.for_sale_of(other, None, resource) / LOT).min(MAX_LOTS);
                    if lots < 1 {
                        continue;
                    }
                    if self.no_gold_between(other) {
                        // Non-Gold barter with a moneyless empire (e.g. buying Oil from Inca):
                        // offer a spare strategic resource they lack, or surplus connected Food.
                        if let Some(order) = self.plan_barter_buy_order(other, resource, LOT) {
                            out.push((std::cmp::Reverse(20), other, TreatyKind::Trade, order));
                            break;
                        }
                        continue;
                    }
                    for qty in (1..=lots).rev().map(|lots| lots * LOT) {
                        // Every use in the lot must be worth paying for.
                        if self.bid_to(other, resource, qty)
                            - self.bid_to(other, resource, qty - LOT)
                            < MIN_DEAL_GOLD
                        {
                            continue;
                        }
                        let bid = self.bid_to(other, resource, qty);
                        // Gold now, even when that is less than the goods are worth to us: a seller
                        // at War gives no credit.
                        let lump = bid.min(self.trade_lump_cap()).min(self.deal_gold());
                        let (pay_gold, pay_gpt) = if lump >= self.likely_ask(resource, qty) {
                            (lump, 0)
                        } else if qty > LOT {
                            // Sellers give credit for one use at a time.
                            continue;
                        } else {
                            // A seller at War gives no credit, and none takes less than its price.
                            let at_war = v
                                .standings
                                .iter()
                                .any(|s| s.team != other && v.teams_at_war(other, s.team));
                            let gpt = (bid / 30).clamp(1, MAX_DEAL_GPT);
                            if !at_war
                                && trade_gpt_value(gpt) >= self.likely_ask(resource, qty)
                                && gpt <= self.trade_gpt_cap()
                            {
                                (0, gpt)
                            } else {
                                continue;
                            }
                        };
                        out.push((
                            std::cmp::Reverse(20),
                            other,
                            TreatyKind::Trade,
                            Order::ProposeTreaty {
                                to: other,
                                kind: TreatyKind::Trade,
                                gold: pay_gold,
                                gold_per_turn: pay_gpt,
                                food_per_turn: 0,
                                resources: vec![ResourceTerm {
                                    resource,
                                    amount: -qty,
                                }],
                            },
                        ));
                        sent_for_resource = true;
                        break;
                    }
                    if sent_for_resource {
                        break;
                    }
                }
            }
        } else {
            // Moneyless empire (Inca): proactively barter spare strategic resources or connected
            // Food surplus for needed strategic resources (especially Oil in Industry mode).
            for resource in self.known_resources() {
                for &other in &sellers {
                    if self.for_sale_of(other, None, resource) < LOT {
                        continue;
                    }
                    if let Some(order) = self.plan_barter_buy_order(other, resource, LOT) {
                        out.push((std::cmp::Reverse(20), other, TreatyKind::Trade, order));
                        break;
                    }
                }
            }
        }

        // 2. Periodically sell what no plan needs to non-threats that lack it, ranking trailing
        // and distant buyers first. A buyer without the Gold pays over 30 turns, where this AI
        // gives credit.
        if !self.no_gold() && v.turn.is_multiple_of(TRADE_SELL_EVERY_TURNS) {
            let mut offered_teams: BTreeSet<TeamId> = out.iter().map(|(_, to, _, _)| *to).collect();
            let mut ranked_buyers: Vec<TeamId> = teams
                .iter()
                .copied()
                .filter(|&other| !self.no_gold_between(other) && !self.resource_sell_refused(other))
                .collect();
            ranked_buyers.sort_by_key(|&other| {
                let vp = v
                    .standings
                    .iter()
                    .find(|s| s.team == other)
                    .map_or(0, |s| s.vp);
                let dist = nearest_known_city_pair(v, other).map_or(i32::MAX, |(d, _, _)| d);
                (vp, std::cmp::Reverse(dist), other)
            });

            let gpt_unit = trade_gpt_value(1).max(1);
            for resource in self.known_resources() {
                let mut spare = self.surplus(resource);
                for &other in &ranked_buyers {
                    if spare < LOT {
                        break;
                    }
                    if offered_teams.contains(&other) || !self.runs_short_of(other, resource) {
                        continue;
                    }
                    let other_treasury = v
                        .players
                        .iter()
                        .filter(|p| p.team == other && p.alive)
                        .map(|p| p.gold)
                        .min()
                        .unwrap_or(0);
                    // The largest lot the buyer can pay for, else one use on credit.
                    let affordable = (1..=(spare / LOT).min(MAX_LOTS))
                        .rev()
                        .map(|lots| lots * LOT)
                        .find(|&n| {
                            self.resource_ask_gold(other, resource, n)
                                <= other_treasury.min(MAX_DEAL_GOLD)
                        });
                    let amount = affordable.unwrap_or(LOT);
                    let ask = self.resource_ask_gold(other, resource, amount);
                    let (gold, gold_per_turn) = if affordable.is_some() {
                        (-ask, 0)
                    } else {
                        if !self.loan_allowed(other)
                            || self.credit_too_large(other, ask, std::iter::once(resource))
                        {
                            continue;
                        }
                        let ask_gpt = (ask + gpt_unit - 1) / gpt_unit;
                        // Public `economy` (Gold + Production) is a loose affordability proxy;
                        // the buyer's `available_gpt` (AI) or core payment caps (human) remain
                        // the real gate.
                        let other_economy = v
                            .players
                            .iter()
                            .filter(|p| p.team == other && p.alive)
                            .map(|p| p.economy)
                            .min()
                            .unwrap_or(0);
                        if !(1..=MAX_DEAL_GPT).contains(&ask_gpt) || other_economy < ask_gpt {
                            continue;
                        }
                        (0, -ask_gpt)
                    };
                    out.push((
                        std::cmp::Reverse(10),
                        other,
                        TreatyKind::Trade,
                        Order::ProposeTreaty {
                            to: other,
                            kind: TreatyKind::Trade,
                            gold,
                            gold_per_turn,
                            food_per_turn: 0,
                            resources: vec![ResourceTerm { resource, amount }],
                        },
                    ));
                    offered_teams.insert(other);
                    spare -= amount;
                }
            }
        }

        out
    }

    /// Open Borders with `other`: offered and accepted when it is no threat and its land is a road
    /// for us (`borders_useful`).
    pub(crate) fn open_borders_score_with_veto(&self, other: TeamId) -> Result<i32, TreatyVeto> {
        if !self.deals_on() {
            return Err(TreatyVeto::Private);
        }
        if let Some(veto) = self.borders_threat_veto(other, Threat::Open) {
            return Err(veto);
        }
        if self.wants_friends() || self.borders_useful(other) {
            Ok(OPEN_BORDERS_SCORE)
        } else {
            Err(TreatyVeto::Private)
        }
    }

    /// Public-plausibility check for whether `other` is likely to refuse an outgoing 0-Gold
    /// Open Borders offer under its own `borders_threat_veto(Threat::Open)` rules, reading
    /// strictly from our own `PlayerView`:
    /// 1. we are the strict public VP leader (`other.strict_leader(0) == Some(v.team)`),
    /// 2. we are a stronger neighbour (`nearest_known(v, other) <= NEIGHBOUR_HEXES` and
    ///    `strength(v, v.team) > strength(v, other)`), or
    /// 3. one of our team's non-Scout military units stands within 5 hexes of a known city of
    ///    `other`.
    ///
    /// Because `other` may not yet see our city or units, or units may move before it answers, a
    /// `true` result indicates *likely* (not guaranteed) refusal; callers throttle to a slow retry
    /// cadence rather than hard-banning forever.
    pub(crate) fn open_borders_likely_refused(&self, other: TeamId) -> bool {
        let v = self.view();
        let pct = |s: &legatum_core::view::TeamStanding| s.vp * 100 / s.target.max(1);
        let alive = |team: TeamId| v.players.iter().any(|p| p.team == team && p.alive);
        let own_strict_leader = alive(v.team)
            && v.standings
                .iter()
                .find(|s| s.team == v.team && s.target > 0)
                .is_some_and(|own| {
                    v.standings
                        .iter()
                        .all(|s| s.team == v.team || !alive(s.team) || pct(s) < pct(own))
                });
        if own_strict_leader {
            return true;
        }
        if nearest_known(v, other).is_some_and(|d| d <= NEIGHBOUR_HEXES)
            && strength(v, v.team) > strength(v, other)
        {
            return true;
        }
        v.units.iter().any(|u| {
            !u.owner.is_barbarian()
                && v.team_of(u.owner) == v.team
                && u.military
                && u.kind != UnitKind::Scout
                && v.cities.iter().any(|c| {
                    !c.owner.is_barbarian()
                        && v.team_of(c.owner) == other
                        && c.pos.distance(u.pos) <= 5
                })
        })
    }

    /// Whether `seller` will sell us nothing on any terms, from the facts both sides can see: its
    /// own `resource_sell_refused` test, read from our view. Used only for offers we send.
    fn sale_likely_refused(&self, seller: TeamId) -> bool {
        let v = self.view();
        let allied = |a: TeamId, b: TeamId| {
            v.diplomacy
                .relations
                .iter()
                .any(|r| r.between(a, b) && r.state == RelationState::Alliance)
        };
        v.standings
            .iter()
            .any(|s| s.team == v.team && (s.victory_hold.is_some() || s.vp + 2 >= s.target))
            || v.diplomacy
                .pact
                .as_ref()
                .is_some_and(|p| p.target == v.team)
            || self
                .active_war_teams()
                .iter()
                .any(|&enemy| allied(seller, enemy))
            || (!allied(v.team, seller) && self.open_borders_likely_refused(seller))
    }

    /// Whether an Alliance offer to `to` would be wasted: we are too near victory for anyone to
    /// sign with us, or it refused the last one under `ALLIANCE_RETRY_TURNS` ago and no treaty or
    /// War of either side has changed since. Used only for offers we send.
    pub(crate) fn alliance_offer_throttled(&self, to: TeamId) -> bool {
        let v = self.view();
        let near_winner = crate::diplomacy::progress(v, v.team)
            >= self.decisions.ally_offer_progress as u32
            && self.shared_leader_war(to).is_none();
        let last = v.diplomacy.replies.iter().rev().find(|r| {
            r.proposal.kind == TreatyKind::Alliance
                && r.proposal.from == v.team
                && r.proposal.to == to
        });
        near_winner
            || last.is_some_and(|reply| {
                !reply.accepted
                    && v.turn.saturating_sub(reply.effective_turn) < ALLIANCE_RETRY_TURNS
                    && !v.diplomacy.relations.iter().any(|r| {
                        r.effective_turn >= reply.effective_turn
                            && [r.a, r.b].iter().any(|t| *t == v.team || *t == to)
                    })
            })
    }

    /// Whether an outgoing 0-Gold Open Borders offer to `other` should be throttled this turn.
    /// Active `Deed::Friends` / `Deed::Abroad` missions (`wants_friends`) are never throttled;
    /// otherwise likely-refused offers retry only on `OPEN_BORDERS_SLOW_RETRY_TURNS` (staggered by
    /// `other.0`). Never used by incoming responses or `suggest_deal_gold*`.
    pub(crate) fn open_borders_offer_throttled(&self, other: TeamId) -> bool {
        if self.wants_friends() || !self.open_borders_likely_refused(other) {
            return false;
        }
        !self.slow_retry_turn(other)
    }

    /// The one turn in `OPEN_BORDERS_SLOW_RETRY_TURNS` on which we still ask `other` for what it
    /// will likely refuse: we may be wrong about what it can see.
    fn slow_retry_turn(&self, other: TeamId) -> bool {
        self.view().turn % OPEN_BORDERS_SLOW_RETRY_TURNS
            == u32::from(other.0) % OPEN_BORDERS_SLOW_RETRY_TURNS
    }

    /// Whether `other` is a threat we keep out of our land (see `Threat`).
    pub(crate) fn borders_threat(&self, other: TeamId, test: Threat) -> bool {
        self.borders_threat_veto(other, test).is_some()
    }

    /// Typed veto explaining why `other` is a threat we keep out of our land, generated at the
    /// exact branch that triggered. Private threat-model checks return `TreatyVeto::Private` so
    /// they never leak hidden AI internals or fall through to a different check.
    pub(crate) fn borders_threat_veto(&self, other: TeamId, test: Threat) -> Option<TreatyVeto> {
        let v = self.view();
        match test {
            Threat::Open => {
                if self.strict_leader(0) == Some(other) {
                    return Some(TreatyVeto::Public(DealRefusalReason::VictoryLeader));
                }
            }
            Threat::End => {
                if self.strict_leader(50) == Some(other) || self.diplomatic_target() == Some(other)
                {
                    return Some(TreatyVeto::Private);
                }
            }
        }
        if self.top_threat_team() == Some(other) {
            return Some(TreatyVeto::Private);
        }
        let margin = match test {
            Threat::Open => 100,
            Threat::End => 125,
        };
        let near = nearest_known(v, other).is_some_and(|d| d <= NEIGHBOUR_HEXES);
        if near && strength(v, other) * 100 > strength(v, v.team) * margin {
            let veto = match test {
                Threat::Open => nearest_known_city_pair(v, other)
                    .filter(|&(d, _, _)| d <= NEIGHBOUR_HEXES)
                    .map(|(_, city, requester_pos)| {
                        TreatyVeto::Public(DealRefusalReason::StrongerNearbyArmy {
                            target_city_id: city.id,
                            target_city_owner: city.owner,
                            target_city_pos: city.pos,
                            requester_pos,
                        })
                    })
                    .unwrap_or(TreatyVeto::Private),
                Threat::End => TreatyVeto::Private,
            };
            return Some(veto);
        }
        let (radius, count) = match test {
            Threat::Open => (5, 1),
            Threat::End => (3, 3),
        };
        let mut nearby_units: Vec<(&UnitView, &CityView, i32)> = Vec::new();
        for u in v.units.iter().filter(|u| {
            !u.owner.is_barbarian()
                && v.team_of(u.owner) == other
                && u.military
                && u.kind != UnitKind::Scout
        }) {
            if let Some((dist, city)) = self
                .ctx
                .own_cities
                .iter()
                .map(|c| (c.pos.distance(u.pos), *c))
                .filter(|(d, _)| *d <= radius)
                .min_by_key(|(d, c)| (*d, c.id))
            {
                nearby_units.push((u, city, dist));
            }
        }
        if nearby_units.len() >= count {
            return Some(match test {
                Threat::Open => {
                    let (unit, city, _) = nearby_units
                        .into_iter()
                        .min_by_key(|(u, c, d)| (*d, c.id, u.id))
                        .expect("Threat::Open count is 1");
                    TreatyVeto::Public(DealRefusalReason::ForcesNearBorders {
                        target_city_id: city.id,
                        target_city_owner: city.owner,
                        target_city_pos: city.pos,
                        unit_id: unit.id,
                        unit_pos: unit.pos,
                    })
                }
                Threat::End => TreatyVeto::Private,
            });
        }
        if test == Threat::End {
            let on_own_territory = |pos: Hex| {
                v.tile(pos).is_some_and(|t| {
                    t.owner
                        .is_some_and(|o| !o.is_barbarian() && v.team_of(o) == v.team)
                })
            };
            let staged_inside = self.ctx.own_cities.iter().any(|c| {
                let mut inside_2 = 0usize;
                let mut adj_melee_threat = false;
                let cp = crate::analysis::city_power(v, c);
                let vulnerable = c.hp * 2 <= c.max_hp
                    || !v.units.iter().any(|d| {
                        !d.owner.is_barbarian()
                            && v.team_of(d.owner) == v.team
                            && d.military
                            && d.kind != UnitKind::Scout
                            && d.pos.distance(c.pos) <= 1
                    });
                for u in v.units.iter().filter(|u| {
                    !u.owner.is_barbarian()
                        && v.team_of(u.owner) == other
                        && u.military
                        && u.kind != UnitKind::Scout
                        && on_own_territory(u.pos)
                }) {
                    let dist = c.pos.distance(u.pos);
                    if dist <= 2 {
                        inside_2 += 1;
                    }
                    if dist == 1
                        && vulnerable
                        && u.strength > 0
                        && legatum_core::data::attacks_in_melee(u.kind)
                        && crate::analysis::threat_power(v, u) * 2 >= cp
                    {
                        adj_melee_threat = true;
                    }
                }
                inside_2 >= 2 || adj_melee_threat
            });
            if staged_inside {
                return Some(TreatyVeto::Private);
            }
        }
        None
    }

    /// A known city of `other` lies between one of our cities and a known city of a team we are
    /// at War with or our diplomatic target: passage through its land shortens our road there.
    pub(crate) fn borders_useful(&self, other: TeamId) -> bool {
        let v = self.view();
        let target = self.diplomatic_target();
        let targets: Vec<_> = v
            .cities
            .iter()
            .filter(|c| {
                let t = v.team_of(c.owner);
                t != v.team
                    && t != other
                    && !c.owner.is_barbarian()
                    && (v.teams_at_war(v.team, t) || target == Some(t))
            })
            .map(|c| c.pos)
            .collect();
        let theirs: Vec<_> = v
            .cities
            .iter()
            .filter(|c| v.team_of(c.owner) == other)
            .map(|c| c.pos)
            .collect();
        self.ctx.own_cities.iter().any(|home| {
            targets.iter().any(|&t| {
                let road = home.pos.distance(t);
                road <= BETWEEN_REACH
                    && theirs
                        .iter()
                        .any(|&c| home.pos.distance(c) < road && c.distance(t) < road)
            })
        })
    }

    /// Open Borders partners that have become a threat (`Threat::End`): end them.
    pub(crate) fn borders_to_close(&self) -> Vec<TeamId> {
        let v = self.view();
        if !self.deals_on() {
            return Vec::new();
        }
        v.diplomacy
            .open_borders
            .iter()
            .filter_map(|&(a, b)| {
                if a == v.team {
                    Some(b)
                } else if b == v.team {
                    Some(a)
                } else {
                    None
                }
            })
            .filter(|&other| self.borders_threat(other, Threat::End))
            .collect()
    }

    /// Gold our own open offers may still have to pay (held back from this turn's purchases).
    pub(crate) fn hold_offer_gold(&mut self) {
        let v = self.view();
        let owed: i32 = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.proposer == v.me)
            .map(|p| {
                let pay = p.settlement.as_ref().and_then(|s| s.concession);
                p.gold.max(0) + pay.filter(|c| c.payer == v.me).map_or(0, |c| c.gold)
            })
            .sum();
        self.gold_left -= owed;
    }

    /// Resolve the highest-priority qualifying leader `TeamId` that `partner` is fighting on our
    /// behalf for ordinary coalition Gold gifts: preserves Victory Holder, `diplomatic_target()`,
    /// strict public VP leader at `>= 50%` progress, and an Ally fighting `diplomatic_target()`,
    /// while requiring public contact (`#4157`).
    fn coalition_gift_leader(
        &self,
        partner: TeamId,
        target: Option<TeamId>,
        is_ally: bool,
    ) -> Option<TeamId> {
        let v = self.view();
        let alive = |team: TeamId| v.players.iter().any(|p| p.team == team && p.alive);
        let progress = |team: TeamId| {
            v.standings
                .iter()
                .find(|s| s.team == team && s.target > 0)
                .map_or(0, |s| s.vp.saturating_mul(100) / s.target)
        };
        v.standings
            .iter()
            .filter(|s| {
                s.team != v.team
                    && s.team != partner
                    && alive(s.team)
                    && v.diplomacy.met.contains(&s.team)
                    && v.teams_at_war(partner, s.team)
            })
            .filter_map(|s| {
                let shared_war = v.teams_at_war(v.team, s.team);
                if shared_war && crate::hold::rival_hold_of(v, s.team).is_some() {
                    return Some((100u32, s.team));
                }
                let leads = v
                    .standings
                    .iter()
                    .all(|o| o.team == s.team || !alive(o.team) || o.vp < s.vp);
                let p = progress(s.team);
                let qualifies = (shared_war && (target == Some(s.team) || (leads && p >= 50)))
                    || (is_ally && target == Some(s.team));
                qualifies.then_some((p, s.team))
            })
            .max_by_key(|&(prio, team)| (prio, std::cmp::Reverse(team)))
            .map(|(_, team)| team)
    }

    /// Whether `partner` has at least one visible non-Scout military unit pressing `leader`:
    /// within `<= 5` hexes of a known city or visible non-Scout military unit of `leader`, or
    /// standing inside `leader`'s territory.
    fn visible_frontline_pressure(&self, partner: TeamId, leader: TeamId) -> bool {
        let v = self.view();
        v.units.iter().any(|u| {
            !u.owner.is_barbarian()
                && v.team_of(u.owner) == partner
                && u.military
                && u.kind != UnitKind::Scout
                && (v.tile(u.pos).is_some_and(|tile| {
                    tile.owner
                        .is_some_and(|o| !o.is_barbarian() && v.team_of(o) == leader)
                }) || v.cities.iter().any(|c| {
                    !c.owner.is_barbarian()
                        && v.team_of(c.owner) == leader
                        && u.pos.distance(c.pos) <= 5
                }) || v.units.iter().any(|e| {
                    !e.owner.is_barbarian()
                        && v.team_of(e.owner) == leader
                        && e.military
                        && e.kind != UnitKind::Scout
                        && u.pos.distance(e.pos) <= 5
                }))
        })
    }

    /// The empires our coalition is about to put at War with us before this turn's gifts, by what
    /// everyone can see: its target and the target's allies, once it has launched or will as this
    /// turn resolves (core's `pact::launch_reason`).
    fn coalition_wars_due(&self) -> Vec<TeamId> {
        let v = self.view();
        let Some(pact) = v.diplomacy.pact.as_ref() else {
            return Vec::new();
        };
        let attacked = v.diplomacy.relations.iter().any(|r| {
            let member = if r.a == pact.target { r.b } else { r.a };
            r.state == RelationState::War
                && r.between(member, pact.target)
                && pact.members.contains(&member)
                && legatum_core::diplomacy::defender_in(r, member)
        });
        let strong = pact.parts.iter().filter(|p| p.counted).count() >= 2
            && i64::from(pact.strength) * 100
                >= i64::from(pact.target_strength) * i64::from(pact.launch_percent);
        let due = pact.launched.is_some()
            || attacked
            || strong
            || crate::hold::rival_hold_of(v, pact.target).is_some();
        let declare = Order::DeclareWar {
            against: pact.target,
            breach: false,
        };
        if due && pact.members.contains(&v.team) && self.diplomatic_action_legal(&declare) {
            self.wars_started_now(&declare)
        } else {
            Vec::new()
        }
    }

    /// Coalition and mission Gold gifts:
    /// - Ordinary coalition Gold (Normal only, `gift == 0`, every `GIFT_EVERY_TURNS` turns): strict
    ///   public-Gold DAG comparing our start-of-turn `v.economy.gold` against the recipient
    ///   team's richest living Gold-using seat (`v.economy.gold > partner_max_gold + MIN_GIFT`),
    ///   capped at half the public Gold gap `((v.economy.gold - partner_max_gold) / 2)`, and
    ///   skipping any team with an active `Deed::Gift` mission so ordinary aid never refunds
    ///   mission progress from the turn after that mission begins.
    /// - Mission `Deed::Gift` Gold (every difficulty, `gift > 0`): keeps every legal met
    ///   Gold-using recipient eligible so a lone rival never blocks completion, ranking candidates
    ///   by `(tier, subtier, ally_shirking, eff_army + max_gold, vp_pct, max_gold, t)`:
    ///   - tier 0: the harmless non-contender team without an active `Deed::Gift`/`Deed::Subsidy`
    ///     that we already started gifting for this mission, kept only while
    ///     `max_gold <= v.economy.gold` and `!no_visible_front`;
    ///   - tier 1: other harmless teams (`vp_pct < 50` and army no larger than ours), weakest
    ///     effective army first, reserving the 50% co-belligerent discount for fighters with a
    ///     visible front (`!no_visible_front`) and the 75% direct-Ally discount for non-shirking
    ///     Allies (peaceful Allies keep it; only Allies share vision, so for non-Allies
    ///     `no_visible_front` merely requires visible frontline contact before granting the 50%
    ///     discount or tier-0 priority);
    ///   - tier 2: stronger teams or contenders;
    ///   - tier 3: recent-peace teams and invasion targets;
    ///   - tier 4: the strict VP leader, `pact.target`, `diplomatic_target()` and, last, a
    ///     `VictoryHold` holder.
    ///
    ///   Within tiers 1 and 2, teams without an active `Deed::Gift`/`Deed::Subsidy` come first
    ///   (`subtier`, preventing swaps). Within a `(tier, subtier)`, shared-vision Allies with
    ///   `no_visible_front` (`ally_shirking`) rank behind other partners, and then the least army
    ///   plus Gold comes first: Gold buys army, so the two count together.
    ///
    ///   Never paid: an empire at War with one of our allies, and for a `Deed::Subsidy` one whose
    ///   only useful enemies we go to War with this turn, as that payment would not count. If nobody
    ///   else qualifies, the mission waits.
    ///
    /// `declaring` lists the teams our own declarations put at War with us before core resolves
    /// gifts (`war_before_gifts`): a gift to one of them would fail. `allying` lists the teams that
    /// may become our allies this turn: we offer them an Alliance, have an offer waiting or accept
    /// theirs.
    pub(crate) fn plan_coalition_gift_with(
        &mut self,
        declaring: &[TeamId],
        allying: &[TeamId],
    ) -> Option<Order> {
        let active_gift = self.active_gift_mission();
        let (gift_slot, gift) = match active_gift {
            Some((slot_key, need)) => (Some(slot_key), need),
            None => {
                self.campaigns.plan.mission_gift_target = None;
                (None, 0)
            }
        };
        let v = self.view();
        // A subsidy names whom it may go to, so it comes first.
        let subsidy = self.mission_need(|d| matches!(d, legatum_core::missions::Deed::Subsidy(_)));
        let (gift_slot, gift) = if subsidy > 0 {
            (None, subsidy)
        } else {
            (gift_slot, gift)
        };
        if !self.deals_on()
            || self.no_gold()
            // Every difficulty pays what its own mission asks; only Normal sends ordinary aid.
            || gift == 0
                && (self.difficulty != legatum_core::AiDifficulty::Normal
                    || !v.turn.is_multiple_of(GIFT_EVERY_TURNS))
            || v.economy.bankruptcy.is_some()
            || v.economy.gold_per_turn.total - self.gpt_committed <= 0
        {
            return None;
        }
        let off = v.rule_experiments.faction_rules_off;
        // Everyone at War with us before the Gold moves, by our orders or our coalition's.
        let mut declaring_wars = declaring.to_vec();
        declaring_wars.extend(self.coalition_wars_due());
        let at_war_now = !self.active_war_teams().is_empty() || !declaring_wars.is_empty();
        // While at War (including on the turn we declare war), hold a war chest on top of the
        // normal reserve before spending on mission Gold gifts so active wars never cannibalize
        // siege/buy/upgrade savings or drain the treasury to zero.
        let war_reserve = if gift > 0 && at_war_now {
            WAR_GIFT_RESERVE.max(self.upkeep_runway())
        } else {
            0
        };
        let spare = self.gold_left - (self.gold_reserve() + war_reserve);
        let base_amount = if gift > 0 {
            gift.min(spare)
        } else {
            (spare * GIFT_PERCENT / 100).min(GIFT_MAX)
        };
        let min_chunk = if gift > 0 {
            MIN_GIFT.min(gift)
        } else {
            MIN_GIFT
        };
        if base_amount < min_chunk {
            return None;
        }
        let target = self.diplomatic_target().filter(|t| *t != v.team);
        let partner_max_gold = |t: TeamId| -> Option<i32> {
            v.players
                .iter()
                .filter(|p| {
                    p.team == t && p.alive && !legatum_core::data::no_gold_rules(off, p.faction)
                })
                .map(|p| p.gold)
                .max()
        };
        let (partner, amount) = if gift > 0 {
            let strict_leader = self.strict_leader(0);
            let pact_target = v.diplomacy.pact.as_ref().map(|p| p.target);
            let own_strength = strength(v, v.team);
            let team_vp_pct = |team: TeamId| -> u32 {
                v.standings
                    .iter()
                    .find(|s| s.team == team && s.target > 0)
                    .map_or(0, |s| s.vp.saturating_mul(100) / s.target)
            };
            let allied = |t: TeamId| {
                v.diplomacy
                    .relations
                    .iter()
                    .any(|r| r.between(v.team, t) && r.state == RelationState::Alliance)
            };
            // The living empires `t` is fighting.
            let foes = |t: TeamId| {
                v.standings.iter().map(|s| s.team).filter(move |&e| {
                    e != t
                        && v.teams_at_war(t, e)
                        && v.players.iter().any(|p| p.team == e && p.alive)
                })
            };
            let chosen = v
                .diplomacy
                .met
                .iter()
                .copied()
                .filter_map(|t| {
                    if t == v.team
                        || v.teams_at_war(v.team, t)
                        || declaring_wars.contains(&t)
                        || foes(t).any(|e| allied(e) || allying.contains(&e))
                        // As core's `fights_for_us` will see it once our declarations stand.
                        || (subsidy > 0
                            && !foes(t).any(|e| {
                                e != v.team
                                    && !v.teams_at_war(v.team, e)
                                    && !declaring_wars.contains(&e)
                            }))
                    {
                        return None;
                    }
                    let max_gold = partner_max_gold(t)?;
                    let army = strength(v, t);
                    let vp_pct = team_vp_pct(t);
                    let is_holder = crate::hold::rival_hold_of(v, t).is_some();
                    let is_pact_or_target = pact_target == Some(t) || target == Some(t);
                    let is_strict_leader = strict_leader == Some(t);
                    let is_recent_peace = v.diplomacy.relations.iter().any(|r| {
                        r.between(v.team, t)
                            && r.state == RelationState::Peace
                            && r.version >= 2
                            && v.turn.saturating_sub(r.effective_turn) < 15
                    });
                    let is_invasion_target = self.is_active_invasion_target(t);
                    let rival_gift_mission = crate::missions::team_has_active_gift_mission(v, t);
                    let started_gifting = gift_slot
                        .is_some_and(|k| self.campaigns.plan.mission_gift_target == Some((k, t)));
                    let is_co_belligerent = self.shared_leader_war(t).is_some();
                    let is_ally = allied(t);
                    let shared_enemies: Vec<TeamId> = self
                        .active_war_teams()
                        .into_iter()
                        .filter(|&e| e != t && v.teams_at_war(t, e))
                        .collect();
                    let fighting_shared = !shared_enemies.is_empty()
                        && shared_enemies
                            .iter()
                            .any(|&e| self.visible_frontline_pressure(t, e));
                    // Only Allies share vision with us; for non-Allies, `no_visible_front` does
                    // not imply shirking and only withholds the 50% co-belligerent discount and
                    // tier-0 `started_gifting` priority unless we can see frontline contact.
                    let no_visible_front = !shared_enemies.is_empty() && !fighting_shared;
                    let ally_shirking = is_ally && no_visible_front;
                    let is_contender = vp_pct >= 50 || army > own_strength;
                    let (tier, subtier, eff_army) =
                        if is_holder || is_pact_or_target || is_strict_leader {
                            let sub = if is_holder {
                                2u8
                            } else if is_pact_or_target {
                                1u8
                            } else {
                                0u8
                            };
                            (4u8, sub, army)
                        } else if is_recent_peace || is_invasion_target {
                            let sub =
                                (u8::from(is_invasion_target) << 1) | u8::from(is_recent_peace);
                            (3u8, sub, army)
                        } else if started_gifting
                            && !is_contender
                            && !rival_gift_mission
                            && max_gold <= v.economy.gold
                            && !no_visible_front
                        {
                            (0u8, 0u8, army)
                        } else if !is_contender {
                            // Harmless clean partner: prefer weaker rivals so 100-560g mission
                            // gifts do not fund strong contenders; give a modest preference to
                            // co-belligerents with visible frontline contact against a shared
                            // enemy (50%) and non-shirking direct Allies (75%), and prefer rivals
                            // without an active Deed::Gift (subtier 0 vs 1) to avoid mutual
                            // net-gift cancellation without promoting contenders.
                            let eff = if is_co_belligerent && !no_visible_front {
                                army / 2
                            } else if is_ally && !no_visible_front {
                                army * 3 / 4
                            } else {
                                army
                            };
                            (1u8, u8::from(rival_gift_mission), eff)
                        } else {
                            let sub = (u8::from(vp_pct >= 60) << 1) | u8::from(rival_gift_mission);
                            (2u8, sub, army)
                        };
                    Some((
                        tier,
                        subtier,
                        ally_shirking,
                        eff_army + max_gold,
                        vp_pct,
                        max_gold,
                        t,
                    ))
                })
                .min()?;
            (chosen.6, base_amount)
        } else {
            let my_gold = v.economy.gold;
            let chosen =
                v.diplomacy
                    .met
                    .iter()
                    .copied()
                    .filter_map(|t| {
                        if t == v.team
                            || Some(t) == target
                            || self.is_active_invasion_target(t)
                            || v.teams_at_war(v.team, t)
                            || declaring.contains(&t)
                            || crate::missions::team_has_active_gift_mission(v, t)
                        {
                            return None;
                        }
                        let is_ally =
                            v.diplomacy.relations.iter().any(|r| {
                                r.between(v.team, t) && r.state == RelationState::Alliance
                            });
                        let leader = self.coalition_gift_leader(t, target, is_ally)?;
                        if strength(v, t) <= 0 {
                            return None;
                        }
                        let max_gold = partner_max_gold(t)?;
                        // Relative-need cap (`max_gold <= my_gold / 2`) scales across eras while
                        // preserving the strict start-of-turn public-Gold DAG and half-gap cap.
                        if max_gold > my_gold / 2 || my_gold <= max_gold.saturating_add(MIN_GIFT) {
                            return None;
                        }
                        let frontline = self.visible_frontline_pressure(t, leader);
                        let reach = self.helper_reach_percent(t, leader);
                        if is_ally {
                            // Allies share vision with us: require direct visible frontline pressure
                            // against `leader` (zero unconditional young-war fallback for shirkers).
                            if !frontline {
                                return None;
                            }
                        } else if !frontline {
                            // Fogged non-allied co-belligerents may receive a time-limited
                            // mobilization subsidy while reachable and within the first 10 war turns.
                            let war_age = v
                                .diplomacy
                                .relations
                                .iter()
                                .find(|r| r.between(t, leader) && r.state == RelationState::War)
                                .map(|r| v.turn.saturating_sub(r.effective_turn));
                            if reach <= 0 || !war_age.is_some_and(|age| age <= 10) {
                                return None;
                            }
                        }
                        let gap = my_gold.saturating_sub(max_gold);
                        let capped = (gap / 2).min(base_amount);
                        (capped >= MIN_GIFT).then_some((
                            !frontline,
                            std::cmp::Reverse(reach),
                            max_gold,
                            t,
                            capped,
                        ))
                    })
                    .min_by_key(|&(no_frontline, rev_reach, max_gold, t, _)| {
                        (no_frontline, rev_reach, max_gold, t)
                    })?;
            (chosen.3, chosen.4)
        };
        let to: PlayerId = v
            .players
            .iter()
            .filter(|p| {
                p.team == partner && p.alive && !legatum_core::data::no_gold_rules(off, p.faction)
            })
            .min_by_key(|p| (p.gold, p.id))
            .map(|p| p.id)?;
        if let Some(slot_key) = gift_slot {
            self.campaigns.plan.mission_gift_target = Some((slot_key, partner));
        }
        self.gold_left -= amount;
        Some(Order::GiveGold { to, amount })
    }

    /// [`Self::plan_coalition_gift_with`] on a turn that signs no Alliance.
    #[cfg(test)]
    pub(crate) fn plan_coalition_gift(&mut self, declaring: &[TeamId]) -> Option<Order> {
        self.plan_coalition_gift_with(declaring, &[])
    }

    /// Whether an incoming `kind` proposal from `from_team` can legally receive an acceptance
    /// from `v.team`. Differs from `diplomatic_action_legal(&ProposeTreaty { to: from_team, .. })`
    /// only in betrayal cooldown direction: if `v.team` betrayed `from_team`, `v.team` cannot
    /// send an Alliance offer to `from_team`, but `from_team` can still send one to `v.team`
    /// and `v.team` can accept it; conversely, if `from_team` betrayed `v.team`, `from_team`
    /// cannot send an Alliance offer (and `treaty_score` also refuses a betrayer).
    fn incoming_treaty_legal(&self, from_team: TeamId, kind: TreatyKind) -> bool {
        let v = self.view();
        if kind == TreatyKind::Trade {
            if !self.deals_on()
                || !self.has_trade_route(from_team)
                || from_team == v.team
                || v.teams_at_war(v.team, from_team)
            {
                return false;
            }
            if !v.players.iter().any(|p| p.team == from_team && p.alive) {
                return false;
            }
            if !v.diplomacy.met.contains(&from_team) {
                return false;
            }
            return !v.diplomacy.proposals.iter().any(|p| {
                (p.from == from_team && p.to == v.team) || (p.from == v.team && p.to == from_team)
            });
        }
        let probe = Order::ProposeTreaty {
            to: from_team,
            kind,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let Some(action) = v
            .diplomacy
            .actions
            .iter()
            .find(|a| legatum_core::diplomacy::same_action(&a.order, &probe))
        else {
            return false;
        };
        if kind == TreatyKind::Alliance
            && v.diplomacy
                .betrayals
                .iter()
                .any(|b| b.by == from_team && b.against == v.team)
        {
            return false;
        }
        let Some(reason) = action.blocked_reason.as_deref() else {
            return true;
        };
        if kind != TreatyKind::Alliance {
            return false;
        }
        let blocked_by_own_betrayal = v.diplomacy.betrayals.iter().any(|b| {
            b.by == v.team
                && b.against == from_team
                && reason.contains(&format!(
                    "until turn {}: betrayed on turn {}",
                    b.until, b.turn
                ))
        });
        let has_outstanding_proposal = v.diplomacy.proposals.iter().any(|p| {
            (p.from == from_team && p.to == v.team) || (p.from == v.team && p.to == from_team)
        });
        blocked_by_own_betrayal && !has_outstanding_proposal
    }

    /// Find the exact integer Gold threshold at which this AI accepts an incoming `kind` offer
    /// from `from_team`.
    #[cfg(test)]
    pub(crate) fn suggest_deal_gold(
        &mut self,
        from_team: TeamId,
        kind: TreatyKind,
        gold_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> DealSuggestion {
        self.suggest_deal_gold_with_resources(
            from_team,
            kind,
            gold_per_turn,
            &[],
            max_payer_gold,
            max_receiver_gold,
        )
    }

    /// Find the exact integer Gold threshold at which this AI accepts an incoming `kind` offer
    /// from `from_team` with optional strategic resources.
    #[cfg(test)]
    pub(crate) fn suggest_deal_gold_with_resources(
        &mut self,
        from_team: TeamId,
        kind: TreatyKind,
        gold_per_turn: i32,
        resources: &[ResourceTerm],
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> DealSuggestion {
        self.suggest_deal_gold_with_food(
            from_team,
            kind,
            gold_per_turn,
            resources,
            0,
            max_payer_gold,
            max_receiver_gold,
        )
    }

    /// Quote a deal including Food per turn, signed like Gold per turn.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn suggest_deal_gold_with_food(
        &mut self,
        from_team: TeamId,
        kind: TreatyKind,
        gold_per_turn: i32,
        resources: &[ResourceTerm],
        food_per_turn: i32,
        max_payer_gold: i32,
        max_receiver_gold: i32,
    ) -> DealSuggestion {
        let v = self.view();
        if v.diplomacy.legacy
            || from_team == v.team
            || !(-legatum_core::diplomacy::MAX_DEAL_FOOD..=legatum_core::diplomacy::MAX_DEAL_FOOD)
                .contains(&food_per_turn)
            || (!self.deals_on() && food_per_turn != 0)
        {
            return DealSuggestion::Refused { reason: None };
        }
        if !resources.is_empty() {
            let mut seen = BTreeSet::new();
            for term in resources {
                if term.amount == 0
                    || !(-legatum_core::diplomacy::MAX_DEAL_RESOURCE
                        ..=legatum_core::diplomacy::MAX_DEAL_RESOURCE)
                        .contains(&term.amount)
                    || !seen.insert(term.resource)
                {
                    return DealSuggestion::Refused { reason: None };
                }
            }
            // Requester-side legality from public `spare_supply`:
            // at least one living member of `from_team` must have mutually revealed every resource
            // in the offer and have enough to sell of every resource `from_team`
            // proposes to export (`amount > 0`).
            let requester_can_propose = v.players.iter().any(|p| {
                p.team == from_team
                    && p.alive
                    && resources.iter().all(|t| {
                        v.diplomacy
                            .spare_supply
                            .get(&p.id)
                            .and_then(|m| m.get(&t.resource))
                            .is_some_and(|&sp| t.amount <= 0 || sp >= t.amount)
                    })
            });
            if !requester_can_propose {
                return DealSuggestion::Refused { reason: None };
            }
        }
        let probe = Order::ProposeTreaty {
            to: from_team,
            kind,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn,
            resources: resources.to_vec(),
        };
        if !self.incoming_treaty_legal(from_team, kind) {
            let reason = (kind == TreatyKind::Alliance
                && v.diplomacy
                    .actions
                    .iter()
                    .any(|a| legatum_core::diplomacy::same_action(&a.order, &probe))
                && v.diplomacy
                    .betrayals
                    .iter()
                    .any(|b| b.by == from_team && b.against == v.team))
            .then_some(DealRefusalReason::BrokenPact);
            return DealSuggestion::Refused { reason };
        }
        let open = TreatyBudget::of(v);
        let first_score = self
            .treaty_score(from_team, kind, &probe, &open)
            .unwrap_or(i32::MIN);
        let synthetic_id = ProposalId(
            v.diplomacy
                .proposals
                .iter()
                .map(|p| p.id.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        );
        let (budget, earlier_decisions, _) = self.prepare_and_answer_incoming(
            Some((std::cmp::Reverse(first_score), synthetic_id)),
            None,
        );
        let response_index = self.orders.len() + earlier_decisions.len();
        if crate::difficulty::order_lapses(self.difficulty, self.seed, v, response_index) {
            return DealSuggestion::NoAnswer;
        }
        let oath_target = self.sparta_expedition_target();
        let base_score =
            self.response_base_score_with_veto(from_team, kind, &probe, &budget, oath_target);
        let deals = self.deals_on();
        let res_vec = resources.to_vec();
        let eval = |gold: i32| -> Result<i32, TreatyVeto> {
            let proposal = PeaceProposal {
                settlement: Some(Default::default()),
                id: synthetic_id,
                kind,
                from: from_team,
                to: v.team,
                proposer: PlayerId(0),
                created_turn: v.turn + 1,
                respond_by: v.turn + 1,
                relation_version: 0,
                gold,
                gold_per_turn,
                food_per_turn,
                resources: res_vec.clone(),
                consents: Vec::new(),
                needs: vec![v.team],
                required_teams: vec![from_team, v.team],
                explanation: None,
            };
            // A tired side signs any Peace that asks nothing of it.
            if self.settlement_answer(&proposal, from_team) == Some(true) {
                return Ok(0);
            }
            if deals {
                return self.deal_response_with_veto(&proposal, from_team, base_score, None);
            }
            base_score
        };

        // Incoming quote direction: `from_team` is the proposer's team and `v.team` is the
        // recipient team. Core forbids Gold/GPT when the specific proposer uses no Gold OR when
        // any living member of the recipient team (`v.team`) uses no Gold. On a mixed proposer
        // team (e.g. Rome + Inca), the WASM bridge enforces the exact proposer ID (`from_id`);
        // here we only force 0-Gold from `from_team` when every living member of `from_team`
        // uses no Gold, while always checking any living member of our own recipient team `v.team`.
        let no_gold_pair = self.team_has_no_gold(v.team) || self.team_all_no_gold(from_team);
        if !deals || no_gold_pair || (kind != TreatyKind::Peace && !self.has_trade_route(from_team))
        {
            if no_gold_pair
                && (gold_per_turn != 0
                    || (kind == TreatyKind::Trade && resources.is_empty() && food_per_turn == 0))
            {
                return DealSuggestion::Refused { reason: None };
            }
            return match eval(0) {
                Ok(s) if s >= 0 => DealSuggestion::Accepted {
                    gold: 0,
                    affordable: true,
                },
                Ok(_) => DealSuggestion::Refused { reason: None },
                Err(veto) => DealSuggestion::Refused {
                    reason: veto.public_reason(),
                },
            };
        }

        let max_pay = max_payer_gold.clamp(0, MAX_DEAL_GOLD);
        let max_recv = max_receiver_gold.clamp(0, MAX_DEAL_GOLD);
        let mut lo = -max_recv;
        let mut hi = MAX_DEAL_GOLD;
        match eval(hi) {
            Ok(s) if s >= 0 => {}
            Ok(_) => return DealSuggestion::Refused { reason: None },
            Err(veto) => {
                return DealSuggestion::Refused {
                    reason: veto.public_reason(),
                };
            }
        }
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if eval(mid).is_ok_and(|s| s >= 0) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        DealSuggestion::Accepted {
            gold: lo,
            affordable: lo <= max_pay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::peaceful_deals_game;
    use legatum_core::diplomacy::ProposalId;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::market::sell_total;
    use legatum_core::state::Map;
    use legatum_core::{
        Faction, GameSetup, GameState, Hex, PlayerView, Resource, Terrain, player_view, rules,
        visibility,
    };

    mod coherence;

    /// Two empires at War since turn 1, 500 Gold each, deals on; our army `ours`, theirs 100.
    /// Places a front-line Spearman when one side has a clear army advantage (`ours != 100`) so
    /// active-front tribute and truce-cap tests exercise live war fronts; quiet-front tests use
    /// `quiet_war_view`.
    fn war_view(ours: i32) -> PlayerView {
        let s = war_state(ours, true);
        let mut v = player_view(&s, PlayerId(0));
        for p in v.players.iter_mut() {
            p.army = if p.id == PlayerId(0) { ours } else { 100 };
        }
        v
    }

    fn quiet_war_view(ours: i32) -> PlayerView {
        let s = war_state(ours, false);
        let mut v = player_view(&s, PlayerId(0));
        for p in v.players.iter_mut() {
            p.army = if p.id == PlayerId(0) { ours } else { 100 };
        }
        v
    }

    fn war_state(ours: i32, active_front: bool) -> GameState {
        let mut setup = GameSetup::all_ai(44);
        setup.width = 28;
        setup.height = 20;
        setup.players.truncate(2);
        setup.deals = true;
        let mut s: GameState = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
        for (player, pos) in [(0, Hex::from_offset(4, 6)), (1, Hex::from_offset(24, 15))] {
            let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        if active_front {
            if ours > 100 {
                // Our vanguard approaches their city: active front without endangering our home.
                spawn_unit(
                    &mut s,
                    PlayerId(0),
                    UnitKind::Spearman,
                    Hex::from_offset(22, 15),
                );
            } else if ours < 100 {
                // Their vanguard approaches our city: active front.
                spawn_unit(
                    &mut s,
                    PlayerId(1),
                    UnitKind::Spearman,
                    Hex::from_offset(6, 6),
                );
            }
        }
        visibility::update_explored(&mut s);
        let teams = s.teams();
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&teams);
        d.relations[0].state = RelationState::War;
        d.relations[0].effective_turn = 1;
        for p in &mut s.players {
            p.gold = 500;
        }
        s.turn = 50;
        s
    }

    fn peace_from_enemy(gold: i32) -> PeaceProposal {
        peace_from_enemy_with_gpt(gold, 0)
    }

    fn peace_from_enemy_with_gpt(gold: i32, gold_per_turn: i32) -> PeaceProposal {
        PeaceProposal {
            settlement: None,
            explanation: None,
            id: ProposalId(1),
            kind: TreatyKind::Peace,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            // Baseline price tests use an older offer outside the arrival allowance.
            created_turn: 48,
            respond_by: 50,
            relation_version: 0,
            gold,
            gold_per_turn,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![TeamId(1)],
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(0), TeamId(1)],
        }
    }

    fn planner(v: &PlayerView) -> Planner<'_> {
        Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1)
    }

    #[test]
    fn a_winning_ai_asks_a_quarter_of_the_losers_treasury_and_refuses_a_free_peace() {
        let enemy = TeamId(1);
        let v = war_view(200);
        let p = planner(&v);
        assert!(p.winning_war(enemy) && !p.losing_war(enemy));
        // A quarter of the loser's public 500 Gold.
        assert_eq!(p.tribute(enemy), 125);
        assert_eq!(p.offer_gold(enemy, TreatyKind::Peace), -125);
        assert_eq!(p.offer_gold(enemy, TreatyKind::Alliance), 0);
        // A Peace the plain score would accept is refused while it pays under half the price...
        let score = Some(10);
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(0), enemy, score),
            Some(-100)
        );
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(60), enemy, score),
            Some(-100)
        );
        // ...and scored with its Gold once it pays enough.
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(70), enemy, score),
            Some(17)
        );
        // A plain score's veto stands whatever the Gold.
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(200), enemy, None),
            None
        );
    }

    #[test]
    fn an_even_war_takes_a_free_peace_and_a_broke_loser_owes_no_tribute() {
        let enemy = TeamId(1);
        let v = war_view(100);
        let p = planner(&v);
        assert!(!p.winning_war(enemy) && !p.losing_war(enemy));
        assert_eq!(p.offer_gold(enemy, TreatyKind::Peace), 0);
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(0), enemy, Some(10)),
            Some(10)
        );
        // Winning against an empire with 60 Gold: a quarter is under 20, so no price.
        let mut v = war_view(200);
        for player in v.players.iter_mut().filter(|p| p.id == PlayerId(1)) {
            player.gold = 60;
        }
        let p = planner(&v);
        assert_eq!(p.tribute(enemy), 0);
        assert_eq!(p.offer_gold(enemy, TreatyKind::Peace), 0);
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(0), enemy, Some(10)),
            Some(10)
        );
    }

    #[test]
    fn gold_owed_by_our_open_offers_is_held_back() {
        let mut v = war_view(40);
        let mut ours = peace_from_enemy(100);
        ours.from = TeamId(0);
        ours.to = TeamId(1);
        ours.proposer = PlayerId(0);
        v.diplomacy.proposals.push(ours);
        let mut p = planner(&v);
        p.hold_offer_gold();
        assert_eq!(p.gold_left, 400);
        // The truce offer is a fifth of what is left.
        assert_eq!(p.truce_offer(), 80);
    }

    #[test]
    fn gpt_discount_rate_values_10_gpt_at_240_lump_sum_gold() {
        assert_eq!(GPT_DISCOUNT_PERCENT, 80);
        assert_eq!(gpt_lump_equivalent(1), 24);
        assert_eq!(gpt_lump_equivalent(10), 240);
        assert_eq!(gpt_lump_equivalent(-10), -240);
    }

    #[test]
    fn peace_cannot_promise_recurring_trade_without_a_route() {
        let mut v = war_view(40);
        v.economy.gold = 0;
        v.economy.gold_per_turn.total = 20;
        let mut p = planner(&v);
        let enemy = TeamId(1);
        assert_eq!(p.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        for amount in [-3, 3] {
            assert_eq!(
                p.deal_response_score(&peace_from_enemy_with_gpt(0, amount), enemy, Some(10)),
                Some(-100)
            );
            assert_eq!(
                p.suggest_deal_gold(enemy, TreatyKind::Peace, amount, 500, 500),
                DealSuggestion::Refused { reason: None }
            );
        }
    }

    #[test]
    fn ai_evaluates_gpt_offers_with_80_percent_discount_and_solvency_cap() {
        let enemy = TeamId(1);
        // Winning war: enemy treasury is 500 -> tribute = 125, half = 62.5 (need pays_us * 2 >= 125, so >= 63).
        let mut v = war_view(200);
        v.diplomacy.commercial_partners.push(PlayerId(1));
        let p = planner(&v);
        assert_eq!(p.tribute(enemy), 125);
        // 2 GPT -> 48 lump-sum equiv (< 63): refused.
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, 2), enemy, Some(10)),
            Some(-100)
        );
        // 3 GPT -> 72 lump-sum equiv (>= 63): accepted with +7 score (72 / 10).
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, 3), enemy, Some(10)),
            Some(17)
        );

        // Losing war with +15 net GPT and 0 cash: respects solvency cap and truce_gpt_cap.
        let mut v = war_view(40);
        v.diplomacy.commercial_partners.push(PlayerId(1));
        v.economy.gold = 0;
        v.economy.gold_per_turn.total = 15;
        let p = planner(&v);
        // 33% of 15 = 4 GPT truce cap.
        assert_eq!(p.truce_gpt_cap(), 4);
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, -4), enemy, Some(10)),
            Some(10)
        );
        // Asking 5 GPT exceeds truce_gpt_cap (4): refused.
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, -5), enemy, Some(10)),
            Some(-100)
        );
        // Asking 20 GPT exceeds net GPT (15): refused by solvency cap.
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, -20), enemy, Some(10)),
            Some(-100)
        );
        // Losing AI with 0 cash and +20 net GPT offers 4 GPT (20% of 20 = 4 GPT = 32 equiv >= 20).
        v.economy.gold_per_turn.total = 20;
        let p = planner(&v);
        assert_eq!(p.offer_terms(enemy, TreatyKind::Peace), (0, 4));
    }

    #[test]
    fn suggest_deal_gold_returns_exact_max_extraction_when_ai_is_losing() {
        let enemy = TeamId(1);
        let v = war_view(40); // AI army 40 vs enemy 100 -> losing war
        let mut p = planner(&v);
        assert!(p.losing_war(enemy));
        let cap = p.truce_cap(); // 33% of 500 = 165
        assert_eq!(cap, 165);

        let suggestion = p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500);
        assert_eq!(
            suggestion,
            DealSuggestion::Accepted {
                gold: -cap,
                affordable: true,
            }
        );

        // Verify exact threshold: accepts at -cap, rejects at -(cap + 1).
        let probe = Order::ProposeTreaty {
            to: enemy,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let base = p.treaty_score(enemy, TreatyKind::Peace, &probe, &TreatyBudget::of(&v));
        assert!(
            p.deal_response_score(&peace_from_enemy(-cap), enemy, base)
                .is_some_and(|s| s >= 0)
        );
        assert!(
            !p.deal_response_score(&peace_from_enemy(-cap - 1), enemy, base)
                .is_some_and(|s| s >= 0)
        );

        // Respects receiver treasury cap when AI has less liquid Gold than truce_cap.
        let mut p2 = planner(&v);
        assert_eq!(
            p2.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 80),
            DealSuggestion::Accepted {
                gold: -80,
                affordable: true,
            }
        );
    }

    #[test]
    fn suggest_deal_gold_returns_exact_min_payment_when_ai_is_winning() {
        let enemy = TeamId(1);
        let mut v = war_view(200); // AI army 200 vs enemy 100 -> winning war
        v.players[0].faction = Faction::India;
        let make_planner = || {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.plan_routing = true;
            p.campaigns.plan.active = Some(crate::plan::Plan {
                kind: crate::plan::PlanKind::Peace { with: enemy },
                start_turn: v.turn - 5,
                review_turn: v.turn + 5,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            p
        };
        let mut p = make_planner();
        assert!(p.winning_war(enemy));
        // tribute = 25% of 500 = 125; AI refuses while pays_us * 2 < 125, so min is 63.
        assert_eq!(p.tribute(enemy), 125);

        let suggestion = p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500);
        let DealSuggestion::Accepted { gold, affordable } = suggestion else {
            panic!("expected Accepted, got {suggestion:?}");
        };
        assert!(
            gold >= 63,
            "expected at least half tribute (63), got {gold}"
        );
        assert!(affordable);

        // Verify exact threshold: accepts at `gold`, rejects at `gold - 1`.
        let probe = Order::ProposeTreaty {
            to: enemy,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let base = p.treaty_score(enemy, TreatyKind::Peace, &probe, &TreatyBudget::of(&v));
        assert!(
            p.deal_response_score(&peace_from_enemy(gold), enemy, base)
                .is_some_and(|s| s >= 0)
        );
        assert!(
            !p.deal_response_score(&peace_from_enemy(gold - 1), enemy, base)
                .is_some_and(|s| s >= 0)
        );

        // Reports affordable: false when proposer cannot afford the threshold.
        let mut p2 = make_planner();
        assert_eq!(
            p2.suggest_deal_gold(enemy, TreatyKind::Peace, 0, gold - 1, 500),
            DealSuggestion::Accepted {
                gold,
                affordable: false,
            }
        );
    }

    #[test]
    fn suggest_deal_gold_returns_refused_when_ai_will_not_accept() {
        let enemy = TeamId(1);
        let mut v = war_view(200);
        // Fresh war on turn 50 (effective_turn == turn) with no danger -> wants_peace is false.
        v.diplomacy.relations[0].effective_turn = 50;
        let mut p = planner(&v);
        assert!(!p.wants_peace(enemy));
        assert_eq!(
            p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Refused { reason: None }
        );
    }

    #[test]
    fn suggest_deal_gold_handles_open_borders_harmless_and_threat() {
        let other = TeamId(1);
        let peace_state = || {
            let mut setup = GameSetup::all_ai(44);
            setup.width = 28;
            setup.height = 20;
            setup.players.truncate(2);
            setup.deals = true;
            let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
            for (player, pos) in [(0, Hex::from_offset(4, 6)), (1, Hex::from_offset(24, 15))] {
                let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
                rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            visibility::update_explored(&mut s);
            let teams = s.teams();
            s.diplomacy.as_mut().unwrap().meet_all(&teams);
            for p in &mut s.players {
                p.gold = 500;
            }
            s.turn = 50;
            crate::fixture::connect_markets(&mut s);
            s
        };

        // Harmless distant neighbour at Peace -> accepts Open Borders for 1 Gold.
        let s_harmless = peace_state();
        let v = player_view(&s_harmless, PlayerId(0));
        let mut p = planner(&v);
        assert!(!p.borders_threat(other, Threat::Open));
        assert_eq!(
            p.suggest_deal_gold(other, TreatyKind::OpenBorders, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 1,
                affordable: true,
            }
        );

        // Gold a turn already in the offer counts toward the price: the proposer paying 1 Gold a
        // turn needs less lump Gold, so the quote and the live answer agree on mixed offers.
        let DealSuggestion::Accepted { gold: with_gpt, .. } =
            p.suggest_deal_gold(other, TreatyKind::OpenBorders, 1, 500, 500)
        else {
            panic!("Open Borders with Gold a turn should still be acceptable");
        };
        // 1 Gold a turn (worth 8 lump Gold to the AI) covers the 1 Gold price; the AI does not
        // hand Gold back on top, so the lump price drops to nothing.
        assert_eq!(with_gpt, 0);

        // Threatening neighbour (military unit next to our city) -> Refused at any Gold.
        let mut s_threat = peace_state();
        spawn_unit(
            &mut s_threat,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(5, 6),
        );
        visibility::update_explored(&mut s_threat);
        let v_threat = player_view(&s_threat, PlayerId(0));
        let mut p_threat = planner(&v_threat);
        assert!(p_threat.borders_threat(other, Threat::Open));
        let target_city = s_threat
            .cities
            .values()
            .find(|c| c.owner == PlayerId(0))
            .unwrap();
        assert_eq!(
            p_threat.suggest_deal_gold(other, TreatyKind::OpenBorders, 0, 500, 500),
            DealSuggestion::Refused {
                reason: Some(DealRefusalReason::StrongerNearbyArmy {
                    target_city_id: target_city.id,
                    target_city_owner: PlayerId(0),
                    target_city_pos: target_city.pos,
                    requester_pos: Hex::from_offset(5, 6),
                }),
            }
        );
    }

    fn three_player_state(at_war: bool) -> GameState {
        let mut setup = GameSetup::all_ai(44);
        setup.width = 28;
        setup.height = 20;
        setup.players.truncate(3);
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
        for (player, pos) in [
            (0, Hex::from_offset(4, 6)),
            (1, Hex::from_offset(24, 6)),
            (2, Hex::from_offset(24, 15)),
        ] {
            let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        visibility::update_explored(&mut s);
        let teams = s.teams();
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&teams);
        if at_war {
            for r in &mut d.relations {
                if r.a == TeamId(0) || r.b == TeamId(0) {
                    r.state = RelationState::War;
                    r.effective_turn = 1;
                }
            }
        }
        for p in &mut s.players {
            p.gold = 500;
        }
        s.turn = 50;
        crate::fixture::connect_markets(&mut s);
        s
    }

    /// Cities that bring seats 0 and 1 of `three_player_state` to three each: an Alliance then costs both 3 Gold a turn.
    const THREE_CITIES_EACH: [(u8, i32, i32); 4] =
        [(0, 4, 10), (0, 4, 14), (1, 18, 4), (1, 18, 10)];

    fn push_incoming(
        s: &mut GameState,
        id: u32,
        from: TeamId,
        kind: TreatyKind,
        gold: i32,
    ) -> ProposalId {
        let pid = ProposalId(id);
        let turn = s.turn;
        let d = s.diplomacy.as_mut().unwrap();
        let rel_ver = d
            .relations
            .iter()
            .find(|r| r.between(from, TeamId(0)))
            .map_or(0, |r| r.version);
        d.proposals.push(PeaceProposal {
            settlement: None,
            id: pid,
            kind,
            from,
            to: TeamId(0),
            proposer: PlayerId(from.0),
            created_turn: turn,
            respond_by: turn + 1,
            relation_version: rel_ver,
            gold,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![from],
            needs: vec![TeamId(0)],
            required_teams: vec![from, TeamId(0)],
            explanation: None,
        });
        pid
    }

    fn response_accept(orders: &[Order], pid: ProposalId) -> Option<bool> {
        orders.iter().find_map(|o| match o {
            Order::RespondToProposal {
                proposal, accept, ..
            } if *proposal == pid => Some(*accept),
            _ => None,
        })
    }

    #[test]
    fn suggest_deal_gold_accounts_for_earlier_accepted_peace_and_matches_live_orders() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        let mut s = three_player_state(true);
        // Give enemies stronger armies and a real active presence within 2 hexes of P0's city
        // (4, 6) so AI is losing both active fronts (`2 * pressure_2 >= city_power`).
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6),
        );
        spawn_unit(
            &mut s,
            PlayerId(2),
            UnitKind::Spearman,
            Hex::from_offset(5, 7),
        );
        for _ in 0..2 {
            spawn_unit(
                &mut s,
                PlayerId(1),
                UnitKind::Spearman,
                Hex::from_offset(23, 6),
            );
            spawn_unit(
                &mut s,
                PlayerId(2),
                UnitKind::Spearman,
                Hex::from_offset(23, 15),
            );
        }
        visibility::update_explored(&mut s);

        // Team 2 already sent a Peace offer asking AI to pay 165 Gold (full 33% of 500).
        // Accepting it first leaves 335 Gold, so Team 1's truce_cap drops to 335 * 33 / 100 = 110.
        let p_team2 = push_incoming(&mut s, 1, TeamId(2), TreatyKind::Peace, -165);
        let v = player_view(&s, PlayerId(0));

        let brain =
            ScriptedBrain::with_difficulty(Faction::Sparta, 1, PlayerId(0), AiDifficulty::Easy);
        let suggestion = brain.suggest_deal_gold(&v, TeamId(1), TreatyKind::Peace, 0, 500, 500);
        let DealSuggestion::Accepted { gold, affordable } = suggestion else {
            panic!("expected Accepted, got {suggestion:?}");
        };
        assert_eq!(gold, -110, "expected reduced cap after earlier 165g Peace");
        assert!(affordable);

        // A live quote is exact. A real incoming offer also gets 10% of the
        // remaining cap (11 Gold), even after the earlier acceptance.
        for (amount, accepts) in [
            (gold, true),
            (gold - 1, true),
            (gold - 11, true),
            (gold - 12, false),
        ] {
            let mut state = s.clone();
            let proposal = push_incoming(&mut state, 2, TeamId(1), TreatyKind::Peace, amount);
            let mut brain =
                ScriptedBrain::with_difficulty(Faction::Sparta, 1, PlayerId(0), AiDifficulty::Easy);
            let orders = brain.orders(&player_view(&state, PlayerId(0)));
            assert_eq!(response_accept(&orders, p_team2), Some(true));
            assert_eq!(
                response_accept(&orders, proposal),
                Some(accepts),
                "Gold {amount}"
            );
        }
    }

    #[test]
    fn suggest_deal_gold_accounts_for_earlier_accepted_alliance_and_matches_live_orders() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        let mut s = three_player_state(false);
        let v_alone = player_view(&s, PlayerId(0));
        let brain =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        let DealSuggestion::Accepted {
            gold: gold_alone, ..
        } = brain.suggest_deal_gold(&v_alone, TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("expected Alliance quote without competing offer");
        };

        // Team 2 already sent a generous Alliance offer (pays AI 500g) so AI accepts it first,
        // committing an Alliance slot (+6 penalty for Team 1's Alliance).
        let p_team2 = push_incoming(&mut s, 1, TeamId(2), TreatyKind::Alliance, 500);
        let v_competing = player_view(&s, PlayerId(0));
        let DealSuggestion::Accepted {
            gold: gold_competing,
            ..
        } = brain.suggest_deal_gold(&v_competing, TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("expected Alliance quote with competing offer");
        };
        assert!(
            gold_competing > gold_alone,
            "earlier accepted Alliance should raise quote (alone={gold_alone}, competing={gold_competing})"
        );

        // Live orders accept at `gold_competing` and reject at `gold_competing - 1`.
        let mut s_ok = s.clone();
        let p_ok = push_incoming(
            &mut s_ok,
            2,
            TeamId(1),
            TreatyKind::Alliance,
            gold_competing,
        );
        let v_ok = player_view(&s_ok, PlayerId(0));
        let mut b_ok =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        let orders_ok = b_ok.orders(&v_ok);
        assert_eq!(response_accept(&orders_ok, p_team2), Some(true));
        assert_eq!(
            response_accept(&orders_ok, p_ok),
            Some(true),
            "live AI must accept Alliance at quoted Gold ({gold_competing})"
        );

        let mut s_worse = s.clone();
        let p_worse = push_incoming(
            &mut s_worse,
            2,
            TeamId(1),
            TreatyKind::Alliance,
            gold_competing - 1,
        );
        let v_worse = player_view(&s_worse, PlayerId(0));
        let mut b_worse =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        let orders_worse = b_worse.orders(&v_worse);
        assert_eq!(response_accept(&orders_worse, p_team2), Some(true));
        assert_eq!(
            response_accept(&orders_worse, p_worse),
            Some(false),
            "live AI must reject Alliance at 1 Gold worse ({})",
            gold_competing - 1
        );
    }

    #[test]
    fn suggest_deal_gold_validates_alliance_betrayal_cooldown_directionally() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;
        use legatum_core::diplomacy::Betrayal;

        // Direction 1: AI (Team 0) betrayed player (Team 1).
        // AI cannot send an outgoing Alliance offer to Team 1, but Team 1's incoming Alliance
        // offer IS legal and can be accepted by AI.
        let mut s_ai_betrayed = three_player_state(false);
        s_ai_betrayed
            .diplomacy
            .as_mut()
            .unwrap()
            .betrayals
            .push(Betrayal {
                by: TeamId(0),
                against: TeamId(1),
                turn: 45,
                until: 70,
            });
        let v_ai_betrayed = player_view(&s_ai_betrayed, PlayerId(0));
        let outgoing_probe = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        assert!(
            v_ai_betrayed
                .diplomacy
                .actions
                .iter()
                .find(|a| legatum_core::diplomacy::same_action(&a.order, &outgoing_probe))
                .is_some_and(|a| a.blocked_reason.is_some()),
            "outgoing Alliance from betraying AI must be blocked in AI's view"
        );

        let brain =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        let DealSuggestion::Accepted { gold, .. } =
            brain.suggest_deal_gold(&v_ai_betrayed, TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("AI must still quote incoming Alliance when AI betrayed the sender");
        };

        // Live orders parity: AI accepts incoming Alliance at quoted gold and declines at gold - 1.
        let mut s_ok = s_ai_betrayed.clone();
        let pid_ok = push_incoming(&mut s_ok, 1, TeamId(1), TreatyKind::Alliance, gold);
        let mut live_ok =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        assert_eq!(
            response_accept(&live_ok.orders(&player_view(&s_ok, PlayerId(0))), pid_ok),
            Some(true),
            "live AI must accept incoming Alliance at quoted gold ({gold}) even after AI betrayed sender"
        );

        let mut s_worse = s_ai_betrayed.clone();
        let pid_worse = push_incoming(&mut s_worse, 1, TeamId(1), TreatyKind::Alliance, gold - 1);
        let mut live_worse =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        assert_eq!(
            response_accept(
                &live_worse.orders(&player_view(&s_worse, PlayerId(0))),
                pid_worse
            ),
            Some(false),
            "live AI must decline incoming Alliance at 1 Gold worse ({})",
            gold - 1
        );

        // Even when AI betrayed sender, an existing outstanding proposal between the pair still blocks.
        let mut s_dup = s_ai_betrayed.clone();
        push_incoming(&mut s_dup, 1, TeamId(1), TreatyKind::OpenBorders, 0);
        assert_eq!(
            brain.suggest_deal_gold(
                &player_view(&s_dup, PlayerId(0)),
                TeamId(1),
                TreatyKind::Alliance,
                0,
                999,
                500
            ),
            DealSuggestion::Refused { reason: None },
            "outstanding proposal between pair must still block Alliance quote"
        );

        // Direction 2: player (Team 1) betrayed AI (Team 0).
        // AI refuses the betraying sender in both suggest_deal_gold and live orders.
        let mut s_sender_betrayed = three_player_state(false);
        s_sender_betrayed
            .diplomacy
            .as_mut()
            .unwrap()
            .betrayals
            .push(Betrayal {
                by: TeamId(1),
                against: TeamId(0),
                turn: 45,
                until: 70,
            });
        let v_sender_betrayed = player_view(&s_sender_betrayed, PlayerId(0));
        assert_eq!(
            brain.suggest_deal_gold(
                &v_sender_betrayed,
                TeamId(1),
                TreatyKind::Alliance,
                0,
                999,
                500
            ),
            DealSuggestion::Refused {
                reason: Some(DealRefusalReason::BrokenPact),
            },
            "AI must refuse Alliance quote when sender betrayed AI"
        );

        let pid_refused = push_incoming(
            &mut s_sender_betrayed,
            1,
            TeamId(1),
            TreatyKind::Alliance,
            999,
        );
        let mut live_refused =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Easy);
        assert_eq!(
            response_accept(
                &live_refused.orders(&player_view(&s_sender_betrayed, PlayerId(0))),
                pid_refused
            ),
            Some(false),
            "live AI must decline incoming Alliance from betraying sender"
        );
    }

    #[test]
    fn suggest_deal_gold_reports_no_answer_when_very_easy_response_lapses() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        let s = three_player_state(false);
        let v = player_view(&s, PlayerId(0));

        let lapsed_seed = (0u64..200)
            .find(|&seed| crate::difficulty::order_lapses(AiDifficulty::VeryEasy, seed, &v, 0))
            .expect("some seed must trigger Very Easy lapse on order 0");
        let kept_seed = (0u64..200)
            .find(|&seed| !crate::difficulty::order_lapses(AiDifficulty::VeryEasy, seed, &v, 0))
            .expect("some seed must keep order 0 on Very Easy");

        let brain_lapsed = ScriptedBrain::with_difficulty(
            Faction::Athens,
            lapsed_seed,
            PlayerId(0),
            AiDifficulty::VeryEasy,
        );
        assert_eq!(
            brain_lapsed.suggest_deal_gold(&v, TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::NoAnswer,
            "Very Easy quote must return NoAnswer when seeded lapse drops the response order"
        );

        // Live Very Easy brain drops the response order on the lapsed seed.
        let mut s_lapsed = s.clone();
        let pid_lapsed = push_incoming(&mut s_lapsed, 1, TeamId(1), TreatyKind::Alliance, 999);
        let mut live_lapsed = ScriptedBrain::with_difficulty(
            Faction::Athens,
            lapsed_seed,
            PlayerId(0),
            AiDifficulty::VeryEasy,
        );
        assert_eq!(
            response_accept(
                &live_lapsed.orders(&player_view(&s_lapsed, PlayerId(0))),
                pid_lapsed
            ),
            None,
            "live Very Easy AI must drop the response order on the lapsed seed"
        );

        // On a non-lapsed seed, Very Easy returns the exact threshold and accepts live at that Gold.
        let brain_kept = ScriptedBrain::with_difficulty(
            Faction::Athens,
            kept_seed,
            PlayerId(0),
            AiDifficulty::VeryEasy,
        );
        let DealSuggestion::Accepted { gold, .. } =
            brain_kept.suggest_deal_gold(&v, TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("Very Easy quote must return Accepted on a non-lapsed seed");
        };
        let mut s_kept = s.clone();
        let pid_kept = push_incoming(&mut s_kept, 1, TeamId(1), TreatyKind::Alliance, gold);
        let mut live_kept = ScriptedBrain::with_difficulty(
            Faction::Athens,
            kept_seed,
            PlayerId(0),
            AiDifficulty::VeryEasy,
        );
        assert_eq!(
            response_accept(
                &live_kept.orders(&player_view(&s_kept, PlayerId(0))),
                pid_kept
            ),
            Some(true),
            "live Very Easy AI must accept at quoted Gold ({gold}) on a non-lapsed seed"
        );
    }

    #[test]
    fn multiple_incoming_gpt_demands_respect_cumulative_budget_and_funding() {
        // 5-player game: P0 (Switzerland, 1000 Gold -> +10 net GPT) is at War with 4 stronger
        // enemies who each send an individually permissible 3 GPT Peace demand (4 × 3 = 12 > 10).
        let mut setup = GameSetup::all_ai(7);
        setup.deals = true;
        setup.players.truncate(5);
        setup.players[0].faction = Faction::Switzerland;
        for i in 1..5 {
            setup.players[i].faction = Faction::Rome;
        }
        let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
        for (idx, pos) in [
            // Independent spokes so making peace with one rival suffices for its route.
            (0, Hex::from_offset(14, 10)),
            (1, Hex::from_offset(3, 10)),
            (2, Hex::from_offset(24, 10)),
            (3, Hex::from_offset(14, 17)),
            (4, Hex::from_offset(14, 3)),
        ] {
            let settler = spawn_unit(&mut s, PlayerId(idx), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        s.turn = 25;
        let p0 = PlayerId(0);
        let front_pos = [
            Hex::from_offset(12, 10),
            Hex::from_offset(16, 10),
            Hex::from_offset(14, 12),
            Hex::from_offset(14, 8),
        ];
        for i in 1..5 {
            let enemy = PlayerId(i as u8);
            // Each enemy has a stronger army and a visible unit near P0's city (active front).
            spawn_unit(&mut s, enemy, UnitKind::Spearman, front_pos[i - 1]);
            for k in 0..3 {
                spawn_unit(
                    &mut s,
                    enemy,
                    UnitKind::Spearman,
                    Hex::from_offset(i as i32, k),
                );
            }
        }
        let teams = s.teams();
        if let Some(d) = s.diplomacy.as_mut() {
            d.meet_all(&teams);
            for r in &mut d.relations {
                if r.a == TeamId(0) || r.b == TeamId(0) {
                    r.state = RelationState::War;
                    r.effective_turn = 1;
                    r.war_id = Some(1);
                }
            }
        }
        crate::fixture::connect_markets(&mut s);
        // Each enemy proposes Peace asking P0 for 3 GPT (gold_per_turn = -3).
        let mut orders = std::collections::BTreeMap::new();
        for i in 1..5 {
            orders.insert(
                PlayerId(i as u8),
                vec![Order::ProposeTreaty {
                    to: TeamId(0),
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: -3,
                    food_per_turn: 0,
                    resources: Vec::new(),
                }],
            );
        }
        let (mut s, _) = rules::resolve_turn(&s, &orders);
        // Tune P0's treasury so its net Gold/turn is exactly 10.
        let base_net = legatum_core::economy::player_income(&s, p0).gold.total;
        let needed_interest = (10 - base_net).max(0);
        s.players[0].gold = (s.players[0].gold + needed_interest * 100).max(0);
        visibility::update_explored(&mut s);

        let v = player_view(&s, p0);
        assert_eq!(v.economy.gold_per_turn.total, 10);
        assert_eq!(v.diplomacy.proposals.len(), 4);

        let mut p = planner(&v);
        let net_before = p.planned_net_gold(0);
        p.plan_diplomacy();
        let accepted_gpt: i32 = p
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } => v
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|pr| pr.id == *proposal)
                    .map(|pr| (-pr.gold_per_turn).max(0)),
                _ => None,
            })
            .sum();

        // First 3 GPT demand is accepted (3 <= floor(10 * 33%)); remaining available_gpt is 7,
        // so truce_gpt_cap drops to 2 and the other three 3 GPT demands are declined.
        assert_eq!(accepted_gpt, 3, "orders: {:?}", p.orders);
        assert_eq!(p.gpt_committed, 3);
        assert_eq!(p.available_gpt(), 7);
        assert_eq!(p.planned_net_gold(0), net_before - 3);
        assert!(
            rules::validate_orders(&s, p0, &p.orders).is_empty(),
            "all AI diplomatic decisions must pass core cumulative GPT validation"
        );
    }

    /// More of a material than any empire in these games has a use for.
    const PLENTY: i32 = 400;

    fn hold(s: &mut GameState, p: PlayerId, kind: SupplyKind, amount: i32) {
        s.player_mut(p).stock.insert(kind, amount);
    }

    /// How much Iron covers everything `p` would use it for.
    fn iron_wanted(s: &GameState, p: PlayerId) -> i32 {
        let v = player_view(s, p);
        let planner = planner(&v);
        supply_value::unmet_cached(&v, &planner.supply_demand, Resource::Iron) * LOT
    }

    #[test]
    fn grain_bid_is_limited_to_unmet_hunger_and_recurring_budget() {
        let mut s = peaceful_deals_game(2);
        let city = s
            .cities
            .values_mut()
            .find(|c| c.owner == PlayerId(0))
            .unwrap();
        city.population = 15;
        let mut v = player_view(&s, PlayerId(0));
        v.economy.gold_per_turn.total = 8;
        let mut p = planner(&v);
        assert!(p.food_need() > 1);
        let offers = p.plan_trade_offers(&BTreeSet::new());
        assert!(
            offers.iter().any(|(_, _, _, o)| matches!(
                o,
                Order::ProposeTreaty {
                    gold: 0,
                    food_per_turn: -1,
                    gold_per_turn: 2,
                    ..
                }
            )),
            "{offers:?}"
        );
        p.food_bought = p.food_need();
        assert_eq!(p.food_need(), 0);
        assert_eq!(p.food_terms_value(TeamId(1), 1, None, false), Some(0));
        v.diplomacy.commercial_partners.clear();
        assert!(planner(&v).plan_trade_offers(&BTreeSet::new()).is_empty());
    }

    #[test]
    fn every_pending_food_request_counts_toward_hunger() {
        let mut s = peaceful_deals_game(2);
        let city = s.cities.values_mut().find(|c| c.owner == PlayerId(0));
        city.unwrap().population = 30;
        let mut v = player_view(&s, PlayerId(0));
        let need = planner(&v).food_need();
        let mut pending = 0;
        for food in 1..=5 {
            let mut request = peace_from_enemy(0);
            request.proposer = PlayerId(0);
            request.food_per_turn = -food;
            v.diplomacy.proposals.push(request);
            pending += food;
            assert!(need > pending, "the city must stay hungry: {need}");
            assert_eq!(planner(&v).food_need(), need - pending);
        }
    }

    #[test]
    fn only_recurring_payments_can_buy_grain_and_suspended_promises_stay_reserved() {
        let mut s = peaceful_deals_game(3);
        s.cities
            .values_mut()
            .find(|c| c.owner == PlayerId(0))
            .unwrap()
            .population = 15;
        let mut v = player_view(&s, PlayerId(0));
        v.economy.gold_per_turn.total = 8;
        let other = TeamId(1);
        let mut p = planner(&v);
        assert!(p.food_need() >= 2);
        for gpt in [0, -1, -2] {
            let quote =
                p.suggest_deal_gold_with_food(other, TreatyKind::Trade, gpt, &[], 2, 500, 500);
            assert_eq!(
                quote,
                DealSuggestion::Accepted {
                    gold: 0,
                    affordable: true
                }
            );
        }
        v.diplomacy
            .gpt_deals
            .push(legatum_core::diplomacy::ActiveGptDeal {
                from: PlayerId(0),
                to: PlayerId(2),
                gold_per_turn: 4,
                turns_left: 10,
            });
        assert_eq!(planner(&v).available_gpt(), 8);
        // Told that the road is cut, however open the known roads look.
        v.diplomacy.blocked_partners = vec![PlayerId(2)];
        let p = planner(&v);
        assert_eq!(p.available_gpt(), 4);
        assert_eq!(p.trade_gpt_cap(), 1);
        assert!(p.plan_trade_offers(&BTreeSet::new()).iter().all(
            |(_, _, _, o)| !matches!(o,Order::ProposeTreaty{food_per_turn,..} if *food_per_turn<0)
        ));
    }

    #[test]
    fn an_offer_cannot_borrow_a_teammates_road_or_food_budget() {
        let mut v = player_view(&peaceful_deals_game(3), PlayerId(0));
        let team = TeamId(1);
        v.players
            .iter_mut()
            .find(|p| p.id == PlayerId(2))
            .unwrap()
            .team = team;
        let mut offer = peace_from_enemy(100);
        offer.kind = TreatyKind::Trade;
        offer.food_per_turn = -1;
        v.diplomacy.commercial_partners = vec![PlayerId(2)];
        v.diplomacy.exportable_food = vec![(PlayerId(2), 10)];
        let score = |v: &PlayerView| planner(v).deal_response_score(&offer, team, Some(10));
        assert_eq!(score(&v), Some(-100));
        v.diplomacy.commercial_partners.push(PlayerId(1));
        v.diplomacy.exportable_food.push((PlayerId(1), 0));
        assert_eq!(score(&v), Some(-100));
        v.diplomacy.exportable_food[1].1 = 5;
        assert!(score(&v).is_some_and(|s| s > 0));
    }

    #[test]
    fn grain_needs_a_route_and_cannot_be_sold_twice() {
        let s = peaceful_deals_game(2);
        let mut v = player_view(&s, PlayerId(0));
        let other = TeamId(1);
        let spare = v
            .diplomacy
            .exportable_food
            .iter()
            .find(|(id, _)| *id == PlayerId(1))
            .unwrap()
            .1;
        assert!(spare > 0);
        let mut p = planner(&v);
        let quote = p.suggest_deal_gold_with_food(other, TreatyKind::Trade, 0, &[], -1, 500, 500);
        assert_eq!(
            quote,
            DealSuggestion::Accepted {
                gold: -trade_gpt_value(-1),
                affordable: true
            }
        );
        p.food_sold = spare;
        assert_eq!(p.food_terms_value(other, -1, None, false), None);
        assert_eq!(p.food_terms_value(other, 1, None, false), Some(0));
        v.diplomacy.commercial_partners.clear();
        let mut p = planner(&v);
        assert_eq!(
            p.suggest_deal_gold_with_food(other, TreatyKind::Trade, 0, &[], -1, 500, 500),
            DealSuggestion::Refused { reason: None }
        );
        assert!(p.plan_trade_offers(&BTreeSet::new()).is_empty());
    }

    #[test]
    fn resource_bid_strictly_below_ask_and_refuses_unwanted_surplus() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        // P0 and P1 have more Iron than they need (P2 has none).
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        hold(&mut s, p1, SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s);

        let v = player_view(&s, p0);
        let mut p = planner(&v);
        // Unwanted surplus: bid is 0, and the ask is no less than the market pays.
        assert_eq!(p.resource_buy_gold(SupplyKind::Iron, LOT), 0);
        let ask = p.resource_ask_gold(TeamId(1), SupplyKind::Iron, LOT);
        assert_eq!(ask, p.likely_ask(SupplyKind::Iron, LOT));
        assert!(ask > sell_total(SupplyKind::Iron, 0, LOT), "ask={ask}");
        assert!(p.resource_buy_gold(SupplyKind::Iron, LOT) < ask);

        // Quoting offering 10 Iron from P1 (who actually has Iron) to P0: P0 refuses to pay even 1 Gold.
        let sell_to_ai = p.suggest_deal_gold_with_resources(
            TeamId(1),
            TreatyKind::Trade,
            0,
            &[ResourceTerm {
                resource: SupplyKind::Iron,
                amount: LOT,
            }],
            500,
            500,
        );
        assert_eq!(
            sell_to_ai,
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true
            }
        );

        // Quoting offering 10 Iron from P2 (who has 0 Iron) is refused by requester-side legality.
        assert_eq!(
            p.suggest_deal_gold_with_resources(
                TeamId(2),
                TreatyKind::Trade,
                0,
                &[ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: LOT,
                }],
                500,
                500,
            ),
            DealSuggestion::Refused { reason: None }
        );

        // Duplicate or zero resource terms are refused; empty Trade is never accepted at 0 Gold.
        assert_eq!(
            p.suggest_deal_gold_with_resources(
                TeamId(1),
                TreatyKind::Trade,
                0,
                &[
                    ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: LOT,
                    },
                    ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: LOT,
                    },
                ],
                500,
                500,
            ),
            DealSuggestion::Refused { reason: None }
        );
        assert_eq!(
            p.suggest_deal_gold_with_resources(TeamId(1), TreatyKind::Trade, 0, &[], 500, 500),
            DealSuggestion::Accepted {
                gold: 1,
                affordable: true
            }
        );

        // Quoting buying 10 Iron from P0: human must pay at least `ask`.
        let buy_from_ai = p.suggest_deal_gold_with_resources(
            TeamId(1),
            TreatyKind::Trade,
            0,
            &[ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -LOT,
            }],
            500,
            500,
        );
        assert_eq!(
            buy_from_ai,
            DealSuggestion::Accepted {
                gold: ask,
                affordable: true
            }
        );
    }

    /// Goods bought from one AI can be sold to another only while that AI has a use left for
    /// them, so the same resale can't be repeated: each unit sold is one the buyer needed.
    #[test]
    fn an_ai_stops_paying_a_reseller_once_its_uses_are_covered() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        visibility::update_explored(&mut s);
        let wanted = iron_wanted(&s, p0);
        // In one turn, a lot at a time.
        hold(&mut s, p0, SupplyKind::Iron, 0);
        let v = player_view(&s, p0);
        let mut p = planner(&v);
        let mut sold = 0;
        while p.resource_buy_gold(SupplyKind::Iron, LOT) > 0 {
            *p.resource_bought_committed
                .entry(SupplyKind::Iron)
                .or_default() += LOT;
            sold += LOT;
            assert!(sold < wanted + LOT, "still paying after {sold} of {wanted}");
        }
        assert!(sold > 0);
        // On a later turn, with what it bought in stock.
        hold(&mut s, p0, SupplyKind::Iron, sold);
        let v = player_view(&s, p0);
        assert_eq!(planner(&v).resource_buy_gold(SupplyKind::Iron, LOT), 0);
    }

    /// Buying from an AI and selling back to it never leaves the player with free Gold, whatever
    /// the AI holds, however either side of it is split into deals, in either order.
    #[test]
    fn no_purchase_and_sale_with_one_ai_gives_free_gold() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(2)) {
                r.state = RelationState::Alliance;
            }
        }
        visibility::update_explored(&mut s);
        let wanted = iron_wanted(&s, p0);
        assert!(wanted >= 2 * LOT);
        // Splits of the same 24 Iron: one deal, uneven deals, and single units.
        let splits: [&[i32]; 4] = [&[24], &[10, 14], &[1, 3, 20], &[1; 24]];
        for held in [0, 7, LOT, wanted - 5, wanted, wanted + 13, PLENTY] {
            hold(&mut s, p0, SupplyKind::Iron, held);
            let v = player_view(&s, p0);
            for (buyer, buy_first) in [(1, true), (1, false), (2, true), (2, false)] {
                for (buys, sells) in splits
                    .iter()
                    .flat_map(|b| splits.iter().map(move |s| (b, s)))
                {
                    let mut p = planner(&v);
                    let mut gold = 0;
                    for buying in [buy_first, !buy_first] {
                        for &n in if buying { *buys } else { *sells } {
                            let settled = if buying {
                                gold -= p.resource_ask_gold(TeamId(buyer), SupplyKind::Iron, n);
                                &mut p.resource_committed
                            } else {
                                gold += p.resource_buy_gold(SupplyKind::Iron, n);
                                &mut p.resource_bought_committed
                            };
                            *settled.entry(SupplyKind::Iron).or_default() += n;
                        }
                    }
                    assert!(
                        gold < 0,
                        "holding {held}, team {buyer}, buy first {buy_first}: \
                         {buys:?} bought and {sells:?} sold left {gold} Gold"
                    );
                }
            }
        }
    }

    #[test]
    fn gold_gpt_loan_spread_blocks_arbitrage_and_refuses_threats_and_betrayers() {
        assert_eq!(trade_gpt_value(10), 210);
        assert_eq!(trade_gpt_value(-10), -300);

        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        // Make P0 equal/stronger so P1 is not a threat.
        spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(3, 11));
        visibility::update_explored(&mut s);

        let v = player_view(&s, p0);
        let mut p = planner(&v);
        // Human offers 10 GPT to borrow lump Gold: AI lends at most min(210, trade_lump_cap).
        let borrow =
            p.suggest_deal_gold_with_resources(TeamId(1), TreatyKind::Trade, 10, &[], 500, 500);
        let lent = match borrow {
            DealSuggestion::Accepted { gold, .. } => -gold,
            other => panic!("expected AI to lend to peaceful non-threat: {other:?}"),
        };
        assert!(lent > 0 && lent <= 210, "lent={lent}");

        // Round-trip: lending `lent` lump Gold back to AI for -10 GPT is refused (needs >= 300).
        let round_trip =
            p.suggest_deal_gold_with_resources(TeamId(1), TreatyKind::Trade, -10, &[], lent, 500);
        match round_trip {
            DealSuggestion::Refused { .. } => {}
            DealSuggestion::Accepted { gold, .. } => {
                assert!(
                    gold > lent,
                    "round trip must strictly lose Gold: {gold} vs {lent}"
                );
            }
            DealSuggestion::NoAnswer | DealSuggestion::Unavailable => {
                panic!("unexpected quote outcome: {round_trip:?}")
            }
        }

        // Betrayer is refused loans outright.
        s.diplomacy
            .as_mut()
            .unwrap()
            .betrayals
            .push(legatum_core::diplomacy::Betrayal {
                by: TeamId(1),
                against: TeamId(0),
                turn: 5,
                until: 25,
            });
        let v_betrayed = player_view(&s, p0);
        let mut p_betrayed = planner(&v_betrayed);
        assert_eq!(
            p_betrayed.suggest_deal_gold_with_resources(
                TeamId(1),
                TreatyKind::Trade,
                10,
                &[],
                500,
                500,
            ),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true
            }
        );
    }

    #[test]
    fn resource_sell_refuses_leaders_and_prices_warring_ally_at_allied_discount() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        // P0 has Iron to sell, and P1 a treasury to pay the allied ask.
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        s.players[1].gold = 500;
        // Make P1 a living Ally of P0 fighting an unrelated war against P2 (P0 is at peace with P2).
        if let Some(d) = s.diplomacy.as_mut() {
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)))
            {
                r.state = RelationState::Alliance;
            }
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(1), TeamId(2)))
            {
                r.state = RelationState::War;
            }
        }
        visibility::update_explored(&mut s);

        // Sham-war ally must NOT get free Iron; pays the 85% allied discount.
        s.turn = 5; // not divisible by TRADE_SELL_EVERY_TURNS -> no proactive 0-Gold gift either
        let v = player_view(&s, p0);
        let p = planner(&v);
        let ask = |p: &Planner<'_>, to| p.resource_ask_gold(TeamId(to), SupplyKind::Iron, LOT);
        assert_eq!(ask(&p, 1), p.likely_ask(SupplyKind::Iron, LOT));
        // Iron it has a use for costs more, and an ally pays 85% of that.
        let mut short = v.clone();
        short.stockpiles[0].held = LOT;
        let p_short = planner(&short);
        assert!(ask(&p_short, 1) > ask(&p, 1));
        assert_eq!(ask(&p_short, 1), (ask(&p_short, 2) * 85 + 99) / 100);
        let off_cadence_offers = p.plan_trade_offers(&BTreeSet::new());
        assert!(
            !off_cadence_offers
                .iter()
                .any(|(_, to, _, _)| *to == TeamId(1)),
            "must not send unconditional 0-Gold wartime resource gift, got {off_cadence_offers:?}"
        );

        // On periodic sell cadence, warring ally is eligible for a paid Iron offer at 85% ask.
        s.turn = TRADE_SELL_EVERY_TURNS * 2;
        let v_sell = player_view(&s, p0);
        let p_sell = planner(&v_sell);
        let offers = p_sell.plan_trade_offers(&BTreeSet::new());
        let paid_ally_offer = offers
            .iter()
            .find(|(_, to, kind, _)| *to == TeamId(1) && *kind == TreatyKind::Trade);
        let Some((_, _, _, ally_order)) = paid_ally_offer else {
            panic!("expected paid allied Iron sale offer, got {offers:?}");
        };
        assert_eq!(
            ally_order,
            &Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Trade,
                gold: -p_sell.resource_ask_gold(TeamId(1), SupplyKind::Iron, MAX_LOTS * LOT),
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: MAX_LOTS * LOT,
                }],
            }
        );
        assert!(
            rules::validate_orders(&s, p0, std::slice::from_ref(ally_order)).is_empty(),
            "paid warring-ally sale order must pass core validation"
        );

        // Runaway VP leader (P2 near victory) is refused strategic supply.
        let mut v_lead = player_view(&s, p0);
        if let Some(st) = v_lead.standings.iter_mut().find(|st| st.team == TeamId(2)) {
            st.vp = st.target.saturating_sub(1);
        }
        let mut p_lead = planner(&v_lead);
        assert!(p_lead.resource_sell_refused(TeamId(2)));
        assert_eq!(
            p_lead.suggest_deal_gold_with_resources(
                TeamId(2),
                TreatyKind::Trade,
                0,
                &[ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -LOT,
                }],
                500,
                500,
            ),
            DealSuggestion::Refused { reason: None }
        );

        // An ALLY that is the active coalition pact target cannot bypass `resource_sell_refused`.
        let mut v_ally_pact = player_view(&s, p0);
        v_ally_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(1),
            members: vec![TeamId(2)],
            launched: None,
            strength: 100,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        let mut p_ally_pact = planner(&v_ally_pact);
        assert!(
            p_ally_pact.resource_sell_refused(TeamId(1)),
            "ally that is pact.target must be refused strategic supply"
        );
        assert_eq!(
            p_ally_pact.suggest_deal_gold_with_resources(
                TeamId(1),
                TreatyKind::Trade,
                0,
                &[ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -LOT,
                }],
                500,
                500,
            ),
            DealSuggestion::Refused { reason: None }
        );

        // An ALLY that is our diplomatic_target() (e.g. 60%+ with 15pt lead) is also refused.
        let mut v_ally_target = player_view(&s, p0);
        for st in v_ally_target.standings.iter_mut() {
            st.target = 10;
            st.vp = if st.team == TeamId(1) { 7 } else { 2 };
        }
        let p_ally_target = planner(&v_ally_target);
        assert_eq!(p_ally_target.diplomatic_target(), Some(TeamId(1)));
        assert!(
            p_ally_target.resource_sell_refused(TeamId(1)),
            "ally that is diplomatic_target() must be refused strategic supply"
        );
    }

    #[test]
    fn proactive_trade_sells_to_an_ally_until_it_has_enough_for_one_use() {
        let mut s = peaceful_deals_game(4);
        let (p0, p1, p3) = (PlayerId(0), PlayerId(1), PlayerId(3));
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        s.players[p1.0 as usize].gold = 500;
        s.players[p3.0 as usize].gold = 500;
        s.turn = TRADE_SELL_EVERY_TURNS * 2;
        // Make P1 a living Ally of P0 at War with P2; P3 remains at Peace with P0.
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Alliance;
            } else if r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
            }
        }
        visibility::update_explored(&mut s);
        let sale = |s: &GameState, to: TeamId, resource: SupplyKind| {
            let v = player_view(s, p0);
            let p = planner(&v);
            let amount = MAX_LOTS * LOT;
            p.plan_trade_offers(&BTreeSet::new())
                .iter()
                .any(|(_, _, _, order)| {
                    order
                        == &Order::ProposeTreaty {
                            to,
                            kind: TreatyKind::Trade,
                            gold: -p.resource_ask_gold(to, resource, amount),
                            gold_per_turn: 0,
                            food_per_turn: 0,
                            resources: vec![ResourceTerm { resource, amount }],
                        }
                })
        };
        assert!(
            sale(&s, TeamId(1), SupplyKind::Iron),
            "the ally has no Iron"
        );

        // The ally can build something with what it holds now; P3 still has none.
        hold(&mut s, p1, SupplyKind::Iron, LOT);
        assert!(!sale(&s, TeamId(1), SupplyKind::Iron));
        assert!(sale(&s, TeamId(3), SupplyKind::Iron));

        // Niter, which the ally lacks, is still offered to it.
        for p in [p0, p1] {
            s.player_mut(p)
                .techs
                .insert(legatum_core::TechId::Gunpowder);
        }
        hold(&mut s, p0, SupplyKind::Niter, PLENTY);
        assert!(sale(&s, TeamId(1), SupplyKind::Niter));
    }

    #[test]
    fn proactive_trade_sells_surplus_and_buys_when_short_matching_live_quotes() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        // P0 has more Iron than it needs; P1 has none and a city ready for a Forge.
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        let city = s.cities.values_mut().find(|c| c.owner == p1).unwrap();
        city.population = 5;
        city.buildings.insert(legatum_core::BuildingKind::Workshop);
        // Equalize armies so neither is a threat.
        spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(3, 11));
        spawn_unit(&mut s, p1, UnitKind::Spearman, Hex::from_offset(10, 11));
        s.turn = 6; // divisible by TRADE_SELL_EVERY_TURNS (3)
        // Give P1 a treasury that can pay what the Iron is worth to it.
        s.players[1].gold = 2000;
        visibility::update_explored(&mut s);

        // P0 proactively offers to sell Iron to P1.
        let v0 = player_view(&s, p0);
        let p0_planner = planner(&v0);
        let sell_offers = p0_planner.plan_trade_offers(&BTreeSet::new());
        let sell = sell_offers
            .iter()
            .find(|(_, to, kind, _)| *to == TeamId(1) && *kind == TreatyKind::Trade);
        assert!(
            sell.is_some(),
            "P0 should offer surplus Iron to P1: {sell_offers:?}"
        );
        assert!(
            rules::validate_orders(&s, p0, std::slice::from_ref(&sell.unwrap().3)).is_empty(),
            "proactive sell order must pass core validation"
        );

        // P1 wants Iron and proactively offers to buy some from P0.
        let v1 = player_view(&s, p1);
        let p1_planner = planner(&v1);
        assert!(
            p1_planner.resource_buy_gold(SupplyKind::Iron, LOT)
                >= p1_planner.likely_ask(SupplyKind::Iron, LOT)
        );
        let buy_offers = p1_planner.plan_trade_offers(&BTreeSet::new());
        let buy = buy_offers
            .iter()
            .find(|(_, to, kind, _)| *to == TeamId(0) && *kind == TreatyKind::Trade);
        assert!(
            buy.is_some(),
            "P1 should offer to buy Iron from P0: {buy_offers:?}"
        );
        assert!(
            rules::validate_orders(&s, p1, std::slice::from_ref(&buy.unwrap().3)).is_empty(),
            "proactive buy order must pass core validation"
        );

        // Quote-matches-live-response: P0's quote for selling 10 Iron to P1 is `ask`; live
        // `plan_diplomacy` accepts at `ask` and declines at `ask - 1`.
        let mut p0_q = planner(&v0);
        let DealSuggestion::Accepted { gold: quoted, .. } = p0_q.suggest_deal_gold_with_resources(
            TeamId(1),
            TreatyKind::Trade,
            0,
            &[ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -LOT,
            }],
            500,
            500,
        ) else {
            panic!("expected P0 to quote a price for selling Iron");
        };
        assert!(quoted >= p0_q.likely_ask(SupplyKind::Iron, LOT));
        let mut orders_at = std::collections::BTreeMap::new();
        orders_at.insert(
            p1,
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Trade,
                gold: quoted,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -LOT,
                }],
            }],
        );
        let (s_at, _) = rules::resolve_turn(&s, &orders_at);
        let v_at = player_view(&s_at, p0);
        let mut p_at = planner(&v_at);
        p_at.plan_diplomacy();
        assert!(
            p_at.orders
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { accept: true, .. })),
            "P0 must accept at exact quoted price {quoted}: {:?}",
            p_at.orders
        );

        let mut orders_under = std::collections::BTreeMap::new();
        orders_under.insert(
            p1,
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Trade,
                gold: quoted - 1,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -LOT,
                }],
            }],
        );
        let (s_under, _) = rules::resolve_turn(&s, &orders_under);
        let v_under = player_view(&s_under, p0);
        let mut p_under = planner(&v_under);
        p_under.plan_diplomacy();
        assert!(
            p_under
                .orders
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { accept: false, .. })),
            "P0 must decline at quoted - 1 ({}): {:?}",
            quoted - 1,
            p_under.orders
        );
    }

    #[test]
    fn bundling_zero_value_resource_cannot_bypass_loan_safeguard() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        // Both P0 and P1 have more Iron than they need (so Iron is worth 0 Gold to P0).
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        hold(&mut s, p1, SupplyKind::Iron, PLENTY);
        // P1 betrayed P0 -> loans to P1 are disallowed.
        s.diplomacy
            .as_mut()
            .unwrap()
            .betrayals
            .push(legatum_core::diplomacy::Betrayal {
                by: TeamId(1),
                against: TeamId(0),
                turn: 5,
                until: 25,
            });
        visibility::update_explored(&mut s);

        let v = player_view(&s, p0);
        let mut p = planner(&v);
        // P1 offers 10 unwanted Iron (worth 0 to P0) + 10 GPT trying to borrow lump Gold:
        // P0 must lend 0 Gold (cannot bypass `loan_allowed` via zero-value goods).
        assert_eq!(
            p.suggest_deal_gold_with_resources(
                TeamId(1),
                TreatyKind::Trade,
                10,
                &[ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: LOT,
                }],
                500,
                500,
            ),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true
            }
        );
    }

    /// A buyer that pays per turn can declare War and stop paying, so it may owe for one use only.
    #[test]
    fn a_human_buyer_owes_for_at_most_one_use_at_a_time() {
        let mut s = peaceful_deals_game(3);
        let (seller, human) = (PlayerId(0), PlayerId(1));
        s.players[1].is_human = true;
        s.players[1].gold = 1_000;
        hold(&mut s, seller, SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s);
        push_incoming(&mut s, 900, TeamId(1), TreatyKind::Trade, 0);
        let view = player_view(&s, seller);
        let accepts = |v: &PlayerView, amount: i32, gold: i32, gold_per_turn: i32| {
            let mut offer = v.diplomacy.proposals[0].clone();
            offer.gold = gold;
            offer.gold_per_turn = gold_per_turn;
            offer.resources = vec![ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -amount,
            }];
            let score = planner(v).deal_response_score(&offer, TeamId(1), Some(0));
            score.is_some_and(|s| s >= 0)
        };
        let ask = |amount| planner(&view).resource_ask_gold(TeamId(1), SupplyKind::Iron, amount);
        let per_turn = |amount| ask(amount) / trade_gpt_value(1) + 1;

        assert!(
            accepts(&view, 3 * LOT, ask(3 * LOT), 0),
            "no limit for Gold now"
        );
        assert!(!accepts(&view, 3 * LOT, 0, per_turn(3 * LOT)));
        assert!(!accepts(&view, 2 * LOT, 0, per_turn(2 * LOT)));
        assert!(
            accepts(&view, 2 * LOT, ask(2 * LOT) - ask(LOT), per_turn(LOT)),
            "half now"
        );
        assert!(accepts(&view, LOT, 0, per_turn(LOT)), "one use on credit");
        let mut owed = view.clone();
        owed.diplomacy
            .gpt_deals
            .push(legatum_core::diplomacy::ActiveGptDeal {
                from: human,
                to: seller,
                gold_per_turn: per_turn(LOT),
                turns_left: 20,
            });
        assert!(!accepts(&owed, LOT, 0, per_turn(LOT)), "it still owes");
        assert!(accepts(&owed, LOT, ask(LOT), 0), "it can still pay now");
    }

    /// Goods are priced like raw resources: by the units they arm.
    #[test]
    fn goods_are_bought_for_the_units_they_arm_and_sold_when_there_are_plenty() {
        let mut s = peaceful_deals_game(2);
        s.setup.industry = true;
        s.setup = legatum_core::industry::apply(&s.setup.clone());
        for i in 0..2 {
            let techs = legatum_core::TechId::ALL;
            s.player_mut(PlayerId(i)).techs.extend(techs);
            hold(&mut s, PlayerId(i), SupplyKind::Munitions, PLENTY);
        }
        let worth = |s: &GameState, amount| {
            let v = player_view(s, PlayerId(0));
            let mut offer = peace_from_enemy(0);
            offer.resources = vec![ResourceTerm {
                resource: SupplyKind::Munitions,
                amount,
            }];
            planner(&v).resource_terms_value_gold(&offer, TeamId(1), Some(PlayerId(1)))
        };
        assert_eq!(worth(&s, LOT), Some(0));
        let market = sell_total(SupplyKind::Munitions, 0, LOT);
        assert!(worth(&s, -LOT).is_some_and(|gold| gold < -market));
        hold(&mut s, PlayerId(0), SupplyKind::Munitions, 0);
        assert!(worth(&s, LOT).is_some_and(|gold| gold > 0));
        assert_eq!(worth(&s, -LOT), None);
    }

    #[test]
    fn every_requested_resource_term_counts_as_already_incoming() {
        let mut s = peaceful_deals_game(2);
        // Iron for everything it wants but one use.
        let wanted = iron_wanted(&s, PlayerId(0));
        hold(&mut s, PlayerId(0), SupplyKind::Iron, wanted - LOT);
        visibility::update_explored(&mut s);
        let mut v = player_view(&s, PlayerId(0));
        assert!(planner(&v).resource_buy_gold(SupplyKind::Iron, LOT) > 0);

        let term = |resource| ResourceTerm {
            resource,
            amount: -LOT,
        };
        let mut request = peace_from_enemy(0);
        request.proposer = PlayerId(0);
        v.diplomacy.proposals.push(request);
        let mut requests = vec![vec![term(SupplyKind::Iron); 4]];
        for slot in 0..SupplyKind::ALL.len() {
            let mut terms = SupplyKind::ALL.map(term);
            terms.swap(0, slot);
            requests.push(terms.to_vec());
        }
        for terms in requests {
            v.diplomacy.proposals[0].resources = terms.clone();
            let bid = planner(&v).resource_buy_gold(SupplyKind::Iron, LOT);
            assert_eq!(bid, 0, "the Iron is already requested: {terms:?}");
        }
    }

    #[test]
    fn multiple_pending_resource_offers_price_marginal_demand_only() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let p2 = PlayerId(2);
        // P0 has Iron for everything it wants but one use. P1 and P2 have plenty to sell.
        let wanted = iron_wanted(&s, p0);
        hold(&mut s, p0, SupplyKind::Iron, wanted - LOT);
        for p in [p1, p2] {
            hold(&mut s, p, SupplyKind::Iron, PLENTY);
        }
        visibility::update_explored(&mut s);

        let v0 = player_view(&s, p0);
        let buyer = planner(&v0);
        let bid = buyer.resource_buy_gold(SupplyKind::Iron, LOT);
        assert!(bid > 0);
        assert_eq!(
            buyer.resource_buy_gold(SupplyKind::Iron, 2 * LOT),
            bid,
            "a second lot adds nothing"
        );

        // Both P1 and P2 offer 10 Iron for `bid` Gold in the same turn.
        let mut orders = std::collections::BTreeMap::new();
        for pid in [p1, p2] {
            orders.insert(
                pid,
                vec![Order::ProposeTreaty {
                    to: TeamId(0),
                    kind: TreatyKind::Trade,
                    gold: -bid,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: vec![ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: LOT,
                    }],
                }],
            );
        }
        // Give P0 a treasury that can pay it.
        s.players[0].gold = 2000;
        let (s_offers, _) = rules::resolve_turn(&s, &orders);
        let v_offers = player_view(&s_offers, p0);
        let mut p = planner(&v_offers);
        p.plan_diplomacy();
        let accepted = p
            .orders
            .iter()
            .filter(|o| matches!(o, Order::RespondToProposal { accept: true, .. }))
            .count();
        let declined = p
            .orders
            .iter()
            .filter(|o| matches!(o, Order::RespondToProposal { accept: false, .. }))
            .count();
        assert_eq!(
            accepted, 1,
            "AI must buy only the Iron it wants: {:?}",
            p.orders
        );
        assert_eq!(
            declined, 1,
            "AI must decline the second redundant Iron offer: {:?}",
            p.orders
        );
    }

    #[test]
    fn proactive_trade_honors_offer_slot_open_for_human_teams() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        // Make P1 a human team so AI offer slots rotate between P0 (rank 0) and P2 (rank 1).
        s.players[1].is_human = true;
        s.players[1].gold = 500;
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        // Make P1 a warring ally so P0 wants to send a paid Iron sale whenever P1's slot is open.
        if let Some(d) = s.diplomacy.as_mut() {
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)))
            {
                r.state = RelationState::Alliance;
            }
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(1), TeamId(2)))
            {
                r.state = RelationState::War;
            }
        }
        // Turn 9: 9 % 3 == 0 (sell cadence active) AND 9 % 2 == 1 -> P0 (rank 0) slot is CLOSED.
        s.turn = 9;
        visibility::update_explored(&mut s);
        let v_closed = player_view(&s, p0);
        assert!(!crate::diplomacy::offer_slot_open(&v_closed, TeamId(1)));
        let offers_closed = planner(&v_closed).plan_trade_offers(&BTreeSet::new());
        assert!(
            !offers_closed.iter().any(|(_, to, _, _)| *to == TeamId(1)),
            "must not send proactive Trade to human when offer slot is closed: {offers_closed:?}"
        );

        // Turn 6: 6 % 3 == 0 (sell cadence active) AND 6 % 2 == 0 -> P0 (rank 0) slot is OPEN.
        s.turn = 6;
        let v_open = player_view(&s, p0);
        assert!(crate::diplomacy::offer_slot_open(&v_open, TeamId(1)));
        let offers_open = planner(&v_open).plan_trade_offers(&BTreeSet::new());
        assert!(
            offers_open.iter().any(|(_, to, _, _)| *to == TeamId(1)),
            "must send proactive Trade to human when offer slot is open: {offers_open:?}"
        );
        let _ = p1;
    }

    #[test]
    fn suggest_deal_gold_is_monotone_across_full_gold_range() {
        let assert_monotone_and_exact = |label: &str,
                                         v: &PlayerView,
                                         from_team: TeamId,
                                         kind: TreatyKind,
                                         gpt: i32,
                                         resources: &[ResourceTerm],
                                         food: i32| {
            let mut p_eval = planner(v);
            let probe = Order::ProposeTreaty {
                to: from_team,
                kind,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: food,
                resources: resources.to_vec(),
            };
            let open = TreatyBudget::of(v);
            let first_score = p_eval
                .treaty_score(from_team, kind, &probe, &open)
                .unwrap_or(i32::MIN);
            let synthetic_id = ProposalId(
                v.diplomacy
                    .proposals
                    .iter()
                    .map(|p| p.id.0)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1),
            );
            let (budget, _, _) = p_eval.prepare_and_answer_incoming(
                Some((std::cmp::Reverse(first_score), synthetic_id)),
                None,
            );
            let oath_target = p_eval.sparta_expedition_target();
            let base_score =
                p_eval.response_base_score_with_veto(from_team, kind, &probe, &budget, oath_target);

            let mut seen_accept = false;
            let mut first_accept: Option<i32> = None;
            let mut reversals = 0usize;
            for gold in -MAX_DEAL_GOLD..=MAX_DEAL_GOLD {
                let proposal = PeaceProposal {
                    settlement: None,
                    id: synthetic_id,
                    kind,
                    from: from_team,
                    to: v.team,
                    proposer: PlayerId(0),
                    created_turn: v.turn,
                    respond_by: v.turn + 1,
                    relation_version: 0,
                    gold,
                    gold_per_turn: gpt,
                    food_per_turn: food,
                    resources: resources.to_vec(),
                    consents: Vec::new(),
                    needs: vec![v.team],
                    required_teams: vec![from_team, v.team],
                    explanation: None,
                };
                let ok = p_eval
                    .deal_response_with_veto(&proposal, from_team, base_score, None)
                    .is_ok_and(|s| s >= 0);
                if ok {
                    if !seen_accept {
                        seen_accept = true;
                        first_accept = Some(gold);
                    }
                } else if seen_accept {
                    reversals += 1;
                }
            }
            assert_eq!(
                reversals, 0,
                "{label}: quote evaluator had {reversals} accept->refuse reversals in -999..=999"
            );

            let mut p_quote = planner(v);
            let quote = p_quote.suggest_deal_gold_with_food(
                from_team,
                kind,
                gpt,
                resources,
                food,
                MAX_DEAL_GOLD,
                MAX_DEAL_GOLD,
            );
            match (first_accept, quote) {
                (Some(expected), DealSuggestion::Accepted { gold, .. }) => {
                    assert_eq!(
                        gold, expected,
                        "{label}: binary search returned {gold} != brute-force threshold {expected}"
                    );
                }
                (None, DealSuggestion::Refused { .. }) => {}
                (exp, got) => panic!("{label}: mismatch brute-force={exp:?} vs quote={got:?}"),
            }
        };

        // 1. Peace (winning, losing, even).
        for (label, army) in [("peace_win", 200), ("peace_even", 100), ("peace_lose", 40)] {
            let v = war_view(army);
            assert_monotone_and_exact(label, &v, TeamId(1), TreatyKind::Peace, 0, &[], 0);
        }

        // 2. Trade: warring ally buying Iron, non-ally buying Iron, allied pact.target refused, GPT+Iron.
        let mut s = peaceful_deals_game(3);
        let idx = s.map.index(Hex::from_offset(3, 9)).unwrap();
        s.map.tiles[idx].terrain = Terrain::Hills;
        s.map.tiles[idx].resource = Some(Resource::Iron);
        s.map.tiles[idx].owner = Some(PlayerId(0));
        if let Some(d) = s.diplomacy.as_mut() {
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)))
            {
                r.state = RelationState::Alliance;
            }
            if let Some(r) = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(1), TeamId(2)))
            {
                r.state = RelationState::War;
            }
        }
        visibility::update_explored(&mut s);
        let v_trade = player_view(&s, PlayerId(0));
        let ask_iron = [ResourceTerm {
            resource: SupplyKind::Iron,
            amount: -1,
        }];
        assert_monotone_and_exact(
            "trade_warring_ally_iron",
            &v_trade,
            TeamId(1),
            TreatyKind::Trade,
            0,
            &ask_iron,
            0,
        );
        assert_monotone_and_exact(
            "trade_warring_ally_iron_gpt",
            &v_trade,
            TeamId(1),
            TreatyKind::Trade,
            1,
            &ask_iron,
            0,
        );
        assert_monotone_and_exact(
            "trade_non_ally_iron",
            &v_trade,
            TeamId(2),
            TreatyKind::Trade,
            0,
            &ask_iron,
            0,
        );
        assert_monotone_and_exact(
            "open_borders_harmless",
            &v_trade,
            TeamId(2),
            TreatyKind::OpenBorders,
            0,
            &[],
            0,
        );
        let mut v_pact = v_trade.clone();
        v_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(1),
            members: vec![TeamId(2)],
            launched: None,
            strength: 100,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        assert_monotone_and_exact(
            "trade_allied_pact_target_refused",
            &v_pact,
            TeamId(1),
            TreatyKind::Trade,
            0,
            &ask_iron,
            0,
        );

        // 3. Alliance (normal and recent-exit hysteresis).
        let s_ally = three_player_state(false);
        let v_ally = player_view(&s_ally, PlayerId(0));
        assert_monotone_and_exact(
            "alliance_normal",
            &v_ally,
            TeamId(1),
            TreatyKind::Alliance,
            0,
            &[],
            0,
        );
        let mut v_exit = v_ally.clone();
        for r in &mut v_exit.diplomacy.relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Peace;
                r.effective_turn = v_exit.turn - 2;
                r.guarantee_until = 0;
            }
        }
        assert_monotone_and_exact(
            "alliance_recent_exit_hysteresis",
            &v_exit,
            TeamId(1),
            TreatyKind::Alliance,
            0,
            &[],
            0,
        );
    }

    #[test]
    fn trade_quote_matches_live_acceptance_immediately_after_declined_trade() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let idx = s.map.index(Hex::from_offset(3, 9)).unwrap();
        s.map.tiles[idx].terrain = Terrain::Hills;
        s.map.tiles[idx].resource = Some(Resource::Iron);
        s.map.tiles[idx].owner = Some(p0);
        spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(3, 11));
        spawn_unit(&mut s, p1, UnitKind::Spearman, Hex::from_offset(10, 11));
        hold(&mut s, p0, SupplyKind::Iron, LOT);
        visibility::update_explored(&mut s);

        // Turn N: P1 sends an underpaid Trade asking P0 for 1 Iron; P0 declines it, recording a
        // Trade resend cooldown from P1 -> P0.
        let mut orders1 = std::collections::BTreeMap::new();
        orders1.insert(
            p1,
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Trade,
                gold: 1,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Iron,
                    amount: -1,
                }],
            }],
        );
        let (s1, _) = rules::resolve_turn(&s, &orders1);
        let prop_id = s1.diplomacy.as_ref().unwrap().proposals[0].id;
        let mut orders2 = std::collections::BTreeMap::new();
        orders2.insert(
            p0,
            vec![Order::RespondToProposal {
                proposal: prop_id,
                accept: false,
                explanation: None,
            }],
        );
        let (s2, _) = rules::resolve_turn(&s1, &orders2);

        // Immediately on the next turn (while Trade cooldown exists in `peace_cooldowns`), core
        // allows P1 to send a fresh corrected Trade, and quote + live AI acceptance must agree.
        let v0 = player_view(&s2, p0);
        assert!(
            v0.diplomacy
                .peace_cooldowns
                .iter()
                .any(|c| c.from == TeamId(1) && c.to == TeamId(0) && c.kind == TreatyKind::Trade),
            "declined Trade should record a resend cooldown"
        );
        let mut q = planner(&v0);
        let DealSuggestion::Accepted { gold: quoted, .. } = q.suggest_deal_gold_with_resources(
            TeamId(1),
            TreatyKind::Trade,
            0,
            &[ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -1,
            }],
            500,
            500,
        ) else {
            panic!("quote must stay available immediately after a declined Trade");
        };
        let corrected = Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Trade,
            gold: quoted,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -1,
            }],
        };
        assert!(
            rules::validate_orders(&s2, p1, std::slice::from_ref(&corrected)).is_empty(),
            "core allows a corrected Trade immediately after a declined Trade"
        );
        let mut orders3 = std::collections::BTreeMap::new();
        orders3.insert(p1, vec![corrected]);
        let (s3, _) = rules::resolve_turn(&s2, &orders3);
        let v3 = player_view(&s3, p0);
        let mut live = planner(&v3);
        live.plan_diplomacy();
        assert!(
            live.orders
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { accept: true, .. })),
            "live AI must accept the corrected Trade at quoted price {quoted}: {:?}",
            live.orders
        );
    }

    #[test]
    fn suggest_deal_gold_reports_decisive_public_vetoes_and_hides_private_income_and_plans() {
        // 1. Near-winner veto on Alliance.
        let s = three_player_state(false);
        let mut v_near = player_view(&s, PlayerId(0));
        if let Some(st) = v_near.standings.iter_mut().find(|st| st.team == TeamId(1)) {
            st.vp = st.target.saturating_mul(85) / 100;
        }
        let mut p_near = planner(&v_near);
        assert_eq!(
            p_near.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::Refused {
                reason: Some(DealRefusalReason::NearVictory),
            }
        );

        // 2. Unaffordable Alliance upkeep on an already-insolvent or bankrupt empire is private
        //    target income/upkeep: must return None (even at MAX_DEAL_GOLD).
        let mut v_poor = player_view(&s, PlayerId(0));
        v_poor.economy.gold = 0;
        v_poor.economy.gold_per_turn.total = -1;
        let mut p_poor = planner(&v_poor);
        assert_eq!(
            p_poor.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::Refused { reason: None }
        );
        let mut v_bankrupt = player_view(&s, PlayerId(0));
        v_bankrupt.economy.gold = 0;
        v_bankrupt.economy.gold_per_turn.total = 0;
        v_bankrupt.economy.bankruptcy = Some(legatum_core::forecast::BankruptcyForecast {
            gold: Default::default(),
            disband: None,
        });
        let mut p_bankrupt = planner(&v_bankrupt);
        assert_eq!(
            p_bankrupt.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::Refused { reason: None }
        );

        // 3. Earlier campaign veto (Rush strategy against an observed neighbour within 14 hexes)
        //    takes precedence over later near-winner / upkeep checks so the reason never
        //    misattributes a private campaign veto.
        let mut s_rush = three_player_state(false);
        s_rush.turn = 3;
        let near_city_settler = spawn_unit(
            &mut s_rush,
            PlayerId(1),
            UnitKind::Settler,
            Hex::from_offset(9, 6),
        );
        rules::cities::found_city(&mut s_rush, near_city_settler, &mut vec![]).unwrap();
        let scout = spawn_unit(
            &mut s_rush,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(8, 6),
        );
        let _ = scout;
        visibility::update_explored(&mut s_rush);
        let mut v_rush = player_view(&s_rush, PlayerId(0));
        if let Some(st) = v_rush.standings.iter_mut().find(|st| st.team == TeamId(1)) {
            st.vp = st.target.saturating_mul(85) / 100;
        }
        v_rush.economy.gold = 0;
        v_rush.economy.gold_per_turn.total = 0;
        let mut p_rush = planner(&v_rush);
        p_rush.strategy = Some(crate::Strategy::Rush);
        assert_eq!(
            p_rush.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::Refused { reason: None }
        );

        // 4. Open Borders refused when proposer strictly leads the victory race.
        let mut v_leader = player_view(&s, PlayerId(0));
        if let Some(st) = v_leader
            .standings
            .iter_mut()
            .find(|st| st.team == TeamId(1))
        {
            st.vp = st.target.saturating_mul(40) / 100;
        }
        let mut p_leader = planner(&v_leader);
        assert_eq!(
            p_leader.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500),
            DealSuggestion::Refused {
                reason: Some(DealRefusalReason::VictoryLeader),
            }
        );

        // 5. Open Borders refuses GPT demands unconditionally with NoGptPayment.
        let v_plain = player_view(&s, PlayerId(0));
        let mut p_plain = planner(&v_plain);
        assert_eq!(
            p_plain.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, -5, 500, 500),
            DealSuggestion::Refused {
                reason: Some(DealRefusalReason::NoGptPayment),
            }
        );
    }

    #[test]
    fn open_borders_proximity_veto_uses_accurate_text_and_respects_requester_visibility() {
        // Place one military unit of Team 1 within 5 hexes of Team 0's city while Team 1's army
        // is WEAKER than Team 0's so the proximity fallback triggers without a strength gap.
        let mut s = three_player_state(false);
        let target_city = s.cities.values().find(|c| c.owner == PlayerId(0)).unwrap();
        let target_city_id = target_city.id;
        let target_city_pos = target_city.pos;
        let near_pos = Hex::from_offset(target_city_pos.q + 3, target_city_pos.r);
        let near_unit_id = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, near_pos);
        visibility::update_explored(&mut s);

        let mut ai_view = player_view(&s, PlayerId(0));
        for p in &mut ai_view.players {
            p.army = if p.id == PlayerId(0) { 200 } else { 50 };
        }
        let mut p = planner(&ai_view);
        let suggestion = p.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500);
        let forces_reason = DealRefusalReason::ForcesNearBorders {
            target_city_id,
            target_city_owner: PlayerId(0),
            target_city_pos,
            unit_id: near_unit_id,
            unit_pos: near_pos,
        };
        assert_eq!(
            suggestion,
            DealSuggestion::Refused {
                reason: Some(forces_reason),
            }
        );

        // When the requester can see the target's city, the accurate proximity phrasing is shown.
        let mut req_visible = player_view(&s, PlayerId(1));
        assert!(
            req_visible
                .cities
                .iter()
                .any(|c| req_visible.team_of(c.owner) == TeamId(0)),
            "requester should see target city after placing a unit 3 hexes away"
        );
        assert_eq!(
            forces_reason.text_for_requester(&req_visible, TeamId(0)),
            Some("Your forces are too close to their borders.")
        );

        let stronger_reason = DealRefusalReason::StrongerNearbyArmy {
            target_city_id,
            target_city_owner: PlayerId(0),
            target_city_pos,
            requester_pos: near_pos,
        };

        // Requester-view regression: if the target's city is hidden in fog of war from the
        // requester, neither ForcesNearBorders nor StrongerNearbyArmy may leak its presence,
        // even if a wandering target unit is visible next to the requester's own city.
        req_visible.cities.retain(|c| c.owner != PlayerId(0));
        assert_eq!(
            forces_reason.text_for_requester(&req_visible, TeamId(0)),
            None,
            "fogged target city must suppress proximity refusal text"
        );
        for pl in &mut req_visible.players {
            pl.army = if pl.id == PlayerId(1) { 300 } else { 50 };
        }
        assert_eq!(
            stronger_reason.text_for_requester(&req_visible, TeamId(0)),
            None,
            "fogged target city must suppress nearby-army refusal text"
        );
        // A wandering target unit near the requester's city does not establish that the target's
        // borders/cities are nearby.
        let req_city_pos = req_visible
            .cities
            .iter()
            .find(|c| c.owner == PlayerId(1))
            .unwrap()
            .pos;
        let mut s_scout = s.clone();
        spawn_unit(
            &mut s_scout,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(req_city_pos.q + 1, req_city_pos.r),
        );
        visibility::update_explored(&mut s_scout);
        let mut req_wandering = player_view(&s_scout, PlayerId(1));
        req_wandering.cities.retain(|c| c.owner != PlayerId(0));
        for pl in &mut req_wandering.players {
            pl.army = if pl.id == PlayerId(1) { 300 } else { 50 };
        }
        assert_eq!(
            stronger_reason.text_for_requester(&req_wandering, TeamId(0)),
            None,
            "wandering target unit without a known target city must stay generic"
        );

        // NearVictory stays generic when requester-visible standings do not establish >= 60% VP.
        let mut req_vp = player_view(&s, PlayerId(1));
        if let Some(st) = req_vp.standings.iter_mut().find(|st| st.team == TeamId(1)) {
            st.vp = st.target.saturating_mul(25) / 100;
        }
        assert_eq!(
            DealRefusalReason::NearVictory.text_for_requester(&req_vp, TeamId(0)),
            None,
            "low VP progress must not claim requester is too close to winning"
        );
        if let Some(st) = req_vp.standings.iter_mut().find(|st| st.team == TeamId(1)) {
            st.vp = st.target.saturating_mul(60) / 100;
        }
        assert_eq!(
            DealRefusalReason::NearVictory.text_for_requester(&req_vp, TeamId(0)),
            Some("You are too close to winning.")
        );

        // BrokenPact uses wording valid for either a broken alliance or a GPT war default.
        assert_eq!(
            DealRefusalReason::BrokenPact.text_for_requester(&req_vp, TeamId(0)),
            None
        );
        req_vp
            .diplomacy
            .betrayals
            .push(legatum_core::diplomacy::Betrayal {
                by: TeamId(1),
                against: TeamId(0),
                turn: 10,
                until: 35,
            });
        assert_eq!(
            DealRefusalReason::BrokenPact.text_for_requester(&req_vp, TeamId(0)),
            Some("They do not trust you after a broken pact.")
        );
    }

    #[test]
    fn nearby_refusal_reasons_stay_generic_when_only_a_different_pair_is_visible() {
        // Players 0 and 2 share Team 0; Player 1 (Team 1) is the requester.
        // Player 0's city at (4, 6) is hidden in fog from Player 1, while Player 1 has a
        // Spearman at (8, 6) (distance 4 <= 5) spotted by a Player 0 Scout at (6, 6).
        // Meanwhile, Player 1 DOES see a different nearby pair: Player 1's Spearman at (20, 15)
        // right next to Team 0 teammate Player 2's city at (23, 15) (distance 3 <= 5).
        // Neither ForcesNearBorders nor StrongerNearbyArmy may misattribute the refusal to
        // Player 2's city / the other unit when the decisive triggering pair is hidden.
        let mut setup = GameSetup::all_ai(45);
        setup.width = 28;
        setup.height = 20;
        setup.players.truncate(3);
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(1);
        setup.players[2].team = TeamId(0);
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
        for (player, pos) in [
            (0, Hex::from_offset(4, 6)),
            (1, Hex::from_offset(18, 15)),
            (2, Hex::from_offset(23, 15)),
        ] {
            let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        // Decisive unit: 4 hexes from Player 0's city (beyond Spearman sight 2, so Player 1
        // cannot see Player 0's city), spotted by Player 0's Scout at (6, 6).
        let decisive_pos = Hex::from_offset(8, 6);
        let decisive_unit = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, decisive_pos);
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(6, 6));
        // Different nearby pair visible to Player 1: Spearman at (21, 15), 2 hexes from
        // teammate Player 2's city at (23, 15).
        let other_pos = Hex::from_offset(21, 15);
        spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, other_pos);
        visibility::update_explored(&mut s);

        // Meet Team 0 and Team 1 at Peace.
        s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));

        let p0_city = s
            .cities
            .values()
            .find(|c| c.owner == PlayerId(0))
            .unwrap()
            .clone();
        let p2_city = s
            .cities
            .values()
            .find(|c| c.owner == PlayerId(2))
            .unwrap()
            .clone();

        let mut req_view = player_view(&s, PlayerId(1));
        // Confirm the requester sees teammate Player 2's city + nearby unit, but NOT Player 0's
        // decisive city.
        assert!(
            req_view.cities.iter().any(|c| c.id == p2_city.id),
            "requester should see teammate Player 2's city"
        );
        assert!(
            !req_view.cities.iter().any(|c| c.id == p0_city.id),
            "requester must not see Player 0's decisive city in fog"
        );

        // 1) ForcesNearBorders: Player 0 is stronger, so only ForcesNearBorders fires on
        // (p0_city, decisive_unit). Player 2's city is not in Player 0's own_cities.
        let mut ai_view_forces = player_view(&s, PlayerId(0));
        for pl in &mut ai_view_forces.players {
            pl.army = if pl.id == PlayerId(0) { 250 } else { 50 };
        }
        let mut p_forces = planner(&ai_view_forces);
        let forces_suggestion =
            p_forces.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500);
        let expected_forces = DealRefusalReason::ForcesNearBorders {
            target_city_id: p0_city.id,
            target_city_owner: PlayerId(0),
            target_city_pos: p0_city.pos,
            unit_id: decisive_unit,
            unit_pos: decisive_pos,
        };
        assert_eq!(
            forces_suggestion,
            DealSuggestion::Refused {
                reason: Some(expected_forces),
            }
        );
        assert_eq!(
            expected_forces.text_for_requester(&req_view, TeamId(0)),
            None,
            "ForcesNearBorders must stay generic when only a different (teammate city, unit) pair is visible"
        );

        // 2) StrongerNearbyArmy: Player 1 is stronger, and Player 0's decisive nearest pair is
        // (p0_city, decisive_pos) while Player 1 only sees (p2_city, other_pos).
        // Remove Player 2's city from Player 0's view or move other_pos farther than decisive_pos
        // so p0_city is strictly the decisive nearest pair in Player 0's view.
        let mut ai_view_stronger = player_view(&s, PlayerId(0));
        ai_view_stronger.cities.retain(|c| c.id == p0_city.id);
        for pl in &mut ai_view_stronger.players {
            pl.army = if pl.id == PlayerId(1) { 300 } else { 50 };
        }
        for pl in &mut req_view.players {
            pl.army = if pl.id == PlayerId(1) { 300 } else { 50 };
        }
        let mut p_stronger = planner(&ai_view_stronger);
        let stronger_suggestion =
            p_stronger.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500);
        let expected_stronger = DealRefusalReason::StrongerNearbyArmy {
            target_city_id: p0_city.id,
            target_city_owner: PlayerId(0),
            target_city_pos: p0_city.pos,
            requester_pos: decisive_pos,
        };
        assert_eq!(
            stronger_suggestion,
            DealSuggestion::Refused {
                reason: Some(expected_stronger),
            }
        );
        assert_eq!(
            expected_stronger.text_for_requester(&req_view, TeamId(0)),
            None,
            "StrongerNearbyArmy must stay generic when only a different nearby pair is visible"
        );
    }

    #[test]
    fn normal_search_brain_forwards_live_quotes_and_unsupported_policy_returns_unavailable() {
        use crate::search::{SearchBrain, SearchConfig};
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        struct UnsupportedStubBrain;
        impl Brain for UnsupportedStubBrain {
            fn plan(&mut self, _view: &PlayerView) -> Vec<Order> {
                Vec::new()
            }
        }

        let s = three_player_state(false);
        let v = player_view(&s, PlayerId(0));

        // Promoted Normal (SearchBrain) forwards suggest_deal_gold to its inner Normal brain.
        let inner_normal =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Normal);
        let expected =
            inner_normal.suggest_deal_gold(&v, TeamId(1), TreatyKind::OpenBorders, 0, 500, 500);
        let search_normal = SearchBrain::new(
            ScriptedBrain::with_difficulty(Faction::Athens, 7, PlayerId(0), AiDifficulty::Normal),
            SearchConfig::in_app(4),
        );
        let forwarded =
            search_normal.suggest_deal_gold(&v, TeamId(1), TreatyKind::OpenBorders, 0, 500, 500);
        assert_ne!(
            forwarded,
            DealSuggestion::Unavailable,
            "promoted Normal (SearchBrain) must support live deal quoting"
        );
        assert_eq!(forwarded, expected);

        // A genuinely unsupported policy inheriting the trait default returns Unavailable.
        assert_eq!(
            UnsupportedStubBrain.suggest_deal_gold(
                &v,
                TeamId(1),
                TreatyKind::Alliance,
                0,
                500,
                500
            ),
            DealSuggestion::Unavailable
        );
        let random_brain = crate::RandomBrain::new(1, PlayerId(0));
        assert_eq!(
            random_brain.suggest_deal_gold(&v, TeamId(1), TreatyKind::Alliance, 0, 500, 500),
            DealSuggestion::Unavailable
        );
    }

    #[test]
    fn unpriced_resource_bundle_proposals_remain_refused() {
        let v = war_view(200);
        let p = planner(&v);
        let mut prop = peace_from_enemy(100);
        prop.resources.push(legatum_core::diplomacy::ResourceTerm {
            resource: legatum_core::SupplyKind::Iron,
            amount: 1,
        });
        assert_eq!(
            p.deal_response_score(&prop, TeamId(1), Some(20)),
            Some(-100),
            "Rules 107 unpriced resource bundles must remain refused"
        );
    }

    #[test]
    fn no_gold_inca_suppresses_gold_peace_terms_trade_proposals_gifts_and_suggestions() {
        // 1. Peace offer_terms against a moneyless Inca rival must stay (0, 0) instead of asking
        //    for or offering Gold that core rejects with INCA_NO_GOLD_REASON.
        let mut v_war = war_view(400);
        for p in &mut v_war.players {
            if p.team == TeamId(1) {
                p.faction = Faction::Inca;
                p.army = 20;
            } else {
                p.army = 200;
            }
        }
        let p_win = planner(&v_war);
        assert_eq!(
            p_win.offer_terms(TeamId(1), TreatyKind::Peace),
            (0, 0),
            "winning war against Inca must not demand Gold tribute"
        );
        for p in &mut v_war.players {
            if p.team == TeamId(1) {
                p.army = 200;
            } else {
                p.army = 20;
            }
        }
        let p_lose = planner(&v_war);
        assert_eq!(
            p_lose.offer_terms(TeamId(1), TreatyKind::Peace),
            (0, 0),
            "losing war against Inca must not offer Gold/GPT truce"
        );

        // 2. Trade proposals must not offer Gold/GPT to buy Iron from Inca (control: Rome gets one).
        let mut s_trade = peaceful_deals_game(3);
        hold(&mut s_trade, PlayerId(1), SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s_trade);

        let mut v_trade = player_view(&s_trade, PlayerId(0));
        v_trade.economy.gold = 500;
        v_trade.economy.gold_per_turn.total = 30;
        assert!(
            planner(&v_trade)
                .plan_trade_offers(&BTreeSet::new())
                .iter()
                .any(|(_, to, _, _)| *to == TeamId(1)),
            "control: AI should offer Gold Trade to non-Inca with Iron to sell"
        );
        if let Some(p1) = v_trade.players.iter_mut().find(|p| p.team == TeamId(1)) {
            p1.faction = Faction::Inca;
        }
        assert!(
            planner(&v_trade)
                .plan_trade_offers(&BTreeSet::new())
                .iter()
                .all(|(_, to, _, ord)| {
                    *to != TeamId(1)
                        || matches!(
                            ord,
                            Order::ProposeTreaty {
                                gold: 0,
                                gold_per_turn: 0,
                                ..
                            }
                        )
                }),
            "AI must not emit Gold Trade offers to Inca"
        );

        // 3. suggest_deal_gold must never quote non-zero Gold when the requester is Inca.
        let s = three_player_state(false);
        let mut p_suggest = planner(&v_trade);
        match p_suggest.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500) {
            DealSuggestion::Accepted { gold, .. } => {
                assert_eq!(
                    gold, 0,
                    "deal suggestion with Inca must never quote non-zero Gold"
                );
            }
            DealSuggestion::Refused { .. } => {}
            other => panic!("unexpected suggestion for Inca Alliance: {other:?}"),
        }
        assert_eq!(
            p_suggest.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 0, 500, 500),
            DealSuggestion::Refused { reason: None },
            "Gold-only Trade suggestion with Inca must be refused"
        );

        // 4. Coalition Gold gift must skip Inca partners.
        let mut v_gift = player_view(&s, PlayerId(0));
        v_gift.turn = GIFT_EVERY_TURNS;
        v_gift.economy.gold = 600;
        v_gift.economy.gold_per_turn.total = 40;
        if let Some(p1) = v_gift.players.iter_mut().find(|p| p.team == TeamId(1)) {
            p1.faction = Faction::Inca;
        }
        for r in &mut v_gift.diplomacy.relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Alliance;
            }
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
            }
        }
        let mut p_gift = planner(&v_gift);
        p_gift.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_gift.plan_coalition_gift(&[]),
            None,
            "Normal AI must not emit GiveGold to a moneyless Inca ally"
        );
    }

    #[test]
    fn coalition_gift_skips_a_team_we_declare_war_on_this_turn() {
        // #1454: core resolves a surprise DeclareWar before GiveGold, so a gift to the team we
        // declare on (or to its ally, drawn into the war) fails and locks the Gold for the
        // turn. A declaration that only takes effect at the turn boundary (an Alliance breach)
        // or that core blocks leaves the gift legal.
        use legatum_core::diplomacy::{DiplomaticAction, NewWar};
        let mut s = three_player_state(false);
        // Team 1 has an active military and stands on the mobilization/frontline path against Team 2,
        // with a needy treasury (`150 <= 600 / 2`).
        s.players[1].gold = 150;
        let mut v = player_view(&s, PlayerId(0));
        v.turn = GIFT_EVERY_TURNS;
        v.economy.gold = 600;
        v.economy.gold_per_turn.total = 40;
        v.players[1].army = 40;
        // Team 1 is at Peace with us; both of us fight team 2, the VP leader.
        for r in &mut v.diplomacy.relations {
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 1;
            }
        }
        for st in &mut v.standings {
            st.vp = if st.team == TeamId(2) { st.target } else { 0 };
        }
        let declare = |against: u8, breach: bool| Order::DeclareWar {
            against: TeamId(against),
            breach,
        };
        let preview = |order: Order, effective_turn: u32, new_wars: Vec<NewWar>, blocked: bool| {
            DiplomaticAction {
                order,
                effective_turn,
                cost: 0,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
                new_wars,
                calls: Vec::new(),
                also_agree: Vec::new(),
                blocked_reason: blocked.then(|| "blocked".into()),
            }
        };
        // Previews: a surprise war on team 1; a surprise war on team 3 that draws its ally
        // team 1 in; a breach of an Alliance with team 3 that starts at the boundary; and a
        // breach declaration on team 1 that core blocks.
        let now = v.turn;
        v.diplomacy.actions = vec![
            preview(declare(1, false), now, Vec::new(), false),
            preview(
                declare(3, false),
                now,
                vec![NewWar {
                    team: TeamId(1),
                    enemy: TeamId(0),
                }],
                false,
            ),
            preview(declare(3, true), now + 1, Vec::new(), false),
            preview(declare(1, true), now, Vec::new(), true),
        ];
        let gift = |v: &PlayerView, decisions: &[Order]| {
            let mut p = planner(v);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            let declaring = p.war_before_gifts(decisions);
            p.plan_coalition_gift(&declaring)
        };
        let gift_to_partner = |o: Option<Order>| {
            matches!(
                o,
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            )
        };
        assert!(
            gift_to_partner(gift(&v, &[])),
            "control: the partner at War with the leader gets the gift"
        );
        assert_eq!(
            gift(&v, &[declare(1, false)]),
            None,
            "no gift to a team we surprise-declare War on this turn"
        );
        assert_eq!(
            gift(&v, &[declare(3, false)]),
            None,
            "no gift to an ally drawn into this turn's surprise war"
        );
        assert!(
            gift_to_partner(gift(&v, &[declare(3, true)])),
            "a breach war starts at the boundary, after gifts: the gift stays legal"
        );
        assert!(
            gift_to_partner(gift(&v, &[declare(1, true)])),
            "a declaration core blocks starts no war: the gift stays legal"
        );
        // A queued declaration counts like one decided this pass.
        let mut p = planner(&v);
        p.orders.push(declare(1, false));
        assert_eq!(p.war_before_gifts(&[]), vec![TeamId(1)]);
    }

    #[test]
    fn shadowed_declaration_keeps_the_gift_legal_in_core() {
        // Core takes only the first diplomatic order to each team (`chosen_orders`): a
        // DeclareWar that follows a response to the same team starts no war, so a gift to that
        // team still lands. Measured against core's own resolution.
        let mut s = three_player_state(false);
        let pid = push_incoming(&mut s, 900, TeamId(1), TreatyKind::OpenBorders, 0);
        let v = player_view(&s, PlayerId(0));
        let declare = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        assert!(
            v.diplomacy.actions.iter().any(|a| a.order == declare
                && a.blocked_reason.is_none()
                && a.effective_turn == v.turn),
            "precondition: core previews a surprise war on team 1"
        );
        let respond = Order::RespondToProposal {
            proposal: pid,
            accept: false,
            explanation: None,
        };
        let p = planner(&v);
        assert_eq!(
            p.war_before_gifts(&[respond.clone(), declare.clone()]),
            Vec::<TeamId>::new(),
            "the response takes team 1's slot, so the declaration starts nothing"
        );
        assert_eq!(
            p.war_before_gifts(&[declare.clone(), respond.clone()]),
            vec![TeamId(1)],
            "the declaration first takes the slot and starts the war"
        );
        // Core agrees: with the response first, team 1 stays at Peace and the gift lands.
        let gift = Order::GiveGold {
            to: PlayerId(1),
            amount: 20,
        };
        let before = s.players[1].gold;
        let mut orders = std::collections::BTreeMap::new();
        orders.insert(
            PlayerId(0),
            vec![respond.clone(), declare.clone(), gift.clone()],
        );
        let (shadowed, _) = rules::resolve_turn(&s, &orders);
        let rel = |st: &GameState| {
            st.diplomacy
                .as_ref()
                .unwrap()
                .relation(TeamId(0), TeamId(1))
                .unwrap()
                .state
        };
        assert_ne!(rel(&shadowed), RelationState::War);
        assert!(shadowed.players[1].gold >= before + 20, "the gift lands");
        // With the declaration first, the war starts before gifts and the gift fails.
        orders.insert(PlayerId(0), vec![declare, respond, gift]);
        let (declared, _) = rules::resolve_turn(&s, &orders);
        assert_eq!(rel(&declared), RelationState::War);
        assert!(
            declared.players[1].gold < before + 20,
            "no gift to an enemy"
        );
    }

    #[test]
    fn mixed_team_inca_quote_direction_matches_core_legality() {
        // Use a losing-war view where a normal Gold-using AI offers -165 Gold for Peace.
        let mut v = war_view(40);
        // Add a living Inca teammate (P2) onto Team 0 alongside the quoting Rome AI (P0).
        let mut teammate = v.players[0].clone();
        teammate.id = PlayerId(2);
        teammate.team = TeamId(0);
        teammate.faction = Faction::Inca;
        teammate.alive = true;
        teammate.army = 0;
        v.players.push(teammate);
        if let Some(p0) = v.players.iter_mut().find(|p| p.id == PlayerId(0)) {
            p0.faction = Faction::Rome;
        }
        if let Some(p1) = v.players.iter_mut().find(|p| p.id == PlayerId(1)) {
            p1.faction = Faction::Athens;
        }

        // Direction A: Rome AI recipient (P0) has a living Inca teammate (P2) on Team 0.
        // Core rejects Gold whenever ANY living member of the recipient team is Inca, so the
        // quote must clamp to 0 instead of offering -165 Gold.
        let mut p_recv_mixed = planner(&v);
        assert_eq!(
            p_recv_mixed.suggest_deal_gold(TeamId(1), TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            },
            "recipient team with a living Inca teammate must never quote non-zero Gold"
        );

        // Direction B: Move the living Inca player onto Team 1 (mixed proposer team: Athens + Inca)
        // while recipient Team 0 is pure Rome. Because core checks the specific proposer (not
        // their teammates), Athens on Team 1 can still legally receive a non-zero Gold quote
        // (and the WASM bridge enforces 0-Gold when the Inca teammate is the actual proposer).
        if let Some(p2) = v.players.iter_mut().find(|p| p.id == PlayerId(2)) {
            p2.team = TeamId(1);
        }
        let mut p_prop_mixed = planner(&v);
        match p_prop_mixed.suggest_deal_gold(TeamId(1), TreatyKind::Peace, 0, 500, 500) {
            DealSuggestion::Accepted { gold, .. } => {
                assert!(
                    gold < 0,
                    "mixed proposer team (Athens + Inca) must retain legal non-zero Gold quote when recipient team has no Inca, got {gold}"
                );
            }
            other => {
                panic!("expected legal non-zero Gold quote for mixed proposer team, got {other:?}")
            }
        }
    }

    #[test]
    fn proactive_sell_falls_back_to_gpt_when_buyer_lacks_lump_gold() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(3, 11));
        spawn_unit(&mut s, p1, UnitKind::Spearman, Hex::from_offset(10, 11));
        s.turn = 6;
        // Buyer has 0 lump-sum Gold but a living city economy, so the seller asks for 30-turn GPT.
        s.players[1].gold = 0;
        s.players[2].gold = 0;
        visibility::update_explored(&mut s);

        let v0 = player_view(&s, p0);
        let offers = planner(&v0).plan_trade_offers(&BTreeSet::new());
        let gpt_sell = offers.iter().find_map(|(_, to, kind, order)| {
            if *to == TeamId(1)
                && *kind == TreatyKind::Trade
                && let Order::ProposeTreaty {
                    gold,
                    gold_per_turn,
                    food_per_turn: 0,
                    resources,
                    ..
                } = order
            {
                return Some((*gold, *gold_per_turn, resources.clone(), order.clone()));
            }
            None
        });
        let (gold, gpt, resources, order) =
            gpt_sell.expect("seller should ask for GPT when buyer lacks lump Gold");
        assert_eq!(gold, 0);
        assert!(gpt < 0, "seller should ask positive GPT from buyer: {gpt}");
        assert!(
            trade_gpt_value(-gpt) > sell_total(SupplyKind::Iron, 0, LOT),
            "GPT ask must cover the lump-sum ask floor without arbitrage"
        );
        assert_eq!(
            resources,
            vec![ResourceTerm {
                resource: SupplyKind::Iron,
                amount: LOT
            }]
        );
        assert!(
            rules::validate_orders(&s, p0, std::slice::from_ref(&order)).is_empty(),
            "GPT sell order must pass core validation"
        );
    }

    #[test]
    fn proactive_sell_ranks_trailing_and_distant_buyers_first_and_spreads_surplus() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        // P0 can spare one lot: P1 is closer/higher-VP, P2 is trailing and farther.
        let wanted = iron_wanted(&s, p0);
        hold(&mut s, p0, SupplyKind::Iron, wanted + LOT);
        s.turn = 6;
        // Each buyer can pay for one lot.
        s.players[1].gold = sell_total(SupplyKind::Iron, 0, LOT) + 1;
        s.players[2].gold = sell_total(SupplyKind::Iron, 0, LOT) + 1;
        visibility::update_explored(&mut s);

        // Make Team 0 the leader (3 VP), Team 1 middle (2 VP, eligible), and Team 2 trailing (0 VP).
        let mut v0 = player_view(&s, p0);
        for st in &mut v0.standings {
            if st.team == TeamId(0) {
                st.vp = 3;
            } else if st.team == TeamId(1) {
                st.vp = 2;
            }
        }
        assert_eq!(planner(&v0).surplus(SupplyKind::Iron), LOT);
        let single_offers = planner(&v0).plan_trade_offers(&BTreeSet::new());
        let targets: Vec<TeamId> = single_offers
            .iter()
            .filter(|(_, _, kind, _)| *kind == TreatyKind::Trade)
            .map(|(_, to, _, _)| *to)
            .collect();
        assert_eq!(
            targets,
            vec![TeamId(2)],
            "with one lot, the seller should prioritize trailing buyer Team 2 over Team 1"
        );

        // With two lots to spare, both Team 2 and Team 1 should receive offers.
        hold(&mut s, p0, SupplyKind::Iron, wanted + 2 * LOT);
        let mut v0_multi = player_view(&s, p0);
        for st in &mut v0_multi.standings {
            if st.team == TeamId(0) {
                st.vp = 3;
            } else if st.team == TeamId(1) {
                st.vp = 2;
            }
        }
        assert_eq!(planner(&v0_multi).surplus(SupplyKind::Iron), 2 * LOT);
        let multi_offers = planner(&v0_multi).plan_trade_offers(&BTreeSet::new());
        let multi_targets: Vec<TeamId> = multi_offers
            .iter()
            .filter(|(_, _, kind, _)| *kind == TreatyKind::Trade)
            .map(|(_, to, _, _)| *to)
            .collect();
        assert_eq!(
            multi_targets,
            vec![TeamId(2), TeamId(1)],
            "with two lots, the seller should spread them across both ranked buyers"
        );
    }

    fn send_peace(s: &GameState, gold: i32, mut orders: Vec<Order>) -> PlayerView {
        orders.push(Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::Peace,
            gold,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        });
        let (next, _) = rules::resolve_turn(s, &[(PlayerId(1), orders)].into());
        let v = player_view(&next, PlayerId(0));
        assert_eq!(v.turn, s.turn + 1);
        assert_eq!(v.diplomacy.proposals[0].created_turn, v.turn);
        v
    }

    #[test]
    fn peace_arrival_honors_the_old_cap_but_quotes_the_new_one() {
        let enemy = TeamId(1);
        let mut s = war_state(40, true);
        s.players[0].gold = 65;
        let mut before = player_view(&s, PlayerId(0));
        before.players[0].army = 40;
        before.players[1].army = 100;
        let quote = |v: &PlayerView| {
            planner(v).suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, v.economy.gold)
        };
        assert_eq!(
            quote(&before),
            DealSuggestion::Accepted {
                gold: -21,
                affordable: true
            }
        );

        let mut v = send_peace(&s, -21, vec![]);
        v.players[0].army = 40;
        v.players[1].army = 100;
        v.economy.gold = 60;
        v.players[0].gold = 60;
        let p = planner(&v);
        let offer = &v.diplomacy.proposals[0];
        assert_eq!(p.truce_cap(), 19);
        assert_eq!(p.deal_response_score(offer, enemy, Some(-5)), Some(0));
        assert_eq!(p.deal_response_score(offer, enemy, Some(-6)), Some(-1));
        assert_eq!(
            p.deal_response_with_veto(offer, enemy, Ok(10), None),
            Ok(-100)
        );
        // Quote the same position without an earlier acceptance reserving 21 Gold.
        let (next, _) = rules::resolve_turn(&s, &Default::default());
        let mut live = player_view(&next, PlayerId(0));
        live.players = v.players.clone();
        live.economy.gold = 60;
        assert_eq!(
            quote(&live),
            DealSuggestion::Accepted {
                gold: -19,
                affordable: true
            }
        );
        let mut excessive = offer.clone();
        excessive.gold = -22;
        assert_eq!(
            p.deal_response_score(&excessive, enemy, Some(10)),
            Some(-100)
        );
        for (age, expected) in [(1, Some(15)), (2, Some(-100))] {
            let mut later = v.clone();
            later.turn += age;
            assert_eq!(
                planner(&later).deal_response_score(offer, enemy, Some(10)),
                expected
            );
        }
    }

    #[test]
    fn peace_arrival_allows_small_winning_tribute_drift() {
        let enemy = TeamId(1);
        let s = war_state(200, true);
        let mut v = send_peace(&s, 63, vec![]);
        v.players[0].army = 200;
        v.players[1].army = 100;
        v.players[1].gold = 540;
        let p = planner(&v);
        let offer = &v.diplomacy.proposals[0];
        assert_eq!(p.tribute(enemy), 135);
        assert_eq!(
            p.deal_response_with_veto(offer, enemy, Ok(0), None),
            Ok(-100)
        );
        assert_eq!(p.deal_response_score(offer, enemy, Some(0)), Some(11));
        let mut low = offer.clone();
        low.gold = 61;
        assert_eq!(p.deal_response_score(&low, enemy, Some(0)), Some(-100));
    }

    #[test]
    fn peace_arrival_counts_a_retreat_once_even_in_plain_sight() {
        let enemy = TeamId(1);
        for (retreat, scout) in [(false, true), (true, true), (true, false)] {
            let mut s = war_state(100, false);
            let unit = spawn_unit(
                &mut s,
                PlayerId(1),
                UnitKind::Spearman,
                Hex::from_offset(7, 6),
            );
            if scout {
                spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(8, 7));
            }
            visibility::update_explored(&mut s);
            let before = player_view(&s, PlayerId(0));
            let mut prior = planner(&before);
            prior.note_front_states();
            assert_eq!(prior.peace_unit_pressure(enemy, None), 15);
            let to = Hex::from_offset(8, 6);
            let orders = if retreat {
                vec![Order::MoveUnit { unit, to }]
            } else {
                vec![]
            };
            let v = send_peace(&s, 0, orders);
            if retreat {
                assert_eq!(v.units.iter().any(|u| u.id == unit && u.pos == to), scout);
            }
            let mut p = planner(&v);
            p.campaigns = prior.campaigns;
            let reply = Order::RespondToProposal {
                proposal: v.diplomacy.proposals[0].id,
                accept: true,
                explanation: None,
            };
            assert_eq!(p.peace_unit_pressure(enemy, Some(&reply)), 15);
            assert_eq!(
                p.peace_unit_pressure(enemy, None),
                if retreat { 0 } else { 15 }
            );
            if retreat {
                p.campaigns.plan.front_states.get_mut(&enemy).unwrap().0 -= 1;
                assert_eq!(p.peace_unit_pressure(enemy, Some(&reply)), 0);
            }
        }
    }

    #[test]
    fn loan_and_quote_refuse_active_campaign_and_strike_target_while_lending_to_friend() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let p2 = PlayerId(2);
        // Ensure all three seats use Gold (avoid random Inca seat) and have positive net GPT.
        s.players[0].faction = Faction::Sparta;
        s.players[1].faction = Faction::Rome;
        s.players[2].faction = Faction::Rome;
        for city in s.cities.values_mut() {
            city.buildings.insert(legatum_core::BuildingKind::Market);
            city.buildings.insert(legatum_core::BuildingKind::Bank);
        }
        let p1_city = s.cities.values().find(|c| c.owner == p1).unwrap().id;
        // Equal armies so neither neighbor trips `borders_threat(Threat::Open)`.
        let mut v = player_view(&s, p0);
        for p in &mut v.players {
            p.army = 100;
        }
        for st in &mut v.standings {
            st.vp = 2;
        }

        // 0. Positive control: the exact same Team 1 receives a lump-Gold loan when NOT targeted.
        let mut p_control = planner(&v);
        p_control.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_control.loan_allowed(TeamId(1)),
            "control: Team 1 must be eligible for a loan when no campaign/Strike targets it"
        );
        let control_quote = p_control.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 3, 500, 500);
        let DealSuggestion::Accepted {
            gold: control_gold,
            affordable: true,
        } = control_quote
        else {
            panic!("expected Team 1 control loan quote, got {control_quote:?}");
        };
        assert!(
            control_gold < 0,
            "control: untargeted Team 1 should be quoted a positive lump-Gold loan, got {control_gold}"
        );

        // 1a. Active routed Campaign against Team 1: refuse lump-Gold loan in both quote & live.
        let mut p_campaign = planner(&v);
        p_campaign.difficulty = legatum_core::AiDifficulty::Normal;
        p_campaign.plan_routing = true;
        p_campaign.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: p1_city,
            },
            start_turn: v.turn,
            review_turn: v.turn + 10,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert!(
            !p_campaign.loan_allowed(TeamId(1)),
            "must not allow lump-Gold loan to active Campaign target"
        );
        assert_eq!(
            p_campaign.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 3, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            },
            "quote must lend 0 lump Gold to active Campaign target"
        );
        // Positive control: non-target peaceful friend Team 2 still receives a lump-Gold loan.
        assert!(
            p_campaign.loan_allowed(TeamId(2)),
            "control: non-target friend Team 2 remains eligible for a loan"
        );
        let friend_quote = p_campaign.suggest_deal_gold(TeamId(2), TreatyKind::Trade, 3, 500, 500);
        let DealSuggestion::Accepted {
            gold: friend_gold,
            affordable: true,
        } = friend_quote
        else {
            panic!("expected friend loan quote, got {friend_quote:?}");
        };
        assert!(
            friend_gold < 0,
            "control: non-target friend should be quoted a positive lump-Gold loan, got {friend_gold}"
        );

        // Verify live `plan_diplomacy` parity against both Team 1 (declined) and Team 2 (accepted).
        let s_live = s.clone();
        let mut orders = std::collections::BTreeMap::new();
        orders.insert(
            p1,
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Trade,
                gold: -50,
                gold_per_turn: 3,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
        );
        orders.insert(
            p2,
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Trade,
                gold: friend_gold,
                gold_per_turn: 3,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
        );
        let (s_live, _) = rules::resolve_turn(&s_live, &orders);
        let mut v_live = player_view(&s_live, p0);
        for p in &mut v_live.players {
            p.army = 100;
        }
        for st in &mut v_live.standings {
            st.vp = 2;
        }
        let prop1 = v_live
            .diplomacy
            .proposals
            .iter()
            .find(|prop| prop.from == TeamId(1))
            .expect("incoming trade from Team 1")
            .id;
        let prop2 = v_live
            .diplomacy
            .proposals
            .iter()
            .find(|prop| prop.from == TeamId(2))
            .expect("incoming trade from Team 2")
            .id;
        let mut p_live = planner(&v_live);
        p_live.difficulty = legatum_core::AiDifficulty::Normal;
        p_live.plan_routing = true;
        p_live.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: p1_city,
            },
            start_turn: v_live.turn,
            review_turn: v_live.turn + 10,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_live.plan_diplomacy();
        assert!(
            p_live.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == prop1
            )),
            "live plan_diplomacy must decline lump-Gold loan to active Campaign target: {:?}",
            p_live.orders
        );
        assert!(
            p_live.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } if *proposal == prop2
            )),
            "live plan_diplomacy must accept quoted lump-Gold loan to non-target friend: {:?}",
            p_live.orders
        );

        // 1b. Running OperationKind::Strike against Team 1 (no routed plan): also refused.
        let mut p_strike = planner(&v);
        p_strike.difficulty = legatum_core::AiDifficulty::Normal;
        p_strike.campaigns.operation = Some(crate::operation::Operation::new(
            crate::operation::OperationKind::Strike {
                against: TeamId(1),
                target: p1_city,
                buy: false,
            },
            v.turn,
            10,
            8,
        ));
        assert!(
            !p_strike.loan_allowed(TeamId(1)),
            "must not allow lump-Gold loan to active OperationKind::Strike target"
        );
        assert_eq!(
            p_strike.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 10, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            },
            "quote must lend 0 lump Gold to active Strike target"
        );
        assert!(
            p_strike.loan_allowed(TeamId(2)),
            "non-target friend remains eligible while Strike targets Team 1"
        );
    }

    #[test]
    fn outgoing_gpt_trade_refuses_active_invasion_target_in_live_and_quote() {
        let mut s = peaceful_deals_game(3);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        s.players[0].faction = Faction::Sparta;
        s.players[1].faction = Faction::Rome;
        s.players[2].faction = Faction::Rome;
        for city in s.cities.values_mut() {
            city.buildings.insert(legatum_core::BuildingKind::Market);
            city.buildings.insert(legatum_core::BuildingKind::Bank);
        }
        let p1_city = s.cities.values().find(|c| c.owner == p1).unwrap().id;
        let mut v = player_view(&s, p0);
        for p in &mut v.players {
            p.army = 100;
        }
        for st in &mut v.standings {
            st.vp = 2;
        }
        assert!(
            v.economy.gold_per_turn.total >= 10,
            "expected positive GPT for trade test, got {}",
            v.economy.gold_per_turn.total
        );

        let proposal_from = |from: TeamId| PeaceProposal {
            settlement: None,
            id: ProposalId(1),
            kind: TreatyKind::Trade,
            from,
            to: TeamId(0),
            proposer: if from == TeamId(1) {
                PlayerId(1)
            } else {
                PlayerId(2)
            },
            created_turn: v.turn,
            respond_by: v.turn + 1,
            relation_version: 0,
            gold: 30,
            gold_per_turn: -1,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: Vec::new(),
            needs: vec![TeamId(0)],
            required_teams: vec![from, TeamId(0)],
            explanation: None,
        };

        // 0. Positive control: without an active invasion, Team 1's `gold: 30, gpt: -1` trade is
        // accepted in both `deal_response_with_veto` and `suggest_deal_gold`.
        let mut p_control = planner(&v);
        p_control.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_control
                .deal_response_with_veto(&proposal_from(TeamId(1)), TeamId(1), Ok(0), None)
                .is_ok_and(|score| score >= 0),
            "control: untargeted Team 1 outgoing-GPT trade (30 Gold for 1 GPT) must be accepted"
        );
        assert_eq!(
            p_control.suggest_deal_gold(TeamId(1), TreatyKind::Trade, -1, 500, 500),
            DealSuggestion::Accepted {
                gold: 30,
                affordable: true,
            },
            "control: quote for untargeted Team 1 must accept 30 Gold for 1 outgoing GPT"
        );

        // 1. Active routed Campaign against Team 1: refuse outgoing GPT in live + quote, while
        // the exact same offer from non-target friend Team 2 is still accepted.
        let mut p_campaign = planner(&v);
        p_campaign.difficulty = legatum_core::AiDifficulty::Normal;
        p_campaign.plan_routing = true;
        p_campaign.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: p1_city,
            },
            start_turn: v.turn,
            review_turn: v.turn + 10,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert_eq!(
            p_campaign.deal_response_with_veto(&proposal_from(TeamId(1)), TeamId(1), Ok(0), None),
            Ok(-100),
            "live deal_response_with_veto must refuse outgoing GPT trade to active Campaign target"
        );
        assert_eq!(
            p_campaign.suggest_deal_gold(TeamId(1), TreatyKind::Trade, -1, 500, 500),
            DealSuggestion::Refused { reason: None },
            "quote must refuse outgoing GPT trade to active Campaign target"
        );
        assert!(
            p_campaign
                .deal_response_with_veto(&proposal_from(TeamId(2)), TeamId(2), Ok(0), None)
                .is_ok_and(|score| score >= 0),
            "non-target friend Team 2 outgoing-GPT trade must remain accepted"
        );
        assert_eq!(
            p_campaign.suggest_deal_gold(TeamId(2), TreatyKind::Trade, -1, 500, 500),
            DealSuggestion::Accepted {
                gold: 30,
                affordable: true,
            },
            "quote for non-target friend Team 2 must remain accepted"
        );

        // 2. Running OperationKind::Strike against Team 1: also refused in live + quote.
        let mut p_strike = planner(&v);
        p_strike.difficulty = legatum_core::AiDifficulty::Normal;
        p_strike.campaigns.operation = Some(crate::operation::Operation::new(
            crate::operation::OperationKind::Strike {
                against: TeamId(1),
                target: p1_city,
                buy: false,
            },
            v.turn,
            10,
            8,
        ));
        assert_eq!(
            p_strike.deal_response_with_veto(&proposal_from(TeamId(1)), TeamId(1), Ok(0), None),
            Ok(-100),
            "live deal_response_with_veto must refuse outgoing GPT trade to active Strike target"
        );
        assert_eq!(
            p_strike.suggest_deal_gold(TeamId(1), TreatyKind::Trade, -1, 500, 500),
            DealSuggestion::Refused { reason: None },
            "quote must refuse outgoing GPT trade to active Strike target"
        );
    }

    #[test]
    fn coalition_gift_skips_active_campaign_and_strike_target_while_gifting_partner() {
        let mut s = peaceful_deals_game(4);
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let p1_city = s.cities.values().find(|c| c.owner == p1).unwrap().id;
        let p3_pos = s
            .cities
            .values()
            .find(|c| c.owner == PlayerId(3))
            .unwrap()
            .pos;
        // Put visible frontline units for both Team 1 and Team 2 near Team 3's city so both are
        // verified frontline fighters, with Team 1 poorer (`100g < 150g <= 600 / 2`) so Team 1
        // ranks first in the control.
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Scout,
            Hex::new(p3_pos.q - 3, p3_pos.r),
        );
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::new(p3_pos.q - 2, p3_pos.r),
        );
        spawn_unit(
            &mut s,
            PlayerId(2),
            UnitKind::Spearman,
            Hex::new(p3_pos.q - 2, p3_pos.r + 1),
        );
        visibility::update_explored(&mut s);
        visibility::reveal_all_to_team(&mut s, p0);
        s.players[1].gold = 100;
        s.players[2].gold = 150;
        // Team 3 is the runaway VP leader; Teams 0, 1, and 2 are all at War with Team 3,
        // and at Peace with each other.
        let d = s.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(3))
                || r.between(TeamId(1), TeamId(3))
                || r.between(TeamId(2), TeamId(3))
            {
                r.state = RelationState::War;
                r.effective_turn = 1;
            }
        }
        s.turn = GIFT_EVERY_TURNS * 2;
        let mut v = player_view(&s, p0);
        v.economy.gold = 600;
        v.economy.gold_per_turn.total = 40;
        for st in &mut v.standings {
            st.vp = if st.team == TeamId(3) { st.target } else { 1 };
        }
        for p in &mut v.players {
            p.army = match p.team {
                TeamId(1) => 10,
                TeamId(2) => 20,
                _ => 100,
            };
        }

        // Control: with no active invasion against Team 1, poorest frontline partner Team 1 receives the gift.
        let mut p_control = planner(&v);
        p_control.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_control.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "control: weakest coalition partner Team 1 gets the gift when not targeted"
        );

        // Active routed Campaign targeting Team 1 -> skip Team 1, gift Team 2 instead.
        let mut p_campaign = planner(&v);
        p_campaign.difficulty = legatum_core::AiDifficulty::Normal;
        p_campaign.plan_routing = true;
        p_campaign.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: p1_city,
            },
            start_turn: v.turn,
            review_turn: v.turn + 10,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert!(
            matches!(
                p_campaign.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(2),
                    ..
                })
            ),
            "coalition GiveGold must skip active Campaign target Team 1 and gift Team 2"
        );

        // Running OperationKind::Strike targeting Team 1 -> skip Team 1, gift Team 2 instead.
        let mut p_strike = planner(&v);
        p_strike.difficulty = legatum_core::AiDifficulty::Normal;
        p_strike.campaigns.operation = Some(crate::operation::Operation::new(
            crate::operation::OperationKind::Strike {
                against: TeamId(1),
                target: p1_city,
                buy: false,
            },
            v.turn,
            10,
            8,
        ));
        assert!(
            matches!(
                p_strike.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(2),
                    ..
                })
            ),
            "coalition GiveGold must skip active Strike target Team 1 and gift Team 2"
        );
    }

    #[test]
    fn inca_barters_food_or_iron_for_oil_and_never_arms_a_pact_target() {
        let mut s = peaceful_deals_game(2);
        s.setup.industry = true;
        s.setup.rule_experiments.industry = true;
        s.players[0].faction = Faction::Inca;
        s.players[1].faction = Faction::Rome;
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        for p in &mut s.players {
            p.techs = legatum_core::TechId::ALL.into_iter().collect();
            p.gold = 500;
        }
        let c0 = s.cities.values().find(|c| c.owner == p0).unwrap().id;
        let c1 = s.cities.values().find(|c| c.owner == p1).unwrap().id;
        let c0_pos = s.cities[&c0].pos;
        s.cities.get_mut(&c0).unwrap().population = 8;
        s.cities.get_mut(&c1).unwrap().population = 8;
        s.cities.get_mut(&c0).unwrap().buildings = [
            legatum_core::BuildingKind::Workshop,
            legatum_core::BuildingKind::Forge,
            legatum_core::BuildingKind::Factory,
        ]
        .into_iter()
        .collect();
        // Give Inca fertile Farms so it has connected Food surplus. It has no Oil.
        for h in c0_pos.neighbors() {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(p0);
                t.city = Some(c0);
                t.improved = true;
                t.pillaged = false;
            }
        }
        // Rome has Oil to sell, cheap enough for the Food. Both have Iron, so Inca neither asks for
        // it nor offers it.
        s.market.insert(SupplyKind::Oil, -60);
        hold(&mut s, p0, SupplyKind::Iron, PLENTY);
        hold(&mut s, p1, SupplyKind::Oil, PLENTY);
        hold(&mut s, p1, SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s);

        let v_inca = player_view(&s, p0);
        let offers = Planner::new(&v_inca, Knobs::for_faction(Faction::Inca), Faction::Inca, 1)
            .plan_trade_offers(&BTreeSet::new());
        let oil_barter = offers.iter().find_map(|(_, to, _, ord)| match ord {
            Order::ProposeTreaty {
                gold,
                gold_per_turn,
                food_per_turn,
                resources,
                ..
            } if *to == TeamId(1)
                && *gold == 0
                && *gold_per_turn == 0
                && *food_per_turn > 0
                && resources
                    .iter()
                    .any(|r| r.resource == SupplyKind::Oil && r.amount == -LOT) =>
            {
                Some((*food_per_turn, ord.clone()))
            }
            _ => None,
        });
        assert!(
            oil_barter.is_some(),
            "Inca should proactively offer connected Food barter (0 Gold) for needed Oil; offers={offers:?}"
        );
        // Verify Rome (non-starving) accepts the Food-for-Oil barter cleanly!
        let (food_offered, _) = oil_barter.unwrap();
        let mut o = std::collections::BTreeMap::new();
        o.insert(
            p0,
            vec![Order::ProposeTreaty {
                to: TeamId(1),
                kind: TreatyKind::Trade,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: food_offered,
                resources: vec![ResourceTerm {
                    resource: SupplyKind::Oil,
                    amount: -LOT,
                }],
            }],
        );
        let (s2, _) = legatum_core::rules::resolve_turn(&s, &o);
        let v_rome = player_view(&s2, p1);
        let prop = v_rome
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.from == TeamId(0))
            .expect("Rome sees Inca Food-for-Oil offer");
        let score = planner(&v_rome).deal_response_score(prop, TeamId(0), Some(0));
        assert!(
            score.is_some_and(|sc| sc >= 0),
            "Rome should accept fair Inca Food-for-Oil barter, got score={score:?}"
        );

        // Verify `plan_barter_buy_order` enforces `resource_sell_refused`
        // (including a pact-only Limited Wars conquest target that is neither strict VP
        // leader nor invasion/containment target), while an eligible non-target control succeeds.
        let mut s_barter = peaceful_deals_game(3);
        s_barter.setup.industry = true;
        s_barter.setup.rule_experiments.industry = true;
        s_barter.players[0].faction = Faction::Inca;
        s_barter.players[1].faction = Faction::Rome;
        s_barter.players[2].faction = Faction::Athens;
        for p in &mut s_barter.players {
            p.techs = legatum_core::TechId::ALL.into_iter().collect();
            p.gold = 500;
        }
        let b_c0 = s_barter.cities.values().find(|c| c.owner == p0).unwrap().id;
        let b_c1 = s_barter.cities.values().find(|c| c.owner == p1).unwrap().id;
        s_barter.cities.get_mut(&b_c0).unwrap().population = 8;
        s_barter.cities.get_mut(&b_c1).unwrap().population = 8;
        s_barter.cities.get_mut(&b_c0).unwrap().buildings = [
            legatum_core::BuildingKind::Workshop,
            legatum_core::BuildingKind::Forge,
            legatum_core::BuildingKind::Factory,
        ]
        .into_iter()
        .collect();
        // Inca has Iron to spare and no Oil; Rome the reverse, so Inca offers Iron for Oil, at
        // half its price.
        hold(&mut s_barter, p0, SupplyKind::Iron, PLENTY);
        hold(&mut s_barter, p1, SupplyKind::Oil, PLENTY);
        visibility::update_explored(&mut s_barter);

        let v_eligible = player_view(&s_barter, p0);
        let p_eligible = Planner::new(
            &v_eligible,
            Knobs::for_faction(Faction::Inca),
            Faction::Inca,
            1,
        );
        assert!(
            !p_eligible.borders_threat(TeamId(1), Threat::Open),
            "control must not be blocked by borders_threat"
        );
        assert!(
            !p_eligible.resource_sell_refused(TeamId(1)),
            "eligible control must pass resource_sell_refused"
        );
        let control_new = p_eligible.plan_barter_buy_order(TeamId(1), SupplyKind::Oil, LOT);
        assert!(
            matches!(
                control_new,
                Some(Order::ProposeTreaty { ref resources, .. })
                    if resources.iter().any(|r| r.resource == SupplyKind::Iron && r.amount == 2 * LOT)
                        && resources.iter().any(|r| r.resource == SupplyKind::Oil && r.amount == -LOT)
            ),
            "eligible control must allow Iron-for-Oil barter: {control_new:?}"
        );

        // Make Team 1 a pact-only target (e.g. Limited Wars conquest pact, equal VP, not leader).
        let mut v_pact_only = v_eligible.clone();
        v_pact_only.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(1),
            members: vec![TeamId(2)],
            launched: None,
            strength: 100,
            target_strength: 100,
            launch_percent: 100,
            conquest: Some(3),
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        let p_pact_only = Planner::new(
            &v_pact_only,
            Knobs::for_faction(Faction::Inca),
            Faction::Inca,
            1,
        );
        assert!(
            !p_pact_only.borders_threat(TeamId(1), Threat::Open)
                && !p_pact_only.is_active_invasion_target(TeamId(1)),
            "pact-only conquest target must isolate the resource_sell_refused barter guard"
        );
        assert!(
            p_pact_only
                .plan_barter_buy_order(TeamId(1), SupplyKind::Oil, LOT)
                .is_none(),
            "barter must refuse to send Iron to a pact-only target"
        );
        assert!(
            !p_pact_only
                .plan_trade_offers(&BTreeSet::new())
                .iter()
                .any(|(_, to, _, _)| *to == TeamId(1)),
            "proactive trade offers must not barter with a pact-only target"
        );

        // Mixed-team Gold proposer regression (Astra #4): Athens (Gold) teamed with a living Inca
        // teammate must NOT receive growth-Food GPT from non-starving Rome.
        let mut v_mixed = v_rome.clone();
        v_mixed.players[0].faction = Faction::Athens;
        let mut inca_mate = v_mixed.players[0].clone();
        inca_mate.id = PlayerId(2);
        inca_mate.name = "Inca mate".into();
        inca_mate.faction = Faction::Inca;
        inca_mate.team = TeamId(0);
        inca_mate.alive = true;
        v_mixed.players.push(inca_mate);
        let gpt_food_offer = PeaceProposal {
            settlement: None,
            id: ProposalId(99),
            kind: TreatyKind::Trade,
            from: TeamId(0),
            to: TeamId(1),
            proposer: p0,
            created_turn: v_mixed.turn,
            respond_by: v_mixed.turn + 3,
            relation_version: 0,
            gold: 0,
            gold_per_turn: -1,
            food_per_turn: 2,
            resources: Vec::new(),
            consents: Vec::new(),
            needs: vec![TeamId(1)],
            required_teams: vec![TeamId(0), TeamId(1)],
            explanation: None,
        };
        let mixed_score =
            planner(&v_mixed).deal_response_score(&gpt_food_offer, TeamId(0), Some(0));
        assert!(
            mixed_score.is_none_or(|sc| sc < 0),
            "Gold proposer on mixed Gold+Inca team must not buy GPT with growth Food, got {mixed_score:?}"
        );
    }

    #[test]
    fn alliance_upkeep_funding_rescue_uses_public_floor_hides_private_income_and_matches_live() {
        use legatum_core::AiDifficulty;

        // Build a 3-player connected state where Teams 0 and 1 own 3 cities each (upkeep = 3, public floor = 60).
        let mut s = three_player_state(false);
        for (p, x, y) in THREE_CITIES_EACH {
            let pos = Hex::from_offset(x, y);
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        visibility::update_explored(&mut s);

        // Give Team 0 and Team 1 a shared enemy (Team 2) so base_score > 0 (floor = 60 binds).
        let d = s.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 10;
            }
        }
        let base_view = player_view(&s, PlayerId(0));
        assert_eq!(
            crate::diplomacy::treaty_upkeep(&base_view, TreatyKind::Alliance, TeamId(1)),
            3
        );
        assert!(
            base_view
                .diplomacy
                .commercial_partners
                .contains(&PlayerId(1)),
            "fixture must connect P0 and P1 for paid Alliance terms"
        );

        // 1. Privacy invariance: identical public facts (treasury=5, 3 cities => upkeep=3, floor=60)
        //    with three distinct private incomes (0, 1, 2 GPT — all !affordable and baseline-solvent)
        //    produce the EXACT same quote (60 Gold) and identical live explanation.
        let mut explanations = Vec::new();
        for private_gpt in [0, 1, 2] {
            let mut v = base_view.clone();
            v.economy.gold = 5;
            v.economy.gold_per_turn.total = private_gpt;
            assert!(
                !crate::diplomacy::treaty_cost(&v, TreatyKind::Alliance, TeamId(1)).affordable,
                "gpt={private_gpt} must fail ordinary 20-turn runway with upkeep=3"
            );
            let mut q = planner(&v);
            assert_eq!(
                q.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500),
                DealSuggestion::Accepted {
                    gold: 60,
                    affordable: true,
                },
                "floor=60 must bind identically across private gpt={private_gpt}"
            );

            // Live same-state parity at 60 (accept) vs 59 (decline) and explanation audit.
            for (offer_gold, expect_accept) in [(60, true), (59, false)] {
                let mut v_live = v.clone();
                v_live.diplomacy.proposals.push(PeaceProposal {
                    settlement: None,
                    id: ProposalId(77),
                    kind: TreatyKind::Alliance,
                    from: TeamId(1),
                    to: TeamId(0),
                    proposer: PlayerId(1),
                    created_turn: v_live.turn,
                    respond_by: v_live.turn + 2,
                    relation_version: 0,
                    gold: offer_gold,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: Vec::new(),
                    needs: vec![TeamId(0)],
                    required_teams: vec![TeamId(1), TeamId(0)],
                    explanation: None,
                });
                v_live
                    .diplomacy
                    .actions
                    .push(legatum_core::diplomacy::DiplomaticAction {
                        order: Order::RespondToProposal {
                            proposal: ProposalId(77),
                            accept: true,
                            explanation: None,
                        },
                        effective_turn: v_live.turn + 1,
                        cost: 0,
                        upkeep: 3,
                        betrayal: false,
                        betrayed_teams: Vec::new(),
                        blocked_reason: None,
                        new_wars: Vec::new(),
                        calls: Vec::new(),
                        also_agree: Vec::new(),
                    });
                v_live
                    .diplomacy
                    .actions
                    .push(legatum_core::diplomacy::DiplomaticAction {
                        order: Order::RespondToProposal {
                            proposal: ProposalId(77),
                            accept: false,
                            explanation: None,
                        },
                        effective_turn: v_live.turn + 1,
                        cost: 0,
                        upkeep: 0,
                        betrayal: false,
                        betrayed_teams: Vec::new(),
                        blocked_reason: None,
                        new_wars: Vec::new(),
                        calls: Vec::new(),
                        also_agree: Vec::new(),
                    });
                let mut live = planner(&v_live);
                live.plan_diplomacy();
                let resp = live
                    .orders
                    .iter()
                    .find_map(|o| match o {
                        Order::RespondToProposal {
                            proposal,
                            accept,
                            explanation,
                        } if *proposal == ProposalId(77) => Some((*accept, explanation.clone())),
                        _ => None,
                    })
                    .expect("AI must answer incoming Alliance proposal");
                assert_eq!(
                    resp.0, expect_accept,
                    "live accept at gold={offer_gold}, gpt={private_gpt}"
                );
                let exp = resp.1.expect("Alliance reply carries explanation");
                if expect_accept {
                    let upkeep_lines = exp
                        .reasons
                        .iter()
                        .filter(|r| r.starts_with("Upkeep cost:"))
                        .count();
                    let deal_lines = exp
                        .reasons
                        .iter()
                        .filter(|r| r.starts_with("Deal terms:"))
                        .count();
                    assert_eq!(
                        upkeep_lines, 1,
                        "Upkeep cost must appear once: {:?}",
                        exp.reasons
                    );
                    assert_eq!(
                        deal_lines, 1,
                        "Deal terms must appear once: {:?}",
                        exp.reasons
                    );
                    assert!(
                        !exp.reasons
                            .iter()
                            .any(|r| r.contains("Our plans or treasury prevent")),
                        "rescued Alliance must not print refusal note: {:?}",
                        exp.reasons
                    );
                    assert!(exp.score.is_some_and(|sc| sc >= 0));
                    explanations.push(exp);
                } else {
                    assert_eq!(exp.score, None);
                    assert!(
                        exp.reasons
                            .iter()
                            .any(|r| r == "Our plans or treasury prevent this agreement"),
                        "unfunded Alliance must show generic refusal note: {:?}",
                        exp.reasons
                    );
                    assert!(
                        !exp.reasons.iter().any(|r| r.starts_with("Upkeep cost:")),
                        "unfunded Alliance must not leak terms: {:?}",
                        exp.reasons
                    );
                }
            }
        }
        assert_eq!(explanations[0], explanations[1]);
        assert_eq!(explanations[1], explanations[2]);

        // 2. Promised GPT never lowers the upfront cash floor below 20 * upkeep (60),
        //    even when 10 GPT (+240 lump value) easily clears any score gap.
        let mut v_gpt = base_view.clone();
        v_gpt.economy.gold = 5;
        v_gpt.economy.gold_per_turn.total = 0;
        let mut q_gpt = planner(&v_gpt);
        assert_eq!(
            q_gpt.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 10, 500, 500),
            DealSuggestion::Accepted {
                gold: 60,
                affordable: true,
            },
            "promised GPT cannot reduce cash funding floor below 20 * upkeep"
        );

        // 3. When negative base_score requires MORE than 60g (no shared enemy), quote is
        //    max(floor, -10 * base_score), NEVER floor + (-10 * base_score).
        let mut s_peace = three_player_state(false);
        for (p, x, y) in THREE_CITIES_EACH {
            let pos = Hex::from_offset(x, y);
            let settler = spawn_unit(&mut s_peace, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s_peace, settler, &mut vec![]).unwrap();
        }
        visibility::update_explored(&mut s_peace);
        let mut v_neg = player_view(&s_peace, PlayerId(0));
        v_neg.economy.gold = 500;
        v_neg.economy.gold_per_turn.total = 10;
        let DealSuggestion::Accepted {
            gold: ordinary_price,
            ..
        } = planner(&v_neg).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("solvent AI must quote ordinary Alliance price");
        };
        assert!(
            ordinary_price > 60,
            "fixture should have ordinary score price > 60, got {ordinary_price}"
        );
        v_neg.economy.gold = 5;
        v_neg.economy.gold_per_turn.total = 0;
        assert_eq!(
            planner(&v_neg).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500),
            DealSuggestion::Accepted {
                gold: ordinary_price,
                affordable: true,
            },
            "must take max(floor, ordinary_price) and never double-charge upkeep"
        );
        // With GPT helping cover the negative score above floor=60, cash quote drops to max(60, ...).
        assert_eq!(
            planner(&v_neg).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 10, 999, 500),
            DealSuggestion::Accepted {
                gold: 60,
                affordable: true,
            },
            "GPT covers score gap above floor while cash floor stays at 60"
        );

        // 4. Disconnected pair refuses rescue even with 500 Gold.
        let mut v_no_route = base_view.clone();
        v_no_route.economy.gold = 5;
        v_no_route.economy.gold_per_turn.total = 0;
        v_no_route.diplomacy.commercial_partners.clear();
        assert_eq!(
            planner(&v_no_route).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500),
            DealSuggestion::Refused { reason: None }
        );

        // 5. Deals off refuses rescue.
        let mut v_no_deals = base_view.clone();
        v_no_deals.economy.gold = 5;
        v_no_deals.economy.gold_per_turn.total = 0;
        v_no_deals.diplomacy.deals = false;
        assert_eq!(
            planner(&v_no_deals).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500),
            DealSuggestion::Refused { reason: None }
        );

        // 6. Works across Very Easy, Easy, and Normal difficulties.
        for diff in [
            AiDifficulty::VeryEasy,
            AiDifficulty::Easy,
            AiDifficulty::Normal,
        ] {
            let mut v_diff = base_view.clone();
            v_diff.economy.gold = 5;
            v_diff.economy.gold_per_turn.total = 0;
            let mut p_diff =
                Planner::new(&v_diff, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p_diff.difficulty = diff;
            // Skip Very Easy lapse seed if it hits NoAnswer; otherwise must quote 60.
            let got = p_diff.suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500);
            if diff == AiDifficulty::VeryEasy && got == DealSuggestion::NoAnswer {
                continue;
            }
            assert_eq!(
                got,
                DealSuggestion::Accepted {
                    gold: 60,
                    affordable: true,
                },
                "difficulty {diff:?} must support upfront Alliance funding rescue"
            );
        }

        // 7. Waived upkeep (shared war against near-victory team) keeps 0-Gold ordinary acceptance.
        let mut v_waived = base_view.clone();
        v_waived.economy.gold = 0;
        v_waived.economy.gold_per_turn.total = 0;
        if let Some(st) = v_waived
            .standings
            .iter_mut()
            .find(|st| st.team == TeamId(2))
        {
            st.vp = st.target.saturating_sub(1);
        }
        assert_eq!(
            crate::diplomacy::treaty_upkeep(&v_waived, TreatyKind::Alliance, TeamId(1)),
            0
        );
        assert_eq!(
            planner(&v_waived).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 8. Moneyless Inca proposer refuses paid rescue.
        let mut v_inca = base_view.clone();
        v_inca.economy.gold = 5;
        v_inca.economy.gold_per_turn.total = 0;
        if let Some(p) = v_inca.players.iter_mut().find(|p| p.team == TeamId(1)) {
            p.faction = Faction::Inca;
        }
        assert_eq!(
            planner(&v_inca).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 500, 500),
            DealSuggestion::Refused { reason: None }
        );

        // 9. Competing offers: an earlier accepted Alliance from Team 2 sorts ahead of Team 1's
        //    `NeedsUpkeepFunding` offer, commits `budget.held`, and raises Team 1's threshold
        //    identically in both `suggest_deal_gold` and live `plan_diplomacy`.
        let mut s_comp = s_peace.clone();
        let pid_t2 = push_incoming(&mut s_comp, 10, TeamId(2), TreatyKind::Alliance, 500);
        let mut v_comp = player_view(&s_comp, PlayerId(0));
        v_comp.economy.gold = 5;
        v_comp.economy.gold_per_turn.total = 0;
        let DealSuggestion::Accepted {
            gold: second_price, ..
        } = planner(&v_comp).suggest_deal_gold(TeamId(1), TreatyKind::Alliance, 0, 999, 500)
        else {
            panic!("competing NeedsUpkeepFunding Alliance must still quote a price");
        };
        assert!(
            second_price > ordinary_price,
            "earlier accepted Alliance must raise competing quote ({ordinary_price} -> {second_price})"
        );
        for (offer_gold, expect_accept) in [(second_price, true), (second_price - 1, false)] {
            let mut s_live = s_comp.clone();
            let pid_t1 =
                push_incoming(&mut s_live, 11, TeamId(1), TreatyKind::Alliance, offer_gold);
            let mut v_live = player_view(&s_live, PlayerId(0));
            v_live.economy.gold = 5;
            v_live.economy.gold_per_turn.total = 0;
            let mut live = planner(&v_live);
            live.plan_diplomacy();
            assert_eq!(
                response_accept(&live.orders, pid_t2),
                Some(true),
                "earlier Team 2 offer must accept first"
            );
            assert_eq!(
                response_accept(&live.orders, pid_t1),
                Some(expect_accept),
                "competing live answer must match quoted threshold {second_price} at {offer_gold}"
            );
        }
    }

    #[test]
    fn alliance_rejected_reply_hides_private_income_on_forced_refusal_and_keeps_genuine_minus_100()
    {
        use crate::Brain;

        // Reproduce GPT-6.3's privacy test through real core `resolve_turn` and
        // `ScriptedBrain::orders`: connected 3-city recipient (treasury=5, upkeep=3) receives an
        // Alliance offer paying 59 Gold while asking the AI for 5 GPT. Vary the recipient's real
        // core Gold/turn across 0, 1, and 2 (all !affordable, baseline-solvent) via unit upkeep so
        // core's own `afford_gpt` produces distinct private `blocked_reason` messages on
        // `RespondToProposal { accept: true }`. The proposer's retained reply explanation MUST stay
        // byte-for-byte identical and never leak spare GPT.
        let mut retained = Vec::new();
        for target_gpt in [0, 1, 2] {
            let mut s = three_player_state(false);
            for (p, x, y) in THREE_CITIES_EACH {
                let pos = Hex::from_offset(x, y);
                let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, pos);
                rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            s.player_mut(PlayerId(0)).gold = 5;
            s.player_mut(PlayerId(1)).gold = 500;
            // Adjust Player 0's real core GPT to `target_gpt` by spawning Swordsmen (1 GPT upkeep
            // each) on safe tiles, verifying real core `economy.gold_per_turn.total == target_gpt`.
            let base_gpt = legatum_core::economy::player_income(&s, PlayerId(0))
                .gold
                .total;
            assert!(
                base_gpt >= target_gpt,
                "fixture base GPT ({base_gpt}) must be >= {target_gpt}"
            );
            let mut units_needed = base_gpt - target_gpt;
            for x in 1..10 {
                for y in 1..18 {
                    if units_needed == 0 {
                        break;
                    }
                    let h = Hex::from_offset(x, y);
                    if s.cities.values().all(|c| c.pos != h) && s.units.values().all(|u| u.pos != h)
                    {
                        spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, h);
                        let now = legatum_core::economy::player_income(&s, PlayerId(0))
                            .gold
                            .total;
                        if now == target_gpt {
                            units_needed = 0;
                        } else if now < target_gpt {
                            panic!("overshot target_gpt={target_gpt} to {now}");
                        } else {
                            units_needed = now - target_gpt;
                        }
                    }
                }
            }
            visibility::update_explored(&mut s);
            let pid = push_incoming(&mut s, 90, TeamId(1), TreatyKind::Alliance, 59);
            s.diplomacy
                .as_mut()
                .unwrap()
                .proposals
                .iter_mut()
                .find(|p| p.id == pid)
                .unwrap()
                .gold_per_turn = -5;

            let v0 = player_view(&s, PlayerId(0));
            assert_eq!(v0.economy.gold_per_turn.total, target_gpt);
            assert_eq!(
                crate::diplomacy::treaty_upkeep(&v0, TreatyKind::Alliance, TeamId(1)),
                3
            );
            assert!(
                !crate::diplomacy::treaty_cost(&v0, TreatyKind::Alliance, TeamId(1)).affordable
            );
            assert!(
                v0.diplomacy.actions.iter().any(|a| {
                    matches!(
                        a.order,
                        Order::RespondToProposal {
                            proposal,
                            accept: true,
                            ..
                        } if proposal == pid
                    ) && a
                        .blocked_reason
                        .as_deref()
                        .is_some_and(|r| r.contains("Gold a turn"))
                }),
                "fixture must exercise core's real private afford_gpt blocked_reason at gpt={target_gpt}"
            );

            let mut brain = crate::ScriptedBrain::new(Faction::Rome, 7, PlayerId(0));
            let orders0 = brain.orders(&v0);
            let mut all_orders = std::collections::BTreeMap::new();
            all_orders.insert(PlayerId(0), orders0);
            let (after, _) = rules::resolve_turn(&s, &all_orders);
            let v1 = player_view(&after, PlayerId(1));
            let reply = v1
                .diplomacy
                .replies
                .iter()
                .find(|r| r.proposal.id == pid)
                .expect("proposer must retain declined Alliance reply");
            assert!(!reply.accepted);
            let exp = reply
                .proposal
                .explanation
                .clone()
                .expect("declined Alliance reply carries explanation");
            assert_eq!(exp.score, Some(-100));
            assert!(
                exp.reasons
                    .iter()
                    .any(|r| r == "Our plans or treasury prevent this agreement"),
                "unfunded forced refusal must carry generic refusal note: {:?}",
                exp.reasons
            );
            assert!(
                exp.reasons
                    .iter()
                    .any(|r| r == "Deal terms force refusal: -100"),
                "forced refusal must carry forced-refusal term: {:?}",
                exp.reasons
            );
            assert!(
                !exp.reasons
                    .iter()
                    .any(|r| r.contains("to spare") || r.contains("spare Gold income")),
                "shared reply must never leak private spare GPT: {:?}",
                exp.reasons
            );
            retained.push(exp);
        }
        assert_eq!(retained[0], retained[1]);
        assert_eq!(retained[1], retained[2]);

        // Genuine total of -100 on a funded rescue (base_score = -106, gold = 60 => -100) must
        // keep `"Deal terms: +6"` rather than collapsing into `"Deal terms force refusal: -100"`.
        let mut s_gen = three_player_state(false);
        for (p, x, y) in THREE_CITIES_EACH {
            let pos = Hex::from_offset(x, y);
            let settler = spawn_unit(&mut s_gen, PlayerId(p), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s_gen, settler, &mut vec![]).unwrap();
        }
        visibility::update_explored(&mut s_gen);
        let pid_gen = push_incoming(&mut s_gen, 91, TeamId(1), TreatyKind::Alliance, 60);
        let mut v_gen = player_view(&s_gen, PlayerId(0));
        v_gen.economy.gold = 5;
        v_gen.economy.gold_per_turn.total = 0;
        // Make Team 1 the leader (-80) and bump held alliances so base_score lands cleanly negative,
        // then test `explain_response` directly with base = NeedsUpkeepFunding { 60, -106 }.
        let p_gen = planner(&v_gen);
        let prop = v_gen
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.id == pid_gen)
            .unwrap();
        let accept = Order::RespondToProposal {
            proposal: pid_gen,
            accept: true,
            explanation: None,
        };
        let mut details = crate::diplomacy::AllianceExplanation::default();
        details.terms.push(("Base score", -10));
        details.terms.push(("Alliance with the leader", -80));
        details.terms.push(("Wars we give up", -13));
        details.terms.push(("Upkeep cost", -3));
        let exp_gen = p_gen.explain_response(
            prop,
            TeamId(1),
            Err(TreatyVeto::NeedsUpkeepFunding {
                floor_gold: 60,
                base_score: -106,
            }),
            Some(-100),
            &accept,
            details,
        );
        assert_eq!(exp_gen.score, Some(-100));
        assert!(
            exp_gen.reasons.iter().any(|r| r == "Deal terms: +6"),
            "genuine -100 total must keep Deal terms: +6, got {:?}",
            exp_gen.reasons
        );
        assert!(
            !exp_gen
                .reasons
                .iter()
                .any(|r| r.starts_with("Deal terms force refusal")),
            "genuine -100 total must not be mislabeled as forced refusal: {:?}",
            exp_gen.reasons
        );
    }

    #[test]
    fn never_pays_pact_target_for_peace_unless_city_falling() {
        let enemy = TeamId(1);
        let mut v = war_view(40); // active losing war with P1 Spearman at (6, 6)
        v.diplomacy.commercial_partners.push(PlayerId(1));
        v.economy.gold = 500;
        v.economy.gold_per_turn.total = 20;
        v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: enemy,
            members: vec![TeamId(0)],
            launched: Some(40),
            strength: 40,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });

        // 1. Even on an active losing war (and even when endangered_by is true on a healthy city),
        //    AI never pays Gold or GPT to pact.target.
        let mut p = planner(&v);
        assert!(p.losing_war(enemy));
        assert!(!p.quiet_war_front(enemy));
        assert!(!p.city_falling_to(enemy));
        assert_eq!(p.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(-50), enemy, Some(20)),
            Some(-100),
            "must refuse lump-sum Gold tribute to pact.target"
        );
        assert_eq!(
            p.deal_response_score(&peace_from_enemy_with_gpt(0, -2), enemy, Some(20)),
            Some(-100),
            "must refuse GPT tribute to pact.target"
        );
        assert_eq!(
            p.deal_response_score(&peace_from_enemy(0), enemy, Some(20)),
            Some(20),
            "free Peace with pact.target is still evaluated on base score"
        );
        assert_eq!(
            p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            },
            "suggest_deal_gold must never quote negative Gold to pact.target"
        );
        assert_eq!(
            p.suggest_deal_gold(enemy, TreatyKind::Peace, -2, 500, 500),
            DealSuggestion::Refused { reason: None },
            "demanding GPT from us for pact.target returns generic refusal (Pillar 5)"
        );

        // Also check 0-cash GPT offer_terms returns (0, 0) against pact.target.
        let mut v_no_cash = v.clone();
        v_no_cash.economy.gold = 0;
        assert_eq!(
            planner(&v_no_cash).offer_terms(enemy, TreatyKind::Peace),
            (0, 0)
        );

        // 2. Pragmatic two-front war where secondary rival is pact.target: still refuses to pay.
        let mut s3 = three_player_state(true);
        spawn_unit(
            &mut s3,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6),
        );
        visibility::update_explored(&mut s3);
        let mut v3 = player_view(&s3, PlayerId(0));
        for pl in &mut v3.players {
            pl.army = 100;
        }
        v3.economy.gold = 600;
        v3.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(1),
            members: Vec::new(),
            launched: None,
            strength: 0,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        let mut p3 = planner(&v3);
        p3.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(p3.pragmatic_two_front_tribute_ok(TeamId(1), 50, 0));
        assert_eq!(
            p3.deal_response_score(&peace_from_enemy(-50), TeamId(1), Some(20)),
            Some(-100),
            "pragmatic_two_front_tribute_ok must not pay pact.target"
        );

        // 3. A third party sieging our low-HP city does NOT unlock paying pact.target (Team 1).
        let mut s3_siege = three_player_state(true);
        spawn_unit(
            &mut s3_siege,
            PlayerId(2),
            UnitKind::Spearman,
            Hex::from_offset(5, 6),
        );
        for c in s3_siege
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(0))
        {
            c.hp = 50;
        }
        visibility::update_explored(&mut s3_siege);
        let mut v3_siege = player_view(&s3_siege, PlayerId(0));
        v3_siege.players[0].army = 40;
        v3_siege.players[1].army = 100;
        v3_siege.diplomacy.pact = v3.diplomacy.pact.clone();
        let p3_siege = planner(&v3_siege);
        assert!(p3_siege.collapsing());
        assert!(!p3_siege.city_falling_to(TeamId(1)));
        assert_eq!(
            p3_siege.offer_terms(TeamId(1), TreatyKind::Peace),
            (0, 0),
            "collapse caused by a third party must not make us pay pact.target"
        );
        assert_eq!(
            p3_siege.deal_response_score(&peace_from_enemy(-50), TeamId(1), Some(20)),
            Some(-100)
        );

        // 4. Escape hatch: our city is at <=50% HP with pact.target's unit adjacent -> allowed to pay.
        let mut v_falling = v.clone();
        for c in v_falling
            .cities
            .iter_mut()
            .filter(|c| c.owner == PlayerId(0))
        {
            c.hp = c.max_hp / 2;
        }
        let p_falling = planner(&v_falling);
        assert!(p_falling.city_falling_to(enemy));
        assert!(
            p_falling.offer_terms(enemy, TreatyKind::Peace).0 > 0,
            "when our city is about to fall to pact.target, AI may offer truce Gold"
        );
        assert!(
            p_falling
                .deal_response_score(&peace_from_enemy(-50), enemy, Some(20))
                .is_some_and(|s| s >= 0),
            "when our city is about to fall to pact.target, AI may accept reasonable tribute"
        );
    }

    #[test]
    fn quiet_war_front_is_free_for_both_winner_and_loser() {
        let enemy = TeamId(1);

        // 1. Quiet loser: offers (0, 0), refuses to pay even small Gold/GPT, accepts 0g Peace.
        let mut v_lose = quiet_war_view(40);
        v_lose.diplomacy.commercial_partners.push(PlayerId(1));
        v_lose.economy.gold_per_turn.total = 20;
        let mut p_lose = planner(&v_lose);
        assert!(p_lose.losing_war(enemy));
        assert!(p_lose.quiet_war_front(enemy));
        assert_eq!(p_lose.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        assert_eq!(
            p_lose.deal_response_score(&peace_from_enemy(-20), enemy, Some(20)),
            Some(-100)
        );
        assert_eq!(
            p_lose.deal_response_score(&peace_from_enemy_with_gpt(0, -1), enemy, Some(20)),
            Some(-100)
        );
        assert_eq!(
            p_lose.deal_response_score(&peace_from_enemy(0), enemy, Some(20)),
            Some(20)
        );
        assert_eq!(
            p_lose.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 2. Quiet two-front secondary rival: pragmatic_two_front_tribute_ok must NOT pay on a quiet front.
        let s3 = three_player_state(true);
        let mut v3 = player_view(&s3, PlayerId(0));
        for pl in &mut v3.players {
            pl.army = 100;
        }
        v3.economy.gold = 600;
        let mut p3 = planner(&v3);
        p3.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(p3.quiet_war_front(TeamId(1)));
        assert!(p3.pragmatic_two_front_tribute_ok(TeamId(1), 50, 0));
        assert_eq!(
            p3.deal_response_score(&peace_from_enemy(-50), TeamId(1), Some(20)),
            Some(-100),
            "quiet two-front secondary rival must not extract tribute"
        );
        assert_eq!(
            p3.deal_response_score(&peace_from_enemy(0), TeamId(1), Some(20)),
            Some(20)
        );

        // 3. Quiet winner: offers (0, 0) and accepts 0g Peace instead of deadlocking with -100!
        let mut v_win = quiet_war_view(200);
        v_win.players[0].faction = Faction::India;
        let mut p_win = Planner::new(
            &v_win,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_win.plan_routing = true;
        p_win.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Peace { with: enemy },
            start_turn: v_win.turn - 5,
            review_turn: v_win.turn + 5,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert!(p_win.winning_war(enemy));
        assert!(p_win.quiet_war_front(enemy));
        assert_eq!(p_win.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        assert_eq!(
            p_win.deal_response_score(&peace_from_enemy(0), enemy, Some(10)),
            Some(10),
            "quiet winner must accept 0g Peace rather than returning -100"
        );
        assert_eq!(
            p_win.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 4. Scouts near cities do NOT break quiet_war_front.
        let mut s_scout = war_state(40, false);
        spawn_unit(
            &mut s_scout,
            PlayerId(1),
            UnitKind::Scout,
            Hex::from_offset(6, 6),
        );
        spawn_unit(
            &mut s_scout,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(22, 15),
        );
        visibility::update_explored(&mut s_scout);
        let v_scout = player_view(&s_scout, PlayerId(0));
        assert!(
            planner(&v_scout).quiet_war_front(enemy),
            "Scouts near cities must not make a war front active"
        );

        // 5. Active triggers: damaged own city or recent recorded war_fight break quiet_war_front.
        let mut v_dmg = quiet_war_view(40);
        v_dmg.cities[0].hp = v_dmg.cities[0].max_hp - 10;
        assert!(!planner(&v_dmg).quiet_war_front(enemy));

        let v_fight = quiet_war_view(40);
        let mut p_fight = planner(&v_fight);
        p_fight
            .campaigns
            .plan
            .war_fights
            .insert(enemy, v_fight.turn - 2);
        assert!(!p_fight.quiet_war_front(enemy));
    }

    #[test]
    fn peace_quote_monotonicity_across_full_range_and_2239_retreat() {
        let enemy = TeamId(1);
        let check_monotone = |label: &str, v: &PlayerView, gpt: i32, force_peace_plan: bool| {
            let make_p = || {
                let mut p = planner(v);
                if force_peace_plan {
                    p.plan_routing = true;
                    p.campaigns.plan.active = Some(crate::plan::Plan {
                        kind: crate::plan::PlanKind::Peace { with: enemy },
                        start_turn: v.turn.saturating_sub(5),
                        review_turn: v.turn + 5,
                        reserve: 0,
                        value: 0,
                        terms: Vec::new(),
                        breach: false,
                        misses: 0,
                    });
                }
                p
            };
            let mut p_quote = make_p();
            let suggestion = p_quote.suggest_deal_gold(
                enemy,
                TreatyKind::Peace,
                gpt,
                MAX_DEAL_GOLD,
                MAX_DEAL_GOLD,
            );
            let p_eval = make_p();
            let probe = Order::ProposeTreaty {
                to: enemy,
                kind: TreatyKind::Peace,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            };
            let base = p_eval.response_base_score_with_veto(
                enemy,
                TreatyKind::Peace,
                &probe,
                &TreatyBudget::of(v),
                p_eval.sparta_expedition_target(),
            );
            let accepts = |g: i32| {
                let prop = peace_from_enemy_with_gpt(g, gpt);
                p_eval
                    .deal_response_with_veto(&prop, enemy, base, None)
                    .is_ok_and(|s| s >= 0)
            };
            let mut first_accept: Option<i32> = None;
            let mut prev = false;
            for g in -MAX_DEAL_GOLD..=MAX_DEAL_GOLD {
                let ok = accepts(g);
                assert!(
                    !(prev && !ok),
                    "{label} (gpt={gpt}): non-monotone flip true -> false at gold={g}"
                );
                if ok && first_accept.is_none() {
                    first_accept = Some(g);
                }
                prev = ok;
            }
            match (first_accept, suggestion) {
                (Some(expected), DealSuggestion::Accepted { gold, .. }) => {
                    assert_eq!(gold, expected, "{label} (gpt={gpt}): quote mismatch");
                }
                (None, DealSuggestion::Refused { .. }) => {}
                (expected, got) => {
                    panic!("{label} (gpt={gpt}): expected first_accept={expected:?}, got {got:?}");
                }
            }
        };

        let mut v_active_lose = war_view(40);
        v_active_lose
            .diplomacy
            .commercial_partners
            .push(PlayerId(1));
        v_active_lose.economy.gold_per_turn.total = 20;

        let mut v_active_win = war_view(200);
        v_active_win.diplomacy.commercial_partners.push(PlayerId(1));
        v_active_win.economy.gold_per_turn.total = 20;

        let mut v_quiet_lose = quiet_war_view(40);
        v_quiet_lose.diplomacy.commercial_partners.push(PlayerId(1));
        v_quiet_lose.economy.gold_per_turn.total = 20;

        let mut v_quiet_win = quiet_war_view(200);
        v_quiet_win.diplomacy.commercial_partners.push(PlayerId(1));
        v_quiet_win.economy.gold_per_turn.total = 20;

        let mut v_pact_lose = v_active_lose.clone();
        v_pact_lose.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: enemy,
            members: vec![TeamId(0)],
            launched: Some(40),
            strength: 40,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });

        for gpt in [-2, 0, 2] {
            check_monotone("active_lose", &v_active_lose, gpt, false);
            check_monotone("active_win", &v_active_win, gpt, true);
            check_monotone("quiet_lose", &v_quiet_lose, gpt, false);
            check_monotone("quiet_win", &v_quiet_win, gpt, true);
            check_monotone("pact_lose", &v_pact_lose, gpt, false);
        }

        // Live `resolve_turn` losing-side quote-then-answer regression (#2239 / #4101):
        // Real offers arrive with `created_turn == v.turn`. Verify all 4 scenarios where P1
        // stands 4 tiles from P0's city on Turn 50 with a genuine threatening force (2 Spearmen:
        // pressure_5 = 40 >= city_power 24; a lone Spearman at dist 4 is now blocked as bait by
        // E1), gets quoted -165 Gold, sends exactly -165 through `resolve_turn`, and then stays /
        // steps into fog / steps back in sight / loses Scout sight on Turn 51.
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        let run_live_losing = |step_to: Option<[(i32, i32); 2]>, keep_scout: bool| {
            let mut s = war_state(40, false);
            spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(7, 6));
            let enemy_u1 = spawn_unit(
                &mut s,
                PlayerId(1),
                UnitKind::Spearman,
                Hex::from_offset(8, 6),
            );
            let enemy_u2 = spawn_unit(
                &mut s,
                PlayerId(1),
                UnitKind::Spearman,
                Hex::from_offset(8, 5),
            );
            visibility::update_explored(&mut s);
            let mut v = player_view(&s, PlayerId(0));
            v.players[0].army = 40;
            v.players[1].army = 100;
            let mut brain = ScriptedBrain::with_difficulty(
                v.players[0].faction,
                1,
                PlayerId(0),
                AiDifficulty::Normal,
            );
            assert!(!planner(&v).quiet_war_front(enemy));
            let q = brain.suggest_deal_gold(&v, enemy, TreatyKind::Peace, 0, 500, 500);
            assert_eq!(
                q,
                DealSuggestion::Accepted {
                    gold: -165,
                    affordable: true,
                },
                "Turn 50 active front quotes full truce_cap (-165)"
            );
            let _ = brain.orders(&v);

            let mut turn_orders = std::collections::BTreeMap::new();
            turn_orders.insert(
                PlayerId(1),
                vec![Order::ProposeTreaty {
                    to: TeamId(0),
                    kind: TreatyKind::Peace,
                    gold: -165,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                }],
            );
            let (mut s2, _) = rules::resolve_turn(&s, &turn_orders);
            if let Some([(x1, y1), (x2, y2)]) = step_to {
                s2.units.get_mut(&enemy_u1).unwrap().pos = Hex::from_offset(x1, y1);
                s2.units.get_mut(&enemy_u2).unwrap().pos = Hex::from_offset(x2, y2);
            }
            if !keep_scout {
                let id = s2
                    .units
                    .values()
                    .find(|u| u.kind == UnitKind::Scout)
                    .map(|u| u.id);
                if let Some(id) = id {
                    s2.units.remove(&id);
                }
            }
            visibility::update_explored(&mut s2);
            // The new cap is 155. Only a real reply may still pay the quoted 165.
            s2.players[0].gold = 470;
            let mut v2 = player_view(&s2, PlayerId(0));
            assert_eq!(planner(&v2).truce_cap(), 155);
            v2.players[0].army = 40;
            v2.players[1].army = 100;
            let pr = v2
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.from == enemy && p.kind == TreatyKind::Peace)
                .expect("arrived Peace proposal")
                .clone();
            assert_eq!(
                pr.created_turn, v2.turn,
                "core delivers proposals with created_turn == arrival turn"
            );
            let quiet_now = planner(&v2).quiet_war_front(enemy);
            let quote_now = brain.suggest_deal_gold(&v2, enemy, TreatyKind::Peace, 0, 500, 500);
            let ans = response_accept(&brain.orders(&v2), pr.id);
            (ans, quiet_now, quote_now)
        };

        for (label, step_to, keep_scout, expect_quiet) in [
            ("stay", None, true, false),
            ("step to fog", Some([(11, 6), (11, 5)]), false, true),
            ("step back seen", Some([(10, 6), (10, 5)]), true, true),
            ("same tile, fog", None, false, true),
        ] {
            let (ans, quiet_now, quote_now) = run_live_losing(step_to, keep_scout);
            assert_eq!(
                quiet_now, expect_quiet,
                "{label}: unexpected quiet_war_front"
            );
            assert_eq!(
                ans,
                Some(true),
                "{label}: freshly-arrived Peace proposal must honor quoted -165 Gold"
            );
            if expect_quiet {
                assert_eq!(
                    quote_now,
                    DealSuggestion::Accepted {
                        gold: 0,
                        affordable: true,
                    },
                    "{label}: live Turn 51 suggest_deal_gold probe must still price live quiet front (0 Gold)"
                );
            }
        }

        // Negative controls:
        // 1) If the front was ALREADY quiet on Turn 50, asking -165 Gold through resolve_turn is refused.
        let s_quiet = war_state(40, false);
        let mut v_q50 = player_view(&s_quiet, PlayerId(0));
        v_q50.players[0].army = 40;
        v_q50.players[1].army = 100;
        let mut q_brain = ScriptedBrain::with_difficulty(
            v_q50.players[0].faction,
            1,
            PlayerId(0),
            AiDifficulty::Normal,
        );
        let _ = q_brain.orders(&v_q50);
        let mut q_orders = std::collections::BTreeMap::new();
        q_orders.insert(
            PlayerId(1),
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Peace,
                gold: -165,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
        );
        let (s_q51, _) = rules::resolve_turn(&s_quiet, &q_orders);
        let mut v_q51 = player_view(&s_q51, PlayerId(0));
        v_q51.players[0].army = 40;
        v_q51.players[1].army = 100;
        let q_pid = v_q51
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.from == enemy)
            .expect("arrived proposal")
            .id;
        assert_eq!(
            response_accept(&q_brain.orders(&v_q51), q_pid),
            Some(false),
            "front already quiet on Turn 50 must still refuse -165 Gold on Turn 51"
        );

        // 2) A 2-turn stale active front_states / credible_pressure_states entry must NOT override a quiet front.
        let mut v_stale = quiet_war_view(40);
        v_stale.turn = 51;
        let mut p_stale = planner(&v_stale);
        p_stale
            .campaigns
            .plan
            .front_states
            .insert(enemy, (49, false));
        p_stale
            .campaigns
            .plan
            .credible_pressure_states
            .insert(enemy, (49, true));
        let mut stale_offer = peace_from_enemy(-165);
        stale_offer.created_turn = 51;
        stale_offer.respond_by = 53;
        assert_eq!(
            p_stale.deal_response_score(&stale_offer, enemy, Some(20)),
            Some(-100),
            "2-turn stale front_states/credible_pressure_states must treat front as quiet and refuse tribute"
        );
    }

    #[test]
    fn quiet_front_peace_quote_does_not_leak_unseen_army_beyond_city_sight() {
        let enemy = TeamId(1);
        // Hidden advancing Spearman 5 tiles from P1's city (24, 15) -> outside CITY_SIGHT (3).
        let mut s_empty = war_state(200, false);
        visibility::reveal_all_to_team(&mut s_empty, PlayerId(0));
        let mut s_hidden_far = war_state(200, false);
        spawn_unit(
            &mut s_hidden_far,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(19, 15),
        );
        visibility::update_explored(&mut s_hidden_far);
        visibility::reveal_all_to_team(&mut s_hidden_far, PlayerId(0));

        // Hidden Spearman 3 tiles from P1's city behind a Mountain blocker -> also unseen by P1.
        let mut s_hidden_los = war_state(200, false);
        let mountain = Hex::from_offset(22, 15);
        s_hidden_los.map.get_mut(mountain).unwrap().terrain = Terrain::Mountains;
        spawn_unit(
            &mut s_hidden_los,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(21, 15),
        );
        visibility::update_explored(&mut s_hidden_los);
        visibility::reveal_all_to_team(&mut s_hidden_los, PlayerId(0));

        // Confirm identical rival views for empty vs hidden-far (same terrain, zero seen units).
        let v_rival_empty = player_view(&s_empty, PlayerId(1));
        let v_rival_far = player_view(&s_hidden_far, PlayerId(1));
        assert_eq!(
            v_rival_empty.units, v_rival_far.units,
            "rival must see no difference when AI Spearman is 5 tiles away"
        );
        let v_rival_los = player_view(&s_hidden_los, PlayerId(1));
        assert!(
            v_rival_los.units.iter().all(|u| u.owner != PlayerId(0)),
            "rival must not see AI Spearman behind a Mountain"
        );

        let quote_for = |s: &GameState| {
            let mut v = player_view(s, PlayerId(0));
            v.players[0].army = 200;
            v.players[1].army = 100;
            v.players[0].faction = Faction::India;
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.plan_routing = true;
            p.campaigns.plan.active = Some(crate::plan::Plan {
                kind: crate::plan::PlanKind::Peace { with: enemy },
                start_turn: v.turn - 5,
                review_turn: v.turn + 5,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500)
        };

        let q_empty = quote_for(&s_empty);
        let q_far = quote_for(&s_hidden_far);
        let q_los = quote_for(&s_hidden_los);
        assert_eq!(
            q_empty,
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );
        assert_eq!(
            q_far, q_empty,
            "unseen Spearman 5 tiles from rival city must not leak through Peace quote"
        );
        assert_eq!(
            q_los, q_empty,
            "unseen Spearman behind Mountain LOS blocker must not leak through Peace quote"
        );

        // Positive control: Spearman 2 tiles away on clear Grassland IS seen by rival's city and
        // activates tribute pricing (>= 63 Gold).
        let mut s_visible = war_state(200, false);
        spawn_unit(
            &mut s_visible,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(22, 15),
        );
        visibility::update_explored(&mut s_visible);
        assert!(
            player_view(&s_visible, PlayerId(1))
                .units
                .iter()
                .any(|u| u.owner == PlayerId(0)),
            "control: rival city must see Spearman at distance 2 on Grassland"
        );
        let DealSuggestion::Accepted { gold: q_vis, .. } = quote_for(&s_visible) else {
            panic!("expected Accepted on visible active front");
        };
        assert!(
            q_vis >= 63,
            "visible Spearman inside rival city sight should trigger tribute (>= 63), got {q_vis}"
        );
    }

    #[test]
    fn quiet_zero_gold_peace_quote_survives_own_unit_advancing_next_turn() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::AiDifficulty;

        let enemy = TeamId(1);
        // Turn 50: winning AI (India, 200 vs 100) has a Spearman 4 tiles from rival city (outside
        // CITY_SIGHT = 3), so the front is quiet and quotes 0 Gold.
        let mut s = war_state(200, false);
        s.players[0].faction = Faction::India;
        let spearman = spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(20, 15),
        );
        visibility::update_explored(&mut s);
        visibility::reveal_all_to_team(&mut s, PlayerId(0));

        let mut v_t50 = player_view(&s, PlayerId(0));
        v_t50.players[0].army = 200;
        v_t50.players[1].army = 100;
        let peace_plan = crate::plan::Plan {
            kind: crate::plan::PlanKind::Peace { with: enemy },
            start_turn: 45,
            review_turn: 60,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        };
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::India, 1, PlayerId(0), AiDifficulty::Normal);
        brain.campaigns.plan.active = Some(peace_plan.clone());
        assert_eq!(
            brain.suggest_deal_gold(&v_t50, enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            },
            "Turn 50 quiet front must quote 0 Gold"
        );

        // Run Turn 50 orders on the brain (recording `front_states[enemy] = (50, true)`), while rival
        // submits the quoted 0-Gold Peace offer and AI's Spearman advances into distance 3 of
        // rival's city (inside CITY_SIGHT = 3, outside `dead_war`'s distance <= 2 besieging check).
        let _ai_t50_orders = brain.orders(&v_t50);
        let mut turn_orders = std::collections::BTreeMap::new();
        turn_orders.insert(
            PlayerId(0),
            vec![Order::MoveUnit {
                unit: spearman,
                to: Hex::from_offset(21, 15),
            }],
        );
        turn_orders.insert(
            PlayerId(1),
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Peace,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
        );
        let (mut s_t51, _) = rules::resolve_turn(&s, &turn_orders);
        // Ensure Spearman reached distance 3 (visible to rival's city) and war balance stays 200:100.
        s_t51.units.get_mut(&spearman).unwrap().pos = Hex::from_offset(21, 15);
        visibility::update_explored(&mut s_t51);
        assert!(
            player_view(&s_t51, PlayerId(1))
                .units
                .iter()
                .any(|u| u.owner == PlayerId(0)),
            "rival city must see advancing Spearman at distance 3 (CITY_SIGHT)"
        );
        let mut v_t51 = player_view(&s_t51, PlayerId(0));
        v_t51.players[0].army = 200;
        v_t51.players[1].army = 100;
        assert!(
            !planner(&v_t51).quiet_war_front(enemy),
            "Turn 51 front must now be active once Spearman entered rival CITY_SIGHT"
        );
        let pid = v_t51
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.from == enemy && p.kind == TreatyKind::Peace)
            .expect("incoming 0-Gold Peace proposal from Turn 50")
            .id;

        // Turn 51: Spearman is now inside rival city sight, yet the freshly-arrived 0-Gold Peace
        // quoted on quiet Turn 50 MUST be accepted (zero quote-break).
        let ai_t51_orders = brain.orders(&v_t51);
        assert_eq!(
            response_accept(&ai_t51_orders, pid),
            Some(true),
            "quiet 0-Gold Peace quote from Turn 50 must survive our own unit advancing on Turn 51: {ai_t51_orders:?}"
        );

        // Negative control: if Spearman was ALREADY at distance 3 on Turn 50 (active front, quote
        // >= 63g), ignoring the quote and sending 0 Gold must still be declined on Turn 51.
        let mut s_active = war_state(200, false);
        s_active.players[0].faction = Faction::India;
        spawn_unit(
            &mut s_active,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(21, 15),
        );
        visibility::update_explored(&mut s_active);
        visibility::reveal_all_to_team(&mut s_active, PlayerId(0));
        let mut v_act_50 = player_view(&s_active, PlayerId(0));
        v_act_50.players[0].army = 200;
        v_act_50.players[1].army = 100;
        let mut brain_act =
            ScriptedBrain::with_difficulty(Faction::India, 1, PlayerId(0), AiDifficulty::Normal);
        brain_act.campaigns.plan.active = Some(peace_plan);
        let DealSuggestion::Accepted { gold: q_act, .. } =
            brain_act.suggest_deal_gold(&v_act_50, enemy, TreatyKind::Peace, 0, 500, 500)
        else {
            panic!("expected Accepted on active Turn 50 front");
        };
        assert!(
            q_act >= 63,
            "control: active Turn 50 front must quote >= 63g, got {q_act}"
        );
        let _ = brain_act.orders(&v_act_50);
        let mut act_orders = std::collections::BTreeMap::new();
        act_orders.insert(
            PlayerId(1),
            vec![Order::ProposeTreaty {
                to: TeamId(0),
                kind: TreatyKind::Peace,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            }],
        );
        let (s_act_51, _) = rules::resolve_turn(&s_active, &act_orders);
        let mut v_act_51 = player_view(&s_act_51, PlayerId(0));
        v_act_51.players[0].army = 200;
        v_act_51.players[1].army = 100;
        let pid_act = v_act_51.diplomacy.proposals[0].id;
        let act_t51_orders = brain_act.orders(&v_act_51);
        assert_eq!(
            response_accept(&act_t51_orders, pid_act),
            Some(false),
            "active-front lowball 0-Gold Peace must still be declined on Turn 51: {act_t51_orders:?}"
        );
    }

    #[test]
    fn coalition_gift_public_gold_dag_prevents_same_turn_swaps_including_two_player_teams() {
        // 1. Two-empire case: Team 0 and Team 1 both actively fight runaway VP leader Team 2.
        let mut s = three_player_state(false);
        s.turn = GIFT_EVERY_TURNS * 4;
        // Put visible frontline Spearmen for both Team 0 and Team 1 near Team 2's city (24, 15).
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(22, 15),
        );
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(22, 14),
        );
        visibility::reveal_all_to_team(&mut s, PlayerId(0));
        visibility::reveal_all_to_team(&mut s, PlayerId(1));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 1;
            }
        }
        let make_view = |state: &GameState, seat: PlayerId, gold: i32| {
            let mut v = player_view(state, seat);
            v.economy.gold = gold;
            v.economy.gold_per_turn.total = 40;
            v.economy.bankruptcy = None;
            for p in &mut v.players {
                p.army = p.army.max(40);
            }
            for st in &mut v.standings {
                st.vp = if st.team == TeamId(2) { st.target } else { 1 };
            }
            v
        };
        // Equal or close treasuries (`max_gold > my_gold / 2` or gap < 2*MIN_GIFT): neither emits.
        // Strictly richer donor with `max_gold <= my_gold / 2`: only the richer side emits.
        for &(g0, g1) in &[
            (300, 300),
            (300, 290),
            (290, 300),
            (300, 200),
            (200, 300),
            (300, 150),
            (150, 300),
        ] {
            s.players[0].gold = g0;
            s.players[1].gold = g1;
            let v0 = make_view(&s, PlayerId(0), g0);
            let v1 = make_view(&s, PlayerId(1), g1);
            let mut p0 = planner(&v0);
            p0.difficulty = legatum_core::AiDifficulty::Normal;
            let mut p1 = planner(&v1);
            p1.difficulty = legatum_core::AiDifficulty::Normal;
            let o0 = p0.plan_coalition_gift(&[]);
            let o1 = p1.plan_coalition_gift(&[]);
            assert!(
                !(o0.is_some() && o1.is_some()),
                "same-turn opposing ordinary coalition gifts must be impossible for ({g0}, {g1}): o0={o0:?}, o1={o1:?}"
            );
            if g0 > g1 && g1 <= g0 / 2 {
                assert!(matches!(
                    o0,
                    Some(Order::GiveGold {
                        to: PlayerId(1),
                        ..
                    })
                ));
                assert!(o1.is_none());
            } else if g1 > g0 && g0 <= g1 / 2 {
                assert!(o0.is_none());
                assert!(matches!(
                    o1,
                    Some(Order::GiveGold {
                        to: PlayerId(0),
                        ..
                    })
                ));
            } else {
                assert!(
                    o0.is_none() && o1.is_none(),
                    "expected no gifts when partner_gold > my_gold / 2 for ({g0}, {g1})"
                );
            }
        }

        // 2. Two-player-team case: Team 0 = (P0, P1), Team 1 = (P2, P3), Team 2 = leader P4.
        let mut setup = legatum_core::GameSetup::all_ai(5);
        setup.deals = true;
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(0);
        setup.players[2].team = TeamId(1);
        setup.players[3].team = TeamId(1);
        setup.players[4].team = TeamId(2);
        let mut s2 = legatum_core::new_game(&setup);
        s2.turn = GIFT_EVERY_TURNS * 4;
        // Put visible frontline Spearmen for Team 0 (P0) and Team 1 (P2) near leader P4's city.
        let leader_pos = s2
            .cities
            .values()
            .find(|c| c.owner == PlayerId(4))
            .unwrap()
            .pos;
        let spot0 = leader_pos
            .neighbors()
            .into_iter()
            .find(|h| s2.map.get(*h).is_some())
            .unwrap();
        let spot1 = leader_pos
            .neighbors()
            .into_iter()
            .find(|h| *h != spot0 && s2.map.get(*h).is_some())
            .unwrap();
        spawn_unit(&mut s2, PlayerId(0), UnitKind::Spearman, spot0);
        spawn_unit(&mut s2, PlayerId(2), UnitKind::Spearman, spot1);
        visibility::reveal_all_to_team(&mut s2, PlayerId(0));
        visibility::reveal_all_to_team(&mut s2, PlayerId(2));
        if let Some(d) = s2.diplomacy.as_mut() {
            d.contacts = Some(
                [
                    (TeamId(0), TeamId(1)),
                    (TeamId(0), TeamId(2)),
                    (TeamId(1), TeamId(2)),
                ]
                .into_iter()
                .collect(),
            );
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                    r.state = RelationState::War;
                    r.effective_turn = 1;
                }
            }
        }
        // Interleaved treasuries: Team 0 = (250, 100), Team 1 = (240, 100).
        // P0 (250) > P3 (100) and P2 (240) > P1 (100), yet comparing against partner_max_gold
        // (240 vs 250) guarantees zero opposing gifts on the same turn!
        for &(g0, g1, g2, g3) in &[
            (250, 100, 240, 100),
            (300, 100, 150, 120),
            (150, 120, 300, 100),
        ] {
            s2.players[0].gold = g0;
            s2.players[1].gold = g1;
            s2.players[2].gold = g2;
            s2.players[3].gold = g3;
            let gifts: Vec<(TeamId, Option<Order>)> =
                [PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3)]
                    .into_iter()
                    .map(|pid| {
                        let v = make_view(&s2, pid, s2.players[pid.0 as usize].gold);
                        let mut p = planner(&v);
                        p.difficulty = legatum_core::AiDifficulty::Normal;
                        (v.team, p.plan_coalition_gift(&[]))
                    })
                    .collect();
            let t0_gave = gifts.iter().any(|(t, o)| *t == TeamId(0) && o.is_some());
            let t1_gave = gifts.iter().any(|(t, o)| *t == TeamId(1) && o.is_some());
            assert!(
                !(t0_gave && t1_gave),
                "2-player teams must never emit opposing ordinary gifts on same turn for ({g0},{g1}) vs ({g2},{g3}): {gifts:?}"
            );
            if g0 == 300 && g2 == 150 {
                // P0 (300g >= 2 * 150g) gifts Team 1's poorer living seat (P3 at 120g).
                assert!(
                    matches!(
                        gifts[0].1,
                        Some(Order::GiveGold {
                            to: PlayerId(3),
                            ..
                        })
                    ),
                    "expected P0 to gift poorer teammate P3, got {:?}",
                    gifts[0].1
                );
                assert!(gifts[1].1.is_none());
                assert!(!t1_gave);
            }
        }
    }

    #[test]
    fn coalition_gift_caps_at_half_the_public_gold_gap() {
        let mut s = three_player_state(false);
        s.turn = GIFT_EVERY_TURNS * 4;
        // Put a visible frontline Spearman for Team 1 near leader Team 2's city (24, 15),
        // observed by a P0 Scout so Team 1 has visible frontline pressure.
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(21, 15),
        );
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(22, 15),
        );
        visibility::update_explored(&mut s);
        visibility::reveal_all_to_team(&mut s, PlayerId(0));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 1;
            }
        }
        let check = |s: &mut GameState, donor: i32, recipient: i32| -> Option<Order> {
            s.players[0].gold = donor;
            s.players[1].gold = recipient;
            let mut v = player_view(s, PlayerId(0));
            v.economy.gold = donor;
            v.economy.gold_per_turn.total = 40;
            v.economy.bankruptcy = None;
            v.players[1].army = 40;
            for st in &mut v.standings {
                st.vp = if st.team == TeamId(2) { st.target } else { 1 };
            }
            let mut p = planner(&v);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_coalition_gift(&[])
        };
        // Relative-need cap (`max_gold <= my_gold / 2`): donor 500g / recipient 250g qualifies.
        assert_eq!(
            check(&mut s, 500, 250),
            Some(Order::GiveGold {
                to: PlayerId(1),
                amount: 50
            }),
            "donor 500g / recipient 250g (exact half) must receive base_amount (50g)"
        );
        // Recipient above half of donor's start-of-turn Gold (`251 > 250`, `450 > 250`): skipped.
        assert_eq!(check(&mut s, 500, 251), None);
        assert_eq!(check(&mut s, 500, 450), None);
        // Small-treasury half-gap cap: donor 200g / recipient 100g -> base 20g <= gap/2 (50g).
        let o_small = check(&mut s, 200, 100);
        match o_small {
            Some(Order::GiveGold {
                to: PlayerId(1),
                amount,
            }) => {
                assert!(
                    (MIN_GIFT..=50).contains(&amount),
                    "donor 200g / recipient 100g must cap within [MIN_GIFT, 50], got {amount}"
                );
            }
            other => panic!("expected GiveGold for 200g vs 100g, got {other:?}"),
        }
        // Donor 30g / recipient 15g -> gap 15g -> half-gap 7g < MIN_GIFT -> None.
        assert_eq!(check(&mut s, 30, 15), None);
    }

    #[test]
    fn coalition_gift_skips_partner_with_active_gift_mission_preventing_refund() {
        // B (Team 1, India) has its Medieval Gift(100) mission active (chapter 2, route 1, in a
        // town that is not its capital) and gifts A (Team 0) 50g on turn 4. On
        // turn 5 (GIFT_EVERY_TURNS), A is richer than B and both fight leader Team 2, yet A must
        // NOT send an ordinary coalition gift back to B while B's Deed::Gift mission is active!
        let mut s = three_player_state(false);
        s.turn = GIFT_EVERY_TURNS - 1;
        s.world_age = 4;
        s.players[1].faction = Faction::India;
        s.players[0].gold = 400;
        s.players[1].gold = 250;
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(2)) || r.between(TeamId(1), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 1;
            }
        }
        // Start India's Deed::Gift(100) mission in B's second city.
        let settler = spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Settler,
            Hex::from_offset(18, 6),
        );
        let b_city = rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        let gift_slot = legatum_core::missions::Slot::new(2, 1).unwrap();
        assert!(
            gift_slot
                .mission(Faction::India)
                .deeds
                .iter()
                .any(|d| matches!(d, legatum_core::missions::Deed::Gift(_))),
            "expected India's 2-1 to contain Deed::Gift"
        );
        let mut begin_orders = std::collections::BTreeMap::new();
        begin_orders.insert(
            PlayerId(1),
            vec![
                Order::PursueMission {
                    target: None,
                    chapter: 2,
                    route: 1,
                    city: Some(b_city),
                },
                Order::GiveGold {
                    to: PlayerId(0),
                    amount: 50,
                },
            ],
        );
        let (mut s_t5, _) = legatum_core::resolve_turn(&s, &begin_orders);
        assert_eq!(s_t5.turn, GIFT_EVERY_TURNS);
        // Ensure A is clearly richer than B on Turn 5, B has an active army on the mobilization
        // window against leader Team 2, and B's Deed::Gift mission is still active.
        s_t5.players[0].gold = 500;
        s_t5.players[1].gold = 150;
        let mut v_t5 = player_view(&s_t5, PlayerId(0));
        v_t5.economy.gold = 500;
        v_t5.economy.gold_per_turn.total = 40;
        v_t5.economy.bankruptcy = None;
        v_t5.players[1].army = 40;
        for st in &mut v_t5.standings {
            st.vp = if st.team == TeamId(2) { st.target } else { 1 };
        }
        assert!(
            crate::missions::team_has_active_gift_mission(&v_t5, TeamId(1)),
            "PlayerView::missions must publicly expose B's active Deed::Gift mission"
        );
        let mut p_t5 = planner(&v_t5);
        p_t5.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_t5.plan_coalition_gift(&[]),
            None,
            "A must not send an ordinary coalition gift back to B while B's Deed::Gift mission is active"
        );

        // Once B's Deed::Gift mission finishes (Status::Scored), A can resume coalition aid to B.
        for m in &mut v_t5.missions {
            if m.player == PlayerId(1) {
                m.status = legatum_core::missions::Status::Scored;
            }
        }
        let mut p_done = planner(&v_t5);
        p_done.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_done.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "once B's Deed::Gift mission is Scored, ordinary coalition aid may resume"
        );
    }

    #[test]
    fn mission_gift_ranks_recipients_without_ever_filtering_out_lone_rival() {
        // 6-player deals game: P0 (Egypt, Team 0) has an active Deed::Gift(200) mission.
        // Rivals:
        //   Team 1: Ally (army 80)
        //   Team 2: Neutral (army 80)
        //   Team 3: Recent-peace (Peace, version 2, effective_turn = turn - 5, army 20)
        //   Team 4: Strict VP leader (army 15)
        //   Team 5: Active VictoryHold holder (weakest army 10)
        let mut setup = legatum_core::GameSetup::all_ai(6);
        setup.deals = true;
        setup.players[0].faction = Faction::Egypt;
        let mut s = legatum_core::new_game(&setup);
        s.turn = 40;
        s.world_age = 2;
        if let Some(d) = s.diplomacy.as_mut() {
            let mut contacts = std::collections::BTreeSet::new();
            for t in 1..6 {
                contacts.insert((TeamId(0), TeamId(t)));
            }
            d.contacts = Some(contacts);
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(1)) {
                    r.state = RelationState::Alliance;
                    r.version = 1;
                    r.effective_turn = 10;
                } else if r.between(TeamId(0), TeamId(3)) {
                    r.state = RelationState::Peace;
                    r.version = 2;
                    r.effective_turn = 35;
                    r.declarers.clear();
                }
            }
        }
        let mut v = player_view(&s, PlayerId(0));
        v.economy.gold = 400;
        v.economy.gold_per_turn.total = 40;
        v.economy.bankruptcy = None;
        for p in &mut v.players {
            p.gold = 200;
            p.army = match p.team {
                TeamId(1) => 80,
                TeamId(2) => 80,
                TeamId(3) => 20,
                TeamId(4) => 15,
                TeamId(5) => 10,
                _ => 100,
            };
        }
        for st in &mut v.standings {
            st.target = 10;
            st.vp = match st.team {
                TeamId(4) => 8,
                _ => 2,
            };
        }
        // Attach P0's active Egypt 4-1 Deed::Gift(200) mission view (have=0, need=200).
        let gift_slot = legatum_core::missions::Slot::new(4, 1).unwrap();
        let deeds = gift_slot
            .mission(Faction::Egypt)
            .deeds
            .iter()
            .map(|d| match d {
                legatum_core::missions::Deed::Gift(n) => legatum_core::missions::DeedProgress {
                    have: 0,
                    need: *n,
                    done: false,
                    now: None,
                    saved: None,
                    total: None,
                },
                _ => legatum_core::missions::DeedProgress {
                    have: 1,
                    need: 1,
                    done: true,
                    now: None,
                    saved: None,
                    total: None,
                },
            })
            .collect();
        v.missions.push(legatum_core::missions::MissionView {
            player: PlayerId(0),
            chapter: 4,
            route: 1,
            status: legatum_core::missions::Status::Active,
            blocker: None,
            city: v
                .cities
                .iter()
                .find(|c| c.owner == PlayerId(0))
                .map(|c| c.id),
            city_name: None,
            since: Some(39),
            prize_given: false,
            muster: None,
            prize_use: None,
            demand: None,
            targets: Vec::new(),
            travellers: Default::default(),
            gifts_back: Default::default(),
            deeds,
            stand_in: None,
            next: None,
            cities: Vec::new(),
        });

        let pick = |view: &PlayerView, mem_target: Option<(u8, TeamId)>| -> Option<PlayerId> {
            let mut p = planner(view);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.campaigns.plan.mission_gift_target = mem_target;
            match p.plan_coalition_gift(&[]) {
                Some(Order::GiveGold { to, .. }) => Some(to),
                _ => None,
            }
        };

        // Mark Team 5 with a VictoryHold so Team 4 is pact target / near-leader and Team 5 is holder.
        // First, with Team 4 as strict VP leader (8 VP) and Team 5 also at 8 VP + VictoryHold:
        // Actually test strict VP leader cleanly first (only Teams 1..=4 met; Team 4 is strict leader).
        v.diplomacy.met.retain(|&t| t != TeamId(5));

        // 1. Teams 1..=4 met: prefers Ally (Team 1) on equal army over Neutral (Team 2), and
        //    over weaker Recent-peace (Team 3) and strict VP leader (Team 4).
        assert_eq!(
            pick(&v, None),
            Some(PlayerId(1)),
            "prefers Ally on tie and over recent-peace/leader"
        );

        // Every difficulty pays for its own mission. Easy once left gifts to Normal, and none of
        // its gift missions was ever finished.
        for difficulty in [
            legatum_core::AiDifficulty::VeryEasy,
            legatum_core::AiDifficulty::Easy,
        ] {
            let mut p = planner(&v);
            p.difficulty = difficulty;
            assert!(
                matches!(p.plan_coalition_gift(&[]), Some(Order::GiveGold { .. })),
                "{difficulty:?} pays for its mission"
            );
        }

        // 1a. When Neutral (Team 2) is strictly weaker than Ally (Team 1), prefers weaker
        //     harmless Neutral so 100-560g mission gifts do not fund a strong contender Ally.
        let mut v_weak_neutral = v.clone();
        for p in &mut v_weak_neutral.players {
            if p.team == TeamId(1) {
                p.army = 150;
            }
        }
        assert_eq!(
            pick(&v_weak_neutral, None),
            Some(PlayerId(2)),
            "prefers weaker harmless Neutral over much stronger Ally"
        );

        // 1b. If we already started gifting Neutral Team 2 toward this mission, stay with Team 2!
        assert_eq!(
            pick(&v, Some((gift_slot.key(), TeamId(2)))),
            Some(PlayerId(2)),
            "prefers staying with team we already started gifting toward this mission"
        );

        // 2. Without Ally (Team 1 unmet): prefers Neutral (Team 2) over Recent-peace & strict VP leader.
        v.diplomacy.met.retain(|&t| t != TeamId(1));
        assert_eq!(
            pick(&v, None),
            Some(PlayerId(2)),
            "prefers Neutral over Recent-peace & strict VP leader"
        );

        // 3. Without Neutral (Team 2 unmet): prefers Recent-peace (Team 3) over strict VP leader (Team 4).
        v.diplomacy.met.retain(|&t| t != TeamId(2));
        assert_eq!(
            pick(&v, None),
            Some(PlayerId(3)),
            "prefers Recent-peace over strict VP leader"
        );

        // 4. Lone Recent-peace (ONLY Team 3 met): STILL emits GiveGold so mission completes!
        let mut v_lone_recent = v.clone();
        v_lone_recent.diplomacy.met = vec![TeamId(3)];
        assert_eq!(
            pick(&v_lone_recent, None),
            Some(PlayerId(3)),
            "lone Recent-peace rival must remain eligible so Deed::Gift never blocks"
        );

        // 5. Strict VP leader (Team 4) vs active VictoryHold holder (Team 5, weaker army 10):
        //    Team 5 holds victory -> ranked strictly AFTER Team 4!
        v.diplomacy.met = vec![TeamId(4), TeamId(5)];
        for st in &mut v.standings {
            if st.team == TeamId(5) {
                st.vp = 10;
                st.victory_hold = Some(legatum_core::view::VictoryHold {
                    turns_held: 2,
                    turns_needed: 5,
                });
            }
        }
        // Make Team 4 pact.target as well to test subtier 1 (pact target) < subtier 2 (VictoryHold).
        v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(4),
            members: vec![TeamId(0)],
            launched: None,
            strength: 100,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            join_blocked: None,
            neighbour: false,
            parts: Vec::new(),
        });
        assert_eq!(
            pick(&v, None),
            Some(PlayerId(4)),
            "prefers non-holder pact target over active VictoryHold holder"
        );

        // 6. Lone VictoryHold holder (ONLY Team 5 met): STILL emits GiveGold so mission completes!
        v.diplomacy.met = vec![TeamId(5)];
        assert_eq!(
            pick(&v, None),
            Some(PlayerId(5)),
            "lone VictoryHold holder must remain eligible so Deed::Gift never blocks"
        );
    }

    #[test]
    fn mission_gift_prefers_poorer_recipients_switches_cleanly_and_blocks_shirkers() {
        let attach_mission =
            |v: &mut PlayerView, player: PlayerId, faction: Faction, ch: u8, rt: u8| {
                let slot = legatum_core::missions::Slot::new(ch, rt).unwrap();
                let deeds = slot
                    .mission(faction)
                    .deeds
                    .iter()
                    .map(|d| match d {
                        legatum_core::missions::Deed::Gift(n)
                        | legatum_core::missions::Deed::Subsidy(n) => {
                            legatum_core::missions::DeedProgress {
                                have: 0,
                                need: *n,
                                done: false,
                                now: None,
                                saved: None,
                                total: None,
                            }
                        }
                        _ => legatum_core::missions::DeedProgress {
                            have: 1,
                            need: 1,
                            done: true,
                            now: None,
                            saved: None,
                            total: None,
                        },
                    })
                    .collect();
                v.missions.push(legatum_core::missions::MissionView {
                    player,
                    chapter: ch,
                    route: rt,
                    status: legatum_core::missions::Status::Active,
                    blocker: None,
                    city: v.cities.iter().find(|c| c.owner == player).map(|c| c.id),
                    city_name: None,
                    since: Some(39),
                    prize_given: false,
                    muster: None,
                    prize_use: None,
                    demand: None,
                    targets: Vec::new(),
                    travellers: Default::default(),
                    gifts_back: Default::default(),
                    deeds,
                    stand_in: None,
                    next: None,
                    cities: Vec::new(),
                });
                slot.key()
            };

        let pick = |view: &PlayerView, mem_target: Option<(u8, TeamId)>| -> Option<PlayerId> {
            let mut p = planner(view);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.campaigns.plan.mission_gift_target = mem_target;
            match p.plan_coalition_gift(&[]) {
                Some(Order::GiveGold { to, .. }) => Some(to),
                _ => None,
            }
        };

        // Base 6-player deals state: P0 (Egypt, Team 0) allied with Team 1, peaceful with Teams 2..5.
        let mut setup = legatum_core::GameSetup::all_ai(44);
        setup.deals = true;
        setup.players[0].faction = Faction::Egypt;
        setup.players[1].faction = Faction::Germany;
        setup.players[2].faction = Faction::India;
        setup.players[3].faction = Faction::Rome;
        setup.players[4].faction = Faction::Sparta;
        setup.players[5].faction = Faction::Athens;
        let mut s = legatum_core::new_game(&setup);
        s.turn = 40;
        s.world_age = 2;
        if let Some(d) = s.diplomacy.as_mut() {
            let mut contacts = std::collections::BTreeSet::new();
            for t in 1..6 {
                contacts.insert((TeamId(0), TeamId(t)));
            }
            d.contacts = Some(contacts);
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(1)) {
                    r.state = RelationState::Alliance;
                    r.version = 1;
                    r.effective_turn = 10;
                }
            }
        }
        let mut base = player_view(&s, PlayerId(0));
        base.economy.gold = 384;
        base.economy.gold_per_turn.total = 40;
        base.economy.bankruptcy = None;
        for st in &mut base.standings {
            st.target = 10;
            st.vp = 2;
        }
        for p in &mut base.players {
            p.army = 100;
            p.gold = 200;
        }
        let slot_key = attach_mission(&mut base, PlayerId(0), Faction::Egypt, 4, 1);

        // 1. Poor ally (280g, army 90) vs rich weak rival (1317g, army 40): ally gets it
        //    (catches dropping `wealth`).
        let mut v1 = base.clone();
        v1.diplomacy.met = vec![TeamId(1), TeamId(2)];
        v1.players[1].gold = 280;
        v1.players[1].army = 90;
        v1.players[2].gold = 1317;
        v1.players[2].army = 40;
        assert_eq!(
            pick(&v1, None),
            Some(PlayerId(1)),
            "poor ally must beat richer weaker rival"
        );

        // 2. Second payment: stays with the ally (580g) even though the first payment made it
        //    richer than us (200g), because it is still poorer than the rich rival (1317g)
        //    (catches sorting wealth by yes/no boolean instead of by amount).
        let mut v2 = v1.clone();
        v2.economy.gold = 200;
        v2.players[1].gold = 580;
        assert_eq!(
            pick(&v2, Some((slot_key, TeamId(1)))),
            Some(PlayerId(1)),
            "second payment must stay with ally (580g) over much richer rival (1317g)"
        );

        // 3. First recipient is richer (800g > our 400g), a poorer rival (150g) is available:
        //    switches recipient, AND core `resolve_turn` preserves total Deed::Gift progress
        //    across recipients (catches restoring unconditional `started_gifting` top tier).
        let mut v3 = base.clone();
        v3.economy.gold = 400;
        v3.diplomacy.met = vec![TeamId(1), TeamId(2)];
        v3.players[1].gold = 800;
        v3.players[1].army = 50;
        v3.players[2].gold = 150;
        v3.players[2].army = 90;
        assert_eq!(
            pick(&v3, Some((slot_key, TeamId(1)))),
            Some(PlayerId(2)),
            "must switch away from richer started_gifting recipient when a poorer rival exists"
        );
        // Live `resolve_turn` proof: India 2-1 Deed::Gift(100) sends 50g to P1 on turn T,
        // then P1 becomes rich (900g) and P0 sends the remaining 50g to poorer P2 on T+1 -> Scored!
        let mut s_live = peaceful_deals_game(3);
        s_live.world_age = 4;
        s_live.players[0].faction = Faction::India;
        s_live.players[1].faction = Faction::Rome;
        s_live.players[2].faction = Faction::Egypt;
        s_live.players[0].gold = 300;
        s_live.players[1].gold = 50;
        s_live.players[2].gold = 150;
        let p0_settler = spawn_unit(
            &mut s_live,
            PlayerId(0),
            UnitKind::Settler,
            Hex::from_offset(10, 6),
        );
        let p0_city = rules::cities::found_city(&mut s_live, p0_settler, &mut vec![]).unwrap();
        let india_slot = legatum_core::missions::Slot::new(2, 1).unwrap();
        assert!(
            india_slot
                .mission(Faction::India)
                .deeds
                .iter()
                .any(|d| matches!(d, legatum_core::missions::Deed::Gift(100))),
            "expected India 2-1 to have Deed::Gift(100)"
        );
        let mut t1_orders = std::collections::BTreeMap::new();
        t1_orders.insert(
            PlayerId(0),
            vec![
                Order::PursueMission {
                    target: None,
                    chapter: 2,
                    route: 1,
                    city: Some(p0_city),
                },
                Order::GiveGold {
                    to: PlayerId(1),
                    amount: 50,
                },
            ],
        );
        let (mut s_mid, _) = rules::resolve_turn(&s_live, &t1_orders);
        // Now P1 becomes richer than P0 while P2 stays poorer.
        s_mid.players[0].gold = 300;
        s_mid.players[1].gold = 900;
        s_mid.players[2].gold = 100;
        let mut v_mid = player_view(&s_mid, PlayerId(0));
        v_mid.economy.gold = 300;
        v_mid.economy.gold_per_turn.total = 40;
        v_mid.economy.bankruptcy = None;
        for p in &mut v_mid.players {
            p.army = 50;
        }
        let mut p_mid = Planner::new(
            &v_mid,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_mid.difficulty = legatum_core::AiDifficulty::Normal;
        p_mid.campaigns.plan.mission_gift_target = Some((india_slot.key(), TeamId(1)));
        let second_gift = p_mid
            .plan_coalition_gift(&[])
            .expect("must switch to poorer P2 to finish Gift(100)");
        assert_eq!(
            second_gift,
            Order::GiveGold {
                to: PlayerId(2),
                amount: 50,
            }
        );
        let mut t2_orders = std::collections::BTreeMap::new();
        t2_orders.insert(PlayerId(0), vec![second_gift]);
        let (s_done, _) = rules::resolve_turn(&s_mid, &t2_orders);
        let v_done = player_view(&s_done, PlayerId(0));
        let m_done = v_done
            .missions
            .iter()
            .find(|m| m.player == PlayerId(0) && m.chapter == 2 && m.route == 1)
            .expect("India 2-1 mission view");
        let gift_deed = india_slot
            .mission(Faction::India)
            .deeds
            .iter()
            .zip(&m_done.deeds)
            .find(|(d, _)| matches!(d, legatum_core::missions::Deed::Gift(_)))
            .map(|(_, prog)| prog)
            .expect("India 2-1 Deed::Gift progress");
        assert!(
            gift_deed.done && gift_deed.have == 100 && gift_deed.need == 100,
            "switching recipient must preserve Deed::Gift progress in resolve_turn: {gift_deed:?}"
        );

        // 4. One qualifying rival, very rich (5000g vs our 384g): still paid
        //    (catches filtering on wealth).
        let mut v4 = base.clone();
        v4.diplomacy.met = vec![TeamId(2)];
        v4.players[2].gold = 5000;
        assert_eq!(
            pick(&v4, None),
            Some(PlayerId(2)),
            "sole very rich rival must still be paid so missions never stall"
        );

        // 5. Two empires with Gift missions: no swap — poorer Team 1 (100g) has active Deed::Gift
        //    (`subtier = 1`), richer Team 2 (900g) has none (`subtier = 0`) -> Team 2 wins
        //    (catches putting `wealth` before `subtier`).
        let mut v5 = base.clone();
        v5.diplomacy.met = vec![TeamId(1), TeamId(2)];
        v5.players[1].faction = Faction::India;
        v5.players[1].gold = 100;
        v5.players[1].army = 40;
        v5.players[2].gold = 900;
        v5.players[2].army = 90;
        attach_mission(&mut v5, PlayerId(1), Faction::India, 2, 1);
        assert!(crate::missions::team_has_active_gift_mission(
            &v5,
            TeamId(1)
        ));
        assert_eq!(
            pick(&v5, None),
            Some(PlayerId(2)),
            "subtier (avoiding mutual Deed::Gift swap) must outrank wealth"
        );

        // 6. Subsidy: only a qualifying rival (at War with a third empire we are at Peace with),
        //    poorest first (catches skipping `subsidized`).
        let mut s_sub = s.clone();
        if let Some(d) = s_sub.diplomacy.as_mut() {
            for r in &mut d.relations {
                if r.between(TeamId(2), TeamId(4)) || r.between(TeamId(3), TeamId(4)) {
                    r.state = RelationState::War;
                    r.effective_turn = 20;
                }
            }
        }
        let mut v6 = player_view(&s_sub, PlayerId(0));
        v6.players[0].faction = Faction::Byzantium;
        v6.economy.gold = 384;
        v6.economy.gold_per_turn.total = 40;
        v6.economy.bankruptcy = None;
        v6.diplomacy.met = vec![TeamId(1), TeamId(2), TeamId(3), TeamId(4)];
        for st in &mut v6.standings {
            st.target = 10;
            st.vp = 2;
        }
        for p in &mut v6.players {
            p.army = 80;
        }
        v6.players[1].gold = 50; // peaceful -> NOT subsidized
        v6.players[2].gold = 600; // subsidized, richer than us
        v6.players[3].gold = 200; // subsidized, poorer than us
        v6.players[4].gold = 900;
        attach_mission(&mut v6, PlayerId(0), Faction::Byzantium, 1, 2);
        let mut p6 = Planner::new(
            &v6,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p6.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p6.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(3),
                    ..
                })
            ),
            "Subsidy must pick poorest qualifying subsidized rival (Team 3), skipping peaceful Team 1 and richer Team 2"
        );

        // 7. Holder, coalition target (`pact.target`), and strict VP leader stay last even when
        //    much poorer (50g) than a rich harmless neutral (1500g) (catches `wealth` before `tier`).
        for case in ["strict_leader", "pact_target", "victory_hold"] {
            let mut v7 = base.clone();
            v7.diplomacy.met = vec![TeamId(2), TeamId(4)];
            v7.players[2].gold = 1500;
            v7.players[2].army = 80;
            v7.players[4].gold = 50;
            v7.players[4].army = 40;
            match case {
                "strict_leader" => {
                    v7.standings
                        .iter_mut()
                        .find(|st| st.team == TeamId(4))
                        .unwrap()
                        .vp = 8;
                }
                "pact_target" => {
                    v7.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
                        betrayal_through: None,
                        target: TeamId(4),
                        members: vec![TeamId(0)],
                        launched: None,
                        strength: 100,
                        target_strength: 100,
                        launch_percent: 100,
                        conquest: None,
                        join_blocked: None,
                        neighbour: false,
                        parts: Vec::new(),
                    });
                }
                "victory_hold" => {
                    let st = v7
                        .standings
                        .iter_mut()
                        .find(|st| st.team == TeamId(4))
                        .unwrap();
                    st.vp = 10;
                    st.victory_hold = Some(legatum_core::view::VictoryHold {
                        turns_held: 2,
                        turns_needed: 5,
                    });
                }
                _ => unreachable!(),
            }
            assert_eq!(
                pick(&v7, None),
                Some(PlayerId(2)),
                "{case}: tier must outrank wealth so leader/pact/holder stay last"
            );
        }

        // 8. Mixed team where one player uses no Gold (Inca): reads only the Gold-using teammate's
        //    treasury (catches reading the wrong player's Gold).
        let mut v8 = base.clone();
        v8.diplomacy.met = vec![TeamId(1), TeamId(2)];
        // Team 1 = P1 (Inca, 0g) + P3 (Rome, 1000g). Team 2 = P2 (India, 200g).
        v8.players[1].faction = Faction::Inca;
        v8.players[1].gold = 0;
        v8.players[1].army = 40;
        v8.players[3].team = TeamId(1);
        v8.players[3].faction = Faction::Rome;
        v8.players[3].gold = 1000;
        v8.players[3].army = 40;
        v8.players[2].gold = 200;
        v8.players[2].army = 80;
        assert_eq!(
            pick(&v8, None),
            Some(PlayerId(2)),
            "Inca's 0g must not hide Gold teammate Rome's 1000g"
        );
        // Reversed: Inca has bogus 9999g while Rome has 100g -> Team 1 is poorer (100g) and Rome
        // receives GiveGold, never Inca.
        v8.players[1].gold = 9999;
        v8.players[3].gold = 100;
        v8.players[2].gold = 500;
        assert_eq!(
            pick(&v8, None),
            Some(PlayerId(3)),
            "Gold teammate Rome (100g) must be chosen and receive GiveGold, ignoring Inca's 9999g"
        );

        // 9. Ordinary coalition aid (no active mission) is unchanged: `max_gold > my_gold / 2`
        //    remains ineligible even when `max_gold <= my_gold` (catches touching ordinary branch).
        let mut s_ord = s.clone();
        s_ord.turn = GIFT_EVERY_TURNS;
        if let Some(d) = s_ord.diplomacy.as_mut() {
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(4)) || r.between(TeamId(1), TeamId(4)) {
                    r.state = RelationState::War;
                    r.effective_turn = 1;
                }
            }
        }
        let target_city_pos = s_ord
            .cities
            .values()
            .find(|c| c.owner == PlayerId(4))
            .map(|c| c.pos)
            .unwrap();
        spawn_unit(&mut s_ord, PlayerId(1), UnitKind::Spearman, target_city_pos);
        visibility::update_explored(&mut s_ord);
        let mut v_ord = player_view(&s_ord, PlayerId(0));
        v_ord.economy.gold = 400;
        v_ord.economy.gold_per_turn.total = 40;
        v_ord.economy.bankruptcy = None;
        v_ord.diplomacy.met = vec![TeamId(1), TeamId(4)];
        v_ord.players[1].gold = 250; // <= 400, but > 400 / 2 = 200 -> ordinary gift must skip
        v_ord.players[1].army = 80;
        v_ord
            .standings
            .iter_mut()
            .find(|st| st.team == TeamId(4))
            .unwrap()
            .vp = 8;
        let mut p_ord = planner(&v_ord);
        p_ord.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_ord.plan_coalition_gift(&[]),
            None,
            "ordinary aid must keep the strict max_gold <= my_gold / 2 cap"
        );

        // 10. Exploit #1/#3 shirker check: an Ally + co-belligerent visibly shirking a shared war
        //     gets neither the effective-army discount nor tier-0 `started_gifting` nor priority
        //     over non-shirking harmless partners, while active fighters, peaceful allies, and a
        //     lone shirker remain unaffected.
        let mut s_shirk = s.clone();
        if let Some(d) = s_shirk.diplomacy.as_mut() {
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(4)) || r.between(TeamId(1), TeamId(4)) {
                    r.state = RelationState::War;
                    r.effective_turn = 10;
                }
            }
        }
        // Clear any Team 1 military units near Team 4 so Team 1 is visibly shirking.
        let t4_pos = s_shirk
            .cities
            .values()
            .find(|c| c.owner == PlayerId(4))
            .map(|c| c.pos)
            .unwrap();
        s_shirk.units.retain(|_, u| u.owner != PlayerId(1));
        visibility::update_explored(&mut s_shirk);
        let mut v_shirk = player_view(&s_shirk, PlayerId(0));
        v_shirk.economy.gold = 384;
        v_shirk.economy.gold_per_turn.total = 40;
        v_shirk.economy.bankruptcy = None;
        v_shirk.diplomacy.met = vec![TeamId(1), TeamId(2), TeamId(4)];
        for st in &mut v_shirk.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(4) { 8 } else { 2 };
        }
        v_shirk.players[0].army = 100;
        v_shirk.players[1].army = 80;
        v_shirk.players[1].gold = 100; // poor shirking ally
        v_shirk.players[2].army = 70;
        v_shirk.players[2].gold = 100; // poor neutral
        let shirk_slot = attach_mission(&mut v_shirk, PlayerId(0), Faction::Egypt, 4, 1);
        assert_eq!(
            pick(&v_shirk, None),
            Some(PlayerId(2)),
            "visibly shirking shared-war Ally/co-belligerent must not jump ahead of non-shirking Neutral"
        );
        assert_eq!(
            pick(&v_shirk, Some((shirk_slot, TeamId(1)))),
            Some(PlayerId(2)),
            "visibly shirking Ally must not keep tier-0 started_gifting ahead of non-shirking Neutral"
        );
        // Even if Neutral is richer than us, visibly shirking shared-vision Ally still ranks after it.
        let mut v_shirk_rich_neutral = v_shirk.clone();
        v_shirk_rich_neutral.players[2].gold = 900;
        assert_eq!(
            pick(&v_shirk_rich_neutral, None),
            Some(PlayerId(2)),
            "visibly shirking shared-vision Ally must rank behind non-shirking harmless Neutral"
        );
        // Control A: when Team 1 sends a non-Scout fighter within 5 hexes of Team 4's city,
        // `visible_frontline_pressure` fires -> gets co-belligerent 50% discount (40 < 70) and wins!
        let mut s_fight = s_shirk.clone();
        spawn_unit(&mut s_fight, PlayerId(1), UnitKind::Spearman, t4_pos);
        visibility::update_explored(&mut s_fight);
        let mut v_fight = player_view(&s_fight, PlayerId(0));
        v_fight.economy.gold = 384;
        v_fight.economy.gold_per_turn.total = 40;
        v_fight.economy.bankruptcy = None;
        v_fight.diplomacy.met = vec![TeamId(1), TeamId(2), TeamId(4)];
        for st in &mut v_fight.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(4) { 8 } else { 2 };
        }
        v_fight.players[0].army = 100;
        v_fight.players[1].army = 80;
        v_fight.players[1].gold = 100;
        v_fight.players[2].army = 70;
        v_fight.players[2].gold = 100;
        attach_mission(&mut v_fight, PlayerId(0), Faction::Egypt, 4, 1);
        assert_eq!(
            pick(&v_fight, None),
            Some(PlayerId(1)),
            "active fighting co-belligerent Ally must regain its 50% discount and beat Neutral"
        );
        // Control B: peaceful Ally (no shared war) STILL gets its 75% discount (60 < 70)!
        let mut v_peace_ally = base.clone();
        v_peace_ally.diplomacy.met = vec![TeamId(1), TeamId(2)];
        v_peace_ally.players[1].army = 80;
        v_peace_ally.players[1].gold = 100;
        v_peace_ally.players[2].army = 70;
        v_peace_ally.players[2].gold = 100;
        assert_eq!(
            pick(&v_peace_ally, None),
            Some(PlayerId(1)),
            "peaceful Ally (no shared war) must keep its 75% discount"
        );
        // Control C: lone shirking Ally STILL gets paid so missions never stall!
        let mut v_lone_shirk = v_shirk.clone();
        v_lone_shirk.diplomacy.met = vec![TeamId(1)];
        assert_eq!(
            pick(&v_lone_shirk, None),
            Some(PlayerId(1)),
            "lone shirking Ally must still receive mission Gold so Deed::Gift never blocks"
        );

        // 11. Non-Ally co-belligerent without a visible front loses both the 50% co-belligerent
        //     discount and tier-0 `started_gifting` priority (catches dropping `!no_visible_front`
        //     from the co-belligerent discount arm).
        let mut s_non_ally = s.clone();
        if let Some(d) = s_non_ally.diplomacy.as_mut() {
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(4)) || r.between(TeamId(2), TeamId(4)) {
                    r.state = RelationState::War;
                    r.effective_turn = 10;
                }
            }
        }
        s_non_ally.units.retain(|_, u| u.owner != PlayerId(2));
        visibility::update_explored(&mut s_non_ally);
        let mut v_non_ally = player_view(&s_non_ally, PlayerId(0));
        v_non_ally.economy.gold = 384;
        v_non_ally.economy.gold_per_turn.total = 40;
        v_non_ally.economy.bankruptcy = None;
        v_non_ally.diplomacy.met = vec![TeamId(2), TeamId(3), TeamId(4)];
        for st in &mut v_non_ally.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(4) { 8 } else { 2 };
        }
        v_non_ally.players[0].army = 100;
        v_non_ally.players[2].army = 80; // non-Ally co-belligerent, no visible front
        v_non_ally.players[2].gold = 100;
        v_non_ally.players[3].army = 70; // peaceful Neutral
        v_non_ally.players[3].gold = 100;
        let non_ally_slot = attach_mission(&mut v_non_ally, PlayerId(0), Faction::Egypt, 4, 1);
        assert_eq!(
            pick(&v_non_ally, None),
            Some(PlayerId(3)),
            "non-Ally co-belligerent without visible front must not get the 50% discount over weaker Neutral"
        );
        assert_eq!(
            pick(&v_non_ally, Some((non_ally_slot, TeamId(2)))),
            Some(PlayerId(3)),
            "non-Ally co-belligerent without visible front must not keep tier-0 started_gifting"
        );
        // Control: once Team 2's Spearman is in P0's live sight near Team 4's city, it regains the 50% discount.
        let mut s_non_ally_vis = s_non_ally.clone();
        spawn_unit(&mut s_non_ally_vis, PlayerId(0), UnitKind::Scout, t4_pos);
        spawn_unit(&mut s_non_ally_vis, PlayerId(2), UnitKind::Spearman, t4_pos);
        visibility::update_explored(&mut s_non_ally_vis);
        let mut v_non_ally_vis = player_view(&s_non_ally_vis, PlayerId(0));
        v_non_ally_vis.economy.gold = 384;
        v_non_ally_vis.economy.gold_per_turn.total = 40;
        v_non_ally_vis.economy.bankruptcy = None;
        v_non_ally_vis.diplomacy.met = vec![TeamId(2), TeamId(3), TeamId(4)];
        for st in &mut v_non_ally_vis.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(4) { 8 } else { 2 };
        }
        v_non_ally_vis.players[0].army = 100;
        v_non_ally_vis.players[2].army = 80;
        v_non_ally_vis.players[2].gold = 100;
        v_non_ally_vis.players[3].army = 70;
        v_non_ally_vis.players[3].gold = 100;
        attach_mission(&mut v_non_ally_vis, PlayerId(0), Faction::Egypt, 4, 1);
        assert_eq!(
            pick(&v_non_ally_vis, None),
            Some(PlayerId(2)),
            "non-Ally co-belligerent with visible front must regain the 50% discount (40 < 70)"
        );

        // 12. Ally sharing TWO wars (Team 4 and Team 5) who actively fights in only ONE (Team 4)
        //     keeps its active-fighter status (catches changing `.any` to `.all` in `fighting_shared`).
        let mut s_two_wars = s_fight.clone();
        if let Some(d) = s_two_wars.diplomacy.as_mut() {
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(5)) || r.between(TeamId(1), TeamId(5)) {
                    r.state = RelationState::War;
                    r.effective_turn = 10;
                }
            }
        }
        visibility::update_explored(&mut s_two_wars);
        let mut v_two_wars = player_view(&s_two_wars, PlayerId(0));
        v_two_wars.economy.gold = 384;
        v_two_wars.economy.gold_per_turn.total = 40;
        v_two_wars.economy.bankruptcy = None;
        v_two_wars.diplomacy.met = vec![TeamId(1), TeamId(2), TeamId(4), TeamId(5)];
        for st in &mut v_two_wars.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(4) { 8 } else { 2 };
        }
        v_two_wars.players[0].army = 100;
        v_two_wars.players[1].army = 80;
        v_two_wars.players[1].gold = 100;
        v_two_wars.players[2].army = 70;
        v_two_wars.players[2].gold = 100;
        attach_mission(&mut v_two_wars, PlayerId(0), Faction::Egypt, 4, 1);
        assert_eq!(
            pick(&v_two_wars, None),
            Some(PlayerId(1)),
            "Ally sharing two wars who fights on one front must keep its active-fighter status"
        );
    }

    #[test]
    fn pillar5_peace_payment_guard_and_mission_gifts_preserve_replies_and_quotes() {
        // Verify Pillar 5 (§5): incoming replies and the full quote frontier (-999..=999 Gold,
        // with/without GPT and strategic goods) remain monotone and invariant to private state
        // (`mission_gift_target`, unseen fogged own units far away, and `plan_coalition_gift`).
        let mut s = war_state(40, true);
        s.players[0].faction = Faction::Egypt;
        let d = s.diplomacy.as_mut().unwrap();
        d.relations[0].declarers = vec![TeamId(0)];
        d.relations[0].effective_turn = s.turn - 2; // fresh war where Fix A blocks offer_terms
        let mut v = player_view(&s, PlayerId(0));
        v.players[0].army = 200; // stronger defender too: both Fix A clauses fire!
        v.players[1].army = 100;
        v.economy.gold = 500;
        v.economy.gold_per_turn.total = 25;
        v.diplomacy.commercial_partners.push(PlayerId(1));

        let enemy = TeamId(1);
        let frontier = |view: &PlayerView, mem_gift: Option<(u8, TeamId)>| {
            let mut quotes = Vec::new();
            let mut replies = Vec::new();
            for gpt in [-4, 0, 4] {
                let mut p = planner(view);
                p.difficulty = legatum_core::AiDifficulty::Normal;
                p.campaigns.plan.mission_gift_target = mem_gift;
                quotes.push((
                    gpt,
                    p.suggest_deal_gold_with_food(enemy, TreatyKind::Peace, gpt, &[], 0, 999, 999),
                ));
                // Check monotonicity across the full -999..=999 lump Gold range in steps + endpoints.
                let mut seen_accept = false;
                for gold in [-999, -300, -165, -100, -20, 0, 20, 100, 300, 999] {
                    let prop = peace_from_enemy_with_gpt(gold, gpt);
                    let score = p.deal_response_score(&prop, enemy, Some(20));
                    let ok = score.is_some_and(|sc| sc >= 0);
                    if seen_accept {
                        assert!(
                            ok,
                            "Peace reply must stay monotone as Gold rises (gpt={gpt}, gold={gold})"
                        );
                    }
                    seen_accept |= ok;
                    replies.push((gpt, gold, score));
                }
            }
            (quotes, replies)
        };

        // Confirm Fix A actually suppresses outgoing offer_terms on this view.
        let mut p_check = planner(&v);
        p_check.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_check.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        // 1. Invariant to private `mission_gift_target` and to running `plan_coalition_gift`.
        let base_frontier = frontier(&v, None);
        assert_eq!(
            frontier(&v, Some((41, TeamId(1)))),
            base_frontier,
            "mission_gift_target must not change any Peace reply or quote"
        );

        // 2. Invariant to hidden own units spawned in fog far from both cities.
        let mut s_hidden = s.clone();
        spawn_unit(
            &mut s_hidden,
            PlayerId(0),
            UnitKind::Knight,
            Hex::from_offset(1, 18), // dist 12 from P0 city (4, 6), dist 23 from P1 city (24, 15)
        );
        visibility::update_explored(&mut s_hidden);
        let mut v_hidden = player_view(&s_hidden, PlayerId(0));
        v_hidden.players[0].army = 200; // keep public army identical
        v_hidden.players[1].army = 100;
        v_hidden.economy.gold = 500;
        v_hidden.economy.gold_per_turn.total = 25;
        v_hidden.diplomacy.commercial_partners.push(PlayerId(1));
        assert_eq!(
            frontier(&v_hidden, None),
            base_frontier,
            "hidden fogged own units must not change any Peace reply or quote (Pillar 5)"
        );

        // 3. Peaceful treaties (Alliance, OpenBorders, Trade with Iron) are also invariant to
        //    private `mission_gift_target` and active Deed::Gift missions.
        let mut s_peace = peaceful_deals_game(3);
        hold(&mut s_peace, PlayerId(1), SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s_peace);
        let mut v_peace = player_view(&s_peace, PlayerId(0));
        v_peace.economy.gold = 500;
        v_peace.economy.gold_per_turn.total = 30;
        let peace_frontier = |view: &PlayerView, mem_gift: Option<(u8, TeamId)>| {
            let mut out = Vec::new();
            for kind in [
                TreatyKind::Alliance,
                TreatyKind::OpenBorders,
                TreatyKind::Trade,
            ] {
                let res = if kind == TreatyKind::Trade {
                    vec![ResourceTerm {
                        resource: SupplyKind::Iron,
                        amount: 10,
                    }]
                } else {
                    Vec::new()
                };
                for gpt in [-2, 0, 2] {
                    let mut p = planner(view);
                    p.difficulty = legatum_core::AiDifficulty::Normal;
                    p.campaigns.plan.mission_gift_target = mem_gift;
                    out.push((
                        kind,
                        gpt,
                        p.suggest_deal_gold_with_food(TeamId(1), kind, gpt, &res, 0, 999, 999),
                    ));
                }
            }
            out
        };
        let p_base = peace_frontier(&v_peace, None);
        assert_eq!(
            peace_frontier(&v_peace, Some((41, TeamId(2)))),
            p_base,
            "Alliance/OpenBorders/Trade quotes must be invariant to mission_gift_target"
        );
    }

    #[test]
    fn open_borders_outgoing_throttle_suppresses_likely_refused_and_retries_slowly() {
        // Three-player geometry where P1's city lies strictly between P0's city (4, 6)
        // and P2's city (22, 6) at War (road = 18 <= BETWEEN_REACH = 20), so `borders_useful(1)`
        // is true while P1 is NOT a threat to P0.
        let build_state = |p1_x: i32, turn: u32| {
            let mut setup = GameSetup::all_ai(44);
            setup.width = 28;
            setup.height = 20;
            setup.players.truncate(3);
            setup.deals = true;
            let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
            for (player, pos) in [
                (0, Hex::from_offset(4, 6)),
                (1, Hex::from_offset(p1_x, 6)),
                (2, Hex::from_offset(22, 6)),
            ] {
                let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
                rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            visibility::update_explored(&mut s);
            visibility::reveal_all_to_team(&mut s, PlayerId(0));
            let teams = s.teams();
            let d = s.diplomacy.as_mut().unwrap();
            d.meet_all(&teams);
            // Put P0 at War with P2 so P1 lies on the road between P0 and its enemy P2.
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(2)) {
                    r.state = RelationState::War;
                    r.effective_turn = 10;
                }
            }
            s.turn = turn;
            s
        };

        let sends_open_borders = |v: &PlayerView, to: TeamId| {
            let mut p = planner(v);
            p.plan_diplomacy();
            p.orders.iter().any(|o| {
                matches!(
                    o,
                    Order::ProposeTreaty {
                        to: t,
                        kind: TreatyKind::OpenBorders,
                        gold: 0,
                        gold_per_turn: 0,
                        ..
                    } if *t == to
                )
            })
        };

        // Pick a non-retry turn and a designated retry turn for TeamId(1).
        let retry_turn = OPEN_BORDERS_SLOW_RETRY_TURNS + 1;
        let non_retry_turn = retry_turn + 1;
        assert_eq!(retry_turn % OPEN_BORDERS_SLOW_RETRY_TURNS, 1);
        assert_ne!(non_retry_turn % OPEN_BORDERS_SLOW_RETRY_TURNS, 1);

        // Baseline control: distant (12 hexes > NEIGHBOUR_HEXES), tied VP, equal army ->
        // NOT likely refused, so outgoing OpenBorders fires immediately on a non-retry turn.
        let s_ok = build_state(16, non_retry_turn);
        let mut v_ok = player_view(&s_ok, PlayerId(0));
        v_ok.players[0].army = 100;
        v_ok.players[1].army = 100;
        let p_ok = planner(&v_ok);
        assert!(p_ok.borders_useful(TeamId(1)));
        assert!(!p_ok.open_borders_likely_refused(TeamId(1)));
        assert!(!p_ok.open_borders_offer_throttled(TeamId(1)));
        assert!(
            sends_open_borders(&v_ok, TeamId(1)),
            "likely-accepted OpenBorders must send on non-retry turns"
        );

        // Criterion 1: Strict VP leader -> suppressed on non-retry turn, fires on retry turn.
        let mut v_leader = v_ok.clone();
        v_leader.standings.iter_mut().for_each(|st| {
            st.target = 10;
            st.vp = if st.team == TeamId(0) { 4 } else { 3 };
        });
        assert!(planner(&v_leader).open_borders_likely_refused(TeamId(1)));
        assert!(planner(&v_leader).open_borders_offer_throttled(TeamId(1)));
        assert!(
            !sends_open_borders(&v_leader, TeamId(1)),
            "strict VP leader must suppress OpenBorders on non-retry turn"
        );
        // Tied VP lead is NOT strict leader -> sends immediately.
        let mut v_tied = v_leader.clone();
        v_tied
            .standings
            .iter_mut()
            .find(|st| st.team == TeamId(2))
            .unwrap()
            .vp = 4;
        assert!(!planner(&v_tied).open_borders_likely_refused(TeamId(1)));
        assert!(
            sends_open_borders(&v_tied, TeamId(1)),
            "tied VP lead must not be throttled"
        );
        // On designated retry turn, strict VP leader retries slowly.
        let mut v_leader_retry = v_leader.clone();
        v_leader_retry.turn = retry_turn;
        assert!(planner(&v_leader_retry).open_borders_likely_refused(TeamId(1)));
        assert!(!planner(&v_leader_retry).open_borders_offer_throttled(TeamId(1)));
        assert!(
            sends_open_borders(&v_leader_retry, TeamId(1)),
            "slow retry must fire on designated retry turn"
        );

        // Criterion 2: Stronger neighbor (<= NEIGHBOUR_HEXES = 10) -> suppressed on non-retry,
        // fires on retry turn. Equal strength or distance > 10 is not throttled.
        let s_near = build_state(12, non_retry_turn); // distance 8 <= 10
        let mut v_strong = player_view(&s_near, PlayerId(0));
        v_strong.players[0].army = 120;
        v_strong.players[1].army = 100;
        assert!(planner(&v_strong).open_borders_likely_refused(TeamId(1)));
        assert!(
            !sends_open_borders(&v_strong, TeamId(1)),
            "stronger neighbor (<= NEIGHBOUR_HEXES) must suppress OpenBorders on non-retry turn"
        );
        let mut v_equal = v_strong.clone();
        v_equal.players[0].army = 100;
        assert!(!planner(&v_equal).open_borders_likely_refused(TeamId(1)));
        assert!(sends_open_borders(&v_equal, TeamId(1)));
        let mut v_strong_far = v_ok.clone(); // distance 12 > 10
        v_strong_far.players[0].army = 200;
        v_strong_far.players[1].army = 100;
        assert!(!planner(&v_strong_far).open_borders_likely_refused(TeamId(1)));
        assert!(sends_open_borders(&v_strong_far, TeamId(1)));
        let mut v_strong_retry = v_strong.clone();
        v_strong_retry.turn = retry_turn;
        assert!(sends_open_borders(&v_strong_retry, TeamId(1)));

        // Criterion 3: Own non-Scout military unit within 5 hexes of other's known city ->
        // suppressed on non-retry turn, fires on retry turn. Scout within 5 or Spearman at 6 ->
        // NOT throttled.
        let mut s_scout = build_state(16, non_retry_turn);
        spawn_unit(
            &mut s_scout,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(13, 6), // distance 3 <= 5
        );
        visibility::update_explored(&mut s_scout);
        let mut v_scout = player_view(&s_scout, PlayerId(0));
        v_scout.players[0].army = 100;
        v_scout.players[1].army = 100;
        assert!(!planner(&v_scout).open_borders_likely_refused(TeamId(1)));
        assert!(
            sends_open_borders(&v_scout, TeamId(1)),
            "Scout within 5 hexes must not trigger likely-refused throttle"
        );

        let mut s_far_spear = build_state(16, non_retry_turn);
        spawn_unit(
            &mut s_far_spear,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(10, 6), // distance 6 > 5
        );
        visibility::update_explored(&mut s_far_spear);
        let mut v_far_spear = player_view(&s_far_spear, PlayerId(0));
        v_far_spear.players[0].army = 100;
        v_far_spear.players[1].army = 100;
        assert!(!planner(&v_far_spear).open_borders_likely_refused(TeamId(1)));
        assert!(sends_open_borders(&v_far_spear, TeamId(1)));

        let mut s_near_spear = build_state(16, non_retry_turn);
        spawn_unit(
            &mut s_near_spear,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(11, 6), // distance 5 <= 5
        );
        visibility::update_explored(&mut s_near_spear);
        let mut v_near_spear = player_view(&s_near_spear, PlayerId(0));
        v_near_spear.players[0].army = 100;
        v_near_spear.players[1].army = 100;
        assert!(planner(&v_near_spear).open_borders_likely_refused(TeamId(1)));
        assert!(
            !sends_open_borders(&v_near_spear, TeamId(1)),
            "non-Scout military unit within 5 hexes of rival city must suppress on non-retry turn"
        );
        let mut v_near_spear_retry = v_near_spear.clone();
        v_near_spear_retry.turn = retry_turn;
        assert!(sends_open_borders(&v_near_spear_retry, TeamId(1)));
    }

    #[test]
    fn open_borders_throttle_exempts_friends_and_abroad_missions() {
        use legatum_core::missions::{Deed, DeedProgress, MissionView, Slot, Status};

        for (label, matcher) in [
            (
                "Deed::Friends",
                (|d: Deed| matches!(d, Deed::Friends(_))) as fn(Deed) -> bool,
            ),
            (
                "Deed::Abroad",
                (|d: Deed| matches!(d, Deed::Abroad { .. })) as fn(Deed) -> bool,
            ),
        ] {
            let (faction, slot) = Faction::ALL
                .into_iter()
                .find_map(|f| {
                    Slot::all()
                        .find(|s| s.mission(f).deeds.iter().copied().any(matcher))
                        .map(|s| (f, s))
                })
                .unwrap_or_else(|| panic!("no mission found for {label}"));

            let mut setup = GameSetup::all_ai(44);
            setup.width = 28;
            setup.height = 20;
            setup.players.truncate(2);
            setup.players[0].faction = faction;
            setup.deals = true;
            let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
            for (player, pos) in [(0, Hex::from_offset(4, 6)), (1, Hex::from_offset(12, 6))] {
                let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
                rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            visibility::update_explored(&mut s);
            visibility::reveal_all_to_team(&mut s, PlayerId(0));
            let teams = s.teams();
            s.diplomacy.as_mut().unwrap().meet_all(&teams);
            // Turn 10 is <= ALLIANCE_ACQUAINTANCE_TURNS (so Alliance cannot shadow OpenBorders)
            // and is a non-retry turn for TeamId(1) (10 % 29 != 1).
            s.turn = 10;

            let mut v = player_view(&s, PlayerId(0));
            v.players[0].army = 150;
            v.players[1].army = 100;
            v.standings.iter_mut().for_each(|st| {
                st.target = 10;
                st.vp = if st.team == TeamId(0) { 6 } else { 2 };
            });

            fn normal_planner(v: &PlayerView, faction: Faction) -> Planner<'_> {
                let mut p = Planner::new(v, Knobs::for_faction(faction), faction, 1);
                p.difficulty = legatum_core::AiDifficulty::Normal;
                p
            }

            // Without the active mission, we are strict leader + stronger neighbor -> throttled.
            assert!(normal_planner(&v, faction).open_borders_likely_refused(TeamId(1)));
            assert!(normal_planner(&v, faction).open_borders_offer_throttled(TeamId(1)));

            // Attach the active unfinished Friends / Abroad mission -> throttle bypassed cleanly.
            v.missions.push(MissionView {
                player: PlayerId(0),
                chapter: slot.chapter,
                route: slot.route,
                status: Status::Active,
                blocker: None,
                city: Some(v.cities[0].id),
                city_name: None,
                since: Some(12),
                prize_given: false,
                prize_use: None,
                muster: None,
                deeds: slot
                    .mission(faction)
                    .deeds
                    .iter()
                    .map(|&d| DeedProgress {
                        have: if matcher(d) { 0 } else { 1 },
                        need: 1,
                        done: !matcher(d),
                        now: None,
                        saved: None,
                        total: None,
                    })
                    .collect(),
                stand_in: None,
                demand: None,
                targets: vec![],
                travellers: Default::default(),
                gifts_back: Default::default(),
                next: None,
                cities: vec![],
            });
            let mut p = normal_planner(&v, faction);
            assert!(
                p.wants_friends(),
                "{label} must activate wants_friends() on Normal"
            );
            assert!(
                p.open_borders_likely_refused(TeamId(1)),
                "{label} still detects likely refusal"
            );
            assert!(
                !p.open_borders_offer_throttled(TeamId(1)),
                "{label} must bypass outgoing OpenBorders throttle"
            );
            p.plan_diplomacy();
            assert!(
                p.orders.iter().any(|o| matches!(
                    o,
                    Order::ProposeTreaty {
                        to: TeamId(1),
                        kind: TreatyKind::OpenBorders,
                        ..
                    }
                )),
                "{label} must still send OpenBorders immediately on a non-retry turn"
            );

            // It pays for the passage while it has no partner, and only then: an empire that
            // gains nothing from ours refuses a free offer.
            v.economy.gold = 200;
            let roadless = v.clone();
            v.diplomacy.commercial_partners = vec![PlayerId(1)];
            let terms = |v: &PlayerView, difficulty| {
                let mut p = normal_planner(v, faction);
                p.difficulty = difficulty;
                p.offer_terms(TeamId(1), TreatyKind::OpenBorders)
            };
            for difficulty in [
                legatum_core::AiDifficulty::VeryEasy,
                legatum_core::AiDifficulty::Easy,
                legatum_core::AiDifficulty::Normal,
            ] {
                assert_eq!(terms(&v, difficulty), (PASSAGE_GOLD, 0), "{label}");
            }
            let mut poor = v.clone();
            poor.economy.gold = PASSAGE_GOLD - 1;
            assert_eq!(terms(&poor, legatum_core::AiDifficulty::Easy), (0, 0));
            // Without a road the order would be refused, so the offer goes out free.
            assert_eq!(terms(&roadless, legatum_core::AiDifficulty::Easy), (0, 0));
            let mut idle = v.clone();
            idle.missions.clear();
            assert_eq!(terms(&idle, legatum_core::AiDifficulty::Easy), (0, 0));
        }
    }

    #[test]
    fn open_borders_throttle_leaves_incoming_answers_and_quotes_untouched() {
        let mut setup = GameSetup::all_ai(44);
        setup.width = 28;
        setup.height = 20;
        setup.players.truncate(3);
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(28, 20, Terrain::Grassland));
        for (player, pos) in [
            (0, Hex::from_offset(4, 6)),
            (1, Hex::from_offset(12, 6)),
            (2, Hex::from_offset(18, 6)),
        ] {
            let settler = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        // Place our own Spearman within 5 hexes of Team 1's city, and make us strict VP leader
        // and stronger neighbor — so ALL THREE `open_borders_likely_refused` branches fire!
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(11, 6),
        );
        visibility::update_explored(&mut s);
        visibility::reveal_all_to_team(&mut s, PlayerId(0));
        let teams = s.teams();
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&teams);
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = 10;
            }
        }
        s.turn = OPEN_BORDERS_SLOW_RETRY_TURNS + 2; // non-retry turn for TeamId(1)
        let pid = push_incoming(&mut s, 901, TeamId(1), TreatyKind::OpenBorders, 0);

        let mut v = player_view(&s, PlayerId(0));
        v.players[0].army = 150;
        v.players[1].army = 100;
        v.standings.iter_mut().for_each(|st| {
            st.target = 10;
            st.vp = if st.team == TeamId(0) { 6 } else { 2 };
        });

        let mut p = planner(&v);
        assert!(p.open_borders_likely_refused(TeamId(1)));
        assert!(p.open_borders_offer_throttled(TeamId(1)));
        // Incoming 0-Gold OpenBorders from harmless useful partner is still accepted cleanly.
        assert_eq!(
            p.open_borders_score_with_veto(TeamId(1)),
            Ok(OPEN_BORDERS_SCORE)
        );
        assert_eq!(
            p.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );
        p.plan_diplomacy();
        assert_eq!(
            response_accept(&p.orders, pid),
            Some(true),
            "incoming OpenBorders answer must remain untouched even when outgoing is throttled: {:?}",
            p.orders
        );
    }

    #[test]
    fn e1_real_threat_threshold_and_offer_terms_block_peace_farming() {
        let enemy = TeamId(1);
        // 1. Lone Spearman at dist 5 vs pop-1 unwalled city (4, 6): pressure_5 = 20 < city_power 24,
        //    pressure_2 = 0. Even though the city is undefended (so `endangered_by` is true!), E1
        //    treats the front as quiet, refuses voluntary Peace payments, and refuses extortion.
        let mut s_bait = war_state(40, false);
        spawn_unit(
            &mut s_bait,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(8, 6),
        );
        spawn_unit(
            &mut s_bait,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(9, 6), // dist 5 from (4, 6)
        );
        visibility::update_explored(&mut s_bait);
        let mut v_bait = player_view(&s_bait, PlayerId(0));
        v_bait.players[0].army = 40;
        v_bait.players[1].army = 100;
        let mut p_bait = planner(&v_bait);
        assert!(
            p_bait.endangered_by(enemy),
            "control: undefended pop-1 city trips broad endangered_by on 1 Spearman"
        );
        assert!(
            p_bait.quiet_war_front(enemy),
            "lone Spearman at dist 5 must remain quiet"
        );
        assert!(!p_bait.credible_incoming_pressure(enemy));
        assert_eq!(p_bait.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        assert_eq!(
            p_bait.deal_response_score(&peace_from_enemy(-20), enemy, Some(20)),
            Some(-100)
        );
        assert_eq!(
            p_bait.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 2. Real force at dist 5 (`pressure_5 = 40 >= city_power 24`) -> active!
        let mut s_force = s_bait.clone();
        spawn_unit(
            &mut s_force,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(8, 5), // dist 5 from (4, 6)
        );
        visibility::update_explored(&mut s_force);
        let mut v_force = player_view(&s_force, PlayerId(0));
        v_force.players[0].army = 40;
        v_force.players[1].army = 100;
        let mut p_force = planner(&v_force);
        assert!(!p_force.quiet_war_front(enemy));
        assert!(p_force.credible_incoming_pressure(enemy));
        assert_eq!(p_force.offer_terms(enemy, TreatyKind::Peace), (100, 0));
        assert_eq!(
            p_force.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: -165,
                affordable: true,
            }
        );

        // 3. Single Spearman at dist 2 (`2 * pressure_2 = 40 >= city_power 24`) -> active!
        let mut s_close = war_state(40, false);
        spawn_unit(
            &mut s_close,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6), // dist 2 from (4, 6)
        );
        visibility::update_explored(&mut s_close);
        let mut v_close = player_view(&s_close, PlayerId(0));
        v_close.players[0].army = 40;
        v_close.players[1].army = 100;
        let p_close = planner(&v_close);
        assert!(!p_close.quiet_war_front(enemy));
        assert!(p_close.credible_incoming_pressure(enemy));
        assert_eq!(p_close.offer_terms(enemy, TreatyKind::Peace), (100, 0));

        // 4. Unreachable force across impassable mountains (`!enemy_reachable`) -> quiet!
        //    Both Spearmen are at distance 5 from (4, 6) (`pressure_5 = 40 >= 24`), so removing
        //    `enemy_reachable` would flip `credible_incoming_pressure` to true.
        let mut s_open = war_state(40, false);
        s_open.players[1].faction = Faction::Rome; // cannot cross mountains
        spawn_unit(
            &mut s_open,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(8, 6),
        );
        spawn_unit(
            &mut s_open,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(9, 6), // dist 5 from (4, 6)
        );
        spawn_unit(
            &mut s_open,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(8, 5), // dist 5 from (4, 6)
        );
        visibility::update_explored(&mut s_open);
        visibility::reveal_all_to_team(&mut s_open, PlayerId(0));
        let mut v_open = player_view(&s_open, PlayerId(0));
        v_open.players[0].army = 40;
        v_open.players[1].army = 100;
        assert!(
            planner(&v_open).credible_incoming_pressure(enemy),
            "control: same two dist-5 Spearmen without mountain wall must be credible"
        );
        let mut s_blocked = s_open.clone();
        for y in 0..20 {
            if let Some(t) = s_blocked.map.get_mut(Hex::from_offset(7, y)) {
                t.terrain = Terrain::Mountains;
            }
        }
        visibility::update_explored(&mut s_blocked);
        visibility::reveal_all_to_team(&mut s_blocked, PlayerId(0));
        let mut v_blocked = player_view(&s_blocked, PlayerId(0));
        v_blocked.players[0].army = 40;
        v_blocked.players[1].army = 100;
        let p_blocked = planner(&v_blocked);
        assert!(
            p_blocked.quiet_war_front(enemy) && !p_blocked.credible_incoming_pressure(enemy),
            "unreachable enemy force behind mountain wall must stay quiet"
        );
        assert_eq!(p_blocked.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        // 5. Normal 3-row Peace-farming table (armies 200 AI vs 100 farmer, undefended city (4, 6)):
        //    (a) bait Spearman at (9, 6) + AI Spearman at (21, 15) seen by farmer city
        //    (b) bait Spearman at (9, 6) only
        //    (c) AI Spearman at (21, 15) only
        //    In all three rows, incoming farmer demands of 20g and 100g must be REFUSED.
        let make_normal_case = |with_bait: bool, with_ai_seen: bool| {
            let mut s = war_state(200, false);
            if with_bait {
                spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(8, 6));
                spawn_unit(
                    &mut s,
                    PlayerId(1),
                    UnitKind::Spearman,
                    Hex::from_offset(9, 6), // dist 5 from (4, 6)
                );
            }
            if with_ai_seen {
                spawn_unit(
                    &mut s,
                    PlayerId(0),
                    UnitKind::Spearman,
                    Hex::from_offset(21, 15), // dist 3 from P1 city (24, 15)
                );
            }
            visibility::update_explored(&mut s);
            visibility::reveal_all_to_team(&mut s, PlayerId(0));
            let mut v = player_view(&s, PlayerId(0));
            v.players[0].army = 200;
            v.players[1].army = 100;
            (s, v)
        };
        for (label, with_bait, with_ai_seen, expect_quiet, expect_losing, expect_offer) in [
            ("bait + AI unit seen", true, true, false, true, (0, 0)),
            ("bait only", true, false, true, true, (0, 0)),
            ("AI unit seen only", false, true, false, false, (-125, 0)),
        ] {
            let (_s, v) = make_normal_case(with_bait, with_ai_seen);
            let mut p = planner(&v);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            assert!(
                !p.credible_incoming_pressure(enemy),
                "{label}: credible_incoming_pressure must be false"
            );
            assert_eq!(p.quiet_war_front(enemy), expect_quiet, "{label}: quiet");
            assert_eq!(p.losing_war(enemy), expect_losing, "{label}: losing");
            assert_eq!(
                p.offer_terms(enemy, TreatyKind::Peace),
                expect_offer,
                "{label}: offer_terms"
            );
            for ask in [20, 100] {
                assert_eq!(
                    p.deal_response_score(&peace_from_enemy(-ask), enemy, Some(20)),
                    Some(-100),
                    "{label}: farmer demand of {ask}g must be refused"
                );
            }
            if expect_losing {
                let quote = p.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500);
                assert!(
                    matches!(quote, DealSuggestion::Accepted { gold, .. } if gold >= 0)
                        || matches!(quote, DealSuggestion::Refused { .. }),
                    "{label}: quote must never pay Gold to farmer (got {quote:?})"
                );
            }
        }

        // 6. Live `resolve_turn` next-turn grace parity: when Turn T had ONLY `ours_seen_by_them`
        //    + lone bait (`front_states = (T, false)` but `credible_pressure_states = (T, false)`),
        //    freshly-arrived Turn T+1 demands (20g and 100g) must STILL be refused.
        for ask in [20, 100] {
            let (s_t50, v_t50) = make_normal_case(true, true);
            let mut brain = crate::ScriptedBrain::with_difficulty(
                v_t50.players[0].faction,
                1,
                PlayerId(0),
                legatum_core::AiDifficulty::Normal,
            );
            let _ = crate::Brain::orders(&mut brain, &v_t50);
            let mut orders = std::collections::BTreeMap::new();
            orders.insert(
                PlayerId(1),
                vec![Order::ProposeTreaty {
                    to: TeamId(0),
                    kind: TreatyKind::Peace,
                    gold: -ask,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                }],
            );
            let (s_t51, _) = rules::resolve_turn(&s_t50, &orders);
            let mut v_t51 = player_view(&s_t51, PlayerId(0));
            v_t51.players[0].army = 200;
            v_t51.players[1].army = 100;
            let pid = v_t51
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.from == enemy && p.kind == TreatyKind::Peace)
                .expect("arrived Peace proposal")
                .id;
            assert_eq!(
                response_accept(&crate::Brain::orders(&mut brain, &v_t51), pid),
                Some(false),
                "ours_seen_by_them-only active front on T50 must not unlock {ask}g payment on T51"
            );
        }

        // 7. Losing-side `ours_seen_by_them` with army 40 vs 100 stays quiet (0g offer/quote).
        let mut s_ours_lose = war_state(40, false);
        spawn_unit(
            &mut s_ours_lose,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(21, 15),
        );
        visibility::update_explored(&mut s_ours_lose);
        visibility::reveal_all_to_team(&mut s_ours_lose, PlayerId(0));
        let mut v_ours_lose = player_view(&s_ours_lose, PlayerId(0));
        v_ours_lose.players[0].army = 40;
        v_ours_lose.players[1].army = 100;
        let mut p_ours_lose = planner(&v_ours_lose);
        assert!(!p_ours_lose.credible_incoming_pressure(enemy));
        assert!(p_ours_lose.quiet_war_front(enemy));
        assert_eq!(p_ours_lose.offer_terms(enemy, TreatyKind::Peace), (0, 0));
        assert_eq!(
            p_ours_lose.suggest_deal_gold(enemy, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 8. E1 mutant coverage: Scout exclusion, `damaged_own_city`, `recent_fight`, `city_falling_to`.
        let mut s_scouts = war_state(40, false);
        for pos in [
            Hex::from_offset(5, 6),
            Hex::from_offset(6, 6),
            Hex::from_offset(5, 5),
        ] {
            spawn_unit(&mut s_scouts, PlayerId(1), UnitKind::Scout, pos);
        }
        visibility::update_explored(&mut s_scouts);
        let v_scouts = player_view(&s_scouts, PlayerId(0));
        let p_scouts = planner(&v_scouts);
        assert!(
            !p_scouts.credible_incoming_pressure(enemy) && p_scouts.quiet_war_front(enemy),
            "enemy Scouts near own city must be excluded from E1 pressure"
        );

        let mut v_dmg = quiet_war_view(40);
        v_dmg.cities[0].hp = v_dmg.cities[0].max_hp - 10;
        assert!(
            planner(&v_dmg).credible_incoming_pressure(enemy),
            "attributable damaged own city must count as credible_incoming_pressure"
        );

        let v_fight = quiet_war_view(40);
        let mut p_fight = planner(&v_fight);
        p_fight
            .campaigns
            .plan
            .war_fights
            .insert(enemy, v_fight.turn);
        assert!(
            p_fight.credible_incoming_pressure(enemy),
            "recent recorded combat must count as credible_incoming_pressure"
        );

        // Byzantium walls-failing capital check: full city HP with damaged walls (<= 60%) and a
        // single enemy Horseman at dist 3 (`enemy_near_home_pressure == false` since
        // pressure_5 = 25 < walled pop-4 city_power and pressure_2 = 0), no `recent_fight`.
        // Note: damaged walls also satisfy `damaged_own_city`, so this checks `city_falling_to`
        // and `credible_incoming_pressure` both fire under walls-failing siege pressure.
        let mut s_byz = war_state(40, false);
        s_byz.players[0].faction = Faction::Byzantium;
        let second_settler = spawn_unit(
            &mut s_byz,
            PlayerId(0),
            UnitKind::Settler,
            Hex::from_offset(2, 12),
        );
        rules::cities::found_city(&mut s_byz, second_settler, &mut vec![]).unwrap();
        for c in s_byz
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(0) && c.pos == Hex::from_offset(4, 6))
        {
            c.is_capital = true;
            c.population = 4;
            c.buildings.insert(legatum_core::BuildingKind::Walls);
        }
        spawn_unit(
            &mut s_byz,
            PlayerId(1),
            UnitKind::Horseman,
            Hex::from_offset(7, 6), // dist 3 from (4, 6)
        );
        visibility::update_explored(&mut s_byz);
        let mut v_byz = player_view(&s_byz, PlayerId(0));
        for c in v_byz
            .cities
            .iter_mut()
            .filter(|c| c.owner == PlayerId(0) && c.pos == Hex::from_offset(4, 6))
        {
            assert!(c.walls_max_hp > 0);
            c.walls_hp = c.walls_max_hp / 2;
        }
        let mut p_byz = Planner::new(
            &v_byz,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p_byz.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_byz.city_falling_to(enemy) && !p_byz.enemy_near_home_pressure(enemy),
            "control: Byzantium walls-failing capital triggers city_falling_to without enemy_near_home_pressure"
        );
        assert!(
            p_byz.credible_incoming_pressure(enemy),
            "walls-failing Byzantium capital must trigger credible_incoming_pressure"
        );
    }

    #[test]
    fn offer_terms_peace_payment_guard_covers_all_stronger_and_fresh_war_cases() {
        let enemy = TeamId(1);

        // Helper: 2-player war with active credible incoming pressure from Team 1 near P0's city
        // (healthy city, not falling), configurable armies, declarer, and war age.
        let active_losing_view = |ours: i32, theirs: i32, declarer: TeamId, age: u32| {
            let mut s = war_state(40, true); // spawns P1 Spearman at (6, 6), dist 2 from (4, 6)
            let d = s.diplomacy.as_mut().unwrap();
            d.relations[0].declarers = vec![declarer];
            d.relations[0].effective_turn = s.turn.saturating_sub(age);
            let mut v = player_view(&s, PlayerId(0));
            v.players[0].army = ours;
            v.players[1].army = theirs;
            v
        };

        // 1. Stronger defender with enemies near a city: free offer (catches removing strength check).
        let v_strong_def = active_losing_view(200, 100, enemy, 10);
        let mut p_strong_def = planner(&v_strong_def);
        p_strong_def.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_strong_def.winning_war(enemy));
        assert!(p_strong_def.losing_war(enemy));
        assert!(p_strong_def.credible_incoming_pressure(enemy));
        assert!(!p_strong_def.city_falling_to(enemy));
        assert_eq!(p_strong_def.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        // 2. Weaker enemy with a strong ally (side balance 54% <= LOSING_PERCENT): free
        //    (catches using `war_balance` instead of direct two-team armies).
        let mut s_ally = three_player_state(true);
        spawn_unit(
            &mut s_ally,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6),
        );
        visibility::update_explored(&mut s_ally);
        {
            let d = s_ally.diplomacy.as_mut().unwrap();
            for r in &mut d.relations {
                if r.between(TeamId(1), TeamId(2)) {
                    r.state = RelationState::Alliance;
                    r.effective_turn = 1;
                } else if r.between(TeamId(0), TeamId(1)) || r.between(TeamId(0), TeamId(2)) {
                    r.state = RelationState::War;
                    r.declarers = vec![TeamId(1)];
                    r.effective_turn = 10;
                }
            }
        }
        let mut v_ally = player_view(&s_ally, PlayerId(0));
        v_ally.players[0].army = 1130;
        v_ally.players[1].army = 633;
        v_ally.players[2].army = 1453;
        let p_ally = planner(&v_ally);
        assert_eq!(p_ally.war_balance(TeamId(1)), 54);
        assert!(p_ally.losing_war(TeamId(1)));
        assert!(p_ally.credible_incoming_pressure(TeamId(1)));
        assert!(!p_ally.city_falling_to(TeamId(1)));
        assert_eq!(p_ally.offer_terms(TeamId(1), TreatyKind::Peace), (0, 0));

        // 3. Another enemy is taking a city, this one is weaker (2200405 position): free to
        //    weaker rival, pays the enemy actually taking our city (catches `collapsing()` exit).
        let mut s_collapse = three_player_state(true);
        spawn_unit(
            &mut s_collapse,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(7, 6), // dist 3 from (4, 6): visible + damaged city <= 8 -> credible, outside radius-2 falling check
        );
        spawn_unit(
            &mut s_collapse,
            PlayerId(2),
            UnitKind::Spearman,
            Hex::from_offset(5, 6), // dist 1 from (4, 6): falling to Team 2
        );
        for c in s_collapse
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(0))
        {
            c.hp = 50;
        }
        visibility::update_explored(&mut s_collapse);
        let mut v_collapse = player_view(&s_collapse, PlayerId(0));
        v_collapse.players[0].army = 1707;
        v_collapse.players[1].army = 1168;
        v_collapse.players[2].army = 2500;
        let mut p_collapse = planner(&v_collapse);
        p_collapse.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_collapse.winning_war(TeamId(1)));
        assert!(p_collapse.collapsing());
        assert!(!p_collapse.city_falling_to(TeamId(1)));
        assert!(p_collapse.city_falling_to(TeamId(2)));
        assert!(p_collapse.credible_incoming_pressure(TeamId(1)));
        assert_eq!(
            p_collapse.offer_terms(TeamId(1), TreatyKind::Peace),
            (0, 0),
            "collapse caused by Team 2 must not make us pay weaker Team 1"
        );
        assert!(
            p_collapse.offer_terms(TeamId(2), TreatyKind::Peace).0 > 0,
            "control: still pays Team 2 whose units are taking the city"
        );

        // 4. Own War, 4 turns old, stronger rival: free. At 5 turns: pays
        //    (catches `<` -> `<=` or dropping `chose_fresh_war`).
        let v_fresh4 = active_losing_view(40, 100, TeamId(0), 4);
        let p_fresh4 = planner(&v_fresh4);
        assert!(p_fresh4.chose_fresh_war(enemy));
        assert_eq!(p_fresh4.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        let v_age5 = active_losing_view(40, 100, TeamId(0), 5);
        let p_age5 = planner(&v_age5);
        assert!(!p_age5.chose_fresh_war(enemy));
        assert_eq!(p_age5.offer_terms(enemy, TreatyKind::Peace), (100, 0));

        // 5. Defender in a new War (age 1) against a stronger rival: pays
        //    (catches testing war age without checking declarer).
        let v_def_new = active_losing_view(40, 100, enemy, 1);
        let p_def_new = planner(&v_def_new);
        assert!(!p_def_new.chose_fresh_war(enemy));
        assert_eq!(p_def_new.offer_terms(enemy, TreatyKind::Peace), (100, 0));

        // 6. City falling to this rival, for both a stronger empire and a fresh attacker: pays
        //    (catches moving the `city_falling_to` escape after the guard).
        for (label, ours, declarer, age) in [
            ("stronger empire", 200, enemy, 10),
            ("fresh attacker", 40, TeamId(0), 1),
        ] {
            let mut v_fall = active_losing_view(ours, 100, declarer, age);
            for c in v_fall.cities.iter_mut().filter(|c| c.owner == PlayerId(0)) {
                c.hp = c.max_hp / 2;
            }
            let mut p_fall = planner(&v_fall);
            p_fall.difficulty = legatum_core::AiDifficulty::Normal;
            assert!(
                !p_fall.winning_war(enemy),
                "{label}: must be in losing_war branch"
            );
            assert!(p_fall.city_falling_to(enemy), "{label}: city_falling_to");
            assert_eq!(
                p_fall.offer_terms(enemy, TreatyKind::Peace),
                (100, 0),
                "{label}: must still pay when a city is falling to this rival"
            );
        }

        // 7. Equal armies: free (catches `>=` -> `>`).
        let v_equal = active_losing_view(100, 100, enemy, 10);
        let p_equal = planner(&v_equal);
        assert!(p_equal.losing_war(enemy));
        assert!(p_equal.credible_incoming_pressure(enemy));
        assert!(!p_equal.city_falling_to(enemy));
        assert_eq!(p_equal.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        // 8. Coalition target and quiet front: still free even for a weaker defender on an old war
        //    (catches placing the new check before line 745 and returning early with a price).
        let mut v_pact = active_losing_view(40, 100, enemy, 10);
        v_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: enemy,
            members: vec![TeamId(0)],
            launched: Some(40),
            strength: 40,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        assert_eq!(
            planner(&v_pact).offer_terms(enemy, TreatyKind::Peace),
            (0, 0)
        );
        let v_quiet = quiet_war_view(40);
        assert_eq!(
            planner(&v_quiet).offer_terms(enemy, TreatyKind::Peace),
            (0, 0)
        );

        // 9. Winning side: still asks for the same tribute even on our fresh war
        //    (catches applying the guard to the winning branch).
        let mut s_win = war_state(200, true);
        {
            let d = s_win.diplomacy.as_mut().unwrap();
            d.relations[0].declarers = vec![TeamId(0)];
            d.relations[0].effective_turn = s_win.turn - 1;
        }
        let mut v_win = player_view(&s_win, PlayerId(0));
        v_win.players[0].army = 200;
        v_win.players[1].army = 100;
        let p_win = planner(&v_win);
        assert!(p_win.winning_war(enemy));
        assert!(p_win.chose_fresh_war(enemy));
        assert_eq!(p_win.offer_terms(enemy, TreatyKind::Peace), (-125, 0));

        // 10. Team of two: both teammates' armies count (catches single-player strength compare).
        let mut s_team = three_player_state(true);
        s_team.players[2].team = TeamId(0); // P0 + P2 share Team 0
        spawn_unit(
            &mut s_team,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6),
        );
        visibility::update_explored(&mut s_team);
        {
            let d = s_team.diplomacy.as_mut().unwrap();
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(1)) {
                    r.state = RelationState::War;
                    r.declarers = vec![TeamId(1)];
                    r.effective_turn = 10;
                }
            }
        }
        let mut v_team_us = player_view(&s_team, PlayerId(0));
        v_team_us.players[0].army = 60;
        v_team_us.players[2].army = 60; // team 0 total = 120 >= 100
        v_team_us.players[1].army = 100;
        let p_team_us = planner(&v_team_us);
        assert!(p_team_us.losing_war(TeamId(1)));
        assert!(p_team_us.credible_incoming_pressure(TeamId(1)));
        assert_eq!(
            p_team_us.offer_terms(TeamId(1), TreatyKind::Peace),
            (0, 0),
            "combined team strength 120 >= 100 must block payment even though P0 alone has 60"
        );

        let mut s_team_them = three_player_state(true);
        s_team_them.players[2].team = TeamId(1); // P1 + P2 share Team 1
        spawn_unit(
            &mut s_team_them,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6),
        );
        visibility::update_explored(&mut s_team_them);
        {
            let d = s_team_them.diplomacy.as_mut().unwrap();
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(1)) {
                    r.state = RelationState::War;
                    r.declarers = vec![TeamId(1)];
                    r.effective_turn = 10;
                }
            }
        }
        let mut v_team_them = player_view(&s_team_them, PlayerId(0));
        v_team_them.players[0].army = 100;
        v_team_them.players[1].army = 60;
        v_team_them.players[2].army = 60; // team 1 total = 120 > 100
        let p_team_them = planner(&v_team_them);
        assert!(p_team_them.losing_war(TeamId(1)));
        assert!(p_team_them.credible_incoming_pressure(TeamId(1)));
        assert_eq!(
            p_team_them.offer_terms(TeamId(1), TreatyKind::Peace),
            (100, 0),
            "rival team combined strength 120 > our 100 allows payment"
        );

        // 11. Gold-per-turn offer with no cash: also blocked (catches blocking only lump sum).
        let mut v_gpt_strong = active_losing_view(200, 100, enemy, 10);
        v_gpt_strong.economy.gold = 0;
        v_gpt_strong.economy.gold_per_turn.total = 20;
        v_gpt_strong.diplomacy.commercial_partners.push(PlayerId(1));
        let mut p_gpt_strong = planner(&v_gpt_strong);
        p_gpt_strong.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_gpt_strong.winning_war(enemy));
        assert!(p_gpt_strong.losing_war(enemy));
        assert_eq!(p_gpt_strong.truce_gpt_offer(), 4);
        assert_eq!(p_gpt_strong.offer_terms(enemy, TreatyKind::Peace), (0, 0));

        let mut v_gpt_fresh = active_losing_view(40, 100, TeamId(0), 2);
        v_gpt_fresh.economy.gold = 0;
        v_gpt_fresh.economy.gold_per_turn.total = 20;
        v_gpt_fresh.diplomacy.commercial_partners.push(PlayerId(1));
        assert_eq!(
            planner(&v_gpt_fresh).offer_terms(enemy, TreatyKind::Peace),
            (0, 0)
        );

        let mut v_gpt_weak = active_losing_view(40, 100, enemy, 10);
        v_gpt_weak.economy.gold = 0;
        v_gpt_weak.economy.gold_per_turn.total = 20;
        v_gpt_weak.diplomacy.commercial_partners.push(PlayerId(1));
        assert_eq!(
            planner(&v_gpt_weak).offer_terms(enemy, TreatyKind::Peace),
            (0, 4),
            "control: weaker defender on an older war still offers 4 GPT"
        );
    }

    #[test]
    fn e2_open_borders_end_guards_per_city_inside_territory_staging() {
        let mut setup = GameSetup::all_ai(2);
        setup.width = 24;
        setup.height = 16;
        setup.players.truncate(2);
        setup.deals = true;
        let mut s = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
        // Two own cities for P0: city A at (4, 6), city B at (11, 6); rival P1 at (20, 6).
        for (player, pos) in [
            (0, Hex::from_offset(4, 6)),
            (0, Hex::from_offset(11, 6)),
            (1, Hex::from_offset(20, 6)),
        ] {
            let st = spawn_unit(&mut s, PlayerId(player), UnitKind::Settler, pos);
            rules::cities::found_city(&mut s, st, &mut vec![]).unwrap();
        }
        // Defend both own cities so single-unit undefended-city checks stay distinct from 2-unit checks.
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(4, 6),
        );
        spawn_unit(
            &mut s,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(11, 6),
        );
        let teams = s.teams();
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&teams);
        d.open_borders.insert((TeamId(0), TeamId(1)));
        // Mark tiles within 2 hexes of city A (4, 6) and city B (11, 6) as P0-owned territory.
        for &(cx, cy) in &[(4, 6), (11, 6)] {
            let center = Hex::from_offset(cx, cy);
            for h in center.within_iter(2) {
                if let Some(t) = s.map.get_mut(h) {
                    t.owner = Some(PlayerId(0));
                }
            }
        }
        s.turn = 40;
        let make_view = |state: &GameState| {
            let mut v = player_view(state, PlayerId(0));
            v.players[0].army = 100;
            v.players[1].army = 100;
            v
        };

        // 1. Two non-Scout combat units inside own territory within 2 hexes of SAME city A -> closes OB!
        let mut s_same = s.clone();
        let pos1 = Hex::from_offset(6, 6); // dist 2 from (4, 6)
        let pos2 = Hex::from_offset(5, 5); // dist 1 from (4, 6)
        spawn_unit(&mut s_same, PlayerId(1), UnitKind::Spearman, pos1);
        spawn_unit(&mut s_same, PlayerId(1), UnitKind::Spearman, pos2);
        visibility::update_explored(&mut s_same);
        let v_same = make_view(&s_same);
        assert_eq!(v_same.tile(pos1).and_then(|t| t.owner), Some(PlayerId(0)));
        assert_eq!(v_same.tile(pos2).and_then(|t| t.owner), Some(PlayerId(0)));
        let p_same = planner(&v_same);
        assert!(p_same.borders_threat(TeamId(1), Threat::End));
        assert_eq!(p_same.borders_to_close(), vec![TeamId(1)]);

        // 2. Two units at the exact same positions OUTSIDE own territory (unowned tiles) -> stays open!
        let mut s_out = s_same.clone();
        s_out.map.get_mut(pos1).unwrap().owner = None;
        s_out.map.get_mut(pos2).unwrap().owner = None;
        visibility::update_explored(&mut s_out);
        let v_out = make_view(&s_out);
        assert_eq!(v_out.tile(pos1).and_then(|t| t.owner), None);
        assert!(!planner(&v_out).borders_threat(TeamId(1), Threat::End));
        assert!(planner(&v_out).borders_to_close().is_empty());

        // 3. Two units inside own territory split across 2 DIFFERENT cities (1 near A, 1 near B) -> stays open!
        let mut s_split = s.clone();
        let a_spot = Hex::from_offset(6, 6); // dist 2 from city A (4, 6)
        let b_spot = Hex::from_offset(13, 6); // dist 2 from city B (11, 6)
        spawn_unit(&mut s_split, PlayerId(1), UnitKind::Spearman, a_spot);
        spawn_unit(&mut s_split, PlayerId(1), UnitKind::Spearman, b_spot);
        visibility::update_explored(&mut s_split);
        let v_split = make_view(&s_split);
        assert_eq!(
            v_split.tile(a_spot).and_then(|t| t.owner),
            Some(PlayerId(0))
        );
        assert_eq!(
            v_split.tile(b_spot).and_then(|t| t.owner),
            Some(PlayerId(0))
        );
        assert!(!planner(&v_split).borders_threat(TeamId(1), Threat::End));

        // 4. Single passing unit inside own territory -> stays open (at dist 2, at dist 1 of defended
        //    healthy city, or Scout/Archer at dist 1 of undefended city).
        let mut s_single = s.clone();
        spawn_unit(
            &mut s_single,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(5, 6),
        );
        visibility::update_explored(&mut s_single);
        assert!(!planner(&make_view(&s_single)).borders_threat(TeamId(1), Threat::End));

        // Remove defender from city A -> undefended! Ranged Archer & Scout still stay open,
        // while adjacent capable melee Spearman (threat_power 20 * 2 = 40 >= city_power 24) closes OB!
        let mut s_undef = s.clone();
        let def_a = s_undef
            .units
            .values()
            .find(|u| u.owner == PlayerId(0) && u.pos == Hex::from_offset(4, 6))
            .unwrap()
            .id;
        s_undef.units.remove(&def_a);

        let mut s_archer = s_undef.clone();
        spawn_unit(
            &mut s_archer,
            PlayerId(1),
            UnitKind::Archer,
            Hex::from_offset(5, 6),
        );
        visibility::update_explored(&mut s_archer);
        assert!(!planner(&make_view(&s_archer)).borders_threat(TeamId(1), Threat::End));

        let mut s_scout = s_undef.clone();
        spawn_unit(
            &mut s_scout,
            PlayerId(1),
            UnitKind::Scout,
            Hex::from_offset(5, 6),
        );
        visibility::update_explored(&mut s_scout);
        assert!(!planner(&make_view(&s_scout)).borders_threat(TeamId(1), Threat::End));

        let mut s_melee_undef = s_undef.clone();
        spawn_unit(
            &mut s_melee_undef,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(5, 6),
        );
        visibility::update_explored(&mut s_melee_undef);
        assert!(planner(&make_view(&s_melee_undef)).borders_threat(TeamId(1), Threat::End));

        // 5. Defended city A damaged to <= 50% HP with adjacent capable melee Spearman -> closes OB!
        let mut s_dmg = s_single.clone();
        for c in s_dmg
            .cities
            .values_mut()
            .filter(|c| c.pos == Hex::from_offset(4, 6))
        {
            c.hp = legatum_core::data::CITY_HP / 2;
        }
        visibility::update_explored(&mut s_dmg);
        assert!(planner(&make_view(&s_dmg)).borders_threat(TeamId(1), Threat::End));

        // 6. E2 mutant coverage:
        //    (a) Scouts are excluded from the 2-unit per-city inside-territory count.
        let mut s_scout_pair = s.clone();
        spawn_unit(&mut s_scout_pair, PlayerId(1), UnitKind::Spearman, pos1);
        spawn_unit(&mut s_scout_pair, PlayerId(1), UnitKind::Scout, pos2);
        visibility::update_explored(&mut s_scout_pair);
        assert!(
            !planner(&make_view(&s_scout_pair)).borders_threat(TeamId(1), Threat::End),
            "1 Spearman + 1 Scout inside own territory must not trip 2-unit staging veto"
        );

        //    (b) Single capable melee at dist 2 (not dist 1) of undefended city -> stays open!
        let mut s_dist2_undef = s_undef.clone();
        spawn_unit(
            &mut s_dist2_undef,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(6, 6), // dist 2 from (4, 6)
        );
        visibility::update_explored(&mut s_dist2_undef);
        assert!(
            !planner(&make_view(&s_dist2_undef)).borders_threat(TeamId(1), Threat::End),
            "single melee at dist 2 from undefended city must stay open (adjacency requires dist == 1)"
        );

        //    (c) Adjacent melee too weak (`threat_power * 2 < city_power`) -> stays open!
        let mut s_weak_melee = s_undef.clone();
        let weak_id = spawn_unit(
            &mut s_weak_melee,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(5, 6), // dist 1 from (4, 6)
        );
        s_weak_melee.units.get_mut(&weak_id).unwrap().hp = 20; // threat_power = 4 -> 4 * 2 = 8 < 24
        visibility::update_explored(&mut s_weak_melee);
        assert!(
            !planner(&make_view(&s_weak_melee)).borders_threat(TeamId(1), Threat::End),
            "badly wounded melee failing threat_power * 2 >= city_power must stay open"
        );
    }

    #[test]
    fn e3_coalition_gift_gates_shirkers_relative_need_and_ranks_frontline_fighters() {
        let mut s = peaceful_deals_game(4);
        // Teams 0, 1, 2 fight runaway leader Team 3.
        let p3_pos = s
            .cities
            .values()
            .find(|c| c.owner == PlayerId(3))
            .unwrap()
            .pos;
        s.turn = GIFT_EVERY_TURNS * 4; // turn 20
        s.players[0].gold = 600;
        s.players[1].gold = 150;
        s.players[2].gold = 150;
        let d = s.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(3))
                || r.between(TeamId(1), TeamId(3))
                || r.between(TeamId(2), TeamId(3))
            {
                r.state = RelationState::War;
                r.effective_turn = 18; // young war (age = 2)
            }
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Alliance;
                r.effective_turn = 5;
            }
        }
        visibility::reveal_all_to_team(&mut s, PlayerId(0));

        let build_view = |state: &GameState, t1_army: i32, t2_army: i32| {
            let mut v = player_view(state, PlayerId(0));
            v.economy.gold = state.players[0].gold;
            v.economy.gold_per_turn.total = 40;
            v.economy.bankruptcy = None;
            for p in &mut v.players {
                p.army = match p.team {
                    TeamId(1) => t1_army,
                    TeamId(2) => t2_army,
                    _ => 100,
                };
            }
            for st in &mut v.standings {
                st.vp = if st.team == TeamId(3) { st.target } else { 1 };
            }
            v
        };

        // 1. Ally shirker (Team 1 allied, war_age == 2, zero visible frontline pressure) is SKIPPED
        //    even though the war is young!
        let mut v_only_ally = build_view(&s, 60, 60);
        v_only_ally.diplomacy.met.retain(|&t| t != TeamId(2));
        let mut p_only_ally = planner(&v_only_ally);
        p_only_ally.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_only_ally.plan_coalition_gift(&[]),
            None,
            "ally shirker with no visible frontline pressure must be skipped even at war_age == 2"
        );

        // 2. Fogged non-allied co-belligerent (Team 2) with helper_reach > 0:
        //    funded at war_age == 10, skipped at war_age == 11 without visible frontline pressure!
        let mut s_mob = s.clone();
        let p2_city_pos = Hex::new(p3_pos.q - 10, p3_pos.r);
        for c in s_mob.cities.values_mut().filter(|c| c.owner == PlayerId(2)) {
            c.pos = p2_city_pos;
        }
        s_mob.turn = 25; // divisible by GIFT_EVERY_TURNS
        for r in &mut s_mob.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(2), TeamId(3)) {
                r.effective_turn = 15; // war_age == 10 -> allowed!
            }
        }
        let v_age10 = build_view(&s_mob, 60, 60);
        let mut p_age10 = planner(&v_age10);
        p_age10.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(p_age10.helper_reach_percent(TeamId(2), TeamId(3)) > 0);
        assert!(
            matches!(
                p_age10.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(2),
                    ..
                })
            ),
            "fogged reachable co-belligerent at war_age == 10 gets mobilization subsidy"
        );
        // war_age == 11 without visible frontline pressure -> skipped!
        for r in &mut s_mob.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(2), TeamId(3)) {
                r.effective_turn = 14; // war_age == 11
            }
        }
        let v_age11 = build_view(&s_mob, 60, 60);
        let mut p_age11 = planner(&v_age11);
        p_age11.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_age11.plan_coalition_gift(&[]),
            None,
            "fogged co-belligerent past war_age 10 without visible frontline pressure must be skipped"
        );

        // 3. Frontline ally (Team 1 puts a Spearman within 5 hexes of Team 3's city) -> funded,
        //    and outranks a fogged non-frontline co-belligerent (Team 2 at war_age <= 10) that has
        //    EXACT EQUAL reach (100% via city at dist 8 <= FULL_REACH) and LESS Gold (so removing
        //    `!frontline` flips the winner to Team 2!).
        let mut s_front = s_mob.clone();
        let full_reach_pos = Hex::new(p3_pos.q - 8, p3_pos.r); // dist 8 <= FULL_REACH -> reach 100%
        for c in s_front
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(1) || c.owner == PlayerId(2))
        {
            c.pos = full_reach_pos;
        }
        for r in &mut s_front.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(2), TeamId(3)) {
                r.effective_turn = 20; // war_age == 5 (eligible fogged mobilization)
            }
        }
        s_front.players[1].gold = 250; // richer than Team 2 (150), still <= 600 / 2
        s_front.players[2].gold = 150;
        spawn_unit(
            &mut s_front,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::new(p3_pos.q - 4, p3_pos.r), // dist 4 <= 5 from leader city
        );
        visibility::reveal_all_to_team(&mut s_front, PlayerId(0));
        let v_front = build_view(&s_front, 60, 60);
        let mut p_front = planner(&v_front);
        p_front.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_front.helper_reach_percent(TeamId(1), TeamId(3)),
            p_front.helper_reach_percent(TeamId(2), TeamId(3)),
            "control: equal reach isolates the !frontline ranking term"
        );
        assert!(
            matches!(
                p_front.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "verified active frontline ally must outrank equal-reach poorer fogged partner"
        );

        // 3b. E3 mutant coverage:
        //     (a) `reach > 0` required for fogged mobilization (city >= 16 hexes from leader -> skipped).
        let mut s_far = s_mob.clone();
        for c in s_far.cities.values_mut().filter(|c| c.owner == PlayerId(2)) {
            c.pos = Hex::new(p3_pos.q - 18, p3_pos.r); // dist 18 >= NO_REACH (16)
        }
        for r in &mut s_far.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(2), TeamId(3)) {
                r.effective_turn = 20; // war_age == 5
            }
        }
        let v_far = build_view(&s_far, 60, 60);
        let mut p_far = planner(&v_far);
        p_far.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_far.helper_reach_percent(TeamId(2), TeamId(3)), 0);
        assert_eq!(
            p_far.plan_coalition_gift(&[]),
            None,
            "fogged co-belligerent with reach == 0 must be skipped even at war_age <= 10"
        );

        //     (b) Higher reach beats lower reach when both are fogged non-frontline co-belligerents,
        //         even when the closer partner is richer.
        let mut s_reach_rank = s_mob.clone();
        for r in &mut s_reach_rank.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Peace; // Team 1 also fogged non-allied co-belligerent
            }
            if r.between(TeamId(1), TeamId(3)) || r.between(TeamId(2), TeamId(3)) {
                r.effective_turn = 20;
            }
        }
        for c in s_reach_rank
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(1))
        {
            c.pos = Hex::new(p3_pos.q - 9, p3_pos.r); // closer (higher reach)
        }
        for c in s_reach_rank
            .cities
            .values_mut()
            .filter(|c| c.owner == PlayerId(2))
        {
            c.pos = Hex::new(p3_pos.q - 13, p3_pos.r); // farther (lower reach)
        }
        s_reach_rank.players[1].gold = 250; // richer than Team 2 (150)
        s_reach_rank.players[2].gold = 150;
        let v_reach_rank = build_view(&s_reach_rank, 60, 60);
        let mut p_reach_rank = planner(&v_reach_rank);
        p_reach_rank.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_reach_rank.helper_reach_percent(TeamId(1), TeamId(3))
                > p_reach_rank.helper_reach_percent(TeamId(2), TeamId(3))
        );
        assert!(
            matches!(
                p_reach_rank.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "higher reach must outrank lower reach even when closer partner is richer"
        );

        //     (c) Scout exclusion in `visible_frontline_pressure`: Ally Scout right next to leader
        //         city does NOT qualify as frontline pressure.
        let mut s_ally_scout = s.clone();
        spawn_unit(
            &mut s_ally_scout,
            PlayerId(1),
            UnitKind::Scout,
            Hex::new(p3_pos.q - 1, p3_pos.r),
        );
        visibility::reveal_all_to_team(&mut s_ally_scout, PlayerId(0));
        let mut v_ally_scout = build_view(&s_ally_scout, 60, 60);
        v_ally_scout.diplomacy.met.retain(|&t| t != TeamId(2));
        let mut p_ally_scout = planner(&v_ally_scout);
        p_ally_scout.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_ally_scout.plan_coalition_gift(&[]),
            None,
            "ally Scout next to leader city must not count as frontline pressure"
        );

        //     (d) Territory clause of `visible_frontline_pressure`: Ally Spearman on a tile owned
        //         by leader > 5 hexes from leader's city and far from any leader unit -> funded!
        let mut s_terr = s.clone();
        let far_terr = Hex::new(p3_pos.q - 7, p3_pos.r);
        if let Some(tile) = s_terr.map.get_mut(far_terr) {
            tile.owner = Some(PlayerId(3));
        }
        spawn_unit(&mut s_terr, PlayerId(1), UnitKind::Spearman, far_terr);
        visibility::reveal_all_to_team(&mut s_terr, PlayerId(0));
        let mut v_terr = build_view(&s_terr, 60, 60);
        v_terr.diplomacy.met.retain(|&t| t != TeamId(2));
        let mut p_terr = planner(&v_terr);
        p_terr.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_terr.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "ally Spearman standing inside leader territory (> 5 from city) must count as frontline"
        );

        //     (e) Enemy-unit clause of `visible_frontline_pressure`: Ally Spearman on unowned tile
        //         > 5 hexes from leader city, within 5 hexes of leader non-Scout unit -> funded!
        //         (Leader Scout alone must NOT trigger it.)
        let mut s_eunit = s.clone();
        let ally_pos = Hex::new(p3_pos.q - 9, p3_pos.r);
        let leader_unit_pos = Hex::new(p3_pos.q - 7, p3_pos.r); // dist 2 from ally_pos (shared sight), 7 from city
        spawn_unit(&mut s_eunit, PlayerId(1), UnitKind::Spearman, ally_pos);
        let mut s_escout = s_eunit.clone();
        spawn_unit(&mut s_escout, PlayerId(3), UnitKind::Scout, leader_unit_pos);
        visibility::update_explored(&mut s_escout);
        visibility::reveal_all_to_team(&mut s_escout, PlayerId(0));
        let mut v_escout = build_view(&s_escout, 60, 60);
        v_escout.diplomacy.met.retain(|&t| t != TeamId(2));
        let mut p_escout = planner(&v_escout);
        p_escout.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_escout.plan_coalition_gift(&[]),
            None,
            "leader Scout alone must not satisfy visible_frontline_pressure"
        );
        spawn_unit(
            &mut s_eunit,
            PlayerId(3),
            UnitKind::Spearman,
            leader_unit_pos,
        );
        visibility::update_explored(&mut s_eunit);
        visibility::reveal_all_to_team(&mut s_eunit, PlayerId(0));
        let mut v_eunit = build_view(&s_eunit, 60, 60);
        v_eunit.diplomacy.met.retain(|&t| t != TeamId(2));
        let mut p_eunit = planner(&v_eunit);
        p_eunit.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_eunit.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "ally Spearman within 5 hexes of visible leader non-Scout military unit must count"
        );

        //     (f) 50% leader threshold in `coalition_gift_leader`: strict leader at 4/10 VP (40%)
        //         is skipped when not `diplomatic_target()`, while 5/10 VP (50%) is funded!
        let mut v_40 = v_front.clone();
        v_40.diplomacy.met.retain(|&t| t != TeamId(2));
        for st in &mut v_40.standings {
            st.target = 10;
            st.vp = if st.team == TeamId(3) { 4 } else { 1 };
        }
        let mut p_40 = planner(&v_40);
        p_40.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_40.diplomatic_target() != Some(TeamId(3)),
            "control: 4/10 VP leader is not diplomatic_target"
        );
        assert_eq!(
            p_40.plan_coalition_gift(&[]),
            None,
            "strict leader below 50% progress (4/10) must not trigger ordinary coalition gift"
        );
        let mut v_50 = v_40.clone();
        for st in &mut v_50.standings {
            if st.team == TeamId(3) {
                st.vp = 5; // exact 50% threshold
            }
        }
        let mut p_50 = planner(&v_50);
        p_50.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_50.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    ..
                })
            ),
            "strict leader at exact 50% progress (5/10) must qualify for ordinary coalition gift"
        );

        // 4. 0-army seat skipped even with frontline unit/reach; `max_gold > my_gold / 2` skipped.
        let v_zero_army = build_view(&s_front, 0, 0);
        let mut p_zero = planner(&v_zero_army);
        p_zero.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_zero.plan_coalition_gift(&[]),
            None,
            "0-army seats must be skipped"
        );

        let mut s_rich = s_front.clone();
        s_rich.players[1].gold = 301; // > 600 / 2
        s_rich.players[2].gold = 301;
        let v_rich = build_view(&s_rich, 60, 60);
        let mut p_rich = planner(&v_rich);
        p_rich.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_rich.plan_coalition_gift(&[]),
            None,
            "partners with max_gold > my_gold / 2 must be skipped"
        );

        // 5. `#4157` contact safety: unmet leader is not resolved.
        let mut v_unmet = v_front.clone();
        v_unmet.diplomacy.met.retain(|&t| t != TeamId(3));
        let mut p_unmet = planner(&v_unmet);
        p_unmet.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_unmet.plan_coalition_gift(&[]),
            None,
            "unmet leader must not trigger ordinary coalition gift (#4157)"
        );

        // 6. `Deed::Gift` mission gift (`gift > 0`) remains 100% untouched even for a 0-army
        //    shirker ally with > my_gold / 2 Gold!
        let mut v_mission = build_view(&s_rich, 0, 0);
        v_mission.players[0].faction = Faction::Egypt;
        v_mission.diplomacy.met = vec![TeamId(1)];
        let gift_slot = legatum_core::missions::Slot::new(4, 1).unwrap();
        let deeds = gift_slot
            .mission(Faction::Egypt)
            .deeds
            .iter()
            .map(|d| match d {
                legatum_core::missions::Deed::Gift(n) => legatum_core::missions::DeedProgress {
                    have: 0,
                    need: *n,
                    done: false,
                    now: None,
                    saved: None,
                    total: None,
                },
                _ => legatum_core::missions::DeedProgress {
                    have: 1,
                    need: 1,
                    done: true,
                    now: None,
                    saved: None,
                    total: None,
                },
            })
            .collect();
        v_mission
            .missions
            .push(legatum_core::missions::MissionView {
                player: PlayerId(0),
                chapter: 4,
                route: 1,
                status: legatum_core::missions::Status::Active,
                blocker: None,
                city: v_mission
                    .cities
                    .iter()
                    .find(|c| c.owner == PlayerId(0))
                    .map(|c| c.id),
                city_name: None,
                since: Some(24),
                prize_given: false,
                muster: None,
                prize_use: None,
                demand: None,
                targets: Vec::new(),
                travellers: Default::default(),
                gifts_back: Default::default(),
                deeds,
                stand_in: None,
                next: None,
                cities: Vec::new(),
            });
        let mut p_mission = Planner::new(
            &v_mission,
            Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p_mission.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            matches!(
                p_mission.plan_coalition_gift(&[]),
                Some(Order::GiveGold {
                    to: PlayerId(1),
                    amount: 200
                })
            ),
            "Deed::Gift mission gifts must remain 100% untouched"
        );
    }

    #[test]
    fn third_party_betrayal_refuses_loans_preserves_cash_sales_and_keeps_quotes_monotone() {
        use legatum_core::diplomacy::pact::PactView;
        use legatum_core::diplomacy::{Betrayal, RelationState};
        use legatum_core::view::{TeamStanding, VictoryHold};

        // 4-player deals-on game with trade roads and Iron stockpiles.
        let mut s = peaceful_deals_game(4);
        s.turn = 80;
        hold(&mut s, PlayerId(0), SupplyKind::Iron, PLENTY);
        visibility::update_explored(&mut s);

        let mut v_clean = player_view(&s, PlayerId(0));
        v_clean.economy.gold = 500;
        v_clean.economy.gold_per_turn.total = 30;
        v_clean.standings = [0, 1, 2, 3]
            .map(|t| TeamStanding {
                team: TeamId(t),
                members: vec![PlayerId(t)],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();

        // Baseline (no betrayal): loan_allowed is true and GPT-for-cash quote lends positive Gold.
        let mut p_clean = planner(&v_clean);
        assert!(p_clean.loan_allowed(TeamId(1)));
        let clean_loan = p_clean.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 5, 500, 500);
        assert!(
            matches!(clean_loan, DealSuggestion::Accepted { gold, .. } if gold < 0),
            "clean partner should receive a positive cash loan (negative gold), got {clean_loan:?}"
        );

        // With qualifying third-party betrayal (Team 1 betrayed Team 2):
        let mut v_betray = v_clean.clone();
        v_betray.diplomacy.betrayals = vec![Betrayal {
            by: TeamId(1),
            against: TeamId(2),
            turn: 70,
            until: 90,
        }];
        let mut p_betray = planner(&v_betray);
        assert!(
            !p_betray.loan_allowed(TeamId(1)),
            "third-party betrayer must be refused uncollateralized loans"
        );
        // GPT-for-cash loan quote must accept only at 0 Gold (no cash lent).
        let betray_loan = p_betray.suggest_deal_gold(TeamId(1), TreatyKind::Trade, 5, 500, 500);
        assert_eq!(
            betray_loan,
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true
            },
            "GPT-for-cash loan quote for third-party betrayer must return accepted at 0 Gold"
        );
        // Cash sale of Iron still works (`resource_sell_refused` untouched), while credit sale is refused.
        assert!(!p_betray.resource_sell_refused(TeamId(1)));
        let ask = p_betray.resource_ask_gold(TeamId(1), SupplyKind::Iron, LOT);
        let cash_buy = PeaceProposal {
            id: ProposalId(10),
            kind: TreatyKind::Trade,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            created_turn: 80,
            respond_by: 82,
            relation_version: 1,
            gold: ask,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![ResourceTerm {
                resource: SupplyKind::Iron,
                amount: -LOT,
            }],
            settlement: None,
            consents: Vec::new(),
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(1), TeamId(0)],
            explanation: None,
        };
        assert!(
            p_betray
                .deal_response_score(&cash_buy, TeamId(1), Some(0))
                .is_some_and(|s| s >= 0),
            "cash resource sale must still be accepted"
        );
        let mut credit_buy = cash_buy.clone();
        credit_buy.gold = 0;
        credit_buy.gold_per_turn = 10;
        assert_eq!(
            p_betray.deal_response_score(&credit_buy, TeamId(1), Some(0)),
            Some(-100),
            "uncollateralized credit sale of resource to third-party betrayer must be refused"
        );
        // Open Borders is NOT refused or surcharged for third-party betrayer (identical quote).
        assert_eq!(
            p_betray.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500),
            p_clean.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500),
            "Open Borders quote must remain unchanged for a third-party betrayer"
        );
        assert!(
            matches!(
                p_betray.suggest_deal_gold(TeamId(1), TreatyKind::OpenBorders, 0, 500, 500),
                DealSuggestion::Accepted { .. }
            ),
            "Open Borders must remain available (not refused) for third-party betrayer"
        );

        // Victim eliminated within 20-turn window STILL refuses loans.
        let mut v_elim = v_betray.clone();
        v_elim.players[2].alive = false;
        let p_elim = planner(&v_elim);
        assert!(
            !p_elim.loan_allowed(TeamId(1)),
            "eliminated victim within 20-turn window must still refuse loans"
        );

        // Stopping-the-winner waiver restores loan_allowed, unless betrayer is itself holder/pact.target.
        let mut v_waived = v_betray.clone();
        v_waived.standings[3].vp = 10;
        v_waived.standings[3].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        v_waived
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(1), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        assert!(planner(&v_waived).loan_allowed(TeamId(1)));
        let mut v_holder_betrayer = v_waived.clone();
        v_holder_betrayer.standings[1].vp = 10;
        v_holder_betrayer.standings[1].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 10,
        });
        assert!(!planner(&v_holder_betrayer).loan_allowed(TeamId(1)));
        let mut v_pact_betrayer = v_waived.clone();
        v_pact_betrayer.diplomacy.pact = Some(PactView {
            target: TeamId(1),
            members: Vec::new(),
            launched: None,
            strength: 0,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
        });
        assert!(!planner(&v_pact_betrayer).loan_allowed(TeamId(1)));

        // Strict quote monotonicity across -999..=999 Gold for Trade (GPT loan) and Alliance.
        for (kind, gpt) in [
            (TreatyKind::Trade, 5),
            (TreatyKind::Trade, 0),
            (TreatyKind::Alliance, 0),
            (TreatyKind::Alliance, 5),
        ] {
            let p_m = planner(&v_betray);
            let probe = Order::ProposeTreaty {
                to: TeamId(1),
                kind,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            };
            let base = p_m.treaty_score_with_veto(
                TeamId(1),
                kind,
                &probe,
                &crate::diplomacy::TreatyBudget::of(&v_betray),
                None,
            );
            let mut seen_accept = false;
            for gold in -MAX_DEAL_GOLD..=MAX_DEAL_GOLD {
                let prop = PeaceProposal {
                    id: ProposalId(99),
                    kind,
                    from: TeamId(1),
                    to: TeamId(0),
                    proposer: PlayerId(1),
                    created_turn: 80,
                    respond_by: 82,
                    relation_version: 1,
                    gold,
                    gold_per_turn: gpt,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    settlement: None,
                    consents: Vec::new(),
                    needs: vec![TeamId(0)],
                    required_teams: vec![TeamId(1), TeamId(0)],
                    explanation: None,
                };
                let accepted = p_m
                    .deal_response_with_veto(&prop, TeamId(1), base, None)
                    .is_ok_and(|s| s >= 0);
                if seen_accept {
                    assert!(
                        accepted,
                        "non-monotone acceptance for {kind:?} gpt={gpt} at gold={gold}"
                    );
                }
                if accepted {
                    seen_accept = true;
                }
            }
        }
    }

    #[test]
    fn mission_gift_holds_war_chest_and_avoids_dribbling_during_war() {
        let mut s = peaceful_deals_game(3);
        s.players[0].faction = Faction::India;
        s.players[1].faction = Faction::Germany;
        s.players[2].faction = Faction::Byzantium;

        let make_view = |state: &GameState, gold: i32, gpt: i32, need: i32| {
            let mut v = player_view(state, PlayerId(0));
            v.economy.gold = gold;
            v.economy.gold_per_turn.total = gpt;
            v.economy.bankruptcy = None;
            v.diplomacy.met = vec![TeamId(1), TeamId(2)];
            let slot = legatum_core::missions::Slot::new(2, 1).unwrap();
            let deeds = slot
                .mission(Faction::India)
                .deeds
                .iter()
                .map(|d| match d {
                    legatum_core::missions::Deed::Gift(_) => legatum_core::missions::DeedProgress {
                        have: 0,
                        need,
                        done: false,
                        now: None,
                        saved: None,
                        total: None,
                    },
                    _ => legatum_core::missions::DeedProgress {
                        have: 1,
                        need: 1,
                        done: true,
                        now: None,
                        saved: None,
                        total: None,
                    },
                })
                .collect();
            v.missions.push(legatum_core::missions::MissionView {
                player: PlayerId(0),
                chapter: 2,
                route: 1,
                status: legatum_core::missions::Status::Active,
                blocker: None,
                city: v
                    .cities
                    .iter()
                    .find(|c| c.owner == PlayerId(0))
                    .map(|c| c.id),
                city_name: None,
                since: Some(20),
                prize_given: false,
                muster: None,
                prize_use: None,
                demand: None,
                targets: Vec::new(),
                travellers: Default::default(),
                gifts_back: Default::default(),
                deeds,
                stand_in: None,
                next: None,
                cities: Vec::new(),
            });
            v
        };

        // 1. Declaring war this turn with only 41g must NOT dump treasury to Germany.
        let v_decl = make_view(&s, 41, 3, 100);
        let mut p_decl = Planner::new(
            &v_decl,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_decl.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_decl.plan_coalition_gift_with(&[TeamId(2)], &[]),
            None,
            "declaring war must hold the war chest instead of dumping 41g to a mission gift"
        );

        // 2. Active war with low treasury (4g, 41g, or 100g) pauses Deed::Gift instead of dribbling.
        let mut s_war = s.clone();
        for r in &mut s_war.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(2)) {
                r.state = RelationState::War;
                r.effective_turn = s_war.turn;
            }
        }
        for low_gold in [4, 41, WAR_GIFT_RESERVE] {
            let v_war = make_view(&s_war, low_gold, 3, 100);
            let mut p_war = Planner::new(
                &v_war,
                Knobs::for_faction(Faction::India),
                Faction::India,
                1,
            );
            p_war.difficulty = legatum_core::AiDifficulty::Normal;
            assert_eq!(
                p_war.plan_coalition_gift(&[]),
                None,
                "active war with {low_gold}g must hold the war chest and pause Deed::Gift"
            );
        }

        // 3. Active war with surplus above the war chest sends only the surplus and keeps the reserve.
        let v_rich_war = make_view(&s_war, 300, 10, 100);
        let mut p_rich_war = Planner::new(
            &v_rich_war,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_rich_war.difficulty = legatum_core::AiDifficulty::Normal;
        let order = p_rich_war
            .plan_coalition_gift(&[])
            .expect("surplus above wartime reserve may still advance Deed::Gift");
        match order {
            Order::GiveGold { to, amount } => {
                assert_eq!(to, PlayerId(1));
                assert!(amount >= MIN_GIFT);
                assert!(
                    p_rich_war.gold_left >= WAR_GIFT_RESERVE,
                    "wartime gift must preserve at least WAR_GIFT_RESERVE, left {}",
                    p_rich_war.gold_left
                );
            }
            other => panic!("expected GiveGold, got {other:?}"),
        }

        // 4. Even at Peace, never dribble 1..MIN_GIFT gold when the remaining mission need >= MIN_GIFT.
        let v_dribble = make_view(&s, 4, 3, 50);
        let mut p_dribble = Planner::new(
            &v_dribble,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_dribble.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_dribble.plan_coalition_gift(&[]),
            None,
            "must not dribble 4g/turn toward a 50g Deed::Gift"
        );

        // 5. At Peace, a final remainder smaller than MIN_GIFT still completes the mission.
        let v_finish = make_view(&s, 4, 3, 4);
        let mut p_finish = Planner::new(
            &v_finish,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_finish.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_finish.plan_coalition_gift(&[]),
            Some(Order::GiveGold {
                to: PlayerId(1),
                amount: 4,
            }),
            "final < MIN_GIFT remainder at peace must still finish Deed::Gift"
        );

        // 6. At War with a non-zero normal reserve (150g), `war_reserve` (100g) stacks on top of
        //    `gold_reserve()` so total held is 250g: 200g gifts 0, while 270g gifts 20.
        let v_stacked_low = make_view(&s_war, 200, 10, 100);
        let mut p_stacked_low = Planner::new(
            &v_stacked_low,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_stacked_low.difficulty = legatum_core::AiDifficulty::Normal;
        p_stacked_low.siege_savings = 150;
        assert_eq!(p_stacked_low.gold_reserve(), 150);
        assert_eq!(
            p_stacked_low.plan_coalition_gift(&[]),
            None,
            "200g with 150g normal reserve + 100g war reserve must hold 250g and gift 0"
        );

        let v_stacked_hi = make_view(&s_war, 270, 10, 100);
        let mut p_stacked_hi = Planner::new(
            &v_stacked_hi,
            Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p_stacked_hi.difficulty = legatum_core::AiDifficulty::Normal;
        p_stacked_hi.siege_savings = 150;
        assert_eq!(p_stacked_hi.gold_reserve(), 150);
        assert_eq!(
            p_stacked_hi.plan_coalition_gift(&[]),
            Some(Order::GiveGold {
                to: PlayerId(1),
                amount: 20,
            }),
            "270g with 150g normal reserve + 100g war reserve must gift exactly 20g"
        );
        assert_eq!(p_stacked_hi.gold_left, 250);
    }
}
