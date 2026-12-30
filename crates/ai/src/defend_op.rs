//! Committed city defense (`OperationKind::Defend`, RFC #3236 Phase 1 Step 1d).
//!
//! When a border city faces a committed timing rush or siege, `OperationKind::Defend`
//! coordinates four mutually-reinforcing responses strictly from `PlayerView`:
//!
//! 1. **Roster & rally:** drafts nearby combat units (without emptying other threatened cities
//!    or abandoning imminent enemy-city captures unless the defended city is falling/capital)
//!    and rallies them into the garrison and defensive ring (`1..=2` hexes).
//! 2. **Bounded emergency Gold & buys:** reserves only a bounded emergency defender floor
//!    (never locking the entire treasury like `Strike { buy: true }`), buys an era-legal
//!    defender in the threatened city (or upgrades/repairs Walls while `!walls_blocked`, or
//!    buys a nearby reinforcer when the threatened city's buy slot is blocked).
//! 3. **Urgent Walls & defender production:** switches the defended city onto `Walls` whenever
//!    unwalled, `!walls_blocked`, and Walls can finish before the rush blocks/breaches it;
//!    switches off blocked Walls or non-military builds onto the fastest effective defender.
//! 4. **Capturer & siege counter-targeting + supported defence:** concentrates ranged fire and
//!    safe ring counter-charges on enemy melee capturers (since ranged units cannot capture a
//!    0-HP city) and wall-breaking siege units, holds or upgrades the garrison (swapping in a
//!    stronger adjacent melee defender when threatened), and commits adjacent melee supporters
//!    via `forecast_city_assault_supported`.

use crate::analysis::defense_power;
use crate::composition;
use crate::door::{strike_turns, unit_value};
use crate::operation::{Operation, OperationKind, OperationOutcome};
use crate::purchase_defense::purchased_defender;
use crate::scripted::Planner;
use crate::tactics::CityShield;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{
    AttackMode, BuildingKind, CityId, Hex, Order, ProductionItem, Terrain, UnitId, UnitKind, army,
    data, forecast_attack_mode_quiet,
};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Default roster radius for an auto-started Hard `Defend` operation.
pub(crate) const DEFEND_AUTO_RADIUS: i32 = 6;
/// Default turn budget for an auto-started Hard `Defend` operation.
pub(crate) const DEFEND_AUTO_TURNS: u32 = 12;
/// Per-city cooldown (turns) after an auto-`Defend` expires before it may restart unless the
/// city is forecast to fall within 2 turns.
pub(crate) const DEFEND_RESTART_COOLDOWN: u32 = 6;
/// Visible at-war enemy radius that triggers and retains an auto-started Hard `Defend` operation.
const DEFEND_TRIGGER_RADIUS: i32 = 5;
/// Visible at-war enemy radius that retains a ranker/bench dynamic `Defend` operation (matches
/// `op_ranker::enumerate_candidates`'s `d <= 7` threat window before releasing once cleared).
pub(crate) const DEFEND_RANKER_KEEP_RADIUS: i32 = 7;
/// Maximum frontline units upgraded per turn by `defend_city_buys` (matches upgrade budget cap).
const MAX_DEFEND_FRONTLINE_UPGRADES: usize = 3;

/// Fog-safe `PlayerView` check matching `defend_visible_foes` (minus reachability): true when
/// at least one visible non-barbarian at-war combat unit outside its own city stands within
/// `radius` of `city`. `op_ranker::enumerate_candidates` filters on this predicate (so
/// `op_opportunity_bench` skips obviously empty cities), while runtime `start_ranked_operation`
/// additionally applies the full `Planner::defend_survives_review` reachability/pivot veto.
pub(crate) fn defend_has_viable_foes_view(
    view: &legatum_core::PlayerView,
    city: &CityView,
    radius: i32,
) -> bool {
    view.units.iter().any(|e| {
        e.military
            && composition::is_combat(e.kind)
            && !e.owner.is_barbarian()
            && view.at_war(view.me, e.owner)
            && e.pos.distance(city.pos) <= radius
            && !view
                .cities
                .iter()
                .any(|c| c.pos == e.pos && view.same_team(e.owner, c.owner))
    })
}
/// Radius around the defended city within which visible at-war foes are counter-targeted.
const DEFEND_ENGAGE_RADIUS: i32 = 4;
/// Defensive ring radius around the defended city.
const DEFEND_RING_RADIUS: i32 = 2;

fn defend_city_value(c: &CityView) -> i32 {
    let full = army::full_health_value(c.strength);
    (i64::from(full) * i64::from(c.hp.max(0)) / i64::from(c.max_hp.max(1))) as i32
}

impl<'a> Planner<'a> {
    /// Active `Defend` operation parameters `(city, reserve, auto)`, if one is running.
    pub(crate) fn active_defend_operation(&self) -> Option<(CityId, i32, bool)> {
        let op = self.operation()?;
        match op.kind {
            OperationKind::Defend { city, reserve } => Some((city, reserve, op.auto)),
            _ => None,
        }
    }

    /// True when `defend_city_production` owns production choices for `city_id` this turn, so
    /// downstream production passes (`door_production`, `plan_emergency_production`,
    /// `plan_threat_defense`, `plan_air_guard`, `plan_air_offense_production`,
    /// routine/goal/victory/score passes) must not overwrite or duplicate its `SetProduction`
    /// decision.
    pub(crate) fn defend_controls_production(&self, city_id: CityId) -> bool {
        self.active_defend_operation()
            .is_some_and(|(id, _, _)| id == city_id)
    }

    /// True when the planner currently has an active siege poised to take an enemy city soon.
    fn defend_has_imminent_enemy_capture(&self) -> bool {
        self.ctx.enemy_cities.iter().any(|ec| {
            !ec.owner.is_barbarian()
                && ec.hp <= 50
                && self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| {
                        u.military && composition::is_combat(u.kind) && u.pos.distance(ec.pos) <= 2
                    })
                    .count()
                    >= 2
        })
    }

    /// Visible non-barbarian at-war combat units threatening `city` within `radius`.
    /// Excludes enemies garrisoned inside their own team's city tiles so besieging an enemy city
    /// near our border does not treat its defenders as a rush on our city.
    fn defend_visible_foes(&self, city: &CityView, radius: i32) -> Vec<&'a UnitView> {
        let v = self.view();
        self.ctx
            .enemy_units
            .iter()
            .copied()
            .filter(|e| {
                e.military
                    && composition::is_combat(e.kind)
                    && !e.owner.is_barbarian()
                    && v.at_war(v.me, e.owner)
                    && e.pos.distance(city.pos) <= radius
                    && !v
                        .cities
                        .iter()
                        .any(|c| c.pos == e.pos && v.same_team(e.owner, c.owner))
                    && self.ctx.enemy_reachable(e, city.pos)
            })
            .collect()
    }

    /// Own combat units already defending `city` (within `DEFEND_RING_RADIUS`) or non-garrison
    /// field units actively screening/engaging the visible `foes` nearby (such as our own
    /// besieging army). Excludes units pinned garrisoning other own cities.
    fn defend_auto_own_units(&self, city: &CityView, foes: &[&UnitView]) -> Vec<&'a UnitView> {
        self.ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.military
                    && composition::is_combat(u.kind)
                    && (u.pos.distance(city.pos) <= DEFEND_RING_RADIUS
                        || (u.pos.distance(city.pos) <= DEFEND_TRIGGER_RADIUS + 1
                            && !self.ctx.own_cities.iter().any(|o| o.pos == u.pos)
                            && self.ctx.reachable(u.pos, city.pos)
                            && foes.iter().any(|e| u.pos.distance(e.pos) <= 2)))
            })
            .collect()
    }

    /// Combined threat power of visible at-war foes vs local defense within `DEFEND_RING_RADIUS`
    /// (used for emergency buy / reserve decisions and target urgency).
    fn defend_balance(&self, city: &CityView, foes: &[&UnitView]) -> (i32, i32) {
        let enemy_power: i64 = foes.iter().map(|e| i64::from(unit_value(e))).sum();
        let own_units: i64 = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                u.military
                    && composition::is_combat(u.kind)
                    && u.pos.distance(city.pos) <= DEFEND_RING_RADIUS
            })
            .map(|u| i64::from(unit_value(u)))
            .sum();
        let own_power = own_units + i64::from(defend_city_value(city));
        (
            enemy_power.min(i64::from(i32::MAX)) as i32,
            own_power.min(i64::from(i32::MAX)) as i32,
        )
    }

    /// Select the highest-priority own city facing a committed rush on live Hard.
    fn defend_auto_target(&self) -> Option<CityId> {
        let winning_siege = self.defend_has_imminent_enemy_capture();
        let turn = self.view().turn;
        let mut best = None;
        for &city in &self.ctx.own_cities {
            let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
            if foes.is_empty() {
                continue;
            }
            let capturers = foes
                .iter()
                .filter(|e| composition::charges(e.kind) && e.kind != UnitKind::Scout)
                .count();
            let min_dist = foes
                .iter()
                .map(|e| e.pos.distance(city.pos))
                .min()
                .unwrap_or(99);
            let in_resistance = city.detail.as_ref().is_some_and(|d| d.resistance > 0);
            let damaged_heavy =
                !in_resistance && city.hp * 100 <= city.max_hp.max(1) * 75 && min_dist <= 3;
            if capturers == 0 && !damaged_heavy {
                continue;
            }
            let risk = self.defense_risk(city, None);
            let imminent_fall = risk.falls || risk.turns_to_fall.is_some_and(|t| t <= 2);
            let on_cooldown = self
                .campaigns
                .defend_cooldowns
                .get(&city.id)
                .is_some_and(|&until| turn < until);
            if on_cooldown && !imminent_fall {
                continue;
            }
            let (enemy_power, local_own_power) = self.defend_balance(city, &foes);
            let auto_own = self.defend_auto_own_units(city, &foes);
            let near_own = auto_own.len();
            let field_own_power = (auto_own
                .iter()
                .map(|u| i64::from(unit_value(u)))
                .sum::<i64>()
                + i64::from(defend_city_value(city)))
            .min(i64::from(i32::MAX)) as i32;
            let committed_rush = risk.falls
                || risk.turns_to_fall.is_some()
                || risk.garrison_lost
                || damaged_heavy
                || (foes.len() >= 2 && enemy_power > field_own_power)
                || (!city.walls && foes.len() >= 2 && min_dist <= 4 && near_own < 2);
            if !committed_rush {
                continue;
            }
            if winning_siege
                && !(risk.falls || city.is_capital || city.hp * 2 <= city.max_hp.max(1))
            {
                continue;
            }
            let weighted_threat: i64 = foes
                .iter()
                .map(|e| {
                    let w = if e.pos.distance(city.pos) <= 2 { 2 } else { 1 };
                    i64::from(unit_value(e)) * w
                })
                .sum();
            let key = (
                risk.falls,
                risk.turns_to_fall.is_some(),
                self.held_points(city),
                city.is_capital,
                city.max_hp - city.hp,
                weighted_threat
                    .saturating_sub(i64::from(local_own_power))
                    .min(i64::from(i32::MAX)) as i32,
                Reverse(city.id),
            );
            if best.as_ref().is_none_or(|(b, _)| key > *b) {
                best = Some((key, city.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Auto-start an `OperationKind::Defend` on live Hard when a border city faces a committed
    /// timing rush. Leaves Easy/Normal untouched and never overwrites an existing running
    /// operation (such as an explicit `Strike`, `Defend`, or `Pin`).
    pub(crate) fn start_defend_operation(&mut self) {
        if !self.hard_defense()
            || self.decisions.door_defense <= 0
            || self.decisions.defend_operation == 0
            || self.op_ranker.is_some_and(|c| !c.weights.is_zero())
        {
            return;
        }
        if self
            .campaigns
            .operation
            .as_ref()
            .is_some_and(Operation::running)
        {
            return;
        }
        let Some(city) = self.defend_auto_target() else {
            return;
        };
        let turn = self.view().turn;
        // Preserve any finished Strike's cooldown before replacing `campaigns.operation`.
        if let Some(prev) = self.campaigns.operation.as_ref()
            && matches!(prev.kind, OperationKind::Strike { .. })
            && let Some(end_turn) = prev.log.end_turn
        {
            self.campaigns.last_strike_end_turn = Some(
                self.campaigns
                    .last_strike_end_turn
                    .map_or(end_turn, |cur| cur.max(end_turn)),
            );
        }
        self.campaigns
            .defend_cooldowns
            .retain(|_, until| *until > turn);
        let mut op = Operation::new(
            OperationKind::Defend { city, reserve: 0 },
            turn,
            DEFEND_AUTO_TURNS,
            DEFEND_AUTO_RADIUS,
        );
        op.auto = true;
        self.campaigns.operation = Some(op);
    }

    /// Single shared predicate for whether a dynamic `Defend` on `city_id` would survive
    /// `defend_city_review` this turn. Used by BOTH `defend_city_review` and `op_ranker`
    /// selection (`start_ranked_operation`) so unviable `Defend` candidates are vetoed BEFORE
    /// committing and never immediately abort or burn `DEFAULT_OP_COOLDOWN`.
    pub(crate) fn defend_survives_review(&self, city_id: CityId, from_ranker: bool) -> bool {
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == city_id) else {
            return false;
        };
        if city.owner != v.me && !v.same_team(v.me, city.owner) {
            return false;
        }
        let keep_radius = if from_ranker {
            DEFEND_RANKER_KEEP_RADIUS
        } else {
            DEFEND_TRIGGER_RADIUS
        };
        let foes = self.defend_visible_foes(city, keep_radius);
        let risk = self.defense_risk(city, None);
        if foes.is_empty() && !risk.threatened {
            return false;
        }
        // Pivot check: if this city is not falling and >= 50% HP while another own city is
        // forecast to fall, dynamic Defend releases so Hard defense / op_ranker can pivot.
        if !risk.falls
            && city.hp * 2 >= city.max_hp.max(1)
            && let Some(other_id) = self.defend_auto_target()
            && other_id != city_id
            && self
                .ctx
                .own_cities
                .iter()
                .find(|other| other.id == other_id)
                .is_some_and(|other| self.defense_risk(other, None).falls)
        {
            return false;
        }
        true
    }

    /// Review a running `Defend` operation before plan selection: abort if the city is lost,
    /// and release an auto-started or ranker-started `Defend` once the rush clears or a different
    /// city is falling.
    pub(crate) fn defend_city_review(
        &mut self,
        city_id: CityId,
        dynamic_release: bool,
        from_ranker: bool,
    ) {
        let v = self.view();
        let Some(city) = v.cities.iter().find(|c| c.id == city_id) else {
            self.end_operation(OperationOutcome::TargetGone);
            return;
        };
        if city.owner != v.me && !v.same_team(v.me, city.owner) {
            self.end_operation(OperationOutcome::TargetTaken);
            return;
        }
        if !dynamic_release {
            return;
        }
        if !self.defend_survives_review(city_id, from_ranker) {
            self.end_operation(OperationOutcome::PlanEnded);
        }
    }

    /// True when `city` currently has intact (unbreached) Walls.
    fn defend_city_walled(city: &CityView) -> bool {
        city.walls && !city.walls_breached
    }

    /// True when an unwalled (or wall-breached) defended city faces immediate rush threat and
    /// needs an emergency defender purchase prioritized BEFORE upgrading existing units.
    pub(crate) fn defend_unwalled_needs_emergency_buy(
        &self,
        city: &CityView,
        foes: &[&UnitView],
        risk: crate::purchase_defense::DefenseRisk,
    ) -> bool {
        if Self::defend_city_walled(city) || (foes.is_empty() && !risk.threatened) {
            return false;
        }
        let has_garrison = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.kind != UnitKind::Scout && u.pos == city.pos);
        if risk.falls || risk.garrison_lost || !has_garrison {
            return true;
        }
        let min_dist = foes
            .iter()
            .map(|e| e.pos.distance(city.pos))
            .min()
            .unwrap_or(99);
        if min_dist > 4 {
            return false;
        }
        let near_defenders = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                u.military
                    && composition::is_combat(u.kind)
                    && u.pos.distance(city.pos) <= DEFEND_RING_RADIUS
            })
            .count();
        let (enemy_power, own_power) = self.defend_balance(city, foes);
        near_defenders < 2 || enemy_power * 4 >= own_power * 3
    }

    /// Total Gold spent by `OperationKind::Defend` orders that survive in `orders`:
    /// surviving `BuyItem` orders in `defend_buy_cities` plus surviving `UpgradeUnit` orders in
    /// `defend_upgrade_units`. Deriving spend from surviving orders guarantees post-buy mutations
    /// (`enforce_purchase_generation`, `enforce_gold_floor`) can never leave the reserve stale.
    fn defend_spent_for_orders(&self, orders: &[Order]) -> i32 {
        orders
            .iter()
            .filter(|o| match o {
                Order::BuyItem { city, .. } => self.defend_buy_cities.contains(city),
                Order::UpgradeUnit { unit } => self.defend_upgrade_units.contains(unit),
                _ => false,
            })
            .map(|o| crate::OperationAllocation::order_gold_cost(self.view(), o))
            .sum()
    }

    /// True when the currently active `OperationKind::Defend` targets an unwalled city that
    /// still needs an emergency defender purchase this turn (not yet spent).
    pub(crate) fn defend_unwalled_needs_emergency_buy_active(&self) -> bool {
        if self.defend_spent_for_orders(&self.orders) > 0 {
            return false;
        }
        let Some((city_id, _, _)) = self.active_defend_operation() else {
            return false;
        };
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return false;
        };
        let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
        let risk = self.defense_risk(city, None);
        self.defend_unwalled_needs_emergency_buy(city, &foes, risk)
    }

    /// Floor applied to `defend_city_buys` purchases for `city`.
    fn defend_buy_keep(
        &self,
        foes: &[&UnitView],
        city: &CityView,
        risk: crate::purchase_defense::DefenseRisk,
        has_garrison: bool,
        unwalled_emergency: bool,
    ) -> i32 {
        let v = self.view();
        let min_foe_dist = foes
            .iter()
            .map(|e| e.pos.distance(city.pos))
            .min()
            .unwrap_or(99);
        if risk.falls {
            (self.marginal_military_upkeep() - v.economy.gold_per_turn.total).max(0)
        } else if unwalled_emergency && (!has_garrison || min_foe_dist <= 3) {
            let deficit = (-self.planned_net_gold(0)).max(0);
            let hoard = if self.hoard_held() {
                legatum_core::goals::SWISS_HOARD_GOLD + deficit
            } else {
                0
            };
            (self.marginal_military_upkeep() - v.economy.gold_per_turn.total)
                .max(0)
                .max(hoard)
                .max(self.live_goal_floor())
        } else {
            self.door_gold_floor()
        }
    }

    /// True when `u` is a ranged unit that currently has a worthwhile shot at a visible foe
    /// threatening `city` (so upgrading `u` now would forfeit an active volley).
    fn defend_ranged_has_worthwhile_shot(&self, u: &UnitView, foes: &[&UnitView]) -> bool {
        if u.ranged <= 0 || u.range <= 0 {
            return false;
        }
        foes.iter().any(|e| {
            (1..=u.range).contains(&u.pos.distance(e.pos))
                && self.ranged_unit_clear(u, u.pos, e.pos)
                && !self
                    .ctx
                    .enemy_cities
                    .iter()
                    .any(|ec| ec.hp > 0 && ec.pos == e.pos)
                && forecast_attack_mode_quiet(&self.attack_view(), u.id, e.pos, AttackMode::Ranged)
                    .is_some_and(|f| {
                        !f.garrison.as_ref().is_some_and(|g| g.shielded)
                            && f.expected_damage_to_defender > 0
                    })
        })
    }

    /// Single source of truth for eligible frontline defender upgrades near `city` (capped at
    /// `MAX_DEFEND_FRONTLINE_UPGRADES` units within `DEFEND_RING_RADIUS + 1`). Shared identically
    /// by `defend_city_reserve`, `defend_frontline_upgrade_budget`, and
    /// `defend_upgrade_frontline_units` so budget, reserve, and execution can never skew.
    fn defend_eligible_frontline_upgrades(
        &self,
        city: &CityView,
        foes: &[&UnitView],
        upgrade_keep: i32,
    ) -> Vec<(UnitId, i32, Hex)> {
        let mut candidates: Vec<(i64, i32, UnitId, Hex)> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.military
                    && composition::is_combat(u.kind)
                    && u.kind != UnitKind::Scout
                    && !data::is_aircraft(u.kind)
                    && u.pos.distance(city.pos) <= DEFEND_RING_RADIUS + 1
                    && !self.has_acted(u.id)
                    && !self.allocation.protected_units.contains(&u.id)
                    && u.upgrade_supply_blocker.is_none()
                    && !self.bombers_block_upgrade(u)
                    && self.upgrade_gains(u)
                    && self.upgrade_supply_worth(u)
                    && !self.defend_ranged_has_worthwhile_shot(u, foes)
            })
            .filter_map(|u| {
                let immediate = u.upgrade_cost.filter(|&c| c > 0)?;
                let (gain, total, _) = self.refit(u)?;
                let roi = i64::from(gain) * 1000 / i64::from(total.max(1));
                Some((roi, immediate, u.id, u.pos))
            })
            .collect();
        candidates.sort_by_key(|&(roi, cost, id, _)| (Reverse(roi), cost, id));

        let mut chosen = Vec::new();
        let mut rem_gold = self.gold_left;
        let mut probe_orders = self.orders.clone();
        for (_, cost, uid, pos) in candidates {
            if chosen.len() >= MAX_DEFEND_FRONTLINE_UPGRADES {
                break;
            }
            if (!self.no_gold() && !self.allocation.allows_spend(rem_gold, cost))
                || rem_gold - cost < upgrade_keep
                || !self.affordable_beyond_runway(cost)
            {
                continue;
            }
            let order = Order::UpgradeUnit { unit: uid };
            let mut next_probe = probe_orders.clone();
            next_probe.push(order.clone());
            if !crate::supply::within_budget(self.view(), next_probe).contains(&order) {
                continue;
            }
            rem_gold -= cost;
            probe_orders.push(order);
            chosen.push((uid, cost, pos));
        }
        chosen
    }

    /// Compute the un-capped initial turn-scoped emergency Gold reserve target for
    /// `OperationKind::Defend` BEFORE `defend_city_buys` runs (locked once into
    /// `self.defend_reserve_initial` so spending on frontline upgrades can never flip the reserve
    /// target upward). `defend_city_reserve_for` deducts surviving `Defend` spend and caps the
    /// result at `remaining_gold`.
    fn compute_defend_city_reserve_target(&self, city_id: CityId, explicit_reserve: i32) -> i32 {
        if self.no_gold() {
            return 0;
        }
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return 0;
        };
        if explicit_reserve > 0 {
            return explicit_reserve;
        }
        let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
        let risk = self.defense_risk(city, None);
        if self.saving_for_goal() && !risk.falls {
            return 0;
        }
        let unwalled_emergency = self.defend_unwalled_needs_emergency_buy(city, &foes, risk);
        let (enemy_power, own_power) = self.defend_balance(city, &foes);
        let has_garrison = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.kind != UnitKind::Scout && u.pos == city.pos);
        if !unwalled_emergency {
            if foes.is_empty() && !risk.threatened && has_garrison {
                return 0;
            }
            if has_garrison && own_power >= enemy_power && !risk.threatened {
                return 0;
            }
            // At a walled garrisoned city (not falling, garrison safe) where eligible frontline
            // upgrades WILL actually execute this turn, do not lock treasury Gold behind a
            // fresh-unit reserve. Keep the reserve intact when `military_upgrade_hold` is merely
            // deferring buys for an upcoming tech so routine economy passes do not drain it.
            let walled_prefer_upgrades = Self::defend_city_walled(city)
                && !risk.falls
                && !risk.garrison_lost
                && has_garrison;
            if walled_prefer_upgrades && !self.military_upgrade_hold(city) {
                let keep = self.defend_buy_keep(&foes, city, risk, has_garrison, false);
                let upgrade_keep = keep.max(self.gold_reserve_without_operation());
                if !self
                    .defend_eligible_frontline_upgrades(city, &foes, upgrade_keep)
                    .is_empty()
                {
                    return 0;
                }
            }
        }
        let Some(d) = city.detail.as_ref() else {
            return 0;
        };
        d.options
            .iter()
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if !composition::is_combat(unit)
                    || o.buy_block.is_some_and(|b| {
                        !matches!(b, legatum_core::economy::BuyBlock::NotEnoughGold)
                    })
                {
                    return None;
                }
                if self.difficulty == legatum_core::AiDifficulty::Hard
                    && self.purchase_generation(city, unit) != Some(unit)
                {
                    return None;
                }
                o.buy_cost.filter(|c| *c > 0)
            })
            .min()
            .unwrap_or(0)
    }

    /// Bounded outstanding emergency Gold reserve for a running `Defend` operation so routine
    /// economic buys, premature unwalled-city upgrades, and post-plan air upgrades do not drain
    /// the treasury needed for an emergency defender purchase. Locked before `defend_city_buys`
    /// so upgrades never flip the target upward, reduced by surviving `Defend` spend (`BuyItem`
    /// in `defend_buy_cities` + `UpgradeUnit` in `defend_upgrade_units`) so post-buy mutations
    /// (`enforce_purchase_generation`, `enforce_gold_floor`) stay exact, and capped at
    /// `remaining_gold` so `Defend` never breaches its own `OperationAllocation::gold_floor`.
    pub(crate) fn defend_city_reserve_for(
        &self,
        city_id: CityId,
        explicit_reserve: i32,
        orders: &[Order],
        remaining_gold: i32,
    ) -> i32 {
        if self.no_gold() || remaining_gold <= 0 {
            return 0;
        }
        let base = self
            .defend_reserve_initial
            .unwrap_or_else(|| self.compute_defend_city_reserve_target(city_id, explicit_reserve));
        let spent = self.defend_spent_for_orders(orders);
        (base - spent).max(0).min(remaining_gold)
    }

    /// Protected Gold minimum that non-buy upgrade shortcuts (such as Mongol Keshig upgrades or
    /// Byzantium capital upgrades) must never spend below while an active `OperationKind::Defend`
    /// is protecting an emergency defender reserve or explicit `Defend { reserve }`. Returns `0`
    /// outside an active `Defend` operation so ordinary non-`Defend` play is unchanged.
    pub(crate) fn defend_protected_gold_min(&self) -> i32 {
        let Some((_, explicit_reserve, _)) = self.active_defend_operation() else {
            return 0;
        };
        self.operation_reserve().max(explicit_reserve)
    }

    /// Populate and refresh the defensive roster for `OperationKind::Defend`.
    pub(crate) fn defend_city_update_roster(&mut self, city_id: CityId, radius: i32, auto: bool) {
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return;
        };
        let pos = city.pos;
        let risk = self.defense_risk(city, None);
        let existing: Vec<UnitId> = self
            .campaigns
            .operation
            .as_ref()
            .map_or_else(Vec::new, |op| op.roster.clone());
        let started = self
            .campaigns
            .operation
            .as_ref()
            .is_some_and(|op| op.started);

        // Other threatened own cities keep their sole garrison.
        let other_threatened: Vec<Hex> = self
            .ctx
            .own_cities
            .iter()
            .filter(|other| {
                other.id != city_id
                    && self.ctx.threat_units.iter().any(|e| {
                        e.military && !e.owner.is_barbarian() && e.pos.distance(other.pos) <= 4
                    })
            })
            .map(|other| other.pos)
            .collect();
        let mut kept_other: Vec<Hex> = Vec::new();

        // In auto mode, do not pull a unit already poised to storm an enemy city unless our
        // defended city is forecast to fall or is our capital.
        let storming_enemy = |u: &UnitView| {
            auto && !risk.falls
                && !city.is_capital
                && self.ctx.enemy_cities.iter().any(|ec| {
                    !ec.owner.is_barbarian() && ec.hp <= 50 && u.pos.distance(ec.pos) <= 1
                })
        };

        let mut eligible: Vec<&UnitView> = Vec::new();
        for &u in &self.ctx.own_units {
            if !u.military || u.kind == UnitKind::Scout || data::is_aircraft(u.kind) {
                continue;
            }
            if Some(u.id) == self.roman_founder || self.rome_founders_now.contains(&u.id) {
                continue;
            }
            let in_existing = existing.contains(&u.id);
            let dist = u.pos.distance(pos);
            if !in_existing && dist > radius {
                continue;
            }
            if in_existing && dist > radius + 2 {
                continue;
            }
            if dist > 0 && !self.ctx.reachable(u.pos, pos) {
                continue;
            }
            if other_threatened.contains(&u.pos) && !kept_other.contains(&u.pos) {
                kept_other.push(u.pos);
                continue;
            }
            if !in_existing && storming_enemy(u) {
                continue;
            }
            eligible.push(u);
        }

        eligible.sort_by_key(|u| {
            (
                u.pos != pos,
                !existing.contains(&u.id),
                u.pos.distance(pos),
                Reverse(unit_value(u)),
                u.id,
            )
        });
        if auto {
            let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
            let max_roster = (foes.len() + 2).clamp(3, 6);
            eligible.truncate(max_roster);
        }

        let mut roster: Vec<UnitId> = eligible.into_iter().map(|u| u.id).collect();
        roster.sort_unstable();
        roster.dedup();
        let n = roster.len() as u32;
        if let Some(op) = self.campaigns.operation.as_mut() {
            if !started {
                op.started = true;
                op.log.roster_start = n;
            }
            op.log.roster_max = op.log.roster_max.max(n);
            op.roster = roster;
        }
    }

    /// Upgrade eligible on-station/frontline defenders around `city` directly during
    /// `defend_city_buys` using the shared `defend_eligible_frontline_upgrades` selector.
    fn defend_upgrade_frontline_units(
        &mut self,
        city: &CityView,
        foes: &[&UnitView],
        upgrade_keep: i32,
    ) -> (u32, i32) {
        let chosen = self.defend_eligible_frontline_upgrades(city, foes, upgrade_keep);
        let mut upgraded = 0u32;
        let mut spent = 0i32;
        for (uid, cost, pos) in chosen {
            self.gold_left -= cost;
            self.mil_dest.insert(pos);
            self.unit_order(uid, Order::UpgradeUnit { unit: uid });
            self.defend_upgrade_units.insert(uid);
            upgraded += 1;
            spent += cost;
        }
        (upgraded, spent)
    }

    /// Emergency Gold buys for `OperationKind::Defend` (runs before routine/goal/victory buys):
    /// 0. At a walled garrisoned threatened city (not falling, garrison safe),
    ///    upgrade existing frontline defenders FIRST before buying redundant fresh units.
    /// 1. Buy the best era-legal defender in the defended city when empty or outnumbered
    ///    (for an unwalled or empty city, runs BEFORE upgrades).
    /// 2. Otherwise, buy `UpgradeWalls` / `WallsOfConstantinople` while `!walls_blocked` when
    ///    besieged and already garrisoned.
    /// 3. If the defended city cannot buy and is heavily outnumbered, buy 1 nearby reinforcer.
    pub(crate) fn defend_city_buys(&mut self, city_id: CityId) {
        let explicit_reserve = self
            .active_defend_operation()
            .map_or(0, |(_, reserve, _)| reserve);
        // Lock the turn's initial reserve target ONCE before spending anything so later reserve
        // queries stay monotone and never flip upward after upgrades execute.
        if self.defend_reserve_initial.is_none() {
            self.defend_reserve_initial =
                Some(self.compute_defend_city_reserve_target(city_id, explicit_reserve));
        }
        if self.no_gold() {
            return;
        }
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return;
        };
        let v = self.view();
        let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
        let rival_near = v.units.iter().any(|e| {
            e.military
                && composition::is_combat(e.kind)
                && !e.owner.is_barbarian()
                && !v.same_team(v.me, e.owner)
                && (v.at_war(v.me, e.owner)
                    || crate::opportunity::legal_declaration(v, v.team_of(e.owner)))
                && e.pos.distance(city.pos) <= DEFEND_TRIGGER_RADIUS
        });
        let risk = self.defense_risk(city, None);
        if foes.is_empty() && !risk.threatened && !rival_near {
            return;
        }
        // Preserve a live cash-hoard goal (e.g. Swiss Reserve) unless the city is forecast to fall.
        if self.saving_for_goal() && !risk.falls {
            return;
        }
        let (enemy_power, own_power) = self.defend_balance(city, &foes);
        let has_garrison = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.kind != UnitKind::Scout && u.pos == city.pos);
        let unwalled_emergency = self.defend_unwalled_needs_emergency_buy(city, &foes, risk);
        let needs_unit = unwalled_emergency
            || risk.falls
            || risk.garrison_lost
            || !has_garrison
            || enemy_power > own_power;

        let keep = self.defend_buy_keep(&foes, city, risk, has_garrison, unwalled_emergency);
        let upgrade_keep = keep
            .max(self.gold_reserve_without_operation())
            .max(explicit_reserve);

        // At a walled garrisoned city (not falling, garrison safe), upgrade existing frontline
        // defenders FIRST before buying redundant fresh units (and before `buy_ready_defenders` /
        // `plan_door_defense` spend that Gold). An empty walled city or one losing its garrison
        // buys/fills its garrison first.
        let walled_prefer_upgrades =
            Self::defend_city_walled(city) && !risk.falls && !risk.garrison_lost && has_garrison;
        let mut bought = 0u32;
        let mut spent = 0i32;

        if walled_prefer_upgrades {
            let (_, upg_spent) = self.defend_upgrade_frontline_units(city, &foes, upgrade_keep);
            spent += upg_spent;
        }

        let defer_for_upgrade_hold = walled_prefer_upgrades && self.military_upgrade_hold(city);
        let remaining_upgrade_budget: i32 = if walled_prefer_upgrades {
            self.defend_eligible_frontline_upgrades(city, &foes, upgrade_keep)
                .iter()
                .map(|&(_, cost, _)| cost)
                .sum()
        } else {
            0
        };
        let buy_keep = keep + remaining_upgrade_budget;

        // 1. Emergency defender buy in the defended city.
        let city_bought_already = self
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { city: cid, .. } if *cid == city.id));
        if needs_unit
            && !defer_for_upgrade_hold
            && !city_bought_already
            && city.detail.as_ref().is_some_and(|d| d.resistance == 0)
            && let Some((cost, item)) =
                self.defend_pick_unit_buy(city, buy_keep, has_garrison, risk)
        {
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem {
                city: city.id,
                item,
            });
            self.defend_buy_cities.insert(city.id);
            bought += 1;
            spent += cost;
        }

        // 2. If we didn't buy a unit in the city and Walls upgrade/repair is buyable before
        //    enemies get adjacent (`!walls_blocked`), buy it now while the window is open.
        let city_bought_now = self
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { city: cid, .. } if *cid == city.id));
        if !city_bought_now
            && has_garrison
            && !foes.is_empty()
            && let Some(d) = city
                .detail
                .as_ref()
                .filter(|d| d.resistance == 0 && !d.walls_blocked)
        {
            let wall_buy = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Building { building } = o.item else {
                        return None;
                    };
                    if !matches!(
                        building,
                        BuildingKind::WallsOfConstantinople | BuildingKind::UpgradeWalls
                    ) || o.buy_block.is_some()
                    {
                        return None;
                    }
                    let cost = o
                        .buy_cost
                        .filter(|c| *c > 0 && self.gold_left - *c >= keep)?;
                    // Prioritize WallsOfConstantinople, else UpgradeWalls when walls are damaged
                    // or below era level (engine offers UpgradeWalls only when upgradeable/repairable).
                    let prio = i32::from(building == BuildingKind::WallsOfConstantinople);
                    Some((prio, Reverse(cost), cost, o.item))
                })
                .max();
            if let Some((_, _, cost, item)) = wall_buy {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem {
                    city: city.id,
                    item,
                });
                self.defend_buy_cities.insert(city.id);
                bought += 1;
                spent += cost;
            }
        }

        // 3. Support city buy when the defended city couldn't buy and is still outnumbered.
        if bought == 0 && needs_unit && !defer_for_upgrade_hold && enemy_power > own_power * 5 / 4 {
            let mut helpers: Vec<&CityView> =
                self.ctx
                    .own_cities
                    .iter()
                    .copied()
                    .filter(|c| {
                        c.id != city.id
                            && c.pos.distance(city.pos) <= 4
                            && c.detail.as_ref().is_some_and(|d| d.resistance == 0)
                            && self.ctx.reachable(c.pos, city.pos)
                            && !self.orders.iter().any(
                                |o| matches!(o, Order::BuyItem { city: cid, .. } if *cid == c.id),
                            )
                    })
                    .collect();
            helpers.sort_by_key(|c| (c.pos.distance(city.pos), c.id));
            for helper in helpers {
                if let Some((cost, item)) = self.defend_pick_unit_buy(helper, buy_keep, true, risk)
                {
                    self.gold_left -= cost;
                    self.orders.push(Order::BuyItem {
                        city: helper.id,
                        item,
                    });
                    self.defend_buy_cities.insert(helper.id);
                    bought += 1;
                    spent += cost;
                    break;
                }
            }
        }

        // For unwalled or empty cities (or walled cities that were falling), upgrade frontline
        // defenders ONLY AFTER the emergency defender buy has succeeded (or when no emergency buy
        // is needed).
        if !walled_prefer_upgrades && !risk.falls && (!unwalled_emergency || bought > 0) {
            let (_, upg_spent) = self.defend_upgrade_frontline_units(city, &foes, upgrade_keep);
            spent += upg_spent;
        }
        if (bought > 0 || spent > 0)
            && let Some(op) = self.campaigns.operation.as_mut()
        {
            op.log.bought += bought;
            op.log.gold_spent += spent;
        }
    }

    /// Pick the best legal combat defender purchase in `city`, respecting `purchase_generation`
    /// (and `purchase_rescue` on a 1-turn fall) and strategic supply budgets.
    fn defend_pick_unit_buy(
        &self,
        city: &CityView,
        keep: i32,
        has_garrison: bool,
        risk: crate::purchase_defense::DefenseRisk,
    ) -> Option<(i32, ProductionItem)> {
        let d = city.detail.as_ref()?;
        let v = self.view();
        let avail = (self.gold_left - keep).max(0);
        if avail <= 0 {
            return None;
        }
        let rescue_kind = if self.difficulty == legatum_core::AiDifficulty::Hard {
            self.purchase_rescue(city, avail).map(|(k, _)| k)
        } else {
            None
        };
        let want_ranged = !has_garrison
            && city.hp * 2 > city.max_hp.max(1)
            && self.city_shield(city.pos) == CityShield::Full
            && !self
                .ctx
                .own_units
                .iter()
                .any(|u| u.ranged > 0 && u.pos.distance(city.pos) <= 1);
        let want_melee = !want_ranged;

        let mut best = None;
        for o in &d.options {
            let ProductionItem::Unit { unit } = o.item else {
                continue;
            };
            if !composition::is_combat(unit) || o.buy_block.is_some() {
                continue;
            }
            let Some(cost) = o.buy_cost.filter(|c| *c > 0 && *c <= avail) else {
                continue;
            };
            if self.difficulty == legatum_core::AiDifficulty::Hard
                && rescue_kind != Some(unit)
                && self.purchase_generation(city, unit) != Some(unit)
            {
                continue;
            }
            // Verify strategic supply budget admits this purchase.
            let candidate_order = Order::BuyItem {
                city: city.id,
                item: o.item,
            };
            let mut probe = self.orders.clone();
            probe.push(candidate_order.clone());
            if !crate::supply::within_budget(v, probe).contains(&candidate_order) {
                continue;
            }
            let after = if !has_garrison {
                self.defense_risk(city, Some(purchased_defender(v, city, unit)))
            } else {
                risk
            };
            let saves = !has_garrison && (!after.falls || after.holds_longer_than(risk));
            let survives = !after.garrison_lost;
            let stats = v.rule_experiments.unit_stats_for(self.faction, unit);
            let role_match = composition::dual(unit, stats.ranged)
                || (want_ranged && stats.ranged > 0)
                || (want_melee && composition::charges(unit));
            let score = self.military_purchase_score(unit, cost, city.pos);
            let key = (saves, survives, role_match, score, Reverse(cost));
            if best.as_ref().is_none_or(|(b, _, _)| key > *b) {
                best = Some((key, cost, o.item));
            }
        }
        best.map(|(_, cost, item)| (cost, item))
    }

    /// Urgent production priority for `OperationKind::Defend` (runs early in `plan_cities`,
    /// before routine economic/Settler/Wonder builds):
    /// - Switches an unwalled defended city to `Walls` whenever `!walls_blocked` and Walls can
    ///   plausibly finish before the rush blocks/breaches it.
    /// - Switches off blocked `Walls` or non-combat builds onto the fastest effective defender.
    pub(crate) fn defend_city_production(&mut self) {
        let Some((city_id, _, _)) = self.active_defend_operation() else {
            return;
        };
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return;
        };
        let Some(d) = city.detail.as_ref() else {
            return;
        };
        if d.resistance > 0
            || self
                .orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { city: cid, .. } if *cid == city.id))
        {
            return;
        }
        // Protect this city's production from routine reconsider passes later in `plan_cities`.
        if !self.door_cities.contains(&city.id) {
            self.door_cities.push(city.id);
        }
        let foes = self.defend_visible_foes(city, DEFEND_TRIGGER_RADIUS);
        let risk = self.defense_risk(city, None);
        let has_garrison_or_bought = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.kind != UnitKind::Scout && u.pos == city.pos)
            || self.orders.iter().any(|o| {
                matches!(o, Order::BuyItem { city: cid, item }
                    if *cid == city.id && crate::production::is_military_unit(*item))
            });

        // A combat unit finishing next turn always completes first; likewise keep a committed
        // Settler unless the city is genuinely falling (matching `door_production`).
        let unit_finishes_now = d.turns_to_complete == Some(1)
            && d.producing.is_some_and(crate::production::is_military_unit);
        if unit_finishes_now || (!risk.falls && self.keep_committed_settler(city)) {
            return;
        }

        // Case 1: Unwalled and Walls work is NOT blocked — prioritize Walls before the enemy
        // reaches ring 1 or hits the city (`rules::cities::walls_work_blocked`).
        let walls_item = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        if !city.walls
            && !d.walls_blocked
            && let Some(walls_opt) = d
                .options
                .iter()
                .find(|o| o.item == walls_item && o.turns > 0 && o.resource_blocker.is_none())
        {
            let min_block_turns = foes
                .iter()
                .map(|e| strike_turns(e, city.pos))
                .min()
                .unwrap_or(6);
            let walls_in_progress = d.producing == Some(walls_item);
            let walls_turns = if walls_in_progress {
                d.turns_to_complete.unwrap_or(walls_opt.turns)
            } else {
                walls_opt.turns
            };
            // If an at-war enemy within 2 hexes will reach adjacent / strike THIS turn,
            // `walls_work_blocked` pauses Walls at end of turn; multi-turn Walls cannot finish
            // before the siege arrives, so switch to a fast defender unit immediately instead of
            // wasting a turn on soon-blocked Walls.
            let blocked_this_turn = foes.iter().any(|e| {
                e.pos.distance(city.pos) <= 2
                    && (self.threat_reaches_this_turn(e, city.pos)
                        || strike_turns(e, city.pos) <= 1)
            });
            let walls_viable = !(blocked_this_turn && walls_turns >= 2)
                && (walls_in_progress
                    || walls_opt.turns <= min_block_turns.max(1) + 1
                    || (!risk.falls && has_garrison_or_bought && walls_opt.turns <= 6));
            if walls_viable {
                if !walls_in_progress {
                    self.orders.push(Order::SetProduction {
                        city: city.id,
                        item: walls_item,
                    });
                }
                return;
            }
        }

        // Case 2: Already walled, Walls unavailable, or `walls_blocked` (must NOT sit on
        // paused Walls while under attack!) -> train the fastest effective defender unit.
        let producing_fast_combat = d.producing.is_some_and(crate::production::is_military_unit)
            && d.turns_to_complete.is_some_and(|t| t <= 3);
        if producing_fast_combat {
            return;
        }
        let level = u8::from(self.faction == legatum_core::Faction::Sparta);
        let candidates: Vec<_> = d
            .options
            .iter()
            .filter(|o| {
                o.turns > 0
                    && o.resource_blocker.is_none()
                    && matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit))
            })
            .collect();
        let floor = self.modern_floor(candidates.iter().filter_map(|o| match o.item {
            ProductionItem::Unit { unit } => Some(unit),
            _ => None,
        }));
        let has_ranged = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.ranged > 0 && u.pos.distance(city.pos) <= 2);
        let has_melee = self.ctx.own_units.iter().any(|u| {
            u.military
                && u.kind != UnitKind::Scout
                && composition::charges(u.kind)
                && u.pos.distance(city.pos) <= 2
        });
        let best = candidates
            .into_iter()
            .filter(|o| match o.item {
                ProductionItem::Unit { unit } => {
                    data::unit_era_tier(unit) >= floor
                        || self.obsolete_defender_saves_city(city, unit, o.turns)
                }
                _ => true,
            })
            .max_by_key(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    unreachable!()
                };
                let stats = self
                    .view()
                    .rule_experiments
                    .unit_stats_for(self.faction, unit);
                let base_power = self.modernization_power(unit, level, data::UNIT_HP, city.pos);
                let wants_role =
                    (city.hp * 2 > city.max_hp.max(1) && !has_ranged && stats.ranged > 0)
                        || ((city.hp * 2 <= city.max_hp.max(1) || !has_melee)
                            && composition::charges(unit));
                let role_pct = if wants_role { 120 } else { 100 };
                (
                    i64::from(base_power) * i64::from(role_pct) * 10 / i64::from(o.turns + 1),
                    Reverse(o.cost),
                    Reverse(o.item),
                )
            });
        if let Some(opt) = best
            && d.producing != Some(opt.item)
        {
            self.orders.push(Order::SetProduction {
                city: city.id,
                item: opt.item,
            });
        }
    }

    /// Priority score for counter-targeting an enemy unit threatening `city`.
    /// Focus-fires melee capturers when the city is actually at risk of breaking/falling
    /// (since only melee-capable units can capture a 0-HP city) and wall-breaking siege units
    /// ahead of generic ranged harassment. Against a full-HP shielded city that cannot fall
    /// soon, lets ranged/siege wearers take priority because melee attackers cannot capture
    /// and eat full city retaliation.
    fn defend_target_priority(
        &self,
        city: &CityView,
        risk: crate::purchase_defense::DefenseRisk,
        e: &UnitView,
        remaining_hp: i32,
    ) -> i32 {
        let is_capturer = composition::charges(e.kind) && e.kind != UnitKind::Scout;
        let is_siege = data::has_siege(e.kind, e.siege);
        let dist = e.pos.distance(city.pos);
        let shield = self.city_shield(city.pos);
        let capture_at_stake = city.hp == 0
            || shield != CityShield::Full
            || risk.falls
            || risk.turns_to_fall.is_some_and(|t| t <= 2)
            || city.hp * 2 <= city.max_hp.max(1);

        let mut score = self.enemy_threat(e, remaining_hp);
        if capture_at_stake {
            if is_capturer && self.threat_reaches_this_turn(e, city.pos) {
                score += if city.hp == 0 || shield != CityShield::Full {
                    1000
                } else {
                    650
                };
            } else if is_capturer && dist <= 3 {
                score += 320 + (4 - dist) * 60;
            }
        }
        if is_siege {
            score += if city.walls && city.walls_hp > 0 && dist <= e.range.max(2) {
                550
            } else {
                250
            };
        }
        if e.ranged > 0 && dist <= e.range + 1 {
            score += 200 + e.ranged * 2;
        }
        score + (100 - remaining_hp).clamp(0, 100) * 3
    }

    /// Execute the military pass for a running `OperationKind::Defend`:
    /// 1. Keep, swap, or fill the city garrison.
    /// 2. Focus-fire melee capturers & wall-breaking siege units (ranged volleys, then safe
    ///    ring counter-charges).
    /// 3. Rally distant roster units onto the defensive ring and hold/upgrade ring cover.
    pub(crate) fn defend_city_execute(&mut self, city_id: CityId) {
        let Some(op) = self.operation().cloned() else {
            return;
        };
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return;
        };
        let pos = city.pos;
        let units: Vec<&UnitView> = op
            .roster
            .iter()
            .filter_map(|id| self.ctx.own_units.iter().find(|u| u.id == *id).copied())
            .collect();
        if units.is_empty() {
            return;
        }

        let v = self.view();
        let foes: Vec<&UnitView> = self
            .ctx
            .enemy_units
            .iter()
            .copied()
            .filter(|e| {
                e.military
                    && composition::is_combat(e.kind)
                    && !e.owner.is_barbarian()
                    && v.at_war(v.me, e.owner)
                    && v.tile(e.pos).is_some_and(|t| t.visible)
                    && e.pos.distance(pos) <= DEFEND_ENGAGE_RADIUS
            })
            .collect();
        let risk = self.defense_risk(city, None);

        // --- Step A: Garrison hold, swap, or immediate fill ---
        let garrison_present = v
            .units
            .iter()
            .any(|u| u.military && u.pos == pos && v.same_team(u.owner, city.owner));
        if let Some(guard) = self.free(&units).into_iter().find(|u| u.pos == pos) {
            if let Some(replacement) = self.garrison_swap(city, guard, &self.free(&units)) {
                self.unit_order(
                    guard.id,
                    Order::MoveUnit {
                        unit: guard.id,
                        to: replacement.pos,
                    },
                );
                self.unit_order(
                    replacement.id,
                    Order::MoveUnit {
                        unit: replacement.id,
                        to: pos,
                    },
                );
                self.mil_dest.insert(replacement.pos);
                self.mil_dest.insert(pos);
            } else if guard.ranged > 0 {
                // Keep ranged/dual garrison on the city tile; Step B1 will let it shoot.
                self.mil_dest.insert(pos);
            } else {
                // Melee garrison fortifies/upgrades in place rather than vacating the city.
                self.mil_dest.insert(pos);
                self.hold_or_upgrade_for_operation(guard);
            }
        } else if !garrison_present && !self.mil_dest.contains(&pos) {
            let prefer_ranged =
                city.hp * 2 > city.max_hp.max(1) && self.city_shield(pos) == CityShield::Full;
            let filler = self
                .free(&units)
                .into_iter()
                .filter(|u| {
                    !self.ctx.own_cities.iter().any(|o| o.pos == u.pos)
                        && self.reaches_this_turn(u, pos)
                        && self.may_close_into(u, city, pos)
                })
                .max_by_key(|u| {
                    let role = composition::dual(u.kind, u.ranged)
                        || (prefer_ranged && u.ranged > 0)
                        || (!prefer_ranged && composition::charges(u.kind));
                    (
                        role,
                        defense_power(self.view(), u) * u.hp,
                        Reverse(u.pos.distance(pos)),
                        Reverse(u.id),
                    )
                });
            if let Some(u) = filler {
                self.go_to(u, pos);
            }
        }

        // --- Step B1: Ranged focus-fire on capturers & siege units ---
        let shielded_city_tiles: Vec<Hex> = self
            .ctx
            .enemy_cities
            .iter()
            .filter(|ec| ec.hp > 0)
            .map(|ec| ec.pos)
            .collect();
        let is_shielded_garrison = |e: &UnitView| shielded_city_tiles.contains(&e.pos);
        for _ in 0..foes.len() {
            let committed = self.committed_fire();
            let free_shooters: Vec<&UnitView> = self
                .free(&units)
                .into_iter()
                .filter(|u| u.ranged > 0 && u.range > 0)
                .collect();
            if free_shooters.is_empty() {
                break;
            }
            let best_target = foes
                .iter()
                .copied()
                .filter(|e| !is_shielded_garrison(e))
                .filter_map(|e| {
                    let remaining = e.hp - committed.get(&e.pos).copied().unwrap_or(0);
                    if remaining <= 0 {
                        return None;
                    }
                    let mut shots: Vec<(i32, &UnitView)> = free_shooters
                        .iter()
                        .copied()
                        .filter(|u| {
                            (1..=u.range).contains(&u.pos.distance(e.pos))
                                && self.ranged_unit_clear(u, u.pos, e.pos)
                        })
                        .filter_map(|u| {
                            let f = forecast_attack_mode_quiet(
                                &self.attack_view(),
                                u.id,
                                e.pos,
                                AttackMode::Ranged,
                            )?;
                            if f.garrison.as_ref().is_some_and(|g| g.shielded) {
                                return None;
                            }
                            (f.expected_damage_to_defender > 0)
                                .then_some((f.expected_damage_to_defender, u))
                        })
                        .collect();
                    if shots.is_empty() {
                        return None;
                    }
                    shots.sort_by_key(|(dmg, u)| (Reverse(*dmg), u.id));
                    let total_dmg: i32 = shots.iter().map(|(d, _)| *d).sum();
                    let kill_bonus = if total_dmg >= remaining { 500 } else { 0 };
                    let prio = self.defend_target_priority(city, risk, e, remaining) + kill_bonus;
                    Some((
                        (prio, Reverse(remaining), Reverse(e.id)),
                        e.pos,
                        remaining,
                        shots,
                    ))
                })
                .max_by_key(|(key, _, _, _)| *key);
            let Some((_, target_pos, remaining, shots)) = best_target else {
                break;
            };
            let mut dealt = 0;
            for (dmg, u) in shots {
                if dealt >= remaining {
                    break;
                }
                self.mil_dest.insert(u.pos);
                self.unit_order(
                    u.id,
                    Order::RangedAttack {
                        unit: u.id,
                        target: target_pos,
                    },
                );
                dealt += dmg;
            }
        }

        // --- Step B2: Safe counter-charges by non-garrison ring melee units ---
        let mut sorted_foes = foes.clone();
        sorted_foes.sort_by_cached_key(|e| {
            (
                Reverse(self.defend_target_priority(city, risk, e, e.hp)),
                e.hp,
                e.id,
            )
        });
        for e in sorted_foes {
            if is_shielded_garrison(e) {
                continue;
            }
            let committed = self.committed_fire();
            let remaining = e.hp - committed.get(&e.pos).copied().unwrap_or(0);
            if remaining <= 0 {
                continue;
            }
            let is_capturer = composition::charges(e.kind) && e.kind != UnitKind::Scout;
            let is_siege = data::has_siege(e.kind, e.siege);
            let desperate_stop = risk.falls && is_capturer && self.threat_reaches_this_turn(e, pos);
            let max_loss = if desperate_stop { 55 } else { 25 };

            let mut chargers: Vec<(i32, &UnitView, legatum_core::BattleForecast)> = self
                .free(&units)
                .into_iter()
                .filter(|u| {
                    u.pos != pos
                        && composition::charges(u.kind)
                        && u.kind != UnitKind::Scout
                        && u.hp >= self.decisions.recover_hp
                        && u.pos.distance(e.pos) <= u.max_moves.max(1)
                        && self.reaches_this_turn(u, e.pos)
                })
                .filter_map(|u| {
                    let f = self.melee_forecast(u, e.pos)?;
                    if f.garrison.as_ref().is_some_and(|g| g.shielded) {
                        return None;
                    }
                    Some((f.expected_damage_to_defender, u, f))
                })
                .collect();
            if chargers.is_empty() {
                continue;
            }
            chargers.sort_by_key(|(dmg, u, _)| (Reverse(*dmg), u.id));
            // Try the smallest prefix of chargers that kills the target (splitting same-turn
            // counterattack among participating chargers), or a clean favorable 1v1 on a capturer/siege.
            let mut chosen: Vec<&UnitView> = Vec::new();
            let mut sum_dmg = 0;
            for (dmg, u, _) in &chargers {
                chosen.push(*u);
                sum_dmg += *dmg;
                if sum_dmg >= remaining {
                    break;
                }
            }
            let kills = sum_dmg >= remaining;
            let count = chosen.len();
            let all_safe = chosen.iter().all(|u| {
                let Some(f) = self.melee_forecast(u, e.pos) else {
                    return false;
                };
                let adj_f = if count >= 2 {
                    Self::split_counterattack_forecast(f, count)
                } else {
                    f
                };
                let hp_after = u.hp - adj_f.expected_damage_to_attacker;
                adj_f.loss_chance <= max_loss
                    && hp_after > 0
                    && (desperate_stop
                        || self.incoming_at(u, e.pos, hp_after, Some(e.id)) < hp_after)
            });
            if kills && all_safe {
                for u in chosen {
                    self.unit_order(
                        u.id,
                        Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        },
                    );
                }
            } else if (is_capturer || is_siege)
                && let Some((_, u, f)) = chargers.first()
            {
                let hp_after = u.hp - f.expected_damage_to_attacker;
                if f.loss_chance <= max_loss
                    && hp_after > 0
                    && f.expected_damage_to_defender * 2 >= f.expected_damage_to_attacker * 3
                    && (desperate_stop
                        || self.incoming_at(u, e.pos, hp_after, Some(e.id)) < hp_after)
                {
                    self.unit_order(
                        u.id,
                        Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        },
                    );
                }
            }
        }

        // --- Step C: Defensive ring rally, cover positioning, and wounded retreat ---
        let foe_centroid_dist =
            |h: Hex| -> i32 { foes.iter().map(|e| h.distance(e.pos)).min().unwrap_or(0) };
        for u in self.free(&units) {
            if u.pos == pos {
                self.hold_or_upgrade_for_operation(u);
                continue;
            }
            // Critically wounded defender steps back to a safer ring tile rather than dying.
            if u.hp < self.decisions.recover_hp
                && self.incoming_at(u, u.pos, u.hp, None) * 2 >= u.hp
            {
                if let Some(to) = self.safer_tile(u) {
                    self.go_to(u, to);
                } else {
                    self.hold_or_upgrade_for_operation(u);
                }
                continue;
            }
            let dist = u.pos.distance(pos);
            if dist > DEFEND_RING_RADIUS {
                // Distant reserve: rally directly onto the defensive ring (or straight toward city).
                let ring_spot = pos
                    .within_iter(DEFEND_RING_RADIUS)
                    .filter(|h| {
                        *h != pos
                            && self.free_tile_for(u, *h)
                            && self.reaches_this_turn(u, *h)
                            && self.defend_ring_tile_safe(u, *h)
                    })
                    .min_by_key(|h| {
                        let exposed = self.exposure_at(*h) > 0;
                        let cover = self.defend_tile_cover(*h);
                        let foe_d = foe_centroid_dist(*h);
                        let inc = self.incoming_at(u, *h, u.hp, None) / 20;
                        // Melee screens between city and foes; ranged stays behind cover.
                        let screen_key = if u.ranged > 0 { -foe_d } else { foe_d };
                        (
                            exposed,
                            h.distance(pos),
                            -cover,
                            inc,
                            screen_key,
                            h.distance(u.pos),
                            *h,
                        )
                    });
                match ring_spot {
                    Some(to) => self.go_to(u, to),
                    None => self.go_to(u, pos),
                }
                continue;
            }
            if u.ranged > 0 {
                // Ranged defender on ring 1-2 with no shot this turn: step into firing cover if
                // safe and still on the ring.
                let firing_spot = pos
                    .within_iter(DEFEND_RING_RADIUS)
                    .filter(|h| {
                        *h != pos
                            && *h != u.pos
                            && self.free_tile_for(u, *h)
                            && self.reaches_this_turn(u, *h)
                            && self.defend_ring_tile_safe(u, *h)
                            && foes.iter().any(|e| {
                                !is_shielded_garrison(e)
                                    && (1..=u.range).contains(&h.distance(e.pos))
                                    && self.ranged_unit_clear(u, *h, e.pos)
                            })
                    })
                    .min_by_key(|h| {
                        (
                            self.enemy_exposure_key(*h),
                            -self.defend_tile_cover(*h),
                            h.distance(pos),
                            *h,
                        )
                    });
                match firing_spot {
                    Some(to) => self.go_to(u, to),
                    None if !self.can_defend_at(u, u.pos) => {
                        let safe_ring = pos
                            .within_iter(DEFEND_RING_RADIUS)
                            .filter(|h| {
                                *h != pos
                                    && *h != u.pos
                                    && self.free_tile_for(u, *h)
                                    && self.reaches_this_turn(u, *h)
                                    && self.can_defend_at(u, *h)
                            })
                            .min_by_key(|h| {
                                (
                                    h.distance(pos),
                                    -self.defend_tile_cover(*h),
                                    h.distance(u.pos),
                                    *h,
                                )
                            });
                        match safe_ring {
                            Some(to) => self.go_to(u, to),
                            None => self.hold_or_upgrade_for_operation(u),
                        }
                    }
                    None => self.hold_or_upgrade_for_operation(u),
                }
            } else if dist == DEFEND_RING_RADIUS {
                // Melee on ring 2: tighten onto ring 1 cover screening the enemy approach.
                let ring1_spot = pos
                    .neighbors()
                    .into_iter()
                    .filter(|h| {
                        self.free_tile_for(u, *h)
                            && self.reaches_this_turn(u, *h)
                            && self.defend_ring_tile_safe(u, *h)
                    })
                    .min_by_key(|h| {
                        (
                            self.exposure_at(*h) > 0,
                            -self.defend_tile_cover(*h),
                            self.incoming_at(u, *h, u.hp, None) / 20,
                            foe_centroid_dist(*h),
                            h.distance(u.pos),
                            *h,
                        )
                    });
                match ring1_spot {
                    Some(to) => self.go_to(u, to),
                    None => self.hold_or_upgrade_for_operation(u),
                }
            } else if !self.can_defend_at(u, u.pos) {
                // Exposed ring-1 melee unit: step to a safe ring-1 tile around the same city
                // rather than absorbing unreciprocated focus-fire in place (never abandoning
                // ring 1 for ring 2).
                let safe_ring = pos
                    .neighbors()
                    .into_iter()
                    .filter(|h| {
                        *h != u.pos
                            && self.free_tile_for(u, *h)
                            && self.reaches_this_turn(u, *h)
                            && self.can_defend_at(u, *h)
                    })
                    .min_by_key(|h| (-self.defend_tile_cover(*h), h.distance(u.pos), *h));
                match safe_ring {
                    Some(to) => self.go_to(u, to),
                    None => self.hold_or_upgrade_for_operation(u),
                }
            } else {
                // Already on safe ring 1: fortify / upgrade in place (or support city after dedupe).
                self.hold_or_upgrade_for_operation(u);
            }
        }

        // Log operation progress.
        let ids: BTreeSet<UnitId> = units.iter().map(|u| u.id).collect();
        let attacks = self
            .orders
            .iter()
            .filter(|o| match o {
                Order::RangedAttack { unit, .. } => ids.contains(unit),
                Order::MoveUnit { unit, to } => {
                    ids.contains(unit) && foes.iter().any(|e| e.pos == *to)
                }
                _ => false,
            })
            .count() as u32;
        let arrived = units
            .iter()
            .filter(|u| u.pos.distance(pos) <= DEFEND_RING_RADIUS)
            .count() as u32;
        if let Some(op) = self.campaigns.operation.as_mut() {
            op.log.arrived = op.log.arrived.max(arrived);
            op.log.attacks += attacks;
        }
    }

    /// Supported defence for `OperationKind::Defend` (runs right AFTER `dedupe_first_steps` so
    /// multiple supporters targeting `city.pos` are preserved). Unlike `supported_defence_orders`,
    /// this also fires against 1-2 melee attackers whenever `forecast_city_assault_supported`
    /// shows a genuine gain in hold/reply.
    pub(crate) fn defend_city_support_orders(&mut self) {
        if !self.hard_defense() || self.decisions.supported_defence == 0 {
            return;
        }
        let Some((city_id, _, _)) = self.active_defend_operation() else {
            return;
        };
        let Some(city) = self
            .ctx
            .own_cities
            .iter()
            .copied()
            .find(|c| c.id == city_id)
        else {
            return;
        };
        let mut attackers: Vec<&UnitView> = self
            .ctx
            .threat_units
            .iter()
            .copied()
            .filter(|e| {
                e.military
                    && e.ranged == 0
                    && !e.owner.is_barbarian()
                    && self.view().at_war(self.view().me, e.owner)
                    && self.threat_reaches_this_turn(e, city.pos)
            })
            .collect();
        if attackers.is_empty() {
            return;
        }
        let owner = attackers
            .iter()
            .map(|e| e.owner)
            .max_by_key(|owner| {
                (
                    attackers
                        .iter()
                        .filter(|e| e.owner == *owner)
                        .map(|e| {
                            legatum_core::combat::unit_attack_total(
                                self.view().faction_of(e.owner),
                                e.kind,
                                e.hp,
                                e.level,
                            )
                        })
                        .sum::<i32>(),
                    Reverse(*owner),
                )
            })
            .unwrap();
        attackers.retain(|e| e.owner == owner);
        attackers.sort_by_key(|e| e.id);

        let current_garrison = self
            .ctx
            .own_units
            .iter()
            .copied()
            .find(|u| u.military && u.pos == city.pos);
        // If Step A ordered an adjacent garrison swap (`old -> new.pos`, `new -> city.pos`),
        // forecast supported defence with the post-swap garrison (matching `supported_defence_orders`).
        let swap = current_garrison.and_then(|old| {
            let old_to = self.orders.iter().find_map(|o| match o {
                Order::MoveUnit { unit, to } if *unit == old.id => Some(*to),
                _ => None,
            })?;
            let new = self.ctx.own_units.iter().copied().find(|u| {
                u.military
                    && u.pos == old_to
                    && self.orders.iter().any(|o| {
                        matches!(o, Order::MoveUnit { unit, to } if *unit == u.id && *to == city.pos)
                    })
            })?;
            Some((old, new))
        });
        let post_garrison = swap.map(|(_, new)| new).or(current_garrison);
        if post_garrison.is_none_or(|g| g.ranged > 0) {
            return;
        }
        let swap_ids = swap.map(|(old, new)| (old.id, new.id));
        let Some(mut forecast) = self.supported_forecast(city, &attackers, &[], swap_ids) else {
            return;
        };
        // Against 1-2 melee attackers, only pin adjacent melee units into passive supported
        // defence when the city is actually threatened with breach/capture (not a healthy
        // 200-HP city where field units are better off screening or counter-attacking).
        if attackers.len() < 3
            && forecast.capture_chance == 0
            && forecast.city_hp_after > 0
            && city.hp * 2 > city.max_hp.max(1)
        {
            return;
        }
        let roster: BTreeSet<UnitId> = self
            .operation()
            .map(|op| op.roster.iter().copied().collect())
            .unwrap_or_default();
        let mut supporters: Vec<UnitId> = Vec::new();
        for _ in 0..2 {
            let chosen = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    roster.contains(&u.id)
                        && !swap_ids.is_some_and(|(old, new)| u.id == old || u.id == new)
                        && u.military
                        && u.ranged == 0
                        && u.pos.distance(city.pos) == 1
                        && u.hp >= self.decisions.recover_hp
                        && !supporters.contains(&u.id)
                        && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                        && self.support_path_this_turn(u, city.pos).is_some()
                        // Do not pull a supporter off a counter-charge or upgrade it already ordered.
                        && !self.orders.iter().any(|o| {
                            legatum_core::rules::units::order_unit(o) == Some(u.id)
                                && match o {
                                    Order::UpgradeUnit { .. } => true,
                                    Order::MoveUnit { to, .. } => {
                                        self.ctx.enemy_units.iter().any(|e| e.pos == *to)
                                    }
                                    _ => false,
                                }
                        })
                })
                .filter_map(|u| {
                    let mut proposed = supporters.clone();
                    proposed.push(u.id);
                    let next = self.supported_forecast(city, &attackers, &proposed, swap_ids)?;
                    let outside = i64::from(self.incoming_at(u, u.pos, u.hp, None));
                    let gain = Self::supported_score(&next)
                        - Self::supported_score(&forecast)
                        - i64::from(u.hp)
                        + outside;
                    (gain > 0).then_some((u, gain, next))
                })
                .max_by_key(|(u, gain, _)| (*gain, Reverse(u.id)));
            let Some((unit, _, next)) = chosen else {
                break;
            };
            supporters.push(unit.id);
            let order = Order::MoveUnit {
                unit: unit.id,
                to: city.pos,
            };
            if let Some(old) = self
                .orders
                .iter_mut()
                .find(|o| legatum_core::rules::units::order_unit(o) == Some(unit.id))
            {
                *old = order;
            } else {
                self.unit_order(unit.id, order);
            }
            forecast = next;
        }
    }

    /// True when a defensive ring tile `pos` is safe for `u`: either zero exposure (`can_defend_at`),
    /// or defensible cover/screening ground where `u` survives enemy counter-fire with healthy HP.
    fn defend_ring_tile_safe(&self, u: &UnitView, pos: Hex) -> bool {
        if self.can_defend_at(u, pos) {
            return true;
        }
        if u.hp < self.decisions.recover_hp.min(60) {
            return false;
        }
        let incoming = self.incoming_at(u, pos, u.hp, None);
        let hp_after = u.hp - incoming;
        if u.ranged > 0 {
            self.defensive_exchange(u, pos, true)
                || (self.defend_tile_cover(pos) > 0 && hp_after >= 60 && incoming * 3 <= u.hp)
        } else {
            // Melee screens may take defensible cover/ring tiles only when they survive
            // counter-fire with healthy HP (>= 55 HP and <= 1/3 HP lost in one turn).
            hp_after >= 55 && incoming * 3 <= u.hp
        }
    }

    fn defend_tile_cover(&self, h: Hex) -> i32 {
        self.view()
            .tile(h)
            .and_then(|t| t.terrain)
            .map_or(0, |t: Terrain| {
                data::terrain_defense_rules(
                    self.view().rule_experiments.faction_rules_off,
                    self.faction,
                    t,
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::{Brain, Knobs, ScriptedBrain};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::{AiDifficulty, Faction, PlayerView, TechId};

    fn at_war_view(mut v: PlayerView) -> PlayerView {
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
            war_id: Some(1),
            declarers: vec![against],
        });
        v
    }

    fn defend_planner(v: &PlayerView, city: CityId, reserve: i32, radius: i32) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        p.difficulty = AiDifficulty::Hard;
        p.plan_routing = true;
        p.decisions.operations = 1;
        p.campaigns.operation = Some(Operation::new(
            OperationKind::Defend { city, reserve },
            v.turn,
            15,
            radius,
        ));
        p.review_operation();
        p.update_roster();
        p.reconcile_campaign();
        p.choose_plan();
        p.note_operation_took();
        p
    }

    #[test]
    fn defend_rallies_garrison_and_ring_from_nearby_reserves() {
        let home = off(8, 6);
        let v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                // One unit adjacent that can step into the empty city this turn.
                .unit(1, ME, UnitKind::Spearman, off(7, 6))
                // Two distant reserves 4-5 tiles away that must rally toward the city.
                .unit(2, ME, UnitKind::Spearman, off(4, 6))
                .unit(3, ME, UnitKind::Archer, off(3, 6))
                // Committed timing rush: 2 melee + 2 ranged approaching from the east.
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                .unit(13, ENEMY, UnitKind::Archer, off(11, 7))
                .build(),
        );
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        let op = p.campaigns.operation.as_ref().unwrap();
        assert!(op.log.took);
        assert_eq!(op.roster, vec![UnitId(1), UnitId(2), UnitId(3)]);

        p.plan_military();

        // Unit 1 must enter and garrison the empty threatened city.
        assert!(
            p.orders.iter().any(
                |o| matches!(o, Order::MoveUnit { unit, to } if *unit == UnitId(1) && *to == home)
            ),
            "adjacent Spearman must fill the empty garrison: {:?}",
            p.orders
        );
        // Distant reserves (units 2 and 3) must rally closer to the defended city.
        for id in [UnitId(2), UnitId(3)] {
            let from = v.units.iter().find(|u| u.id == id).unwrap().pos;
            let to = p.orders.iter().find_map(|o| match o {
                Order::MoveUnit { unit, to } if *unit == id => Some(*to),
                _ => None,
            });
            let to =
                to.unwrap_or_else(|| panic!("reserve {id:?} must rally, orders: {:?}", p.orders));
            assert!(
                to.distance(home) < from.distance(home),
                "reserve {id:?} moved {from:?} -> {to:?}, not closer to {home:?}"
            );
        }
    }

    #[test]
    fn defend_switches_to_walls_when_unblocked_and_defender_when_blocked() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .build(),
        );
        // City is currently building a Granary and Walls are available & unblocked (3 turns).
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.producing = Some(ProductionItem::Building {
                building: BuildingKind::Granary,
            });
            d.walls_blocked = false;
            for opt in &mut d.options {
                if opt.item
                    == (ProductionItem::Building {
                        building: BuildingKind::Walls,
                    })
                {
                    opt.turns = 3;
                }
            }
        }
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.defend_city_production();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    item: ProductionItem::Building {
                        building: BuildingKind::Walls
                    }
                }
            )),
            "unwalled defended city with unblocked Walls must switch from Granary to Walls: {:?}",
            p.orders
        );

        // Once the enemy steps adjacent (`walls_blocked = true`), Walls progress is frozen by core:
        // Defend must switch off paused Walls onto a fast combat unit instead.
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.producing = Some(ProductionItem::Building {
                building: BuildingKind::Walls,
            });
            d.walls_blocked = true;
        }
        let mut p2 = defend_planner(&v, CityId(1), 0, 6);
        p2.defend_city_production();
        assert!(
            p2.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "blocked Walls must switch to a combat defender unit: {:?}",
            p2.orders
        );
    }

    #[test]
    fn defend_buys_emergency_defender_with_bounded_reserve() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(1_200)
                .city(1, ME, home, 3)
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                .build(),
        );
        for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
            if matches!(opt.item, ProductionItem::Unit { .. }) {
                opt.buy_cost = Some(2 * opt.cost);
            }
        }
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        // Bounded emergency reserve must NOT lock the entire 1,200-Gold treasury (unlike Strike buy:true).
        let reserve = p.operation_reserve();
        assert!(
            reserve > 0 && reserve < 1_200,
            "Defend reserve should be bounded to one defender, got {reserve}"
        );
        p.operation_buys();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "Defend must buy an emergency defender when city is empty and rushed: {:?}",
            p.orders
        );
        assert_eq!(p.campaigns.operation.as_ref().unwrap().log.bought, 1);
    }

    #[test]
    fn defend_focus_fires_melee_capturers_and_siege_units() {
        let home = off(8, 6);
        let capturer_pos = off(9, 6);
        let archer_pos = off(10, 7);
        // Case 1: Damaged unwalled city — ranged garrison + ring archer must focus-fire the
        // adjacent melee capturer (who can capture the city) over an Archer.
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Archer, home)
                .unit(2, ME, UnitKind::Archer, off(8, 7))
                .unit(10, ENEMY, UnitKind::Spearman, capturer_pos)
                .unit(11, ENEMY, UnitKind::Archer, archer_pos)
                .build(),
        );
        v.cities[0].hp = 40;
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.execute_operation();
        let shots_on_capturer = p
            .orders
            .iter()
            .filter(|o| matches!(o, Order::RangedAttack { target, .. } if *target == capturer_pos))
            .count();
        assert!(
            shots_on_capturer >= 1,
            "Defend must focus-fire the imminent melee capturer at {capturer_pos:?}: {:?}",
            p.orders
        );

        // Case 2: Walled city — Siege-equipped unit stripping Walls gets priority over an ordinary Archer.
        let siege_pos = off(10, 6);
        let mut v2 = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Crossbowman, home)
                .unit(10, ENEMY, UnitKind::CompositeArcher, siege_pos)
                .unit(11, ENEMY, UnitKind::Archer, archer_pos)
                .build(),
        );
        v2.units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .siege = true;
        v2.cities[0].walls = true;
        v2.cities[0].walls_hp = 100;
        v2.cities[0].walls_max_hp = 100;
        let mut p2 = defend_planner(&v2, CityId(1), 0, 6);
        p2.execute_operation();
        assert!(
            p2.orders.iter().any(|o| matches!(
                o,
                Order::RangedAttack {
                    unit: UnitId(1),
                    target
                } if *target == siege_pos
            )),
            "Defend on a walled city must target the wall-breaking Catapult at {siege_pos:?}: {:?}",
            p2.orders
        );
    }

    #[test]
    fn defend_auto_trigger_release_and_easy_normal_untouched() {
        let home = off(8, 6);
        let rush = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, off(6, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                .build(),
        );
        // Hard auto-triggers Defend on a committed rush even with `operations == 0`.
        let mut hard = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        let orders_a = hard.orders(&rush);
        assert!(
            matches!(
                hard.campaigns
                    .operation
                    .as_ref()
                    .map(|op| (&op.kind, op.auto, op.running())),
                Some((
                    OperationKind::Defend {
                        city: CityId(1),
                        ..
                    },
                    true,
                    true
                ))
            ),
            "Hard must auto-start Defend on a committed rush: {:?}",
            hard.campaigns.operation
        );

        // Determinism: identical view + seed produces bit-identical orders.
        let mut hard2 = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        let orders_b = hard2.orders(&rush);
        assert_eq!(
            orders_a, orders_b,
            "Defend orders must be 100% deterministic"
        );

        // Easy and Normal must NEVER auto-start Defend.
        for diff in [AiDifficulty::Easy, AiDifficulty::Normal] {
            let mut b = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, diff);
            let _ = b.orders(&rush);
            assert!(
                b.campaigns.operation.is_none(),
                "{diff:?} must never auto-start Defend: {:?}",
                b.campaigns.operation
            );
        }

        // Once the rush clears (no visible foes and full HP), auto-Defend releases cleanly.
        let mut cleared = rush.clone();
        cleared.turn += 1;
        cleared.units.retain(|u| u.owner == ME);
        let _ = hard.orders(&cleared);
        assert_eq!(
            hard.campaigns.operation.as_ref().map(|op| op.outcome),
            Some(OperationOutcome::PlanEnded),
            "auto-Defend must release cleanly once the rush clears"
        );

        // Never overwrites an existing running Strike operation.
        let mut p = Planner::new(
            &rush,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Hard;
        p.decisions.operations = 1;
        p.campaigns.operation = Some(Operation::new(
            OperationKind::Strike {
                against: rush.team_of(ENEMY),
                target: CityId(99),
                buy: false,
            },
            rush.turn,
            20,
            12,
        ));
        p.start_defend_operation();
        assert!(matches!(
            p.campaigns.operation.as_ref().map(|op| &op.kind),
            Some(OperationKind::Strike {
                target: CityId(99),
                ..
            })
        ));
    }

    #[test]
    fn defend_is_fog_safe_and_ignores_unseen_enemies() {
        let home = off(8, 6);
        let base = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .build(),
        );
        // PlayerView carries only visible units; adding a far non-visible tile change does not
        // invent a rush.
        let mut b = ScriptedBrain::with_difficulty(Faction::Athens, 11, ME, AiDifficulty::Hard);
        let _ = b.orders(&base);
        assert!(
            b.campaigns.operation.is_none(),
            "quiet city with no visible foes must not trigger Defend"
        );
    }

    #[test]
    fn defend_holds_rushed_unwalled_border_city_in_engine_resolution() {
        let home = off(8, 6);
        let v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .gold(300)
                .city(1, ME, home, 3)
                .city(2, ENEMY, off(17, 6), 3)
                .unit(1, ME, UnitKind::Spearman, off(6, 6))
                .unit(2, ME, UnitKind::Archer, off(5, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(12, 6))
                .unit(13, ENEMY, UnitKind::Archer, off(12, 7))
                .build(),
        );
        let prior = crate::search::prior_map(&v, 901);
        let mut state = crate::search::determinize(&v, &prior, 901);
        let mut defender =
            ScriptedBrain::with_difficulty(Faction::Athens, 901, ME, AiDifficulty::Hard);
        defender.decisions.operations = 1;
        defender.set_operation(Operation::new(
            OperationKind::Defend {
                city: CityId(1),
                reserve: 0,
            },
            state.turn,
            10,
            8,
        ));
        let mut attacker =
            ScriptedBrain::with_difficulty(Faction::Sparta, 902, ENEMY, AiDifficulty::Hard);
        attacker.decisions.operations = 1;
        attacker.set_operation(Operation::new(
            OperationKind::Strike {
                against: state.team_of(ME),
                target: CityId(1),
                buy: false,
            },
            state.turn,
            10,
            12,
        ));

        for _ in 0..8 {
            let mut orders = std::collections::BTreeMap::new();
            let dv = legatum_core::player_view(&state, ME);
            let av = legatum_core::player_view(&state, ENEMY);
            let d_ord = defender.plan(&dv);
            assert!(
                legatum_core::rules::validate_orders(&state, ME, &d_ord).is_empty(),
                "Defend orders must always be 100% legal: {:?}",
                legatum_core::rules::validate_orders(&state, ME, &d_ord)
            );
            orders.insert(ME, d_ord);
            orders.insert(ENEMY, attacker.plan(&av));
            state = legatum_core::resolve_turn(&state, &orders).0;
        }
        assert_eq!(
            state.cities.get(&CityId(1)).map(|c| c.owner),
            Some(ME),
            "OperationKind::Defend must hold the unwalled border city against a 4-unit Strike rush"
        );
    }

    #[test]
    fn defend_full_pipeline_emits_single_walls_set_production() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(12, 6))
                .build(),
        );
        v.turn = 20;
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.producing = Some(ProductionItem::Building {
                building: BuildingKind::Granary,
            });
            d.walls_blocked = false;
            for opt in &mut d.options {
                if opt.item
                    == (ProductionItem::Building {
                        building: BuildingKind::Walls,
                    })
                {
                    opt.turns = 3;
                }
            }
        }
        let mut brain = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        let orders = brain.orders(&v);
        assert!(
            matches!(
                brain
                    .campaigns
                    .operation
                    .as_ref()
                    .map(|op| (&op.kind, op.running())),
                Some((
                    OperationKind::Defend {
                        city: CityId(1),
                        ..
                    },
                    true
                ))
            ),
            "Hard must activate Defend in full pipeline: {:?}",
            brain.campaigns.operation
        );
        let city1_prod: Vec<_> = orders
            .iter()
            .filter(|o| {
                matches!(
                    o,
                    Order::SetProduction {
                        city: CityId(1),
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(
            city1_prod,
            vec![&Order::SetProduction {
                city: CityId(1),
                item: ProductionItem::Building {
                    building: BuildingKind::Walls,
                },
            }],
            "full Brain::orders must emit exactly ONE SetProduction(Walls) without emergency/threat overwrite: {:?}",
            orders
        );
    }

    #[test]
    fn defend_does_not_trigger_during_own_siege_or_loop_after_expiry() {
        // Part A: 4 of our units besieging an enemy city 4 tiles from our unwalled city.
        let home = off(8, 6);
        let enemy_city = off(12, 6);
        let mut siege_view = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .city(2, ENEMY, enemy_city, 3)
                // 4 of our besieging units around the enemy city (distances 3-5 from home).
                .unit(1, ME, UnitKind::Spearman, off(11, 6))
                .unit(2, ME, UnitKind::Spearman, off(11, 7))
                .unit(3, ME, UnitKind::Archer, off(12, 5))
                .unit(4, ME, UnitKind::Archer, off(13, 6))
                // Enemy garrison inside its own city + 1 field defender beside it.
                .unit(10, ENEMY, UnitKind::Spearman, enemy_city)
                .unit(11, ENEMY, UnitKind::Spearman, off(12, 7))
                .build(),
        );
        siege_view.turn = 20;
        let mut brain = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        brain.campaigns.active = Some(crate::campaign::Campaign {
            target: CityId(2),
            start_turn: 18,
            committed: vec![UnitId(1), UnitId(2), UnitId(3), UnitId(4)],
            deadline: None,
            expected_value: 200,
            target_was_unwalled: true,
            target_owner: Some(ENEMY),
        });
        let _ = brain.orders(&siege_view);
        assert!(
            brain.campaigns.operation.is_none(),
            "our own 4-unit siege 4 tiles from home must NOT trigger Defend: {:?}",
            brain.campaigns.operation
        );
        assert!(
            !matches!(
                brain.campaigns.plan.active.as_ref().map(|p| &p.kind),
                Some(crate::plan::PlanKind::Hold { city: CityId(1) })
            ),
            "our own siege must NOT switch Campaign to Hold on home: {:?}",
            brain.campaigns.plan.active
        );

        // Part B: On a frozen board, auto-Defend expires at T32 and must NOT restart on T32..T37
        // when the city is not forecast to fall within 2 turns.
        let mut frozen = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(12, 6))
                .build(),
        );
        frozen.turn = 20;
        let mut frozen_brain =
            ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        let _ = frozen_brain.orders(&frozen);
        assert!(
            matches!(
                frozen_brain
                    .campaigns
                    .operation
                    .as_ref()
                    .map(|op| (op.running(), op.until)),
                Some((true, 32))
            ),
            "Defend should start at T20 with until=32: {:?}",
            frozen_brain.campaigns.operation
        );
        // Advance to expiry turn T32 on the same frozen board.
        frozen.turn = 32;
        let _ = frozen_brain.orders(&frozen);
        assert_eq!(
            frozen_brain
                .campaigns
                .operation
                .as_ref()
                .map(|op| op.outcome),
            Some(OperationOutcome::Expired),
            "expired Defend on a frozen board must NOT restart on T32: {:?}",
            frozen_brain.campaigns.operation
        );
        assert_eq!(
            frozen_brain.campaigns.defend_cooldowns.get(&CityId(1)),
            Some(&(32 + DEFEND_RESTART_COOLDOWN))
        );
        // Still on cooldown at T33.
        frozen.turn = 33;
        let _ = frozen_brain.orders(&frozen);
        assert_eq!(
            frozen_brain
                .campaigns
                .operation
                .as_ref()
                .map(|op| op.outcome),
            Some(OperationOutcome::Expired),
            "Defend must stay on cooldown at T33 when city is not falling"
        );
        // If the city is actually about to fall on T34, cooldown is bypassed immediately.
        frozen.turn = 34;
        frozen.cities[0].hp = 10;
        frozen.units.retain(|u| u.owner != ME);
        frozen
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .pos = off(9, 6);
        let _ = frozen_brain.orders(&frozen);
        assert!(
            frozen_brain
                .campaigns
                .operation
                .as_ref()
                .is_some_and(Operation::running),
            "imminent 1-turn fall must bypass restart cooldown: {:?}",
            frozen_brain.campaigns.operation
        );
    }

    #[test]
    fn defend_survives_barbarian_attack_on_another_city() {
        let city_a = off(8, 6);
        let city_b = off(20, 12);
        let mut v = at_war_view(
            ViewBuilder::new(26, 18)
                .faction(Faction::Athens)
                .city(1, ME, city_a, 3)
                .city(2, ME, city_b, 2)
                .unit(1, ME, UnitKind::Spearman, off(6, 6))
                // Major-civ rush on City A at distance 4 (!close_foes, full HP).
                .unit(10, ENEMY, UnitKind::Spearman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(12, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(12, 5))
                // Barbarian attacking City B so City B is forecast to fall this turn.
                .unit(
                    20,
                    legatum_core::PlayerId::BARBARIAN,
                    UnitKind::Spearman,
                    off(21, 12),
                )
                .build(),
        );
        v.turn = 20;
        v.cities.iter_mut().find(|c| c.id == CityId(2)).unwrap().hp = 5;

        let mut brain = ScriptedBrain::with_difficulty(Faction::Athens, 42, ME, AiDifficulty::Hard);
        for turn in 20..=22 {
            v.turn = turn;
            let _ = brain.orders(&v);
            let op = brain
                .campaigns
                .operation
                .as_ref()
                .expect("Defend must stay active across T20-T22");
            assert!(
                matches!(
                    op.kind,
                    OperationKind::Defend {
                        city: CityId(1),
                        ..
                    }
                ) && op.running(),
                "barbarian attack on City B must not kill Defend on City A at T{turn}: {op:?}"
            );
            assert!(
                !op.roster.is_empty(),
                "Defend roster must not be empty at T{turn}: {op:?}"
            );
        }
    }

    #[test]
    fn defend_and_second_front_strike_cooldowns_are_isolated() {
        let home = off(8, 6);
        let enemy_city = off(20, 6);
        let mut v = at_war_view(
            ViewBuilder::new(26, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .city(2, ENEMY, enemy_city, 3)
                .unit(1, ME, UnitKind::Spearman, off(6, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(12, 6))
                .build(),
        );
        v.turn = 51;

        // (a) Starting Defend preserves a finished Strike's cooldown in `last_strike_end_turn`.
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        p.difficulty = AiDifficulty::Hard;
        let mut finished_strike = Operation::new(
            OperationKind::Strike {
                against: v.team_of(ENEMY),
                target: CityId(2),
                buy: false,
            },
            40,
            10,
            12,
        );
        finished_strike.outcome = OperationOutcome::Expired;
        finished_strike.log.end_turn = Some(50);
        p.campaigns.operation = Some(finished_strike);

        p.start_defend_operation();
        assert!(matches!(
            p.campaigns.operation.as_ref().map(|op| &op.kind),
            Some(OperationKind::Defend {
                city: CityId(1),
                ..
            })
        ));
        assert_eq!(
            p.campaigns.last_strike_end_turn,
            Some(50),
            "starting Defend must preserve finished Strike end_turn"
        );
        // Even after Defend ends on T51, Strike cooldown until T55 still blocks second-front Strike.
        p.end_operation(OperationOutcome::PlanEnded);
        assert_eq!(p.campaigns.last_strike_end_turn, Some(50));

        // Build a view where `second_front_target` is ready on T53 (within 5-turn Strike cooldown
        // of T50) and verify a finished Defend does NOT clear Strike cooldown, while a finished
        // Defend with NO prior Strike does NOT block starting a new Strike.
        let mut sf_view = at_war_view(
            ViewBuilder::new(40, 30)
                .faction(Faction::Athens)
                .gold(1000)
                .city(1, ME, off(4, 5), 3)
                .city(2, ENEMY, off(12, 5), 3)
                .unit(1, ME, UnitKind::Spearman, off(5, 5))
                .unit(2, ME, UnitKind::Spearman, off(5, 6))
                .unit(3, ME, UnitKind::Spearman, off(4, 6))
                // Enemy's main army committed far away to the south.
                .unit(10, ENEMY, UnitKind::Spearman, off(12, 20))
                .unit(11, ENEMY, UnitKind::Spearman, off(13, 20))
                .unit(12, ENEMY, UnitKind::Spearman, off(12, 21))
                .unit(13, ENEMY, UnitKind::Spearman, off(13, 21))
                .build(),
        );
        sf_view.turn = 53;
        let third = legatum_core::PlayerId(3);
        sf_view.standings = vec![
            legatum_core::view::TeamStanding {
                team: legatum_core::TeamId(0),
                members: vec![ME],
                vp: 2,
                target: 12,
                victory_hold: None,
            },
            legatum_core::view::TeamStanding {
                team: legatum_core::TeamId(2),
                members: vec![ENEMY],
                vp: 6,
                target: 12,
                victory_hold: None,
            },
            legatum_core::view::TeamStanding {
                team: legatum_core::TeamId(3),
                members: vec![third],
                vp: 1,
                target: 12,
                victory_hold: None,
            },
        ]
        .into();
        let spear_val = unit_value(sf_view.units.iter().find(|u| u.id.0 == 10).unwrap());
        crate::fixture::set_armies(
            &mut sf_view,
            &[
                (ME, 3 * spear_val),
                (ENEMY, 4 * spear_val),
                (third, spear_val),
            ],
        );

        // Case (a2): with `last_strike_end_turn = Some(50)` and a finished Defend at T51, T53 is blocked.
        let mut p_blocked = Planner::new(
            &sf_view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p_blocked.difficulty = AiDifficulty::Hard;
        p_blocked.decisions.runaway_coalition = 55;
        let mut ended_defend = Operation::new(
            OperationKind::Defend {
                city: CityId(1),
                reserve: 0,
            },
            45,
            12,
            6,
        );
        ended_defend.outcome = OperationOutcome::PlanEnded;
        ended_defend.log.end_turn = Some(51);
        p_blocked.campaigns.operation = Some(ended_defend.clone());
        p_blocked.campaigns.last_strike_end_turn = Some(50);
        // Ensure `second_front_target` actually has a valid target in this fixture.
        assert!(
            p_blocked.second_front_target().is_some(),
            "test setup must have a valid second-front target: {:?}",
            p_blocked.second_front_why()
        );
        p_blocked.start_second_front();
        assert!(
            !p_blocked
                .campaigns
                .operation
                .as_ref()
                .is_some_and(Operation::running),
            "preserved Strike cooldown from T50 must still block Strike at T53"
        );

        // (b) Finished Defend on T51 with NO prior Strike must NOT block starting a new Strike on T53!
        let mut p_free = Planner::new(
            &sf_view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p_free.difficulty = AiDifficulty::Hard;
        p_free.decisions.runaway_coalition = 55;
        p_free.campaigns.operation = Some(ended_defend);
        p_free.campaigns.last_strike_end_turn = None;
        p_free.start_second_front();
        assert!(
            matches!(
                p_free
                    .campaigns
                    .operation
                    .as_ref()
                    .map(|op| (&op.kind, op.running())),
                Some((OperationKind::Strike { .. }, true))
            ),
            "a finished Defend must NOT block starting a new second-front Strike: {:?}",
            p_free.campaigns.operation
        );
    }

    #[test]
    fn defend_focus_fire_skips_shielded_garrison_and_hits_exposed_unit() {
        let home = off(8, 6);
        let enemy_city = off(11, 6);
        let exposed_pos = off(10, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .city(2, ENEMY, enemy_city, 3)
                // City already garrisoned so our ring Archer & melee unit are free to engage.
                .unit(3, ME, UnitKind::Spearman, home)
                .unit(1, ME, UnitKind::Archer, off(9, 6))
                .unit(2, ME, UnitKind::Spearman, off(10, 7))
                // 10-HP shielded garrison inside a healthy 100-HP enemy city.
                .unit(10, ENEMY, UnitKind::Spearman, enemy_city)
                // Exposed enemy Spearman right next to the enemy city.
                .unit(11, ENEMY, UnitKind::Spearman, exposed_pos)
                .build(),
        );
        v.cities.iter_mut().find(|c| c.id == CityId(2)).unwrap().hp = 100;
        v.units.iter_mut().find(|u| u.id == UnitId(10)).unwrap().hp = 10;

        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.execute_operation();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::RangedAttack {
                    unit: UnitId(1),
                    target
                } if *target == exposed_pos
            )),
            "Archer must shoot the exposed Spearman at {exposed_pos:?}, NOT the 100-HP city with a 10-HP shielded garrison at {enemy_city:?}: {:?}",
            p.orders
        );
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(2),
                    to
                } if *to == enemy_city
            )),
            "melee defender must NOT suicide-charge a shielded garrison in a healthy enemy city: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_keeps_committed_settler_unless_city_falls() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Spearman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(12, 7))
                .build(),
        );
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            let settler = ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            d.producing = Some(settler);
            d.production_stored = 90;
            if let Some(opt) = d.options.iter_mut().find(|o| o.item == settler) {
                opt.production_stored = 90;
                opt.turns = 1;
            }
        }
        // Not falling and enemies are >2 tiles away: committed Settler must be preserved.
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.defend_city_production();
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    ..
                }
            )),
            "Defend must preserve a committed Settler when city is not falling: {:?}",
            p.orders
        );

        // Once the city is actually falling (10 HP, empty, adjacent enemy melee), abort Settler.
        v.cities[0].hp = 10;
        v.units.retain(|u| u.id != UnitId(1));
        v.units.iter_mut().find(|u| u.id == UnitId(10)).unwrap().pos = off(9, 6);
        v.cities[0].detail.as_mut().unwrap().walls_blocked = true;
        let mut p2 = defend_planner(&v, CityId(1), 0, 6);
        p2.defend_city_production();
        assert!(
            p2.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "Defend must abort Settler for a defender when the city is falling: {:?}",
            p2.orders
        );
    }

    #[test]
    fn defend_support_orders_use_post_swap_garrison() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                // Ranged garrison currently in the 0-HP city, about to swap with adjacent melee.
                .unit(1, ME, UnitKind::Archer, home)
                .unit(2, ME, UnitKind::Spearman, off(7, 6))
                // Second adjacent melee unit eligible to support once Spearman(2) swaps in.
                .unit(3, ME, UnitKind::Spearman, off(8, 5))
                // Two adjacent enemy melee attackers threatening capture.
                .unit(10, ENEMY, UnitKind::Pikeman, off(9, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(9, 7))
                .build(),
        );
        v.cities[0].hp = 0;

        let mut p = defend_planner(&v, CityId(1), 0, 6);
        // Simulate Step A ordering the garrison swap (Archer 1 <-> Spearman 2).
        p.unit_order(
            UnitId(1),
            Order::MoveUnit {
                unit: UnitId(1),
                to: off(7, 6),
            },
        );
        p.unit_order(
            UnitId(2),
            Order::MoveUnit {
                unit: UnitId(2),
                to: home,
            },
        );
        p.defend_city_support_orders();

        // Swap orders must remain intact (Archer 1 and Spearman 2 not overwritten).
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(1),
                    to
                } if *to == off(7, 6)
            )),
            "swapped-out Archer order must remain intact: {:?}",
            p.orders
        );
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(2),
                    to
                } if *to == home
            )),
            "swapped-in Spearman order must remain intact: {:?}",
            p.orders
        );
        // With post-swap melee garrison Spearman(2), Spearman(3) can support city.pos!
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(3),
                    to
                } if *to == home
            )),
            "post-swap melee garrison must enable adjacent melee support order: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_ring_positioning_accepts_defensible_exposed_cover() {
        let home = off(8, 6);
        let screen_tile = off(7, 6);
        let v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .terrain(screen_tile, Terrain::Hills)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                // Ring-2 Spearman can tighten onto Hills ring-1 tile (7, 6), which is exposed to
                // one enemy Archer at (9, 6) but survives with healthy HP.
                .unit(2, ME, UnitKind::Spearman, off(6, 6))
                .unit(10, ENEMY, UnitKind::Archer, off(9, 6))
                .build(),
        );
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        // Sanity check: the Hills tile is exposed so strict `can_defend_at` rejects it,
        // while `defend_ring_tile_safe` accepts it.
        let u2 = p
            .ctx
            .own_units
            .iter()
            .copied()
            .find(|u| u.id == UnitId(2))
            .unwrap();
        assert!(!p.can_defend_at(u2, screen_tile));
        assert!(p.defend_ring_tile_safe(u2, screen_tile));

        p.execute_operation();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(2),
                    to
                } if to.distance(home) == 1
            )),
            "ring-2 melee screen must advance onto defensible ring-1 cover despite light exposure: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_protects_in_progress_walls_from_air_production_passes() {
        let home = off(8, 6);
        let enemy_city = off(15, 6);
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let bomber = ProductionItem::Unit {
            unit: UnitKind::Bomber,
        };

        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[
                    TechId::Masonry,
                    TechId::Combustion,
                    TechId::Flight,
                    TechId::AirPower,
                ])
                .city(1, ME, home, 5)
                .city(2, ENEMY, enemy_city, 4)
                // Enemies 4-5 hexes away: THREAT_RADIUS (= 3) sees threat == 0 while Defend
                // triggers at radius 5 and keeps in-progress Walls.
                .unit(10, ENEMY, UnitKind::Infantry, off(12, 6))
                .unit(11, ENEMY, UnitKind::Infantry, off(13, 6))
                .unit(12, ENEMY, UnitKind::Artillery, off(13, 7))
                .build(),
        );
        v.supply.push(legatum_core::resources::SupplyView {
            resource: legatum_core::Resource::Oil,
            revealed_by: None,
            revealed: true,
            supplied: Default::default(),
            deposits: vec![],
            used: Default::default(),
            idle: vec![],
            undelivered: Vec::new(),
            held: vec![],
            spare: 6,
        });
        v.air_sightings.push(legatum_core::view::AirSighting {
            owner: ENEMY,
            kind: UnitKind::Bomber,
            city: CityId(2),
        });
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.yields.total.production = 20;
            d.producing = Some(walls);
            d.production_stored = 20;
            d.turns_to_complete = Some(4);
            d.walls_blocked = false;
            for opt in &mut d.options {
                if opt.item == walls {
                    opt.turns = 4;
                }
            }
        }

        // Control: without an active Defend operation, threat == 0 at distance 4-5 so both air
        // passes would overwrite the 4-turn Walls build.
        let mut control_guard =
            Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        control_guard.difficulty = AiDifficulty::Hard;
        control_guard.decisions.air_guard_fighters = 2;
        assert_eq!(control_guard.ctx.threat[0], 0);
        control_guard.plan_air_guard();
        assert_eq!(
            control_guard.orders,
            vec![Order::SetProduction {
                city: CityId(1),
                item: fighter,
            }],
            "control check: plan_air_guard must fire when Defend is inactive"
        );

        let mut control_offense =
            Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        control_offense.difficulty = AiDifficulty::Hard;
        control_offense.decisions.air_offense_v2 = 2;
        assert_eq!(control_offense.ctx.threat[0], 0);
        control_offense.plan_air_offense_production();
        assert_eq!(
            control_offense.orders,
            vec![Order::SetProduction {
                city: CityId(1),
                item: bomber,
            }],
            "control check: plan_air_offense_production must fire when Defend is inactive"
        );

        // With Defend active on CityId(1), defend_city_production keeps in-progress Walls and
        // neither plan_air_guard nor plan_air_offense_production may overwrite it.
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.decisions.air_guard_fighters = 2;
        p.decisions.air_offense_v2 = 2;
        assert_eq!(p.ctx.threat[0], 0);
        assert!(p.defend_controls_production(CityId(1)));
        p.defend_city_production();
        assert!(
            p.orders.is_empty(),
            "Defend must keep in-progress Walls without emitting a redundant SetProduction: {:?}",
            p.orders
        );
        p.plan_air_guard();
        p.plan_air_offense_production();
        assert!(
            p.orders.is_empty(),
            "neither plan_air_guard nor plan_air_offense_production may overwrite Defend's Walls: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_protects_walls_from_fund_campaign_clock() {
        let home = off(8, 6);
        let rear = off(3, 6);
        let enemy_city = off(18, 6);
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let market = ProductionItem::Building {
            building: BuildingKind::Market,
        };

        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry, TechId::Currency])
                .gold(20)
                .city(1, ME, home, 3)
                .city(2, ME, rear, 3)
                .city(3, ENEMY, enemy_city, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Spearman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(12, 7))
                .build(),
        );
        v.economy.gold_per_turn.total = -5;
        for c in &mut v.cities {
            if c.owner != ME {
                continue;
            }
            let d = c.detail.as_mut().unwrap();
            d.producing = Some(walls);
            d.turns_to_complete = Some(3);
            d.yields.total.gold = 2;
            d.walls_blocked = false;
            for opt in &mut d.options {
                if opt.item == market {
                    opt.yields.total.gold = 8;
                    opt.turns = 4;
                }
            }
        }

        let neg_campaign = crate::campaign::Campaign {
            target: CityId(3),
            start_turn: v.turn,
            committed: vec![],
            deadline: Some(v.turn + 4),
            expected_value: 100,
            target_was_unwalled: true,
            target_owner: Some(ENEMY),
        };

        // Control: without Defend, fund_campaign_clock switches both cities onto Market for Gold.
        let mut control = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        control.difficulty = AiDifficulty::Hard;
        control.campaigns.active = Some(neg_campaign.clone());
        control.fund_campaign_clock();
        assert!(
            control.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction { city: CityId(1), item } if *item == market
            )),
            "control check: fund_campaign_clock must switch unprotected city off Walls: {:?}",
            control.orders
        );

        // With Defend active on CityId(1), fund_campaign_clock must skip CityId(1) while still
        // switching the non-defended rear city CityId(2).
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.campaigns.active = Some(neg_campaign);
        p.fund_campaign_clock();
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    ..
                }
            )),
            "fund_campaign_clock must NOT switch Defend-controlled CityId(1) off Walls: {:?}",
            p.orders
        );
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction { city: CityId(2), item } if *item == market
            )),
            "fund_campaign_clock should still fund campaign from non-defended CityId(2): {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_auto_releases_when_foes_clear_even_while_damaged() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(2, ME, UnitKind::Spearman, off(7, 6))
                .build(),
        );
        // Damaged city (40/200 HP) with ZERO visible foes after the rush cleared or war ended.
        v.cities[0].hp = 40;
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
        p.difficulty = AiDifficulty::Hard;
        p.plan_routing = true;
        let mut op = Operation::new(
            OperationKind::Defend {
                city: CityId(1),
                reserve: 0,
            },
            v.turn.saturating_sub(2),
            DEFEND_AUTO_TURNS,
            DEFEND_AUTO_RADIUS,
        );
        op.auto = true;
        p.campaigns.operation = Some(op);
        p.review_operation();
        assert_eq!(
            p.campaigns.operation.as_ref().map(|o| o.outcome),
            Some(OperationOutcome::PlanEnded),
            "auto-Defend must release immediately when foes clear even if city.hp < max_hp"
        );

        // Freshly captured city in resistance (20 HP) with a single distant enemy at distance 3
        // must NOT auto-trigger Defend via damaged_heavy alone.
        let mut cap = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(2, ME, UnitKind::Spearman, off(7, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .build(),
        );
        cap.cities[0].hp = 20;
        cap.cities[0].detail.as_mut().unwrap().resistance = 3;
        let mut p2 = Planner::new(
            &cap,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p2.difficulty = AiDifficulty::Hard;
        p2.plan_routing = true;
        p2.start_defend_operation();
        assert!(
            p2.campaigns.operation.is_none(),
            "single distant unit near a captured resistance city must not auto-trigger Defend: {:?}",
            p2.campaigns.operation
        );
    }

    #[test]
    fn defend_switches_off_soon_blocked_walls_when_foe_arrives_this_turn() {
        let home = off(8, 6);
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                // Two Spearmen at distance 2 (max_moves=2) will step adjacent THIS turn and
                // trigger `walls_work_blocked` before 3-turn Walls can finish.
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .build(),
        );
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.producing = Some(walls);
            d.turns_to_complete = Some(3);
            d.walls_blocked = false;
            for opt in &mut d.options {
                if opt.item == walls {
                    opt.turns = 3;
                }
            }
        }
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.defend_city_production();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "in-progress multi-turn Walls must switch to a defender when enemies at dist 2 will block Walls this turn: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_repositions_exposed_ring1_melee_onto_safe_ring1_tile() {
        let home = off(8, 6);
        let exposed_pos = off(9, 6);
        let v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                // Ring-1 Spearman standing right in front of 3 enemy Spearmen (exposed kill zone).
                .unit(2, ME, UnitKind::Spearman, exposed_pos)
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 5))
                .unit(12, ENEMY, UnitKind::Spearman, off(10, 7))
                .build(),
        );
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        let u2 = p
            .ctx
            .own_units
            .iter()
            .copied()
            .find(|u| u.id == UnitId(2))
            .unwrap();
        assert!(
            !p.can_defend_at(u2, exposed_pos),
            "precondition: UnitId(2) must be exposed on {exposed_pos:?}"
        );
        p.execute_operation();
        let moved_to = p.orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } if *unit == UnitId(2) => Some(*to),
            _ => None,
        });
        let to = moved_to.unwrap_or_else(|| {
            panic!(
                "exposed ring-1 melee defender must reposition to a safe ring-1 tile, got: {:?}",
                p.orders
            )
        });
        assert_eq!(
            to.distance(home),
            1,
            "repositioned defender must remain on ring 1 (moved to {to:?})"
        );
        assert!(
            p.can_defend_at(u2, to),
            "repositioned ring-1 tile {to:?} must satisfy can_defend_at"
        );
    }

    #[test]
    fn defend_support_orders_skip_healthy_city_against_few_attackers() {
        let home = off(8, 6);
        let v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(2, ME, UnitKind::Spearman, off(7, 6))
                // Only 2 enemy Spearmen at distance 2 against a full 200-HP city.
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .build(),
        );
        let mut p = defend_planner(&v, CityId(1), 0, 6);
        p.defend_city_support_orders();
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit { unit: UnitId(2), to } if *to == home
            )),
            "healthy 200-HP city facing <3 attackers with 0% capture risk must not pin adjacent melee into passive support: {:?}",
            p.orders
        );
    }

    #[test]
    fn defend_unwalled_prioritizes_emergency_buy_and_reserves_gold_before_upgrades() {
        let home = off(8, 6);
        let make_view = |gold: i32| {
            let mut v = at_war_view(
                ViewBuilder::new(24, 16)
                    .faction(Faction::Athens)
                    .known_techs(&[TechId::IronWorking])
                    .gold(gold)
                    .city(1, ME, home, 3)
                    // Single ring-1 Spearman eligible for an upgrade while unwalled city has no garrison.
                    .unit(1, ME, UnitKind::Spearman, off(7, 6))
                    .unit(10, ENEMY, UnitKind::Pikeman, off(10, 6))
                    .unit(11, ENEMY, UnitKind::Pikeman, off(10, 7))
                    .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                    .build(),
            );
            v.economy.gold_per_turn.total = 20;
            for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
                if let ProductionItem::Unit { unit } = opt.item
                    && composition::is_combat(unit)
                {
                    opt.buy_cost = Some(100);
                }
            }
            if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(1)) {
                u.upgrade_cost = Some(50);
                u.upgrade_to = Some(UnitKind::Pikeman);
                u.upgrade_breakdown = Some(
                    legatum_core::Breakdown {
                        total: 50,
                        parts: vec![("upgrade".into(), 50)],
                    }
                    .into(),
                );
            }
            v
        };

        // Case 1: Unwalled city with 110g (enough for a 100g defender, not enough for both a
        // 50g upgrade and a 100g buy) MUST buy the emergency defender FIRST instead of upgrading.
        let v_buy = make_view(110);
        let mut p_buy = defend_planner(&v_buy, CityId(1), 0, 6);
        p_buy.operation_buys();
        assert!(
            p_buy.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "unwalled rushed city must buy emergency defender first: {:?}",
            p_buy.orders
        );
        assert!(
            !p_buy
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "unwalled rushed city must not spend scarce gold on upgrades before buying defender: {:?}",
            p_buy.orders
        );
        // Once the emergency defender has been bought, reserve drops to 0 (no double-lock).
        assert_eq!(p_buy.operation_reserve(), 0);

        // Case 2: Unwalled city with 80g (below 100g defender cost, above 50g upgrade cost)
        // MUST reserve the 80g so neither modernization nor hold_or_upgrade_for_operation drains
        // it on an upgrade instead of saving for next turn's emergency defender.
        let v_save = make_view(80);
        let mut p_save = defend_planner(&v_save, CityId(1), 0, 6);
        assert_eq!(
            p_save.operation_reserve(),
            80,
            "unwalled city short of buy cost must reserve scarce gold"
        );
        p_save.operation_buys();
        p_save.plan_modernization();
        p_save.execute_operation();
        assert!(
            !p_save
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "unwalled city saving for emergency buy must not spend scarce gold on upgrades: {:?}",
            p_save.orders
        );

        // Case 3: Hard Mongols (`mongol_horde >= 2`) lone melee Horseman holding an unwalled city
        // with available Iron, a 50g Keshig upgrade, a 100g emergency buy, and 80g treasury MUST
        // NOT bypass the Defend emergency buy reserve via the Keshig shortcut in `execute_operation`
        // (`hold_or_upgrade_for_operation`) or `plan_modernization`.
        let make_mongol_view = |gold: i32| {
            let mut v = at_war_view(
                ViewBuilder::new(24, 16)
                    .faction(Faction::Mongols)
                    .known_techs(&[TechId::IronWorking])
                    .gold(gold)
                    .city(1, ME, home, 3)
                    .unit(1, ME, UnitKind::Horseman, home)
                    .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                    .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                    .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                    .build(),
            );
            v.economy.gold_per_turn.total = 20;
            v.supply = vec![legatum_core::resources::SupplyView {
                resource: legatum_core::resources::Resource::Iron,
                revealed_by: None,
                revealed: true,
                supplied: Default::default(),
                deposits: vec![],
                used: Default::default(),
                idle: vec![],
                undelivered: Vec::new(),
                held: vec![],
                spare: 4,
            }]
            .into();
            for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
                if let ProductionItem::Unit { unit } = opt.item
                    && composition::is_combat(unit)
                {
                    opt.buy_cost = Some(100);
                }
            }
            if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(1)) {
                u.upgrade_cost = Some(50);
                u.upgrade_to = Some(UnitKind::Cataphract);
                u.upgrade_need = Some(legatum_core::resources::Resource::Iron);
                u.upgrade_breakdown = Some(
                    legatum_core::Breakdown {
                        total: 50,
                        parts: vec![("upgrade".into(), 50)],
                    }
                    .into(),
                );
            }
            v
        };

        fn make_mongol_defend_planner(v: &PlayerView, reserve: i32) -> Planner<'_> {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Mongols), Faction::Mongols, 7);
            p.difficulty = AiDifficulty::Hard;
            p.plan_routing = true;
            p.decisions =
                crate::DecisionParams::builtin_for_difficulty(Faction::Mongols, AiDifficulty::Hard);
            p.decisions.operations = 1;
            p.campaigns.operation = Some(Operation::new(
                OperationKind::Defend {
                    city: CityId(1),
                    reserve,
                },
                v.turn,
                15,
                6,
            ));
            p.review_operation();
            p.update_roster();
            p.reconcile_campaign();
            p.choose_plan();
            p.note_operation_took();
            p
        }

        let v_mongol_save = make_mongol_view(80);
        let mut p_mongol = make_mongol_defend_planner(&v_mongol_save, 0);
        assert!(p_mongol.decisions.mongol_horde >= 2);
        assert!(p_mongol.mongol_keshig_upgrade(p_mongol.ctx.own_units[0]));
        assert_eq!(p_mongol.operation_reserve(), 80);
        p_mongol.operation_buys();
        p_mongol.plan_modernization();
        p_mongol.execute_operation();
        assert!(
            !p_mongol
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "Mongol Keshig shortcut must not drain unwalled Defend 80g emergency savings: {:?}",
            p_mongol.orders
        );
        assert_eq!(p_mongol.gold_left, 80);
        assert_eq!(p_mongol.operation_reserve(), 80);

        // Case 4: Explicit `Defend { reserve: 150 }` with 160g treasury and 50g Keshig upgrade
        // MUST also block the Keshig shortcut.
        let v_mongol_exp = make_mongol_view(160);
        let mut p_mongol_exp = make_mongol_defend_planner(&v_mongol_exp, 150);
        p_mongol_exp.plan_modernization();
        p_mongol_exp.execute_operation();
        assert!(
            !p_mongol_exp
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "Mongol Keshig shortcut must honor explicit Defend reserve: {:?}",
            p_mongol_exp.orders
        );
        assert_eq!(p_mongol_exp.gold_left, 160);

        // Control: Outside an active Defend operation, the same Hard Mongols Horseman with 80g
        // treasury and a 50g Keshig upgrade STILL takes its Keshig shortcut normally.
        let mut p_ctrl = Planner::new(
            &v_mongol_save,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            1,
        );
        p_ctrl.difficulty = AiDifficulty::Hard;
        p_ctrl.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Mongols, AiDifficulty::Hard);
        assert!(p_ctrl.mongol_keshig_upgrade(p_ctrl.ctx.own_units[0]));
        p_ctrl.hold_or_upgrade(p_ctrl.ctx.own_units[0]);
        assert!(
            p_ctrl
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit: UnitId(1) })),
            "outside Defend, Mongol Keshig shortcut must still upgrade normally: {:?}",
            p_ctrl.orders
        );
    }

    #[test]
    fn defend_walled_upgrades_frontline_defenders_before_redundant_fresh_buy() {
        let home = off(8, 6);
        let make_view = |gold: i32| {
            let mut v = at_war_view(
                ViewBuilder::new(24, 16)
                    .faction(Faction::Athens)
                    .known_techs(&[TechId::IronWorking, TechId::Masonry])
                    .gold(gold)
                    .city(1, ME, home, 4)
                    .unit(1, ME, UnitKind::Spearman, home)
                    .unit(2, ME, UnitKind::Spearman, off(7, 6))
                    .unit(10, ENEMY, UnitKind::Pikeman, off(12, 6))
                    .unit(11, ENEMY, UnitKind::Pikeman, off(12, 7))
                    .unit(12, ENEMY, UnitKind::Pikeman, off(13, 6))
                    .unit(13, ENEMY, UnitKind::Archer, off(13, 7))
                    .build(),
            );
            v.economy.gold_per_turn.total = 30;
            v.cities[0].walls = true;
            v.cities[0].walls_hp = 100;
            v.cities[0].walls_max_hp = 100;
            for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
                if let ProductionItem::Unit { unit } = opt.item
                    && composition::is_combat(unit)
                {
                    opt.buy_cost = Some(120);
                }
            }
            for uid in [UnitId(1), UnitId(2)] {
                if let Some(u) = v.units.iter_mut().find(|u| u.id == uid) {
                    u.upgrade_cost = Some(60);
                    u.upgrade_to = Some(UnitKind::Pikeman);
                    u.upgrade_breakdown = Some(
                        legatum_core::Breakdown {
                            total: 60,
                            parts: vec![("upgrade".into(), 60)],
                        }
                        .into(),
                    );
                }
            }
            v
        };

        // With 160g (enough for two 60g upgrades OR one 120g fresh unit, not both), a walled
        // garrisoned city must upgrade its frontline defenders first rather than buying a fresh unit.
        let v_tight = make_view(160);
        let mut p_tight = defend_planner(&v_tight, CityId(1), 0, 6);
        assert_eq!(
            p_tight.operation_reserve(),
            0,
            "walled city with upgradeable defenders must not lock gold behind a fresh-unit reserve"
        );
        p_tight.operation_buys();
        let upgrades: Vec<UnitId> = p_tight
            .orders
            .iter()
            .filter_map(|o| match *o {
                Order::UpgradeUnit { unit } => Some(unit),
                _ => None,
            })
            .collect();
        assert!(
            !upgrades.is_empty(),
            "walled city must upgrade frontline defenders first: {:?}",
            p_tight.orders
        );
        assert!(
            !p_tight
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. })),
            "walled city must not buy a redundant fresh unit ahead of frontline upgrades: {:?}",
            p_tight.orders
        );

        // With 320g (surplus after upgrading both frontline defenders), it upgrades BOTH frontline
        // defenders AND still buys a reinforcing defender from the genuine surplus.
        let v_surplus = make_view(320);
        let mut p_surplus = defend_planner(&v_surplus, CityId(1), 0, 6);
        p_surplus.operation_buys();
        let upg_count = p_surplus
            .orders
            .iter()
            .filter(|o| matches!(o, Order::UpgradeUnit { .. }))
            .count();
        let buy_count = p_surplus
            .orders
            .iter()
            .filter(|o| {
                matches!(
                    o,
                    Order::BuyItem {
                        city: CityId(1),
                        ..
                    }
                )
            })
            .count();
        assert_eq!(
            upg_count, 2,
            "both frontline defenders should upgrade: {:?}",
            p_surplus.orders
        );
        assert_eq!(
            buy_count, 1,
            "surplus gold after frontline upgrades should buy a reinforcing defender: {:?}",
            p_surplus.orders
        );
    }

    #[test]
    fn live_defend_registers_operation_allocation_gold_floor_roster_and_production() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .gold(80)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, off(7, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                .build(),
        );
        v.economy.gold_per_turn.total = 15;
        for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
            {
                opt.buy_cost = Some(100);
            }
        }
        // Case 1: Live Hard (decisions.operations == 0) on unwalled city saving 80g toward a
        // 100g defender registers gold_floor == 80, roster protected_units, and defended city
        // production reservation, with zero ownership audit violations.
        let mut brain = crate::ScriptedBrain::with_difficulty(
            Faction::Athens,
            7,
            ME,
            legatum_core::AiDifficulty::Hard,
        )
        .with_search(crate::search::SearchConfig::experimental_full());
        assert_eq!(brain.decisions.operations, 0);
        let orders = crate::Brain::orders(&mut brain, &v);
        let op = brain
            .opponent_memory()
            .and_then(|m| m.campaigns.operation)
            .expect("live Hard should auto-start Defend");
        assert!(matches!(
            op.kind,
            OperationKind::Defend {
                city: CityId(1),
                ..
            }
        ));
        let turn_alloc = brain.effective_turn_allocation(&v);
        assert_eq!(
            turn_alloc.gold_floor, 80,
            "unwalled city saving for emergency buy must register gold_floor=80"
        );
        assert!(
            turn_alloc.protected_units.contains(&UnitId(1)),
            "live Defend must register its roster in protected_units: {:?}",
            turn_alloc.protected_units
        );
        assert!(
            turn_alloc
                .reserved_production_cities
                .contains_key(&CityId(1)),
            "live Defend must reserve defended city production: {:?}",
            turn_alloc.reserved_production_cities
        );
        // Audit gold_floor + reserved_production_cities (excluding operation's own roster moves).
        let mut floor_and_prod = turn_alloc.clone();
        floor_and_prod.protected_units.clear();
        let violations =
            crate::allocation::tests::audit_final_order_ownership(&v, &orders, &floor_and_prod);
        assert!(
            violations.is_empty(),
            "unwalled Defend must not breach its own allocation: {violations:?}\norders={orders:?}"
        );

        // Case 2 (Opus MUST FIX 1): Walled garrisoned city with 160g upgrades 2 frontline units
        // (120g spent, 40g left) -> Defend must NOT flip gold_floor back to 120g after upgrading!
        let mut v_walled = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::IronWorking, TechId::Masonry])
                .gold(160)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(2, ME, UnitKind::Spearman, off(7, 6))
                .unit(10, ENEMY, UnitKind::Pikeman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(12, 7))
                .unit(12, ENEMY, UnitKind::Pikeman, off(13, 6))
                .unit(13, ENEMY, UnitKind::Archer, off(13, 7))
                .build(),
        );
        v_walled.economy.gold_per_turn.total = 30;
        v_walled.cities[0].walls = true;
        v_walled.cities[0].walls_hp = 100;
        v_walled.cities[0].walls_max_hp = 100;
        for opt in &mut v_walled.cities[0].detail.as_mut().unwrap().options {
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
            {
                opt.buy_cost = Some(120);
            }
        }
        for uid in [UnitId(1), UnitId(2)] {
            if let Some(u) = v_walled.units.iter_mut().find(|u| u.id == uid) {
                u.upgrade_cost = Some(60);
                u.upgrade_to = Some(UnitKind::Pikeman);
                u.upgrade_breakdown = Some(
                    legatum_core::Breakdown {
                        total: 60,
                        parts: vec![("upgrade".into(), 60)],
                    }
                    .into(),
                );
            }
        }
        let mut brain_w = crate::ScriptedBrain::with_difficulty(
            Faction::Athens,
            7,
            ME,
            legatum_core::AiDifficulty::Hard,
        )
        .with_search(crate::search::SearchConfig::experimental_full());
        let orders_w = crate::Brain::orders(&mut brain_w, &v_walled);
        assert!(
            orders_w
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "walled live Defend should upgrade frontline defenders: {orders_w:?}"
        );
        let alloc_w = brain_w.effective_turn_allocation(&v_walled);
        assert_eq!(
            alloc_w.gold_floor, 0,
            "Defend must not flip gold_floor back up after upgrading frontline defenders: {alloc_w:?}"
        );
        assert!(alloc_w.reserved_production_cities.contains_key(&CityId(1)));
        let mut floor_and_prod_w = alloc_w.clone();
        floor_and_prod_w.protected_units.clear();
        let violations_w = crate::allocation::tests::audit_final_order_ownership(
            &v_walled,
            &orders_w,
            &floor_and_prod_w,
        );
        assert!(
            violations_w.is_empty(),
            "walled Defend upgrades must pass audit_final_order_ownership: {violations_w:?}\norders={orders_w:?}"
        );
    }

    #[test]
    fn defend_explicit_reserve_and_economy_savings_block_own_upgrades() {
        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::IronWorking, TechId::Masonry])
                .gold(160)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Pikeman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(12, 7))
                .unit(12, ENEMY, UnitKind::Pikeman, off(13, 6))
                .build(),
        );
        v.economy.gold_per_turn.total = 30;
        v.cities[0].walls = true;
        v.cities[0].walls_hp = 100;
        v.cities[0].walls_max_hp = 100;
        if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(1)) {
            u.upgrade_cost = Some(50);
            u.upgrade_to = Some(UnitKind::Pikeman);
            u.upgrade_breakdown = Some(
                legatum_core::Breakdown {
                    total: 50,
                    parts: vec![("upgrade".into(), 50)],
                }
                .into(),
            );
        }

        // Case 1: Explicit Defend { reserve: 150 } with 160g must NOT upgrade below 150g in
        // either `operation_buys` or `execute_operation` (`hold_or_upgrade_for_operation`).
        let mut p_res = defend_planner(&v, CityId(1), 150, 6);
        p_res.operation_buys();
        p_res.execute_operation();
        assert!(
            !p_res
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "Defend {{ reserve: 150 }} with 160g must not upgrade below 150g: {:?}",
            p_res.orders
        );

        // Case 2: Economy savings (`city_buy_savings`, `siege_savings`, `mission_savings`) of
        // 150g with 160g must NOT be breached by own upgrades even when explicit reserve is 0.
        for kind in 0..3 {
            let mut p_sav = defend_planner(&v, CityId(1), 0, 6);
            match kind {
                0 => p_sav.city_buy_savings = 150,
                1 => p_sav.siege_savings = 150,
                _ => p_sav.mission_savings = 150,
            }
            p_sav.operation_buys();
            p_sav.execute_operation();
            assert!(
                !p_sav
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::UpgradeUnit { .. })),
                "economy savings kind={kind} (150g) must block own upgrades at 160g: {:?}",
                p_sav.orders
            );
        }
    }

    #[test]
    fn defend_walled_firing_ranged_empty_garrison_and_upgrade_hold_unified() {
        let home = off(8, 6);
        // Case 1: Walled garrisoned city whose ONLY upgradeable unit is a ranged defender with a
        // clear shot at an adjacent enemy (even while undamaged!). Unified eligibility must skip
        // upgrading the firing shooter, keep fresh-unit buy unblocked, and NOT zero the reserve.
        let mut v_shot = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Machinery, TechId::Masonry])
                .gold(130)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Archer, home)
                .unit(10, ENEMY, UnitKind::Pikeman, off(9, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(9, 7))
                .unit(12, ENEMY, UnitKind::Pikeman, off(10, 6))
                .build(),
        );
        v_shot.economy.gold_per_turn.total = 30;
        v_shot.cities[0].walls = true;
        v_shot.cities[0].walls_hp = 100;
        v_shot.cities[0].walls_max_hp = 100;
        for opt in &mut v_shot.cities[0].detail.as_mut().unwrap().options {
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
            {
                opt.buy_cost = Some(120);
            }
        }
        if let Some(u) = v_shot.units.iter_mut().find(|u| u.id == UnitId(1)) {
            u.upgrade_cost = Some(60);
            u.upgrade_to = Some(UnitKind::Crossbowman);
            u.upgrade_breakdown = Some(
                legatum_core::Breakdown {
                    total: 60,
                    parts: vec![("upgrade".into(), 60)],
                }
                .into(),
            );
        }
        let mut p_shot = defend_planner(&v_shot, CityId(1), 0, 6);
        assert!(
            p_shot.operation_reserve() > 0,
            "firing ranged shooter is ineligible for upgrade, so reserve must NOT be zeroed"
        );
        p_shot.operation_buys();
        assert!(
            !p_shot
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit: UnitId(1) })),
            "ranged defender with a worthwhile shot must not be upgraded away from firing: {:?}",
            p_shot.orders
        );
        assert!(
            p_shot.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { .. }
                }
            )),
            "ineligible firing ranged unit must not block buying a fresh defender: {:?}",
            p_shot.orders
        );

        // Case 2: Empty walled city (!has_garrison) with an upgradeable ring-1 unit must buy a
        // garrison FIRST rather than spending scarce gold upgrading the outside unit.
        let mut v_empty = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::IronWorking, TechId::Masonry])
                .gold(130)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Spearman, off(7, 6))
                .unit(10, ENEMY, UnitKind::Pikeman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(11, 7))
                .unit(12, ENEMY, UnitKind::Pikeman, off(12, 6))
                .build(),
        );
        v_empty.economy.gold_per_turn.total = 30;
        v_empty.cities[0].walls = true;
        v_empty.cities[0].walls_hp = 100;
        v_empty.cities[0].walls_max_hp = 100;
        for opt in &mut v_empty.cities[0].detail.as_mut().unwrap().options {
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
            {
                opt.buy_cost = Some(120);
            }
        }
        if let Some(u) = v_empty.units.iter_mut().find(|u| u.id == UnitId(1)) {
            u.upgrade_cost = Some(60);
            u.upgrade_to = Some(UnitKind::Pikeman);
            u.upgrade_breakdown = Some(
                legatum_core::Breakdown {
                    total: 60,
                    parts: vec![("upgrade".into(), 60)],
                }
                .into(),
            );
        }
        let mut p_empty = defend_planner(&v_empty, CityId(1), 0, 6);
        p_empty.operation_buys();
        assert!(
            p_empty.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { .. }
                }
            )),
            "empty walled city must buy a garrison first instead of upgrading ring unit: {:?}",
            p_empty.orders
        );
        assert!(
            !p_empty
                .orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { .. })),
            "empty walled city must not starve its garrison buy with an upgrade: {:?}",
            p_empty.orders
        );

        // Case 3: When `military_upgrade_hold` defers a walled city's buy for an imminent tech
        // (<=3 turns away), `defend_city_reserve` must stay > 0 so economy passes don't drain it.
        let mut v_hold = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .known_techs(&[TechId::Masonry])
                .gold(130)
                .city(1, ME, home, 4)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(10, ENEMY, UnitKind::Pikeman, off(12, 6))
                .unit(11, ENEMY, UnitKind::Pikeman, off(12, 7))
                .unit(12, ENEMY, UnitKind::Pikeman, off(13, 6))
                .build(),
        );
        v_hold.economy.gold_per_turn.total = 30;
        v_hold.cities[0].walls = true;
        v_hold.cities[0].walls_hp = 100;
        v_hold.cities[0].walls_max_hp = 100;
        v_hold.research.current = Some(TechId::Mathematics);
        v_hold.research.turns_left = Some(2);
        for opt in &mut v_hold.cities[0].detail.as_mut().unwrap().options {
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
            {
                opt.buy_cost = Some(120);
            }
        }
        let p_hold = defend_planner(&v_hold, CityId(1), 0, 6);
        assert!(p_hold.military_upgrade_hold(p_hold.ctx.own_cities[0]));
        assert!(
            p_hold.operation_reserve() > 0,
            "military_upgrade_hold must preserve the Gold reserve instead of zeroing it"
        );
    }

    #[test]
    fn defend_default_genes_carry_outstanding_reserve_through_air_and_release_frees_savings() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::economy::BuyBlock;
        use legatum_core::view::AircraftUpgradeOption;

        let build_view = |turn: u32, gold: i32, with_foes: bool, defender_cost: i32| {
            let mut b = ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(gold)
                .city(1, ME, off(8, 6), 3)
                .city(2, ME, off(2, 6), 4);
            if with_foes {
                b = b
                    .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                    .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                    .unit(12, ENEMY, UnitKind::Archer, off(11, 6));
            }
            let mut v = at_war_view(b.build());
            v.turn = turn;
            v.economy.gold_per_turn.total = 35;
            for city in &mut v.cities {
                if let Some(d) = city.detail.as_mut() {
                    for opt in &mut d.options {
                        if matches!(opt.item, ProductionItem::Unit { unit } if composition::is_combat(unit))
                        {
                            opt.buy_cost = Some(defender_cost);
                            opt.buy_block =
                                (gold < defender_cost).then_some(BuyBlock::NotEnoughGold);
                        } else {
                            opt.buy_cost = None;
                        }
                    }
                }
            }
            let mut biplane = ViewBuilder::new(24, 16)
                .city(2, ME, off(2, 6), 4)
                .aircraft(300, UnitKind::Biplane, 2)
                .build()
                .aircraft[0]
                .clone();
            biplane.id = UnitId(300);
            biplane.city = CityId(2);
            biplane.upgrade_cost = Some(100);
            biplane.upgrade_options = vec![AircraftUpgradeOption {
                via: UnitKind::Fighter,
                to: UnitKind::Fighter,
                cost: 100,
            }];
            v.aircraft.push(biplane);
            v
        };

        // Default shipped Hard genes: `operations == 0`, `defend_operation == 1`.
        let mut brain = ScriptedBrain::with_difficulty(
            Faction::Athens,
            1,
            ME,
            legatum_core::AiDifficulty::Hard,
        );
        assert_eq!(brain.decisions.operations, 0);
        assert_eq!(brain.decisions.defend_operation, 1);

        // (a) Threatened city saving for a 300g defender with 250g in hand and a competing 100g
        //     aircraft upgrade: Defend activates and carries its 250g outstanding reserve through
        //     the merged turn OperationAllocation so `extend_air` cannot spend it.
        let saving_view = build_view(20, 250, true, 300);
        let saving_orders = brain.orders(&saving_view);
        assert!(
            matches!(
                brain.campaigns.operation.as_ref().filter(|op| op.running()),
                Some(op) if matches!(op.kind, OperationKind::Defend { city: CityId(1), .. })
            ),
            "default-gene Hard must activate auto-Defend on rushed city"
        );
        assert!(
            !saving_orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "merged turn gold_floor must block competing 100g air upgrade while saving for 300g defender: {saving_orders:?}"
        );
        assert_eq!(
            crate::air::planned_gold_spent(&saving_view, &saving_orders),
            0,
            "full pipeline must preserve the 250g defender savings: {saving_orders:?}"
        );

        // Split `Brain::plan` + `Brain::add_air_orders` path must enforce the exact same floor.
        let mut split_brain = ScriptedBrain::with_difficulty(
            Faction::Athens,
            1,
            ME,
            legatum_core::AiDifficulty::Hard,
        );
        let mut split_orders = split_brain.plan(&saving_view);
        split_brain.add_air_orders(&saving_view, &mut split_orders);
        assert!(
            !split_orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "split plan + add_air_orders must also honor Defend's cached gold_floor: {split_orders:?}"
        );

        // (b) When Defend ALREADY bought its 300g emergency defender this turn (450g treasury ->
        //     150g left), the outstanding reserve drops to 0 so the remaining 150g is NOT
        //     double-reserved and the 100g aircraft upgrade executes cleanly.
        let mut buy_brain = ScriptedBrain::with_difficulty(
            Faction::Athens,
            1,
            ME,
            legatum_core::AiDifficulty::Hard,
        );
        let buy_view = build_view(20, 450, true, 300);
        let buy_orders = buy_brain.orders(&buy_view);
        assert!(
            buy_orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit { unit }
                } if composition::is_combat(*unit)
            )),
            "Defend must buy the 300g emergency defender when affordable: {buy_orders:?}"
        );
        assert!(
            buy_orders.iter().any(|o| matches!(
                o,
                Order::UpgradeAircraft {
                    plane: UnitId(300),
                    ..
                }
            )),
            "already-made 300g emergency buy must not double-reserve remaining 150g against 100g air upgrade: {buy_orders:?}"
        );

        // (c) On the next turn after the threat clears, Defend releases (`PlanEnded`), freeing the
        //     250g savings so the competing 100g aircraft upgrade executes immediately.
        let cleared_view = build_view(21, 250, false, 300);
        let cleared_orders = brain.orders(&cleared_view);
        assert!(
            brain
                .campaigns
                .operation
                .as_ref()
                .is_some_and(|op| !op.running() && op.outcome == OperationOutcome::PlanEnded),
            "Defend must release once visible foes clear: {:?}",
            brain.campaigns.operation
        );
        assert!(
            cleared_orders.iter().any(|o| matches!(
                o,
                Order::UpgradeAircraft {
                    plane: UnitId(300),
                    ..
                }
            )),
            "releasing Defend must free the 250g savings for the 100g aircraft upgrade: {cleared_orders:?}"
        );
    }

    #[test]
    fn defend_reserve_recomputes_when_enforce_purchase_generation_removes_obsolete_buy() {
        use legatum_core::economy::BuyBlock;
        use legatum_core::view::AircraftUpgradeOption;

        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(250)
                .city(1, ME, home, 3)
                .city(2, ME, off(2, 6), 4)
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .build(),
        );
        v.turn = 20;
        v.economy.gold_per_turn.total = 35;
        let opts = &mut v.cities[0].detail.as_mut().unwrap().options;
        let template = opts
            .iter()
            .find(
                |o| matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
            )
            .expect("combat unit option template")
            .clone();
        opts.retain(
            |o| !matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
        );
        // Older cheaper Spearman (180g, affordable) alongside current-generation Phalangite (300g,
        // unaffordable at 250g).
        let mut old_opt = template.clone();
        old_opt.item = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        old_opt.cost = 90;
        old_opt.buy_cost = Some(180);
        old_opt.buy_block = None;
        let mut cur_opt = template;
        cur_opt.item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        cur_opt.cost = 150;
        cur_opt.buy_cost = Some(300);
        cur_opt.buy_block = Some(BuyBlock::NotEnoughGold);
        opts.push(old_opt);
        opts.push(cur_opt);
        let mut biplane = ViewBuilder::new(24, 16)
            .city(2, ME, off(2, 6), 4)
            .aircraft(300, UnitKind::Biplane, 2)
            .build()
            .aircraft[0]
            .clone();
        biplane.id = UnitId(300);
        biplane.city = CityId(2);
        biplane.upgrade_cost = Some(100);
        biplane.upgrade_options = vec![AircraftUpgradeOption {
            via: UnitKind::Fighter,
            to: UnitKind::Fighter,
            cost: 100,
        }];
        v.aircraft.push(biplane);

        let mut p = defend_planner(&v, CityId(1), 0, 6);
        // Simulate a Defend-tracked purchase of the older 180g Spearman before generation pruning.
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.gold_left -= 180;
        p.defend_buy_cities.insert(CityId(1));

        // `enforce_purchase_generation` removes the obsolete 180g buy and restores `gold_left=250`.
        p.enforce_purchase_generation();
        assert!(
            !p.orders.iter().any(|o| matches!(o, Order::BuyItem { .. })),
            "obsolete 180g buy must be removed when 300g Phalangite is unaffordable: {:?}",
            p.orders
        );
        assert_eq!(p.gold_left, 250);
        // Reserve must recompute to the full 250g (NOT stale 300 - 180 = 120g).
        assert_eq!(p.operation_reserve(), 250);
        assert_eq!(p.operation_reserve_for(&p.orders), 250);

        let air = crate::air::air_orders_with_offense_and_floor(
            &v,
            true,
            true,
            &p.orders,
            p.decisions.air_defense,
            true,
            true,
            true,
            crate::air::FrontPolicy::default(),
            p.operation_reserve_for(&p.orders),
        );
        assert!(
            !air.iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "restored 250g floor must block competing 100g aircraft upgrade: {air:?}"
        );
    }

    #[test]
    fn defend_reserve_recomputes_when_enforce_purchase_generation_replaces_obsolete_buy() {
        use legatum_core::view::AircraftUpgradeOption;

        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(450)
                .city(1, ME, home, 3)
                .city(2, ME, off(2, 6), 4)
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .build(),
        );
        v.turn = 20;
        v.economy.gold_per_turn.total = 35;
        let opts = &mut v.cities[0].detail.as_mut().unwrap().options;
        let template = opts
            .iter()
            .find(
                |o| matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
            )
            .expect("combat unit option template")
            .clone();
        opts.retain(
            |o| !matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
        );
        // Older cheaper Spearman (100g) alongside affordable current-generation Phalangite (300g).
        let mut old_opt = template.clone();
        old_opt.item = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        old_opt.cost = 50;
        old_opt.buy_cost = Some(100);
        old_opt.buy_block = None;
        let mut cur_opt = template;
        cur_opt.item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        cur_opt.cost = 150;
        cur_opt.buy_cost = Some(300);
        cur_opt.buy_block = None;
        opts.push(old_opt);
        opts.push(cur_opt);
        let mut biplane = ViewBuilder::new(24, 16)
            .city(2, ME, off(2, 6), 4)
            .aircraft(300, UnitKind::Biplane, 2)
            .build()
            .aircraft[0]
            .clone();
        biplane.id = UnitId(300);
        biplane.city = CityId(2);
        biplane.upgrade_cost = Some(100);
        biplane.upgrade_options = vec![AircraftUpgradeOption {
            via: UnitKind::Fighter,
            to: UnitKind::Fighter,
            cost: 100,
        }];
        v.aircraft.push(biplane);

        let mut p = defend_planner(&v, CityId(1), 0, 6);
        // Simulate a Defend-tracked purchase of the older 100g Spearman before generation upgrade.
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.gold_left -= 100;
        p.defend_buy_cities.insert(CityId(1));

        // `enforce_purchase_generation` swaps Spearman (100g) -> Phalangite (300g), leaving 150g.
        p.enforce_purchase_generation();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    city: CityId(1),
                    item: ProductionItem::Unit {
                        unit: UnitKind::Phalangite
                    }
                }
            )),
            "obsolete 100g Spearman must be replaced with 300g Phalangite: {:?}",
            p.orders
        );
        assert_eq!(p.gold_left, 150);
        // Reserve must recompute from the surviving 300g buy to 0 (NOT stale 300 - 100 = 200g).
        assert_eq!(p.operation_reserve(), 0);
        assert_eq!(p.operation_reserve_for(&p.orders), 0);

        let air = crate::air::air_orders_with_offense_and_floor(
            &v,
            true,
            true,
            &p.orders,
            p.decisions.air_defense,
            true,
            true,
            true,
            crate::air::FrontPolicy::default(),
            p.operation_reserve_for(&p.orders),
        );
        assert!(
            air.iter().any(|o| matches!(
                o,
                Order::UpgradeAircraft {
                    plane: UnitId(300),
                    ..
                }
            )),
            "replaced 300g defender must not leave stale 200g floor blocking 100g air upgrade: {air:?}"
        );
    }

    #[test]
    fn defend_blocked_aircraft_upgrade_still_flies_air_strike() {
        use crate::{Brain, ScriptedBrain};
        use legatum_core::economy::BuyBlock;
        use legatum_core::view::AircraftUpgradeOption;

        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(250)
                .city(1, ME, off(8, 6), 3)
                .unit(10, ENEMY, UnitKind::Spearman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(10, 7))
                .unit(12, ENEMY, UnitKind::Archer, off(11, 6))
                .build(),
        );
        v.turn = 20;
        v.economy.gold_per_turn.total = 35;
        for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
            if matches!(opt.item, ProductionItem::Unit { unit } if composition::is_combat(unit)) {
                opt.buy_cost = Some(300);
                opt.buy_block = Some(BuyBlock::NotEnoughGold);
            } else {
                opt.buy_cost = None;
            }
        }
        // Friendly Bomber based at CityId(1) in range of the rushing enemies, with a competing
        // 100g upgrade to JetBomber.
        let mut bomber = ViewBuilder::new(24, 16)
            .city(1, ME, off(8, 6), 3)
            .aircraft(301, UnitKind::Bomber, 1)
            .build()
            .aircraft[0]
            .clone();
        bomber.id = UnitId(301);
        bomber.city = CityId(1);
        bomber.upgrade_cost = Some(100);
        bomber.upgrade_options = vec![AircraftUpgradeOption {
            via: UnitKind::JetBomber,
            to: UnitKind::JetBomber,
            cost: 100,
        }];
        v.aircraft.push(bomber);

        let mut brain = ScriptedBrain::with_difficulty(
            Faction::Athens,
            1,
            ME,
            legatum_core::AiDifficulty::Hard,
        );
        let orders = brain.orders(&v);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "Defend 250g floor must block the 100g Bomber upgrade: {orders:?}"
        );
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::AirStrike {
                    plane: UnitId(301),
                    ..
                }
            )),
            "Bomber whose upgrade was blocked by gold_floor must still fly its AirStrike instead of sitting idle: {orders:?}"
        );
    }

    #[test]
    fn defend_surviving_order_reserve_accounts_for_frontline_upgrades_buys_and_generation_pruning()
    {
        use legatum_core::economy::BuyBlock;

        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(340)
                .city(1, ME, home, 3)
                .unit(1, ME, UnitKind::Spearman, off(9, 6))
                .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
                .unit(11, ENEMY, UnitKind::Spearman, off(11, 7))
                .build(),
        );
        v.turn = 20;
        v.economy.gold_per_turn.total = 35;
        let opts = &mut v.cities[0].detail.as_mut().unwrap().options;
        let template = opts
            .iter()
            .find(
                |o| matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
            )
            .expect("combat unit option template")
            .clone();
        opts.retain(
            |o| !matches!(o.item, ProductionItem::Unit { unit } if composition::is_combat(unit)),
        );
        let mut old_opt = template.clone();
        old_opt.item = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        old_opt.cost = 50;
        old_opt.buy_cost = Some(100);
        old_opt.buy_block = None;
        let mut cur_opt = template;
        cur_opt.item = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        cur_opt.cost = 150;
        cur_opt.buy_cost = Some(260);
        cur_opt.buy_block = Some(BuyBlock::NotEnoughGold);
        opts.push(old_opt);
        opts.push(cur_opt);
        let u1 = v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap();
        u1.upgrade_to = Some(UnitKind::Phalangite);
        u1.upgrade_cost = Some(90);

        // Explicit 250g Defend budget: frontline upgrade (90g) + obsolete Spearman buy (100g)
        // leaves 150g gold and 60g outstanding reserve (250 - 90 - 100).
        let mut p = defend_planner(&v, CityId(1), 250, 6);
        p.defend_reserve_initial = Some(250);
        p.orders.push(Order::UpgradeUnit { unit: UnitId(1) });
        p.gold_left -= 90;
        p.defend_upgrade_units.insert(UnitId(1));
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.gold_left -= 100;
        p.defend_buy_cities.insert(CityId(1));
        assert_eq!(p.operation_reserve(), 60);
        assert_eq!(p.operation_reserve_for(&p.orders), 60);

        // `enforce_purchase_generation` drops the obsolete 100g Spearman (260g Phalangite is
        // unaffordable with 250g left after the 90g upgrade). Surviving spend is now 90g only,
        // so outstanding reserve recomputes cleanly to 250 - 90 = 160g (<= 250g remaining).
        p.enforce_purchase_generation();
        assert_eq!(p.gold_left, 250);
        assert_eq!(p.operation_reserve(), 160);
        assert_eq!(p.operation_reserve_for(&p.orders), 160);

        let alloc = crate::OperationAllocation {
            gold_floor: p.operation_reserve_for(&p.orders),
            ..Default::default()
        };
        let violations =
            crate::allocation::tests::audit_final_order_ownership(&v, &p.orders, &alloc);
        assert!(
            violations.is_empty(),
            "surviving-order reserve must never trigger a gold_floor breach: {violations:?}"
        );
    }

    #[test]
    fn industry_emergency_frontline_upgrade_keeps_coal_exception() {
        use legatum_core::{BuildingKind, Resource, TechId};

        let home = off(8, 6);
        let mut v = at_war_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Athens)
                .gold(800)
                .city(1, ME, home, 6)
                .unit(1, ME, UnitKind::Musketman, off(9, 6))
                .unit(10, ENEMY, UnitKind::Rifleman, off(10, 6))
                .unit(11, ENEMY, UnitKind::Rifleman, off(10, 7))
                .known_techs(&[TechId::Industrialization, TechId::Rifling])
                .build(),
        );
        v.rule_experiments.industry = true;
        v.players[ME.0 as usize].era = 4;
        v.turn = 140;
        v.economy.gold_per_turn.total = 60;
        // City 1 has a pop-6 Workshop, so discretionary Iron reserve is 1 for the upcoming Forge
        // while immediate frontline defense must retain its exception.
        v.cities[0].detail.as_mut().unwrap().buildings = vec![BuildingKind::Workshop];
        v.industry = Some(legatum_core::industry::IndustryView {
            munitions_cities: vec![CityId(1)],
            munitions_supply: 1,
            niter_for_munitions: 1,
            coal_available: 1,
            ..Default::default()
        });
        v.supply = vec![
            legatum_core::resources::SupplyView {
                resource: Resource::Iron,
                revealed_by: None,
                revealed: true,
                supplied: legatum_core::types::Breakdown {
                    total: 1,
                    parts: Vec::new(),
                },
                deposits: Vec::new(),
                used: Default::default(),
                idle: Vec::new(),
                undelivered: Vec::new(),
                held: Vec::new(),
                spare: 1,
            },
            legatum_core::resources::SupplyView {
                resource: Resource::Niter,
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
                spare: 2,
            },
            legatum_core::resources::SupplyView {
                resource: Resource::Coal,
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
                spare: 2,
            },
        ]
        .into();
        let u1 = v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap();
        u1.upgrade_to = Some(UnitKind::Rifleman);
        u1.upgrade_cost = Some(120);
        u1.upgrade_need = Some(Resource::Iron);
        u1.upgrade_breakdown = Some(
            legatum_core::types::Breakdown {
                total: 120,
                parts: Vec::new(),
            }
            .into(),
        );

        let u1 = v.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        let p = defend_planner(&v, CityId(1), 300, 6);
        assert_eq!(
            crate::supply_value::industry_building_reserve(&v, Resource::Iron),
            1
        );
        assert!(
            p.industry_reserve_blocks_upgrade(u1),
            "discretionary upgrade must respect the Iron Forge reserve"
        );
        let foes: Vec<&UnitView> = p
            .ctx
            .enemy_units
            .iter()
            .copied()
            .filter(|e| e.military && e.pos.distance(home) <= DEFEND_RING_RADIUS + 2)
            .collect();
        let chosen = p.defend_eligible_frontline_upgrades(&v.cities[0], &foes, 0);
        assert!(
            chosen.iter().any(|(uid, _, _)| *uid == UnitId(1)),
            "immediate frontline defense upgrade must retain its exception over discretionary Coal reserve: {chosen:?}"
        );
    }
}
