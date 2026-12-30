//! The deal table from the player's side (rules 61 and 107): Gold, Food and strategic resource leases in an
//! offer, what each side has free to promise, the forecasts under each term, why an agreement can't be offered, and
//! the AI's answer at the terms on the table. Pure functions over a `PlayerView` and the seat's pending orders.
//! Mirrors `app/src/deals.ts` (`promisedGpt`, `freeGpt`, `offerGoldForecast`, `offerGptForecast`,
//! `freeExportableResource`, `theirExportableResource`, `mutuallyRevealedResources`, `offerResourcesForecast`,
//! `withDealTerms`), `app/src/quickTrade.ts` (`DEAL_KINDS`, `proposeAction`, `firstDealKind`, `unavailableReason`,
//! `aiDealTargetForTerms`, `joinWarText`), `app/src/offerStatus.ts` (`pendingOfferReason`) and
//! `app/src/dealDraft.ts` (`dealVerdict`, the draft's answer and price).
//!
//! The parity test `app/src/client.wasm.test.ts` checks the forecasts, the chips and the verdicts against the TS.

use crate::diplomacy::{
    ai_deal_target, diplomacy_slot, empire_name, free_gold, relation_misfit, relation_with,
    treaty_name,
};
use crate::report::with_the;
use legatum_core::diplomacy::{
    DiplomaticAction, MAX_DEAL_FOOD, MAX_DEAL_GOLD, MAX_DEAL_GPT, MAX_DEAL_RESOURCE, PeaceProposal,
    RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::resources::Resource;
use legatum_core::view::{PlayerPublic, PlayerView};
use legatum_core::{Order, PlayerId, TeamId};
use serde::{Deserialize, Serialize};

/// The stepper's step for lump-sum Gold (TS `DEAL_GOLD_STEP`).
pub const DEAL_GOLD_STEP: i32 = 10;
/// The stepper's step for Gold a turn (TS `DEAL_GPT_STEP`).
pub const DEAL_GPT_STEP: i32 = 5;
/// Gold a turn and resource leases last this many turns.
pub const GPT_DEAL_TURNS: u32 = legatum_core::data::GPT_DEAL_TURNS;
pub const RESOURCE_DEAL_TURNS: u32 = legatum_core::data::RESOURCE_DEAL_TURNS;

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
pub fn resource_name(r: Resource) -> String {
    serde_json::to_value(r)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{r:?}"))
}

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

/// Positive means the current player receives the food.
pub fn food_for_viewer(view: &PlayerView, p: &PeaceProposal) -> i32 {
    if p.from == view.team {
        -p.food_per_turn
    } else {
        p.food_per_turn
    }
}

/// Core supplies each route’s export capacity after signed and pending deals.
/// The draft replaces the queued offer for this team. Other buyers may use
/// separate harvests, so core checks competing orders against the road graph.
pub fn free_food(view: &PlayerView, team: TeamId, resources: &[ResourceTerm]) -> i32 {
    eligible_team_recipients(view, team, resources)
        .iter()
        .filter_map(|p| {
            view.diplomacy
                .exportable_food
                .iter()
                .find(|(id, _)| *id == p.id)
                .map(|(_, n)| *n)
        })
        .max()
        .unwrap_or(0)
        .clamp(0, MAX_DEAL_FOOD)
}

pub fn offer_food_forecast(
    view: &PlayerView,
    team: TeamId,
    food: i32,
    resources: &[ResourceTerm],
) -> Option<Forecast> {
    let amount = clamp_food(food);
    if amount == 0 {
        return None;
    }
    let turns = legatum_core::diplomacy::FOOD_DEAL_TURNS;
    let cap = free_food(view, team, resources);
    let verb = if amount > 0 { "supply" } else { "get" };
    Some(Forecast {
        tone: if amount > 0 { "cost" } else { "gain" },
        text: format!("You {verb} {} Food a turn for {turns} turns.", amount.abs()),
        error: if !trade_connected(view, team) {
            Some(TRADE_ROAD_REQUIRED.to_string())
        } else {
            (amount > cap).then(|| format!("You can supply up to {cap} Food a turn."))
        },
    })
}

/// An offer's leases from the viewer's side: positive the viewer receives (TS `resourcesForViewer`).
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

/// Public spare supply of `resource` for `player`, if mutually revealed (TS `spareSupplyOf`).
pub fn spare_supply_of(view: &PlayerView, player: PlayerId, resource: Resource) -> Option<i32> {
    view.diplomacy
        .spare_supply
        .get(&player)
        .and_then(|m| m.get(&resource))
        .copied()
}

/// Renewal-inclusive spare supply `player` can lease to `view.me` (TS `renewableSpareSupplyOf`).
pub fn renewable_spare_supply_of(
    view: &PlayerView,
    player: PlayerId,
    resource: Resource,
) -> Option<i32> {
    if let Some(&cap) = view
        .diplomacy
        .renewable_import_spare
        .get(&player)
        .and_then(|m| m.get(&resource))
    {
        return Some(cap);
    }
    spare_supply_of(view, player, resource)
}

/// Extra export capacity `view.me` unlocks when renewing expiring leases to any member of `team`
/// (TS `renewalExportCreditForTeam`).
pub fn renewal_export_credit_for_team(view: &PlayerView, team: TeamId, resource: Resource) -> i32 {
    view.players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .filter_map(|p| {
            view.diplomacy
                .renewable_export_credit
                .get(&p.id)
                .and_then(|m| m.get(&resource))
                .copied()
        })
        .fold(0, i32::max)
}

fn guaranteed_renewal_export_credit_for_team(
    view: &PlayerView,
    team: TeamId,
    resource: Resource,
) -> i32 {
    view.players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .map(|p| {
            view.diplomacy
                .renewable_export_credit
                .get(&p.id)
                .and_then(|m| m.get(&resource))
                .copied()
                .unwrap_or(0)
        })
        .min()
        .unwrap_or(0)
}

/// Units of `resource` already pledged in open offers the viewer sent (TS `pendingOutgoingResources`).
pub fn pending_outgoing_resources(view: &PlayerView, resource: Resource) -> i32 {
    view.diplomacy
        .proposals
        .iter()
        .filter(|p| p.proposer == view.me)
        .map(|p| {
            let offered = p
                .resources
                .iter()
                .find(|t| t.resource == resource)
                .map_or(0, |t| t.amount.max(0));
            let credit = guaranteed_renewal_export_credit_for_team(view, p.to, resource);
            (offered - credit).max(0)
        })
        .sum()
}

/// Units of `resource` queued orders already promise to supply (TS `promisedResources`).
pub fn promised_resources(view: &PlayerView, orders: &[Order], resource: Resource) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::ProposeTreaty { to, resources, .. } => {
                let offered = resources
                    .iter()
                    .find(|t| t.resource == resource)
                    .map_or(0, |t| t.amount.max(0));
                let credit = renewal_export_credit_for_team(view, *to, resource);
                (offered - credit).max(0)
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
                .map_or(0, |p| {
                    let needed = resources_for_viewer(view, p)
                        .into_iter()
                        .find(|t| t.resource == resource)
                        .map_or(0, |t| (-t.amount).max(0));
                    let credit = view
                        .diplomacy
                        .renewable_export_credit
                        .get(&p.proposer)
                        .and_then(|m| m.get(&resource))
                        .copied()
                        .unwrap_or(0);
                    (needed - credit).max(0)
                }),
            _ => 0,
        })
        .sum()
}

/// Units of `resource` the viewer can still lease out (TS `freeExportableResource`).
pub fn free_exportable_resource(view: &PlayerView, orders: &[Order], resource: Resource) -> i32 {
    let spare = spare_supply_of(view, view.me, resource).unwrap_or(0);
    (spare
        - pending_outgoing_resources(view, resource)
        - promised_resources(view, orders, resource))
    .max(0)
}

/// Living members of `team` that alone meet core's single-recipient rule for `terms` (TS `eligibleTeamRecipients`).
pub fn eligible_team_recipients<'v>(
    view: &'v PlayerView,
    team: TeamId,
    terms: &[ResourceTerm],
) -> Vec<&'v PlayerPublic> {
    eligible_team_recipients_with_orders(view, team, terms, &[])
}

/// Same as [`eligible_team_recipients`], also checking outgoing positive terms (`amount > 0`)
/// against `free_exportable_resource + renewable_export_credit[candidate]` so 2v2 bundles match
/// core's single-recipient rule.
pub fn eligible_team_recipients_with_orders<'v>(
    view: &'v PlayerView,
    team: TeamId,
    terms: &[ResourceTerm],
    orders: &[Order],
) -> Vec<&'v PlayerPublic> {
    view.players
        .iter()
        .filter(|p| {
            p.team == team
                && p.alive
                && view.diplomacy.commercial_partners.contains(&p.id)
                && terms.iter().filter(|t| t.amount != 0).all(|t| {
                    match renewable_spare_supply_of(view, p.id, t.resource) {
                        None => false,
                        Some(spare) => {
                            if t.amount < 0 {
                                spare >= -t.amount
                            } else {
                                let credit = view
                                    .diplomacy
                                    .renewable_export_credit
                                    .get(&p.id)
                                    .and_then(|m| m.get(&t.resource))
                                    .copied()
                                    .unwrap_or(0);
                                free_exportable_resource(view, orders, t.resource) + credit
                                    >= t.amount
                            }
                        }
                    }
                })
        })
        .collect()
}

/// The most ordinary (non-renewal) spare `resource` an eligible member of `team` has.
pub fn their_ordinary_exportable_resource(
    view: &PlayerView,
    team: TeamId,
    resource: Resource,
    terms: &[ResourceTerm],
) -> i32 {
    eligible_team_recipients(view, team, terms)
        .iter()
        .filter_map(|p| spare_supply_of(view, p.id, resource))
        .fold(0, i32::max)
}

/// The most spare `resource` an eligible member of `team` has (TS `theirExportableResource`).
pub fn their_exportable_resource(
    view: &PlayerView,
    team: TeamId,
    resource: Resource,
    terms: &[ResourceTerm],
) -> i32 {
    eligible_team_recipients(view, team, terms)
        .iter()
        .filter_map(|p| renewable_spare_supply_of(view, p.id, resource))
        .fold(0, i32::max)
}

/// Strategic resources mutually revealed with an eligible member of `team`, in era order
/// (TS `mutuallyRevealedResources`).
pub fn mutually_revealed_resources(
    view: &PlayerView,
    team: TeamId,
    terms: &[ResourceTerm],
) -> Vec<Resource> {
    let candidates = eligible_team_recipients(view, team, terms);
    if candidates.is_empty() {
        return Vec::new();
    }
    Resource::STRATEGIC
        .into_iter()
        .filter(|r| {
            candidates
                .iter()
                .any(|p| spare_supply_of(view, p.id, *r).is_some())
        })
        .collect()
}

/// One forecast per lease in an offer we make, and the single-recipient check (TS `offerResourcesForecast`).
pub fn offer_resources_forecast(
    view: &PlayerView,
    team: TeamId,
    resources: &[ResourceTerm],
    orders: &[Order],
) -> Vec<Forecast> {
    let turns = RESOURCE_DEAL_TURNS;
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
    let eligible = eligible_team_recipients_with_orders(view, team, &active, orders);
    let mut out = Vec::new();
    for term in &active {
        let amount = term.amount;
        let name = resource_name(term.resource);
        if amount > 0 {
            let ordinary = free_exportable_resource(view, orders, term.resource);
            let credit = if eligible.is_empty() {
                renewal_export_credit_for_team(view, team, term.resource)
            } else {
                eligible
                    .iter()
                    .filter_map(|p| {
                        view.diplomacy
                            .renewable_export_credit
                            .get(&p.id)
                            .and_then(|m| m.get(&term.resource))
                            .copied()
                    })
                    .fold(0, i32::max)
            };
            let cap = ordinary + credit;
            let pending = pending_outgoing_resources(view, term.resource);
            let replaced = if amount <= cap && !eligible.is_empty() {
                (amount - ordinary).max(0)
            } else {
                0
            };
            let text = if replaced > 0 && replaced == amount {
                format!(
                    "You renew {amount} {name} for {turns} turns (replaces their expiring lease; no extra {name} now)."
                )
            } else if replaced > 0 {
                let added = amount - replaced;
                format!(
                    "You supply {amount} {name} for {turns} turns ({replaced} replaces their expiring lease; +{added} new now). You have {ordinary} ordinary spare and {credit} renewable."
                )
            } else {
                format!("You supply {amount} {name} for {turns} turns. You have {cap} spare.")
            };
            out.push(Forecast {
                tone: "cost",
                text,
                error: (amount > cap).then(|| {
                    if cap == 0 {
                        if pending > 0 {
                            format!("Your spare {name} is already pledged in an open offer.")
                        } else {
                            format!("You have no spare {name} to lease.")
                        }
                    } else {
                        format!("You have {cap} spare {name}, so offer at most {cap}.")
                    }
                }),
            });
        } else {
            let want = -amount;
            let cap = their_exportable_resource(view, team, term.resource, &[]);
            let text = if want <= cap && !eligible.is_empty() {
                let mut min_rep = i32::MAX;
                let mut max_rep = 0i32;
                for p in &eligible {
                    let ord = spare_supply_of(view, p.id, term.resource).unwrap_or(0);
                    let rep = (want - ord).max(0);
                    min_rep = min_rep.min(rep);
                    max_rep = max_rep.max(rep);
                }
                if min_rep == max_rep {
                    if min_rep > 0 && min_rep == want {
                        format!(
                            "They renew {want} {name} for {turns} turns (replaces your expiring lease; no extra {name} now)."
                        )
                    } else if min_rep > 0 {
                        let added = want - min_rep;
                        format!(
                            "They supply {want} {name} for {turns} turns ({min_rep} replaces your expiring lease; +{added} new now)."
                        )
                    } else {
                        format!("They supply {want} {name} for {turns} turns.")
                    }
                } else {
                    format!(
                        "They supply {want} {name} for {turns} turns (up to {max_rep} replaces your expiring lease depending on who accepts)."
                    )
                }
            } else {
                format!("They supply {want} {name} for {turns} turns.")
            };
            out.push(Forecast {
                tone: "gain",
                text,
                error: (want > cap).then(|| {
                    if cap == 0 {
                        format!("They have no spare {name} to lease.")
                    } else {
                        format!("They have {cap} spare {name}, so ask for at most {cap}.")
                    }
                }),
            });
        }
    }
    if !active.is_empty() && !out.iter().any(|f| f.error.is_some()) && eligible.is_empty() {
        let text = "No single empire on that team can supply all these resources: ask for fewer.";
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

/// Why `kind` can't be offered to `team` now, the relation's misfit first (TS `unavailableReason`, phone).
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

/// The AI seat on `team` that answers an offer with these leases (TS `aiDealTargetForTerms`).
pub fn ai_deal_target_for_terms(
    view: &PlayerView,
    team: TeamId,
    resources: &[ResourceTerm],
) -> Option<PlayerId> {
    let base = ai_deal_target(view, team)?;
    // Food and Gold also need a road. Prefer a connected responder even
    // without resource leases, retaining the fallback for diplomacy alone.
    Some(
        eligible_team_recipients(view, team, resources)
            .iter()
            .find(|p| !p.is_human)
            .map_or(base, |p| p.id),
    )
}

/// "Joins you to the war against Rome" for an Alliance that brings its wars (TS `joinWarText`).
pub fn join_war_text(view: &PlayerView, action: Option<&DiplomaticAction>) -> Option<String> {
    let a = action?;
    if !matches!(
        a.order,
        Order::ProposeTreaty {
            kind: TreatyKind::Alliance,
            ..
        }
    ) {
        return None;
    }
    let mut you: Vec<TeamId> = Vec::new();
    for w in a.new_wars.iter().filter(|w| w.team == view.team) {
        if !you.contains(&w.enemy) {
            you.push(w.enemy);
        }
    }
    if you.is_empty() {
        return None;
    }
    Some(format!(
        "Joins you to the war against {}",
        crate::coalition::head_names_if_met(view, &you).join(" and ")
    ))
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

/// Their price, as the native screens can know it: asked of the engine at once, or none to ask (a human empire).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteState {
    Done(DealQuote),
    /// A human empire: they answer for themselves.
    Human,
    /// No price can be asked (no AI answers, the game is over, or the engine has no price for it).
    NoQuotes,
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

/// Their answer at these terms (TS `dealVerdict`, less the online states the native screens never have).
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
            "Add Gold, Food or a strategic resource to see their price.".into(),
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
        QuoteState::NoQuotes => return None,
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

/// The quote state for an answer from the engine (TS `useDealQuote`'s local branch).
pub fn quote_state(
    view: &PlayerView,
    target: Option<PlayerId>,
    kind: Option<TreatyKind>,
    answer: Option<DealQuote>,
) -> QuoteState {
    if target.is_none() {
        return QuoteState::Human;
    }
    if kind.is_none() || view.finished {
        return QuoteState::NoQuotes;
    }
    match answer {
        Some(q) if q.unavailable => QuoteState::Unsupported,
        Some(q) => QuoteState::Done(q),
        None => QuoteState::NoQuotes,
    }
}
