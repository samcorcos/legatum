//! Layer 1: Strategic Win-Plan & Macro Lookahead (`SearchConfig::win_plan`, opt-in).
//!
//! Coordinates high-leverage mid/late-game strategic decisions using the Layer 3 calibrated
//! position value function (`value_fn::PositionFeatures`) and explicit victory-posture commitment
//! with hysteresis:
//! 1. **Win-Path Commitment (`WinPosture`)**: chooses between `ExpandSnowball`, `PressDomination`,
//!    `ScienceSprint`, and `VpHoldDefense` using VP/tech/army/era trajectory + hysteresis.
//! 2. **Value-Guided Tech Selection (`Order::SetResearchQueue`)**: ranks legal researchable techs
//!    by calibrated Layer 3 win-probability gain per Science, era completion, prerequisite
//!    lookahead, and committed posture.
//! 3. **Value-Guided Strategic Production & Gold Spending**: posture-aware idle-city yield
//!    refinement plus surplus-treasury unit upgrades (`Order::UpgradeUnit`) and high-ROI
//!    building / pressing military buys (`Order::BuyItem`).
//! 4. **Strategic Diplomacy Restraint & Peace-Seeking**: vetoes suicidal multi-front war
//!    declarations when behind in Layer 3 value, and accepts favorable peace offers when
//!    overextended or defending a VP hold.
//!
//! Design invariants:
//! - Strictly `PlayerView`-only (zero fog cheating).
//! - 100% deterministic integer math (no floats, no hash-map iteration order).
//! - Opt-in behind `SearchConfig::win_plan`; shipped `AiDifficulty::Hard` never calls this module.

use crate::search::value_fn::PositionFeatures;
use legatum_core::data;
use legatum_core::diplomacy::TreatyKind;
use legatum_core::resources::Resource;
use legatum_core::rules::is_military;
use legatum_core::types::{BuildingKind, ProductionItem};
use legatum_core::{Order, PlayerView, TeamId, TechId, UnitId, UnitKind};
use std::collections::{BTreeMap, BTreeSet};

/// Explicit strategic victory posture committed across turns with hysteresis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WinPosture {
    /// Early/mid-game empire growth: maximize compounding yields and expansion.
    #[default]
    ExpandSnowball,
    /// Military/era advantage or contesting a rival's VP hold: push power spikes and upgrades.
    PressDomination,
    /// Science/era lead at peace: compound Science and race era-first milestones.
    ScienceSprint,
    /// Holding VP target (or defending under heavy threat/multi-front war): consolidate & defend.
    VpHoldDefense,
}

/// Per-seat persistent commitment memory for Layer 1 (idempotent on same-turn replans).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinPlanMemory {
    pub posture: WinPosture,
    pub committed_turn: u32,
    last_turn: u32,
    prev_posture: WinPosture,
    prev_committed_turn: u32,
}

impl WinPlanMemory {
    /// Update committed posture from `view` and Layer 3 `base` features.
    /// Idempotent when called multiple times on the same `view.turn`.
    pub fn update(&mut self, view: &PlayerView, base: &PositionFeatures) -> WinPosture {
        if view.turn == self.last_turn && view.turn > 0 {
            self.posture = self.prev_posture;
            self.committed_turn = self.prev_committed_turn;
        } else {
            self.prev_posture = self.posture;
            self.prev_committed_turn = self.committed_turn;
            self.last_turn = view.turn;
        }

        let ctx = StrategicContext::from_view(view, base);
        let scores = [
            (
                WinPosture::ExpandSnowball,
                score_posture(WinPosture::ExpandSnowball, view, base, &ctx),
            ),
            (
                WinPosture::PressDomination,
                score_posture(WinPosture::PressDomination, view, base, &ctx),
            ),
            (
                WinPosture::ScienceSprint,
                score_posture(WinPosture::ScienceSprint, view, base, &ctx),
            ),
            (
                WinPosture::VpHoldDefense,
                score_posture(WinPosture::VpHoldDefense, view, base, &ctx),
            ),
        ];

        let cur_score = scores
            .iter()
            .find(|(p, _)| *p == self.posture)
            .map_or(0, |(_, s)| *s);
        let (best_posture, best_score) = scores
            .iter()
            .copied()
            .max_by_key(|(_, s)| *s)
            .unwrap_or((WinPosture::ExpandSnowball, 0));

        if view.turn <= 1 {
            self.posture = best_posture;
            self.committed_turn = view.turn;
            return self.posture;
        }

        let emergency = ctx.my_hold || ctx.rival_hold || ctx.threatened_cities >= 2;
        let margin = if emergency {
            50
        } else if view.turn < self.committed_turn.saturating_add(6) {
            300
        } else {
            120
        };

        if best_posture != self.posture && best_score >= cur_score + margin {
            self.posture = best_posture;
            self.committed_turn = view.turn;
        }
        self.posture
    }
}

/// Summary of public + own strategic facts extracted strictly from `PlayerView`.
struct StrategicContext {
    my_vp: i32,
    vp_target: i32,
    my_hold: bool,
    rival_hold: bool,
    active_wars: i32,
    threatened_cities: i32,
}

impl StrategicContext {
    fn from_view(view: &PlayerView, base: &PositionFeatures) -> Self {
        let my_standing = view.standings.iter().find(|s| s.team == view.team);
        let my_vp = my_standing.map_or(0, |s| s.vp as i32);
        let vp_target = my_standing.map_or(base.vp_target, |s| (s.target as i32).max(1));
        let my_hold = my_standing.is_some_and(|s| s.victory_hold.is_some());
        let rival_hold = view
            .standings
            .iter()
            .any(|s| s.team != view.team && s.victory_hold.is_some());
        let active_wars = base.values[13] / 250;
        let threatened_cities = (base.values[14] + 166) / 333;
        Self {
            my_vp,
            vp_target,
            my_hold,
            rival_hold,
            active_wars,
            threatened_cities,
        }
    }
}

fn score_posture(
    posture: WinPosture,
    view: &PlayerView,
    base: &PositionFeatures,
    ctx: &StrategicContext,
) -> i32 {
    let vp_gap = base.values[1];
    let army_gap = base.values[6];
    let sci_gap = base.values[8];
    let era_lead = base.values[12];
    let phase = base.phase;

    match posture {
        WinPosture::VpHoldDefense => {
            let mut s = 100;
            if ctx.my_hold {
                s += 900;
            }
            if ctx.my_vp + 3 >= ctx.vp_target && vp_gap >= 0 {
                s += 450;
            }
            if ctx.threatened_cities > 0 {
                s += 280 * ctx.threatened_cities;
            }
            if ctx.active_wars >= 2 && army_gap < 0 {
                s += 350;
            }
            s
        }
        WinPosture::PressDomination => {
            let mut s = 150;
            if ctx.rival_hold && !ctx.my_hold {
                s += 500;
            }
            if army_gap > 100 {
                s += army_gap * 4 / 5;
            } else if army_gap < -150 {
                s += army_gap;
            }
            if era_lead > 100 {
                s += era_lead / 2;
            }
            if ctx.active_wars == 1 && army_gap >= 0 {
                s += 250;
            }
            if base.own_cities <= 2 && view.turn < 40 {
                s -= 300;
            }
            s
        }
        WinPosture::ScienceSprint => {
            let mut s = 180;
            if sci_gap >= 0 {
                s += 250 + sci_gap / 2;
            } else {
                s += sci_gap / 3;
            }
            if ctx.active_wars == 0 && ctx.threatened_cities == 0 {
                s += 200;
            }
            if phase >= 300 {
                s += 150;
            }
            if ctx.active_wars >= 2 {
                s -= 250;
            }
            s
        }
        WinPosture::ExpandSnowball => {
            let mut s = 220;
            if view.turn < 60 {
                s += 300;
            }
            if base.own_cities < base.best_other_cities {
                s += 200;
            }
            if ctx.active_wars == 0 {
                s += 120;
            }
            if phase >= 700 {
                s -= 200;
            }
            s
        }
    }
}

/// Top-level Layer 1 strategic win-plan refinement for `Hard (experimental)`.
/// Runs after Hard's scripted planner (and Layer 3 idle-city scoring) and before Layer 2 tactics.
pub fn refine_turn(
    memory: &mut WinPlanMemory,
    view: &PlayerView,
    mut orders: Vec<Order>,
) -> Vec<Order> {
    let me = view.me;
    let Some(my_pub) = view.players.iter().find(|p| p.id == me && p.alive) else {
        return orders;
    };
    let faction = my_pub.faction;
    let base = PositionFeatures::extract(view);
    let posture = memory.update(view, &base);
    let ctx = StrategicContext::from_view(view, &base);

    // 1. Value-guided tech queue aligned with committed win-plan.
    refine_research(view, &base, &ctx, posture, &mut orders);

    // 2. Strategic diplomacy restraint & peace-seeking when overextended or holding VP.
    refine_diplomacy(view, &base, &ctx, posture, &mut orders);

    // 3. Value-guided strategic gold spending (unit upgrades + surplus high-ROI buys).
    refine_gold_spending(view, &base, &ctx, faction, posture, &mut orders);

    orders
}

/// Value-guided tech selection using Layer 3 value deltas, era completion, prerequisite
/// lookahead, and committed `WinPosture`.
fn refine_research(
    view: &PlayerView,
    base: &PositionFeatures,
    ctx: &StrategicContext,
    posture: WinPosture,
    orders: &mut Vec<Order>,
) {
    // Keep faction openings intact.
    if view.turn < 12 || view.research.available.len() <= 1 {
        return;
    }
    // Never override emergency threat_research or explicit single-tech opening orders.
    if orders
        .iter()
        .any(|o| matches!(o, Order::SetResearch { .. }))
    {
        return;
    }
    // Don't switch away from a nearly finished tech (<= 2 turns left).
    if view.research.turns_left.is_some_and(|t| t <= 2) {
        return;
    }

    let turns_remaining = view
        .turn_limit
        .map_or(i32::MAX, |limit| limit.saturating_sub(view.turn) as i32);
    let base_prob = i64::from(base.win_prob_bps());
    let finishes_era = view.research.era_total > 0
        && view.research.era_known.saturating_add(1) >= view.research.era_total;
    let next_era = view.research.era.saturating_add(1);
    let next_era_unclaimed = !view
        .research
        .era_firsts
        .iter()
        .any(|(era, _)| *era == next_era);

    let mut scored: Vec<(TechId, i64, i32)> = Vec::with_capacity(view.research.available.len());
    for opt in &view.research.available {
        if opt.turns.is_some_and(|t| t > turns_remaining) {
            continue;
        }
        let mut val = tech_intrinsic_value(
            view,
            base,
            base_prob,
            ctx,
            posture,
            opt.tech,
            opt.effects.upgrades.len(),
        );
        if finishes_era {
            let era_bonus = if next_era_unclaimed { 450 } else { 220 };
            val += match posture {
                WinPosture::ScienceSprint => era_bonus * 135 / 100,
                WinPosture::VpHoldDefense => era_bonus * 120 / 100,
                _ => era_bonus,
            };
        }
        // 1-step prerequisite lookahead: propagate 25% of downstream tech value when this tech
        // is its sole missing prerequisite.
        let mut prereq_bonus = 0i64;
        for next in &view.research.catalog {
            if !next.researchable
                && next.missing_prerequisites.len() == 1
                && next.missing_prerequisites[0] == opt.tech
            {
                let down = tech_intrinsic_value(view, base, base_prob, ctx, posture, next.tech, 0);
                prereq_bonus = prereq_bonus.max(down / 4);
            }
        }
        val += prereq_bonus;

        let cost = i64::from(opt.cost.total.max(1));
        let score = val.max(10) * 1000 / cost;
        scored.push((opt.tech, score, opt.cost.total));
    }

    if scored.len() <= 1 {
        return;
    }

    scored.sort_by_key(|&(tech, score, cost)| (std::cmp::Reverse(score), cost, tech));

    // Apply hysteresis if we already have science progress in the current tech.
    if let Some(current) = view.research.current
        && view.research.progress > 0
        && let Some(cur_pos) = scored.iter().position(|(t, _, _)| *t == current)
        && cur_pos > 0
    {
        let cur_score = scored[cur_pos].1;
        let top_score = scored[0].1;
        if top_score * 100 < cur_score * 125 {
            let cur_row = scored.remove(cur_pos);
            scored.insert(0, cur_row);
        }
    }

    // Compare against Hard's chosen top tech (either in emitted SetResearchQueue or existing queue).
    let hard_queue_idx = orders
        .iter()
        .position(|o| matches!(o, Order::SetResearchQueue { .. }));
    let hard_top = hard_queue_idx
        .and_then(|idx| match &orders[idx] {
            Order::SetResearchQueue { techs } => techs.first().copied(),
            _ => None,
        })
        .or_else(|| view.research.queue.first().copied());

    let our_top = scored[0].0;
    if hard_top == Some(our_top) {
        return;
    }

    // If threatened and Hard already picked a military tech, respect Hard's defense pick.
    if ctx.threatened_cities > 0
        && let Some(ht) = hard_top
        && crate::research::is_military_tech(ht)
    {
        return;
    }

    // Require a clear margin (+25%) over Hard's top tech before replacing the queue
    // so faction-specific tech preferences stay intact on close calls.
    if let Some(ht) = hard_top
        && let Some(&(_, hard_score, _)) = scored.iter().find(|(t, _, _)| *t == ht)
        && scored[0].1 * 100 < hard_score * 125
    {
        return;
    }

    let new_queue: Vec<TechId> = scored.into_iter().map(|(t, _, _)| t).collect();
    if new_queue == view.research.queue {
        return;
    }
    if let Some(idx) = hard_queue_idx {
        orders[idx] = Order::SetResearchQueue { techs: new_queue };
    } else {
        orders.push(Order::SetResearchQueue { techs: new_queue });
    }
}

fn tech_intrinsic_value(
    view: &PlayerView,
    base: &PositionFeatures,
    base_prob: i64,
    ctx: &StrategicContext,
    posture: WinPosture,
    tech: TechId,
    upgrade_discount_units: usize,
) -> i64 {
    let mut val = 40i64; // Base era-step floor.
    let city_mult = i64::from(base.own_cities.clamp(1, 6));
    let mil_urgent = ctx.active_wars > 0 || ctx.threatened_cities > 0 || base.values[6] < -100;

    for u in view.research.unlocks.iter().filter(|u| u.tech == tech) {
        match u.item {
            ProductionItem::Building { building, .. } => {
                if matches!(
                    building,
                    BuildingKind::Walls
                        | BuildingKind::UpgradeWalls
                        | BuildingKind::StarFort
                        | BuildingKind::AirDefence
                ) {
                    let mut b = 220i64;
                    if posture == WinPosture::VpHoldDefense || ctx.threatened_cities > 0 {
                        b += 420;
                    } else if ctx.active_wars > 0 {
                        b += 200;
                    }
                    val += b;
                } else if data::is_great_work(building) {
                    val += 260;
                } else {
                    let d_pop = u.yields.food / 2;
                    let proj = base.with_delta(
                        0,
                        d_pop,
                        0,
                        u.yields.science,
                        u.yields.production,
                        u.yields.gold,
                        0,
                        0,
                        0,
                    );
                    let delta_bps = (i64::from(proj.win_prob_bps()) - base_prob).max(0);
                    let mut b = delta_bps * 18 * city_mult;
                    if u.yields.science > 0 && posture == WinPosture::ScienceSprint {
                        b = b * 140 / 100;
                    } else if posture == WinPosture::ExpandSnowball {
                        b = b * 120 / 100;
                    }
                    val += b;
                }
            }
            ProductionItem::Unit { unit } if is_military(unit) && unit != UnitKind::Scout => {
                let power = i64::from(u.unit_strength.max(u.unit_ranged) + u.siege_bonus / 2);
                let mut m = power * 18;
                if posture == WinPosture::PressDomination {
                    m = m * 160 / 100;
                } else if posture == WinPosture::VpHoldDefense {
                    m = m * 145 / 100;
                } else if mil_urgent {
                    m = m * 135 / 100;
                }
                val += m;
            }
            _ => {}
        }
    }

    if upgrade_discount_units > 0 {
        val += (upgrade_discount_units as i64).min(12) * 110;
    }

    let reveals_strat = Resource::STRATEGIC
        .into_iter()
        .any(|r| legatum_core::resources::stats(r).revealed_by == Some(tech));
    if reveals_strat {
        val += match posture {
            WinPosture::PressDomination | WinPosture::ScienceSprint => 380,
            _ => 240,
        };
    }

    val
}

/// 2. Strategic diplomacy restraint & peace-seeking.
fn refine_diplomacy(
    view: &PlayerView,
    base: &PositionFeatures,
    ctx: &StrategicContext,
    posture: WinPosture,
    orders: &mut Vec<Order>,
) {
    // A. Veto suicidal new war declarations when already at war and not clearly stronger,
    // or when defending our own VP hold. Never veto wars against a rival in a VP hold or
    // approaching victory, and never veto a same-turn Snipe / FieldStrike.
    let best_rival_vp = view
        .standings
        .iter()
        .filter(|s| s.team != view.team)
        .map(|s| s.vp as i32)
        .max()
        .unwrap_or(0);
    let mut vetoed_targets: BTreeSet<TeamId> = BTreeSet::new();
    for o in orders.iter() {
        if let Order::DeclareWar { against, .. } = *o {
            let target_standing = view.standings.iter().find(|s| s.team == against);
            let target_in_hold = target_standing.is_some_and(|s| s.victory_hold.is_some());
            let target_vp = target_standing.map_or(0, |s| s.vp as i32);
            let target_is_vp_threat = target_in_hold
                || target_vp + 4 >= ctx.vp_target
                || (target_vp == best_rival_vp && target_vp >= ctx.my_vp + 3);
            if target_is_vp_threat {
                continue;
            }
            if has_same_turn_attack_against(view, orders, against) {
                continue;
            }
            let target_army: i32 = view
                .players
                .iter()
                .filter(|p| p.alive && p.team == against)
                .map(|p| p.army.max(0))
                .sum();
            let overextended = ctx.active_wars >= 1 && base.own_army * 100 < target_army * 130;
            let behind_peaceful = matches!(
                posture,
                WinPosture::ScienceSprint | WinPosture::ExpandSnowball
            ) && base.values[6] < -150
                && base.own_army * 100 < target_army * 115;
            if ctx.my_hold || overextended || behind_peaceful {
                vetoed_targets.insert(against);
            }
        }
    }
    if !vetoed_targets.is_empty() {
        orders.retain(
            |o| !matches!(o, Order::DeclareWar { against, .. } if vetoed_targets.contains(against)),
        );
    }

    // B. Accept favorable incoming peace proposals when holding VP or fighting a losing
    // multi-front war (never accept peace from a rival currently in a VP hold or about to win).
    if ctx.my_hold || (ctx.active_wars >= 2 && base.values[6] < 0) {
        let already_responded: BTreeSet<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::RespondToProposal { proposal, .. } => Some(*proposal),
                _ => None,
            })
            .collect();
        for prop in &view.diplomacy.proposals {
            if prop.kind != TreatyKind::Peace
                || prop.to != view.team
                || prop.from == view.team
                || already_responded.contains(&prop.id)
            {
                continue;
            }
            // Only accept free or favorable peace (proposer pays us or 0/0).
            if prop.gold < 0 || prop.gold_per_turn < 0 {
                continue;
            }
            let proposer_standing = view.standings.iter().find(|s| s.team == prop.from);
            let proposer_vp_threat = proposer_standing
                .is_some_and(|s| s.victory_hold.is_some() || (s.vp as i32) + 3 >= ctx.vp_target);
            if proposer_vp_threat {
                continue;
            }
            orders.push(Order::RespondToProposal {
                proposal: prop.id,
                accept: true,
                explanation: None,
            });
        }
    }
}

fn has_same_turn_attack_against(view: &PlayerView, orders: &[Order], target_team: TeamId) -> bool {
    let enemy_hexes: BTreeSet<_> = view
        .units
        .iter()
        .filter(|u| {
            view.players
                .iter()
                .any(|p| p.id == u.owner && p.team == target_team)
        })
        .map(|u| u.pos)
        .chain(
            view.cities
                .iter()
                .filter(|c| {
                    view.players
                        .iter()
                        .any(|p| p.id == c.owner && p.team == target_team)
                })
                .map(|c| c.pos),
        )
        .collect();
    if enemy_hexes.is_empty() {
        return false;
    }
    orders.iter().any(|o| match o {
        Order::MoveUnit { to, .. }
        | Order::RangedAttack { target: to, .. }
        | Order::AirStrike { target: to, .. } => enemy_hexes.contains(to),
        Order::MoveUnitPath { to, path, .. } => {
            enemy_hexes.contains(to) || path.first().is_some_and(|h| enemy_hexes.contains(h))
        }
        _ => false,
    })
}

/// 3. Value-guided strategic gold spending: unit upgrades & surplus high-ROI buys.
fn refine_gold_spending(
    view: &PlayerView,
    base: &PositionFeatures,
    ctx: &StrategicContext,
    faction: legatum_core::Faction,
    posture: WinPosture,
    orders: &mut Vec<Order>,
) {
    if view.turn < 15 {
        return;
    }
    let me = view.me;
    // Buy a city counts too: the engine pays purchases first and refuses the city when they
    // leave too little.
    let spent = crate::air::planned_gold_spent(view, orders);
    let mut available_gold = view.economy.gold - spent;
    let net_gpt = view.economy.gold_per_turn.total;
    let upgrade_reserve = if net_gpt < 0 {
        140 + (-net_gpt) * 6
    } else {
        80
    };

    // Track remaining spare strategic supply after orders already in `orders`.
    let mut spare_supply: BTreeMap<Resource, i32> =
        view.supply.iter().map(|s| (s.resource, s.spare)).collect();

    // Part A: High-ROI strategic unit upgrades for idle / sleeping / skipped military units.
    if available_gold > upgrade_reserve {
        let mut active_units: BTreeSet<UnitId> = BTreeSet::new();
        for o in orders.iter() {
            match *o {
                Order::MoveUnit { unit, .. }
                | Order::MoveUnitPath { unit, .. }
                | Order::RangedAttack { unit, .. }
                | Order::UpgradeUnit { unit }
                | Order::UpgradeSiege { unit }
                | Order::Pillage { unit }
                | Order::FoundCity { unit }
                | Order::DisbandUnit { unit } => {
                    active_units.insert(unit);
                }
                _ => {}
            }
        }

        let mut candidates: Vec<(i64, i32, UnitId, Option<Resource>)> = Vec::new();
        for u in view.units.iter().filter(|u| u.owner == me) {
            if !is_military(u.kind) || u.kind == UnitKind::Scout || u.hp < 40 {
                continue;
            }
            if active_units.contains(&u.id) {
                continue;
            }
            let (Some(cost), Some(new_kind)) = (u.upgrade_cost, u.upgrade_to) else {
                continue;
            };
            if cost <= 0 || u.upgrade_supply_blocker.is_some() {
                continue;
            }
            let old_s = data::unit_stats_for(faction, u.kind);
            let new_s = data::unit_stats_for(faction, new_kind);
            let gain = new_s.strength.max(new_s.ranged) - old_s.strength.max(old_s.ranged);
            if gain < 3 {
                continue;
            }
            let mut score = i64::from(gain) * 1000 / i64::from(cost);
            if matches!(
                posture,
                WinPosture::PressDomination | WinPosture::VpHoldDefense
            ) || ctx.active_wars > 0
                || ctx.threatened_cities > 0
            {
                score = score * 135 / 100;
            }
            candidates.push((score, cost, u.id, u.upgrade_need));
        }

        candidates.sort_by_key(|&(score, cost, uid, _)| (std::cmp::Reverse(score), cost, uid));

        for (_, cost, uid, need) in candidates {
            if available_gold - cost < upgrade_reserve {
                continue;
            }
            if let Some(res) = need {
                let spare = spare_supply.get(&res).copied().unwrap_or(0);
                if spare <= 0 {
                    continue;
                }
                spare_supply.insert(res, spare - 1);
            }
            // Replace any passive SleepUnit/SkipUnit for this unit with UpgradeUnit.
            orders.retain(|o| {
                !matches!(
                    o,
                    Order::SleepUnit { unit, .. } | Order::SkipUnit { unit } if *unit == uid
                )
            });
            orders.push(Order::UpgradeUnit { unit: uid });
            available_gold -= cost;
        }
    }

    // Part B: Surplus treasury high-ROI building or pressing military buy (at most 1 per turn).
    if view.turn < 20 || net_gpt < 0 {
        return;
    }

    let cities_with_buy: BTreeSet<_> = orders
        .iter()
        .filter_map(|o| match *o {
            Order::BuyItem { city, .. } | Order::BuyTile { city, .. } => Some(city),
            _ => None,
        })
        .collect();

    // Case 0: Emergency Walls / UpgradeWalls buy in a frontier city under close enemy threat (<= 3 hexes).
    if ctx.threatened_cities > 0 && available_gold >= 120 {
        let mut best_wall: Option<(i32, i32, legatum_core::CityId, ProductionItem)> = None;
        for c in view.cities.iter().filter(|c| c.owner == me) {
            if cities_with_buy.contains(&c.id) {
                continue;
            }
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            let enemy_threat = view
                .units
                .iter()
                .filter(|u| {
                    u.owner != me
                        && !u.owner.is_barbarian()
                        && is_military(u.kind)
                        && u.kind != UnitKind::Scout
                        && view.at_war(me, u.owner)
                        && u.pos.distance(c.pos) <= 3
                })
                .count() as i32;
            if enemy_threat == 0 {
                continue;
            }
            for opt in &detail.options {
                let ProductionItem::Building { building } = opt.item else {
                    continue;
                };
                if !matches!(building, BuildingKind::Walls | BuildingKind::UpgradeWalls) {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                if opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || available_gold - cost < 60
                {
                    continue;
                }
                // Prioritize cities with more adjacent/nearby threats and no walls yet.
                let priority = enemy_threat * 100
                    + if building == BuildingKind::Walls {
                        50
                    } else {
                        0
                    };
                let cand = (priority, -cost, c.id, opt.item);
                if best_wall.is_none_or(|b| (cand.0, cand.1) > (b.0, b.1)) {
                    best_wall = Some(cand);
                }
            }
        }
        if let Some((_, _, city, item)) = best_wall {
            orders.push(Order::BuyItem { city, item });
            return;
        }
    }

    // Case 1: Pressing war / VP hold defense military unit buy when army is not already dominant.
    let mil_buy_reserve = 160;
    if matches!(
        posture,
        WinPosture::PressDomination | WinPosture::VpHoldDefense
    ) && (ctx.active_wars > 0 || ctx.threatened_cities > 0)
        && base.values[6] < 100
        && available_gold > mil_buy_reserve
    {
        let mut best_mil: Option<(i64, i32, legatum_core::CityId, ProductionItem)> = None;
        for c in view.cities.iter().filter(|c| c.owner == me) {
            if cities_with_buy.contains(&c.id) {
                continue;
            }
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            // Only buy units in cities reasonably close to an enemy city or visible enemy unit.
            let near_front = view.units.iter().any(|u| {
                u.owner != me
                    && !u.owner.is_barbarian()
                    && view.at_war(me, u.owner)
                    && u.pos.distance(c.pos) <= 8
            }) || view.cities.iter().any(|ec| {
                ec.owner != me && view.at_war(me, ec.owner) && ec.pos.distance(c.pos) <= 10
            });
            if !near_front {
                continue;
            }
            for opt in &detail.options {
                let ProductionItem::Unit { unit } = opt.item else {
                    continue;
                };
                if !is_military(unit) || unit == UnitKind::Scout {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                if opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || available_gold - cost < mil_buy_reserve
                {
                    continue;
                }
                if let Some(res) = opt.supply_need
                    && spare_supply.get(&res).copied().unwrap_or(0) <= 0
                {
                    continue;
                }
                if opt
                    .upkeep
                    .as_ref()
                    .is_some_and(|u| u.gold_per_turn_after < -4)
                {
                    continue;
                }
                let s = data::unit_stats_for(faction, unit);
                let power = i64::from(s.strength.max(s.ranged));
                let score = power * 1000 / i64::from(cost.max(1));
                let cand = (score, cost, c.id, opt.item);
                if best_mil.is_none_or(|b| cand.0 > b.0) {
                    best_mil = Some(cand);
                }
            }
        }
        if let Some((_, _, city, item)) = best_mil {
            orders.push(Order::BuyItem { city, item });
            return;
        }
    }

    // Case 1.5: High-ROI resource improvement or half-price pillage repair buy strictly at peace.
    // Connecting strategic supply (Iron/Horses/Niter/Coal/Oil) or high-yield bonus resources
    // immediately pays far higher ROI per Gold than waiting for a 380+ Gold building buy.
    if available_gold >= 160 && ctx.active_wars == 0 && ctx.threatened_cities == 0 {
        let mut best_imp: Option<(i64, i32, legatum_core::CityId, ProductionItem)> = None;
        for c in view.cities.iter().filter(|c| c.owner == me) {
            if cities_with_buy.contains(&c.id) {
                continue;
            }
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            for opt in &detail.options {
                if !matches!(opt.item, ProductionItem::Improvement { .. }) {
                    continue;
                }
                if detail.producing == Some(opt.item) {
                    continue;
                }
                let Some(imp) = opt.improvement.as_ref() else {
                    continue;
                };
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                let is_strategic = imp
                    .resource
                    .is_some_and(|r| Resource::STRATEGIC.contains(&r));
                let low_spare = imp
                    .resource
                    .is_some_and(|r| spare_supply.get(&r).copied().unwrap_or(0) <= 1);
                let reserve = if is_strategic && low_spare {
                    90
                } else if imp.repair {
                    100
                } else {
                    150
                };
                if opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || available_gold - cost < reserve
                {
                    continue;
                }
                let yield_val = i64::from(
                    imp.gain.food * 2
                        + imp.gain.production * 3
                        + imp.gain.gold * 2
                        + imp.gain.science * 3,
                );
                let mut val = yield_val * 25;
                if is_strategic {
                    val += if low_spare { 360 } else { 140 };
                } else if imp.resource.is_some() {
                    val += 80;
                } else if !imp.repair {
                    // Only buy non-resource terrain improvements when repairing pillage.
                    continue;
                }
                if imp.repair {
                    val = val * 135 / 100;
                }
                if val < 140 {
                    continue;
                }
                let roi = val * 1000 / i64::from(cost.max(1));
                let cand = (roi, cost, c.id, opt.item);
                if best_imp.is_none_or(|b| cand.0 > b.0) {
                    best_imp = Some(cand);
                }
            }
        }
        if let Some((_, _, city, item)) = best_imp {
            orders.push(Order::BuyItem { city, item });
            return;
        }
    }

    // Case 2: Large treasury surplus at peace -> invest in highest-ROI Science/Production building.
    let econ_buy_reserve = 220;
    if available_gold >= 380 && ctx.threatened_cities == 0 {
        let base_prob = i64::from(base.win_prob_bps());
        let mut best_bldg: Option<(i64, i32, legatum_core::CityId, ProductionItem)> = None;
        for c in view.cities.iter().filter(|c| c.owner == me) {
            if cities_with_buy.contains(&c.id) {
                continue;
            }
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            for opt in &detail.options {
                let ProductionItem::Building { building, .. } = opt.item else {
                    continue;
                };
                // Don't buy what the city is already building.
                if detail.producing == Some(opt.item) {
                    continue;
                }
                if data::is_great_work(building)
                    || matches!(
                        building,
                        BuildingKind::Walls
                            | BuildingKind::UpgradeWalls
                            | BuildingKind::StarFort
                            | BuildingKind::AirDefence
                    )
                {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                if opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || available_gold - cost < econ_buy_reserve
                {
                    continue;
                }
                let stats = data::building_stats_for(faction, building);
                if stats.yields.science <= 0 && stats.yields.production <= 0 {
                    continue;
                }
                let proj = base.with_delta(
                    0,
                    stats.yields.food / 2,
                    0,
                    stats.yields.science,
                    stats.yields.production,
                    stats.yields.gold,
                    0,
                    0,
                    0,
                );
                let delta_bps = i64::from(proj.win_prob_bps()) - base_prob;
                if delta_bps < 4 {
                    continue;
                }
                let mut roi = delta_bps * 1000 / i64::from(cost.max(1));
                if stats.yields.science > 0 && posture == WinPosture::ScienceSprint {
                    roi = roi * 130 / 100;
                }
                let cand = (roi, cost, c.id, opt.item);
                if best_bldg.is_none_or(|b| cand.0 > b.0) {
                    best_bldg = Some(cand);
                }
            }
        }
        if let Some((_, _, city, item)) = best_bldg {
            orders.push(Order::BuyItem { city, item });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    use legatum_core::Hex;
    use legatum_core::view::{TeamStanding, VictoryHold};

    #[test]
    fn posture_is_idempotent_on_same_turn_replan() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 5)
            .city(2, ENEMY, Hex::new(14, 5), 4)
            .build();
        view.turn = 45;
        let base = PositionFeatures::extract(&view);
        let mut mem = WinPlanMemory::default();
        let p1 = mem.update(&view, &base);
        let p2 = mem.update(&view, &base);
        assert_eq!(p1, p2);
        assert_eq!(mem.posture, p1);
    }

    #[test]
    fn vp_hold_commits_to_vp_hold_defense() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 4)
            .build();
        view.turn = 140;
        view.standings = vec![
            TeamStanding {
                team: view.team,
                members: vec![ME],
                vp: 20,
                target: 20,
                victory_hold: Some(VictoryHold {
                    turns_held: 2,
                    turns_needed: 5,
                }),
            },
            TeamStanding {
                team: legatum_core::TeamId(1),
                members: vec![ENEMY],
                vp: 14,
                target: 20,
                victory_hold: None,
            },
        ]
        .into();
        let base = PositionFeatures::extract(&view);
        let mut mem = WinPlanMemory::default();
        assert_eq!(mem.update(&view, &base), WinPosture::VpHoldDefense);
    }

    #[test]
    fn diplomacy_vetoes_new_war_when_holding_vp() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 4)
            .build();
        view.turn = 140;
        view.standings = vec![TeamStanding {
            team: view.team,
            members: vec![ME],
            vp: 20,
            target: 20,
            victory_hold: Some(VictoryHold {
                turns_held: 2,
                turns_needed: 5,
            }),
        }]
        .into();
        let mut mem = WinPlanMemory::default();
        let orders = vec![Order::DeclareWar {
            against: legatum_core::TeamId(1),
            breach: false,
        }];
        let refined = refine_turn(&mut mem, &view, orders);
        assert!(
            !refined
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. })),
            "expected war declaration to be vetoed while holding VP"
        );
    }

    #[test]
    fn diplomacy_never_vetoes_containment_war_against_vp_leader() {
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .build();
        view.turn = 140;
        view.standings = vec![
            TeamStanding {
                team: view.team,
                members: vec![ME],
                vp: 10,
                target: 20,
                victory_hold: None,
            },
            TeamStanding {
                team: legatum_core::TeamId(1),
                members: vec![ENEMY],
                vp: 18,
                target: 20,
                victory_hold: None,
            },
        ]
        .into();
        let mut mem = WinPlanMemory::default();
        let orders = vec![Order::DeclareWar {
            against: legatum_core::TeamId(1),
            breach: false,
        }];
        let refined = refine_turn(&mut mem, &view, orders);
        assert!(
            refined
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == legatum_core::TeamId(1))),
            "expected containment war against VP leader to be preserved"
        );
    }

    #[test]
    fn win_plan_is_deterministic_and_shipped_hard_is_invariant() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::{AiDifficulty, Faction};

        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 5)
            .city(2, ENEMY, Hex::new(14, 5), 4)
            .build();
        view.turn = 45;

        // 1. SearchConfig::experimental_full() parses and labels identically.
        let parsed = crate::search::SearchConfig::parse("k=0,jt,vf,wp").unwrap();
        assert_eq!(parsed, crate::search::SearchConfig::experimental_full());
        assert!(parsed.label().ends_with("-jt-vf-wp"));

        // 2. Determinism: two fresh full-experimental brains produce identical orders and posture.
        let mut b1 = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard)
            .with_search(parsed);
        let mut b2 = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard)
            .with_search(parsed);
        let o1 = b1.orders(&view);
        let o2 = b2.orders(&view);
        assert_eq!(o1, o2);
        assert_eq!(b1.win_plan, b2.win_plan);

        // 3. Shipped Hard (search == None) never invokes win_plan and leaves memory untouched.
        let mut hard = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        let _ = hard.orders(&view);
        assert_eq!(hard.win_plan, WinPlanMemory::default());
    }

    /// A queued Buy a city keeps its price: the engine pays purchases first and refuses the city
    /// when they leave too little, so the win plan must not spend that Gold on an upgrade.
    #[test]
    fn gold_spending_leaves_a_queued_city_purchase_its_price() {
        use legatum_core::buy_city::CityBuyView;
        let mut view = ViewBuilder::new(20, 14)
            .faction(legatum_core::Faction::Byzantium)
            .gold(400)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 4)
            .unit(7, ME, UnitKind::Spearman, Hex::new(5, 5))
            .build();
        view.turn = 30;
        let spearman = view.units.iter_mut().find(|u| u.id == UnitId(7)).unwrap();
        spearman.upgrade_cost = Some(120);
        spearman.upgrade_to = Some(UnitKind::Pikeman);
        let mut breakdown = legatum_core::Breakdown::default();
        breakdown.add("Base price", 350);
        view.city_buys.push(CityBuyView {
            city: legatum_core::CityId(2),
            buyer: ME,
            price: 350,
            breakdown,
            blocker: None,
            base_price: 350,
            buildings_gold: 0,
            holds_goal: false,
            guards: 0,
            short_of_gold: 0,
        });
        let mut mem = WinPlanMemory::default();
        let orders = refine_turn(
            &mut mem,
            &view,
            vec![Order::BuyCity {
                city: legatum_core::CityId(2),
            }],
        );
        assert!(orders.contains(&Order::BuyCity {
            city: legatum_core::CityId(2)
        }));
        assert!(
            !orders.contains(&Order::UpgradeUnit { unit: UnitId(7) }),
            "{orders:?}"
        );
    }

    #[test]
    fn emergency_walls_buy_protects_threatened_frontier_city() {
        use legatum_core::CityId;
        use legatum_core::economy::CityYields;
        use legatum_core::view::ProductionOption;

        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(5, 5), 5)
            .city(2, ENEMY, Hex::new(15, 5), 4)
            .unit(20, ENEMY, UnitKind::Pikeman, Hex::new(7, 5))
            .build();
        view.turn = 45;
        let mut econ = (*view.economy).clone();
        econ.gold = 260;
        econ.gold_per_turn.total = 12;
        view.economy = econ.into();
        let mut cities = (*view.cities).clone();
        let detail = cities[0].detail.as_mut().expect("own city detail");
        detail.options = vec![ProductionOption {
            item: ProductionItem::Building {
                building: BuildingKind::Walls,
            },
            cost: 60,
            production_stored: 0,
            production_banked: 0,
            buy_cost: Some(150),
            buy_blocker: None,
            buy_block: None,
            buy_quote: None,
            yields: CityYields::empty(),
            turns: 6,
            supply_need: None,
            resource_blocker: None,
            upkeep: None,
            improvement: None,
            wonder: None,
        }];
        view.cities = cities.into();

        let mut mem = WinPlanMemory::default();
        let refined = refine_turn(&mut mem, &view, Vec::new());
        assert!(
            refined.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city,
                    item: ProductionItem::Building {
                        building: BuildingKind::Walls
                    }
                } if *city == CityId(1)
            )),
            "expected emergency Walls buy on threatened frontier city: {refined:?}"
        );
    }

    #[test]
    fn emergency_walls_buy_skips_at_four_hexes_without_close_threat() {
        use legatum_core::CityId;
        use legatum_core::economy::CityYields;
        use legatum_core::view::ProductionOption;

        // Enemy is at distance 4 from city (outside the 3-hex close-threat radius).
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(5, 5), 5)
            .city(2, ENEMY, Hex::new(15, 5), 4)
            .unit(20, ENEMY, UnitKind::Pikeman, Hex::new(9, 5))
            .build();
        view.turn = 45;
        let mut econ = (*view.economy).clone();
        econ.gold = 260;
        econ.gold_per_turn.total = 12;
        view.economy = econ.into();
        let mut cities = (*view.cities).clone();
        let detail = cities[0].detail.as_mut().expect("own city detail");
        detail.options = vec![ProductionOption {
            item: ProductionItem::Building {
                building: BuildingKind::Walls,
            },
            cost: 60,
            production_stored: 0,
            production_banked: 0,
            buy_cost: Some(150),
            buy_blocker: None,
            buy_block: None,
            buy_quote: None,
            yields: CityYields::empty(),
            turns: 6,
            supply_need: None,
            resource_blocker: None,
            upkeep: None,
            improvement: None,
            wonder: None,
        }];
        view.cities = cities.into();

        let mut mem = WinPlanMemory::default();
        let refined = refine_turn(&mut mem, &view, Vec::new());
        assert!(
            !refined.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city,
                    item: ProductionItem::Building {
                        building: BuildingKind::Walls
                    }
                } if *city == CityId(1)
            )),
            "should not panic-buy Walls for a 4-hex passerby outside threatened_cities: {refined:?}"
        );
    }

    #[test]
    fn surplus_gold_buys_strategic_resource_improvement_at_peace() {
        use legatum_core::CityId;
        use legatum_core::economy::CityYields;
        use legatum_core::types::{ImprovementKind, Yields};
        use legatum_core::view::{ImprovementPreview, ProductionOption};

        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(5, 5), 5)
            .city(2, ENEMY, Hex::new(15, 5), 4)
            .build();
        view.turn = 45;
        let mut diplo = (*view.diplomacy).clone();
        diplo.legacy = false;
        view.diplomacy = diplo.into();
        let mut econ = (*view.economy).clone();
        econ.gold = 220;
        econ.gold_per_turn.total = 15;
        view.economy = econ.into();
        let mut cities = (*view.cities).clone();
        let detail = cities[0].detail.as_mut().expect("own city detail");
        detail.options = vec![ProductionOption {
            item: ProductionItem::Improvement {
                tile: Hex::new(6, 5),
                improvement: ImprovementKind::Mine,
            },
            cost: 40,
            production_stored: 0,
            production_banked: 0,
            buy_cost: Some(90),
            buy_blocker: None,
            buy_block: None,
            buy_quote: None,
            yields: CityYields::empty(),
            turns: 4,
            supply_need: None,
            resource_blocker: None,
            upkeep: None,
            improvement: Some(ImprovementPreview {
                tile: Hex::new(6, 5),
                resource: Some(Resource::Iron),
                gain: Yields::new(0, 2, 0, 0),
                repair: false,
                upgrade: None,
            }),
            wonder: None,
        }];
        view.cities = cities.into();

        let mut mem = WinPlanMemory::default();
        let refined = refine_turn(&mut mem, &view, Vec::new());
        assert!(
            refined.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city,
                    item: ProductionItem::Improvement { tile, .. }
                } if *city == CityId(1) && *tile == Hex::new(6, 5)
            )),
            "expected strategic Iron improvement Gold buy at peace: {refined:?}"
        );
    }

    #[test]
    fn peacetime_improvement_buy_skips_during_active_distant_war() {
        use legatum_core::economy::CityYields;
        use legatum_core::types::{ImprovementKind, Yields};
        use legatum_core::view::{ImprovementPreview, ProductionOption};

        // At war with ENEMY 10 hexes away (ctx.active_wars > 0, ctx.threatened_cities == 0).
        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(5, 5), 5)
            .city(2, ENEMY, Hex::new(15, 5), 4)
            .build();
        view.turn = 45;
        let mut econ = (*view.economy).clone();
        econ.gold = 220;
        econ.gold_per_turn.total = 15;
        view.economy = econ.into();
        let mut cities = (*view.cities).clone();
        let detail = cities[0].detail.as_mut().expect("own city detail");
        detail.options = vec![ProductionOption {
            item: ProductionItem::Improvement {
                tile: Hex::new(6, 5),
                improvement: ImprovementKind::Mine,
            },
            cost: 40,
            production_stored: 0,
            production_banked: 0,
            buy_cost: Some(90),
            buy_blocker: None,
            buy_block: None,
            buy_quote: None,
            yields: CityYields::empty(),
            turns: 4,
            supply_need: None,
            resource_blocker: None,
            upkeep: None,
            improvement: Some(ImprovementPreview {
                tile: Hex::new(6, 5),
                resource: Some(Resource::Iron),
                gain: Yields::new(0, 2, 0, 0),
                repair: false,
                upgrade: None,
            }),
            wonder: None,
        }];
        view.cities = cities.into();

        let mut mem = WinPlanMemory::default();
        let refined = refine_turn(&mut mem, &view, Vec::new());
        assert!(
            !refined.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    item: ProductionItem::Improvement { .. },
                    ..
                }
            )),
            "peacetime improvement buy must not divert Gold during an active distant war: {refined:?}"
        );
    }
}
