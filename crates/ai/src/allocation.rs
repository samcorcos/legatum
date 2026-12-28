//! Single enforceable operational resource allocation record.
//!
//! Threaded from the strategic planner (`scripted.rs`, `production.rs`, `research.rs`,
//! `modernization.rs`) through every downstream refinement (`value_fn`, `win_plan`,
//! `joint_tactics`, and post-plan air upgrades) so no later pass can silently spend below
//! `gold_floor`, reassign/upgrade `protected_units`, override `reserved_production_cities`,
//! or clobber `research_priority`.

use legatum_core::types::ProductionItem;
use legatum_core::{CityId, Order, PlayerView, TechId, UnitId, data};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Constraint placed on a city's production queue by an active operational allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductionConstraint {
    /// Keep the city's current or planner-assigned production; downstream refinements
    /// (`value_fn`, `win_plan`) must not swap or clear it.
    Preserve,
    /// Require this specific item whenever it is legally producible on this turn.
    Item(ProductionItem),
}

impl ProductionConstraint {
    /// Whether `effective_item` satisfies this constraint given `previous` (the city's
    /// pre-turn `detail.producing`).
    pub fn satisfied_by(
        self,
        effective_item: Option<ProductionItem>,
        previous: Option<ProductionItem>,
    ) -> bool {
        match self {
            Self::Preserve => previous.is_none() || effective_item == previous,
            Self::Item(required) => effective_item == Some(required),
        }
    }
}

/// Single enforceable resource-ownership record persisted in `OpponentMemory` and threaded
/// through all downstream refinements (`value_fn`, `win_plan`, `joint_tactics`, air upgrades).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OperationAllocation {
    /// Minimum treasury Gold (after all emitted discretionary orders this turn) that downstream
    /// passes must not spend below. `0` means no operation-specific floor (baseline rules apply).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold_floor: i32,
    /// Units owned by an active operation/commitment that non-operation passes must not
    /// reassign (`plan_military`, `execute_hold`, `execute_snipe`, `joint_tactics`),
    /// upgrade-hijack (`modernization`/`win_plan`/`siege_buy`), or disband (`retire_obsolete`;
    /// insolvency disband only as an explicitly traced last resort).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub protected_units: BTreeSet<UnitId>,
    /// Cities whose production queue is reserved by an operation/commitment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reserved_production_cities: BTreeMap<CityId, ProductionConstraint>,
    /// Priority technology that must remain at the front of the research queue whenever
    /// it is currently researchable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research_priority: Option<TechId>,
    /// Optional exclusive expiry turn (`view.turn >= expires_turn` clears the entire allocation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_turn: Option<u32>,
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

impl OperationAllocation {
    /// True when no resource, unit, city, or research commitment is active.
    pub fn is_empty(&self) -> bool {
        self.gold_floor <= 0
            && self.protected_units.is_empty()
            && self.reserved_production_cities.is_empty()
            && self.research_priority.is_none()
            && self.expires_turn.is_none()
    }

    /// Prune stale entries against the live `view` at the start of each turn:
    /// - Clears the whole allocation once `expires_turn` is reached (`view.turn >= exp`).
    /// - Drops dead/captured unit IDs from `protected_units`.
    /// - Drops lost/razed cities from `reserved_production_cities`.
    /// - Clears `research_priority` once the tech is already known.
    /// - Drops `expires_turn` if no commitments remain.
    pub fn prune_stale(&mut self, view: &PlayerView) {
        if self.expires_turn.is_some_and(|exp| view.turn >= exp) {
            *self = Self::default();
            return;
        }
        if !self.protected_units.is_empty() {
            self.protected_units.retain(|uid| {
                view.units
                    .iter()
                    .any(|u| u.id == *uid && u.owner == view.me)
                    || view
                        .aircraft
                        .iter()
                        .any(|a| a.id == *uid && a.owner == view.me)
            });
        }
        if !self.reserved_production_cities.is_empty() {
            self.reserved_production_cities.retain(|cid, _| {
                view.cities
                    .iter()
                    .any(|c| c.id == *cid && c.owner == view.me)
            });
        }
        if let Some(tech) = self.research_priority
            && view.research.known.contains(&tech)
        {
            self.research_priority = None;
        }
        if self.gold_floor <= 0
            && self.protected_units.is_empty()
            && self.reserved_production_cities.is_empty()
            && self.research_priority.is_none()
        {
            self.expires_turn = None;
        }
    }

    /// Baseline treasury reserve when no operation or faction reserve raises the floor.
    /// Matches `win_plan`'s historical insolvency buffer (`80g` when solvent, `140 + 6*|deficit|`
    /// when running a Gold deficit) so baseline games stay bit-identical.
    pub const fn default_gold_floor(net_gpt: i32) -> i32 {
        if net_gpt < 0 {
            140 + (-net_gpt) * 6
        } else {
            80
        }
    }

    /// Unified treasury floor for downstream spending: honors any active `gold_floor`
    /// above the baseline insolvency buffer.
    pub fn effective_gold_floor(&self, net_gpt: i32) -> i32 {
        self.gold_floor.max(Self::default_gold_floor(net_gpt))
    }

    /// Whether spending `cost` Gold from `gold_left` stays at or above any explicit `gold_floor`.
    pub const fn allows_spend(&self, gold_left: i32, cost: i32) -> bool {
        self.gold_floor <= 0 || gold_left - cost >= self.gold_floor
    }

    /// Return a turn-scoped copy whose `gold_floor` is at least `extra_gold_floor`
    /// (used to carry planner-computed reserves such as Byzantium city-buy banking or
    /// bought-strike reserves into downstream refinements through one unified channel).
    pub fn with_min_gold_floor(&self, extra_gold_floor: i32) -> Self {
        let mut merged = self.clone();
        merged.gold_floor = merged.gold_floor.max(extra_gold_floor.max(0));
        merged
    }

    /// Gold cost of a single order from `view`, matching `air::planned_gold_spent`.
    pub(crate) fn order_gold_cost(view: &PlayerView, order: &Order) -> i32 {
        crate::air::planned_gold_spent(view, std::slice::from_ref(order))
    }

    /// Whether `order` is a discretionary Gold purchase that `enforce_gold_floor` may cancel.
    /// Non-discretionary orders — diplomacy (`ProposeTreaty`, `RespondToProposal`, `GiveGold`),
    /// World Age cards (`Action::PayAgeCard`), and `BuyCity` — are never cancelled.
    pub(crate) fn is_discretionary_gold_order(order: &Order) -> bool {
        matches!(
            order,
            Order::BuyItem { .. }
                | Order::BuyTile { .. }
                | Order::UpgradeUnit { .. }
                | Order::UpgradeSiege { .. }
                | Order::UpgradeAircraft { .. }
        )
    }

    /// Drop the most-recent discretionary Gold purchases (`BuyItem`, `BuyTile`, `UpgradeUnit`,
    /// `UpgradeSiege`, `UpgradeAircraft`) if total spend would breach an explicit
    /// `gold_floor > 0`. Returns each dropped `(Order, gold_cost)` so callers can emit trace
    /// refusal entries. Never cancels diplomacy, gifts, age cards, or `BuyCity`.
    pub(crate) fn enforce_gold_floor(
        &self,
        view: &PlayerView,
        orders: &mut Vec<Order>,
    ) -> Vec<(Order, i32)> {
        let mut dropped = Vec::new();
        if self.gold_floor <= 0
            || data::no_gold_rules(
                view.rule_experiments.faction_rules_off,
                view.faction_of(view.me),
            )
        {
            return dropped;
        }
        let mut spent = crate::air::planned_gold_spent(view, orders);
        while spent > 0 && view.economy.gold - spent < self.gold_floor {
            let Some(idx) = orders.iter().rposition(|o| {
                Self::is_discretionary_gold_order(o) && Self::order_gold_cost(view, o) > 0
            }) else {
                break;
            };
            let order = orders.remove(idx);
            let cost = Self::order_gold_cost(view, &order);
            spent -= cost;
            dropped.push((order, cost));
        }
        dropped
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::search::{SearchConfig, joint_tactics, value_fn, win_plan};
    use crate::{Brain, OpponentMemory, ScriptedBrain};
    use legatum_core::rules::units::order_unit;
    use legatum_core::types::BuildingKind;
    use legatum_core::{AiDifficulty, Faction, Hex, TechId, UnitKind};

    fn full_hard(faction: Faction, seed: u64) -> ScriptedBrain {
        ScriptedBrain::with_difficulty(faction, seed, ME, AiDifficulty::Hard)
            .with_search(SearchConfig::experimental_full())
    }

    fn effective_city_production(
        view: &PlayerView,
        orders: &[Order],
        city_id: CityId,
    ) -> Option<ProductionItem> {
        let ordered = orders.iter().rev().find_map(|o| match *o {
            Order::SetProduction { city, item } if city == city_id => Some(item),
            _ => None,
        });
        let cleared = orders.iter().any(|o| {
            matches!(o, Order::SetProductionQueue { city, queue } if *city == city_id && queue.is_empty())
        });
        let existing = view
            .cities
            .iter()
            .find(|c| c.id == city_id)
            .and_then(|c| c.detail.as_ref())
            .and_then(|d| d.producing);
        ordered.or_else(|| (!cleared).then_some(existing).flatten())
    }

    fn effective_top_tech(view: &PlayerView, orders: &[Order]) -> Option<TechId> {
        orders
            .iter()
            .rev()
            .find_map(|o| match o {
                Order::SetResearch { tech } => Some(*tech),
                Order::SetResearchQueue { techs } => techs.first().copied(),
                _ => None,
            })
            .or_else(|| view.research.queue.first().copied())
            .or(view.research.current)
    }

    /// Whether `order` consumes, moves, upgrades, strikes with, rebases, or retires `uid`.
    /// Free non-consuming actions (`PromoteUnit`, `RenameUnit`) are excluded.
    fn order_affects_unit(order: &Order, uid: UnitId) -> bool {
        use legatum_core::orders::Action;
        if order_unit(order) == Some(uid) {
            return true;
        }
        match order {
            Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } => *plane == uid,
            Order::SetCampaign { unit, .. } => *unit == uid,
            Order::SetCampaignMaintain { .. } => false,
            Order::Action { action } => match action {
                Action::RetireVeteran { unit } => *unit == uid,
                Action::PayAgeCard { units, .. } => units.contains(&uid),
                Action::Swarm
                | Action::Sakoku { .. }
                | Action::Tomb { .. }
                | Action::Broadcast
                | Action::ChooseFreeTechs { .. }
                | Action::CallTheWild
                | Action::ScorchedEarth => false,
            },
            Order::DeclareWar { .. }
            | Order::BreakTreaty { .. }
            | Order::ProposeTreaty { .. }
            | Order::Coalition { .. }
            | Order::RespondToProposal { .. }
            | Order::WithdrawProposal { .. }
            | Order::SetAutomation { .. }
            | Order::SetAutoFire { .. }
            | Order::MoveUnit { .. }
            | Order::MoveUnitPath { .. }
            | Order::SleepUnit { .. }
            | Order::SkipUnit { .. }
            | Order::FoundCity { .. }
            | Order::DisbandUnit { .. }
            | Order::Raze { .. }
            | Order::SetProduction { .. }
            | Order::SetCityAutomation { .. }
            | Order::SetProductionQueue { .. }
            | Order::BuyItem { .. }
            | Order::BuyTile { .. }
            | Order::SetResearch { .. }
            | Order::SetResearchQueue { .. }
            | Order::SetResearchGoal { .. }
            | Order::SetScienceConversion { .. }
            | Order::RangedAttack { .. }
            | Order::UpgradeUnit { .. }
            | Order::UpgradeSiege { .. }
            | Order::RemoveSiege { .. }
            | Order::PromoteUnit { .. }
            | Order::RenameUnit { .. }
            | Order::Pillage { .. }
            | Order::GiveGold { .. }
            | Order::BuyCity { .. }
            | Order::SetProvinceSeat { .. }
            | Order::SetProvinceProgramme { .. }
            | Order::SetCityProvinceOverride { .. }
            | Order::SetCityDisposition { .. }
            | Order::PursueMission { .. } => false,
        }
    }

    /// Audit all 4 `OperationAllocation` ownership invariants against the FINAL emitted `Vec<Order>`.
    /// Returns a list of any unexplained ownership violations (must be empty).
    pub(crate) fn audit_final_order_ownership(
        view: &PlayerView,
        orders: &[Order],
        allocation: &OperationAllocation,
    ) -> Vec<String> {
        let mut violations = Vec::new();
        let no_gold = data::no_gold_rules(
            view.rule_experiments.faction_rules_off,
            view.faction_of(view.me),
        );

        // 1. Gold floor invariant.
        if allocation.gold_floor > 0 && !no_gold {
            let spent = crate::air::planned_gold_spent(view, orders);
            let remaining = view.economy.gold - spent;
            if view.economy.gold >= allocation.gold_floor && remaining < allocation.gold_floor {
                violations.push(format!(
                    "gold_floor breached: start={} spent={} remaining={} < floor={}",
                    view.economy.gold, spent, remaining, allocation.gold_floor
                ));
            } else if view.economy.gold < allocation.gold_floor && spent > 0 {
                violations.push(format!(
                    "gold spent while already below floor: start={} spent={} floor={}",
                    view.economy.gold, spent, allocation.gold_floor
                ));
            }
        }

        // 2. Protected units invariant (never disbanded, upgrade-hijacked, retired, aircraft-
        //    ordered, or silently reassigned by unrelated non-operation passes).
        for &uid in &allocation.protected_units {
            if let Some(order) = orders.iter().find(|o| order_affects_unit(o, uid)) {
                violations.push(format!(
                    "protected unit {uid:?} was silently ordered/consumed: {order:?}"
                ));
            }
        }

        // 3. Reserved production cities invariant.
        for (&cid, &constraint) in &allocation.reserved_production_cities {
            let Some(city) = view
                .cities
                .iter()
                .find(|c| c.id == cid && c.owner == view.me)
            else {
                continue;
            };
            let Some(detail) = city.detail.as_ref().filter(|d| d.resistance <= 0) else {
                continue;
            };
            let effective = effective_city_production(view, orders, cid);
            if !constraint.satisfied_by(effective, detail.producing) {
                violations.push(format!(
                    "reserved city {cid:?} violated {constraint:?}: previous={:?} effective={effective:?}",
                    detail.producing
                ));
            }
        }

        // 4. Research priority invariant.
        if let Some(priority) = allocation.research_priority
            && view.research.available.iter().any(|o| o.tech == priority)
        {
            let top = effective_top_tech(view, orders);
            if top != Some(priority) {
                violations.push(format!(
                    "research_priority {priority:?} clobbered: final top={top:?}"
                ));
            }
        }

        violations
    }

    #[test]
    fn opponent_memory_persists_allocation_and_deserializes_legacy_saves() {
        let mut brain = full_hard(Faction::India, 7);
        let mut alloc = OperationAllocation {
            gold_floor: 450,
            research_priority: Some(TechId::Mathematics),
            ..Default::default()
        };
        alloc.protected_units.insert(UnitId(12));
        alloc.protected_units.insert(UnitId(19));
        alloc.reserved_production_cities.insert(
            CityId(1),
            ProductionConstraint::Item(ProductionItem::Unit {
                unit: UnitKind::Archer,
            }),
        );
        alloc
            .reserved_production_cities
            .insert(CityId(2), ProductionConstraint::Preserve);
        brain.set_allocation(alloc.clone());

        let saved = serde_json::to_value(brain.opponent_memory().unwrap()).unwrap();
        assert!(saved.get("allocation").is_some());

        let mut loaded = full_hard(Faction::India, 7);
        loaded.restore_opponent_memory(serde_json::from_value(saved.clone()).unwrap());
        assert_eq!(loaded.allocation(), &alloc);

        // Pre-Step-1c save without `allocation` loads cleanly with empty default.
        let mut legacy = saved;
        legacy.as_object_mut().unwrap().remove("allocation");
        let mem: OpponentMemory = serde_json::from_value(legacy).unwrap();
        assert!(mem.allocation.is_empty());

        // Empty allocation is omitted from serialized JSON so default saves keep their shape.
        let empty_brain = full_hard(Faction::India, 7);
        let empty_saved = serde_json::to_value(empty_brain.opponent_memory().unwrap()).unwrap();
        assert!(empty_saved.get("allocation").is_none());
    }

    #[test]
    fn unified_gold_floor_replaces_flat_80g_and_byzantium_reserve() {
        assert_eq!(OperationAllocation::default_gold_floor(0), 80);
        assert_eq!(OperationAllocation::default_gold_floor(25), 80);
        assert_eq!(OperationAllocation::default_gold_floor(-10), 200);

        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::Athens)
            .gold(600)
            .city(1, ME, off(4, 5), 6)
            .city(2, ENEMY, off(14, 5), 6)
            .unit(10, ME, UnitKind::Spearman, off(5, 5))
            .build();
        view.turn = 45;
        view.economy.gold_per_turn.total = 40;
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_cost = Some(150);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }
        if let Some(d) = view.cities[0].detail.as_mut() {
            for opt in &mut d.options {
                if matches!(
                    opt.item,
                    ProductionItem::Building {
                        building: BuildingKind::Library
                    }
                ) {
                    opt.buy_cost = Some(180);
                    opt.buy_block = None;
                    opt.resource_blocker = None;
                }
            }
        }

        // Control: default allocation allows win_plan to spend gold on upgrade/building.
        let mut mem_ctl = win_plan::WinPlanMemory::default();
        let ctl_orders = win_plan::refine_turn(
            &mut mem_ctl,
            &view,
            Vec::new(),
            &OperationAllocation::default(),
        );
        assert!(
            crate::air::planned_gold_spent(&view, &ctl_orders) > 0,
            "control should exercise win_plan gold spending: {ctl_orders:?}"
        );

        // Enforced gold_floor=500 blocks both 150g upgrade and 180g building for any faction.
        let mut mem_floor = win_plan::WinPlanMemory::default();
        let floor_alloc = OperationAllocation {
            gold_floor: 500,
            ..Default::default()
        };
        let guarded = win_plan::refine_turn(&mut mem_floor, &view, Vec::new(), &floor_alloc);
        assert_eq!(
            crate::air::planned_gold_spent(&view, &guarded),
            0,
            "win_plan must honor unified gold_floor for every faction: {guarded:?}"
        );
    }

    #[test]
    fn full_pipeline_enforces_gold_floor_end_to_end() {
        let mut view = ViewBuilder::new(22, 14)
            .faction(Faction::Athens)
            .gold(700)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::Writing,
                TechId::Feudalism,
                TechId::Flight,
            ])
            .city(1, ME, off(4, 5), 6)
            .city(2, ENEMY, off(16, 5), 5)
            .unit(10, ME, UnitKind::Spearman, off(5, 5))
            .aircraft(30, UnitKind::Biplane, 1)
            .build();
        view.turn = 60;
        view.economy.gold_per_turn.total = 45;
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_cost = Some(140);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }
        if let Some(a) = view.aircraft.iter_mut().find(|a| a.id == UnitId(30)) {
            a.upgrade_cost = Some(160);
        }
        if let Some(d) = view.cities[0].detail.as_mut() {
            for opt in &mut d.options {
                if matches!(
                    opt.item,
                    ProductionItem::Building {
                        building: BuildingKind::Library
                    }
                ) {
                    opt.buy_cost = Some(180);
                    opt.buy_block = None;
                    opt.resource_blocker = None;
                }
            }
        }

        // Control spends gold without a floor.
        let mut ctl = full_hard(Faction::Athens, 11);
        let ctl_orders = ctl.orders(&view);
        assert!(
            crate::air::planned_gold_spent(&view, &ctl_orders) > 0,
            "control full pipeline must spend gold to make this test non-vacuous: {ctl_orders:?}"
        );

        // With gold_floor = 620, remaining gold after ALL passes (planner, win_plan, air) >= 620.
        let alloc = OperationAllocation {
            gold_floor: 620,
            ..Default::default()
        };
        let mut brain = full_hard(Faction::Athens, 11);
        brain.set_allocation(alloc.clone());
        let orders = brain.orders(&view);
        let violations = audit_final_order_ownership(&view, &orders, &alloc);
        assert!(
            violations.is_empty(),
            "gold_floor violations: {violations:?}\norders={orders:?}"
        );

        // Strict lock: gold_floor == current treasury -> zero spend.
        let lock_alloc = OperationAllocation {
            gold_floor: 700,
            ..Default::default()
        };
        let mut locked = full_hard(Faction::Athens, 11);
        locked.set_allocation(lock_alloc.clone());
        let locked_orders = locked.orders(&view);
        assert_eq!(crate::air::planned_gold_spent(&view, &locked_orders), 0);
        assert!(audit_final_order_ownership(&view, &locked_orders, &lock_alloc).is_empty());
    }

    #[test]
    fn full_pipeline_enforces_protected_units_across_win_plan_and_joint_tactics() {
        let city = Hex::new(10, 8);
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .gold(600)
            .city(1, ME, Hex::new(4, 8), 5)
            .city(9, ENEMY, city, 3)
            .unit(1, ME, UnitKind::Archer, Hex::new(8, 8))
            .unit(2, ME, UnitKind::Archer, Hex::new(9, 7))
            .unit(3, ME, UnitKind::Pikeman, Hex::new(9, 8))
            .unit(4, ME, UnitKind::Spearman, Hex::new(4, 8))
            .unit(20, ENEMY, UnitKind::Archer, Hex::new(11, 8))
            .build();
        view.diplomacy.legacy = true;
        view.turn = 45;
        view.economy.gold_per_turn.total = 30;
        view.cities[1].hp = 25;
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(4)) {
            u.upgrade_cost = Some(120);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }

        // 1. Direct joint_tactics check: control overrides Pikeman(3) SkipUnit -> MoveUnit(city),
        //    whereas protecting UnitId(3) preserves its exact order.
        let base_brain = full_hard(Faction::India, 42);
        let cfg = SearchConfig::experimental_full();
        let idle = vec![
            Order::SkipUnit { unit: UnitId(1) },
            Order::SkipUnit { unit: UnitId(2) },
            Order::SkipUnit { unit: UnitId(3) },
        ];
        let (ctl_jt, _) = joint_tactics::choose(
            &base_brain,
            &cfg,
            &view,
            idle.clone(),
            &OperationAllocation::default(),
        );
        assert!(
            ctl_jt.contains(&Order::MoveUnit {
                unit: UnitId(3),
                to: city,
            }),
            "control joint_tactics must override Pikeman(3) to breach: {ctl_jt:?}"
        );

        let mut prot = OperationAllocation::default();
        prot.protected_units.insert(UnitId(3));
        prot.protected_units.insert(UnitId(4));
        let (prot_jt, _) = joint_tactics::choose(&base_brain, &cfg, &view, idle, &prot);
        assert!(
            prot_jt.contains(&Order::SkipUnit { unit: UnitId(3) }),
            "protected UnitId(3) must not be reassigned by joint_tactics: {prot_jt:?}"
        );

        // 2. Direct win_plan check: control upgrades idle Spearman(4), protected skips it.
        let mut mem = win_plan::WinPlanMemory::default();
        let ctl_wp =
            win_plan::refine_turn(&mut mem, &view, Vec::new(), &OperationAllocation::default());
        assert!(
            ctl_wp.contains(&Order::UpgradeUnit { unit: UnitId(4) }),
            "control win_plan must upgrade idle Spearman(4): {ctl_wp:?}"
        );
        let mut mem2 = win_plan::WinPlanMemory::default();
        let prot_wp = win_plan::refine_turn(&mut mem2, &view, Vec::new(), &prot);
        assert!(
            !prot_wp.contains(&Order::UpgradeUnit { unit: UnitId(4) }),
            "protected Spearman(4) must not be upgraded by win_plan: {prot_wp:?}"
        );

        // 3. Full pipeline check: compare full search vs no-joint_tactics for protected units.
        let mut full_b = full_hard(Faction::India, 42);
        full_b.set_allocation(prot.clone());
        let full_orders = full_b.orders(&view);
        assert!(
            audit_final_order_ownership(&view, &full_orders, &prot).is_empty(),
            "full pipeline protected_units violations: {:?}",
            audit_final_order_ownership(&view, &full_orders, &prot)
        );

        let mut no_jt_cfg = SearchConfig::experimental_full();
        no_jt_cfg.joint_tactics = false;
        let mut no_jt_b =
            ScriptedBrain::with_difficulty(Faction::India, 42, ME, AiDifficulty::Hard)
                .with_search(no_jt_cfg);
        no_jt_b.set_allocation(prot.clone());
        let no_jt_orders = no_jt_b.orders(&view);
        for &uid in &prot.protected_units {
            let full_u = full_orders.iter().find(|o| order_unit(o) == Some(uid));
            let no_jt_u = no_jt_orders.iter().find(|o| order_unit(o) == Some(uid));
            assert_eq!(
                full_u, no_jt_u,
                "joint_tactics altered protected unit {uid:?}: full={full_u:?} vs no_jt={no_jt_u:?}"
            );
        }
    }

    #[test]
    fn full_pipeline_enforces_reserved_production_cities_and_research_priority() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .gold(250)
            .known_techs(&[
                TechId::Irrigation,
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Writing,
            ])
            .city(1, ME, off(4, 5), 5)
            .city(2, ME, off(9, 5), 5)
            .city(3, ME, off(4, 10), 5)
            .city(4, ME, off(9, 10), 5)
            .city(10, ENEMY, off(20, 8), 5)
            .build();
        view.turn = 35;
        view.economy.gold_per_turn.total = 25;
        // City 4 is already building a Granary; Preserve must keep it untouched.
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        view.cities[3].detail.as_mut().unwrap().producing = Some(granary);

        // Also confirm value_fn alone respects reserved_production_cities when idle city has Market.
        let market = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        let vf_orders = vec![Order::SetProduction {
            city: CityId(1),
            item: market,
        }];
        let mut vf_alloc = OperationAllocation::default();
        vf_alloc
            .reserved_production_cities
            .insert(CityId(1), ProductionConstraint::Preserve);
        let vf_out = value_fn::refine_macro_orders(&view, vf_orders.clone(), &vf_alloc);
        assert_eq!(
            vf_out, vf_orders,
            "value_fn must never swap a reserved city's production"
        );

        // Pick a researchable tech that control does NOT put at index 0.
        let mut ctl = full_hard(Faction::India, 19);
        let ctl_orders = ctl.orders(&view);
        let ctl_top = effective_top_tech(&view, &ctl_orders);
        let priority_tech = view
            .research
            .available
            .iter()
            .map(|o| o.tech)
            .find(|&t| Some(t) != ctl_top)
            .expect("multiple researchable techs available");

        let mut alloc = OperationAllocation {
            gold_floor: 200,
            research_priority: Some(priority_tech),
            ..Default::default()
        };
        alloc.reserved_production_cities.insert(
            CityId(1),
            ProductionConstraint::Item(ProductionItem::Unit {
                unit: UnitKind::Archer,
            }),
        );
        alloc.reserved_production_cities.insert(
            CityId(2),
            ProductionConstraint::Item(ProductionItem::Unit {
                unit: UnitKind::Spearman,
            }),
        );
        alloc.reserved_production_cities.insert(
            CityId(3),
            ProductionConstraint::Item(ProductionItem::Building {
                building: BuildingKind::Walls,
            }),
        );
        alloc
            .reserved_production_cities
            .insert(CityId(4), ProductionConstraint::Preserve);

        let mut brain = full_hard(Faction::India, 19);
        brain.set_allocation(alloc.clone());
        let orders = brain.orders(&view);
        let violations = audit_final_order_ownership(&view, &orders, &alloc);
        assert!(
            violations.is_empty(),
            "combined production/research/gold violations: {violations:?}\norders={orders:?}"
        );
        assert_eq!(effective_top_tech(&view, &orders), Some(priority_tech));
    }

    #[test]
    fn full_pipeline_combined_allocation_zero_violations_and_deterministic_across_save_reload() {
        let enemy_city = Hex::new(11, 8);
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .gold(650)
            .known_techs(&[
                TechId::Irrigation,
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Writing,
            ])
            .city(1, ME, Hex::new(4, 8), 5)
            .city(2, ME, Hex::new(4, 12), 5)
            .city(9, ENEMY, enemy_city, 3)
            .unit(1, ME, UnitKind::Archer, Hex::new(9, 8))
            .unit(2, ME, UnitKind::Pikeman, Hex::new(10, 8))
            .unit(3, ME, UnitKind::Spearman, Hex::new(4, 8))
            .unit(20, ENEMY, UnitKind::Archer, Hex::new(12, 8))
            .build();
        view.diplomacy.legacy = true;
        view.turn = 45;
        view.economy.gold_per_turn.total = 35;
        view.cities[2].hp = 25;
        if let Some(u) = view.units.iter_mut().find(|u| u.id == UnitId(3)) {
            u.upgrade_cost = Some(120);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }

        let priority_tech = view.research.available.last().expect("available tech").tech;
        let mut alloc = OperationAllocation {
            gold_floor: 550,
            research_priority: Some(priority_tech),
            ..Default::default()
        };
        alloc.protected_units.insert(UnitId(2));
        alloc.protected_units.insert(UnitId(3));
        alloc.reserved_production_cities.insert(
            CityId(1),
            ProductionConstraint::Item(ProductionItem::Unit {
                unit: UnitKind::Archer,
            }),
        );
        alloc.reserved_production_cities.insert(
            CityId(2),
            ProductionConstraint::Item(ProductionItem::Building {
                building: BuildingKind::Walls,
            }),
        );

        let mut b1 = full_hard(Faction::India, 77);
        b1.set_allocation(alloc.clone());
        let saved = serde_json::to_string(&b1.opponent_memory().unwrap()).unwrap();

        let mut b2 = full_hard(Faction::India, 77);
        b2.restore_opponent_memory(serde_json::from_str(&saved).unwrap());

        let o1 = b1.orders(&view);
        let o2 = b2.orders(&view);
        assert_eq!(o1, o2, "save/reload must reproduce identical orders");
        let violations = audit_final_order_ownership(&view, &o1, &alloc);
        assert!(
            violations.is_empty(),
            "combined full-pipeline violations: {violations:?}\norders={o1:?}"
        );
    }

    #[test]
    fn stalk_settlers_cannot_steal_protected_unit_or_active_operation_roster() {
        use crate::Knobs;
        use crate::operation::{Operation, OperationKind};
        use crate::scripted::Planner;
        use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState, pair};
        use legatum_core::{PlayerId, TeamId};

        let third = PlayerId(3);
        let third_team = TeamId(3);
        let settler_pos = off(11, 5);
        let unit_pos = off(6, 5);
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city(1, ME, off(2, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(2, ME, UnitKind::Cataphract, unit_pos)
            .unit(50, third, UnitKind::Settler, settler_pos)
            .build();
        let mut p3 = view.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
        p3.id = third;
        p3.team = third_team;
        view.players.push(p3);
        view.diplomacy.legacy = false;
        view.turn = 85;
        let (a, b) = pair(view.team, third_team);
        view.diplomacy.relations.push(Relation {
            a,
            b,
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
        view.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: third_team,
                breach: false,
            },
            effective_turn: view.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
        });

        let make_planner = || {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Mongols),
                Faction::Mongols,
                7,
            );
            p.difficulty = AiDifficulty::Hard;
            p.decisions.settler_stalk = 3;
            p.decisions.settler_raid = 1;
            p
        };

        // 1. Control: unprotected Cataphract is commandeered by stalk_settlers.
        let mut ctl = make_planner();
        ctl.stalk_settlers();
        assert!(
            ctl.orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == UnitId(2))),
            "control must exercise stalk_settlers stealing Cataphract(2): {:?}",
            ctl.orders
        );

        // 2. Protected via OperationAllocation::protected_units -> untouched by stalk_settlers.
        let mut alloc_p = make_planner();
        alloc_p.allocation.protected_units.insert(UnitId(2));
        alloc_p.stalk_settlers();
        assert!(
            !alloc_p
                .orders
                .iter()
                .any(|o| order_unit(o) == Some(UnitId(2))),
            "stalk_settlers must not steal allocation.protected_units: {:?}",
            alloc_p.orders
        );

        // 3. Protected via active Operation::Strike roster -> untouched by stalk_settlers.
        let mut op_p = make_planner();
        op_p.decisions.operations = 1;
        let mut op = Operation::new(
            OperationKind::Strike {
                against: view.team_of(ENEMY),
                target: CityId(2),
                buy: false,
            },
            80,
            20,
            18,
        );
        op.started = true;
        op.roster.push(UnitId(2));
        op_p.campaigns.operation = Some(op);
        op_p.stalk_settlers();
        assert!(
            !op_p.orders.iter().any(|o| order_unit(o) == Some(UnitId(2))),
            "stalk_settlers must not steal active operation roster units: {:?}",
            op_p.orders
        );
    }

    #[test]
    fn plan_egress_honors_declare_war_attack_view_on_declaration_turn() {
        use crate::Knobs;
        use crate::scripted::Planner;
        use legatum_core::diplomacy::{Relation, RelationState, pair};

        let unit_pos = off(8, 5);
        let mut view = ViewBuilder::new(20, 14)
            .faction(Faction::Mongols)
            .city(1, ME, off(3, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .unit(16, ME, UnitKind::Cataphract, unit_pos)
            .owner(unit_pos, ENEMY)
            .build();
        view.diplomacy.legacy = false;
        view.turn = 75;
        let enemy_team = view.team_of(ENEMY);
        let (a, b) = pair(view.team, enemy_team);
        view.diplomacy.relations.push(Relation {
            a,
            b,
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });

        // 1. Control (still at Peace, no DeclareWar queued): plan_egress steps u16 out.
        let mut ctl = Planner::new(
            &view,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            7,
        );
        ctl.difficulty = AiDifficulty::Hard;
        ctl.plan_egress();
        assert!(
            ctl.orders.iter().any(|o| order_unit(o) == Some(UnitId(16))),
            "control at Peace must egress trapped u16: {:?}",
            ctl.orders
        );

        // 2. With DeclareWar { against: enemy_team, breach: false } already queued:
        //    plan_egress reads attack_view() and leaves u16 free for the assault!
        let mut war = Planner::new(
            &view,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            7,
        );
        war.difficulty = AiDifficulty::Hard;
        war.orders.push(Order::DeclareWar {
            against: enemy_team,
            breach: false,
        });
        war.plan_egress();
        assert!(
            !war.orders.iter().any(|o| order_unit(o) == Some(UnitId(16))),
            "plan_egress must not force u16 out of enemy borders on DeclareWar turn: {:?}",
            war.orders
        );
    }

    #[test]
    fn full_pipeline_active_strike_roster_survives_stalk_settlers_and_joint_tactics() {
        use crate::operation::{Operation, OperationKind, Phase};
        use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState, pair};
        use legatum_core::{PlayerId, TeamId};

        let third = PlayerId(3);
        let third_team = TeamId(3);
        let enemy_city = Hex::new(11, 8);
        let settler_pos = Hex::new(6, 5);
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .gold(250)
            .city(1, ME, Hex::new(3, 8), 5)
            .city(9, ENEMY, enemy_city, 4)
            .unit(1, ME, UnitKind::Archer, Hex::new(9, 8))
            .unit(2, ME, UnitKind::Cataphract, Hex::new(9, 7))
            .unit(3, ME, UnitKind::Pikeman, Hex::new(10, 8))
            .unit(20, ENEMY, UnitKind::Archer, Hex::new(12, 8))
            .unit(50, third, UnitKind::Settler, settler_pos)
            .build();
        let mut p3 = view.players.iter().find(|p| p.id == ENEMY).unwrap().clone();
        p3.id = third;
        p3.team = third_team;
        view.players.push(p3);
        view.diplomacy.legacy = false;
        view.turn = 85;
        view.cities[1].hp = 30;
        let enemy_team = view.team_of(ENEMY);
        let (a1, b1) = pair(view.team, enemy_team);
        let (a2, b2) = pair(view.team, third_team);
        view.diplomacy.relations.extend([
            Relation {
                a: a1,
                b: b1,
                state: RelationState::War,
                effective_turn: 70,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![view.team],
            },
            Relation {
                a: a2,
                b: b2,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
        ]);
        view.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: third_team,
                breach: false,
            },
            effective_turn: view.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
        });

        let make_op = || {
            let mut op = Operation::new(
                OperationKind::Strike {
                    against: enemy_team,
                    target: CityId(9),
                    buy: false,
                },
                75,
                25,
                18,
            );
            op.started = true;
            op.phase = Phase::Strike;
            op.roster = vec![UnitId(1), UnitId(2), UnitId(3)];
            op
        };

        let mut full_b = full_hard(Faction::Mongols, 42);
        full_b.decisions.operations = 1;
        full_b.set_operation(make_op());
        let full_orders = full_b.orders(&view);

        let mut no_jt_cfg = SearchConfig::experimental_full();
        no_jt_cfg.joint_tactics = false;
        let mut no_jt_b =
            ScriptedBrain::with_difficulty(Faction::Mongols, 42, ME, AiDifficulty::Hard)
                .with_search(no_jt_cfg);
        no_jt_b.decisions.operations = 1;
        no_jt_b.set_operation(make_op());
        let no_jt_orders = no_jt_b.orders(&view);

        // 1. joint_tactics must NOT override ANY active Strike roster unit's order.
        for uid in [UnitId(1), UnitId(2), UnitId(3)] {
            let full_u = full_orders.iter().find(|o| order_unit(o) == Some(uid));
            let no_jt_u = no_jt_orders.iter().find(|o| order_unit(o) == Some(uid));
            assert_eq!(
                full_u, no_jt_u,
                "joint_tactics overrode active Strike roster unit {uid:?}: full={full_u:?} vs no_jt={no_jt_u:?}"
            );
        }

        // 2. stalk_settlers must NOT divert Cataphract(2) toward the third-party Settler.
        let cataphract_order = full_orders
            .iter()
            .find(|o| order_unit(o) == Some(UnitId(2)));
        assert!(
            !matches!(
                cataphract_order,
                Some(Order::MoveUnit { to, .. }) if to.distance(settler_pos) <= 1
            ),
            "Cataphract(2) on Strike roster must not be diverted to stalk third-party Settler: {cataphract_order:?}"
        );
    }

    #[test]
    fn retire_obsolete_skips_protected_units() {
        let mut vb = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(4, 6), 4)
            .city(2, ENEMY, off(20, 6), 4);
        for i in 0..3 {
            vb = vb.unit(10 + i, ME, UnitKind::Scout, off(6 + i as i32, 8));
        }
        let mut v = vb.build();
        for u in v.units.iter_mut() {
            u.kind = UnitKind::Spearman;
            u.upgrade_to = None;
            u.military = true;
        }
        let me = v.me;
        for pl in v.players.iter_mut().filter(|p| p.id == me) {
            pl.era = 6;
        }

        // Control: unprotected obsolete Spearman gets disbanded.
        let mut ctl = crate::fixture::planner(&v, 1);
        ctl.difficulty = AiDifficulty::Hard;
        ctl.retire_obsolete();
        assert!(
            ctl.orders
                .iter()
                .any(|o| matches!(o, Order::DisbandUnit { .. })),
            "control must exercise retire_obsolete disbanding: {:?}",
            ctl.orders
        );

        // Protected: none of the protected units may be disbanded.
        let mut prot = crate::fixture::planner(&v, 1);
        prot.difficulty = AiDifficulty::Hard;
        for i in 0..3 {
            prot.allocation.protected_units.insert(UnitId(10 + i));
        }
        prot.retire_obsolete();
        assert!(
            !prot
                .orders
                .iter()
                .any(|o| matches!(o, Order::DisbandUnit { .. })),
            "retire_obsolete must skip protected_units: {:?}",
            prot.orders
        );
    }

    #[test]
    fn finish_for_score_respects_reserved_production() {
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let market = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        let mut v = ViewBuilder::new(14, 14)
            .city_with_detail(1, ME, off(6, 6), 3)
            .producing(1, spear, 100)
            .build();
        v.turn = 37;
        v.turn_limit = Some(40);
        v.rule_experiments.score_victory = true;
        let d = v.cities[0].detail.as_mut().unwrap();
        let mut m = d.options[0].clone();
        m.item = market;
        m.turns = 4;
        m.resource_blocker = None;
        d.options
            .retain(|o| matches!(o.item, ProductionItem::Unit { .. }));
        d.options.push(m);

        // Control: finish_for_score switches city 1 from Spearman to Market.
        let mut ctl = full_hard(Faction::India, 1);
        let ctl_orders = ctl.orders(&v);
        assert!(
            ctl_orders.contains(&Order::SetProduction {
                city: CityId(1),
                item: market,
            }),
            "control must exercise finish_for_score switching to Market: {ctl_orders:?}"
        );

        // Reserved Item(Spearman) and Preserve both survive finish_for_score.
        for constraint in [
            ProductionConstraint::Item(spear),
            ProductionConstraint::Preserve,
        ] {
            let mut b = full_hard(Faction::India, 1);
            let mut a = OperationAllocation::default();
            a.reserved_production_cities.insert(CityId(1), constraint);
            b.set_allocation(a.clone());
            let orders = b.orders(&v);
            assert_eq!(
                effective_city_production(&v, &orders, CityId(1)),
                Some(spear),
                "finish_for_score must not overwrite {constraint:?}: {orders:?}"
            );
            assert!(
                audit_final_order_ownership(&v, &orders, &a).is_empty(),
                "ownership violations for {constraint:?}: {:?}",
                audit_final_order_ownership(&v, &orders, &a)
            );
        }
    }

    #[test]
    fn execute_snipe_and_execute_hold_skip_protected_units() {
        use crate::plan::{Plan, PlanKind};

        let mut v = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Horseman, off(7, 5))
            .unit(20, ENEMY, UnitKind::Settler, off(8, 5))
            .build();
        v.diplomacy.legacy = true;
        let against = v.team_of(ENEMY);

        // 1. Snipe control: moves unprotected Horseman(10) onto Settler(20).
        let mut ctl = crate::fixture::planner(&v, 1);
        ctl.difficulty = AiDifficulty::Hard;
        ctl.plan_routing = true;
        ctl.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Snipe {
                against,
                settler: UnitId(20),
                by: UnitId(10),
            },
            start_turn: 1,
            review_turn: 99,
            reserve: 0,
            value: 1,
            terms: vec![],
            breach: false,
            misses: 0,
        });
        ctl.execute_snipe();
        assert!(
            ctl.orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, .. } if *unit == UnitId(10))),
            "control execute_snipe must order unprotected Horseman(10): {:?}",
            ctl.orders
        );

        // 2. Snipe protected: Horseman(10) is skipped.
        let mut prot = crate::fixture::planner(&v, 1);
        prot.difficulty = AiDifficulty::Hard;
        prot.plan_routing = true;
        prot.allocation.protected_units.insert(UnitId(10));
        prot.campaigns.plan.active = ctl.campaigns.plan.active.clone();
        prot.execute_snipe();
        assert!(
            !prot
                .orders
                .iter()
                .any(|o| order_unit(o) == Some(UnitId(10))),
            "execute_snipe must skip protected unit: {:?}",
            prot.orders
        );

        // 3. Hold protected: Horseman(10) adjacent to CityId(1) is not pulled into Hold.
        let mut hold_v = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Horseman, off(5, 5))
            .build();
        hold_v.diplomacy.legacy = true;
        let mut hold_p = crate::fixture::planner(&hold_v, 1);
        hold_p.difficulty = AiDifficulty::Hard;
        hold_p.plan_routing = true;
        hold_p.allocation.protected_units.insert(UnitId(10));
        hold_p.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Hold { city: CityId(1) },
            start_turn: 1,
            review_turn: 99,
            reserve: 0,
            value: 1,
            terms: vec![],
            breach: false,
            misses: 0,
        });
        hold_p.execute_hold();
        assert!(
            !hold_p
                .orders
                .iter()
                .any(|o| order_unit(o) == Some(UnitId(10))),
            "execute_hold must skip protected unit: {:?}",
            hold_p.orders
        );
    }

    #[test]
    fn enforce_gold_floor_preserves_diplomacy_and_drops_only_discretionary_purchases() {
        let mut v = ViewBuilder::new(20, 14)
            .gold(300)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Spearman, off(5, 5))
            .build();
        if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_cost = Some(100);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }
        let (me, en) = (v.team, v.team_of(ENEMY));
        let id = legatum_core::diplomacy::ProposalId(7);
        v.diplomacy
            .proposals
            .push(legatum_core::diplomacy::PeaceProposal {
                explanation: None,
                proposer: ENEMY,
                respond_by: 99,
                relation_version: 1,
                id,
                from: en,
                to: me,
                kind: legatum_core::diplomacy::TreatyKind::Peace,
                created_turn: 1,
                gold: -100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
                consents: vec![en],
                needs: vec![me],
                required_teams: vec![en, me],
            });

        let peace_accept = Order::RespondToProposal {
            proposal: id,
            accept: true,
            explanation: None,
        };
        let discretionary = Order::UpgradeUnit { unit: UnitId(10) };
        let mut orders = vec![peace_accept.clone(), discretionary.clone()];
        let dropped = OperationAllocation {
            gold_floor: 250,
            ..Default::default()
        }
        .enforce_gold_floor(&v, &mut orders);

        assert!(
            orders.contains(&peace_accept),
            "enforce_gold_floor must NEVER drop non-discretionary peace acceptance: {orders:?}"
        );
        assert!(
            !orders.contains(&discretionary),
            "enforce_gold_floor must drop discretionary upgrade breaching floor: {orders:?}"
        );
        assert_eq!(dropped, vec![(discretionary, 100)]);
    }

    #[test]
    fn settle_insolvency_disbands_protected_unit_only_as_last_resort_with_trace() {
        let mut vb = ViewBuilder::new(20, 14)
            .gold(0)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4);
        for i in 0..8 {
            vb = vb.unit(
                10 + i,
                ME,
                UnitKind::Spearman,
                off(5 + (i % 4) as i32, 5 + (i / 4) as i32),
            );
        }
        let mut v = vb.build();
        v.economy.gold_per_turn.total = -1;
        v.economy.bankruptcy = Some(legatum_core::forecast::BankruptcyForecast {
            gold: legatum_core::Breakdown {
                total: -1,
                ..Default::default()
            },
            disband: None,
        });

        // 1. When an unprotected unit is available (UnitId(17)), protected units (10..17)
        //    must be spared while the unprotected unit covers the deficit.
        let mut b_mixed = ScriptedBrain::with_difficulty(Faction::India, 1, ME, AiDifficulty::Hard);
        let mut mixed_alloc = OperationAllocation::default();
        for id in 10..17 {
            mixed_alloc.protected_units.insert(UnitId(id));
        }
        b_mixed.set_allocation(mixed_alloc);
        let (mixed_orders, mixed_trace) = b_mixed.order_diagnosis(&v);
        assert!(
            mixed_orders.contains(&Order::DisbandUnit { unit: UnitId(17) }),
            "unprotected unit must be disbanded before any protected unit: {mixed_orders:?}"
        );
        for id in 10..17 {
            assert!(
                !mixed_orders.contains(&Order::DisbandUnit { unit: UnitId(id) }),
                "protected UnitId({id}) must be spared while unprotected unit covers deficit: {mixed_orders:?}"
            );
        }
        assert!(
            !mixed_trace
                .decisions
                .iter()
                .any(|d| d.domain == "allocation" && d.outcome == "overridden"),
            "no override trace should fire when protected units were spared"
        );

        // 2. When ALL 8 units are protected, bankruptcy still disbands as absolute last resort
        //    AND emits a typed `bankruptcy_insolvency` override trace row.
        let mut b = ScriptedBrain::with_difficulty(Faction::India, 1, ME, AiDifficulty::Hard);
        let mut alloc = OperationAllocation::default();
        for id in 10..18 {
            alloc.protected_units.insert(UnitId(id));
        }
        b.set_allocation(alloc);
        let (orders, trace) = b.order_diagnosis(&v);
        let disbanded = orders
            .iter()
            .filter(|o| matches!(o, Order::DisbandUnit { .. }))
            .count();
        assert!(
            disbanded > 0,
            "when all units are protected, bankruptcy must still disband as last resort: {orders:?}"
        );
        let override_row = trace.decisions.iter().find(|d| {
            d.domain == "allocation"
                && d.outcome == "overridden"
                && d.gate.as_deref() == Some("bankruptcy_insolvency")
        });
        assert!(
            override_row.is_some(),
            "last-resort bankruptcy disband of protected unit must emit typed override trace: {:?}",
            trace.decisions
        );
    }

    #[test]
    fn prune_stale_cleans_dead_units_lost_cities_known_tech_and_expired_floor() {
        let mut v = ViewBuilder::new(20, 14)
            .known_techs(&[TechId::Masonry])
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Spearman, off(5, 5))
            .build();
        v.turn = 25;

        let mut alloc = OperationAllocation {
            gold_floor: 300,
            research_priority: Some(TechId::Masonry),
            expires_turn: Some(30),
            ..Default::default()
        };
        alloc.protected_units.insert(UnitId(10)); // alive
        alloc.protected_units.insert(UnitId(99)); // dead
        alloc
            .reserved_production_cities
            .insert(CityId(1), ProductionConstraint::Preserve); // owned
        alloc
            .reserved_production_cities
            .insert(CityId(2), ProductionConstraint::Preserve); // enemy city

        alloc.prune_stale(&v);
        assert_eq!(alloc.gold_floor, 300);
        assert_eq!(alloc.protected_units, BTreeSet::from([UnitId(10)]));
        assert_eq!(
            alloc.reserved_production_cities,
            BTreeMap::from([(CityId(1), ProductionConstraint::Preserve)])
        );
        assert_eq!(alloc.research_priority, None);
        assert_eq!(alloc.expires_turn, Some(30));

        // Once turn reaches expires_turn, the entire allocation clears.
        v.turn = 30;
        alloc.prune_stale(&v);
        assert!(alloc.is_empty(), "expired allocation must clear: {alloc:?}");
    }

    #[test]
    fn audit_final_order_ownership_catches_actions_and_aircraft_orders() {
        use legatum_core::orders::Action;

        let v = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ME, off(10, 5), 4)
            .unit(10, ME, UnitKind::Spearman, off(4, 5))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        let mut alloc = OperationAllocation::default();
        alloc.protected_units.insert(UnitId(10));
        alloc.protected_units.insert(UnitId(30));

        let violating_orders = [
            Order::Action {
                action: Action::RetireVeteran { unit: UnitId(10) },
            },
            Order::Action {
                action: Action::PayAgeCard {
                    era: 2,
                    units: vec![UnitId(10)],
                },
            },
            Order::AirStrike {
                plane: UnitId(30),
                target: off(8, 5),
            },
            Order::Rebase {
                plane: UnitId(30),
                to: CityId(2),
            },
            Order::AirHeal { plane: UnitId(30) },
            Order::AirRecon {
                plane: UnitId(30),
                target: off(8, 5),
            },
            Order::UpgradeAircraft {
                plane: UnitId(30),
                to: None,
            },
        ];
        for ord in violating_orders {
            let violations = audit_final_order_ownership(&v, std::slice::from_ref(&ord), &alloc);
            assert!(
                !violations.is_empty(),
                "audit must flag protected unit/aircraft violation for {ord:?}"
            );
        }

        // Free PromoteUnit remains allowed.
        let promo = Order::PromoteUnit {
            unit: UnitId(10),
            perk: legatum_core::VeteranPerk::Dogfighter,
        };
        assert!(audit_final_order_ownership(&v, &[promo], &alloc).is_empty());
    }

    #[test]
    fn hard_rome_founder_and_castrum_paths_skip_protected_veterans() {
        let home = Hex::new(10, 8);
        let site_a = Hex::new(home.q, home.r + 4);
        let site_b = Hex::new(home.q + 4, home.r + 4);

        // 1. Full-HP veteran on legal site (`plan_rome_found_now`) + wounded veteran in walled
        //    Castrum (`rome_castrum_upgrade_heals`) + safe wounded veteran (`healing`) +
        //    exposed wounded veteran (`exposed`).
        let mut v = ViewBuilder::new(40, 24)
            .faction(Faction::Rome)
            .gold(600)
            .city(1, ME, home, 4)
            .walled(1)
            .city(2, ME, Hex::new(home.q + 4, home.r), 4)
            .unit(100, ME, UnitKind::Spearman, Hex::new(home.q + 4, home.r))
            .unit(101, ME, UnitKind::Spearman, Hex::new(home.q + 5, home.r))
            .unit(10, ME, UnitKind::Spearman, site_a) // full-HP founder
            .unit_hp(11, ME, UnitKind::Spearman, home, 70) // wounded in Castrum
            .unit_hp(12, ME, UnitKind::Spearman, site_b, 70) // safe wounded veteran
            .unit_hp(
                13,
                ME,
                UnitKind::Spearman,
                Hex::new(home.q + 10, home.r),
                60,
            ) // exposed wounded
            .unit(
                200,
                ENEMY,
                UnitKind::Spearman,
                Hex::new(home.q + 11, home.r),
            )
            .build();
        v.economy.gold_per_turn.total = 40;
        for id in [10, 11, 12, 13] {
            let u = v.units.iter_mut().find(|u| u.id == UnitId(id)).unwrap();
            u.level = 1;
            u.xp = Some(20);
        }
        if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(11)) {
            u.upgrade_cost = Some(100);
            u.upgrade_to = Some(UnitKind::Phalangite);
        }

        // Control: all 4 paths act on unprotected veterans (found, castrum upgrade, skip heal, retreat).
        let mut ctl = crate::fixture::planner(&v, 7);
        ctl.difficulty = AiDifficulty::Hard;
        ctl.decisions.rome_found_now = 1;
        ctl.plan_settlers();
        for id in [10, 11, 12, 13] {
            assert!(
                ctl.orders.iter().any(|o| order_affects_unit(o, UnitId(id))),
                "control must exercise Hard Rome path on UnitId({id}): {:?}",
                ctl.orders
            );
        }

        // Protected: NONE of the 4 protected veterans receive orders in `plan_settlers`.
        let mut prot_alloc = OperationAllocation::default();
        for id in [10, 11, 12, 13] {
            prot_alloc.protected_units.insert(UnitId(id));
        }
        let mut prot = crate::fixture::planner(&v, 7);
        prot.difficulty = AiDifficulty::Hard;
        prot.decisions.rome_found_now = 1;
        prot.allocation = prot_alloc.clone();
        prot.plan_settlers();
        let violations = audit_final_order_ownership(&v, &prot.orders, &prot_alloc);
        assert!(
            violations.is_empty(),
            "Hard Rome plan_settlers violated protected veterans: {violations:?}\norders={:?}",
            prot.orders
        );

        // 2. Legacy `founders` branch (`rome_found_now = 0`): control founds/moves UnitId(10),
        //    protected leaves UnitId(10) untouched.
        let mut v_legacy = v.clone();
        v_legacy.diplomacy.legacy = false;
        let mut ctl_leg = crate::fixture::planner(&v_legacy, 7);
        ctl_leg.difficulty = AiDifficulty::Hard;
        ctl_leg.decisions.rome_found_now = 0;
        ctl_leg.plan_settlers();
        assert!(
            ctl_leg
                .orders
                .iter()
                .any(|o| order_affects_unit(o, UnitId(10))),
            "control legacy Rome founder must order UnitId(10): {:?}",
            ctl_leg.orders
        );
        let mut prot_leg = crate::fixture::planner(&v_legacy, 7);
        prot_leg.difficulty = AiDifficulty::Hard;
        prot_leg.decisions.rome_found_now = 0;
        prot_leg.allocation = prot_alloc.clone();
        prot_leg.plan_settlers();
        assert!(
            audit_final_order_ownership(&v_legacy, &prot_leg.orders, &prot_alloc).is_empty(),
            "legacy Rome founders violated protected veterans: {:?}",
            prot_leg.orders
        );

        // 3. Full Hard pipeline end-to-end check on protected Rome veterans.
        let mut brain = full_hard(Faction::Rome, 7);
        brain.set_allocation(prot_alloc.clone());
        let full_orders = brain.orders(&v);
        let full_violations = audit_final_order_ownership(&v, &full_orders, &prot_alloc);
        assert!(
            full_violations.is_empty(),
            "full Hard Rome pipeline violated protected veterans: {full_violations:?}\norders={full_orders:?}"
        );
    }

    #[test]
    fn sparta_retire_veteran_skips_protected_units() {
        use legatum_core::orders::Action;
        use legatum_core::rules::actions::{RetireVeteranView, RetireView};
        use legatum_core::view::TeamStanding;
        use legatum_core::{PlayerId, TeamId};

        let mut v = ViewBuilder::new(30, 20)
            .faction(Faction::Sparta)
            .city(1, ME, off(3, 3), 6)
            .city(2, ME, off(3, 10), 6)
            .city(3, ENEMY, off(24, 10), 6)
            .unit(90, ME, UnitKind::Spearman, off(3, 3))
            .unit(91, ME, UnitKind::Spearman, off(3, 10))
            .unit(10, ME, UnitKind::Spearman, off(3, 3))
            .build();
        v.turn = 200;
        v.turn_limit = None;
        v.players[0].faction_goal_done = false;
        v.standings = vec![TeamStanding {
            team: TeamId(0),
            members: vec![ME, PlayerId(1)],
            vp: 18,
            target: 20,
            victory_hold: None,
        }]
        .into();
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Agoge);
        let u10 = v.units.iter_mut().find(|u| u.id == UnitId(10)).unwrap();
        u10.level = legatum_core::goals::SPARTA_RETIRE_LEVEL;
        v.actions.retire = Some(RetireView {
            retired: 2,
            target: 3,
            level: legatum_core::goals::SPARTA_RETIRE_LEVEL,
            shrines: vec![CityId(1)],
            veterans: vec![RetireVeteranView {
                unit: UnitId(10),
                level: legatum_core::goals::SPARTA_RETIRE_LEVEL,
                blocker: None,
            }],
        });

        // Control: unprotected veteran 10 IS retired in full pipeline.
        let mut ctl = full_hard(Faction::Sparta, 7);
        let ctl_orders = ctl.orders(&v);
        assert!(
            ctl_orders.contains(&Order::Action {
                action: Action::RetireVeteran { unit: UnitId(10) },
            }),
            "control Sparta must retire unprotected veteran 10: {ctl_orders:?}"
        );

        // Protected: veteran 10 is NOT retired in ScriptedBrain::orders or SearchBrain::orders.
        let mut alloc = OperationAllocation::default();
        alloc.protected_units.insert(UnitId(10));

        let mut prot = full_hard(Faction::Sparta, 7);
        prot.set_allocation(alloc.clone());
        let prot_orders = prot.orders(&v);
        let violations = audit_final_order_ownership(&v, &prot_orders, &alloc);
        assert!(
            violations.is_empty(),
            "Sparta ScriptedBrain retired/ordered protected veteran 10: {violations:?}\norders={prot_orders:?}"
        );

        let mut sb_inner = full_hard(Faction::Sparta, 7);
        sb_inner.set_allocation(alloc.clone());
        let mut sb = crate::search::SearchBrain::new(sb_inner, SearchConfig::experimental_full());
        let sb_orders = sb.orders(&v);
        let sb_violations = audit_final_order_ownership(&v, &sb_orders, &alloc);
        assert!(
            sb_violations.is_empty(),
            "Sparta SearchBrain retired/ordered protected veteran 10: {sb_violations:?}\norders={sb_orders:?}"
        );
    }

    #[test]
    fn triumph_age_card_skips_protected_veterans() {
        use crate::fixture::{age_card, set_armies};
        use legatum_core::objectives::Objective;
        use legatum_core::orders::Action;

        let mut v = ViewBuilder::new(30, 16)
            .city(1, ME, off(4, 8), 6)
            .walled(1)
            .city(2, ENEMY, off(12, 8), 5)
            .unit(10, ME, UnitKind::Pikeman, off(4, 8))
            .unit(11, ME, UnitKind::Pikeman, off(5, 9))
            .unit(12, ME, UnitKind::Spearman, off(3, 9))
            .unit(13, ME, UnitKind::Pikeman, off(3, 7))
            .build();
        v.diplomacy.legacy = false;
        age_card(&mut v, 2, Objective::Triumph, 3, 1);
        v.objective_progress[0].veterans = vec![UnitId(10), UnitId(11), UnitId(12)];
        set_armies(&mut v, &[(ME, 400), (ENEMY, 200)]);

        // Control: weakest field veteran UnitId(12) IS retired by Triumph.
        let mut ctl = full_hard(Faction::India, 7);
        let ctl_orders = ctl.orders(&v);
        assert!(
            ctl_orders.contains(&Order::Action {
                action: Action::PayAgeCard {
                    era: 2,
                    units: vec![UnitId(12)],
                },
            }),
            "control Triumph must retire unprotected veteran 12: {ctl_orders:?}"
        );

        // Protect UnitId(12) only: Triumph skips 12 and uses unprotected UnitId(11) instead.
        let mut alloc_one = OperationAllocation::default();
        alloc_one.protected_units.insert(UnitId(12));
        let mut prot_one = full_hard(Faction::India, 7);
        prot_one.set_allocation(alloc_one.clone());
        let orders_one = prot_one.orders(&v);
        assert!(
            orders_one.contains(&Order::Action {
                action: Action::PayAgeCard {
                    era: 2,
                    units: vec![UnitId(11)],
                },
            }),
            "Triumph should pick unprotected fallback veteran 11 when 12 is protected: {orders_one:?}"
        );
        assert!(
            audit_final_order_ownership(&v, &orders_one, &alloc_one).is_empty(),
            "protected veteran 12 violated: {:?}",
            audit_final_order_ownership(&v, &orders_one, &alloc_one)
        );

        // Protect ALL 3 Triumph candidates: Triumph is NOT paid at all.
        let mut alloc_all = OperationAllocation::default();
        for id in [10, 11, 12] {
            alloc_all.protected_units.insert(UnitId(id));
        }
        let mut prot_all = full_hard(Faction::India, 7);
        prot_all.set_allocation(alloc_all.clone());
        let orders_all = prot_all.orders(&v);
        assert!(
            !orders_all.iter().any(|o| matches!(
                o,
                Order::Action {
                    action: Action::PayAgeCard { .. }
                }
            )),
            "Triumph must not fire when all candidate veterans are protected: {orders_all:?}"
        );
        assert!(
            audit_final_order_ownership(&v, &orders_all, &alloc_all).is_empty(),
            "protected Triumph veterans violated: {:?}",
            audit_final_order_ownership(&v, &orders_all, &alloc_all)
        );
    }

    #[test]
    fn extend_air_skips_protected_aircraft_for_upgrades_strikes_and_rebases() {
        let mut v = ViewBuilder::new(22, 14)
            .faction(Faction::Athens)
            .gold(800)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::Writing,
                TechId::Feudalism,
                TechId::Flight,
                TechId::AirPower,
            ])
            .city(1, ME, off(4, 5), 6)
            .city(2, ENEMY, off(10, 5), 5)
            .unit(20, ENEMY, UnitKind::Spearman, off(9, 5))
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        v.diplomacy.legacy = true;
        v.turn = 80;
        v.economy.gold_per_turn.total = 40;
        if let Some(a) = v.aircraft.iter_mut().find(|a| a.id == UnitId(30)) {
            a.upgrade_cost = Some(150);
            a.upgrade_options
                .push(legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Fighter,
                    to: UnitKind::Fighter,
                    cost: 150,
                });
        }

        // Control: Biplane(30) upgrades and Bomber(31) strikes.
        let mut ctl = full_hard(Faction::Athens, 7);
        let ctl_orders = ctl.orders(&v);
        assert!(
            ctl_orders.iter().any(|o| order_affects_unit(o, UnitId(30)))
                && ctl_orders.iter().any(|o| order_affects_unit(o, UnitId(31))),
            "control must order both aircraft 30 and 31: {ctl_orders:?}"
        );

        // Protected: neither protected aircraft is upgraded, struck with, or rebased.
        let mut alloc = OperationAllocation::default();
        alloc.protected_units.insert(UnitId(30));
        alloc.protected_units.insert(UnitId(31));
        let mut prot = full_hard(Faction::Athens, 7);
        prot.set_allocation(alloc.clone());
        let prot_orders = prot.orders(&v);
        let violations = audit_final_order_ownership(&v, &prot_orders, &alloc);
        assert!(
            violations.is_empty(),
            "extend_air ordered protected aircraft: {violations:?}\norders={prot_orders:?}"
        );

        // Split plan + add_air_orders path (used by SearchBrain) also skips protected aircraft.
        let mut split = full_hard(Faction::Athens, 7);
        split.set_allocation(alloc.clone());
        let mut split_orders = split.plan(&v);
        split.add_air_orders(&v, &mut split_orders);
        let split_violations = audit_final_order_ownership(&v, &split_orders, &alloc);
        assert!(
            split_violations.is_empty(),
            "add_air_orders ordered protected aircraft: {split_violations:?}\norders={split_orders:?}"
        );
    }

    #[test]
    fn hold_capital_guard_skips_protected_settlers() {
        let mut v = ViewBuilder::new(20, 14)
            .city(1, ME, off(4, 5), 4)
            .city(2, ENEMY, off(14, 5), 4)
            .unit(10, ME, UnitKind::Settler, off(6, 5))
            .unit(20, ENEMY, UnitKind::Spearman, off(6, 7))
            .build();
        v.diplomacy.legacy = true;
        v.cities[0].is_capital = true;
        v.cities[0].original_capital = true;
        v.cities[0].original_capital_of = Some(ME);

        // Control: hold_capital_guard recalls unprotected Settler(10) to the empty capital.
        let mut ctl = crate::fixture::planner(&v, 7);
        ctl.difficulty = AiDifficulty::Hard;
        ctl.decisions.capitals = 1;
        ctl.guard_exposed_settlers(&[]);
        assert!(
            ctl.orders.contains(&Order::MoveUnit {
                unit: UnitId(10),
                to: off(4, 5),
            }),
            "control hold_capital_guard must recall unprotected Settler(10): {:?}",
            ctl.orders
        );

        // Protected: hold_capital_guard does NOT touch protected Settler(10).
        let mut alloc = OperationAllocation::default();
        alloc.protected_units.insert(UnitId(10));
        let mut prot = crate::fixture::planner(&v, 7);
        prot.difficulty = AiDifficulty::Hard;
        prot.decisions.capitals = 1;
        prot.allocation = alloc.clone();
        prot.guard_exposed_settlers(&[]);
        assert!(
            audit_final_order_ownership(&v, &prot.orders, &alloc).is_empty(),
            "hold_capital_guard must skip protected Settler(10): {:?}",
            prot.orders
        );
    }

    /// Build a real `GameState` with two players (`me` = PlayerId(0), `rival` = PlayerId(1)),
    /// fully explored for `me`, suitable for running `ScriptedBrain::orders` and validating the
    /// final order list with core's `validate_city_orders`.
    fn real_city_reservation_state(
        faction: Faction,
        pop: i32,
        gold: i32,
        turn: u32,
        techs: &[TechId],
        producing: Option<ProductionItem>,
    ) -> (legatum_core::GameState, legatum_core::PlayerId, CityId) {
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::rules::cities::found_city;
        use legatum_core::state::{GameSetup, Map};
        use legatum_core::types::{PlayerId, Terrain};
        use legatum_core::visibility::update_explored;

        let mut setup = GameSetup::all_ai(7);
        setup.barbarians = false;
        setup.width = 24;
        setup.height = 16;
        setup.players.truncate(2);
        setup.players[0].faction = faction;
        setup.players[1].faction = Faction::Byzantium;
        let map = Map::new(setup.width, setup.height, Terrain::Grassland);
        let me = PlayerId(0);
        let rival = PlayerId(1);
        let mut state = blank_game(&setup, map);
        state.turn = turn;
        state.player_mut(me).gold = gold;
        for &tech in techs {
            state.player_mut(me).techs.insert(tech);
        }
        let s1 = spawn_unit(&mut state, me, UnitKind::Settler, off(4, 8));
        let city_id = found_city(&mut state, s1, &mut Vec::new()).unwrap();
        let s2 = spawn_unit(&mut state, rival, UnitKind::Settler, off(20, 8));
        found_city(&mut state, s2, &mut Vec::new()).unwrap();
        let city = state.cities.get_mut(&city_id).unwrap();
        city.population = pop;
        city.producing = producing;
        for i in 0..state.map.len() {
            state.player_mut(me).explored.set(i);
        }
        update_explored(&mut state);
        (state, me, city_id)
    }

    #[test]
    fn reserved_settler_reconciles_with_surviving_or_floor_cancelled_settler_buy() {
        use legatum_core::rules::cities::validate_city_orders;
        use legatum_core::view::player_view;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        // City at exact minimum Settler population (2) producing Spearman, with plenty of Gold
        // and open land so Hard naturally buys a Settler this turn.
        let (state, me, city_id) = real_city_reservation_state(
            Faction::India,
            data::SETTLER_MIN_POP,
            600,
            15,
            &[],
            Some(spearman),
        );
        let view = player_view(&state, me);

        // (a) Surviving BuyItem(Settler) drops pop 2 -> 1: reservation Item(Settler) must NOT
        //     re-append an illegal SetProduction(Settler), and final orders pass validate_city_orders.
        let mut survive_alloc = OperationAllocation::default();
        survive_alloc
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Item(settler));
        let mut brain = full_hard(Faction::India, 7);
        brain.set_allocation(survive_alloc);
        let survive_orders = brain.orders(&view);
        assert!(
            survive_orders.contains(&Order::BuyItem {
                city: city_id,
                item: settler,
            }),
            "precondition: full Hard pipeline must buy Settler in pop-2 city: {survive_orders:?}"
        );
        assert!(
            !survive_orders.contains(&Order::SetProduction {
                city: city_id,
                item: settler,
            }),
            "surviving Settler buy at min pop must prevent illegal SetProduction(Settler): {survive_orders:?}"
        );
        let errors = validate_city_orders(&state, me, &survive_orders);
        assert!(
            errors.is_empty(),
            "final orders with surviving Settler buy failed validate_city_orders: {errors:?}\norders={survive_orders:?}"
        );

        // Also confirm explicit fallback preservation when an idle city already chose a legal
        // fallback SetProduction(Archer) before enforce_reserved_production runs after floor.
        let (idle_state, _, idle_city) =
            real_city_reservation_state(Faction::India, data::SETTLER_MIN_POP, 600, 15, &[], None);
        let idle_view = player_view(&idle_state, me);
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let mut p = crate::fixture::planner(&idle_view, 7);
        p.allocation
            .reserved_production_cities
            .insert(idle_city, ProductionConstraint::Item(settler));
        p.orders = vec![
            Order::BuyItem {
                city: idle_city,
                item: settler,
            },
            Order::SetProduction {
                city: idle_city,
                item: archer,
            },
        ];
        let _ = p.allocation.enforce_gold_floor(&idle_view, &mut p.orders);
        p.enforce_reserved_production();
        assert!(
            p.orders.contains(&Order::SetProduction {
                city: idle_city,
                item: archer,
            }),
            "must preserve legal fallback SetProduction(Archer) when Settler buy makes Item(Settler) illegal: {:?}",
            p.orders
        );
        assert!(
            !p.orders.contains(&Order::SetProduction {
                city: idle_city,
                item: settler,
            }),
            "must not emit illegal SetProduction(Settler): {:?}",
            p.orders
        );
        assert!(
            validate_city_orders(&idle_state, me, &p.orders).is_empty(),
            "fallback orders failed validate_city_orders: {:?}",
            validate_city_orders(&idle_state, me, &p.orders)
        );

        // (c) Inverse case: gold_floor cancels BuyItem(Settler) -> enforce_reserved_production
        //     runs AFTER enforce_gold_floor, sees the buy did not survive, and legally emits
        //     SetProduction(Settler), passing validate_city_orders.
        let mut floor_alloc = OperationAllocation {
            gold_floor: state.player(me).gold,
            ..Default::default()
        };
        floor_alloc
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Item(settler));
        let mut floor_brain = full_hard(Faction::India, 7);
        floor_brain.set_allocation(floor_alloc);
        let floor_orders = floor_brain.orders(&view);
        assert!(
            !floor_orders.contains(&Order::BuyItem {
                city: city_id,
                item: settler,
            }),
            "gold_floor must cancel BuyItem(Settler): {floor_orders:?}"
        );
        assert!(
            floor_orders.contains(&Order::SetProduction {
                city: city_id,
                item: settler,
            }),
            "after gold_floor cancels BuyItem(Settler), reservation must legally emit SetProduction(Settler): {floor_orders:?}"
        );
        let floor_errors = validate_city_orders(&state, me, &floor_orders);
        assert!(
            floor_errors.is_empty(),
            "final orders after floor-cancelled Settler buy failed validate_city_orders: {floor_errors:?}\norders={floor_orders:?}"
        );
    }

    #[test]
    fn reserved_building_reconciles_with_surviving_or_floor_cancelled_building_buy() {
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::cities::validate_city_orders;
        use legatum_core::view::player_view;

        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let (mut state, me, city_id) = real_city_reservation_state(
            Faction::Athens,
            5,
            900,
            35,
            &[TechId::Irrigation, TechId::Masonry, TechId::Writing],
            Some(spearman),
        );
        // Add garrison + settlers so the planner prefers buying a building rather than a Settler.
        spawn_unit(&mut state, me, UnitKind::Spearman, off(4, 8));
        spawn_unit(&mut state, me, UnitKind::Spearman, off(5, 8));
        spawn_unit(&mut state, me, UnitKind::Settler, off(6, 8));
        spawn_unit(&mut state, me, UnitKind::Settler, off(7, 8));
        let view = player_view(&state, me);

        // Identify the building that the planner itself buys in city_id (non-vacuous precondition).
        let ctl = full_hard(Faction::Athens, 7);
        let ctl_p = ctl.planner_with(&view, false);
        let bought_building = ctl_p
            .orders
            .iter()
            .find_map(|o| match *o {
                Order::BuyItem {
                    city,
                    item: item @ ProductionItem::Building { .. },
                } if city == city_id => Some(item),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "precondition: planner must buy a Building in city {city_id:?}: {:?}",
                    ctl_p.orders
                )
            });

        // (b) Reserve Item(same building) + surviving BuyItem(same building): final orders must
        //     keep BuyItem(building), NOT re-emit SetProduction(building), and pass validate_city_orders.
        let mut survive_alloc = OperationAllocation::default();
        survive_alloc
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Item(bought_building));
        let mut brain = full_hard(Faction::Athens, 7);
        brain.set_allocation(survive_alloc);
        let survive_orders = brain.orders(&view);
        assert!(
            survive_orders.contains(&Order::BuyItem {
                city: city_id,
                item: bought_building,
            }),
            "precondition: surviving BuyItem({bought_building:?}) must be present: {survive_orders:?}"
        );
        assert!(
            !survive_orders.contains(&Order::SetProduction {
                city: city_id,
                item: bought_building,
            }),
            "surviving building buy must prevent illegal SetProduction({bought_building:?}): {survive_orders:?}"
        );
        let survive_errors = validate_city_orders(&state, me, &survive_orders);
        assert!(
            survive_errors.is_empty(),
            "final orders with surviving building buy failed validate_city_orders: {survive_errors:?}\norders={survive_orders:?}"
        );

        // Also confirm explicit fallback preservation when an idle city chose a legal fallback
        // SetProduction(Spearman) alongside a surviving BuyItem(bought_building).
        let mut idle_state = state.clone();
        idle_state.cities.get_mut(&city_id).unwrap().producing = None;
        let idle_view = player_view(&idle_state, me);
        let mut p = crate::fixture::planner(&idle_view, 7);
        p.allocation
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Item(bought_building));
        p.orders = vec![
            Order::BuyItem {
                city: city_id,
                item: bought_building,
            },
            Order::SetProduction {
                city: city_id,
                item: spearman,
            },
        ];
        let _ = p.allocation.enforce_gold_floor(&idle_view, &mut p.orders);
        p.enforce_reserved_production();
        assert!(
            p.orders.contains(&Order::SetProduction {
                city: city_id,
                item: spearman,
            }),
            "must preserve legal fallback SetProduction(Spearman) after buying reserved building: {:?}",
            p.orders
        );
        assert!(
            !p.orders.contains(&Order::SetProduction {
                city: city_id,
                item: bought_building,
            }),
            "must not re-emit SetProduction for bought building: {:?}",
            p.orders
        );
        assert!(
            validate_city_orders(&idle_state, me, &p.orders).is_empty(),
            "fallback orders after building buy failed validate_city_orders: {:?}",
            validate_city_orders(&idle_state, me, &p.orders)
        );

        // (c) Inverse case: gold_floor cancels BuyItem(bought_building) -> enforce_reserved_production
        //     runs AFTER enforce_gold_floor, sees the buy did not survive, and legally emits
        //     SetProduction(bought_building), passing validate_city_orders.
        let mut floor_alloc = OperationAllocation {
            gold_floor: state.player(me).gold,
            ..Default::default()
        };
        floor_alloc
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Item(bought_building));
        let mut floor_brain = full_hard(Faction::Athens, 7);
        floor_brain.set_allocation(floor_alloc);
        let floor_orders = floor_brain.orders(&view);
        assert!(
            !floor_orders.contains(&Order::BuyItem {
                city: city_id,
                item: bought_building,
            }),
            "gold_floor must cancel BuyItem({bought_building:?}): {floor_orders:?}"
        );
        assert!(
            floor_orders.contains(&Order::SetProduction {
                city: city_id,
                item: bought_building,
            }),
            "after gold_floor cancels building buy, reservation must legally emit SetProduction({bought_building:?}): {floor_orders:?}"
        );
        let floor_errors = validate_city_orders(&state, me, &floor_orders);
        assert!(
            floor_errors.is_empty(),
            "final orders after floor-cancelled building buy failed validate_city_orders: {floor_errors:?}\norders={floor_orders:?}"
        );
    }

    #[test]
    fn reserved_preserve_reconciles_with_surviving_or_floor_cancelled_buys() {
        use legatum_core::rules::cities::validate_city_orders;
        use legatum_core::view::player_view;

        let library = ProductionItem::Building {
            building: BuildingKind::Library,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let (state, me, city_id) = real_city_reservation_state(
            Faction::Athens,
            4,
            600,
            30,
            &[TechId::Writing],
            Some(library),
        );
        let view = player_view(&state, me);

        // Surviving BuyItem(Library) completes the preserved Library: must strip any stale
        // SetProduction(Library), keep the legal fallback SetProduction(Spearman), and pass
        // validate_city_orders.
        let mut p = crate::fixture::planner(&view, 7);
        p.allocation
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Preserve);
        p.orders = vec![
            Order::BuyItem {
                city: city_id,
                item: library,
            },
            Order::SetProduction {
                city: city_id,
                item: library,
            },
            Order::SetProduction {
                city: city_id,
                item: spearman,
            },
        ];
        let _ = p.allocation.enforce_gold_floor(&view, &mut p.orders);
        p.enforce_reserved_production();
        assert!(
            p.orders.contains(&Order::BuyItem {
                city: city_id,
                item: library,
            }) && p.orders.contains(&Order::SetProduction {
                city: city_id,
                item: spearman,
            }) && !p.orders.contains(&Order::SetProduction {
                city: city_id,
                item: library,
            }),
            "Preserve with surviving BuyItem(Library) must drop stale SetProduction(Library) and keep legal fallback: {:?}",
            p.orders
        );
        assert!(
            validate_city_orders(&state, me, &p.orders).is_empty(),
            "Preserve surviving-buy orders failed validate_city_orders: {:?}",
            validate_city_orders(&state, me, &p.orders)
        );

        // Inverse: gold_floor cancels BuyItem(Library) -> Preserve drops SetProduction(Spearman)
        // so the city keeps its in-progress Library, passing validate_city_orders.
        let mut p_floor = crate::fixture::planner(&view, 7);
        p_floor.allocation.gold_floor = state.player(me).gold;
        p_floor
            .allocation
            .reserved_production_cities
            .insert(city_id, ProductionConstraint::Preserve);
        p_floor.orders = vec![
            Order::BuyItem {
                city: city_id,
                item: library,
            },
            Order::SetProduction {
                city: city_id,
                item: spearman,
            },
        ];
        let dropped = p_floor
            .allocation
            .enforce_gold_floor(&view, &mut p_floor.orders);
        assert_eq!(dropped.len(), 1, "gold_floor must cancel BuyItem(Library)");
        p_floor.enforce_reserved_production();
        assert!(
            !p_floor
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. } | Order::SetProduction { .. })),
            "after floor cancels BuyItem(Library), Preserve must keep in-progress Library untouched: {:?}",
            p_floor.orders
        );
        assert!(
            validate_city_orders(&state, me, &p_floor.orders).is_empty(),
            "Preserve floor-cancelled orders failed validate_city_orders: {:?}",
            validate_city_orders(&state, me, &p_floor.orders)
        );
    }
}
