//! RFC #3236 Phase 1 Step 1d separate arm: `Strike::Prepare` — peace-time timing-attack
//! buildup, home unit upgrades, bounded Gold floor, and non-trespassing border staging.
//!
//! Strictly opt-in (`DecisionParams::strike_prepare == 1` or `SearchConfig::strike_prepare`
//! [`sp`], Hard only, or explicit `Operation::new_prepare(...)` from `op_opportunity_bench`).
//! Shipped Hard (`strike_prepare == 0`) and Easy/Normal never invoke this module and remain
//! 100% bit-identical to `origin/master`.
//!
//! All decisions read only `PlayerView` (fog-safe), use deterministic integer arithmetic and
//! ordered iteration (no `HashMap`), and respect `saving_for_goal()` and emergency home defense.

use crate::analysis::{city_power, defense_power, offense_power, threat_power};
use crate::composition;
use crate::operation::{Operation, OperationKind, OperationOutcome, Phase};
use crate::opportunity::legal_declaration;
use crate::plan::PlanKind;
use crate::scripted::Planner;
use legatum_core::path::find_path;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{
    AiDifficulty, AttackMode, Hex, Order, ProductionItem, TeamId, Terrain, UnitId, UnitKind, data,
    forecast_attack_mode_quiet,
};

/// Maximum turns spent in the peace-time `Phase::Prepare` buildup window.
pub(crate) const PREPARE_MAX_TURNS: u32 = 5;
/// Tighter preparation cap when the target city is actively constructing Walls.
const PREPARE_WALLS_BUILDING_TURNS: u32 = 3;
/// Cooldown turns after a Prepare abort/expiry before auto-starting another Prepare.
pub(crate) const PREPARE_COOLDOWN_TURNS: u32 = 8;
/// Total turn budget for an auto-started timing-attack operation.
const PREPARE_OP_TURNS: u32 = 24;
/// Roster recruitment radius around the target city.
const PREPARE_RADIUS: i32 = 16;
/// Maximum unit purchases permitted during `Phase::Prepare` (1-2 missing melee/siege units).
const PREPARE_MAX_BUYS: u8 = 2;
/// Maximum total purchases (Prepare + post-launch reinforcements) for a Prepare-originated strike.
const PREPARE_TOTAL_MAX_BUYS: u32 = 4;
/// Bounded Gold reserve cap in turns of gross income (with a modest absolute floor).
const PREPARE_GOLD_CAP_TURNS: i32 = 12;
const PREPARE_GOLD_MIN_CAP: i32 = 300;
/// Preferred staging ring distance around the target city (outside enemy borders).
const STAGE_MIN_RING: i32 = 3;
const STAGE_MAX_RING: i32 = 4;
const STAGE_FALLBACK_RING: i32 = 5;

/// Snapshot of a preparing strike's force readiness against its target city.
#[derive(Clone, Copy, Debug)]
struct PrepareReadiness {
    healthy_count: usize,
    melee_count: usize,
    staged_count: usize,
    siege_count: usize,
    current_power: i32,
    projected_power: i32,
    threshold: i32,
    pending_upgrades: usize,
    affordable_upgrades_now: usize,
    upgrade_gold_needed: i32,
    siege_gold_needed: i32,
    needs_siege: bool,
    can_equip_more_siege: bool,
    target_walled: bool,
}

impl PrepareReadiness {
    fn ready_to_launch(&self) -> bool {
        if self.healthy_count < 2 || self.melee_count == 0 {
            return false;
        }
        if self.affordable_upgrades_now > 0 {
            return false;
        }
        if self.needs_siege && self.can_equip_more_siege {
            return false;
        }
        let staged_goal = (self.healthy_count * 2)
            .div_ceil(3)
            .max(2)
            .min(self.healthy_count);
        self.staged_count >= staged_goal && self.current_power >= self.threshold
    }

    fn viable_on_timeout(&self) -> bool {
        if self.healthy_count < 2 || self.melee_count == 0 {
            return false;
        }
        if self.target_walled
            && self.siege_count == 0
            && self.current_power * 100 < self.threshold * 120
        {
            return false;
        }
        self.current_power * 100 >= self.threshold * 85
    }

    fn reinforced_beyond_reach(&self) -> bool {
        if self.target_walled
            && self.siege_count == 0
            && !self.can_equip_more_siege
            && self.projected_power * 100 < self.threshold * 115
        {
            return true;
        }
        self.projected_power * 100 < self.threshold * 70
    }
}

impl<'a> Planner<'a> {
    /// Whether the opt-in `Strike::Prepare` arm is enabled for this seat (Hard only).
    #[inline]
    pub(crate) fn strike_prepare_enabled(&self) -> bool {
        self.difficulty == AiDifficulty::Hard
            && (self.decisions.strike_prepare > 0
                || self.search.is_some_and(|h| h.config.strike_prepare))
    }

    /// True while a running operation is in `Phase::Prepare` targeting `team`.
    pub(crate) fn operation_preparing_against(&self, team: TeamId) -> bool {
        self.operation().is_some_and(|op| {
            op.phase == Phase::Prepare
                && matches!(op.kind, OperationKind::Strike { against, .. } if against == team)
        })
    }

    /// Abort a Prepare operation cleanly and record both the aborted peace-time target (so
    /// `diplomacy.rs::plan_diplomacy` cannot immediately fall through into the war we just
    /// aborted to prevent) and cooldown (via `end_operation`) so the empire never loops.
    pub(crate) fn abort_strike_prepare(&mut self, outcome: OperationOutcome) {
        if let Some(op) = self.campaigns.operation.as_ref()
            && op.phase == Phase::Prepare
            && let OperationKind::Strike { against, .. } = op.kind
            && matches!(
                outcome,
                OperationOutcome::PlanEnded
                    | OperationOutcome::RosterLost
                    | OperationOutcome::DeclarationBlocked
            )
        {
            self.campaigns.strike_prepare_aborted_target = Some(against);
        }
        self.end_operation(outcome);
    }

    /// True while a recently aborted `Phase::Prepare` operation suppresses voluntary `DeclareWar`
    /// on `team` (during the Prepare cooldown window or while home remains endangered/at risk).
    /// Never blocks stopping a rival victory hold.
    pub(crate) fn strike_prepare_blocks_war_against(&self, team: TeamId) -> bool {
        if self.campaigns.strike_prepare_aborted_target != Some(team) {
            return false;
        }
        let v = self.view();
        if crate::hold::rival_hold_of(v, team).is_some() {
            return false;
        }
        let on_cooldown = self
            .campaigns
            .strike_prepare_cooldown_until
            .is_some_and(|until| v.turn < until);
        on_cooldown || self.endangered() || self.any_home_city_at_risk()
    }

    /// Live Hard opt-in hook (called after `choose_plan`): convert a peace-time Campaign plan
    /// (or high-confidence peace-time timing push) into a bounded `Phase::Prepare` operation
    /// whenever home upgrades, siege prep, buys, or border staging are still needed.
    pub(crate) fn maybe_start_strike_prepare(&mut self) {
        if !self.strike_prepare_enabled() || self.fast > 0 || self.operation().is_some() {
            return;
        }
        let v = self.view();
        if self
            .campaigns
            .strike_prepare_cooldown_until
            .is_some_and(|until| v.turn < until)
        {
            return;
        }
        if self.rome_opening_active()
            || self.endangered()
            || self.any_home_city_at_risk()
            || self.saving_for_goal()
            || v.standings
                .iter()
                .any(|s| s.team == v.team && s.victory_hold.is_some())
        {
            return;
        }

        // Trigger 1: The plan layer already selected a peace-time Campaign on `target`.
        let candidate = match self.routed_plan().map(|p| &p.kind) {
            Some(PlanKind::Campaign { against, target })
                if !v.teams_at_war(v.team, *against) && legal_declaration(v, *against) =>
            {
                v.cities
                    .iter()
                    .find(|c| c.id == *target && v.team_of(c.owner) == *against)
                    .map(|city| (*against, city, true))
            }
            _ => None,
        };

        // Trigger 2: Peaceful timing opportunity where our post-prep upgraded/bought force clears
        // a nearby rival city's threshold (e.g. walled banker/neighbor) when no campaign was chosen.
        let candidate = candidate.or_else(|| self.find_timing_prepare_target());
        let Some((against, city, from_campaign)) = candidate else {
            return;
        };

        let roster = self.collect_prepare_roster(city.pos, PREPARE_RADIUS);
        if roster.is_empty() {
            return;
        }
        let target_walled = city.walls && !city.walls_breached;
        let want_buy = target_walled || roster.len() < 4;
        let readiness = self.assess_prepare_readiness(&roster, city, want_buy, 0);

        // Never enter Prepare if even the projected post-prep force is outmatched.
        if readiness.reinforced_beyond_reach() {
            return;
        }
        // If the plan layer already chose Campaign AND no home upgrades, Siege prep, or
        // force buildup are needed (e.g., an already-strong rush on an unwalled city before
        // Walls finish), do not insert an unnecessary delay — strike immediately!
        let needs_preparation = readiness.pending_upgrades > 0
            || (readiness.target_walled
                && (readiness.needs_siege || readiness.current_power < readiness.threshold))
            || readiness.current_power < readiness.threshold;
        if from_campaign && (!needs_preparation || readiness.ready_to_launch()) {
            return;
        }
        // For Trigger 2 (not already a Campaign plan), require genuine timing upside: either
        // pending upgrades/siege/buys that lift the force over threshold, or a strong staged
        // advantage with >= 2 healthy units including a melee.
        if !from_campaign {
            let has_prep_upside = readiness.pending_upgrades > 0
                || readiness.needs_siege
                || (readiness.current_power < readiness.threshold
                    && readiness.projected_power >= readiness.threshold);
            let strong_force = readiness.healthy_count >= 2
                && readiness.melee_count >= 1
                && readiness.projected_power * 100 >= readiness.threshold * 115;
            if !(strong_force
                && (has_prep_upside || readiness.staged_count < readiness.healthy_count))
            {
                return;
            }
        }

        let max_prep = if city.walls_building && !city.walls {
            PREPARE_WALLS_BUILDING_TURNS
        } else {
            PREPARE_MAX_TURNS
        };
        let mut op = Operation::new_prepare(
            against,
            city.id,
            want_buy,
            v.turn,
            PREPARE_OP_TURNS,
            PREPARE_RADIUS,
        );
        op.prepare_until = v.turn.saturating_add(max_prep);
        self.campaigns.strike_prepare_aborted_target = None;
        self.campaigns.operation = Some(op);
        self.update_roster();
        self.note_operation_took();
    }

    /// Trigger 2 helper: find the best high-value peace-time timing target within 10 hexes of
    /// home when no active Campaign plan was nominated (strictly `PlayerView`-only).
    fn find_timing_prepare_target(&self) -> Option<(TeamId, &'a CityView, bool)> {
        if self.decisions.conquest_enabled == 0
            || self.decisions.conquest_bank_goal > 0
            || self.saving_for_goal()
        {
            return None;
        }
        if (self.ctx.own_cities.len() as i32) < self.decisions.conquest_min_cities.max(2) {
            return None;
        }
        let v = self.view();
        let active_wars = v
            .standings
            .iter()
            .filter(|s| {
                s.team != v.team
                    && v.teams_at_war(v.team, s.team)
                    && v.players.iter().any(|p| p.team == s.team && p.alive)
            })
            .count();
        if active_wars >= 2 {
            return None;
        }

        let mut best: Option<(i32, TeamId, &CityView)> = None;
        for city in &v.cities {
            if city.owner.is_barbarian() || v.same_team(v.me, city.owner) {
                continue;
            }
            let against = v.team_of(city.owner);
            if v.teams_at_war(v.team, against) || !legal_declaration(v, against) {
                continue;
            }
            let home_dist = self
                .ctx
                .own_cities
                .iter()
                .map(|c| c.pos.distance(city.pos))
                .min()
                .unwrap_or(99);
            if home_dist > 10 {
                continue;
            }
            let roster = self.collect_prepare_roster(city.pos, PREPARE_RADIUS);
            if roster.len() < 3 {
                continue;
            }
            let target_walled = city.walls && !city.walls_breached;
            let readiness = self.assess_prepare_readiness(&roster, city, true, 0);
            if readiness.melee_count == 0
                || readiness.projected_power * 100 < readiness.threshold * 120
            {
                continue;
            }
            // Require a meaningful strategic prize (capital, pop >= 3, or rich rival treasury).
            let owner_gold = v
                .players
                .iter()
                .find(|p| p.id == city.owner)
                .map_or(0, |p| p.gold);
            let major_prize = city.is_capital || city.population >= 3 || owner_gold >= 1000;
            if !major_prize {
                continue;
            }
            // When already fighting one war, only open a timing attack on a major prize if
            // we have clear local superiority and zero enemy pressure near home.
            if active_wars == 1 && (readiness.projected_power * 100 < readiness.threshold * 140) {
                continue;
            }
            let score = city.population * 50
                + i32::from(city.is_capital) * 250
                + (owner_gold / 20).min(200)
                + (readiness.projected_power - readiness.threshold)
                - home_dist * 25
                - i32::from(target_walled) * 40;
            if best.is_none_or(|(b_score, _, b_city)| {
                (score, std::cmp::Reverse(city.id)) > (b_score, std::cmp::Reverse(b_city.id))
            }) {
                best = Some((score, against, city));
            }
        }
        best.map(|(_, against, city)| (against, city, false))
    }

    /// Review abort conditions for an active `Phase::Prepare` operation before plan selection.
    /// Returns `true` if the operation was aborted.
    pub(crate) fn review_strike_prepare(&mut self) -> bool {
        let Some(op) = self.operation().cloned() else {
            return false;
        };
        if op.phase != Phase::Prepare {
            return false;
        }
        let OperationKind::Strike {
            against, target, ..
        } = op.kind
        else {
            return false;
        };
        if self.endangered() || self.any_home_city_at_risk() {
            self.abort_strike_prepare(OperationOutcome::PlanEnded);
            return true;
        }
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            self.abort_strike_prepare(OperationOutcome::TargetGone);
            return true;
        };
        // If we are still at peace and war declaration is illegal for 3 turns, abort cleanly.
        if !v.teams_at_war(v.team, against)
            && !legal_declaration(v, against)
            && op.blocked_turns >= 3
        {
            self.abort_strike_prepare(OperationOutcome::DeclarationBlocked);
            return true;
        }
        if op.started {
            let roster = self.active_prepare_units(&op.roster);
            if roster.is_empty() && !self.prepare_can_buy_any(&op, city) {
                self.abort_strike_prepare(OperationOutcome::RosterLost);
                return true;
            }
            let readiness = self.assess_prepare_readiness(
                &roster,
                city,
                matches!(op.kind, OperationKind::Strike { buy: true, .. }),
                op.prepare_buys,
            );
            if readiness.reinforced_beyond_reach() {
                self.abort_strike_prepare(OperationOutcome::PlanEnded);
                return true;
            }
            if v.turn >= op.prepare_until && !readiness.viable_on_timeout() {
                self.abort_strike_prepare(OperationOutcome::PlanEnded);
                return true;
            }
        }
        false
    }

    /// Bounded Gold reserve held during `Phase::Prepare` for roster upgrades, Siege equipment,
    /// and up to 1-2 missing melee/siege buys. Respects `saving_for_goal()` and never starves
    /// emergency home defense.
    pub(crate) fn strike_prepare_reserve(&self) -> i32 {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
        {
            return 0;
        }
        let Some(op) = self.operation() else {
            return 0;
        };
        if op.phase != Phase::Prepare {
            return 0;
        }
        let OperationKind::Strike { target, buy, .. } = op.kind else {
            return 0;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return 0;
        };
        let roster = self.active_prepare_units(&op.roster);
        let readiness = self.assess_prepare_readiness(&roster, city, buy, op.prepare_buys);
        let mut bill = readiness.upgrade_gold_needed + readiness.siege_gold_needed;
        if op.prepare_buys < PREPARE_MAX_BUYS
            && (buy || readiness.target_walled || readiness.current_power < readiness.threshold)
        {
            let slots = i32::from(PREPARE_MAX_BUYS.saturating_sub(op.prepare_buys));
            if let Some(unit_cost) = self.cheapest_prepare_buy_quote(city, op.radius) {
                bill = bill.saturating_add(unit_cost.saturating_mul(slots));
            }
        }
        if bill <= 0 {
            return 0;
        }
        let gross_income = (v.economy.gold_per_turn.total + v.economy.upkeep).max(0);
        let cap = gross_income
            .saturating_mul(PREPARE_GOLD_CAP_TURNS)
            .max(PREPARE_GOLD_MIN_CAP);
        let base_floor = self.prepare_base_gold_floor();
        let spendable = (v.economy.gold - base_floor).max(0);
        bill.min(cap).min(spendable)
    }

    /// Gold floor passed into `win_plan::refine_turn_with_ops` while `Phase::Prepare` is active
    /// so Layer 1 surplus spending cannot spend Prepare's staged Gold floor down to 80-220g.
    /// Returns `0` whenever `Phase::Prepare` is inactive (zero change when `sp` is off).
    pub(crate) fn strike_prepare_win_plan_reserve(&self) -> i32 {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
        {
            return 0;
        }
        let Some(op) = self.operation() else {
            return 0;
        };
        if op.phase != Phase::Prepare {
            return 0;
        }
        let OperationKind::Strike { target, buy, .. } = op.kind else {
            return 0;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return 0;
        };
        let base_floor = self.prepare_base_gold_floor();
        let roster = self.active_prepare_units(&op.roster);
        let target_walled = city.walls && !city.walls_breached;
        let mut spendable = (self.gold_left - base_floor).max(0);
        let mut spare_iron = self.prepare_iron_spare();
        let mut bill = 0i32;

        // Count only remaining Prepare upgrades/Siege equips not already ordered this turn.
        for u in &roster {
            let upgraded_now = self
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == u.id));
            if !upgraded_now
                && u.upgrade_to.is_some()
                && u.upgrade_supply_blocker.is_none()
                && self.upgrade_gains(u)
                && self.upgrade_supply_worth(u)
                && !self.bomber_oil_blocks_upgrade(u)
            {
                let cost = u
                    .upgrade_cost
                    .or_else(|| u.upgrade_breakdown.as_ref().map(|b| b.total))
                    .unwrap_or(i32::MAX);
                if cost <= spendable {
                    bill = bill.saturating_add(cost);
                    spendable -= cost;
                }
            }
            let sieged_now = self
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeSiege { unit } if *unit == u.id));
            if !sieged_now
                && target_walled
                && self.siege_useful()
                && !data::has_siege(u.kind, u.siege)
                && spare_iron > 0
                && let Some(offer) = u.siege_offer.as_ref().filter(|o| o.blocker.is_none())
            {
                let price = offer.price.total.max(0);
                if price <= spendable {
                    bill = bill.saturating_add(price);
                    spendable -= price;
                    spare_iron -= 1;
                }
            }
        }
        if op.prepare_buys < PREPARE_MAX_BUYS {
            let readiness = self.assess_prepare_readiness(&roster, city, buy, op.prepare_buys);
            if buy || readiness.target_walled || readiness.current_power < readiness.threshold {
                let slots = i32::from(PREPARE_MAX_BUYS.saturating_sub(op.prepare_buys));
                if let Some(unit_cost) = self.cheapest_prepare_buy_quote(city, op.radius) {
                    bill = bill.saturating_add(unit_cost.saturating_mul(slots));
                }
            }
        }
        if bill <= 0 {
            return 0;
        }
        let gross_income = (v.economy.gold_per_turn.total + v.economy.upkeep).max(0);
        let cap = gross_income
            .saturating_mul(PREPARE_GOLD_CAP_TURNS)
            .max(PREPARE_GOLD_MIN_CAP);
        let remaining_spendable = (self.gold_left - base_floor).max(0);
        let reserved = bill.min(cap).min(remaining_spendable);
        if reserved > 0 {
            base_floor.saturating_add(reserved)
        } else {
            0
        }
    }

    /// Bounded post-launch Gold reserve for a Prepare-originated `buy: true` strike (at most
    /// one era-current reinforcement quote above `prepare_base_gold_floor()`, never locking 100%
    /// of treasury).
    pub(crate) fn strike_prepare_post_launch_reserve(&self, op: &Operation) -> i32 {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
            || op.log.bought >= PREPARE_TOTAL_MAX_BUYS
        {
            return 0;
        }
        let OperationKind::Strike { target, .. } = op.kind else {
            return 0;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return 0;
        };
        let Some(unit_cost) = self.cheapest_prepare_buy_quote(city, op.radius) else {
            return 0;
        };
        let gross_income = (v.economy.gold_per_turn.total + v.economy.upkeep).max(0);
        let cap = gross_income
            .saturating_mul(PREPARE_GOLD_CAP_TURNS)
            .max(PREPARE_GOLD_MIN_CAP);
        let base_floor = self.prepare_base_gold_floor();
        let spendable = (v.economy.gold - base_floor).max(0);
        unit_cost.min(cap).min(spendable)
    }

    /// Whether a launched Prepare-originated `buy: true` strike can still afford a bounded
    /// era-current reinforcement above `prepare_base_gold_floor()`.
    pub(crate) fn strike_prepare_post_launch_can_buy(
        &self,
        op: &Operation,
        city: &CityView,
    ) -> bool {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
            || op.log.bought >= PREPARE_TOTAL_MAX_BUYS
        {
            return false;
        }
        let base_floor = self.prepare_base_gold_floor();
        self.cheapest_prepare_buy_quote(city, op.radius)
            .is_some_and(|cost| self.gold_left - cost >= base_floor)
    }

    /// Bounded post-launch reinforcement purchases for a Prepare-originated `buy: true` strike:
    /// buys at most 1 era-current combat unit per turn (capped at `PREPARE_TOTAL_MAX_BUYS` total)
    /// while strictly respecting `prepare_base_gold_floor()`, `saving_for_goal()`, and upkeep.
    pub(crate) fn strike_prepare_post_launch_buys(&mut self, op: &Operation) {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
            || op.log.bought >= PREPARE_TOTAL_MAX_BUYS
        {
            return;
        }
        let OperationKind::Strike { target, .. } = op.kind else {
            return;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return;
        };
        let base_floor = self.prepare_base_gold_floor();
        let upkeep = self.marginal_military_upkeep();
        let own_era = v.era_of(v.me);

        let mut homes: Vec<&CityView> = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .filter(|c| c.pos.distance(city.pos) <= op.radius)
            .filter(|c| c.detail.as_ref().is_some_and(|d| d.resistance == 0))
            .collect();
        homes.sort_by_key(|c| (c.pos.distance(city.pos), c.id));

        for home in homes {
            if self
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { city: c, .. } if *c == home.id))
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
                    let cost = o.buy_cost.filter(|c| *c > 0)?;
                    if o.buy_block.is_some()
                        || unit == UnitKind::Scout
                        || data::is_aircraft(unit)
                        || self.gold_left - cost < base_floor
                    {
                        return None;
                    }
                    let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
                    if !stats.military || data::unit_era_tier(unit) + 1 < own_era {
                        return None;
                    }
                    if data::pays_upkeep(unit)
                        && v.economy.gold_per_turn.total - self.gpt_committed < upkeep
                    {
                        return None;
                    }
                    Some((
                        stats.strength.max(stats.ranged),
                        std::cmp::Reverse(cost),
                        unit,
                        o.item,
                        cost,
                    ))
                })
                .max_by_key(|(power, rev_cost, unit, _, _)| (*power, *rev_cost, *unit));

            let Some((_, _, _, item, cost)) = best else {
                continue;
            };
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem {
                city: home.id,
                item,
            });
            if let Some(m) = self.campaigns.operation.as_mut() {
                m.log.bought += 1;
                m.log.gold_spent += cost;
            }
            break;
        }
    }

    /// Targeted preparation purchases (called from `operation_buys` during `Phase::Prepare`):
    /// buys 1-2 missing melee/siege units in the nearest non-resistant own city once home
    /// upgrade Gold and emergency home defense are protected.
    pub(crate) fn strike_prepare_buys(&mut self) {
        if self.no_gold()
            || self.saving_for_goal()
            || self.endangered()
            || self.any_home_city_at_risk()
        {
            return;
        }
        let Some(op) = self.operation().cloned() else {
            return;
        };
        if op.phase != Phase::Prepare || op.prepare_buys >= PREPARE_MAX_BUYS {
            return;
        }
        let OperationKind::Strike { target, buy, .. } = op.kind else {
            return;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            return;
        };
        let roster = self.active_prepare_units(&op.roster);
        let readiness = self.assess_prepare_readiness(&roster, city, buy, op.prepare_buys);
        if readiness.ready_to_launch() {
            return;
        }
        let need_buy = buy
            || readiness.melee_count < 2
            || (readiness.target_walled && readiness.siege_count == 0)
            || readiness.current_power < readiness.threshold;
        if !need_buy {
            return;
        }
        // Respect `saving_for_goal()`, deficit runway, emergency defense floor, AND keep enough
        // Gold for roster home upgrades first (upgrades beat fresh recruits on power/Gold).
        let base_floor = self.prepare_base_gold_floor();
        let floor_with_upgrades = base_floor
            .saturating_add(readiness.upgrade_gold_needed)
            .saturating_add(readiness.siege_gold_needed);
        let upkeep = self.marginal_military_upkeep();
        let own_era = v.era_of(v.me);

        let mut homes: Vec<&CityView> = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .filter(|c| c.pos.distance(city.pos) <= op.radius)
            .filter(|c| c.detail.as_ref().is_some_and(|d| d.resistance == 0))
            .collect();
        homes.sort_by_key(|c| (c.pos.distance(city.pos), c.id));

        let remaining_slots = usize::from(PREPARE_MAX_BUYS.saturating_sub(op.prepare_buys));
        let mut bought = 0u8;
        let mut spent = 0i32;
        let mut melee_count = readiness.melee_count;

        for home in homes.into_iter().take(remaining_slots) {
            if self
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { city: c, .. } if *c == home.id))
            {
                continue;
            }
            let d = home.detail.as_ref().expect("own city detail");
            let need_melee = melee_count < 2;
            let best = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        return None;
                    };
                    let cost = o.buy_cost.filter(|c| *c > 0)?;
                    if o.buy_block.is_some()
                        || unit == UnitKind::Scout
                        || data::is_aircraft(unit)
                        || self.gold_left - cost < floor_with_upgrades
                    {
                        return None;
                    }
                    let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
                    if !stats.military {
                        return None;
                    }
                    // Never buy obsolete units two or more eras behind our empire.
                    if data::unit_era_tier(unit) + 1 < own_era {
                        return None;
                    }
                    if data::pays_upkeep(unit)
                        && v.economy.gold_per_turn.total - self.gpt_committed < upkeep
                    {
                        return None;
                    }
                    let is_melee = composition::charges(unit);
                    let built_in_siege = data::built_in_siege(unit);
                    let role_priority = if need_melee {
                        i32::from(is_melee) * 2
                            + i32::from(readiness.target_walled && built_in_siege)
                    } else if readiness.target_walled {
                        i32::from(built_in_siege) * 3 + i32::from(is_melee)
                    } else {
                        i32::from(is_melee)
                    };
                    let power = stats.strength.max(stats.ranged);
                    Some((
                        role_priority,
                        power,
                        std::cmp::Reverse(cost),
                        unit,
                        o.item,
                        cost,
                    ))
                })
                .max_by_key(|(prio, power, rev_cost, unit, _, _)| {
                    (*prio, *power, *rev_cost, *unit)
                });

            let Some((_, _, _, unit, item, cost)) = best else {
                continue;
            };
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem {
                city: home.id,
                item,
            });
            bought += 1;
            spent += cost;
            if composition::charges(unit) {
                melee_count += 1;
            }
        }
        if bought > 0
            && let Some(op) = self.campaigns.operation.as_mut()
        {
            op.prepare_buys = op.prepare_buys.saturating_add(bought);
            op.log.bought += u32::from(bought);
            op.log.gold_spent += spent;
        }
    }

    /// Execute one turn of `Phase::Prepare` inside `execute_operation()`.
    ///
    /// Returns `true` if the operation just transitioned cleanly into `Phase::Strike` (so
    /// `execute_operation()` immediately declares war and assaults on this same turn), or
    /// `false` if it stayed in `Phase::Prepare` or aborted cleanly.
    pub(crate) fn execute_strike_prepare(&mut self) -> bool {
        let Some(op) = self.operation().cloned() else {
            return false;
        };
        if op.phase != Phase::Prepare {
            return false;
        }
        let OperationKind::Strike {
            against,
            target,
            buy,
        } = op.kind
        else {
            return false;
        };
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == target) else {
            self.abort_strike_prepare(OperationOutcome::TargetGone);
            return false;
        };
        if self.endangered() || self.any_home_city_at_risk() {
            self.abort_strike_prepare(OperationOutcome::PlanEnded);
            return false;
        }

        let roster = self.active_prepare_units(&op.roster);
        if roster.is_empty() && op.started {
            if !self.prepare_can_buy_any(&op, city) {
                self.abort_strike_prepare(OperationOutcome::RosterLost);
            }
            return false;
        }

        let at_war = v.teams_at_war(v.team, against);
        let readiness = self.assess_prepare_readiness(&roster, city, buy, op.prepare_buys);

        if readiness.reinforced_beyond_reach() {
            self.abort_strike_prepare(OperationOutcome::PlanEnded);
            return false;
        }

        // Launch condition: already at war with target, OR fully ready, OR timed out with viable force.
        let timed_out = v.turn >= op.prepare_until;
        if at_war || readiness.ready_to_launch() || (timed_out && readiness.viable_on_timeout()) {
            if !at_war && !legal_declaration(v, against) {
                if let Some(m) = self.campaigns.operation.as_mut() {
                    m.blocked_turns += 1;
                    if m.blocked_turns >= 3 {
                        self.abort_strike_prepare(OperationOutcome::DeclarationBlocked);
                        return false;
                    }
                }
            } else {
                self.campaigns.strike_prepare_aborted_target = None;
                if let Some(m) = self.campaigns.operation.as_mut() {
                    m.phase = Phase::Strike;
                    m.blocked_turns = 0;
                }
                return true;
            }
        } else if timed_out {
            self.abort_strike_prepare(OperationOutcome::PlanEnded);
            return false;
        }

        // Stay cleanly at peace this turn: execute home upgrades, Siege equips, upgrade returns,
        // and non-trespassing border staging on rings 3-4.
        let base_floor = self.prepare_base_gold_floor();
        let mut upgrades_done = 0u32;

        // 1. In-territory home upgrades (`Order::UpgradeUnit`), obsolete / largest gains first.
        let mut upgrade_candidates: Vec<&UnitView> = self
            .free(&roster)
            .into_iter()
            .filter(|u| u.upgrade_cost.is_some() && u.upgrade_supply_blocker.is_none())
            .collect();
        upgrade_candidates.sort_by_key(|u| {
            let gain = u.upgrade_to.map_or(0, |to| {
                let to_s = v.rule_experiments.unit_stats_for(self.faction, to);
                to_s.strength.max(to_s.ranged) - u.strength.max(u.ranged)
            });
            (
                std::cmp::Reverse(self.era_lag(u.kind)),
                std::cmp::Reverse(gain),
                u.id,
            )
        });
        for u in upgrade_candidates {
            let Some(cost) = u.upgrade_cost else {
                continue;
            };
            if self.gold_left - cost < base_floor
                || !self.upgrade_gains(u)
                || !self.upgrade_supply_worth(u)
                || self.bomber_oil_blocks_upgrade(u)
            {
                continue;
            }
            self.gold_left -= cost;
            self.mil_dest.insert(u.pos);
            if self.unit_order(u.id, Order::UpgradeUnit { unit: u.id }) {
                upgrades_done += 1;
            }
        }

        // 2. Equip Siege (`Order::UpgradeSiege`) in own land when target is walled.
        if readiness.target_walled && self.siege_useful() {
            let mut iron = self.prepare_iron_spare();
            let mut siege_candidates: Vec<&UnitView> = self
                .free(&roster)
                .into_iter()
                .filter(|u| !data::has_siege(u.kind, u.siege))
                .filter(|u| u.siege_offer.as_ref().is_some_and(|o| o.blocker.is_none()))
                .collect();
            siege_candidates.sort_by_key(|u| {
                (
                    !composition::charges(u.kind),
                    u.pos.distance(city.pos),
                    u.id,
                )
            });
            for u in siege_candidates {
                if iron < 1 {
                    break;
                }
                let Some(offer) = u.siege_offer.as_ref() else {
                    continue;
                };
                let cost = offer.price.total;
                if cost > 0 && self.gold_left - cost < base_floor {
                    continue;
                }
                self.gold_left -= cost;
                self.mil_dest.insert(u.pos);
                if self.unit_order(u.id, Order::UpgradeSiege { unit: u.id }) {
                    iron -= 1;
                    upgrades_done += 1;
                }
            }
        }

        // 3. Units just outside friendly land with an affordable upgrade step back to friendly
        // territory if there are >= 2 prep turns left and a friendly tile is within 2 hexes.
        let turns_left = op.prepare_until.saturating_sub(v.turn);
        if turns_left >= 2 {
            for u in self.free(&roster) {
                if u.upgrade_cost.is_some()
                    || u.upgrade_to.is_none()
                    || u.upgrade_supply_blocker.is_some()
                    || !self.upgrade_gains(u)
                    || !self.upgrade_supply_worth(u)
                {
                    continue;
                }
                let cost = u.upgrade_breakdown.as_ref().map_or(i32::MAX, |b| b.total);
                if self.gold_left - cost < base_floor {
                    continue;
                }
                if let Some(home_tile) = self.nearest_upgrade_tile(u, against, city.pos) {
                    self.move_non_trespassing(u, home_tile, against);
                }
            }
        }

        // 4. Safe non-trespassing border staging onto rings 3-4 outside `against`'s borders.
        let mut stagers = self.free(&roster);
        stagers.sort_by_key(|u| (u.pos.distance(city.pos), u.id));
        for u in stagers {
            let dist = u.pos.distance(city.pos);
            let on_safe_stage = (STAGE_MIN_RING..=STAGE_MAX_RING).contains(&dist)
                && self.is_non_trespassing_tile(u, u.pos, against)
                && self.exposure_at(u.pos) == 0;
            if on_safe_stage {
                self.mil_dest.insert(u.pos);
                self.unit_order(u.id, Order::SkipUnit { unit: u.id });
                continue;
            }
            if let Some(spot) = self.prepare_staging_tile(u, city.pos, against) {
                self.move_non_trespassing(u, spot, against);
            } else {
                // No legal non-trespassing ring 3-5 tile found; hold safely in place.
                self.mil_dest.insert(u.pos);
                self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            }
        }

        if let Some(m) = self.campaigns.operation.as_mut() {
            m.log.prepare_turns += 1;
            m.log.prepare_upgrades += upgrades_done;
        }
        false
    }

    /// Same-turn launch advance called on the exact turn `Phase::Prepare` transitions into
    /// `Phase::Strike` and emits `Order::DeclareWar { against, breach: false }`.
    ///
    /// Because `self.ctx` was constructed at Peace, `against`'s border tiles have
    /// `ctx.move_costs == 0`; using `self.attack_view()` lets staged ring-3/4 units immediately
    /// cross the border onto ring 1-2 or strike the city on the surprise declaration turn!
    pub(crate) fn strike_prepare_launch_advance(&mut self, active: &[&UnitView], city: &CityView) {
        let attack_view = self.attack_view().into_owned();
        let pos = city.pos;
        for u in self.free(active) {
            if u.hp < self.march_min_hp() {
                continue;
            }
            let dist = u.pos.distance(pos);
            // Ranged units already in range fire immediately on the surprise turn.
            if u.ranged > 0
                && dist >= 1
                && dist <= u.range
                && attack_view.tile(pos).is_some_and(|t| t.visible)
                && self.ranged_unit_clear(u, u.pos, pos)
                && forecast_attack_mode_quiet(&attack_view, u.id, pos, AttackMode::Ranged).is_some()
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
            // Fast melee/mounted units within reach of the city can attack or step onto ring 1-2.
            let target_ring = if composition::shooter_only(u.kind, u.ranged) {
                u.range.max(2)
            } else {
                1
            };
            let rings = if target_ring == 1 {
                [1, 2, 3]
            } else {
                [target_ring, target_ring + 1, 1]
            };
            let dest = rings.into_iter().find_map(|ring| {
                let mut candidates: Vec<Hex> = pos
                    .ring(ring)
                    .into_iter()
                    .filter(|h| {
                        *h != u.pos
                            && !self.mil_dest.contains(h)
                            && attack_view.tile(*h).is_some_and(|t| {
                                t.explored
                                    && t.move_cost().is_some()
                                    && attack_view.passage_allowed(attack_view.me, u.kind, t.owner)
                            })
                            && !attack_view.units.iter().any(|o| o.pos == *h)
                            && !attack_view.cities.iter().any(|c| c.pos == *h)
                    })
                    .collect();
                candidates.sort_by_key(|h| {
                    let terrain = attack_view.tile(*h).and_then(|t| t.terrain);
                    (
                        h.distance(u.pos),
                        std::cmp::Reverse(matches!(
                            terrain,
                            Some(Terrain::Hills | Terrain::Forest)
                        )),
                        *h,
                    )
                });
                candidates.into_iter().find(|h| {
                    find_path(self.movement_map(), u.pos, *h, |step| {
                        let t = attack_view.tile(step)?;
                        (t.explored && attack_view.passage_allowed(attack_view.me, u.kind, t.owner))
                            .then_some(t.move_cost())
                            .flatten()
                    })
                    .is_some()
                })
            });
            if let Some(to) = dest {
                self.mil_dest.insert(to);
                self.unit_order(u.id, Order::MoveUnit { unit: u.id, to });
            }
        }
    }

    // -------------------------------------------------------------------------
    // Internal helpers (strictly PlayerView-only, deterministic integer math)
    // -------------------------------------------------------------------------

    fn active_prepare_units(&self, roster: &[UnitId]) -> Vec<&'a UnitView> {
        roster
            .iter()
            .filter_map(|id| self.ctx.own_units.iter().find(|u| u.id == *id).copied())
            .collect()
    }

    fn collect_prepare_roster(&self, pos: Hex, radius: i32) -> Vec<&'a UnitView> {
        let threatened: Vec<Hex> = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                self.ctx
                    .threat_units
                    .iter()
                    .any(|e| e.military && e.pos.distance(c.pos) <= 4)
            })
            .map(|c| c.pos)
            .collect();
        let mut kept: Vec<Hex> = Vec::new();
        let mut out: Vec<&UnitView> = Vec::new();
        for u in self.ctx.own_units.iter().copied() {
            if !u.military || u.kind == UnitKind::Scout || data::is_aircraft(u.kind) {
                continue;
            }
            if u.pos.distance(pos) > radius {
                continue;
            }
            if threatened.contains(&u.pos) && !kept.contains(&u.pos) {
                kept.push(u.pos);
                continue;
            }
            out.push(u);
        }
        out.sort_by_key(|u| u.id);
        out
    }

    pub(crate) fn any_home_city_at_risk(&self) -> bool {
        self.ctx
            .own_cities
            .iter()
            .any(|c| self.defense_risk(c, None).falls)
    }

    /// Gold floor that `Strike::Prepare` spending (upgrades, Siege, buys) must never dip below:
    /// ordinary reserve (which preserves `saving_for_goal()` / Swiss hoard and deficit runway),
    /// live VP goal floor, and an emergency home-defender allowance whenever any own city has
    /// visible military threat nearby.
    fn prepare_base_gold_floor(&self) -> i32 {
        let mut floor = self
            .ordinary_gold_reserve()
            .max(self.live_goal_floor())
            .max(self.deficit_reserve());
        let threatened = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .any(|(i, _)| self.ctx.threat[i] > self.ctx.barbarian_threat[i]);
        if threatened {
            let defender_cost = self
                .ctx
                .own_cities
                .iter()
                .filter_map(|c| c.detail.as_ref())
                .flat_map(|d| d.options.iter())
                .filter(|o| {
                    matches!(o.item, ProductionItem::Unit { unit }
                        if composition::is_melee_line(unit) || composition::is_ranged_line(unit))
                })
                .filter_map(|o| o.buy_cost.filter(|c| *c > 0))
                .min()
                .unwrap_or(0);
            floor = floor.max(defender_cost);
        }
        floor
    }

    fn prepare_iron_spare(&self) -> i32 {
        if !data::SIEGE_USES_IRON {
            return i32::MAX;
        }
        self.view()
            .supply
            .iter()
            .find(|s| s.resource == legatum_core::resources::Resource::Iron)
            .map_or(i32::MAX, |s| s.spare)
    }

    fn cheapest_prepare_buy_quote(&self, city: &CityView, radius: i32) -> Option<i32> {
        let v = self.view();
        let own_era = v.era_of(v.me);
        self.ctx
            .own_cities
            .iter()
            .filter(|c| c.pos.distance(city.pos) <= radius)
            .filter_map(|c| c.detail.as_ref().filter(|d| d.resistance == 0))
            .flat_map(|d| d.options.iter())
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if o.buy_block.is_some()
                    || unit == UnitKind::Scout
                    || data::is_aircraft(unit)
                    || data::unit_era_tier(unit) + 1 < own_era
                {
                    return None;
                }
                let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
                stats.military.then_some(o.buy_cost.filter(|c| *c > 0))?
            })
            .min()
    }

    fn prepare_can_buy_any(&self, op: &Operation, city: &CityView) -> bool {
        if self.no_gold() || op.prepare_buys >= PREPARE_MAX_BUYS {
            return false;
        }
        let base_floor = self.prepare_base_gold_floor();
        self.cheapest_prepare_buy_quote(city, op.radius)
            .is_some_and(|cost| self.gold_left - cost >= base_floor)
    }

    /// Target defensive readiness threshold strictly from `PlayerView` (works at Peace too,
    /// reading visible garrison/support units of `city.owner`'s team directly from `v.units`).
    fn prepare_target_threshold(&self, city: &CityView) -> i32 {
        let v = self.view();
        let garrison = v.units.iter().find(|e| {
            v.same_team(e.owner, city.owner)
                && e.pos == city.pos
                && e.military
                && !data::is_aircraft(e.kind)
        });
        let base_city = city_power(v, city);
        let mut own = match garrison {
            Some(g) => defense_power(v, g) + base_city / 4,
            None => base_city,
        };
        for o in self
            .ctx
            .remembered_threats
            .iter()
            .filter(|o| o.pos == city.pos && v.same_team(o.owner, city.owner))
        {
            let stats = v
                .rule_experiments
                .unit_stats_for(v.faction_of(o.owner), o.kind);
            own = own.max(stats.strength + base_city / 4);
        }
        let support: i32 = v
            .units
            .iter()
            .filter(|e| {
                v.same_team(e.owner, city.owner)
                    && e.military
                    && e.kind != UnitKind::Scout
                    && !data::is_aircraft(e.kind)
                    && e.pos != city.pos
                    && e.pos.distance(city.pos) <= 3
            })
            .map(|e| threat_power(v, e) / 2)
            .sum();
        let fog_margin = if city.visible { 0 } else { own / 4 };
        let wall_bump = if city.walls && !city.walls_breached {
            base_city / 4
        } else {
            0
        };
        (own + support + fog_margin + wall_bump).max(20)
    }

    fn assess_prepare_readiness(
        &self,
        roster: &[&UnitView],
        city: &CityView,
        allow_buy: bool,
        buys_done: u8,
    ) -> PrepareReadiness {
        let v = self.view();
        let min_hp = self.march_min_hp();
        let base_floor = self.prepare_base_gold_floor();
        let target_walled = city.walls && !city.walls_breached;
        let threshold = self.prepare_target_threshold(city);

        let mut healthy_count = 0usize;
        let mut melee_count = 0usize;
        let mut staged_count = 0usize;
        let mut siege_count = 0usize;
        let mut current_power = 0i32;
        let mut projected_power = 0i32;
        let mut pending_upgrades = 0usize;
        let mut affordable_upgrades_now = 0usize;
        let mut upgrade_gold_needed = 0i32;
        let mut siege_gold_needed = 0i32;
        let mut can_equip_more_siege = false;

        let mut spendable_gold = (self.gold_left - base_floor).max(0);
        let mut spare_iron = self.prepare_iron_spare();

        for u in roster {
            let pwr = offense_power(v, u);
            if u.hp >= min_hp {
                healthy_count += 1;
                if composition::charges(u.kind) {
                    melee_count += 1;
                }
                if u.pos.distance(city.pos) <= STAGE_MAX_RING {
                    staged_count += 1;
                }
                if data::has_siege(u.kind, u.siege) {
                    siege_count += 1;
                }
                current_power += pwr;
            }
            let mut unit_proj = if u.hp >= min_hp { pwr } else { pwr / 2 };

            if let Some(to) = u.upgrade_to
                && u.upgrade_supply_blocker.is_none()
                && self.upgrade_gains(u)
                && self.upgrade_supply_worth(u)
                && !self.bomber_oil_blocks_upgrade(u)
            {
                let cost = u
                    .upgrade_cost
                    .or_else(|| u.upgrade_breakdown.as_ref().map(|b| b.total))
                    .unwrap_or(i32::MAX);
                if cost <= spendable_gold {
                    pending_upgrades += 1;
                    upgrade_gold_needed = upgrade_gold_needed.saturating_add(cost);
                    spendable_gold -= cost;
                    if u.upgrade_cost.is_some() {
                        affordable_upgrades_now += 1;
                    }
                    let to_stats = v.rule_experiments.unit_stats_for(self.faction, to);
                    let upgraded_str = to_stats.strength.max(to_stats.ranged);
                    let cur_str = u.strength.max(u.ranged).max(1);
                    unit_proj = (i64::from(unit_proj) * i64::from(upgraded_str)
                        / i64::from(cur_str)) as i32;
                }
            }
            projected_power += unit_proj;

            if target_walled
                && self.siege_useful()
                && !data::has_siege(u.kind, u.siege)
                && spare_iron > 0
                && let Some(offer) = u
                    .siege_offer
                    .as_ref()
                    .filter(|o| o.blocker.is_none() || o.waits_for_gold)
            {
                let price = offer.price.total.max(0);
                if offer.blocker.is_none() && price <= spendable_gold {
                    can_equip_more_siege = true;
                    siege_gold_needed = siege_gold_needed.saturating_add(price);
                    spendable_gold -= price;
                    spare_iron -= 1;
                }
            }
        }

        // Add projected power of up to remaining prep buys if treasury can afford them.
        if (allow_buy || target_walled || current_power < threshold)
            && buys_done < PREPARE_MAX_BUYS
            && !self.no_gold()
        {
            let slots = usize::from(PREPARE_MAX_BUYS.saturating_sub(buys_done));
            if let Some(buy_cost) = self.cheapest_prepare_buy_quote(city, PREPARE_RADIUS)
                && buy_cost > 0
            {
                let affordable_buys = (spendable_gold / buy_cost).min(slots as i32).max(0);
                if affordable_buys > 0 {
                    let avg_unit = if healthy_count > 0 {
                        (current_power / healthy_count as i32).max(20)
                    } else {
                        25
                    };
                    projected_power += affordable_buys * avg_unit;
                }
            }
        }

        let siege_goal = healthy_count.min(2);
        let needs_siege = target_walled && self.siege_useful() && siege_count < siege_goal;

        PrepareReadiness {
            healthy_count,
            melee_count,
            staged_count,
            siege_count,
            current_power,
            projected_power,
            threshold,
            pending_upgrades,
            affordable_upgrades_now,
            upgrade_gold_needed,
            siege_gold_needed,
            needs_siege,
            can_equip_more_siege,
            target_walled,
        }
    }

    /// True if tile `h` is explored, passable, outside `against`'s borders (non-trespassing),
    /// and legally enterable at Peace.
    fn is_non_trespassing_tile(&self, u: &UnitView, h: Hex, against: TeamId) -> bool {
        let v = self.view();
        let Some(t) = v.tile(h) else {
            return false;
        };
        if !t.explored || t.move_cost().is_none() {
            return false;
        }
        if t.owner.is_some_and(|o| v.team_of(o) == against) {
            return false;
        }
        v.passage_allowed(v.me, u.kind, t.owner)
    }

    /// Nearest free friendly upgrade tile within 2 hexes (Inca requires an own city tile;
    /// other factions require any own-territory tile).
    fn nearest_upgrade_tile(&self, u: &UnitView, against: TeamId, target_pos: Hex) -> Option<Hex> {
        let v = self.view();
        let needs_city = data::no_gold_rules(v.rule_experiments.faction_rules_off, self.faction);
        let mut tiles: Vec<Hex> = u
            .pos
            .within(2)
            .into_iter()
            .filter(|h| {
                *h != u.pos
                    && self.is_non_trespassing_tile(u, *h, against)
                    && self.free_tile_for(u, *h)
                    && self.exposure_at(*h) == 0
                    && if needs_city {
                        self.ctx.own_cities.iter().any(|c| c.pos == *h)
                    } else {
                        v.tile(*h).is_some_and(|t| t.owner == Some(v.me))
                    }
            })
            .collect();
        tiles.sort_by_key(|h| (h.distance(u.pos), h.distance(target_pos), *h));
        tiles.into_iter().find(|h| {
            find_path(self.movement_map(), u.pos, *h, |step| {
                self.is_non_trespassing_tile(u, step, against)
                    .then(|| v.tile(step).and_then(|t| t.move_cost()))
                    .flatten()
            })
            .is_some()
        })
    }

    /// Best legal, safe, non-trespassing staging tile on ring 3, else ring 4, else ring 5.
    fn prepare_staging_tile(&self, u: &UnitView, target_pos: Hex, against: TeamId) -> Option<Hex> {
        let v = self.view();
        for ring in [STAGE_MIN_RING, STAGE_MAX_RING, STAGE_FALLBACK_RING] {
            let mut spots: Vec<Hex> = target_pos
                .ring(ring)
                .into_iter()
                .filter(|h| {
                    (*h == u.pos || self.free_tile_for(u, *h))
                        && self.is_non_trespassing_tile(u, *h, against)
                        && self.exposure_at(*h) == 0
                })
                .collect();
            spots.sort_by_key(|h| {
                let tile = v.tile(*h);
                let terrain = tile.and_then(|t| t.terrain);
                let own_land = tile.is_some_and(|t| t.owner == Some(v.me));
                let cover = if composition::shooter_only(u.kind, u.ranged) {
                    terrain == Some(Terrain::Hills)
                } else {
                    matches!(terrain, Some(Terrain::Hills | Terrain::Forest))
                };
                (
                    std::cmp::Reverse(own_land),
                    std::cmp::Reverse(cover),
                    h.distance(u.pos),
                    *h,
                )
            });
            for spot in spots {
                if spot == u.pos {
                    return Some(spot);
                }
                if find_path(self.movement_map(), u.pos, spot, |step| {
                    self.is_non_trespassing_tile(u, step, against)
                        .then(|| v.tile(step).and_then(|t| t.move_cost()))
                        .flatten()
                })
                .is_some()
                {
                    return Some(spot);
                }
            }
        }
        None
    }

    /// Move `u` along an explicit non-trespassing path toward `dest` so the unit never steps
    /// into `against`'s borders even when Open Borders would otherwise allow a shortcut.
    fn move_non_trespassing(&mut self, u: &UnitView, dest: Hex, against: TeamId) {
        if dest == u.pos {
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            return;
        }
        let v = self.view();
        let Some(path) = find_path(self.movement_map(), u.pos, dest, |step| {
            self.is_non_trespassing_tile(u, step, against)
                .then(|| v.tile(step).and_then(|t| t.move_cost()))
                .flatten()
        }) else {
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            return;
        };
        if path.is_empty() {
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            return;
        }
        // Take the furthest step along the non-trespassing path reachable within this turn's moves.
        let max_moves = u.max_moves.max(1);
        let mut spent = 0i32;
        let mut chosen_end = 0usize;
        for (idx, &step) in path.iter().enumerate() {
            let cost = v.tile(step).and_then(|t| t.move_cost()).unwrap_or(1);
            if idx == 0 || spent + cost <= max_moves {
                spent += cost;
                chosen_end = idx + 1;
                if spent >= max_moves {
                    break;
                }
            } else {
                break;
            }
        }
        let step_path = path[..chosen_end].to_vec();
        let to = *step_path.last().expect("non-empty path");
        if self.mil_dest.contains(&to) || !self.free_tile_for(u, to) {
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            return;
        }
        self.mil_dest.insert(to);
        if step_path.len() == 1 {
            self.unit_order(u.id, Order::MoveUnit { unit: u.id, to });
        } else {
            self.unit_order(
                u.id,
                Order::MoveUnitPath {
                    unit: u.id,
                    to,
                    path: step_path,
                    stop_on_block: true,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::search::SearchConfig;
    use crate::{Brain, OpponentMemory, ScriptedBrain};
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    use legatum_core::view::SiegeOffer;
    use legatum_core::{Breakdown, CityId, Faction, PlayerId, PlayerView, TechId};

    fn peace_timing_view(gold: i32, walled: bool) -> PlayerView {
        let target = off(14, 6);
        let mut b = ViewBuilder::new(30, 16)
            .faction(Faction::Athens)
            .gold(gold)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Mathematics,
                TechId::IronWorking,
                TechId::Feudalism,
                TechId::Chivalry,
            ])
            .city(1, ME, off(5, 6), 4)
            .city(2, ENEMY, target, 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 6))
            .unit(2, ME, UnitKind::Spearman, off(6, 6))
            .unit(3, ME, UnitKind::Archer, off(6, 7));
        if walled {
            b = b.walled(2);
        }
        let mut v = b.build();
        v.economy.gold_per_turn.total = 40;
        v.turn = 45;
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
        });
        // Mark tiles around own city as own land and rings 1-2 around target as enemy land.
        for h in off(5, 6).within(2) {
            if let Some(i) = v.index(h) {
                v.tiles[i].owner = Some(ME);
            }
        }
        for h in target.within(2) {
            if let Some(i) = v.index(h) {
                v.tiles[i].owner = Some(ENEMY);
            }
        }
        // Populate upgrade offers on own Spearmen standing in own territory.
        for u in v
            .units
            .iter_mut()
            .filter(|u| u.owner == ME && u.kind == UnitKind::Spearman)
        {
            u.upgrade_to = Some(UnitKind::Pikeman);
            u.upgrade_cost = (gold >= 80).then_some(80);
            u.upgrade_breakdown = Some(
                Breakdown {
                    total: 80,
                    parts: vec![("Upgrade".into(), 80)],
                }
                .into(),
            );
            u.siege_offer = Some(
                SiegeOffer {
                    price: Breakdown {
                        total: 60,
                        parts: vec![("Siege".into(), 60)],
                    },
                    blocker: None,
                    waits_for_gold: false,
                }
                .into(),
            );
        }
        // Populate buyable Pikeman/Knight options in city 1.
        if let Some(detail) = v
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(1))
            .and_then(|c| c.detail.as_mut())
        {
            for opt in &mut detail.options {
                if matches!(
                    opt.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Pikeman | UnitKind::Knight | UnitKind::Spearman
                    }
                ) {
                    opt.buy_cost = Some(160);
                    opt.buy_block = None;
                }
            }
        }
        v
    }

    fn hard_brain(faction: Faction, strike_prepare: i32) -> ScriptedBrain {
        let mut b = ScriptedBrain::with_difficulty(faction, 42, ME, AiDifficulty::Hard);
        b.decisions.strike_prepare = strike_prepare;
        b.decisions.operations = 1;
        b
    }

    #[test]
    fn peace_prepare_upgrades_buys_stages_outside_borders_without_declaring_war() {
        let v = peace_timing_view(500, true);
        let against = v.team_of(ENEMY);
        let target = off(14, 6);
        let mut brain = hard_brain(Faction::Athens, 1);
        brain.set_operation(Operation::new_prepare(
            against,
            CityId(2),
            true,
            v.turn,
            24,
            18,
        ));

        let orders = brain.orders(&v);

        // Must NOT declare war while still upgrading and staging.
        assert!(
            !orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })),
            "Phase::Prepare must not prematurely declare war: {orders:?}"
        );
        // Must issue home upgrades on roster Spearmen in friendly territory.
        let upgrades: Vec<UnitId> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeUnit { unit } => Some(*unit),
                _ => None,
            })
            .collect();
        assert!(
            !upgrades.is_empty(),
            "Phase::Prepare must upgrade obsolete roster units in friendly territory: {orders:?}"
        );
        // Must buy a missing combat unit for the walled target while keeping upgrade Gold intact.
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { .. }
                }
            )),
            "Phase::Prepare should buy a missing unit against a walled target when treasury covers upgrades + buy: {orders:?}"
        );
        // Remaining free roster unit (Archer 3) must move toward rings 3-4 strictly outside ENEMY borders.
        for o in &orders {
            match o {
                Order::MoveUnit { to, .. } => {
                    assert_ne!(
                        v.tile(*to).and_then(|t| t.owner),
                        Some(ENEMY),
                        "Prepare move must not trespass into enemy territory: {o:?}"
                    );
                }
                Order::MoveUnitPath { path, .. } => {
                    for h in path {
                        assert_ne!(
                            v.tile(*h).and_then(|t| t.owner),
                            Some(ENEMY),
                            "Prepare path must not trespass into enemy territory: {o:?}"
                        );
                    }
                }
                _ => {}
            }
        }
        let op = brain
            .opponent_memory()
            .unwrap()
            .campaigns
            .operation
            .unwrap();
        assert_eq!(op.phase, Phase::Prepare);
        assert_eq!(op.log.prepare_turns, 1);
        assert!(op.log.prepare_upgrades >= 1);
        assert!(
            orders.iter().any(|o| match o {
                Order::MoveUnit {
                    unit: UnitId(3),
                    to,
                }
                | Order::MoveUnitPath {
                    unit: UnitId(3),
                    to,
                    ..
                } => {
                    to.distance(target) < off(6, 7).distance(target)
                }
                _ => false,
            }),
            "Archer should march toward the border staging ring: {orders:?}"
        );
    }

    #[test]
    fn staged_and_upgraded_prepare_transitions_cleanly_into_strike_and_declares_war() {
        let target = off(14, 6);
        let mut v = peace_timing_view(200, false);
        // Place 3 already-upgraded Pikemen staged on rings 3-4 outside ENEMY borders (rings 1-2).
        for (id, pos) in [
            (UnitId(1), off(11, 6)),
            (UnitId(2), off(11, 5)),
            (UnitId(3), off(11, 7)),
        ] {
            let u = v.units.iter_mut().find(|u| u.id == id).unwrap();
            u.kind = UnitKind::Pikeman;
            u.strength = data::unit_stats(UnitKind::Pikeman).strength;
            u.ranged = 0;
            u.pos = pos;
            u.hp = 100;
            u.upgrade_to = None;
            u.upgrade_cost = None;
            u.upgrade_breakdown = None;
            assert!(
                (3..=4).contains(&pos.distance(target)),
                "unit {id:?} must start on ring 3-4"
            );
            assert_ne!(v.tile(pos).and_then(|t| t.owner), Some(ENEMY));
        }

        // Determinize into a real core GameState so we verify validate_orders + resolve_turn!
        let prior = crate::search::prior_map(&v, 99);
        let state = crate::search::determinize(&v, &prior, 99);
        let view = legatum_core::player_view(&state, ME);
        let against = view.team_of(ENEMY);

        let mut brain = hard_brain(Faction::Athens, 1);
        brain.set_operation(Operation::new_prepare(
            against,
            CityId(2),
            false,
            view.turn,
            24,
            18,
        ));
        let orders = brain.orders(&view);

        assert!(
            orders.contains(&Order::DeclareWar {
                against,
                breach: false
            }),
            "ready staged roster must transition to Strike and declare war: {orders:?}"
        );
        let op = brain
            .opponent_memory()
            .unwrap()
            .campaigns
            .operation
            .unwrap();
        assert_eq!(op.phase, Phase::Strike);

        // Every emitted order must pass core validation and advance units toward the target!
        let invalid = legatum_core::rules::validate_orders(&state, ME, &orders);
        assert!(
            invalid.is_empty(),
            "launch orders must be 100% legal in core: {invalid:?}"
        );
        let (next, _) =
            legatum_core::resolve_turn(&state, &std::collections::BTreeMap::from([(ME, orders)]));
        assert!(
            next.teams_at_war(next.team_of(ME), against),
            "engine must enter War on the launch turn"
        );
        let moved_closer = [UnitId(1), UnitId(2), UnitId(3)]
            .into_iter()
            .filter(|id| {
                let before = state.units.get(id).unwrap().pos.distance(target);
                let after = next.units.get(id).unwrap().pos.distance(target);
                after < before
            })
            .count();
        assert!(
            moved_closer >= 2,
            "staged units must cross the border on the launch turn, moved_closer={moved_closer}"
        );
    }

    #[test]
    fn endangered_home_aborts_prepare_with_cooldown_and_no_restart_loop() {
        let mut v = peace_timing_view(300, false);
        // Register a live third-party war enemy (PlayerId(3) / Team 3) threatening home city 1.
        let raider_owner = PlayerId(3);
        let raider_team = v.team_of(raider_owner);
        if let Some(p) = v.players.iter_mut().find(|p| p.id == raider_owner) {
            p.alive = true;
            p.cities = 1;
            p.army = 200;
        }
        if !v.standings.iter().any(|s| s.team == raider_team) {
            let mut standings = v.standings.to_vec();
            standings.push(legatum_core::view::TeamStanding {
                team: raider_team,
                members: vec![raider_owner],
                vp: 1,
                target: 10,
                victory_hold: None,
            });
            v.standings = standings.into();
        }
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: raider_team,
            state: RelationState::War,
            effective_turn: 40,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(7),
            declarers: vec![raider_team],
        });
        for (idx, pos) in [(40, off(6, 5)), (41, off(5, 5)), (42, off(4, 6))] {
            let mut raider = ViewBuilder::new(30, 16)
                .unit(idx, raider_owner, UnitKind::Knight, pos)
                .build()
                .units
                .remove(0);
            raider.owner = raider_owner;
            v.units.push(raider);
        }
        v.cities.iter_mut().find(|c| c.id == CityId(1)).unwrap().hp = 80;

        let against = v.team_of(ENEMY);
        let mut brain = hard_brain(Faction::Athens, 1);
        brain.set_operation(Operation::new_prepare(
            against,
            CityId(2),
            true,
            v.turn,
            24,
            18,
        ));
        let orders = brain.orders(&v);

        assert!(
            !orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against: a, .. } if *a == against
            )),
            "must NOT declare war on Prepare target when home is endangered: {orders:?}"
        );
        let mem = brain.opponent_memory().unwrap();
        let op = mem.campaigns.operation.as_ref().unwrap();
        assert_eq!(op.outcome, OperationOutcome::PlanEnded);
        assert_eq!(
            mem.campaigns.strike_prepare_cooldown_until,
            Some(v.turn + PREPARE_COOLDOWN_TURNS)
        );

        // Next turn (even if threat clears), cooldown prevents infinite Prepare restart!
        let mut v2 = peace_timing_view(300, false);
        v2.turn = v.turn + 1;
        let _ = brain.orders(&v2);
        let mem2 = brain.opponent_memory().unwrap();
        assert!(
            mem2.campaigns
                .operation
                .as_ref()
                .is_none_or(|o| !o.running()),
            "cooldown must prevent restarting Prepare on the immediately following turn"
        );
    }

    #[test]
    fn timeout_with_unviable_force_aborts_prepare_cleanly_with_cooldown() {
        let mut v = peace_timing_view(50, true);
        // Remove units 2 and 3 so only a single weak Spearman remains against a walled city.
        v.units.retain(|u| u.owner != ME || u.id == UnitId(1));
        v.units[0].upgrade_to = None;
        v.units[0].upgrade_cost = None;
        v.units[0].upgrade_breakdown = None;
        let against = v.team_of(ENEMY);

        let mut brain = hard_brain(Faction::Athens, 1);
        let mut op = Operation::new_prepare(against, CityId(2), false, v.turn - 5, 24, 18);
        op.prepare_until = v.turn; // timed out now!
        brain.set_operation(op);

        let orders = brain.orders(&v);
        assert!(
            !orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })),
            "unviable timed-out Prepare must abort rather than declare war: {orders:?}"
        );
        let mem = brain.opponent_memory().unwrap();
        assert_eq!(
            mem.campaigns.operation.as_ref().unwrap().outcome,
            OperationOutcome::PlanEnded
        );
        assert_eq!(
            mem.campaigns.strike_prepare_cooldown_until,
            Some(v.turn + PREPARE_COOLDOWN_TURNS)
        );
    }

    #[test]
    fn swiss_saving_for_goal_is_respected_by_prepare_gold_floor() {
        let mut v = peace_timing_view(4970, true);
        v.players[ME.0 as usize].faction = Faction::Switzerland;
        v.players[ME.0 as usize].faction_goal_done = false;
        v.economy.gold = 4970;
        v.economy.gold_per_turn.total = 40;
        let against = v.team_of(ENEMY);

        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.difficulty = AiDifficulty::Hard;
        p.decisions.strike_prepare = 1;
        p.campaigns.operation = Some(Operation::new_prepare(
            against,
            CityId(2),
            true,
            v.turn,
            24,
            18,
        ));
        p.update_roster();

        assert!(
            p.saving_for_goal(),
            "Swiss at 4970 Gold with +40 GPT should be saving for goal"
        );
        assert_eq!(
            p.strike_prepare_reserve(),
            0,
            "Prepare must not add a competing reserve when saving_for_goal() is active"
        );
        p.strike_prepare_buys();
        assert!(
            !p.orders.iter().any(|o| matches!(o, Order::BuyItem { .. })),
            "Prepare buys must not break saving_for_goal() Swiss hoard floor"
        );
    }

    #[test]
    fn live_hard_with_strike_prepare_auto_starts_peace_prepare_and_stays_at_peace() {
        let mut v = peace_timing_view(500, false);
        // Add a second own city so conquest_min_cities (2) is met for live auto-start.
        let mut city3 = v.cities[0].clone();
        city3.id = CityId(3);
        city3.pos = off(3, 9);
        city3.is_capital = false;
        city3.original_capital = false;
        v.cities.push(city3);
        v.players[ME.0 as usize].cities = 2;

        let mut brain = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        brain.decisions.strike_prepare = 1;
        let orders = brain.orders(&v);

        let op = brain
            .opponent_memory()
            .unwrap()
            .campaigns
            .operation
            .expect("live Hard with strike_prepare=1 should auto-start Phase::Prepare");
        assert_eq!(op.phase, Phase::Prepare);
        assert!(
            !orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })),
            "auto-started Phase::Prepare must not declare war while upgrading/staging: {orders:?}"
        );
    }

    #[test]
    fn opt_in_off_hard_easy_normal_are_bit_identical_and_search_sp_parses() {
        let v = peace_timing_view(400, false);

        // Easy and Normal ignore strike_prepare even if set in DecisionParams.
        for diff in [AiDifficulty::Easy, AiDifficulty::Normal] {
            let mut off_brain = ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, diff);
            off_brain.decisions.strike_prepare = 0;
            let mut on_brain = ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, diff);
            on_brain.decisions.strike_prepare = 1;
            assert_eq!(
                off_brain.orders(&v),
                on_brain.orders(&v),
                "{diff:?} must ignore strike_prepare completely"
            );
        }

        // Default Hard has strike_prepare == 0 and SearchConfig::default().strike_prepare == false.
        let default_hard =
            ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Hard);
        assert_eq!(default_hard.decisions.strike_prepare, 0);
        assert!(!SearchConfig::default().strike_prepare);
        assert!(!SearchConfig::experimental_full().strike_prepare);

        // SearchConfig parses `sp` and formats `-sp`.
        let cfg = SearchConfig::parse("k=0,jt,vf,wp,sp").expect("parse sp");
        assert!(cfg.strike_prepare);
        assert!(cfg.label().ends_with("-sp"), "label={}", cfg.label());
    }

    #[test]
    fn fog_safety_determinism_and_save_compat() {
        let v1 = peace_timing_view(450, true);
        let mut v2 = v1.clone();
        // Mutate a distant unseen tile and unseen unit (should never change orders).
        let distant = off(28, 14);
        if let Some(i) = v2.index(distant) {
            v2.tiles[i].explored = false;
            v2.tiles[i].visible = false;
        }
        let against = v1.team_of(ENEMY);

        let run = |view: &PlayerView| {
            let mut b = hard_brain(Faction::Athens, 1);
            b.set_operation(Operation::new_prepare(
                against,
                CityId(2),
                true,
                view.turn,
                24,
                18,
            ));
            let orders = b.orders(view);
            (orders, b.opponent_memory().unwrap())
        };
        let (o1, m1) = run(&v1);
        let (o2, m2) = run(&v1);
        let (o3, _) = run(&v2);
        assert_eq!(o1, o2, "determinism violated");
        assert_eq!(m1, m2, "memory determinism violated");
        assert_eq!(o1, o3, "unseen distant tile affected Prepare orders");

        // Legacy OpponentMemory JSON without new #[serde(default)] fields must deserialize cleanly.
        let mut json = serde_json::to_value(&m1).unwrap();
        if let Some(camp) = json.get_mut("campaigns").and_then(|c| c.as_object_mut()) {
            camp.remove("strike_prepare_cooldown_until");
            camp.remove("strike_prepare_aborted_target");
            if let Some(op) = camp.get_mut("operation").and_then(|o| o.as_object_mut()) {
                op.remove("prepare_until");
                op.remove("prepare_buys");
                if let Some(log) = op.get_mut("log").and_then(|l| l.as_object_mut()) {
                    log.remove("prepare_turns");
                    log.remove("prepare_upgrades");
                }
            }
        }
        let restored: OpponentMemory =
            serde_json::from_value(json).expect("legacy save must deserialize cleanly");
        assert_eq!(restored.campaigns.strike_prepare_cooldown_until, None);
        assert_eq!(restored.campaigns.strike_prepare_aborted_target, None);
        assert_eq!(
            restored.campaigns.operation.as_ref().unwrap().prepare_until,
            0
        );
    }

    #[test]
    fn abort_guard_blocks_voluntary_declare_war_when_planner_wants_war() {
        // Control vs guarded regression test (MUST FIX #1):
        // Build an endangered position where the planner genuinely wants to declare war on ENEMY
        // so the control (no Prepare abort) actually emits `Order::DeclareWar { against }`, while
        // aborting Prepare for home danger suppresses that exact `DeclareWar`!
        let mut v = peace_timing_view(400, false);
        v.turn = 120; // Past FIRST_THIRD_TURNS so `musters_campaigns()` does not hold war.
        let against = v.team_of(ENEMY);

        // Give ME overwhelming force right beside ENEMY and a second own city so Campaign(ENEMY)
        // is a live, chosen plan even while city 1 is threatened by a third-party raider.
        let mut city3 = v.cities[0].clone();
        city3.id = CityId(3);
        city3.pos = off(10, 8);
        city3.is_capital = false;
        city3.original_capital = false;
        v.cities.push(city3);
        v.players[ME.0 as usize].cities = 2;

        for (id, pos) in [
            (UnitId(1), off(11, 6)),
            (UnitId(2), off(11, 5)),
            (UnitId(3), off(11, 7)),
        ] {
            let u = v.units.iter_mut().find(|u| u.id == id).unwrap();
            u.kind = UnitKind::Knight;
            u.strength = data::unit_stats(UnitKind::Knight).strength;
            u.ranged = 0;
            u.pos = pos;
            u.hp = 100;
            u.upgrade_to = None;
            u.upgrade_cost = None;
            u.upgrade_breakdown = None;
        }
        // Add a live third-party war enemy threatening home city 1 so `endangered()` is true!
        let raider_owner = PlayerId(3);
        let raider_team = v.team_of(raider_owner);
        if let Some(p) = v.players.iter_mut().find(|p| p.id == raider_owner) {
            p.alive = true;
            p.cities = 1;
            p.army = 200;
        }
        if !v.standings.iter().any(|s| s.team == raider_team) {
            let mut standings = v.standings.to_vec();
            standings.push(legatum_core::view::TeamStanding {
                team: raider_team,
                members: vec![raider_owner],
                vp: 1,
                target: 10,
                victory_hold: None,
            });
            v.standings = standings.into();
        }
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: raider_team,
            state: RelationState::War,
            effective_turn: 115,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(7),
            declarers: vec![raider_team],
        });
        for (idx, pos) in [(40, off(6, 5)), (41, off(5, 5)), (42, off(4, 6))] {
            let mut raider = ViewBuilder::new(30, 16)
                .unit(idx, raider_owner, UnitKind::Knight, pos)
                .build()
                .units
                .remove(0);
            raider.owner = raider_owner;
            v.units.push(raider);
        }
        v.cities.iter_mut().find(|c| c.id == CityId(1)).unwrap().hp = 80;

        let active_plan = crate::plan::Plan {
            kind: PlanKind::Campaign {
                against,
                target: CityId(2),
            },
            start_turn: v.turn,
            review_turn: v.turn + 6,
            reserve: 0,
            value: 500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        };

        // Control: no Prepare abort -> active routed plan is Campaign(ENEMY) while `endangered()`
        // is true, proving `plan_diplomacy()` genuinely emits `Order::DeclareWar { against }`.
        let mut control = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            42,
        );
        control.difficulty = AiDifficulty::Hard;
        control.decisions.strike_prepare = 1;
        control.plan_routing = true;
        control.campaigns.plan.active = Some(active_plan.clone());
        assert!(
            control.endangered(),
            "fixture must have endangered() == true"
        );
        control.plan_diplomacy();
        assert!(
            control.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against: a, .. } if *a == against
            )),
            "control without Prepare abort must actually want DeclareWar on ENEMY: {:?}",
            control.orders
        );

        // Guarded: active Phase::Prepare aborts for `endangered()` BEFORE `plan_diplomacy` runs;
        // even with the exact same active Campaign plan, `strike_prepare_blocks_war_against` MUST
        // suppress the voluntary `DeclareWar` on `against`!
        let mut guarded = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            42,
        );
        guarded.difficulty = AiDifficulty::Hard;
        guarded.decisions.strike_prepare = 1;
        guarded.plan_routing = true;
        guarded.campaigns.plan.active = Some(active_plan);
        guarded.campaigns.operation = Some(Operation::new_prepare(
            against,
            CityId(2),
            true,
            v.turn,
            24,
            18,
        ));
        guarded.review_operation();
        assert_eq!(
            guarded.campaigns.operation.as_ref().unwrap().outcome,
            OperationOutcome::PlanEnded
        );
        assert_eq!(
            guarded.campaigns.strike_prepare_aborted_target,
            Some(against)
        );
        assert_eq!(
            guarded.campaigns.strike_prepare_cooldown_until,
            Some(v.turn + PREPARE_COOLDOWN_TURNS)
        );
        guarded.plan_diplomacy();
        assert!(
            !guarded.orders.iter().any(|o| matches!(
                o,
                Order::DeclareWar { against: a, .. } if *a == against
            )),
            "aborting Prepare for home danger must suppress voluntary DeclareWar on the aborted target: {:?}",
            guarded.orders
        );
    }

    #[test]
    fn search_brain_with_win_plan_keeps_prepare_launch_declare_war_intact() {
        // Exact Opus 5.6 fixture (MUST FIX #2):
        // Full `SearchBrain` (`k=0,jt,vf,wp,sp`) on a Prepare -> Strike launch turn where
        // `win_plan::refine_diplomacy` sees `active_wars >= 1` (`overextended`) and ring 3->1/2
        // launch moves do NOT attack an enemy tile (`has_same_turn_attack_against == false`).
        let target = off(14, 6);
        let mut v = peace_timing_view(200, false);
        for (id, pos) in [
            (UnitId(1), off(11, 6)),
            (UnitId(2), off(11, 5)),
            (UnitId(3), off(11, 7)),
        ] {
            let u = v.units.iter_mut().find(|u| u.id == id).unwrap();
            u.kind = UnitKind::Pikeman;
            u.strength = data::unit_stats(UnitKind::Pikeman).strength;
            u.ranged = 0;
            u.pos = pos;
            u.hp = 100;
            u.upgrade_to = None;
            u.upgrade_cost = None;
            u.upgrade_breakdown = None;
        }

        // Add an active distant war with PlayerId(3) AND make ENEMY's global army larger than ME's
        // so `win_plan::refine_diplomacy` triggers `overextended` (`active_wars >= 1 && own_army * 100 < target_army * 130`).
        let third = PlayerId(3);
        let third_team = v.team_of(third);
        if let Some(p) = v.players.iter_mut().find(|p| p.id == third) {
            p.alive = true;
            p.cities = 1;
            p.army = 100;
        }
        if !v.standings.iter().any(|s| s.team == third_team) {
            let mut standings = v.standings.to_vec();
            standings.push(legatum_core::view::TeamStanding {
                team: third_team,
                members: vec![third],
                vp: 1,
                target: 10,
                victory_hold: None,
            });
            v.standings = standings.into();
        }
        v.diplomacy.relations.push(Relation {
            a: v.team,
            b: third_team,
            state: RelationState::War,
            effective_turn: 30,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(9),
            declarers: vec![third_team],
        });
        // Distant enemy unit for ENEMY to inflate ENEMY's global army without changing local Bern readiness.
        let mut far_enemy = ViewBuilder::new(30, 16)
            .unit(50, ENEMY, UnitKind::Knight, off(27, 13))
            .build()
            .units
            .remove(0);
        far_enemy.owner = ENEMY;
        v.units.push(far_enemy);
        for (id, pos) in [(51, off(27, 12)), (52, off(28, 13)), (53, off(28, 12))] {
            let mut u = ViewBuilder::new(30, 16)
                .unit(id, ENEMY, UnitKind::Knight, pos)
                .build()
                .units
                .remove(0);
            u.owner = ENEMY;
            v.units.push(u);
        }

        let prior = crate::search::prior_map(&v, 99);
        let state = crate::search::determinize(&v, &prior, 99);
        let view = legatum_core::player_view(&state, ME);
        let against = view.team_of(ENEMY);

        // Control: verify bare `win_plan::refine_turn` WITHOUT committed-strike exemption WOULD
        // strip `DeclareWar` paired with a ring-2 move!
        let bare_orders = vec![
            Order::DeclareWar {
                against,
                breach: false,
            },
            Order::MoveUnit {
                unit: UnitId(1),
                to: off(12, 6),
            },
        ];
        let mut bare_mem = crate::search::win_plan::WinPlanMemory::default();
        let stripped = crate::search::win_plan::refine_turn(&mut bare_mem, &view, bare_orders);
        assert!(
            !stripped
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against: a, .. } if *a == against)),
            "control fixture must trigger win_plan::refine_diplomacy overextended veto: {stripped:?}"
        );

        // Now run full `SearchBrain` (`k=0,jt,vf,wp,sp`) on that exact Prepare launch turn!
        let mut hard = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        hard.set_operation(Operation::new_prepare(
            against,
            CityId(2),
            false,
            view.turn,
            24,
            18,
        ));
        let cfg = SearchConfig::parse("k=0,jt,vf,wp,sp").unwrap();
        let mut brain = crate::search::SearchBrain::new(hard, cfg);
        let orders = brain.plan(&view);

        assert!(
            orders.contains(&Order::DeclareWar {
                against,
                breach: false
            }),
            "SearchBrain (k=0,jt,vf,wp,sp) must preserve Prepare launch DeclareWar alongside Phase::Strike: {orders:?}"
        );
        let op = brain
            .opponent_memory()
            .unwrap()
            .campaigns
            .operation
            .unwrap();
        assert_eq!(op.phase, Phase::Strike);

        let invalid = legatum_core::rules::validate_orders(&state, ME, &orders);
        assert!(
            invalid.is_empty(),
            "SearchBrain launch orders must be 100% legal in core: {invalid:?}"
        );
        let (next, _) =
            legatum_core::resolve_turn(&state, &std::collections::BTreeMap::from([(ME, orders)]));
        assert!(
            next.teams_at_war(next.team_of(ME), against),
            "engine must enter War on SearchBrain Prepare launch turn (no peace-state desync)"
        );
        let moved_closer = [UnitId(1), UnitId(2), UnitId(3)]
            .into_iter()
            .filter(|id| {
                state.units.get(id).unwrap().pos.distance(target)
                    > next.units.get(id).unwrap().pos.distance(target)
            })
            .count();
        assert!(
            moved_closer >= 1,
            "staged units must advance across border on launch turn"
        );
    }

    #[test]
    fn all_terminal_outcomes_of_prepare_originated_op_set_cooldown() {
        // SHOULD FIX #1: Expired, Peace, Captured, RosterLost after launch, and TargetTaken during
        // Prepare MUST all set `strike_prepare_cooldown_until = Some(turn + PREPARE_COOLDOWN_TURNS)`.
        let v = peace_timing_view(300, false);
        let against = v.team_of(ENEMY);

        for (label, phase, outcome) in [
            (
                "post-launch Expired",
                Phase::Strike,
                OperationOutcome::Expired,
            ),
            ("post-launch Peace", Phase::Strike, OperationOutcome::Peace),
            (
                "post-launch Captured",
                Phase::Storm,
                OperationOutcome::Captured,
            ),
            (
                "post-launch RosterLost",
                Phase::Strike,
                OperationOutcome::RosterLost,
            ),
            (
                "Prepare TargetTaken",
                Phase::Prepare,
                OperationOutcome::TargetTaken,
            ),
        ] {
            let mut p = Planner::new(
                &v,
                crate::Knobs::for_faction(Faction::Athens),
                Faction::Athens,
                7,
            );
            p.difficulty = AiDifficulty::Hard;
            p.decisions.strike_prepare = 1;
            let mut op = Operation::new_prepare(against, CityId(2), true, v.turn - 4, 24, 18);
            op.phase = phase;
            p.campaigns.operation = Some(op);

            p.end_operation(outcome);
            assert_eq!(
                p.campaigns.strike_prepare_cooldown_until,
                Some(v.turn + PREPARE_COOLDOWN_TURNS),
                "{label} must set strike_prepare_cooldown_until"
            );
            assert_eq!(p.campaigns.operation.as_ref().unwrap().outcome, outcome);
        }

        // Non-Prepare operation ending must NOT touch `strike_prepare_cooldown_until`.
        let mut p_plain = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p_plain.difficulty = AiDifficulty::Hard;
        p_plain.campaigns.operation = Some(Operation::new(
            OperationKind::Strike {
                against,
                target: CityId(2),
                buy: false,
            },
            v.turn - 4,
            24,
            18,
        ));
        p_plain.end_operation(OperationOutcome::Expired);
        assert_eq!(p_plain.campaigns.strike_prepare_cooldown_until, None);
    }

    #[test]
    fn trigger1_and_post_launch_buys_respect_saving_for_goal_and_bounded_gold_floor() {
        // SHOULD FIX #2 (part A): Trigger 1 respects `saving_for_goal()` (Swiss hoard).
        let mut v_swiss = peace_timing_view(4970, true);
        v_swiss.players[ME.0 as usize].faction = Faction::Switzerland;
        v_swiss.players[ME.0 as usize].faction_goal_done = false;
        v_swiss.economy.gold = 4970;
        v_swiss.economy.gold_per_turn.total = 40;
        let against = v_swiss.team_of(ENEMY);

        let mut p_swiss = Planner::new(
            &v_swiss,
            crate::Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p_swiss.difficulty = AiDifficulty::Hard;
        p_swiss.decisions.strike_prepare = 1;
        p_swiss.plan_routing = true;
        p_swiss.campaigns.plan.forced = Some(crate::search::ForcedPlan {
            kind: PlanKind::Campaign {
                against,
                target: CityId(2),
            },
            until: v_swiss.turn + 5,
        });
        p_swiss.choose_plan();
        assert!(p_swiss.saving_for_goal());
        p_swiss.maybe_start_strike_prepare();
        assert!(
            p_swiss.campaigns.operation.is_none(),
            "Trigger 1 must not start Prepare when saving_for_goal() is active"
        );

        // SHOULD FIX #2 (part B): Launched Prepare-originated `buy: true` strike must NOT drain
        // 100% of treasury or lock 100% of gold in `operation_reserve()`.
        let mut v_rich = peace_timing_view(2000, false);
        v_rich.economy.gold = 2000;
        let mut p_rich = Planner::new(
            &v_rich,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p_rich.difficulty = AiDifficulty::Hard;
        p_rich.decisions.strike_prepare = 1;
        let mut op = Operation::new_prepare(against, CityId(2), true, v_rich.turn - 2, 24, 18);
        op.phase = Phase::Strike;
        p_rich.campaigns.operation = Some(op);

        let reserve = p_rich.operation_reserve();
        assert!(
            reserve < v_rich.economy.gold,
            "post-launch Prepare strike must bound operation_reserve ({reserve}) well below full treasury ({})",
            v_rich.economy.gold
        );
        p_rich.operation_buys();
        let buys_issued = p_rich
            .orders
            .iter()
            .filter(|o| matches!(o, Order::BuyItem { .. }))
            .count();
        assert!(
            buys_issued <= 1,
            "post-launch Prepare strike should buy at most 1 reinforcement per turn, got {buys_issued}"
        );
        assert!(
            p_rich.gold_left >= p_rich.prepare_base_gold_floor(),
            "post-launch Prepare buy must never dip below prepare_base_gold_floor"
        );
    }

    #[test]
    fn win_plan_respects_prepare_staged_gold_reserve() {
        // SHOULD FIX #3: `win_plan::refine_turn_with_ops` must not spend Prepare's staged Gold
        // down to 80-220g when `Phase::Prepare` is active.
        let mut v = peace_timing_view(420, true);
        // Add a non-roster idle Spearman far from the target city with an affordable 80g upgrade
        // that `win_plan::refine_gold_spending` Part A would otherwise greedily upgrade!
        let mut far = ViewBuilder::new(30, 16)
            .unit(9, ME, UnitKind::Spearman, off(1, 1))
            .build()
            .units
            .remove(0);
        far.owner = ME;
        far.upgrade_to = Some(UnitKind::Pikeman);
        far.upgrade_cost = Some(80);
        far.upgrade_breakdown = Some(
            Breakdown {
                total: 80,
                parts: vec![("Upgrade".into(), 80)],
            }
            .into(),
        );
        v.units.push(far);
        let against = v.team_of(ENEMY);

        // Control: bare `refine_turn` (prepare_reserve = 0) DOES upgrade unit 9 via win_plan!
        let mut mem_ctrl = crate::search::win_plan::WinPlanMemory::default();
        let ctrl_orders = crate::search::win_plan::refine_turn(&mut mem_ctrl, &v, Vec::new());
        assert!(
            ctrl_orders.contains(&Order::UpgradeUnit { unit: UnitId(9) }),
            "control win_plan without Prepare reserve must spend Gold on idle unit 9: {ctrl_orders:?}"
        );

        // Guarded: with `prepare_reserve = 400`, `win_plan::refine_turn_with_ops` preserves the
        // staged Gold floor and does NOT upgrade unit 9 (`420 - 80 = 340 < 400`).
        let mut mem_guard = crate::search::win_plan::WinPlanMemory::default();
        let guarded_orders = crate::search::win_plan::refine_turn_with_ops(
            &mut mem_guard,
            &v,
            Vec::new(),
            400,
            None,
        );
        assert!(
            !guarded_orders.contains(&Order::UpgradeUnit { unit: UnitId(9) }),
            "win_plan must not spend Prepare's staged Gold floor: {guarded_orders:?}"
        );

        // Also verify Planner::strike_prepare_win_plan_reserve() produces a non-zero reserve
        // during Phase::Prepare and 0 when Phase::Prepare is inactive.
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Hard;
        p.decisions.strike_prepare = 1;
        assert_eq!(p.strike_prepare_win_plan_reserve(), 0);
        p.campaigns.operation = Some(Operation::new_prepare(
            against,
            CityId(2),
            true,
            v.turn,
            24,
            18,
        ));
        p.update_roster();
        let wp_res = p.strike_prepare_win_plan_reserve();
        assert!(
            wp_res >= 300,
            "active Phase::Prepare must produce a positive win_plan Gold floor, got {wp_res}"
        );
    }
}
