//! A committed operation (AI strategy reset increment 1b, `docs/design/ai-strategy/fable-2026-11-07.md`
//! root cause 3, "intent never becomes action").
//!
//! The plan layer re-chooses its plan every turn, and a plan only becomes action through
//! executor passes that each re-judge it (the campaign's funded forecast, the reachability
//! gates, Sparta's campaign rule). In the operation search (increment 1) a forced strike took
//! its target in only 20-28% of samples. An operation is the commitment that survives those
//! re-judgements:
//!
//! - **kind and target**: a strike on one enemy city (optionally bought), or a pinned plan;
//! - **roster**: every own land military unit within `radius` of the target when it starts,
//!   plus every unit produced or bought for it while it runs (a new unit in a city within the
//!   radius);
//! - **phases**: assemble at a staging ring 3 tiles from the target, strike when two thirds of
//!   the roster is there, when at least four arrived units form a viable local assault force, or
//!   when the assembly turn passes (capped at half the operation's turn budget, 3-10 turns; War
//!   is declared then), storm when the city's HP is 0;
//! - **abort conditions** and a **turn budget**.
//!
//! Rostered units are reserved: the operation pass orders them before every other military
//! pass, so garrison, defence quotas, upgrades and escorts never see them. The one exception
//! is a home city actually under attack (an enemy unit next to it, or a damaged city with one
//! within 2): the roster units within 4 tiles of it are released to its defence that turn, and
//! the override is logged. A running operation's plan outranks the plan layer's re-choice and
//! faction rules (`plan.rs::choose_plan`), its campaign is not ended by the campaign reconciler,
//! and its strike refuses Peace with the target's team. Only its own abort conditions end it.
//!
//! Gene `operations` (default 0) turns the executor on directly for offline tests. In live Normal
//! play, `runaway_coalition` (bits 2/16, `runaway.rs`) creates and honours second-front strike
//! operations.

use crate::campaign::Campaign;
use crate::opportunity::legal_declaration;
use crate::plan::PlanKind;
use crate::scripted::Planner;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{
    AttackMode, CityId, Hex, Order, ProductionItem, TeamId, Terrain, UnitId, UnitKind, data,
    forecast_attack_mode_quiet,
};
use serde::{Deserialize, Serialize};

/// What the operation does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    /// March the roster on `target`, strike when assembled, storm when its HP is 0. `buy`:
    /// spend the treasury on units where the strike assembles.
    Strike {
        against: TeamId,
        target: CityId,
        buy: bool,
    },
    /// Defend a threatened own city against a committed rush (`defend_op.rs`): drafts nearby
    /// defenders, prioritizes urgent Walls / defender production and bounded emergency Gold buys,
    /// rallies the garrison & ring, and focus-fires melee capturers and wall-breaking siege units.
    Defend {
        city: CityId,
        /// Bounded emergency Gold reserve (0 = default bounded cost of one current defender).
        #[serde(default)]
        reserve: i32,
    },
    /// Hold this plan over the plan layer and faction rules (Economy, Peace, ...). No roster.
    Pin { plan: PlanKind },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Assemble,
    Strike,
    Storm,
    /// A pinned plan holds.
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationOutcome {
    Running,
    /// The target city is ours.
    Captured,
    /// The turn budget ran out.
    Expired,
    /// The target city no longer exists.
    TargetGone,
    /// A third team took the target.
    TargetTaken,
    /// Peace with the target's team after the strike began.
    Peace,
    /// No unit left on the roster and nothing to buy one with.
    RosterLost,
    /// War on the target's team stayed illegal for 5 turns after assembly.
    DeclarationBlocked,
    /// A pinned plan's objective is no longer possible.
    PlanEnded,
}

/// What happened, for the search's referee logs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationLog {
    /// The seat's plan was the operation's on its first turn and, for a strike, the roster
    /// was not empty.
    pub took: bool,
    pub roster_start: u32,
    pub roster_max: u32,
    /// Most roster units within 3 tiles of the target on one turn.
    pub arrived: u32,
    pub strike_turn: Option<u32>,
    pub storm_turn: Option<u32>,
    /// Roster attacks on the target city or units on it (orders issued).
    pub attacks: u32,
    pub bought: u32,
    pub gold_spent: i32,
    /// Roster units released to a home city under attack (unit-turns).
    pub overrides: u32,
    /// (turn, city) of each home-defence release.
    pub override_events: Vec<(u32, CityId)>,
    pub end_turn: Option<u32>,
}

/// Pillar 5 attribution recorded when an operation is selected by `op_ranker.rs`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationAttribution {
    pub score: i64,
    pub score_unit: crate::op_ranker::ScoreUnit,
    pub terms: Vec<(String, i64)>,
}

impl OperationAttribution {
    /// Format attributed value and terms for `plan.rs::Candidate` / `PlanEvent::Switch`,
    /// preserving the exact additive sum invariant (`sum(terms) == value`).
    ///
    /// When the exact `i64` score and all per-feature terms fit in `i32`, emits the full 1:1
    /// breakdown. If any extreme weight configuration exceeds `i32`, emits a single saturated
    /// summary term carrying the exact `i64` score in its label while `Operation::ranker_attribution`
    /// retains the full lossless `i64` breakdown.
    pub fn plan_value_and_terms(&self) -> (i32, Vec<(String, i32)>) {
        let unit = self.score_unit.label();
        if let Ok(score_i32) = i32::try_from(self.score)
            && let Some(terms_i32) = self
                .terms
                .iter()
                .map(|(name, value)| {
                    i32::try_from(*value)
                        .ok()
                        .map(|v| (format!("op_ranker[{unit}]: {name}"), v))
                })
                .collect::<Option<Vec<_>>>()
        {
            return (score_i32, terms_i32);
        }
        let clamped = self.score.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        (
            clamped,
            vec![(
                format!("op_ranker[{unit}]: score={:+}", self.score),
                clamped,
            )],
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub kind: OperationKind,
    pub start_turn: u32,
    /// Last turn of the budget (exclusive).
    pub until: u32,
    /// Roster radius around the target.
    pub radius: i32,
    pub roster: Vec<UnitId>,
    /// Roster filled (the first planning pass after the start).
    pub started: bool,
    pub phase: Phase,
    /// Strike no later than this turn, assembled or not.
    pub assemble_by: u32,
    /// Turns in the Strike phase with War still undeclared and illegal.
    pub blocked_turns: u32,
    /// War with the target's team was seen after the strike began.
    pub at_war_seen: bool,
    /// Auto-started by live Normal defense (`defend_op.rs::start_defend_operation`), so it releases
    /// cleanly as soon as the rush clears.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    /// Dynamic `Defend` lifecycle shared by both `op_ranker` runtime and `op_opportunity_bench`
    /// counterfactual rollouts (threat-cleared release, half-HP pivot, and capped roster).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dynamic_defend: bool,
    pub outcome: OperationOutcome,
    pub log: OperationLog,
    /// Optional Pillar 5 score & feature terms when committed by `op_ranker.rs`.
    /// Omitted on non-ranker operations so existing save serialization stays identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranker_attribution: Option<OperationAttribution>,
}

/// Roster units this close to the staging ring's target count as assembled.
const ASSEMBLED: i32 = 4;
/// Roster units this close to the target count as arrived.
const ARRIVED: i32 = 3;
/// Roster units this close to a home city under attack are released to it.
const RELEASE: i32 = 4;

impl Operation {
    pub fn new(kind: OperationKind, start_turn: u32, turns: u32, radius: i32) -> Self {
        Self {
            phase: match kind {
                OperationKind::Strike { .. } => Phase::Assemble,
                OperationKind::Defend { .. } | OperationKind::Pin { .. } => Phase::Hold,
            },
            kind,
            start_turn,
            until: start_turn.saturating_add(turns),
            radius,
            roster: Vec::new(),
            started: false,
            assemble_by: start_turn.saturating_add(10),
            blocked_turns: 0,
            at_war_seen: false,
            auto: false,
            dynamic_defend: false,
            outcome: OperationOutcome::Running,
            log: OperationLog::default(),
            ranker_attribution: None,
        }
    }

    /// The plan the operation holds.
    pub fn plan(&self) -> PlanKind {
        match &self.kind {
            OperationKind::Strike {
                against, target, ..
            } => PlanKind::Campaign {
                against: *against,
                target: *target,
            },
            OperationKind::Defend { city, .. } => PlanKind::Hold { city: *city },
            OperationKind::Pin { plan } => plan.clone(),
        }
    }

    pub fn running(&self) -> bool {
        self.outcome == OperationOutcome::Running
    }

    /// True when a `Defend` operation uses dynamic threat-cleared release, half-HP pivot review,
    /// and bounded roster sizing (live auto-`Defend`, `op_ranker` `Defend`, and `op_opportunity_bench`
    /// counterfactual `Defend`).
    pub fn is_dynamic_defend(&self) -> bool {
        self.auto || self.dynamic_defend || self.ranker_attribution.is_some()
    }
}

impl Planner<'_> {
    /// The running operation, when gene `operations`, Normal's live coalition / defend hooks,
    /// or an active opt-in `op_ranker` honours it.
    pub(crate) fn operation(&self) -> Option<&Operation> {
        self.campaigns.operation.as_ref().filter(|op| {
            let ranker_active = self.op_ranker.is_some_and(|c| !c.weights.is_zero());
            let honoured = match op.kind {
                OperationKind::Defend { .. } => {
                    self.decisions.operations > 0
                        || (self.normal_defense()
                            && self.decisions.door_defense > 0
                            && self.decisions.defend_operation > 0)
                        || ranker_active
                }
                OperationKind::Strike { .. } | OperationKind::Pin { .. } => {
                    // Gene `runaway_coalition` bits 2 and 16 commit second-front strikes (`runaway.rs`).
                    self.decisions.operations > 0
                        || self.decisions.runaway_coalition & 18 != 0
                        || ranker_active
                }
            };
            honoured && op.running()
        })
    }

    /// Opt-in Phase 2 operation ranker (`op_ranker.rs`): when configured with non-zero weights,
    /// no operation is running, and the post-operation cooldown has elapsed, evaluate all fog-safe
    /// candidates and commit the winner if it clears `min_margin` above `Continue`.
    /// When home is endangered (`self.endangered()`), `Expand` is vetoed during candidate selection
    /// so it never commits, aborts in review, or burns the post-operation cooldown.
    pub(crate) fn start_ranked_operation(&mut self) {
        let Some(cfg) = self.op_ranker else {
            return;
        };
        if self.difficulty != legatum_core::AiDifficulty::Normal || cfg.weights.is_zero() {
            return;
        }
        let home_endangered = self.endangered();
        let veto_reason = |spec: &crate::op_ranker::CandidateSpec| match spec {
            crate::op_ranker::CandidateSpec::Expand if home_endangered => Some("home_endangered"),
            crate::op_ranker::CandidateSpec::Defend { city }
                if !self.defend_survives_review(*city, true) =>
            {
                Some("defend_not_viable")
            }
            _ => None,
        };
        let (chosen, ranked) = crate::op_ranker::choose_ranked_operation_detailed(
            self.view(),
            &self.campaigns,
            &self.decisions,
            &cfg,
            &veto_reason,
        );
        if self.decision_trace.is_some() && !ranked.is_empty() {
            let chosen_spec = chosen.as_ref().map(|(spec, _)| spec);
            let selected_idx = ranked.iter().position(|cand| match chosen_spec {
                Some(spec) => spec == &cand.spec,
                None => matches!(cand.spec, crate::op_ranker::CandidateSpec::Continue),
            });
            let winner_score = selected_idx
                .and_then(|idx| ranked.get(idx))
                .map(|c| c.score);
            let runner_up_score = ranked
                .iter()
                .enumerate()
                .filter(|(idx, cand)| {
                    Some(*idx) != selected_idx && veto_reason(&cand.spec).is_none()
                })
                .map(|(_, cand)| cand.score)
                .max();
            let continue_score = i64::from(cfg.weights.continue_bias);
            for (idx, cand) in ranked.iter().enumerate() {
                let is_selected = selected_idx == Some(idx);
                let veto = veto_reason(&cand.spec);
                let advantage = i128::from(cand.score) - i128::from(continue_score);
                let below_margin = !is_selected
                    && veto.is_none()
                    && !matches!(cand.spec, crate::op_ranker::CandidateSpec::Continue)
                    && advantage > 0
                    && advantage < i128::from(cfg.min_margin);
                let outcome = if is_selected {
                    "selected"
                } else if veto.is_some() || below_margin {
                    "refused"
                } else {
                    "considered_rejected"
                };
                let mut row =
                    crate::DecisionOption::new("op_ranker", cand.format_trace_label(), outcome);
                if let Some(reason) = veto {
                    row.gate = Some(reason.into());
                } else if below_margin {
                    let unit = cfg.weights.score_unit.label();
                    row.gate = Some(if continue_score == 0 {
                        format!(
                            "below_margin: score {:+} < min_margin {} {}",
                            cand.score, cfg.min_margin, unit
                        )
                    } else {
                        format!(
                            "below_margin: margin {:+} (score {:+} - continue {:+}) < min_margin {} {}",
                            advantage, cand.score, continue_score, cfg.min_margin, unit
                        )
                    });
                }
                if is_selected {
                    row.selected_op = chosen.as_ref().map(|(_, op)| op.kind.clone());
                }
                row.score = Some(cand.score);
                row.winner_score = winner_score;
                row.runner_up_score = runner_up_score;
                self.note_option(row);
            }
        }
        if let Some((_, op)) = chosen {
            self.campaigns.operation = Some(op);
        }
    }

    /// The running strike's (team, city), if any.
    pub(crate) fn operation_strike(&self) -> Option<(TeamId, CityId)> {
        match self.operation().map(|op| &op.kind) {
            Some(OperationKind::Strike {
                against, target, ..
            }) => Some((*against, *target)),
            _ => None,
        }
    }

    /// A running strike on `team` refuses Peace (`diplomacy::wants_peace_why`).
    pub(crate) fn operation_refuses_peace(&self, team: TeamId) -> bool {
        self.operation_strike()
            .is_some_and(|(against, _)| against == team)
    }

    /// A running bought strike keeps the treasury for its own purchases; a running `Defend`
    /// keeps a bounded emergency defender reserve (`gold_reserve`).
    pub(crate) fn operation_reserve(&self) -> i32 {
        self.operation_reserve_for_orders(&self.orders, self.gold_left.max(0))
    }

    /// Outstanding operation reserve derived from surviving `orders` (used after `finish_logged`
    /// takes `p.orders` so any `enforce_purchase_generation` or `enforce_gold_floor` mutations
    /// are reflected accurately).
    pub(crate) fn operation_reserve_for(&self, orders: &[Order]) -> i32 {
        let remaining_gold =
            (self.view().economy.gold - crate::air::planned_gold_spent(self.view(), orders)).max(0);
        self.operation_reserve_for_orders(orders, remaining_gold)
    }

    fn operation_reserve_for_orders(&self, orders: &[Order], remaining_gold: i32) -> i32 {
        match self.operation().map(|op| &op.kind) {
            Some(OperationKind::Strike { buy: true, .. }) => self.view().economy.gold.max(0),
            Some(OperationKind::Defend { city, reserve }) => {
                self.defend_city_reserve_for(*city, *reserve, orders, remaining_gold)
            }
            _ => 0,
        }
    }

    pub(crate) fn end_operation(&mut self, outcome: OperationOutcome) {
        let turn = self.view().turn;
        let ended_kind = if let Some(op) = self.campaigns.operation.as_mut() {
            op.outcome = outcome;
            op.log.end_turn = Some(turn);
            Some(op.kind.clone())
        } else {
            None
        };
        match ended_kind {
            Some(OperationKind::Strike { .. }) => {
                self.campaigns.last_strike_end_turn = Some(turn);
            }
            Some(OperationKind::Defend { city, .. }) if outcome == OperationOutcome::Expired => {
                self.campaigns.defend_cooldowns.insert(
                    city,
                    turn.saturating_add(crate::defend_op::DEFEND_RESTART_COOLDOWN),
                );
            }
            _ => {}
        }
    }

    /// Before the plan is chosen: check the budget and the abort conditions. Only these end
    /// an operation; the plan layer cannot.
    pub(crate) fn review_operation(&mut self) {
        let Some(op) = self.operation().cloned() else {
            return;
        };
        let v = self.view();
        if v.turn >= op.until {
            self.end_operation(OperationOutcome::Expired);
            return;
        }
        // An Expand (`Pin { Economy }`) operation must never block emergency home defense:
        // abort it immediately whenever home is threatened (`self.endangered()`).
        if matches!(
            op.kind,
            OperationKind::Pin {
                plan: PlanKind::Economy
            }
        ) && self.endangered()
        {
            self.end_operation(OperationOutcome::PlanEnded);
            return;
        }
        if let OperationKind::Strike {
            against, target, ..
        } = op.kind
        {
            let Some(city) = v.cities.iter().find(|c| c.id == target) else {
                self.end_operation(OperationOutcome::TargetGone);
                return;
            };
            if city.owner == v.me || v.same_team(v.me, city.owner) {
                self.end_operation(OperationOutcome::Captured);
                return;
            }
            if v.team_of(city.owner) != against {
                self.end_operation(OperationOutcome::TargetTaken);
                return;
            }
            if op.at_war_seen && !v.teams_at_war(v.team, against) {
                self.end_operation(OperationOutcome::Peace);
                return;
            }
            if op.blocked_turns >= 5 {
                self.end_operation(OperationOutcome::DeclarationBlocked);
                return;
            }
            // The campaign the strike runs is its own: the reconciler leaves it alone, and a
            // capture or a lost city is judged above.
            if v.teams_at_war(v.team, against) && op.phase != Phase::Assemble {
                self.campaign_withdraw.retain(|id| !op.roster.contains(id));
            }
        } else if let OperationKind::Defend { city, .. } = op.kind {
            self.defend_city_review(
                city,
                op.is_dynamic_defend(),
                op.dynamic_defend || op.ranker_attribution.is_some(),
            );
        }
    }

    /// The plan decision a running operation imposes (`plan.rs::choose_plan`): its own plan,
    /// injected when the plan layer no longer lists it. A pinned plan whose objective is gone
    /// ends here (Peace with a team we are no longer at war with, or a Snipe, Field strike,
    /// Contain or Hold that is off the list).
    pub(crate) fn operation_candidate(
        &mut self,
        candidates: &[crate::plan::Candidate],
    ) -> Option<crate::plan::Candidate> {
        let op = self.operation()?.clone();
        let kind = op.plan();
        if let Some(c) = candidates.iter().find(|c| c.kind.same_objective(&kind)) {
            let mut pick = c.clone();
            if let Some(attr) = &op.ranker_attribution {
                let (value, terms) = attr.plan_value_and_terms();
                pick.value = value;
                pick.terms = terms;
            }
            return Some(pick);
        }
        let v = self.view();
        let injectable = match &kind {
            PlanKind::Campaign { .. } | PlanKind::Economy => true,
            PlanKind::Peace { with } => v.teams_at_war(v.team, *with),
            // A pinned Hold (a told scenario hold or the short-horizon objective) stands while
            // the city is ours; the plan layer lists one only for Normal+Search.
            PlanKind::Hold { city } => self.ctx.own_cities.iter().any(|c| c.id == *city),
            _ => false,
        };
        if !injectable {
            self.end_operation(OperationOutcome::PlanEnded);
            return None;
        }
        let (value, terms) = match &op.ranker_attribution {
            Some(attr) => attr.plan_value_and_terms(),
            None => (0, vec![("committed operation".into(), 0)]),
        };
        Some(crate::plan::Candidate {
            kind,
            value,
            terms,
            reserve: 0,
            breach: false,
        })
    }

    /// After the plan is chosen: whether the operation took (its first turn).
    pub(crate) fn note_operation_took(&mut self) {
        let Some(op) = self.operation() else {
            return;
        };
        if op.start_turn != self.view().turn {
            return;
        }
        let routed = self
            .routed_plan()
            .is_some_and(|p| p.kind.same_objective(&op.plan()));
        let took = routed
            && match op.kind {
                OperationKind::Strike { .. } => !op.roster.is_empty(),
                OperationKind::Defend { .. } | OperationKind::Pin { .. } => true,
            };
        if let Some(op) = self.campaigns.operation.as_mut() {
            op.log.took = took;
        }
    }

    fn roster_unit(&self, u: &UnitView) -> bool {
        u.military && u.kind != UnitKind::Scout && !data::is_aircraft(u.kind)
    }

    /// Fill the roster on the first pass and add units produced or bought for it since.
    pub(crate) fn update_roster(&mut self) {
        let Some(op) = self.operation().cloned() else {
            return;
        };
        if let OperationKind::Defend { city, .. } = op.kind {
            self.defend_city_update_roster(city, op.radius, op.is_dynamic_defend());
            return;
        }
        let OperationKind::Strike { target, .. } = op.kind else {
            return;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return;
        };
        let pos = city.pos;
        let radius = op.radius;
        let mut roster: Vec<UnitId> = op
            .roster
            .iter()
            .copied()
            .filter(|id| self.ctx.own_units.iter().any(|u| u.id == *id))
            .collect();
        if !op.started {
            // Every unit in reach, except the last defender of a city with an enemy army
            // within 3 tiles.
            // Gene `runaway_coalition` bit 16 keeps a home guard where the enemy's army is within
            // 8 tiles (a member must not empty a city the threat takes next turn).
            let guard = if self.decisions.runaway_coalition & 16 != 0 {
                8
            } else {
                3
            };
            let threatened: Vec<Hex> = self
                .ctx
                .own_cities
                .iter()
                .filter(|c| {
                    self.ctx
                        .threat_units
                        .iter()
                        .any(|e| e.military && e.pos.distance(c.pos) <= guard)
                })
                .map(|c| c.pos)
                .collect();
            let mut kept: Vec<Hex> = Vec::new();
            for u in self.ctx.own_units.iter().filter(|u| self.roster_unit(u)) {
                if u.pos.distance(pos) > radius {
                    continue;
                }
                if threatened.contains(&u.pos) && !kept.contains(&u.pos) {
                    kept.push(u.pos);
                    continue;
                }
                roster.push(u.id);
            }
        } else {
            // New units: produced or bought since the start, in a city within the radius.
            for u in self.ctx.own_units.iter().filter(|u| self.roster_unit(u)) {
                if !roster.contains(&u.id)
                    && u.created_turn.is_some_and(|t| t >= op.start_turn)
                    && u.pos.distance(pos) <= radius
                    && self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                {
                    roster.push(u.id);
                }
            }
        }
        roster.sort_unstable();
        roster.dedup();
        let farthest = roster
            .iter()
            .filter_map(|id| self.ctx.own_units.iter().find(|u| u.id == *id))
            .map(|u| u.pos.distance(pos))
            .max()
            .unwrap_or(0);
        let n = roster.len() as u32;
        let op = self.campaigns.operation.as_mut().expect("operation");
        if !op.started {
            op.started = true;
            op.log.roster_start = n;
            // About two tiles a turn to the staging ring, at least 3 turns and at most half the
            // operation's turn budget (capped at 10) so a short strike still has time to attack.
            let max_assemble = op
                .until
                .saturating_sub(op.start_turn)
                .saturating_div(2)
                .clamp(3, 10);
            op.assemble_by = op.start_turn
                + ((farthest - ASSEMBLED).max(0) as u32)
                    .div_ceil(2)
                    .clamp(3, max_assemble);
        }
        op.log.roster_max = op.log.roster_max.max(n);
        op.roster = roster;
    }

    /// Buy for a bought strike, before any other purchase: the strongest land unit in each of
    /// the two own cities nearest the target (one each a turn).
    pub(crate) fn operation_buys(&mut self) {
        let Some(op) = self.operation().cloned() else {
            return;
        };
        if let OperationKind::Defend { city, .. } = op.kind {
            self.defend_city_buys(city);
            return;
        }
        let OperationKind::Strike {
            target, buy: true, ..
        } = op.kind
        else {
            return;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return;
        };
        let mut homes: Vec<_> = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| c.pos.distance(city.pos) <= op.radius)
            .filter(|c| c.detail.as_ref().is_some_and(|d| d.resistance == 0))
            .copied()
            .collect();
        homes.sort_by_key(|c| (c.pos.distance(city.pos), c.id));
        let mut bought = 0;
        let mut spent = 0;
        for home in homes.into_iter().take(2) {
            if self
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == home.id))
            {
                continue;
            }
            let d = home.detail.as_ref().expect("own city detail");
            let best = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        return None;
                    };
                    let cost = o.buy_cost.filter(|c| *c > 0 && *c <= self.gold_left)?;
                    let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
                    (o.buy_block.is_none()
                        && stats.military
                        && unit != UnitKind::Scout
                        && !data::is_aircraft(unit))
                    .then_some((stats.strength.max(stats.ranged), cost, o.item))
                })
                .max_by_key(|(power, cost, _)| (*power, std::cmp::Reverse(*cost)));
            let Some((_, cost, item)) = best else {
                continue;
            };
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem {
                city: home.id,
                item,
            });
            bought += 1;
            spent += cost;
        }
        if let Some(op) = self.campaigns.operation.as_mut() {
            op.log.bought += bought;
            op.log.gold_spent += spent;
        }
    }

    /// The operation's military pass, before every other one: order the roster.
    pub(crate) fn execute_operation(&mut self) {
        self.operation_released_units.clear();
        let Some(op) = self.operation().cloned() else {
            return;
        };
        if let OperationKind::Defend { city, .. } = op.kind {
            self.defend_city_execute(city);
            return;
        }
        let OperationKind::Strike {
            against, target, ..
        } = op.kind
        else {
            return;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return;
        };
        let pos = city.pos;
        let units: Vec<&UnitView> = op
            .roster
            .iter()
            .filter_map(|id| self.ctx.own_units.iter().find(|u| u.id == *id).copied())
            .collect();
        if units.is_empty() && op.started {
            let can_buy =
                matches!(op.kind, OperationKind::Strike { buy: true, .. }) && self.gold_left > 0;
            if !can_buy {
                self.end_operation(OperationOutcome::RosterLost);
                return;
            }
        }
        // A home city under attack takes the roster units near it this turn (logged).
        // Ordinary barbarian raids on healthy, walled, or garrisoned cities do not pull a strike
        // force away, but an ungarrisoned city with no working Walls and low HP can be burned
        // (`rules::barbarians::burn_city`) or looted (`loot_city`) by a barbarian melee unit; in
        // that case release only the nearest 1-2 defenders needed to save it.
        let rival_attacked: Vec<(CityId, Hex)> = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                self.ctx.threat_units.iter().any(|e| {
                    e.military
                        && !e.owner.is_barbarian()
                        && (e.pos.distance(c.pos) <= 1
                            || c.hp < c.max_hp && e.pos.distance(c.pos) <= 2)
                })
            })
            .map(|c| (c.id, c.pos))
            .collect();
        let mut released = Vec::new();
        let mut events = Vec::new();
        for u in &units {
            if let Some((id, _)) = rival_attacked
                .iter()
                .find(|(_, at)| at.distance(u.pos) <= RELEASE)
            {
                released.push(u.id);
                if !events.contains(id) {
                    events.push(*id);
                }
            }
        }
        for c in &self.ctx.own_cities {
            if rival_attacked.iter().any(|(id, _)| *id == c.id) {
                continue;
            }
            let garrisoned = self
                .ctx
                .own_units
                .iter()
                .any(|u| u.military && u.pos == c.pos);
            if garrisoned || (c.hp > 0 && (c.walls_hp > 0 || c.hp > 80)) {
                continue;
            }
            let barb_threats = self
                .ctx
                .threat_units
                .iter()
                .filter(|e| {
                    e.military
                        && e.owner.is_barbarian()
                        && data::attacks_in_melee(e.kind)
                        && e.pos.distance(c.pos) <= 2
                })
                .count();
            if barb_threats == 0 {
                continue;
            }
            let mut nearby: Vec<&UnitView> = units
                .iter()
                .copied()
                .filter(|u| !released.contains(&u.id) && c.pos.distance(u.pos) <= RELEASE)
                .collect();
            nearby.sort_by_key(|u| (u.pos.distance(c.pos), u.id));
            for u in nearby.into_iter().take(barb_threats.min(2)) {
                released.push(u.id);
                if !events.contains(&c.id) {
                    events.push(c.id);
                }
            }
        }
        self.operation_released_units
            .extend(released.iter().copied());
        let active: Vec<&UnitView> = units
            .iter()
            .copied()
            .filter(|u| !released.contains(&u.id))
            .collect();
        let at_war = v.teams_at_war(v.team, against);
        let assembled = active
            .iter()
            .filter(|u| u.pos.distance(pos) <= ASSEMBLED)
            .count();
        let arrived = units
            .iter()
            .filter(|u| u.pos.distance(pos) <= ARRIVED)
            .count() as u32;
        let mut phase = op.phase;
        if phase == Phase::Assemble
            && (v.turn >= op.assemble_by
                || assembled * 3 >= active.len().max(1) * 2
                || (assembled >= 4 && self.operation_local_force_viable(&active, city, ASSEMBLED)))
        {
            phase = Phase::Strike;
        }
        if phase != Phase::Assemble && city.hp == 0 {
            phase = Phase::Storm;
        }
        let mut blocked = op.blocked_turns;
        let mut declared = at_war;
        if phase != Phase::Assemble && !at_war {
            if legal_declaration(v, against) {
                if !self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::DeclareWar { against: a, .. } if *a == against))
                {
                    self.orders.push(Order::DeclareWar {
                        against,
                        breach: false,
                    });
                }
                declared = true;
                blocked = 0;
            } else {
                blocked += 1;
            }
        }
        if phase != Phase::Assemble && declared {
            // The strike runs as this seat's campaign, its committed force the roster.
            let keep = self
                .campaigns
                .active
                .as_ref()
                .is_some_and(|c| c.target == target);
            if keep {
                let c = self.campaigns.active.as_mut().expect("campaign");
                c.committed = op.roster.clone();
                c.expected_value = c.expected_value.max(1);
                if !v.same_team(v.me, city.owner) && !city.owner.is_barbarian() {
                    c.target_owner = Some(city.owner);
                }
            } else {
                self.campaigns.active = Some(Campaign {
                    target,
                    start_turn: v.turn,
                    committed: op.roster.clone(),
                    deadline: None,
                    expected_value: 1,
                    target_was_unwalled: !city.walls,
                    target_owner: Some(city.owner),
                });
            }
            self.campaign_withdraw.retain(|id| !op.roster.contains(id));
        }
        if phase != Phase::Assemble && declared {
            crate::assembly_trace::attacking();
            let target_visible = v.tile(pos).is_some_and(|t| t.visible);
            let local_viable = self.operation_local_force_viable(&active, city, ASSEMBLED);
            // Staging on ring 3 leaves a target city outside UNIT_SIGHT (2). Once a viable
            // force is assembled, buy one survivable sighting on ring 2 so the next turn has a
            // real capture forecast instead of deadlocking in fog.
            if !target_visible && local_viable {
                self.operation_sight_target(&active, pos);
            }
            // A coordinated assault first (it storms a city at 0 HP), then each unit strikes.
            self.operation_assault(&active, pos);
            // Critically wounded units standing in a living city's fire step out to survive.
            if city.hp > 0 {
                for u in self.free(&active) {
                    let dmg_now = self.city_damage_now(u);
                    if dmg_now > 0
                        && (u.hp < self.decisions.recover_hp
                            || u.hp <= self.max_city_damage_at(u, u.pos))
                        && let Some(to) = self.out_of_city_range(u, Some(city))
                    {
                        self.go_to(u, to);
                    }
                }
            }
            let commit_close = target_visible && local_viable;
            // Wear down a living target with ranged and dual-attack (Keshig vs Walls) fire
            // before melee commits; `strike()` treats charging dual units as melee-only.
            if commit_close && city.hp > 0 {
                self.operation_ranged_siege(&active, city);
            }
            if commit_close {
                self.operation_group_melee_strike(&active, pos);
            }
            for u in self.free(&active) {
                let d = u.pos.distance(pos);
                if d <= ARRIVED || (commit_close && d <= ASSEMBLED) {
                    if commit_close && crate::composition::charges(u.kind) {
                        if d <= 2 && self.reaches_this_turn(u, pos) && !self.too_risky(u, pos) {
                            self.strike(u, pos, false);
                        } else if d > 1 {
                            match self.operation_close_spot(u, pos) {
                                Some(to) => self.go_to(u, to),
                                None if d > ARRIVED => self.operation_approach(u, pos, true),
                                None if self.operation_clear_blocker(u, pos, against) => {}
                                None => self.hold_or_upgrade_for_operation(u),
                            }
                        } else if !self.operation_clear_blocker(u, pos, against) {
                            self.hold_or_upgrade_for_operation(u);
                        }
                    } else if d > ARRIVED {
                        if u.hp >= self.march_min_hp()
                            && self.operation_clear_blocker(u, pos, against)
                        {
                            // Cleared a hostile field unit blocking the approach.
                        } else {
                            self.operation_approach(u, pos, true);
                        }
                    } else if u.hp >= self.march_min_hp()
                        && self.operation_clear_blocker(u, pos, against)
                    {
                        // Cleared a hostile field unit blocking the siege ring.
                    } else {
                        self.strike(u, pos, false);
                    }
                } else if u.hp >= self.march_min_hp()
                    && self.operation_clear_blocker(u, pos, against)
                {
                    // Cleared a hostile field unit blocking the approach.
                } else {
                    self.operation_approach(u, pos, true);
                }
            }
        } else {
            if crate::assembly_trace::enabled() {
                // Diagnostics: how far the assembling army is from safely occupying its empty
                // 0 HP target, one precondition at a time.
                let adjacent: Vec<_> = self
                    .free(&active)
                    .into_iter()
                    .filter(|u| {
                        u.military
                            && u.pos.distance(pos) == 1
                            && data::attacks_in_melee(u.kind)
                            && !data::is_aircraft(u.kind)
                    })
                    .collect();
                let stage = if phase != Phase::Assemble {
                    0
                } else if !at_war {
                    1
                } else if v.team_of(city.owner) != against
                    || !city.visible
                    || !v.tile(pos).is_some_and(|t| t.visible)
                {
                    2
                } else if city.hp != 0 {
                    3
                } else if v.units.iter().any(|e| e.pos == pos && e.military) {
                    4
                } else if adjacent.is_empty() {
                    5
                } else if !adjacent
                    .iter()
                    .any(|u| self.reaches_this_turn(u, pos) && !self.too_risky(u, pos))
                {
                    6
                } else {
                    7
                };
                crate::assembly_trace::waiting(stage, v.turn, v.me, target);
            }
            for u in self.free(&active) {
                if u.pos.distance(pos) <= ASSEMBLED {
                    self.hold_or_upgrade_for_operation(u);
                } else {
                    self.operation_approach(u, pos, false);
                }
            }
        }
        let ids: Vec<UnitId> = active.iter().map(|u| u.id).collect();
        let attacks = self
            .orders
            .iter()
            .filter(|o| match o {
                Order::RangedAttack { unit, target: t } => ids.contains(unit) && *t == pos,
                Order::MoveUnit { unit, to } => ids.contains(unit) && *to == pos,
                _ => false,
            })
            .count() as u32;
        let turn = v.turn;
        let op = self.campaigns.operation.as_mut().expect("operation");
        op.phase = phase;
        op.blocked_turns = blocked;
        op.at_war_seen |= at_war && phase != Phase::Assemble;
        op.log.arrived = op.log.arrived.max(arrived);
        op.log.attacks += attacks;
        op.log.overrides += released.len() as u32;
        op.log
            .override_events
            .extend(events.into_iter().map(|c| (turn, c)));
        if phase != Phase::Assemble && declared && op.log.strike_turn.is_none() {
            op.log.strike_turn = Some(turn);
        }
        if phase == Phase::Storm && op.log.storm_turn.is_none() {
            op.log.storm_turn = Some(turn);
        }
    }

    /// Whether the active roster units already near `city` form a viable local assault force
    /// (at least two healthy units including a melee unit, outweighing the city's local defence).
    /// Prevents feeding a lone unit or outmatched force into a heavily garrisoned walled city.
    fn operation_local_force_viable(
        &self,
        active: &[&UnitView],
        city: &CityView,
        radius: i32,
    ) -> bool {
        let near: Vec<&UnitView> = active
            .iter()
            .copied()
            .filter(|u| u.pos.distance(city.pos) <= radius && u.hp >= self.march_min_hp())
            .collect();
        if near.len() < 2 || !near.iter().any(|u| crate::composition::charges(u.kind)) {
            return false;
        }
        self.attack_force(&near) >= self.city_defence_weight(city)
    }

    /// Move one healthy unit onto ring `UNIT_SIGHT` (2) with known-terrain line of sight to
    /// reveal a fogged operation target, rejecting stationary tiles that already failed to see it.
    fn operation_sight_target(&mut self, active: &[&UnitView], pos: Hex) {
        let v = self.view();
        let spot = self
            .free(active)
            .into_iter()
            .filter(|u| crate::composition::charges(u.kind) && u.hp >= self.march_min_hp())
            .find_map(|u| {
                pos.ring(data::UNIT_SIGHT)
                    .into_iter()
                    .filter(|h| {
                        *h != u.pos
                            && self.free_tile_for(u, *h)
                            && self.reaches_this_turn(u, *h)
                            && legatum_core::los::sees(*h, pos, |tile| {
                                v.tile(tile).and_then(|t| t.terrain)
                            })
                    })
                    .filter(|h| {
                        u.hp - self.city_damage_now(u) - self.max_city_damage_at(u, *h)
                            >= self.march_min_hp()
                    })
                    .min_by_key(|h| {
                        (
                            self.enemy_exposure_key(*h),
                            self.city_damage_at(u, *h),
                            h.distance(u.pos),
                            *h,
                        )
                    })
                    .map(|to| (u, to))
            });
        if let Some((u, to)) = spot {
            self.go_to(u, to);
        }
    }

    /// Commit a group of two or more melee units that arrive at `pos` in the same movement round
    /// when their shared counterattack passes the melee risk gate (where solo `strike` would
    /// otherwise evaluate each unit alone and hold every one of them). Core shares retaliation
    /// only among melee fights in the same movement stage, so candidates are grouped by exact
    /// arrival round and each round's surviving group is re-evaluated until stable.
    fn operation_group_melee_strike(&mut self, active: &[&UnitView], pos: Hex) {
        let mut by_round: std::collections::BTreeMap<
            usize,
            Vec<(&UnitView, legatum_core::BattleForecast)>,
        > = std::collections::BTreeMap::new();
        let mut used_intermediate: std::collections::BTreeMap<
            usize,
            std::collections::BTreeSet<Hex>,
        > = std::collections::BTreeMap::new();
        for u in self.free(active) {
            if !crate::composition::charges(u.kind)
                || u.hp < self.march_min_hp()
                || u.pos.distance(pos) > 2
            {
                continue;
            }
            let Some(path) = self.known_path_this_turn(u, pos) else {
                continue;
            };
            let round = path.len();
            if round == 0 {
                continue;
            }
            // Two multi-step units sharing an intermediate tile serialize across rounds.
            if round > 1 {
                let intermediate = &path[..round - 1];
                let used = used_intermediate.entry(round).or_default();
                if intermediate.iter().any(|h| used.contains(h)) {
                    continue;
                }
                let Some(f) = self.melee_forecast(u, pos) else {
                    continue;
                };
                used.extend(intermediate.iter().copied());
                by_round.entry(round).or_default().push((u, f));
            } else if let Some(f) = self.melee_forecast(u, pos) {
                by_round.entry(round).or_default().push((u, f));
            }
        }
        let max_loss = crate::search::Stance::max_loss(
            self.campaigns.plan.stance,
            40 + self.knobs.aggression / 3,
        );
        let mut to_commit: Vec<UnitId> = Vec::new();
        for (round, mut group) in by_round {
            let already_queued = self
                .orders
                .iter()
                .filter(|order| match order {
                    Order::MoveUnitPath { to, path, .. } if *to == pos => path.len() == round,
                    Order::MoveUnit { unit, to } if *to == pos => self
                        .view()
                        .units
                        .iter()
                        .find(|u| u.id == *unit)
                        .is_some_and(|u| {
                            if u.pos.distance(pos) == 1 {
                                round == 1
                            } else {
                                self.known_path_this_turn(u, pos)
                                    .is_some_and(|p| p.len() == round)
                            }
                        }),
                    _ => false,
                })
                .count();
            loop {
                if group.is_empty() || already_queued + group.len() < 2 {
                    group.clear();
                    break;
                }
                let total_attackers = already_queued + group.len();
                let before = group.len();
                group.retain(|(_, f)| {
                    if f.win_chance >= 50 {
                        return true;
                    }
                    let split = Self::split_counterattack_forecast(f.clone(), total_attackers);
                    split.loss_chance as i32 <= max_loss
                });
                if group.len() == before {
                    break;
                }
            }
            for (u, _) in group {
                to_commit.push(u.id);
            }
        }
        for unit in to_commit {
            self.unit_order(unit, Order::MoveUnit { unit, to: pos });
        }
    }

    /// Fire or position ranged units (and dual-attack units like Keshigs against a walled
    /// city) onto survivable firing tiles in `ring(1..=u.range)` to wear down `city`.
    fn operation_ranged_siege(&mut self, active: &[&UnitView], city: &CityView) {
        let pos = city.pos;
        let reach = self.decisions.siege_reach.max(8);
        let av = self.attack_view().into_owned();
        let mut shooters: Vec<&UnitView> = self
            .free(active)
            .into_iter()
            .filter(|u| {
                u.ranged > 0
                    && u.range > 0
                    && (crate::composition::shooter_only(u.kind, u.ranged)
                        || (city.walls && crate::composition::dual(u.kind, u.ranged)))
            })
            .collect();
        shooters.sort_by_key(|u| (u.pos.distance(pos), u.id));
        for u in shooters {
            let d = u.pos.distance(pos);
            if d >= 1
                && d <= u.range
                && u.hp >= self.decisions.recover_hp
                && self.ranged_unit_clear(u, u.pos, pos)
                && forecast_attack_mode_quiet(&av, u.id, pos, AttackMode::Ranged).is_some()
            {
                self.mil_dest.insert(u.pos);
                self.unit_order(
                    u.id,
                    Order::RangedAttack {
                        unit: u.id,
                        target: pos,
                    },
                );
                continue;
            }
            if u.hp < self.march_min_hp() || d > reach {
                continue;
            }
            let spot = (1..=u.range)
                .rev()
                .flat_map(|r| pos.ring(r))
                .filter(|h| {
                    self.free_tile_for(u, *h)
                        && (*h == u.pos || self.ctx.reachable(u.pos, *h))
                        && self.ranged_unit_clear(u, *h, pos)
                        && u.hp - self.city_damage_now(u) - self.max_city_damage_at(u, *h)
                            >= self.decisions.recover_hp
                })
                .min_by_key(|h| {
                    let terrain = self.view().tile(*h).and_then(|t| t.terrain);
                    (
                        u.range - h.distance(pos),
                        self.enemy_exposure_key(*h),
                        self.city_damage_at(u, *h),
                        std::cmp::Reverse(terrain == Some(Terrain::Hills)),
                        std::cmp::Reverse(terrain == Some(Terrain::Forest)),
                        h.distance(u.pos),
                        *h,
                    )
                });
            if let Some(to) = spot {
                self.go_to(u, to);
            }
        }
    }

    /// Engage a hostile field unit blocking the siege ring or approach corridor (never the
    /// city tile itself, and never pulling the unit away from `pos`).
    fn operation_clear_blocker(&mut self, u: &UnitView, pos: Hex, against: TeamId) -> bool {
        let v = self.view();
        let u_dist = u.pos.distance(pos);
        if u.ranged > 0 && u.range > 0 {
            let av = self.attack_view().into_owned();
            let shot = self
                .ctx
                .enemy_units
                .iter()
                .copied()
                .filter(|e| {
                    e.military
                        && e.pos != pos
                        && (v.team_of(e.owner) == against || v.at_war(v.me, e.owner))
                        && u.pos.distance(e.pos) <= u.range
                        && e.pos.distance(pos) <= u_dist + 2
                        && self.ranged_unit_clear(u, u.pos, e.pos)
                })
                .filter_map(|e| {
                    let f = forecast_attack_mode_quiet(&av, u.id, e.pos, AttackMode::Ranged)?;
                    let kills = f.expected_damage_to_defender >= e.hp;
                    Some((std::cmp::Reverse(kills), e.pos.distance(pos), e.hp, e.pos))
                })
                .min();
            if let Some((_, _, _, target)) = shot {
                self.mil_dest.insert(u.pos);
                self.unit_order(u.id, Order::RangedAttack { unit: u.id, target });
                return true;
            }
        }
        if crate::composition::charges(u.kind) {
            let charge = self
                .ctx
                .enemy_units
                .iter()
                .copied()
                .filter(|e| {
                    e.military
                        && e.pos != pos
                        && (v.team_of(e.owner) == against || v.at_war(v.me, e.owner))
                        && e.pos.distance(pos) <= u_dist
                        && self.reaches_this_turn(u, e.pos)
                        && !self.too_risky(u, e.pos)
                })
                .filter_map(|e| {
                    let f = self.melee_forecast(u, e.pos)?;
                    let kills = f.expected_damage_to_defender >= e.hp || f.win_chance >= 60;
                    kills.then_some((e.pos.distance(pos), e.hp, e.pos))
                })
                .min();
            if let Some((_, _, target)) = charge {
                self.unit_order(
                    u.id,
                    Order::MoveUnit {
                        unit: u.id,
                        to: target,
                    },
                );
                return true;
            }
        }
        false
    }

    /// A survivable assault-closing tile on ring 1 (else ring 2 when outside ring 2) for a
    /// melee unit in a viable Strike operation. `campaign_staging_spot(u, pos, 1)` requires
    /// `exposure_at == 0`, which is always false around a living city.
    fn operation_close_spot(&self, u: &UnitView, pos: Hex) -> Option<Hex> {
        if u.hp < self.march_min_hp() {
            return None;
        }
        let best_on = |radius: i32| {
            pos.ring(radius)
                .into_iter()
                .filter(|h| self.free_tile_for(u, *h) && self.reaches_this_turn(u, *h))
                .filter(|h| {
                    u.hp - self.city_damage_now(u) - self.max_city_damage_at(u, *h)
                        >= self.decisions.recover_hp
                })
                .min_by_key(|h| {
                    let terrain = self.view().tile(*h).and_then(|t| t.terrain);
                    (
                        self.enemy_exposure_key(*h),
                        self.city_damage_at(u, *h),
                        std::cmp::Reverse(matches!(
                            terrain,
                            Some(Terrain::Hills | Terrain::Forest)
                        )),
                        h.distance(u.pos),
                        *h,
                    )
                })
        };
        if u.pos.distance(pos) <= 2 {
            best_on(1)
        } else {
            best_on(1).or_else(|| best_on(2))
        }
    }

    /// Close on the target without drifting backward around field threats: during `Assemble`
    /// take a safe staging route that strictly closes distance (holding if none exists); during
    /// `Strike`/`Storm` march directly onto the nearest open ring-3/4 tile when safe routing
    /// would stall or detour away from `pos`.
    fn operation_approach(&mut self, u: &UnitView, pos: Hex, pressing: bool) {
        let cur_d = u.pos.distance(pos);
        let direct = |radius: i32| {
            pos.ring(radius)
                .into_iter()
                .filter(|h| {
                    h.distance(pos) < cur_d
                        && self.ctx.move_cost(*h).is_some()
                        && self.free_tile_for(u, *h)
                })
                .min_by_key(|h| (h.distance(u.pos), self.enemy_exposure_key(*h), *h))
        };
        let safe = self
            .campaign_staging_spot(u, pos, 3)
            .or_else(|| self.campaign_staging_spot(u, pos, 4))
            .or_else(|| self.campaign_approach(u, pos))
            .filter(|to| {
                to.distance(pos) < cur_d
                    && (!pressing
                        || to.distance(pos) <= ARRIVED
                        || to.distance(u.pos) >= u.max_moves.min(cur_d - ARRIVED))
            });
        let step = safe.or_else(|| pressing.then(|| direct(3).or_else(|| direct(4))).flatten());
        match step {
            Some(to) => self.go_to(u, to),
            None => self.hold_or_upgrade_for_operation(u),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    use legatum_core::{AiDifficulty, Faction, PlayerView};

    /// Sparta at Peace with a legal declaration on the enemy, whose city is 15 tiles off, and
    /// three Spearmen near home.
    fn sparta_view() -> PlayerView {
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Sparta)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, off(18, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(5, 6))
            .unit(3, ME, UnitKind::Spearman, off(5, 7))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        v.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against,
                breach: false,
            },
            effective_turn: v.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
        v
    }

    fn planner(v: &PlayerView, operations: i32, op: Operation) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = operations;
        // Bit 2 of `runaway_coalition` also honours operations; test the gene alone.
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p
    }

    fn strike(v: &PlayerView) -> Operation {
        Operation::new(
            OperationKind::Strike {
                against: v.team_of(ENEMY),
                target: CityId(2),
                buy: false,
            },
            v.turn,
            30,
            20,
        )
    }

    #[test]
    fn a_strike_the_plan_layer_does_not_offer_takes_and_marches_its_roster() {
        let v = sparta_view();
        let mut p = planner(&v, 1, strike(&v));
        assert!(matches!(
            p.routed_plan().map(|plan| &plan.kind),
            Some(PlanKind::Campaign { target, .. }) if *target == CityId(2)
        ));
        let op = p.campaigns.operation.clone().unwrap();
        assert!(op.log.took);
        assert_eq!(op.roster, vec![UnitId(1), UnitId(2), UnitId(3)]);
        p.plan_military();
        let target = off(18, 5);
        for u in p.ctx.own_units.clone() {
            let to = p.orders.iter().find_map(|o| match o {
                Order::MoveUnit { unit, to } if *unit == u.id => Some(*to),
                _ => None,
            });
            let to = to.unwrap_or_else(|| panic!("unit {:?} not marched", u.id));
            assert!(to.distance(target) < u.pos.distance(target));
        }
        // Still assembling: no declaration yet.
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. }))
        );
        assert_eq!(
            p.campaigns.operation.as_ref().unwrap().phase,
            Phase::Assemble
        );
    }

    #[test]
    fn without_the_gene_an_operation_is_ignored() {
        let v = sparta_view();
        let p = planner(&v, 0, strike(&v));
        assert!(!matches!(
            p.routed_plan().map(|plan| &plan.kind),
            Some(PlanKind::Campaign { .. })
        ));
        assert!(!p.campaigns.operation.unwrap().log.took);
    }

    #[test]
    fn a_pinned_economy_outranks_spartas_campaign_rule() {
        let v = sparta_view();
        let pin = |v: &PlayerView, operations| {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
            p.difficulty = AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.sparta_force_campaign = 1;
            p.decisions.sparta_valued_expedition = 0;
            p.decisions.operations = operations;
            p.decisions.runaway_coalition = 0;
            p.campaigns.operation = Some(Operation::new(
                OperationKind::Pin {
                    plan: PlanKind::Economy,
                },
                v.turn,
                30,
                12,
            ));
            p.choose_plan();
            p.note_operation_took();
            p.routed_plan().map(|plan| plan.kind.clone())
        };
        assert!(matches!(pin(&v, 0), Some(PlanKind::Campaign { .. })));
        assert_eq!(pin(&v, 1), Some(PlanKind::Economy));
    }

    #[test]
    fn a_home_city_under_attack_takes_the_roster_units_near_it() {
        let mut v = sparta_view();
        let raider = ViewBuilder::new(40, 20)
            .unit(9, ENEMY, UnitKind::Spearman, off(4, 5))
            .build()
            .units
            .into_iter()
            .find(|u| u.id == UnitId(9))
            .unwrap();
        v.units.push(raider);
        // At War: a foreign unit at Peace is no attack.
        let against = v.team_of(ENEMY);
        for r in &mut v.diplomacy.relations {
            if r.between(v.team, against) {
                r.state = RelationState::War;
            }
        }
        let mut p = planner(&v, 1, strike(&v));
        p.plan_military();
        assert!(
            p.active_operation_protected_units().is_empty(),
            "all roster units released to defend the attacked home city must drop active-op protection"
        );
        let op = p.campaigns.operation.unwrap();
        assert_eq!(op.log.overrides, op.roster.len() as u32);
        assert_eq!(op.log.override_events, vec![(v.turn, CityId(1))]);
    }
    fn capture_view() -> PlayerView {
        let mut v = sparta_view();
        v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap().pos = off(17, 5);
        v.cities.iter_mut().find(|c| c.id == CityId(2)).unwrap().hp = 0;
        for relation in &mut v.diplomacy.relations {
            relation.state = RelationState::War;
        }
        v
    }

    fn capture_orders(v: &PlayerView) -> Vec<Order> {
        let mut p = planner(v, 1, strike(v));
        p.execute_operation();
        assert_eq!(
            p.campaigns.operation.as_ref().unwrap().phase,
            Phase::Assemble
        );
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. }))
        );
        p.orders
    }

    #[test]
    fn assembly_trace_counts_stages_without_changing_orders() {
        let v = capture_view();
        let untraced = capture_orders(&v);
        assert_eq!(
            crate::assembly_trace::take().stages,
            [0; 8],
            "off by default"
        );
        crate::assembly_trace::enable();
        let traced = capture_orders(&v);
        assert_eq!(untraced, traced);
        let funnel = crate::assembly_trace::take();
        assert_eq!(funnel.stages, [0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(funnel.zero_hp.len(), 1);
        let stage = |v: &PlayerView| {
            capture_orders(v);
            let stages = crate::assembly_trace::take().stages;
            assert_eq!(stages.iter().sum::<u64>(), 1);
            stages.iter().position(|n| *n == 1).unwrap()
        };
        let mut healthy = v.clone();
        healthy
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .hp = 1;
        assert_eq!(stage(&healthy), 3);
        let mut unseen = v.clone();
        unseen
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .visible = false;
        assert_eq!(stage(&unseen), 2);
        let mut occupied = v.clone();
        let defender = ViewBuilder::new(40, 20)
            .unit(99, ENEMY, UnitKind::Spearman, off(18, 5))
            .build()
            .units
            .remove(0);
        occupied.units.push(defender);
        assert_eq!(stage(&occupied), 4);
        let mut distant = v.clone();
        distant
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(1))
            .unwrap()
            .pos = off(10, 5);
        assert_eq!(stage(&distant), 5);
        let mut peace = v.clone();
        for relation in &mut peace.diplomacy.relations {
            relation.state = RelationState::Peace;
        }
        assert_eq!(stage(&peace), 1);
    }

    #[test]
    fn assembled_strike_closes_from_ring_three_and_commits_attacks() {
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Athens)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, off(18, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(15, 5))
            .unit(2, ME, UnitKind::Spearman, off(15, 6))
            .unit(3, ME, UnitKind::Spearman, off(15, 4))
            .unit(4, ME, UnitKind::Spearman, off(16, 7))
            // Distant roster units (Athens T112-127 pattern: 4 arrived, others far away).
            .unit(5, ME, UnitKind::Spearman, off(4, 5))
            .unit(6, ME, UnitKind::Spearman, off(4, 6))
            .unit(7, ME, UnitKind::Spearman, off(4, 7))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .walls = true;

        let target = off(18, 5);
        let op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(2),
                buy: false,
            },
            v.turn,
            15,
            20,
        );
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 1);
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        // 15-turn op caps assembly deadline to at most 7 turns.
        assert!(p.campaigns.operation.as_ref().unwrap().assemble_by <= v.turn + 7);
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();

        let op = p.campaigns.operation.as_ref().unwrap();
        assert_eq!(
            op.phase,
            Phase::Strike,
            "4 assembled viable units should launch Strike despite distant roster units"
        );
        let closed = [UnitId(1), UnitId(2), UnitId(3), UnitId(4)]
            .into_iter()
            .filter(|id| {
                let from = v.units.iter().find(|u| u.id == *id).unwrap().pos;
                p.orders.iter().any(|o| {
                    matches!(o, Order::MoveUnit { unit, to } if *unit == *id && to.distance(target) < from.distance(target))
                })
            })
            .count();
        assert!(
            closed >= 2,
            "melee units staged on ring 3 must close toward the target instead of freezing, got {closed} closing orders: {:?}",
            p.orders
        );

        // Next turn: once adjacent on ring 1, the assembled group commits attacks on the city.
        let mut v2 = v.clone();
        for (id, pos) in [
            (UnitId(1), off(17, 5)),
            (UnitId(2), off(17, 6)),
            (UnitId(3), off(17, 4)),
            (UnitId(4), off(18, 6)),
        ] {
            v2.units.iter_mut().find(|u| u.id == id).unwrap().pos = pos;
        }
        let mut op2 = p.campaigns.operation.clone().unwrap();
        op2.phase = Phase::Strike;
        let mut p2 = Planner::new(&v2, Knobs::for_faction(Faction::Athens), Faction::Athens, 1);
        p2.difficulty = AiDifficulty::Normal;
        p2.plan_routing = true;
        p2.decisions.operations = 1;
        p2.decisions.runaway_coalition = 0;
        p2.campaigns.operation = Some(op2);
        p2.review_operation();
        p2.update_roster();
        p2.execute_operation();

        let op2 = p2.campaigns.operation.as_ref().unwrap();
        assert!(
            op2.log.attacks >= 2,
            "assembled melee units adjacent to target should commit attacks, got {} (orders: {:?})",
            op2.log.attacks,
            p2.orders
        );
    }

    #[test]
    fn fogged_target_buys_sighting_from_ring_three() {
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Athens)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, off(18, 5), 3)
            .unit(1, ME, UnitKind::Spearman, off(15, 5))
            .unit(2, ME, UnitKind::Spearman, off(15, 6))
            .unit(3, ME, UnitKind::Spearman, off(15, 4))
            .unit(4, ME, UnitKind::Spearman, off(16, 7))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let target = off(18, 5);
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .visible = false;
        let idx = v.index(target).unwrap();
        v.tiles[idx].visible = false;

        let mut op = strike(&v);
        op.phase = Phase::Strike;
        let mut p = planner(&v, 1, op);
        p.execute_operation();

        let stepped_into_sight = p.orders.iter().any(
            |o| matches!(o, Order::MoveUnit { to, .. } if to.distance(target) == data::UNIT_SIGHT),
        );
        assert!(
            stepped_into_sight,
            "a viable Strike force on ring 3 must step one unit onto ring 2 to reveal a fogged target: {:?}",
            p.orders
        );
    }

    #[test]
    fn outmatched_lone_unit_does_not_suicide_into_walled_garrison() {
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Athens)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, off(18, 5), 5)
            .unit(1, ME, UnitKind::Spearman, off(15, 5))
            .unit(9, ENEMY, UnitKind::Knight, off(18, 5))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .walls = true;

        let target = off(18, 5);
        let mut op = strike(&v);
        op.phase = Phase::Strike;
        let mut p = planner(&v, 1, op);
        p.execute_operation();

        assert_eq!(p.campaigns.operation.as_ref().unwrap().log.attacks, 0);
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit { unit, to } if *unit == UnitId(1) && to.distance(target) < 3
            )),
            "a lone outmatched Spearman must not advance into city fire against a walled Knight garrison: {:?}",
            p.orders
        );

        // Even if already adjacent, a lone Spearman must not suicide into a walled Knight garrison.
        v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap().pos = off(17, 5);
        let mut op2 = strike(&v);
        op2.phase = Phase::Strike;
        let mut p2 = planner(&v, 1, op2);
        p2.execute_operation();
        assert_eq!(p2.campaigns.operation.as_ref().unwrap().log.attacks, 0);
    }

    #[test]
    fn mixed_group_melee_strike_recomputes_risk_for_actual_participants() {
        let target = off(18, 5);
        let make_view = |pair_hp: i32, weak_hp: i32| {
            let mut v = ViewBuilder::new(40, 20)
                .faction(Faction::Athens)
                .city(1, ME, off(3, 5), 3)
                .city(2, ENEMY, target, 5)
                .unit(1, ME, UnitKind::Pikeman, off(17, 5))
                .unit(2, ME, UnitKind::Pikeman, off(18, 6))
                .unit(3, ME, UnitKind::Spearman, off(18, 4))
                .unit(9, ENEMY, UnitKind::Knight, target)
                .build();
            v.diplomacy.legacy = false;
            let against = v.team_of(ENEMY);
            v.diplomacy.relations.push(Relation {
                a: v.team,
                b: against,
                state: RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: vec![],
            });
            v.cities
                .iter_mut()
                .find(|c| c.id == CityId(2))
                .unwrap()
                .walls = true;
            for (id, hp) in [
                (UnitId(1), pair_hp),
                (UnitId(2), pair_hp),
                (UnitId(3), weak_hp),
            ] {
                v.units.iter_mut().find(|u| u.id == id).unwrap().hp = hp;
            }
            v
        };

        // Pick HP values directly from exact forecasts so the test proves the boundary:
        // U3 (weak Spearman) is unsafe even with 3 shares, while U1 & U2 (Pikemen) are safe
        // with 3 shares but unsafe with 2 shares.
        let probe_view = make_view(100, 100);
        let mut probe_op = strike(&probe_view);
        probe_op.phase = Phase::Strike;
        let probe = planner(&probe_view, 1, probe_op);
        let min_hp = probe.march_min_hp();
        let max_loss = crate::search::Stance::max_loss(
            probe.campaigns.plan.stance,
            40 + probe.knobs.aggression / 3,
        );

        let unit_safe_at = |pair_hp: i32, weak_hp: i32, id: UnitId, count: usize| {
            let v = make_view(pair_hp, weak_hp);
            let mut op = strike(&v);
            op.phase = Phase::Strike;
            let p = planner(&v, 1, op);
            let u = v.units.iter().find(|u| u.id == id).unwrap();
            p.melee_forecast(u, target).is_some_and(|f| {
                f.win_chance >= 50
                    || Planner::split_counterattack_forecast(f, count).loss_chance as i32
                        <= max_loss
            })
        };
        let weak_hp = (min_hp..=100)
            .find(|&hp| !unit_safe_at(100, hp, UnitId(3), 3))
            .expect("weak Spearman HP unsafe even at 3 counterattack shares");
        let borderline_pair_hp = (min_hp..=100)
            .find(|&hp| {
                unit_safe_at(hp, weak_hp, UnitId(1), 3)
                    && !unit_safe_at(hp, weak_hp, UnitId(1), 2)
                    && unit_safe_at(hp, weak_hp, UnitId(2), 3)
                    && !unit_safe_at(hp, weak_hp, UnitId(2), 2)
            })
            .expect("Pikeman HP safe at 3 shares but unsafe at 2 shares");
        let safe_pair_hp = (min_hp..=100)
            .find(|&hp| {
                unit_safe_at(hp, weak_hp, UnitId(1), 2) && unit_safe_at(hp, weak_hp, UnitId(2), 2)
            })
            .expect("Pikeman HP safe at 2 shares");

        // Case 1: U3 drops out, leaving only U1 & U2. Re-evaluating at 2 shares must reject them
        // instead of approving them using the stale 3-attacker share count.
        let v_reject = make_view(borderline_pair_hp, weak_hp);
        let mut op_reject = strike(&v_reject);
        op_reject.phase = Phase::Strike;
        let mut p_reject = planner(&v_reject, 1, op_reject);
        let active_reject: Vec<&UnitView> =
            v_reject.units.iter().filter(|u| u.owner == ME).collect();
        p_reject.operation_group_melee_strike(&active_reject, target);
        let attackers_reject: Vec<UnitId> = p_reject
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } if *to == target => Some(*unit),
                _ => None,
            })
            .collect();
        assert!(
            attackers_reject.is_empty(),
            "dropping unsafe U3 must re-evaluate U1 & U2 at 2 shares and reject the group, got {:?}",
            attackers_reject
        );

        // Case 2: U1 & U2 remain safe at 2 shares after U3 is dropped, so ONLY U1 & U2 commit.
        let v_commit = make_view(safe_pair_hp, weak_hp);
        let mut op_commit = strike(&v_commit);
        op_commit.phase = Phase::Strike;
        let mut p_commit = planner(&v_commit, 1, op_commit);
        let active_commit: Vec<&UnitView> =
            v_commit.units.iter().filter(|u| u.owner == ME).collect();
        p_commit.operation_group_melee_strike(&active_commit, target);
        let mut attackers_commit: Vec<UnitId> = p_commit
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } if *to == target => Some(*unit),
                _ => None,
            })
            .collect();
        attackers_commit.sort_by_key(|id| id.0);
        assert_eq!(
            attackers_commit,
            vec![UnitId(1), UnitId(2)],
            "only the surviving safe participants (U1, U2) should be ordered to attack, excluding U3"
        );
    }

    #[test]
    fn mixed_distance_melee_strike_does_not_share_retaliation_across_rounds() {
        let target = off(18, 5);
        let adj_a = off(17, 5);
        let dist2 = off(17, 4);
        assert_eq!(adj_a.distance(target), 1);
        assert_eq!(dist2.distance(target), 2);

        let build_state = |hp: i32, extra_adj: bool| {
            let mut b = ViewBuilder::new(40, 20)
                .faction(Faction::Athens)
                .city(1, ME, off(3, 5), 3)
                .city(2, ENEMY, target, 5)
                .unit(1, ME, UnitKind::Pikeman, adj_a)
                .unit(2, ME, UnitKind::Pikeman, dist2)
                .unit(9, ENEMY, UnitKind::Knight, target);
            if extra_adj {
                let adj_b = off(18, 6);
                assert_eq!(adj_b.distance(target), 1);
                b = b.unit(3, ME, UnitKind::Pikeman, adj_b);
            }
            let mut v = b.build();
            v.diplomacy.legacy = false;
            let against = v.team_of(ENEMY);
            v.diplomacy.relations.push(Relation {
                a: v.team,
                b: against,
                state: RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: vec![],
            });
            v.cities
                .iter_mut()
                .find(|c| c.id == CityId(2))
                .unwrap()
                .walls = true;
            for u in &mut v.units {
                if u.owner == ME {
                    u.hp = hp;
                }
            }
            let prior = crate::search::prior_map(&v, 618);
            crate::search::determinize(&v, &prior, 618)
        };

        // Find a Pikeman HP that passes at 2 shared counterattack shares but fails solo (1 share).
        let probe_state = build_state(100, false);
        let probe_view = legatum_core::player_view(&probe_state, ME);
        let mut probe_op = strike(&probe_view);
        probe_op.phase = Phase::Strike;
        let probe = planner(&probe_view, 1, probe_op);
        let min_hp = probe.march_min_hp();
        let max_loss = crate::search::Stance::max_loss(
            probe.campaigns.plan.stance,
            40 + probe.knobs.aggression / 3,
        );
        let borderline_hp = (min_hp..=100)
            .find(|&hp| {
                let state = build_state(hp, false);
                let view = legatum_core::player_view(&state, ME);
                let mut op = strike(&view);
                op.phase = Phase::Strike;
                let p = planner(&view, 1, op);
                let u1 = view.units.iter().find(|u| u.id == UnitId(1)).unwrap();
                p.melee_forecast(u1, target).is_some_and(|f| {
                    f.win_chance < 50
                        && Planner::split_counterattack_forecast(f.clone(), 1).loss_chance as i32
                            > max_loss
                        && Planner::split_counterattack_forecast(f, 2).loss_chance as i32
                            <= max_loss
                })
            })
            .expect("Pikeman HP safe at 2 shares but unsafe solo");

        // 1. Prove in the real engine that dist==1 (round 1) and dist==2 (round 2) on open ground
        // do NOT share retaliation: U1 takes the full unsplit round-1 counterattack while U2 takes 0.
        let mixed_state = build_state(borderline_hp, false);
        let forced = vec![
            Order::MoveUnit {
                unit: UnitId(1),
                to: target,
            },
            Order::MoveUnit {
                unit: UnitId(2),
                to: target,
            },
        ];
        assert!(legatum_core::rules::validate_orders(&mixed_state, ME, &forced).is_empty());
        let (_, events) = legatum_core::resolve_turn(
            &mixed_state,
            &std::collections::BTreeMap::from([(ME, forced)]),
        );
        let u1_retal = events.iter().find_map(|e| match e {
            legatum_core::Event::Battle {
                attacker: legatum_core::events::Attacker::Unit(u),
                damage_to_attacker,
                ..
            } if *u == UnitId(1) => Some(*damage_to_attacker),
            _ => None,
        });
        let u2_retal = events.iter().find_map(|e| match e {
            legatum_core::Event::Battle {
                attacker: legatum_core::events::Attacker::Unit(u),
                damage_to_attacker,
                ..
            } if *u == UnitId(2) => Some(*damage_to_attacker),
            _ => None,
        });
        assert!(
            u1_retal.is_some_and(|d| d > 0) && u2_retal == Some(0),
            "engine must resolve dist==1 alone in round 1 (full counterattack) and dist==2 in round 2 (0 counterattack); got u1={u1_retal:?}, u2={u2_retal:?}"
        );

        // 2. With only U1 (round 1) and U2 (round 2), neither round has 2 attackers, so
        // operation_group_melee_strike must NOT dilute U1's risk with U2.
        let mixed_view = legatum_core::player_view(&mixed_state, ME);
        let mut op = strike(&mixed_view);
        op.phase = Phase::Strike;
        let mut p = planner(&mixed_view, 1, op);
        let active: Vec<&UnitView> = mixed_view.units.iter().filter(|u| u.owner == ME).collect();
        p.operation_group_melee_strike(&active, target);
        let committed: Vec<UnitId> = p
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } if *to == target => Some(*unit),
                _ => None,
            })
            .collect();
        assert!(
            committed.is_empty(),
            "dist==1 and dist==2 attackers arrive in different rounds and must not share retaliation: {:?}",
            committed
        );

        // 3. Adding a second adjacent unit U3 (round 1) forms a valid 2-unit round-1 group;
        // only U1 & U3 commit (excluding dist==2 U2) and both share round-1 retaliation in engine.
        let paired_state = build_state(borderline_hp, true);
        let paired_view = legatum_core::player_view(&paired_state, ME);
        let mut op2 = strike(&paired_view);
        op2.phase = Phase::Strike;
        let mut p2 = planner(&paired_view, 1, op2);
        let active2: Vec<&UnitView> = paired_view.units.iter().filter(|u| u.owner == ME).collect();
        p2.operation_group_melee_strike(&active2, target);
        let mut committed2: Vec<UnitId> = p2
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::MoveUnit { unit, to } if *to == target => Some(*unit),
                _ => None,
            })
            .collect();
        committed2.sort_by_key(|id| id.0);
        assert_eq!(
            committed2,
            vec![UnitId(1), UnitId(3)],
            "only same-round adjacent attackers (U1, U3) should commit, excluding dist==2 U2"
        );
        let (_, events2) = legatum_core::resolve_turn(
            &paired_state,
            &std::collections::BTreeMap::from([(ME, p2.orders)]),
        );
        let pair_retal: Vec<i32> = [UnitId(1), UnitId(3)]
            .into_iter()
            .filter_map(|id| {
                events2.iter().find_map(|e| match e {
                    legatum_core::Event::Battle {
                        attacker: legatum_core::events::Attacker::Unit(u),
                        damage_to_attacker,
                        ..
                    } if *u == id => Some(*damage_to_attacker),
                    _ => None,
                })
            })
            .collect();
        assert_eq!(pair_retal.len(), 2, "both round-1 attackers must fight");
        assert!(
            pair_retal.iter().all(|&d| d > 0 && d < u1_retal.unwrap()),
            "same-round attackers must split retaliation below solo damage {}: {:?}",
            u1_retal.unwrap(),
            pair_retal
        );
    }

    #[test]
    fn obstructed_ring_two_sighting_moves_to_clear_los_tile() {
        let target = off(18, 5);
        let blocked_ring2 = off(16, 5);
        let blocker = off(17, 5);
        assert_eq!(blocked_ring2.distance(target), data::UNIT_SIGHT);
        assert_eq!(blocker.distance(target), 1);
        assert_eq!(blocked_ring2.distance(blocker), 1);

        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Athens)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, target, 3)
            // Forest between U1 (on ring 2) and target blocks U1's line of sight.
            .terrain(blocker, Terrain::Forest)
            .unit(1, ME, UnitKind::Spearman, blocked_ring2)
            .unit(2, ME, UnitKind::Spearman, off(15, 5))
            .unit(3, ME, UnitKind::Spearman, off(15, 6))
            .unit(4, ME, UnitKind::Spearman, off(15, 4))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });

        // Determinize into a real engine state so visibility is computed from actual terrain LOS.
        let prior = crate::search::prior_map(&v, 619);
        let state = crate::search::determinize(&v, &prior, 619);
        let view = legatum_core::player_view(&state, ME);
        assert!(
            !view.tile(target).unwrap().visible,
            "target must start fogged behind the intervening forest from U1 at {:?}",
            blocked_ring2
        );

        let mut op = strike(&view);
        op.phase = Phase::Strike;
        let mut p = planner(&view, 1, op);
        p.execute_operation();

        let sighting_move = p.orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } if to.distance(target) == data::UNIT_SIGHT => {
                Some((*unit, *to))
            }
            _ => None,
        });
        let (unit, to) = sighting_move.expect("must issue a ring-2 sighting move");
        let start = view.units.iter().find(|u| u.id == unit).unwrap().pos;
        assert_ne!(
            to, start,
            "sighting must reject the stationary obstructed tile {:?} instead of stalling",
            start
        );
        assert!(
            legatum_core::los::visible(to, target, |h| view.tile(h).and_then(|t| t.terrain)),
            "chosen ring-2 sighting tile {:?} must have clear known-terrain LOS to {:?}",
            to,
            target
        );

        // Resolving the move in the engine must actually reveal the target city.
        assert!(legatum_core::rules::validate_orders(&state, ME, &p.orders).is_empty());
        let (next, _) =
            legatum_core::resolve_turn(&state, &std::collections::BTreeMap::from([(ME, p.orders)]));
        let next_view = legatum_core::player_view(&next, ME);
        assert!(
            next_view.tile(target).unwrap().visible,
            "chosen ring-2 sighting tile {:?} must reveal {:?} after engine resolution",
            to,
            target
        );
    }

    #[test]
    fn strike_keshigs_bow_siege_walled_target_instead_of_skipping() {
        let target = off(18, 5);
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Mongols)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, target, 4)
            .unit(1, ME, data::KESHIG_KIND, off(16, 5))
            .unit(2, ME, data::KESHIG_KIND, off(17, 6))
            .unit(3, ME, data::KESHIG_KIND, off(17, 4))
            .unit(9, ENEMY, UnitKind::Phalangite, target)
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .walls = true;

        let mut op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(2),
                buy: false,
            },
            v.turn,
            20,
            20,
        );
        op.phase = Phase::Strike;
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();

        let ranged_hits = p
            .orders
            .iter()
            .filter(|o| matches!(o, Order::RangedAttack { target: t, .. } if *t == target))
            .count();
        assert!(
            ranged_hits >= 2,
            "Keshigs on ring 2 must bow-siege walled target instead of skipping; orders={:?}",
            p.orders
        );
    }

    #[test]
    fn strike_ring_two_melee_closes_to_ring_one_when_solo_too_risky() {
        let target = off(18, 5);
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Germany)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, target, 4)
            // One Pikeman on ring 1 (round 1), one on ring 2 (round 2): neither round has 2
            // attackers yet, so the ring-2 Pikeman must close to ring 1 instead of skipping.
            .unit(1, ME, UnitKind::Pikeman, off(17, 5))
            .unit(2, ME, UnitKind::Pikeman, off(16, 5))
            .unit(3, ME, UnitKind::Pikeman, off(15, 5))
            .unit(4, ME, UnitKind::Pikeman, off(15, 6))
            .unit(9, ENEMY, UnitKind::Knight, target)
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        v.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .walls = true;

        let mut op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(2),
                buy: false,
            },
            v.turn,
            20,
            20,
        );
        op.phase = Phase::Strike;
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();

        let u2_closed_to_ring1 = p.orders.iter().any(|o| {
            matches!(o, Order::MoveUnit { unit, to } if *unit == UnitId(2) && to.distance(target) == 1)
        });
        assert!(
            u2_closed_to_ring1,
            "ring-2 Pikeman that fails solo too_risky must close to ring 1 instead of deadlocking; orders={:?}",
            p.orders
        );
    }

    #[test]
    fn strike_approach_does_not_drift_backward_around_field_blocker() {
        let target = off(18, 5);
        let start = off(12, 5);
        assert_eq!(start.distance(target), 6);
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Mongols)
            .city(1, ME, off(3, 5), 3)
            .city(2, ENEMY, target, 3)
            .unit(1, ME, UnitKind::Cataphract, start)
            .unit(2, ME, UnitKind::Cataphract, off(16, 5))
            .unit(3, ME, UnitKind::Cataphract, off(16, 6))
            // Enemy field unit standing near the north/front corridor creating exposure.
            .unit(9, ENEMY, UnitKind::Spearman, off(14, 5))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });

        let mut op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(2),
                buy: false,
            },
            v.turn,
            20,
            20,
        );
        op.phase = Phase::Strike;
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();

        let u1_order = p
            .orders
            .iter()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(UnitId(1)))
            .cloned()
            .expect("U1 must receive an order");
        match u1_order {
            Order::MoveUnit { to, .. } => assert!(
                to.distance(target) < start.distance(target),
                "Strike approach must strictly close distance toward target instead of drifting backward: {start:?} -> {to:?}"
            ),
            Order::RangedAttack { target: t, .. } => assert!(
                t.distance(target) <= start.distance(target),
                "clearing a blocker on the corridor is valid"
            ),
            other => panic!("unexpected order for advancing Cataphract: {other:?}"),
        }
    }

    #[test]
    fn strike_barbarian_near_home_city_does_not_release_roster() {
        let mut v = sparta_view();
        let barb = ViewBuilder::new(40, 20)
            .unit(
                9,
                legatum_core::PlayerId::BARBARIAN,
                UnitKind::Spearman,
                off(4, 5),
            )
            .build()
            .units
            .into_iter()
            .find(|u| u.id == UnitId(9))
            .unwrap();
        v.units.push(barb);
        let mut p = planner(&v, 1, strike(&v));
        p.plan_military();
        let op = p.campaigns.operation.unwrap();
        assert_eq!(
            op.log.overrides, 0,
            "ordinary barbarian raids on a healthy city must not pull roster units off a Strike"
        );
    }

    #[test]
    fn strike_barbarian_burn_threat_releases_only_needed_defenders() {
        let mut v = ViewBuilder::new(40, 20)
            .faction(Faction::Russia)
            .city(1, ME, off(3, 5), 3)
            .city(2, ME, off(8, 5), 2) // non-capital city at risk of burn_city
            .city(3, ENEMY, off(22, 5), 3)
            .unit(1, ME, UnitKind::Pikeman, off(10, 5))
            .unit(2, ME, UnitKind::Pikeman, off(10, 6))
            .unit(3, ME, UnitKind::Pikeman, off(10, 4))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let vulnerable = v.cities.iter_mut().find(|c| c.id == CityId(2)).unwrap();
        vulnerable.is_capital = false;
        vulnerable.original_capital = false;
        vulnerable.hp = 0;
        vulnerable.walls = false;
        vulnerable.walls_hp = 0;
        let barb = ViewBuilder::new(40, 20)
            .unit(
                9,
                legatum_core::PlayerId::BARBARIAN,
                UnitKind::Spearman,
                off(7, 5),
            )
            .build()
            .units
            .remove(0);
        v.units.push(barb);

        let mut op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(3),
                buy: false,
            },
            v.turn,
            20,
            20,
        );
        op.phase = Phase::Strike;
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Russia), Faction::Russia, 1);
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op);
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();

        let protected: std::collections::BTreeSet<UnitId> =
            p.active_operation_protected_units().into_iter().collect();
        assert_eq!(
            protected,
            std::collections::BTreeSet::from([UnitId(2), UnitId(3)]),
            "only released defender UnitId(1) should lose active-op protection; Units 2 and 3 must stay protected"
        );
        assert!(
            !p.unit_protected_by_allocation(UnitId(1))
                && p.unit_protected_by_allocation(UnitId(2))
                && p.unit_protected_by_allocation(UnitId(3)),
            "in-turn allocation guard must match the exact released subset"
        );

        let op = p.campaigns.operation.as_ref().unwrap();
        assert_eq!(
            op.log.overrides, 1,
            "an ungarrisoned 0-HP city with an adjacent barbarian melee unit must trigger a home-defense override"
        );
        // Only the 1 nearest Pikeman should be released to save the city; the other 2 remain
        // ordered by the Strike operation.
        let ordered_by_op: Vec<UnitId> = [UnitId(1), UnitId(2), UnitId(3)]
            .into_iter()
            .filter(|id| {
                p.orders
                    .iter()
                    .any(|o| legatum_core::rules::units::order_unit(o) == Some(*id))
            })
            .collect();
        assert_eq!(
            ordered_by_op.len(),
            2,
            "should release only 1 defender for 1 barbarian threat, keeping 2 on Strike; ordered={ordered_by_op:?}"
        );
        assert!(
            !ordered_by_op.contains(&UnitId(1)),
            "nearest Pikeman UnitId(1) must be the released defender; ordered={ordered_by_op:?}"
        );

        // Explicit allocation protections remain independent of home-defense roster releases.
        p.allocation.protected_units.insert(UnitId(1));
        assert!(
            p.unit_protected_by_allocation(UnitId(1)),
            "explicit allocation.protected_units must remain protected even when released by execute_operation"
        );
        let mut merged = p.allocation.protected_units.clone();
        merged.extend(p.active_operation_protected_units());
        assert_eq!(
            merged,
            std::collections::BTreeSet::from([UnitId(1), UnitId(2), UnitId(3)]),
            "merging active-op protection with explicit protection must preserve explicit UnitId(1) alongside units 2 and 3"
        );
    }

    #[test]
    fn strike_released_home_defender_not_credited_to_strike_decision_trace() {
        let build_case = |barb_pos: Hex| {
            let mut v = ViewBuilder::new(40, 20)
                .faction(Faction::Russia)
                .city(1, ME, off(3, 5), 3)
                .city(2, ME, off(8, 5), 2) // non-capital city at risk of burn_city
                .city(3, ENEMY, off(22, 5), 3)
                .unit(1, ME, UnitKind::Pikeman, off(10, 5))
                .unit(2, ME, UnitKind::Pikeman, off(10, 6))
                .unit(3, ME, UnitKind::Pikeman, off(10, 4))
                .build();
            v.diplomacy.legacy = false;
            let against = v.team_of(ENEMY);
            v.diplomacy.relations.push(Relation {
                a: v.team,
                b: against,
                state: RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: vec![],
            });
            let vulnerable = v.cities.iter_mut().find(|c| c.id == CityId(2)).unwrap();
            vulnerable.is_capital = false;
            vulnerable.original_capital = false;
            vulnerable.hp = 0;
            vulnerable.walls = false;
            vulnerable.walls_hp = 0;
            let barb = ViewBuilder::new(40, 20)
                .unit(
                    9,
                    legatum_core::PlayerId::BARBARIAN,
                    UnitKind::Spearman,
                    barb_pos,
                )
                .build()
                .units
                .remove(0);
            v.units.push(barb);
            (v, against)
        };

        // Case 1: barbarian at (7,5); released defender UnitId(1) moves (10,5) -> (9,5) toward (8,5)
        // while Units 2 & 3 have no surviving active orders. Must report `committed_no_orders`,
        // NOT `committed_retreating`.
        let (v_move, against) = build_case(off(7, 5));
        let mut op = Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(3),
                buy: false,
            },
            v_move.turn,
            20,
            20,
        );
        op.phase = Phase::Strike;
        let kind = PlanKind::Campaign {
            against,
            target: CityId(3),
        };
        let label = format!("{kind:?}");
        let mut p = Planner::new(
            &v_move,
            Knobs::for_faction(Faction::Russia),
            Faction::Russia,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.decisions.runaway_coalition = 0;
        p.campaigns.operation = Some(op.clone());
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p.execute_operation();
        p.campaigns.plan.active = Some(crate::plan::Plan {
            kind: kind.clone(),
            start_turn: v_move.turn,
            review_turn: v_move.turn + 10,
            reserve: 0,
            value: 500,
            terms: vec![],
            breach: false,
            misses: 0,
        });

        // Persistent campaign commitment & operation roster keep UnitId(1) intact.
        let active_camp = p
            .campaigns
            .active
            .as_ref()
            .expect("war underway populates overlapping active campaign");
        assert!(
            active_camp.committed.contains(&UnitId(1)),
            "persistent Campaign.committed must remain intact"
        );
        assert!(
            p.campaigns
                .operation
                .as_ref()
                .unwrap()
                .roster
                .contains(&UnitId(1)),
            "persistent Operation.roster must remain intact"
        );

        let res_move = p.plan_resolution();
        assert_eq!(
            res_move.active_campaign.as_ref().map(|(cid, u)| (
                *cid,
                u.iter().copied().collect::<std::collections::BTreeSet<_>>()
            )),
            Some((
                CityId(3),
                std::collections::BTreeSet::from([UnitId(2), UnitId(3)])
            )),
            "PlanResolution.active_campaign must exclude released UnitId(1)"
        );
        assert_eq!(
            res_move.active_operation.as_ref().map(|(_, u)| u
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(
            )),
            Some(std::collections::BTreeSet::from([UnitId(2), UnitId(3)])),
            "PlanResolution.active_operation must exclude released UnitId(1)"
        );

        let empty = std::collections::BTreeMap::new();
        let mut opts_defend_move = vec![crate::DecisionOption::new(
            "plan",
            label.clone(),
            "selected",
        )];
        crate::decision_trace::reconcile(
            &mut opts_defend_move,
            &v_move,
            &[Order::MoveUnit {
                unit: UnitId(1),
                to: off(9, 5),
            }],
            &[],
            &empty,
            &empty,
            &res_move,
            None,
        );
        assert_eq!(
            opts_defend_move[0].outcome, "committed_no_orders",
            "released defender moving toward home city must not be credited as a Strike retreat: {:?}",
            opts_defend_move[0]
        );
        assert_eq!(opts_defend_move[0].commitment.as_deref(), Some("committed"));

        // Case 2: barbarian adjacent at (9,5); released defender UnitId(1) attacks it while
        // Units 2 & 3 have no active orders. Must STILL report `committed_no_orders`, NOT `executed`.
        let (v_attack, _) = build_case(off(9, 5));
        let mut p_attack = Planner::new(
            &v_attack,
            Knobs::for_faction(Faction::Russia),
            Faction::Russia,
            1,
        );
        p_attack.difficulty = AiDifficulty::Normal;
        p_attack.plan_routing = true;
        p_attack.decisions.operations = 1;
        p_attack.decisions.runaway_coalition = 0;
        p_attack.campaigns.operation = Some(op);
        p_attack.review_operation();
        p_attack.update_roster();
        p_attack.reconcile_campaign();
        p_attack.choose_plan();
        p_attack.note_operation_took();
        p_attack.execute_operation();
        p_attack.campaigns.plan.active = Some(crate::plan::Plan {
            kind,
            start_turn: v_attack.turn,
            review_turn: v_attack.turn + 10,
            reserve: 0,
            value: 500,
            terms: vec![],
            breach: false,
            misses: 0,
        });
        let res_attack = p_attack.plan_resolution();

        let mut opts_defend_attack = vec![crate::DecisionOption::new(
            "plan",
            label.clone(),
            "selected",
        )];
        crate::decision_trace::reconcile(
            &mut opts_defend_attack,
            &v_attack,
            &[Order::MoveUnit {
                unit: UnitId(1),
                to: off(9, 5),
            }],
            &[],
            &empty,
            &empty,
            &res_attack,
            None,
        );
        assert_eq!(
            opts_defend_attack[0].outcome, "committed_no_orders",
            "released defender attacking a home-city barbarian must not credit the Strike as executed: {:?}",
            opts_defend_attack[0]
        );
        assert_eq!(
            opts_defend_attack[0].commitment.as_deref(),
            Some("committed")
        );

        // Case 3: when an unreleased Strike unit (UnitId(2)) advances toward target CityId(3),
        // trace reports `executed`.
        let mut opts_advance = vec![crate::DecisionOption::new("plan", label, "selected")];
        crate::decision_trace::reconcile(
            &mut opts_advance,
            &v_attack,
            &[
                Order::MoveUnit {
                    unit: UnitId(1),
                    to: off(9, 5),
                },
                Order::MoveUnit {
                    unit: UnitId(2),
                    to: off(11, 6),
                },
            ],
            &[],
            &empty,
            &empty,
            &res_attack,
            None,
        );
        assert_eq!(
            opts_advance[0].outcome, "executed",
            "unreleased Strike unit advancing toward target must still yield executed: {:?}",
            opts_advance[0]
        );
        assert_eq!(
            opts_advance[0].commitment.as_deref(),
            Some("committed_with_orders")
        );
    }

    #[test]
    fn assemble_approach_holds_instead_of_marching_into_exposure_or_city() {
        let target = off(10, 5);
        let start = off(5, 5);
        let mut v = ViewBuilder::new(20, 12)
            .faction(Faction::Sparta)
            .city(1, ME, off(2, 5), 3)
            .city(2, ENEMY, target, 3)
            .unit(1, ME, UnitKind::Spearman, start)
            // Enemy Knight covers every tile closer to target with lethal exposure.
            .unit(9, ENEMY, UnitKind::Knight, off(7, 5))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 1);
        p.difficulty = AiDifficulty::Normal;
        let u = v.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        p.operation_approach(u, target, false);
        assert!(
            p.orders
                .iter()
                .all(|o| !matches!(o, Order::MoveUnit { to, .. } if *to == target || to.distance(off(7, 5)) <= 3)),
            "Assemble approach must hold instead of marching beside enemy Knight or onto target city; orders={:?}",
            p.orders
        );
    }

    #[test]
    fn clear_blocker_does_not_pull_ring_one_siege_unit_backward() {
        let target = off(12, 5);
        let mut v = ViewBuilder::new(24, 12)
            .faction(Faction::Russia)
            .city(1, ME, off(2, 5), 3)
            .city(2, ENEMY, target, 3)
            // Pikeman already on ring 1 of target; weak enemy Scout/Archer sits on ring 3/4 behind it.
            .unit(1, ME, UnitKind::Pikeman, off(11, 5))
            .unit(9, ENEMY, UnitKind::Archer, off(9, 5))
            .build();
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: against,
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Russia), Faction::Russia, 1);
        p.difficulty = AiDifficulty::Normal;
        let u = v.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        assert!(
            !p.operation_clear_blocker(u, target, against),
            "ring-1 siege unit must not pull backward to ring 3 to chase a field unit; orders={:?}",
            p.orders
        );
    }
}
