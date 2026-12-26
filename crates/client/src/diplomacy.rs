//! Rivals, the victory race and diplomacy from the player's side: pure functions over a `PlayerView` and the
//! seat's pending orders. Mirrors `app/src/empires.ts` (`unmetTeam`, `empireNameOf`), `app/src/vp.ts`
//! (`buildTracks`), `app/src/score.ts` (`isScoreGame`, `teamScores`), `app/src/diplomacy.ts` (`otherTeam`,
//! `diplomacySlot`, `queueDiplomacy`, `incomingOffers`, `offerSettledBy`, `callEnding`, `warDeclaration`),
//! `app/src/deals.ts` (`promisedGold`, `canGiftTo`, `giftRecipient`), `app/src/quickTrade.ts`
//! (`relationMisfit`) and the diplomacy part of `app/src/turnFlow.ts::pendingDecisions`.
//!
//! The parity test `app/src/client.wasm.test.ts` checks the offers and calls left to answer against the TS.

use legatum_core::diplomacy::{
    DiplomaticAction, PeaceProposal, ProposalId, Relation, RelationState, TreatyKind, WarCall,
};
pub use legatum_core::diplomacy::{plural_name, plural_people};
use legatum_core::view::{PlayerPublic, PlayerView, TeamStanding};
use legatum_core::{Faction, Order, PlayerId, TeamId};
use serde::Serialize;

/// Whether `team` is a rival this seat has not met (TS `unmetTeam`): not met, and no War, Alliance or Peace truce
/// with it. Such an empire shows only its VP: no name, crest, treaty or numbers. (The TS reads a view with no
/// contact record at all as every empire met; a view from the core always carries the record.)
pub fn unmet_team(view: &PlayerView, team: TeamId) -> bool {
    if team == view.team {
        return false;
    }
    let d = &view.diplomacy;
    if d.met.contains(&team) {
        return false;
    }
    !d.relations.iter().any(|r| {
        (r.state == RelationState::War
            || r.state == RelationState::Alliance
            || r.guarantee_until > 0)
            && r.between(team, view.team)
    })
}

/// Whether the map hides this player's people and colour (TS `unmetSeats`): not met yet, while the game goes on.
pub fn people_hidden(view: &PlayerView, p: &PlayerPublic) -> bool {
    !view.finished && unmet_team(view, p.team)
}

/// The empire's name everywhere (TS `empireNameOf`): its peoples joined with " & ", a player's own name added
/// when another team plays the same people.
pub fn empire_name(view: &PlayerView, team: TeamId) -> String {
    let members: Vec<&PlayerPublic> = view.players.iter().filter(|p| p.team == team).collect();
    if members.is_empty() {
        return format!("Team {}", team.0);
    }
    members
        .iter()
        .map(|p| player_name(view, p))
        .collect::<Vec<_>>()
        .join(" & ")
}

/// The present-tense verb after an empire's or team's name (TS `verbFor`): "Rome offers", "Mongols offer".
pub fn verb_for(name: &str, verb: &str) -> String {
    if plural_name(name) {
        verb.into()
    } else {
        format!("{verb}s")
    }
}

/// One empire's name (TS `empireOfPlayer`): its people, with the player's own name when another team plays the
/// same people.
pub fn player_name(view: &PlayerView, p: &PlayerPublic) -> String {
    let people = legatum_core::data::faction_name(p.faction);
    match twin_seat(view, p) {
        Some(seat) => format!("{people} · {seat}"),
        None => people.to_string(),
    }
}

/// The seat name that tells an empire from another team's of the same people ("AI 2"), or none when no other team
/// plays it (TS `twinSeat`).
pub fn twin_seat<'a>(view: &PlayerView, p: &'a PlayerPublic) -> Option<&'a str> {
    let twin = view
        .players
        .iter()
        .any(|o| o.id != p.id && o.team != p.team && o.faction == p.faction);
    (twin && p.name != legatum_core::data::faction_name(p.faction)).then_some(p.name.as_str())
}

/// The relation between the viewer's team and `team`, if any (TS `relationWith`).
pub fn relation_with(view: &PlayerView, team: TeamId) -> Option<&Relation> {
    view.diplomacy
        .relations
        .iter()
        .find(|r| r.between(view.team, team))
}

/// Whether the viewer's team and `team` have Open Borders (TS `bordersOpen`).
pub fn borders_open(view: &PlayerView, team: TeamId) -> bool {
    let pair = if view.team < team {
        (view.team, team)
    } else {
        (team, view.team)
    };
    view.diplomacy.open_borders.contains(&pair)
}

/// "Peace", "Open Borders", "an Alliance" as a treaty reads in a sentence's object (TS `treatyLabel`).
pub fn treaty_name(kind: TreatyKind) -> &'static str {
    match kind {
        TreatyKind::Peace => "Peace",
        TreatyKind::Alliance => "Alliance",
        TreatyKind::OpenBorders => "Open Borders",
        TreatyKind::Trade => "Trade",
    }
}

fn living(view: &PlayerView, team: TeamId) -> bool {
    view.players.iter().any(|p| p.team == team && p.alive)
}

fn no_gold(view: &PlayerView, player: PlayerId) -> bool {
    view.players
        .iter()
        .find(|p| p.id == player)
        .is_some_and(|p| {
            legatum_core::data::no_gold_rules(view.rule_experiments.faction_rules_off, p.faction)
        })
}

/// A team in the race, best first (TS `buildTracks` with `aliveOnly`, and `teamScores` in a score game).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RaceTeam {
    pub team: TeamId,
    pub you: bool,
    /// A rival not met yet: only its VP (or score) is public.
    pub unmet: bool,
    pub vp: u32,
    pub target: u32,
    /// 1-based; ties share a rank.
    pub rank: u32,
    /// A score (Blitz) game's score: the highest at the turn limit wins.
    pub score: Option<u32>,
    /// Turns held at the target, and the turns it must be held to win.
    pub hold: Option<(u32, u32)>,
    pub factions: Vec<Faction>,
    /// Whose painting stands for the team: its first living member's people (TS `VpRow.members[0]`), none when unmet.
    pub face: Option<Faction>,
}

/// A score game: the view carries every empire's score parts (TS `isScoreGame`).
pub fn is_score_game(view: &PlayerView) -> bool {
    view.players.iter().any(|p| !p.score.is_empty())
}

/// The living teams (and yours), best first: in a VP game by progress toward each team's own target, then VP,
/// then team id (TS `buildTracks`); in a score game by score, then VP, then citizens (TS `teamScores`).
pub fn race(view: &PlayerView) -> Vec<RaceTeam> {
    ranked_race(view, is_score_game(view), false)
}

/// The race by VP in every game, a score game too: what the Age score check ranks by (TS `buildVpModel`).
pub fn vp_race(view: &PlayerView) -> Vec<RaceTeam> {
    ranked_race(view, false, false)
}

/// Every team, eliminated ones too: the end screens' standings (TS `buildTracks` without `aliveOnly`), and with
/// `score_game` `teamScores`, where eliminated teams come last.
pub fn final_race(view: &PlayerView, score_game: bool) -> Vec<RaceTeam> {
    ranked_race(view, score_game, true)
}

fn ranked_race(view: &PlayerView, score_game: bool, eliminated: bool) -> Vec<RaceTeam> {
    let members = |s: &TeamStanding| -> Vec<&PlayerPublic> {
        s.members
            .iter()
            .filter_map(|m| view.players.iter().find(|p| p.id == *m))
            .collect()
    };
    let alive = |team: TeamId| view.players.iter().any(|p| p.team == team && p.alive);
    let score_of = |s: &TeamStanding| -> (u32, u32) {
        let mut points = 0;
        let mut citizens = 0;
        for m in members(s) {
            for (part, n, pts) in &m.score {
                points += pts;
                if matches!(part, legatum_core::scoring::ScorePart::Citizens) {
                    citizens += n;
                }
            }
        }
        (points, citizens)
    };
    let mut rows: Vec<(RaceTeam, u32)> = view
        .standings
        .iter()
        .filter(|s| eliminated || s.team == view.team || alive(s.team))
        .map(|s| {
            let (points, citizens) = score_of(s);
            let unmet = unmet_team(view, s.team);
            let players = members(s);
            let first = players.iter().find(|p| p.alive).or(players.first());
            (
                RaceTeam {
                    team: s.team,
                    you: s.team == view.team,
                    unmet,
                    vp: s.vp,
                    target: s.target,
                    rank: 0,
                    score: score_game.then_some(points),
                    hold: s.victory_hold.map(|h| (h.turns_held, h.turns_needed)),
                    face: first.filter(|_| !unmet).map(|p| p.faction),
                    factions: players.iter().map(|p| p.faction).collect(),
                },
                citizens,
            )
        })
        .collect();
    // Progress as a fraction vp/target, compared without rounding: a/b > c/d when a·d > c·b (a target of 0 is 0).
    let progress = |r: &RaceTeam| -> (u64, u64) {
        if r.target == 0 {
            (0, 1)
        } else {
            (r.vp.min(r.target) as u64, r.target as u64)
        }
    };
    let cmp_progress = |a: &RaceTeam, b: &RaceTeam| {
        let (an, ad) = progress(a);
        let (bn, bd) = progress(b);
        (bn * ad).cmp(&(an * bd))
    };
    if score_game {
        rows.sort_by(|(a, ac), (b, bc)| {
            alive(b.team)
                .cmp(&alive(a.team))
                .then(b.score.cmp(&a.score))
                .then(b.vp.cmp(&a.vp))
                .then(bc.cmp(ac))
                .then(a.team.cmp(&b.team))
        });
    } else {
        rows.sort_by(|(a, _), (b, _)| {
            cmp_progress(a, b)
                .then(b.vp.cmp(&a.vp))
                .then(a.team.cmp(&b.team))
        });
    }
    let mut out: Vec<RaceTeam> = Vec::with_capacity(rows.len());
    let mut prev_citizens = 0;
    for (i, (mut row, citizens)) in rows.into_iter().enumerate() {
        let tied = out.last().is_some_and(|p: &RaceTeam| {
            if score_game {
                alive(p.team) == alive(row.team)
                    && p.score == row.score
                    && p.vp == row.vp
                    && prev_citizens == citizens
            } else {
                cmp_progress(p, &row).is_eq() && p.vp == row.vp
            }
        });
        row.rank = if tied {
            out.last().map_or(1, |p| p.rank)
        } else {
            i as u32 + 1
        };
        prev_citizens = citizens;
        out.push(row);
    }
    out
}

/// The team a diplomatic order is about (TS `otherTeam`): a call's answer is about the ally that called.
pub fn other_team(view: &PlayerView, order: &Order) -> Option<TeamId> {
    match order {
        Order::BreakTreaty { with, .. } => Some(*with),
        Order::DeclareWar { against, .. } => Some(*against),
        Order::ProposeTreaty { to, .. } => Some(*to),
        Order::RespondToProposal { proposal, .. } | Order::WithdrawProposal { proposal } => {
            if let Some(call) = view.diplomacy.calls.iter().find(|c| c.id == *proposal) {
                return Some(call.ally);
            }
            view.diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map(|p| view.diplomacy.counterparty(p, view.team))
        }
        _ => None,
    }
}

/// One ordinary diplomatic order per empire per turn, and one answer per call to arms (TS `diplomacySlot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Team(TeamId),
    Call(ProposalId),
}

pub fn diplomacy_slot(view: &PlayerView, order: &Order) -> Option<Slot> {
    if let Order::RespondToProposal { proposal, .. } = order
        && view.diplomacy.calls.iter().any(|c| c.id == *proposal)
    {
        return Some(Slot::Call(*proposal));
    }
    other_team(view, order).map(Slot::Team)
}

/// War and leaving an Alliance end every offer between the two teams when the turn resolves (TS `endsOffers`).
pub fn ends_offers(order: &Order) -> bool {
    match order {
        Order::DeclareWar { .. } => true,
        Order::BreakTreaty { agreement, .. } => {
            *agreement != legatum_core::diplomacy::Agreement::OpenBorders
        }
        _ => false,
    }
}

/// Queue a diplomatic order, replacing the one already queued in its slot (TS `queueDiplomacy`). Declining an
/// offer from an empire this plan already declares War on (or leaves) changes nothing: that order ends the offer.
pub fn queue_diplomacy(view: &PlayerView, orders: &[Order], order: Order) -> Vec<Order> {
    let slot = diplomacy_slot(view, &order);
    if let (Order::RespondToProposal { accept: false, .. }, Some(Slot::Team(team))) = (&order, slot)
        && orders
            .iter()
            .any(|o| ends_offers(o) && other_team(view, o) == Some(team))
    {
        return orders.to_vec();
    }
    let mut out: Vec<Order> = orders
        .iter()
        .filter(|o| slot.is_none() || diplomacy_slot(view, o) != slot)
        .cloned()
        .collect();
    out.push(order);
    out
}

/// Offers waiting for this team's answer (TS `incomingOffers`).
pub fn incoming_offers(view: &PlayerView) -> Vec<&PeaceProposal> {
    view.diplomacy
        .proposals
        .iter()
        .filter(|p| {
            if p.needs.is_empty() {
                p.to == view.team
            } else {
                p.needs.contains(&view.team)
            }
        })
        .collect()
}

/// The whole team's queued orders in seat order (TS `withLocalDiplomacy`): `orders` for this seat, and the diplomacy
/// the view shares from its teammates.
pub fn team_orders<'o>(view: &'o PlayerView, orders: &'o [Order]) -> Vec<&'o Order> {
    let queued = &view.diplomacy.queued;
    let theirs = |before: bool| {
        queued
            .iter()
            .filter(move |q| q.player != view.me && (q.player < view.me) == before)
            .map(|q| &q.order)
    };
    theirs(true).chain(orders).chain(theirs(false)).collect()
}

/// The team's queued War or exit toward the sender of offer `p`, which ends it whatever the reply (TS `offerEnding`).
pub fn offer_ending<'o>(
    view: &PlayerView,
    team_orders: &[&'o Order],
    p: &PeaceProposal,
) -> Option<&'o Order> {
    let other = view.diplomacy.counterparty(p, view.team);
    team_orders
        .iter()
        .copied()
        .find(|o| ends_offers(o) && other_team(view, o) == Some(other))
}

/// The team's queued order that makes a call to arms lapse before it could be answered (TS `callEnding`): a War on
/// the ally or the target, one that brings the target in, or leaving the ally. Only the first order in each slot counts.
pub fn call_ending<'o>(
    view: &PlayerView,
    team_orders: &[&'o Order],
    call: &WarCall,
) -> Option<&'o Order> {
    let slots = team_orders.iter().filter_map(|o| diplomacy_slot(view, o));
    [Slot::Team(call.ally), Slot::Team(call.target)]
        .into_iter()
        .chain(slots)
        .filter_map(|slot| {
            let mut in_slot = team_orders.iter().copied();
            in_slot.find(|o| diplomacy_slot(view, o) == Some(slot))
        })
        .find(|o| ends_call(view, o, call))
}

/// Another call the team plans to join that brings War with this call's target first, so joining this one too would do
/// nothing (the earlier-Join case of TS `joinLapse`): calls resolve by id, and an ended call is never joined.
pub fn joined_first<'v>(
    view: &'v PlayerView,
    team_orders: &[&Order],
    call: &WarCall,
) -> Option<&'v WarCall> {
    let will_join = |c: &WarCall| {
        let reply = team_orders.iter().find_map(|o| match o {
            Order::RespondToProposal {
                proposal, accept, ..
            } if *proposal == c.id => Some(*accept),
            _ => None,
        });
        reply == Some(true) && call_ending(view, team_orders, c).is_none()
    };
    let brings_target = |c: &WarCall| {
        let join = Order::RespondToProposal {
            proposal: c.id,
            accept: true,
            explanation: None,
        };
        c.target == call.target || brings_war(view, &join, call.target)
    };
    let calls = view.diplomacy.calls.iter();
    calls
        .filter(|c| c.id < call.id && will_join(c) && brings_target(c))
        .min_by_key(|c| c.id)
}

fn ends_call(view: &PlayerView, order: &Order, call: &WarCall) -> bool {
    match order {
        Order::DeclareWar { against, .. } => {
            *against == call.ally || *against == call.target || brings_war(view, order, call.target)
        }
        Order::BreakTreaty { with, .. } => ends_offers(order) && *with == call.ally,
        _ => false,
    }
}

/// `order` also puts you at War with `team`, as a defender of the empire it names (TS `bringsWar`).
fn brings_war(view: &PlayerView, order: &Order, team: TeamId) -> bool {
    let action = view.diplomacy.actions.iter().find(|a| a.order == *order);
    action.is_some_and(|a| {
        a.new_wars.iter().any(|w| {
            (w.team == team && w.enemy == view.team) || (w.team == view.team && w.enemy == team)
        })
    })
}

/// An offer or a call to arms still waiting for an answer this turn: the id to answer and the empire it is from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub id: ProposalId,
    pub team: TeamId,
    pub call: bool,
}

/// The offers, then the calls to arms, left to answer, by id (the diplomacy part of TS `pendingDecisions`).
pub fn waiting_answers(view: &PlayerView, orders: &[Order]) -> Vec<Waiting> {
    let team_orders = team_orders(view, orders);
    let replied = |id: ProposalId| {
        team_orders
            .iter()
            .any(|o| matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == id))
    };
    let mut offers: Vec<&PeaceProposal> = incoming_offers(view)
        .into_iter()
        .filter(|p| !replied(p.id) && offer_ending(view, &team_orders, p).is_none())
        .collect();
    offers.sort_by_key(|p| p.id);
    let mut calls: Vec<&WarCall> = view
        .diplomacy
        .calls
        .iter()
        .filter(|c| {
            !replied(c.id)
                && call_ending(view, &team_orders, c).is_none()
                && joined_first(view, &team_orders, c).is_none()
        })
        .collect();
    calls.sort_by_key(|c| c.id);
    offers
        .into_iter()
        .map(|p| Waiting {
            id: p.id,
            team: view.diplomacy.counterparty(p, view.team),
            call: false,
        })
        .chain(calls.into_iter().map(|c| Waiting {
            id: c.id,
            team: c.ally,
            call: true,
        }))
        .collect()
}

/// An offer's Gold from the viewer's side: positive the viewer receives it, negative the viewer pays
/// (TS `goldForViewer`).
pub fn gold_for_viewer(view: &PlayerView, p: &PeaceProposal) -> i32 {
    if p.from == view.team { -p.gold } else { p.gold }
}

/// Gold that queued orders already promise (TS `promisedGold`): gifts, offers you pay for, accepting an offer
/// that asks you for Gold, and Byzantium's city purchase.
pub fn promised_gold(view: &PlayerView, orders: &[Order]) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::GiveGold { amount, .. } => *amount,
            Order::BuyCity { city } => view
                .city_buys
                .iter()
                .find(|b| b.city == *city && b.buyer == view.me)
                .map_or(0, |b| b.price),
            Order::ProposeTreaty { gold, .. } => (*gold).max(0),
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map_or(0, |p| (-gold_for_viewer(view, p)).max(0)),
            _ => 0,
        })
        .sum()
}

/// The Gold a queued Age card payment takes this turn: its price when the card costs Gold (a Tribute), else 0. The
/// core pays it with the turn's actions (`objectives::pay`), before gifts (`gifts::apply_gifts`).
pub fn age_gold(view: &PlayerView, orders: &[Order]) -> i32 {
    let Some(era) = orders.iter().find_map(crate::age_cards::pay_era) else {
        return 0;
    };
    match view
        .eras
        .iter()
        .find(|e| e.era == era)
        .and_then(|e| e.objectives.first())
        .and_then(|c| c.price.as_ref())
    {
        Some(legatum_core::objectives::Price::Gold { amount }) => {
            i32::try_from(*amount).unwrap_or(i32::MAX)
        }
        _ => 0,
    }
}

/// The Gold left to promise: the treasury less this turn's purchases (unit upgrades, items and tiles bought; and
/// Siege upgrades, which the native screens cannot queue), a queued Gold Age card (`age_gold`), both paid before
/// gifts (`gifts::apply_gifts`), and what queued orders already promise (TS `freeGold`, whose `goldAfterPurchases`
/// counts the same purchases).
pub fn free_gold(view: &PlayerView, orders: &[Order]) -> i32 {
    let purchases: Vec<Order> = orders
        .iter()
        .filter(|o| {
            matches!(
                o,
                Order::UpgradeUnit { .. } | Order::BuyItem { .. } | Order::BuyTile { .. }
            )
        })
        .cloned()
        .collect();
    view.economy.gold
        - crate::purchase::spent_elsewhere(view, &purchases, None)
        - age_gold(view, orders)
        - promised_gold(view, orders)
}

/// The empire on `team` a gift goes to: its first living member that uses Gold (TS `giftRecipient`).
pub fn gift_recipient(view: &PlayerView, team: TeamId) -> Option<PlayerId> {
    view.players
        .iter()
        .find(|p| p.team == team && p.alive && !no_gold(view, p.id))
        .map(|p| p.id)
}

/// A gift to `team` is possible: deals on, met, not at War, and both sides use Gold (TS `canGiftTo`).
pub fn can_gift_to(view: &PlayerView, team: TeamId) -> bool {
    if !view.diplomacy.deals || team == view.team || no_gold(view, view.me) {
        return false;
    }
    if gift_recipient(view, team).is_none() {
        return false;
    }
    view.diplomacy.met.contains(&team)
        && relation_with(view, team).is_some_and(|r| r.state != RelationState::War)
}

/// When a gift arrives, in the Guide's words (TS `deals.ts::GIFT_ARRIVES`).
pub const GIFT_ARRIVES: &str = "It arrives next turn, after this turn’s purchases.";

/// Your living teammates Gold can go to, in seat order (TS `GiveGold.tsx::TeamGifts`): none when you use no Gold or
/// the game is over, and never a teammate who uses none.
pub fn gift_teammates(view: &PlayerView) -> Vec<PlayerId> {
    if no_gold(view, view.me) || view.finished {
        return Vec::new();
    }
    view.players
        .iter()
        .filter(|p| p.team == view.team && p.id != view.me && p.alive && !no_gold(view, p.id))
        .map(|p| p.id)
        .collect()
}

/// What a gift of `amount` to `to` leaves: the Gold you keep, and theirs after it (TS `giftForecast`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct GiftForecast {
    pub keep: i32,
    pub theirs: Option<i32>,
}

pub fn gift_forecast(
    view: &PlayerView,
    to: PlayerId,
    amount: i32,
    orders: &[Order],
) -> GiftForecast {
    GiftForecast {
        keep: free_gold(view, orders) - amount,
        theirs: view
            .players
            .iter()
            .find(|p| p.id == to)
            .map(|p| p.gold + amount),
    }
}

/// The viewer uses Gold (not the Inca's moneyless Mit'a).
pub fn uses_gold(view: &PlayerView) -> bool {
    !no_gold(view, view.me)
}

/// The orders declare War on `team` this turn, whenever that War starts.
pub fn war_queued(orders: &[Order], team: TeamId) -> bool {
    orders
        .iter()
        .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team))
}

/// TS `warQueuedNow`: War on `team` is queued and starts this turn, so attacks on them land.
pub fn war_queued_now(view: &PlayerView, orders: &[Order], team: TeamId) -> bool {
    war_declaration(view, team).is_ok_and(|a| a.effective_turn == view.turn)
        && war_queued(orders, team)
}

/// TS `queuedWarTeams`: the teams this turn's queued War declarations put at War before the attacks resolve (#2099):
/// each surprise war's target and the allies who defend it at once.
pub fn queued_war_teams(view: &PlayerView, orders: &[Order]) -> Vec<TeamId> {
    let mut out = Vec::new();
    for o in orders {
        let Order::DeclareWar { against, .. } = *o else {
            continue;
        };
        if out.contains(&against) || !war_queued_now(view, orders, against) {
            continue;
        }
        out.push(against);
        if let Ok(a) = war_declaration(view, against) {
            for w in &a.new_wars {
                if w.enemy == view.team && !out.contains(&w.team) {
                    out.push(w.team);
                }
            }
        }
    }
    out
}

/// TS `withQueuedWars`: `view` with this turn's queued surprise wars in force (core `project_wars_on_view`), or None
/// when none is queued.
pub fn with_queued_wars(view: &PlayerView, orders: &[Order]) -> Option<PlayerView> {
    let teams = queued_war_teams(view, orders);
    (!teams.is_empty()).then(|| {
        let mut v = view.clone();
        legatum_core::forecast::project_wars_on_view(&mut v, &teams);
        v
    })
}

/// The declaration an attack on `team` needs (TS `warDeclaration`): the plain one, or the paid breach when a
/// treaty protects them; else why War cannot be declared now.
pub fn war_declaration(view: &PlayerView, team: TeamId) -> Result<&DiplomaticAction, String> {
    let all: Vec<&DiplomaticAction> = view
        .diplomacy
        .actions
        .iter()
        .filter(|a| matches!(a.order, Order::DeclareWar { against, .. } if against == team))
        .collect();
    let plain = all
        .iter()
        .find(|a| matches!(a.order, Order::DeclareWar { breach: false, .. }));
    let breach = all
        .iter()
        .find(|a| matches!(a.order, Order::DeclareWar { breach: true, .. }));
    if let Some(a) = plain
        && a.blocked_reason.is_none()
    {
        return Ok(a);
    }
    let security = relation_with(view, team).is_some_and(|r| r.security.is_some());
    if security
        && let Some(a) = breach
        && a.blocked_reason.is_none()
    {
        return Ok(a);
    }
    let reason = |a: Option<&&&DiplomaticAction>| a.and_then(|a| a.blocked_reason.clone());
    Err(if security {
        reason(breach.as_ref())
    } else {
        None
    }
    .or_else(|| reason(plain.as_ref()))
    .or_else(|| reason(breach.as_ref()))
    .unwrap_or_else(|| "War cannot be declared on this team now.".into()))
}

/// The treaty already holds, or the relation rules it out (TS `relationMisfit`).
pub fn relation_misfit(view: &PlayerView, team: TeamId, kind: TreatyKind) -> Option<&'static str> {
    let state = relation_with(view, team).map(|r| r.state);
    match kind {
        TreatyKind::OpenBorders => match state {
            Some(RelationState::Alliance) => {
                Some("Borders are already open through your Alliance.")
            }
            _ if borders_open(view, team) => Some("Borders are already open."),
            Some(RelationState::War) => Some("At War: make Peace first."),
            _ => None,
        },
        TreatyKind::Peace => match state {
            Some(RelationState::Alliance) => Some("Already allied."),
            Some(RelationState::Peace) => Some("Already at Peace."),
            _ => None,
        },
        TreatyKind::Alliance => match state {
            Some(RelationState::Alliance) => Some("Already allied."),
            Some(RelationState::War) => Some("At War: make Peace first."),
            _ => None,
        },
        TreatyKind::Trade => match state {
            Some(RelationState::War) => Some("At War: make Peace first."),
            _ => None,
        },
    }
}

/// The AI seat that answers offers to `team` (TS `aiDealTarget`): its first living member, when every living
/// member is an AI.
pub fn ai_deal_target(view: &PlayerView, team: TeamId) -> Option<PlayerId> {
    let living: Vec<&PlayerPublic> = view
        .players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .collect();
    (!living.is_empty() && living.iter().all(|p| !p.is_human)).then(|| living[0].id)
}

/// Whether `team` is a living rival.
pub fn living_rival(view: &PlayerView, team: TeamId) -> bool {
    team != view.team && living(view, team)
}
