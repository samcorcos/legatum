//! The deal table, the coalition's call on the Rivals page and the Score ledger on the native screens
//! (`plans/native-client.md` Phase 2b). The rules are `legatum_client::deals`, `legatum_client::coalition` and
//! `legatum_client::ledger`; this module keeps the deal being drafted and turns it into what SwiftUI draws, in the
//! web's words (`app/src/mobile/pages/race/DealPage.tsx`, `dealDraft.ts`, `RacePage.tsx`'s `RaceDock` and `Ledger`).

use legatum_client::coalition::{self, Declare, Move, QueuedPart};
use legatum_client::deals::{
    self, DEAL_GOLD_STEP, DEAL_GPT_STEP, DealQuote, Forecast, QuoteState, Verdict, thousands,
};
use legatum_client::diplomacy::{free_gold, gift_recipient, relation_with, treaty_name, uses_gold};
use legatum_core::diplomacy::{
    MAX_DEAL_FOOD, MAX_DEAL_GOLD, MAX_DEAL_GPT, PEACE_TRUCE_TURNS, RelationState, ResourceTerm,
    TreatyKind,
};
use legatum_core::resources::Resource;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, PlayerId, TeamId};
use serde::Serialize;
use std::collections::BTreeMap;

/// The deal being drafted with one empire: from your side, positive you give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub team: TeamId,
    pub kind: Option<TreatyKind>,
    pub gold: i32,
    pub gpt: i32,
    pub food: i32,
    pub resources: Vec<ResourceTerm>,
}

impl Draft {
    /// A new draft on `kind` (else the first agreement that can be offered), at `gold`.
    pub fn open(view: &PlayerView, team: TeamId, kind: Option<TreatyKind>, gold: i32) -> Draft {
        Draft {
            team,
            kind: deals::first_deal_kind(view, team, kind),
            gold: if gold_both_ways(view, team) {
                deals::clamp_gold(gold)
            } else {
                0
            },
            gpt: 0,
            food: 0,
            resources: Vec::new(),
        }
    }

    fn needs_road(&self, view: &PlayerView) -> bool {
        self.kind.is_some_and(|k| {
            legatum_core::diplomacy::requires_route(
                k,
                self.gold,
                self.gpt,
                self.food,
                &self.resources,
            )
        }) && !deals::trade_connected(view, self.team)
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
        food: i32,
        resources: &[ResourceTerm],
        ask: impl FnOnce(&str, &str) -> Option<DealQuote>,
    ) -> Option<DealQuote> {
        let kind_json = serde_json::to_string(&kind).ok()?;
        let res_json = serde_json::to_string(resources).ok()?;
        let key = format!("{}:{kind_json}:{gpt}:{food}:{res_json}", ai.0);
        if let Some(q) = self.quotes.get(&key) {
            return q.clone();
        }
        let q = ask(&kind_json, &res_json);
        self.quotes.insert(key, q.clone());
        q
    }
}

/// An agreement chip: a radio choice, greyed with its reason when it can't be offered.
#[derive(Debug, Serialize)]
pub struct KindChip {
    /// Sent back as it came ("OpenBorders").
    pub kind: TreatyKind,
    pub name: &'static str,
    pub on: bool,
    pub enabled: bool,
    /// Why it can't be offered now (VoiceOver's value for a greyed chip).
    pub why: Option<String>,
}

/// One term on the table, with its stepper and what it means, said under it.
#[derive(Debug, Serialize)]
pub struct Term {
    /// "gold", "gpt", "food", or the resource ("Iron").
    pub key: String,
    /// "Gold", "Gold a turn" (its forecast says for how long), "Iron, 30 turns".
    pub unit: String,
    pub value: i32,
    pub max: i32,
    pub step: i32,
    /// "You pay 40 Gold when they accept." (its error, if any, is in the dock).
    pub forecast: Option<Forecast>,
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

/// One side of the table: `You give` or `The Spartans give`.
#[derive(Debug, Serialize)]
pub struct Side {
    pub title: String,
    /// Whose portraits stand beside the title: you, or each empire of their team.
    pub factions: Vec<Faction>,
    pub terms: Vec<Term>,
    pub note: Option<String>,
    pub add: Vec<AddChip>,
}

/// The deal table's page (TS `DealPage`).
#[derive(Debug, Serialize)]
pub struct DealPage {
    pub team: TeamId,
    /// "the Mongols": a people, plural.
    pub name: String,
    /// "Deal with the Mongols".
    pub title: String,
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
    /// Why the agreement can't be offered at all, said in the body.
    pub blocked: Option<String>,
    /// The terms that can't be sent so, for the dock (at most two).
    pub errors: Vec<String>,
    /// Their answer at these terms, the dock's lead line.
    pub verdict: Option<Verdict>,
    /// They want more: What would it take? is the filled button, with a quiet Offer deal beside it. Else it is not
    /// shown at all.
    pub ask: bool,
    /// They would accept, and for less than you put on the table (or would pay you): a quiet Use their price beside
    /// Offer deal sets the Gold to their price.
    pub use_price: bool,
    /// Offer deal can be tapped (the terms can be sent).
    pub offer_enabled: bool,
    /// Offer deal is the filled button: not when they want more, nor when the offer is doomed (they refuse at any
    /// price, or want more Gold than you have).
    pub offer_filled: bool,
    /// Why Offer deal is quiet or greyed (VoiceOver's value).
    pub offer_why: Option<String>,
    /// "If accepted, can start on turn 34.", above the buttons; none when the terms can't be sent or the offer is doomed.
    /// While their own offer waits, it says instead that sending yours ends it.
    pub when: Option<String>,
    /// The whole sentence, for VoiceOver: "Sent when you end the turn; the Spartans answer within 3 turns. …". None when
    /// the terms can't be sent.
    pub when_full: Option<String>,
}

/// The rule of each agreement, its first two sentences (TS `TREATY_DEFINITION` through `firstSentences`).
fn definition(kind: TreatyKind) -> String {
    match kind {
        TreatyKind::Peace => format!(
            "You can\u{2019}t attack each other. Peace signed after a War starts a {PEACE_TRUCE_TURNS}-turn truce; neither side can declare War or be pulled into War with the other during it."
        ),
        TreatyKind::Alliance => "Allies defend each other at once, and each ally chooses whether to join the other\u{2019}s wars. They share sight and can cross each other\u{2019}s borders.".into(),
        TreatyKind::OpenBorders => "Your units may enter each other\u{2019}s land. Either side can close the borders for free.".into(),
        TreatyKind::Trade => "Trade needs a road. Exchange Gold now, or trade Gold, Food or strategic resources for 30 turns.".into(),
    }
}

/// Asks the AI that answers for its price: the AI, the agreement, the Gold a turn and the leases on the table.
pub type AskPrice<'a> =
    dyn FnMut(PlayerId, TreatyKind, i32, i32, &[ResourceTerm]) -> Option<DealQuote> + 'a;

/// Gold can change hands with `team`: both sides use Gold (as a gift needs, TS `canGiftTo`).
pub fn gold_both_ways(view: &PlayerView, team: TeamId) -> bool {
    uses_gold(view) && gift_recipient(view, team).is_some()
}

/// The deal table for the draft. `quote` asks the AI that answers for its price at these terms.
pub fn deal_page(view: &PlayerView, orders: &[Order], d: &Draft, quote: &mut AskPrice) -> DealPage {
    let team = d.team;
    let name = coalition::head_name(view, team);
    let they = coalition::capitalised(&name);
    let rest = deals::without_orders_to(view, orders, team);
    let at_war = relation_with(view, team).is_some_and(|r| r.state == RelationState::War);
    let action = d.kind.and_then(|k| deals::propose_action(view, team, k));
    let gold_both = gold_both_ways(view, team);
    let gold_f = deals::offer_gold_forecast(view, d.gold, &rest);
    let gpt_f = deals::offer_gpt_forecast(view, d.gpt, &rest);
    let food_f = deals::offer_food_forecast(view, team, d.food, &d.resources);
    let res_f = deals::offer_resources_forecast(view, team, &d.resources, &rest);
    let empty_trade = d.kind == Some(TreatyKind::Trade)
        && d.gold == 0
        && d.gpt == 0
        && d.food == 0
        && d.resources.is_empty();
    let engine_blocked = match (d.kind, &action) {
        (None, _) => Some("You can\u{2019}t offer an agreement to them right now.".to_string()),
        (Some(_), Some(a)) => a.blocked_reason.clone().or_else(|| {
            d.needs_road(view)
                .then(|| deals::TRADE_ROAD_REQUIRED.into())
        }),
        (Some(k), None) => Some(format!("{} is unavailable now.", treaty_name(k))),
    };
    let supply_error = food_f.as_ref().is_some_and(|f| f.error.is_some())
        || res_f.iter().any(|f| f.error.is_some());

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

    // Their answer: asked of the engine at once (an online game has no price to give: `Unsupported`).
    let target = deals::ai_deal_target_for_terms(view, team, &d.resources);
    let answer = match (target, d.kind) {
        (Some(ai), Some(k)) if !view.finished => quote(ai, k, d.gpt, d.food, &d.resources),
        _ => None,
    };
    let state = deals::quote_state(view, target, d.kind, answer);
    let can_pay = d.kind == Some(TreatyKind::Peace) || deals::trade_connected(view, team);
    let priced = matches!(&state, QuoteState::Done(q) if q.acceptable && !q.no_answer)
        && !empty_trade
        && !supply_error;
    let price = match &state {
        QuoteState::Done(q) if priced => Some(q.gold),
        _ => None,
    };
    let refused = matches!(&state, QuoteState::Done(q) if !q.acceptable || q.no_answer);
    let have = free_gold(view, &rest);
    // They want Gold, and one side uses none: no Gold can be put on the table to meet it.
    let no_gold_price = !gold_both && price.is_some_and(|p| p > 0);
    let short = gold_both && price.is_some_and(|p| p > 0 && p > have);
    let more = can_pay
        && !short
        && !no_gold_price
        && !supply_error
        && matches!(&state, QuoteState::Done(q) if priced && !deals::accepts_at(q, d.gold));
    let blocked = engine_blocked
        .clone()
        .or_else(|| {
            empty_trade.then(|| {
                "Add Gold, Food or a strategic resource to propose a Trade deal.".to_string()
            })
        })
        .or_else(|| gold_f.as_ref().and_then(|f| f.error.clone()))
        .or_else(|| gpt_f.as_ref().and_then(|f| f.error.clone()))
        .or_else(|| food_f.as_ref().and_then(|f| f.error.clone()))
        .or_else(|| res_f.iter().find_map(|f| f.error.clone()));
    let verdict = if short {
        Some(Verdict {
            tone: "no",
            strong: None,
            text: format!(
                "{they} want {} Gold from you; you have {}.",
                thousands(price.unwrap_or(0)),
                thousands(have)
            ),
        })
    } else if no_gold_price && engine_blocked.is_none() {
        let none = if uses_gold(view) {
            format!("you can\u{2019}t give Gold to {name}")
        } else {
            "you use no Gold".to_string()
        };
        Some(Verdict {
            tone: "no",
            strong: None,
            text: format!("They want Gold for these terms, but {none}."),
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
                    d.food != 0 || !d.resources.is_empty(),
                    &state,
                )
            })
            // Their yes reads only while the offer can go: a forecast error speaks instead.
            .filter(|v| !(v.tone == "yes" && blocked.is_some()))
    };
    let doomed = short || no_gold_price || (refused && engine_blocked.is_none());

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
            let none =
                coalition::upkeep_waiver(view, team).map_or(String::new(), |w| format!(" ({w})"));
            explain.push(format!("Upkeep {} Gold a turn{none}.", a.upkeep));
        }
    }
    let replaces = action
        .as_ref()
        .filter(|a| a.blocked_reason.is_none())
        .and_then(|a| {
            let this = deals::with_deal_terms(&a.order, d.gold, d.gpt, d.food, &d.resources);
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

    // Their own offer still waits: a proposal of yours is a counter-offer, which ends it.
    let theirs_open = legatum_client::diplomacy::incoming_offers(view)
        .iter()
        .any(|p| p.from == team);

    let forecasts = Forecasts {
        gold: gold_f.clone(),
        gpt: gpt_f.clone(),
        food: food_f.clone(),
        resources: res_f.clone(),
    };
    let sides = view
        .diplomacy
        .deals
        .then(|| sides(view, &rest, d, &they, gold_both, &forecasts));
    let (you_give, they_give) = match sides {
        Some((a, b)) => (Some(a), Some(b)),
        None => (None, None),
    };
    let mut errors: Vec<String> = Vec::new();
    for e in [gold_f, gpt_f, food_f]
        .into_iter()
        .flatten()
        .chain(res_f)
        .filter_map(|f| f.error)
    {
        if !errors.contains(&e) {
            errors.push(e);
        }
    }
    errors.truncate(2);
    let body_blocked = engine_blocked
        .clone()
        .filter(|_| !(at_war && !why_lines.is_empty() && d.kind != Some(TreatyKind::Peace)));
    let offer_enabled = blocked.is_none();
    let ask = view.diplomacy.deals && more;
    let use_price = can_pay
        && view.diplomacy.deals
        && gold_both
        && engine_blocked.is_none()
        && !short
        && price.is_some_and(|p| deals::clamp_gold(p) < d.gold);
    let when = action.as_ref().filter(|_| offer_enabled);
    DealPage {
        team,
        title: format!("Deal with {name}"),
        name: name.clone(),
        kinds: chips
            .iter()
            .map(|c| KindChip {
                kind: c.kind,
                name: treaty_name(c.kind),
                on: d.kind == Some(c.kind),
                enabled: c.why.is_none(),
                why: c.why.clone(),
            })
            .collect(),
        why: why_lines.clone(),
        deals: view.diplomacy.deals,
        you_give,
        they_give,
        explain,
        replaces,
        blocked: body_blocked,
        errors,
        offer_why: if !offer_enabled {
            blocked.clone()
        } else if doomed {
            verdict.as_ref().map(|v| match v.strong.as_deref() {
                Some(strong) => format!("{strong} {}", v.text),
                None => v.text.clone(),
            })
        } else {
            None
        },
        verdict,
        ask,
        use_price,
        offer_filled: offer_enabled && !ask && !doomed,
        offer_enabled,
        when: if when.is_some() && theirs_open {
            Some("Sending a counter-offer ends their offer.".into())
        } else {
            when.filter(|_| !doomed)
                .map(|a| format!("If accepted, can start on turn {}.", a.effective_turn))
        },
        when_full: when.map(|a| {
            format!(
                "Sent when you end the turn; {name} answer within 3 turns. If they accept, it can start on turn {}.",
                a.effective_turn
            )
        }),
    }
}

/// The forecasts under the terms: the Gold, the Gold a turn, and one per lease in the draft's order.
struct Forecasts {
    gold: Option<Forecast>,
    gpt: Option<Forecast>,
    food: Option<Forecast>,
    resources: Vec<Forecast>,
}

/// A forecast as the body shows it under its term: its words, the error left to the dock.
fn under(f: Option<&Forecast>) -> Option<Forecast> {
    f.map(|f| Forecast {
        tone: f.tone,
        text: f.text.clone(),
        error: None,
    })
}

/// `You give` and `The Spartans give` (TS `DealPage`'s two `Side`s). Gold terms only when both sides use Gold.
fn sides(
    view: &PlayerView,
    rest: &[Order],
    d: &Draft,
    they: &str,
    gold_both: bool,
    forecasts: &Forecasts,
) -> (Side, Side) {
    let lease = legatum_client::deals::RESOURCE_DEAL_TURNS;
    let free = free_gold(view, rest);
    let free_gpt = deals::free_gpt(view, rest);
    let revealed = deals::mutually_revealed_resources(view, d.team, &d.resources);
    let in_deal = |r: Resource| d.resources.iter().any(|t| t.resource == r);
    let side = |mine: bool| -> Side {
        let sign = if mine { 1 } else { -1 };
        let gold = (d.gold * sign).max(0);
        let gpt = (d.gpt * sign).max(0);
        let food = (d.food * sign).max(0);
        // A term sits on one side: Gold you ask for can't be added to what you give.
        let gold_here = d.gold * sign >= 0 && gold_both;
        let gpt_here = d.gpt * sign >= 0 && gold_both;
        let mut terms = Vec::new();
        if gold > 0 && gold_here {
            terms.push(Term {
                key: "gold".into(),
                unit: "Gold".into(),
                value: gold,
                max: MAX_DEAL_GOLD,
                step: DEAL_GOLD_STEP,
                forecast: under(forecasts.gold.as_ref()),
            });
        }
        if gpt > 0 && gpt_here {
            terms.push(Term {
                key: "gpt".into(),
                unit: "Gold a turn".into(),
                value: gpt,
                max: MAX_DEAL_GPT,
                step: DEAL_GPT_STEP,
                forecast: under(forecasts.gpt.as_ref()),
            });
        }
        if food > 0 {
            terms.push(Term {
                key: "food".into(),
                unit: "Food a turn".into(),
                value: food,
                max: MAX_DEAL_FOOD,
                step: 1,
                forecast: under(forecasts.food.as_ref()),
            });
        }
        for (i, t) in d.resources.iter().enumerate() {
            if t.amount * sign <= 0 {
                continue;
            }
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
                forecast: under(forecasts.resources.get(i)),
            });
        }
        let mut add = Vec::new();
        let connected = deals::trade_connected(view, d.team);
        if gold == 0 && gold_here && (connected || d.kind == Some(TreatyKind::Peace)) {
            add.push(AddChip {
                key: "gold".into(),
                label: "+ Gold".into(),
                start: if mine { free.clamp(1, 50) } else { 50 },
            });
        }
        if gpt == 0 && gpt_here && connected {
            add.push(AddChip {
                key: "gpt".into(),
                label: "+ Gold a turn".into(),
                start: if mine { free_gpt.clamp(1, 5) } else { 5 },
            });
        }
        if d.food == 0 && connected {
            let spare = deals::free_food(view, d.team, &d.resources);
            if !mine || spare > 0 {
                add.push(AddChip {
                    key: "food".into(),
                    label: if mine {
                        format!("+ Food ({spare} spare)")
                    } else {
                        "+ Food a turn".into()
                    },
                    start: 1,
                });
            }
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
                format!("{they} give")
            },
            factions: view
                .players
                .iter()
                .filter(|p| {
                    if mine {
                        p.id == view.me
                    } else {
                        p.team == d.team && p.alive
                    }
                })
                .map(|p| p.faction)
                .collect(),
            terms,
            note: (mine && gold_both).then(|| {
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
    if d.needs_road(view) {
        return Err(deals::TRADE_ROAD_REQUIRED.to_string());
    }
    if d.kind == Some(TreatyKind::Trade)
        && d.gold == 0
        && d.gpt == 0
        && d.food == 0
        && d.resources.is_empty()
    {
        return Err("Add Gold, Food or a strategic resource to propose a Trade deal.".into());
    }
    let error = [
        deals::offer_gold_forecast(view, d.gold, &rest),
        deals::offer_gpt_forecast(view, d.gpt, &rest),
        deals::offer_food_forecast(view, d.team, d.food, &d.resources),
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
            d.food,
            &d.resources,
        )),
    }
}

/// The coalition's call on the Rivals page (TS `RaceDock`): the headline, pact and rule sit in a "Coalition" section
/// at the top of the body; the dock keeps only the button, and the red War note while it is armed.
#[derive(Debug, Serialize)]
pub struct CoalitionDock {
    pub team: TeamId,
    /// "2 VP from a Swiss win", "The Swiss lead by 3 VP".
    pub headline: String,
    /// The whole sentence, for VoiceOver: "The Swiss are 2 VP from winning."
    pub line: String,
    /// Who has joined and how close it is to War.
    pub pact: Option<String>,
    /// "queued", "pledge", "declare" or "blocked".
    pub kind: &'static str,
    /// The button's verb ("Join the coalition", "Declare War", "Declare War and join").
    pub label: Option<String>,
    /// What the button does, for VoiceOver ("Declare War on the Swiss").
    pub spoken: Option<String>,
    /// What the move brings, said in the section before the tap.
    pub rule: Vec<String>,
    /// The dock's red line while Declare War is armed: "War starts when you end the turn."
    pub armed: Option<String>,
    pub why: Option<String>,
    /// The queued pledge, with ×. A queued War or Alliance keeps its trace on the empire's row, not here: one order,
    /// one trace a screen.
    pub queued: Vec<QueuedPart>,
}

/// "2 VP from a Swiss win", "The Swiss win if they keep their VP", "The Swiss lead by 3 VP": the headline, short.
pub fn coalition_headline(view: &PlayerView, r: &coalition::RivalWin) -> String {
    let unmet = legatum_client::diplomacy::unmet_team(view, r.team);
    if r.left > coalition::NEAR_VP {
        return if unmet {
            format!("An unknown empire leads by {} VP", r.lead)
        } else {
            format!(
                "{} lead by {} VP",
                coalition::capitalised(&coalition::head_name(view, r.team)),
                r.lead
            )
        };
    }
    if r.left == 0 {
        return if unmet {
            "An unknown empire wins if it keeps its VP".into()
        } else {
            format!(
                "{} win if they keep their VP",
                coalition::capitalised(&coalition::head_name(view, r.team))
            )
        };
    }
    // "a Swiss win" can't say which Swiss.
    let twin = view
        .players
        .iter()
        .any(|p| p.team == r.team && legatum_client::diplomacy::twin_seat(view, p).is_some());
    if twin && !unmet {
        return coalition::rival_line(view, r)
            .trim_end_matches('.')
            .to_string();
    }
    let win = if unmet {
        "an unknown empire\u{2019}s win".to_string()
    } else {
        let adjective = view
            .players
            .iter()
            .find(|p| p.team == r.team)
            .map_or("rival", |p| {
                legatum_core::data::faction_adjective(p.faction)
            });
        let article = if adjective.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        format!("{article} {adjective} win")
    };
    format!("{} VP from {win}", r.left)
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
        headline: coalition_headline(view, &rival),
        line: coalition::coalition_line(view, &rival),
        pact: coalition::pact_against(view, rival.team).and_then(|p| coalition::pact_line(view, p)),
        kind: "blocked",
        label: None,
        spoken: None,
        rule: Vec::new(),
        armed: None,
        why: None,
        queued: Vec::new(),
    };
    match mv {
        Move::Queued { lines } => {
            dock.kind = "queued";
            dock.queued = lines.into_iter().filter(|l| l.cancel == "pledge").collect();
        }
        Move::Pledge { label } => {
            dock.kind = "pledge";
            dock.spoken = Some(format!("Join the coalition against {people}"));
            dock.label = Some(label);
            // The Join button's rule (TS `pactRule`).
            dock.rule.push(format!(
                "Free. The coalition declares War together once its armies near {people} match theirs."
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
                let starts = if a.effective_turn > view.turn + 1 {
                    format!("War starts on turn {}.", a.effective_turn)
                } else {
                    "War starts when you end the turn.".into()
                };
                dock.rule.push(starts.clone());
                dock.armed = Some(starts);
            }
            for t in &allies {
                dock.rule.push(format!(
                    "Offers an Alliance to {}.",
                    coalition::head_name_if_met(view, *t)
                ));
            }
            if coalition::pledges_with_war(view, rival.team, &allies, orders) {
                dock.rule.push("You join the coalition next turn.".into());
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
        v.diplomacy.commercial_partners = vec![PlayerId(1)];
        v.diplomacy.pact = Some(PactView {
            betrayal_through: None,
            conquest: None,
            neighbour: false,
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
        assert_eq!(dock.headline, "2 VP from a Swiss win");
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
    fn a_rival_sharing_its_people_with_another_team_is_named_by_seat() {
        let mut v = view();
        v.diplomacy.pact = None;
        let mut players = v.players.to_vec();
        players[2].faction = Faction::Switzerland;
        players[1].name = "AI 2".into();
        v.players = players.into();
        let dock = coalition_dock(&v, &[]).unwrap();
        assert_eq!(dock.headline, "The Swiss · AI 2 are 2 VP from winning");
        assert_eq!(
            dock.spoken.as_deref(),
            Some("Declare War on the Swiss · AI 2")
        );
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
        // The War's trace is on the Swiss row, not in the coalition's section: one order, one trace a screen.
        assert!(dock.queued.is_empty());
        assert!(orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })));
        cancel_part(&mut orders, "war", TeamId(1));
        assert!(orders.is_empty());
    }

    #[test]
    fn a_rival_at_the_target_wins_if_they_keep_their_vp() {
        let mut v = view();
        let standings: Vec<_> = v
            .standings
            .iter()
            .map(|s| legatum_core::view::TeamStanding {
                vp: if s.team == TeamId(1) { 10 } else { 0 },
                ..s.clone()
            })
            .collect();
        v.standings = standings.into();
        let dock = coalition_dock(&v, &[]).unwrap();
        assert_eq!(dock.headline, "The Swiss win if they keep their VP");
        assert_eq!(dock.line, "The Swiss have 10 VP and are holding it.");
    }

    #[test]
    fn treaty_row_prices_the_connected_seat_of_an_ai_team() {
        let mut v = view();
        v.players[2].team = TeamId(1);
        v.diplomacy.commercial_partners = vec![PlayerId(2)];
        let mut asked = None;
        crate::rivals::offer_row(&v, &[], TeamId(1), TreatyKind::OpenBorders, &mut |ai, _| {
            asked = Some(ai);
            None
        });
        assert_eq!(asked, Some(PlayerId(2)));
    }

    #[test]
    fn food_trade_uses_the_buyers_connected_surplus() {
        let mut v = view();
        let team = TeamId(1);
        v.diplomacy.exportable_food = vec![(PlayerId(1), 4)];
        let mut d = Draft::open(&v, team, Some(TreatyKind::Trade), 0);
        d.food = 3;
        let page = deal_page(&v, &[], &d, &mut |_, _, _, food, _| {
            assert_eq!(food, 3);
            None
        });
        assert!(page.offer_enabled);
        assert_eq!(page.you_give.unwrap().terms[0].key, "food");
        assert!(matches!(
            offer_order(&v, &[], &d),
            Ok(Order::ProposeTreaty {
                food_per_turn: 3,
                ..
            })
        ));
        let other = Order::ProposeTreaty {
            to: TeamId(2),
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 2,
            resources: vec![],
        };
        assert!(offer_order(&v, &[other], &d).is_ok());
        d.food = 5;
        assert_eq!(
            offer_order(&v, &[], &d).unwrap_err(),
            "You can supply up to 4 Food a turn."
        );
        d.food = -2;
        let order = offer_order(&v, &[], &d).unwrap();
        assert_eq!(
            crate::rivals::deal_terms(&order),
            " · they give 2 Food a turn for 30 turns"
        );
        v.diplomacy.commercial_partners.clear();
        assert_eq!(
            offer_order(&v, &[], &d).unwrap_err(),
            deals::TRADE_ROAD_REQUIRED
        );
        d.kind = Some(TreatyKind::OpenBorders);
        assert_eq!(
            offer_order(&v, &[], &d).unwrap_err(),
            deals::TRADE_ROAD_REQUIRED
        );
        d.food = 0;
        assert!(offer_order(&v, &[], &d).is_ok());
    }

    #[test]
    fn a_gold_price_that_cannot_be_paid_says_whose_rule_it_is() {
        // Seats 0 (you) and 1; the Inca use no Gold.
        for (inca, text) in [
            (0, "They want Gold for these terms, but you use no Gold."),
            (
                1,
                "They want Gold for these terms, but you can\u{2019}t give Gold to the Inca.",
            ),
        ] {
            let mut v = view();
            v.players[inca].faction = Faction::Inca;
            let d = Draft {
                team: TeamId(1),
                kind: Some(TreatyKind::OpenBorders),
                gold: 0,
                gpt: 0,
                food: 0,
                resources: Vec::new(),
            };
            let page = deal_page(&v, &[], &d, &mut |_, _, _, _, _| {
                Some(DealQuote {
                    acceptable: true,
                    gold: 40,
                    ..DealQuote::default()
                })
            });
            assert_eq!(page.verdict.unwrap().text, text);
            assert!(!page.ask && !page.offer_filled);
            assert_eq!(page.offer_why.as_deref(), Some(text));
            assert!(page.when.is_none(), "a doomed offer promises no start");
            assert!(page.when_full.is_some(), "it can still be sent");
        }
    }

    #[test]
    fn use_their_price_shows_only_for_a_lower_price_you_can_pay() {
        let v = view();
        let have = free_gold(&v, &[]);
        let shows = |gold: i32, price: i32| {
            let d = Draft {
                team: TeamId(1),
                kind: Some(TreatyKind::OpenBorders),
                gold,
                gpt: 0,
                food: 0,
                resources: Vec::new(),
            };
            deal_page(&v, &[], &d, &mut |_, _, _, _, _| {
                Some(DealQuote {
                    acceptable: true,
                    gold: price,
                    ..DealQuote::default()
                })
            })
            .use_price
        };
        assert!(shows(0, -20), "they would pay you");
        assert!(!shows(0, 0), "their price is on the table");
        assert!(!shows(0, 20), "they want more");
        assert!(
            !shows(have + 50, have + 10),
            "a price above your Gold can't be met"
        );
    }

    #[test]
    fn a_refusal_is_spoken_whole_and_an_offer_that_cannot_be_sent_has_no_start() {
        let v = view();
        let page = |gpt: i32| {
            let d = Draft {
                team: TeamId(1),
                kind: Some(TreatyKind::OpenBorders),
                gold: 0,
                gpt,
                food: 0,
                resources: Vec::new(),
            };
            deal_page(&v, &[], &d, &mut |_, _, _, _, _| {
                Some(DealQuote {
                    reason: Some("You lead the victory race.".into()),
                    ..DealQuote::default()
                })
            })
        };
        let refused = page(0);
        assert_eq!(
            refused.offer_why.as_deref(),
            Some(
                "The Swiss won\u{2019}t agree to Open Borders at any price right now. You lead the victory race."
            )
        );
        let blocked = page(999);
        assert!(!blocked.offer_enabled);
        assert!(blocked.when.is_none() && blocked.when_full.is_none());
    }
}
