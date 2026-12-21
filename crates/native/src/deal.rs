//! The deal table, the coalition's call on the Rivals page and the Score ledger on the native screens
//! (`plans/native-client.md` Phase 2b). The rules are `legatum_client::deals`, `legatum_client::coalition` and
//! `legatum_client::ledger`; this module keeps the deal being drafted and turns it into what SwiftUI draws, in the
//! web's words (`app/src/mobile/pages/race/DealPage.tsx`, `dealDraft.ts`, `RacePage.tsx`'s `RaceDock` and `Ledger`).

use legatum_client::coalition::{self, Declare, Move, QueuedPart};
use legatum_client::deals::{
    self, DEAL_GOLD_STEP, DEAL_GPT_STEP, DealQuote, Forecast, QuoteState, Verdict, thousands,
};
use legatum_client::diplomacy::{
    empire_name, free_gold, gift_recipient, relation_with, treaty_name, uses_gold,
};
use legatum_core::diplomacy::{
    MAX_DEAL_GOLD, MAX_DEAL_GPT, PEACE_TRUCE_TURNS, RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::resources::Resource;
use legatum_core::view::PlayerView;
use legatum_core::{Order, PlayerId, TeamId};
use serde::Serialize;
use std::collections::BTreeMap;

/// The deal being drafted with one empire: from your side, positive you give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub team: TeamId,
    pub kind: Option<TreatyKind>,
    pub gold: i32,
    pub gpt: i32,
    pub resources: Vec<ResourceTerm>,
}

impl Draft {
    /// A new draft on `kind` (else the first agreement that can be offered), at `gold`.
    pub fn open(view: &PlayerView, team: TeamId, kind: Option<TreatyKind>, gold: i32) -> Draft {
        Draft {
            team,
            kind: deals::first_deal_kind(view, team, kind),
            gold: deals::clamp_gold(gold),
            gpt: 0,
            resources: Vec::new(),
        }
    }

    pub fn set_resource(&mut self, resource: Resource, amount: i32) {
        let amount = deals::clamp_resource(amount);
        self.resources.retain(|t| t.resource != resource);
        if amount != 0 {
            self.resources.push(ResourceTerm { resource, amount });
        }
    }
}

/// The deal table's draft and the AI's answers asked this turn, by the AI, the agreement and the terms it prices.
#[derive(Default)]
pub struct DealState {
    pub draft: Option<Draft>,
    quotes: BTreeMap<String, Option<DealQuote>>,
}

impl DealState {
    /// Forget the answers (a new turn).
    pub fn new_turn(&mut self) {
        self.quotes.clear();
        self.draft = None;
    }

    /// The AI's answer for the draft's terms, asked once per terms this turn.
    pub fn quote(
        &mut self,
        ai: PlayerId,
        kind: TreatyKind,
        gpt: i32,
        resources: &[ResourceTerm],
        ask: impl FnOnce(&str, &str) -> Option<DealQuote>,
    ) -> Option<DealQuote> {
        let kind_json = serde_json::to_string(&kind).ok()?;
        let res_json = serde_json::to_string(resources).ok()?;
        let key = format!("{}:{kind_json}:{gpt}:{res_json}", ai.0);
        if let Some(q) = self.quotes.get(&key) {
            return q.clone();
        }
        let q = ask(&kind_json, &res_json);
        self.quotes.insert(key, q.clone());
        q
    }
}

/// An agreement chip.
#[derive(Debug, Serialize)]
pub struct KindChip {
    /// Sent back as it came ("OpenBorders").
    pub kind: TreatyKind,
    pub name: &'static str,
    pub on: bool,
    pub enabled: bool,
}

/// One term on the table, with its stepper.
#[derive(Debug, Serialize)]
pub struct Term {
    /// "gold", "gpt", or the resource ("Iron").
    pub key: String,
    /// "Gold", "Gold a turn, 30 turns", "Iron, 30 turns".
    pub unit: String,
    pub value: i32,
    pub max: i32,
    pub step: i32,
}

/// A `+` chip that adds a term.
#[derive(Debug, Serialize)]
pub struct AddChip {
    pub key: String,
    /// "+ Gold", "+ Gold a turn", "+ Iron (2 spare)".
    pub label: String,
    /// The amount it adds.
    pub start: i32,
}

/// One side of the table: `You give` or `Sparta gives`.
#[derive(Debug, Serialize)]
pub struct Side {
    pub title: String,
    pub terms: Vec<Term>,
    pub note: Option<String>,
    pub add: Vec<AddChip>,
}

/// The deal table's page (TS `DealPage`).
#[derive(Debug, Serialize)]
pub struct DealPage {
    pub team: TeamId,
    pub name: String,
    pub kinds: Vec<KindChip>,
    /// Why the greyed agreements can't be offered, once per reason.
    pub why: Vec<String>,
    /// Gold, Gold a turn and resources can be traded in this game.
    pub deals: bool,
    pub you_give: Option<Side>,
    pub they_give: Option<Side>,
    /// The agreement's rule and what comes with it.
    pub explain: Vec<String>,
    /// Offering it replaces the order queued toward them.
    pub replaces: Option<String>,
    pub forecasts: Vec<Forecast>,
    /// Their answer at these terms.
    pub verdict: Option<Verdict>,
    /// Why the agreement can't be offered at all.
    pub blocked: Option<String>,
    /// What would it take? fills in their price: shown only when it can.
    pub can_ask: bool,
    /// They want more: What would it take? is the call to action, not Offer deal.
    pub ask_first: bool,
    /// "Sent when you end the turn; Sparta answers within 3 turns. …"
    pub when: Option<String>,
}

/// The rule of each agreement, its first two sentences (TS `TREATY_DEFINITION` through `firstSentences`).
fn definition(kind: TreatyKind) -> String {
    match kind {
        TreatyKind::Peace => format!(
            "You can\u{2019}t attack each other. Peace signed after a War starts a {PEACE_TRUCE_TURNS}-turn truce; neither side can declare War or be pulled into War with the other during it."
        ),
        TreatyKind::Alliance => "Allies defend each other at once, and each ally chooses whether to join the other\u{2019}s wars. They share sight and can cross each other\u{2019}s borders.".into(),
        TreatyKind::OpenBorders => "Your units may enter each other\u{2019}s land. Either side can close the borders for free.".into(),
        TreatyKind::Trade => "A standalone exchange of Gold, 30-turn Gold a turn, or 30-turn strategic resource leases. Diplomatic relations do not change.".into(),
    }
}

/// Asks the AI that answers for its price: the AI, the agreement, the Gold a turn and the leases on the table.
pub type AskPrice<'a> =
    dyn FnMut(PlayerId, TreatyKind, i32, &[ResourceTerm]) -> Option<DealQuote> + 'a;

/// The deal table for the draft. `quote` asks the AI that answers for its price at these terms.
pub fn deal_page(view: &PlayerView, orders: &[Order], d: &Draft, quote: &mut AskPrice) -> DealPage {
    let team = d.team;
    let name = empire_name(view, team);
    let rest = deals::without_orders_to(view, orders, team);
    let at_war = relation_with(view, team).is_some_and(|r| r.state == RelationState::War);
    let action = d.kind.and_then(|k| deals::propose_action(view, team, k));
    let gold_f = deals::offer_gold_forecast(view, d.gold, &rest);
    let gpt_f = deals::offer_gpt_forecast(view, d.gpt, &rest);
    let res_f = deals::offer_resources_forecast(view, team, &d.resources, &rest);
    let empty_trade =
        d.kind == Some(TreatyKind::Trade) && d.gold == 0 && d.gpt == 0 && d.resources.is_empty();
    let engine_blocked = match (d.kind, &action) {
        (None, _) => Some("You can\u{2019}t offer an agreement to them right now.".to_string()),
        (Some(_), Some(a)) => a.blocked_reason.clone(),
        (Some(k), None) => Some(format!("{} is unavailable now.", treaty_name(k))),
    };
    let supply_error = res_f.iter().any(|f| f.error.is_some());

    // Peace is a chip only while at War: at Peace or allied it can't be offered, and saying so is noise.
    let chips: Vec<deals::KindChip> = deals::deal_kinds(view, team)
        .into_iter()
        .filter(|c| c.kind != TreatyKind::Peace || at_war)
        .collect();
    let mut why: Vec<(String, Vec<TreatyKind>)> = Vec::new();
    for c in &chips {
        if let Some(w) = &c.why {
            match why.iter_mut().find(|(x, _)| x == w) {
                Some((_, ks)) => ks.push(c.kind),
                None => why.push((w.clone(), vec![c.kind])),
            }
        }
    }
    let why_lines: Vec<String> = why
        .iter()
        .map(|(w, ks)| {
            if w.starts_with("At War") {
                "At War: make Peace first.".into()
            } else {
                format!(
                    "{}: {w}",
                    ks.iter()
                        .map(|k| treaty_name(*k))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        })
        .collect();

    // Their answer: asked of the engine at once (the native screens play local games only).
    let target = deals::ai_deal_target_for_terms(view, team, &d.resources);
    let answer = match (target, d.kind) {
        (Some(ai), Some(k)) if !view.finished => quote(ai, k, d.gpt, &d.resources),
        _ => None,
    };
    let state = deals::quote_state(view, target, d.kind, answer);
    let priced = matches!(&state, QuoteState::Done(q) if q.acceptable && !q.no_answer)
        && !empty_trade
        && !supply_error;
    let price = match &state {
        QuoteState::Done(q) if priced => Some(q.gold),
        _ => None,
    };
    let have = free_gold(view, &rest);
    let short = price.is_some_and(|p| p > 0 && p > have);
    let more = !short
        && !supply_error
        && matches!(&state, QuoteState::Done(q) if priced && !deals::accepts_at(q, d.gold));
    let blocked = engine_blocked
        .clone()
        .or_else(|| {
            empty_trade.then(|| {
                "Add Gold, Gold a turn, or a strategic resource to propose a Trade deal."
                    .to_string()
            })
        })
        .or_else(|| gold_f.as_ref().and_then(|f| f.error.clone()))
        .or_else(|| gpt_f.as_ref().and_then(|f| f.error.clone()))
        .or_else(|| res_f.iter().find_map(|f| f.error.clone()));
    let verdict = if short {
        Some(Verdict {
            tone: "no",
            strong: None,
            text: format!(
                "{name} wants {} Gold from you; you have {}.",
                thousands(price.unwrap_or(0)),
                thousands(have)
            ),
        })
    } else {
        d.kind
            .filter(|_| engine_blocked.is_none() && !supply_error)
            .and_then(|k| {
                deals::deal_verdict(
                    view,
                    team,
                    k,
                    d.gold,
                    d.gpt,
                    !d.resources.is_empty(),
                    &state,
                )
            })
            // Their yes reads only while the offer can go: a forecast error speaks instead.
            .filter(|v| !(v.tone == "yes" && blocked.is_some()))
    };

    let mut explain = Vec::new();
    if let Some(k) = d.kind {
        explain.push(format!("{}: {}", treaty_name(k), definition(k)));
        if k == TreatyKind::Peace && action.as_ref().is_some_and(|a| a.blocked_reason.is_none()) {
            let others = view.diplomacy.relations.iter().any(|r| {
                r.state == RelationState::War
                    && ((r.a == view.team || r.a == team) != (r.b == view.team || r.b == team))
                    && view.players.iter().any(|p| p.team == r.a && p.alive)
                    && view.players.iter().any(|p| p.team == r.b && p.alive)
            });
            explain.push(format!(
                "Ends only your war with {name}.{}",
                if others {
                    " Your other wars continue."
                } else {
                    ""
                }
            ));
            explain.push(format!(
                "If accepted, Peace starts the turn after, guaranteed for {PEACE_TRUCE_TURNS} turns. Borders close."
            ));
        }
        if let Some(j) = deals::join_war_text(view, action.as_ref()) {
            explain.push(format!("{j}."));
        }
        if let Some(a) = &action
            && k == TreatyKind::Alliance
            && a.blocked_reason.is_none()
            && a.upkeep > 0
            && uses_gold(view)
        {
            explain.push(format!(
                "Upkeep {} Gold a turn, free while either of you fights an empire close to winning.",
                a.upkeep
            ));
        }
    }
    let replaces = action
        .as_ref()
        .filter(|a| a.blocked_reason.is_none())
        .and_then(|a| {
            let this = deals::with_deal_terms(&a.order, d.gold, d.gpt, &d.resources);
            crate::rivals::replaces(view, orders, team, &this).or_else(|| {
                // The same Trade offer queued with other terms (TS `useDealDraft`'s `queuedKey`).
                orders
                    .iter()
                    .any(|o| {
                        matches!(o, Order::ProposeTreaty { to, kind: TreatyKind::Trade, .. } if *to == team)
                            && *o != this
                    })
                    .then(|| "Replaces your queued Trade offer.".to_string())
            })
        });

    let sides = view.diplomacy.deals.then(|| sides(view, &rest, d, &name));
    let (you_give, they_give) = match sides {
        Some((a, b)) => (Some(a), Some(b)),
        None => (None, None),
    };
    DealPage {
        team,
        name: name.clone(),
        kinds: chips
            .iter()
            .map(|c| KindChip {
                kind: c.kind,
                name: treaty_name(c.kind),
                on: d.kind == Some(c.kind),
                enabled: c.why.is_none(),
            })
            .collect(),
        why: why_lines.clone(),
        deals: view.diplomacy.deals,
        you_give,
        they_give,
        explain,
        replaces,
        forecasts: [gold_f, gpt_f]
            .into_iter()
            .flatten()
            .chain(res_f)
            .collect(),
        verdict,
        blocked: engine_blocked
            .clone()
            .filter(|_| !(at_war && !why_lines.is_empty() && d.kind != Some(TreatyKind::Peace))),
        can_ask: view.diplomacy.deals && priced && !short,
        ask_first: more,
        when: action
            .as_ref()
            .filter(|_| engine_blocked.is_none())
            .map(|a| {
                format!(
                    "Sent when you end the turn; {name} answers within 3 turns. If they accept, it starts on turn {}.",
                    a.effective_turn
                )
            }),
    }
}

/// `You give` and `<empire> gives` (TS `DealPage`'s two `Side`s). Gold terms only on a side that uses Gold.
fn sides(view: &PlayerView, rest: &[Order], d: &Draft, name: &str) -> (Side, Side) {
    let turns = legatum_client::deals::GPT_DEAL_TURNS;
    let lease = legatum_client::deals::RESOURCE_DEAL_TURNS;
    let free = free_gold(view, rest);
    let free_gpt = deals::free_gpt(view, rest);
    let revealed = deals::mutually_revealed_resources(view, d.team, &d.resources);
    let in_deal = |r: Resource| d.resources.iter().any(|t| t.resource == r);
    let mine_gold = uses_gold(view);
    let theirs_gold = gift_recipient(view, d.team).is_some();
    let side = |mine: bool| -> Side {
        let sign = if mine { 1 } else { -1 };
        let gold = (d.gold * sign).max(0);
        let gpt = (d.gpt * sign).max(0);
        // A term sits on one side: Gold you ask for can't be added to what you give.
        let gold_here = d.gold * sign >= 0 && (if mine { mine_gold } else { theirs_gold });
        let gpt_here = d.gpt * sign >= 0 && (if mine { mine_gold } else { theirs_gold });
        let mut terms = Vec::new();
        if gold > 0 && gold_here {
            terms.push(Term {
                key: "gold".into(),
                unit: "Gold".into(),
                value: gold,
                max: MAX_DEAL_GOLD,
                step: DEAL_GOLD_STEP,
            });
        }
        if gpt > 0 && gpt_here {
            terms.push(Term {
                key: "gpt".into(),
                unit: format!("Gold a turn, {turns} turns"),
                value: gpt,
                max: MAX_DEAL_GPT,
                step: DEAL_GPT_STEP,
            });
        }
        for t in d.resources.iter().filter(|t| t.amount * sign > 0) {
            let others: Vec<ResourceTerm> = d
                .resources
                .iter()
                .filter(|x| x.resource != t.resource)
                .cloned()
                .collect();
            let spare = if mine {
                deals::free_exportable_resource(view, rest, t.resource)
            } else {
                deals::their_exportable_resource(view, d.team, t.resource, &others)
            };
            let n = t.amount * sign;
            terms.push(Term {
                key: deals::resource_name(t.resource),
                unit: format!("{}, {lease} turns", deals::resource_name(t.resource)),
                value: n,
                max: n.max(spare).max(1),
                step: 1,
            });
        }
        let mut add = Vec::new();
        if gold == 0 && gold_here {
            add.push(AddChip {
                key: "gold".into(),
                label: "+ Gold".into(),
                start: if mine { free.clamp(1, 50) } else { 50 },
            });
        }
        if gpt == 0 && gpt_here {
            add.push(AddChip {
                key: "gpt".into(),
                label: "+ Gold a turn".into(),
                start: if mine { free_gpt.clamp(1, 5) } else { 5 },
            });
        }
        for r in revealed.iter().filter(|r| !in_deal(**r)) {
            let spare = if mine {
                deals::free_exportable_resource(view, rest, *r)
            } else {
                deals::their_exportable_resource(view, d.team, *r, &d.resources)
            };
            if spare > 0 {
                add.push(AddChip {
                    key: deals::resource_name(*r),
                    label: format!("+ {} ({spare} spare)", deals::resource_name(*r)),
                    start: 1,
                });
            }
        }
        Side {
            title: if mine {
                "You give".into()
            } else {
                format!("{name} gives")
            },
            terms,
            note: (mine && mine_gold).then(|| {
                format!(
                    "You have {} Gold to spend{}",
                    thousands(free),
                    if free_gpt > 0 {
                        format!(" · +{free_gpt} a turn")
                    } else {
                        String::new()
                    }
                )
            }),
            add,
        }
    };
    (side(true), side(false))
}

/// The offer the draft queues, or why it can't go (the first reason, as the page's `blocked` and forecasts say).
pub fn offer_order(view: &PlayerView, orders: &[Order], d: &Draft) -> Result<Order, String> {
    let rest = deals::without_orders_to(view, orders, d.team);
    let action = d
        .kind
        .and_then(|k| deals::propose_action(view, d.team, k))
        .ok_or_else(|| "You can\u{2019}t offer an agreement to them right now.".to_string())?;
    if let Some(why) = &action.blocked_reason {
        return Err(why.clone());
    }
    if d.kind == Some(TreatyKind::Trade) && d.gold == 0 && d.gpt == 0 && d.resources.is_empty() {
        return Err(
            "Add Gold, Gold a turn, or a strategic resource to propose a Trade deal.".into(),
        );
    }
    let error = [
        deals::offer_gold_forecast(view, d.gold, &rest),
        deals::offer_gpt_forecast(view, d.gpt, &rest),
    ]
    .into_iter()
    .flatten()
    .chain(deals::offer_resources_forecast(
        view,
        d.team,
        &d.resources,
        &rest,
    ))
    .find_map(|f| f.error);
    match error {
        Some(e) => Err(e),
        None => Ok(deals::with_deal_terms(
            &action.order,
            d.gold,
            d.gpt,
            &d.resources,
        )),
    }
}

/// The coalition's call on the Rivals page's dock (TS `RaceDock`).
#[derive(Debug, Serialize)]
pub struct CoalitionDock {
    pub team: TeamId,
    /// "The Swiss lead the race by 3 VP."
    pub line: String,
    /// Who has joined and how close it is to War.
    pub pact: Option<String>,
    /// "queued", "pledge", "declare" or "blocked".
    pub kind: &'static str,
    /// The button's verb ("Join the coalition", "Declare War", "Declare War and offer an Alliance").
    pub label: Option<String>,
    /// What the button does, for VoiceOver ("Declare War on the Swiss").
    pub spoken: Option<String>,
    /// What declaring brings, said before the tap.
    pub notes: Vec<String>,
    pub why: Option<String>,
    /// The queued orders, each with ×.
    pub queued: Vec<QueuedPart>,
}

pub fn coalition_dock(view: &PlayerView, orders: &[Order]) -> Option<CoalitionDock> {
    if view.finished || view.continued_after_victory {
        return None;
    }
    let rival = coalition::coalition_target(view)?;
    let allies = coalition::coalition_allies(view, orders, &rival);
    let mv = coalition::coalition_move(view, &rival, &allies, orders)?;
    let people = coalition::head_name_if_met(view, rival.team);
    let mut dock = CoalitionDock {
        team: rival.team,
        line: coalition::coalition_line(view, &rival),
        pact: coalition::pact_against(view, rival.team).and_then(|p| coalition::pact_line(view, p)),
        kind: "blocked",
        label: None,
        spoken: None,
        notes: Vec::new(),
        why: None,
        queued: Vec::new(),
    };
    match mv {
        Move::Queued { lines } => {
            dock.kind = "queued";
            dock.queued = lines;
        }
        Move::Pledge { label } => {
            dock.kind = "pledge";
            dock.spoken = Some(format!("Join the coalition against {people}"));
            dock.label = Some(label);
            // The Join button's rule (TS `pactRule`).
            let have = if people.starts_with("a ") || people.starts_with("an ") {
                "has"
            } else {
                "have"
            };
            dock.notes.push(format!(
                "Free. Members declare War on {people} together once they have as many army points near {people} as {people} {have}."
            ));
        }
        Move::Declare { label } => {
            dock.kind = "declare";
            dock.spoken = Some(if allies.is_empty() {
                label.clone()
            } else {
                format!("{label}: War on {people}")
            });
            // A dock label is a verb: the empire's name goes to VoiceOver.
            dock.label = Some(if allies.is_empty() {
                "Declare War".into()
            } else {
                label
            });
            if let Some(Declare::Action(a)) = &rival.declare {
                dock.notes.push(if a.effective_turn > view.turn + 1 {
                    format!("War starts on turn {}.", a.effective_turn)
                } else {
                    "War starts when you end the turn.".into()
                });
            }
            for t in &allies {
                dock.notes.push(format!(
                    "Offers an Alliance to {}.",
                    coalition::head_name_if_met(view, *t)
                ));
            }
            if coalition::pledges_with_war(view, rival.team, &allies, orders) {
                dock.notes.push("You join the coalition next turn.".into());
            }
        }
        Move::Blocked { why } => dock.why = Some(why),
    }
    Some(dock)
}

/// Drop one queued part of the coalition move.
pub fn cancel_part(orders: &mut Vec<Order>, part: &str, team: TeamId) {
    match part {
        "war" => orders.retain(|o| !matches!(o, Order::DeclareWar { against, .. } if *against == team)),
        "alliance" => orders.retain(|o| {
            !matches!(o, Order::ProposeTreaty { to, kind: TreatyKind::Alliance, .. } if *to == team)
        }),
        "pledge" => orders.retain(|o| !matches!(o, Order::Coalition { .. })),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::diplomacy::pact::PactView;
    use legatum_core::state::{GameSetup, Map};
    use legatum_core::{Faction, Terrain};

    /// Sparta (you) against the Swiss at 8 of 10 VP, the Celts in a coalition against them.
    fn view() -> PlayerView {
        let mut setup = GameSetup::standard(1, [Faction::Sparta, Faction::Switzerland]);
        setup.players.truncate(3);
        setup.players[2].faction = Faction::Celts;
        setup.deals = true;
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
            p.is_human = i == 0;
        }
        let mut state =
            legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let d = state.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            r.state = RelationState::Peace;
            r.guarantee_until = 0;
        }
        d.contacts = Some(
            [(0, 1), (0, 2), (1, 2)]
                .map(|(a, b)| (TeamId(a), TeamId(b)))
                .into_iter()
                .collect(),
        );
        state.turn = 30;
        let mut v = legatum_core::view::player_view(&state, PlayerId(0));
        let standings: Vec<_> = v
            .standings
            .iter()
            .map(|s| legatum_core::view::TeamStanding {
                vp: if s.team == TeamId(1) { 8 } else { 0 },
                target: 10,
                ..s.clone()
            })
            .collect();
        v.standings = standings.into();
        v.diplomacy.pact = Some(PactView {
            target: TeamId(1),
            members: vec![TeamId(2)],
            launched: None,
            strength: 100,
            target_strength: 300,
            launch_percent: 100,
            join_blocked: None,
            parts: Vec::new(),
        });
        v
    }

    #[test]
    fn the_pledge_is_the_call_and_once_queued_it_is_a_trace_with_its_cancel() {
        let v = view();
        let dock = coalition_dock(&v, &[]).expect("the Swiss are 2 VP from winning");
        assert_eq!(dock.line, "The Swiss are 2 VP from winning.");
        assert_eq!(dock.kind, "pledge");
        assert_eq!(dock.label.as_deref(), Some("Join the coalition"));
        assert!(
            dock.pact
                .as_deref()
                .unwrap()
                .starts_with("Coalition: the Celts.")
        );
        let mut orders = coalition::pledge_orders(&[], TeamId(1));
        let dock = coalition_dock(&v, &orders).unwrap();
        assert_eq!(dock.kind, "queued");
        assert_eq!(dock.queued[0].name, "Joining the coalition");
        cancel_part(&mut orders, "pledge", TeamId(1));
        assert!(orders.is_empty());
    }

    #[test]
    fn declaring_war_is_queued_and_cancelled_from_its_trace() {
        let mut v = view();
        v.diplomacy.pact = None;
        let dock = coalition_dock(&v, &[]).unwrap();
        assert_eq!(dock.kind, "declare");
        assert_eq!(
            dock.label.as_deref(),
            Some("Declare War"),
            "a verb; the name is spoken"
        );
        assert_eq!(dock.spoken.as_deref(), Some("Declare War on the Swiss"));
        let rival = coalition::coalition_target(&v).unwrap();
        let mut orders = coalition::join_orders(&v, &[], &rival, &[]).unwrap();
        let dock = coalition_dock(&v, &orders).unwrap();
        assert_eq!(dock.queued[0].name, "Declaring War on Switzerland");
        cancel_part(&mut orders, "war", TeamId(1));
        assert!(orders.is_empty());
    }
}
