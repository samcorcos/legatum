//! The deal table from the player's side (rules 61 and 107): Gold, Food and strategic resources in an
//! offer, what each side has free to promise, the forecasts under each term, why an agreement can't be offered, and
//! the AI's answer at the terms on the table. Pure functions over a `PlayerView` and the seat's pending orders.
//! Mirrors `app/src/deals.ts` (`promisedGpt`, `freeGpt`, `offerGoldForecast`, `offerGptForecast`,
//! `freeExportableResource`, `theirExportableResource`, `mutuallyRevealedResources`, `offerResourcesForecast`,
//! `withDealTerms`), `app/src/quickTrade.ts` (`DEAL_KINDS`, `proposeAction`, `firstDealKind`, `unavailableReason`,
//! `aiDealTargetForTerms`), `app/src/offerStatus.ts` (`pendingOfferReason`) and
//! `app/src/dealDraft.ts` (`dealVerdict`, the draft's answer and price).
//!
//! The parity test `app/src/client.wasm.test.ts` checks the forecasts, the chips and the verdicts against the TS.

use crate::diplomacy::{
    ai_deal_target, diplomacy_slot, empire_name, free_gold, peace_lump, peace_paid,
    relation_misfit, relation_with, treaty_name,
};
use crate::report::with_the;
use crate::stock::PlannedStock;
use legatum_core::diplomacy::{
    DiplomaticAction, MAX_DEAL_FOOD, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, PeaceProposal,
    RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::industry::SupplyKind;
use legatum_core::view::{PlayerPublic, PlayerView};
use legatum_core::{Order, PlayerId, TeamId};
use serde::{Deserialize, Serialize};

/// Gold a turn lasts this many turns.
pub const GPT_DEAL_TURNS: u32 = legatum_core::data::GPT_DEAL_TURNS;

/// Every agreement chip on the deal table, in the web's order (TS `DEAL_KINDS`).
pub const DEAL_KINDS: [TreatyKind; 4] = [
    TreatyKind::OpenBorders,
    TreatyKind::Peace,
    TreatyKind::Alliance,
    TreatyKind::Trade,
];

/// Core's reason for an offer blocked by your own open offer to the same empire (TS `OUTSTANDING`).
pub const OUTSTANDING: &str = "You already have an open offer with them";

pub fn clamp_gold(n: i32) -> i32 {
    n.clamp(-MAX_DEAL_GOLD, MAX_DEAL_GOLD)
}

pub fn clamp_gpt(n: i32) -> i32 {
    n.clamp(-MAX_DEAL_GPT, MAX_DEAL_GPT)
}

pub fn clamp_food(n: i32) -> i32 {
    n.clamp(-MAX_DEAL_FOOD, MAX_DEAL_FOOD)
}

pub use legatum_core::diplomacy::NO_TRADE_ROUTE as TRADE_ROAD_REQUIRED;

pub fn trade_connected(view: &PlayerView, team: TeamId) -> bool {
    view.players
        .iter()
        .any(|p| p.team == team && p.alive && view.diplomacy.commercial_partners.contains(&p.id))
}

pub fn clamp_resource(n: i32) -> i32 {
    n.clamp(-MAX_DEAL_RESOURCE, MAX_DEAL_RESOURCE)
}

/// Thousands grouped, as every Gold figure reads ("1,200").
pub fn thousands(n: i32) -> String {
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

/// A resource as the deal table names it ("Iron").
/// The order without the ones toward `team` (TS `withoutOrdersTo`): an offer to them replaces whatever is queued.
pub fn without_orders_to(view: &PlayerView, orders: &[Order], team: TeamId) -> Vec<Order> {
    orders
        .iter()
        .filter(|o| diplomacy_slot(view, o) != Some(crate::diplomacy::Slot::Team(team)))
        .cloned()
        .collect()
}

/// An offer's Gold a turn from the viewer's side: positive the viewer receives it (TS `gptForViewer`).
pub fn gpt_for_viewer(view: &PlayerView, p: &PeaceProposal) -> i32 {
    if p.from == view.team {
        -p.gold_per_turn
    } else {
        p.gold_per_turn
    }
}

/// An offer's resource terms from the viewer's side: positive the viewer receives (TS `resourcesForViewer`).
pub fn resources_for_viewer(view: &PlayerView, p: &PeaceProposal) -> Vec<ResourceTerm> {
    let sign = if p.from == view.team { -1 } else { 1 };
    p.resources
        .iter()
        .filter(|t| t.amount != 0)
        .map(|t| ResourceTerm {
            resource: t.resource,
            amount: t.amount * sign,
        })
        .collect()
}

/// Gold a turn queued orders already promise (TS `promisedGpt`).
pub fn promised_gpt(view: &PlayerView, orders: &[Order]) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::ProposeTreaty { gold_per_turn, .. } => (*gold_per_turn).max(0),
            Order::ProposeSettlement { concession, .. } => {
                peace_paid(view, *concession).map_or(0, |c| c.gold_per_turn)
            }
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map_or(0, |p| (-gpt_for_viewer(view, p)).max(0)),
            _ => 0,
        })
        .sum()
}

/// Gold a turn left to promise: the positive net income less what queued orders promise (TS `freeGpt`).
pub fn free_gpt(view: &PlayerView, orders: &[Order]) -> i32 {
    // Net income already includes connected payments. A suspended payment is
    // still promised, even though it won't leave the treasury this turn.
    let suspended = view
        .diplomacy
        .gpt_deals
        .iter()
        .filter(|g| {
            g.from == view.me && g.turns_left > 0 && view.diplomacy.blocked_partners.contains(&g.to)
        })
        .map(|g| g.gold_per_turn)
        .fold(0_i32, i32::saturating_add);
    view.economy
        .gold_per_turn
        .total
        .saturating_sub(suspended)
        .min(view.diplomacy.offer_gpt_cap.unwrap_or(i32::MAX))
        .saturating_sub(promised_gpt(view, orders))
        .max(0)
}

/// A forecast line under a term of an offer we are making; `error` when it can't be sent so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Forecast {
    /// "cost" or "gain".
    pub tone: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The forecast under the Gold of an offer we make: positive we pay, negative we ask (TS `offerGoldForecast`).
pub fn offer_gold_forecast(view: &PlayerView, gold: i32, orders: &[Order]) -> Option<Forecast> {
    let g = clamp_gold(gold);
    if g == 0 {
        return None;
    }
    let have = free_gold(view, orders);
    if g > 0 {
        let most = thousands(have.max(0));
        return Some(Forecast {
            tone: "cost",
            text: format!("You pay {} Gold when they accept.", thousands(g)),
            error: (g > have).then(|| format!("You have {most} Gold, so offer at most {most}.")),
        });
    }
    Some(Forecast {
        tone: "gain",
        text: format!("They pay you {} Gold when they accept.", thousands(-g)),
        error: None,
    })
}

/// The forecast under Gold a turn: who pays, for 30 turns, inside the spare income (TS `offerGptForecast`).
pub fn offer_gpt_forecast(view: &PlayerView, gpt: i32, orders: &[Order]) -> Option<Forecast> {
    let g = clamp_gpt(gpt);
    if g == 0 {
        return None;
    }
    let turns = GPT_DEAL_TURNS as i32;
    let cap = free_gpt(view, orders);
    // Over what we can spare, only the error says so.
    let spare = if g > cap {
        String::new()
    } else {
        format!(" You have {cap} Gold a turn to spare.")
    };
    if g > 0 {
        return Some(Forecast {
            tone: "cost",
            text: format!(
                "You pay {g} Gold a turn for {turns} turns ({} total).{spare}",
                thousands(g * turns)
            ),
            error: (g > cap).then(|| {
                if cap == 0 {
                    "You have no spare Gold income to promise.".to_string()
                } else {
                    format!("You have {cap} Gold a turn to spare, so offer at most {cap}.")
                }
            }),
        });
    }
    Some(Forecast {
        tone: "gain",
        text: format!(
            "They pay you {} Gold a turn for {turns} turns ({} total).",
            -g,
            thousands(-g * turns)
        ),
        error: None,
    })
}

/// How much `resource` `player` could sell now, if mutually revealed (TS `spareSupplyOf`).
pub fn spare_supply_of(view: &PlayerView, player: PlayerId, resource: SupplyKind) -> Option<i32> {
    view.diplomacy
        .spare_supply
        .get(&player)
        .and_then(|m| m.get(&resource))
        .copied()
}

/// What `terms` give of `resource`.
fn given(terms: &[ResourceTerm], resource: SupplyKind) -> i32 {
    terms
        .iter()
        .find(|t| t.resource == resource)
        .map_or(0, |t| t.amount.max(0))
}

/// Units of `resource` already pledged in open offers the viewer sent (TS `pendingOutgoingResources`).
pub fn pending_outgoing_resources(view: &PlayerView, resource: SupplyKind) -> i32 {
    view.diplomacy
        .proposals
        .iter()
        .filter(|p| p.proposer == view.me)
        .map(|p| {
            let peace = p.settlement.as_ref().and_then(|s| s.concession);
            given(&p.resources, resource) + peace_lump(view, peace, resource)
        })
        .sum()
}

/// Units of `resource` queued orders already promise to give or sell (TS `promisedResources`).
pub fn promised_resources(view: &PlayerView, orders: &[Order], resource: SupplyKind) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::ProposeTreaty { resources, .. } => given(resources, resource),
            Order::ProposeSettlement { concession, .. } => peace_lump(view, *concession, resource),
            Order::MarketSell { kind, amount } if *kind == resource => *amount,
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map_or(0, |p| {
                    resources_for_viewer(view, p)
                        .into_iter()
                        .find(|t| t.resource == resource)
                        .map_or(0, |t| (-t.amount).max(0))
                        + peace_lump(
                            view,
                            p.settlement.as_ref().and_then(|s| s.concession),
                            resource,
                        )
                }),
            _ => 0,
        })
        .sum()
}

/// Units of `resource` that queued builds, purchases and upgrades use.
fn used_by_orders(view: &PlayerView, orders: &[Order], resource: SupplyKind) -> i32 {
    let now = PlannedStock::from_view(view).free(resource, None);
    (now - PlannedStock::after(view, orders, &[])
        .0
        .free(resource, None))
    .max(0)
}

/// Units of `resource` the viewer can still sell (TS `freeExportableResource`).
pub fn free_exportable_resource(view: &PlayerView, orders: &[Order], resource: SupplyKind) -> i32 {
    let spare = spare_supply_of(view, view.me, resource).unwrap_or(0);
    (spare
        - used_by_orders(view, orders, resource)
        - pending_outgoing_resources(view, resource)
        - promised_resources(view, orders, resource))
    .max(0)
}

/// Living members of `team` that alone meet core's single-recipient rule for `terms` (TS `eligibleTeamRecipients`):
/// they have revealed every resource and hold what is asked of them.
pub fn eligible_team_recipients<'v>(
    view: &'v PlayerView,
    team: TeamId,
    terms: &[ResourceTerm],
) -> Vec<&'v PlayerPublic> {
    view.players
        .iter()
        .filter(|p| {
            p.team == team
                && p.alive
                && view.diplomacy.commercial_partners.contains(&p.id)
                && terms.iter().filter(|t| t.amount != 0).all(|t| {
                    spare_supply_of(view, p.id, t.resource).is_some_and(|n| n >= -t.amount)
                })
        })
        .collect()
}

/// The most spare `resource` an eligible member of `team` has (TS `theirExportableResource`).
pub fn their_exportable_resource(
    view: &PlayerView,
    team: TeamId,
    resource: SupplyKind,
    terms: &[ResourceTerm],
) -> i32 {
    eligible_team_recipients(view, team, terms)
        .iter()
        .filter_map(|p| spare_supply_of(view, p.id, resource))
        .fold(0, i32::max)
}

/// Materials an eligible member of `team` can trade too: raw resources in era order, then goods
/// (TS `mutuallyRevealedResources`).
pub fn mutually_revealed_resources(
    view: &PlayerView,
    team: TeamId,
    terms: &[ResourceTerm],
) -> Vec<SupplyKind> {
    let candidates = eligible_team_recipients(view, team, terms);
    if candidates.is_empty() {
        return Vec::new();
    }
    SupplyKind::ALL
        .into_iter()
        .filter(|r| {
            candidates
                .iter()
                .any(|p| spare_supply_of(view, p.id, *r).is_some())
        })
        .collect()
}

/// One forecast per resource in an offer we make, and the single-recipient check (TS `offerResourcesForecast`).
pub fn offer_resources_forecast(
    view: &PlayerView,
    team: TeamId,
    resources: &[ResourceTerm],
    orders: &[Order],
) -> Vec<Forecast> {
    let active: Vec<ResourceTerm> = resources
        .iter()
        .filter_map(|raw| {
            let amount = clamp_resource(raw.amount);
            (amount != 0).then_some(ResourceTerm {
                resource: raw.resource,
                amount,
            })
        })
        .collect();
    let eligible = eligible_team_recipients(view, team, &active);
    let mut out = Vec::new();
    for term in &active {
        let amount = term.amount;
        let name = term.resource.name();
        if amount > 0 {
            let cap = free_exportable_resource(view, orders, term.resource);
            let pending = pending_outgoing_resources(view, term.resource);
            // Over what we can spare, only the error says so.
            let spare = if amount > cap {
                String::new()
            } else {
                format!(" You have {cap} free.")
            };
            out.push(Forecast {
                tone: "cost",
                text: format!("You give {amount} {name} when they accept.{spare}"),
                error: (amount > cap).then(|| {
                    if cap == 0 {
                        if pending > 0 {
                            format!("Your free {name} is already promised in an open offer.")
                        } else {
                            format!("You have no free {name}.")
                        }
                    } else {
                        format!("You have {cap} {name} free, so offer at most {cap}.")
                    }
                }),
            });
        } else {
            let want = -amount;
            let cap = their_exportable_resource(view, team, term.resource, &[]);
            out.push(Forecast {
                tone: "gain",
                text: format!("They give you {want} {name} when they accept."),
                error: (want > cap).then(|| {
                    if cap == 0 {
                        format!("They have no free {name}.")
                    } else {
                        format!("They have {cap} {name} free, so ask for at most {cap}.")
                    }
                }),
            });
        }
    }
    if !active.is_empty() && !out.iter().any(|f| f.error.is_some()) && eligible.is_empty() {
        let text = "No single empire on that team can give all these resources: ask for fewer.";
        out.push(Forecast {
            tone: "cost",
            text: text.into(),
            error: Some(text.into()),
        });
    }
    out
}

/// The offer with its deal terms, each left out when 0 or empty (TS `withDealTerms`).
pub fn with_deal_terms(
    order: &Order,
    gold: i32,
    gpt: i32,
    food: i32,
    resources: &[ResourceTerm],
) -> Order {
    match order {
        Order::ProposeTreaty { to, kind, .. } => Order::ProposeTreaty {
            to: *to,
            kind: *kind,
            gold: clamp_gold(gold),
            gold_per_turn: clamp_gpt(gpt),
            food_per_turn: clamp_food(food),
            resources: resources
                .iter()
                .map(|t| ResourceTerm {
                    resource: t.resource,
                    amount: clamp_resource(t.amount),
                })
                .filter(|t| t.amount != 0)
                .collect(),
        },
        other => other.clone(),
    }
}

/// Your team's offer still waiting for `team`'s answer (TS `pendingOffer`). An offer of theirs is no bar: yours replaces it.
pub fn pending_offer(view: &PlayerView, team: TeamId) -> Option<&PeaceProposal> {
    view.diplomacy
        .proposals
        .iter()
        .find(|p| p.from == view.team && p.to == team)
}

/// "Athens’", "Sparta’s" (TS `possessiveName`).
pub fn possessive(name: &str) -> String {
    if name.ends_with('s') {
        format!("{name}\u{2019}")
    } else {
        format!("{name}\u{2019}s")
    }
}

/// Why another offer to `team` waits while one of yours is open (TS `pendingOfferReason`).
pub fn pending_offer_reason(view: &PlayerView, team: TeamId) -> Option<String> {
    let p = pending_offer(view, team)?;
    let them = with_the(&empire_name(view, team));
    let kind = treaty_name(p.kind);
    Some(format!(
        "Waiting for {} answer to your {kind} offer, due turn\u{a0}{}.",
        possessive(&them),
        p.respond_by
    ))
}

/// The offer of `kind` the core would take from us to `team` now; a standalone Trade, which the core leaves out,
/// is made up as the web does (TS `proposeAction`).
pub fn propose_action(
    view: &PlayerView,
    team: TeamId,
    kind: TreatyKind,
) -> Option<DiplomaticAction> {
    if let Some(a) = view.diplomacy.actions.iter().find(
        |a| matches!(&a.order, Order::ProposeTreaty { to, kind: k, .. } if *to == team && *k == kind),
    ) {
        let mut action = a.clone();
        if kind == TreatyKind::Trade
            && action.blocked_reason.is_none()
            && !trade_connected(view, team)
        {
            action.blocked_reason = Some(TRADE_ROAD_REQUIRED.into());
        }
        return Some(action);
    }
    if kind != TreatyKind::Trade || !view.diplomacy.deals || team == view.team {
        return None;
    }
    let met = view.diplomacy.met.contains(&team);
    let at_war = relation_with(view, team).is_none_or(|r| r.state == RelationState::War);
    let blocked = if !met {
        Some("Not met yet.".to_string())
    } else if at_war {
        Some("At War: make Peace first.".to_string())
    } else if pending_offer(view, team).is_some() {
        Some(OUTSTANDING.to_string())
    } else if !trade_connected(view, team) {
        Some(TRADE_ROAD_REQUIRED.to_string())
    } else {
        None
    };
    Some(DiplomaticAction {
        order: Order::ProposeTreaty {
            to: team,
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        },
        effective_turn: view.turn + 1,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        blocked_reason: blocked,
    })
}

/// Why `kind` can't be offered to `team` now, the relation's misfit first (TS `unavailableReason`).
pub fn unavailable_reason(
    view: &PlayerView,
    team: TeamId,
    kind: TreatyKind,
    action: Option<&DiplomaticAction>,
) -> String {
    if let Some(m) = relation_misfit(view, team, kind) {
        return m.to_string();
    }
    if let Some(why) = action.and_then(|a| a.blocked_reason.as_deref()) {
        return if why == OUTSTANDING {
            pending_offer_reason(view, team).unwrap_or_else(|| why.to_string())
        } else {
            why.to_string()
        };
    }
    "Not available right now.".into()
}

/// An agreement chip and why it is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KindChip {
    pub kind: TreatyKind,
    pub why: Option<String>,
}

/// The deal table's agreement chips: Open Borders and Trade only with deals on (the `kinds` of TS `useDealDraft`).
pub fn deal_kinds(view: &PlayerView, team: TeamId) -> Vec<KindChip> {
    DEAL_KINDS
        .into_iter()
        .filter(|k| {
            view.diplomacy.deals || !matches!(k, TreatyKind::OpenBorders | TreatyKind::Trade)
        })
        .map(|kind| {
            let a = propose_action(view, team, kind);
            let off = a.as_ref().is_none_or(|a| a.blocked_reason.is_some());
            KindChip {
                kind,
                why: off.then(|| unavailable_reason(view, team, kind, a.as_ref())),
            }
        })
        .collect()
}

/// The agreement the deal table opens on: the asked one, else the first we can offer (TS `firstDealKind`).
pub fn first_deal_kind(
    view: &PlayerView,
    team: TeamId,
    asked: Option<TreatyKind>,
) -> Option<TreatyKind> {
    let open =
        |k: TreatyKind| propose_action(view, team, k).is_some_and(|a| a.blocked_reason.is_none());
    if let Some(k) = asked
        && open(k)
    {
        return Some(k);
    }
    DEAL_KINDS.into_iter().find(|k| open(*k))
}

/// The AI seat on `team` that answers an offer with these terms (TS `aiDealTargetForTerms`).
pub fn ai_deal_target_for_terms(
    view: &PlayerView,
    team: TeamId,
    resources: &[ResourceTerm],
) -> Option<PlayerId> {
    let base = ai_deal_target(view, team)?;
    // Food and Gold also need a road. Prefer a connected responder even
    // with no resource terms, retaining the fallback for diplomacy alone.
    Some(
        eligible_team_recipients(view, team, resources)
            .iter()
            .find(|p| !p.is_human)
            .map_or(base, |p| p.id),
    )
}

/// An AI's answer to an offer (`Game::suggest_trade_gold_json`): the Gold at which it accepts (positive: you pay).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealQuote {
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
}

/// They take an offer of `gold` (positive: we pay) at this price (TS `acceptsAt`).
pub fn accepts_at(q: &DealQuote, gold: i32) -> bool {
    q.acceptable && !q.no_answer && !q.unavailable && gold >= q.gold
}

/// Their price as the engine gives it, or none to ask (a human empire).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteState {
    Done(DealQuote),
    /// A human empire: they answer for themselves.
    Human,
    /// The engine has no price for it.
    Unsupported,
}

/// Their answer to the terms on the table, in words; `strong` leads in bold (TS `DealVerdict`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verdict {
    /// "muted", "yes" or "no".
    pub tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strong: Option<String>,
    pub text: String,
}

/// Their answer at these terms (TS `dealVerdict`, less its online states).
pub fn deal_verdict(
    view: &PlayerView,
    team: TeamId,
    kind: TreatyKind,
    gold: i32,
    gpt: i32,
    has_resources: bool,
    quote: &QuoteState,
) -> Option<Verdict> {
    let name = crate::coalition::head_name(view, team);
    let they = crate::coalition::capitalised(&name);
    let muted = |text: String| Verdict {
        tone: "muted",
        strong: None,
        text,
    };
    if kind == TreatyKind::Trade && gold == 0 && gpt == 0 && !has_resources {
        return Some(muted(
            "Add Gold, Food or a material to see their price.".into(),
        ));
    }
    let q = match quote {
        QuoteState::Human => {
            return Some(muted(format!(
                "{they} answer for themselves: a player leads them."
            )));
        }
        QuoteState::Unsupported => {
            return Some(muted(format!(
                "Live price quotes aren\u{2019}t available for {name} in this mode."
            )));
        }
        QuoteState::Done(q) => q,
    };
    let treaty = treaty_name(kind);
    // A refusal leads with what they won't do and gives the engine's reason when it has one.
    let refusal = |line: String| match &q.reason {
        Some(r) => Verdict {
            tone: "no",
            strong: Some(line),
            text: r.clone(),
        },
        None => Verdict {
            tone: "no",
            strong: None,
            text: line,
        },
    };
    if q.no_answer {
        return Some(refusal(format!(
            "{they} won\u{2019}t answer any {treaty} offer this turn."
        )));
    }
    if !q.acceptable {
        return Some(refusal(format!(
            "{they} won\u{2019}t agree to {treaty} at any price right now."
        )));
    }
    let price = if q.gold > 0 {
        format!("you pay {} Gold", thousands(q.gold))
    } else if q.gold < 0 {
        format!("they pay you up to {} Gold", thousands(-q.gold))
    } else {
        "no Gold either way".into()
    };
    let with_terms = if has_resources {
        ", with the terms on the table"
    } else if gpt != 0 {
        ", with the Gold a turn on the table"
    } else {
        ""
    };
    Some(if accepts_at(q, gold) {
        Verdict {
            tone: "yes",
            strong: Some(format!("{they} would accept these terms now.")),
            text: format!("Their price: {price}{with_terms}."),
        }
    } else {
        Verdict {
            tone: "no",
            strong: Some(format!("{they} want more.")),
            text: format!("They accept if {price}{with_terms}."),
        }
    })
}
