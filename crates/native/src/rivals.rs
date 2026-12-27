//! The victory race and diplomacy on the native screens (`plans/native-client.md` Phase 2b): the Rivals page (living teams ranked, Peace or War in words, empires not met yet
//! "Unknown"), and one empire's page (where you stand, offers to answer, what it would agree to now with its
//! price from your side, Give Gold, a treaty's ending, and Declare War last). The rules and the order slots are
//! `legatum_client::diplomacy`; this module turns them into what SwiftUI draws, in the web's words
//! (`app/src/mobile/pages/race/`, `diplomacyTerms.ts`, `quickTrade.ts`).

use legatum_client::diplomacy::{
    Slot, borders_open, call_ending, can_gift_to, diplomacy_slot, empire_name, free_gold,
    gift_recipient, gold_for_viewer, incoming_offers, is_score_game, joined_first, offer_ending,
    player_name, race, relation_misfit, relation_with, team_orders, treaty_name, unmet_team,
    uses_gold, verb_for, war_declaration,
};
use legatum_client::report::{cap, with_the};
use legatum_core::diplomacy::{
    Agreement, BETRAYAL_TURNS, DiplomaticAction, ProposalId, RelationState, TreatyKind, WarCall,
    possessive_of,
};
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, PlayerId, TeamId};
use serde::{Deserialize, Serialize};

/// An AI that would not take an offer, at any price, says so in these words.
pub const REFUSED: &str = "Would not accept right now.";

/// An AI's price for an offer (`Game::suggest_deal_gold_json`): the Gold at which it accepts (positive: you pay).
#[derive(Clone, Debug, Deserialize)]
pub struct Quote {
    pub acceptable: bool,
    pub gold: i32,
    #[serde(default)]
    pub affordable: bool,
    #[serde(default)]
    pub no_answer: bool,
    #[serde(default)]
    pub unavailable: bool,
    #[serde(default)]
    pub reason: Option<String>,
    /// No price can be asked here (an online game on the phone): the offer row is blocked with `reason`, not refused.
    #[serde(skip)]
    pub blocked: bool,
}

/// The Rivals page: one row per living team, best first, unmet 0-VP rivals that share a target folded into one.
#[derive(Debug, Serialize)]
pub struct RivalsPage {
    pub score_game: bool,
    pub rows: Vec<RivalRow>,
    /// The coalition's call against a runaway leader, in the dock (`crate::deal::coalition_dock`).
    pub coalition: Option<crate::deal::CoalitionDock>,
    /// "Score ledger" ("VP ledger" in a score game): what your own row opens.
    pub ledger: &'static str,
    /// Your living teammates a gift can reach (Your team).
    pub team: Vec<crate::session::team::TeammateRow>,
    /// Your Age card that can be paid now, under your own row; it opens the card's Pay page.
    pub age_card: Option<crate::session::team::RaceCard>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum RivalRow {
    Team {
        team: TeamId,
        /// "You", the empire's name, or "Unknown".
        name: String,
        /// Whose painting the row shows; none for an empire not met yet.
        faction: Option<Faction>,
        you: bool,
        unmet: bool,
        vp: u32,
        target: u32,
        /// "3rd"; none while VP are tied at 0.
        rank: Option<String>,
        score: Option<u32>,
        /// "Peace", "War" or "Alliance" (none for you and for an unknown empire).
        relation: Option<&'static str>,
        /// "Holding the target: 2 of 3 turns".
        hold: Option<String>,
        /// An offer or call from them waits for your answer.
        waiting: bool,
        /// What you queued toward them this turn, in a few words ("War declared", "Peace offered").
        queued: Option<String>,
        /// A tap opens its empire page (a met rival).
        opens: bool,
    },
    /// Several empires not met yet, at 0 VP with the same target: "? 3 empires · Not met yet".
    Fold { count: u32, target: u32 },
}

const ORDINAL: [&str; 8] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th"];

pub(crate) fn rank_word(rank: u32) -> String {
    ORDINAL
        .get(rank.saturating_sub(1) as usize)
        .map_or_else(|| format!("#{rank}"), |s| s.to_string())
}

fn relation_word(state: RelationState) -> &'static str {
    match state {
        RelationState::Peace => "Peace",
        RelationState::War => "War",
        RelationState::Alliance => "Alliance",
    }
}

/// What is queued toward `team` this turn, in a few words.
fn queued_word(view: &PlayerView, orders: &[Order], team: TeamId) -> Option<String> {
    let order = orders
        .iter()
        .find(|o| diplomacy_slot(view, o) == Some(Slot::Team(team)))?;
    Some(match order {
        Order::DeclareWar { .. } => "Declaring War".into(),
        Order::ProposeTreaty { kind, .. } => format!("Offering {}", treaty_name(*kind)),
        Order::BreakTreaty {
            agreement: Agreement::Security,
            ..
        } => "Leaving the Alliance".into(),
        Order::BreakTreaty { .. } => "Closing borders".into(),
        Order::RespondToProposal { accept: true, .. } => "Accepting their offer".into(),
        Order::RespondToProposal { .. } => "Declining their offer".into(),
        _ => return None,
    })
}

/// What a new order toward `team` would replace (one diplomatic order per empire a turn), said before the tap:
/// "Replaces your Peace offer". None when the slot is free or holds this very order.
pub(crate) fn replaces(
    view: &PlayerView,
    orders: &[Order],
    team: TeamId,
    this: &Order,
) -> Option<String> {
    let queued = orders
        .iter()
        .find(|o| diplomacy_slot(view, o) == Some(Slot::Team(team)))?;
    if legatum_core::diplomacy::same_action(queued, this) {
        return None;
    }
    if let (Order::ProposeTreaty { kind: a, .. }, Order::ProposeTreaty { kind: b, .. }) =
        (queued, this)
        && a == b
    {
        return None;
    }
    Some(match queued {
        Order::DeclareWar { .. } => "Replaces your declaration of War.".into(),
        Order::ProposeTreaty { kind, .. } => {
            format!("Replaces your {} offer.", treaty_name(*kind))
        }
        Order::BreakTreaty {
            agreement: Agreement::Security,
            ..
        } => "Replaces leaving the Alliance.".into(),
        Order::BreakTreaty { .. } => "Replaces closing borders.".into(),
        Order::RespondToProposal { .. } => "Replaces your answer to their offer.".into(),
        _ => return None,
    })
}

pub fn rivals_page(view: &PlayerView, orders: &[Order]) -> RivalsPage {
    let rows = race(view);
    let score_game = is_score_game(view);
    let zero_ties = rows.iter().filter(|r| r.vp == 0).count() > 1;
    let waiting = legatum_client::diplomacy::waiting_answers(view, orders);
    // Unmet rivals at 0 VP that share a target fold into one row (TS `unmetFolds`; not in a score game).
    let folds = |target: u32| {
        rows.iter()
            .filter(|r| !score_game && r.unmet && r.vp == 0 && !r.you && r.target == target)
            .count()
    };
    let mut out = Vec::new();
    let mut folded: Vec<u32> = Vec::new();
    for r in &rows {
        let in_fold = !score_game && r.unmet && r.vp == 0 && !r.you && folds(r.target) > 1;
        if in_fold {
            if !folded.contains(&r.target) {
                folded.push(r.target);
                let count = rows
                    .iter()
                    .filter(|x| x.unmet && x.vp == 0 && !x.you && x.target == r.target)
                    .map(|x| x.factions.len() as u32)
                    .sum();
                out.push(RivalRow::Fold {
                    count,
                    target: r.target,
                });
            }
            continue;
        }
        let name = if r.you {
            "You".to_string()
        } else if r.unmet {
            "Unknown".to_string()
        } else {
            empire_name(view, r.team)
        };
        out.push(RivalRow::Team {
            team: r.team,
            name,
            faction: r.face,
            you: r.you,
            unmet: r.unmet,
            vp: r.vp,
            target: r.target,
            rank: (score_game || !(r.vp == 0 && zero_ties)).then(|| rank_word(r.rank)),
            score: r.score,
            relation: (!r.you && !r.unmet)
                .then(|| relation_with(view, r.team).map(|x| relation_word(x.state)))
                .flatten(),
            hold: r
                .hold
                .map(|(held, needed)| format!("Holding the target: {held} of {needed} turns")),
            waiting: !view.finished && waiting.iter().any(|w| w.team == r.team),
            queued: (!r.you && !r.unmet)
                .then(|| queued_word(view, orders, r.team))
                .flatten(),
            opens: !r.you && !r.unmet,
        });
    }
    RivalsPage {
        score_game,
        team: crate::session::team::teammate_rows(view, orders),
        age_card: crate::session::team::race_card(view, orders),
        rows: out,
        coalition: crate::deal::coalition_dock(view, orders),
        ledger: if score_game {
            "VP ledger"
        } else {
            "Score ledger"
        },
    }
}

/// An offer to an AI empire in an online game: the phone cannot ask the host for the AI's price yet.
pub const NO_LIVE_PRICE: &str = "No live price in online games.";

/// One met rival's page.
#[derive(Debug, Serialize)]
pub struct EmpirePage {
    pub team: TeamId,
    pub name: String,
    /// Whose painting the page shows.
    pub faction: Option<Faction>,
    pub vp: u32,
    pub target: u32,
    pub rank: Option<String>,
    pub score: Option<u32>,
    /// "Peace", "War" or "Alliance".
    pub relation: &'static str,
    pub open_borders: bool,
    /// Where you stand, in a sentence or two.
    pub relation_lines: Vec<String>,
    pub stats: Stats,
    /// Offers and calls to arms from them, to answer.
    pub answers: Vec<AnswerCard>,
    /// Your offers still waiting for their answer.
    pub sent: Vec<String>,
    /// What you can offer them now, each with its price from your side.
    pub offers: Vec<OfferRow>,
    /// Said once under the offers' heading instead of on every row (`NO_LIVE_PRICE`).
    pub offers_note: Option<&'static str>,
    pub gift: Option<Gift>,
    /// Leaving an Alliance, closing borders.
    pub endings: Vec<EndingRow>,
    /// Declare War, last; none while at War.
    pub war: Option<WarRow>,
    /// An agreement can be drafted on the deal table now (the dock's Make a deal).
    pub can_deal: bool,
    /// A deal queued to them with terms the offer rows don't show (a Trade, Gold a turn, leases).
    pub deal_queued: Option<QueuedDeal>,
}

impl EmpirePage {
    /// The id of the first unanswered, non-ended offer or call to arms waiting in the dock.
    pub fn waiting_id(&self) -> Option<ProposalId> {
        self.answers
            .iter()
            .find(|c| c.answered.is_none() && !c.ended)
            .map(|c| c.id)
    }
}

/// A queued deal's trace: "Offering Trade" over "You give 40 Gold; they give 2 Iron", the full sentence spoken.
#[derive(Debug, Serialize)]
pub struct QueuedDeal {
    pub text: String,
    pub detail: Option<String>,
    /// "Offering Trade: you give 40 Gold; they give 2 Iron for 30 turns".
    pub spoken: String,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    /// None when you play without Gold.
    pub gold: Option<i32>,
    pub army: i32,
    /// Their army is at least 1.5 times yours.
    pub strong: bool,
    pub cities: u32,
    pub science: i32,
}

#[derive(Debug, Serialize)]
pub struct AnswerCard {
    pub id: ProposalId,
    pub call: bool,
    /// "Sparta offers Peace".
    pub title: String,
    /// Its Gold from your side, when you must answer by; once `ended`, only why.
    pub lines: Vec<String>,
    pub accept: String,
    /// Your queued answer: true accepted, false declined.
    pub answered: Option<bool>,
    /// The queued answer in words ("Accept Peace: when you end the turn").
    pub answered_line: Option<String>,
    /// The queued Join will do nothing: its line says why, with an alert mark instead of the check.
    pub lapses: bool,
    /// Accepting replaces the order queued toward them.
    pub replaces: Option<String>,
    /// Your team's queued War or exit already ends it: there is nothing to answer (the web's `EndedNote`).
    pub ended: bool,
}

#[derive(Debug, Serialize)]
pub struct OfferRow {
    pub kind: TreatyKind,
    /// "Peace", "Alliance", "Open Borders".
    pub name: String,
    /// "willing" (they would agree), "ask" (a human empire: they decide), "refused", "blocked" (can't be offered
    /// now) or "queued" (offered when you end the turn).
    pub state: &'static str,
    /// "Free", "They pay 40 Gold", "You pay 80 Gold", or an Alliance's upkeep when it asks no Gold ("You pay 3 Gold a
    /// turn"): an Alliance is never "Free".
    pub price: Option<String>,
    /// "gain", "cost" or "free".
    pub tone: Option<&'static str>,
    /// Why not, or what comes with it ("Joins you to the war against Rome.").
    pub note: Option<String>,
    /// An Alliance's upkeep beside a Gold price, in the cost colour ("You pay 3 Gold a turn."); none when the upkeep
    /// is the price itself (the web's `quickTrade.ts::upkeepNote`).
    pub upkeep: Option<String>,
    /// Offering it replaces the order queued toward them ("Replaces your declaration of War.").
    pub replaces: Option<String>,
    /// Their price from your side (positive you pay): the deal table opens at it.
    pub gold: i32,
}

#[derive(Debug, Serialize)]
pub struct Gift {
    /// Gold you can still give this turn.
    pub free: i32,
    /// Gold already queued to them.
    pub queued: i32,
    /// "Giving 80 Gold to the Mongols." (`team::gift_line`), with its ×.
    pub line: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EndingRow {
    pub agreement: Agreement,
    pub label: &'static str,
    pub lines: Vec<String>,
    pub blocked: Option<String>,
    pub queued: bool,
    pub replaces: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WarRow {
    pub label: &'static str,
    /// What it costs and what else it starts.
    pub lines: Vec<String>,
    pub blocked: Option<String>,
    pub queued: bool,
    /// "War starts when you end the turn.", "War starts on turn 12."
    pub starts: String,
    /// The queued line: "War on Sparta when you end the turn."
    pub queued_line: String,
    pub replaces: Option<String>,
}

/// Why no Gold can go to `team` now, in the player's terms (core `gifts::gift_blocker`'s cases).
pub fn gift_refusal(view: &PlayerView, team: TeamId) -> String {
    let name = empire_name(view, team);
    let them = with_the(&name);
    if !uses_gold(view) {
        "Your empire uses no Gold.".into()
    } else if !view.diplomacy.deals {
        "Gifts are off in this game.".into()
    } else if unmet_team(view, team) {
        "You haven't met this empire yet.".into()
    } else if relation_with(view, team).is_some_and(|r| r.state == RelationState::War) {
        format!("You can't give Gold to {them} while at War.")
    } else if gift_recipient(view, team).is_none() {
        format!("{} {} no Gold.", cap(&them), verb_for(&name, "take"))
    } else {
        format!("You can't give Gold to {them} now.")
    }
}

/// The kinds of agreement the empire page offers, in the web's order (`TRADE_TREATIES` less Trade).
pub fn offer_kinds(view: &PlayerView) -> Vec<TreatyKind> {
    let mut kinds = vec![TreatyKind::Peace, TreatyKind::Alliance];
    if view.diplomacy.deals {
        kinds.push(TreatyKind::OpenBorders);
    }
    kinds
}

fn names(view: &PlayerView, teams: &[TeamId]) -> String {
    let mut seen: Vec<TeamId> = Vec::new();
    for t in teams {
        if !seen.contains(t) {
            seen.push(*t);
        }
    }
    crate::moments::the_teams_named(view, &seen)
}

/// The teammate who queued `order` (one of `team_orders`), as a sentence names them, or none when it is this seat's
/// own (TS `plannedByTeammate`).
fn planned_by_teammate(view: &PlayerView, order: &Order) -> Option<String> {
    let mut queued = view.diplomacy.queued.iter();
    let plan = queued.find(|q| std::ptr::eq(&q.order, order))?;
    let p = view.players.iter().find(|p| p.id == plan.player)?;
    Some(with_the(&player_name(view, p)))
}

/// Whose plan it is, at the start of a sentence: "Byzantium's", or "Your".
fn whose(mate: Option<&str>) -> String {
    mate.map_or("Your".into(), |m| cap(&possessive_of(m)))
}

/// The War or exit that ends a call to arms before you can join it: a few words for a
/// list's row (TS `joinLapse`), and a sentence.
fn call_ended(view: &PlayerView, team_plan: &[&Order], call: &WarCall) -> Option<(String, String)> {
    let target = names(view, &[call.target]);
    let ending = call_ending(view, team_plan, call)?;
    Some(match ending {
        Order::DeclareWar { against, .. } if *against != call.ally => {
            let mate = planned_by_teammate(view, ending);
            let does = if *against == call.target {
                "starts the war"
            } else {
                "puts you at War"
            };
            (
                match &mate {
                    Some(m) => format!("{m} {} War first", verb_for(m, "declare")),
                    None => "you declare War first".into(),
                },
                format!(
                    "{} declaration {does} with {target} before you can join.",
                    whose(mate.as_deref())
                ),
            )
        }
        _ => (
            "your Alliance ends first".into(),
            format!(
                "Your Alliance with {} ends before you can join.",
                names(view, &[call.ally])
            ),
        ),
    })
}

/// Why a Join queued on `call` would do nothing (the `ended` case of TS `callOutlook`), in a few words and in a
/// sentence as `call_ended`: a plan ends the call, or another call your team plans to join brings that War first.
pub(crate) fn join_lapse(
    view: &PlayerView,
    orders: &[Order],
    call: &WarCall,
) -> Option<(String, String)> {
    let team_plan = team_orders(view, orders);
    call_ended(view, &team_plan, call).or_else(|| {
        let first = joined_first(view, &team_plan, call)?;
        let war = format!(
            "{} war on {}",
            possessive_of(&names(view, &[first.ally])),
            names(view, &[first.target])
        );
        let reply = team_plan.iter().find(
            |o| matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == first.id),
        );
        let mate = reply.and_then(|o| planned_by_teammate(view, o));
        let why = if first.target != call.target {
            format!(
                "{} plan to join {war} also puts you at War with {}.",
                whose(mate.as_deref()),
                names(view, &[call.target])
            )
        } else if let Some(m) = &mate {
            format!("{} already {} to join {war}.", cap(m), verb_for(m, "plan"))
        } else {
            format!("You already plan to join {war}.")
        };
        // One ally can call you to two wars: then the war it is on tells them apart.
        let on = if first.ally == call.ally {
            format!(" on {}", names(view, &[first.target]))
        } else {
            String::new()
        };
        let who = mate.as_deref().map_or("you join".into(), |m| {
            format!("{m} {}", verb_for(m, "join"))
        });
        let ally = possessive_of(&names(view, &[first.ally]));
        Some((format!("{who} {ally} war{on} first"), why))
    })
}

fn gold_text(n: i32) -> String {
    // Thousands grouped, as every Gold figure reads ("1,200").
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// The price of an offer from your side: `gold` positive you pay, negative they pay.
fn price(gold: i32) -> (String, &'static str) {
    match gold {
        0 => ("Free".into(), "free"),
        g if g < 0 => (format!("They pay {} Gold", gold_text(-g)), "gain"),
        g => (format!("You pay {} Gold", gold_text(g)), "cost"),
    }
}

/// The price of an Alliance that asks no Gold is its upkeep, never "Free" (the web's `raceRows.ts::priceTag`).
fn price_with_upkeep(gold: i32, upkeep: i32) -> (String, &'static str) {
    if gold == 0 && upkeep > 0 {
        (format!("You pay {} Gold a turn", gold_text(upkeep)), "cost")
    } else {
        price(gold)
    }
}

/// The upkeep line beside a Gold price, or none (with no Gold either way the upkeep is the price). `waiver`: why
/// none is due this turn (`coalition::upkeep_waiver`).
fn upkeep_note(gold: i32, upkeep: i32, waiver: Option<&str>) -> Option<String> {
    let none = waiver.map_or(String::new(), |w| format!(" ({w})"));
    (gold != 0 && upkeep > 0).then(|| format!("You pay {} Gold a turn{none}.", gold_text(upkeep)))
}

/// The core action for offering `kind` to `team`.
fn propose_action(view: &PlayerView, team: TeamId, kind: TreatyKind) -> Option<&DiplomaticAction> {
    view.diplomacy.actions.iter().find(
        |a| matches!(&a.order, Order::ProposeTreaty { to, kind: k, .. } if *to == team && *k == kind),
    )
}

/// What offering `kind` to `team` would be now: the row the page shows, and the order to queue when it can be
/// offered. `quote` asks the AI that answers for its price.
pub fn offer_row(
    view: &PlayerView,
    orders: &[Order],
    team: TeamId,
    kind: TreatyKind,
    quote: &mut dyn FnMut(PlayerId, TreatyKind) -> Option<Quote>,
) -> Option<(OfferRow, Option<Order>)> {
    if relation_misfit(view, team, kind).is_some() {
        return None;
    }
    let war_queued = orders
        .iter()
        .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team));
    if war_queued && kind != TreatyKind::Peace {
        return None;
    }
    let replacing = replaces(
        view,
        orders,
        team,
        &Order::ProposeTreaty {
            to: team,
            kind,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        },
    );
    let row = |state, price: Option<(String, &'static str)>, note: Option<String>| OfferRow {
        kind,
        name: treaty_name(kind).into(),
        state,
        tone: price.as_ref().map(|p| p.1),
        price: price.map(|p| p.0),
        note,
        replaces: if state == "willing" || state == "ask" {
            replacing.clone()
        } else {
            None
        },
        upkeep: None,
        gold: 0,
    };
    // What an Alliance costs each turn it lasts, for an empire that uses Gold.
    let upkeep = propose_action(view, team, kind)
        .filter(|_| kind == TreatyKind::Alliance && uses_gold(view))
        .map_or(0, |a| a.upkeep.max(0));
    let waiver = (upkeep > 0)
        .then(|| legatum_client::coalition::upkeep_waiver(view, team))
        .flatten();
    let waiver = waiver.as_deref();
    if let Some(Order::ProposeTreaty { gold, .. }) = orders.iter().find(
        |o| matches!(o, Order::ProposeTreaty { to, kind: k, .. } if *to == team && *k == kind),
    ) {
        let mut queued = row(
            "queued",
            Some(price_with_upkeep(*gold, upkeep)),
            Some("Offered when you end the turn".into()),
        );
        queued.upkeep = upkeep_note(*gold, upkeep, waiver);
        return Some((queued, None));
    }
    let action = propose_action(view, team, kind)?;
    if let Some(why) = &action.blocked_reason {
        let open_offer = why.starts_with("You already have an open offer");
        // Their offer on the page already says what to do: answer it.
        if open_offer
            && incoming_offers(view)
                .iter()
                .any(|p| view.diplomacy.counterparty(p, view.team) == team)
        {
            return None;
        }
        let why = if open_offer {
            "Waiting for their answer to your last offer.".to_string()
        } else {
            why.clone()
        };
        return Some((row("blocked", None, Some(why)), None));
    }
    // What comes with it, said under it: the wars an Alliance joins you to (its upkeep is the price or its own line).
    let mut notes: Vec<String> = Vec::new();
    let mut joins: Vec<TeamId> = Vec::new();
    for enemy in action
        .new_wars
        .iter()
        .filter(|w| w.team == view.team)
        .map(|w| w.enemy)
    {
        if !joins.contains(&enemy) {
            joins.push(enemy);
        }
    }
    if !joins.is_empty() {
        notes.push(format!(
            "Joins you to the war against {}.",
            legatum_client::coalition::head_names_if_met(view, &joins).join(" and ")
        ));
    }
    let note = (!notes.is_empty()).then(|| notes.join(" "));
    let order = |gold: i32| Order::ProposeTreaty {
        to: team,
        kind,
        gold,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    let Some(ai) = legatum_client::deals::ai_deal_target_for_terms(view, team, &[]) else {
        // A human empire answers for itself: offer it free.
        return Some((row("ask", None, note), Some(order(0))));
    };
    let Some(q) = quote(ai, kind) else {
        return Some((row("refused", None, Some(REFUSED.into())), None));
    };
    if q.blocked {
        return Some((row("blocked", None, q.reason), None));
    }
    if q.unavailable || q.no_answer {
        return Some((row("refused", None, Some(REFUSED.into())), None));
    }
    if !q.acceptable {
        let why = q.reason.unwrap_or_else(|| REFUSED.into());
        return Some((row("refused", None, Some(why)), None));
    }
    let gold = q.gold.clamp(
        -legatum_core::diplomacy::MAX_DEAL_GOLD,
        legatum_core::diplomacy::MAX_DEAL_GOLD,
    );
    if gold != 0 && kind != TreatyKind::Peace && !legatum_client::deals::trade_connected(view, team)
    {
        return Some((
            row(
                "blocked",
                None,
                Some(legatum_client::deals::TRADE_ROAD_REQUIRED.into()),
            ),
            None,
        ));
    }
    // The Gold an offer to them may promise: an offer replaces whatever is queued to them.
    let others: Vec<Order> = orders
        .iter()
        .filter(|o| diplomacy_slot(view, o) != Some(Slot::Team(team)))
        .cloned()
        .collect();
    let have = free_gold(view, &others).max(0);
    if gold > 0 && (!q.affordable || gold > have) {
        let mut short = row(
            "refused",
            Some(price(gold)),
            Some(format!(
                "Asks {} Gold: you have {}.",
                gold_text(gold),
                gold_text(have)
            )),
        );
        short.upkeep = upkeep_note(gold, upkeep, waiver);
        return Some((short, None));
    }
    // With the upkeep as the price there is no upkeep line, so the waiver joins the note.
    let note = match waiver.filter(|_| gold == 0) {
        Some(w) => Some(
            note.into_iter()
                .chain([format!("{}.", w.replacen('n', "N", 1))])
                .collect::<Vec<_>>()
                .join(" "),
        ),
        None => note,
    };
    let mut willing = row("willing", Some(price_with_upkeep(gold, upkeep)), note);
    willing.upkeep = upkeep_note(gold, upkeep, waiver);
    willing.gold = gold;
    Some((willing, Some(order(gold))))
}

fn relation_lines(view: &PlayerView, team: TeamId) -> Vec<String> {
    let Some(r) = relation_with(view, team) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    match r.state {
        RelationState::War => {
            lines.push(format!("At War since turn {}.", r.effective_turn));
            if r.declarers.contains(&team) && !r.declarers.contains(&view.team) {
                lines.push(format!(
                    "{} started it.",
                    cap(&with_the(&empire_name(view, team)))
                ));
            }
        }
        RelationState::Peace => {
            lines.push(if r.guarantee_until > view.turn {
                format!("No attacks. War can start from turn {}.", r.guarantee_until)
            } else {
                "No attacks.".into()
            });
        }
        RelationState::Alliance => {
            let upkeep = match legatum_client::coalition::upkeep_waiver(view, team) {
                _ if !uses_gold(view) => String::new(),
                Some(w) => format!(" {}.", w.replacen("none", "No upkeep", 1)),
                None => " You pay 1 Gold a turn for each of your cities.".into(),
            };
            lines.push(format!(
                "Allies: shared sight, open borders, and each defends the other.{upkeep}"
            ));
        }
    }
    for member in view.players.iter().filter(|p| p.team == team) {
        let mut agreed = 0;
        for deal in &view.diplomacy.food_deals {
            let sending = deal.from == view.me && deal.to == member.id;
            if !(sending || deal.from == member.id && deal.to == view.me) {
                continue;
            }
            let verb = if sending { "Sending" } else { "Receiving" };
            agreed += if sending {
                -deal.food_per_turn
            } else {
                deal.food_per_turn
            };
            let turns = if deal.turns_left == 1 {
                "turn"
            } else {
                "turns"
            };
            lines.push(format!(
                "{verb} {} Food a turn ({} {turns} left).",
                deal.food_per_turn, deal.turns_left
            ));
        }
        let delivered: i32 = view
            .diplomacy
            .effective_food_transfers
            .iter()
            .filter(|(id, _)| *id == member.id)
            .map(|(_, n)| *n)
            .sum();
        if delivered != agreed {
            lines.push(format!("This turn: {delivered:+} Food."));
        }
    }
    if borders_open(view, team) && r.state != RelationState::Alliance {
        lines.push("Your units may enter each other's land.".into());
    }
    lines
}

fn answer_lines(gold: i32, gpt: i32, food: i32, respond_by: u32) -> Vec<String> {
    let mut lines = Vec::new();
    if gold > 0 {
        lines.push(format!("They pay you {} Gold.", gold_text(gold)));
    } else if gold < 0 {
        lines.push(format!("You pay {} Gold.", gold_text(-gold)));
    }
    if gpt > 0 {
        lines.push(format!(
            "They pay you {gpt} Gold a turn for {} turns.",
            legatum_core::diplomacy::GPT_DEAL_TURNS
        ));
    } else if gpt < 0 {
        lines.push(format!(
            "You pay {} Gold a turn for {} turns.",
            -gpt,
            legatum_core::diplomacy::GPT_DEAL_TURNS
        ));
    }
    if food != 0 {
        let who = if food > 0 {
            "They supply you"
        } else {
            "You supply them"
        };
        lines.push(format!(
            "{who} {} Food a turn for {} turns.",
            food.abs(),
            legatum_core::diplomacy::FOOD_DEAL_TURNS
        ));
    }
    lines.push(format!("Answer by turn {respond_by}."));
    lines
}

fn answered(orders: &[Order], id: ProposalId) -> Option<bool> {
    orders.iter().find_map(|o| match o {
        Order::RespondToProposal {
            proposal, accept, ..
        } if *proposal == id => Some(*accept),
        _ => None,
    })
}

/// Lines under Declare War or Leave the Alliance: what it costs, the betrayal, the wars it starts.
pub(crate) fn action_lines(
    view: &PlayerView,
    team: TeamId,
    action: &DiplomaticAction,
) -> Vec<String> {
    let mut lines = Vec::new();
    if action.cost > 0 {
        lines.push(format!(
            "Leaving costs {} Gold in the Alliance's first {} turns.",
            gold_text(action.cost),
            legatum_core::diplomacy::ALLIANCE_PROTECTED_TURNS
        ));
    }
    if action.betrayal {
        lines.push(format!(
            "A betrayal: {} won't ally with you for {BETRAYAL_TURNS} turns.",
            with_the(&empire_name(view, team))
        ));
    }
    let against_you: Vec<TeamId> = action
        .new_wars
        .iter()
        .filter(|w| w.enemy == view.team)
        .map(|w| w.team)
        .collect();
    if !against_you.is_empty() {
        // The page's title already calls an empire not met yet an unknown one.
        let them = if unmet_team(view, team) {
            "them".into()
        } else {
            with_the(&empire_name(view, team))
        };
        lines.push(format!(
            "{} would defend {them} and be at War with you.",
            cap(&names(view, &against_you))
        ));
    }
    let helpers: Vec<TeamId> = action
        .new_wars
        .iter()
        .filter(|w| w.team != view.team && w.enemy != view.team)
        .map(|w| w.team)
        .collect();
    if !helpers.is_empty() {
        lines.push(format!(
            "{} would join your war.",
            cap(&names(view, &helpers))
        ));
    }
    let asked: Vec<TeamId> = action
        .calls
        .iter()
        .filter(|c| c.team != view.team)
        .map(|c| c.team)
        .collect();
    if !asked.is_empty() {
        lines.push(format!(
            "{} would be asked to join. They may decline.",
            cap(&names(view, &asked))
        ));
    }
    lines
}

pub fn empire_page(
    view: &PlayerView,
    orders: &[Order],
    team: TeamId,
    quote: &mut dyn FnMut(PlayerId, TreatyKind) -> Option<Quote>,
) -> Option<EmpirePage> {
    if team == view.team || unmet_team(view, team) {
        return None;
    }
    let rows = race(view);
    let row = rows.iter().find(|r| r.team == team)?;
    let zero_ties = rows.iter().filter(|r| r.vp == 0).count() > 1;
    let score_game = is_score_game(view);
    let relation = relation_with(view, team).map(|r| r.state);
    let members: Vec<_> = view
        .players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .collect();
    let mine: i32 = view
        .players
        .iter()
        .filter(|p| p.team == view.team && p.alive)
        .map(|p| p.army)
        .sum();
    let army: i32 = members.iter().map(|p| p.army).sum();
    let stats = Stats {
        gold: uses_gold(view).then(|| members.iter().map(|p| p.gold).sum()),
        army,
        strong: army > 0 && army * 2 >= mine * 3,
        cities: members.iter().map(|p| p.cities).sum(),
        science: members.iter().map(|p| p.science).sum(),
    };
    let name = empire_name(view, team);
    let them = with_the(&name);

    let mut answers: Vec<AnswerCard> = incoming_offers(view)
        .into_iter()
        .filter(|p| view.diplomacy.counterparty(p, view.team) == team)
        .map(|p| AnswerCard {
            id: p.id,
            call: false,
            title: format!(
                "{} {} {}",
                cap(&them),
                verb_for(&name, "offer"),
                treaty_name(p.kind)
            ),
            lines: answer_lines(
                gold_for_viewer(view, p),
                if p.from == view.team {
                    -p.gold_per_turn
                } else {
                    p.gold_per_turn
                },
                legatum_client::deals::food_for_viewer(view, p),
                p.respond_by,
            ),
            accept: format!("Accept {}", treaty_name(p.kind)),
            answered: answered(orders, p.id),
            answered_line: answered(orders, p.id).map(|yes| {
                let verb = if yes { "Accept" } else { "Decline" };
                format!("{verb} {}: when you end the turn", treaty_name(p.kind))
            }),
            replaces: replaces(
                view,
                orders,
                team,
                &Order::RespondToProposal {
                    proposal: p.id,
                    accept: true,
                    explanation: None,
                },
            ),
            lapses: false,
            ended: false,
        })
        .collect();
    answers.extend(
        view.diplomacy
            .calls
            .iter()
            .filter(|c| c.ally == team)
            .map(|c| {
                let target = names(view, &[c.target]);
                AnswerCard {
                    id: c.id,
                    call: true,
                    title: format!(
                        "{} {} you to war with {target}",
                        cap(&them),
                        verb_for(&name, "call"),
                    ),
                    lines: vec![format!("Answer by turn {}.", c.respond_by)],
                    accept: "Join the war".into(),
                    answered: answered(orders, c.id),
                    answered_line: answered(orders, c.id).map(|yes| {
                        let verb = if yes { "Join" } else { "Decline" };
                        format!("{verb} the war on {target}: when you end the turn")
                    }),
                    replaces: None,
                    lapses: false,
                    ended: false,
                }
            }),
    );
    let team_plan = team_orders(view, orders);
    // An offer or call that a queued War or exit ends, or a call that an earlier Join settles, needs no answer; a Join
    // queued on such a call won't happen.
    for card in answers
        .iter_mut()
        .filter(|c| c.answered.is_none() || (c.call && c.answered == Some(true)))
    {
        let why = if card.call {
            let call = view.diplomacy.calls.iter().find(|c| c.id == card.id);
            call.and_then(|c| join_lapse(view, orders, c))
                .map(|(_, why)| why)
        } else {
            let offer = view.diplomacy.proposals.iter().find(|p| p.id == card.id);
            offer
                .and_then(|p| offer_ending(view, &team_plan, p))
                .map(|order| match order {
                    Order::DeclareWar { .. } => {
                        let mate = planned_by_teammate(view, order);
                        let whose = mate.map_or("your".into(), |m| possessive_of(&m));
                        format!("Ended by {whose} War on {them}.")
                    }
                    _ => format!("Ended by leaving the Alliance with {them}."),
                })
        };
        let Some(why) = why else { continue };
        if card.answered.is_some() {
            let target = view
                .diplomacy
                .calls
                .iter()
                .find(|c| c.id == card.id)
                .map(|c| names(view, &[c.target]))
                .unwrap_or_else(|| "them".into());
            card.answered_line = Some(format!("Join the war on {target}: won't happen. {why}"));
            card.lapses = true;
        } else {
            card.lines = vec![format!("{why} You don't need to reply.")];
            card.replaces = None;
            card.ended = true;
        }
    }
    let sent = view
        .diplomacy
        .proposals
        .iter()
        .filter(|p| p.from == view.team && p.to == team)
        .map(|p| {
            let food = match p.food_per_turn {
                0 => String::new(),
                n if n > 0 => format!(" You supply {n} Food a turn."),
                n => format!(" You ask for {} Food a turn.", -n),
            };
            format!(
                "{} offered: they answer by turn {}.{food}",
                treaty_name(p.kind),
                p.respond_by
            )
        })
        .collect();
    let mut offers: Vec<OfferRow> = offer_kinds(view)
        .into_iter()
        .filter_map(|k| offer_row(view, orders, team, k, quote).map(|(row, _)| row))
        .collect();
    let mut offers_note = None;
    for row in &mut offers {
        if row.note.as_deref() == Some(NO_LIVE_PRICE) {
            row.note = None;
            offers_note = Some(NO_LIVE_PRICE);
        }
    }
    let gift = (can_gift_to(view, team))
        .then(|| gift_recipient(view, team))
        .flatten()
        .map(|to| {
            let queued: i32 = orders
                .iter()
                .filter_map(|o| match o {
                    Order::GiveGold { to: t, amount } if *t == to => Some(*amount),
                    _ => None,
                })
                .sum();
            Gift {
                free: free_gold(view, orders),
                queued,
                line: crate::session::team::gift_line(view, orders, to),
            }
        });
    let endings = view
        .diplomacy
        .actions
        .iter()
        .filter_map(|a| match &a.order {
            Order::BreakTreaty { with, agreement } if *with == team => {
                let fits = match agreement {
                    Agreement::Security => relation == Some(RelationState::Alliance),
                    Agreement::OpenBorders => {
                        borders_open(view, team) && relation != Some(RelationState::Alliance)
                    }
                };
                fits.then(|| EndingRow {
                    agreement: *agreement,
                    label: match agreement {
                        Agreement::Security => "Leave the Alliance",
                        Agreement::OpenBorders => "Close borders",
                    },
                    lines: action_lines(view, team, a),
                    blocked: a.blocked_reason.clone(),
                    queued: orders.contains(&a.order),
                    replaces: replaces(view, orders, team, &a.order),
                })
            }
            _ => None,
        })
        .collect();
    let war = (relation != Some(RelationState::War)).then(|| {
        let queued = orders
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == team));
        let label = if relation == Some(RelationState::Alliance) {
            "Declare War on your ally"
        } else {
            "Declare War"
        };
        match war_declaration(view, team) {
            Ok(action) => {
                // War this turn or when the turn ends reads the same to the player: when you end the turn.
                let later = action.effective_turn > view.turn + 1;
                WarRow {
                    label,
                    lines: action_lines(view, team, action),
                    blocked: None,
                    queued,
                    starts: if later {
                        format!("War starts on turn {}.", action.effective_turn)
                    } else {
                        "War starts when you end the turn.".into()
                    },
                    queued_line: if later {
                        format!("War on {them} from turn {}.", action.effective_turn)
                    } else {
                        format!("War on {them} when you end the turn.")
                    },
                    replaces: replaces(view, orders, team, &action.order),
                }
            }
            Err(why) => WarRow {
                label,
                lines: Vec::new(),
                blocked: Some(why),
                queued,
                starts: String::new(),
                queued_line: format!("War on {them} when you end the turn."),
                replaces: None,
            },
        }
    });
    let mut page = EmpirePage {
        team,
        name,
        faction: row.face,
        vp: row.vp,
        target: row.target,
        rank: (score_game || !(row.vp == 0 && zero_ties)).then(|| rank_word(row.rank)),
        score: row.score,
        relation: relation.map_or("Peace", relation_word),
        open_borders: borders_open(view, team),
        relation_lines: relation_lines(view, team),
        stats,
        answers,
        sent,
        offers,
        offers_note,
        gift,
        endings,
        war,
        can_deal: legatum_client::deals::first_deal_kind(view, team, None).is_some(),
        deal_queued: orders.iter().find_map(|o| match o {
            Order::ProposeTreaty {
                to,
                kind,
                gold_per_turn,
                food_per_turn,
                resources,
                ..
            } if *to == team
                && (*kind == TreatyKind::Trade
                    || *gold_per_turn != 0
                    || *food_per_turn != 0
                    || !resources.is_empty()) =>
            {
                Some(QueuedDeal {
                    text: format!("Offering {}", treaty_name(*kind)),
                    detail: deal_terms_short(o),
                    spoken: deal_words(*kind, o),
                })
            }
            _ => None,
        }),
    };
    // Once the game is over there is nothing left to answer, offer, give or declare, as on the web.
    if view.finished {
        page.answers.clear();
        page.sent.clear();
        page.offers.clear();
        page.offers_note = None;
        page.gift = None;
        page.endings.clear();
        page.war = None;
        page.can_deal = false;
    }
    Some(page)
}

/// A queued deal's terms in a few words, yours first: "You give 40 Gold, 5 Gold a turn; they give 2 Iron".
fn deal_terms_short(order: &Order) -> Option<String> {
    let Order::ProposeTreaty {
        gold,
        gold_per_turn,
        food_per_turn,
        resources,
        ..
    } = order
    else {
        return None;
    };
    let side = |sign: i32| -> String {
        let mut out = Vec::new();
        if gold * sign > 0 {
            out.push(format!("{} Gold", gold_text(gold * sign)));
        }
        if gold_per_turn * sign > 0 {
            out.push(format!("{} Gold a turn", gold_per_turn * sign));
        }
        if food_per_turn * sign > 0 {
            out.push(format!("{} Food a turn", food_per_turn * sign));
        }
        for t in resources.iter().filter(|t| t.amount * sign > 0) {
            out.push(format!(
                "{} {}",
                t.amount * sign,
                legatum_client::deals::resource_name(t.resource)
            ));
        }
        out.join(", ")
    };
    let (give, get) = (side(1), side(-1));
    match (give.is_empty(), get.is_empty()) {
        (true, true) => None,
        (false, true) => Some(format!("You give {give}")),
        (true, false) => Some(format!("They give {get}")),
        (false, false) => Some(format!("You give {give}; they give {get}")),
    }
}

/// What an offer gives and asks, after its name in This turn: " · you pay 40 Gold if accepted", " · asks 40 Gold" (TS
/// `describeOrder`); a deal with more than Gold in it says both sides.
pub(crate) fn deal_terms(order: &Order) -> String {
    let Order::ProposeTreaty {
        kind,
        gold,
        gold_per_turn,
        food_per_turn,
        resources,
        ..
    } = order
    else {
        return String::new();
    };
    if *gold_per_turn != 0 || *food_per_turn != 0 || !resources.is_empty() {
        let words = deal_words(*kind, order);
        let terms = words.split_once(": ");
        return terms.map_or(String::new(), |(_, terms)| format!(" · {terms}"));
    }
    match *gold {
        0 => String::new(),
        n if n > 0 => format!(" · you pay {} Gold if accepted", gold_text(n)),
        n => format!(" · asks {} Gold", gold_text(-n)),
    }
}

/// A queued deal in the present tense: "Offering Trade: you give 40 Gold; they give 2 Iron for 30 turns".
fn deal_words(kind: TreatyKind, order: &Order) -> String {
    let Order::ProposeTreaty {
        gold,
        gold_per_turn,
        food_per_turn,
        resources,
        ..
    } = order
    else {
        return String::new();
    };
    let turns = legatum_core::data::GPT_DEAL_TURNS;
    let side = |sign: i32| -> Vec<String> {
        let mut out = Vec::new();
        if gold * sign > 0 {
            out.push(format!("{} Gold", gold_text(gold * sign)));
        }
        if gold_per_turn * sign > 0 {
            out.push(format!(
                "{} Gold a turn for {turns} turns",
                gold_per_turn * sign
            ));
        }
        if food_per_turn * sign > 0 {
            out.push(format!(
                "{} Food a turn for {turns} turns",
                food_per_turn * sign
            ));
        }
        for t in resources.iter().filter(|t| t.amount * sign > 0) {
            out.push(format!(
                "{} {} for {turns} turns",
                t.amount * sign,
                legatum_client::deals::resource_name(t.resource)
            ));
        }
        out
    };
    let (give, get) = (side(1), side(-1));
    let mut parts = Vec::new();
    if !give.is_empty() {
        parts.push(format!("you give {}", give.join(" and ")));
    }
    if !get.is_empty() {
        parts.push(format!("they give {}", get.join(" and ")));
    }
    if parts.is_empty() {
        format!("Offering {}", treaty_name(kind))
    } else {
        format!("Offering {}: {}", treaty_name(kind), parts.join("; "))
    }
}
