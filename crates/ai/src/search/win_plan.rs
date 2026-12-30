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

use crate::allocation::{OperationAllocation, ProductionConstraint};
use crate::search::value_fn::PositionFeatures;
use legatum_core::diplomacy::{RelationState, TreatyKind};
use legatum_core::experiments::FactionRule;
use legatum_core::resources::Resource;
use legatum_core::rules::is_military;
use legatum_core::types::{BuildingKind, ProductionItem};
use legatum_core::{
    CityId, Faction, Order, PlayerView, TeamId, TechId, UnitClass, UnitId, UnitKind, data, goals,
};
use std::collections::BTreeSet;

/// Explicit strategic victory posture committed across turns with hysteresis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    allocation: &OperationAllocation,
) -> Vec<Order> {
    let me = view.me;
    let Some(my_pub) = view.players.iter().find(|p| p.id == me && p.alive) else {
        return orders;
    };
    let faction = my_pub.faction;
    let base = PositionFeatures::extract(view);
    let posture = memory.update(view, &base);
    let ctx = StrategicContext::from_view(view, &base);

    // 1. Value-guided tech queue aligned with committed win-plan and allocation research priority.
    refine_research(view, &base, &ctx, faction, posture, allocation, &mut orders);

    // 2. Strategic diplomacy restraint & peace-seeking when overextended or holding VP.
    refine_diplomacy(view, &base, &ctx, faction, posture, &mut orders);

    // 3. Value-guided strategic gold spending (unit upgrades + surplus high-ROI buys),
    // strictly honoring `allocation.gold_floor`, `protected_units`, and reserved production.
    refine_gold_spending(view, &base, &ctx, faction, posture, allocation, &mut orders);

    orders
}

/// Value-guided tech selection using Layer 3 value deltas, era completion, prerequisite
/// lookahead, and committed `WinPosture`.
fn refine_research(
    view: &PlayerView,
    base: &PositionFeatures,
    ctx: &StrategicContext,
    faction: Faction,
    posture: WinPosture,
    allocation: &OperationAllocation,
    orders: &mut Vec<Order>,
) {
    // Honor an operational `research_priority` whenever it is currently researchable:
    // keep it at the front of the queue and never let value scoring clobber it.
    if let Some(priority) = allocation.research_priority
        && view.research.available.iter().any(|o| o.tech == priority)
    {
        if let Some(idx) = orders
            .iter()
            .position(|o| matches!(o, Order::SetResearch { .. }))
        {
            if !matches!(orders[idx], Order::SetResearch { tech } if tech == priority) {
                orders[idx] = Order::SetResearch { tech: priority };
            }
            return;
        }
        if let Some(idx) = orders
            .iter()
            .position(|o| matches!(o, Order::SetResearchQueue { .. }))
        {
            if let Order::SetResearchQueue { techs } = &mut orders[idx]
                && techs.first() != Some(&priority)
            {
                techs.retain(|t| *t != priority);
                techs.insert(0, priority);
            }
            return;
        }
        let effective_top = view
            .research
            .queue
            .first()
            .copied()
            .or(view.research.current);
        if effective_top != Some(priority) {
            let mut queue = view.research.queue.clone();
            queue.retain(|t| *t != priority);
            queue.insert(0, priority);
            orders.push(Order::SetResearchQueue { techs: queue });
        }
        return;
    }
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
                && legatum_core::eras::in_tree(view.rule_experiments, next.tech)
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

    // Preserve Hard Mongols' Keshig tech rush, Hard Rome's Legionary/Siege tech push,
    // and Hard's air-line picks (`air_tech` / `air_offense`, #1999) so cost-divided Era 4/5
    // techs do not bury AirPower / JetEngines / GuidedMissiles.
    if (faction == Faction::Mongols
        && matches!(
            hard_top,
            Some(TechId::BronzeWorking | TechId::IronWorking | TechId::Horsemanship)
        ))
        || (faction == Faction::Rome
            && matches!(
                hard_top,
                Some(TechId::BronzeWorking | TechId::IronWorking | TechId::Mathematics)
            ))
        || matches!(
            hard_top,
            Some(
                TechId::Combustion
                    | TechId::Flight
                    | TechId::AirPower
                    | TechId::JetEngines
                    | TechId::GuidedMissiles
                    | TechId::StealthTechnology
            )
        )
    {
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
        // The live queue already matches our preferred order; drop any conflicting
        // scripted SetResearchQueue so research.rs does not flip it back next turn.
        if let Some(idx) = hard_queue_idx {
            orders.remove(idx);
        }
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
    let mongol_no_walls = view.faction_of(view.me) == Faction::Mongols
        && !view.rule_experiments.rule_off(FactionRule::MongolsNoWalls);
    let inca_no_gold = data::no_gold_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(view.me),
    );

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
                    if mongol_no_walls && building != BuildingKind::AirDefence {
                        continue;
                    }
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
                    let d_pop = if inca_no_gold {
                        u.yields.food
                    } else {
                        u.yields.food / 2
                    };
                    let d_gold = if inca_no_gold { 0 } else { u.yields.gold };
                    let proj = base.with_delta(
                        0,
                        d_pop,
                        0,
                        u.yields.science,
                        u.yields.production,
                        d_gold,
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
        let per_unit = if inca_no_gold { 180 } else { 110 };
        val += (upgrade_discount_units as i64).min(12) * per_unit;
    }

    // Industry's two technologies that unlock nothing to build: their bonus is their whole worth.
    match tech {
        TechId::ScientificMethod => {
            let science =
                view.economy.science_per_turn.total * data::SCIENTIFIC_METHOD_PERCENT / 100;
            let proj = base.with_delta(0, 0, 0, science, 0, 0, 0, 0, 0);
            val += (i64::from(proj.win_prob_bps()) - base_prob).max(0) * 18 + 200;
        }
        TechId::Penicillin => val += if mil_urgent { 420 } else { 240 },
        _ => {}
    }

    let reveals_strat = Resource::STRATEGIC
        .into_iter()
        .any(|r| legatum_core::resources::revealed_by(view.rule_experiments, r) == Some(tech));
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
    faction: Faction,
    posture: WinPosture,
    orders: &mut Vec<Order>,
) {
    // A. Veto suicidal new war declarations when already at war and not clearly stronger,
    // or when defending our own VP hold. Never veto wars against a rival in a VP hold or
    // approaching victory, and never veto a war with a same-turn attack.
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

    // B. Accept favorable peace on VP hold, losing 2+ wars, or threatened Constantinople; veto new
    // wars if Constantinople Walls <80% (earliest tier vs <75% repair in `byzantium` and <=60%
    // peace in `diplomacy`). Single pass over own cities computes `byz_cap_threatened`,
    // `active_war_danger`, and `own_cap_collapsing` without duplicating city/unit scans.
    let byz_collapse_on = faction == Faction::Byzantium
        && !view
            .rule_experiments
            .rule_off(FactionRule::ByzantiumCollapse)
        && base.own_cities >= 2;
    let mut byz_cap_threatened = false;
    let mut own_cap_collapsing = false;
    let mut active_war_danger = ctx.threatened_cities > 0;
    for c in view.cities.iter().filter(|c| c.owner == view.me) {
        let damaged_hp = c.hp * 5 < c.max_hp.max(1) * 4;
        let damaged_walls = c.walls_max_hp > 0 && c.walls_hp * 5 < c.walls_max_hp * 4;
        let min_enemy_dist = view
            .units
            .iter()
            .filter(|u| {
                u.military
                    && u.kind != UnitKind::Scout
                    && !u.owner.is_barbarian()
                    && view.at_war(view.me, u.owner)
            })
            .map(|u| u.pos.distance(c.pos))
            .min();
        if damaged_hp || damaged_walls || min_enemy_dist.is_some_and(|d| d <= 5) {
            active_war_danger = true;
        }
        if c.is_capital {
            if damaged_hp || damaged_walls || min_enemy_dist.is_some_and(|d| d <= 3) {
                own_cap_collapsing = true;
            }
            if byz_collapse_on && (damaged_walls || min_enemy_dist.is_some_and(|d| d <= 6)) {
                byz_cap_threatened = true;
            }
        }
    }
    if byz_cap_threatened {
        for o in orders.iter() {
            if let Order::DeclareWar { against, .. } = *o {
                let s = view.standings.iter().find(|s| s.team == against);
                let vp = s.map_or(0, |s| s.vp as i32);
                let threat = s.is_some_and(|s| s.victory_hold.is_some())
                    || vp + 4 >= ctx.vp_target
                    || (vp == best_rival_vp && vp >= ctx.my_vp + 3);
                if !threat && !has_same_turn_attack_against(view, orders, against) {
                    vetoed_targets.insert(against);
                }
            }
        }
        orders.retain(
            |o| !matches!(o, Order::DeclareWar { against, .. } if vetoed_targets.contains(against)),
        );
    }
    if !vetoed_targets.is_empty() {
        strip_vetoed_cross_border_moves(view, &vetoed_targets, orders);
    }
    let enemy_teams: BTreeSet<TeamId> = view
        .players
        .iter()
        .filter(|p| p.alive && p.team != view.team && view.teams_at_war(view.team, p.team))
        .map(|p| p.team)
        .collect();
    let dogpile_peace = enemy_teams.len() >= 2 && active_war_danger;
    let override_decline = byz_cap_threatened || dogpile_peace;
    let self_collapsing = ctx.threatened_cities > 0 || byz_cap_threatened || own_cap_collapsing;
    if ctx.my_hold || override_decline {
        let already_responded: BTreeSet<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::RespondToProposal {
                    proposal, accept, ..
                } if !override_decline || *accept => Some(*proposal),
                _ => None,
            })
            .collect();
        for prop in &view.diplomacy.proposals {
            if prop.kind != TreatyKind::Peace
                || prop.settlement.is_some()
                || prop.to != view.team
                || prop.from == view.team
                || already_responded.contains(&prop.id)
            {
                continue;
            }
            // Only accept free or favorable peace (proposer pays us or 0/0, no unpriced resource leases).
            if prop.gold < 0
                || prop.gold_per_turn != 0
                || prop.food_per_turn != 0
                || !prop.resources.is_empty()
            {
                continue;
            }
            let proposer_standing = view.standings.iter().find(|s| s.team == prop.from);
            let proposer_vp_threat = proposer_standing.is_some_and(|s| {
                s.victory_hold.is_some() || (s.vp as i32) + 3 >= (s.target as i32).max(1)
            }) || view
                .diplomacy
                .pact
                .as_ref()
                .is_some_and(|p| p.target == prop.from);
            if proposer_vp_threat {
                continue;
            }
            let war_rel = view
                .diplomacy
                .relations
                .iter()
                .find(|r| r.between(view.team, prop.from) && r.state == RelationState::War);
            let war_age = war_rel.map_or(0, |r| view.turn.saturating_sub(r.effective_turn));
            let we_declared = war_rel.is_some_and(|r| r.declarers.contains(&view.team));
            // Do not override a declined Peace on a fresh war we declared/voluntarily joined
            // (`age < 5`) or while caller commitment is active (pending outgoing call or recently
            // joined direct ally on the same `war_id`): victims without a recently joined ally keep
            // the multi-front override, and genuine capital or hold emergencies still escape.
            let fresh_commitment = (war_age < crate::diplomacy::FRESH_WAR_TURNS && we_declared)
                || crate::diplomacy::caller_commitment_active(view, prop.from);
            if fresh_commitment && !byz_cap_threatened && !ctx.my_hold && !own_cap_collapsing {
                continue;
            }
            let ally_endangered_by_proposer = view.diplomacy.relations.iter().any(|r| {
                r.state == RelationState::Alliance && (r.a == view.team || r.b == view.team) && {
                    let ally = if r.a == view.team { r.b } else { r.a };
                    ally != prop.from
                        && view.players.iter().any(|p| p.alive && p.team == ally)
                        && view.teams_at_war(ally, prop.from)
                        && view.cities.iter().any(|c| {
                            view.team_of(c.owner) == ally
                                && view.units.iter().any(|u| {
                                    u.military
                                        && u.kind != UnitKind::Scout
                                        && !u.owner.is_barbarian()
                                        && view.team_of(u.owner) == prop.from
                                        && (u.pos.distance(c.pos) <= 5
                                            || (c.hp * 5 < c.max_hp.max(1) * 4
                                                && u.pos.distance(c.pos) <= 6))
                                })
                        })
                }
            });
            if ally_endangered_by_proposer && !self_collapsing {
                continue;
            }
            orders.retain(
                |o| !matches!(o, Order::RespondToProposal { proposal, .. } if *proposal == prop.id),
            );
            orders.push(Order::RespondToProposal {
                proposal: prop.id,
                accept: true,
                explanation: None,
            });
        }
    }
    // Never accept Peace with a team and pledge to join a coalition pact against it on the same
    // turn: core resolves Peace first and then inserts the pledge under the new 10-turn truce,
    // causing an immediate next-turn drop-out.
    let accepted_peace_teams: BTreeSet<TeamId> = orders
        .iter()
        .filter_map(|o| match *o {
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == proposal && p.kind == TreatyKind::Peace)
                .map(|p| view.diplomacy.counterparty(p, view.team)),
            _ => None,
        })
        .collect();
    if !accepted_peace_teams.is_empty() {
        orders.retain(|o| {
            !matches!(
                o,
                Order::Coalition {
                    against,
                    join: true,
                } if accepted_peace_teams.contains(against)
            )
        });
    }
}

/// Strip `MoveUnit` / `MoveUnitPath` orders that became illegal closed-border moves because
/// `refine_diplomacy` vetoed `Order::DeclareWar { against }` for teams in `vetoed_targets`.
/// Mirrors core's `rules::units::check_known_move` / `check_known_path` border checks so legal
/// domestic, open-borders, already-at-war, and egress moves stay untouched.
fn strip_vetoed_cross_border_moves(
    view: &PlayerView,
    vetoed_targets: &BTreeSet<TeamId>,
    orders: &mut Vec<Order>,
) {
    let view_with_war = |base: &PlayerView, teams: &BTreeSet<TeamId>| -> PlayerView {
        let mut projected = base.clone();
        for r in &mut projected.diplomacy.relations {
            if (r.a == projected.team && teams.contains(&r.b))
                || (r.b == projected.team && teams.contains(&r.a))
            {
                r.state = legatum_core::diplomacy::RelationState::War;
            }
        }
        projected
    };
    let remaining_declared: BTreeSet<TeamId> = orders
        .iter()
        .filter_map(|o| match *o {
            Order::DeclareWar { against, .. } => Some(against),
            _ => None,
        })
        .collect();
    let effective = if remaining_declared.is_empty() {
        std::borrow::Cow::Borrowed(view)
    } else {
        std::borrow::Cow::Owned(view_with_war(view, &remaining_declared))
    };
    let with_vetoed = view_with_war(&effective, vetoed_targets);
    let me = view.me;
    orders.retain(|order| match order {
        Order::MoveUnit { unit, to } => {
            let Some(u) = view.units.iter().find(|u| u.id == *unit && u.owner == me) else {
                return true;
            };
            let Some(tile) = view.tile(*to).filter(|t| t.terrain.is_some()) else {
                return true;
            };
            // Core (`rules::units::validate_unit_order`) accepts a MoveUnit if legal in EITHER
            // plain `view` OR the remaining-declared-war view; checking both preserves legal
            // egress moves out of closed land even when another DeclareWar survives.
            if view.movement_path(me, u.kind, u.pos, *to).is_some()
                || effective.movement_path(me, u.kind, u.pos, *to).is_some()
            {
                return true;
            }
            let crosses_vetoed = tile.owner.is_some_and(|o| {
                vetoed_targets.contains(&view.team_of(o))
                    && !effective.passage_allowed(me, u.kind, Some(o))
            }) || with_vetoed.movement_path(me, u.kind, u.pos, *to).is_some();
            !crosses_vetoed
        }
        Order::MoveUnitPath { unit, to, path, .. } => {
            let Some(u) = view.units.iter().find(|u| u.id == *unit && u.owner == me) else {
                return true;
            };
            // Legacy mirror of pre-#3907 `rules::units::check_declared_path` (plain `view`
            // except for declared Mountain peak attacks). Core now projects valid surprise wars
            // (and their direct defensive joins) onto `MoveUnitPath`; aligning this AI filter is
            // tracked as a separate follow-up in #3894.
            let path_view: &PlayerView = if !remaining_declared.is_empty()
                && view
                    .tile(*to)
                    .is_some_and(|t| t.terrain == Some(legatum_core::Terrain::Mountains))
                && view.units.iter().any(|eu| {
                    eu.pos == *to
                        && !eu.owner.is_barbarian()
                        && remaining_declared.contains(&view.team_of(eu.owner))
                }) {
                &effective
            } else {
                view
            };
            let mut prev = u.pos;
            for &h in path {
                if !path_view.can_step_borders(me, u.kind, prev, h) {
                    let crosses_vetoed = view
                        .tile(h)
                        .and_then(|t| t.owner)
                        .is_some_and(|o| vetoed_targets.contains(&view.team_of(o)))
                        || with_vetoed.can_step_borders(me, u.kind, prev, h);
                    if crosses_vetoed {
                        return false;
                    }
                }
                prev = h;
            }
            true
        }
        _ => true,
    });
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
    faction: Faction,
    posture: WinPosture,
    allocation: &OperationAllocation,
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
    let is_swiss = faction == Faction::Switzerland;
    let hoard = goals::SWISS_HOARD_GOLD;
    let swiss_goal = is_swiss
        && crate::missions::goal_on(view, goals::GoalRule::Hoard)
        && view.faction_goal.as_ref().is_some_and(|g| g.live);
    let swiss_strict = swiss_goal
        && (view.faction_goal.as_ref().is_some_and(|g| g.done)
            || (net_gpt > 0
                && view.economy.gold + net_gpt * 35 >= hoard
                && view.standings.iter().any(|s| {
                    s.team == view.team && s.vp + crate::goal_actions::GREAT_DEED_WEIGHT >= s.target
                })));
    let swiss_peace_save = swiss_goal
        && !swiss_strict
        && ctx.active_wars == 0
        && ctx.threatened_cities == 0
        && net_gpt > 0
        && view.economy.gold >= 1_200
        && view.economy.gold + net_gpt * 40 >= hoard;
    let swiss_dec = view
        .players
        .iter()
        .find(|p| p.id == me)
        .map_or(0, |p| p.decadence_percent);
    let swiss_interest_at = |gold: i32| -> i32 {
        if !is_swiss || view.rule_experiments.rule_off(FactionRule::SwissInterest) {
            return 0;
        }
        let gross = gold.max(0) / data::SWISS_INTEREST_THRESHOLD;
        gross
            - legatum_core::economy::decadence_cut(
                legatum_core::Yields::new(0, 0, gross, 0),
                swiss_dec,
            )
            .gold
    };
    let base_interest = swiss_interest_at(view.economy.gold);
    let swiss_keeps_reserve = |orders: &[Order], after_spend: i32, extra_units: i32| -> bool {
        let switched = view
            .cities
            .iter()
            .filter(|c| c.owner == me)
            .filter_map(|c| {
                let d = c.detail.as_ref().filter(|d| d.resistance <= 0)?;
                let item = orders.iter().rev().find_map(|o| match *o {
                    Order::SetProduction { city, item } if city == c.id => Some(item),
                    _ => None,
                })?;
                let ProductionItem::Unit { unit } = item else {
                    return None;
                };
                (data::pays_upkeep(unit)
                    && d.options
                        .iter()
                        .any(|o| o.item == item && o.turns == 1 && o.resource_blocker.is_none()))
                .then_some(())
            })
            .count() as i32;
        let post_gpt = crate::funding::projected_net_gold(view, orders, extra_units + switched)
            - base_interest
            + swiss_interest_at(after_spend);
        after_spend >= hoard && after_spend + post_gpt >= hoard
    };
    let gold_floor = allocation.effective_gold_floor(net_gpt);

    // Track remaining spare strategic supply after orders already in `orders`.
    let (mut spare_supply, mut machines_spare) = if view.rule_experiments.industry {
        crate::supply::spare_after_with_machines(view, orders)
    } else {
        (
            view.supply.iter().map(|s| (s.resource, s.spare)).collect(),
            i32::MAX,
        )
    };

    let no_gold = data::no_gold_rules(view.rule_experiments.faction_rules_off, faction);

    // Part A: High-ROI strategic unit upgrades for idle / sleeping / skipped military units.
    if no_gold || available_gold > gold_floor {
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

        let air_oil_reserve = if view.rule_experiments.industry {
            crate::supply_value::industry_bomber_machines_reserve(view, orders)
        } else if view.research.known.contains(&TechId::AirPower)
            || view.research.current == Some(TechId::AirPower)
        {
            let own_bombers = view
                .aircraft
                .iter()
                .filter(|a| a.owner == me && data::is_bomber(a.kind))
                .count() as i32;
            (3 - own_bombers).max(0)
        } else {
            0
        };

        let mut candidates: Vec<(i64, i32, UnitId, Option<Resource>, bool, bool)> = Vec::new();
        for u in view.units.iter().filter(|u| u.owner == me) {
            if !is_military(u.kind) || u.kind == UnitKind::Scout || u.hp < 40 {
                continue;
            }
            if active_units.contains(&u.id) || allocation.protected_units.contains(&u.id) {
                continue;
            }
            let (Some(cost), Some(new_kind)) = (u.upgrade_cost, u.upgrade_to) else {
                continue;
            };
            if (!no_gold && cost <= 0) || u.upgrade_supply_blocker.is_some() {
                continue;
            }
            let old_s = data::unit_stats_for(faction, u.kind);
            let new_s = data::unit_stats_for(faction, new_kind);
            let gain = new_s.strength.max(new_s.ranged) - old_s.strength.max(old_s.ranged);
            if gain < 3 {
                continue;
            }
            let mut score = i64::from(gain) * 1000 / i64::from(cost.max(1));
            if matches!(
                posture,
                WinPosture::PressDomination | WinPosture::VpHoldDefense
            ) || ctx.active_wars > 0
                || ctx.threatened_cities > 0
            {
                score = score * 135 / 100;
            }
            let rules = view.rule_experiments;
            let new_oil = legatum_core::resources::unit_need_in(rules, u.kind)
                != Some(Resource::Oil)
                && legatum_core::resources::unit_need_in(rules, new_kind) == Some(Resource::Oil);
            let new_machines = rules.industry
                && !legatum_core::industry::unit_machines_need(u.kind)
                && legatum_core::industry::unit_machines_need(new_kind);
            candidates.push((score, cost, u.id, u.upgrade_need, new_oil, new_machines));
        }

        candidates
            .sort_by_key(|&(score, cost, uid, _, _, _)| (std::cmp::Reverse(score), cost, uid));

        for (_, cost, uid, need, new_oil, new_machines) in candidates {
            if !(no_gold && cost == 0)
                && (available_gold - cost < gold_floor
                    || (swiss_strict && !swiss_keeps_reserve(orders, available_gold - cost, 0)))
            {
                continue;
            }
            if new_machines && machines_spare <= air_oil_reserve {
                continue;
            }
            if let Some(res) = need {
                let spare = spare_supply.get(&res).copied().unwrap_or(0);
                let floor = if res == Resource::Oil && new_oil {
                    if view.rule_experiments.industry {
                        0
                    } else {
                        air_oil_reserve
                    }
                } else if view.rule_experiments.industry
                    && matches!(res, Resource::Iron | Resource::Coal)
                {
                    crate::supply_value::industry_building_reserve_after(view, orders, res)
                } else {
                    0
                };
                if spare <= floor {
                    continue;
                }
                spare_supply.insert(res, spare - 1);
            }
            if new_machines {
                machines_spare -= 1;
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

    // Case 1: Pressing war / VP hold defense military unit buy when army is not already dominant.
    let mil_buy_reserve = 160.max(gold_floor);
    if (matches!(
        posture,
        WinPosture::PressDomination | WinPosture::VpHoldDefense
    ) || faction == Faction::Rome)
        && (ctx.active_wars > 0 || ctx.threatened_cities > 0)
        && base.values[6] < 100
        && available_gold > mil_buy_reserve
    {
        let mut best_mil: Option<(i64, i32, CityId, ProductionItem)> = None;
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
                let use_fresh_mil = matches!(
                    faction,
                    Faction::Byzantium
                        | Faction::Rome
                        | Faction::Aztecs
                        | Faction::Germany
                        | Faction::Sparta
                        | Faction::Russia
                        | Faction::Celts
                        | Faction::India
                );
                if !is_military(unit)
                    || unit == UnitKind::Scout
                    || (faction == Faction::Russia
                        && opt.consumes_population
                        && c.population <= 4
                        && c.hp >= c.max_hp)
                    || ((is_swiss || use_fresh_mil)
                        && data::unit_era_tier(unit) + 1 < view.era_of(me))
                    || (faction == Faction::Rome
                        && base.own_cities <= 2
                        && view.turn <= 120
                        && data::unit_class(unit) == Some(UnitClass::Mounted))
                {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                let extra_units = i32::from(data::pays_upkeep(unit));
                if opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || available_gold - cost < mil_buy_reserve
                    || (swiss_strict
                        && !swiss_keeps_reserve(orders, available_gold - cost, extra_units))
                {
                    continue;
                }
                if view.rule_experiments.industry
                    && legatum_core::industry::unit_machines_need(unit)
                    && machines_spare <= 0
                {
                    continue;
                }
                if let Some(res) = opt.supply_need {
                    let floor = if view.rule_experiments.industry
                        && matches!(res, Resource::Iron | Resource::Coal)
                    {
                        crate::supply_value::industry_building_reserve_after(view, orders, res)
                    } else {
                        0
                    };
                    if spare_supply.get(&res).copied().unwrap_or(0) <= floor {
                        continue;
                    }
                }
                if opt
                    .upkeep
                    .as_ref()
                    .is_some_and(|u| u.gold_per_turn_after < -4)
                {
                    continue;
                }
                let mut power = if use_fresh_mil {
                    i64::from(legatum_core::army::fresh_value(faction, unit))
                } else {
                    let s = data::unit_stats_for(faction, unit);
                    i64::from(s.strength.max(s.ranged))
                };
                if faction == Faction::Rome
                    && base.own_cities < 6
                    && data::unit_class(unit) == Some(UnitClass::Melee)
                {
                    power = power * 125 / 100;
                }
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

    // Case 2: Large treasury surplus at peace -> invest in highest-ROI Science/Production building.
    let econ_buy_reserve = 220.max(gold_floor);
    let techs_done = view.research.current.is_none() && view.research.available.is_empty();
    let germ_goal_open =
        faction == Faction::Germany && view.faction_goal.as_ref().is_some_and(|g| !g.done);
    let india_goal_open = faction == Faction::India
        && view.turn >= 120
        && view.faction_goal.as_ref().is_some_and(|g| !g.done);
    if available_gold
        >= if germ_goal_open || india_goal_open {
            260
        } else {
            380
        }
        && ctx.threatened_cities == 0
    {
        let base_prob = i64::from(base.win_prob_bps());
        let mut best_bldg: Option<(i64, i32, CityId, ProductionItem)> = None;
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
                let germ_forge_rush = germ_goal_open
                    && matches!(building, BuildingKind::Forge | BuildingKind::Workshop);
                let india_office_rush = india_goal_open && building == BuildingKind::Market;
                let industry_factory_rush = view.rule_experiments.industry
                    && building == BuildingKind::Factory
                    && view
                        .industry
                        .as_ref()
                        .is_none_or(|ind| ind.factory_cities.len() < 3);
                // Don't buy what the city is already building (except goal prerequisite rushes),
                // and never buy an item that collides with an active city production reservation.
                let collides_reservation = match allocation.reserved_production_cities.get(&c.id) {
                    Some(ProductionConstraint::Item(req)) => *req == opt.item,
                    Some(ProductionConstraint::Preserve) => detail.producing == Some(opt.item),
                    None => false,
                };
                if collides_reservation
                    || (detail.producing == Some(opt.item)
                        && !germ_forge_rush
                        && !india_office_rush
                        && !industry_factory_rush)
                {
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
                    || ((swiss_strict || swiss_peace_save)
                        && !swiss_keeps_reserve(orders, available_gold - cost, 0))
                {
                    continue;
                }
                let stats = if view.rule_experiments.industry {
                    view.rule_experiments.building_stats_for(faction, building)
                } else {
                    data::building_stats_for(faction, building)
                };
                if stats.yields.science <= 0
                    && stats.yields.production <= 0
                    && !india_office_rush
                    && !industry_factory_rush
                {
                    continue;
                }
                if is_swiss && techs_done && stats.yields.production <= 0 && !industry_factory_rush
                {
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
                if delta_bps < 4 && !india_office_rush && !industry_factory_rush {
                    continue;
                }
                let mut roi = delta_bps.max(if india_office_rush || industry_factory_rush {
                    12
                } else {
                    0
                }) * 1000
                    / i64::from(cost.max(1));
                if germ_forge_rush || india_office_rush || industry_factory_rush {
                    roi *= 3;
                }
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
                team: TeamId(1),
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
            against: TeamId(1),
            breach: false,
        }];
        let refined = refine_turn(&mut mem, &view, orders, &OperationAllocation::default());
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
                team: TeamId(1),
                members: vec![ENEMY],
                vp: 18,
                target: 20,
                victory_hold: None,
            },
        ]
        .into();
        let mut mem = WinPlanMemory::default();
        let orders = vec![Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }];
        let refined = refine_turn(&mut mem, &view, orders, &OperationAllocation::default());
        assert!(
            refined
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == TeamId(1))),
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
            .faction(Faction::Byzantium)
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
            city: CityId(2),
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
            vec![Order::BuyCity { city: CityId(2) }],
            &OperationAllocation::default(),
        );
        assert!(orders.contains(&Order::BuyCity { city: CityId(2) }));
        assert!(
            !orders.contains(&Order::UpgradeUnit { unit: UnitId(7) }),
            "{orders:?}"
        );
    }

    #[test]
    fn swiss_gold_spending_protects_reserve_and_skips_obsolete_and_post_tech_buys() {
        use goals::FactionGoalView;
        use legatum_core::{BuildingKind, CityId, Faction};

        let make_opt = |tpl: &legatum_core::view::ProductionOption, item, cost, turns| {
            let mut o = tpl.clone();
            o.item = item;
            o.buy_cost = Some(cost);
            o.turns = turns;
            o.buy_block = None;
            o.resource_blocker = None;
            o.supply_need = None;
            o.upkeep = None;
            o
        };
        let goal = |value, done| {
            Some(FactionGoalView {
                value,
                target: goals::SWISS_HOARD_GOLD,
                label: String::new(),
                live: true,
                done,
            })
        };

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::Switzerland)
            .gold(3_000)
            .city(1, ME, Hex::new(4, 5), 8)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .unit(7, ME, UnitKind::Spearman, Hex::new(5, 5))
            .unit(8, ME, UnitKind::Spearman, Hex::new(5, 6))
            .build();
        crate::fixture::begin_great_deed(&mut view);
        view.turn = 220;
        view.diplomacy.legacy = false;
        view.economy.gold_per_turn.total = 100;
        let tpl = view.cities[0].detail.as_ref().unwrap().options[0].clone();
        let factory = ProductionItem::Building {
            building: BuildingKind::Factory,
        };
        let inf = ProductionItem::Unit {
            unit: UnitKind::Infantry,
        };
        view.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, factory, 200, 5)];
        let mut mem = WinPlanMemory::default();

        let upg = |mem: &mut WinPlanMemory, v: &mut PlayerView, cost, incoming: &[Order]| {
            let u = v.units.iter_mut().find(|u| u.id == UnitId(7)).unwrap();
            u.upgrade_cost = Some(cost);
            u.upgrade_to = Some(UnitKind::Pikeman);
            refine_turn(mem, v, incoming.to_vec(), &OperationAllocation::default())
                .contains(&Order::UpgradeUnit { unit: UnitId(7) })
        };
        let buys = |mem: &mut WinPlanMemory, v: &PlayerView, item| {
            refine_turn(mem, v, Vec::new(), &OperationAllocation::default()).contains(
                &Order::BuyItem {
                    city: CityId(1),
                    item,
                },
            )
        };

        // 1. Live-goal off/on control: SwissGoal off buys Factory; live pending Reserve holds it.
        view.faction_goal = None;
        assert!(buys(&mut mem, &view, factory));
        view.faction_goal = goal(3_000, false);
        assert!(!buys(&mut mem, &view, factory));

        // 2. Post-spend interest drop: 5,201 Gold, -1 GPT -> 200 blocked (4,998), 198 allowed (5,000).
        view.economy.gold = 5_201;
        view.economy.gold_per_turn.total = -1;
        view.faction_goal = goal(5_201, true);
        assert!(!upg(&mut mem, &mut view, 200, &[]));
        assert!(upg(&mut mem, &mut view, 198, &[]));

        // 2b. Inherited military BuyItem: 5,504 Gold, +4 GPT, 300-Gold Infantry (+3 upkeep) ->
        //     203-Gold upgrade blocked (4,997), 200-Gold upgrade allowed (5,000).
        view.economy.gold = 5_504;
        view.economy.gold_per_turn.total = 4;
        view.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, inf, 300, 5)];
        let buy_in = [Order::BuyItem {
            city: CityId(1),
            item: inf,
        }];
        assert!(!upg(&mut mem, &mut view, 203, &buy_in));
        assert!(upg(&mut mem, &mut view, 200, &buy_in));

        // 2c. Switched-in 1-turn paid unit via SetProduction: 5,204 Gold, +1 GPT (52 interest),
        //     banked Infantry at turns==1 (+3 upkeep -> -2 projected, -4 post-interest): 203 blocked
        //     (4,997), 200 allowed (5,000).
        view.economy.gold = 5_204;
        view.economy.gold_per_turn.total = 1;
        view.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, inf, 300, 1)];
        let switch_in = [Order::SetProduction {
            city: CityId(1),
            item: inf,
        }];
        assert!(!upg(&mut mem, &mut view, 203, &switch_in));
        assert!(upg(&mut mem, &mut view, 200, &switch_in));

        // 3. Wartime military buy upkeep + obsolete Era-1 Spearman filter (with non-Swiss control).
        let mut war = ViewBuilder::new(20, 14)
            .faction(Faction::Switzerland)
            .gold(5_201)
            .city(1, ME, Hex::new(4, 5), 8)
            .city(2, ENEMY, Hex::new(10, 5), 6)
            .unit(9, ENEMY, UnitKind::Infantry, Hex::new(8, 5))
            .unit(10, ME, UnitKind::Infantry, Hex::new(1, 1))
            .unit(11, ME, UnitKind::Infantry, Hex::new(1, 2))
            .build();
        crate::fixture::begin_great_deed(&mut war);
        war.turn = 220;
        war.diplomacy.legacy = true;
        war.economy.gold_per_turn.total = 2;
        war.standings = vec![TeamStanding {
            team: war.team,
            members: vec![ME],
            vp: 20,
            target: 20,
            victory_hold: Some(VictoryHold {
                turns_held: 2,
                turns_needed: 5,
            }),
        }]
        .into();
        war.players.iter_mut().find(|p| p.id == ME).unwrap().era = 4;
        war.faction_goal = goal(5_201, true);
        let mut war_mem = WinPlanMemory::default();
        war.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, inf, 200, 5)];
        assert!(!buys(&mut war_mem, &war, inf));
        war.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, inf, 197, 5)];
        assert!(buys(&mut war_mem, &war, inf));

        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        war.economy.gold = 1_500;
        war.economy.gold_per_turn.total = 40;
        war.faction_goal = goal(1_500, false);
        war.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, spear, 150, 2)];
        assert!(!buys(&mut war_mem, &war, spear));
        war.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Athens;
        assert!(buys(&mut war_mem, &war, spear));

        // 4. Post-tech pure-Science ResearchLab filter (with non-Swiss control).
        let lab = ProductionItem::Building {
            building: BuildingKind::ResearchLab,
        };
        view.economy.gold = 1_500;
        view.economy.gold_per_turn.total = 40;
        view.faction_goal = goal(1_500, false);
        view.research.current = None;
        view.research.available.clear();
        view.units.clear();
        view.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, lab, 200, 5)];
        assert!(!buys(&mut mem, &view, lab));
        view.players
            .iter_mut()
            .find(|p| p.id == ME)
            .unwrap()
            .faction = Faction::Germany;
        assert!(buys(&mut mem, &view, lab));

        // 5. Germany queued Workshop rush-buy fires only when Ruhr Foundries is pending (not done/disabled).
        let ws = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let mut gview = view.clone();
        gview.economy.gold = 350;
        gview.cities[0].detail.as_mut().unwrap().producing = Some(ws);
        gview.cities[0].detail.as_mut().unwrap().options = vec![make_opt(&tpl, ws, 100, 3)];
        gview.faction_goal = goal(4, false);
        assert!(buys(&mut mem, &gview, ws));
        gview.faction_goal = goal(4, true);
        assert!(!buys(&mut mem, &gview, ws));
        gview.faction_goal = None;
        assert!(!buys(&mut mem, &gview, ws));
    }

    #[test]
    fn refine_research_strips_conflicting_queue_when_view_matches() {
        use legatum_core::TechId;

        let mut view = ViewBuilder::new(20, 14)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .known_techs(&[])
            .build();
        view.turn = 20;
        view.research
            .available
            .retain(|o| matches!(o.tech, TechId::Writing | TechId::Masonry));
        assert_eq!(view.research.available.len(), 2);
        for opt in &mut view.research.available {
            opt.cost.total = if opt.tech == TechId::Writing { 40 } else { 200 };
        }

        let scripted = Order::SetResearchQueue {
            techs: vec![TechId::Masonry, TechId::Writing],
        };
        let mut mem = WinPlanMemory::default();

        // Turn T: view.research.queue is empty; win_plan overrides scripted order to [Writing, Masonry].
        let t1 = refine_turn(
            &mut mem,
            &view,
            vec![scripted.clone()],
            &OperationAllocation::default(),
        );
        let chosen = t1
            .iter()
            .find_map(|o| match o {
                Order::SetResearchQueue { techs } => Some(techs.clone()),
                _ => None,
            })
            .expect("win_plan should override scripted research queue on turn T");
        assert_eq!(chosen, vec![TechId::Writing, TechId::Masonry]);

        // Turn T+1: view.research.queue already matches win_plan's choice, while scripted
        // research.rs emits its conflicting SetResearchQueue again. win_plan must strip the
        // conflicting order so the live queue is preserved instead of ping-ponging.
        view.turn = 21;
        view.research.queue = chosen;
        view.research.current = Some(TechId::Writing);
        view.research.progress = 10;
        view.research.turns_left = Some(5);

        let t2 = refine_turn(
            &mut mem,
            &view,
            vec![scripted],
            &OperationAllocation::default(),
        );
        assert!(
            !t2.iter()
                .any(|o| matches!(o, Order::SetResearchQueue { .. })),
            "conflicting scripted SetResearchQueue must be removed when view.research.queue already matches: {t2:?}"
        );
    }

    #[test]
    fn hard_mongols_win_plan_research_and_multi_front_peace_controls() {
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, Relation, RelationState};
        use legatum_core::{Faction, PlayerId};

        let mut rv = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .known_techs(&[TechId::BronzeWorking, TechId::IronWorking])
            .city(1, ME, Hex::new(4, 6), 4)
            .build();
        rv.turn = 20;
        let kept = refine_turn(
            &mut WinPlanMemory::default(),
            &rv,
            vec![Order::SetResearchQueue {
                techs: vec![TechId::Horsemanship, TechId::Writing],
            }],
            &OperationAllocation::default(),
        );
        assert!(
            matches!(kept.first(), Some(Order::SetResearchQueue { techs }) if techs.first() == Some(&TechId::Horsemanship))
        );

        let e2 = PlayerId(3);
        let mut dv = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(1, ME, Hex::new(4, 6), 5)
            .city(10, ENEMY, Hex::new(14, 6), 5)
            .city(11, e2, Hex::new(14, 12), 5)
            .unit(90, ENEMY, UnitKind::Cataphract, Hex::new(6, 6))
            .build();
        let mut p2 = dv.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
        (p2.id, p2.team, dv.turn, dv.diplomacy.legacy) = (e2, TeamId(3), 85, false);
        dv.players.push(p2);
        let (me_t, t1, t2) = (dv.team, dv.team_of(ENEMY), dv.team_of(e2));
        dv.diplomacy.relations = [t1, t2]
            .map(|o| Relation {
                a: me_t.min(o),
                b: me_t.max(o),
                state: RelationState::War,
                effective_turn: 70,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![o],
            })
            .into();
        *dv.standings = [(me_t, ME), (t1, ENEMY), (t2, e2)]
            .map(|(team, p)| TeamStanding {
                team,
                members: vec![p],
                vp: 2,
                target: 10,
                victory_hold: None,
            })
            .into();
        let pid = ProposalId(77);
        dv.diplomacy.proposals.push(PeaceProposal {
            settlement: None,
            explanation: None,
            id: pid,
            kind: TreatyKind::Peace,
            from: t2,
            to: me_t,
            proposer: e2,
            created_turn: 85,
            respond_by: 90,
            relation_version: 1,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![t2],
            needs: vec![me_t],
            required_teams: vec![t2, me_t],
        });
        let decline = vec![Order::RespondToProposal {
            proposal: pid,
            accept: false,
            explanation: None,
        }];
        let accepted = |v: &PlayerView| {
            refine_turn(
                &mut WinPlanMemory::default(),
                v,
                decline.clone(),
                &OperationAllocation::default(),
            )
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid))
        };
        assert!(accepted(&dv), "2-front war overrides prior decline");
        let mut hold_v = dv.clone();
        hold_v.standings[2].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 5,
        });
        assert!(!accepted(&hold_v), "VP-hold proposer stays declined");
        let mut one_v = dv.clone();
        one_v.diplomacy.relations.retain(|r| r.between(me_t, t2));
        assert!(!accepted(&one_v), "1v1 war control keeps prior decline");

        // Regression (#4101): when win_plan flips a declined Peace from a 3-VP leader (5/10 VP vs
        // 2 and 1, below near-victory exemption) into Accept, any same-turn Coalition join against
        // that proposer must be stripped so Accept Peace and Coalition Join never coexist.
        let mut leader_v = dv.clone();
        *leader_v.standings = [(me_t, ME, 2), (t1, ENEMY, 1), (t2, e2, 5)]
            .map(|(team, p, vp)| TeamStanding {
                team,
                members: vec![p],
                vp,
                target: 10,
                victory_hold: None,
            })
            .into();
        let out = refine_turn(
            &mut WinPlanMemory::default(),
            &leader_v,
            vec![
                Order::RespondToProposal {
                    proposal: pid,
                    accept: false,
                    explanation: None,
                },
                Order::Coalition {
                    against: t2,
                    join: true,
                },
                Order::Coalition {
                    against: t1,
                    join: true,
                },
            ],
            &OperationAllocation::default(),
        );
        assert!(
            out.iter().any(|o| matches!(
                o,
                Order::RespondToProposal {
                    proposal,
                    accept: true,
                    ..
                } if *proposal == pid
            )),
            "two-front win_plan flips Peace from 5/10 VP proposer to Accept: {out:?}"
        );
        assert!(
            !out.iter().any(|o| matches!(
                o,
                Order::Coalition {
                    against,
                    join: true,
                } if *against == t2
            )),
            "same-turn Coalition join against accepted Peace proposer must be dropped: {out:?}"
        );
        assert!(
            out.iter().any(|o| matches!(
                o,
                Order::Coalition {
                    against,
                    join: true,
                } if *against == t1
            )),
            "Coalition join against an unrelated team must stay intact: {out:?}"
        );
    }

    #[test]
    fn hard_rome_win_plan_research_and_dogpile_peace_controls() {
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, Relation, RelationState};
        use legatum_core::{Faction, PlayerId};

        let mut rv = ViewBuilder::new(24, 16)
            .faction(Faction::Rome)
            .known_techs(&[TechId::BronzeWorking])
            .city(1, ME, Hex::new(4, 6), 4)
            .build();
        rv.turn = 20;
        let kept = refine_turn(
            &mut WinPlanMemory::default(),
            &rv,
            vec![Order::SetResearchQueue {
                techs: vec![TechId::IronWorking, TechId::Writing],
            }],
            &OperationAllocation::default(),
        );
        assert!(
            matches!(kept.first(), Some(Order::SetResearchQueue { techs }) if techs.first() == Some(&TechId::IronWorking)),
            "Rome IronWorking push must survive win_plan::refine_research: {kept:?}"
        );

        let e2 = PlayerId(3);
        let mut dv = ViewBuilder::new(24, 16)
            .faction(Faction::Rome)
            .city(1, ME, Hex::new(4, 6), 5)
            .city(10, ENEMY, Hex::new(14, 6), 5)
            .city(11, e2, Hex::new(14, 12), 5)
            .unit(90, ENEMY, UnitKind::Cataphract, Hex::new(6, 6))
            .build();
        let mut p2 = dv.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
        (p2.id, p2.team, dv.turn, dv.diplomacy.legacy) = (e2, TeamId(3), 85, false);
        dv.players.push(p2);
        let (me_t, t1, t2) = (dv.team, dv.team_of(ENEMY), dv.team_of(e2));
        dv.diplomacy.relations = [t1, t2]
            .map(|o| Relation {
                a: me_t.min(o),
                b: me_t.max(o),
                state: RelationState::War,
                effective_turn: 70,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![o],
            })
            .into();
        *dv.standings = [(me_t, ME), (t1, ENEMY), (t2, e2)]
            .map(|(team, p)| TeamStanding {
                team,
                members: vec![p],
                vp: 2,
                target: 10,
                victory_hold: None,
            })
            .into();
        let pid = ProposalId(88);
        dv.diplomacy.proposals.push(PeaceProposal {
            settlement: None,
            explanation: None,
            id: pid,
            kind: TreatyKind::Peace,
            from: t2,
            to: me_t,
            proposer: e2,
            created_turn: 85,
            respond_by: 90,
            relation_version: 1,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![t2],
            needs: vec![me_t],
            required_teams: vec![t2, me_t],
        });
        let decline = vec![Order::RespondToProposal {
            proposal: pid,
            accept: false,
            explanation: None,
        }];
        let accepted = |v: &PlayerView| {
            refine_turn(
                &mut WinPlanMemory::default(),
                v,
                decline.clone(),
                &OperationAllocation::default(),
            )
                .iter()
                .any(|o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid))
        };
        assert!(
            accepted(&dv),
            "2-front war overrides prior decline for Rome"
        );
        let mut hold_v = dv.clone();
        hold_v.standings[2].victory_hold = Some(VictoryHold {
            turns_held: 1,
            turns_needed: 5,
        });
        assert!(!accepted(&hold_v), "VP-hold proposer stays declined");
        let mut one_v = dv.clone();
        one_v.diplomacy.relations.retain(|r| r.between(me_t, t2));
        assert!(!accepted(&one_v), "1v1 war control keeps prior decline");
    }

    #[test]
    fn dogpile_peace_parity_settlement_same_team_neutral_leader_pact_and_ally_guards() {
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, Relation, RelationState};
        use legatum_core::{CityId, Faction, PlayerId};

        let make_base = |faction: Faction| {
            let e2 = PlayerId(3);
            let mut dv = ViewBuilder::new(28, 18)
                .faction(faction)
                .city(1, ME, Hex::new(4, 6), 5)
                .city(10, ENEMY, Hex::new(14, 6), 5)
                .city(11, e2, Hex::new(14, 12), 5)
                .unit(90, ENEMY, UnitKind::Cataphract, Hex::new(6, 6))
                .build();
            let mut p2 = dv.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
            (p2.id, p2.team, dv.turn, dv.diplomacy.legacy) = (e2, TeamId(3), 85, false);
            dv.players.push(p2);
            let (me_t, t1, t2) = (dv.team, dv.team_of(ENEMY), dv.team_of(e2));
            dv.diplomacy.relations = [t1, t2]
                .map(|o| Relation {
                    a: me_t.min(o),
                    b: me_t.max(o),
                    state: RelationState::War,
                    effective_turn: 70,
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(1),
                    declarers: vec![o],
                })
                .into();
            *dv.standings = [(me_t, ME), (t1, ENEMY), (t2, e2)]
                .map(|(team, p)| TeamStanding {
                    team,
                    members: vec![p],
                    vp: 2,
                    target: 10,
                    victory_hold: None,
                })
                .into();
            let pid = ProposalId(99);
            dv.diplomacy.proposals.push(PeaceProposal {
                settlement: None,
                explanation: None,
                id: pid,
                kind: TreatyKind::Peace,
                from: t2,
                to: me_t,
                proposer: e2,
                created_turn: 85,
                respond_by: 90,
                relation_version: 1,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![t2],
                needs: vec![me_t],
                required_teams: vec![t2, me_t],
            });
            (dv, pid)
        };

        let accepted = |v: &PlayerView, pid: ProposalId, with_prior_decline: bool| {
            let init = if with_prior_decline {
                vec![Order::RespondToProposal {
                    proposal: pid,
                    accept: false,
                    explanation: None,
                }]
            } else {
                Vec::new()
            };
            refine_turn(
                &mut WinPlanMemory::default(),
                v,
                init,
                &OperationAllocation::default(),
            )
            .iter()
            .any(|o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid))
        };

        // 1. Athens & Egypt parity (previously omitted from hardcoded 11-faction list).
        for fac in [Faction::Athens, Faction::Egypt] {
            let (dv, pid) = make_base(fac);
            assert!(
                accepted(&dv, pid, true),
                "{fac:?} must share dogpile_peace parity on a genuine 2-team war"
            );
        }

        // 2. Limited Wars settlement (`prop.settlement.is_some()`) is NEVER silently accepted,
        // even under `dogpile_peace`, `ctx.my_hold`, or `byz_cap_threatened`.
        let (mut dv_settle, pid) = make_base(Faction::Byzantium);
        let mut extra_city = dv_settle.cities[0].clone();
        extra_city.id = CityId(2);
        extra_city.is_capital = false;
        extra_city.pos = Hex::new(2, 10);
        dv_settle.cities.push(extra_city);
        dv_settle
            .players
            .iter_mut()
            .find(|p| p.id == ME)
            .unwrap()
            .cities = 2;
        dv_settle.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        // Verify Byzantium capital emergency accepts ordinary Peace first...
        assert!(accepted(&dv_settle, pid, true));
        // ...and skips once `settlement` is present (both with and without prior decline).
        dv_settle.diplomacy.proposals[0].settlement = Some(Default::default());
        assert!(
            !accepted(&dv_settle, pid, true),
            "settlement peace must not override prior decline"
        );
        assert!(
            !accepted(&dv_settle, pid, false),
            "settlement peace must not be auto-accepted even on VP hold + byz_cap_threatened"
        );

        // 3. Two enemy players on the SAME team count as 1 enemy team (NOT >= 2 teams).
        let (mut dv_same_team, pid) = make_base(Faction::Athens);
        let t1 = dv_same_team.team_of(ENEMY);
        dv_same_team
            .players
            .iter_mut()
            .find(|p| p.id == PlayerId(3))
            .unwrap()
            .team = t1;
        dv_same_team
            .diplomacy
            .relations
            .retain(|r| r.between(dv_same_team.team, t1));
        dv_same_team.diplomacy.proposals[0].from = t1;
        dv_same_team.diplomacy.proposals[0].consents = vec![t1];
        dv_same_team.diplomacy.proposals[0].required_teams = vec![t1, dv_same_team.team];
        assert!(
            !accepted(&dv_same_team, pid, true),
            "two players on the same enemy team must not trigger 2-team dogpile_peace"
        );

        // 4. Neutral military leader (`base.values[6] < 0`) with no active-war danger does NOT
        // trigger `dogpile_peace`.
        let (mut dv_neutral, pid) = make_base(Faction::Athens);
        dv_neutral.units.retain(|u| u.id != UnitId(90)); // remove nearby enemy threat
        for p in &mut dv_neutral.players {
            p.army = if p.id == ME { 300 } else { 150 };
        }
        let mut neutral = dv_neutral.players[1].clone();
        neutral.id = PlayerId(4);
        neutral.team = TeamId(4);
        neutral.army = 2000; // huge unrelated neutral military leader -> base.values[6] < 0
        dv_neutral.players.push(neutral);
        dv_neutral.standings.push(TeamStanding {
            team: TeamId(4),
            members: vec![PlayerId(4)],
            vp: 2,
            target: 10,
            victory_hold: None,
        });
        assert!(
            !accepted(&dv_neutral, pid, true),
            "unrelated neutral military leader must not trigger dogpile_peace without active-war danger"
        );

        // 5. Proposer that is `pact.target` is never overridden.
        let (mut dv_pact, pid) = make_base(Faction::Athens);
        dv_pact.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
            betrayal_through: None,
            target: TeamId(3),
            members: vec![dv_pact.team],
            launched: None,
            strength: 200,
            target_strength: 200,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        assert!(
            !accepted(&dv_pact, pid, true),
            "pact.target proposer must never be overridden to accept peace"
        );

        // 6. Direct ally visibly endangered by `prop.from` blocks override unless we ourselves are
        // collapsing (`ctx.threatened_cities > 0` or capital threatened).
        let (mut dv_ally, pid) = make_base(Faction::Athens);
        // Move our capital to (1, 1) (safe) and add a non-capital frontier city at (4, 6) with
        // ENEMY's unit at distance 5 (9, 6): active_war_danger=true, ctx.threatened_cities=0,
        // own_capital_threatened=false -> NOT self_collapsing.
        dv_ally.cities[0].is_capital = false;
        let mut cap = dv_ally.cities[0].clone();
        cap.id = CityId(2);
        cap.is_capital = true;
        cap.pos = Hex::new(1, 1);
        dv_ally.cities.push(cap);
        dv_ally
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(90))
            .unwrap()
            .pos = Hex::new(9, 6);
        let ally_p = PlayerId(4);
        let ally_t = TeamId(4);
        let mut ally_pub = dv_ally.players[1].clone();
        ally_pub.id = ally_p;
        ally_pub.team = ally_t;
        dv_ally.players.push(ally_pub);
        dv_ally.standings.push(TeamStanding {
            team: ally_t,
            members: vec![ally_p],
            vp: 2,
            target: 10,
            victory_hold: None,
        });
        let mut ally_city = dv_ally.cities[1].clone();
        ally_city.id = CityId(20);
        ally_city.owner = ally_p;
        ally_city.pos = Hex::new(20, 12);
        dv_ally.cities.push(ally_city);
        let mut prop_unit = dv_ally.units[0].clone();
        prop_unit.id = UnitId(91);
        prop_unit.owner = PlayerId(3); // prop.from = TeamId(3)
        prop_unit.pos = Hex::new(22, 12); // dist 2 from ally's city
        dv_ally.units.push(prop_unit);
        dv_ally.diplomacy.relations.push(Relation {
            a: dv_ally.team.min(ally_t),
            b: dv_ally.team.max(ally_t),
            state: RelationState::Alliance,
            effective_turn: 40,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
        dv_ally.diplomacy.relations.push(Relation {
            a: ally_t.min(TeamId(3)),
            b: ally_t.max(TeamId(3)),
            state: RelationState::War,
            effective_turn: 70,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(2),
            declarers: vec![TeamId(3)],
        });
        assert!(
            !accepted(&dv_ally, pid, true),
            "must not override decline to abandon a direct ally visibly endangered by prop.from"
        );
        // Once we ourselves are collapsing (`ctx.threatened_cities > 0`), override is allowed.
        dv_ally
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(90))
            .unwrap()
            .pos = Hex::new(6, 6);
        assert!(
            accepted(&dv_ally, pid, true),
            "when we ourselves are collapsing (threatened city <=3), override is permitted"
        );
    }

    #[test]
    fn inca_zero_gold_upgrade_and_mita_tech_value() {
        use Faction;
        let mut v = ViewBuilder::new(20, 20)
            .faction(Faction::Inca)
            .gold(0)
            .city(1, ME, Hex::new(4, 4), 5)
            .unit(10, ME, UnitKind::Spearman, Hex::new(4, 4))
            .build();
        v.turn = 60;
        let u = v.units.iter_mut().find(|u| u.id == UnitId(10)).unwrap();
        u.upgrade_cost = Some(0);
        u.upgrade_to = Some(UnitKind::Pikeman);
        let out = refine_turn(
            &mut WinPlanMemory::default(),
            &v,
            Vec::new(),
            &OperationAllocation::default(),
        );
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "Inca 0-Gold upgrade must fire in win_plan even at 0 Gold, got: {out:?}"
        );
        // Verify tech_intrinsic_value values Food/Prod unlocks over pure-Gold unlocks for Inca.
        let mk_unlock = |tech, building, yields| legatum_core::research::TechUnlock {
            tech,
            item: ProductionItem::Building { building },
            name: String::new(),
            cost: 50,
            cost_breakdown: Default::default(),
            buy_cost: None,
            yields,
            city_strength: 0,
            unit_strength: 0,
            unit_ranged: 0,
            unit_range: 0,
            unit_moves: 0,
            siege_bonus: 0,
            upgrade_cost: None,
            upgrade_from: None,
            predecessor: None,
            min_population: 0,
            locked_note: None,
            cities: Vec::new(),
        };
        v.research.unlocks.push(mk_unlock(
            TechId::Currency,
            BuildingKind::Market,
            legatum_core::Yields {
                gold: 6,
                ..Default::default()
            },
        ));
        v.research.unlocks.push(mk_unlock(
            TechId::Masonry,
            BuildingKind::Granary,
            legatum_core::Yields {
                food: 3,
                production: 2,
                ..Default::default()
            },
        ));
        let base = PositionFeatures::extract(&v);
        let base_prob = i64::from(base.win_prob_bps());
        let ctx = StrategicContext::from_view(&v, &base);
        let gold_val = tech_intrinsic_value(
            &v,
            &base,
            base_prob,
            &ctx,
            WinPosture::ExpandSnowball,
            TechId::Currency,
            0,
        );
        let food_val = tech_intrinsic_value(
            &v,
            &base,
            base_prob,
            &ctx,
            WinPosture::ExpandSnowball,
            TechId::Masonry,
            0,
        );
        assert!(
            food_val > gold_val,
            "Inca should value Food/Prod tech ({food_val}) above pure-Gold tech ({gold_val})"
        );
    }

    #[test]
    fn refine_research_preserves_air_power_over_cheaper_earlier_era_techs() {
        use legatum_core::TechId;

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .known_techs(&[TechId::Combustion, TechId::Flight])
            .build();
        view.turn = 130;
        let tpl = view.research.available[0].clone();
        let mut rifling = tpl.clone();
        rifling.tech = TechId::Rifling;
        rifling.cost.total = 360;
        let mut air_power = tpl;
        air_power.tech = TechId::AirPower;
        air_power.cost.total = 740;
        view.research.available = vec![rifling, air_power];

        let scripted = Order::SetResearchQueue {
            techs: vec![TechId::AirPower, TechId::Rifling],
        };
        let mut mem = WinPlanMemory::default();
        let out = refine_turn(
            &mut mem,
            &view,
            vec![scripted],
            &OperationAllocation::default(),
        );
        let top = out.iter().find_map(|o| match o {
            Order::SetResearchQueue { techs } => techs.first().copied(),
            _ => None,
        });
        assert_eq!(
            top,
            Some(TechId::AirPower),
            "win_plan must preserve Hard's AirPower pick over cheaper earlier-era tech: {out:?}"
        );
    }

    #[test]
    fn refine_gold_spending_reserves_bomber_oil_when_air_power_known() {
        use legatum_core::{Resource, TechId};

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .unit(10, ME, UnitKind::Cavalry, Hex::new(4, 5))
            .known_techs(&[TechId::Combustion, TechId::Flight, TechId::AirPower])
            .build();
        view.supply.push(legatum_core::resources::SupplyView {
            resource: Resource::Oil,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: Vec::new(),
            used: Default::default(),
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: 2,
        });
        view.turn = 140;
        view.economy.gold = 2_000;
        view.economy.gold_per_turn.total = 100;
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_to = Some(UnitKind::EarlyTank);
            u.upgrade_cost = Some(200);
            u.upgrade_need = Some(Resource::Oil);
        }
        // With 2 spare Oil and 0 Bombers, all 2 Oil are reserved for Bombers (<= 3).
        let mut mem = WinPlanMemory::default();
        let out_reserved = refine_turn(&mut mem, &view, vec![], &OperationAllocation::default());
        assert!(
            !out_reserved
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "expected Oil ground upgrade to be skipped when spare Oil <= 3 Bomber reserve: {out_reserved:?}"
        );

        // With 4 spare Oil (> 3 reserve), the ground upgrade proceeds.
        if let Some(oil) = view.supply.iter_mut().find(|s| s.resource == Resource::Oil) {
            oil.spare = 4;
            oil.supplied.total = 4;
        }
        let mut mem2 = WinPlanMemory::default();
        let out_surplus = refine_turn(&mut mem2, &view, vec![], &OperationAllocation::default());
        assert!(
            out_surplus
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "expected Oil ground upgrade to proceed when spare Oil exceeds 3 Bomber reserve: {out_surplus:?}"
        );
    }

    #[test]
    fn non_industry_russia_ablation_preserves_mill_purchase() {
        use legatum_core::experiments::FactionRule;
        use legatum_core::{BuildingKind, Yields};

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::Russia)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ENEMY, Hex::new(14, 5), 6)
            .build();
        view.rule_experiments
            .faction_rules_off
            .insert(FactionRule::RussiaZemstvo);
        view.turn = 80;
        view.economy.gold = 3_000;
        view.economy.gold_per_turn.total = 80;
        let detail = view.cities[0].detail.as_mut().unwrap();
        let mut mill = detail.options[0].clone();
        mill.item = ProductionItem::Building {
            building: BuildingKind::Mill,
        };
        mill.cost = 120;
        mill.production_stored = 0;
        mill.turns = 6;
        mill.resource_blocker = None;
        mill.supply_need = None;
        mill.buy_cost = Some(240);
        mill.buy_block = None;
        mill.upkeep = None;
        mill.consumes_population = false;
        detail.options = vec![mill];
        detail.yields.total = Yields::new(12, 8, 6, 4);

        let mut mem = WinPlanMemory::default();
        let out = refine_turn(&mut mem, &view, vec![], &OperationAllocation::default());
        assert!(
            out.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Building {
                        building: BuildingKind::Mill
                    }
                }
            )),
            "non-Industry Russia with RussiaZemstvo ablated must keep legacy Mill buy behavior: {out:?}"
        );
    }

    #[test]
    fn industry_queued_bomber_does_not_double_reserve_machines_in_win_plan() {
        use legatum_core::{Resource, TechId};

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::India)
            .city(1, ME, Hex::new(4, 5), 6)
            .city(2, ME, Hex::new(9, 5), 6)
            .city(3, ENEMY, Hex::new(16, 5), 6)
            .unit(10, ME, UnitKind::Cavalry, Hex::new(4, 5))
            .known_techs(&[TechId::Combustion, TechId::Flight, TechId::AirPower])
            .build();
        view.rule_experiments.industry = true;
        view.turn = 180;
        view.economy.gold = 2_000;
        view.economy.gold_per_turn.total = 100;
        // City 1 is already building a Bomber (reserving 1 of 2 Machines); City 2 is a working
        // Factory city with an open hangar and 1 remaining spare Machine.
        view.cities[0].detail.as_mut().unwrap().producing = Some(ProductionItem::Unit {
            unit: UnitKind::Bomber,
        });
        view.industry = Some(legatum_core::industry::IndustryView {
            steel_supply: 2,
            steel_used: 0,
            machines_supply: 2,
            machines_used: 0,
            machines_reserved: 1,
            factory_cities: vec![CityId(1), CityId(2)],
            active_corridors: Vec::new(),
            ..Default::default()
        });
        view.supply.push(legatum_core::resources::SupplyView {
            resource: Resource::Oil,
            revealed_by: None,
            revealed: true,
            supplied: legatum_core::types::Breakdown {
                total: 2,
                parts: Vec::new(),
            },
            deposits: Vec::new(),
            used: Default::default(),
            idle: Vec::new(),
            undelivered: Vec::new(),
            held: Vec::new(),
            spare: 1,
        });
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_to = Some(UnitKind::EarlyTank);
            u.upgrade_cost = Some(200);
            u.upgrade_need = Some(Resource::Oil);
        }

        let mut mem = WinPlanMemory::default();
        let out = refine_turn(&mut mem, &view, vec![], &OperationAllocation::default());
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "queued Bomber already satisfies Industry Bomber target; win_plan must allow EarlyTank upgrade with the remaining Machine: {out:?}"
        );
    }

    #[test]
    fn refine_diplomacy_strips_illegal_cross_border_moves_on_vetoed_declare_war() {
        use legatum_core::diplomacy::{Relation, RelationState};
        use legatum_core::game::spawn_unit;
        use legatum_core::state::GameSetup;
        use legatum_core::{Hex, PlayerId, TeamId, new_game, player_view};

        let mut setup = GameSetup::all_ai(42);
        setup.width = 16;
        setup.height = 12;
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut state = new_game(&setup);
        let me = PlayerId(0);
        let peace_foe = PlayerId(1);
        let war_foe = PlayerId(2);
        let me_team = state.player(me).team;
        let peace_team = state.player(peace_foe).team;
        let war_team = state.player(war_foe).team;

        // Place own capital and clean passable tiles: domestic, peace_foe closed border, war_foe.
        let base = Hex::new(6, 5);
        let domestic_from = Hex::new(5, 5);
        let domestic_to = Hex::new(4, 5);
        let peace_tile1 = Hex::new(7, 5);
        let peace_tile2 = Hex::new(7, 6);
        let peace_from2 = Hex::new(6, 6);
        let war_from = Hex::new(5, 6);
        let war_to = Hex::new(5, 7);
        for h in [
            base,
            domestic_from,
            domestic_to,
            peace_tile1,
            peace_tile2,
            peace_from2,
            war_from,
            war_to,
        ] {
            if let Some(t) = state.map.get_mut(h) {
                t.terrain = legatum_core::Terrain::Plains;
                t.river = 0;
                t.owner = Some(me);
            }
        }
        // Clear any existing units/cities off our test hexes so moves are unambiguous.
        let test_hexes = [
            base,
            domestic_from,
            domestic_to,
            peace_tile1,
            peace_tile2,
            peace_from2,
            war_from,
            war_to,
        ];
        state.units.retain(|_, u| !test_hexes.contains(&u.pos));
        for h in [peace_tile1, peace_tile2] {
            state.map.get_mut(h).unwrap().owner = Some(peace_foe);
        }
        state.map.get_mut(war_to).unwrap().owner = Some(war_foe);

        // Make sure `me` has met both teams: Peace with `peace_team`, War with `war_team`.
        let diplo = state.diplomacy.as_mut().expect("diplomacy enabled");
        diplo.relations = vec![
            Relation {
                a: me_team.min(peace_team),
                b: me_team.max(peace_team),
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: me_team.min(war_team),
                b: me_team.max(war_team),
                state: RelationState::War,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![me_team],
            },
        ];

        // Put `me` in a VictoryHold so `refine_diplomacy` deterministically vetoes DeclareWar
        // against non-VP-threat `peace_team`.
        state.turn = 30;
        state.vp_holds.insert(me_team, 2);

        let u_cross_move = spawn_unit(&mut state, me, UnitKind::Spearman, base);
        let u_cross_path = spawn_unit(&mut state, me, UnitKind::Spearman, peace_from2);
        let u_domestic = spawn_unit(&mut state, me, UnitKind::Spearman, domestic_from);
        let u_at_war = spawn_unit(&mut state, me, UnitKind::Spearman, war_from);
        for h in test_hexes {
            if let Some(idx) = state.map.index(h) {
                state.player_mut(me).explored.set(idx);
            }
        }

        let view = player_view(&state, me);
        let input_orders = vec![
            Order::DeclareWar {
                against: peace_team,
                breach: false,
            },
            Order::MoveUnit {
                unit: u_cross_move,
                to: peace_tile1,
            },
            Order::MoveUnitPath {
                unit: u_cross_path,
                to: peace_tile2,
                path: vec![peace_tile2],
                stop_on_block: false,
            },
            Order::MoveUnit {
                unit: u_domestic,
                to: domestic_to,
            },
            Order::MoveUnit {
                unit: u_at_war,
                to: war_to,
            },
        ];

        // Control sanity check: stripping DeclareWar alone leaves 2 invalid cross-border orders
        // that core rejects.
        let naive_veto: Vec<Order> = input_orders
            .iter()
            .filter(|o| !matches!(o, Order::DeclareWar { .. }))
            .cloned()
            .collect();
        let naive_refused = legatum_core::rules::validate_orders(&state, me, &naive_veto);
        assert_eq!(
            naive_refused.len(),
            2,
            "without hygiene cleanup, core must reject both cross-border moves: {naive_refused:?}"
        );

        // Treatment: refine_turn vetoes DeclareWar AND strips both illegal cross-border moves,
        // preserving legal domestic and at-war moves with 0 core validation refusals.
        let mut mem = WinPlanMemory::default();
        let out = refine_turn(
            &mut mem,
            &view,
            input_orders.clone(),
            &OperationAllocation::default(),
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == peace_team)),
            "DeclareWar against peace_team must be vetoed under VP hold: {out:?}"
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == u_cross_move)),
            "illegal cross-border MoveUnit into vetoed target must be stripped: {out:?}"
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::MoveUnitPath { unit, .. } if *unit == u_cross_path)),
            "illegal cross-border MoveUnitPath into vetoed target must be stripped: {out:?}"
        );
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, to } if *unit == u_domestic && *to == domestic_to)),
            "legal domestic MoveUnit must stay untouched: {out:?}"
        );
        assert!(
            out.iter().any(
                |o| matches!(o, Order::MoveUnit { unit, to } if *unit == u_at_war && *to == war_to)
            ),
            "legal at-war MoveUnit must stay untouched: {out:?}"
        );
        let refused = legatum_core::rules::validate_orders(&state, me, &out);
        assert!(
            refused.is_empty(),
            "post-refine_turn orders must have 0 core validation refusals: {refused:?}"
        );

        // Open Borders check: when Open Borders exists with peace_team, cross-border moves are
        // legal even after DeclareWar is vetoed, so they MUST stay untouched.
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .open_borders
            .insert((me_team.min(peace_team), me_team.max(peace_team)));
        let ob_view = player_view(&state, me);
        let out_ob = refine_turn(
            &mut WinPlanMemory::default(),
            &ob_view,
            input_orders,
            &OperationAllocation::default(),
        );
        assert!(
            out_ob
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == u_cross_move)),
            "Open Borders MoveUnit is legal and must stay untouched: {out_ob:?}"
        );
        assert!(
            out_ob
                .iter()
                .any(|o| matches!(o, Order::MoveUnitPath { unit, .. } if *unit == u_cross_path)),
            "Open Borders MoveUnitPath is legal and must stay untouched: {out_ob:?}"
        );
        assert!(
            legatum_core::rules::validate_orders(&state, me, &out_ob).is_empty(),
            "Open Borders post-refine_turn orders must be 100% valid"
        );
    }

    #[test]
    fn refine_diplomacy_preserves_legal_egress_with_surviving_declare_war() {
        use legatum_core::diplomacy::DiplomacyState;
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::state::{GameSetup, Map};
        use legatum_core::{Event, Hex, PlayerId, TeamId, player_view, resolve_turn};
        use std::collections::BTreeMap;

        // 4 teams at plain Peace: `me`, `team_x` (VP-hold threat -> DeclareWar SURVIVES),
        // `team_v` (non-threat -> DeclareWar VETOED under our own VP hold), and `team_w`
        // (untouched peaceful empire whose borders remain closed after DeclareWar(X)).
        //
        // Bottom region (`row >= 5`): owned by `team_x`, with `x_inner` -> `v_step` (owned by V)
        //   -> `open_exit1` (unowned). In plain `view`, X->V is a legal egress step. Once
        //   surprise DeclareWar(X) survives, Phase 0 opens X: `MoveUnit` still passes core's
        //   either/or validation (plain OR projected), while explicit `MoveUnitPath` from newly
        //   opened X into still-closed V is refused by BOTH validation and `resolve_turn`.
        // Top region (`row <= 4`): owned by `team_w`, with `w_inner` -> `v_step2` (owned by V)
        //   -> `open_exit2` (unowned), 3 tiles from X so `w_inner -> v_step2` remains genuine
        //   legal egress (`exits[V]=1 < exits[W]=2`) both before and after DeclareWar(X).
        let mut setup = GameSetup::all_ai(43);
        setup.width = 16;
        setup.height = 12;
        setup.players.truncate(4);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut state = blank_game(&setup, Map::new(16, 12, legatum_core::Terrain::Plains));
        let me = PlayerId(0);
        let p_x = PlayerId(1);
        let p_v = PlayerId(2);
        let p_w = PlayerId(3);
        let me_team = state.player(me).team;
        let x_team = state.player(p_x).team;
        let v_team = state.player(p_v).team;
        let w_team = state.player(p_w).team;

        // Keep one city per empire on row 11 (far from both egress regions) so every empire
        // survives turn end during `resolve_turn`, then paint remaining tiles (`row <= 4` owned
        // by `p_w`, `row >= 5` owned by `p_x`).
        state.units.clear();
        state.cities.clear();
        for (idx, owner) in [me, p_x, p_v, p_w].into_iter().enumerate() {
            let pos = Hex::from_offset(idx as i32 * 4, 11);
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
            legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new())
                .expect("keep-alive city");
        }
        for h in state.map.hexes().collect::<Vec<_>>() {
            let (_, row) = h.to_offset();
            if let Some(t) = state.map.get_mut(h) {
                t.terrain = legatum_core::Terrain::Plains;
                t.river = 0;
                if t.owner.is_none() {
                    t.owner = Some(if row <= 4 { p_w } else { p_x });
                }
            }
            if let Some(idx) = state.map.index(h) {
                state.player_mut(me).explored.set(idx);
            }
        }
        let x_inner = Hex::new(6, 5);
        let v_step = Hex::new(7, 5);
        let open_exit1 = Hex::new(8, 5);
        state.map.get_mut(v_step).unwrap().owner = Some(p_v);
        state.map.get_mut(open_exit1).unwrap().owner = None;

        let w_inner = Hex::from_offset(1, 2);
        let v_step2 = Hex::from_offset(2, 2);
        let open_exit2 = Hex::from_offset(3, 2);
        state.map.get_mut(v_step2).unwrap().owner = Some(p_v);
        state.map.get_mut(open_exit2).unwrap().owner = None;

        let mut diplo = DiplomacyState::new([me_team, x_team, v_team, w_team].into_iter());
        diplo.meet_all(&[me_team, x_team, v_team, w_team]);
        state.diplomacy = Some(diplo);
        state.turn = 30;
        // Both `me` and `x_team` in VP hold: `DeclareWar(v_team)` vetoed, `DeclareWar(x_team)` survives!
        state.vp_holds.insert(me_team, 2);
        state.vp_holds.insert(x_team, 2);

        let u_egress_move = spawn_unit(&mut state, me, UnitKind::Spearman, x_inner);
        let u_egress_path = spawn_unit(&mut state, me, UnitKind::Spearman, w_inner);

        let view = player_view(&state, me);
        assert!(
            view.can_step_borders(me, UnitKind::Spearman, x_inner, v_step),
            "sanity: X->V must be a legal egress step in plain view"
        );
        assert!(
            view.can_step_borders(me, UnitKind::Spearman, w_inner, v_step2),
            "sanity: W->V must be a legal egress step in plain view"
        );

        // Pin the X->closed V explicit-path parity contract with core resolution:
        // 1. No-declaration positive control: plain egress X->V passes validation and resolves.
        let x_to_v_path = Order::MoveUnitPath {
            unit: u_egress_move,
            to: v_step,
            path: vec![v_step],
            stop_on_block: false,
        };
        assert!(
            legatum_core::rules::validate_orders(&state, me, std::slice::from_ref(&x_to_v_path))
                .is_empty(),
            "without DeclareWar(X), X->V explicit egress must pass validation"
        );
        let (no_war_next, no_war_events) =
            resolve_turn(&state, &BTreeMap::from([(me, vec![x_to_v_path.clone()])]));
        assert!(
            !no_war_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == me)),
            "without DeclareWar(X), X->V explicit egress must resolve cleanly: {no_war_events:?}"
        );
        assert_eq!(no_war_next.units[&u_egress_move].pos, v_step);

        // 2. With surprise DeclareWar(X), Phase 0 opens X so stepping from open X into closed V
        //    is refused by BOTH validation and `resolve_turn` with "route crosses closed borders".
        let x_war_batch = vec![
            Order::DeclareWar {
                against: x_team,
                breach: false,
            },
            x_to_v_path,
        ];
        let x_war_errs = legatum_core::rules::validate_orders(&state, me, &x_war_batch);
        assert_eq!(x_war_errs.len(), 1, "{x_war_errs:?}");
        assert_eq!(x_war_errs[0].index, 1, "{x_war_errs:?}");
        assert!(
            x_war_errs[0]
                .message
                .contains("route crosses closed borders"),
            "{x_war_errs:?}"
        );
        let (x_war_next, x_war_events) = resolve_turn(&state, &BTreeMap::from([(me, x_war_batch)]));
        assert!(
            x_war_events.iter().any(|e| matches!(
                e,
                Event::OrderFailed { player, reason }
                    if *player == me && reason.contains("route crosses closed borders")
            )),
            "resolve_turn must refuse X->V explicit path once surprise war opens X: {x_war_events:?}"
        );
        assert_eq!(x_war_next.units[&u_egress_move].pos, x_inner);

        // Now verify `refine_turn` preserves BOTH legal egress orders (plain-or-projected MoveUnit
        // on X->V, and genuine still-closed MoveUnitPath on W->V) alongside surviving DeclareWar(X)
        // when DeclareWar(V) is vetoed.
        let orders = vec![
            Order::DeclareWar {
                against: x_team,
                breach: false,
            },
            Order::DeclareWar {
                against: v_team,
                breach: false,
            },
            Order::MoveUnit {
                unit: u_egress_move,
                to: v_step,
            },
            Order::MoveUnitPath {
                unit: u_egress_path,
                to: v_step2,
                path: vec![v_step2],
                stop_on_block: false,
            },
        ];
        let out = refine_turn(
            &mut WinPlanMemory::default(),
            &view,
            orders,
            &OperationAllocation::default(),
        );
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == x_team)),
            "DeclareWar against VP-hold rival X must survive: {out:?}"
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == v_team)),
            "DeclareWar against non-threat V must be vetoed: {out:?}"
        );
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, to } if *unit == u_egress_move && *to == v_step)),
            "legal egress MoveUnit out of X through V must be preserved: {out:?}"
        );
        assert!(
            out.iter()
                .any(|o| matches!(o, Order::MoveUnitPath { unit, to, .. } if *unit == u_egress_path && *to == v_step2)),
            "legal egress MoveUnitPath out of still-closed W through V must be preserved: {out:?}"
        );
        let refused = legatum_core::rules::validate_orders(&state, me, &out);
        assert!(
            refused.is_empty(),
            "preserved egress orders must be 100% valid in core: {refused:?}"
        );
        let (resolved_next, resolved_events) = resolve_turn(&state, &BTreeMap::from([(me, out)]));
        assert!(
            !resolved_events
                .iter()
                .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == me)),
            "genuinely legal W->V egress path must resolve cleanly: {resolved_events:?}"
        );
        assert_eq!(
            resolved_next.units[&u_egress_path].pos, v_step2,
            "unit in still-closed W must step onto V during resolution"
        );
    }

    #[test]
    fn refine_diplomacy_byzantium_block_b_strips_cross_border_moves() {
        use legatum_core::diplomacy::{Relation, RelationState};
        use legatum_core::game::spawn_unit;
        use legatum_core::state::GameSetup;
        use legatum_core::{CityId, Hex, PlayerId, TeamId, new_game, player_view};

        let mut setup = GameSetup::all_ai(44);
        setup.width = 16;
        setup.height = 12;
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Byzantium;
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(1);
        let mut state = new_game(&setup);
        let me = PlayerId(0);
        let foe = PlayerId(1);
        let me_team = state.player(me).team;
        let foe_team = state.player(foe).team;

        // Ensure Byzantium has >= 2 cities and Constantinople Walls < 80% HP, NO VP hold and NO
        // active wars (so Block A does NOT trigger, isolating Block B!).
        let cap = state.capital_of(me).expect("capital").clone();
        let cap_id = cap.id;
        let cap_mut = state.cities.get_mut(&cap_id).unwrap();
        cap_mut.buildings.insert(BuildingKind::Walls);
        cap_mut.walls_damage = cap_mut.walls_max_hp() / 2; // 50% < 80% triggers Block B
        let second_pos = Hex::new(3, 3);
        let mut second = cap;
        second.id = CityId(99);
        second.name = "Nicaea".into();
        second.pos = second_pos;
        second.original_capital = false;
        state.cities.insert(CityId(99), second);

        let base = Hex::new(6, 5);
        let foe_tile = Hex::new(7, 5);
        let dom_from = Hex::new(5, 5);
        let dom_to = Hex::new(4, 5);
        for h in [base, foe_tile, dom_from, dom_to] {
            if let Some(t) = state.map.get_mut(h) {
                t.terrain = legatum_core::Terrain::Plains;
                t.river = 0;
                t.owner = Some(me);
            }
            if let Some(idx) = state.map.index(h) {
                state.player_mut(me).explored.set(idx);
            }
        }
        state
            .units
            .retain(|_, u| ![base, foe_tile, dom_from, dom_to].contains(&u.pos));
        state.map.get_mut(foe_tile).unwrap().owner = Some(foe);
        state.diplomacy.as_mut().unwrap().relations = vec![Relation {
            a: me_team.min(foe_team),
            b: me_team.max(foe_team),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        }];
        state.turn = 40;
        // Make own army clearly stronger so Block A `behind_peaceful` cannot trigger.
        let u_cross = spawn_unit(&mut state, me, UnitKind::Cataphract, base);
        let u_dom = spawn_unit(&mut state, me, UnitKind::Cataphract, dom_from);
        let view = player_view(&state, me);
        let orders = vec![
            Order::DeclareWar {
                against: foe_team,
                breach: false,
            },
            Order::MoveUnit {
                unit: u_cross,
                to: foe_tile,
            },
            Order::MoveUnit {
                unit: u_dom,
                to: dom_to,
            },
        ];
        let out = refine_turn(
            &mut WinPlanMemory::default(),
            &view,
            orders,
            &OperationAllocation::default(),
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == foe_team)),
            "Byzantium Block B must veto DeclareWar when Constantinople walls < 80%: {out:?}"
        );
        assert!(
            !out.iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == u_cross)),
            "Block B veto must strip illegal cross-border MoveUnit: {out:?}"
        );
        assert!(
            out.iter().any(
                |o| matches!(o, Order::MoveUnit { unit, to } if *unit == u_dom && *to == dom_to)
            ),
            "legal domestic MoveUnit must stay untouched: {out:?}"
        );
        assert!(
            legatum_core::rules::validate_orders(&state, me, &out).is_empty(),
            "post-Block-B orders must have 0 core validation refusals"
        );
    }

    #[test]
    fn dogpile_peace_guards_fresh_chosen_wars_while_keeping_victim_and_collapse_escapes() {
        use legatum_core::diplomacy::{PeaceProposal, ProposalId, Relation, RelationState};
        use legatum_core::view::VictoryHold;
        use legatum_core::{Faction, PlayerId};

        let make_inca_two_front = |age: u32, we_declared: bool| {
            let e2 = PlayerId(3);
            let mut dv = ViewBuilder::new(24, 16)
                .faction(Faction::Inca)
                // Safe capital far from the front + frontier city with active-war enemy at dist 5.
                .city(1, ME, Hex::new(1, 1), 5)
                .city(2, ME, Hex::new(4, 6), 4)
                .city(10, ENEMY, Hex::new(14, 6), 5)
                .city(11, e2, Hex::new(14, 12), 5)
                .unit(90, ENEMY, UnitKind::Cataphract, Hex::new(9, 6))
                .build();
            dv.cities[0].is_capital = true;
            dv.cities[1].is_capital = false;
            dv.players.iter_mut().find(|p| p.id == ME).unwrap().cities = 2;
            let mut p2 = dv.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
            (p2.id, p2.team, dv.turn, dv.diplomacy.legacy) = (e2, TeamId(3), 85, false);
            dv.players.push(p2);
            let (me_t, t1, t2) = (dv.team, dv.team_of(ENEMY), dv.team_of(e2));
            dv.diplomacy.relations = [t1, t2]
                .map(|o| Relation {
                    a: me_t.min(o),
                    b: me_t.max(o),
                    state: RelationState::War,
                    effective_turn: dv.turn.saturating_sub(age),
                    guarantee_until: 0,
                    version: 1,
                    security: None,
                    war_id: Some(1),
                    declarers: if we_declared { vec![me_t] } else { vec![o] },
                })
                .into();
            *dv.standings = [(me_t, ME), (t1, ENEMY), (t2, e2)]
                .map(|(team, p)| TeamStanding {
                    team,
                    members: vec![p],
                    vp: 2,
                    target: 10,
                    victory_hold: None,
                })
                .into();
            let pid = ProposalId(101);
            dv.diplomacy.proposals.push(PeaceProposal {
                settlement: None,
                explanation: None,
                id: pid,
                kind: TreatyKind::Peace,
                from: t2,
                to: me_t,
                proposer: e2,
                created_turn: 85,
                respond_by: 90,
                relation_version: 1,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![t2],
                needs: vec![me_t],
                required_teams: vec![t2, me_t],
            });
            (dv, pid)
        };

        let accepted = |v: &PlayerView, pid: ProposalId| {
            let decline = vec![Order::RespondToProposal {
                proposal: pid,
                accept: false,
                explanation: None,
            }];
            refine_turn(
                &mut WinPlanMemory::default(),
                v,
                decline,
                &OperationAllocation::default(),
            )
            .iter()
            .any(|o| matches!(o, Order::RespondToProposal { proposal, accept: true, .. } if *proposal == pid))
        };

        // 1. Declarer (Inca fighting target + defensive ally) refuses free Peace for age < 5.
        for age in 0..5 {
            let (dv, pid) = make_inca_two_front(age, true);
            assert!(
                !accepted(&dv, pid),
                "declarer must NOT override free Peace at war age {age} < 5"
            );
        }
        // At age == 5, the fresh-war guard expires and the 2-front override applies.
        let (dv_age5, pid_age5) = make_inca_two_front(5, true);
        assert!(
            accepted(&dv_age5, pid_age5),
            "declarer 2-front override resumes at war age == 5"
        );

        // 2. Victim (enemy declared) KEEPS the 2-front override even on age == 2.
        let (dv_victim, pid_victim) = make_inca_two_front(2, false);
        assert!(
            accepted(&dv_victim, pid_victim),
            "victim must KEEP the dogpile_peace override even on age < 5"
        );

        // 3. Collapsing declarer (capital damaged < 80% HP or enemy within 3 hexes of capital)
        //    still escapes on age == 2.
        let (mut dv_collapse, pid_collapse) = make_inca_two_front(2, true);
        dv_collapse.cities[0].hp = dv_collapse.cities[0].max_hp / 2;
        assert!(
            accepted(&dv_collapse, pid_collapse),
            "collapsing declarer must still escape fresh-war guard"
        );

        // 4. Own Victory Hold declarer still escapes on age == 2.
        let (mut dv_hold, pid_hold) = make_inca_two_front(2, true);
        dv_hold.standings[0].victory_hold = Some(VictoryHold {
            turns_held: 2,
            turns_needed: 10,
        });
        assert!(
            accepted(&dv_hold, pid_hold),
            "declarer on own Victory Hold must still escape fresh-war guard"
        );

        // 5. Byzantium threatened capital declarer still escapes on age == 2.
        let (mut dv_byz, pid_byz) = make_inca_two_front(2, true);
        dv_byz.players[0].faction = Faction::Byzantium;
        dv_byz.cities[0].walls_max_hp = 100;
        dv_byz.cities[0].walls_hp = 70;
        assert!(
            accepted(&dv_byz, pid_byz),
            "Byzantium declarer with threatened capital must still escape fresh-war guard"
        );

        // 6. Caller commitment on an OLD war (age == 10): direct ally joined on matching war_id
        //    within 4 turns blocks dogpile_peace; unrelated war_id does not; collapsing capital
        //    still escapes.
        let (mut dv_caller, pid_caller) = make_inca_two_front(10, true);
        let me_t = dv_caller.team;
        let t2 = dv_caller.diplomacy.proposals[0].from;
        let ally_t = TeamId(4);
        let mut p4 = dv_caller.players[0].clone();
        p4.id = PlayerId(4);
        p4.team = ally_t;
        p4.name = "Ally".into();
        let mut ps = dv_caller.players.to_vec();
        ps.push(p4);
        dv_caller.players = ps.into();
        dv_caller.diplomacy.relations.push(Relation {
            a: me_t,
            b: ally_t,
            state: RelationState::Alliance,
            effective_turn: dv_caller.turn - 20,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
        let own_war_id = dv_caller
            .diplomacy
            .relations
            .iter()
            .find(|r| r.between(me_t, t2) && r.state == RelationState::War)
            .unwrap()
            .war_id;
        dv_caller.diplomacy.relations.push(Relation {
            a: ally_t.min(t2),
            b: ally_t.max(t2),
            state: RelationState::War,
            effective_turn: dv_caller.turn - 2,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: own_war_id,
            declarers: vec![ally_t],
        });
        assert!(
            !accepted(&dv_caller, pid_caller),
            "dogpile_peace must not override Peace when a direct ally joined matching war_id 2 turns ago"
        );
        let mut dv_unrelated = dv_caller.clone();
        dv_unrelated.diplomacy.relations.last_mut().unwrap().war_id = Some(999);
        assert!(
            accepted(&dv_unrelated, pid_caller),
            "unrelated ally war_id must not block dogpile_peace on old war"
        );
        let mut dv_caller_collapse = dv_caller.clone();
        dv_caller_collapse.cities[0].hp = dv_caller_collapse.cities[0].max_hp / 2;
        assert!(
            accepted(&dv_caller_collapse, pid_caller),
            "collapsing capital must still escape caller-commitment dogpile_peace guard"
        );
    }
}
