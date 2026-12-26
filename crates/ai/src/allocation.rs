//! Single enforceable operational resource allocation record.
//!
//! Threaded from the strategic planner (`scripted.rs`, `production.rs`, `research.rs`,
//! `modernization.rs`) through every downstream refinement (`value_fn`, `win_plan`,
//! `joint_tactics`, and post-plan air upgrades) so no later pass can silently spend below
//! `gold_floor`, reassign/upgrade `protected_units`, override `reserved_production_cities`,
//! or clobber `research_priority`.

use legatum_core::types::{BuildingKind, ProductionItem};
use legatum_core::{CityId, Order, PlayerView, TechId, UnitId, UnitKind, data};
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
    /// Require a non-Scout land/naval combat unit (or keep an existing combat unit build).
    MilitaryUnit,
    /// Require defensive fortification (`Walls`, `UpgradeWalls`, or `StarFort`) if producible.
    Fortification,
}

impl ProductionConstraint {
    /// Whether `item` is a non-Scout combat unit suitable for `MilitaryUnit`.
    pub fn is_combat_unit_item(item: ProductionItem) -> bool {
        matches!(
            item,
            ProductionItem::Unit { unit }
                if legatum_core::rules::is_military(unit)
                    && unit != UnitKind::Scout
                    && !data::is_aircraft(unit)
        )
    }

    /// Whether `item` is a defensive fortification building suitable for `Fortification`.
    pub fn is_fortification_item(item: ProductionItem) -> bool {
        matches!(
            item,
            ProductionItem::Building {
                building: BuildingKind::Walls | BuildingKind::UpgradeWalls | BuildingKind::StarFort
            }
        )
    }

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
            Self::MilitaryUnit => effective_item.is_some_and(Self::is_combat_unit_item),
            Self::Fortification => effective_item.is_some_and(Self::is_fortification_item),
        }
    }
}

/// Single enforceable resource-ownership record persisted in `OpponentMemory` and threaded
/// through all downstream refinements (`value_fn`, `win_plan`, `joint_tactics`, air upgrades).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OperationAllocation {
    /// Minimum treasury Gold (after all emitted orders this turn) that downstream passes
    /// must not spend below. `0` means no operation-specific floor (baseline rules apply).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gold_floor: i32,
    /// Units owned by an active operation/commitment that downstream passes must not
    /// reassign (`joint_tactics`), upgrade-hijack (`modernization`/`win_plan`), or disband.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub protected_units: BTreeSet<UnitId>,
    /// Cities whose production queue is reserved by an operation/commitment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reserved_production_cities: BTreeMap<CityId, ProductionConstraint>,
    /// Priority technology that must remain at the front of the research queue whenever
    /// it is currently researchable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research_priority: Option<TechId>,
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

    /// Drop the most-recent gold-spending orders if total spend would breach an explicit
    /// `gold_floor > 0`. No-op when `gold_floor <= 0` or under no-gold faction rules.
    pub(crate) fn enforce_gold_floor(&self, view: &PlayerView, orders: &mut Vec<Order>) {
        if self.gold_floor <= 0
            || data::no_gold_rules(
                view.rule_experiments.faction_rules_off,
                view.faction_of(view.me),
            )
        {
            return;
        }
        let mut spent = crate::air::planned_gold_spent(view, orders);
        while spent > 0 && view.economy.gold - spent < self.gold_floor {
            let Some(idx) = orders
                .iter()
                .rposition(|o| Self::order_gold_cost(view, o) > 0)
            else {
                break;
            };
            let cost = Self::order_gold_cost(view, &orders[idx]);
            orders.remove(idx);
            spent -= cost;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::search::{SearchConfig, joint_tactics, value_fn, win_plan};
    use crate::{Brain, OpponentMemory, ScriptedBrain};
    use legatum_core::rules::units::order_unit;
    use legatum_core::{AiDifficulty, Faction, Hex, TechId};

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

    /// Audit all 4 `OperationAllocation` ownership invariants against the FINAL emitted `Vec<Order>`.
    /// Returns a list of any unexplained ownership violations (must be empty).
    fn audit_final_order_ownership(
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

        // 2. Protected units invariant (never disbanded or hijacked by downstream upgrade).
        for &uid in &allocation.protected_units {
            if orders
                .iter()
                .any(|o| matches!(o, Order::DisbandUnit { unit } if *unit == uid))
            {
                violations.push(format!("protected unit {uid:?} was disbanded"));
            }
            if orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == uid))
            {
                violations.push(format!("protected unit {uid:?} was upgrade-hijacked"));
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
            .insert(CityId(2), ProductionConstraint::Fortification);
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
        alloc
            .reserved_production_cities
            .insert(CityId(2), ProductionConstraint::MilitaryUnit);
        alloc
            .reserved_production_cities
            .insert(CityId(3), ProductionConstraint::Fortification);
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
        alloc
            .reserved_production_cities
            .insert(CityId(1), ProductionConstraint::MilitaryUnit);
        alloc
            .reserved_production_cities
            .insert(CityId(2), ProductionConstraint::Fortification);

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
        ctl.decisions.declare_and_strike = 1;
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
        war.decisions.declare_and_strike = 1;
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
}
