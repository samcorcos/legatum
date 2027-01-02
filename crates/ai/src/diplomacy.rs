//! Diplomatic objectives use public standings and the same fogged view as the army.
use crate::scripted::Planner;
use legatum_core::diplomacy::coalition::pressure_view as coalition_pressure;
use legatum_core::diplomacy::{PeaceProposal, ProposalId, RelationState, TreatyKind};
use legatum_core::{Hex, Order, PlayerView, TeamId, UnitKind};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct AllianceExplanation {
    notes: Vec<String>,
    pub(crate) terms: Vec<(&'static str, i32)>,
}

impl AllianceExplanation {
    pub(crate) fn finish(self, score: Option<i32>) -> legatum_core::diplomacy::DecisionExplanation {
        // Core accepts at most twelve reasons. Reserve the last for the decision.
        let mut reasons = self.notes;
        reasons.truncate(10);
        let slots = 11 - reasons.len();
        let shown = if self.terms.len() > slots {
            slots - 1
        } else {
            self.terms.len()
        };
        let (visible, remaining) = self.terms.split_at(shown);
        reasons.extend(
            visible
                .iter()
                .map(|(label, value)| format!("{label}: {value:+}")),
        );
        if !remaining.is_empty() {
            let rest: i32 = remaining.iter().map(|(_, value)| value).sum();
            reasons.push(format!("Other factors: {rest:+}"));
        }
        if let Some(score) = score {
            reasons.push(format!("Final score {score}; accept at zero or higher"));
        }
        legatum_core::diplomacy::DecisionExplanation { score, reasons }
    }
}

/// Turns an AI must know a team before offering it an Alliance. Every team is public on the
/// victory race from turn 1, so this is game turns since the start: no AI opens with an
/// Alliance.
pub const ALLIANCE_ACQUAINTANCE_TURNS: u32 = 15;

/// Turns after an Alliance ends in Peace (whether via voluntary `BreakTreaty(Security)` or
/// forced dissolution via `end_warring_alliances`) before the AI will offer or accept a new
/// Alliance with the same partner (unless a living third party is actively on a Victory Hold and
/// `other` is fighting or opposing it).
pub const ALLIANCE_EXIT_HYSTERESIS_TURNS: u32 = 5;

/// Alliance duration (turns) at or below which a partner's unilateral exit receives full weight.
pub(crate) const QUICK_EXIT_FULL_DURATION: u32 = 10;
/// Alliance duration (turns) at or above which a partner's exit receives zero penalty.
pub(crate) const QUICK_EXIT_ZERO_DURATION: u32 = 30;
/// Alliance score penalty per full-weight quick exit (`-30` => `+300` Gold at 10 Gold/point).
pub(crate) const QUICK_EXIT_BASE_PENALTY: i32 = 30;
/// Maximum stacked quick-exit score penalty across multiple incidents (`-90`).
pub(crate) const QUICK_EXIT_MAX_PENALTY: i32 = 90;
/// Turns after a quick exit during which the penalty holds at full strength.
pub(crate) const QUICK_EXIT_DECAY_START: u32 = 40;
/// Turns after a quick exit at which the penalty has decayed to zero and is pruned.
pub(crate) const QUICK_EXIT_DECAY_END: u32 = 60;

/// Duration weight (`0..=100` percent) for a partner leaving an Alliance after `duration` turns:
/// `100%` at `<= 10` turns, falling linearly to `0%` at `>= 30` turns.
pub(crate) fn quick_exit_duration_weight_pct(duration: u32) -> u8 {
    if duration <= QUICK_EXIT_FULL_DURATION {
        100
    } else if duration >= QUICK_EXIT_ZERO_DURATION {
        0
    } else {
        let span = QUICK_EXIT_ZERO_DURATION - QUICK_EXIT_FULL_DURATION;
        ((QUICK_EXIT_ZERO_DURATION - duration) * 100 / span) as u8
    }
}

/// Decay weight (`0..=100` percent) for a recorded quick exit after `age` turns:
/// `100%` through `40` turns, falling linearly to `0%` at `>= 60` turns.
pub(crate) fn quick_exit_decay_weight_pct(age: u32) -> i32 {
    if age <= QUICK_EXIT_DECAY_START {
        100
    } else if age >= QUICK_EXIT_DECAY_END {
        0
    } else {
        let span = QUICK_EXIT_DECAY_END - QUICK_EXIT_DECAY_START;
        ((QUICK_EXIT_DECAY_END - age) * 100 / span) as i32
    }
}

/// Minimum turns of war we declared or voluntarily joined before normal Peace scoring drops
/// its fresh-war commitment penalty (and `win_plan` stops guarding `dogpile_peace`).
pub(crate) const FRESH_WAR_TURNS: u32 = 5;

/// Living direct ally (or open outgoing Alliance target) that can join our existing War against
/// `against` on this turn boundary via an open Call to Arms or Alliance join window. Uses strictly
/// `PlayerView` public relations and own proposals. Returns the strongest such ally by public army.
pub(crate) fn pending_outgoing_call_ally(v: &PlayerView, against: TeamId) -> Option<TeamId> {
    let own_war = v.diplomacy.relations.iter().find(|r| {
        r.between(v.team, against) && r.state == RelationState::War && r.war_id.is_some()
    })?;
    let alive = |team: TeamId| v.players.iter().any(|p| p.alive && p.team == team);
    let can_join_war = |ally: TeamId| {
        ally != against
            && alive(ally)
            && !v.teams_at_war(ally, against)
            && !v.diplomacy.side(ally).contains(&against)
            && v.diplomacy
                .relations
                .iter()
                .find(|r| r.between(ally, against))
                .is_none_or(|r| v.turn >= r.guarantee_until)
    };
    let mut best: Option<(i32, TeamId)> = None;
    let mut consider = |ally: TeamId| {
        let cand = (strength(v, ally), ally);
        if best.is_none_or(|b| cand.0 > b.0 || (cand.0 == b.0 && cand.1 < b.1)) {
            best = Some(cand);
        }
    };
    // (1) Living direct ally with an open CallToArms window from our offensive/joined war.
    if !legatum_core::diplomacy::defender_in(own_war, v.team) {
        for r in &v.diplomacy.relations {
            if r.state != RelationState::Alliance || (r.a != v.team && r.b != v.team) {
                continue;
            }
            let ally = if r.a == v.team { r.b } else { r.a };
            if !can_join_war(ally) {
                continue;
            }
            let open = if r.effective_turn > own_war.effective_turn {
                v.turn >= r.effective_turn
                    && v.turn
                        < r.effective_turn
                            .saturating_add(legatum_core::diplomacy::CALL_WINDOW_TURNS)
            } else if own_war.declarers.contains(&v.team) {
                v.turn >= own_war.effective_turn
                    && v.turn
                        <= own_war
                            .effective_turn
                            .saturating_add(legatum_core::diplomacy::CALL_WINDOW_TURNS)
            } else {
                false
            };
            if open {
                consider(ally);
            }
        }
    }
    // (2) Open outgoing Alliance proposal whose acceptance at this boundary would drag or call
    //     the partner into our war against `against`.
    for p in &v.diplomacy.proposals {
        if p.from == v.team && p.kind == TreatyKind::Alliance && can_join_war(p.to) {
            consider(p.to);
        }
    }
    best.map(|(_, ally)| ally)
}

/// Whether `v.team` has an open outgoing Call to Arms (or open outgoing Alliance proposal) that
/// can pull or call a living direct ally into our existing War against `against` on this turn
/// boundary. Uses strictly `PlayerView` public relations and own proposals.
pub(crate) fn pending_outgoing_call_in(v: &PlayerView, against: TeamId) -> bool {
    pending_outgoing_call_ally(v, against).is_some()
}

/// Age since the *earliest* living direct ally joined our exact War (`war_id`) against `against`
/// on or after our own `effective_turn`, returning `Some(join_age)` while `join_age < FRESH_WAR_TURNS`.
/// Taking the minimum `effective_turn` across all qualifying direct allies caps the grace window
/// to at most ONE 4-turn window per `war_id` (anti-infinite-renewal cap).
pub(crate) fn ally_recently_joined_age_in(v: &PlayerView, against: TeamId) -> Option<u32> {
    let own_war = v
        .diplomacy
        .relations
        .iter()
        .find(|r| r.between(v.team, against) && r.state == RelationState::War)?;
    let own_war_id = own_war.war_id?;
    let alive = |team: TeamId| v.players.iter().any(|p| p.alive && p.team == team);
    let earliest_join_turn = v
        .diplomacy
        .relations
        .iter()
        .filter(|r| r.state == RelationState::Alliance && (r.a == v.team || r.b == v.team))
        .map(|r| if r.a == v.team { r.b } else { r.a })
        .filter(|&ally| ally != against && alive(ally))
        .filter_map(|ally| {
            v.diplomacy
                .relations
                .iter()
                .find(|w| {
                    w.between(ally, against)
                        && w.state == RelationState::War
                        && w.war_id == Some(own_war_id)
                        && w.effective_turn >= own_war.effective_turn
                })
                .map(|w| w.effective_turn)
        })
        .min()?;
    let join_age = v.turn.saturating_sub(earliest_join_turn);
    (join_age < FRESH_WAR_TURNS).then_some(join_age)
}

/// Whether caller commitment (open outgoing CallToArms / Alliance-join window or recently joined
/// direct ally on matching `war_id`) is active against `against`.
pub(crate) fn caller_commitment_active(v: &PlayerView, against: TeamId) -> bool {
    pending_outgoing_call_in(v, against) || ally_recently_joined_age_in(v, against).is_some()
}

/// Earliest living direct ally that joined our exact War (`war_id`) against `enemy` strictly
/// *after* our own war started (`ally_war.effective_turn > own_war.effective_turn`), whose
/// Alliance was already effective by that join (`ally_rel.effective_turn <= ally_war.effective_turn`),
/// within the first two planning decisions after the join (`join_age <= 1`).
///
/// Uses strictly public `PlayerView` relations visible to both sides of the war (Pillar 5 safe).
/// Keeps `ally_recently_joined_age_in` untouched for the general 5-turn commitment penalty.
pub(crate) fn recent_recruit_in(v: &PlayerView, enemy: TeamId) -> Option<TeamId> {
    let own_war = v
        .diplomacy
        .relations
        .iter()
        .find(|r| r.between(v.team, enemy) && r.state == RelationState::War)?;
    let own_war_id = own_war.war_id?;
    let alive = |team: TeamId| v.players.iter().any(|p| p.alive && p.team == team);
    let (join_turn, recruit) = v
        .diplomacy
        .relations
        .iter()
        .filter(|r| r.state == RelationState::Alliance && (r.a == v.team || r.b == v.team))
        .filter_map(|ally_rel| {
            let ally = if ally_rel.a == v.team {
                ally_rel.b
            } else {
                ally_rel.a
            };
            if ally == enemy || !alive(ally) {
                return None;
            }
            let ally_war = v.diplomacy.relations.iter().find(|w| {
                w.between(ally, enemy)
                    && w.state == RelationState::War
                    && w.war_id == Some(own_war_id)
            })?;
            if ally_war.effective_turn <= own_war.effective_turn
                || ally_rel.effective_turn > ally_war.effective_turn
            {
                return None;
            }
            Some((ally_war.effective_turn, ally))
        })
        .min()?;
    let join_age = v.turn.saturating_sub(join_turn);
    (join_age <= 1).then_some(recruit)
}

/// Base score ceiling applied to incoming/quoted ordinary Peace offers from `enemy` during the
/// two-decision recruiter non-abandonment window (`recent_recruit_in`).
pub(crate) const RECRUITER_PEACE_CAP: i32 = -15;

/// Guaranteed same-turn coalition launch target for call reconciliation (Normal only).
///
/// Only treats a pact as guaranteed to inject `DeclareWar` at this turn boundary when our own
/// standing membership cannot be defeated by another member's simultaneous order or truce:
/// - `pact.launched.is_some()` (already-launched pact: every standing member at Peace with a
///   legal `DeclareWar` launches unconditionally), OR
/// - `rival_hold_of(view, pact.target).is_some()` AND we are a standing counted member in
///   `pact.parts` (one standing counted member is sufficient for a Hold launch).
///
/// Never forecasts contingent Strength or Attacked launches, and returns `None` if our orders
/// leave the pact (`Order::Coalition { against: pact.target, join: false }`), if `DeclareWar` is
/// held up by `units_inside` or blocked, or if another ordinary order already owns `pact.target`'s
/// slot without declaring war.
fn guaranteed_coalition_launch_target<'a>(
    view: &PlayerView,
    orders: impl IntoIterator<Item = &'a Order>,
    slots: &BTreeSet<TeamId>,
    declared: &BTreeSet<TeamId>,
) -> Option<TeamId> {
    let pact = view.diplomacy.pact.as_ref()?;
    if !pact.members.contains(&view.team) || view.teams_at_war(view.team, pact.target) {
        return None;
    }
    let leaving_pact = orders.into_iter().any(|o| {
        matches!(
            o,
            Order::Coalition {
                against,
                join: false
            } if *against == pact.target
        )
    });
    if leaving_pact {
        return None;
    }
    let pact_decl = Order::DeclareWar {
        against: pact.target,
        breach: false,
    };
    let held_up = view
        .diplomacy
        .units_inside
        .iter()
        .any(|u| u.order == pact_decl);
    let decl_legal = !held_up
        && view
            .diplomacy
            .actions
            .iter()
            .any(|a| a.order == pact_decl && a.blocked_reason.is_none());
    let hold_launch = crate::hold::rival_hold_of(view, pact.target).is_some()
        && pact.parts.iter().any(|p| p.team == view.team && p.counted);
    let guaranteed_launch = pact.launched.is_some() || hold_launch;
    if decl_legal
        && guaranteed_launch
        && (!slots.contains(&pact.target) || declared.contains(&pact.target))
    {
        Some(pact.target)
    } else {
        None
    }
}

/// Tri-state readiness estimate for voluntary Call-to-Arms acceptance and outgoing AI Alliance
/// previews (R5 Part B, Normal-only, private — NEVER read by incoming proposal scoring or quotes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CallReadiness {
    /// Positive credible evidence: funded campaign, legal own strike aircraft in range, immediate
    /// effective contact, safe lone supported shot / mounted raid, or a 2-unit pair arriving
    /// within the decision budget.
    Credible,
    /// Demonstrated absence of usable force or route, or even the optimistic lower bound exceeds
    /// the budget for every candidate option.
    Unreachable,
    /// Truncated shortlist with untested plausible candidates, exhausted 6-query route budget, or
    /// uncertain fog steps that could still arrive within budget (keeps R4 answer).
    Inconclusive,
}

/// True when leaving our Alliance with `with` is an emergency/required exit rather than a
/// discretionary 70%-progress / coalition-rollover / opportunistic break:
/// - `with` holds victory or is within 1 VP of winning,
/// - an active coalition pact targets `with` or an ally of `with`, or
/// - we are bankrupt and leaving actually saves positive treaty upkeep.
fn is_required_security_exit(view: &PlayerView, with: TeamId) -> bool {
    if crate::hold::rival_hold_of(view, with).is_some() {
        return true;
    }
    let alive_with = view.players.iter().any(|p| p.alive && p.team == with);
    if alive_with
        && view
            .standings
            .iter()
            .any(|s| s.team == with && s.vp.saturating_add(1) >= s.target)
    {
        return true;
    }
    if view.diplomacy.pact.as_ref().is_some_and(|p| {
        p.target == with
            || view
                .diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::Alliance && r.between(with, p.target))
    }) {
        return true;
    }
    view.economy.bankruptcy.is_some() && view.treaty_upkeep(TreatyKind::Alliance, with) > 0
}

/// Maximum decision-turn arrival budget for the slower unit of a voluntary Call-to-Arms pair
/// under projected War borders (locked at 4 decisions via R5 discovery sensitivity 4/6/8 and
/// confirmed on 240 matched games).
const CALL_ARRIVAL_BUDGET_DECISIONS: u32 = 4;

/// Final post-refinement Call-to-Arms & same-turn Alliance consistency reconciliation on the real
/// `view` (Normal only).
///
/// Runs after `win_plan::refine_turn`, tactical search, and `leave_first` so call replies and
/// discretionary Security breaks are reconciled against the *actual* surviving declarations:
/// - Restores any call reply displaced in `reconcile_call_orders` whose `DeclareWar` (or
///   guaranteed standing coalition launch) did not survive, provided the restored reply is still
///   legal on `view`.
/// - Strips any remaining call reply targeting a team with a surviving guaranteed declaration.
/// - Runs even on an empty incoming call inbox if Security breaks are present: defers any
///   discretionary `BreakTreaty(Security)` targeting a direct ally that a surviving declaration
///   (or guaranteed/likely coalition launch) will call to arms, or that sent a voluntary call we
///   are accepting in the same order vector, while leaving unrelated breaks, Open Borders, blocked
///   declarations, and refinement-removed declarations untouched.
pub(crate) fn reconcile_final_call_replies(
    view: &PlayerView,
    difficulty: legatum_core::AiDifficulty,
    displaced: &[(TeamId, Order)],
    orders: &mut Vec<Order>,
) {
    if difficulty != legatum_core::AiDifficulty::Normal {
        return;
    }
    let has_security_break = orders.iter().any(|o| {
        matches!(
            o,
            Order::BreakTreaty {
                agreement: legatum_core::diplomacy::Agreement::Security,
                ..
            }
        )
    });
    if view.diplomacy.calls.is_empty() && !has_security_break {
        return;
    }
    let mut surviving_declared = BTreeSet::new();
    let mut surviving_decl_orders: Vec<Order> = Vec::new();
    let mut slots = BTreeSet::new();
    for o in orders.iter() {
        if let Some(other) = order_counterparty(view, o)
            && !slots.insert(other)
        {
            continue;
        }
        let Order::DeclareWar { against, .. } = *o else {
            continue;
        };
        let held_up = view.diplomacy.units_inside.iter().any(|u| u.order == *o);
        let legal = !held_up
            && view
                .diplomacy
                .actions
                .iter()
                .find(|a| a.order == *o)
                .is_none_or(|a| a.blocked_reason.is_none());
        if legal {
            surviving_declared.insert(against);
            surviving_decl_orders.push(o.clone());
        }
    }
    if let Some(pact_target) =
        guaranteed_coalition_launch_target(view, orders.iter(), &slots, &surviving_declared)
        && surviving_declared.insert(pact_target)
    {
        surviving_decl_orders.push(Order::DeclareWar {
            against: pact_target,
            breach: false,
        });
    }

    if !view.diplomacy.calls.is_empty() {
        for (target, reply) in displaced {
            if surviving_declared.contains(target) {
                continue;
            }
            let Order::RespondToProposal { proposal, .. } = *reply else {
                continue;
            };
            let call_exists = view.diplomacy.calls.iter().any(|c| c.id == proposal);
            let already_replied = orders.iter().any(
                |o| matches!(o, Order::RespondToProposal { proposal: id, .. } if *id == proposal),
            );
            let reply_legal = view.diplomacy.actions.iter().any(|a| {
                legatum_core::diplomacy::same_action(&a.order, reply) && a.blocked_reason.is_none()
            });
            if call_exists && !already_replied && reply_legal {
                orders.push(reply.clone());
            }
        }

        if !surviving_declared.is_empty() {
            let suppressed: BTreeSet<ProposalId> = view
                .diplomacy
                .calls
                .iter()
                .filter(|c| surviving_declared.contains(&c.target))
                .map(|c| c.id)
                .collect();
            if !suppressed.is_empty() {
                orders.retain(|o| {
                    !matches!(o, Order::RespondToProposal { proposal, .. } if suppressed.contains(proposal))
                });
            }
        }
    }

    if has_security_break {
        let mut called_allies = BTreeSet::new();
        // 1. Allies called by any surviving legal DeclareWar or guaranteed coalition launch.
        for decl in &surviving_decl_orders {
            if let Some(action) = view.diplomacy.actions.iter().find(|a| a.order == *decl) {
                for w in &action.calls {
                    if w.team != view.team {
                        called_allies.insert(w.team);
                    }
                }
            }
        }
        // 1b. Also protect against same-turn Strength/Attacked coalition pact launches when we are
        //     a standing member (deferring a discretionary Security break by 1 turn never strands
        //     an incoming call reply and prevents a contingent pact launch from raising a call on
        //     the exact turn we break with that ally).
        if let Some(pact) = view.diplomacy.pact.as_ref()
            && pact.members.contains(&view.team)
            && !view.teams_at_war(view.team, pact.target)
            && !surviving_declared.contains(&pact.target)
        {
            let leaving_pact = orders.iter().any(|o| {
                matches!(
                    o,
                    Order::Coalition {
                        against,
                        join: false
                    } if *against == pact.target
                )
            });
            let pact_decl = Order::DeclareWar {
                against: pact.target,
                breach: false,
            };
            let held_up = view
                .diplomacy
                .units_inside
                .iter()
                .any(|u| u.order == pact_decl);
            let decl_legal = !held_up
                && view
                    .diplomacy
                    .actions
                    .iter()
                    .any(|a| a.order == pact_decl && a.blocked_reason.is_none());
            let likely_launch = pact.launched.is_some()
                || crate::hold::rival_hold_of(view, pact.target).is_some()
                || (pact.target_strength > 0 && pact.strength >= pact.target_strength)
                || pact.members.iter().any(|&m| {
                    view.diplomacy.relations.iter().any(|r| {
                        r.between(m, pact.target)
                            && r.state == RelationState::War
                            && !r.declarers.contains(&m)
                    })
                });
            if !leaving_pact
                && decl_legal
                && likely_launch
                && !slots.contains(&pact.target)
                && let Some(action) = view.diplomacy.actions.iter().find(|a| a.order == pact_decl)
            {
                for w in &action.calls {
                    if w.team != view.team {
                        called_allies.insert(w.team);
                    }
                }
            }
        }
        // 2. Callers whose voluntary incoming call we are accepting in the same order vector.
        for o in orders.iter() {
            let Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } = *o
            else {
                continue;
            };
            let Some(call) = view.diplomacy.calls.iter().find(|c| c.id == proposal) else {
                continue;
            };
            let held_up = view
                .diplomacy
                .units_inside
                .iter()
                .any(|u| legatum_core::diplomacy::same_action(&u.order, o));
            let legal = !held_up
                && view.diplomacy.actions.iter().any(|a| {
                    legatum_core::diplomacy::same_action(&a.order, o) && a.blocked_reason.is_none()
                });
            if legal {
                called_allies.insert(call.ally);
            }
        }
        if !called_allies.is_empty() {
            let has_hold_declaration = surviving_declared
                .iter()
                .any(|&t| crate::hold::rival_hold_of(view, t).is_some());
            orders.retain(|o| match *o {
                Order::BreakTreaty {
                    with,
                    agreement: legatum_core::diplomacy::Agreement::Security,
                } if called_allies.contains(&with) => {
                    let req = is_required_security_exit(view, with);
                    req && !(has_hold_declaration
                        && crate::hold::rival_hold_of(view, with).is_none())
                }
                _ => true,
            });
        }
    }
}

/// Bounded Peace-score continuation premium on Normal when `other` is an imminent public leader
/// 1 VP short of victory (`s.vp + 1 >= s.target`, pre-Hold, no living third Victory Hold) and
/// we have an active or strike-capable war front against `other`. Gold-independent and monotone
/// across `-999..=999` Gold: calibrated at `50` (`-50`) because a weaker active challenger
/// typically carries `+42..+48` base peace score (`base 10 + war age 20 + army advantage 25 -
/// aggression 7..13`), so `-50` blocks free Peace (`0g`) while substantial tribute (`<= 500g`,
/// well inside `MAX_DEAL_GOLD = 999`) still clears monotonically.
pub(crate) const PRE_HOLD_PEACE_PREMIUM: i32 = 50;

/// Maximum idle turns (since last fight or war start) for a ground-reachable war to count as
/// an active front for `pre_hold_peace_premium` before units reach immediate contact range.
const PRE_HOLD_ACTIVE_WAR_IDLE_TURNS: u32 = 8;

/// The order incoming offers are answered in: the best first, then the oldest.
type IncomingRank = (std::cmp::Reverse<i32>, ProposalId);

/// Whether we have known the other teams long enough to offer an Alliance.
pub fn alliance_acquainted(view: &PlayerView) -> bool {
    view.turn > ALLIANCE_ACQUAINTANCE_TURNS
}

/// Whether `view.team` and `other` had an Alliance end in Peace within
/// `ALLIANCE_EXIT_HYSTERESIS_TURNS` turns (covering both voluntary `BreakTreaty(Security)` exits
/// and forced dissolutions via `end_warring_alliances`), detected purely from
/// `PlayerView::diplomacy.relations`:
/// - Initial turn-1 Peace has `effective_turn == 1` (never caught).
/// - Post-war Peace sets `guarantee_until == effective_turn + PEACE_TRUCE_TURNS` (never caught).
/// - Ending an Alliance sets `state = Peace` and `effective_turn = end_turn (> 1)` without
///   setting a fresh Peace truce, so `guarantee_until < effective_turn + PEACE_TRUCE_TURNS`.
pub(crate) fn recently_exited_alliance(view: &PlayerView, other: TeamId) -> bool {
    alliance_exit_turn(view, other)
        .is_some_and(|e| view.turn.saturating_sub(e) < ALLIANCE_EXIT_HYSTERESIS_TURNS)
}

/// Effective turn on which a prior Alliance between `view.team` and `other` ended in Peace
/// (excluding turn-1 initial Peace and post-war Peace truces).
fn alliance_exit_turn(view: &PlayerView, other: TeamId) -> Option<u32> {
    view.diplomacy.relations.iter().find_map(|r| {
        (r.between(view.team, other)
            && r.state == RelationState::Peace
            && r.effective_turn > 1
            && r.guarantee_until
                < r.effective_turn
                    .saturating_add(legatum_core::diplomacy::PEACE_TRUCE_TURNS))
        .then_some(r.effective_turn)
    })
}

/// Flat Alliance score penalty applied by third parties against an empire with a qualifying
/// public betrayal record (`third_party_betrayer`), across all difficulties.
pub const THIRD_PARTY_BETRAYAL_PENALTY: i32 = 15;

/// Whether `team` is alive and currently holding victory. Public facts only.
fn team_holding_victory(v: &PlayerView, team: TeamId) -> bool {
    v.players.iter().any(|p| p.team == team && p.alive)
        && v.standings
            .iter()
            .any(|s| s.team == team && s.victory_hold.is_some())
}

/// Whether `team` is alive and currently holding victory or within `NEAR_VICTORY_VP` (2) of its
/// target. Public facts only (mirrors `legatum_core::scoring::near_victory`).
fn team_near_victory(v: &PlayerView, team: TeamId) -> bool {
    v.players.iter().any(|p| p.team == team && p.alive)
        && v.standings.iter().any(|s| {
            s.team == team
                && (s.victory_hold.is_some()
                    || s.vp.saturating_add(legatum_core::scoring::NEAR_VICTORY_VP) >= s.target)
        })
}

/// Whether `other` carries a qualifying public third-party betrayal record that we price in
/// Alliance scoring (`-15`) and uncollateralized loan refusal (`loan_allowed`), using strictly
/// public facts on all difficulties (never private threat state).
pub(crate) fn third_party_betrayer(v: &PlayerView, other: TeamId) -> bool {
    let pact_target = v.diplomacy.pact.as_ref().map(|p| p.target);
    let has_record = v.diplomacy.betrayals.iter().any(|b| {
        b.by == other
            && v.turn < b.until
            && b.against != v.team
            && v.diplomacy.met.contains(&b.against)
            && !team_near_victory(v, b.against)
            && pact_target != Some(b.against)
            && !v.teams_at_war(v.team, b.against)
    });
    if !has_record {
        return false;
    }
    // Never waive when the betrayer itself is holding victory or is the coalition pact target.
    if team_holding_victory(v, other) || pact_target == Some(other) {
        return true;
    }
    // Stopping-the-winner waiver (public facts only):
    // 1. A living third team is holding victory and `other` is not allied to it.
    let holder_waiver = v.standings.iter().any(|s| {
        s.team != v.team
            && s.team != other
            && team_holding_victory(v, s.team)
            && !v.diplomacy.side(other).contains(&s.team)
    });
    if holder_waiver {
        return false;
    }
    // 2. `other` is fighting `pact.target` and we are fighting `pact.target` or pledged in `pact`.
    let pact_waiver = v.diplomacy.pact.as_ref().is_some_and(|pact| {
        pact.target != v.team
            && pact.target != other
            && v.players.iter().any(|p| p.team == pact.target && p.alive)
            && v.teams_at_war(other, pact.target)
            && (v.teams_at_war(v.team, pact.target) || pact.members.contains(&v.team))
    });
    !pact_waiver
}

/// Whether committing a betrayal against `target` would expose us to third-party Alliance and
/// loan penalties from at least one living met third empire. False against a Victory Holder, a
/// team within 2 VP of its target, `pact.target`, or when no living met third party is at Peace
/// or allied with `target`.
pub(crate) fn betrayal_reputation_exposed(v: &PlayerView, target: TeamId) -> bool {
    if team_near_victory(v, target)
        || v.diplomacy
            .pact
            .as_ref()
            .is_some_and(|p| p.target == target)
    {
        return false;
    }
    v.standings.iter().any(|s| {
        s.team != v.team
            && s.team != target
            && v.players.iter().any(|p| p.team == s.team && p.alive)
            && v.diplomacy.met.contains(&s.team)
            && !v.teams_at_war(s.team, target)
    })
}

/// Whether a legal plain war declaration (`breach: false`) against `target` would record a
/// betrayal (e.g. attacking a former ally inside the 10-turn post-exit window, or defaulting on
/// active net GPT).
pub(crate) fn declare_war_is_betrayal(v: &PlayerView, target: TeamId) -> bool {
    v.diplomacy.actions.iter().any(|a| {
        a.blocked_reason.is_none()
            && a.order
                == Order::DeclareWar {
                    against: target,
                    breach: false,
                }
            && a.betrayal
    })
}

/// An active betrayal record: `by` betrayed `against`.
fn betrayed(view: &PlayerView, by: TeamId, against: TeamId) -> bool {
    view.diplomacy
        .betrayals
        .iter()
        .any(|b| b.by == by && b.against == against)
}

/// Whether `to` refused our last `kind` offer, or let it lapse, too recently to ask again.
pub(crate) fn recently_refused(view: &PlayerView, to: TeamId, kind: TreatyKind) -> bool {
    view.diplomacy
        .peace_cooldowns
        .iter()
        .any(|c| c.from == view.team && c.to == to && c.kind == kind && view.turn < c.retry_turn)
}

/// Offers to a team with a human player are staggered so at most one new AI offer reaches
/// it per turn. AI empires plan independently from the same public state, so each alive
/// AI-controlled team gets its own turn slot (turn mod count, in team order).
pub fn offer_slot_open(view: &PlayerView, to: TeamId) -> bool {
    if would_counter(view, to) {
        return false;
    }
    if !slot_limited(view, to) {
        return true;
    }
    let mut senders: Vec<TeamId> = view
        .players
        .iter()
        .filter(|p| p.alive && !p.is_human && p.team != to)
        .map(|p| p.team)
        .collect();
    senders.sort_unstable();
    senders.dedup();
    senders
        .iter()
        .position(|t| *t == view.team)
        .is_none_or(|rank| view.turn as usize % senders.len() == rank)
}

/// Whether an offer to `to` would counter one it has open to us. The AI answers offers yes or
/// no and never counters, so a counter-offer can't start a haggling loop.
pub(crate) fn would_counter(view: &PlayerView, to: TeamId) -> bool {
    view.diplomacy
        .proposals
        .iter()
        .any(|p| p.from == to && p.to == view.team)
}

fn slot_limited(view: &PlayerView, to: TeamId) -> bool {
    view.players
        .iter()
        .any(|p| p.team == to && p.alive && p.is_human)
}

/// Score lost per Alliance we already hold, have accepted this turn or have offered. Each
/// one forecloses another war and costs upkeep; restraint comes from the sum.
pub const TREATY_HELD_PENALTY: i32 = 6;

/// How much of a rival's army a treaty keeps off us, by how close it is (hexes between the
/// nearest known cities or units). Distant empires can't threaten us, so an Alliance with them
/// buys no security.
pub fn treaty_reach(distance: Option<i32>) -> i32 {
    match distance {
        Some(d) if d <= 6 => 100,
        Some(d) if d <= 10 => 60,
        Some(d) if d <= 14 => 30,
        _ => 0,
    }
}

/// What an Alliance protects us from: their public army against ours (0..200%), scaled by
/// reach. An equal neighbour is worth 20; a twice-as-strong neighbour 40; anyone far away 0.
pub fn alliance_security(ours: i32, theirs: i32, distance: Option<i32>) -> i32 {
    (theirs * 100 / ours.max(1)).clamp(0, 200) * treaty_reach(distance) / 500
}

/// The wars an Alliance forecloses: our aggression and our army edge against a reachable rival.
pub fn alliance_opportunity(aggression: i32, ours: i32, theirs: i32, distance: Option<i32>) -> i32 {
    let edge = (ours * 100 / theirs.max(1) - 100).clamp(0, 50);
    (aggression.clamp(0, 100) / 2 + edge / 2) * treaty_reach(distance) / 100
}

/// Alliance score for fighting a shared leader at `progress` percent of its target: nothing
/// below half, then up to +30 for a team about to win.
fn leader_war_value(progress: u32) -> i32 {
    (progress as i32 - 40).clamp(0, 60) / 2
}

/// A nearby rival's land and public victory progress raise the value of a feasible war.
/// Distance comes only from discovered cities and units; a distant unknown empire adds nothing.
fn war_land_value(distance: Option<i32>, progress: u32) -> i32 {
    let frontier = match distance {
        Some(d) if d <= 6 => 20,
        Some(d) if d <= 10 => 10,
        _ => 0,
    };
    if distance.is_none() || distance.is_some_and(|d| d > 14) {
        0
    } else {
        frontier + (progress as i32 / 5).min(20)
    }
}

/// Turns of upkeep the AI weighs.
const TREATY_COST_HORIZON: i32 = 10;
/// Score for each team of the target's side we already fight, when answering a call to arms.
const CALL_SHARED_ENEMY_BONUS: i32 = 10;
/// Gold of upkeep that costs the AI one point of treaty score.
const TREATY_GOLD_PER_POINT: i32 = 10;
/// Turns of any Gold deficit after upkeep that the treasury must cover.
const TREATY_RUNWAY_TURNS: i32 = 20;

/// Diagnostics (`ScriptedBrain::peace_diagnosis`): how this AI would answer a Peace with one
/// enemy this turn, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeaceDiagnosis {
    /// `wants_peace` and the gate that decided it.
    pub wants: bool,
    pub gate: &'static str,
    /// The Peace score (`treaty_score`); None when a veto refuses outright. Accepted at 0+.
    pub score: Option<i32>,
    /// The first veto that returned `None` instead of a numeric Peace score.
    pub veto: Option<&'static str>,
    pub terms: Vec<(&'static str, i32)>,
    pub vp_cost: i32,
    /// Turns since our units last attacked this enemy (or since the war began).
    pub idle_turns: Option<u32>,
    pub plan: String,
    pub endangered: bool,
    /// Gene `dead_war_peace`: turns past the gene's age of a war nobody fights.
    pub dead_war: Option<i32>,
    /// Every own city with visible enemy pressure within 5: (city, HP, max HP, pressure, the
    /// local defence plus half the city's power, the pressure's share from `against`, whether
    /// the city is in resistance). `endangered` fires on HP <= 100 or pressure above defence.
    pub danger: Vec<(u32, i32, i32, i32, i32, i32, bool)>,
}

/// The Gold side of an Alliance for `v.me`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreatyCost {
    /// Current treasury.
    pub treasury: i32,
    /// Score penalty: one point per `TREATY_GOLD_PER_POINT` Gold over `TREATY_COST_HORIZON`
    /// turns of upkeep, plus a heavy penalty when the treasury cannot cover
    /// `TREATY_RUNWAY_TURNS` of any deficit the upkeep leaves (a bankrupt treasury disbands
    /// units).
    pub penalty: i32,
    pub affordable: bool,
}

/// Turn an Alliance's upkeep into a score penalty for `v.me`. An Alliance with `partner` costs
/// nothing while the waiver applies (either side at War with a team close to winning,
/// `PlayerView::alliance_upkeep_waived`), so it is priced at what it really costs now.
pub fn treaty_cost(v: &PlayerView, kind: TreatyKind, partner: TeamId) -> TreatyCost {
    let upkeep = treaty_upkeep(v, kind, partner);
    let treasury = v.economy.gold;
    let net = v.economy.gold_per_turn.total - upkeep;
    if upkeep == 0 {
        return TreatyCost {
            treasury,
            penalty: 0,
            affordable: true,
        };
    }
    let affordable =
        v.economy.bankruptcy.is_none() && treasury + TREATY_RUNWAY_TURNS * net.min(0) >= 0;
    let mut penalty = TREATY_COST_HORIZON * upkeep / TREATY_GOLD_PER_POINT;
    if !affordable {
        penalty += 50;
    }
    TreatyCost {
        treasury,
        penalty,
        affordable,
    }
}

/// The Gold per turn an Alliance with `partner` would cost `v.me` now: nothing while the waiver
/// applies or for a moneyless empire, otherwise the ordinary upkeep.
pub fn treaty_upkeep(v: &PlayerView, kind: TreatyKind, partner: TeamId) -> i32 {
    if v.players.iter().any(|p| {
        p.id == v.me
            && legatum_core::data::no_gold_rules(v.rule_experiments.faction_rules_off, p.faction)
    }) {
        return 0;
    }
    if kind == TreatyKind::Alliance && v.alliance_upkeep_waived(partner) {
        return 0;
    }
    v.treaty_upkeep(kind, partner)
}

/// Hexes from our nearest city (or unit, before we have a city) to their nearest known city or
/// visible unit. None when we know of nothing of theirs.
pub fn nearest_known(v: &PlayerView, other: TeamId) -> Option<i32> {
    let ours: Vec<Hex> = {
        let cities: Vec<Hex> = v
            .cities
            .iter()
            .filter(|c| v.team_of(c.owner) == v.team)
            .map(|c| c.pos)
            .collect();
        if cities.is_empty() {
            v.units
                .iter()
                .filter(|u| v.team_of(u.owner) == v.team)
                .map(|u| u.pos)
                .collect()
        } else {
            cities
        }
    };
    v.cities
        .iter()
        .filter(|c| v.team_of(c.owner) == other)
        .map(|c| c.pos)
        .chain(
            v.units
                .iter()
                .filter(|u| !u.owner.is_barbarian() && v.team_of(u.owner) == other)
                .map(|u| u.pos),
        )
        .flat_map(|h| ours.iter().map(move |o| o.distance(h)))
        .min()
}

/// Alliances this plan already holds, has offered, or has accepted this turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TreatyBudget {
    pub held: i32,
}

impl TreatyBudget {
    pub fn of(v: &PlayerView) -> Self {
        let mut b = Self {
            held: v
                .diplomacy
                .relations
                .iter()
                .filter(|r| (r.a == v.team || r.b == v.team) && r.security.is_some())
                .count() as i32,
        };
        for p in v.diplomacy.proposals.iter().filter(|p| p.from == v.team) {
            if p.kind == TreatyKind::Alliance {
                b.commit();
            }
        }
        b
    }

    /// Count a treaty as signed.
    pub fn commit(&mut self) {
        self.held += 1;
    }
}

pub(crate) fn strength(view: &PlayerView, team: TeamId) -> i32 {
    view.players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| p.army)
        .sum()
}

/// Public army of a team and every team allied with it: what fights on its side in a war.
pub(crate) fn side_strength(view: &PlayerView, team: TeamId) -> i32 {
    view.diplomacy
        .side(team)
        .into_iter()
        .map(|t| strength(view, t))
        .sum()
}

/// The force that can legally fight this war. Direct allies defend automatically; an
/// offensive call is optional, and chains do not enter unless already at war.
pub(crate) fn participating_strength(
    view: &PlayerView,
    team: TeamId,
    enemy: TeamId,
    offensive: bool,
    optional_percent: i32,
) -> i32 {
    let existing = view.teams_at_war(team, enemy);
    let mut total = strength(view, team);
    for s in view.diplomacy.side(team) {
        if s == team {
            continue;
        }
        let weight = if view.teams_at_war(s, enemy) {
            100
        } else if existing {
            0
        } else if view
            .diplomacy
            .relations
            .iter()
            .any(|r| r.state == RelationState::Alliance && r.between(team, s))
        {
            if offensive { optional_percent } else { 100 }
        } else {
            0
        };
        total += strength(view, s) * weight / 100;
    }
    total
}

fn coalition_target(view: &PlayerView) -> Option<TeamId> {
    legatum_core::diplomacy::coalition::target_view(view)
}

pub(crate) fn progress(v: &PlayerView, team: TeamId) -> u32 {
    v.standings
        .iter()
        .find(|s| s.team == team)
        .map_or(0, |s| 100 * s.vp / s.target.max(1))
}

/// A coalition's war has a public objective. Once that target falls behind, let it
/// recover instead of using a favorable army ratio to prolong yesterday's dogpile.
fn coalition_disengage(v: &PlayerView, other: TeamId) -> bool {
    let Some(war) = v
        .diplomacy
        .relations
        .iter()
        .find(|r| r.between(v.team, other) && r.state == RelationState::War)
    else {
        return false;
    };
    if v.turn.saturating_sub(war.effective_turn) < 8 {
        return false;
    }
    let best = v
        .standings
        .iter()
        .filter(|s| v.players.iter().any(|p| p.team == s.team && p.alive))
        .map(|s| coalition_pressure(v, s.team))
        .max()
        .unwrap_or(0);
    // A war an ally brought us into, once its target falls behind (or someone else leads).
    legatum_core::diplomacy::joined_war(&v.diplomacy.relations, v.team, other)
        && (coalition_pressure(v, other) < 60 || best >= coalition_pressure(v, other) + 10)
}

/// Team slot consumed by an ordinary diplomatic order. Calls share the proposal ID
/// sequence but live outside the proposals list and use their own slots.
fn order_counterparty(v: &PlayerView, order: &Order) -> Option<TeamId> {
    match order {
        Order::DeclareWar { against, .. } => Some(*against),
        Order::BreakTreaty { with, .. } => Some(*with),
        Order::ProposeTreaty { to, .. } | Order::ProposeSettlement { to, .. } => Some(*to),
        Order::RespondToProposal { proposal, .. } | Order::WithdrawProposal { proposal } => {
            let d = &v.diplomacy;
            d.proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map(|p| d.counterparty(p, v.team))
        }
        _ => None,
    }
}

/// Whether `order` is a non-war diplomatic order (or `GiveGold`) naming `target`.
/// Core's `pact::launch` skips injecting a member's automatic `DeclareWar` when any of that
/// member's own diplomatic orders names `pact.target`.
fn non_war_names_target(v: &PlayerView, order: &Order, target: TeamId) -> bool {
    match order {
        Order::DeclareWar { .. } | Order::Coalition { .. } => false,
        Order::GiveGold { to, .. } => v.team_of(*to) == target,
        Order::RespondToProposal { proposal, .. } => {
            order_counterparty(v, order) == Some(target)
                || v.diplomacy
                    .calls
                    .iter()
                    .any(|c| c.id == *proposal && c.ally == target)
        }
        _ => order_counterparty(v, order) == Some(target),
    }
}

impl Planner<'_> {
    /// Opportunity cost of ending a war that can remove a rival's next point. Compare it
    /// with the same city's retaliation loss used by the plan model; a collapsing defence
    /// can still rationally seek Peace.
    pub(crate) fn vp_peace_cost(&self, against: TeamId) -> i32 {
        if self.decisions.vp_peace == 0 {
            return 0;
        }
        let v = self.view();
        let Some(s) = v.standings.iter().find(|s| s.team == against) else {
            return 0;
        };
        if against == v.team || s.vp + 1 < s.target {
            return 0;
        }
        let base = crate::winchance::WinFacts::of(v)
            .with_relative(&self.decisions)
            .refined();
        let mut broken = base.clone();
        let needed = s.vp.saturating_sub(s.target) as i32 + 1;
        let unit = broken.vp_unit;
        if let Some(team) = broken.team_mut(against) {
            team.vp -= needed * unit;
        }
        let swing = (broken.chance() - base.chance()).max(0);
        let reach = nearest_known(v, against).map_or(0, |d| (15 - d).clamp(0, 10));
        let ratio = (strength(v, v.team) * 100 / strength(v, against).max(1)).min(100);
        // Even a distant war occupies a front and can join a coalition; it has a small
        // option value until a force comes into range.
        let pressure = (ratio * reach / 10).max(10);
        swing * pressure * self.decisions.vp_peace / 10_000
    }

    fn vp_war_loss(&self, against: TeamId) -> i32 {
        let base = crate::winchance::WinFacts::of(self.view())
            .with_relative(&self.decisions)
            .refined();
        let lost = self.city_lost(&base, against);
        let c0 = base.chance();
        let one_city = self.retaliation_permille(against, &[]) * (c0 - lost.chance()).max(0) / 1000;
        one_city.max(self.byz_collapse_retaliation_loss(c0, against, &[]))
            + if self.endangered() { 200 } else { 0 }
    }

    pub(crate) fn war_side_strength(&self, team: TeamId, enemy: TeamId, offensive: bool) -> i32 {
        let v = self.view();
        if self.decisions.ally_commitment_model == 0 {
            side_strength(v, team)
        } else {
            participating_strength(
                v,
                team,
                enemy,
                offensive,
                self.decisions.ally_offensive_join_percent,
            )
        }
    }

    /// Living teams currently at War with our team.
    pub(crate) fn active_war_teams(&self) -> Vec<TeamId> {
        let v = self.view();
        v.standings
            .iter()
            .filter(|s| {
                s.team != v.team
                    && v.teams_at_war(v.team, s.team)
                    && v.players.iter().any(|p| p.team == s.team && p.alive)
            })
            .map(|s| s.team)
            .collect()
    }

    /// The teams that `declare`, one `DeclareWar` of ours, puts at War with us before this turn's
    /// gifts: the target and the allies core's preview says it draws in. See `war_before_gifts`.
    pub(crate) fn wars_started_now(&self, declare: &Order) -> Vec<TeamId> {
        let v = self.view();
        let Order::DeclareWar { against, .. } = *declare else {
            return Vec::new();
        };
        match v.diplomacy.actions.iter().find(|a| a.order == *declare) {
            None => vec![against],
            Some(a) if a.blocked_reason.is_none() && a.effective_turn == v.turn => a
                .new_wars
                .iter()
                .filter_map(|w| {
                    if w.enemy == v.team {
                        Some(w.team)
                    } else {
                        (w.team == v.team).then_some(w.enemy)
                    }
                })
                .chain([against])
                .collect(),
            Some(_) => Vec::new(),
        }
    }

    /// Teams our own `DeclareWar` orders (queued, or in `decisions`) put at War with us before
    /// core resolves this turn's gifts. Core's legal preview (`diplomacy.actions`) says when
    /// each declaration takes effect: a surprise war starts this turn, before `GiveGold`, and
    /// drags in the allies listed in `new_wars`; a breach or guaranteed-Peace declaration
    /// starts at the turn boundary, after gifts, so it blocks nothing this turn. Core takes only
    /// the first ordinary diplomatic order to each team (`chosen_orders`), so a declaration that follows
    /// a treaty response or proposal to the same team starts nothing. A declaration the preview does
    /// not list is counted against its target only, to stay safe.
    pub(crate) fn war_before_gifts(&self, decisions: &[Order]) -> Vec<TeamId> {
        let v = self.view();
        let mut teams = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for o in self.orders.iter().chain(decisions) {
            // Call responses leave the team slot free for an ordinary order.
            if let Some(other) = order_counterparty(v, o)
                && !slots.insert(other)
            {
                continue;
            }
            teams.extend(self.wars_started_now(o));
        }
        teams.into_iter().collect()
    }

    /// Gene `runaway_economy`: the economic runaway read from public numbers only. A living
    /// team other than ours and not our ally, with at least 5 cities per member, as many cities
    /// as any other living team and a public economy of at least the gene's percent of the next
    /// richest living team's. Needs three living teams: with two there is nobody to side with.
    /// Returns it with its economy as that percent.
    pub(crate) fn economic_lead(&self) -> Option<(TeamId, i32)> {
        let percent = i64::from(self.decisions.runaway_economy);
        if percent <= 0 || self.difficulty != legatum_core::AiDifficulty::Normal {
            return None;
        }
        let v = self.view();
        let mut teams: std::collections::BTreeMap<TeamId, (i64, u32, u32)> = Default::default();
        for p in v.players.iter().filter(|p| p.alive) {
            let t = teams.entry(p.team).or_default();
            t.0 += i64::from(p.economy.max(0));
            t.1 += p.cities;
            t.2 += 1;
        }
        if teams.len() < 3 {
            return None;
        }
        let (&team, &(economy, cities, members)) = teams
            .iter()
            .max_by_key(|(t, x)| (x.0, std::cmp::Reverse(**t)))?;
        let others = || teams.iter().filter(|(t, _)| **t != team).map(|(_, x)| *x);
        let next_economy = others().map(|x| x.0).max().unwrap_or(0);
        let most_cities = others().map(|x| x.1).max().unwrap_or(0);
        let allied = v
            .diplomacy
            .relations
            .iter()
            .any(|r| r.between(v.team, team) && r.state == RelationState::Alliance);
        (team != v.team
            && !allied
            && cities >= 5 * members
            && cities >= most_cities
            && economy * 100 >= percent * next_economy.max(1))
        .then(|| (team, (economy * 100 / next_economy.max(1)).min(1000) as i32))
    }

    /// Gene `enemy_of_enemy`: `other` fights an enemy of ours whose public army is at least
    /// its own, so a Peace with `other` leaves the bigger enemy one more front (the maintainer,
    /// 2026-12-16: a seven-year-old declared War on his attacker's enemy to win its favour).
    pub(crate) fn enemy_of_enemy(&self, other: TeamId) -> i32 {
        let gene = self.decisions.enemy_of_enemy;
        if gene <= 0 || self.difficulty != legatum_core::AiDifficulty::Normal {
            return 0;
        }
        let v = self.view();
        let ours = strength(v, other);
        let shared = v
            .players
            .iter()
            .filter(|p| p.alive && p.team != v.team && p.team != other)
            .map(|p| p.team)
            .any(|t| {
                v.teams_at_war(v.team, t) && v.teams_at_war(other, t) && strength(v, t) >= ours
            });
        gene * i32::from(shared)
    }

    /// Gene `settle_for_runaway`: what ending a live war with `enemy` is worth because the war
    /// that matters is with a rival leader (`rival_leader_pull`'s leaders). None when the gene
    /// is off, no such leader exists, `enemy` is that leader's ally (a Peace with it frees
    /// nothing against the leader), we declared/voluntarily joined this war fewer than
    /// `FRESH_WAR_TURNS` ago and are not collapsing, caller commitment is active without a
    /// `caller_commitment_exempt` escape, or `pre_hold_peace_premium(enemy) < 0` (so settling
    /// for another rival never cancels out the pre-Hold 1-VP-short continuation premium when no
    /// third party holds victory).
    pub(crate) fn settle_pull(&self, enemy: TeamId) -> Option<i32> {
        let gene = self.decisions.settle_for_runaway;
        if gene <= 0 || self.difficulty != legatum_core::AiDifficulty::Normal {
            return None;
        }
        let v = self.view();
        if !v.teams_at_war(v.team, enemy) {
            return None;
        }
        if (self.chose_fresh_war(enemy) && !self.collapsing())
            || (caller_commitment_active(v, enemy)
                && !self.caller_commitment_exempt(enemy, coalition_disengage(v, enemy)))
            || self.pre_hold_peace_premium(enemy) < 0
        {
            return None;
        }
        let allied_with = |t: TeamId| {
            v.diplomacy
                .relations
                .iter()
                .any(|r| r.between(enemy, t) && r.state == RelationState::Alliance)
        };
        let pull = self.rival_leader_pull_where(enemy, |t| !allied_with(t));
        (pull > 0).then_some(gene * pull / 20)
    }

    /// Whether we declared or voluntarily joined (Call to Arms or launched Coalition Pact) our
    /// current War with `other` fewer than `FRESH_WAR_TURNS` turns ago. Victims and defensive
    /// auto-joiners always return `false`.
    pub(crate) fn chose_fresh_war(&self, other: TeamId) -> bool {
        let v = self.view();
        v.diplomacy.relations.iter().any(|r| {
            r.between(v.team, other)
                && r.state == RelationState::War
                && r.declarers.contains(&v.team)
                && v.turn.saturating_sub(r.effective_turn) < FRESH_WAR_TURNS
        })
    }

    /// Whether survival, own-hold, walled-Rome, or coalition-disengage escapes exempt us from
    /// fresh-war and caller non-abandonment Peace commitment against `other`.
    pub(crate) fn caller_commitment_exempt(
        &self,
        other: TeamId,
        disengage_coalition: bool,
    ) -> bool {
        disengage_coalition
            || self.endangered_by(other)
            || self.severe_war_reversal(other)
            || self.collapsing()
            || self.city_falling_to(other)
            || crate::hold::own_hold(self.view()).is_some()
            || self.rome_walled_peace(other)
            || self.rome_walled_no_siege_peace(other)
    }

    /// Role-aware fresh-war and caller-ally commitment penalty on Normal (applied OUTSIDE
    /// `plan_peace`'s `floor.max` so a Peace plan cannot erase commitment on a war we chose to
    /// start/join or just brought a direct ally into). Applies ONE non-stacking penalty (`min` of
    /// own fresh-war penalty and caller-ally penalty), calibrated so real extortion tribute
    /// (`TRIBUTE_MAX = 250`, +25) can still clear when a rival pays: `-25` at `<= 2`, `-15` at
    /// `3`, `-10` at `4`, `0` at `>= 5`. Endangered/reversing/collapsing/holding/walled-Rome/
    /// coalition-disengaging empires are always exempt.
    pub(crate) fn fresh_war_peace_penalty(
        &self,
        other: TeamId,
        age: u32,
        disengage_coalition: bool,
    ) -> i32 {
        if self.difficulty != legatum_core::AiDifficulty::Normal
            || self.caller_commitment_exempt(other, disengage_coalition)
        {
            return 0;
        }
        let penalty_for_age = |a: u32| match a {
            0..=2 => -25,
            3 => -15,
            4 => -10,
            _ => 0,
        };
        let own_pen = if age < FRESH_WAR_TURNS && self.chose_fresh_war(other) {
            penalty_for_age(age)
        } else {
            0
        };
        let caller_pen = ally_recently_joined_age_in(self.view(), other).map_or(0, penalty_for_age);
        own_pen.min(caller_pen)
    }

    /// Outgoing AI trap-Alliance guard (Normal-only, used exclusively in `plan_diplomacy` for
    /// outgoing Alliance proposals — NEVER affects incoming replies or human quotes).
    /// Returns true if signing this Alliance would drag or call `to` into a non-Hold, non-pact
    /// war we are already trying to exit.
    fn trap_alliance_offer(
        &self,
        action: &legatum_core::diplomacy::DiplomaticAction,
        to: TeamId,
        peace_now: &BTreeSet<TeamId>,
        budget: &TreatyBudget,
    ) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        let pact_target = v.diplomacy.pact.as_ref().map(|p| p.target);
        action
            .new_wars
            .iter()
            .chain(&action.calls)
            .filter(|w| w.team == to)
            .any(|w| {
                let enemy = w.enemy;
                if crate::hold::rival_hold_of(v, enemy).is_some() || pact_target == Some(enemy) {
                    return false;
                }
                if peace_now.contains(&enemy)
                    || v.diplomacy
                        .proposals
                        .iter()
                        .any(|p| p.from == v.team && p.to == enemy && p.kind == TreatyKind::Peace)
                {
                    return true;
                }
                if recently_refused(v, enemy, TreatyKind::Peace) || !self.wants_peace(enemy) {
                    return false;
                }
                let peace = Order::ProposeTreaty {
                    to: enemy,
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                };
                self.treaty_score(enemy, TreatyKind::Peace, &peace, budget)
                    .is_some_and(|s| s >= 0)
            })
    }

    /// Outgoing AI purely-offensive Alliance offer preview (R5 Part C.1, Normal-only, used
    /// exclusively in `plan_diplomacy` for outgoing Alliance proposals — NEVER affects incoming
    /// replies, `alliance_war_value`, or human quotes).
    ///
    /// Returns true if the offer has no immediate defensive join (`new_wars`), no call on `to`,
    /// no common active war, and no existing emergency reason (`endangered` or rival Victory
    /// Hold), AND every foreseeable incoming call `action.calls` targeting our team would fail
    /// our own willingness and readiness checks at the earliest answer turn (`T + 2`).
    fn all_foreseeable_alliance_calls_fail(
        &self,
        action: &legatum_core::diplomacy::DiplomaticAction,
        to: TeamId,
    ) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        let our_calls: Vec<TeamId> = action
            .calls
            .iter()
            .filter(|w| w.team == v.team)
            .map(|w| w.enemy)
            .collect();
        if our_calls.is_empty() {
            return false;
        }
        // Keep mixed-purpose or emergency offers.
        if !action.new_wars.is_empty()
            || action.calls.iter().any(|w| w.team == to)
            || self.endangered()
            || crate::hold::rival_hold(v).is_some()
        {
            return false;
        }
        let common_active_war = v.players.iter().any(|p| {
            p.alive
                && !p.id.is_barbarian()
                && p.team != v.team
                && p.team != to
                && v.teams_at_war(v.team, p.team)
                && v.teams_at_war(to, p.team)
        });
        if common_active_war {
            return false;
        }

        // Earliest answer turn: offer T -> sign T+1 -> answer T+2 (effective T+3).
        let earliest_answer = v.turn.saturating_add(2);
        let earliest_effective = v.turn.saturating_add(3);
        let my_side = v.diplomacy.side(v.team);

        let call_would_pass = |enemy: TeamId| -> bool {
            if my_side.contains(&enemy) {
                return false;
            }
            if v.diplomacy
                .relations
                .iter()
                .any(|r| r.between(v.team, enemy) && earliest_answer < r.guarantee_until)
            {
                return false;
            }
            // Target-specific betrayal exposure checked for expiry by `earliest_effective`.
            let target_betrayal = v
                .diplomacy
                .actions
                .iter()
                .find(|a| {
                    a.order
                        == Order::DeclareWar {
                            against: enemy,
                            breach: false,
                        }
                })
                .is_some_and(|a| {
                    if !a.betrayal || !a.betrayed_teams.contains(&enemy) {
                        return false;
                    }
                    let exit_expired = alliance_exit_turn(v, enemy).is_some_and(|e| {
                        earliest_effective
                            >= e.saturating_add(legatum_core::diplomacy::ALLIANCE_PROTECTED_TURNS)
                    });
                    let gpt_past_effective = v.diplomacy.gpt_deals.iter().any(|g| {
                        g.turns_left > 3
                            && ((v.team_of(g.from) == v.team && v.team_of(g.to) == enemy)
                                || (v.team_of(g.from) == enemy && v.team_of(g.to) == v.team))
                    });
                    !exit_expired || gpt_past_effective
                });
            let betrayal_cost = if target_betrayal && betrayal_reputation_exposed(v, enemy) {
                THIRD_PARTY_BETRAYAL_PENALTY
            } else {
                0
            };
            if self.call_value(enemy) - betrayal_cost < 0 || !self.can_strike_war_target(enemy) {
                return false;
            }
            if self.call_readiness_check(enemy, Some(to)) == CallReadiness::Unreachable {
                return false;
            }
            true
        };

        !our_calls.into_iter().any(call_would_pass)
    }

    /// Whether direct ally `ally` is visibly contributing against `enemy` in our acting view:
    /// visibly occupies a city of `enemy` or has a visible non-Scout ground combat unit within 6
    /// hexes of a visible `enemy` combatant or visible `enemy` city.
    fn ally_visibly_helping_in(&self, ally: TeamId, enemy: TeamId) -> bool {
        let v = self.view();
        let occupies_enemy_city = v.cities.iter().any(|c| {
            c.visible
                && !c.owner.is_barbarian()
                && v.team_of(c.owner) == ally
                && c.occupied_from
                    .is_some_and(|legal| !legal.is_barbarian() && v.team_of(legal) == enemy)
        });
        if occupies_enemy_city {
            return true;
        }
        v.units.iter().any(|u| {
            !u.owner.is_barbarian()
                && u.military
                && u.kind != UnitKind::Scout
                && !legatum_core::data::is_aircraft(u.kind)
                && v.team_of(u.owner) == ally
                && v.tile(u.pos).is_some_and(|t| t.visible)
                && (v.cities.iter().any(|c| {
                    c.visible
                        && !c.owner.is_barbarian()
                        && v.team_of(c.owner) == enemy
                        && u.pos.distance(c.pos) <= 6
                }) || v.units.iter().any(|e| {
                    !e.owner.is_barbarian()
                        && e.military
                        && e.kind != UnitKind::Scout
                        && !legatum_core::data::is_aircraft(e.kind)
                        && v.team_of(e.owner) == enemy
                        && v.tile(e.pos).is_some_and(|t| t.visible)
                        && u.pos.distance(e.pos) <= 6
                }))
        })
    }

    /// Normal discretionary `BreakTreaty(Security)` protection for an active direct ally in a
    /// matched war (`war_id`): protects either side of a later offensive join for its first two
    /// decisions, and protects common defense (`defender_in` on both sides) for the first five
    /// turns and thereafter while the ally visibly helps in the acting view.
    /// Allows breaks when `with` holds victory, is within 1 VP of winning, a live pact requires
    /// breaking with it, or bankruptcy actually saves upkeep (`treaty_upkeep > 0`).
    pub(crate) fn protect_joint_defense(&self, with: TeamId) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        let alive = |team: TeamId| v.players.iter().any(|p| p.alive && p.team == team);
        if !alive(with) {
            return false;
        }
        let direct_ally = v
            .diplomacy
            .relations
            .iter()
            .any(|r| r.state == RelationState::Alliance && r.between(v.team, with));
        if !direct_ally {
            return false;
        }
        if team_holding_victory(v, with) {
            return false;
        }
        let within_one_vp = v
            .standings
            .iter()
            .any(|s| s.team == with && s.target > 0 && s.vp.saturating_add(1) >= s.target);
        if within_one_vp {
            return false;
        }
        let live_pact_requires_break = v.diplomacy.pact.as_ref().is_some_and(|p| {
            (!p.members.is_empty() || p.launched.is_some())
                && (p.target == with || v.diplomacy.side(with).contains(&p.target))
        });
        if live_pact_requires_break {
            return false;
        }
        if v.economy.bankruptcy.is_some() && treaty_upkeep(v, TreatyKind::Alliance, with) > 0 {
            return false;
        }
        v.standings.iter().any(|s| {
            let enemy = s.team;
            if enemy == v.team || enemy == with || !alive(enemy) {
                return false;
            }
            let Some(own_war) = v.diplomacy.relations.iter().find(|r| {
                r.between(v.team, enemy) && r.state == RelationState::War && r.war_id.is_some()
            }) else {
                return false;
            };
            let Some(ally_war) = v.diplomacy.relations.iter().find(|r| {
                r.between(with, enemy)
                    && r.state == RelationState::War
                    && r.war_id == own_war.war_id
            }) else {
                return false;
            };
            let common_defense = legatum_core::diplomacy::defender_in(own_war, v.team)
                && legatum_core::diplomacy::defender_in(ally_war, with);
            if common_defense {
                let def_age = v
                    .turn
                    .saturating_sub(own_war.effective_turn.max(ally_war.effective_turn));
                return def_age < 5 || self.ally_visibly_helping_in(with, enemy);
            }
            // Later offensive join: protect either side for the first two decisions after join.
            if own_war.effective_turn != ally_war.effective_turn {
                let join_age = v
                    .turn
                    .saturating_sub(own_war.effective_turn.max(ally_war.effective_turn));
                return join_age <= 1;
            }
            false
        })
    }

    /// Whether a city of ours is failing (at <= 50% HP, or a Byzantine capital's walls at <= 60%)
    /// with a combat unit of `enemy` in mutual native sight of it (distance <= 1, or within
    /// `UNIT_SIGHT` with two-way terrain LOS). Both sides see the damage and the attacker, so an
    /// answer may turn on this without telling `enemy` about our hidden units or defenders.
    pub(crate) fn city_in_seen_danger(&self, enemy: TeamId) -> bool {
        let v = self.view();
        v.cities.iter().any(|c| {
            !c.owner.is_barbarian()
                && v.team_of(c.owner) == v.team
                && c.occupied_from.is_none()
                && {
                    let low_hp = c.hp * 2 <= c.max_hp;
                    let byz_walls = v.faction_of(c.owner) == legatum_core::Faction::Byzantium
                        && !v
                            .rule_experiments
                            .rule_off(legatum_core::experiments::FactionRule::ByzantiumCollapse)
                        && c.is_capital
                        && c.walls_max_hp > 0
                        && c.walls_hp * 5 <= c.walls_max_hp * 3
                        && v.players
                            .iter()
                            .any(|p| p.id == c.owner && p.alive && p.cities >= 2);
                    low_hp || byz_walls
                }
                && v.units.iter().any(|u| {
                    if u.owner.is_barbarian()
                        || !u.military
                        || u.kind == UnitKind::Scout
                        || legatum_core::data::is_aircraft(u.kind)
                        || v.team_of(u.owner) != enemy
                        || !v.tile(u.pos).is_some_and(|t| t.visible)
                    {
                        return false;
                    }
                    let dist = u.pos.distance(c.pos);
                    dist <= 1
                        || (dist <= legatum_core::data::UNIT_SIGHT
                            && legatum_core::los::sees(u.pos, c.pos, |h| {
                                v.tile(h).and_then(|t| t.terrain)
                            })
                            && legatum_core::los::sees(c.pos, u.pos, |h| {
                                v.tile(h).and_then(|t| t.terrain)
                            }))
                })
        })
    }

    /// Strictly mutually-observable emergency waivers for `cap_recruiter_peace` (Pillar 5 safe:
    /// depends ONLY on public standings, shared front facts, public army totals, and cities at
    /// `<=50%` HP or Byzantine capital walls `<=60%` mutually visible with a visible `enemy`
    /// combat unit within `UNIT_SIGHT`). Never inspects fogged units, unseen defenders,
    /// `endangered_by`, or private threat memory.
    pub(crate) fn recruiter_peace_cap_waived(&self, enemy: TeamId, recruit: TeamId) -> bool {
        let v = self.view();
        // 1. Public own or third-team Victory Hold.
        if crate::hold::own_hold(v).is_some()
            || crate::hold::holds(v)
                .iter()
                .any(|h| h.team != v.team && h.team != enemy)
        {
            return true;
        }
        // 2. Imposed or announced ending on this front.
        let front = v
            .diplomacy
            .limited
            .as_ref()
            .and_then(|l| l.wars.iter().find(|w| w.enemy == enemy));
        if front.is_some_and(|f| f.imposed_on) {
            return true;
        }
        // 3. Lost city on this front currently occupied by `enemy` (proposer).
        let lost_city_to_proposer = v.cities.iter().any(|c| {
            !c.owner.is_barbarian()
                && v.team_of(c.owner) == enemy
                && c.occupied_from
                    .is_some_and(|legal| !legal.is_barbarian() && v.team_of(legal) == v.team)
        }) || front.is_some_and(|f| {
            f.cities.iter().any(|c| {
                c.legal != c.holder && v.team_of(c.legal) == v.team && v.team_of(c.holder) == enemy
            })
        });
        if lost_city_to_proposer {
            return true;
        }
        // 4. Public severe army reversal: own + matching recruit <= 55% of `enemy` (no other teams).
        let enemy_army = strength(v, enemy);
        if enemy_army > 0 && (strength(v, v.team) + strength(v, recruit)) * 100 <= enemy_army * 55 {
            return true;
        }
        // 5. A failing city of ours that both sides can see `enemy` standing beside.
        self.city_in_seen_danger(enemy)
    }

    /// Genuine emergency waivers for autonomous outgoing Peace suppression while an outgoing Call
    /// to Arms or Alliance join window is open (`pending_outgoing_call_ally`) or an ally recently
    /// joined (`recent_recruit_in`): keeps survival, Hold, lost-city, imposed-peace, and
    /// walled-Rome escapes, and counts the called/recruited ally's army in severe-reversal checks
    /// (`own + ally <= 55%` of `enemy`) so calling a stronger ally does not immediately panic out.
    fn outgoing_caller_emergency(&self, enemy: TeamId, ally: TeamId) -> bool {
        let v = self.view();
        let front = v
            .diplomacy
            .limited
            .as_ref()
            .and_then(|l| l.wars.iter().find(|w| w.enemy == enemy));
        let enemy_army = strength(v, enemy);
        let joint_reversal =
            enemy_army > 0 && (strength(v, v.team) + strength(v, ally)) * 100 <= enemy_army * 55;
        crate::hold::own_hold(v).is_some()
            || crate::hold::holds(v)
                .iter()
                .any(|h| h.team != v.team && h.team != enemy)
            || front.is_some_and(|f| f.imposed_on)
            || v.cities.iter().any(|c| {
                !c.owner.is_barbarian()
                    && v.team_of(c.owner) == enemy
                    && c.occupied_from
                        .is_some_and(|legal| !legal.is_barbarian() && v.team_of(legal) == v.team)
            })
            || self.team_collapsing()
            || self.city_falling_to(enemy)
            || joint_reversal
            || self.rome_walled_peace(enemy)
            || self.rome_walled_no_siege_peace(enemy)
    }

    /// Cap an existing `Ok` Peace base score to `min(base, -15)` on Normal when a direct ally
    /// strictly joined our war within the last two decisions (`recent_recruit_in`), preserving
    /// vetoes, more negative scores, and Pillar-5-safe mutually-observable emergency waivers.
    pub(crate) fn cap_recruiter_peace(
        &self,
        other: TeamId,
        base: Result<i32, crate::deals::TreatyVeto>,
    ) -> Result<i32, crate::deals::TreatyVeto> {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return base;
        }
        let Ok(score) = base else {
            return base;
        };
        let Some(recruit) = recent_recruit_in(self.view(), other) else {
            return Ok(score);
        };
        if self.recruiter_peace_cap_waived(other, recruit) {
            return Ok(score);
        }
        Ok(score.min(RECRUITER_PEACE_CAP))
    }

    /// Resolve same-turn Call-to-Arms vs Declaration conflicts on Normal (1A): after all
    /// declaration overrides and coalition filters, for every guaranteed direct declaration
    /// target (including queued declarations in `self.orders` under the first-ordinary-slot rule
    /// and already-standing coalition launches, never a same-turn new pledge), retain the
    /// declaration and strip only `RespondToProposal` entries whose ID belongs to an incoming
    /// `WarCall` with that direct target (either answer). Displaced replies are saved in
    /// `self.displaced_call_replies` so `reconcile_final_call_replies` restores them if
    /// `win_plan::refine_turn` or `leave_first` later removes that declaration.
    pub(crate) fn reconcile_call_orders(
        &mut self,
        decisions: &mut Vec<Order>,
        coalition_clear_target: Option<TeamId>,
    ) {
        self.displaced_call_replies.clear();
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return;
        }
        let v = self.view();
        if v.diplomacy.calls.is_empty() {
            return;
        }
        let mut declared = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for o in self.orders.iter().chain(decisions.iter()) {
            if let Some(other) = order_counterparty(v, o)
                && !slots.insert(other)
            {
                continue;
            }
            let Order::DeclareWar { against, .. } = *o else {
                continue;
            };
            let held_up_by_units_inside = v.diplomacy.units_inside.iter().any(|u| u.order == *o);
            let guaranteed = !held_up_by_units_inside
                && v.diplomacy
                    .actions
                    .iter()
                    .find(|a| a.order == *o)
                    .is_none_or(|a| a.blocked_reason.is_none());
            if guaranteed {
                declared.insert(against);
            }
        }
        // Only an already-launched pact or a Hold launch where we are a standing counted member
        // is guaranteed to inject `DeclareWar` at this boundary (never a contingent Strength
        // launch or same-turn pledge).
        if let Some(pact_target) = coalition_clear_target
            && guaranteed_coalition_launch_target(
                v,
                self.orders.iter().chain(decisions.iter()),
                &slots,
                &declared,
            ) == Some(pact_target)
        {
            declared.insert(pact_target);
        }
        if declared.is_empty() {
            return;
        }
        let suppressed_calls: std::collections::BTreeMap<ProposalId, TeamId> = v
            .diplomacy
            .calls
            .iter()
            .filter(|c| declared.contains(&c.target))
            .map(|c| (c.id, c.target))
            .collect();
        if !suppressed_calls.is_empty() {
            let mut kept = Vec::with_capacity(decisions.len());
            for order in decisions.drain(..) {
                if let Order::RespondToProposal { proposal, .. } = &order
                    && let Some(&target) = suppressed_calls.get(proposal)
                {
                    self.displaced_call_replies.push((target, order));
                } else {
                    kept.push(order);
                }
            }
            *decisions = kept;
        }
    }

    /// Whether capturing `city` directly advances a decisive VP or capitals closeout
    /// (capital capture/race VP, live goal VP swing, or a conquest-mission VP city).
    /// Never exempts ordinary non-VP towns merely because our own team is at 9 VP.
    fn decisive_side_war_city(&self, city: &legatum_core::view::CityView) -> bool {
        city.is_capital
            || self.capital_capture_vp(city) > 0
            || self.capital_race_vp(city) > 0
            || self.capture_goal_swing(city).0 > 0
            || self.conquest_victory_value(city) > 0
    }

    fn decisive_side_war_capture_against(&self, against: TeamId) -> bool {
        self.strike_against(against).is_some_and(|strike| {
            self.view()
                .cities
                .iter()
                .any(|c| c.pos == strike.pos && self.decisive_side_war_city(c))
        })
    }

    fn rome_second_target_is_decisive(&self) -> bool {
        self.campaigns
            .rome_second_target
            .and_then(|id| self.view().cities.iter().find(|c| c.id == id))
            .is_some_and(|c| self.decisive_side_war_city(c))
    }

    /// Whether Normal already has an active plan targeting a living rival `VictoryHold` holder.
    /// Rome's unpriced opening/second-war overrides must not overwrite such a plan (even with
    /// an opening `Campaign` on a distant city of the holder that would stall behind muster
    /// readiness checks).
    pub(crate) fn active_plan_targets_rival_hold(&self) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        self.campaigns
            .plan
            .active
            .as_ref()
            .and_then(|p| p.kind.war_target())
            .is_some_and(|t| crate::hold::rival_hold_of(v, t).is_some())
    }

    /// Whether an active rival `VictoryHold` blocks Rome's unpriced opening or second-war
    /// override from targeting `city` or overwriting an active plan already aimed at a living
    /// rival Hold holder.
    pub(crate) fn rome_override_blocked_by_rival_hold(
        &self,
        city: &legatum_core::view::CityView,
    ) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        if crate::hold::rival_hold(v).is_none() {
            return false;
        }
        if self.active_plan_targets_rival_hold() {
            return true;
        }
        let against = v.team_of(city.owner);
        if crate::hold::rival_hold_of(v, against).is_some() {
            return false;
        }
        !v.teams_at_war(v.team, against)
            && !self.defensive_war_necessity(against)
            && !self.decisive_side_war_city(city)
    }

    /// Whether Normal's active rival `VictoryHold` governance blocks a discretionary fallback or
    /// shortcut `DeclareWar` against `against` (so fallback/Sparta/Rome overrides do not silently
    /// bypass `plan.rs::new_war_terms`). Preserves attacks on every rival Hold holder, existing
    /// wars, credible defensive necessities, and decisive high-value captures.
    pub(crate) fn rival_hold_blocks_discretionary_side_war(&self, against: TeamId) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        !v.teams_at_war(v.team, against)
            && crate::hold::rival_hold(v).is_some()
            && crate::hold::rival_hold_of(v, against).is_none()
            && !self.defensive_war_necessity(against)
            && !self.decisive_side_war_capture_against(against)
    }

    /// Whether our active War with `enemy` has an active, strike-capable combat front using
    /// strictly proposer-observable evidence (Pillar 5 safe in the shared quote/reply scorer):
    /// - recent recorded attack orders against `enemy` in this war (`war_fights` within 8 turns),
    /// - a visible `enemy` non-Scout ground unit directly pressing one of our cities within
    ///   mutual unobstructed `UNIT_SIGHT` with a local mutually visible ground path or legal
    ///   ranged attack (never reading unseen city HP or global exploration),
    /// - an own non-Scout ground military unit that `enemy` directly observes (inside `enemy`
    ///   territory, within mutual unobstructed `CITY_SIGHT` of a currently visible `enemy` city,
    ///   or within mutual unobstructed `UNIT_SIGHT` of a visible `enemy` military unit) AND that
    ///   has a local mutually visible ground path (checking mutual visibility on both intermediate
    ///   and destination tiles, never consulting fogged city memory, global `movement_path`, or
    ///   distant fogged tiles, and using `v.can_cross_mountains` for Swiss mountain passage) or
    ///   legal ranged attack against a currently visible `enemy` city or visible military unit,
    /// - an own-team strike aircraft based in an own city with mutual unobstructed sight to a
    ///   currently visible `enemy` city (`CITY_SIGHT`) or visible `enemy` military unit
    ///   (`UNIT_SIGHT`) within legal strike range (`air_sightings`-safe).
    pub(crate) fn has_active_war_front(&self, enemy: TeamId) -> bool {
        let v = self.view();
        let Some(war) = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, enemy) && r.state == RelationState::War)
        else {
            return false;
        };
        let recent_combat = self
            .campaigns
            .plan
            .war_fights
            .get(&enemy)
            .is_some_and(|&turn| {
                turn >= war.effective_turn
                    && v.turn.saturating_sub(turn) <= PRE_HOLD_ACTIVE_WAR_IDLE_TURNS
            });
        if recent_combat {
            return true;
        }
        let tile_visible = |pos: Hex| v.tile(pos).is_some_and(|t| t.visible);
        let los_clear = |from: Hex, to: Hex| {
            legatum_core::los::blocker(from, to, |h| {
                v.tile(h).filter(|t| t.explored).and_then(|t| t.terrain)
            })
            .is_none()
        };
        let pos_seen_by_enemy = |pos: Hex| -> bool {
            v.tile(pos).is_some_and(|t| {
                t.owner
                    .is_some_and(|o| !o.is_barbarian() && v.team_of(o) == enemy)
            }) || v.cities.iter().any(|c| {
                c.visible
                    && tile_visible(c.pos)
                    && !c.owner.is_barbarian()
                    && v.team_of(c.owner) == enemy
                    && pos.distance(c.pos) <= legatum_core::data::CITY_SIGHT
                    && los_clear(c.pos, pos)
                    && los_clear(pos, c.pos)
            }) || v.units.iter().any(|e| {
                tile_visible(e.pos)
                    && !e.owner.is_barbarian()
                    && v.team_of(e.owner) == enemy
                    && e.military
                    && pos.distance(e.pos) <= legatum_core::data::UNIT_SIGHT
                    && los_clear(e.pos, pos)
                    && los_clear(pos, e.pos)
            })
        };
        let knows_steel = v.research.known.contains(&legatum_core::TechId::Steel);
        let can_ranged_hit = |u: &legatum_core::view::UnitView, target: Hex, steel: bool| {
            let stats = legatum_core::data::unit_stats(u.kind);
            let walled_garrison = v.cities.iter().any(|c| {
                c.pos == u.pos
                    && !c.owner.is_barbarian()
                    && v.team_of(c.owner) == v.team_of(u.owner)
                    && c.walls
            });
            stats.ranged > 0
                && u.pos.distance(target) >= 1
                && u.pos.distance(target) <= stats.range
                && legatum_core::los::ranged_clear_with_tech(
                    u.kind,
                    steel,
                    walled_garrison,
                    u.pos,
                    target,
                    |h| v.tile(h).filter(|t| t.explored).and_then(|t| t.terrain),
                )
        };
        // Bounded local BFS restricted strictly to tiles observed by BOTH sides (including the
        // destination tile; never calling global `movement_path` and never treating unexplored
        // terrain as passable).
        let local_ground_reachable = |mover: &legatum_core::view::UnitView,
                                      target: Hex,
                                      tile_allowed_by_both: &dyn Fn(Hex) -> bool|
         -> bool {
            if mover.pos == target {
                return true;
            }
            if mover.pos.distance(target) > 4 {
                return false;
            }
            let tile_passable = |h: Hex| -> bool {
                let Some(t) = v.tile(h) else {
                    return false;
                };
                if !t.explored {
                    return false;
                }
                let Some(terrain) = t.terrain else {
                    return false;
                };
                let terrain_ok = match terrain {
                    legatum_core::Terrain::Ocean => false,
                    legatum_core::Terrain::Mountains => v.can_cross_mountains(mover.owner),
                    legatum_core::Terrain::Coast => {
                        v.tile(mover.pos).and_then(|mt| mt.terrain)
                            == Some(legatum_core::Terrain::Coast)
                    }
                    _ => true,
                };
                terrain_ok && v.passage_allowed(mover.owner, mover.kind, t.owner)
            };
            if !tile_allowed_by_both(target) || !tile_passable(target) {
                return false;
            }
            let mut visited = Vec::with_capacity(24);
            let mut queue = std::collections::VecDeque::with_capacity(24);
            visited.push(mover.pos);
            queue.push_back((mover.pos, 0u8));
            while let Some((cur, steps)) = queue.pop_front() {
                if steps >= 4 {
                    continue;
                }
                for nb in cur.neighbors() {
                    if nb == target {
                        return true;
                    }
                    if visited.contains(&nb) {
                        continue;
                    }
                    if !tile_allowed_by_both(nb) || !tile_passable(nb) {
                        continue;
                    }
                    visited.push(nb);
                    queue.push_back((nb, steps + 1));
                }
            }
            false
        };
        // Incoming pressure observable by both sides without reading unseen city HP.
        let enemy_pressing_our_city = self.ctx.enemy_units.iter().any(|e| {
            tile_visible(e.pos)
                && !e.owner.is_barbarian()
                && v.team_of(e.owner) == enemy
                && e.military
                && e.kind != UnitKind::Scout
                && !legatum_core::data::is_aircraft(e.kind)
                && self.ctx.own_cities.iter().any(|c| {
                    e.pos.distance(c.pos) <= legatum_core::data::UNIT_SIGHT
                        && los_clear(e.pos, c.pos)
                        && los_clear(c.pos, e.pos)
                        && (local_ground_reachable(e, c.pos, &|nb| {
                            (nb.distance(e.pos) <= 1
                                || (nb.distance(e.pos) <= legatum_core::data::UNIT_SIGHT
                                    && los_clear(e.pos, nb)))
                                && (nb.distance(c.pos) <= 1
                                    || (nb.distance(c.pos) <= legatum_core::data::CITY_SIGHT
                                        && los_clear(c.pos, nb)))
                        }) || can_ranged_hit(
                            e,
                            c.pos,
                            legatum_core::data::indirect_fire(e.kind, true),
                        ))
                })
        });
        if enemy_pressing_our_city {
            return true;
        }
        let ground_contact = self.ctx.own_units.iter().any(|u| {
            u.military
                && u.kind != UnitKind::Scout
                && !legatum_core::data::is_aircraft(u.kind)
                && pos_seen_by_enemy(u.pos)
                && {
                    let allowed = |nb: Hex| {
                        pos_seen_by_enemy(nb)
                            && (nb.distance(u.pos) <= 1
                                || (nb.distance(u.pos) <= legatum_core::data::UNIT_SIGHT
                                    && los_clear(u.pos, nb)))
                    };
                    v.cities.iter().any(|c| {
                        c.visible
                            && tile_visible(c.pos)
                            && !c.owner.is_barbarian()
                            && v.team_of(c.owner) == enemy
                            && (local_ground_reachable(u, c.pos, &allowed)
                                || (allowed(c.pos) && can_ranged_hit(u, c.pos, knows_steel)))
                    }) || v.units.iter().any(|e| {
                        tile_visible(e.pos)
                            && !e.owner.is_barbarian()
                            && v.team_of(e.owner) == enemy
                            && e.military
                            && (local_ground_reachable(u, e.pos, &allowed)
                                || (allowed(e.pos) && can_ranged_hit(u, e.pos, knows_steel)))
                    })
                }
        });
        if ground_contact {
            return true;
        }
        v.aircraft.iter().any(|a| {
            if v.team_of(a.owner) != v.team {
                return false;
            }
            let stats = legatum_core::data::unit_stats(a.kind);
            if stats.ranged <= 0 {
                return false;
            }
            let Some(base) = v
                .cities
                .iter()
                .find(|c| c.id == a.city && c.owner == a.owner)
            else {
                return false;
            };
            let unlimited = legatum_core::data::has_unlimited_air_range(a.kind);
            let in_range = |pos: Hex| {
                let d = base.pos.distance(pos);
                d >= 1 && (unlimited || d <= stats.range)
            };
            v.cities.iter().any(|c| {
                c.visible
                    && tile_visible(c.pos)
                    && !c.owner.is_barbarian()
                    && v.team_of(c.owner) == enemy
                    && in_range(c.pos)
                    && base.pos.distance(c.pos) <= legatum_core::data::CITY_SIGHT
                    && los_clear(c.pos, base.pos)
                    && los_clear(base.pos, c.pos)
            }) || v.units.iter().any(|e| {
                tile_visible(e.pos)
                    && !e.owner.is_barbarian()
                    && v.team_of(e.owner) == enemy
                    && e.military
                    && in_range(e.pos)
                    && base.pos.distance(e.pos) <= legatum_core::data::UNIT_SIGHT
                    && los_clear(e.pos, base.pos)
                    && los_clear(base.pos, e.pos)
            })
        })
    }

    /// Bounded Peace-score continuation premium on Normal when `other` is an imminent public leader
    /// 1 VP short of victory (`s.vp + 1 >= s.target`, pre-Hold) and no living third party holds a
    /// `VictoryHold`. Gold-independent and monotone in `peace_terms` so actively fighting empires
    /// do not grant free Peace to a 9-VP leader while substantial tribute still clears.
    /// Exempts unreachable/inactive fronts, survival emergencies (`collapsing`, `city_falling_to`,
    /// `severe_war_reversal`, `endangered_by`), our own active `VictoryHold`, and third-party Holds.
    pub(crate) fn pre_hold_peace_premium(&self, other: TeamId) -> i32 {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return 0;
        }
        let v = self.view();
        if other == v.team || !v.teams_at_war(v.team, other) {
            return 0;
        }
        let imminent_pre_hold = v.standings.iter().any(|s| {
            s.team == other
                && s.target > 0
                && s.victory_hold.is_none()
                && s.vp.saturating_add(1) >= s.target
                && v.players.iter().any(|p| p.team == other && p.alive)
        });
        if !imminent_pre_hold
            || crate::hold::holds(v)
                .iter()
                .any(|h| h.team != v.team && h.team != other)
            || crate::hold::own_hold(v).is_some()
            || self.collapsing()
            || self.city_falling_to(other)
            || self.severe_war_reversal(other)
            || self.endangered_by(other)
            || !self.has_active_war_front(other)
        {
            return 0;
        }
        -PRE_HOLD_PEACE_PREMIUM
    }

    /// Public city counts plus a recent declared war identify a locally expanding
    /// aggressor before VP alone reaches the global coalition threshold. This is
    /// an inference of conquest risk, not knowledge of fogged captures or armies.
    pub(crate) fn containment_target(&self) -> Option<TeamId> {
        if !self.normal_defense() {
            return None;
        }
        // The threat model (captures, eliminations, wars, armies at our border, momentum)
        // names a conqueror long before VP or the city-count rule below would.
        if let Some(team) = self.top_threat_team() {
            return Some(team);
        }
        let v = self.view();
        let own_members = v.players.iter().filter(|p| p.team == v.team).count().max(1) as u32;
        let own_cities: u32 = v
            .players
            .iter()
            .filter(|p| p.team == v.team)
            .map(|p| p.cities)
            .sum();
        v.standings
            .iter()
            .filter_map(|s| {
                if s.team == v.team || !v.players.iter().any(|p| p.team == s.team && p.alive) {
                    return None;
                }
                let members = v.players.iter().filter(|p| p.team == s.team).count().max(1) as u32;
                let cities: u32 = v
                    .players
                    .iter()
                    .filter(|p| p.team == s.team)
                    .map(|p| p.cities)
                    .sum();
                if cities < 5 * members
                    || cities * own_members < (own_cities + 2 * own_members) * members
                {
                    return None;
                }
                if !v.diplomacy.relations.iter().any(|r| {
                    r.state == RelationState::War
                        && r.declarers.contains(&s.team)
                        && v.turn.saturating_sub(r.effective_turn) <= 80
                }) {
                    return None;
                }
                let distance = v
                    .cities
                    .iter()
                    .filter(|c| v.team_of(c.owner) == s.team)
                    .flat_map(|c| {
                        self.ctx
                            .own_cities
                            .iter()
                            .map(move |home| home.pos.distance(c.pos))
                    })
                    .min()?;
                (distance <= 12).then_some((
                    std::cmp::Reverse(cities * 100 / members),
                    std::cmp::Reverse(progress(v, s.team)),
                    distance,
                    s.team,
                ))
            })
            .min()
            .map(|(_, _, _, team)| team)
    }

    pub(crate) fn diplomatic_target(&self) -> Option<TeamId> {
        let public = coalition_target(self.view());
        if public.is_some_and(|team| progress(self.view(), team) >= 80) {
            public
        } else {
            self.containment_target().or(public)
        }
    }

    /// Normal: the leader both we and `other` are at war with, as
    /// its victory progress (100 for a team counting down to victory). A leader is a team
    /// counting down, our diplomatic target, or the strict public VP leader at half its target
    /// or more. Playtest 8.4: two AIs at war with the same 6-VP leader refused each other an
    /// Alliance eight times on the 20-turn treasury test and allied 49 turns later.
    pub(crate) fn shared_leader_war(&self, other: TeamId) -> Option<u32> {
        if self.difficulty != legatum_core::AiDifficulty::Normal {
            return None;
        }
        let v = self.view();
        let alive = |team: TeamId| v.players.iter().any(|p| p.team == team && p.alive);
        let target = self.diplomatic_target();
        v.standings
            .iter()
            .filter(|s| {
                s.team != v.team
                    && s.team != other
                    && alive(s.team)
                    && v.teams_at_war(v.team, s.team)
                    && v.teams_at_war(other, s.team)
            })
            .filter_map(|s| {
                if crate::hold::rival_hold_of(v, s.team).is_some() {
                    return Some(100);
                }
                let leads = v
                    .standings
                    .iter()
                    .all(|o| o.team == s.team || !alive(o.team) || o.vp < s.vp);
                let p = progress(v, s.team);
                (target == Some(s.team) || (leads && p >= 50)).then_some(p)
            })
            .max()
    }

    /// Whether an Alliance with `with` whose original `coalition_target` (`old`) has lapsed
    /// should roll over onto a new living third-party threat `s` instead of auto-dissolving.
    fn coalition_rollover_available(
        &self,
        with: TeamId,
        old: TeamId,
        target: Option<TeamId>,
    ) -> bool {
        let v = self.view();
        let alive = |team: TeamId| v.players.iter().any(|p| p.team == team && p.alive);
        if target == Some(v.team)
            || target == Some(with)
            || v.diplomacy.pact.as_ref().is_some_and(|p| p.target == with)
        {
            return false;
        }
        let public_coalition = coalition_target(v);
        let top_threat = self.top_threat_team();
        let pact_target = v.diplomacy.pact.as_ref().map(|p| p.target);
        let max_living_pressure = v
            .standings
            .iter()
            .filter(|st| alive(st.team))
            .map(|st| coalition_pressure(v, st.team))
            .max()
            .unwrap_or(0);
        v.standings.iter().any(|st| {
            let s = st.team;
            if s == v.team || s == with || s == old || !alive(s) {
                return false;
            }
            let is_threat = target == Some(s)
                || public_coalition == Some(s)
                || top_threat == Some(s)
                || pact_target == Some(s)
                || crate::hold::rival_hold_of(v, s).is_some()
                || (coalition_pressure(v, s) >= 60
                    && coalition_pressure(v, s) == max_living_pressure);
            if !is_threat {
                return false;
            }
            let allied_to_s = v.diplomacy.relations.iter().any(|r| {
                r.state == RelationState::Alliance && (r.between(v.team, s) || r.between(with, s))
            });
            if allied_to_s {
                return false;
            }
            if v.teams_at_war(v.team, s) && v.teams_at_war(with, s) {
                return true;
            }
            // Require concrete opposition or reach from each side: already fighting `s`, OR
            // an actual reachable path for us (`reachable_war_target`) and positive helper reach
            // for our partner (`helper_reach_percent > 0`). Mere contact or army strength without
            // reach must never preserve an idle Alliance.
            let we_can_oppose = v.teams_at_war(v.team, s) || self.reachable_war_target(s);
            let partner_can_oppose =
                v.teams_at_war(with, s) || self.helper_reach_percent(with, s) > 0;
            we_can_oppose && partner_can_oppose
        })
    }

    /// Whether the 5-turn post-Alliance-end hysteresis blocks offering, accepting, or quoting a
    /// new Alliance with `other`. Escapes immediately only when a living third party is actively
    /// on a Victory Hold and `other` is fighting or opposing that holder.
    pub(crate) fn alliance_exit_hysteresis_blocks(&self, other: TeamId) -> bool {
        let v = self.view();
        if !recently_exited_alliance(v, other) {
            return false;
        }
        let hold_emergency = v.standings.iter().any(|s| {
            let holder = s.team;
            if holder == v.team
                || holder == other
                || crate::hold::rival_hold_of(v, holder).is_none()
            {
                return false;
            }
            let other_allied_to_holder = v
                .diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::Alliance && r.between(other, holder));
            if other_allied_to_holder {
                return false;
            }
            v.teams_at_war(other, holder)
                || v.diplomacy
                    .pact
                    .as_ref()
                    .is_some_and(|p| p.target == holder && p.members.contains(&other))
        });
        !hold_emergency
    }

    /// Whether our team is currently the public coalition leader, active `pact.target`, at or
    /// above the near-victory Alliance exit threshold, or on a Victory Hold (Principle 6: a
    /// partner leaving us under these conditions is never penalized as a quick exit).
    fn we_are_public_leader_or_hold(&self) -> bool {
        let v = self.view();
        crate::hold::own_hold(v).is_some()
            || v.diplomacy
                .pact
                .as_ref()
                .is_some_and(|p| p.target == v.team)
            || coalition_target(v) == Some(v.team)
            || progress(v, v.team) >= (self.decisions.ally_progress_limit as u32)
    }

    /// Reconcile bilateral Alliance memory once at the start of planning (before `choose_plan`) so
    /// both live replies and `suggest_deal_gold` quotes see the exact same quick-exit incidents.
    /// Guarded by `last_seen_turn`: same-turn replans are no-ops, and multi-turn gaps or older
    /// saves (`None`) reset the baseline without recording false incidents.
    pub(crate) fn reconcile_alliance_memory(&mut self) {
        let v = self.view();
        if v.diplomacy.legacy {
            return;
        }
        let turn = v.turn;
        let prev_turn = self.campaigns.plan.last_seen_turn;
        if prev_turn == Some(turn) {
            return;
        }

        // Always prune expired incidents before evaluating or saving the new baseline.
        self.campaigns
            .plan
            .quick_alliance_exits
            .retain(|_, incidents| {
                incidents.retain(|&(exit_turn, weight_pct)| {
                    weight_pct > 0 && turn.saturating_sub(exit_turn) < QUICK_EXIT_DECAY_END
                });
                !incidents.is_empty()
            });

        let consecutive = prev_turn.is_some_and(|prev| prev.saturating_add(1) == turn);
        if consecutive && !self.campaigns.plan.prev_allies.is_empty() {
            let multi_player_team = v
                .players
                .iter()
                .filter(|p| p.team == v.team && p.alive)
                .count()
                > 1;
            let side_went_to_war = self.campaigns.plan.prev_side.iter().any(|&a| {
                self.campaigns
                    .plan
                    .prev_side
                    .iter()
                    .any(|&b| a < b && v.teams_at_war(a, b))
            });
            let we_were_leader =
                self.campaigns.plan.prev_was_leader || self.we_are_public_leader_or_hold();

            if !multi_player_team && !side_went_to_war && !we_were_leader {
                let mut recorded = Vec::new();
                for (&other, &started_turn) in &self.campaigns.plan.prev_allies {
                    if !v.players.iter().any(|p| p.team == other && p.alive) {
                        continue;
                    }
                    let now_peace = v
                        .diplomacy
                        .relations
                        .iter()
                        .any(|r| r.between(v.team, other) && r.state == RelationState::Peace);
                    if !now_peace {
                        continue;
                    }
                    if self.campaigns.plan.self_broke_allies.contains(&other) {
                        continue;
                    }
                    let cur_cities: usize = v
                        .players
                        .iter()
                        .filter(|p| p.team == other && p.alive)
                        .map(|p| p.cities as usize)
                        .sum();
                    if self
                        .campaigns
                        .plan
                        .prev_city_counts
                        .get(&other)
                        .is_some_and(|&prev| cur_cities < prev)
                    {
                        continue;
                    }
                    let duration = turn.saturating_sub(started_turn);
                    let weight_pct = quick_exit_duration_weight_pct(duration);
                    if weight_pct > 0 {
                        recorded.push((other, weight_pct));
                    }
                }
                for (other, weight_pct) in recorded {
                    self.campaigns
                        .plan
                        .quick_alliance_exits
                        .entry(other)
                        .or_default()
                        .push((turn, weight_pct));
                }
            }
        }

        // Refresh baseline snapshot for next turn's reconciliation.
        self.campaigns.plan.self_broke_allies.clear();
        self.campaigns.plan.prev_allies = v
            .diplomacy
            .relations
            .iter()
            .filter(|r| r.state == RelationState::Alliance && (r.a == v.team || r.b == v.team))
            .filter_map(|r| {
                let other = if r.a == v.team { r.b } else { r.a };
                let started = r.security.as_ref()?.started_turn;
                Some((other, started))
            })
            .collect();
        self.campaigns.plan.prev_side = v.diplomacy.side(v.team).into_iter().collect();
        let mut city_counts = std::collections::BTreeMap::new();
        for p in v.players.iter().filter(|p| p.alive && !p.id.is_barbarian()) {
            *city_counts.entry(p.team).or_insert(0usize) += p.cities as usize;
        }
        self.campaigns.plan.prev_city_counts = city_counts;
        self.campaigns.plan.prev_was_leader = self.we_are_public_leader_or_hold();
        self.campaigns.plan.last_seen_turn = Some(turn);
    }

    /// Record direct allies to which we issued `BreakTreaty(Security)` this turn so the next
    /// turn's `reconcile_alliance_memory` does not attribute our own exit to the partner.
    pub(crate) fn note_self_broke_allies(&mut self, orders: &[Order]) {
        let broke = &mut self.campaigns.plan.self_broke_allies;
        broke.clear();
        for o in orders {
            if let Order::BreakTreaty {
                with,
                agreement: legatum_core::diplomacy::Agreement::Security,
            } = *o
            {
                broke.insert(with);
            }
        }
    }

    /// Always waive the quick-exit penalty when uniting against a living third-party Victory Hold
    /// holder, or against a living third-party `pact.target` while `other` is fighting it
    /// (Principles 5 & 6).
    fn quick_exit_penalty_waived(&self, other: TeamId) -> bool {
        let v = self.view();
        let alive = |team: TeamId| v.players.iter().any(|p| p.team == team && p.alive);
        let allied = |a: TeamId, b: TeamId| {
            v.diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::Alliance && r.between(a, b))
        };
        let third_hold = v.standings.iter().any(|s| {
            let holder = s.team;
            holder != v.team
                && holder != other
                && alive(holder)
                && crate::hold::rival_hold_of(v, holder).is_some()
                && !allied(v.team, holder)
                && !allied(other, holder)
        });
        if third_hold {
            return true;
        }
        v.diplomacy.pact.as_ref().is_some_and(|p| {
            p.target != v.team
                && p.target != other
                && alive(p.target)
                && !allied(v.team, p.target)
                && !allied(other, p.target)
                && v.teams_at_war(other, p.target)
        })
    }

    /// Bounded score penalty (`-90..=0`) when `other` recently left an Alliance with us soon
    /// after signing it. Waived when uniting against a living third Victory Hold holder or a
    /// `pact.target` that `other` is fighting.
    pub(crate) fn quick_alliance_exit_penalty(&self, other: TeamId) -> i32 {
        let Some(incidents) = self.campaigns.plan.quick_alliance_exits.get(&other) else {
            return 0;
        };
        if incidents.is_empty() || self.quick_exit_penalty_waived(other) {
            return 0;
        }
        let turn = self.view().turn;
        let total: i32 = incidents
            .iter()
            .map(|&(exit_turn, weight_pct)| {
                let age = turn.saturating_sub(exit_turn);
                let decay_pct = quick_exit_decay_weight_pct(age);
                QUICK_EXIT_BASE_PENALTY * i32::from(weight_pct) * decay_pct / 10_000
            })
            .sum();
        -total.min(QUICK_EXIT_MAX_PENALTY)
    }

    pub(crate) fn diplomatic_action_legal(&self, order: &Order) -> bool {
        if matches!(order, Order::ProposeTreaty { to, .. } if would_counter(self.view(), *to)) {
            return false;
        }
        self.view()
            .diplomacy
            .actions
            .iter()
            .find(|a| legatum_core::diplomacy::same_action(&a.order, order))
            .is_some_and(|a| a.blocked_reason.is_none())
    }

    pub(crate) fn response_base_score_with_veto(
        &self,
        other: TeamId,
        kind: TreatyKind,
        order: &Order,
        budget: &TreatyBudget,
        oath_target: Option<TeamId>,
    ) -> Result<i32, crate::deals::TreatyVeto> {
        self.response_base_score(other, kind, order, budget, oath_target, None)
    }

    /// Normal Alliance vetoes shared by `treaty_score_with_veto` and Sparta's Iron Guard
    /// expedition shortcut, preserving public refusal precedence (`BrokenPact`, `NearVictory`)
    /// ahead of the private 5-turn post-Alliance-end hysteresis veto.
    fn alliance_hard_veto(&self, other: TeamId) -> Result<(), crate::deals::TreatyVeto> {
        use crate::deals::{DealRefusalReason, TreatyVeto};
        let v = self.view();
        if betrayed(v, other, v.team) {
            return Err(TreatyVeto::Public(DealRefusalReason::BrokenPact));
        }
        let shared_leader = self.shared_leader_war(other);
        let near_winner = progress(v, other) >= (self.decisions.ally_offer_progress as u32)
            && shared_leader.is_none_or(|lead| {
                lead < progress(v, other) + 10
                    || progress(v, other) >= (self.decisions.ally_progress_limit as u32)
            });
        if near_winner {
            return Err(TreatyVeto::Public(DealRefusalReason::NearVictory));
        }
        if self.alliance_exit_hysteresis_blocks(other) {
            return Err(TreatyVeto::Private);
        }
        Ok(())
    }

    pub(crate) fn response_base_score(
        &self,
        other: TeamId,
        kind: TreatyKind,
        order: &Order,
        budget: &TreatyBudget,
        oath_target: Option<TeamId>,
        explanation: Option<&mut AllianceExplanation>,
    ) -> Result<i32, crate::deals::TreatyVeto> {
        if kind == TreatyKind::Peace && self.coalition_pact_or_hold_refuses_peace(other) {
            return Err(crate::deals::TreatyVeto::Private);
        }
        let base = if (oath_target == Some(other) && kind == TreatyKind::Alliance)
            || (kind == TreatyKind::Peace && !self.peace_decision(other, Some(order)).0)
        {
            if kind == TreatyKind::Alliance {
                self.alliance_hard_veto(other)?;
            }
            let score = -100;
            if let Some(details) = explanation {
                details
                    .terms
                    .push(("The Iron Guard needs this border", score));
            }
            Ok(score)
        } else {
            self.treaty_score_with_veto(other, kind, order, budget, explanation)
        };
        if kind == TreatyKind::Peace {
            self.cap_recruiter_peace(other, base)
        } else {
            base
        }
    }

    /// When an incoming offer is answered among the others: the best treaty first.
    fn incoming_rank(&self, p: &PeaceProposal, open: &TreatyBudget) -> IncomingRank {
        let other = self.view().diplomacy.counterparty(p, self.view().team);
        let accept = Order::RespondToProposal {
            proposal: p.id,
            accept: true,
            explanation: None,
        };
        let first = self.treaty_score(other, p.kind, &accept, open);
        (std::cmp::Reverse(first.unwrap_or(i32::MIN)), p.id)
    }

    /// Answer the offers that come before `p`, to ask about `p` with what those leave. Its own answer
    /// would set its payment aside twice.
    pub(crate) fn answer_incoming_before(&mut self, p: &PeaceProposal) {
        let rank = self.incoming_rank(p, &TreatyBudget::of(self.view()));
        self.prepare_and_answer_incoming(Some(rank), None);
    }

    /// Prepare and answer incoming proposals in priority order, reserving Gold and updating the
    /// Alliance count after each earlier accepted offer. When `stop_before` is set, stops before a
    /// hypothetical incoming proposal's `(Reverse(first_score), id)` sort key so `suggest_deal_gold`
    /// quotes against the exact `TreatyBudget` and `gold_left` left by earlier acceptances.
    /// When `skip_team` is set (e.g., a coalition target whose automatic `pact::launch` war
    /// declaration must not be hijacked by a response order), proposals from `skip_team` are left
    /// unanswered.
    pub(crate) fn prepare_and_answer_incoming(
        &mut self,
        stop_before: Option<IncomingRank>,
        skip_team: Option<TeamId>,
    ) -> (TreatyBudget, Vec<Order>, BTreeSet<TeamId>) {
        let v = self.view();
        let oath_target = self.sparta_expedition_target();
        let deals = v.diplomacy.deals;
        if deals {
            // Deals (rules 61): Gold our open offers may still pay is not spent this turn.
            self.hold_offer_gold();
        }
        // Answer the most valuable treaty offers first, accounting for the
        // treaty count earlier acceptances leave (no cap; just the sum).
        let mut budget = TreatyBudget::of(v);
        let open = budget;
        let mut incoming: Vec<_> = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| {
                p.needs.contains(&v.team) && skip_team != Some(v.diplomacy.counterparty(p, v.team))
            })
            .map(|p| {
                let (first, id) = self.incoming_rank(p, &open);
                (first, id, p)
            })
            .collect();
        incoming.sort_by_key(|(first, id, _)| (*first, *id));

        let mut handled = BTreeSet::new();
        let mut decisions = Vec::new();
        for (first, id, p) in incoming {
            if stop_before.is_some_and(|bound| (first, id) >= bound) {
                break;
            }
            let other = v.diplomacy.counterparty(p, v.team);
            let accept = Order::RespondToProposal {
                proposal: p.id,
                accept: true,
                explanation: None,
            };
            let mut explanation =
                (p.kind == TreatyKind::Alliance).then(AllianceExplanation::default);
            let base = self.response_base_score(
                other,
                p.kind,
                &accept,
                &budget,
                oath_target,
                explanation.as_mut(),
            );
            // Deals (rules 61): count the offer's Gold (`deals.rs`), preserving `TreatyVeto`
            // so upfront lump-sum Gold can rescue `NeedsUpkeepFunding` on the shared path.
            let score = if deals {
                self.deal_response_score_with_veto(p, other, base)
            } else {
                base.ok()
            };
            // Limited wars: a Peace that settles cities is judged by its cities.
            let agreed = self
                .settlement_answer(p, other)
                .unwrap_or_else(|| score.is_some_and(|s| s >= 0));
            let signs = agreed && self.diplomatic_action_legal(&accept);
            if signs && p.kind == TreatyKind::Peace {
                self.note_signed(p, other);
            }
            if !agreed
                && p.settlement.is_some()
                && let Some(counter) = self.counter_payment(p, other)
            {
                if let Order::ProposeSettlement {
                    cities, concession, ..
                } = &counter
                {
                    self.note_offered(other, cities, *concession, false);
                    self.commit_payment(*concession);
                }
                decisions.push(counter);
                handled.insert(other);
                continue;
            }
            if (p.settlement.is_some() && !self.answers(p))
                || (!agreed && self.settlement_left_open(p, other))
            {
                handled.insert(other);
                continue;
            }
            let order = Order::RespondToProposal {
                proposal: p.id,
                accept: signs,
                explanation: explanation
                    .map(|details| self.explain_response(p, other, base, score, &accept, details)),
            };
            if self.diplomatic_action_legal(&order) {
                if matches!(order, Order::RespondToProposal { accept: true, .. })
                    && p.kind == TreatyKind::Alliance
                {
                    budget.commit();
                }
                // Gold, GPT, and materials we agreed to pay are not spent or re-committed this turn.
                if matches!(order, Order::RespondToProposal { accept: true, .. }) {
                    let pays_us = if p.from == other { p.gold } else { -p.gold };
                    self.gold_left -= (-pays_us).max(0);
                    self.commit_payment(p.settlement.as_ref().and_then(|s| s.concession));
                    let gpt_pays_us = if p.from == other {
                        p.gold_per_turn
                    } else {
                        -p.gold_per_turn
                    };
                    self.gpt_committed += (-gpt_pays_us).max(0);
                    let grain = if p.from == other {
                        p.food_per_turn
                    } else {
                        -p.food_per_turn
                    };
                    self.food_sold += (-grain).max(0);
                    self.food_bought += grain.max(0);
                    for term in &p.resources {
                        let signed_for_us = if p.from == other {
                            term.amount
                        } else {
                            -term.amount
                        };
                        if signed_for_us < 0 {
                            *self.resource_committed.entry(term.resource).or_insert(0) +=
                                -signed_for_us;
                        } else if signed_for_us > 0 {
                            *self
                                .resource_bought_committed
                                .entry(term.resource)
                                .or_insert(0) += signed_for_us;
                        }
                    }
                }
                decisions.push(order);
                handled.insert(other);
            }
        }
        (budget, decisions, handled)
    }

    /// When we are a member of (or joining this turn) a coalition pact against `pact.target`
    /// that is launched, facing a Victory Hold, at launch strength, or already defending against
    /// `pact.target` (`LaunchReason::Attacked`), and we are not yet at War with `pact.target`
    /// with a legal `DeclareWar`, core's `pact::launch` skips our automatic `DeclareWar` if our
    /// own orders name `pact.target`. Return `Some(pact.target)` so `plan_diplomacy` skips and
    /// strips non-war orders naming `pact.target`.
    fn coalition_launch_target(&self, joining_target: Option<TeamId>) -> Option<TeamId> {
        let v = self.view();
        let pact = v.diplomacy.pact.as_ref()?;
        let in_or_joining = pact.members.contains(&v.team) || joining_target == Some(pact.target);
        if !in_or_joining
            || v.teams_at_war(v.team, pact.target)
            || !self.diplomatic_action_legal(&Order::DeclareWar {
                against: pact.target,
                breach: false,
            })
        {
            return None;
        }
        let attacked_launch = pact.members.iter().any(|&member| {
            v.diplomacy.relations.iter().any(|r| {
                r.between(member, pact.target)
                    && r.state == RelationState::War
                    && legatum_core::diplomacy::defender_in(r, member)
            })
        });
        let strength_launch = pact.members.contains(&v.team)
            && pact.members.len() >= 2
            && i64::from(pact.strength) * 100
                >= i64::from(pact.target_strength) * i64::from(pact.launch_percent);
        let hold_launch = crate::hold::rival_hold_of(v, pact.target).is_some();
        (pact.launched.is_some() || hold_launch || strength_launch || attacked_launch)
            .then_some(pact.target)
    }

    /// Whether our own open Peace offer `p` should be taken back: its recipient is on a Hold, or is
    /// one VP from winning and the ordinary judgement no longer wants this Peace. An endangered
    /// empire still wants it, and must be able to get it signed. Below a Hold, terms that settle
    /// cities stand: they are judged by their cities. Never while a city of ours is about to fall,
    /// and never a teammate's offer.
    pub(crate) fn regrets_peace_offer(&self, p: &legatum_core::diplomacy::PeaceProposal) -> bool {
        let v = self.view();
        if p.kind != TreatyKind::Peace || p.from != v.team || p.proposer != v.me {
            return false;
        }
        let holds = crate::hold::rival_hold_of(v, p.to).is_some();
        let settles_cities = (p.settlement.as_ref()).is_some_and(|s| !s.claims.is_empty());
        (holds || (self.one_vp_from_winning(p.to) && !settles_cities && !self.wants_peace(p.to)))
            && !self.team_collapsing()
    }

    /// Whether the War with `enemy` should make way for a more urgent one: a third empire is on a
    /// Hold or one VP from winning, and ending this War helps against a leader (`settle_pull`,
    /// which leaves out the leader's allies and commitments of ours).
    pub(crate) fn side_war_can_end(&self, enemy: TeamId) -> bool {
        let v = self.view();
        v.standings.iter().any(|s| {
            s.team != enemy
                && s.team != v.team
                && (crate::hold::rival_hold_of(v, s.team).is_some()
                    || self.one_vp_from_winning(s.team))
        }) && self.settle_pull(enemy).is_some()
    }

    pub fn plan_diplomacy(&mut self) {
        let v = self.view();
        if v.diplomacy.legacy {
            return;
        }
        let alive = |team| v.players.iter().any(|p| p.team == team && p.alive);
        let wars: Vec<_> = v
            .standings
            .iter()
            .filter(|s| alive(s.team) && v.teams_at_war(v.team, s.team))
            .map(|s| s.team)
            .collect();
        let target = self.diplomatic_target();
        let oath_target = self.sparta_expedition_target();
        let deals = v.diplomacy.deals;
        let pledge = self.coalition_pledge();
        let joining_target = match pledge {
            Some(Order::Coalition {
                against,
                join: true,
            }) => Some(against),
            _ => None,
        };
        let coalition_clear_target = self.coalition_launch_target(joining_target);
        let (budget, mut decisions, mut handled) =
            self.prepare_and_answer_incoming(None, coalition_clear_target);
        let legal = |order: &Order| self.diplomatic_action_legal(order);
        // An ally's war is a call we may decline: join what is worth fighting, stay allied
        // and at Peace with the rest. On Normal, require actual ground or air strike reach so we
        // never accept an offensive call into a 20–40t zero-damage paper war.
        for call in &v.diplomacy.calls {
            // Each call has its own slot, even if we already answered this ally.
            let join = Order::RespondToProposal {
                proposal: call.id,
                accept: true,
                explanation: None,
            };
            let can_reach = self.difficulty != legatum_core::AiDifficulty::Normal
                || self.can_strike_war_target(call.target);
            let call_betrayal_cost = if v
                .diplomacy
                .actions
                .iter()
                .any(|a| legatum_core::diplomacy::same_action(&a.order, &join) && a.betrayal)
                && betrayal_reputation_exposed(v, call.target)
            {
                THIRD_PARTY_BETRAYAL_PENALTY
            } else {
                0
            };
            let base_accept =
                legal(&join) && can_reach && self.call_value(call.target) - call_betrayal_cost >= 0;
            let accept = base_accept
                && (self.difficulty != legatum_core::AiDifficulty::Normal
                    || self.call_readiness_check(call.target, Some(call.ally))
                        != CallReadiness::Unreachable);
            let order = Order::RespondToProposal {
                proposal: call.id,
                accept,
                explanation: None,
            };
            if legal(&order) {
                decisions.push(order);
            }
        }
        // Enemies that an Alliance we just accepted this turn will pull or call our new ally into:
        // do not propose Peace to them on the same turn boundary outside survival/Hold escapes.
        let accepted_alliance_call_enemies: BTreeSet<TeamId> = if self.difficulty
            == legatum_core::AiDifficulty::Normal
        {
            v.diplomacy
                .proposals
                .iter()
                .filter(|p| p.kind == TreatyKind::Alliance)
                .filter(|p| {
                    decisions.iter().any(|o| {
                        matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == p.id)
                    })
                })
                .flat_map(|p| {
                    let accept = Order::RespondToProposal {
                        proposal: p.id,
                        accept: true,
                        explanation: None,
                    };
                    v.diplomacy
                        .actions
                        .iter()
                        .find(|a| legatum_core::diplomacy::same_action(&a.order, &accept))
                        .into_iter()
                        .flat_map(|a| a.new_wars.iter().chain(&a.calls))
                        .filter(|w| w.team != v.team && v.teams_at_war(v.team, w.enemy))
                        .map(|w| w.enemy)
                })
                .collect()
        } else {
            BTreeSet::new()
        };
        // Peace we sign this turn: an Alliance offer to a team still at War with one of these
        // would carry us straight back into that guaranteed Peace, so the offer could never be
        // accepted (the core withdraws it at the boundary). Don't make it.
        let peace_now: BTreeSet<TeamId> = v
            .diplomacy
            .proposals
            .iter()
            .filter(|p| p.kind == TreatyKind::Peace)
            .filter(|p| {
                decisions.iter().any(|o| {
                    matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == p.id)
                })
            })
            .map(|p| v.diplomacy.counterparty(p, v.team))
            .collect();
        // An offer from last turn can still be signed after its recipient came within reach of
        // winning. The core takes withdrawals before acceptances.
        for p in &v.diplomacy.proposals {
            let order = Order::WithdrawProposal { proposal: p.id };
            if self.regrets_peace_offer(p) && legal(&order) {
                decisions.push(order);
                handled.insert(p.to);
            }
        }
        for &enemy in &wars {
            if handled.contains(&enemy) && !self.can_impose(enemy) {
                continue;
            }
            if let Some(order) = self.settlement_offer(enemy) {
                if let Order::ProposeSettlement {
                    cities,
                    impose,
                    concession,
                    ..
                } = &order
                {
                    self.note_offered(enemy, cities, *concession, *impose);
                    self.commit_payment(*concession);
                }
                decisions.push(order);
                handled.insert(enemy);
            } else if v.cities.iter().any(|c| {
                c.occupied_from.is_some_and(|legal| {
                    [(v.team, enemy), (enemy, v.team)]
                        .contains(&(v.team_of(c.owner), v.team_of(legal)))
                })
            }) {
                // An ordinary Peace would give every city back.
                handled.insert(enemy);
            }
        }
        let mut offers = Vec::new();
        let mut declarations = Vec::new();
        // Offers we only declined: a declaration may take their place this turn.
        let declined: BTreeSet<TeamId> = {
            let treaty_reply = |o: &Order| match o {
                Order::RespondToProposal {
                    proposal, accept, ..
                } => v
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|p| p.id == *proposal)
                    .map(|p| (v.diplomacy.counterparty(p, v.team), *accept)),
                _ => None,
            };
            let accepted: BTreeSet<TeamId> = decisions
                .iter()
                .filter_map(treaty_reply)
                .filter(|(_, accept)| *accept)
                .map(|(team, _)| team)
                .collect();
            decisions
                .iter()
                .filter_map(treaty_reply)
                .filter(|(team, accept)| !accept && !accepted.contains(team))
                .map(|(team, _)| team)
                .collect()
        };
        // Asymmetric-sight collapsing recruiter escape (live AI turn ONLY, never `suggest_deal_gold`):
        // When `cap_recruiter_peace` keeps an incoming ordinary Peace reply Pillar-5-safe (`Decline`)
        // because the proposer cannot see our damaged city through asymmetric terrain, allow our own
        // autonomous emergency Peace counter-offer (`core/diplomacy.rs:1300`: countering their open
        // offer replaces it cleanly) and strip the declined incoming reply if the counter-offer wins.
        let mut emergency_counter_teams = BTreeSet::new();
        if self.difficulty == legatum_core::AiDifficulty::Normal {
            for &enemy in &wars {
                let only_declined_ordinary_peace = declined.contains(&enemy)
                    && !decisions
                        .iter()
                        .any(|o| matches!(o, Order::ProposeSettlement { to, .. } if *to == enemy))
                    && decisions.iter().any(|o| {
                        matches!(o, Order::RespondToProposal { proposal, accept: false, .. }
                        if v.diplomacy.proposals.iter().any(|p| {
                            p.id == *proposal
                                && p.kind == TreatyKind::Peace
                                && p.settlement.as_ref().is_none_or(|s| s.claims.is_empty())
                                && v.diplomacy.counterparty(p, v.team) == enemy
                        }))
                    })
                    && !v.cities.iter().any(|c| {
                        c.occupied_from.is_some_and(|legal| {
                            [(v.team, enemy), (enemy, v.team)]
                                .contains(&(v.team_of(c.owner), v.team_of(legal)))
                        })
                    })
                    && !v
                        .diplomacy
                        .proposals
                        .iter()
                        .any(|p| p.from == v.team && p.to == enemy);
                if only_declined_ordinary_peace
                    && let Some(recruit) = recent_recruit_in(v, enemy)
                    && self.outgoing_caller_emergency(enemy, recruit)
                {
                    emergency_counter_teams.insert(enemy);
                }
            }
        }
        // Deals (rules 61): Open Borders partners that have become a threat.
        let closing = self.borders_to_close();
        for a in &v.diplomacy.actions {
            if a.blocked_reason.is_some() {
                continue;
            }
            match a.order {
                // Leave an Alliance only when it is free (outside its protected window): a
                // partner nearing victory, a growing aggressor, an Alliance whose coalition
                // reason has lapsed, or one we can no longer afford.
                Order::BreakTreaty {
                    with,
                    agreement: legatum_core::diplomacy::Agreement::Security,
                } if !handled.contains(&with)
                    && coalition_clear_target != Some(with)
                    && a.cost == 0
                    && (progress(v, with) >= (self.decisions.ally_progress_limit as u32)
                        || v.economy.bankruptcy.is_some()
                        || self.containment_target() == Some(with)
                        || oath_target == Some(with)
                        || (!self.endangered() && self.alliance_war_opportunity(with))
                        || v.diplomacy.relations.iter().any(|r| {
                            r.between(v.team, with)
                                && r.state == RelationState::Alliance
                                && r.security.as_ref().is_some_and(|t| {
                                    t.coalition_target.is_some_and(|old| {
                                        target == Some(v.team)
                                            || target == Some(with)
                                            || ((!alive(old)
                                                // A conqueror or active pact target is still a
                                                // reason to stand together when its VP dips.
                                                || (coalition_pressure(v, old) < 60
                                                    && self.top_threat_team() != Some(old)
                                                    && v.diplomacy
                                                        .pact
                                                        .as_ref()
                                                        .is_none_or(|p| p.target != old))
                                                || v.standings.iter().any(|s| {
                                                    s.team != old
                                                        && alive(s.team)
                                                        && coalition_pressure(v, s.team)
                                                            > coalition_pressure(v, old)
                                                }))
                                                && !self.coalition_rollover_available(
                                                    with, old, target,
                                                ))
                                    })
                                })
                        }))
                    && !self.protect_joint_defense(with) =>
                {
                    decisions.push(a.order.clone());
                    handled.insert(with);
                }
                Order::BreakTreaty {
                    with,
                    agreement: legatum_core::diplomacy::Agreement::OpenBorders,
                } if !handled.contains(&with)
                    && coalition_clear_target != Some(with)
                    && closing.contains(&with) =>
                {
                    decisions.push(a.order.clone());
                    handled.insert(with);
                }
                Order::ProposeTreaty { to, kind, .. }
                    if (!handled.contains(&to)
                        || (kind == TreatyKind::Peace
                            && emergency_counter_teams.contains(&to)))
                        && coalition_clear_target != Some(to) =>
                {
                    let is_emergency_counter =
                        kind == TreatyKind::Peace && emergency_counter_teams.contains(&to);
                    if oath_target == Some(to) && kind == TreatyKind::Alliance {
                        continue;
                    }
                    if kind == TreatyKind::Alliance
                        && (peace_now.iter().any(|&enemy| v.teams_at_war(to, enemy))
                            || self.trap_alliance_offer(a, to, &peace_now, &budget))
                    {
                        continue;
                    }
                    if kind == TreatyKind::Peace
                        && accepted_alliance_call_enemies.contains(&to)
                        && !self.caller_commitment_exempt(to, coalition_disengage(v, to))
                    {
                        continue;
                    }
                    if kind == TreatyKind::Peace
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                        && ((recent_recruit_in(v, to)
                            .is_some_and(|recruit| !self.recruiter_peace_cap_waived(to, recruit))
                            && !self.team_collapsing()
                            && !self.city_falling_to(to)
                            && !self.rome_walled_peace(to)
                            && !self.rome_walled_no_siege_peace(to))
                            || pending_outgoing_call_ally(v, to)
                                .is_some_and(|ally| !self.outgoing_caller_emergency(to, ally)))
                    {
                        continue;
                    }
                    if kind == TreatyKind::Trade
                        || (kind == TreatyKind::Alliance && !alliance_acquainted(v))
                        || (!is_emergency_counter && !offer_slot_open(v, to))
                    {
                        continue;
                    }
                    if !is_emergency_counter && recently_refused(v, to, kind) {
                        continue;
                    }
                    if kind == TreatyKind::Peace && !self.wants_peace(to) {
                        continue;
                    }
                    if kind == TreatyKind::OpenBorders && self.open_borders_offer_throttled(to) {
                        continue;
                    }
                    if kind == TreatyKind::Alliance && self.alliance_offer_throttled(to) {
                        continue;
                    }
                    let score = self.treaty_score(to, kind, &a.order, &budget);
                    if let Some(score) = score.filter(|s| *s >= 0) {
                        if kind == TreatyKind::Alliance
                            && self.all_foreseeable_alliance_calls_fail(a, to)
                        {
                            continue;
                        }
                        // Deals (rules 61): a losing AI pays for its truce, a winning one asks.
                        let (gold, gold_per_turn) = if deals {
                            self.offer_terms(to, kind)
                        } else {
                            (0, 0)
                        };
                        // Of several possible partners, first ask the one we can pay.
                        let score = score + i32::from(kind == TreatyKind::OpenBorders && gold > 0);
                        let order = if gold == 0 && gold_per_turn == 0 {
                            a.order.clone()
                        } else {
                            Order::ProposeTreaty {
                                to,
                                kind,
                                gold,
                                gold_per_turn,
                                food_per_turn: 0,
                                resources: Vec::new(),
                            }
                        };
                        offers.push((std::cmp::Reverse(score), to, kind, order));
                    }
                }
                Order::DeclareWar { against, breach }
                    if !handled.contains(&against)
                        || (declined.contains(&against)
                            && (crate::hold::rival_hold_of(v, against).is_some()
                                || v.diplomacy
                                    .pact
                                    .as_ref()
                                    .is_some_and(|p| p.target == against))) =>
                {
                    if self.mission_peace() && crate::hold::rival_hold_of(v, against).is_none() {
                        continue;
                    }
                    // An open city can wall itself before a five-regiment field army
                    // finishes assembling. After a first capture, start this local
                    // follow-up while the army is already on its border.
                    if !breach
                        && !self.rival_hold_blocks_discretionary_side_war(against)
                        && v.cities.iter().any(|city| {
                            v.team_of(city.owner) == against
                                && (self.sparta_open_followup(city)
                                    || self.sparta_chain_target(city))
                        })
                        && !self.ctx.enemy_units.iter().any(|u| {
                            u.military
                                && u.kind != UnitKind::Scout
                                && self
                                    .ctx
                                    .own_cities
                                    .iter()
                                    .any(|home| home.pos.distance(u.pos) <= 5)
                        })
                        && !v.players.iter().any(|p| {
                            p.alive
                                && p.cities > 0
                                && p.team != v.team
                                && p.team != against
                                && v.teams_at_war(v.team, p.team)
                        })
                    {
                        declarations.push((
                            std::cmp::Reverse(true),
                            0,
                            std::cmp::Reverse(i32::MAX),
                            against,
                            a.order.clone(),
                        ));
                        continue;
                    }
                    // A goal-driven plan declares only the war it names, already priced
                    // against every alternative (`plan.rs`); legality was checked above.
                    if let Some(plan) = self.routed_plan() {
                        if plan.kind.war_target() == Some(against) && plan.breach == breach {
                            // Opening fire while the Sparta army is eight hexes away
                            // gives a defender time to complete Walls. A selected early
                            // expedition first stages at Peace, then declares when the
                            // same funded local forecast used by campaigns is ready.
                            if self.musters_campaigns()
                                && v.turn <= legatum_core::data::FIRST_THIRD_TURNS
                                && let crate::plan::PlanKind::Campaign { target, .. } = &plan.kind
                                && let Some(city) = v.cities.iter().find(|c| c.id == *target)
                                && !city.walls
                                && !self.sparta_open_followup(city)
                                && !self.campaign_outlook(city).is_some_and(|f| f.march == 0)
                            {
                                continue;
                            }
                            declarations.push((
                                std::cmp::Reverse(true),
                                0,
                                std::cmp::Reverse(i32::MAX),
                                against,
                                a.order.clone(),
                            ));
                        }
                        continue;
                    }
                    if self.rival_hold_blocks_discretionary_side_war(against) {
                        continue;
                    }
                    let coalition = target == Some(against) && against != v.team;
                    // A team counting down to victory: declare whenever our army can reach it.
                    let holder = crate::hold::rival_hold_of(v, against).is_some()
                        && self.reachable_war_target(against);
                    // The veteran objective starts one sustainable war; it does not
                    // open a second front on its own.
                    let expedition = !breach && wars.is_empty() && oath_target == Some(against);
                    // A local, forecast-profitable capture is already priced for retaliation.
                    // It need not satisfy the broader army ratio used for diffuse coalitions.
                    let opportunity = !breach && self.strike_against(against).is_some();
                    // Public victory containment can justify a second front under the
                    // ordinary legality, strength and affordability checks.
                    if !wars.is_empty() && (!coalition || wars.len() >= 2) && !holder {
                        continue;
                    }
                    let Some(relation) = v
                        .diplomacy
                        .relations
                        .iter()
                        .find(|r| r.between(v.team, against))
                    else {
                        continue;
                    };
                    // War on an ally is always a betrayal. It is reserved for an imminent
                    // public victory, never mere opportunism; otherwise leave the Alliance
                    // honourably first.
                    if breach
                        && (relation.state != RelationState::Alliance
                            || !coalition
                            || progress(v, against) < 90)
                    {
                        continue;
                    }
                    let theirs = self.war_side_strength(against, v.team, false);
                    let ratio = self.war_side_strength(v.team, against, true) * 100 / theirs.max(1);
                    if coalition {
                        let own_side = v.diplomacy.side(v.team);
                        let combined: i32 = self.war_side_strength(v.team, against, true)
                            + v.standings
                                .iter()
                                .filter(|s| {
                                    alive(s.team)
                                        && !own_side.contains(&s.team)
                                        && v.teams_at_war(s.team, against)
                                })
                                .map(|s| strength(v, s.team))
                                .sum::<i32>();
                        if combined * 100 < theirs * 80 && !opportunity && !holder {
                            continue;
                        }
                    }
                    let bounty = v
                        .cities
                        .iter()
                        .filter(|city| v.team_of(city.owner) == against)
                        .filter_map(|city| city.capture_bounty)
                        .max()
                        .unwrap_or(0);
                    let denial = v
                        .cities
                        .iter()
                        .filter(|city| v.team_of(city.owner) == against)
                        .map(|city| {
                            self.mission_denial_value(city)
                                + 100 * self.conquest_victory_value(city)
                                + self.greece_captive_tech_value(city)
                                + self.weakness_value(city)
                        })
                        .max()
                        .unwrap_or(0);
                    let hubs = self.opponents.map_or(0, |model| {
                        model
                            .rivals
                            .values()
                            .filter(|r| v.team_of(r.id) == against)
                            .flat_map(|r| &r.cities)
                            .map(|city| 15 * city.india_links as i32)
                            .max()
                            .unwrap_or(0)
                    });
                    let expansion = self.opponents.map_or(0, |model| {
                        model
                            .rivals
                            .values()
                            .filter(|r| v.team_of(r.id) == against)
                            .map(|r| r.public_city_count_change.max(0))
                            .sum::<i32>()
                    });
                    let score = self.knobs.aggression
                        + if coalition { 5 * expansion.min(3) } else { 0 }
                        + (hubs / 5).min(20)
                        + (bounty / 20).min(40)
                        + self.relief(against)
                        + denial / 5
                        + (ratio - 100).clamp(-50, 50) / 2
                        + war_land_value(nearest_known(v, against), progress(v, against))
                        + 30 * i32::from(coalition)
                        + 80 * i32::from(holder) * self.decisions.vp_hold_break / 100
                        - 20 * wars.len() as i32
                        - THIRD_PARTY_BETRAYAL_PENALTY
                            * i32::from(
                                !breach && a.betrayal && betrayal_reputation_exposed(v, against),
                            );
                    // A feasible second front against a growing aggressor is useful
                    // even to a peaceful personality; legality, combined strength and
                    // a real spare campaign force remain mandatory below.
                    let score = if coalition && self.containment_target() == Some(against) {
                        if self.top_threat_team() == Some(against) {
                            // A second front against a conqueror must pay: expected gain
                            // from its distraction, our allies and weakly held cities,
                            // minus the risk of its army at our door (threat.rs).
                            match self.second_front_value(against) {
                                Some(value) if value >= 0 => score.max(70),
                                _ if opportunity || holder => score,
                                _ => continue,
                            }
                        } else {
                            score.max(70)
                        }
                    } else {
                        score
                    };
                    let campaign = self.diplomatic_campaign(against);
                    let prepared = self.conquest_ready(against);
                    // A local force that the forecast says takes a city within a few turns,
                    // for more than it risks (`opportunity.rs`): strike now, while it lasts.
                    if ((score >= 70 || prepared) && campaign.is_some())
                        || expedition
                        || opportunity
                        || holder
                    {
                        let rush_cost = if self.strategy == Some(crate::Strategy::Rush)
                            && let Some(target) = campaign
                        {
                            let city = v
                                .cities
                                .iter()
                                .find(|c| c.pos == target)
                                .expect("campaign city");
                            let distance = self
                                .ctx
                                .own_cities
                                .iter()
                                .map(|c| c.pos.distance(target))
                                .min()
                                .unwrap_or(99);
                            crate::analysis::city_power(v, city) * (8 + distance)
                        } else {
                            0
                        };
                        declarations.push((
                            std::cmp::Reverse(coalition || holder),
                            rush_cost,
                            std::cmp::Reverse(score),
                            against,
                            a.order.clone(),
                        ));
                    }
                }
                _ => {}
            }
        }
        declarations
            .sort_by_key(|(coalition, cost, score, team, _)| (*coalition, *cost, *score, *team));
        if let Some((_, _, _, team, order)) = declarations.into_iter().next() {
            handled.insert(team);
            decisions.retain(|o| !matches!(o, Order::BreakTreaty { with, .. } if *with == team));
            if declined.contains(&team) {
                decisions.retain(|o| {
                    !matches!(
                        o,
                        Order::RespondToProposal {
                            proposal,
                            accept: false,
                            ..
                        } if v.diplomacy.proposals.iter().any(|p| {
                            p.id == *proposal && v.diplomacy.counterparty(p, v.team) == team
                        })
                    )
                });
            }
            decisions.push(order);
        }
        // All AI teammates answer for themselves; one deterministic team spokesperson
        // originates offers, so distinct preferred pairs cannot create several offers.
        if v.players
            .iter()
            .filter(|p| p.alive && !p.is_human && p.team == v.team)
            .map(|p| p.id)
            .min()
            == Some(v.me)
        {
            if deals {
                let mut skip_trade = handled.clone();
                if let Some(clear) = coalition_clear_target {
                    skip_trade.insert(clear);
                }
                offers.extend(self.plan_trade_offers(&skip_trade));
            }
            // An offer to a human team can only go out in this AI's slot for that team (one
            // turn in N); offers to AIs can go next turn. Spend a scarce slot first, or a
            // human ally is never the one called when an AI ally has a lower TeamId.
            offers.sort_by_key(|(score, team, kind, _)| {
                (
                    std::cmp::Reverse(
                        *kind == TreatyKind::Peace
                            && (emergency_counter_teams.contains(team)
                                || self.rome_walled_peace(*team)
                                || self.rome_walled_no_siege_peace(*team)),
                    ),
                    // Deals: Open Borders and Trade wait for any Peace or Alliance worth offering.
                    *kind == TreatyKind::Trade,
                    *kind == TreatyKind::OpenBorders,
                    std::cmp::Reverse(slot_limited(v, *team)),
                    *score,
                    *team,
                    *kind,
                )
            });
            if let Some((_, to, kind, order)) = offers.into_iter().find(|(_, t, k, _)| {
                !handled.contains(t)
                    || (*k == TreatyKind::Peace && emergency_counter_teams.contains(t))
            }) {
                if kind == TreatyKind::Peace && emergency_counter_teams.contains(&to) {
                    decisions.retain(|o| {
                        !matches!(o, Order::RespondToProposal { proposal, accept: false, .. }
                        if v.diplomacy.proposals.iter().any(|p| {
                            p.id == *proposal && v.diplomacy.counterparty(p, v.team) == to
                        }))
                    });
                }
                if let Order::ProposeTreaty {
                    gold,
                    gold_per_turn,
                    ref resources,
                    ..
                } = order
                {
                    self.gold_left -= gold.max(0);
                    self.gpt_committed += gold_per_turn.max(0);
                    for term in resources {
                        if term.amount > 0 {
                            *self.resource_committed.entry(term.resource).or_insert(0) +=
                                term.amount;
                        } else if term.amount < 0 {
                            *self
                                .resource_bought_committed
                                .entry(term.resource)
                                .or_insert(0) += -term.amount;
                        }
                    }
                }
                decisions.push(order);
            }
        }
        if let Some(city) = self.rome_opening_city() {
            let against = v.team_of(city.owner);
            let has_holder_war = decisions.iter().any(|o| {
                matches!(o, Order::DeclareWar { against: t, .. }
                    if crate::hold::rival_hold_of(v, *t).is_some())
            });
            let ready_order =
                (!city.walls && !v.teams_at_war(v.team, against) && self.rome_opening_ready(city))
                    .then(|| {
                        v.diplomacy.actions.iter().find(|action| {
                            action.blocked_reason.is_none()
                                && matches!(
                                    action.order,
                                    Order::DeclareWar {
                                        against: team,
                                        breach: false
                                    } if team == against
                                )
                        })
                    })
                    .flatten();
            let hold_blocked = self.difficulty == legatum_core::AiDifficulty::Normal
                && crate::hold::rival_hold(v).is_some()
                && ((has_holder_war
                    && (crate::hold::rival_hold_of(v, against).is_none()
                        || ready_order.is_none()))
                    || self.rome_override_blocked_by_rival_hold(city));
            if !hold_blocked {
                // Keep the opening's one target. The normal prospective siege forecast waits
                // for a complete assault; here the three melee are already at its door.
                decisions.retain(|order| !matches!(order, Order::DeclareWar { .. }));
                if let Some(order) = ready_order {
                    decisions.push(order.order.clone());
                }
            }
        }
        if let Some(order) = self.rome_second_declaration() {
            let has_holder_war = decisions.iter().any(|o| {
                matches!(o, Order::DeclareWar { against: t, .. }
                    if crate::hold::rival_hold_of(v, *t).is_some())
            });
            let hold_blocked = matches!(order, Order::DeclareWar { against, .. }
                if self.difficulty == legatum_core::AiDifficulty::Normal
                    && crate::hold::rival_hold(v).is_some()
                    && crate::hold::rival_hold_of(v, against).is_none()
                    && (has_holder_war
                        || self
                            .campaigns
                            .rome_second_target
                            .and_then(|id| v.cities.iter().find(|c| c.id == id))
                            .is_some_and(|c| self.rome_override_blocked_by_rival_hold(c))
                        || (!self.defensive_war_necessity(against)
                            && !self.rome_second_target_is_decisive())));
            if !hold_blocked {
                decisions.retain(|existing| !matches!(existing, Order::DeclareWar { .. }));
                decisions.push(order);
            }
        }
        // Deals (rules 61): Gold a mission asks for, and Normal's aid to a partner fighting the
        // leader.
        let declaring = self.war_before_gifts(&decisions);
        let ours_pending = |p: &&legatum_core::diplomacy::PeaceProposal| {
            p.kind == TreatyKind::Alliance && p.from == v.team
        };
        let allying: Vec<TeamId> = decisions
            .iter()
            .filter_map(|o| match o {
                Order::ProposeTreaty {
                    to,
                    kind: TreatyKind::Alliance,
                    ..
                } => Some(*to),
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } => v
                    .diplomacy
                    .proposals
                    .iter()
                    .find(|p| p.id == *proposal && p.kind == TreatyKind::Alliance)
                    .map(|p| v.diplomacy.counterparty(p, v.team)),
                _ => None,
            })
            .chain(
                v.diplomacy
                    .proposals
                    .iter()
                    .filter(ours_pending)
                    .map(|p| p.to),
            )
            .collect();
        if deals && let Some(gift) = self.plan_coalition_gift_with(&declaring, &allying) {
            decisions.push(gift);
        }
        if let Some(pledge) = pledge {
            let signing_peace_with_target = matches!(
                pledge,
                Order::Coalition {
                    against,
                    join: true,
                } if peace_now.contains(&against)
            );
            if !signing_peace_with_target {
                decisions.push(pledge);
            }
        }
        if let Some(clear_target) = coalition_clear_target {
            decisions.retain(|o| !non_war_names_target(v, o, clear_target));
        }
        // R5 Part C.2 (upstream): when a required Security exit collides with an optional
        // DeclareWar whose `action.calls` would call that same partner, defer the optional
        // declaration here before projected attacks and military passes run.
        if self.difficulty == legatum_core::AiDifficulty::Normal {
            let required_breaks: BTreeSet<TeamId> = decisions
                .iter()
                .filter_map(|o| match *o {
                    Order::BreakTreaty {
                        with,
                        agreement: legatum_core::diplomacy::Agreement::Security,
                    } if is_required_security_exit(v, with) => Some(with),
                    _ => None,
                })
                .collect();
            if !required_breaks.is_empty() {
                decisions.retain(|o| {
                    let Order::DeclareWar { against, .. } = *o else {
                        return true;
                    };
                    let required_decl = crate::hold::rival_hold_of(v, against).is_some()
                        || v.diplomacy
                            .pact
                            .as_ref()
                            .is_some_and(|p| p.target == against && p.members.contains(&v.team))
                        || self.defensive_war_necessity(against);
                    if required_decl {
                        return true;
                    }
                    let calls_broken_partner = v
                        .diplomacy
                        .actions
                        .iter()
                        .find(|a| a.order == *o)
                        .is_some_and(|a| {
                            a.calls
                                .iter()
                                .any(|w| w.team != v.team && required_breaks.contains(&w.team))
                        });
                    !calls_broken_partner
                });
            }
        }
        self.reconcile_call_orders(&mut decisions, coalition_clear_target);
        self.orders.extend(decisions);
    }

    /// After the protected window, leave an Alliance when a reachable campaign's
    /// territorial and victory value exceeds the security that Alliance buys us.
    /// The ordinary war legality and force check still apply on the following turn.
    fn alliance_war_opportunity(&self, other: TeamId) -> bool {
        let v = self.view();
        if v.standings.iter().any(|s| v.teams_at_war(v.team, s.team)) {
            return false;
        }
        let ours = strength(v, v.team);
        let theirs = strength(v, other);
        let distance = nearest_known(v, other);
        let ratio = ours * 100 / theirs.max(1);
        let bounty = v
            .cities
            .iter()
            .filter(|city| v.team_of(city.owner) == other)
            .filter_map(|city| city.capture_bounty)
            .max()
            .unwrap_or(0);
        let value = self.knobs.aggression
            + (bounty / 20).min(40)
            + (ratio - 100).clamp(-50, 50) / 2
            + war_land_value(distance, progress(v, other));
        let betrayal_bar =
            THIRD_PARTY_BETRAYAL_PENALTY * i32::from(betrayal_reputation_exposed(v, other));
        value >= 70 + betrayal_bar + alliance_security(ours, theirs, distance) / 2
            && self.diplomatic_campaign(other).is_some()
    }

    pub(crate) fn explain_response(
        &self,
        proposal: &legatum_core::diplomacy::PeaceProposal,
        other: TeamId,
        base: Result<i32, crate::deals::TreatyVeto>,
        score: Option<i32>,
        order: &Order,
        mut details: AllianceExplanation,
    ) -> legatum_core::diplomacy::DecisionExplanation {
        use crate::deals::{DealRefusalReason, TreatyVeto};
        let v = self.view();
        // A forced refusal replaces the entire treaty score. An ordinary offer can
        // also total -100, so check whether the deal would refuse a neutral treaty.
        let forced_refusal = score == Some(-100)
            && v.diplomacy.deals
            && self.deal_response_score(proposal, other, Some(0)) == Some(-100);
        let rescued = matches!(base, Err(TreatyVeto::NeedsUpkeepFunding { .. }))
            && score.is_some()
            && !forced_refusal;
        if matches!(base, Err(TreatyVeto::NeedsUpkeepFunding { .. })) && !rescued {
            details.notes.clear();
            details.terms.clear();
        }
        details.notes.push(format!(
            "Proposer victory progress: {}%",
            progress(v, other)
        ));
        // Only forward structural alliance blocks (war conflict or truce) when
        // the offer has no economic deal terms; economic acceptance errors can reveal private
        // spare GPT, Food surplus, unrevealed resources, or fogged route visibility.
        let public_blocked = !forced_refusal
            && proposal.gold == 0
            && proposal.gold_per_turn == 0
            && proposal.food_per_turn == 0
            && proposal.resources.is_empty();
        if public_blocked
            && let Some(reason) = v
                .diplomacy
                .actions
                .iter()
                .find(|a| legatum_core::diplomacy::same_action(&a.order, order))
                .and_then(|a| a.blocked_reason.clone())
        {
            details.notes.push(reason);
        }
        match base {
            Err(TreatyVeto::Public(DealRefusalReason::NearVictory)) => details
                .notes
                .push("The proposer is too close to victory".into()),
            Err(TreatyVeto::Public(DealRefusalReason::BrokenPact)) => {
                details.notes.push("They betrayed us".into())
            }
            Err(TreatyVeto::NeedsUpkeepFunding { .. }) if rescued => {}
            Err(_) => details
                .notes
                .push("Our plans or treasury prevent this agreement".into()),
            Ok(_) => {}
        }
        let effective_base = match base {
            Ok(b) => Some(b),
            Err(TreatyVeto::NeedsUpkeepFunding { base_score, .. }) if rescued => Some(base_score),
            Err(_) => None,
        };
        if forced_refusal {
            details.terms.clear();
            details.terms.push(("Deal terms force refusal", -100));
        } else if let (Some(base), Some(score)) = (effective_base, score) {
            let adjustment = score - base;
            if adjustment != 0 {
                details.terms.push(("Deal terms", adjustment));
            }
        } else if effective_base.is_some() {
            details
                .notes
                .push("The deal terms prevent this agreement".into());
        }
        details.finish(score)
    }

    /// What answering an ally's call to arms against `target` with Join is worth to us: the
    /// price of the war itself (`join_war_value`) and a small bonus for each team on the
    /// target's side we already fight (it is largely our war already).
    pub(crate) fn call_value(&self, target: TeamId) -> i32 {
        let v = self.view();
        let shared = v
            .diplomacy
            .side(target)
            .into_iter()
            .filter(|t| v.teams_at_war(v.team, *t))
            .count()
            .min(3) as i32;
        self.join_war_value(target) + CALL_SHARED_ENEMY_BONUS * shared
    }

    /// What an Alliance does to our wars (allies defend each other at once, and a war an ally
    /// declared is a call to arms we may decline): the wars we would
    /// join, each priced by whether it is worth fighting, and the allies who would join ours.
    /// Returns the score and the reasons that make it up.
    fn alliance_war_value(&self, order: &Order) -> (i32, Vec<String>) {
        let v = self.view();
        let Some(action) = v
            .diplomacy
            .actions
            .iter()
            .find(|a| legatum_core::diplomacy::same_action(&a.order, order))
        else {
            return (0, Vec::new());
        };
        let (mut cost, mut joined) = (0, 0);
        let (mut gain, mut helpers) = (0, 0);
        for war in &action.new_wars {
            if war.team == v.team {
                cost += self.join_war_value(war.enemy);
                joined += 1;
            } else if v.teams_at_war(v.team, war.enemy) {
                let edge = strength(v, war.team) * 100 / strength(v, war.enemy).max(1);
                let raw = 10 + (edge / 5).min(20) + 10 * i32::from(self.endangered());
                gain += raw * self.helper_reach_percent(war.team, war.enemy) / 100;
                helpers += 1;
            }
        }
        let mut notes = Vec::new();
        if !action.calls.is_empty() {
            notes.push(format!(
                "Wars we would be asked to join (we may decline): {}",
                action.calls.len()
            ));
        }
        if joined > 0 {
            notes.push(format!("Wars we would join: {joined}"));
        }
        if helpers > 0 {
            notes.push(format!("Allies who would join our wars: {helpers}"));
        }
        (cost + gain, notes)
    }

    /// What a bigger bloc costs us: every empire in an Alliance side is a war we can never fight
    /// and an enemy list we share, so each team the Alliance adds beyond a pair weighs on its value.
    fn bloc_size_cost(&self, other: TeamId) -> i32 {
        let v = self.view();
        let alive = |t: &TeamId| v.players.iter().any(|p| p.team == *t && p.alive);
        let merged: std::collections::BTreeSet<TeamId> = v
            .diplomacy
            .side(v.team)
            .into_iter()
            .chain(v.diplomacy.side(other))
            .filter(alive)
            .collect();
        let merged: Vec<TeamId> = merged.into_iter().collect();
        // Gene `runaway_coalition` bit 4: a bloc facing a shared runaway leader is free.
        if self.runaway_bloc_waives_size_for(other, &merged) {
            return 0;
        }
        self.decisions.bloc_size_penalty * (merged.len() as i32 - 2).max(0)
    }

    /// How much of an ally's help the war it would join can really give us, in percent: all of
    /// it when the ally is within 8 hexes of the enemy, none past 16 (an ally that cannot reach
    /// the war only costs us its enemies). Public information: the ally's visible cities and
    /// units, the enemy's known cities.
    pub(crate) fn helper_reach_percent(&self, helper: TeamId, enemy: TeamId) -> i32 {
        let v = self.view();
        let mut min_dist: Option<i32> = None;
        for tc in v.cities.iter().filter(|c| v.team_of(c.owner) == enemy) {
            for c in v.cities.iter().filter(|c| v.team_of(c.owner) == helper) {
                let d = c.pos.distance(tc.pos);
                min_dist = Some(min_dist.map_or(d, |m| m.min(d)));
            }
            for u in v
                .units
                .iter()
                .filter(|u| u.military && v.team_of(u.owner) == helper)
            {
                let d = u.pos.distance(tc.pos);
                min_dist = Some(min_dist.map_or(d, |m| m.min(d)));
            }
            if min_dist.is_some_and(|d| d <= 8) {
                return 100;
            }
        }
        match min_dist {
            Some(d) if d <= 8 => 100,
            Some(d) if d <= 16 => 100 * (16 - d) / 8,
            _ => 0,
        }
    }

    /// What joining an ally's war on `enemy` is worth to us: nothing is free (-20), a war on the
    /// public leader or a team counting down to victory is what we want, and the odds, our other
    /// wars and danger at home decide the rest; a war our armies cannot win or reach is a pure cost.
    fn join_war_value(&self, enemy: TeamId) -> i32 {
        let v = self.view();
        let holder = crate::hold::rival_hold_of(v, enemy).is_some();
        let own_side = v.diplomacy.side(v.team);
        let combined: i32 = self.war_side_strength(v.team, enemy, true)
            + v.standings
                .iter()
                .filter(|s| {
                    v.players.iter().any(|p| p.team == s.team && p.alive)
                        && !own_side.contains(&s.team)
                        && v.teams_at_war(s.team, enemy)
                })
                .map(|s| strength(v, s.team))
                .sum::<i32>();
        let theirs = self.war_side_strength(enemy, v.team, false);
        let advantage = (combined * 100 / theirs.max(1) - 100).clamp(-50, 50);
        // A war nobody can win, or reach, is a pure cost; a team counting down to victory is
        // worth fighting even outnumbered.
        let hopeless =
            !holder && (combined * 100 < theirs * 80 || !self.reachable_war_target(enemy));
        let wars = v
            .standings
            .iter()
            .filter(|s| s.team != enemy && v.teams_at_war(v.team, s.team))
            .count() as i32;
        -20 + 40 * i32::from(self.diplomatic_target() == Some(enemy))
            + 60 * i32::from(holder)
            + 60 * i32::from(holder) * self.decisions.vp_hold_break / 100
            + advantage / 2
            - 20 * wars
            - 30 * i32::from(self.endangered())
            - 80 * i32::from(hopeless)
            - self.inherited_front_cost(enemy)
            + self.runaway_join_bonus(enemy)
    }

    /// What a war on `enemy` (and its allies) takes from the war we already fight: the share of
    /// the army near our cities that would be theirs (a front at home), and, with a campaign
    /// under way against someone else, the odds it loses when the army has a second enemy to
    /// face. Public information only: visible units and the Strongest Army figures.
    fn inherited_front_cost(&self, enemy: TeamId) -> i32 {
        let v = self.view();
        let side = v.diplomacy.side(enemy);
        let direct_defender = |team: TeamId| {
            v.diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::Alliance && r.between(enemy, team))
        };
        let near = |team_in: &dyn Fn(TeamId) -> bool| -> i32 {
            v.units
                .iter()
                .filter(|u| u.military && !u.owner.is_barbarian() && team_in(v.team_of(u.owner)))
                .filter(|u| {
                    v.cities
                        .iter()
                        .any(|c| v.team_of(c.owner) == v.team && c.pos.distance(u.pos) <= 6)
                })
                .map(|u| crate::analysis::threat_power(v, u))
                .sum()
        };
        let theirs = near(&|t| {
            if self.decisions.ally_commitment_model == 0 {
                side.contains(&t)
            } else {
                t == enemy
                    || v.teams_at_war(t, v.team)
                    || (!v.teams_at_war(enemy, v.team) && direct_defender(t))
            }
        });
        let ours = near(&|t| t == v.team);
        let front = 40 * theirs / (theirs + ours + 1);
        let fighting = self
            .campaigns
            .active
            .as_ref()
            .is_some_and(|c| c.expected_value > 0)
            || self
                .campaigns
                .plan
                .active
                .as_ref()
                .and_then(|p| p.kind.war_target())
                .is_some_and(|t| t != enemy && !side.contains(&t));
        let campaign = if fighting {
            let odds =
                self.war_side_strength(enemy, v.team, false) * 100 / strength(v, v.team).max(1);
            20 + (odds / 5).clamp(0, 40)
        } else {
            0
        };
        front + campaign
    }

    pub(crate) fn treaty_score(
        &self,
        other: TeamId,
        kind: TreatyKind,
        order: &Order,
        budget: &TreatyBudget,
    ) -> Option<i32> {
        self.treaty_score_with_veto(other, kind, order, budget, None)
            .ok()
    }

    pub(crate) fn treaty_score_with_veto(
        &self,
        other: TeamId,
        kind: TreatyKind,
        order: &Order,
        budget: &TreatyBudget,
        explanation: Option<&mut AllianceExplanation>,
    ) -> Result<i32, crate::deals::TreatyVeto> {
        use crate::deals::TreatyVeto;
        // Deals (rules 61, 107): Open Borders and standalone Trade (`deals.rs`).
        if kind == TreatyKind::OpenBorders {
            return self.open_borders_score_with_veto(other);
        }
        if kind == TreatyKind::Trade {
            return self.deals_on().then_some(0).ok_or(TreatyVeto::Private);
        }
        // Deterministic public coalition pact / Victory-Hold Peace guard takes precedence over
        // walled-opening shortcuts so Normal Rome/Sparta never offers or scores Ok(0) on a Peace
        // that `response_base_score` privately vetoes.
        if kind == TreatyKind::Peace && self.coalition_pact_or_hold_refuses_peace(other) {
            return Err(TreatyVeto::Private);
        }
        // The walled Roman opening has no open victim city left to win. Rome's side
        // offers and accepts at once; the defender's ordinary score is untouched.
        if kind == TreatyKind::Peace
            && (self.rome_walled_peace(other) || self.rome_walled_no_siege_peace(other))
        {
            return Ok(0);
        }
        // Apply the same campaign assessment to incoming peace as to our own offers.
        // Otherwise an opponent can end a live siege by proposing peace, only for us
        // to declare again once the same border opportunity reappears.
        if (kind == TreatyKind::Peace && !self.peace_decision(other, Some(order)).0)
            || (kind == TreatyKind::Alliance
                && self
                    .conquest_city()
                    .is_some_and(|c| self.view().team_of(c.owner) == other))
        {
            return Err(TreatyVeto::Private);
        }
        // A search chose Peace with this team (it rolled out the alternatives and found nothing
        // better to do with the war): the older heuristics below must not refuse what the
        // search wants (gene `peace_follows_plan`; playtest 8.4: a Athens whose search
        // chose Peace refused two offers because the offerer was its containment target).
        let plan_peace = kind == TreatyKind::Peace
            && self.decisions.peace_follows_plan > 0
            && (!self.campaigns.plan.searched.is_empty() || self.decisions.peace_follows_plan >= 2)
            && self.routed_plan().is_some_and(
                |plan| matches!(plan.kind, crate::plan::PlanKind::Peace { with } if with == other),
            );
        // A winning strike is not traded for a treaty with its target, unless a third empire is
        // about to win: then the Peace is scored like any other.
        if !plan_peace
            && self.strike_against(other).is_some()
            && (kind != TreatyKind::Peace || !(self.endangered() || self.side_war_can_end(other)))
        {
            return Err(TreatyVeto::Private);
        }
        if kind == TreatyKind::Peace
            && !plan_peace
            && self.normal_defense()
            && self.diplomatic_target() == Some(other)
            && !self.endangered()
            && !self.severe_war_reversal(other)
        {
            return Err(TreatyVeto::Private);
        }
        if kind == TreatyKind::Alliance && self.containment_target() == Some(other) {
            return Err(TreatyVeto::Private);
        }
        let v = self.view();
        if self.strategy == Some(crate::Strategy::Rush) {
            // Preserve the opening attack window: no Alliance with an observed neighbour.
            // Distant partners remain useful.
            if kind == TreatyKind::Alliance
                && v.turn <= self.decisions.rush_window_turn as u32
                && v.cities.iter().any(|c| {
                    v.team_of(c.owner) == other
                        && self
                            .ctx
                            .own_cities
                            .iter()
                            .any(|h| h.pos.distance(c.pos) <= 14)
                })
            {
                return Err(TreatyVeto::Private);
            }
        }
        let leader = self.diplomatic_target();
        let coalition = leader.is_some_and(|l| l != v.team && l != other);
        let shared_enemy = v
            .standings
            .iter()
            .any(|s| v.teams_at_war(v.team, s.team) && v.teams_at_war(other, s.team));
        let age = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, other))
            .map_or(0, |r| v.turn.saturating_sub(r.effective_turn));
        let advantage =
            (strength(v, v.team) * 100 / strength(v, other).max(1) - 100).clamp(-50, 50);
        let disengage_coalition = coalition_disengage(v, other);
        // Both of us stand in the way of the same conqueror. Selective: the partner must be
        // fighting it or have a known city within twelve hexes of one of its known cities, so
        // this isn't a bonus for every distant stranger.
        let shared_threat = self.top_threat_team().is_some_and(|threat| {
            threat != other
                && threat != v.team
                && (v.teams_at_war(other, threat)
                    || v.cities.iter().any(|c| {
                        v.team_of(c.owner) == other
                            && v.cities.iter().any(|t| {
                                v.team_of(t.owner) == threat && t.pos.distance(c.pos) <= 12
                            })
                    }))
        });
        let score = match kind {
            TreatyKind::Alliance => {
                // Value: an ally against a shared enemy or the public leader, the army it keeps
                // off us (a strong reachable neighbour), and security when we are losing a war;
                // against the wars it forecloses. Price: upkeep and every
                // Alliance we already carry. A betrayer is refused while its record lasts.
                let cost = treaty_cost(v, kind, other);
                // Against a shared leader, the leader's win can outweigh the upkeep deficit
                // while we remain solvent.
                let shared_leader = self.shared_leader_war(other);
                let affordable = cost.affordable
                    || (shared_leader.is_some()
                        && cost.treasury >= 0
                        && v.economy.bankruptcy.is_none());
                // If the new Alliance's upkeep alone breaks our 20-turn runway while we are
                // otherwise solvent and not bankrupt, an incoming deal with at least
                // `TREATY_RUNWAY_TURNS * upkeep` upfront lump-sum Gold (a purely public floor,
                // leaking no private income) can fund it in `deal_response_with_veto`.
                let upkeep = treaty_upkeep(v, kind, other);
                let fundable = !affordable
                    && upkeep > 0
                    && v.economy.bankruptcy.is_none()
                    && v.economy.gold + TREATY_RUNWAY_TURNS * v.economy.gold_per_turn.total.min(0)
                        >= 0;
                self.alliance_hard_veto(other)?;
                if !affordable && !fundable {
                    return Err(TreatyVeto::Private);
                }
                let penalty = if cost.affordable {
                    cost.penalty
                } else {
                    cost.penalty - 50
                };
                let distance = nearest_known(v, other);
                let (ours, theirs) = (strength(v, v.team), strength(v, other));
                let opportunity =
                    alliance_opportunity(self.knobs.aggression, ours, theirs, distance);
                let (war_value, war_notes) = self.alliance_war_value(order);
                // A pact made while a conqueror approaches can draft us into its
                // next war. Price that commitment until every city has a defender
                // and one field unit can answer the call.
                let warning = self
                    .ctx
                    .own_cities
                    .iter()
                    .map(|c| self.neighbour_fall_power(c))
                    .max()
                    .unwrap_or(0);
                let field = self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| u.military && u.kind != UnitKind::Scout)
                    .count();
                let unready = (self.ctx.own_cities.len() + 1).saturating_sub(field) as i32;
                let runaway_bloc = self.runaway_bloc_value(other);
                let runaway_ally = self.runaway_alliance_value(other);
                let other_allied_to_leader =
                    leader.is_some_and(|l| v.diplomacy.side(other).contains(&l));
                let shared_vision_waived = shared_leader.is_some()
                    || (!other_allied_to_leader && (coalition || runaway_ally > 0));
                let terms = [
                    ("Base score", -10),
                    (
                        "betrayed another",
                        -THIRD_PARTY_BETRAYAL_PENALTY * i32::from(third_party_betrayer(v, other)),
                    ),
                    (
                        "Left a recent Alliance early",
                        self.quick_alliance_exit_penalty(other),
                    ),
                    (
                        "Mission partners",
                        if self.wants_friends() { 35 } else { 0 },
                    ),
                    (
                        "Their mission names our city",
                        // Never in the way of standing together against a leader.
                        -40 * i32::from(
                            shared_leader.is_none()
                                && self.named_by_rivals().iter().any(|(_, t)| *t == other),
                        ),
                    ),
                    (
                        "A mission asks one of us to pay the other",
                        -40 * i32::from(
                            shared_leader.is_none() && self.mission_payers().contains(&other),
                        ),
                    ),
                    ("Shared enemy", 25 * i32::from(shared_enemy)),
                    ("Wars joined by either side", war_value),
                    (
                        "We both fight the leader",
                        shared_leader.map_or(0, leader_war_value),
                    ),
                    (
                        "We face the same coalition target",
                        25 * i32::from(coalition),
                    ),
                    ("Shared threat", 20 * i32::from(shared_threat)),
                    ("We are in danger", 15 * i32::from(self.endangered())),
                    (
                        "Security after the exit discount",
                        alliance_security(ours, theirs, distance)
                            * (100 - self.decisions.ally_exit_discount_percent)
                            / 100,
                    ),
                    ("Wars we give up", -opportunity),
                    ("Coalition against a runaway leader", runaway_bloc),
                    (
                        "Shared vision",
                        if shared_vision_waived {
                            0
                        } else {
                            -self.decisions.ally_vision_cost * self.ctx.own_cities.len() as i32 / 2
                        },
                    ),
                    (
                        "Military passage",
                        -self.decisions.ally_passage_cost * treaty_reach(distance) / 100,
                    ),
                    (
                        "Alliance with the leader",
                        -80 * i32::from(leader == Some(other)),
                    ),
                    ("Upkeep cost", -penalty),
                    (
                        "Alliances held or committed",
                        -TREATY_HELD_PENALTY * budget.held,
                    ),
                    ("Alliance size", -self.bloc_size_cost(other)),
                    ("Ally against a runaway leader", runaway_ally),
                    ("Unprepared for war", -warning.min(100) * unready),
                ];
                if let Some(details) = explanation {
                    details.notes = war_notes;
                    if !shared_enemy && !coalition {
                        details
                            .notes
                            .push("No shared enemy or coalition target".into());
                    }
                    details.notes.push(format!(
                        "{} Gold/turn upkeep, {} alliances held or committed",
                        treaty_upkeep(v, kind, other),
                        budget.held
                    ));
                    details
                        .terms
                        .extend(terms.into_iter().filter(|&(_, value)| value != 0));
                }
                let total: i32 = terms.iter().map(|(_, value)| value).sum();
                if fundable {
                    return Err(TreatyVeto::NeedsUpkeepFunding {
                        floor_gold: TREATY_RUNWAY_TURNS * upkeep,
                        base_score: total,
                    });
                }
                total
            }
            TreatyKind::Peace => {
                // A plan that chose Peace with this team accepts it whatever the score says,
                // except for our fresh-war commitment on wars we declared or voluntarily joined
                // (`fresh_war_peace_penalty`, age < 5) and the VP cost of Peace with a rival near
                // or on a Victory Hold. `mission_peace` (+60) is added outside `floor.max` so a
                // live Peace mission cleanly beats the fresh-war penalty (-25..-10).
                let floor = if plan_peace { 0 } else { i32::MIN };
                let sum: i32 = self
                    .peace_terms(other, age, advantage, disengage_coalition)
                    .iter()
                    .map(|(_, x)| x)
                    .sum();
                let holds = crate::hold::rival_hold_of(self.view(), other).is_some();
                let mission = if self.mission_peace() || (self.mission_settles(other) && !holds) {
                    60
                } else if self.mission_holds_out(other) {
                    -60
                } else {
                    0
                };
                floor.max(sum)
                    + mission
                    + self.fresh_war_peace_penalty(other, age, disengage_coalition)
                    - self.vp_peace_cost(other)
            }
            TreatyKind::OpenBorders | TreatyKind::Trade => return Err(TreatyVeto::Private),
        };
        Ok(score)
    }

    /// Gene `dead_war_peace`: a war nobody fights. The war with `team` is at least the gene's
    /// age, the plan fights someone else (or nobody), no campaign or strike is aimed at `team`,
    /// none of our units stands within two hexes of its cities and its army does not endanger
    /// us. Never the leader the plan contains, a team counting down, our diplomatic target
    /// (`leader_war`: even an idle war costs the leader) or a hollow leader (W2.3: that war is
    /// worth keeping). Returns the turns past the gene's age, up to 30; None when not dead.
    pub(crate) fn dead_war(&self, team: TeamId) -> Option<i32> {
        let grace = self.decisions.dead_war_peace;
        if grace <= 0 {
            return None;
        }
        let v = self.view();
        let plan = self.routed_plan()?;
        if plan.kind.war_target() == Some(team) || !v.teams_at_war(v.team, team) {
            return None;
        }
        // A co-belligerent: `team` is itself at war with the enemy our plan fights or with the
        // VP leader, so its army is already on the front that matters and a Peace frees
        // nothing of ours. Offering one only spends its diplomacy (one order per team a turn):
        // Chur T137, the Mongols' early offer to Japan turned Japan's own Peace offer to the
        // Swiss, which accepted in 24 of 24 runs (5 of 24 without the gene).
        let front = [
            plan.kind.war_target(),
            self.strict_leader(30),
            self.diplomatic_target(),
        ];
        if front
            .into_iter()
            .flatten()
            .any(|t| t != team && t != v.team && v.teams_at_war(team, t))
        {
            return None;
        }
        let age = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, team))
            .map_or(0, |r| v.turn.saturating_sub(r.effective_turn)) as i32;
        if age < grace
            || self.leader_war(team)
            || crate::threat::hollow_bonus_from(v, team, self.hollow_floor(team)) > 0
            || self.strike_against(team).is_some()
            || self.campaigns.active.as_ref().is_some_and(|c| {
                v.cities
                    .iter()
                    .any(|city| city.id == c.target && v.team_of(city.owner) == team)
            })
            || self.endangered_by(team)
            || self.collapsing()
        {
            return None;
        }
        let besieging = v.cities.iter().any(|c| {
            !c.owner.is_barbarian()
                && v.team_of(c.owner) == team
                && self
                    .ctx
                    .own_units
                    .iter()
                    .any(|u| u.military && u.pos.distance(c.pos) <= 2)
        });
        (!besieging).then_some((age - grace).min(30))
    }

    /// Gene `dead_war_peace`: the war that matters is elsewhere. A rival leader other than
    /// `enemy` (the strict VP leader from 30% of its target, our diplomatic target, or a hollow
    /// leader), not our ally: 20 when one of its cities is within 12 hexes of ours, 10 if
    /// farther.
    fn rival_leader_pull(&self, enemy: TeamId) -> i32 {
        self.rival_leader_pull_where(enemy, |_| true)
    }

    fn rival_leader_pull_where(&self, enemy: TeamId, also: impl Fn(TeamId) -> bool) -> i32 {
        let v = self.view();
        let candidate = |t: TeamId| {
            t != enemy
                && also(t)
                && t != v.team
                && v.players.iter().any(|p| p.alive && p.team == t)
                && !v
                    .diplomacy
                    .relations
                    .iter()
                    .any(|r| r.between(v.team, t) && r.state == RelationState::Alliance)
        };
        let hollow = v
            .standings
            .iter()
            .map(|s| s.team)
            .filter(|t| {
                *t != v.team && crate::threat::hollow_bonus_from(v, *t, self.hollow_floor(*t)) > 0
            })
            .collect::<Vec<_>>();
        [self.strict_leader(30), self.diplomatic_target()]
            .into_iter()
            .flatten()
            .chain(hollow)
            .filter(|t| candidate(*t))
            .map(|t| match nearest_known(v, t) {
                Some(d) if d <= 12 => 20,
                _ => 10,
            })
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn peace_diagnosis(&self, against: TeamId) -> PeaceDiagnosis {
        let v = self.view();
        let (wants, gate) = self.wants_peace_why(against);
        let order = Order::ProposeTreaty {
            to: against,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let age = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, against))
            .map_or(0, |r| v.turn.saturating_sub(r.effective_turn));
        let advantage =
            (strength(v, v.team) * 100 / strength(v, against).max(1) - 100).clamp(-50, 50);
        let score = self.treaty_score(against, TreatyKind::Peace, &order, &TreatyBudget::of(v));
        let plan_peace = self.decisions.peace_follows_plan > 0
            && (!self.campaigns.plan.searched.is_empty() || self.decisions.peace_follows_plan >= 2)
            && self.routed_plan().is_some_and(
                |plan| matches!(plan.kind, crate::plan::PlanKind::Peace { with } if with == against),
            );
        let veto = if score.is_some() {
            None
        } else if !wants {
            Some(gate)
        } else if !plan_peace && self.strike_against(against).is_some() && !self.endangered() {
            Some("winning strike")
        } else if !plan_peace
            && self.normal_defense()
            && self.diplomatic_target() == Some(against)
            && !self.endangered()
            && !self.severe_war_reversal(against)
        {
            Some("diplomatic target")
        } else {
            Some("other treaty veto")
        };
        let disengage_coalition = coalition_disengage(v, against);
        let mut terms = self.peace_terms(against, age, advantage, disengage_coalition);
        let fresh_war = self.fresh_war_peace_penalty(against, age, disengage_coalition);
        if fresh_war != 0 {
            terms.push(("fresh war", fresh_war));
        }
        PeaceDiagnosis {
            wants,
            gate,
            score,
            veto,
            terms,
            vp_cost: self.vp_peace_cost(against),
            idle_turns: self.idle_war_turns(against),
            plan: format!("{:?}", self.routed_plan().map(|p| &p.kind)),
            endangered: self.endangered(),
            danger: self.danger_cities(against),
            dead_war: self.dead_war(against),
        }
    }

    /// The terms of a Peace's score with `other` (before the plan's floor and the VP cost of
    /// peace with a holder): `treaty_score` sums them, `peace_diagnosis` prints them.
    pub(crate) fn peace_terms(
        &self,
        other: TeamId,
        age: u32,
        advantage: i32,
        disengage_coalition: bool,
    ) -> Vec<(&'static str, i32)> {
        let v = self.view();
        let horizon = self.plan_horizon();
        let truce = legatum_core::diplomacy::PEACE_TRUCE_TURNS as i32;
        let dead = self.dead_war(other);
        let danger_from_party = self.endangered_by(other);
        let reversal = !danger_from_party && self.severe_war_reversal(other);
        let mut terms = vec![
            ("base", 10),
            ("war age", 2 * age.min(10) as i32),
            ("endangered", 30 * i32::from(danger_from_party)),
            ("war reversal", 25 * i32::from(reversal)),
            // Holding our own target: a war can only cost us VP before the clock ends.
            (
                "own hold",
                40 * i32::from(crate::hold::own_hold(v).is_some()),
            ),
            ("coalition disengage", 30 * i32::from(disengage_coalition)),
            // Gene `war_pressure`: a war our units have not fought for a while is
            // easier to end, one point per idle turn past the grace, up to 30.
            (
                "idle war",
                if self.decisions.war_pressure > 0 && !self.leader_war(other) {
                    self.idle_war_excess(other).min(30)
                } else {
                    0
                },
            ),
            (
                "rival would redeclare",
                -(self.rival_redeclare_permille(other) * (horizon - truce).max(0)
                    / horizon
                    / if danger_from_party || reversal {
                        40
                    } else {
                        10
                    }),
            ),
            ("army advantage", -(advantage / 2)),
            // A stronger army loses its chance to press this war for the truce window,
            // even if a Peace plan was not selected. A coalition's former target is no
            // longer an offensive goal.
            (
                "truce forgoes pressing",
                -(if disengage_coalition || dead.is_some() {
                    0
                } else {
                    advantage.max(0)
                } * truce.min(horizon)
                    / horizon
                    / 2),
            ),
            ("aggression", -(self.knobs.aggression / 5)),
            (
                "campaign withdrawn",
                if self.campaign_withdraw.is_empty() {
                    0
                } else if self.decisions.peace_withdraw_price > 0 {
                    self.ctx
                        .own_units
                        .iter()
                        .filter(|u| u.military)
                        .map(|u| (100 - u.hp).max(0) / 4)
                        .sum::<i32>()
                } else {
                    100
                },
            ),
        ];
        // A separate Peace removes one army from a coalition without ending the remaining war.
        // Keep the value small: the surviving ally still threatens us.
        if v.diplomacy.relations.iter().any(|r| {
            r.state == RelationState::Alliance
                && (r.a == other || r.b == other)
                && v.teams_at_war(v.team, if r.a == other { r.b } else { r.a })
        }) {
            terms.push(("separate alliance peace", 15));
        }
        // Gene `dead_war_peace`: a war nobody fights is worth ending, the more so while a
        // rival leader is the war that matters.
        if let Some(turns) = dead {
            terms.push(("dead war", turns));
            terms.push(("rival leader", self.rival_leader_pull(other)));
        }
        // Gene `settle_for_runaway`: a live war is worth ending too while a rival leader is the
        // war that matters.
        if dead.is_none()
            && let Some(pull) = self.settle_pull(other)
        {
            terms.push(("settle to face the leader", pull));
        }
        terms.push(("enemy of our enemy", self.enemy_of_enemy(other)));
        let pre_hold = self.pre_hold_peace_premium(other);
        if pre_hold != 0 {
            terms.push(("pre-hold leader continuation", pre_hold));
        }
        terms.retain(|(_, x)| *x != 0);
        terms
    }

    /// Sparta policy: the Iron Guard war (`sparta_iron_target`). It never licenses a
    /// betrayal, hidden path, or abandoned home defense.
    pub(crate) fn sparta_expedition_target(&self) -> Option<TeamId> {
        if self.faction != legatum_core::Faction::Sparta {
            return None;
        }
        if self.decisions.sparta_valued_expedition > 0 {
            return self.routed_plan().and_then(|plan| {
                (plan.value > 0 && matches!(plan.kind, crate::plan::PlanKind::Campaign { .. }))
                    .then(|| plan.kind.war_target())
                    .flatten()
            });
        }
        self.sparta_iron_target()
    }

    pub(crate) fn sparta_iron_target(&self) -> Option<TeamId> {
        let v = self.view();
        if self.faction != legatum_core::Faction::Sparta
            || self.endangered()
            || self.ctx.own_cities.is_empty()
        {
            return None;
        }
        let army: Vec<_> = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                u.military
                    && u.kind != legatum_core::UnitKind::Scout
                    && u.hp >= self.decisions.sparta_expedition_min_hp
            })
            .collect();
        if army.len() < 2 || !army.iter().any(|u| crate::composition::charges(u.kind)) {
            return None;
        }
        let early = v.turn <= legatum_core::data::FIRST_THIRD_TURNS;
        v.cities
            .iter()
            .filter(|c| {
                v.team_of(c.owner) != v.team
                    && v.players
                        .iter()
                        .any(|p| p.team == v.team_of(c.owner) && p.alive)
                    && (!early || !legatum_core::city_fires(c))
            })
            .filter_map(|city| {
                let team = v.team_of(city.owner);
                let walled = legatum_core::city_fires(city);
                if walled && (army.len() < 3 || strength(v, v.team) * 100 < strength(v, team) * 110)
                {
                    return None;
                }
                if !v.teams_at_war(v.team, team)
                    && (!v.diplomacy.actions.iter().any(|a| {
                        a.order
                            == Order::DeclareWar {
                                against: team,
                                breach: false,
                            }
                            && a.blocked_reason.is_none()
                    }) || strength(v, v.team) * 100 < strength(v, team) * 75)
                {
                    return None;
                }
                let distance = self
                    .ctx
                    .own_cities
                    .iter()
                    .map(|c| c.pos.distance(city.pos))
                    .min()?;
                let mut projected = v.clone();
                let relation = projected
                    .diplomacy
                    .relations
                    .iter_mut()
                    .find(|r| r.between(v.team, team))?;
                relation.state = RelationState::War;
                (distance <= 14
                    && army
                        .iter()
                        .filter(|u| {
                            projected
                                .movement_path(u.owner, u.kind, u.pos, city.pos)
                                .is_some()
                        })
                        .count()
                        >= 2)
                    .then_some((!v.teams_at_war(v.team, team), walled, distance, team))
            })
            .min()
            .map(|(_, _, _, team)| team)
    }

    pub(crate) fn reachable_war_target(&self, enemy: TeamId) -> bool {
        let mut projected = self.view().clone();
        let own = projected.team;
        if let Some(r) = projected
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(own, enemy))
        {
            r.state = RelationState::War;
        }
        // Reachability uses observed terrain, closed neutral borders, and our actual units.
        projected
            .units
            .iter()
            .filter(|u| projected.team_of(u.owner) == own && u.military)
            .any(|u| {
                projected
                    .cities
                    .iter()
                    .filter(|c| projected.team_of(c.owner) == enemy)
                    .any(|c| {
                        projected
                            .movement_path(u.owner, u.kind, u.pos, c.pos)
                            .is_some()
                    })
            })
    }

    /// Whether our team can actually strike `enemy` under projected War borders: requires contact
    /// (`#4157`-safe: met or visible enemy city/unit) AND either (a) a non-Scout military unit
    /// with a legal movement path to a known city of `enemy`, or (b) an own-team strike aircraft
    /// (`core/src/rules/air.rs` parity: positive ranged power, legal base range) able to strike a
    /// visible city or visible military unit of `enemy`.
    pub(crate) fn can_strike_war_target(&self, enemy: TeamId) -> bool {
        let v = self.view();
        let has_contact = v.diplomacy.met.contains(&enemy)
            || v.cities
                .iter()
                .any(|c| c.visible && v.team_of(c.owner) == enemy)
            || v.units
                .iter()
                .any(|u| !u.owner.is_barbarian() && v.team_of(u.owner) == enemy);
        if !has_contact {
            return false;
        }
        let mut projected = v.clone();
        let own = projected.team;
        if let Some(r) = projected
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(own, enemy))
        {
            r.state = RelationState::War;
        }
        let ground_reach = projected
            .units
            .iter()
            .filter(|u| {
                projected.team_of(u.owner) == own
                    && u.military
                    && u.kind != UnitKind::Scout
                    && !legatum_core::data::is_aircraft(u.kind)
            })
            .any(|u| {
                projected
                    .cities
                    .iter()
                    .filter(|c| projected.team_of(c.owner) == enemy)
                    .any(|c| {
                        projected
                            .movement_path(u.owner, u.kind, u.pos, c.pos)
                            .is_some()
                    })
            });
        if ground_reach {
            return true;
        }
        v.aircraft
            .iter()
            .filter(|a| v.team_of(a.owner) == own)
            .any(|a| {
                let stats = legatum_core::data::unit_stats(a.kind);
                if stats.ranged <= 0 {
                    return false;
                }
                let Some(base) = v
                    .cities
                    .iter()
                    .find(|c| c.id == a.city && c.owner == a.owner)
                else {
                    return false;
                };
                let unlimited = legatum_core::data::has_unlimited_air_range(a.kind);
                let in_range = |pos: Hex| {
                    let dist = base.pos.distance(pos);
                    dist >= 1 && (unlimited || dist <= stats.range)
                };
                v.cities
                    .iter()
                    .any(|c| c.visible && v.team_of(c.owner) == enemy && in_range(c.pos))
                    || v.units.iter().any(|u| {
                        !u.owner.is_barbarian()
                            && u.military
                            && v.team_of(u.owner) == enemy
                            && v.tile(u.pos).is_some_and(|t| t.visible)
                            && in_range(u.pos)
                    })
            })
    }

    /// R5 Part B (Normal-only, private to voluntary Call-to-Arms acceptance and outgoing AI
    /// Alliance previews — NEVER read by incoming proposal scoring or `suggest_deal_gold`):
    /// verify whether we have a credible force that can actually reach `target` under projected
    /// War borders within `CALL_ARRIVAL_BUDGET_DECISIONS` decisions.
    pub(crate) fn call_readiness_check(
        &self,
        target: TeamId,
        ally: Option<TeamId>,
    ) -> CallReadiness {
        let v = self.view();
        if crate::hold::rival_hold_of(v, target).is_some() {
            return CallReadiness::Credible;
        }
        if self.has_active_campaign_against(target) {
            return CallReadiness::Credible;
        }
        let has_own_air_strike = v.aircraft.iter().filter(|a| a.owner == v.me).any(|a| {
            let stats = legatum_core::data::unit_stats(a.kind);
            if stats.ranged <= 0 {
                return false;
            }
            let Some(base) = v
                .cities
                .iter()
                .find(|c| c.id == a.city && c.owner == a.owner)
            else {
                return false;
            };
            let unlimited = legatum_core::data::has_unlimited_air_range(a.kind);
            let in_range = |pos: Hex| {
                let dist = base.pos.distance(pos);
                dist >= 1 && (unlimited || dist <= stats.range)
            };
            v.cities
                .iter()
                .any(|c| c.visible && v.team_of(c.owner) == target && in_range(c.pos))
                || v.units.iter().any(|u| {
                    !u.owner.is_barbarian()
                        && u.military
                        && v.team_of(u.owner) == target
                        && v.tile(u.pos).is_some_and(|t| t.visible)
                        && in_range(u.pos)
                })
        });
        if has_own_air_strike {
            return CallReadiness::Credible;
        }

        let available = self.aid_available_units_for(&self.ctx.own_units, true, Some(target));
        if available.is_empty() {
            return CallReadiness::Unreachable;
        }

        let visible_targets: Vec<Hex> = v
            .cities
            .iter()
            .filter(|c| c.visible && v.team_of(c.owner) == target)
            .map(|c| c.pos)
            .chain(
                v.units
                    .iter()
                    .filter(|u| {
                        !u.owner.is_barbarian()
                            && u.military
                            && v.team_of(u.owner) == target
                            && v.tile(u.pos).is_some_and(|t| t.visible)
                    })
                    .map(|u| u.pos),
            )
            .collect();
        let immediate_contact = available.iter().any(|u| {
            visible_targets.iter().any(|&tpos| {
                let d = u.pos.distance(tpos);
                if d <= 1 {
                    return true;
                }
                u.ranged > 0
                    && d <= u.range
                    && legatum_core::los::sees(u.pos, tpos, |h| v.tile(h).and_then(|t| t.terrain))
                    && self.is_pin_step_safe(u, u.pos, tpos, &[])
            })
        });
        if immediate_contact {
            return CallReadiness::Credible;
        }

        let projected_owned: std::rc::Rc<PlayerView> = if let Some(pv) = self.war_view_with(target)
        {
            pv
        } else {
            let mut cloned = v.clone();
            if !cloned.teams_at_war(cloned.team, target) {
                cloned
                    .diplomacy
                    .relations
                    .push(legatum_core::diplomacy::Relation {
                        a: cloned.team,
                        b: target,
                        state: RelationState::War,
                        effective_turn: cloned.turn,
                        guarantee_until: 0,
                        version: 1,
                        security: None,
                        war_id: None,
                        declarers: vec![cloned.team],
                    });
            }
            std::rc::Rc::new(cloned)
        };
        let projected: &PlayerView = &projected_owned;

        let entry = projected.entry_table(v.me, UnitKind::Spearman);
        let (_, region_rc) = self.movement_regions_for(projected, target, &entry);
        let can_embark = projected.can_embark_coast(v.me);

        let mut approaches: Vec<(Hex, bool)> = Vec::new();
        if let Some(ally_team) = ally {
            for f in self.ally_visible_fronts(ally_team, target) {
                if !approaches.iter().any(|&(h, _)| h == f) {
                    approaches.push((f, true));
                }
            }
        }
        for c in &projected.cities {
            if projected.team_of(c.owner) != target {
                continue;
            }
            if !c.visible && !projected.tile(c.pos).is_some_and(|t| t.explored) {
                continue;
            }
            if !approaches.iter().any(|&(h, _)| h == c.pos) {
                approaches.push((c.pos, false));
            }
        }
        if approaches.is_empty() {
            return CallReadiness::Inconclusive;
        }

        let is_allied_city = |h: Hex| {
            projected.cities.iter().any(|c| {
                c.pos == h
                    && !projected.same_team(projected.me, c.owner)
                    && projected.allied(projected.me, c.owner)
            })
        };
        let is_occupied_dest = |h: Hex| {
            projected.cities.iter().any(|c| c.pos == h)
                || projected
                    .units
                    .iter()
                    .any(|u| u.pos == h && u.owner != v.me)
        };

        let approach_tiles: Vec<(Hex, bool, Vec<Hex>)> = approaches
            .into_iter()
            .filter_map(|(anchor, is_front)| {
                let mut tiles: Vec<Hex> = anchor
                    .ring(1)
                    .into_iter()
                    .chain(anchor.ring(2))
                    .filter(|&h| {
                        !is_allied_city(h) && !is_occupied_dest(h) && projected.index(h).is_some()
                    })
                    .collect();
                tiles.sort();
                tiles.dedup();
                (!tiles.is_empty()).then_some((anchor, is_front, tiles))
            })
            .collect();
        if approach_tiles.is_empty() {
            return CallReadiness::Unreachable;
        }

        let mut reg_borrow = region_rc.borrow_mut();
        let unit_regions: Vec<u32> = available
            .iter()
            .map(|u| {
                projected
                    .index(u.pos)
                    .map_or(0, |idx| reg_borrow.region_of(projected, idx))
            })
            .collect();
        let approach_tile_regions: Vec<Vec<(Hex, u32)>> = approach_tiles
            .iter()
            .map(|(_, _, tiles)| {
                tiles
                    .iter()
                    .filter_map(|&h| {
                        let idx = projected.index(h)?;
                        let rid = reg_borrow.region_of(projected, idx);
                        (rid != 0).then_some((h, rid))
                    })
                    .collect()
            })
            .collect();
        drop(reg_borrow);

        let budget = CALL_ARRIVAL_BUDGET_DECISIONS;
        let has_roads = projected.tiles.iter().any(|t| t.road != 0 || !t.explored);
        let road_bonus = if !has_roads {
            0
        } else if projected
            .research
            .known
            .contains(&legatum_core::TechId::Railways)
        {
            legatum_core::data::RAILWAY_MOVES
        } else {
            legatum_core::data::ROAD_MOVES
        };
        let coast_bonus = if can_embark {
            legatum_core::data::COAST_MOVES
        } else {
            0
        };
        let max_bonus = road_bonus.max(coast_bonus);
        let min_turns_for_steps = |u: &legatum_core::view::UnitView, min_steps: i32| -> u32 {
            if min_steps <= 0 {
                return 0;
            }
            let first = projected.next_turn_moves(u, u.pos).max(1);
            if min_steps <= first {
                return 1;
            }
            let rem = min_steps - first;
            let later = (u.max_moves + max_bonus).max(1);
            1 + ((rem + later - 1) / later) as u32
        };
        let optimistic_min_turns = |u: &legatum_core::view::UnitView, anchor: Hex| -> u32 {
            let min_steps = (u.pos.distance(anchor) - 2).max(0);
            min_turns_for_steps(u, min_steps)
        };

        let simulate_path_turns =
            |u: &legatum_core::view::UnitView, path: &[Hex]| -> Option<(u32, usize)> {
                if path.is_empty() {
                    return Some((0, 0));
                }
                let mut turns = 0u32;
                let mut moves = 0i32;
                let mut turn_cap = u.max_moves.max(1);
                let mut prev = u.pos;
                let mut unknown_steps = 0usize;
                for &next in path {
                    let is_explored = projected.tile(next).is_some_and(|t| t.explored);
                    let step_cost = if is_explored {
                        projected.unit_step_cost_from(u, prev, next)?
                    } else {
                        unknown_steps += 1;
                        1
                    };
                    if moves == 0
                        || !legatum_core::rules::movement::can_step(moves, turn_cap, step_cost)
                    {
                        turns += 1;
                        turn_cap = if projected.tile(prev).is_some_and(|t| t.explored) {
                            projected.next_turn_moves(u, prev).max(1)
                        } else {
                            (u.max_moves + max_bonus).max(1)
                        };
                        moves = turn_cap;
                    }
                    moves = (moves - step_cost).max(0);
                    prev = next;
                }
                Some((turns, unknown_steps))
            };

        let check_lone_mounted_raid =
            |u: &legatum_core::view::UnitView, u_rid: u32| -> CallReadiness {
                if legatum_core::data::unit_class(u.kind) != Some(legatum_core::UnitClass::Mounted)
                    || u_rid == 0
                {
                    return CallReadiness::Unreachable;
                }
                let mut raid_tiles: Vec<(i32, Hex)> = projected
                    .tiles
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, t)| {
                        if !t.explored {
                            return None;
                        }
                        let owner = t.owner?;
                        if projected.team_of(owner) != target {
                            return None;
                        }
                        let strategic = t
                            .resource
                            .is_some_and(legatum_core::resources::is_strategic);
                        let pillageable = t.improvement.is_some_and(|imp| !imp.pillaged);
                        if !strategic && !pillageable {
                            return None;
                        }
                        let h = self.ctx.hex_at(idx);
                        if is_occupied_dest(h)
                            || self.exposure_at(h) > 0
                            || self.enemy_guards_near(h) > 0
                        {
                            return None;
                        }
                        let rid = region_rc.borrow_mut().region_of(projected, idx);
                        if rid != u_rid {
                            return None;
                        }
                        Some((u.pos.distance(h), h))
                    })
                    .collect();
                raid_tiles.sort();
                let mut any_inconclusive = false;
                for (_, dest) in raid_tiles.into_iter().take(2) {
                    let min_steps = u.pos.distance(dest);
                    let max_per_turn = (u.max_moves + max_bonus).max(1);
                    if ((min_steps + max_per_turn - 1) / max_per_turn) as u32 > budget {
                        continue;
                    }
                    let key = crate::scripted::AlliedRouteKey {
                        projected_enemy: Some(target),
                        unit: u.id,
                        goal: dest,
                    };
                    let res = self.allied_route_budget.borrow_mut().query(key, || {
                        let regs = region_rc.borrow();
                        projected.movement_path_with_region(
                            regs.labels(),
                            u_rid,
                            can_embark,
                            u.pos,
                            dest,
                        )
                    });
                    match res {
                        Err(()) => return CallReadiness::Inconclusive,
                        Ok(None) => {}
                        Ok(Some(path)) => {
                            if let Some((turns, unknown)) = simulate_path_turns(u, &path)
                                && turns <= budget
                            {
                                if unknown == 0 {
                                    return CallReadiness::Credible;
                                }
                                any_inconclusive = true;
                            }
                        }
                    }
                }
                if any_inconclusive {
                    CallReadiness::Inconclusive
                } else {
                    CallReadiness::Unreachable
                }
            };

        let mut connected_unit_indices: BTreeSet<usize> = BTreeSet::new();
        for tile_regs in &approach_tile_regions {
            for (ui, &urid) in unit_regions.iter().enumerate() {
                if urid != 0 && tile_regs.iter().any(|&(_, trid)| trid == urid) {
                    connected_unit_indices.insert(ui);
                }
            }
        }
        if connected_unit_indices.is_empty() {
            return CallReadiness::Unreachable;
        }
        if connected_unit_indices.len() == 1 {
            let ui = *connected_unit_indices.iter().next().unwrap();
            return check_lone_mounted_raid(available[ui], unit_regions[ui]);
        }

        let mut candidate_approaches: Vec<(usize, Hex, bool, Vec<usize>, u32, i32)> = Vec::new();
        for (ai, ((anchor, is_front, _), tile_regs)) in approach_tiles
            .iter()
            .zip(&approach_tile_regions)
            .enumerate()
        {
            let mut uis: Vec<usize> = (0..available.len())
                .filter(|&ui| {
                    let urid = unit_regions[ui];
                    urid != 0 && tile_regs.iter().any(|&(_, trid)| trid == urid)
                })
                .collect();
            if uis.len() < 2 {
                continue;
            }
            uis.sort_by_key(|&ui| {
                let u = available[ui];
                (
                    optimistic_min_turns(u, *anchor),
                    u.pos.distance(*anchor),
                    u.id,
                )
            });
            let second_opt = optimistic_min_turns(available[uis[1]], *anchor);
            let second_dist = available[uis[1]].pos.distance(*anchor);
            candidate_approaches.push((ai, *anchor, *is_front, uis, second_opt, second_dist));
        }

        if candidate_approaches.is_empty() {
            let mut any_inc = false;
            for &ui in &connected_unit_indices {
                match check_lone_mounted_raid(available[ui], unit_regions[ui]) {
                    CallReadiness::Credible => return CallReadiness::Credible,
                    CallReadiness::Inconclusive => any_inc = true,
                    CallReadiness::Unreachable => {}
                }
            }
            return if any_inc {
                CallReadiness::Inconclusive
            } else {
                CallReadiness::Unreachable
            };
        }

        candidate_approaches.sort_by_key(|&(_, anchor, is_front, _, second_opt, second_dist)| {
            (!is_front, second_opt, second_dist, anchor)
        });

        let untested_approach_plausible = candidate_approaches
            .iter()
            .skip(2)
            .any(|&(_, _, _, _, second_opt, _)| second_opt <= budget);

        let mut any_inconclusive = false;
        for (ai, anchor, _, uis, _, _) in candidate_approaches.into_iter().take(2) {
            let tile_regs = &approach_tile_regions[ai];
            let mut succeeded = 0usize;
            let mut inconclusive_units = 0usize;
            // Record `(tested_pos, tested_dest, tested_region, exact_steps)` from our <=3 tested
            // units so untested units standing on explored passable ground nearby get a tighter
            // triangle-inequality step lower bound against the tested approach tile (zero extra
            // path queries).
            let mut tested_bounds: Vec<(Hex, Hex, u32, i32)> = Vec::new();

            for &ui in uis.iter().take(3) {
                let u = available[ui];
                let urid = unit_regions[ui];
                if optimistic_min_turns(u, anchor) > budget {
                    continue;
                }
                let Some(&(dest, _)) = tile_regs
                    .iter()
                    .filter(|&&(_, trid)| trid == urid)
                    .min_by_key(|&&(h, _)| (u.pos.distance(h), h))
                else {
                    continue;
                };
                let key = crate::scripted::AlliedRouteKey {
                    projected_enemy: Some(target),
                    unit: u.id,
                    goal: dest,
                };
                let res = self.allied_route_budget.borrow_mut().query(key, || {
                    let regs = region_rc.borrow();
                    projected.movement_path_with_region(
                        regs.labels(),
                        urid,
                        can_embark,
                        u.pos,
                        dest,
                    )
                });
                match res {
                    Err(()) => {
                        any_inconclusive = true;
                        break;
                    }
                    Ok(None) => {}
                    Ok(Some(path)) => {
                        tested_bounds.push((u.pos, dest, urid, path.len() as i32));
                        if let Some((turns, unknown)) = simulate_path_turns(u, &path)
                            && turns <= budget
                        {
                            if unknown == 0 {
                                succeeded += 1;
                                if succeeded >= 2 {
                                    return CallReadiness::Credible;
                                }
                            } else {
                                inconclusive_units += 1;
                            }
                        }
                    }
                }
            }
            let regs_for_lb = region_rc.borrow();
            let labels = regs_for_lb.labels();
            let straight_line_passable = |from: Hex, to: Hex, rid: u32| -> bool {
                let d = from.distance(to);
                if d == 0 {
                    return true;
                }
                if d > 8 {
                    return false;
                }
                let mut cur = from;
                for _ in 0..d {
                    let next = cur
                        .ring(1)
                        .into_iter()
                        .min_by_key(|&h| (h.distance(to), h))
                        .unwrap();
                    let Some(idx) = projected.index(next) else {
                        return false;
                    };
                    if labels.get(idx).copied() != Some(rid) {
                        return false;
                    }
                    let Some(t) = projected.tile(next) else {
                        return false;
                    };
                    if !t.explored
                        || t.terrain.is_some_and(|ter| {
                            projected.rule_experiments.embarked_on(ter)
                                || matches!(ter, legatum_core::Terrain::Mountains)
                        })
                    {
                        return false;
                    }
                    cur = next;
                }
                cur == to
            };
            let untested_units_plausible = uis
                .iter()
                .skip(3)
                .filter(|&&ui| {
                    let u = available[ui];
                    let urid = unit_regions[ui];
                    let mut min_steps = (u.pos.distance(anchor) - 2).max(0);
                    for &(tpos, _tdest, trid, tsteps) in &tested_bounds {
                        if trid == urid && straight_line_passable(tpos, u.pos, urid) {
                            // Estimate a step lower bound from the tested unit's route to its
                            // chosen approach tile (`tdest`), with `dest_slack = 4` allowing for
                            // different ring 1..=2 endpoints around `anchor`.
                            let k = tpos.distance(u.pos);
                            let dest_slack = 4;
                            min_steps = min_steps.max(tsteps - k - dest_slack);
                        }
                    }
                    min_turns_for_steps(u, min_steps) <= budget
                })
                .count();
            drop(regs_for_lb);
            if succeeded + inconclusive_units >= 2
                || succeeded + inconclusive_units + untested_units_plausible >= 2
            {
                any_inconclusive = true;
            }
        }

        if !any_inconclusive && !untested_approach_plausible {
            for &ui in &connected_unit_indices {
                match check_lone_mounted_raid(available[ui], unit_regions[ui]) {
                    CallReadiness::Credible => return CallReadiness::Credible,
                    CallReadiness::Inconclusive => return CallReadiness::Inconclusive,
                    CallReadiness::Unreachable => {}
                }
            }
            CallReadiness::Unreachable
        } else {
            CallReadiness::Inconclusive
        }
    }

    /// Gene `peace_own_danger`: the danger a Peace with `team` would actually remove. Level 1:
    /// Normal's local test of `endangered`, counting only `team`'s units (its army within five
    /// hexes of a city outweighs our units within two and half the city). Level 2: that army must outweigh everything of ours within the same five hexes and
    /// half the city: one shooter beside an empty town, while our army fights that same enemy
    /// nearby, is the war we chose, not a reason to end it. A city's low HP is no danger by
    /// itself: it already weakens `city_power`, and a city we just took and wore down ourselves
    /// is safe while the army that holds it outweighs the enemy beside it.
    pub(crate) fn endangered_by(&self, team: TeamId) -> bool {
        let v = self.view();
        let wide = self.decisions.peace_own_danger >= 2;
        v.teams_at_war(v.team, team)
            && self.ctx.own_cities.iter().any(|c| {
                let near = |e: &legatum_core::view::UnitView| {
                    e.military
                        && !e.owner.is_barbarian()
                        && v.team_of(e.owner) == team
                        && e.pos.distance(c.pos) <= 5
                        && self.ctx.enemy_reachable(e, c.pos)
                };
                let pressure: i32 = self
                    .ctx
                    .enemy_units
                    .iter()
                    .filter(|e| near(e))
                    .map(|e| crate::analysis::threat_power(v, e))
                    .sum();
                if pressure == 0 {
                    return false;
                }
                if !wide {
                    return pressure
                        > self.local_defense(c) + crate::analysis::city_power(v, c) / 2;
                }
                let ours: i32 = self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| {
                        u.military && u.kind != UnitKind::Scout && u.pos.distance(c.pos) <= 5
                    })
                    .map(|u| {
                        crate::analysis::defense_power(v, u)
                            .max(crate::analysis::attack_power(v, u))
                    })
                    .sum();
                pressure > ours + crate::analysis::city_power(v, c) / 2
            })
    }

    /// Gene `peace_own_danger`: the escape valve. A city at <=50% HP (or Constantinople Walls
    /// <=60% on Normal — strictest tier vs <75% repair in `byzantium.rs` and <80% war veto in
    /// `win_plan.rs`) with enemies beside it that outweigh local defense is about to fall.
    pub(crate) fn collapsing(&self) -> bool {
        self.ctx
            .own_cities
            .iter()
            .any(|c| self.falling(c, self.byz_capital_riders(c) > 0, || self.local_defense(c)))
    }

    /// `collapsing` for one city, ours or a teammate's: `riders` if a Byzantine empire's other
    /// cities fall with it, `defense` the military power beside it.
    pub(crate) fn falling(
        &self,
        c: &legatum_core::view::CityView,
        riders: bool,
        defense: impl FnOnce() -> i32,
    ) -> bool {
        let v = self.view();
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
                        && v.at_war(v.me, e.owner)
                        && e.pos.distance(c.pos) <= radius
                })
                .map(|e| crate::analysis::threat_power(v, e))
                .sum::<i32>()
                > defense()
    }

    /// Diagnostics (`PeaceDiagnosis::danger`): the cities `endangered` weighs.
    fn danger_cities(&self, against: TeamId) -> Vec<(u32, i32, i32, i32, i32, i32, bool)> {
        let v = self.view();
        self.ctx
            .own_cities
            .iter()
            .filter_map(|c| {
                let near = |e: &legatum_core::view::UnitView| {
                    e.military
                        && !e.owner.is_barbarian()
                        && e.pos.distance(c.pos) <= 5
                        && self.ctx.enemy_reachable(e, c.pos)
                };
                let pressure: i32 = self
                    .ctx
                    .enemy_units
                    .iter()
                    .filter(|e| near(e))
                    .map(|e| crate::analysis::threat_power(v, e))
                    .sum();
                let theirs: i32 = self
                    .ctx
                    .enemy_units
                    .iter()
                    .filter(|e| near(e) && v.team_of(e.owner) == against)
                    .map(|e| crate::analysis::threat_power(v, e))
                    .sum();
                (pressure > 0).then(|| {
                    (
                        c.id.0,
                        c.hp,
                        c.max_hp,
                        pressure,
                        self.local_defense(c) + crate::analysis::city_power(v, c) / 2,
                        theirs,
                        c.detail.as_ref().is_some_and(|d| d.resistance > 0),
                    )
                })
            })
            .collect()
    }

    pub(crate) fn endangered(&self) -> bool {
        let v = self.view();
        let enemies: Vec<_> = v
            .standings
            .iter()
            .filter(|s| {
                v.teams_at_war(v.team, s.team)
                    && v.players.iter().any(|p| p.team == s.team && p.alive)
            })
            .collect();
        if self.normal_defense() {
            // A stronger rival on another front is the reason to cooperate, not
            // evidence that our own cities are about to fall. Use visible local
            // pressure when deciding whether survival requires a separate peace.
            return !enemies.is_empty()
                && self.ctx.own_cities.iter().any(|c| {
                    let pressure: i32 = self
                        .ctx
                        .enemy_units
                        .iter()
                        .filter(|e| {
                            e.military
                                && !e.owner.is_barbarian()
                                && e.pos.distance(c.pos) <= 5
                                && self.ctx.enemy_reachable(e, c.pos)
                        })
                        .map(|e| crate::analysis::threat_power(v, e))
                        .sum();
                    pressure > 0
                        && (c.hp <= 100
                            || pressure
                                > self.local_defense(c) + crate::analysis::city_power(v, c) / 2)
                });
        }
        !enemies.is_empty()
            && (v
                .cities
                .iter()
                .any(|c| v.team_of(c.owner) == v.team && c.hp <= 100)
                || strength(v, v.team) * 100
                    < enemies
                        .iter()
                        .map(|s| strength(v, s.team))
                        .max()
                        .unwrap_or(0)
                        * 80)
    }

    /// Project permissions for this pair only. Reserve home defenders exactly as the
    /// military planner does; an army committed to garrisons is not an invasion force.
    pub(crate) fn diplomatic_campaign(&self, against: TeamId) -> Option<Hex> {
        // Fast rollout policy: no prospective war planners.
        if self.fast >= 1 {
            return None;
        }
        // Pure for the pass (view, knobs and memoized conquest city): computed once per team.
        if let Some(hit) = self.diplomatic_campaigns.borrow().get(&against) {
            return *hit;
        }
        let out = self.diplomatic_campaign_uncached(against);
        self.diplomatic_campaigns.borrow_mut().insert(against, out);
        out
    }

    fn diplomatic_campaign_uncached(&self, against: TeamId) -> Option<Hex> {
        // Cases where the prospective planner's `campaign_target_for` must return None,
        // checked before building it: a faction that never sieges, no known city of theirs,
        // no city of ours, or no possible army (it marches only healthy military units, at
        // least two, one of them melee: `available_campaign`).
        let v = self.view();
        let marching = || {
            self.ctx
                .own_units
                .iter()
                .filter(|u| u.military && u.kind != UnitKind::Scout && u.hp >= self.march_min_hp())
        };
        if self.decisions.campaign_contain_only > 0
            || self.ctx.own_cities.is_empty()
            || !v
                .cities
                .iter()
                .any(|c| !c.owner.is_barbarian() && v.team_of(c.owner) == against)
            || marching().count() < 2
            || !marching().any(|u| crate::composition::charges(u.kind))
        {
            return None;
        }
        if self.conquest_city().is_some()
            && !self.view().teams_at_war(self.view().team, against)
            && self.diplomatic_target() != Some(against)
            && !self.conquest_ready(against)
        {
            return None;
        }
        let mut prospective = self.view().clone();
        prospective
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(self.view().team, against))?
            .state = RelationState::War;
        let mut planner =
            Planner::prospective(&prospective, &self.ctx, self.knobs, self.faction, self.seed);
        // Rivals other than `against` keep their relation with us, so their reach is ours.
        planner.shared_routes = Some(self.shared_routes.unwrap_or(&self.declaration_routes));
        planner.shared_regions = Some(self.shared_regions.unwrap_or(&self.prospective_regions));
        planner.shared_walk_turns =
            Some(self.shared_walk_turns.unwrap_or(&self.assault_walk_turns));
        planner.opponents = self.opponents;
        planner.strategy = self.strategy;
        if self.normal_defense() {
            planner.difficulty = self.difficulty;
            planner.prepare_normal_defense();
        }
        let target = planner.available_campaign(against)?;
        if self.normal_defense()
            && self
                .view()
                .cities
                .iter()
                .any(|c| c.pos == target && legatum_core::city_fires(c))
            && self.diplomatic_target() != Some(against)
            && !self.view().teams_at_war(self.view().team, against)
        {
            // A nominal strength advantage does not fund a siege. Starting an
            // optional war with only infantry pins that army outside city fire
            // and leaves another neighbour free to attack home. Retaliation,
            // containment and the separately planned Sparta expedition keep
            // their own urgency and legality checks.
            let shooters = planner
                .ctx
                .own_units
                .iter()
                .filter(|u| {
                    crate::composition::shooter_only(u.kind, u.ranged)
                        && u.hp >= self.decisions.recover_hp
                        && !planner.has_acted(u.id)
                        && planner.ctx.reachable(u.pos, target)
                })
                .count();
            if shooters < 2 {
                return None;
            }
        }
        Some(target)
    }

    /// Whether Normal AI has a live local counterattack opportunity on a damaged nearby city of
    /// `against` (so a routine peace offer should not restore its HP while our units can retake it).
    fn counterattack_on_damaged_city(&self, against: TeamId) -> bool {
        self.difficulty == legatum_core::AiDifficulty::Normal
            && self.ctx.enemy_cities.iter().any(|city| {
                city.visible
                    && self.view().team_of(city.owner) == against
                    && city.hp * 2 <= city.max_hp
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|home| home.pos.distance(city.pos) <= 6)
                    && self.ctx.own_units.iter().any(|u| {
                        u.military
                            && crate::composition::charges(u.kind)
                            && u.hp >= 50
                            && u.pos.distance(city.pos) <= 3
                    })
                    && self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| u.military && u.hp >= 50 && u.pos.distance(city.pos) <= 3)
                        .count()
                        >= 2
            })
    }

    /// Normal AI has suffered a sharp war reversal against `against`: heavily outnumbered on this
    /// front (`war_balance <= 55%`) with enemy military units advancing toward our cities (within
    /// 8 hexes) or already endangering/damaging them, and no viable immediate strike or
    /// counterattack on a damaged enemy city.
    pub(crate) fn severe_war_reversal(&self, against: TeamId) -> bool {
        let v = self.view();
        if self.difficulty != legatum_core::AiDifficulty::Normal
            || !v.teams_at_war(v.team, against)
            || self.war_balance(against) > 55
            || self.strike_against(against).is_some()
            || self.counterattack_on_damaged_city(against)
        {
            return false;
        }
        if self.endangered_by(against) || self.collapsing() {
            return true;
        }
        self.ctx.own_cities.iter().any(|c| {
            let mut advancing_count = 0usize;
            let mut advancing_power = 0i32;
            for e in self.ctx.enemy_units.iter().filter(|e| {
                e.military
                    && !e.owner.is_barbarian()
                    && v.team_of(e.owner) == against
                    && c.pos.distance(e.pos) <= 8
                    && self.ctx.enemy_reachable(e, c.pos)
            }) {
                advancing_count += 1;
                advancing_power += crate::analysis::threat_power(v, e);
            }
            if advancing_count < 2 {
                return false;
            }
            let local_ours: i32 = self
                .ctx
                .own_units
                .iter()
                .filter(|u| u.military && u.kind != UnitKind::Scout && c.pos.distance(u.pos) <= 8)
                .map(|u| {
                    crate::analysis::defense_power(v, u).max(crate::analysis::attack_power(v, u))
                })
                .sum();
            advancing_power > local_ours
        })
    }

    pub(crate) fn wants_peace(&self, against: TeamId) -> bool {
        self.wants_peace_why(against).0
    }

    pub(crate) fn visible_home_threats(
        &self,
        against: TeamId,
    ) -> impl Iterator<Item = legatum_core::UnitId> + '_ {
        self.ctx
            .enemy_units
            .iter()
            .filter(move |u| {
                u.military
                    && self.view().team_of(u.owner) == against
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|c| c.pos.distance(u.pos) <= 3)
            })
            .map(|u| u.id)
    }

    pub(crate) fn peace_unit_pressure(&self, against: TeamId, order: Option<&Order>) -> i32 {
        let visible = self.visible_home_threats(against);
        let fresh = matches!(order, Some(Order::RespondToProposal { proposal, .. })
            if self.view().diplomacy.proposals.iter().any(|p| p.id == *proposal
                && p.needs.contains(&self.view().team) && self.fresh_peace_reply(p, against)));
        if !fresh {
            return visible.count() as i32 * 15;
        }
        let mut units: BTreeSet<_> = visible.collect();
        let plan = &self.campaigns.plan;
        if plan
            .front_states
            .get(&against)
            .is_some_and(|&(turn, _)| turn + 1 == self.view().turn)
            && let Some(previous) = plan.home_threats.get(&against)
        {
            units.extend(previous);
        }
        // Observations can still be available when the planner has no previous turn.
        units.extend(
            self.ctx
                .remembered_threats
                .iter()
                .filter(|o| {
                    self.view().team_of(o.owner) == against
                        && o.seen_turn + 1 == self.view().turn
                        && self
                            .ctx
                            .own_cities
                            .iter()
                            .any(|c| c.pos.distance(o.pos) <= 3)
                })
                .map(|o| o.unit),
        );
        units.len() as i32 * 15
    }

    /// `wants_peace` with the gate that decided it (diagnostics: `peace_diagnosis`).
    pub(crate) fn wants_peace_why(&self, against: TeamId) -> (bool, &'static str) {
        self.peace_decision(against, None)
    }

    fn peace_decision(&self, against: TeamId, order: Option<&Order>) -> (bool, &'static str) {
        let danger_from_party = self.endangered_by(against);
        let reversal = self.severe_war_reversal(against);
        let acute_danger = danger_from_party || reversal;
        // Deterministic public coalition pact / Victory-Hold Peace guard (`runaway.rs`).
        // Must take precedence over the walled-opening shortcuts so Normal Rome/Sparta never
        // proposes a Peace against a launched pact target or Victory Holder that
        // `response_base_score` privately vetoes.
        if self.coalition_pact_or_hold_refuses_peace(against) {
            return (false, "coalition pact or victory hold");
        }
        if self.rome_walled_peace(against) || self.rome_walled_no_siege_peace(against) {
            return (true, "Roman victim walled");
        }
        // Gene `rome_opening_finish`: the opening's victim gets no Peace while it runs.
        if self.rome_finish_refuses_peace(against) {
            return (false, "Roman opening victim");
        }
        if self.rome_second_refuses_peace(against) {
            return (false, "Roman second war open city");
        }
        // Gene `operations`: a committed strike on this team refuses Peace while it runs.
        if self.operation_refuses_peace(against) {
            return (false, "committed operation");
        }
        // Gene `runaway_coalition` bit 1: no Peace with a runaway leader (`runaway.rs`).
        if self.runaway_refuses_peace(against) {
            return (false, "runaway leader");
        }
        if self.decisions.vp_peace == 0 {
            if crate::hold::rival_hold_of(self.view(), against).is_some() {
                return (false, "rival holds");
            }
        } else if self.vp_peace_cost(against) > self.vp_war_loss(against) {
            return (false, "VP cost of peace");
        }
        if self.mission_peace() && crate::hold::rival_hold_of(self.view(), against).is_none() {
            return (true, "Peace mission");
        }
        if self.mission_settles(against)
            && crate::hold::rival_hold_of(self.view(), against).is_none()
        {
            return (true, "Mission waits for Peace");
        }
        if !acute_danger && self.mission_holds_out(against) {
            return (false, "Mission holds a city");
        }
        if self.difficulty == legatum_core::AiDifficulty::Normal
            && pending_outgoing_call_in(self.view(), against)
            && !self.caller_commitment_exempt(against, coalition_disengage(self.view(), against))
        {
            return (false, "pending ally call");
        }
        if self.view().cities.iter().any(|city| {
            self.view().team_of(city.owner) == against
                && (self.sparta_open_followup(city) || self.sparta_chain_target(city))
        }) {
            return (false, "Sparta follow-up city");
        }
        // Gene `peace_redeclare`: not a Peace the next campaign would break (`plan.rs`).
        // Gene `dead_war_peace`: no plan would declare a dead war again.
        if !reversal
            && self.routed_plan().is_some()
            && self.peace_would_be_broken(against)
            && self.dead_war(against).is_none()
            && self.settle_pull(against).is_none()
        {
            return (false, "peace would be broken");
        }
        if !acute_danger {
            let continuation = self.leader_peace_continuation_value(against);
            let recovery: i32 = 25
                + self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| u.military)
                    .map(|u| (100 - u.hp).max(0) / 4)
                    .sum::<i32>();
            if continuation > recovery {
                return (false, "leader campaign continues");
            }
        }
        if self.decisions.rival_redeclare_percent > 0 && !acute_danger {
            let risk = self.rival_redeclare_permille(against)
                * (self.plan_horizon() - legatum_core::diplomacy::PEACE_TRUCE_TURNS as i32).max(0)
                / self.plan_horizon()
                / 10;
            let healing: i32 = self
                .ctx
                .own_units
                .iter()
                .filter(|u| u.military)
                .map(|u| (100 - u.hp).max(0) / 4)
                .sum();
            let home_pressure = self.peace_unit_pressure(against, order)
                + self.ctx.own_cities.iter().filter(|c| c.hp <= 100).count() as i32 * 20;
            if risk > 25 + healing + home_pressure {
                return (false, "rival would redeclare");
            }
        }
        // Normal's plan decides: it ends every war except the one it fights (`plan.rs`).
        if let Some(plan) = self.routed_plan() {
            // Gene `peace_own_danger`: toward the enemy the plan fights, pressure from a third
            // war is no reason for this Peace (it would not remove that pressure).
            if self.decisions.peace_own_danger > 0
                && self.normal_defense()
                && plan.kind.war_target() == Some(against)
                && self.persists_against(against)
            {
                return (
                    self.endangered_by(against) || self.collapsing() || reversal,
                    "plan fights this enemy (own danger)",
                );
            }
            return (
                acute_danger || plan.kind.war_target() != Some(against),
                if plan.kind.war_target() == Some(against) {
                    "plan fights this enemy"
                } else {
                    "plan fights elsewhere"
                },
            );
        }
        if !reversal
            && self.campaigns.active.as_ref().is_some_and(|campaign| {
                self.view().cities.iter().any(|c| {
                    c.id == campaign.target
                        && self.view().team_of(c.owner) == against
                        && campaign.expected_value > 0
                })
            })
        {
            return (false, "active campaign");
        }
        if !self.campaign_withdraw.is_empty() {
            return (true, "campaign withdrawn");
        }
        // A locally forecastable city capture is a live war objective even when an
        // opening or tactical pass has not yet recorded its campaign. Do not let a
        // different diplomacy score end that favorable siege.
        if !danger_from_party
            && self.ctx.enemy_cities.iter().any(|city| {
                if !city.visible || self.view().team_of(city.owner) != against {
                    return false;
                }
                let committed = self.campaign_force(city);
                self.campaign_siege_estimate(city, &committed)
                    .is_some_and(|(turns, _)| {
                        self.campaign_value(city, &committed) > 0
                            && self.campaign_deadline().is_none_or(|deadline| {
                                deadline > self.view().turn.saturating_add(turns.max(0) as u32)
                            })
                    })
            })
        {
            return (false, "forecast capture");
        }
        // A conqueror's damaged new city is a counterattack opportunity. Do not let a
        // routine peace offer restore its city HP while our local force can retake it.
        if self.counterattack_on_damaged_city(against) {
            return (false, "counterattack on damaged city");
        }
        if (self.persist_conquest(against) || self.strike_against(against).is_some())
            && !acute_danger
        {
            return (false, "persist conquest or strike");
        }
        if self.normal_defense() && self.diplomatic_target() == Some(against) && !acute_danger {
            return (false, "diplomatic target");
        }
        let v = self.view();
        let age = v
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(v.team, against))
            .map_or(0, |r| v.turn.saturating_sub(r.effective_turn));
        (
            acute_danger
                || coalition_disengage(v, against)
                || (age
                    >= if self.strategy == Some(crate::Strategy::Rush) {
                        48
                    } else {
                        8
                    }
                    && strength(v, v.team) * 100 / strength(v, against).max(1) < 130),
            "no plan: age and strength",
        )
    }

    /// Public evidence that a signed Peace will be used as a short healing window.
    pub(crate) fn rival_redeclare_permille(&self, other: TeamId) -> i32 {
        let v = self.view();
        // A war joined on a strictly later turn than an ally's same-war relation
        // (`r.effective_turn < war.effective_turn`) is unambiguously an inherited
        // alliance join (`alliance_effects`) rather than a direct declaration on us.
        // On a same-turn declaration against an existing alliance, `crates/core`'s
        // `start_war_effects` writes identical `war_id`, `declarers`, and
        // `effective_turn` to both the direct target and its defending allies, and
        // `PlayerView` exposes no separate direct-target field. Conservatively keep
        // same-turn ties non-inherited so the direct victim never loses its +250
        // redeclaration-risk evidence (pre-existing defending allies keep it too).
        let inherited = v
            .diplomacy
            .relations
            .iter()
            .find(|r| {
                r.between(v.team, other) && r.state == RelationState::War && r.war_id.is_some()
            })
            .is_some_and(|war| {
                !war.declarers.contains(&v.team)
                    && legatum_core::diplomacy::side_of(&v.diplomacy.relations, v.team)
                        .iter()
                        .any(|x| {
                            *x != v.team
                                && v.diplomacy.relations.iter().any(|r| {
                                    r.between(*x, other)
                                        && r.state == RelationState::War
                                        && r.war_id == war.war_id
                                        && r.effective_turn < war.effective_turn
                                })
                        })
            });
        let declared_us = !inherited
            && v.diplomacy.relations.iter().any(|r| {
                r.between(v.team, other)
                    && r.state == RelationState::War
                    && r.declarers.contains(&other)
            });
        let past: u32 = self.opponents.map_or(0, |model| {
            model
                .rivals
                .values()
                .filter(|r| v.team_of(r.id) == other)
                .map(|r| r.declared_wars)
                .sum()
        });
        let at_border = v
            .units
            .iter()
            .filter(|u| {
                u.military
                    && v.team_of(u.owner) == other
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|c| c.pos.distance(u.pos) <= 6)
            })
            .count() as i32;
        let evidence =
            (150 * past.min(3) as i32 + 250 * i32::from(declared_us) + 150 * at_border.min(3))
                .min(900);
        evidence * self.decisions.rival_redeclare_percent / 100
    }

    pub(crate) fn leader_peace_continuation_value(&self, other: TeamId) -> i32 {
        if self.decisions.leader_peace_horizon == 0
            || self.strict_leader(90) != Some(other)
            || !self.view().teams_at_war(self.view().team, other)
        {
            return 0;
        }
        let invested = self
            .campaigns
            .active
            .as_ref()
            .filter(|c| {
                self.view()
                    .cities
                    .iter()
                    .any(|city| city.id == c.target && self.view().team_of(city.owner) == other)
            })
            .map_or(0, |c| c.expected_value.max(0));
        let forecast = self
            .campaign_against(other)
            .ok()
            .filter(|o| o.turns + o.march <= 10)
            .map_or(0, |o| o.odds);
        invested.max(forecast)
    }

    /// Units in newly closed borders take a legal step toward an exit before other planning.
    /// Reads `attack_view()` so units inside a rival's borders on a `DeclareWar` turn stay
    /// available for the assault instead of stepping back out.
    pub fn plan_egress(&mut self) {
        let egress_orders: Vec<(legatum_core::UnitId, Order)> = {
            let v = self.attack_view();
            let trapped: Vec<_> = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    !v.passage_allowed(u.owner, u.kind, v.tile(u.pos).and_then(|t| t.owner))
                })
                .collect();
            if trapped.is_empty() {
                return;
            }
            let mut map =
                legatum_core::state::Map::new(v.width, v.height, legatum_core::Terrain::Mountains);
            for (i, t) in v.tiles.iter().enumerate() {
                if let Some(terrain) = t.terrain {
                    map.tiles[i].terrain = terrain;
                }
            }
            trapped
                .into_iter()
                .map(|u| {
                    let open = |h| {
                        v.tile(h)
                            .is_some_and(|t| v.passage_allowed(v.me, u.kind, t.owner))
                    };
                    let exits = v.exit_distances(&map, open);
                    let destination = u
                        .pos
                        .neighbors()
                        .into_iter()
                        .filter(|h| map.move_cost(*h).is_some())
                        .filter(|h| {
                            legatum_core::path::border_step(&map, u.pos, *h, open, Some(&exits))
                        })
                        .filter(|h| {
                            !v.units.iter().any(|other| {
                                other.pos == *h
                                    && other.id != u.id
                                    && (!v.same_team(u.owner, other.owner)
                                        || other.military == u.military)
                            })
                        })
                        .min_by_key(|h| (exits[map.index(*h).expect("on map")], *h));
                    (
                        u.id,
                        destination.map_or(Order::SkipUnit { unit: u.id }, |to| Order::MoveUnit {
                            unit: u.id,
                            to,
                        }),
                    )
                })
                .collect()
        };
        for (id, order) in egress_orders {
            self.unit_order(id, order);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::view::TeamStanding;
    use legatum_core::{Faction, PlayerId, UnitKind};

    #[test]
    fn alliance_explanation_groups_the_signed_remainder() {
        let mut details = AllianceExplanation {
            notes: vec!["Proposer victory progress: 15%".into()],
            terms: vec![("Bonus", 2); 9],
        };
        details.terms.extend([("Cost", -7), ("Bonus", 3)]);
        let e = details.finish(Some(14));
        assert_eq!(e.reasons.len(), 12);
        let sum: i32 = e.reasons[1..11]
            .iter()
            .map(|r| r.rsplit_once(": ").unwrap().1.parse::<i32>().unwrap())
            .sum();
        assert_eq!(Some(sum), e.score);
        assert_eq!(e.reasons[10], "Other factors: -4");
        assert_eq!(e.reasons[11], "Final score 14; accept at zero or higher");
    }

    #[test]
    fn pre_hold_leader_cannot_buy_off_an_active_valuable_siege() {
        use crate::campaign::Campaign;
        use crate::plan::{Plan, PlanKind};
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(10, 6), 4)
            .unit(10, ME, UnitKind::Spearman, off(8, 6))
            .unit(11, ME, UnitKind::Spearman, off(8, 7))
            .build();
        v.turn = 40;
        let rival = v.team_of(ENEMY);
        v.diplomacy.legacy = false;
        v.standings = [(v.team, 3), (rival, 9)]
            .map(|(team, vp)| TeamStanding {
                team,
                members: vec![if team == v.team { ME } else { ENEMY }],
                vp,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: rival,
                state: RelationState::War,
                effective_turn: 20,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![v.team],
            });
        let wants_peace = |gene| {
            let mut p = Planner::new(
                &v,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.leader_peace_horizon = gene;
            p.decisions.rival_redeclare_percent = 0;
            // This test prices `leader_peace_horizon` alone.
            p.decisions.runaway_coalition = 0;
            p.decisions.vp_peace = 0;
            p.campaigns.active = Some(Campaign {
                target: legatum_core::CityId(2),
                start_turn: 35,
                committed: vec![legatum_core::UnitId(10), legatum_core::UnitId(11)],
                deadline: None,
                expected_value: 100,
                target_was_unwalled: true,
                target_owner: None,
            });
            p.campaigns.plan.active = Some(Plan {
                kind: PlanKind::Peace { with: rival },
                start_turn: 39,
                review_turn: 45,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            assert!(!p.endangered());
            p.wants_peace(rival)
        };
        assert!(wants_peace(0));
        assert!(!wants_peace(1));
    }

    #[test]
    fn a_capture_hold_keeps_the_war_that_declaring_again_would_cost_more_than_it_risks() {
        use crate::plan::{Plan, PlanKind};
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(1, ME, off(4, 6), 6)
            .city(2, ENEMY, off(14, 6), 3)
            .build();
        v.turn = 120;
        v.diplomacy.legacy = false;
        crate::fixture::set_armies(&mut v, &[(ME, 300), (ENEMY, 40)]);
        let against = v.team_of(ENEMY);
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: against,
                state: RelationState::War,
                effective_turn: 100,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![v.team],
            });
        let wants_peace = |gene: i32, hold: bool| {
            let mut p = Planner::new(
                &v,
                Knobs::for_faction(Faction::Mongols),
                Faction::Mongols,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.peace_redeclare = gene;
            p.decisions.dead_war_peace = 0;
            p.campaigns.plan.active = Some(Plan {
                kind: PlanKind::Peace { with: against },
                start_turn: 119,
                review_turn: 130,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            if hold {
                p.campaigns.held_capture = Some((legatum_core::CityId(2), Vec::new()));
            }
            assert!(!p.endangered());
            p.wants_peace(against)
        };
        // No hold: the quiet plan's Peace goes through, with the gene on or off.
        assert!(wants_peace(0, false) && wants_peace(2, false));
        // Holding a captured city: the gene keeps the war; off, the Peace is signed.
        assert!(wants_peace(0, true));
        assert!(!wants_peace(2, true));
    }

    #[test]
    fn peace_prices_a_rival_who_declared_and_kept_an_army_at_our_border() {
        use crate::plan::{Plan, PlanKind};
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(13, 6), 4)
            .unit(10, ME, UnitKind::Spearman, off(4, 6))
            .unit(11, ME, UnitKind::Spearman, off(5, 6))
            .unit(12, ME, UnitKind::Spearman, off(5, 7))
            .unit(20, ENEMY, UnitKind::Spearman, off(8, 6))
            .unit(21, ENEMY, UnitKind::Spearman, off(8, 7))
            .build();
        v.turn = 40;
        let rival = v.team_of(ENEMY);
        v.diplomacy.legacy = false;
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: rival,
                state: RelationState::War,
                effective_turn: 20,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![rival],
            });
        let wants_peace = |gene| {
            let mut p = Planner::new(
                &v,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.rival_redeclare_percent = gene;
            p.campaigns.plan.active = Some(Plan {
                kind: PlanKind::Peace { with: rival },
                start_turn: 39,
                review_turn: 45,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            assert!(!p.endangered());
            p.wants_peace(rival)
        };
        assert!(wants_peace(0));
        assert!(
            wants_peace(100),
            "a ten-turn truce removes the rival's re-declaration risk from this plan"
        );
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.decisions.rival_redeclare_percent = 0;
        p.campaign_withdraw = vec![legatum_core::UnitId(10)];
        let order = Order::ProposeTreaty {
            to: rival,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        p.decisions.peace_withdraw_price = 0;
        let flat = p
            .treaty_score(rival, TreatyKind::Peace, &order, &TreatyBudget::of(&v))
            .unwrap();
        p.decisions.peace_withdraw_price = 1;
        let healed = p
            .treaty_score(rival, TreatyKind::Peace, &order, &TreatyBudget::of(&v))
            .unwrap();
        assert_eq!(
            flat - healed,
            100,
            "a healthy withdrawn army needs no flat Peace prize"
        );
    }

    #[test]
    fn a_peace_plan_accepts_the_peace_the_score_would_refuse() {
        use crate::plan::{Plan, PlanKind};
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(14, 6), 3)
            .build();
        crate::fixture::set_armies(&mut v, &[(ME, 200), (ENEMY, 20)]);
        let enemy = v.team_of(ENEMY);
        let peace = Order::ProposeTreaty {
            to: enemy,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let score = |plan: Option<PlanKind>, gene: i32| {
            let mut p = Planner::new(&v, Knobs::new(50, 50, 50, 50, 100), Faction::Celts, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.peace_follows_plan = gene;
            p.campaigns.plan.searched = vec![PlanKind::Economy];
            p.campaigns.plan.active = plan.map(|kind| Plan {
                kind,
                start_turn: 1,
                review_turn: 10,
                reserve: 0,
                value: 0,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            p.treaty_score(enemy, TreatyKind::Peace, &peace, &TreatyBudget::of(&v))
        };
        let negative = score(Some(PlanKind::Economy), 1).expect("economy plan wants peace");
        assert!(
            negative < 0,
            "a far stronger army has little use for peace: {negative}"
        );
        assert_eq!(score(Some(PlanKind::Peace { with: enemy }), 1), Some(0));
        assert_eq!(
            score(Some(PlanKind::Peace { with: enemy }), 0),
            Some(negative),
            "the gene off restores the old score"
        );
        assert_eq!(score(Some(PlanKind::Contain { against: enemy }), 1), None);
    }

    #[test]
    fn sparta_can_choose_a_visible_unwalled_rival_before_war() {
        let mut v = ViewBuilder::new(28, 20)
            .faction(Faction::Sparta)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(11, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(4, 6))
            .unit(2, ME, UnitKind::Spearman, off(5, 6))
            .build();
        v.diplomacy.legacy = false;
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: TeamId(2),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
        v.diplomacy
            .actions
            .push(legatum_core::diplomacy::DiplomaticAction {
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
                order: Order::DeclareWar {
                    against: TeamId(2),
                    breach: false,
                },
                effective_turn: v.turn,
                cost: 0,
                blocked_reason: None,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
            });
        crate::fixture::set_armies(&mut v, &[(ME, 80), (ENEMY, 20)]);
        let target = |v: &PlayerView| {
            Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1)
                .sparta_iron_target()
        };
        assert_eq!(target(&v), Some(TeamId(2)));
        v.cities[1].visible = false;
        assert_eq!(
            target(&v),
            Some(TeamId(2)),
            "known city remains a target in fog"
        );
        let walled = ViewBuilder { view: v }.walled(2).build();
        assert_eq!(target(&walled), None, "early push avoids city fire");
    }

    #[test]
    fn optional_normal_war_requires_spare_ranged_support_but_containment_does_not() {
        let mut v = ViewBuilder::new(28, 20)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(11, 6), 3)
            .walled(2)
            .unit(1, ME, UnitKind::Pikeman, off(4, 6))
            .unit(2, ME, UnitKind::Pikeman, off(8, 6))
            .unit(3, ME, UnitKind::Pikeman, off(8, 5))
            .unit(4, ME, UnitKind::Pikeman, off(8, 4))
            .build();
        v.diplomacy.legacy = false;
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: TeamId(2),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: vec![],
            });
        let target = |v: &PlayerView, difficulty| {
            let mut p = Planner::new(v, Knobs::new(50, 80, 50, 50, 100), v.faction_of(ME), 1);
            p.difficulty = difficulty;
            p.diplomatic_campaign(TeamId(2))
        };
        assert!(target(&v, legatum_core::AiDifficulty::Easy).is_some());
        assert_eq!(target(&v, legatum_core::AiDifficulty::Normal), None);
        // An unwalled city cannot fire, so infantry alone may besiege it.
        let mut open = v.clone();
        open.cities[1].walls = false;
        assert!(target(&open, legatum_core::AiDifficulty::Normal).is_some());
        let with_support = ViewBuilder { view: v.clone() }
            .unit(5, ME, UnitKind::Archer, off(8, 7))
            .unit(6, ME, UnitKind::Archer, off(9, 7))
            .build();
        assert!(target(&with_support, legatum_core::AiDifficulty::Normal).is_some());
        v.standings = vec![
            TeamStanding {
                team: v.team,
                members: vec![ME, PlayerId(1)],
                vp: 4,
                target: 20,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(2),
                members: vec![ENEMY],
                vp: 9,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        assert!(
            target(&v, legatum_core::AiDifficulty::Normal).is_some(),
            "an imminent leader still warrants containment"
        );
    }

    #[test]
    fn normal_coalition_stays_against_distant_strength_but_can_save_an_overrun_home() {
        let mut v = ViewBuilder::new(28, 20)
            .city(1, ME, off(4, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(4, 6))
            .build();
        v.diplomacy.legacy = false;
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            });
        v.standings = vec![
            TeamStanding {
                team: v.team,
                members: vec![ME, PlayerId(1)],
                vp: 4,
                target: 20,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(2),
                members: vec![ENEMY],
                vp: 9,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        crate::fixture::set_armies(&mut v, &[(ME, 20), (ENEMY, 200)]);
        let peace = |v: &PlayerView, difficulty| {
            let mut p = Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 1);
            p.difficulty = difficulty;
            // The overrun-home escape of the ordinary gates; `runaway_coalition` refuses Peace
            // with a runaway even then (`runaway.rs` tests).
            p.decisions.runaway_coalition = 0;
            p.wants_peace(TeamId(2))
        };
        assert!(peace(&v, legatum_core::AiDifficulty::Easy));
        assert!(
            !peace(&v, legatum_core::AiDifficulty::Normal),
            "a distant army is not an overrun home"
        );
        let threatened = ViewBuilder { view: v }
            .unit(50, ENEMY, UnitKind::Pikeman, off(7, 6))
            .unit(51, ENEMY, UnitKind::Pikeman, off(7, 5))
            .unit(52, ENEMY, UnitKind::Pikeman, off(7, 7))
            .build();
        assert!(peace(&threatened, legatum_core::AiDifficulty::Normal));
    }

    #[test]
    fn containment_uses_public_growth_and_recent_aggression_not_peaceful_expansion() {
        let mut v = ViewBuilder::new(28, 20)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(10, 6), 3)
            .build();
        v.turn = 100;
        v.diplomacy.legacy = false;
        for p in &mut v.players {
            p.cities = if p.team == v.team {
                3
            } else if p.id == ENEMY {
                5
            } else {
                1
            };
        }
        v.standings = vec![
            TeamStanding {
                team: v.team,
                members: vec![ME, PlayerId(1)],
                vp: 6,
                target: 20,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(2),
                members: vec![ENEMY],
                vp: 3,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(3),
                members: vec![PlayerId(3)],
                vp: 3,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: TeamId(2),
                b: TeamId(3),
                state: RelationState::War,
                effective_turn: 90,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            });
        let target = |v: &PlayerView| {
            let mut p = Planner::new(
                v,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.diplomatic_target()
        };
        assert_eq!(coalition_target(&v), None, "no global VP alarm yet");
        assert_eq!(target(&v), Some(TeamId(2)));
        v.diplomacy.relations[0].declarers = vec![TeamId(3)];
        assert_eq!(
            target(&v),
            None,
            "growth by the defender is not evidence of aggression"
        );
        v.diplomacy.relations[0].declarers = vec![TeamId(2)];
        v.turn = 200;
        assert_eq!(target(&v), None, "old wars do not create a permanent enemy");
    }

    #[test]
    fn coalition_ties_have_no_target_and_can_select_self_without_attacking_self() {
        let mut v = ViewBuilder::new(4, 4).build();
        v.standings = vec![
            TeamStanding {
                team: TeamId(3),
                members: vec![PlayerId(3)],
                vp: 8,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(2),
                members: vec![ENEMY],
                vp: 8,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(0),
                members: vec![ME],
                vp: 7,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        // Two teams tied at 80%: a race, not a leader, so nobody is singled out by id.
        assert_eq!(coalition_target(&v), None);
        v.standings[1].vp = 9;
        assert_eq!(coalition_target(&v), Some(TeamId(2)));
        v.standings[2].vp = 9;
        assert_eq!(coalition_target(&v), None);
        v.standings[2].vp = 10;
        assert_eq!(coalition_target(&v), Some(TeamId(0)));
    }

    fn war(a: u8, b: u8) -> legatum_core::diplomacy::Relation {
        legatum_core::diplomacy::Relation {
            a: TeamId(a),
            b: TeamId(b),
            state: RelationState::War,
            effective_turn: 40,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(u32::from(a) * 10 + u32::from(b)),
            declarers: vec![TeamId(b)],
        }
    }

    /// Team 2 leads (8 of 10 VP); we are team 0 and team 3 is the potential partner.
    fn coalition_view(gold: i32, wars: &[(u8, u8)]) -> PlayerView {
        let mut v = ViewBuilder::new(4, 4).gold(gold).build();
        v.standings = [(0, 1), (2, 8), (3, 1)]
            .map(|(team, vp)| TeamStanding {
                team: TeamId(team),
                members: vec![PlayerId(team)],
                vp,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();
        v.diplomacy.legacy = false;
        v.diplomacy.relations = wars.iter().map(|(a, b)| war(*a, *b)).collect();
        v
    }

    fn planner_for(v: &PlayerView) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::India), Faction::India, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p
    }

    #[test]
    fn separate_peace_prices_only_the_named_enemy_alliance_member() {
        let unallied = coalition_view(500, &[(0, 2), (0, 3)]);
        let unallied_terms = planner_for(&unallied).peace_terms(TeamId(2), 10, 0, false);
        assert!(
            !unallied_terms
                .iter()
                .any(|(name, _)| *name == "separate alliance peace")
        );

        let mut v = unallied;
        let mut alliance = war(2, 3);
        alliance.state = RelationState::Alliance;
        alliance.war_id = None;
        v.diplomacy.relations.push(alliance);
        let terms = planner_for(&v).peace_terms(TeamId(2), 10, 0, false);
        assert!(terms.contains(&("separate alliance peace", 15)));
    }

    /// An ally's help in our war counts for what it can reach: all of it within 8 hexes of the
    /// enemy, none past 16.
    #[test]
    fn an_ally_that_cannot_reach_the_enemy_gives_little_help() {
        let reach = |ally_col: i32| {
            let v = ViewBuilder::new(30, 16)
                .city(1, ME, off(2, 6), 3)
                .city(2, ENEMY, off(20, 6), 3)
                .city(3, PlayerId(3), off(ally_col, 6), 3)
                .build();
            planner_for(&v).helper_reach_percent(TeamId(3), TeamId(2))
        };
        assert_eq!(reach(14), 100);
        assert!((1..100).contains(&reach(7)), "partial reach: {}", reach(7));
        assert_eq!(reach(2), 0);
    }

    /// Joining a war costs more with the new enemy's army at our gates, and with a campaign
    /// already under way against someone else.
    #[test]
    fn offensive_allies_are_optional_and_defensive_chains_do_not_join() {
        let mut v = ViewBuilder::new(48, 16)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(12, 6), 3)
            .city(3, PlayerId(3), off(18, 6), 3)
            .city(4, PlayerId(4), off(26, 6), 3)
            .city(5, PlayerId(5), off(32, 6), 3)
            .city(6, PlayerId(6), off(38, 6), 3)
            .build();
        let mut players = v.players.to_vec();
        for id in 4..=6 {
            let mut player = players[3].clone();
            player.id = PlayerId(id);
            player.team = TeamId(id);
            player.cities = 1;
            players.push(player);
        }
        v.players = players.into();
        v.diplomacy.legacy = false;
        let alliance = |a, b| legatum_core::diplomacy::Relation {
            a,
            b,
            state: RelationState::Alliance,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: Some(legatum_core::diplomacy::SecurityTreaty {
                id: a.0 as u32 * 10 + b.0 as u32,
                started_turn: 1,
                protected_until: 11,
                coalition_target: None,
            }),
            war_id: None,
            declarers: Vec::new(),
        };
        v.diplomacy.relations.extend([
            alliance(v.team, TeamId(2)),
            alliance(TeamId(2), TeamId(3)),
            alliance(TeamId(4), TeamId(5)),
            alliance(TeamId(5), TeamId(6)),
        ]);
        crate::fixture::set_armies(
            &mut v,
            &[
                (ME, 20),
                (ENEMY, 100),
                (PlayerId(3), 200),
                (PlayerId(4), 40),
                (PlayerId(5), 100),
                (PlayerId(6), 200),
            ],
        );
        assert_eq!(side_strength(&v, v.team), 320);
        assert_eq!(participating_strength(&v, v.team, TeamId(4), true, 50), 70);
        assert_eq!(
            participating_strength(&v, TeamId(4), v.team, false, 50),
            140
        );
    }

    #[test]
    fn an_inherited_war_costs_its_army_at_home_and_the_campaign_it_splits() {
        let cost = |enemy_units: bool, campaign: bool| {
            let mut b = ViewBuilder::new(30, 16)
                .city(1, ME, off(4, 6), 3)
                .city(2, ENEMY, off(24, 6), 3)
                .city(3, PlayerId(3), off(4, 12), 3)
                .unit(1, ME, UnitKind::Spearman, off(4, 7));
            if enemy_units {
                b = b.unit(2, ENEMY, UnitKind::Spearman, off(6, 6)).unit(
                    3,
                    ENEMY,
                    UnitKind::Spearman,
                    off(6, 7),
                );
            }
            let mut v = b.build();
            v.diplomacy.legacy = false;
            crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 80), (PlayerId(3), 50)]);
            let mut p = planner_for(&v);
            if campaign {
                p.campaigns.active = Some(crate::campaign::Campaign {
                    target: legatum_core::CityId(9),
                    start_turn: 1,
                    committed: vec![legatum_core::UnitId(1)],
                    deadline: None,
                    expected_value: 100,
                    target_was_unwalled: true,
                    target_owner: None,
                });
            }
            p.inherited_front_cost(TeamId(2))
        };
        let quiet = cost(false, false);
        assert_eq!(quiet, 0);
        assert!(cost(true, false) > quiet);
        assert!(cost(false, true) >= 20);
        assert!(cost(true, true) > cost(true, false));
    }

    /// Each team an Alliance adds to our side beyond a pair costs the `bloc_size_penalty` gene.
    #[test]
    fn alliance_prices_shared_vision_passage_and_free_exit() {
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(10, 6), 4)
            .build();
        v.turn = 40;
        v.economy.gold = 1000;
        let rival = v.team_of(ENEMY);
        v.diplomacy.legacy = false;
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: rival,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
        let order = Order::ProposeTreaty {
            to: rival,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let score = |price: bool| {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            if !price {
                p.decisions.ally_vision_cost = 0;
                p.decisions.ally_passage_cost = 0;
                p.decisions.ally_exit_discount_percent = 0;
            }
            p.treaty_score(rival, TreatyKind::Alliance, &order, &TreatyBudget::of(&v))
                .expect("affordable alliance")
        };
        assert!(score(true) < score(false));
    }

    #[test]
    fn a_bigger_bloc_costs_an_alliance_score() {
        let v = ViewBuilder::new(30, 16)
            .city(1, ME, off(2, 6), 3)
            .city(2, ENEMY, off(20, 6), 3)
            .city(3, PlayerId(3), off(10, 6), 3)
            .build();
        let mut v = v;
        v.diplomacy.legacy = false;
        let p = planner_for(&v);
        assert_eq!(p.bloc_size_cost(TeamId(3)), 0);
        let mut bigger = v.clone();
        bigger
            .diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: TeamId(2),
                b: TeamId(3),
                state: RelationState::Alliance,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
        let p = planner_for(&bigger);
        assert_eq!(p.bloc_size_cost(TeamId(3)), p.decisions.bloc_size_penalty);
    }

    #[test]
    fn anti_leader_alliance_waives_shared_vision_and_unrelated_bloc_size() {
        // Germany (ME, 7 cities) already allied to faraway Switzerland (PlayerId(4)), while
        // Byzantium (ENEMY, 6/10 VP) is the runaway coalition target and India (PlayerId(3))
        // borders Byzantium and proposes an Alliance.
        let mut v = ViewBuilder::new(40, 24)
            .city(1, ME, off(4, 6), 4)
            .city(2, ME, off(4, 10), 4)
            .city(3, ME, off(4, 14), 4)
            .city(4, ME, off(8, 6), 4)
            .city(5, ME, off(8, 10), 4)
            .city(6, ME, off(8, 14), 4)
            .city(7, ME, off(12, 10), 4)
            .city(8, ENEMY, off(18, 10), 5)
            .city(9, PlayerId(3), off(22, 10), 4)
            .build();
        for (id, team, pos) in [
            (PlayerId(4), TeamId(4), off(38, 22)),
            (PlayerId(5), TeamId(5), off(38, 2)),
        ] {
            let mut p = v
                .players
                .iter()
                .find(|p| p.id == PlayerId(3))
                .unwrap()
                .clone();
            p.id = id;
            p.name = format!("P{}", id.0);
            p.team = team;
            v.players.push(p);
            let mut city = v
                .cities
                .iter()
                .find(|c| c.owner == PlayerId(3))
                .unwrap()
                .clone();
            city.id = legatum_core::CityId(10 + u32::from(id.0));
            city.owner = id;
            city.pos = pos;
            v.cities.push(city);
        }
        for p in &mut v.players {
            p.cities = v.cities.iter().filter(|c| c.owner == p.id).count() as u32;
        }
        crate::fixture::set_armies(
            &mut v,
            &[
                (ME, 100),
                (ENEMY, 220),
                (PlayerId(3), 100),
                (PlayerId(4), 60),
                (PlayerId(5), 60),
            ],
        );
        v.turn = 167;
        v.economy.gold = 2000;
        v.diplomacy.legacy = false;
        let (me, leader, partner, existing_ally, far_rival) = (
            v.team,
            v.team_of(ENEMY),
            v.team_of(PlayerId(3)),
            v.team_of(PlayerId(4)),
            v.team_of(PlayerId(5)),
        );
        v.standings = [
            (me, ME, 3),
            (leader, ENEMY, 7),
            (partner, PlayerId(3), 2),
            (existing_ally, PlayerId(4), 2),
            (far_rival, PlayerId(5), 2),
        ]
        .map(|(team, member, vp)| TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
        let rel = |x, y, state| {
            let (a, b) = if x <= y { (x, y) } else { (y, x) };
            legatum_core::diplomacy::Relation {
                a,
                b,
                state,
                effective_turn: 40,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            }
        };
        v.diplomacy.relations = vec![
            rel(me, existing_ally, RelationState::Alliance),
            rel(me, partner, RelationState::Peace),
            rel(me, leader, RelationState::Peace),
            rel(partner, leader, RelationState::Peace),
            rel(me, far_rival, RelationState::Peace),
            rel(far_rival, leader, RelationState::Peace),
        ];
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p.diplomatic_target(), Some(leader));
        // Partner borders the runaway leader: Alliance size is waived despite unrelated existing ally.
        assert_eq!(
            p.bloc_size_cost(partner),
            0,
            "bloc size must be waived for a partner bordering the runaway leader"
        );
        // Faraway rival neither fighting nor within reach of the leader still pays bloc size.
        assert_eq!(
            p.bloc_size_cost(far_rival),
            p.decisions.bloc_size_penalty,
            "unrelated faraway partner must not get free bloc size"
        );
        // Anti-leader Alliance waives Shared vision and scores >= 0 (accepted).
        let order = Order::ProposeTreaty {
            to: partner,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let mut explanation = AllianceExplanation::default();
        let score = p
            .treaty_score_with_veto(
                partner,
                TreatyKind::Alliance,
                &order,
                &TreatyBudget::of(&v),
                Some(&mut explanation),
            )
            .expect("affordable anti-leader alliance");
        assert!(
            !explanation
                .terms
                .iter()
                .any(|(name, _)| *name == "Shared vision"),
            "Shared vision must be waived against a shared coalition target: {:?}",
            explanation.terms
        );
        assert!(
            score >= 0,
            "anti-leader alliance should be accepted, got {score}: {:?}",
            explanation.terms
        );
        // Without a coalition target or runaway threat, Shared vision still applies in peacetime.
        let mut peaceful = v.clone();
        crate::fixture::set_armies(
            &mut peaceful,
            &[
                (ME, 100),
                (ENEMY, 100),
                (PlayerId(3), 100),
                (PlayerId(4), 100),
                (PlayerId(5), 100),
            ],
        );
        peaceful.standings = [
            (me, ME, 2),
            (leader, ENEMY, 2),
            (partner, PlayerId(3), 2),
            (existing_ally, PlayerId(4), 2),
            (far_rival, PlayerId(5), 2),
        ]
        .map(|(team, member, vp)| TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
        let mut p_peace = Planner::new(
            &peaceful,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p_peace.difficulty = legatum_core::AiDifficulty::Normal;
        let mut peace_exp = AllianceExplanation::default();
        let _ = p_peace.treaty_score_with_veto(
            partner,
            TreatyKind::Alliance,
            &order,
            &TreatyBudget::of(&peaceful),
            Some(&mut peace_exp),
        );
        assert!(
            peace_exp
                .terms
                .iter()
                .any(|(name, val)| *name == "Shared vision" && *val < 0),
            "Shared vision penalty must remain active without a coalition target: {:?}",
            peace_exp.terms
        );

        // Peacetime smooth defensive_bloc ramp (3rd empire army 105..150 vs our 100, no coalition
        // target): Shared vision must NOT be waived and must not create a 35-point cliff.
        let peace_score_at = |third_army: i32| {
            let mut v_ramp = peaceful.clone();
            crate::fixture::set_armies(
                &mut v_ramp,
                &[
                    (ME, 100),
                    (ENEMY, third_army),
                    (PlayerId(3), 100),
                    (PlayerId(4), 100),
                    (PlayerId(5), 100),
                ],
            );
            let mut p_ramp = Planner::new(
                &v_ramp,
                Knobs::for_faction(Faction::Germany),
                Faction::Germany,
                1,
            );
            p_ramp.difficulty = legatum_core::AiDifficulty::Normal;
            let mut exp = AllianceExplanation::default();
            let s = p_ramp
                .treaty_score_with_veto(
                    partner,
                    TreatyKind::Alliance,
                    &order,
                    &TreatyBudget::of(&v_ramp),
                    Some(&mut exp),
                )
                .expect("peacetime ramp alliance");
            (s, exp)
        };
        let (s100, exp100) = peace_score_at(100);
        let (s105, exp105) = peace_score_at(105);
        let (_s150, exp150) = peace_score_at(150);
        for (label, exp) in [("100", &exp100), ("105", &exp105), ("150", &exp150)] {
            assert!(
                exp.terms
                    .iter()
                    .any(|(name, val)| *name == "Shared vision" && *val == -35),
                "peacetime army {label} must keep Shared vision (-35): {:?}",
                exp.terms
            );
        }
        assert!(
            s105 - s100 < 15,
            "peacetime army 100 -> 105 must not cause a Shared vision cliff: s100={s100}, s105={s105}"
        );

        // A partner allied to our coalition leader must NEVER get Shared vision waived.
        let mut leader_ally_v = v.clone();
        leader_ally_v
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(partner, leader))
            .unwrap()
            .state = RelationState::Alliance;
        let mut p_la = Planner::new(
            &leader_ally_v,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p_la.difficulty = legatum_core::AiDifficulty::Normal;
        let mut la_exp = AllianceExplanation::default();
        let _ = p_la.treaty_score_with_veto(
            partner,
            TreatyKind::Alliance,
            &order,
            &TreatyBudget::of(&leader_ally_v),
            Some(&mut la_exp),
        );
        assert!(
            la_exp
                .terms
                .iter()
                .any(|(name, val)| *name == "Shared vision" && *val == -35),
            "partner allied to the coalition leader must still pay Shared vision: {:?}",
            la_exp.terms
        );
    }

    /// A partner past 60% is still an ally against a leader ten points further ahead.
    #[test]
    fn a_runner_up_is_an_ally_against_a_leader_far_ahead() {
        let mut v = coalition_view(500, &[(0, 2), (2, 3)]);
        v.standings = [(0, 1), (2, 9), (3, 6)]
            .map(|(team, vp)| TeamStanding {
                team: TeamId(team),
                members: vec![PlayerId(team)],
                vp,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();
        let order = Order::ProposeTreaty {
            to: TeamId(3),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let score = |v: &PlayerView| {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.treaty_score(
                TeamId(3),
                TreatyKind::Alliance,
                &order,
                &TreatyBudget::of(v),
            )
        };
        assert!(score(&v).is_some_and(|s| s >= 0));
        // A partner at 70% (the leave threshold) is too close to winning itself.
        let mut close = v.clone();
        close.standings = [(0, 1), (2, 9), (3, 7)]
            .map(|(team, vp)| TeamStanding {
                team: TeamId(team),
                members: vec![PlayerId(team)],
                vp,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();
        assert_eq!(score(&close), None);
    }

    /// During an active rival VP hold, a Normal AI not yet at war with the holder still refuses
    /// an Alliance with a 70% partner that is already fighting the holder.
    #[test]
    fn coalition_alliance_refuses_near_winner_partner_during_rival_vp_hold() {
        // Team 3 (Sparta) is already at war with Team 2 (Aztecs); Team 0 (Celts, us) is not yet.
        let mut v = coalition_view(200, &[(2, 3)]);
        v.standings = [
            (0, 4, None),
            (
                2,
                10,
                Some(legatum_core::view::VictoryHold {
                    turns_held: 4,
                    turns_needed: 10,
                }),
            ),
            (3, 7, None),
        ]
        .map(|(team, vp, victory_hold)| TeamStanding {
            team: TeamId(team),
            members: vec![PlayerId(team)],
            vp,
            target: 10,
            victory_hold,
            fought: true,
        })
        .to_vec()
        .into();
        let order = Order::ProposeTreaty {
            to: TeamId(3),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Celts), Faction::Celts, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            treaty_upkeep(&v, TreatyKind::Alliance, TeamId(3)),
            0,
            "upkeep is waived when partner fights a VP holder"
        );
        assert_eq!(
            p.treaty_score(
                TeamId(3),
                TreatyKind::Alliance,
                &order,
                &TreatyBudget::of(&v)
            ),
            None,
            "a 70% partner is refused before our own declaration"
        );
    }
}

#[cfg(test)]
mod redeclare_risk_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::Faction;

    #[test]
    fn alliance_war_joins_do_not_count_as_direct_declaration_in_redeclare_risk() {
        use crate::opponents::OpponentAssessments;
        use legatum_core::PlayerId;
        use legatum_core::diplomacy::Relation;

        const THIRD: PlayerId = PlayerId(3);
        const FOURTH: PlayerId = PlayerId(4);
        const FIFTH: PlayerId = PlayerId(5);

        let rel =
            |a: u8, b: u8, state: RelationState, turn: u32, war_id: Option<u32>, decl: &[u8]| {
                Relation {
                    a: TeamId(a.min(b)),
                    b: TeamId(a.max(b)),
                    state,
                    effective_turn: turn,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id,
                    declarers: decl.iter().map(|t| TeamId(*t)).collect(),
                }
            };

        let eval = |relations: Vec<Relation>| -> (u32, i32) {
            let mut b = ViewBuilder::new(30, 16);
            let template = b.view.players[3].clone();
            for id in [4u8, 5] {
                let mut p = template.clone();
                p.id = PlayerId(id);
                p.team = TeamId(id);
                p.name = format!("P{id}");
                b.view.players.push(p);
            }
            let mut v = b
                .city(1, ME, off(4, 8), 3)
                .city(2, ENEMY, off(14, 8), 3)
                .city(3, THIRD, off(20, 4), 2)
                .city(4, FOURTH, off(20, 8), 2)
                .city(5, FIFTH, off(24, 8), 2)
                .build();
            v.diplomacy.legacy = false;
            v.diplomacy.relations = relations;
            v.turn = 20;
            let mut model = OpponentAssessments::default();
            model.update(&v);
            let declared = model.rivals[&ENEMY].declared_wars;
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
            p.opponents = Some(&model);
            p.decisions.rival_redeclare_percent = 100;
            (declared, p.rival_redeclare_permille(TeamId(2)))
        };

        // Two initiated wars by ENEMY (war_id 1 on THIRD at T10, war_id 2 on FOURTH at T12)
        // plus two alliance joins: ME joined war 1 via Alliance with THIRD at T15, and
        // FIFTH joined war 2 via Alliance with FOURTH at T12.
        let (declared, joined_later_risk) = eval(vec![
            rel(2, 3, RelationState::War, 10, Some(1), &[2]),
            rel(2, 4, RelationState::War, 12, Some(2), &[2]),
            rel(0, 3, RelationState::Alliance, 15, None, &[]),
            rel(4, 5, RelationState::Alliance, 8, None, &[]),
            rel(0, 2, RelationState::War, 15, Some(1), &[2]),
            rel(2, 5, RelationState::War, 12, Some(2), &[2]),
        ]);
        assert_eq!(declared, 2, "two initiated wars, not four");
        assert_eq!(
            joined_later_risk, 300,
            "joining ally keeps genuine past-war distrust (150 * 2) without phantom +250 direct-declaration penalty"
        );

        // Pre-existing alliance: ME and THIRD share the same war_id, declarers, and
        // effective_turn (T10). Because PlayerView cannot distinguish the direct victim
        // from a pre-existing defending ally on the same turn, the conservative policy
        // keeps +250 so the direct victim never loses justified redeclaration-risk evidence.
        let (declared, joined_same_turn_risk) = eval(vec![
            rel(2, 3, RelationState::War, 10, Some(1), &[2]),
            rel(2, 4, RelationState::War, 12, Some(2), &[2]),
            rel(0, 3, RelationState::Alliance, 5, None, &[]),
            rel(4, 5, RelationState::Alliance, 8, None, &[]),
            rel(0, 2, RelationState::War, 10, Some(1), &[2]),
            rel(2, 5, RelationState::War, 12, Some(2), &[2]),
        ]);
        assert_eq!(declared, 2);
        assert_eq!(
            joined_same_turn_risk, 550,
            "same-turn alliance tie conservatively retains +250 so direct victims never lose evidence"
        );

        // Original direct target: ENEMY declared on ME at T10, and ally THIRD joined later at T15.
        let (declared, direct_with_later_ally_risk) = eval(vec![
            rel(0, 2, RelationState::War, 10, Some(1), &[2]),
            rel(2, 4, RelationState::War, 12, Some(2), &[2]),
            rel(0, 3, RelationState::Alliance, 15, None, &[]),
            rel(2, 3, RelationState::War, 15, Some(1), &[2]),
        ]);
        assert_eq!(declared, 2);
        assert_eq!(
            direct_with_later_ally_risk, 550,
            "original direct target keeps +250 direct-declaration evidence (150 * 2 + 250)"
        );

        // Solo direct target with no ally in the war.
        let (declared, solo_direct_risk) = eval(vec![
            rel(0, 2, RelationState::War, 10, Some(1), &[2]),
            rel(2, 4, RelationState::War, 12, Some(2), &[2]),
        ]);
        assert_eq!(declared, 2);
        assert_eq!(solo_direct_risk, 550);
    }

    #[test]
    fn engine_alliance_war_joins_redeclare_risk_both_perspectives() {
        use crate::opponents::OpponentAssessments;
        use legatum_core::diplomacy::TreatyKind;
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::state::Map;
        use legatum_core::{
            Event, Faction, GameSetup, GameState, Hex, Order, PlayerId, Terrain, UnitKind,
            player_view, resolve_turn, rules, visibility,
        };
        use std::collections::BTreeMap;

        const VICTIM_A: PlayerId = PlayerId(0);
        const AGGRESSOR_B: PlayerId = PlayerId(1);
        const ALLY_C: PlayerId = PlayerId(2);

        let base_state = || -> GameState {
            let mut setup = GameSetup::all_ai(77);
            setup.width = 30;
            setup.height = 22;
            setup.players.truncate(3);
            for p in &mut setup.players {
                p.faction = Faction::India;
            }
            let mut s = blank_game(&setup, Map::new(30, 22, Terrain::Grassland));
            for (p, pos) in [
                (VICTIM_A, Hex::from_offset(4, 4)),
                (AGGRESSOR_B, Hex::from_offset(18, 4)),
                (ALLY_C, Hex::from_offset(4, 18)),
            ] {
                let settler = spawn_unit(&mut s, p, UnitKind::Settler, pos);
                rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            spawn_unit(&mut s, VICTIM_A, UnitKind::Scout, Hex::from_offset(16, 4));
            spawn_unit(&mut s, ALLY_C, UnitKind::Scout, Hex::from_offset(16, 6));
            s.turn = 20;
            for p in &mut s.players {
                p.gold = 1000;
            }
            visibility::update_explored(&mut s);
            let teams = s.teams();
            s.diplomacy.as_mut().unwrap().meet_all(&teams);
            s
        };

        let sign_alliance = |s: &GameState, from: PlayerId, to: PlayerId| -> GameState {
            let (s, _) = resolve_turn(
                s,
                &BTreeMap::from([(
                    from,
                    vec![Order::ProposeTreaty {
                        to: s.team_of(to),
                        kind: TreatyKind::Alliance,
                        gold: 0,
                        gold_per_turn: 0,
                        food_per_turn: 0,
                        resources: Vec::new(),
                    }],
                )]),
            );
            let proposal = s
                .diplomacy
                .as_ref()
                .unwrap()
                .proposals
                .iter()
                .find(|p| p.from == s.team_of(from) && p.to == s.team_of(to))
                .expect("alliance proposal")
                .id;
            let (s, events) = resolve_turn(
                &s,
                &BTreeMap::from([(
                    to,
                    vec![Order::RespondToProposal {
                        proposal,
                        accept: true,
                        explanation: None,
                    }],
                )]),
            );
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::TreatyActivated { .. })),
                "alliance must activate: {events:?}"
            );
            s
        };

        let declare_war = |s: &GameState, by: PlayerId, against: PlayerId| -> GameState {
            let (s, events) = resolve_turn(
                s,
                &BTreeMap::from([(
                    by,
                    vec![Order::DeclareWar {
                        against: s.team_of(against),
                        breach: false,
                    }],
                )]),
            );
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, Event::WarDeclared { .. })),
                "war must be declared: {events:?}"
            );
            s
        };

        let eval = |s: &GameState, viewer: PlayerId| -> (u32, i32) {
            let v = player_view(s, viewer);
            let mut model = OpponentAssessments::default();
            model.update(&v);
            let declared = model.rivals[&AGGRESSOR_B].declared_wars;
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.opponents = Some(&model);
            p.decisions.rival_redeclare_percent = 100;
            (declared, p.rival_redeclare_permille(s.team_of(AGGRESSOR_B)))
        };

        // 1. Same-turn declaration against a pre-existing alliance: A and C are allied first,
        //    then B directly declares war on A. Engine `start_war_effects` gives both (A, B)
        //    and (C, B) identical war_id, declarers, and effective_turn.
        let same_turn = sign_alliance(&base_state(), VICTIM_A, ALLY_C);
        let same_turn = declare_war(&same_turn, AGGRESSOR_B, VICTIM_A);
        let d = same_turn.diplomacy.as_ref().unwrap();
        let rel_ab = d.relation(TeamId(0), TeamId(1)).unwrap();
        let rel_cb = d.relation(TeamId(2), TeamId(1)).unwrap();
        assert_eq!(rel_ab.state, RelationState::War);
        assert_eq!(rel_cb.state, RelationState::War);
        assert_eq!(rel_ab.war_id, rel_cb.war_id);
        assert_eq!(rel_ab.declarers, rel_cb.declarers);
        assert_eq!(rel_ab.effective_turn, rel_cb.effective_turn);

        let (decl_a, risk_a) = eval(&same_turn, VICTIM_A);
        let (decl_c, risk_c) = eval(&same_turn, ALLY_C);
        assert_eq!(decl_a, 1, "A counts 1 distinct initiated war, not 2");
        assert_eq!(decl_c, 1, "C counts 1 distinct initiated war, not 2");
        assert_eq!(
            risk_a, 400,
            "direct victim A must retain +250 redeclaration-risk evidence (150 * 1 + 250)"
        );
        assert_eq!(
            risk_c, 400,
            "same-turn defending ally C conservatively retains +250 because PlayerView cannot distinguish A from C"
        );

        // 2. Later alliance join: B declares war on A first, then A and C sign an Alliance on
        //    later turns so C joins via `alliance_effects` with a strictly later effective_turn.
        let later_join = declare_war(&base_state(), AGGRESSOR_B, VICTIM_A);
        let later_join = sign_alliance(&later_join, VICTIM_A, ALLY_C);
        let d = later_join.diplomacy.as_ref().unwrap();
        let rel_ab = d.relation(TeamId(0), TeamId(1)).unwrap();
        let rel_cb = d.relation(TeamId(2), TeamId(1)).unwrap();
        assert_eq!(rel_ab.state, RelationState::War);
        assert_eq!(rel_cb.state, RelationState::War);
        assert_eq!(rel_ab.war_id, rel_cb.war_id);
        assert_eq!(rel_ab.declarers, rel_cb.declarers);
        assert!(
            rel_ab.effective_turn < rel_cb.effective_turn,
            "later join must have strictly later effective_turn: {} vs {}",
            rel_ab.effective_turn,
            rel_cb.effective_turn
        );

        let (decl_a, risk_a) = eval(&later_join, VICTIM_A);
        let (decl_c, risk_c) = eval(&later_join, ALLY_C);
        assert_eq!(decl_a, 1, "A counts 1 distinct initiated war, not 2");
        assert_eq!(decl_c, 1, "C counts 1 distinct initiated war, not 2");
        assert_eq!(
            risk_a, 400,
            "original victim A keeps +250 direct-declaration evidence when ally C joins later"
        );
        assert_eq!(
            risk_c, 150,
            "later-joining ally C drops phantom +250 while keeping genuine past-war distrust (150 * 1)"
        );
    }
}

#[cfg(test)]
mod multifront_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::diplomacy::{DiplomaticAction, Relation};
    use legatum_core::view::TeamStanding;
    use legatum_core::{CityId, Faction, PlayerId};

    fn multi_war_view(wars: &[u8], armies: &[(u8, i32)]) -> PlayerView {
        let mut v = ViewBuilder::new(30, 20)
            .city(1, ME, off(6, 10), 4)
            .city(2, PlayerId(1), off(12, 10), 3)
            .city(3, PlayerId(2), off(18, 10), 3)
            .city(4, PlayerId(3), off(12, 4), 3)
            .build();
        v.turn = 110;
        v.diplomacy.legacy = false;
        v.diplomacy.deals = true;
        v.diplomacy.relations.clear();
        v.diplomacy.actions.clear();
        for p in &mut v.players {
            let id = p.id.0;
            p.team = TeamId(id);
            p.faction = if id == 0 {
                Faction::Sparta
            } else {
                Faction::Egypt
            };
            p.alive = true;
            p.cities = 3;
            p.army = armies
                .iter()
                .find(|(pid, _)| *pid == id)
                .map_or(100, |(_, a)| *a);
            p.gold = 400;
        }
        v.standings = (0..4)
            .map(|id| TeamStanding {
                team: TeamId(id),
                members: vec![PlayerId(id)],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .collect::<Vec<_>>()
            .into();
        for other in 1..4u8 {
            let at_war = wars.contains(&other);
            v.diplomacy.relations.push(Relation {
                a: v.team,
                b: TeamId(other),
                state: if at_war {
                    RelationState::War
                } else {
                    RelationState::Peace
                },
                effective_turn: 30,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: at_war.then_some(other as u32),
                declarers: if at_war { vec![v.team] } else { Vec::new() },
            });
            v.diplomacy.actions.push(DiplomaticAction {
                order: if at_war {
                    Order::ProposeTreaty {
                        to: TeamId(other),
                        kind: TreatyKind::Peace,
                        gold: 0,
                        gold_per_turn: 0,
                        food_per_turn: 0,
                        resources: Vec::new(),
                    }
                } else {
                    Order::DeclareWar {
                        against: TeamId(other),
                        breach: false,
                    }
                },
                effective_turn: 60,
                blocked_reason: None,
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
                cost: 0,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
            });
        }
        v
    }

    #[test]
    fn declares_a_third_front_and_judges_each_war_pairwise() {
        // Already at war on two fronts, a third declaration is still made.
        let v_third = multi_war_view(&[1, 2], &[(0, 180), (1, 100), (2, 100), (3, 80)]);
        let mut p_third = Planner::new(
            &v_third,
            Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        p_third.difficulty = legatum_core::AiDifficulty::Normal;
        p_third.plan_routing = true;
        p_third.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(3),
                target: CityId(4),
            },
            start_turn: 60,
            review_turn: 65,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_third.plan_diplomacy();
        assert!(
            p_third
                .orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(3))),
            "a third front is not blocked"
        );

        // Deals winning_war / losing_war compare each war pairwise, not against all
        // enemies combined.
        let v_multi = multi_war_view(&[1, 2, 3], &[(0, 150), (1, 100), (2, 140), (3, 120)]);
        let p_multi = Planner::new(
            &v_multi,
            Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        assert!(
            p_multi.winning_war(TeamId(1)),
            "pairwise winning_war (150 >= 150% of 100)"
        );
        assert!(
            !p_multi.losing_war(TeamId(1)),
            "pairwise losing_war (not combined-enemy)"
        );
    }

    fn peace_proposal_from(from: TeamId, gold: i32) -> legatum_core::diplomacy::PeaceProposal {
        legatum_core::diplomacy::PeaceProposal {
            settlement: None,
            id: legatum_core::diplomacy::ProposalId(1),
            kind: TreatyKind::Peace,
            from,
            to: TeamId(0),
            proposer: PlayerId(from.0),
            created_turn: 110,
            respond_by: 112,
            relation_version: 1,
            gold,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: Vec::new(),
            needs: vec![TeamId(0)],
            required_teams: vec![from, TeamId(0)],
            explanation: None,
        }
    }

    #[test]
    fn normal_two_front_pragmatic_peace_tribute_and_guards() {
        let mut v = multi_war_view(&[1, 2], &[(0, 100), (1, 100), (2, 100), (3, 100)]);
        v.economy.gold = 600;
        v.players[0].gold = 600;
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.plan_routing = true;
        // Mark recent active fighting on Team 2's front (without endangering our city) so the
        // front is live rather than quiet.
        p.campaigns.plan.war_fights.insert(TeamId(2), v.turn - 1);
        p.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: CityId(2),
            },
            start_turn: 100,
            review_turn: 115,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });

        // Pairwise equal against secondary rival Team 2 (not losing_war, not winning_war).
        assert!(!p.losing_war(TeamId(2)));
        assert!(!p.winning_war(TeamId(2)));
        assert_eq!(p.two_front_truce_cap(), 150);

        let probe = Order::ProposeTreaty {
            to: TeamId(2),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let base = p.treaty_score(TeamId(2), TreatyKind::Peace, &probe, &TreatyBudget::of(&v));
        assert!(
            base.is_some_and(|s| s >= 0),
            "wants peace on secondary front"
        );

        // Modest lump-sum tribute (120g <= 150g cap) is accepted to collapse to 1v1.
        assert!(
            p.deal_response_score(&peace_proposal_from(TeamId(2), -120), TeamId(2), base)
                .is_some_and(|s| s >= 0),
            "Normal AI accepts modest two-front peace tribute to secondary rival"
        );
        // Unaffordable demand above cap (160g > 150g) is refused.
        assert_eq!(
            p.deal_response_score(&peace_proposal_from(TeamId(2), -160), TeamId(2), base),
            Some(-100),
            "unaffordable two-front tribute demand is refused"
        );
        // Strategic veto (base = None) is never overridden by two-front tribute.
        assert_eq!(
            p.deal_response_score(&peace_proposal_from(TeamId(2), -50), TeamId(2), None),
            None,
            "strategic veto is preserved"
        );

        // Healthy single front (only Team 2 at war, not losing): refuses even modest tribute.
        let mut v_single = multi_war_view(&[2], &[(0, 100), (1, 100), (2, 100), (3, 100)]);
        v_single.economy.gold = 600;
        v_single.players[0].gold = 600;
        let mut p_single = Planner::new(
            &v_single,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            1,
        );
        p_single.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_single.deal_response_score(&peace_proposal_from(TeamId(2), -50), TeamId(2), Some(20)),
            Some(-100),
            "healthy single front refuses peace tribute"
        );
    }

    #[test]
    fn normal_two_front_tribute_never_breaks_held_swiss_hoard() {
        let hoard = legatum_core::goals::SWISS_HOARD_GOLD;
        let mut v = multi_war_view(&[1, 2], &[(0, 100), (1, 100), (2, 100), (3, 100)]);
        v.players[0].faction = Faction::Switzerland;
        crate::fixture::begin_great_deed(&mut v);
        v.economy.gold = hoard + 60;
        v.players[0].gold = hoard + 60;
        v.economy.gold_per_turn.total = 10;
        v.faction_goal = Some(legatum_core::goals::FactionGoalView {
            value: hoard + 60,
            target: hoard,
            label: "Reserve".to_string(),
            live: true,
            done: true,
        });

        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.campaigns.plan.war_fights.insert(TeamId(2), v.turn - 1);
        assert!(p.hoard_held());
        // Only the 60g surplus above the held hoard is spendable: 25% of 60 = 15g.
        assert_eq!(p.two_front_truce_cap(), 15);
        assert_eq!(
            p.deal_response_score(&peace_proposal_from(TeamId(2), -100), TeamId(2), Some(20)),
            Some(-100),
            "tribute that would break a held Swiss VP hoard is refused"
        );
        assert!(
            p.deal_response_score(&peace_proposal_from(TeamId(2), -15), TeamId(2), Some(20))
                .is_some_and(|s| s >= 0),
            "tribute strictly within surplus above held Swiss hoard is allowed"
        );

        // At exact hoard floor, neither two-front nor losing-war truce can spend any Gold.
        v.economy.gold = hoard;
        v.players[0].gold = hoard;
        v.players[0].army = 40;
        let mut p_floor = Planner::new(
            &v,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        p_floor.difficulty = legatum_core::AiDifficulty::Normal;
        p_floor
            .campaigns
            .plan
            .war_fights
            .insert(TeamId(2), v.turn - 1);
        assert!(p_floor.losing_war(TeamId(2)));
        assert_eq!(p_floor.truce_cap(), 0);
        assert_eq!(p_floor.two_front_truce_cap(), 0);
        assert_eq!(
            p_floor.deal_response_score(&peace_proposal_from(TeamId(2), -20), TeamId(2), Some(20)),
            Some(-100),
            "held Swiss hoard at floor refuses any Gold tribute even when losing"
        );

        // Easy Switzerland keeps the existing unguarded deal_gold() / truce_cap() behavior.
        let mut p_easy = Planner::new(
            &v,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        p_easy.difficulty = legatum_core::AiDifficulty::Easy;
        p_easy
            .campaigns
            .plan
            .war_fights
            .insert(TeamId(2), v.turn - 1);
        assert!(p_easy.hoard_held());
        assert!(p_easy.losing_war(TeamId(2)));
        assert_eq!(
            p_easy.truce_cap(),
            (hoard * crate::deals::TRUCE_PAY_PERCENT / 100).min(crate::deals::TRUCE_PAY_MAX),
            "Easy Switzerland keeps existing truce_cap unchanged at the hoard floor"
        );
        assert!(
            p_easy
                .deal_response_score(&peace_proposal_from(TeamId(2), -20), TeamId(2), Some(20))
                .is_some_and(|s| s >= 0),
            "Easy Switzerland is unaffected by the Normal-only hoard floor"
        );
    }

    #[test]
    fn normal_post_reversal_accepts_white_peace_but_preserves_counterattack_and_healthy_front() {
        let mut v = ViewBuilder::new(30, 20)
            .city(1, ME, off(6, 10), 4)
            .city(2, PlayerId(1), off(14, 10), 4)
            .unit(10, PlayerId(1), UnitKind::Musketman, off(12, 10))
            .unit(11, PlayerId(1), UnitKind::Musketman, off(13, 10))
            .build();
        v.turn = 110;
        v.diplomacy.legacy = false;
        v.diplomacy.deals = true;
        v.diplomacy.relations = vec![Relation {
            a: TeamId(0),
            b: TeamId(1),
            state: RelationState::War,
            effective_turn: 106, // Recent war (age 4 < 8)
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(1),
            declarers: vec![TeamId(1)],
        }];
        for p in &mut v.players {
            p.team = TeamId(p.id.0);
            p.alive = true;
            p.cities = 2;
            p.army = if p.id == ME { 40 } else { 100 };
        }
        v.standings = vec![
            TeamStanding {
                team: TeamId(0),
                members: vec![PlayerId(0)],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: TeamId(1),
                members: vec![PlayerId(1)],
                vp: 2,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();

        fn make_normal(view: &PlayerView) -> Planner<'_> {
            let mut p = Planner::new(
                view,
                Knobs::for_faction(Faction::Athens),
                Faction::Athens,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.campaigns.plan.active = Some(crate::plan::Plan {
                kind: crate::plan::PlanKind::Campaign {
                    against: TeamId(1),
                    target: CityId(2),
                },
                start_turn: 105,
                review_turn: 115,
                reserve: 0,
                value: 30,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            p
        }

        let p = make_normal(&v);
        // Enemy is 6-7 hexes away (outside endangered_by's 5-hex radius), but army is crushed (40%).
        assert!(!p.endangered_by(TeamId(1)));
        assert!(p.severe_war_reversal(TeamId(1)));
        assert!(p.wants_peace(TeamId(1)));
        let white_peace = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        assert!(
            p.treaty_score(
                TeamId(1),
                TreatyKind::Peace,
                &white_peace,
                &TreatyBudget::of(&v)
            )
            .is_some_and(|s| s >= 0),
            "Normal AI accepts white peace after a sharp war reversal"
        );

        // Viable counterattack on a damaged nearby enemy city blocks reversal peace.
        let mut v_counter = ViewBuilder::new(30, 20)
            .city(1, ME, off(6, 10), 4)
            .city(2, PlayerId(1), off(10, 10), 4)
            .unit(10, PlayerId(1), UnitKind::Musketman, off(12, 10))
            .unit(11, PlayerId(1), UnitKind::Musketman, off(13, 10))
            .unit(20, ME, UnitKind::Musketman, off(9, 10))
            .unit(21, ME, UnitKind::Archer, off(8, 10))
            .build();
        v_counter.turn = 110;
        v_counter.diplomacy = v.diplomacy.clone();
        v_counter.players = v.players.clone();
        v_counter.standings = v.standings.clone();
        v_counter
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .hp = 80;
        let p_counter = make_normal(&v_counter);
        assert!(
            !p_counter.severe_war_reversal(TeamId(1)),
            "viable counterattack on damaged city prevents war-reversal peace"
        );
        assert!(!p_counter.wants_peace(TeamId(1)));

        // Healthy single front (equal army 100 vs 100) does not trigger reversal peace.
        let mut v_healthy = v.clone();
        v_healthy.players[0].army = 100;
        let p_healthy = make_normal(&v_healthy);
        assert!(!p_healthy.severe_war_reversal(TeamId(1)));
        assert!(!p_healthy.wants_peace(TeamId(1)));
    }

    #[test]
    fn coalition_order_collision_drops_leader_offer_so_pact_launches() {
        use legatum_core::diplomacy::pact::CoalitionPact;
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::state::{GameSetup, Map};
        use legatum_core::{Terrain, player_view, rules, visibility};
        use std::collections::BTreeMap;

        let make_state = |launched: Option<u32>, leader_hold: bool| {
            let mut setup = GameSetup::all_ai(77);
            setup.deals = true;
            setup.rule_experiments.vp_target = Some(6);
            setup.players.truncate(3);
            for p in &mut setup.players {
                p.faction = Faction::Byzantium;
            }
            let mut s = blank_game(&setup, Map::new(30, 14, Terrain::Grassland));
            for (owner, x) in [(PlayerId(0), 14), (PlayerId(1), 6), (PlayerId(2), 22)] {
                let settler = spawn_unit(&mut s, owner, UnitKind::Settler, off(x, 7));
                rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
            }
            // Give Leader 2 VP on a 6-VP target (3.33 VP on 10-VP scale -> pact target) and big army.
            legatum_core::missions::fixture::score(&mut s, PlayerId(0), 2);
            if leader_hold {
                legatum_core::missions::fixture::score(&mut s, PlayerId(0), 4);
                s.vp_holds.insert(TeamId(0), 1);
                s.fought.insert(TeamId(0));
            }
            for i in 0..4 {
                spawn_unit(&mut s, PlayerId(0), UnitKind::Spearman, off(14, 2 + i));
            }
            spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, off(6, 5));
            visibility::update_explored(&mut s);
            let teams = s.teams();
            let d = s.diplomacy.as_mut().unwrap();
            d.meet_all(&teams);
            // Put P1 in the coalition pact against P0 (at Peace, no truce).
            let mut members = BTreeMap::new();
            members.insert(TeamId(1), s.turn.saturating_sub(1));
            d.pact = Some(CoalitionPact {
                target: TeamId(0),
                members,
                formed_turn: s.turn.saturating_sub(1),
                launched,
            });
            // Leader P0 sends a junk OpenBorders proposal to P1 so P1 has an incoming proposal
            // from pact.target that would normally produce `RespondToProposal { accept: false }`.
            d.proposals.push(legatum_core::diplomacy::PeaceProposal {
                settlement: None,
                explanation: None,
                id: legatum_core::diplomacy::ProposalId(55),
                kind: TreatyKind::OpenBorders,
                from: TeamId(0),
                to: TeamId(1),
                proposer: PlayerId(0),
                created_turn: s.turn,
                respond_by: s.turn + 2,
                relation_version: 0,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![TeamId(0)],
                needs: vec![TeamId(1)],
                required_teams: vec![TeamId(0), TeamId(1)],
            });
            s
        };

        // 1. Launched pact + leader offer: member drops RespondToProposal and pact::launch declares War.
        let s_launched = make_state(Some(0), false);
        let v_launched = player_view(&s_launched, PlayerId(1));
        let mut p_launched = Planner::new(
            &v_launched,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p_launched.difficulty = legatum_core::AiDifficulty::Normal;
        p_launched.plan_diplomacy();
        assert!(
            !p_launched
                .orders
                .iter()
                .any(|o| non_war_names_target(&v_launched, o, TeamId(0))),
            "launched pact member must drop non-war orders naming pact.target: {:?}",
            p_launched.orders
        );
        let mut turn_orders = BTreeMap::new();
        turn_orders.insert(PlayerId(1), p_launched.orders.clone());
        let (after_launched, _) = legatum_core::resolve_turn(&s_launched, &turn_orders);
        let d_after = after_launched.diplomacy.as_ref().unwrap();
        assert!(
            d_after.at_war(TeamId(1), TeamId(0)),
            "pact::launch must declare War for member once RespondToProposal is dropped"
        );
        assert!(
            d_after
                .pact
                .as_ref()
                .is_some_and(|p| p.members.contains_key(&TeamId(1))),
            "member must remain in the launched pact instead of lapsing on the next turn"
        );

        // 2. Unlaunched pact + Leader on Victory Hold + leader offer: drops RespondToProposal & launches!
        let s_hold = make_state(None, true);
        let v_hold = player_view(&s_hold, PlayerId(1));
        let mut p_hold = Planner::new(
            &v_hold,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p_hold.difficulty = legatum_core::AiDifficulty::Normal;
        p_hold.plan_diplomacy();
        assert!(
            !p_hold
                .orders
                .iter()
                .any(|o| non_war_names_target(&v_hold, o, TeamId(0))),
            "Hold-pact member must drop non-war orders naming pact.target: {:?}",
            p_hold.orders
        );
        let mut hold_orders = BTreeMap::new();
        hold_orders.insert(PlayerId(1), p_hold.orders.clone());
        let (after_hold, _) = legatum_core::resolve_turn(&s_hold, &hold_orders);
        assert!(
            after_hold
                .diplomacy
                .as_ref()
                .unwrap()
                .at_war(TeamId(1), TeamId(0)),
            "Hold pact must launch and declare War when RespondToProposal is dropped"
        );

        // 3. Unlaunched pact + another member (Team 2) defending a war declared by Team 0
        //    (`LaunchReason::Attacked`): Team 1 drops RespondToProposal and pact::launch declares War.
        let mut s_attacked = make_state(None, false);
        {
            let d = s_attacked.diplomacy.as_mut().unwrap();
            d.pact
                .as_mut()
                .unwrap()
                .members
                .insert(TeamId(2), s_attacked.turn.saturating_sub(1));
            let rel = d
                .relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(2)))
                .unwrap();
            rel.state = RelationState::War;
            rel.declarers = vec![TeamId(0)];
        }
        let v_attacked = player_view(&s_attacked, PlayerId(1));
        let mut p_attacked = Planner::new(
            &v_attacked,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p_attacked.difficulty = legatum_core::AiDifficulty::Normal;
        p_attacked.plan_diplomacy();
        assert!(
            !p_attacked
                .orders
                .iter()
                .any(|o| non_war_names_target(&v_attacked, o, TeamId(0))),
            "Attacked-pact member must drop non-war orders naming pact.target: {:?}",
            p_attacked.orders
        );
        let mut attacked_orders = BTreeMap::new();
        attacked_orders.insert(PlayerId(1), p_attacked.orders.clone());
        let (after_attacked, _) = legatum_core::resolve_turn(&s_attacked, &attacked_orders);
        let d_attacked = after_attacked.diplomacy.as_ref().unwrap();
        assert!(
            d_attacked.at_war(TeamId(1), TeamId(0)),
            "Attacked pact must launch and declare War when RespondToProposal is dropped"
        );
        assert!(
            d_attacked
                .pact
                .as_ref()
                .is_some_and(|p| p.members.contains_key(&TeamId(1))),
            "member must remain in the Attacked-launched pact"
        );

        // 4. Control: unlaunched pact, NO Hold/Attacked, below launch strength -> RespondToProposal still emitted.
        let s_idle = make_state(None, false);
        let v_idle = player_view(&s_idle, PlayerId(1));
        let mut p_idle = Planner::new(
            &v_idle,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        p_idle.difficulty = legatum_core::AiDifficulty::Normal;
        p_idle.plan_diplomacy();
        assert!(
            p_idle.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    ..
                } if *proposal == legatum_core::diplomacy::ProposalId(55)
            )),
            "unlaunched non-Hold pact below launch strength should still answer incoming proposals: {:?}",
            p_idle.orders
        );
    }

    #[test]
    fn fresh_war_penalty_extortion_settle_pull_and_deterministic_pact_hold_guard() {
        use crate::deals::TRIBUTE_MAX;
        use crate::fixture::ENEMY;
        use legatum_core::diplomacy::pact::PactView;
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, Relation};
        use legatum_core::view::VictoryHold;

        let third = PlayerId(3);
        let build_view = |age: u32, declarers: Vec<TeamId>| {
            let mut v = ViewBuilder::new(36, 20)
                .city(1, ME, off(4, 8), 4)
                .city(2, ENEMY, off(28, 8), 4)
                .city(3, third, off(14, 4), 4)
                .unit(10, ME, UnitKind::Spearman, off(5, 8))
                .unit(11, ME, UnitKind::Spearman, off(5, 9))
                .build();
            v.turn = 100;
            v.diplomacy.legacy = false;
            v.diplomacy.deals = true;
            let (me_t, enemy_t, third_t) = (v.team, v.team_of(ENEMY), v.team_of(third));
            v.diplomacy.relations = vec![
                Relation {
                    a: me_t,
                    b: enemy_t,
                    state: RelationState::War,
                    effective_turn: v.turn.saturating_sub(age),
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(1),
                    declarers,
                },
                Relation {
                    a: me_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
                Relation {
                    a: enemy_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            crate::fixture::set_armies(&mut v, &[(ME, 200), (ENEMY, 200), (third, 250)]);
            v.standings = [(me_t, ME, 3), (enemy_t, ENEMY, 2), (third_t, third, 6)]
                .map(|(team, member, vp)| TeamStanding {
                    team,
                    members: vec![member],
                    vp,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                })
                .to_vec()
                .into();
            v
        };

        fn make_planner(v: &PlayerView, plan_peace: bool) -> Planner<'_> {
            let enemy_t = v.team_of(crate::fixture::ENEMY);
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.settle_for_runaway = 30;
            p.decisions.peace_follows_plan = 2;
            p.decisions.peace_redeclare = 0;
            p.decisions.rival_redeclare_percent = 0;
            p.decisions.vp_peace = 0;
            if plan_peace {
                p.campaigns.plan.active = Some(crate::plan::Plan {
                    kind: crate::plan::PlanKind::Peace { with: enemy_t },
                    start_turn: v.turn - 1,
                    review_turn: v.turn + 5,
                    reserve: 0,
                    value: 0,
                    terms: Vec::new(),
                    breach: false,
                    misses: 0,
                });
            }
            p
        }

        let peace_order = |to: TeamId| Order::ProposeTreaty {
            to,
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };

        // 1. Fresh-war penalty applies OUTSIDE `plan_peace` floor for declarer, decays -25/-15/-10/0,
        //    blocks 0-Gold Peace, and allows real extortion tribute (<= TRIBUTE_MAX = 250g) to clear.
        for (age, expected_pen, clearing_gold) in
            [(2, -25, TRIBUTE_MAX), (3, -15, 150), (4, -10, 100)]
        {
            let v = build_view(age, vec![TeamId(0)]);
            let enemy_t = v.team_of(ENEMY);
            let p = make_planner(&v, true);
            assert_eq!(
                p.fresh_war_peace_penalty(enemy_t, age, false),
                expected_pen,
                "unexpected penalty at age {age}"
            );
            assert_eq!(
                p.settle_pull(enemy_t),
                None,
                "settle_pull must be gated on fresh chosen war at age {age}"
            );
            let base = p
                .treaty_score(
                    enemy_t,
                    TreatyKind::Peace,
                    &peace_order(enemy_t),
                    &TreatyBudget::of(&v),
                )
                .unwrap_or_else(|| {
                    panic!(
                        "plan_peace allows scoring at age {age}: {:?}",
                        p.peace_diagnosis(enemy_t)
                    )
                });
            assert!(
                base < 0,
                "0-Gold fresh chosen war must score negative outside plan_peace floor at age {age}: {base}"
            );
            let make_prop = |gold: i32| PeaceProposal {
                settlement: None,
                explanation: None,
                id: ProposalId(10),
                kind: TreatyKind::Peace,
                from: enemy_t,
                to: v.team,
                proposer: ENEMY,
                created_turn: v.turn,
                respond_by: v.turn + 5,
                relation_version: 1,
                gold,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![enemy_t],
                needs: vec![v.team],
                required_teams: vec![enemy_t, v.team],
            };
            let paid_score = p
                .deal_response_score(&make_prop(clearing_gold), enemy_t, Some(base))
                .expect("paid extortion score");
            assert!(
                paid_score >= 0,
                "paid extortion ({clearing_gold}g <= TRIBUTE_MAX) must clear at age {age}: base={base}, paid={paid_score}"
            );
            // Exhaustive -999..=999 Gold monotonicity sweep (0 accept-to-refuse reversals).
            let mut seen_accept = false;
            for gold in -999..=999 {
                let acc = p
                    .deal_response_score(&make_prop(gold), enemy_t, Some(base))
                    .is_some_and(|s| s >= 0);
                assert!(
                    !seen_accept || acc,
                    "monotonicity violation at age {age}, gold={gold}"
                );
                if acc {
                    seen_accept = true;
                }
            }
        }

        // At age == 5, fresh-war penalty and settle_pull gate both expire.
        let v5 = build_view(5, vec![TeamId(0)]);
        let enemy_t = v5.team_of(ENEMY);
        let p5 = make_planner(&v5, true);
        assert_eq!(p5.fresh_war_peace_penalty(enemy_t, 5, false), 0);
        assert_eq!(p5.settle_pull(enemy_t), Some(30));

        // 2. Victim (and defensive auto-joiner: enemy is in declarers, not us) NEVER pays penalty
        //    and keeps settle_pull active.
        let v_victim = build_view(2, vec![enemy_t]);
        let p_victim = make_planner(&v_victim, true);
        assert_eq!(p_victim.fresh_war_peace_penalty(enemy_t, 2, false), 0);
        assert_eq!(p_victim.settle_pull(enemy_t), Some(30));

        // 3. Separate alliance peace (+15) remains UNTOUCHED.
        let mut v_bloc = build_view(2, vec![TeamId(0)]);
        let third_t = v_bloc.team_of(third);
        v_bloc.diplomacy.relations[1].state = RelationState::War;
        v_bloc.diplomacy.relations[2].state = RelationState::Alliance;
        let p_bloc = make_planner(&v_bloc, true);
        assert!(
            p_bloc
                .peace_terms(enemy_t, 2, 0, false)
                .contains(&("separate alliance peace", 15)),
            "separate alliance peace (+15) must remain untouched"
        );

        // 4. Exemptions: own_hold and collapsing lift fresh_war penalty; collapsing lifts settle_pull.
        let mut v_own_hold = build_view(2, vec![TeamId(0)]);
        v_own_hold.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert_eq!(
            make_planner(&v_own_hold, true).fresh_war_peace_penalty(enemy_t, 2, false),
            0
        );

        let mut v_collapse = ViewBuilder {
            view: build_view(2, vec![TeamId(0)]),
        }
        .unit(91, ENEMY, UnitKind::Knight, off(5, 7))
        .build();
        v_collapse.cities[0].hp = v_collapse.cities[0].max_hp / 4;
        // Remove our guards so the enemy Knight clearly outweighs local defense.
        v_collapse.units.retain(|u| u.owner != ME);
        let p_collapse = make_planner(&v_collapse, true);
        assert!(p_collapse.collapsing());
        assert!(p_collapse.city_falling_to(enemy_t));
        assert_eq!(p_collapse.fresh_war_peace_penalty(enemy_t, 2, false), 0);
        assert_eq!(p_collapse.settle_pull(enemy_t), Some(30));

        // 5. Deterministic launched-pact (< 8t) and active Victory-Hold Peace guard:
        //    never relies on seeded `wary_draw` (consistent across 16 seeds & turns 100..116).
        let mut v_pact = build_view(4, vec![TeamId(0)]);
        v_pact.diplomacy.pact = Some(PactView {
            betrayal_through: None,
            target: enemy_t,
            members: vec![v_pact.team, third_t],
            launched: Some(96),
            strength: 300,
            target_strength: 200,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        for seed in 0..16u64 {
            for turn in 100..104u32 {
                let mut vt = v_pact.clone();
                vt.turn = turn; // age 4..=7 (< 8)
                let mut p =
                    Planner::new(&vt, Knobs::for_faction(Faction::Rome), Faction::Rome, seed);
                p.difficulty = legatum_core::AiDifficulty::Normal;
                assert!(
                    p.coalition_pact_or_hold_refuses_peace(enemy_t),
                    "launched pact must deterministically refuse Peace at age {} (seed {seed})",
                    turn - 96
                );
                assert_eq!(
                    p.wants_peace_why(enemy_t),
                    (false, "coalition pact or victory hold")
                );
            }
        }
        // At war_age == 8, the launched-pact guard expires (when no VictoryHold).
        let mut v_pact8 = v_pact.clone();
        v_pact8.turn = 104; // effective_turn 96 -> age 8
        assert!(!make_planner(&v_pact8, true).coalition_pact_or_hold_refuses_peace(enemy_t));

        // Active rival VictoryHold refuses Peace at ANY war age (e.g. age == 20) across all seeds.
        let mut v_hold = build_view(20, vec![enemy_t]);
        v_hold.standings[1].vp = 10;
        v_hold.standings[1].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        for seed in 0..16u64 {
            for turn in [100u32, 108, 116] {
                let mut vt = v_hold.clone();
                vt.turn = turn;
                let mut p =
                    Planner::new(&vt, Knobs::for_faction(Faction::Rome), Faction::Rome, seed);
                p.difficulty = legatum_core::AiDifficulty::Normal;
                assert!(
                    p.coalition_pact_or_hold_refuses_peace(enemy_t),
                    "active VictoryHold must deterministically refuse Peace (seed {seed}, turn {turn})"
                );
            }
        }
        // Escapes ONLY on city_falling_to / collapsing.
        let mut v_hold_fall = v_collapse.clone();
        v_hold_fall.standings[1].vp = 10;
        v_hold_fall.standings[1].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert!(
            !make_planner(&v_hold_fall, true).coalition_pact_or_hold_refuses_peace(enemy_t),
            "city_falling_to / collapsing must escape VictoryHold Peace refusal"
        );
    }

    #[test]
    fn rome_walled_opening_defers_to_launched_pact_refusal_across_offer_quote_and_reply() {
        use crate::deals::DealSuggestion;
        use crate::fixture::ENEMY;
        use legatum_core::diplomacy::pact::PactView;
        use legatum_core::diplomacy::{DiplomaticAction, PeaceProposal, ProposalId, Relation};

        let third = PlayerId(3);
        let build_rome_walled_view = |with_launched_pact: bool, with_incoming_offer: bool| {
            let mut v = ViewBuilder::new(32, 20)
                .faction(Faction::Rome)
                .city(1, ME, off(4, 8), 4)
                .city(2, ENEMY, off(14, 8), 4)
                .city(3, third, off(24, 14), 4)
                .unit(10, ME, UnitKind::Spearman, off(8, 8))
                .unit(11, ME, UnitKind::Spearman, off(8, 9))
                .unit(20, ENEMY, UnitKind::Spearman, off(14, 8))
                .build();
            v.turn = 24; // <= 50 (opening window active), war age = 4 (< 8)
            v.diplomacy.legacy = false;
            v.diplomacy.deals = true;
            // Only known enemy city has healthy Walls (> 60 HP) and Rome has no Siege unit.
            let ec = v.cities.iter_mut().find(|c| c.owner == ENEMY).unwrap();
            ec.walls = true;
            ec.hp = 200;
            ec.max_hp = 200;
            let (me_t, enemy_t, third_t) = (v.team, v.team_of(ENEMY), v.team_of(third));
            v.diplomacy.relations = vec![
                Relation {
                    a: me_t,
                    b: enemy_t,
                    state: RelationState::War,
                    effective_turn: 20, // age = 4
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(1),
                    declarers: vec![me_t],
                },
                Relation {
                    a: me_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
                Relation {
                    a: enemy_t,
                    b: third_t,
                    state: RelationState::War,
                    effective_turn: 20,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(1),
                    declarers: vec![third_t],
                },
            ];
            v.diplomacy.met = vec![enemy_t, third_t];
            crate::fixture::set_armies(&mut v, &[(ME, 160), (ENEMY, 180), (third, 160)]);
            // Tied VP so seeded `runaway_read()` is None — exercises deterministic pact guard alone.
            v.standings = [(me_t, ME, 3), (enemy_t, ENEMY, 3), (third_t, third, 3)]
                .map(|(team, member, vp)| TeamStanding {
                    team,
                    members: vec![member],
                    vp,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                })
                .to_vec()
                .into();
            if with_launched_pact {
                v.diplomacy.pact = Some(PactView {
                    betrayal_through: None,
                    target: enemy_t,
                    members: vec![me_t, third_t],
                    launched: Some(20),
                    strength: 320,
                    target_strength: 180,
                    launch_percent: 100,
                    conquest: None,
                    neighbour: true,
                    join_blocked: None,
                    parts: Vec::new(),
                });
            }
            let pid = ProposalId(77);
            if with_incoming_offer {
                v.diplomacy.proposals.push(PeaceProposal {
                    settlement: None,
                    explanation: None,
                    id: pid,
                    kind: TreatyKind::Peace,
                    from: enemy_t,
                    to: me_t,
                    proposer: ENEMY,
                    created_turn: 24,
                    respond_by: 27,
                    relation_version: 1,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                    consents: vec![enemy_t],
                    needs: vec![me_t],
                    required_teams: vec![enemy_t, me_t],
                });
                for accept in [true, false] {
                    v.diplomacy.actions.push(DiplomaticAction {
                        betrayed_teams: Vec::new(),
                        order: Order::RespondToProposal {
                            proposal: pid,
                            accept,
                            explanation: None,
                        },
                        effective_turn: 25,
                        cost: 0,
                        upkeep: 0,
                        betrayal: false,
                        new_wars: Vec::new(),
                        calls: Vec::new(),
                        also_agree: Vec::new(),
                        blocked_reason: None,
                    });
                }
            } else {
                v.diplomacy.actions.push(DiplomaticAction {
                    betrayed_teams: Vec::new(),
                    order: Order::ProposeTreaty {
                        to: enemy_t,
                        kind: TreatyKind::Peace,
                        gold: 0,
                        gold_per_turn: 0,
                        food_per_turn: 0,
                        resources: Vec::new(),
                    },
                    effective_turn: 25,
                    cost: 0,
                    upkeep: 0,
                    betrayal: false,
                    new_wars: Vec::new(),
                    calls: Vec::new(),
                    also_agree: Vec::new(),
                    blocked_reason: None,
                });
            }
            (v, enemy_t, pid)
        };

        fn make_rome(v: &PlayerView) -> Planner<'_> {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.campaigns.rome_victim = Some(crate::fixture::ENEMY);
            p
        }

        // 1. Control (ordinary war, NO launched pact): walled-opening exit still works across
        //    outgoing offer, quote, and live incoming reply.
        let (v_ctrl_out, enemy_t, _) = build_rome_walled_view(false, false);
        let mut p_ctrl_out = make_rome(&v_ctrl_out);
        assert!(p_ctrl_out.rome_walled_no_siege_peace(enemy_t));
        assert_eq!(
            p_ctrl_out.wants_peace_why(enemy_t),
            (true, "Roman victim walled")
        );
        p_ctrl_out.plan_diplomacy();
        assert!(
            p_ctrl_out.orders.iter().any(|o| matches!(
                o,
                Order::ProposeTreaty { to, kind: TreatyKind::Peace, .. } if *to == enemy_t
            )),
            "ordinary walled opening must still propose Peace: {:?}",
            p_ctrl_out.orders
        );
        let mut p_ctrl_q = make_rome(&v_ctrl_out);
        assert_eq!(
            p_ctrl_q.suggest_deal_gold(enemy_t, TreatyKind::Peace, 0, 500, 500),
            DealSuggestion::Accepted {
                gold: 0,
                affordable: true,
            }
        );

        // 2. Launched pact target (war age 4 < 8, no collapse): pact guard takes precedence over
        //    walled-opening shortcuts across outgoing offer, quote, and incoming reply.
        let (v_pact_out, enemy_t, _) = build_rome_walled_view(true, false);
        let mut p_pact_out = make_rome(&v_pact_out);
        assert!(p_pact_out.rome_walled_no_siege_peace(enemy_t));
        assert_eq!(
            p_pact_out.wants_peace_why(enemy_t),
            (false, "coalition pact or victory hold")
        );
        p_pact_out.plan_diplomacy();
        assert!(
            !p_pact_out.orders.iter().any(|o| matches!(
                o,
                Order::ProposeTreaty { to, kind: TreatyKind::Peace, .. } if *to == enemy_t
            )),
            "launched pact target must NOT receive outgoing walled-opening Peace offer: {:?}",
            p_pact_out.orders
        );
        let mut p_pact_q = make_rome(&v_pact_out);
        assert_eq!(
            p_pact_q.suggest_deal_gold(enemy_t, TreatyKind::Peace, 0, 999, 999),
            DealSuggestion::Refused { reason: None },
            "launched pact target quote must be refused even with walled-opening shortcut"
        );
        let (v_pact_in, enemy_t, pid) = build_rome_walled_view(true, true);
        let mut p_pact_in = make_rome(&v_pact_in);
        p_pact_in.plan_diplomacy();
        assert!(
            p_pact_in.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, accept: false, .. } if *proposal == pid
            )),
            "launched pact target incoming Peace must be declined: {:?}",
            p_pact_in.orders
        );
        let _ = enemy_t;
    }

    #[test]
    fn caller_commitment_war_id_matching_unrelated_negative_and_anti_infinite_renewal_cap() {
        use legatum_core::diplomacy::Relation;

        let make_view = |turn: u32, relations: Vec<Relation>| {
            let mut b = ViewBuilder::new(28, 18);
            let template = b.view.players[3].clone();
            for id in [4u8, 5] {
                let mut px = template.clone();
                px.id = PlayerId(id);
                px.team = TeamId(id);
                px.name = format!("P{id}");
                b.view.players.push(px);
            }
            let mut v = b
                .city(1, ME, off(4, 8), 4)
                .city(2, PlayerId(2), off(14, 8), 4)
                .city(3, PlayerId(3), off(4, 14), 4)
                .city(4, PlayerId(4), off(10, 14), 4)
                .city(5, PlayerId(5), off(20, 14), 4)
                .unit(10, ME, UnitKind::Spearman, off(4, 8))
                .build();
            v.turn = turn;
            v.diplomacy.legacy = false;
            v.diplomacy.deals = true;
            for p in &mut v.players {
                p.alive = true;
                p.cities = 2;
                p.army = 200;
            }
            v.standings = [
                (TeamId(0), PlayerId(0), 2),
                (TeamId(2), PlayerId(2), 2),
                (TeamId(3), PlayerId(3), 2),
                (TeamId(4), PlayerId(4), 2),
                (TeamId(5), PlayerId(5), 6),
            ]
            .map(|(team, member, vp)| TeamStanding {
                fought: true,
                team,
                members: vec![member],
                vp,
                target: 10,
                victory_hold: None,
            })
            .to_vec()
            .into();
            v.diplomacy.relations = relations;
            v
        };

        let rel =
            |a: u8, b: u8, state: RelationState, turn: u32, war_id: Option<u32>, decl: &[u8]| {
                Relation {
                    a: TeamId(a.min(b)),
                    b: TeamId(a.max(b)),
                    state,
                    effective_turn: turn,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id,
                    declarers: decl.iter().map(|t| TeamId(*t)).collect(),
                }
            };

        fn make_normal(v: &PlayerView) -> Planner<'_> {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.decisions.settle_for_runaway = 30;
            p
        }

        // 1. Positive control: own war is OLD (age 20, T80 -> T100), direct ally Team 3 joined
        //    matching war_id = Some(7) at T100. Penalty uses join_age (-25/-15/-10/0) and gates
        //    settle_pull, non-stacking with own fresh war.
        for (turn, expected_pen, settle_gated) in [
            (100, -25, true),
            (102, -25, true),
            (103, -15, true),
            (104, -10, true),
            (105, 0, false),
        ] {
            let v = make_view(
                turn,
                vec![
                    rel(0, 2, RelationState::War, 80, Some(7), &[0]),
                    rel(0, 3, RelationState::Alliance, 70, None, &[]),
                    rel(3, 2, RelationState::War, 100, Some(7), &[3]),
                ],
            );
            let p = make_normal(&v);
            assert_eq!(
                p.fresh_war_peace_penalty(TeamId(2), turn - 80, false),
                expected_pen,
                "matching war_id penalty mismatch at T{turn}"
            );
            assert_eq!(
                p.settle_pull(TeamId(2)).is_none(),
                settle_gated,
                "settle_pull gate mismatch at T{turn}"
            );
        }

        // 2. Negative control: unrelated ally war (different war_id Some(99), or None) NEVER
        //    triggers caller commitment.
        for (label, ally_war) in [
            (
                "different war_id",
                rel(3, 2, RelationState::War, 100, Some(99), &[3]),
            ),
            (
                "none war_id",
                rel(3, 2, RelationState::War, 100, None, &[3]),
            ),
        ] {
            let v = make_view(
                101,
                vec![
                    rel(0, 2, RelationState::War, 80, Some(7), &[0]),
                    rel(0, 3, RelationState::Alliance, 70, None, &[]),
                    ally_war,
                ],
            );
            let p = make_normal(&v);
            assert_eq!(
                p.fresh_war_peace_penalty(TeamId(2), 21, false),
                0,
                "{label} must not penalize"
            );
            assert!(
                p.settle_pull(TeamId(2)).is_some(),
                "{label} must not gate settle_pull"
            );
        }

        // 2b. Earlier effective_turn (< own_war.effective_turn) within the 5-turn window:
        //     ally joined at T99 (< own_war T100, where enemy declared so we are NOT chose_fresh_war),
        //     evaluated at T101 (ally join_age = 2 < 5!). Removing `>=` in
        //     `ally_recently_joined_age_in` fails both assertions below.
        let v_earlier = make_view(
            101,
            vec![
                rel(0, 2, RelationState::War, 100, Some(7), &[2]),
                rel(0, 3, RelationState::Alliance, 70, None, &[]),
                rel(3, 2, RelationState::War, 99, Some(7), &[3]),
            ],
        );
        let p_earlier = make_normal(&v_earlier);
        assert!(
            !p_earlier.chose_fresh_war(TeamId(2)),
            "victim of enemy declaration is not chose_fresh_war"
        );
        assert_eq!(
            ally_recently_joined_age_in(&v_earlier, TeamId(2)),
            None,
            "ally war earlier than own_war.effective_turn must not qualify even when age < 5"
        );
        assert_eq!(
            p_earlier.fresh_war_peace_penalty(TeamId(2), 1, false),
            0,
            "earlier ally war must not trigger caller penalty"
        );
        assert!(
            p_earlier.settle_pull(TeamId(2)).is_some(),
            "earlier ally war must not gate settle_pull"
        );

        // 2c. Survival escape in `settle_pull` (principle 5): an endangered empire (four enemy
        //     Knights beside our city, not collapsing) keeps BOTH penalty == 0 AND `settle_pull`
        //     and accepts Peace (`treaty_score >= 0`) even when a direct ally joined 1 turn ago.
        let peace_probe = Order::ProposeTreaty {
            to: TeamId(2),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let mut v_endangered = make_view(
            101,
            vec![
                rel(0, 2, RelationState::War, 80, Some(7), &[0]),
                rel(0, 3, RelationState::Alliance, 70, None, &[]),
                rel(3, 2, RelationState::War, 100, Some(7), &[3]),
            ],
        );
        v_endangered = ViewBuilder { view: v_endangered }
            .unit(20, PlayerId(2), UnitKind::Knight, off(5, 8))
            .unit(21, PlayerId(2), UnitKind::Knight, off(4, 9))
            .unit(22, PlayerId(2), UnitKind::Knight, off(3, 8))
            .unit(23, PlayerId(2), UnitKind::Knight, off(4, 7))
            .build();
        let p_endangered = make_normal(&v_endangered);
        assert!(
            p_endangered.endangered_by(TeamId(2)),
            "four enemy Knights beside our city must mark us endangered_by"
        );
        assert!(
            !p_endangered.collapsing(),
            "healthy city with garrison is endangered, not collapsing"
        );
        assert!(
            p_endangered.settle_pull(TeamId(2)).is_some(),
            "endangered empire must keep settle_pull even when an ally just joined"
        );
        assert_eq!(
            p_endangered.fresh_war_peace_penalty(TeamId(2), 21, false),
            0,
            "endangered empire must be exempt from caller penalty"
        );
        let endangered_score = p_endangered.treaty_score(
            TeamId(2),
            TreatyKind::Peace,
            &peace_probe,
            &TreatyBudget::of(&v_endangered),
        );
        assert!(
            endangered_score.is_some_and(|s| s >= 0),
            "endangered empire must accept Peace (score >= 0) when ally joined 1t ago, got {endangered_score:?}"
        );

        // 3. Anti-infinite-renewal cap: Ally 1 (Team 3) joins war_id 7 at T100, then Ally 2
        //    (Team 4) joins the SAME war_id 7 at T103. The grace window stays anchored to earliest
        //    qualifying join T100: -10 at T104, 0 at T105 (NOT renewed by Ally 2!).
        let rels_two_allies = vec![
            rel(0, 2, RelationState::War, 80, Some(7), &[0]),
            rel(0, 3, RelationState::Alliance, 70, None, &[]),
            rel(0, 4, RelationState::Alliance, 95, None, &[]),
            rel(3, 2, RelationState::War, 100, Some(7), &[3]),
            rel(4, 2, RelationState::War, 103, Some(7), &[4]),
        ];
        let v104 = make_view(104, rels_two_allies.clone());
        assert_eq!(
            make_normal(&v104).fresh_war_peace_penalty(TeamId(2), 24, false),
            -10,
            "at T104 earliest ally join T100 gives age 4 (-10), not renewed by T103 ally"
        );
        let v105 = make_view(105, rels_two_allies);
        assert_eq!(
            make_normal(&v105).fresh_war_peace_penalty(TeamId(2), 25, false),
            0,
            "at T105 window expires strictly after earliest ally join T100 + 5"
        );
        assert!(
            make_normal(&v105).settle_pull(TeamId(2)).is_some(),
            "settle_pull must restore at T105 despite second ally joining at T103"
        );

        // 4. Non-stacking check: when BOTH own fresh war (age 2 -> -25) and ally join (age 1 -> -25)
        //    apply, penalty is -25 (min), never -50.
        let v_both = make_view(
            102,
            vec![
                rel(0, 2, RelationState::War, 100, Some(7), &[0]),
                rel(0, 3, RelationState::Alliance, 70, None, &[]),
                rel(3, 2, RelationState::War, 101, Some(7), &[3]),
            ],
        );
        assert_eq!(
            make_normal(&v_both).fresh_war_peace_penalty(TeamId(2), 2, false),
            -25
        );
    }

    #[test]
    fn can_strike_war_target_checks_non_scout_ground_and_legal_air_reach() {
        use legatum_core::diplomacy::Relation;
        use legatum_core::view::AircraftView;

        let build_base = || {
            let mut v = ViewBuilder::new(30, 16)
                .city(1, ME, off(4, 8), 4)
                .city(2, PlayerId(2), off(11, 8), 4) // dist = 7 from ME city (within Bomber range 8, outside Fighter range 5)
                .build();
            v.diplomacy.legacy = false;
            v.diplomacy.met = vec![TeamId(2)];
            v.diplomacy.relations.push(Relation {
                a: TeamId(0),
                b: TeamId(2),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
            v
        };

        let strike = |v: &PlayerView| {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.can_strike_war_target(TeamId(2))
        };

        // 1. Scout-only on open land -> false (tighter than reachable_war_target).
        let v_scout = ViewBuilder { view: build_base() }
            .unit(10, ME, UnitKind::Scout, off(6, 8))
            .build();
        let p_scout = Planner::new(
            &v_scout,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        assert!(p_scout.reachable_war_target(TeamId(2)));
        assert!(
            !strike(&v_scout),
            "lone Scout must not satisfy can_strike_war_target"
        );

        // 2. Non-Scout combat unit with clear path -> true.
        let v_ground = ViewBuilder { view: build_base() }
            .unit(11, ME, UnitKind::Spearman, off(6, 8))
            .build();
        assert!(strike(&v_ground), "Spearman with open path can strike");

        // 3. Bomber in range (dist 7 <= 8) with visible target city, zero ground units -> true.
        let mut v_bomber = build_base();
        v_bomber.cities[1].visible = true;
        v_bomber.aircraft.push(AircraftView {
            id: legatum_core::UnitId(50),
            owner: ME,
            kind: UnitKind::Bomber,
            city: CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: None,
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            resting_heal: Default::default(),
        });
        assert!(
            strike(&v_bomber),
            "Bomber in range of visible enemy city must satisfy can_strike_war_target"
        );

        // 4. Bomber in range of FOGGED (invisible) city -> false (air.rs visibility parity).
        let mut v_fog_bomber = v_bomber.clone();
        v_fog_bomber.cities[1].visible = false;
        assert!(
            !strike(&v_fog_bomber),
            "Bomber cannot strike a fogged invisible enemy city"
        );

        // 5. Fighter out of range (dist 7 > Fighter range 5) -> false.
        let mut v_fighter_far = v_bomber.clone();
        v_fighter_far.aircraft[0].kind = UnitKind::Fighter;
        assert!(
            !strike(&v_fighter_far),
            "Fighter out of range (dist 7 > 5) must return false"
        );

        // 6. Bomber out of range (dist 12 > 8) -> false, StealthBomber unlimited -> true.
        let mut v_bomber_far = v_bomber.clone();
        v_bomber_far.cities[1].pos = off(16, 8); // dist 12
        assert!(
            !strike(&v_bomber_far),
            "Bomber out of range (dist 12 > 8) must return false"
        );
        v_bomber_far.aircraft[0].kind = UnitKind::StealthBomber;
        assert!(
            strike(&v_bomber_far),
            "StealthBomber with unlimited range can strike visible distant city"
        );

        // 7. #4157 unmet contact guard: fogged city + unmet -> false even with ground unit.
        let mut v_unmet = v_ground.clone();
        v_unmet.diplomacy.met.clear();
        v_unmet.cities[1].visible = false;
        assert!(
            !strike(&v_unmet),
            "unmet enemy with no visible city/unit must return false"
        );
    }

    #[test]
    fn post_launch_unreachable_pledge_suppressed_while_pre_launch_and_zero_member_hold_preserved() {
        use legatum_core::diplomacy::pact::{PactPart, PactView};
        use legatum_core::diplomacy::{DiplomaticAction, Relation};
        use legatum_core::view::VictoryHold;

        // Build an unreachable Normal AI (only a Scout, zero combat units, zero aircraft) facing
        // a high-wariness leader Team 2.
        let make_pact_view =
            |launched: Option<u32>, hold: bool, members: Vec<TeamId>, parts: Vec<PactPart>| {
                let mut v = ViewBuilder::new(30, 16)
                    .city(1, ME, off(4, 8), 4)
                    .city(2, PlayerId(2), off(10, 8), 4)
                    .unit(10, ME, UnitKind::Scout, off(5, 8))
                    .build();
                v.turn = 120;
                v.diplomacy.legacy = false;
                v.diplomacy.met = vec![TeamId(2), TeamId(3)];
                for p in &mut v.players {
                    p.alive = true;
                    p.cities = if p.team == TeamId(2) { 6 } else { 2 };
                    p.army = if p.team == TeamId(2) { 400 } else { 150 };
                }
                v.standings = [
                    (TeamId(0), PlayerId(0), 2, None),
                    (
                        TeamId(2),
                        PlayerId(2),
                        if hold { 10 } else { 7 },
                        hold.then_some(VictoryHold {
                            turns_held: 2,
                            turns_needed: 10,
                        }),
                    ),
                    (TeamId(3), PlayerId(3), 2, None),
                ]
                .map(|(team, member, vp, victory_hold)| TeamStanding {
                    fought: true,
                    team,
                    members: vec![member],
                    vp,
                    target: 10,
                    victory_hold,
                })
                .to_vec()
                .into();
                v.diplomacy.relations = vec![Relation {
                    a: TeamId(0),
                    b: TeamId(2),
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                }];
                v.diplomacy.actions.push(DiplomaticAction {
                    order: Order::DeclareWar {
                        against: TeamId(2),
                        breach: false,
                    },
                    effective_turn: 120,
                    cost: 0,
                    upkeep: 0,
                    betrayal: false,
                    betrayed_teams: Vec::new(),
                    new_wars: Vec::new(),
                    calls: Vec::new(),
                    also_agree: Vec::new(),
                    blocked_reason: None,
                });
                v.diplomacy.pact = Some(PactView {
                    betrayal_through: None,
                    target: TeamId(2),
                    members,
                    launched,
                    strength: 150,
                    target_strength: 400,
                    launch_percent: 100,
                    conquest: None,
                    neighbour: false,
                    join_blocked: None,
                    parts,
                });
                v
            };

        let pledge_any_seed = |v: &PlayerView| {
            (0..64u64).any(|seed| {
                let mut p =
                    Planner::new(v, Knobs::for_faction(Faction::India), Faction::India, seed);
                p.difficulty = legatum_core::AiDifficulty::Normal;
                assert!(!p.can_strike_war_target(TeamId(2)));
                matches!(
                    p.coalition_pledge(),
                    Some(Order::Coalition {
                        against: TeamId(2),
                        join: true
                    })
                )
            })
        };

        // 1. Pre-launch (launched = None, non-Hold): unreachable pledge MUST be preserved!
        let v_pre = make_pact_view(None, false, vec![TeamId(3)], Vec::new());
        assert!(
            pledge_any_seed(&v_pre),
            "pre-launch pledge must be preserved to protect coalition launch capacity"
        );

        // 2. Post-launch (launched = Some(110)): unreachable late joiner MUST be suppressed!
        let v_post = make_pact_view(Some(110), false, vec![TeamId(3)], Vec::new());
        assert!(
            !pledge_any_seed(&v_post),
            "post-launch unreachable coalition joiner must be suppressed"
        );

        // 3. Active Hold with >= 1 standing member -> unreachable joiner suppressed.
        let v_hold_redundant = make_pact_view(
            None,
            true,
            vec![TeamId(3)],
            vec![PactPart {
                team: TeamId(3),
                army: 150,
                distance: Some(6),
                reach: 100,
                no_city: None,
                counted: true,
                points: 150,
            }],
        );
        assert!(
            !pledge_any_seed(&v_hold_redundant),
            "redundant unreachable joiner on active Hold with >=1 standing member must be suppressed"
        );

        // 4. Active Hold with 0 standing members -> unreachable joiner preserved to allow launch.
        let v_hold_empty = make_pact_view(None, true, Vec::new(), Vec::new());
        assert!(
            pledge_any_seed(&v_hold_empty),
            "active Hold with 0 standing members must still allow pledge"
        );
        let v_hold_uncounted = make_pact_view(
            None,
            true,
            vec![TeamId(3)],
            vec![PactPart {
                team: TeamId(3),
                army: 150,
                distance: Some(6),
                reach: 0,
                no_city: None,
                counted: false,
                points: 0,
            }],
        );
        assert!(
            pledge_any_seed(&v_hold_uncounted),
            "active Hold with only non-standing (counted=false) members must still allow pledge"
        );
    }

    #[test]
    fn quick_alliance_exit_duration_weight_decay_and_cap() {
        // Duration curve: <=10 -> 100%, 20 -> 50%, >=30 -> 0%.
        assert_eq!(quick_exit_duration_weight_pct(0), 100);
        assert_eq!(quick_exit_duration_weight_pct(10), 100);
        assert_eq!(quick_exit_duration_weight_pct(20), 50);
        assert_eq!(quick_exit_duration_weight_pct(30), 0);
        assert_eq!(quick_exit_duration_weight_pct(45), 0);

        // Decay curve: <=40 -> 100%, 50 -> 50%, >=60 -> 0%.
        assert_eq!(quick_exit_decay_weight_pct(0), 100);
        assert_eq!(quick_exit_decay_weight_pct(40), 100);
        assert_eq!(quick_exit_decay_weight_pct(50), 50);
        assert_eq!(quick_exit_decay_weight_pct(60), 0);
        assert_eq!(quick_exit_decay_weight_pct(100), 0);

        // Live planner scoring: 10t -> -30, 20t -> -15, 30t -> 0, 4 exits -> -90 cap,
        // and decay at 40t (-30), 50t (-15), 60t (0 and pruned on reconcile).
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(12, 6), 3)
            .build();
        v.diplomacy.legacy = false;
        let partner = v.team_of(ENEMY);

        fn make_p<'a>(view: &'a PlayerView, partner: TeamId, exits: Vec<(u32, u8)>) -> Planner<'a> {
            let mut p = Planner::new(view, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            if !exits.is_empty() {
                p.campaigns.plan.quick_alliance_exits.insert(partner, exits);
            }
            p
        }

        v.turn = 46;
        assert_eq!(
            make_p(&v, partner, vec![(41, quick_exit_duration_weight_pct(10))])
                .quick_alliance_exit_penalty(partner),
            -30
        );
        assert_eq!(
            make_p(&v, partner, vec![(41, quick_exit_duration_weight_pct(20))])
                .quick_alliance_exit_penalty(partner),
            -15
        );
        assert_eq!(
            make_p(&v, partner, vec![(41, quick_exit_duration_weight_pct(30))])
                .quick_alliance_exit_penalty(partner),
            0
        );
        // 4 full-weight exits cap at -90 (not -120).
        assert_eq!(
            make_p(
                &v,
                partner,
                vec![(35, 100), (37, 100), (39, 100), (41, 100)]
            )
            .quick_alliance_exit_penalty(partner),
            -90
        );

        // Decay timeline from exit_turn = 41: +40t (T81) = -30, +50t (T91) = -15, +60t (T101) = 0.
        v.turn = 81;
        assert_eq!(
            make_p(&v, partner, vec![(41, 100)]).quick_alliance_exit_penalty(partner),
            -30
        );
        v.turn = 91;
        assert_eq!(
            make_p(&v, partner, vec![(41, 100)]).quick_alliance_exit_penalty(partner),
            -15
        );
        v.turn = 101;
        let mut p_prune = make_p(&v, partner, vec![(41, 100)]);
        assert_eq!(p_prune.quick_alliance_exit_penalty(partner), 0);
        p_prune.reconcile_alliance_memory();
        assert!(
            !p_prune
                .campaigns
                .plan
                .quick_alliance_exits
                .contains_key(&partner),
            "expired incidents must be pruned on reconcile"
        );
    }

    #[test]
    fn quick_alliance_exit_forgiving_exemptions_and_waivers() {
        let third = PlayerId(3);
        let teammate = PlayerId(1);
        let build_pair = |turn: u32, rel_state: RelationState, started_turn: u32| {
            let mut v = ViewBuilder::new(30, 18)
                .city(1, ME, off(4, 6), 3)
                .city(2, ENEMY, off(12, 6), 3)
                .city(3, third, off(22, 6), 3)
                .build();
            v.turn = turn;
            v.diplomacy.legacy = false;
            let me_t = v.team;
            let enemy_t = v.team_of(ENEMY);
            let third_t = v.team_of(third);
            v.diplomacy.met = vec![me_t, enemy_t, third_t];
            for p in &mut v.players {
                if p.id == ME || p.id == ENEMY || p.id == third {
                    p.alive = true;
                    p.cities = 2;
                } else if p.id == teammate {
                    // ViewBuilder puts PlayerId(1) on TeamId(0) by default; start solo.
                    p.alive = false;
                }
            }
            v.standings = vec![
                TeamStanding {
                    team: me_t,
                    members: vec![ME],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: enemy_t,
                    members: vec![ENEMY],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: third_t,
                    members: vec![third],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
            ]
            .into();
            v.diplomacy.relations = vec![
                legatum_core::diplomacy::Relation {
                    a: me_t,
                    b: enemy_t,
                    state: rel_state,
                    effective_turn: if rel_state == RelationState::Alliance {
                        started_turn
                    } else {
                        turn
                    },
                    guarantee_until: 0,
                    version: 2,
                    security: (rel_state == RelationState::Alliance).then_some(
                        legatum_core::diplomacy::SecurityTreaty {
                            id: 1,
                            started_turn,
                            protected_until: started_turn + 10,
                            coalition_target: None,
                        },
                    ),
                    war_id: (rel_state == RelationState::War).then_some(1),
                    declarers: Vec::new(),
                },
                legatum_core::diplomacy::Relation {
                    a: me_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
                legatum_core::diplomacy::Relation {
                    a: enemy_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            (v, enemy_t, third_t)
        };

        let run_step = |v40: &PlayerView,
                        v41: &PlayerView,
                        t40_orders: &[Order]|
         -> crate::campaign::CampaignMemory {
            let mut p40 = Planner::new(v40, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p40.difficulty = legatum_core::AiDifficulty::Normal;
            p40.reconcile_alliance_memory();
            p40.note_self_broke_allies(t40_orders);
            // Same-turn reconcile after recording self_broke_allies must be a no-op and preserve
            // self_broke_allies (kills removal of `if prev_turn == Some(turn) { return; }`).
            p40.reconcile_alliance_memory();
            let mem40 = p40.campaigns;

            let mut p41 = Planner::new(v41, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p41.difficulty = legatum_core::AiDifficulty::Normal;
            p41.campaigns = mem40;
            p41.reconcile_alliance_memory();
            // Calling reconcile twice on the same turn must be a no-op (no double count).
            p41.reconcile_alliance_memory();
            p41.campaigns
        };

        // Baseline quick exit (10t alliance: started 31, dropped on T41): records one (41, 100) incident.
        let (v40, enemy_t, third_t) = build_pair(40, RelationState::Alliance, 31);
        let (v41, _, _) = build_pair(41, RelationState::Peace, 31);
        let mem = run_step(&v40, &v41, &[]);
        assert_eq!(
            mem.plan.quick_alliance_exits.get(&enemy_t),
            Some(&vec![(41, 100)]),
            "unexempt partner quick exit must record exactly one full-weight incident"
        );

        // Continuing Alliance (T40 Alliance -> T41 Alliance) must NOT record an incident
        // (kills removal of the Peace-only check independently of side_went_to_war).
        let (v41_still_allied, _, _) = build_pair(41, RelationState::Alliance, 31);
        assert!(
            run_step(&v40, &v41_still_allied, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "continuing Alliance must never record a quick-exit incident"
        );

        // Long alliance (30t: started 11, dropped on T41): duration = 30 -> 0 weight, not recorded.
        let (v40_long, _, _) = build_pair(40, RelationState::Alliance, 11);
        let (v41_long, _, _) = build_pair(41, RelationState::Peace, 11);
        let mem_long = run_step(&v40_long, &v41_long, &[]);
        assert!(mem_long.plan.quick_alliance_exits.is_empty());

        // Gap > 1 turn (T40 -> T42): resets baseline without recording a false incident.
        let (mut v42, _, _) = build_pair(42, RelationState::Peace, 31);
        v42.turn = 42;
        let mem_gap = run_step(&v40, &v42, &[]);
        assert!(
            mem_gap.plan.quick_alliance_exits.is_empty(),
            "gap > 1 turn must reset baseline without recording false incidents"
        );

        // Exemption 1: self_broke_allies (Security break exempts; OpenBorders break does NOT).
        let mem_self = run_step(
            &v40,
            &v41,
            &[Order::BreakTreaty {
                with: enemy_t,
                agreement: legatum_core::diplomacy::Agreement::Security,
            }],
        );
        assert!(
            mem_self.plan.quick_alliance_exits.is_empty(),
            "self-issued BreakTreaty(Security) must exempt partner"
        );
        let mem_ob = run_step(
            &v40,
            &v41,
            &[Order::BreakTreaty {
                with: enemy_t,
                agreement: legatum_core::diplomacy::Agreement::OpenBorders,
            }],
        );
        assert_eq!(
            mem_ob.plan.quick_alliance_exits.get(&enemy_t),
            Some(&vec![(41, 100)]),
            "BreakTreaty(OpenBorders) must NOT exempt an Alliance exit"
        );

        // Exemption 2: multi-player own team (> 1 living player on v.team).
        let mut v41_multi = v41.clone();
        let mate_idx = v41_multi
            .players
            .iter()
            .position(|p| p.id == teammate)
            .unwrap();
        v41_multi.players[mate_idx].team = v41_multi.team;
        v41_multi.players[mate_idx].alive = true;
        let mem_multi = run_step(&v40, &v41_multi, &[]);
        assert!(
            mem_multi.plan.quick_alliance_exits.is_empty(),
            "multi-player own team (> 1 living member) must exempt"
        );
        // Dead teammate does NOT count as > 1 living player.
        v41_multi.players[mate_idx].alive = false;
        let mem_dead_mate = run_step(&v40, &v41_multi, &[]);
        assert_eq!(
            mem_dead_mate.plan.quick_alliance_exits.get(&enemy_t),
            Some(&vec![(41, 100)])
        );

        // Exemption 3: end_warring_alliances (two members of prev_side now at War).
        let mut v40_side = v40.clone();
        v40_side.diplomacy.relations[2].state = RelationState::Alliance;
        v40_side.diplomacy.relations[2].security = Some(legatum_core::diplomacy::SecurityTreaty {
            id: 2,
            started_turn: 30,
            protected_until: 40,
            coalition_target: None,
        });
        let mut v41_side = v41.clone();
        v41_side.diplomacy.relations[2].state = RelationState::War;
        v41_side.diplomacy.relations[2].war_id = Some(9);
        let mem_side = run_step(&v40_side, &v41_side, &[]);
        assert!(
            mem_side.plan.quick_alliance_exits.is_empty(),
            "end_warring_alliances dissolution must exempt"
        );

        // Exemption 4a: we are the public coalition leader (6 VP vs 3 VP -> 60% with +30% lead).
        let mut v40_lead = v40.clone();
        v40_lead.standings[0].vp = 6;
        let mut v41_lead = v41.clone();
        v41_lead.standings[0].vp = 6;
        assert!(
            run_step(&v40_lead, &v41_lead, &[])
                .plan
                .quick_alliance_exits
                .is_empty()
        );

        // Exemption 4a (isolated `prev_was_leader`): we led on T40 (6 VP vs 3 VP) but no longer
        // lead on T41 (3 VP vs 3 VP) — partner acted on T40 when we were leader.
        assert_eq!(coalition_target(&v40_lead), Some(v40_lead.team));
        assert_eq!(coalition_target(&v41), None);
        assert!(
            run_step(&v40_lead, &v41, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "prev_was_leader alone must exempt when we led on T40 but not T41"
        );

        // Exemption 4a (isolated `ally_progress_limit` = 70%): we are at 7/10 VP (70%) tied with
        // third_t (7/10 VP) so `coalition_target` is None, no pact, no Victory Hold.
        let mut v41_prog70 = v41.clone();
        v41_prog70.standings[0].vp = 7;
        v41_prog70.standings[2].vp = 7;
        assert_eq!(coalition_target(&v41_prog70), None);
        assert!(
            run_step(&v40, &v41_prog70, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "reaching 70% ally_progress_limit alone (without coalition_target) must exempt"
        );
        // Control just below 70% (6/10 VP tied) is NOT exempt.
        let mut v41_prog60 = v41.clone();
        v41_prog60.standings[0].vp = 6;
        v41_prog60.standings[2].vp = 6;
        assert_eq!(coalition_target(&v41_prog60), None);
        assert_eq!(
            run_step(&v40, &v41_prog60, &[])
                .plan
                .quick_alliance_exits
                .get(&enemy_t),
            Some(&vec![(41, 100)]),
            "tied 60% (< ally_progress_limit) must not exempt"
        );

        // Exemption 4b: we are pact.target.
        let mut v41_pact = v41.clone();
        v41_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: v41_pact.team,
            members: vec![enemy_t, third_t],
            launched: None,
            strength: 50,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        assert!(
            run_step(&v40, &v41_pact, &[])
                .plan
                .quick_alliance_exits
                .is_empty()
        );

        // Exemption 4c (isolated `own_hold`): VictoryHold active at 3/10 VP while third_t holds a
        // shorter countdown so `coalition_target` points to third_t (not us), progress < 70%, and
        // no pact — ONLY `own_hold` exempts.
        let mut v41_hold = v41.clone();
        v41_hold.standings[0].victory_hold = Some(legatum_core::view::VictoryHold {
            turns_held: 1,
            turns_needed: 5,
        });
        v41_hold.standings[2].victory_hold = Some(legatum_core::view::VictoryHold {
            turns_held: 2,
            turns_needed: 5,
        });
        assert_ne!(coalition_target(&v41_hold), Some(v41_hold.team));
        assert!(
            run_step(&v40, &v41_hold, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "own VictoryHold alone must exempt even without coalition_target or 70% VP"
        );

        // Exemption 5: partner lost a city since last turn (2 -> 1).
        let mut v41_lost_city = v41.clone();
        v41_lost_city
            .players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .cities = 1;
        assert!(
            run_step(&v40, &v41_lost_city, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "partner losing a city must exempt"
        );

        // Non-Peace transitions (War or eliminated) must NOT record a quick-exit incident.
        // Start partner with 0 cities on T40 so elimination (0 -> 0 cities) isolates the
        // living-partner check independently of the city-loss exemption.
        let (v41_war, _, _) = build_pair(41, RelationState::War, 31);
        assert!(
            run_step(&v40, &v41_war, &[])
                .plan
                .quick_alliance_exits
                .is_empty()
        );
        let mut v40_zero_cities = v40.clone();
        v40_zero_cities
            .players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .cities = 0;
        let mut v41_elim = v41.clone();
        let elim_p = v41_elim.players.iter_mut().find(|p| p.id == ENEMY).unwrap();
        elim_p.cities = 0;
        elim_p.alive = false;
        assert!(
            run_step(&v40_zero_cities, &v41_elim, &[])
                .plan
                .quick_alliance_exits
                .is_empty(),
            "eliminated partner (with 0 -> 0 cities) must be exempted by living-partner check"
        );

        // Waivers on recorded incident:
        // 1) Living third party on VictoryHold (neither allied to it) -> waived (0).
        let mut v_waive = v41.clone();
        v_waive.turn = 47;
        v_waive.standings[2].vp = 10;
        v_waive.standings[2].victory_hold = Some(legatum_core::view::VictoryHold {
            turns_held: 2,
            turns_needed: 5,
        });
        let mut p_w = Planner::new(
            &v_waive,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_w.campaigns = mem.clone();
        assert_eq!(
            p_w.quick_alliance_exit_penalty(enemy_t),
            0,
            "living third VictoryHold holder must waive quick-exit penalty"
        );
        // If partner is allied to the VictoryHold holder, NOT waived (-30).
        let mut v_allied_holder = v_waive.clone();
        v_allied_holder.diplomacy.relations[2].state = RelationState::Alliance;
        let mut p_ah = Planner::new(
            &v_allied_holder,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_ah.campaigns = mem.clone();
        assert_eq!(p_ah.quick_alliance_exit_penalty(enemy_t), -30);
        // If WE are allied to the VictoryHold holder, NOT waived (-30).
        let mut v_me_allied_holder = v_waive.clone();
        v_me_allied_holder.diplomacy.relations[1].state = RelationState::Alliance;
        let mut p_mah = Planner::new(
            &v_me_allied_holder,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_mah.campaigns = mem.clone();
        assert_eq!(
            p_mah.quick_alliance_exit_penalty(enemy_t),
            -30,
            "waiver must not apply when we are allied to the VictoryHold holder"
        );

        // 2) Living third party is pact.target: waived ONLY when partner is fighting it.
        let mut v_pt = v41.clone();
        v_pt.turn = 47;
        v_pt.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: third_t,
            members: vec![v_pt.team, enemy_t],
            launched: Some(46),
            strength: 100,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            parts: Vec::new(),
        });
        // Partner at Peace with pact.target -> NOT waived (-30).
        let mut p_pt_peace =
            Planner::new(&v_pt, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_pt_peace.campaigns = mem.clone();
        assert_eq!(p_pt_peace.quick_alliance_exit_penalty(enemy_t), -30);
        // Partner at War with pact.target -> waived (0).
        v_pt.diplomacy.relations[2].state = RelationState::War;
        v_pt.diplomacy.relations[2].war_id = Some(7);
        let mut p_pt_war = Planner::new(&v_pt, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_pt_war.campaigns = mem;
        assert_eq!(p_pt_war.quick_alliance_exit_penalty(enemy_t), 0);
    }

    #[test]
    fn quick_exit_term_is_second_never_folded_and_included_in_upkeep_rescue_base_score() {
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(10, 6), 3)
            .build();
        v.turn = 50;
        v.diplomacy.legacy = false;
        v.diplomacy.deals = true;
        let enemy_t = v.team_of(ENEMY);
        v.diplomacy.met = vec![v.team, enemy_t];
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: enemy_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
        v.economy.gold = 200;
        v.economy.gold_per_turn.total = 20;

        let order = Order::ProposeTreaty {
            to: enemy_t,
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = TreatyBudget::of(&v);

        let mut p_clean = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_clean.difficulty = legatum_core::AiDifficulty::Normal;
        let mut exp_clean = AllianceExplanation::default();
        let score_clean = p_clean
            .treaty_score_with_veto(
                enemy_t,
                TreatyKind::Alliance,
                &order,
                &budget,
                Some(&mut exp_clean),
            )
            .expect("clean alliance score");

        let mut p_pen = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_pen.difficulty = legatum_core::AiDifficulty::Normal;
        p_pen
            .campaigns
            .plan
            .quick_alliance_exits
            .insert(enemy_t, vec![(41, 100)]);
        let mut exp_pen = AllianceExplanation::default();
        let score_pen = p_pen
            .treaty_score_with_veto(
                enemy_t,
                TreatyKind::Alliance,
                &order,
                &budget,
                Some(&mut exp_pen),
            )
            .expect("penalized alliance score");

        assert_eq!(score_pen, score_clean - 30);
        assert_eq!(exp_pen.terms[0], ("Base score", -10));
        assert_eq!(exp_pen.terms[1], ("Left a recent Alliance early", -30));
        let finished = exp_pen.finish(Some(score_pen));
        assert!(
            finished
                .reasons
                .iter()
                .any(|r| r == "Left a recent Alliance early: -30"),
            "quick-exit reason must be visible and never folded into Other factors: {:?}",
            finished.reasons
        );

        // Upkeep-rescue (`NeedsUpkeepFunding`) base_score must include the -30 penalty.
        let mut v_tight = v.clone();
        v_tight.economy.gold = 0;
        v_tight.economy.gold_per_turn.total = 0;
        let mut p_tight_clean = Planner::new(
            &v_tight,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_tight_clean.difficulty = legatum_core::AiDifficulty::Normal;
        let base_clean = match p_tight_clean.treaty_score_with_veto(
            enemy_t,
            TreatyKind::Alliance,
            &order,
            &budget,
            None,
        ) {
            Err(crate::deals::TreatyVeto::NeedsUpkeepFunding { base_score, .. }) => base_score,
            other => panic!("expected NeedsUpkeepFunding for clean tight treasury, got {other:?}"),
        };
        let mut p_tight_pen = Planner::new(
            &v_tight,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_tight_pen.difficulty = legatum_core::AiDifficulty::Normal;
        p_tight_pen
            .campaigns
            .plan
            .quick_alliance_exits
            .insert(enemy_t, vec![(41, 100)]);
        let base_pen = match p_tight_pen.treaty_score_with_veto(
            enemy_t,
            TreatyKind::Alliance,
            &order,
            &budget,
            None,
        ) {
            Err(crate::deals::TreatyVeto::NeedsUpkeepFunding { base_score, .. }) => base_score,
            other => {
                panic!("expected NeedsUpkeepFunding for penalized tight treasury, got {other:?}")
            }
        };
        assert_eq!(
            base_pen,
            base_clean - 30,
            "NeedsUpkeepFunding base_score must include the quick-exit penalty"
        );
    }

    #[test]
    fn d1_fallback_declare_war_and_rome_overrides_respect_active_rival_hold() {
        use crate::fixture::ENEMY;
        use legatum_core::diplomacy::{DiplomaticAction, Relation};
        use legatum_core::view::{TeamStanding, VictoryHold};

        let holder = PlayerId(3);
        let build_rome_view = |with_rival_hold: bool, target_is_capital: bool| {
            let mut v = ViewBuilder::new(30, 20)
                .faction(Faction::Rome)
                .city(1, ME, off(4, 8), 4)
                .city(2, ENEMY, off(9, 8), 2)
                .city(3, holder, off(24, 14), 4)
                .unit(10, ME, UnitKind::Spearman, off(7, 8))
                .unit(11, ME, UnitKind::Spearman, off(8, 8))
                .unit(12, ME, UnitKind::Spearman, off(8, 9))
                .build();
            v.turn = 60;
            v.diplomacy.legacy = false;
            v.cities[1].is_capital = target_is_capital;
            v.cities[1].original_capital = target_is_capital;
            v.cities[1].original_capital_of = target_is_capital.then_some(ENEMY);
            v.cities[1].walls = false;
            let (me_t, enemy_t, holder_t) = (v.team, v.team_of(ENEMY), v.team_of(holder));
            v.diplomacy.met = vec![enemy_t, holder_t];
            v.diplomacy.relations = vec![
                Relation {
                    a: me_t,
                    b: enemy_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
                Relation {
                    a: me_t,
                    b: holder_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            v.diplomacy.actions = vec![enemy_t, holder_t]
                .into_iter()
                .map(|against| DiplomaticAction {
                    order: Order::DeclareWar {
                        against,
                        breach: false,
                    },
                    effective_turn: v.turn,
                    cost: 0,
                    upkeep: 0,
                    betrayal: false,
                    betrayed_teams: Vec::new(),
                    blocked_reason: None,
                    new_wars: Vec::new(),
                    calls: Vec::new(),
                    also_agree: Vec::new(),
                })
                .collect();
            v.standings = vec![
                TeamStanding {
                    team: me_t,
                    members: vec![ME],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: enemy_t,
                    members: vec![ENEMY],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: holder_t,
                    members: vec![holder],
                    vp: if with_rival_hold { 10 } else { 3 },
                    target: 10,
                    victory_hold: with_rival_hold.then_some(VictoryHold {
                        turns_held: 2,
                        turns_needed: 10,
                    }),
                    fought: true,
                },
            ]
            .into();
            (v, enemy_t, holder_t)
        };

        // 1. Control (no rival Hold): Rome's second-war override declares on the staged non-capital.
        let (v_ctrl, enemy_t, _) = build_rome_view(false, false);
        let mut p_ctrl = Planner::new(&v_ctrl, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_ctrl.difficulty = legatum_core::AiDifficulty::Normal;
        p_ctrl.campaigns.rome_second_target = Some(CityId(2));
        p_ctrl.campaigns.rome_second_enemy = Some(enemy_t);
        assert!(p_ctrl.rome_second_declaration().is_some());
        p_ctrl.plan_diplomacy();
        assert!(
            p_ctrl.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "without rival Hold, Rome second-war override must still declare: {:?}",
            p_ctrl.orders
        );

        // 2. Active rival Hold + non-capital side target: BOTH fallback DeclareWar AND Rome's
        //    second-war override are blocked, AND a planned DeclareWar against the Hold holder
        //    must NOT be stripped by Rome's override!
        let (v_hold, enemy_t, holder_t) = build_rome_view(true, false);
        let mut p_hold = Planner::new(&v_hold, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_hold.difficulty = legatum_core::AiDifficulty::Normal;
        p_hold.campaigns.rome_second_target = Some(CityId(2));
        p_hold.campaigns.rome_second_enemy = Some(enemy_t);
        assert!(p_hold.rome_second_declaration().is_some());
        assert!(p_hold.rival_hold_blocks_discretionary_side_war(enemy_t));
        assert!(!p_hold.rival_hold_blocks_discretionary_side_war(holder_t));
        // Even with a routed Contain plan against the Hold holder, Rome's second-war override
        // must neither declare on enemy_t nor wipe out DeclareWar(holder_t).
        p_hold.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against: holder_t },
            start_turn: 60,
            review_turn: 65,
            reserve: 0,
            value: 400,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_hold.plan_diplomacy();
        assert!(
            !p_hold.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "active rival Hold must block discretionary Rome side-war override: {:?}",
            p_hold.orders
        );
        assert!(
            p_hold.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "blocked Rome override must preserve DeclareWar against the Hold holder: {:?}",
            p_hold.orders
        );

        // 3. Fallback path (routed_plan == None) during active rival Hold also blocks discretionary
        //    side war on enemy_t while allowing DeclareWar on holder_t.
        let mut p_fallback =
            Planner::new(&v_hold, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_fallback.difficulty = legatum_core::AiDifficulty::Normal;
        p_fallback.plan_diplomacy();
        assert!(
            !p_fallback.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "fallback DeclareWar must not declare discretionary side war during rival Hold: {:?}",
            p_fallback.orders
        );
        assert!(
            p_fallback.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "fallback DeclareWar must still allow declaring on rival Hold holder: {:?}",
            p_fallback.orders
        );

        // 4a. Even with a decisive capital target in `rome_second_declaration`, an already-planned
        //     `DeclareWar` against the rival Hold holder is NEVER stripped.
        let (v_cap_holder, enemy_t, holder_t) = build_rome_view(true, true);
        let mut p_cap_holder = Planner::new(
            &v_cap_holder,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            7,
        );
        p_cap_holder.difficulty = legatum_core::AiDifficulty::Normal;
        p_cap_holder.campaigns.rome_second_target = Some(CityId(2));
        p_cap_holder.campaigns.rome_second_enemy = Some(enemy_t);
        p_cap_holder.plan_diplomacy();
        assert!(
            p_cap_holder.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "even a decisive capital target must not strip a planned DeclareWar on the Hold holder: {:?}",
            p_cap_holder.orders
        );

        // 4b. When already at War with the Hold holder (no pending holder declaration to strip),
        //     a decisive capital capture still clears during an active rival Hold.
        let mut v_cap = v_cap_holder.clone();
        v_cap.diplomacy.relations[1].state = RelationState::War;
        v_cap.diplomacy.actions.retain(
            |a| !matches!(a.order, Order::DeclareWar { against, .. } if against == holder_t),
        );
        let mut p_cap = Planner::new(&v_cap, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_cap.difficulty = legatum_core::AiDifficulty::Normal;
        p_cap.campaigns.rome_second_target = Some(CityId(2));
        p_cap.campaigns.rome_second_enemy = Some(enemy_t);
        p_cap.plan_diplomacy();
        assert!(
            p_cap.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "decisive capital capture must still clear when already at War with Hold holder: {:?}",
            p_cap.orders
        );

        // 5. Rome opening override (`rome_opening_city`, turn <= 50) also defers during an active
        //    rival Hold against a non-capital side target and preserves DeclareWar(holder_t).
        let (mut v_open, enemy_t, holder_t) = build_rome_view(true, false);
        v_open.turn = 30;
        let mut p_open = Planner::new(&v_open, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_open.difficulty = legatum_core::AiDifficulty::Normal;
        p_open.plan_routing = true;
        p_open.campaigns.rome_opening_target = Some(CityId(2));
        assert!(p_open.rome_opening_city().is_some());
        p_open.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against: holder_t },
            start_turn: 30,
            review_turn: 35,
            reserve: 0,
            value: 400,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_open.choose_rome_opening();
        p_open.plan_diplomacy();
        assert!(
            !p_open.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "active rival Hold must block discretionary Rome opening override with routing on: {:?}",
            p_open.orders
        );
        assert!(
            p_open.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "blocked Rome opening override must preserve DeclareWar against Hold holder: {:?}",
            p_open.orders
        );

        // 6. Walled capital side target in Rome opening must NEVER strip DeclareWar(holder_t)
        //    and leave an empty order list.
        let (mut v_walled_cap, enemy_t, holder_t) = build_rome_view(true, true);
        v_walled_cap.turn = 30;
        v_walled_cap.cities[1].walls = true;
        let mut p_walled = Planner::new(
            &v_walled_cap,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            7,
        );
        p_walled.difficulty = legatum_core::AiDifficulty::Normal;
        p_walled.plan_routing = true;
        p_walled.campaigns.rome_opening_target = Some(CityId(2));
        p_walled.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against: holder_t },
            start_turn: 30,
            review_turn: 35,
            reserve: 0,
            value: 400,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_walled.plan_diplomacy();
        assert!(
            p_walled.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "walled capital side target must never delete DeclareWar against Hold holder: {:?}",
            p_walled.orders
        );
        assert!(
            !p_walled.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "walled capital side target must not declare on non-holder: {:?}",
            p_walled.orders
        );

        // 7. Production Normal sequence (`plan_routing = true` + `choose_rome_second_war()` after
        //    `Contain { against: holder_t }` was chosen): Rome must keep the holder plan and
        //    declare on holder Team 3 rather than overwriting with a Campaign on Team 2.
        let (v_route, enemy_t, holder_t) = build_rome_view(true, false);
        let mut p_route = Planner::new(
            &v_route,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            7,
        );
        p_route.difficulty = legatum_core::AiDifficulty::Normal;
        p_route.plan_routing = true;
        p_route.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against: holder_t },
            start_turn: 60,
            review_turn: 65,
            reserve: 0,
            value: 400,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p_route.choose_rome_second_war();
        assert_eq!(
            p_route
                .campaigns
                .plan
                .active
                .as_ref()
                .and_then(|p| p.kind.war_target()),
            Some(holder_t),
            "choose_rome_second_war must preserve an active plan targeting the rival Hold holder"
        );
        p_route.plan_diplomacy();
        assert!(
            p_route.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == holder_t
            )),
            "routed Rome must declare on Hold holder Team 3: {:?}",
            p_route.orders
        );
        assert!(
            !p_route.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "routed Rome must not declare discretionary side war on Team 2: {:?}",
            p_route.orders
        );

        // 8. Being at 9/10 VP by itself must NOT exempt an ordinary non-VP town from the
        //    active rival-Hold side-war guard.
        let (mut v_9vp, enemy_t, _) = build_rome_view(true, false);
        v_9vp.standings[0].vp = 9;
        let mut p_9vp = Planner::new(&v_9vp, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
        p_9vp.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            !p_9vp.decisive_side_war_city(&v_9vp.cities[1]),
            "9/10 VP alone must not mark an ordinary non-VP town as a decisive closeout capture"
        );
        assert!(p_9vp.rome_override_blocked_by_rival_hold(&v_9vp.cities[1]));
        p_9vp.campaigns.rome_second_target = Some(CityId(2));
        p_9vp.campaigns.rome_second_enemy = Some(enemy_t);
        p_9vp.plan_diplomacy();
        assert!(
            !p_9vp.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against, .. } if *against == enemy_t
            )),
            "9/10 VP alone must not bypass active rival-Hold block for an ordinary town: {:?}",
            p_9vp.orders
        );
    }

    #[test]
    fn d2_pre_hold_peace_premium_and_all_exemptions() {
        use crate::fixture::ENEMY;
        use legatum_core::diplomacy::Relation;
        use legatum_core::view::{AircraftView, TeamStanding, VictoryHold};

        let third = PlayerId(3);
        let build_view = |leader_vp: u32, own_unit_pos: Hex| {
            let mut v = ViewBuilder::new(34, 20)
                .faction(Faction::Byzantium)
                .city(1, ME, off(4, 8), 4)
                .city(2, ENEMY, off(14, 8), 4)
                .city(3, third, off(28, 15), 4)
                .unit(10, ME, UnitKind::Spearman, own_unit_pos)
                .unit(11, ME, UnitKind::Spearman, off(4, 8))
                .unit(20, ENEMY, UnitKind::Spearman, off(14, 8))
                .build();
            v.turn = 140;
            v.diplomacy.legacy = false;
            v.diplomacy.deals = true;
            let (me_t, enemy_t, third_t) = (v.team, v.team_of(ENEMY), v.team_of(third));
            v.diplomacy.met = vec![enemy_t, third_t];
            v.diplomacy.relations = vec![
                Relation {
                    a: me_t,
                    b: enemy_t,
                    state: RelationState::War,
                    effective_turn: 120, // age 20 (past fresh-war window)
                    guarantee_until: 0,
                    version: 2,
                    security: None,
                    war_id: Some(1),
                    declarers: vec![enemy_t],
                },
                Relation {
                    a: me_t,
                    b: third_t,
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            v.standings = vec![
                TeamStanding {
                    team: me_t,
                    members: vec![ME],
                    vp: 4,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: enemy_t,
                    members: vec![ENEMY],
                    vp: leader_vp,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                TeamStanding {
                    team: third_t,
                    members: vec![third],
                    vp: 4,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
            ]
            .into();
            (v, enemy_t, third_t)
        };

        fn make_planner<'a>(v: &'a PlayerView, diff: legatum_core::AiDifficulty) -> Planner<'a> {
            let mut p = Planner::new(
                v,
                Knobs::for_faction(Faction::Byzantium),
                Faction::Byzantium,
                7,
            );
            p.difficulty = diff;
            p
        }

        // 1. Active, proposer-visible ground front (dist 2 <= CITY_SIGHT=3 with open path to
        //    off(14,8)) vs 9/10-VP pre-Hold leader -> -PRE_HOLD_PEACE_PREMIUM in peace_terms.
        let (v_active, enemy_t, third_t) = build_view(9, off(12, 8));
        let p_active = make_planner(&v_active, legatum_core::AiDifficulty::Normal);
        assert_eq!(
            p_active.pre_hold_peace_premium(enemy_t),
            -PRE_HOLD_PEACE_PREMIUM
        );
        assert!(
            p_active
                .peace_terms(enemy_t, 20, 0, false)
                .contains(&("pre-hold leader continuation", -PRE_HOLD_PEACE_PREMIUM)),
            "peace_terms must contain pre-hold leader continuation premium"
        );

        // 2. Normal-only & below-threshold (8/10 VP) negative controls.
        assert_eq!(
            make_planner(&v_active, legatum_core::AiDifficulty::Easy)
                .pre_hold_peace_premium(enemy_t),
            0
        );
        let (v_8vp, enemy_t, _) = build_view(8, off(12, 8));
        assert_eq!(
            make_planner(&v_8vp, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0
        );

        // 3. Hidden non-visible own unit (dist 4 > CITY_SIGHT=3, outside enemy territory, no
        //    recent combat) -> EXEMPT (0, prevents Pillar 5 quote leak).
        let (v_hidden, enemy_t, _) = build_view(9, off(10, 8));
        assert_eq!(
            make_planner(&v_hidden, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "hidden unit outside enemy sight must not activate D2 premium"
        );

        // 4. Mountain barrier exemption: set every row of column 12 to Mountains; even with a
        //    Spearman right beside the ridge at off(10,8) or off(11,8) (even on an enemy-owned
        //    tile!), there is no path or legal attack across the mountains -> EXEMPT (0).
        let (mut v_mtn, enemy_t, _) = build_view(9, off(11, 8));
        for row in 0..20 {
            let pos = off(12, row);
            if let Some(i) = v_mtn.index(pos) {
                v_mtn.tiles[i].terrain = Some(legatum_core::Terrain::Mountains);
            }
        }
        if let Some(i) = v_mtn.index(off(11, 8)) {
            v_mtn.tiles[i].owner = Some(ENEMY);
        }
        let p_mtn = make_planner(&v_mtn, legatum_core::AiDifficulty::Normal);
        assert!(!p_mtn.reachable_war_target(enemy_t));
        assert!(!p_mtn.credible_incoming_pressure(enemy_t));
        assert_eq!(
            p_mtn.pre_hold_peace_premium(enemy_t),
            0,
            "mountain-blocked unreachable front must be exempted from pre-Hold Peace premium"
        );

        // 4b. Disabled `SwissAlpinePasses`: place Swiss Spearman at off(11,8) with enemy city at
        //     off(13,8) (dist 2 over Ocean at off(12,8) so LOS is clear) and Mountains across the
        //     rest of column 12 so the only path crosses a Mountain pass. Active with default
        //     SwissAlpinePasses (-50), exempt (0) when `FactionRule::SwissAlpinePasses` is off!
        let (mut v_swiss, enemy_t, _) = build_view(9, off(11, 8));
        v_swiss.cities[1].pos = off(13, 8);
        v_swiss.units.retain(|u| u.id != legatum_core::UnitId(20));
        for p in &mut v_swiss.players {
            if p.id == ME {
                p.faction = Faction::Switzerland;
            }
        }
        for row in 0..20 {
            let pos = off(12, row);
            if let Some(i) = v_swiss.index(pos) {
                v_swiss.tiles[i].terrain = Some(if row == 8 {
                    legatum_core::Terrain::Ocean
                } else {
                    legatum_core::Terrain::Mountains
                });
            }
        }
        let mut p_swiss_on = Planner::new(
            &v_swiss,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p_swiss_on.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_swiss_on.pre_hold_peace_premium(enemy_t),
            -PRE_HOLD_PEACE_PREMIUM,
            "Swiss Spearman with SwissAlpinePasses enabled must reach across the Mountain pass"
        );
        let mut v_swiss_off = v_swiss.clone();
        v_swiss_off
            .rule_experiments
            .faction_rules_off
            .insert(legatum_core::experiments::FactionRule::SwissAlpinePasses);
        let mut p_swiss_off = Planner::new(
            &v_swiss_off,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p_swiss_off.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_swiss_off.pre_hold_peace_premium(enemy_t),
            0,
            "Swiss Spearman with SwissAlpinePasses disabled must be exempted across Mountains"
        );

        // 5. Inactive / distant front (age 20 > 8, units 10 hexes away, no air strike) -> EXEMPT (0).
        let (v_inactive, enemy_t, _) = build_view(9, off(4, 9));
        assert_eq!(
            make_planner(&v_inactive, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "stale inactive front must be exempted from pre-Hold Peace premium"
        );

        // 6. Recent mutually observed combat (`war_fights` within 8 turns) keeps the front active.
        let mut p_recent_fight = make_planner(&v_inactive, legatum_core::AiDifficulty::Normal);
        p_recent_fight
            .campaigns
            .plan
            .war_fights
            .insert(enemy_t, 136);
        assert_eq!(
            p_recent_fight.pre_hold_peace_premium(enemy_t),
            -PRE_HOLD_PEACE_PREMIUM,
            "recent mutually observed combat in this war must keep D2 active"
        );

        // 7. Lone Scout near leader on an otherwise inactive front -> EXEMPT (0).
        let v_scout = ViewBuilder {
            view: v_inactive.clone(),
        }
        .unit(55, ME, UnitKind::Scout, off(12, 8))
        .build();
        assert_eq!(
            make_planner(&v_scout, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "Scout alone must not count as an active combat front"
        );

        // 8. Air strike: hidden rear hangar (outside enemy sight) must NOT leak into D2 (0),
        //    while a Bomber in a border hangar mutually visible to the enemy city qualifies (-50).
        let make_bomber = || AircraftView {
            id: legatum_core::UnitId(60),
            owner: ME,
            kind: UnitKind::Bomber,
            city: CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: None,
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            resting_heal: Default::default(),
        };
        let mut v_air_hidden = v_inactive.clone();
        v_air_hidden.cities[1].pos = off(11, 8); // dist 7 > CITY_SIGHT=3 -> hangar hidden from enemy!
        v_air_hidden.cities[1].visible = true;
        v_air_hidden.aircraft.push(make_bomber());
        assert_eq!(
            make_planner(&v_air_hidden, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "hidden rear hangar Bomber must NOT leak into shared quote/reply D2 score"
        );
        let mut v_air_visible = v_air_hidden.clone();
        v_air_visible.cities[1].pos = off(7, 8); // dist 3 <= CITY_SIGHT=3 -> hangar visible in air_sightings!
        assert_eq!(
            make_planner(&v_air_visible, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            -PRE_HOLD_PEACE_PREMIUM,
            "Bomber in mutually visible border hangar within range must qualify as active front"
        );

        // 9. Living third-party VictoryHold -> EXEMPT (0).
        let mut v_third_hold = v_active.clone();
        v_third_hold
            .standings
            .iter_mut()
            .find(|s| s.team == third_t)
            .unwrap()
            .victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert_eq!(
            make_planner(&v_third_hold, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "living third-party VictoryHold must exempt pre-Hold Peace premium"
        );

        // 10. Own active VictoryHold -> EXEMPT (0).
        let mut v_own_hold = v_active.clone();
        v_own_hold.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert_eq!(
            make_planner(&v_own_hold, legatum_core::AiDifficulty::Normal)
                .pre_hold_peace_premium(enemy_t),
            0,
            "own active VictoryHold must exempt pre-Hold Peace premium"
        );

        // 11. Survival emergency (`endangered_by` / `collapsing` / `city_falling_to`) -> EXEMPT (0).
        let mut v_danger = ViewBuilder {
            view: v_active.clone(),
        }
        .unit(70, ENEMY, UnitKind::Knight, off(5, 8))
        .unit(71, ENEMY, UnitKind::Knight, off(5, 9))
        .build();
        v_danger.cities[0].hp = v_danger.cities[0].max_hp / 4;
        v_danger.units.retain(|u| u.id != legatum_core::UnitId(11));
        let p_danger = make_planner(&v_danger, legatum_core::AiDifficulty::Normal);
        assert!(p_danger.endangered_by(enemy_t));
        assert_eq!(
            p_danger.pre_hold_peace_premium(enemy_t),
            0,
            "survival emergency must exempt pre-Hold Peace premium"
        );
    }

    #[test]
    fn third_party_betrayer_filter_and_waiver_rules() {
        use legatum_core::diplomacy::pact::PactView;
        use legatum_core::diplomacy::{Betrayal, RelationState};
        use legatum_core::view::{TeamStanding, VictoryHold};

        let make_view = || {
            let mut setup = legatum_core::GameSetup::all_ai(44);
            setup.width = 30;
            setup.height = 20;
            setup.players.truncate(4);
            let mut s = legatum_core::game::blank_game(
                &setup,
                legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
            );
            s.turn = 80;
            let teams = s.teams();
            s.diplomacy.as_mut().unwrap().meet_all(&teams);
            let mut v = legatum_core::player_view(&s, PlayerId(0));
            v.economy.gold = 200;
            v.economy.gold_per_turn.total = 20;
            v.standings = [0, 1, 2, 3]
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
            v.diplomacy.betrayals = vec![Betrayal {
                by: TeamId(1),
                against: TeamId(2),
                turn: 70,
                until: 90,
            }];
            v
        };

        // 1. Qualifying third-party betrayal applies on all difficulties.
        let v_base = make_view();
        assert!(third_party_betrayer(&v_base, TeamId(1)));
        let probe = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let budget = TreatyBudget::of(&v_base);
        for diff in [
            legatum_core::AiDifficulty::VeryEasy,
            legatum_core::AiDifficulty::Easy,
            legatum_core::AiDifficulty::Normal,
        ] {
            let mut p = Planner::new(&v_base, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = diff;
            let mut expl = AllianceExplanation::default();
            let s_betray = p
                .treaty_score_with_veto(
                    TeamId(1),
                    TreatyKind::Alliance,
                    &probe,
                    &budget,
                    Some(&mut expl),
                )
                .unwrap();
            assert_eq!(expl.terms[0], ("Base score", -10));
            assert_eq!(
                expl.terms[1],
                ("betrayed another", -THIRD_PARTY_BETRAYAL_PENALTY),
                "betrayed another must be slot 2 right after Base score on {diff:?}"
            );
            let mut v_clean = v_base.clone();
            v_clean.diplomacy.betrayals.clear();
            let mut p_clean = Planner::new(
                &v_clean,
                Knobs::for_faction(Faction::Rome),
                Faction::Rome,
                1,
            );
            p_clean.difficulty = diff;
            let s_clean = p_clean
                .treaty_score_with_veto(TeamId(1), TreatyKind::Alliance, &probe, &budget, None)
                .unwrap();
            assert_eq!(s_betray, s_clean - THIRD_PARTY_BETRAYAL_PENALTY);
        }

        // 2. Expired record is ignored.
        let mut v_exp = v_base.clone();
        v_exp.diplomacy.betrayals[0].until = v_exp.turn;
        assert!(!third_party_betrayer(&v_exp, TeamId(1)));

        // 3. Direct betrayal against v.team is ignored by third_party_betrayer and caught by BrokenPact.
        let mut v_direct = v_base.clone();
        v_direct.diplomacy.betrayals[0].against = TeamId(0);
        assert!(!third_party_betrayer(&v_direct, TeamId(1)));
        let p_direct = Planner::new(
            &v_direct,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        assert_eq!(
            p_direct.treaty_score_with_veto(TeamId(1), TreatyKind::Alliance, &probe, &budget, None),
            Err(crate::deals::TreatyVeto::Public(
                crate::deals::DealRefusalReason::BrokenPact
            ))
        );

        // 4. Unmet victim is ignored.
        let mut v_unmet = v_base.clone();
        v_unmet.diplomacy.met.retain(|&t| t != TeamId(2));
        assert!(!third_party_betrayer(&v_unmet, TeamId(1)));

        // 5. Victim holding victory, within 2 VP of target, pact.target, or at War with us is ignored.
        let mut v_vic_hold = v_base.clone();
        v_vic_hold.standings[2].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 10,
        });
        assert!(!third_party_betrayer(&v_vic_hold, TeamId(1)));

        let mut v_vic_near = v_base.clone();
        v_vic_near.standings[2].vp = 8; // within 2 VP of 10
        assert!(!third_party_betrayer(&v_vic_near, TeamId(1)));

        let mut v_vic_pact = v_base.clone();
        v_vic_pact.diplomacy.pact = Some(PactView {
            target: TeamId(2),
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
        assert!(!third_party_betrayer(&v_vic_pact, TeamId(1)));

        let mut v_vic_war = v_base.clone();
        v_vic_war
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(2)))
            .unwrap()
            .state = RelationState::War;
        assert!(!third_party_betrayer(&v_vic_war, TeamId(1)));

        // 6. Victim eliminated within 20-turn window STILL counts (even if it died at 8/10 VP).
        let mut v_elim = v_base.clone();
        v_elim.players[2].alive = false;
        v_elim.standings[2].vp = 8;
        assert!(
            third_party_betrayer(&v_elim, TeamId(1)),
            "finishing off the victim must never clear a betrayal record"
        );

        // 7. Seed 2200202 T290-291 pattern: third team (Team 3) holds victory, other (Team 1) is
        //    fighting it (or not allied to it), v.team (Team 0) is pledged / NOT yet at War -> waived!
        let mut v_hold_waive = v_base.clone();
        v_hold_waive.standings[3].vp = 10;
        v_hold_waive.standings[3].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        v_hold_waive
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(1), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        v_hold_waive.diplomacy.pact = Some(PactView {
            target: TeamId(3),
            members: vec![TeamId(0)],
            launched: None,
            strength: 100,
            target_strength: 200,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
        });
        assert!(
            !third_party_betrayer(&v_hold_waive, TeamId(1)),
            "living third-party Victory Holder must waive penalty even before v.team is at War"
        );
        // If Team 1 is allied to the Victory Holder Team 3 -> NOT waived!
        let mut v_allied_holder = v_hold_waive.clone();
        v_allied_holder
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(1), TeamId(3)))
            .unwrap()
            .state = RelationState::Alliance;
        assert!(
            third_party_betrayer(&v_allied_holder, TeamId(1)),
            "ally of the Victory Holder must NOT receive the stopping-the-winner waiver"
        );
        // If v.team itself is holding victory (not a third team) -> NOT waived!
        let mut v_self_hold = v_base.clone();
        v_self_hold.standings[0].vp = 10;
        v_self_hold.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert!(third_party_betrayer(&v_self_hold, TeamId(1)));

        // 8. Waiver 2: pact.target (non-holder) with other at War with pact.target.
        let mut v_pact_waive = v_base.clone();
        v_pact_waive.diplomacy.pact = Some(PactView {
            target: TeamId(3),
            members: vec![TeamId(0)],
            launched: None,
            strength: 100,
            target_strength: 200,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
        });
        // Not waived yet when Team 1 is at Peace with pact.target.
        assert!(third_party_betrayer(&v_pact_waive, TeamId(1)));
        // Once Team 1 is at War with pact.target and v.team is in pact.members -> waived!
        v_pact_waive
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(1), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        assert!(!third_party_betrayer(&v_pact_waive, TeamId(1)));
        // If v.team is neither in pact.members nor at War with pact.target -> NOT waived!
        let mut v_pact_uninvolved = v_pact_waive.clone();
        v_pact_uninvolved
            .diplomacy
            .pact
            .as_mut()
            .unwrap()
            .members
            .clear();
        assert!(third_party_betrayer(&v_pact_uninvolved, TeamId(1)));
        // If v.team is at War with pact.target (even outside pact.members) -> waived!
        v_pact_uninvolved
            .diplomacy
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        assert!(!third_party_betrayer(&v_pact_uninvolved, TeamId(1)));

        // 9. Betrayer itself holding victory or being pact.target -> NEVER waived!
        let mut v_betrayer_holder = v_hold_waive.clone();
        v_betrayer_holder.standings[1].vp = 10;
        v_betrayer_holder.standings[1].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 10,
        });
        assert!(
            third_party_betrayer(&v_betrayer_holder, TeamId(1)),
            "a betrayer holding victory must NEVER be waived"
        );
        let mut v_betrayer_pact = v_hold_waive.clone();
        v_betrayer_pact.diplomacy.pact.as_mut().unwrap().target = TeamId(1);
        assert!(
            third_party_betrayer(&v_betrayer_pact, TeamId(1)),
            "a betrayer that is pact.target must NEVER be waived"
        );
    }

    #[test]
    fn third_party_betrayal_independent_of_danger_visible_in_slot_2_and_in_upkeep_rescue() {
        use legatum_core::diplomacy::{
            Betrayal, DiplomaticAction, NewWar, PeaceProposal, ProposalId, RelationState,
        };
        use legatum_core::view::TeamStanding;

        let mut setup = legatum_core::GameSetup::all_ai(44);
        setup.width = 30;
        setup.height = 20;
        setup.players.truncate(4);
        let mut s = legatum_core::game::blank_game(
            &setup,
            legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
        );
        s.turn = 80;
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        // Found cities so endangered() can trigger cleanly on the endangered copy.
        let cap0 = Hex::from_offset(4, 4);
        let cap3 = Hex::from_offset(22, 14);
        for (pid, pos) in [(PlayerId(0), cap0), (PlayerId(3), cap3)] {
            let settler = legatum_core::game::spawn_unit(&mut s, pid, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        legatum_core::visibility::update_explored(&mut s);
        let mut s_danger = s.clone();
        // Put Team 3 at War with Team 0 and spawn a strong army right next to Rome.
        s_danger
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(3)))
            .unwrap()
            .state = RelationState::War;
        for pos in [
            Hex::from_offset(5, 4),
            Hex::from_offset(4, 5),
            Hex::from_offset(3, 4),
            Hex::from_offset(5, 3),
        ] {
            legatum_core::game::spawn_unit(&mut s_danger, PlayerId(3), UnitKind::Knight, pos);
        }
        legatum_core::visibility::update_explored(&mut s_danger);
        let mut v_safe = legatum_core::player_view(&s, PlayerId(0));
        let mut v_danger = legatum_core::player_view(&s_danger, PlayerId(0));
        let betrayal = Betrayal {
            by: TeamId(1),
            against: TeamId(2),
            turn: 70,
            until: 90,
        };
        v_safe.diplomacy.betrayals = vec![betrayal.clone()];
        v_danger.diplomacy.betrayals = vec![betrayal];

        let probe = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        for diff in [
            legatum_core::AiDifficulty::VeryEasy,
            legatum_core::AiDifficulty::Easy,
            legatum_core::AiDifficulty::Normal,
        ] {
            let mut p_safe =
                Planner::new(&v_safe, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p_safe.difficulty = diff;
            let mut p_danger = Planner::new(
                &v_danger,
                Knobs::for_faction(Faction::Rome),
                Faction::Rome,
                1,
            );
            p_danger.difficulty = diff;
            assert!(!p_safe.endangered());
            assert!(
                p_danger.endangered(),
                "danger fixture must trigger endangered()"
            );
            let mut expl_safe = AllianceExplanation::default();
            let mut expl_danger = AllianceExplanation::default();
            let _ = p_safe
                .treaty_score_with_veto(
                    TeamId(1),
                    TreatyKind::Alliance,
                    &probe,
                    &TreatyBudget::of(&v_safe),
                    Some(&mut expl_safe),
                )
                .unwrap();
            let _ = p_danger
                .treaty_score_with_veto(
                    TeamId(1),
                    TreatyKind::Alliance,
                    &probe,
                    &TreatyBudget::of(&v_danger),
                    Some(&mut expl_danger),
                )
                .unwrap();
            assert_eq!(
                expl_safe.terms[1],
                ("betrayed another", -THIRD_PARTY_BETRAYAL_PENALTY)
            );
            assert_eq!(
                expl_danger.terms[1],
                ("betrayed another", -THIRD_PARTY_BETRAYAL_PENALTY),
                "endangered() must never waive or change the betrayed another term on {diff:?}"
            );
        }

        // Max notes + max terms: "betrayed another: -15" stays visible and is never folded.
        let mut v_full = v_danger.clone();
        v_full.standings = [0, 1, 2, 3]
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
        let proposal = PeaceProposal {
            id: ProposalId(42),
            kind: TreatyKind::Alliance,
            from: TeamId(1),
            to: TeamId(0),
            proposer: PlayerId(1),
            created_turn: 80,
            respond_by: 82,
            relation_version: 1,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            settlement: None,
            consents: Vec::new(),
            needs: vec![TeamId(0)],
            required_teams: vec![TeamId(1), TeamId(0)],
            explanation: None,
        };
        let accept_order = Order::RespondToProposal {
            proposal: proposal.id,
            accept: true,
            explanation: None,
        };
        v_full.diplomacy.actions.push(DiplomaticAction {
            order: accept_order.clone(),
            effective_turn: 81,
            cost: 0,
            upkeep: 1,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: vec![
                NewWar {
                    team: TeamId(0),
                    enemy: TeamId(2),
                },
                NewWar {
                    team: TeamId(1),
                    enemy: TeamId(3),
                },
            ],
            calls: vec![NewWar {
                team: TeamId(0),
                enemy: TeamId(2),
            }],
            also_agree: Vec::new(),
            blocked_reason: Some("Synthetic public block note".into()),
        });
        let mut p_full = Planner::new(&v_full, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_full.difficulty = legatum_core::AiDifficulty::Normal;
        let mut expl_full = AllianceExplanation::default();
        let base = p_full.treaty_score_with_veto(
            TeamId(1),
            TreatyKind::Alliance,
            &accept_order,
            &TreatyBudget { held: 2 },
            Some(&mut expl_full),
        );
        let finished = p_full.explain_response(
            &proposal,
            TeamId(1),
            base,
            base.ok(),
            &accept_order,
            expl_full,
        );
        assert!(
            finished.reasons.len() <= 12,
            "core accepts at most 12 reasons: {:?}",
            finished.reasons
        );
        let base_idx = finished
            .reasons
            .iter()
            .position(|r| r == "Base score: -10")
            .expect("Base score visible");
        assert_eq!(
            finished.reasons.get(base_idx + 1).map(String::as_str),
            Some("betrayed another: -15"),
            "betrayed another must stay visible right after Base score even under max notes/terms: {:?}",
            finished.reasons
        );

        // Upkeep rescue: NeedsUpkeepFunding.base_score includes the -15 betrayal penalty.
        let mut v_rescue = v_safe.clone();
        v_rescue.economy.gold = 5;
        v_rescue.economy.gold_per_turn.total = 0; // solvent without upkeep, deficit with 1g/t upkeep
        let mut v_rescue_clean = v_rescue.clone();
        v_rescue_clean.diplomacy.betrayals.clear();
        let p_rescue = Planner::new(
            &v_rescue,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        let p_rescue_clean = Planner::new(
            &v_rescue_clean,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        let b_betray = p_rescue.treaty_score_with_veto(
            TeamId(1),
            TreatyKind::Alliance,
            &probe,
            &TreatyBudget::of(&v_rescue),
            None,
        );
        let b_clean = p_rescue_clean.treaty_score_with_veto(
            TeamId(1),
            TreatyKind::Alliance,
            &probe,
            &TreatyBudget::of(&v_rescue_clean),
            None,
        );
        match (b_betray, b_clean) {
            (
                Err(crate::deals::TreatyVeto::NeedsUpkeepFunding {
                    floor_gold: f1,
                    base_score: s1,
                }),
                Err(crate::deals::TreatyVeto::NeedsUpkeepFunding {
                    floor_gold: f2,
                    base_score: s2,
                }),
            ) => {
                assert_eq!(f1, f2);
                assert_eq!(
                    s1,
                    s2 - THIRD_PARTY_BETRAYAL_PENALTY,
                    "upkeep-rescue base_score must include the -15 third-party betrayal penalty"
                );
            }
            other => panic!("expected NeedsUpkeepFunding for both, got {other:?}"),
        }
    }

    #[test]
    fn betrayer_side_prices_reputation_in_alliance_war_opportunity_and_calls() {
        use legatum_core::diplomacy::pact::PactView;
        use legatum_core::diplomacy::{DiplomaticAction, ProposalId, WarCall};
        use legatum_core::view::{TeamStanding, VictoryHold};

        let mut setup = legatum_core::GameSetup::all_ai(44);
        setup.width = 30;
        setup.height = 20;
        setup.players.truncate(3);
        let mut s = legatum_core::game::blank_game(
            &setup,
            legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
        );
        s.turn = 60;
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        let mut v = legatum_core::player_view(&s, PlayerId(0));
        v.standings = [0, 1, 2]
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

        // Living met third party (Team 2) at Peace with Team 1 -> reputation exposed.
        assert!(betrayal_reputation_exposed(&v, TeamId(1)));
        // Target holding victory, within 2 VP, or pact.target -> NOT exposed.
        let mut v_hold = v.clone();
        v_hold.standings[1].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 10,
        });
        assert!(!betrayal_reputation_exposed(&v_hold, TeamId(1)));
        let mut v_near = v.clone();
        v_near.standings[1].vp = 8;
        assert!(!betrayal_reputation_exposed(&v_near, TeamId(1)));
        let mut v_pact = v.clone();
        v_pact.diplomacy.pact = Some(PactView {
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
        assert!(!betrayal_reputation_exposed(&v_pact, TeamId(1)));
        // 2-team duel (no living third party) -> NOT exposed.
        let mut v_duel = v.clone();
        v_duel.players[2].alive = false;
        assert!(!betrayal_reputation_exposed(&v_duel, TeamId(1)));
        // Unmet third party does NOT count as a witness -> NOT exposed.
        let mut v_unmet = v.clone();
        v_unmet.diplomacy.met.retain(|&t| t != TeamId(2));
        assert!(
            !betrayal_reputation_exposed(&v_unmet, TeamId(1)),
            "unmet living third parties must not count as witnesses in betrayal_reputation_exposed"
        );

        // 4-player setup where Team 3 is a living met witness at Peace with Team 1.
        let mut setup4 = legatum_core::GameSetup::all_ai(44);
        setup4.width = 30;
        setup4.height = 20;
        setup4.players.truncate(4);
        let mut s4 = legatum_core::game::blank_game(
            &setup4,
            legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
        );
        s4.turn = 60;
        let teams4 = s4.teams();
        s4.diplomacy.as_mut().unwrap().meet_all(&teams4);
        let mut v4 = legatum_core::player_view(&s4, PlayerId(0));
        assert!(betrayal_reputation_exposed(&v4, TeamId(1)));
        assert!(!declare_war_is_betrayal(&v4, TeamId(1)));
        v4.diplomacy.actions.push(DiplomaticAction {
            order: Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            },
            effective_turn: 60,
            cost: 0,
            upkeep: 0,
            betrayal: true,
            betrayed_teams: vec![TeamId(1)],
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        });
        assert!(declare_war_is_betrayal(&v4, TeamId(1)));

        // Direct test of `alliance_war_opportunity`: when war value sits inside the +15
        // reputation bar, a met living third-party witness suppresses leaving the Alliance,
        // whereas targeting a Victory Holder or having no living third party allows it.
        let mut s_opp = legatum_core::game::blank_game(
            &setup4,
            legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
        );
        s_opp.turn = 80;
        for (pid, pos) in [
            (PlayerId(0), Hex::from_offset(4, 10)),
            (PlayerId(1), Hex::from_offset(9, 10)),
            (PlayerId(2), Hex::from_offset(24, 4)),
            (PlayerId(3), Hex::from_offset(24, 16)),
        ] {
            let settler = legatum_core::game::spawn_unit(&mut s_opp, pid, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut s_opp, settler, &mut vec![]).unwrap();
        }
        for pos in [
            Hex::from_offset(5, 10),
            Hex::from_offset(6, 10),
            Hex::from_offset(7, 10),
            Hex::from_offset(8, 10),
        ] {
            legatum_core::game::spawn_unit(&mut s_opp, PlayerId(0), UnitKind::Knight, pos);
        }
        legatum_core::visibility::update_explored(&mut s_opp);
        let opp_teams = s_opp.teams();
        s_opp.diplomacy.as_mut().unwrap().meet_all(&opp_teams);
        let mut v_opp = legatum_core::player_view(&s_opp, PlayerId(0));
        v_opp.players[0].army = 100;
        v_opp.players[1].army = 100;
        v_opp.standings = [0, 1, 2, 3]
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
        // Find an aggression knob right between the clean bar and clean bar + 15.
        let mut found_threshold = false;
        for agg in 0..=100 {
            let mut knobs = Knobs::for_faction(Faction::Rome);
            knobs.aggression = agg;
            let p_exposed = Planner::new(&v_opp, knobs, Faction::Rome, 1);
            let mut v_no_witness = v_opp.clone();
            v_no_witness.players[2].alive = false;
            v_no_witness.players[3].alive = false;
            let p_no_witness = Planner::new(&v_no_witness, knobs, Faction::Rome, 1);
            if p_no_witness.alliance_war_opportunity(TeamId(1))
                && !p_exposed.alliance_war_opportunity(TeamId(1))
            {
                let mut v_holder = v_opp.clone();
                v_holder.standings[1].victory_hold = Some(VictoryHold {
                    turns_held: 1,
                    turns_needed: 10,
                });
                let p_holder = Planner::new(&v_holder, knobs, Faction::Rome, 1);
                assert!(
                    p_holder.alliance_war_opportunity(TeamId(1)),
                    "targeting a Victory Holder must not pay the +15 betrayal reputation bar"
                );
                found_threshold = true;
                break;
            }
        }
        assert!(
            found_threshold,
            "alliance_war_opportunity must raise its threshold by +15 when third-party witnesses exist"
        );

        // Mutation-killing test 1: `plan_diplomacy` applies `-15` (`call_betrayal_cost`) to an
        // offensive Call to Arms when joining would betray a former ally with a living met witness.
        let mut s_call = s_opp.clone();
        s_call
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(2)))
            .unwrap()
            .state = RelationState::Alliance;
        s_call
            .diplomacy
            .as_mut()
            .unwrap()
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(2), TeamId(1)))
            .unwrap()
            .state = RelationState::War;
        let call = WarCall {
            id: ProposalId(77),
            team: TeamId(0),
            ally: TeamId(2),
            target: TeamId(1),
            created_turn: 80,
            respond_by: 81,
            alliance_version: 1,
            war_version: 1,
        };
        let join_order = Order::RespondToProposal {
            proposal: call.id,
            accept: true,
            explanation: None,
        };
        let decline_order = Order::RespondToProposal {
            proposal: call.id,
            accept: false,
            explanation: None,
        };
        let mut v_call_base = legatum_core::player_view(&s_call, PlayerId(0));
        v_call_base.standings = [0, 1, 2, 3]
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
        v_call_base.players[0].army = 100;
        v_call_base.players[2].army = 50;
        v_call_base.diplomacy.calls.push(call.clone());
        v_call_base.diplomacy.actions.push(DiplomaticAction {
            order: join_order.clone(),
            effective_turn: 81,
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        });
        v_call_base.diplomacy.actions.push(DiplomaticAction {
            order: decline_order,
            effective_turn: 81,
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: None,
        });
        let mut found_call_flip = false;
        for enemy_army in (20..=300).step_by(5) {
            let mut v_clean = v_call_base.clone();
            v_clean.players[1].army = enemy_army;
            let p_probe = Planner::new(
                &v_clean,
                Knobs::for_faction(Faction::Rome),
                Faction::Rome,
                1,
            );
            let cv = p_probe.call_value(TeamId(1));
            if (0..THIRD_PARTY_BETRAYAL_PENALTY).contains(&cv) {
                let mut p_clean = Planner::new(
                    &v_clean,
                    Knobs::for_faction(Faction::Rome),
                    Faction::Rome,
                    1,
                );
                p_clean.difficulty = legatum_core::AiDifficulty::Normal;
                p_clean.plan_diplomacy();
                assert!(
                    p_clean.orders.iter().any(|o| matches!(
                        o,
                        Order::RespondToProposal {
                            proposal,
                            accept: true,
                            ..
                        } if *proposal == call.id
                    )),
                    "clean call inside [0, 14] (cv={cv}) must be accepted"
                );

                let mut v_betray = v_clean.clone();
                let join_act = v_betray
                    .diplomacy
                    .actions
                    .iter_mut()
                    .find(|a| legatum_core::diplomacy::same_action(&a.order, &join_order))
                    .unwrap();
                join_act.betrayal = true;
                join_act.betrayed_teams = vec![TeamId(1)];
                assert!(betrayal_reputation_exposed(&v_betray, TeamId(1)));
                let mut p_betray = Planner::new(
                    &v_betray,
                    Knobs::for_faction(Faction::Rome),
                    Faction::Rome,
                    1,
                );
                p_betray.difficulty = legatum_core::AiDifficulty::Normal;
                p_betray.plan_diplomacy();
                assert!(
                    p_betray.orders.iter().any(|o| matches!(
                        o,
                        Order::RespondToProposal {
                            proposal,
                            accept: false,
                            ..
                        } if *proposal == call.id
                    )),
                    "betraying call inside [0, 14] (cv={cv}) must flip to decline when exposed"
                );

                let mut v_holder = v_betray.clone();
                v_holder.standings[1].victory_hold = Some(VictoryHold {
                    turns_held: 1,
                    turns_needed: 10,
                });
                let mut p_holder = Planner::new(
                    &v_holder,
                    Knobs::for_faction(Faction::Rome),
                    Faction::Rome,
                    1,
                );
                p_holder.difficulty = legatum_core::AiDifficulty::Normal;
                p_holder.plan_diplomacy();
                assert!(
                    p_holder.orders.iter().any(|o| matches!(
                        o,
                        Order::RespondToProposal {
                            proposal,
                            accept: true,
                            ..
                        } if *proposal == call.id
                    )),
                    "betraying call against a Victory Holder must remain accepted"
                );
                found_call_flip = true;
                break;
            }
        }
        assert!(
            found_call_flip,
            "must exercise a call_value strictly inside [0, 14] to verify call_betrayal_cost"
        );

        // Mutation-killing test 2: non-routed `plan_diplomacy` `DeclareWar` applies `-15` when
        // `action.betrayal` is true and a living met third party is not at War with the target.
        let mut s_decl = legatum_core::game::blank_game(
            &setup4,
            legatum_core::state::Map::new(30, 20, legatum_core::Terrain::Grassland),
        );
        s_decl.turn = 80;
        for (pid, pos) in [
            (PlayerId(0), Hex::from_offset(4, 10)),
            (PlayerId(1), Hex::from_offset(14, 10)),
            (PlayerId(2), Hex::from_offset(24, 4)),
            (PlayerId(3), Hex::from_offset(24, 16)),
        ] {
            let settler = legatum_core::game::spawn_unit(&mut s_decl, pid, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut s_decl, settler, &mut vec![]).unwrap();
        }
        // Four 2-move Phalangites 9–10 hexes away: strong enough for `diplomatic_campaign`,
        // too far to trigger an immediate `strike_against` or `conquest_ready` bypass.
        for pos in [
            Hex::from_offset(4, 9),
            Hex::from_offset(4, 11),
            Hex::from_offset(5, 10),
            Hex::from_offset(5, 11),
        ] {
            legatum_core::game::spawn_unit(&mut s_decl, PlayerId(0), UnitKind::Phalangite, pos);
        }
        legatum_core::visibility::update_explored(&mut s_decl);
        for idx in 0..s_decl.map.tiles.len() {
            s_decl.players[0].explored.set(idx);
        }
        let decl_teams = s_decl.teams();
        s_decl.diplomacy.as_mut().unwrap().meet_all(&decl_teams);
        let mut v_decl_base = legatum_core::player_view(&s_decl, PlayerId(0));
        v_decl_base.players[0].army = 100;
        v_decl_base.players[1].army = 100;
        v_decl_base.standings = [0, 1, 2, 3]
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
        let decl_order = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        let declares_on_1 = |view: &PlayerView, knobs: Knobs| -> bool {
            let mut p = Planner::new(view, knobs, Faction::Rome, 1);
            p.difficulty = legatum_core::AiDifficulty::Easy;
            p.plan_diplomacy();
            p.orders.contains(&decl_order)
        };
        let mut found_decl_flip = false;
        let mut saw_eligible = false;
        for agg in 0..=100 {
            let mut knobs = Knobs::for_faction(Faction::Rome);
            knobs.aggression = agg;
            let mut p_check = Planner::new(&v_decl_base, knobs, Faction::Rome, 1);
            p_check.difficulty = legatum_core::AiDifficulty::Easy;
            if p_check.diplomatic_campaign(TeamId(1)).is_none()
                || p_check.strike_against(TeamId(1)).is_some()
                || p_check.conquest_ready(TeamId(1))
            {
                continue;
            }
            saw_eligible = true;
            let mut v_betray = v_decl_base.clone();
            let decl_act = v_betray
                .diplomacy
                .actions
                .iter_mut()
                .find(|a| a.order == decl_order)
                .expect("legal plain DeclareWar on Team 1");
            decl_act.betrayal = true;
            decl_act.betrayed_teams = vec![TeamId(1)];
            if declares_on_1(&v_decl_base, knobs) && !declares_on_1(&v_betray, knobs) {
                let mut v_no_witness = v_betray.clone();
                v_no_witness.players[2].alive = false;
                v_no_witness.players[3].alive = false;
                assert!(
                    declares_on_1(&v_no_witness, knobs),
                    "without living third-party witnesses, betraying DeclareWar must not pay -15"
                );
                found_decl_flip = true;
                break;
            }
        }
        assert!(
            found_decl_flip,
            "non-routed plan_diplomacy DeclareWar must flip inside the 15-point betrayal margin (saw_eligible={saw_eligible})"
        );
    }

    fn slot_fix_game() -> legatum_core::GameState {
        let mut setup = legatum_core::GameSetup::all_ai(715);
        setup.width = 24;
        setup.height = 14;
        setup.deals = true;
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut s = legatum_core::game::blank_game(
            &setup,
            legatum_core::state::Map::new(24, 14, legatum_core::Terrain::Grassland),
        );
        s.turn = 80;
        for (pid, pos) in [
            (PlayerId(0), Hex::from_offset(4, 7)),
            (PlayerId(1), Hex::from_offset(12, 7)),
            (PlayerId(2), Hex::from_offset(20, 7)),
        ] {
            let settler = legatum_core::game::spawn_unit(&mut s, pid, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for pos in [
            Hex::from_offset(6, 6),
            Hex::from_offset(6, 7),
            Hex::from_offset(6, 8),
        ] {
            legatum_core::game::spawn_unit(&mut s, PlayerId(0), UnitKind::Pikeman, pos);
        }
        s.players[0].gold = 600;
        s.players[1].gold = 600;
        s.players[2].gold = 600;
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        legatum_core::roads::connect(
            &mut s.map,
            Hex::from_offset(4, 7),
            &[Hex::from_offset(12, 7), Hex::from_offset(20, 7)],
        );
        legatum_core::visibility::update_explored(&mut s);
        for idx in 0..s.map.tiles.len() {
            s.players[0].explored.set(idx);
        }
        s
    }

    fn trade_offer(
        id: u32,
        from: TeamId,
        to: TeamId,
        gold: i32,
        turn: u32,
    ) -> legatum_core::diplomacy::PeaceProposal {
        legatum_core::diplomacy::PeaceProposal {
            settlement: None,
            explanation: None,
            id: legatum_core::diplomacy::ProposalId(id),
            kind: TreatyKind::Trade,
            from,
            to,
            proposer: PlayerId(from.0),
            created_turn: turn,
            respond_by: turn + 2,
            relation_version: 0,
            gold,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![from],
            required_teams: vec![from, to],
            needs: vec![to],
        }
    }

    fn planner_with_contain_plan<'a>(view: &'a PlayerView, against: TeamId) -> Planner<'a> {
        let mut p = Planner::new(
            view,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            7,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.plan_routing = true;
        p.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against },
            start_turn: view.turn,
            review_turn: view.turn + 5,
            reserve: 0,
            value: 1_500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p
    }

    fn put_on_victory_hold(s: &mut legatum_core::GameState, player: PlayerId) {
        let team = s.player(player).team;
        s.setup.rule_experiments.vp_target = Some(5);
        legatum_core::missions::fixture::score(s, player, 5);
        s.vp_holds.insert(team, 2);
        s.fought.insert(team);
    }

    #[test]
    fn worthless_trade_from_planned_target_yields_to_declaration_and_starts_war() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        let pid = legatum_core::diplomacy::ProposalId(41);
        // Team 1 demands 400 Gold for nothing (`gold: -400` from proposer's view -> costs receiver 400).
        s.diplomacy.as_mut().unwrap().proposals.push(trade_offer(
            pid.0,
            TeamId(1),
            TeamId(0),
            -400,
            s.turn,
        ));
        let view = legatum_core::player_view(&s, PlayerId(0));
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        let declare = Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        };
        assert!(
            p.orders.contains(&declare),
            "must declare War: {:?}",
            p.orders
        );
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == pid
            )),
            "must drop refusal of target's worthless offer: {:?}",
            p.orders
        );
        assert!(
            legatum_core::validate_orders(&s, PlayerId(0), &p.orders).is_empty(),
            "orders must be legal: {:?}",
            p.orders
        );
        let next = legatum_core::resolve_turn(
            &s,
            &std::collections::BTreeMap::from([(PlayerId(0), p.orders)]),
        )
        .0;
        assert!(
            next.at_war(PlayerId(0), PlayerId(1)),
            "resolve_turn must start the War"
        );
    }

    #[test]
    fn ordinary_plan_target_still_receives_refusal_of_worthless_offer() {
        let mut s = slot_fix_game();
        let pid = legatum_core::diplomacy::ProposalId(42);
        s.diplomacy.as_mut().unwrap().proposals.push(trade_offer(
            pid.0,
            TeamId(1),
            TeamId(0),
            -400,
            s.turn,
        ));
        let target_city = s.cities_of(PlayerId(1)).next().unwrap().id;
        let settler = legatum_core::game::spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Settler,
            Hex::from_offset(7, 7),
        );
        let my_unit = s
            .units
            .values()
            .find(|u| u.owner == PlayerId(0))
            .unwrap()
            .id;
        let view = legatum_core::player_view(&s, PlayerId(0));
        assert!(crate::hold::rival_hold_of(&view, TeamId(1)).is_none());
        assert!(
            view.diplomacy
                .pact
                .as_ref()
                .is_none_or(|p| p.target != TeamId(1))
        );
        for kind in [
            crate::plan::PlanKind::Contain { against: TeamId(1) },
            crate::plan::PlanKind::Campaign {
                against: TeamId(1),
                target: target_city,
            },
            crate::plan::PlanKind::Snipe {
                against: TeamId(1),
                settler,
                by: my_unit,
            },
        ] {
            let mut p = planner_with_contain_plan(&view, TeamId(1));
            p.campaigns.plan.active.as_mut().unwrap().kind = kind.clone();
            p.plan_diplomacy();
            assert!(
                p.orders.iter().any(|o| matches!(
                    o,
                    Order::RespondToProposal {
                        proposal,
                        accept: false,
                        ..
                    } if *proposal == pid
                )),
                "{kind:?} against an ordinary rival must still emit refusal: {:?}",
                p.orders
            );
            assert!(
                !p.orders.iter().any(|o| matches!(
                    o,
                    Order::DeclareWar { against, .. } if *against == TeamId(1)
                )),
                "{kind:?} against an ordinary rival must not drop refusal for DeclareWar: {:?}",
                p.orders
            );
        }
    }

    #[test]
    fn two_worthless_offers_from_target_are_both_dropped_for_declaration() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        let d = s.diplomacy.as_mut().unwrap();
        d.proposals
            .push(trade_offer(51, TeamId(1), TeamId(0), -400, s.turn));
        d.proposals
            .push(trade_offer(52, TeamId(1), TeamId(0), -300, s.turn));
        let view = legatum_core::player_view(&s, PlayerId(0));
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        assert!(
            p.orders.contains(&Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            }),
            "{:?}",
            p.orders
        );
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. }
                    if *proposal == legatum_core::diplomacy::ProposalId(51)
                        || *proposal == legatum_core::diplomacy::ProposalId(52)
            )),
            "both refusals must be removed: {:?}",
            p.orders
        );
        assert!(
            legatum_core::validate_orders(&s, PlayerId(0), &p.orders).is_empty(),
            "{:?}",
            p.orders
        );
    }

    #[test]
    fn accepted_offer_from_target_is_kept_and_blocks_declaration() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        // Team 1 offers us 400 free Gold (accepted!) AND also sends a worthless offer (declined).
        let d = s.diplomacy.as_mut().unwrap();
        d.proposals
            .push(trade_offer(61, TeamId(1), TeamId(0), 400, s.turn));
        d.proposals
            .push(trade_offer(62, TeamId(1), TeamId(0), -400, s.turn));
        let view = legatum_core::player_view(&s, PlayerId(0));
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } if *proposal == legatum_core::diplomacy::ProposalId(61)
            )),
            "accepted offer must stay: {:?}",
            p.orders
        );
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1))),
            "must not declare War when an offer from the target is accepted: {:?}",
            p.orders
        );
    }

    #[test]
    fn worthless_offers_from_target_and_third_empire_keep_third_refusal() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        let d = s.diplomacy.as_mut().unwrap();
        d.proposals
            .push(trade_offer(71, TeamId(1), TeamId(0), -400, s.turn));
        d.proposals
            .push(trade_offer(72, TeamId(2), TeamId(0), -400, s.turn));
        let view = legatum_core::player_view(&s, PlayerId(0));
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        assert!(p.orders.contains(&Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }));
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. }
                    if *proposal == legatum_core::diplomacy::ProposalId(71)
            )),
            "target refusal dropped: {:?}",
            p.orders
        );
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == legatum_core::diplomacy::ProposalId(72)
            )),
            "third empire refusal must remain: {:?}",
            p.orders
        );
    }

    #[test]
    fn call_to_arms_from_targets_enemy_is_untouched_when_declaring_on_target() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        let d = s.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(2)) {
                r.state = RelationState::Alliance;
            }
            if r.between(TeamId(2), TeamId(1)) {
                r.state = RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(2)];
            }
        }
        d.proposals
            .push(trade_offer(81, TeamId(1), TeamId(0), -400, s.turn));
        let call_id = legatum_core::diplomacy::ProposalId(82);
        d.calls.push(legatum_core::diplomacy::WarCall {
            id: call_id,
            team: TeamId(0),
            ally: TeamId(2),
            target: TeamId(1),
            created_turn: s.turn,
            respond_by: s.turn + 1,
            alliance_version: 0,
            war_version: 0,
        });
        let mut view = legatum_core::player_view(&s, PlayerId(0));
        // Block accepting the call so `plan_diplomacy` emits `RespondToProposal { proposal: call_id, accept: false }`,
        // verifying that stripping `TeamId(1)`'s treaty refusals never touches `v.diplomacy.calls`.
        if let Some(a) = view.diplomacy.actions.iter_mut().find(|a| {
            matches!(
                a.order,
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } if proposal == call_id
            )
        }) {
            a.blocked_reason = Some("blocked in fixture".into());
        }
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        assert!(
            p.orders.contains(&Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            }),
            "must declare War on target: {:?}",
            p.orders
        );
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. }
                    if *proposal == legatum_core::diplomacy::ProposalId(81)
            )),
            "target's treaty refusal must be dropped: {:?}",
            p.orders
        );
        // Under R4 Lane 1 (1A), a same-target Call to Arms (#82, target=TeamId(1)) is cleanly
        // reconciled against the surviving DeclareWar(TeamId(1)) and saved in
        // `displaced_call_replies` rather than emitted as a contradictory Decline + DeclareWar.
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == call_id
            )),
            "same-target call #82 must be reconciled against DeclareWar(TeamId(1)): {:?}",
            p.orders
        );
        assert!(
            p.displaced_call_replies.iter().any(|(target, o)| {
                *target == TeamId(1)
                    && matches!(
                        o,
                        Order::RespondToProposal {
                            proposal,
                            accept: false,
                            ..
                        } if *proposal == call_id
                    )
            }),
            "reconciled call #82 must be preserved in displaced_call_replies (not dropped by S): {:?}",
            p.displaced_call_replies
        );
        // On Easy (without Normal 1A reconciliation), S alone still leaves `v.diplomacy.calls` untouched.
        let mut p_norm = planner_with_contain_plan(&view, TeamId(1));
        p_norm.difficulty = legatum_core::AiDifficulty::Easy;
        p_norm.plan_diplomacy();
        assert!(
            p_norm.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == call_id
            )),
            "S treaty-refusal stripping alone must never touch v.diplomacy.calls: {:?}",
            p_norm.orders
        );
    }

    #[test]
    fn cities_to_return_in_handled_does_not_allow_declaration() {
        let mut s = slot_fix_game();
        put_on_victory_hold(&mut s, PlayerId(1));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(0)];
            }
        }
        // Mark an occupied city belonging legally to Player 1 so the `:2198-2206` branch
        // inserts `TeamId(1)` into `handled` without adding any proposal refusal.
        let mut view = legatum_core::player_view(&s, PlayerId(0));
        view.cities
            .iter_mut()
            .find(|c| c.owner == PlayerId(0))
            .unwrap()
            .occupied_from = Some(PlayerId(1));
        // Synthetic unblocked `DeclareWar` action to isolate the `handled` vs `declined` guard:
        // building `declined` from `handled` would wrongly emit this declaration.
        view.diplomacy
            .actions
            .push(legatum_core::diplomacy::DiplomaticAction {
                order: Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                },
                effective_turn: view.turn,
                cost: 0,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
                blocked_reason: None,
            });
        let mut p = planner_with_contain_plan(&view, TeamId(1));
        p.plan_diplomacy();
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1))),
            "cities-to-return rival in handled must never enter declined: {:?}",
            p.orders
        );
    }

    #[test]
    fn refine_diplomacy_drops_declaration_and_offer_is_answered_next_turn() {
        let mut s = slot_fix_game();
        let pid = legatum_core::diplomacy::ProposalId(91);
        let d = s.diplomacy.as_mut().unwrap();
        d.proposals
            .push(trade_offer(pid.0, TeamId(1), TeamId(0), -400, s.turn));
        // Make Team 1 the active coalition pact target while keeping it below `refine_diplomacy`'s
        // VP-threat thresholds (0 VP vs 10 target, no Hold), and put ME on its own Victory Hold so
        // `win_plan::refine_turn` (`ctx.my_hold`) deterministically vetoes `DeclareWar` on Team 1.
        d.pact = Some(legatum_core::diplomacy::pact::CoalitionPact {
            target: TeamId(1),
            members: std::collections::BTreeMap::new(),
            formed_turn: s.turn,
            launched: None,
        });
        s.vp_holds.insert(TeamId(0), 1);
        s.fought.insert(TeamId(0));

        let view_t0 = legatum_core::player_view(&s, PlayerId(0));
        assert!(
            view_t0
                .diplomacy
                .pact
                .as_ref()
                .is_some_and(|p| p.target == TeamId(1)),
            "Team 1 must be the coalition pact target"
        );
        let mut p0 = planner_with_contain_plan(&view_t0, TeamId(1));
        p0.plan_diplomacy();
        assert!(
            p0.orders.contains(&Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            }),
            "plan_diplomacy replaces refusal with DeclareWar against pact target: {:?}",
            p0.orders
        );
        let mut win_mem = crate::search::win_plan::WinPlanMemory::default();
        let refined = crate::search::win_plan::refine_turn(
            &mut win_mem,
            &view_t0,
            p0.orders,
            &crate::OperationAllocation::default(),
        );
        assert!(
            !refined
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1))),
            "refine_diplomacy must veto DeclareWar during own Victory Hold: {refined:?}"
        );
        assert!(
            !refined.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == pid
            )),
            "offer is left open this turn: {refined:?}"
        );
        assert!(
            legatum_core::validate_orders(&s, PlayerId(0), &refined).is_empty(),
            "{refined:?}"
        );

        let next = legatum_core::resolve_turn(
            &s,
            &std::collections::BTreeMap::from([(PlayerId(0), refined)]),
        )
        .0;
        assert!(!next.at_war(PlayerId(0), PlayerId(1)));
        let view_t1 = legatum_core::player_view(&next, PlayerId(0));
        assert!(
            view_t1.diplomacy.proposals.iter().any(|p| p.id == pid),
            "unanswered offer must still be open on the next turn"
        );
        // Next turn, without planning War on Team 1, the AI answers and declines the open offer.
        let mut p1 = Planner::new(
            &view_t1,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            7,
        );
        p1.difficulty = legatum_core::AiDifficulty::Normal;
        p1.plan_routing = true;
        p1.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Economy,
            start_turn: view_t1.turn,
            review_turn: view_t1.turn + 5,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p1.plan_diplomacy();
        assert!(
            p1.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: false,
                    ..
                } if *proposal == pid
            )),
            "open offer must be answered on the next turn: {:?}",
            p1.orders
        );
    }

    /// Pillar 5 (§5): holding the saved plan fixed, incoming replies (`prepare_and_answer_incoming`)
    /// and the full `-999..=999` Gold quote frontier (`suggest_deal_gold` and
    /// `deal_response_score_with_veto`) are invariant to facts hidden from the asker (an unseen
    /// rear Scout with public army held equal, private `campaigns.plan.events` switch history, and
    /// the AI's private RNG seed).
    #[test]
    fn pillar5_replies_and_quotes_are_invariant_across_l_p_s_and_hidden_facts() {
        let mut s_base = slot_fix_game();
        let d = s_base.diplomacy.as_mut().unwrap();
        d.open_borders
            .extend([(TeamId(0), TeamId(1)), (TeamId(1), TeamId(0))]);
        d.proposals
            .push(trade_offer(101, TeamId(1), TeamId(0), -250, s_base.turn));
        d.proposals
            .push(trade_offer(102, TeamId(2), TeamId(0), 150, s_base.turn));

        let saved_plan = crate::plan::Plan {
            kind: crate::plan::PlanKind::Contain { against: TeamId(1) },
            start_turn: s_base.turn,
            review_turn: s_base.turn + 5,
            reserve: 0,
            value: 1_500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        };

        type Pillar5Snapshot = (
            Vec<Order>,
            Vec<(TreatyKind, crate::DealSuggestion)>,
            Vec<Option<i32>>,
        );
        let snapshot = |view: &PlayerView,
                        extra_events: Vec<crate::plan::PlanEvent>,
                        seed: u64|
         -> Pillar5Snapshot {
            let mut p = Planner::new(
                view,
                Knobs::for_faction(Faction::Mongols),
                Faction::Mongols,
                seed,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.plan_routing = true;
            p.campaigns.plan.active = Some(saved_plan.clone());
            p.campaigns.plan.events = extra_events;
            let (_, replies, _) = p.prepare_and_answer_incoming(None, None);
            let mut quotes = Vec::new();
            for kind in [
                TreatyKind::Trade,
                TreatyKind::Alliance,
                TreatyKind::OpenBorders,
            ] {
                quotes.push((kind, p.suggest_deal_gold(TeamId(1), kind, 0, 999, 999)));
            }
            let frontier: Vec<Option<i32>> = (-999..=999)
                .map(|gold| {
                    let prop = trade_offer(999, TeamId(1), TeamId(0), gold, view.turn);
                    let accept = Order::RespondToProposal {
                        proposal: prop.id,
                        accept: true,
                        explanation: None,
                    };
                    let budget = TreatyBudget::of(view);
                    let base = p.response_base_score(
                        TeamId(1),
                        TreatyKind::Trade,
                        &accept,
                        &budget,
                        None,
                        None,
                    );
                    p.deal_response_score_with_veto(&prop, TeamId(1), base)
                })
                .collect();
            (replies, quotes, frontier)
        };

        let view_base = legatum_core::player_view(&s_base, PlayerId(0));
        let baseline = snapshot(&view_base, Vec::new(), 7);

        // Perturb facts hidden from the asker (Team 1):
        // (1) an unseen Scout in our own rear at `(1, 1)` with public army held equal;
        // (2) private `recent_other_campaign` switch history in `campaigns.plan.events`;
        // (3) a different private RNG seed (changes coalition draw rolls, never quotes/replies).
        let mut s_hidden = s_base.clone();
        legatum_core::game::spawn_unit(
            &mut s_hidden,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(1, 1),
        );
        // Keep public army identical so only hidden position/history/seed change.
        let mut view_hidden = legatum_core::player_view(&s_hidden, PlayerId(0));
        view_hidden.players[0].army = view_base.players[0].army;
        let hidden_events = vec![crate::plan::PlanEvent::Switch {
            turn: view_base.turn - 2,
            from: None,
            to: crate::plan::PlanKind::Campaign {
                against: TeamId(2),
                target: view_base
                    .cities
                    .iter()
                    .find(|c| c.owner == PlayerId(2))
                    .unwrap()
                    .id,
            },
            value: 300,
            chance: 2000,
            reason: crate::plan::PlanReason::Start,
            terms: Vec::new(),
        }];
        let perturbed = snapshot(&view_hidden, hidden_events, 99_991);
        assert_eq!(
            baseline.0, perturbed.0,
            "incoming replies must stay identical under hidden-fact changes"
        );
        assert_eq!(
            baseline.1, perturbed.1,
            "suggest_deal_gold quotes must stay identical under hidden-fact changes"
        );
        assert_eq!(
            baseline.2, perturbed.2,
            "full -999..=999 Gold quote frontier must stay identical under hidden-fact changes"
        );
    }
}

#[cfg(test)]
mod r4_joint_campaign_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::diplomacy::pact::PactView;
    use legatum_core::diplomacy::{
        DiplomaticAction, ProposalId, Relation, SecurityTreaty, WarCall,
    };
    use legatum_core::view::{TeamStanding, VictoryHold};
    use legatum_core::{Faction, PlayerId, Terrain, UnitId, UnitKind};

    fn make_standing(team: u8, vp: u32, target: u32, hold: bool) -> TeamStanding {
        TeamStanding {
            team: TeamId(team),
            members: vec![PlayerId(team)],
            vp,
            target,
            victory_hold: hold.then_some(VictoryHold {
                turns_held: 1,
                turns_needed: 10,
            }),
            fought: true,
        }
    }

    fn rel_war(a: u8, b: u8, eff: u32, wid: Option<u32>, decl: Vec<u8>) -> Relation {
        let (x, y) = legatum_core::diplomacy::pair(TeamId(a), TeamId(b));
        Relation {
            a: x,
            b: y,
            state: RelationState::War,
            effective_turn: eff,
            guarantee_until: 0,
            version: 2,
            security: None,
            war_id: wid,
            declarers: decl.into_iter().map(TeamId).collect(),
        }
    }

    fn rel_ally(a: u8, b: u8, eff: u32) -> Relation {
        let (x, y) = legatum_core::diplomacy::pair(TeamId(a), TeamId(b));
        Relation {
            a: x,
            b: y,
            state: RelationState::Alliance,
            effective_turn: eff,
            guarantee_until: 0,
            version: 2,
            security: Some(SecurityTreaty {
                id: u32::from(x.0) * 10 + u32::from(y.0),
                started_turn: eff,
                protected_until: eff + 10,
                coalition_target: None,
            }),
            war_id: None,
            declarers: Vec::new(),
        }
    }

    fn rel_peace(a: u8, b: u8, eff: u32, guar: u32) -> Relation {
        let (x, y) = legatum_core::diplomacy::pair(TeamId(a), TeamId(b));
        Relation {
            a: x,
            b: y,
            state: RelationState::Peace,
            effective_turn: eff,
            guarantee_until: guar,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        }
    }

    fn action(order: Order, eff: u32, blocked: Option<&str>) -> DiplomaticAction {
        DiplomaticAction {
            order,
            effective_turn: eff,
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: blocked.map(str::to_string),
        }
    }

    #[test]
    fn r4_1a_reconcile_call_orders_matrix() {
        let mut v = ViewBuilder::new(20, 14)
            .city(1, ME, off(3, 5), 4)
            .city(2, ENEMY, off(12, 5), 4)
            .build();
        v.turn = 190;
        v.diplomacy.legacy = false;
        v.diplomacy.calls = vec![
            WarCall {
                id: ProposalId(180),
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(2),
                created_turn: 190,
                respond_by: 191,
                alliance_version: 1,
                war_version: 1,
            },
            WarCall {
                id: ProposalId(181),
                team: TeamId(0),
                ally: TeamId(3),
                target: TeamId(2),
                created_turn: 190,
                respond_by: 191,
                alliance_version: 1,
                war_version: 1,
            },
            WarCall {
                id: ProposalId(182),
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(4),
                created_turn: 190,
                respond_by: 191,
                alliance_version: 1,
                war_version: 1,
            },
        ];
        v.diplomacy
            .proposals
            .push(legatum_core::diplomacy::PeaceProposal {
                id: ProposalId(190),
                kind: TreatyKind::Trade,
                from: TeamId(3),
                to: TeamId(0),
                proposer: PlayerId(3),
                created_turn: 190,
                respond_by: 192,
                relation_version: 1,
                gold: 50,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: Vec::new(),
                settlement: None,
                needs: vec![TeamId(0)],
                required_teams: Vec::new(),
                explanation: None,
            });
        let decl = Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        };
        v.diplomacy.actions.push(action(decl.clone(), 190, None));

        // 1. Both decline (180) and accept (181) calls for Team 2 stripped; unrelated call (182),
        //    real proposal (190), gift, and declaration preserved in order.
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            Order::RespondToProposal {
                proposal: ProposalId(181),
                accept: true,
                explanation: None,
            },
            Order::RespondToProposal {
                proposal: ProposalId(182),
                accept: false,
                explanation: None,
            },
            Order::RespondToProposal {
                proposal: ProposalId(190),
                accept: false,
                explanation: None,
            },
            decl.clone(),
            Order::GiveGold {
                to: PlayerId(1),
                amount: 50,
            },
        ];
        p.reconcile_call_orders(&mut dec, None);
        assert_eq!(
            dec,
            vec![
                Order::RespondToProposal {
                    proposal: ProposalId(182),
                    accept: false,
                    explanation: None,
                },
                Order::RespondToProposal {
                    proposal: ProposalId(190),
                    accept: false,
                    explanation: None,
                },
                decl.clone(),
                Order::GiveGold {
                    to: PlayerId(1),
                    amount: 50,
                },
            ]
        );

        // 2. Easy/Very Easy untouched.
        let mut p_norm = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_norm.difficulty = legatum_core::AiDifficulty::Easy;
        let mut dec_norm = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            decl.clone(),
        ];
        p_norm.reconcile_call_orders(&mut dec_norm, None);
        assert_eq!(dec_norm.len(), 2);

        // 3. First ordinary slot rule: an earlier ordinary order to Team 2 blocks a later
        //    DeclareWar from being guaranteed, so call #180 is NOT stripped.
        let mut v_slot = v.clone();
        v_slot
            .diplomacy
            .proposals
            .push(legatum_core::diplomacy::PeaceProposal {
                id: ProposalId(191),
                kind: TreatyKind::Trade,
                from: TeamId(2),
                to: TeamId(0),
                proposer: PlayerId(2),
                created_turn: 190,
                respond_by: 192,
                relation_version: 1,
                gold: 50,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: Vec::new(),
                settlement: None,
                needs: vec![TeamId(0)],
                required_teams: Vec::new(),
                explanation: None,
            });
        let mut p_slot = Planner::new(&v_slot, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_slot.difficulty = legatum_core::AiDifficulty::Normal;
        p_slot.orders.push(Order::RespondToProposal {
            proposal: ProposalId(191),
            accept: false,
            explanation: None,
        });
        let mut dec_slot = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            decl.clone(),
        ];
        p_slot.reconcile_call_orders(&mut dec_slot, None);
        assert!(
            dec_slot
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(180))),
            "DeclareWar shadowed by earlier ordinary order must not strip call"
        );

        // 4. Queued DeclareWar in self.orders strips matching call.
        let mut p_q = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_q.difficulty = legatum_core::AiDifficulty::Normal;
        p_q.orders.push(decl.clone());
        let mut dec_q = vec![Order::RespondToProposal {
            proposal: ProposalId(180),
            accept: false,
            explanation: None,
        }];
        p_q.reconcile_call_orders(&mut dec_q, None);
        assert!(dec_q.is_empty());

        // 5. Blocked DeclareWar does NOT strip call.
        let mut v_blk = v.clone();
        v_blk.diplomacy.actions[0].blocked_reason = Some("Truce".into());
        let mut p_blk = Planner::new(&v_blk, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_blk.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_blk = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            decl.clone(),
        ];
        p_blk.reconcile_call_orders(&mut dec_blk, None);
        assert_eq!(dec_blk.len(), 2);

        // 6. Standing coalition launch (`pact.members.contains(&ME)` + `coalition_clear_target`)
        //    strips call; a same-turn new pledge (`Order::Coalition { join: true }` into an
        //    already-launched pact while NOT yet in `pact.members`) MUST NOT strip the call
        //    because core launches before processing new pledges.
        let mut v_pledge = v.clone();
        v_pledge.diplomacy.pact = Some(PactView {
            target: TeamId(2),
            members: vec![TeamId(1)], // TeamId(0) is NOT yet a standing member!
            launched: Some(40),
            strength: 200,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
        });
        let mut p_pledge = Planner::new(
            &v_pledge,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_pledge.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_pledge = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            Order::Coalition {
                against: TeamId(2),
                join: true,
            },
        ];
        p_pledge.reconcile_call_orders(&mut dec_pledge, Some(TeamId(2)));
        assert_eq!(
            dec_pledge.len(),
            2,
            "same-turn new pledge (not yet a standing pact member) must not strip call"
        );
        let mut v_pact = v.clone();
        v_pact.diplomacy.pact = Some(PactView {
            target: TeamId(2),
            members: vec![TeamId(0), TeamId(1)],
            launched: Some(40),
            strength: 200,
            target_strength: 100,
            launch_percent: 100,
            conquest: None,
            neighbour: false,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
        });
        let mut p_pact = Planner::new(&v_pact, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_pact.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_standing = vec![Order::RespondToProposal {
            proposal: ProposalId(180),
            accept: false,
            explanation: None,
        }];
        p_pact.reconcile_call_orders(&mut dec_standing, Some(TeamId(2)));
        assert!(
            dec_standing.is_empty(),
            "already-launched standing coalition must strip matching call"
        );
        // Contingent unlaunched Strength pact (no rival Hold, launched == None) must NOT strip call.
        let mut v_strength_pact = v_pact.clone();
        v_strength_pact.diplomacy.pact.as_mut().unwrap().launched = None;
        v_strength_pact.diplomacy.pact.as_mut().unwrap().parts = vec![
            legatum_core::diplomacy::pact::PactPart {
                team: TeamId(0),
                army: 100,
                distance: None,
                reach: 100,
                no_city: None,
                counted: true,
                points: 100,
            },
            legatum_core::diplomacy::pact::PactPart {
                team: TeamId(1),
                army: 100,
                distance: None,
                reach: 100,
                no_city: None,
                counted: true,
                points: 100,
            },
        ];
        let mut p_strength = Planner::new(
            &v_strength_pact,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_strength.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_strength = vec![Order::RespondToProposal {
            proposal: ProposalId(180),
            accept: false,
            explanation: None,
        }];
        p_strength.reconcile_call_orders(&mut dec_strength, Some(TeamId(2)));
        assert_eq!(
            dec_strength.len(),
            1,
            "contingent unlaunched Strength pact must NOT strip call"
        );
        // Unlaunched Hold pact with counted standing membership strips call, unless leaving pact.
        let mut v_hold_pact = v_strength_pact.clone();
        v_hold_pact.standings = vec![
            make_standing(0, 2, 10, false),
            make_standing(2, 10, 10, true),
        ]
        .into();
        let mut p_hold = Planner::new(
            &v_hold_pact,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_hold.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_hold = vec![Order::RespondToProposal {
            proposal: ProposalId(180),
            accept: false,
            explanation: None,
        }];
        p_hold.reconcile_call_orders(&mut dec_hold, Some(TeamId(2)));
        assert!(
            dec_hold.is_empty(),
            "Hold pact with counted standing member must strip matching call"
        );
        let mut dec_hold_leave = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            Order::Coalition {
                against: TeamId(2),
                join: false,
            },
        ];
        p_hold.reconcile_call_orders(&mut dec_hold_leave, Some(TeamId(2)));
        assert_eq!(
            dec_hold_leave.len(),
            2,
            "Hold pact when we are leaving this turn must NOT strip call"
        );

        // 7. Units inside target territory (`leave_first` will remove DeclareWar) must NOT strip call.
        let mut v_inside = v.clone();
        v_inside
            .diplomacy
            .units_inside
            .push(legatum_core::diplomacy::UnitsInside {
                order: decl.clone(),
                units: vec![UnitId(7)],
            });
        let mut p_inside = Planner::new(
            &v_inside,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_inside.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_inside = vec![
            Order::RespondToProposal {
                proposal: ProposalId(180),
                accept: false,
                explanation: None,
            },
            decl.clone(),
        ];
        p_inside.reconcile_call_orders(&mut dec_inside, None);
        assert_eq!(
            dec_inside.len(),
            2,
            "DeclareWar held up by units_inside must not strip call"
        );

        // 8. When `win_plan::refine_turn` or `leave_first` later removes `DeclareWar`,
        //    `reconcile_final_call_replies` restores the displaced call reply so the call is
        //    never stranded; when `DeclareWar` survives, the call reply stays stripped.
        let mut v_restore = v.clone();
        let reply_join = Order::RespondToProposal {
            proposal: ProposalId(180),
            accept: true,
            explanation: None,
        };
        v_restore
            .diplomacy
            .actions
            .push(action(reply_join.clone(), 41, None));
        let mut p_restore = Planner::new(
            &v_restore,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_restore.difficulty = legatum_core::AiDifficulty::Normal;
        let mut dec_restore = vec![reply_join.clone(), decl.clone()];
        p_restore.reconcile_call_orders(&mut dec_restore, None);
        assert_eq!(dec_restore, vec![decl.clone()]);
        assert_eq!(
            p_restore.displaced_call_replies,
            vec![(TeamId(2), reply_join.clone())]
        );
        // Surviving DeclareWar: reply stays stripped.
        let mut final_kept = dec_restore.clone();
        reconcile_final_call_replies(
            &v_restore,
            legatum_core::AiDifficulty::Normal,
            &p_restore.displaced_call_replies,
            &mut final_kept,
        );
        assert_eq!(final_kept, vec![decl.clone()]);
        // Removed DeclareWar (e.g., vetoed by win_plan::refine_turn): reply is restored.
        let mut final_vetoed = Vec::new();
        reconcile_final_call_replies(
            &v_restore,
            legatum_core::AiDifficulty::Normal,
            &p_restore.displaced_call_replies,
            &mut final_vetoed,
        );
        assert_eq!(final_vetoed, vec![reply_join]);
    }

    #[test]
    fn r4_1b_recent_recruit_and_cap_recruiter_peace_matrix() {
        let mut v = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(12, 6), 4)
            .build();
        v.turn = 100;
        v.diplomacy.legacy = false;
        crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 100), (PlayerId(3), 100)]);
        v.standings = [
            make_standing(0, 2, 10, false),
            make_standing(2, 2, 10, false),
            make_standing(3, 2, 10, false),
        ]
        .to_vec()
        .into();

        // 1. Strictly later join at age 0 and age 1 triggers; age 2+ does not.
        v.diplomacy.relations = vec![
            rel_war(0, 2, 95, Some(7), vec![0]),
            rel_ally(0, 3, 80),
            rel_war(3, 2, 100, Some(7), vec![3]),
        ];
        assert_eq!(recent_recruit_in(&v, TeamId(2)), Some(TeamId(3)));
        v.turn = 101;
        assert_eq!(recent_recruit_in(&v, TeamId(2)), Some(TeamId(3)));
        v.turn = 102;
        assert_eq!(recent_recruit_in(&v, TeamId(2)), None);
        // Existing 5-turn helper still active at age 2!
        assert_eq!(ally_recently_joined_age_in(&v, TeamId(2)), Some(2));

        // 1b. Staggered helpers (kills earliest->latest mutation): Ally 3 joined at T95 (age 5),
        //     Ally 4 joined at T100 (age 0). Must anchor to EARLIEST join (T95 -> age 5 > 1 -> None),
        //     never reset to latest join (T100).
        let mut v_stag = v.clone();
        v_stag.turn = 100;
        v_stag.standings = [
            make_standing(0, 2, 10, false),
            make_standing(2, 2, 10, false),
            make_standing(3, 2, 10, false),
            make_standing(4, 2, 10, false),
        ]
        .to_vec()
        .into();
        let mut p4 = v_stag.players[0].clone();
        p4.id = PlayerId(4);
        p4.faction = Faction::Sparta;
        p4.team = TeamId(4);
        p4.alive = true;
        p4.army = 100;
        v_stag.players.push(p4);
        v_stag.diplomacy.relations = vec![
            rel_war(0, 2, 90, Some(7), vec![0]),
            rel_ally(0, 3, 80),
            rel_war(3, 2, 95, Some(7), vec![3]),
            rel_ally(0, 4, 80),
            rel_war(4, 2, 100, Some(7), vec![4]),
        ];
        assert_eq!(
            recent_recruit_in(&v_stag, TeamId(2)),
            None,
            "earliest strictly later helper (T95, age 5) must not be reset by a later join (T100)"
        );

        // 2. Simultaneous equal-age join returns None (symmetric defense handled in Security guard).
        v.turn = 95;
        v.diplomacy.relations[2].effective_turn = 95;
        assert_eq!(recent_recruit_in(&v, TeamId(2)), None);

        // 3. Alliance formed AFTER both teams were already fighting returns None.
        v.turn = 100;
        v.diplomacy.relations = vec![
            rel_war(0, 2, 95, Some(7), vec![0]),
            rel_ally(0, 3, 100),
            rel_war(3, 2, 99, Some(7), vec![3]),
        ];
        assert_eq!(recent_recruit_in(&v, TeamId(2)), None);

        // 4. Unrelated war_id or missing war_id returns None.
        v.diplomacy.relations = vec![
            rel_war(0, 2, 95, Some(7), vec![0]),
            rel_ally(0, 3, 80),
            rel_war(3, 2, 100, Some(8), vec![3]),
        ];
        assert_eq!(recent_recruit_in(&v, TeamId(2)), None);
        v.diplomacy.relations[0].war_id = None;
        v.diplomacy.relations[2].war_id = None;
        assert_eq!(recent_recruit_in(&v, TeamId(2)), None);

        // 5. cap_recruiter_peace caps Ok(+62) -> Ok(-15), keeps Err(veto) and Ok(-40),
        //    and does NOT waive on full-HP endangered_by alone.
        v.diplomacy.relations = vec![
            rel_war(0, 2, 95, Some(7), vec![0]),
            rel_ally(0, 3, 80),
            rel_war(3, 2, 100, Some(7), vec![3]),
        ];
        let v_danger_full_hp = ViewBuilder { view: v.clone() }
            .unit(30, ENEMY, UnitKind::Pikeman, off(7, 6))
            .unit(31, ENEMY, UnitKind::Pikeman, off(7, 7))
            .unit(32, ENEMY, UnitKind::Pikeman, off(7, 5))
            .build();
        let mut p = Planner::new(
            &v_danger_full_hp,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p.endangered_by(TeamId(2)),
            "precondition: full-HP city endangered"
        );
        assert_eq!(p.cap_recruiter_peace(TeamId(2), Ok(62)), Ok(-15));
        assert_eq!(p.cap_recruiter_peace(TeamId(2), Ok(-40)), Ok(-40));
        assert_eq!(
            p.cap_recruiter_peace(TeamId(2), Err(crate::deals::TreatyVeto::Private)),
            Err(crate::deals::TreatyVeto::Private)
        );

        // 6. Mutually-observable waivers:
        //    (a) city <=50% HP with proposer units at dist 3 (outside UNIT_SIGHT=2) does NOT waive;
        //    (b) Astra's collapsing recruiter fixture (20-HP city + 3 Pikemen at dist 2 on Plains,
        //        mutually visible within UNIT_SIGHT=2 with clear LOS) DOES waive;
        //    (c) blocking LOS at dist 2 with Mountains does NOT waive (no fog leak);
        //    (d) adjacent proposer unit (dist 1) DOES waive!
        let mut v_low = v_danger_full_hp.clone();
        v_low.cities[0].hp = 20;
        let mut p_low_far =
            Planner::new(&v_low, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_low_far.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_low_far.cap_recruiter_peace(TeamId(2), Ok(62)),
            Ok(-15),
            "damaged city with proposer units only at dist 3 (> UNIT_SIGHT) must not waive cap"
        );
        // Move 3 enemy Pikemen to dist 2 on clear Plains (mutually observable):
        let mut v_low_d2 = v_low.clone();
        v_low_d2.units[0].pos = off(6, 6);
        v_low_d2.units[1].pos = off(6, 7);
        v_low_d2.units[2].pos = off(6, 5);
        let mut p_low_d2 = Planner::new(
            &v_low_d2,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_low_d2.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_low_d2.cap_recruiter_peace(TeamId(2), Ok(62)),
            Ok(62),
            "damaged city <=50% HP with mutually visible proposer combat unit at dist 2 must waive cap"
        );
        // Block intermediate hex (5, 6) and neighbors with Mountains -> LOS blocked -> must NOT waive!
        let mut v_low_d2_mtn = v_low_d2.clone();
        for &(col, row) in &[(5, 5), (5, 6), (5, 7)] {
            if let Some(idx) = v_low_d2_mtn.index(off(col, row)) {
                v_low_d2_mtn.tiles[idx].terrain = Some(Terrain::Mountains);
            }
        }
        let mut p_low_mtn = Planner::new(
            &v_low_d2_mtn,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_low_mtn.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_low_mtn.cap_recruiter_peace(TeamId(2), Ok(62)),
            Ok(-15),
            "dist-2 proposer unit behind Mountain LOS barrier must not waive cap"
        );
        v_low.units[0].pos = off(5, 6); // adjacent to own city at (4, 6)
        let mut p_low_adj =
            Planner::new(&v_low, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_low_adj.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_low_adj.cap_recruiter_peace(TeamId(2), Ok(62)),
            Ok(62),
            "damaged city <=50% HP with adjacent visible proposer unit must waive cap"
        );

        // (c) public severe army reversal: own + recruit <= 55% of enemy waives; 56% does not.
        let mut v_rev = v.clone();
        crate::fixture::set_armies(&mut v_rev, &[(ME, 25), (PlayerId(3), 30), (ENEMY, 100)]);
        let mut p_rev = Planner::new(&v_rev, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_rev.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_rev.cap_recruiter_peace(TeamId(2), Ok(40)), Ok(40));
        crate::fixture::set_armies(&mut v_rev, &[(ME, 26), (PlayerId(3), 30), (ENEMY, 100)]);
        let mut p_norev = Planner::new(&v_rev, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_norev.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_norev.cap_recruiter_peace(TeamId(2), Ok(40)), Ok(-15));

        // (d) Own Victory Hold and third-team Victory Hold waive.
        let mut v_hold = v.clone();
        v_hold.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        let mut p_hold = Planner::new(&v_hold, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_hold.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_hold.cap_recruiter_peace(TeamId(2), Ok(40)), Ok(40));

        // (e) Lost city occupied by proposer waives.
        let mut v_lost = v.clone();
        v_lost.cities[1].occupied_from = Some(ME);
        let mut p_lost = Planner::new(&v_lost, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_lost.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(p_lost.cap_recruiter_peace(TeamId(2), Ok(40)), Ok(40));
    }

    #[test]
    fn r4_1d_protect_joint_defense_matrix() {
        // protect_joint_defense: common defense protected ages 0..=4; at age 5 needs visible help;
        // 70% partner still protected; within 1 VP (9/10), Victory Hold, live pact, or
        // bankruptcy with upkeep>0 allow break; bankruptcy with upkeep==0 keeps protection.
        let mut v_def = ViewBuilder::new(24, 16)
            .city(1, ME, off(2, 6), 4)
            .city(2, ENEMY, off(14, 6), 4)
            .city(3, PlayerId(3), off(6, 6), 4)
            .build();
        v_def.turn = 104;
        v_def.diplomacy.legacy = false;
        v_def.diplomacy.relations = vec![
            rel_ally(0, 3, 80),
            rel_war(0, 2, 100, Some(12), vec![2]),
            rel_war(3, 2, 100, Some(12), vec![2]),
        ];
        v_def.standings = [
            make_standing(0, 2, 10, false),
            make_standing(2, 2, 10, false),
            make_standing(3, 7, 10, false), // 70% alone still protected!
        ]
        .to_vec()
        .into();
        let mut p_d = Planner::new(&v_def, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_d.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_d.protect_joint_defense(TeamId(3)),
            "age 4 common defense protected even at 70%"
        );

        // Age 5 without visible ally combat unit near enemy -> unprotected; with visible unit -> protected.
        v_def.turn = 105;
        let mut p_d5 = Planner::new(&v_def, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_d5.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            !p_d5.protect_joint_defense(TeamId(3)),
            "age 5 idle common defense unprotected"
        );
        let v_def_help = ViewBuilder {
            view: v_def.clone(),
        }
        .unit(50, PlayerId(3), UnitKind::Pikeman, off(10, 6)) // 4 hexes from enemy city (14,6)
        .build();
        let mut p_dh = Planner::new(
            &v_def_help,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_dh.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_dh.protect_joint_defense(TeamId(3)),
            "age 5 visible front keeps protection"
        );

        // Partner within 1 VP (9/10) allows break!
        let mut v_near1 = v_def_help.clone();
        v_near1.standings[2].vp = 9;
        let mut p_n1 = Planner::new(
            &v_near1,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_n1.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_n1.protect_joint_defense(TeamId(3)));

        // Live pact targeting partner allows break!
        let mut v_pact = v_def_help.clone();
        v_pact.diplomacy.pact = Some(PactView {
            target: TeamId(3),
            members: vec![TeamId(2)],
            launched: None,
            strength: 50,
            target_strength: 100,
            launch_percent: 100,
            join_blocked: None,
            betrayal_through: None,
            parts: Vec::new(),
            conquest: None,
            neighbour: false,
        });
        let mut p_pt = Planner::new(&v_pact, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_pt.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_pt.protect_joint_defense(TeamId(3)));

        // Bankruptcy with upkeep > 0 allows break; Inca (upkeep == 0) stays protected!
        let mut v_bk = v_def_help.clone();
        v_bk.economy.bankruptcy = Some(legatum_core::forecast::BankruptcyForecast {
            gold: legatum_core::Breakdown::default(),
            disband: None,
        });
        let mut p_bk = Planner::new(&v_bk, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_bk.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_bk.protect_joint_defense(TeamId(3)));
        let mut v_bk_inca = v_bk.clone();
        v_bk_inca.players[0].faction = Faction::Inca;
        let mut p_bki = Planner::new(
            &v_bk_inca,
            Knobs::for_faction(Faction::Inca),
            Faction::Inca,
            1,
        );
        p_bki.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p_bki.protect_joint_defense(TeamId(3)),
            "bankruptcy with zero upkeep relief must not break active defender"
        );
    }

    #[test]
    fn r4_1a_reconcile_after_rome_override_kills_early_reconcile_mutation() {
        // Rome's `rome_second_declaration` runs AFTER the normal declarations loop.
        // Moving `reconcile_call_orders` before the Rome overrides leaves BOTH DeclareWar
        // and RespondToProposal(#181) in `p.orders`.
        // Two Roman cities + T80 disables `rome_opening_city()`; guarding City 2 with enemy
        // defenders makes `opportunity`/`prepared`/`campaign` false so normal declarations refuse
        // Team 2, isolating `rome_second_declaration()` as the sole emitter of DeclareWar(TeamId(2)).
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(10, 6), 4)
            .city(3, ME, off(2, 12), 4)
            .unit(10, ME, UnitKind::Pikeman, off(7, 6))
            .unit(11, ME, UnitKind::Pikeman, off(7, 7))
            .unit(20, ENEMY, UnitKind::Pikeman, off(10, 6))
            .unit(21, ENEMY, UnitKind::Pikeman, off(10, 7))
            .unit(22, ENEMY, UnitKind::Pikeman, off(10, 5))
            .build();
        v.turn = 80;
        v.players[0].faction = Faction::Rome;
        v.diplomacy.legacy = false;
        v.diplomacy.met = vec![TeamId(0), TeamId(1), TeamId(2), TeamId(3)];
        let mut p3 = v.players[0].clone();
        p3.id = PlayerId(3);
        p3.team = TeamId(3);
        p3.alive = true;
        p3.army = 200;
        v.players.push(p3);
        crate::fixture::set_armies(
            &mut v,
            &[
                (ME, 100),
                (PlayerId(1), 100),
                (ENEMY, 5000),
                (PlayerId(3), 200),
            ],
        );
        v.diplomacy.relations = vec![
            rel_ally(0, 1, 20),
            rel_peace(0, 2, 1, 0),
            rel_war(1, 2, 79, Some(3), vec![1]),
            rel_war(0, 3, 75, Some(4), vec![3]),
        ];
        v.diplomacy.calls = vec![WarCall {
            id: ProposalId(181),
            team: TeamId(0),
            ally: TeamId(1),
            target: TeamId(2),
            created_turn: 80,
            respond_by: 81,
            alliance_version: 1,
            war_version: 1,
        }];
        let decl = Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        };
        v.diplomacy.actions = vec![
            action(decl.clone(), 80, None),
            action(
                Order::RespondToProposal {
                    proposal: ProposalId(181),
                    accept: true,
                    explanation: None,
                },
                81,
                Some("blocked"),
            ),
            action(
                Order::RespondToProposal {
                    proposal: ProposalId(181),
                    accept: false,
                    explanation: None,
                },
                81,
                None,
            ),
        ];
        // Precondition: WITHOUT `rome_second_target`, normal declarations do NOT declare on Team 2,
        // and call #181 IS answered.
        let mut p_ctrl = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_ctrl.difficulty = legatum_core::AiDifficulty::Normal;
        p_ctrl.plan_diplomacy();
        assert!(
            !p_ctrl.orders.contains(&decl),
            "precondition: normal declarations must not declare on Team 2 without Rome override: {:?}",
            p_ctrl.orders
        );
        assert!(
            p_ctrl.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(181)
            )),
            "precondition: call #181 must be answered when Rome override is absent: {:?}",
            p_ctrl.orders
        );

        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.campaigns.rome_second_target = Some(legatum_core::CityId(2));
        p.campaigns.rome_second_enemy = Some(TeamId(2));
        assert!(
            p.rome_second_declaration().is_some(),
            "precondition: rome_second_declaration must emit DeclareWar"
        );
        p.plan_diplomacy();
        assert!(
            p.orders.contains(&decl),
            "Rome second-war override must emit DeclareWar: {:?}",
            p.orders
        );
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, .. } if *proposal == ProposalId(181)
            )),
            "reconcile_call_orders must run AFTER Rome overrides and strip call #181: {:?}",
            p.orders
        );
    }

    // -----------------------------------------------------------------------
    // R5 Lane 2 Mutation Families 3, 4, 5, 6, 7 tests
    // -----------------------------------------------------------------------

    /// Mutation Family 3: `call_readiness_check` rejects Scout, teammate unit, out-of-range/non-strike
    /// aircraft, closed neutral border, unreachable city, and slower short rough route; accepts a
    /// legal fast 13-step road Cavalry pair (no raw 10-hex cutoff), already-engaged campaign, and
    /// treats an unknown fogged route as `Inconclusive`.
    #[test]
    fn r5_mut3_call_readiness_force_and_route_calibration() {
        use crate::fixture::off;
        use legatum_core::view::AircraftView;

        let make_base = |w: i32, h: i32| -> PlayerView {
            let mut vb = crate::fixture::ViewBuilder::new(w, h);
            vb.view.diplomacy.legacy = false;
            vb.view.ai_alliances = true;
            vb.view.players[1].team = TeamId(1);
            vb.view.players[2].team = TeamId(2);
            vb.view.diplomacy.relations = vec![
                Relation {
                    a: TeamId(0),
                    b: TeamId(1),
                    state: RelationState::Alliance,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
                Relation {
                    a: TeamId(1),
                    b: TeamId(2),
                    state: RelationState::War,
                    effective_turn: 10,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(5),
                    declarers: vec![TeamId(1)],
                },
                Relation {
                    a: TeamId(0),
                    b: TeamId(2),
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            vb.city(1, PlayerId(0), off(2, 6), 3)
                .city(2, PlayerId(2), off(16, 6), 3)
                .build()
        };

        // 1. Scout + teammate unit + out-of-range Biplane do NOT constitute usable force -> Unreachable.
        let mut v_bad = make_base(22, 12);
        v_bad.players[3].team = TeamId(0); // teammate of PlayerId(0)
        v_bad = crate::fixture::ViewBuilder { view: v_bad }
            .unit(10, PlayerId(0), UnitKind::Scout, off(14, 6))
            .unit(11, PlayerId(3), UnitKind::Spearman, off(14, 7))
            .build();
        v_bad.aircraft.push(AircraftView {
            id: legatum_core::UnitId(50),
            owner: PlayerId(0),
            kind: UnitKind::Biplane, // range 6, base at off(2,6), enemy city at off(16,6) -> dist 14 > 6
            city: legatum_core::CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: None,
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            resting_heal: Default::default(),
        });
        let mut p_bad = Planner::new(&v_bad, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_bad.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_bad.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Unreachable,
            "Scout + teammate + out-of-range air must be Unreachable"
        );

        // 2. Legal fast 13-step Cavalry pair on flat roads (dist 14 -> 13 steps to ring 1,
        //    Cavalry max_moves=3 + road=1 -> 4 moves/turn -> 4 turns <= budget 4) MUST be Credible!
        let mut v_fast = make_base(22, 12);
        for x in 2..=16 {
            let idx = v_fast.index(off(x, 6)).unwrap();
            v_fast.tiles[idx].road = 1;
            let idx2 = v_fast.index(off(x, 7)).unwrap();
            v_fast.tiles[idx2].road = 1;
        }
        v_fast = crate::fixture::ViewBuilder { view: v_fast }
            .unit(10, PlayerId(0), UnitKind::Cavalry, off(3, 6))
            .unit(11, PlayerId(0), UnitKind::Cavalry, off(3, 7))
            .build();
        let mut p_fast = Planner::new(&v_fast, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_fast.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_fast.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Credible,
            "fast 13-step road Cavalry pair must NOT be rejected by a raw 10-hex cutoff"
        );

        // 3. Closed neutral border blocking the corridor -> Unreachable!
        let mut v_closed = v_fast.clone();
        v_closed.players[3].team = TeamId(3);
        v_closed.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(3),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
        for y in 0..12 {
            let idx = v_closed.index(off(10, y)).unwrap();
            v_closed.tiles[idx].owner = Some(PlayerId(3));
        }
        let mut p_closed = Planner::new(
            &v_closed,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        p_closed.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_closed.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Unreachable,
            "closed neutral border must yield Unreachable"
        );

        // 4. Slower short route (9 hexes of unroaded Hills/Forest for 2-move Spearmen -> >4 turns) -> Unreachable!
        let mut v_slow = make_base(16, 10);
        v_slow
            .cities
            .iter_mut()
            .find(|c| c.owner == PlayerId(2))
            .unwrap()
            .pos = off(12, 5);
        for x in 4..=11 {
            for y in 0..10 {
                let idx = v_slow.index(off(x, y)).unwrap();
                v_slow.tiles[idx].terrain = Some(legatum_core::Terrain::Hills);
            }
        }
        v_slow = crate::fixture::ViewBuilder { view: v_slow }
            .unit(10, PlayerId(0), UnitKind::Spearman, off(3, 5))
            .unit(11, PlayerId(0), UnitKind::Spearman, off(3, 6))
            .build();
        let mut p_slow = Planner::new(&v_slow, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_slow.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_slow.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Unreachable,
            "slow rough-terrain route exceeding decision budget must be Unreachable"
        );

        // 5. Unknown fogged tiles along an otherwise feasible corridor -> Inconclusive (keeps R4 answer).
        let mut v_fog = make_base(16, 10);
        v_fog
            .cities
            .iter_mut()
            .find(|c| c.owner == PlayerId(2))
            .unwrap()
            .pos = off(10, 5);
        for y in 0..10 {
            let idx = v_fog.index(off(7, y)).unwrap();
            v_fog.tiles[idx].explored = false;
            v_fog.tiles[idx].visible = false;
            v_fog.tiles[idx].terrain = None;
        }
        v_fog = crate::fixture::ViewBuilder { view: v_fog }
            .unit(10, PlayerId(0), UnitKind::Spearman, off(4, 5))
            .unit(11, PlayerId(0), UnitKind::Spearman, off(4, 6))
            .build();
        let mut p_fog = Planner::new(&v_fog, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_fog.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_fog.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Inconclusive,
            "fogged corridor within optimistic bound must return Inconclusive"
        );

        // 6. Already-funded active Campaign against target -> Credible even with no free spare pair.
        let mut p_camp = Planner::new(&v_bad, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_camp.difficulty = legatum_core::AiDifficulty::Normal;
        p_camp.campaigns.plan.active = Some(crate::plan::Plan {
            kind: crate::plan::PlanKind::Campaign {
                against: TeamId(2),
                target: legatum_core::CityId(2),
            },
            start_turn: 1,
            review_turn: 10,
            reserve: 0,
            value: 500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert_eq!(
            p_camp.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Credible,
            "already-funded same-target Campaign must be Credible"
        );

        // 7. Exact CALL_ARRIVAL_BUDGET_DECISIONS (4) boundary on open Plains with 2-move Spearmen:
        //    8 steps to ring-2 approach (off(13, 5)) = 4 decisions -> Credible;
        //    10 steps to ring-2 approach (off(15, 5)) = 5 decisions -> Unreachable.
        let mut v_b4 = make_base(24, 10);
        v_b4.cities
            .iter_mut()
            .find(|c| c.owner == PlayerId(2))
            .unwrap()
            .pos = off(15, 5);
        v_b4 = crate::fixture::ViewBuilder { view: v_b4 }
            .unit(10, PlayerId(0), UnitKind::Spearman, off(5, 5))
            .unit(11, PlayerId(0), UnitKind::Spearman, off(6, 6))
            .build();
        let mut p_b4 = Planner::new(&v_b4, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_b4.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_b4.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Credible,
            "exact 4-decision arrival (8 Plains steps for 2-move Spearmen) must be Credible"
        );

        let mut v_b5 = make_base(24, 10);
        v_b5.cities
            .iter_mut()
            .find(|c| c.owner == PlayerId(2))
            .unwrap()
            .pos = off(17, 5);
        v_b5 = crate::fixture::ViewBuilder { view: v_b5 }
            .unit(10, PlayerId(0), UnitKind::Spearman, off(5, 5))
            .unit(11, PlayerId(0), UnitKind::Spearman, off(6, 6))
            .build();
        let mut p_b5 = Planner::new(&v_b5, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_b5.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(
            p_b5.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Unreachable,
            "5-decision arrival (10 Plains steps for 2-move Spearmen) must be Unreachable"
        );

        // 8. End-to-end `plan_diplomacy` wiring for Part B: incoming voluntary WarCall where
        //    `base_accept` is true (legal, `can_strike_war_target`, `call_value >= 0`) accepts on
        //    the 4-decision view and declines on the 5-decision Unreachable view.
        let run_call_wiring = |mut v_call: PlayerView| -> Vec<Order> {
            use legatum_core::diplomacy::{DiplomaticAction, ProposalId, WarCall};
            v_call.players[0].army = 600;
            v_call.players[2].army = 50;
            if !v_call.diplomacy.met.contains(&TeamId(2)) {
                v_call.diplomacy.met.push(TeamId(2));
            }
            if !v_call
                .diplomacy
                .relations
                .iter()
                .any(|r| r.between(TeamId(0), TeamId(2)))
            {
                v_call.diplomacy.relations.push(Relation {
                    a: TeamId(0),
                    b: TeamId(2),
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                });
            }
            let call_id = ProposalId(701);
            v_call.diplomacy.calls.push(WarCall {
                id: call_id,
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(2),
                created_turn: 60,
                respond_by: 61,
                alliance_version: 1,
                war_version: 1,
            });
            for accept in [true, false] {
                v_call.diplomacy.actions.push(DiplomaticAction {
                    order: Order::RespondToProposal {
                        proposal: call_id,
                        accept,
                        explanation: None,
                    },
                    effective_turn: 61,
                    cost: 0,
                    upkeep: 0,
                    blocked_reason: None,
                    betrayal: false,
                    betrayed_teams: Vec::new(),
                    new_wars: Vec::new(),
                    calls: Vec::new(),
                    also_agree: Vec::new(),
                });
            }
            let mut p = Planner::new(&v_call, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            assert!(
                p.can_strike_war_target(TeamId(2)) && p.call_value(TeamId(2)) >= 0,
                "precondition: base_accept must hold before Part B readiness filter"
            );
            p.plan_diplomacy();
            p.orders
        };
        let o_b4 = run_call_wiring(v_b4);
        assert!(
            o_b4.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, accept: true, .. }
                    if *proposal == legatum_core::diplomacy::ProposalId(701)
            )),
            "plan_diplomacy must accept voluntary call when readiness is Credible: {o_b4:?}"
        );
        let o_b5 = run_call_wiring(v_b5);
        assert!(
            o_b5.iter().any(|o| matches!(
                o,
                Order::RespondToProposal { proposal, accept: false, .. }
                    if *proposal == legatum_core::diplomacy::ProposalId(701)
            )),
            "plan_diplomacy must decline voluntary call when Part B readiness is Unreachable: {o_b5:?}"
        );
    }

    /// Mutation Family 4: outgoing Alliance offer preview (`all_foreseeable_alliance_calls_fail`)
    /// distinguishes `w.team == v.team` vs `w.team == to`, keeps mandatory defense (`new_wars`) and
    /// rival Victory Hold exemptions, and preserves mixed one-good + one-bad prospective calls
    /// while skipping a purely offensive offer whose foreseeable calls all fail.
    #[test]
    fn r5_mut4_outgoing_alliance_preview_and_exemptions() {
        use crate::fixture::off;
        use legatum_core::diplomacy::{DiplomaticAction, NewWar};

        let mut vb = crate::fixture::ViewBuilder::new(16, 10);
        vb.view.diplomacy.legacy = false;
        vb.view.ai_alliances = true;
        vb.view.turn = 60;
        vb.view.players[1].team = TeamId(1); // Ally candidate `to`
        vb.view.players[2].team = TeamId(2); // Bad enemy (huge army -> call_value < 0)
        vb.view.players[3].team = TeamId(3); // Good enemy (weak, reachable -> call_value >= 0)
        vb.view.players[0].army = 400;
        vb.view.players[1].army = 300;
        vb.view.players[2].army = 4000;
        vb.view.players[3].army = 80;
        vb.view
            .diplomacy
            .met
            .extend([TeamId(1), TeamId(2), TeamId(3)]);
        vb.view.diplomacy.relations = vec![
            Relation {
                a: TeamId(0),
                b: TeamId(1),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(2),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(3),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(1),
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 50,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(1)],
            },
            Relation {
                a: TeamId(1),
                b: TeamId(3),
                state: RelationState::War,
                effective_turn: 50,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(2),
                declarers: vec![TeamId(1)],
            },
        ];
        let v = vb
            .city(1, PlayerId(0), off(2, 5), 3)
            .city(2, PlayerId(2), off(12, 5), 3)
            .city(3, PlayerId(3), off(6, 5), 3)
            .unit(10, PlayerId(0), UnitKind::Spearman, off(3, 5))
            .unit(11, PlayerId(0), UnitKind::Spearman, off(3, 6))
            .build();
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p.call_value(TeamId(2)) < 0,
            "precondition: huge T2 must fail call_value"
        );
        assert!(
            p.call_value(TeamId(3)) >= 0,
            "precondition: weak T3 must pass call_value"
        );

        let prop_order = Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Alliance,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let make_act = |calls: Vec<NewWar>, new_wars: Vec<NewWar>| DiplomaticAction {
            order: prop_order.clone(),
            effective_turn: 61,
            cost: 0,
            upkeep: 0,
            blocked_reason: None,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars,
            calls,
            also_agree: Vec::new(),
        };

        // 1. Purely offensive all-fail offer (calling us vs T2 only) -> MUST suppress!
        let all_bad = make_act(
            vec![NewWar {
                team: TeamId(0),
                enemy: TeamId(2),
            }],
            Vec::new(),
        );
        assert!(p.all_foreseeable_alliance_calls_fail(&all_bad, TeamId(1)));

        // 2. Mixed offer (one bad call T2 + one good call T3) -> MUST keep!
        let mixed = make_act(
            vec![
                NewWar {
                    team: TeamId(0),
                    enemy: TeamId(2),
                },
                NewWar {
                    team: TeamId(0),
                    enemy: TeamId(3),
                },
            ],
            Vec::new(),
        );
        assert!(!p.all_foreseeable_alliance_calls_fail(&mixed, TeamId(1)));

        // 3. Reversed caller/recipient (`team: TeamId(1)` instead of `TeamId(0)`) -> MUST keep!
        let calls_to_partner = make_act(
            vec![NewWar {
                team: TeamId(1),
                enemy: TeamId(2),
            }],
            Vec::new(),
        );
        assert!(!p.all_foreseeable_alliance_calls_fail(&calls_to_partner, TeamId(1)));

        // 4. Mandatory defense (`new_wars` non-empty) -> MUST keep!
        let has_def = make_act(
            vec![NewWar {
                team: TeamId(0),
                enemy: TeamId(2),
            }],
            vec![NewWar {
                team: TeamId(0),
                enemy: TeamId(2),
            }],
        );
        assert!(!p.all_foreseeable_alliance_calls_fail(&has_def, TeamId(1)));

        // 5. Rival Victory Hold -> exempt (Part B returns Credible, C.1 keeps offer).
        let mut v_hold = v.clone();
        v_hold.standings = vec![legatum_core::view::TeamStanding {
            team: TeamId(2),
            members: vec![PlayerId(2)],
            vp: 10,
            target: 10,
            victory_hold: Some(legatum_core::view::VictoryHold {
                turns_held: 2,
                turns_needed: 5,
            }),
            fought: true,
        }]
        .into();
        let mut p_hold = Planner::new(&v_hold, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        p_hold.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p_hold.all_foreseeable_alliance_calls_fail(&all_bad, TeamId(1)));
        assert_eq!(
            p_hold.call_readiness_check(TeamId(2), Some(TeamId(1))),
            CallReadiness::Credible
        );

        // 6. End-to-end `plan_diplomacy` wiring for Part C.1: when `treaty_score >= 0` for an
        //    outgoing Alliance offer to TeamId(1) (modest distant TeamId(2) so `call_value >= 0`
        //    and `alliance_war_value >= 0`, while `call_readiness_check(TeamId(2)) == Unreachable`),
        //    `plan_diplomacy` suppresses the offer when its only foreseeable call on us fails
        //    (`all_bad`), and emits it when a reachable good call is present (`mixed`).
        let run_offer_wiring = |act: DiplomaticAction| -> Vec<Order> {
            let mut wvb = crate::fixture::ViewBuilder::new(26, 10);
            wvb.view.diplomacy.legacy = false;
            wvb.view.ai_alliances = true;
            wvb.view.turn = 60;
            wvb.view.economy.gold = 1200;
            wvb.view.economy.gold_per_turn.total = 40;
            wvb.view.players[1].team = TeamId(1);
            wvb.view.players[2].team = TeamId(2);
            wvb.view.players[3].team = TeamId(3);
            wvb.view.players[0].army = 400;
            wvb.view.players[1].army = 1200;
            wvb.view.players[2].army = 80;
            wvb.view.players[3].army = 80;
            wvb.view
                .diplomacy
                .met
                .extend([TeamId(1), TeamId(2), TeamId(3)]);
            wvb.view.diplomacy.relations = v.diplomacy.relations.clone();
            wvb.view.standings = vec![
                legatum_core::view::TeamStanding {
                    team: TeamId(0),
                    members: vec![PlayerId(0)],
                    vp: 2,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                legatum_core::view::TeamStanding {
                    team: TeamId(1),
                    members: vec![PlayerId(1)],
                    vp: 2,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                legatum_core::view::TeamStanding {
                    team: TeamId(2),
                    members: vec![PlayerId(2)],
                    vp: 8,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                legatum_core::view::TeamStanding {
                    team: TeamId(3),
                    members: vec![PlayerId(3)],
                    vp: 1,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
            ]
            .into();
            let mut vw = wvb
                .city(1, PlayerId(0), off(2, 5), 3)
                .city(4, PlayerId(1), off(8, 5), 4)
                .city(2, PlayerId(2), off(22, 5), 3) // far > 4 decisions -> Unreachable!
                .city(3, PlayerId(3), off(6, 5), 3) // near -> Credible!
                .unit(10, PlayerId(0), UnitKind::Spearman, off(3, 5))
                .unit(11, PlayerId(0), UnitKind::Spearman, off(3, 6))
                .build();
            vw.diplomacy.actions.push(act.clone());
            let mut pw = Planner::new(&vw, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            pw.difficulty = legatum_core::AiDifficulty::Normal;
            pw.decisions.ally_passage_cost = 0;
            pw.decisions.ally_vision_cost = 0;
            let budget = TreatyBudget::of(&vw);
            let score = pw.treaty_score(TeamId(1), TreatyKind::Alliance, &act.order, &budget);
            assert!(
                score.is_some_and(|s| s >= 0),
                "precondition: Alliance treaty_score must be >= 0 before C.1 filter, got {score:?}"
            );
            pw.plan_diplomacy();
            pw.orders
        };
        let o_suppressed = run_offer_wiring(all_bad.clone());
        assert!(
            !o_suppressed.iter().any(|o| matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )),
            "plan_diplomacy must suppress all-fail outgoing Alliance offer via C.1: {o_suppressed:?}"
        );
        let o_kept = run_offer_wiring(mixed.clone());
        assert!(
            o_kept.iter().any(|o| matches!(
                o,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Alliance,
                    ..
                }
            )),
            "plan_diplomacy must still send mixed outgoing Alliance offer: {o_kept:?}"
        );
    }

    /// Mutation Family 5: `reconcile_final_call_replies` runs on an EMPTY incoming call inbox when
    /// Security breaks are present, defers a colliding discretionary Security break for a surviving
    /// legal declaration, likely coalition launch, or accepted voluntary call, keeps required
    /// Security exits, keeps unrelated ally breaks and `OpenBorders` breaks, and ignores blocked,
    /// displaced, or refinement-removed declarations. Also verifies upstream `plan_diplomacy`
    /// defers an optional `DeclareWar` when a required Security exit targets a called ally.
    #[test]
    fn r5_mut5_reconcile_final_security_breaks_matrix() {
        use legatum_core::diplomacy::{Agreement, DiplomaticAction, NewWar};

        let mut vb = crate::fixture::ViewBuilder::new(10, 10);
        vb.view.diplomacy.legacy = false;
        vb.view.turn = 100;
        vb.view.players[1].team = TeamId(1); // Called ally
        vb.view.players[2].team = TeamId(2); // War target
        vb.view.players[3].team = TeamId(3); // Unrelated ally
        let mut v = vb.build();
        v.diplomacy.relations = vec![
            Relation {
                a: TeamId(0),
                b: TeamId(1),
                state: RelationState::Alliance,
                effective_turn: 20,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(3),
                state: RelationState::Alliance,
                effective_turn: 20,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(2),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
        ];
        // Empty incoming calls inbox!
        assert!(v.diplomacy.calls.is_empty());

        let decl = Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        };
        v.diplomacy.actions.push(DiplomaticAction {
            order: decl.clone(),
            effective_turn: 100,
            cost: 0,
            upkeep: 0,
            blocked_reason: None,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: vec![NewWar {
                team: TeamId(1),
                enemy: TeamId(2),
            }],
            also_agree: Vec::new(),
        });

        let brk_called = Order::BreakTreaty {
            with: TeamId(1),
            agreement: Agreement::Security,
        };
        let brk_ob = Order::BreakTreaty {
            with: TeamId(1),
            agreement: Agreement::OpenBorders,
        };
        let brk_unrelated = Order::BreakTreaty {
            with: TeamId(3),
            agreement: Agreement::Security,
        };

        // Case 1: Empty inbox + surviving legal declaration -> drops ONLY `brk_called`,
        // keeping `brk_ob` (OpenBorders) and `brk_unrelated` (unrelated ally).
        let mut orders = vec![
            decl.clone(),
            brk_called.clone(),
            brk_ob.clone(),
            brk_unrelated.clone(),
        ];
        reconcile_final_call_replies(&v, legatum_core::AiDifficulty::Normal, &[], &mut orders);
        assert!(orders.contains(&decl));
        assert!(
            !orders.contains(&brk_called),
            "colliding Security break must be deferred even on empty inbox: {orders:?}"
        );
        assert!(
            orders.contains(&brk_ob),
            "OpenBorders break must NOT be confused with Security: {orders:?}"
        );
        assert!(
            orders.contains(&brk_unrelated),
            "unrelated ally Security break must NOT be suppressed: {orders:?}"
        );

        // Case 2: Declaration removed by refinement (absent from `orders`) -> keep `brk_called`!
        let mut orders_no_decl = vec![brk_called.clone()];
        reconcile_final_call_replies(
            &v,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_no_decl,
        );
        assert!(
            orders_no_decl.contains(&brk_called),
            "when declaration did not survive refinement, Security break must stay"
        );

        // Case 3: First ordinary diplomatic slot against TeamId(2) is NOT DeclareWar (e.g.
        // ProposeTreaty first) -> core will not execute DeclareWar -> keep `brk_called`!
        let mut orders_slot = vec![
            Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::OpenBorders,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            },
            decl.clone(),
            brk_called.clone(),
        ];
        reconcile_final_call_replies(
            &v,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_slot,
        );
        assert!(
            orders_slot.contains(&brk_called),
            "displaced second-slot DeclareWar must not suppress Security break"
        );

        // Case 4: Blocked declaration (`blocked_reason: Some(...)`) -> keep `brk_called`!
        let mut v_blocked = v.clone();
        v_blocked.diplomacy.actions[0].blocked_reason = Some("truce".to_string());
        let mut orders_blk = vec![decl.clone(), brk_called.clone()];
        reconcile_final_call_replies(
            &v_blocked,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_blk,
        );
        assert!(
            orders_blk.contains(&brk_called),
            "blocked declaration must not suppress Security break"
        );

        // Case 5: Surviving accepted voluntary incoming call from TeamId(1) (no DeclareWar) ->
        // MUST defer discretionary Security break against the accepted caller TeamId(1), while a
        // declined call does NOT defer it.
        let mut v_call = v.clone();
        let call_id = legatum_core::diplomacy::ProposalId(88);
        v_call
            .diplomacy
            .calls
            .push(legatum_core::diplomacy::WarCall {
                id: call_id,
                team: TeamId(0),
                ally: TeamId(1),
                target: TeamId(2),
                created_turn: 100,
                respond_by: 101,
                alliance_version: 1,
                war_version: 1,
            });
        let accept_call = Order::RespondToProposal {
            proposal: call_id,
            accept: true,
            explanation: None,
        };
        v_call.diplomacy.actions.push(DiplomaticAction {
            order: accept_call.clone(),
            effective_turn: 101,
            cost: 0,
            upkeep: 0,
            blocked_reason: None,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
        });
        let mut orders_acc = vec![accept_call.clone(), brk_called.clone()];
        reconcile_final_call_replies(
            &v_call,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_acc,
        );
        assert!(
            !orders_acc.contains(&brk_called),
            "surviving accepted voluntary call must protect caller TeamId(1) from discretionary Security break: {orders_acc:?}"
        );
        let decline_call = Order::RespondToProposal {
            proposal: call_id,
            accept: false,
            explanation: None,
        };
        let mut orders_dec = vec![decline_call, brk_called.clone()];
        reconcile_final_call_replies(
            &v_call,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_dec,
        );
        assert!(
            orders_dec.contains(&brk_called),
            "declined call must not suppress Security break: {orders_dec:?}"
        );

        // Case 6: Likely coalition launch (unlaunched pact with `strength >= target_strength`,
        // empty inbox, no explicit DeclareWar in orders) -> MUST protect called ally TeamId(1).
        let mut v_pact = v.clone();
        v_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(2),
            members: vec![TeamId(0), TeamId(3)],
            launched: None,
            strength: 500,
            target_strength: 400,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        let mut orders_pact = vec![brk_called.clone()];
        reconcile_final_call_replies(
            &v_pact,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_pact,
        );
        assert!(
            !orders_pact.contains(&brk_called),
            "likely coalition launch must protect called ally TeamId(1) from discretionary Security break: {orders_pact:?}"
        );

        // Case 7: Required Security exit (`is_required_security_exit` true: TeamId(1) is 1 VP
        // short of victory, TeamId(2) has no Victory Hold) -> MUST keep `brk_called`!
        let mut v_req = v.clone();
        v_req.standings = vec![
            legatum_core::view::TeamStanding {
                team: TeamId(1),
                members: vec![PlayerId(1)],
                vp: 9,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            legatum_core::view::TeamStanding {
                team: TeamId(2),
                members: vec![PlayerId(2)],
                vp: 3,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        let mut orders_req = vec![decl.clone(), brk_called.clone()];
        reconcile_final_call_replies(
            &v_req,
            legatum_core::AiDifficulty::Normal,
            &[],
            &mut orders_req,
        );
        assert!(
            orders_req.contains(&brk_called),
            "required Security exit (partner 1 VP from win) must NOT be treated as discretionary: {orders_req:?}"
        );

        // Case 8: Upstream `plan_diplomacy` deferral — when a required Security exit against
        // TeamId(1) collides with an optional Campaign `DeclareWar` against TeamId(2) whose
        // `action.calls` calls TeamId(1), `plan_diplomacy` defers the optional `DeclareWar`
        // while keeping the required `BreakTreaty(Security)`.
        let run_upstream = |partner_vp: u32| -> Vec<Order> {
            use crate::fixture::off;
            let mut uvb = crate::fixture::ViewBuilder::new(14, 10);
            uvb.view.diplomacy.legacy = false;
            uvb.view.ai_alliances = true;
            uvb.view.turn = 80;
            uvb.view.players[1].team = TeamId(1);
            uvb.view.players[2].team = TeamId(2);
            uvb.view.players[0].army = 800;
            uvb.view.players[1].army = 300;
            uvb.view.players[2].army = 100;
            uvb.view.diplomacy.met.extend([TeamId(1), TeamId(2)]);
            uvb.view.diplomacy.relations = vec![
                Relation {
                    a: TeamId(0),
                    b: TeamId(1),
                    state: RelationState::Alliance,
                    effective_turn: 20,
                    guarantee_until: 0,
                    version: 1,
                    security: Some(legatum_core::diplomacy::SecurityTreaty {
                        id: 1,
                        started_turn: 20,
                        protected_until: 30,
                        coalition_target: None,
                    }),
                    war_id: None,
                    declarers: Vec::new(),
                },
                Relation {
                    a: TeamId(0),
                    b: TeamId(2),
                    state: RelationState::Peace,
                    effective_turn: 1,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: None,
                    declarers: Vec::new(),
                },
            ];
            uvb.view.standings = vec![
                legatum_core::view::TeamStanding {
                    team: TeamId(0),
                    members: vec![PlayerId(0)],
                    vp: 3,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                legatum_core::view::TeamStanding {
                    team: TeamId(1),
                    members: vec![PlayerId(1)],
                    vp: partner_vp,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
                legatum_core::view::TeamStanding {
                    team: TeamId(2),
                    members: vec![PlayerId(2)],
                    vp: 2,
                    target: 10,
                    victory_hold: None,
                    fought: true,
                },
            ]
            .into();
            let mut uv = uvb
                .city(1, PlayerId(0), off(2, 5), 4)
                .city(2, PlayerId(2), off(8, 5), 3)
                .unit(10, PlayerId(0), UnitKind::Spearman, off(5, 5))
                .unit(11, PlayerId(0), UnitKind::Spearman, off(5, 6))
                .unit(12, PlayerId(0), UnitKind::Archer, off(4, 5))
                .build();
            uv.diplomacy.actions.push(DiplomaticAction {
                order: brk_called.clone(),
                effective_turn: 80,
                cost: 0,
                upkeep: 0,
                blocked_reason: None,
                betrayal: false,
                betrayed_teams: Vec::new(),
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
            });
            uv.diplomacy.actions.push(DiplomaticAction {
                order: decl.clone(),
                effective_turn: 80,
                cost: 0,
                upkeep: 0,
                blocked_reason: None,
                betrayal: false,
                betrayed_teams: Vec::new(),
                new_wars: Vec::new(),
                calls: vec![NewWar {
                    team: TeamId(1),
                    enemy: TeamId(2),
                }],
                also_agree: Vec::new(),
            });
            let mut pu = Planner::new(&uv, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            pu.difficulty = legatum_core::AiDifficulty::Normal;
            pu.campaigns.plan.active = Some(crate::plan::Plan {
                kind: crate::plan::PlanKind::Campaign {
                    against: TeamId(2),
                    target: legatum_core::CityId(2),
                },
                start_turn: 79,
                review_turn: 90,
                reserve: 0,
                value: 500,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            pu.plan_diplomacy();
            pu.orders
        };
        let o_no_req = run_upstream(2);
        assert!(
            o_no_req.contains(&decl),
            "precondition: without required Security exit, plan_diplomacy must emit optional DeclareWar: {o_no_req:?}"
        );
        let o_req = run_upstream(9);
        assert!(
            o_req.contains(&brk_called),
            "plan_diplomacy must keep required Security exit against 9/10 VP ally: {o_req:?}"
        );
        assert!(
            !o_req.contains(&decl),
            "plan_diplomacy must defer optional DeclareWar calling the required-exit ally: {o_req:?}"
        );
    }

    /// Mutation Family 6 (cost & cache hygiene): `AlliedRouteBudget` enforces the 6-query cap per
    /// seat-turn, memoizes repeated queries on the same key, and separates cache keys by
    /// `projected_enemy` so a projected-War route never pollutes current-border relief.
    #[test]
    fn r5_mut6_route_budget_cap_memoization_and_border_key_isolation() {
        use crate::scripted::{AlliedRouteBudget, AlliedRouteKey};
        let mut budget = AlliedRouteBudget::default();
        let mut computed = 0usize;
        let k_live = AlliedRouteKey {
            projected_enemy: None,
            unit: legatum_core::UnitId(1),
            goal: Hex::new(5, 5),
        };
        let k_proj = AlliedRouteKey {
            projected_enemy: Some(TeamId(2)),
            unit: legatum_core::UnitId(1),
            goal: Hex::new(5, 5),
        };
        // First query runs closure and caches under `None`.
        assert_eq!(
            budget.query(k_live, || {
                computed += 1;
                None
            }),
            Ok(None)
        );
        // Same key hits memo without running closure or spending another query.
        assert_eq!(
            budget.query(k_live, || {
                computed += 1;
                Some(vec![Hex::new(5, 5)])
            }),
            Ok(None)
        );
        assert_eq!(computed, 1);
        assert_eq!(budget.queries_used, 1);
        // Projected-war key MUST NOT hit the `None` cache (different border state!).
        assert_eq!(
            budget.query(k_proj, || {
                computed += 1;
                Some(vec![Hex::new(5, 5)])
            }),
            Ok(Some(vec![Hex::new(5, 5)]))
        );
        assert_eq!(computed, 2);
        assert_eq!(budget.queries_used, 2);
        // Spend remaining 4 queries (total = 6 = MAX_ALLIED_ROUTE_QUERIES).
        for g in 1..=4 {
            let k = AlliedRouteKey {
                projected_enemy: Some(TeamId(2)),
                unit: legatum_core::UnitId(g + 10),
                goal: Hex::new(g as i32, 0),
            };
            assert!(
                budget
                    .query(k, || {
                        computed += 1;
                        Some(vec![Hex::new(g as i32, 0)])
                    })
                    .is_ok()
            );
        }
        assert_eq!(budget.queries_used, 6);
        // 7th distinct query MUST return Err(()) without running closure!
        let k7 = AlliedRouteKey {
            projected_enemy: Some(TeamId(2)),
            unit: legatum_core::UnitId(99),
            goal: Hex::new(9, 9),
        };
        assert_eq!(
            budget.query(k7, || {
                computed += 1;
                Some(vec![Hex::new(9, 9)])
            }),
            Err(())
        );
        assert_eq!(computed, 6);
        assert_eq!(budget.queries_used, 6);
    }
}
