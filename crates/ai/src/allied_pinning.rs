//! Gene `allied_pinning` (Refs #3937, Round 1 Lane 3a): lightweight marginal 2–3 unit allied
//! second-front pinning and relief pass.
//!
//! Runs immediately after `raid_enemy_resources` in `military.rs::plan_military` (outside
//! `if raid == 0`), using only legal `PlayerView` facts (shared Alliance vision). Never claims the
//! exclusive `Operation` slot (`operation.rs`), never declares a new war, never touches
//! `allocation.protected_units`, `occupation_lock`, active campaign assault units, settler escorts,
//! or units standing in any of our own cities, and never cannibalizes our own active `Campaign`
//! siege against `E`.
//!
//! Bit flags on `DecisionParams::allied_pinning` (`0..=3`):
//! - Bit 1 (`1`): Part A — marginal 2–3 unit allied-flank target generation (plus 1-unit mounted
//!   raid onto an unguarded `exposure == 0` strategic/improved tile).
//! - Bit 2 (`2`): Part B — safe threat-range engagement pricing on the actual next reachable step
//!   (`exposure_at(step) * 2 < u.hp`, `max_city_damage_at(u, step) * 2 < u.hp`, legal retreat step,
//!   and local force safety / ranged standoff) plus immediate flank retreat hysteresis when
//!   superior enemy force arrives or home defense calls.
//! - `3`: full coupled Part A + Part B.

#[cfg(test)]
use crate::allocation::AidExclusion;
use crate::allocation::UnitOwnershipContext;
use crate::military::DEFEND_RADIUS;
use crate::plan::{AlliedAidKind, PlanKind};
use crate::scripted::{AlliedRouteKey, Planner};
use legatum_core::data;
use legatum_core::rules::movement::can_step;
use legatum_core::view::UnitView;
use legatum_core::{
    AttackMode, Hex, Order, TeamId, Terrain, UnitClass, UnitId, UnitKind,
    forecast_attack_mode_quiet,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum hex distance from an eligible free unit to an enemy flank target.
const PIN_MAX_DIST: i32 = 10;
/// Maximum cheap hex distance from an eligible free unit to an allied relief objective.
const RELIEF_MAX_DIST: i32 = 26;
/// Minimum hex separation from an ally's threatened front so the pin opens a distinct approach.
const DISTINCT_APPROACH_MIN_DIST: i32 = 4;
/// Minimum squad size for general/city second-front pins (Probe A: 2–3 units doubled diversion).
const PIN_MIN_UNITS: usize = 2;
/// Maximum squad size per shared enemy so the pass stays lightweight and marginal.
const PIN_MAX_UNITS: usize = 3;
/// Cap candidate flank targets evaluated per shared enemy to keep planning sub-millisecond.
const MAX_CANDIDATES_PER_ENEMY: usize = 16;

#[derive(Clone, Copy, Debug)]
struct FlankCandidate {
    hex: Hex,
    base_score: i32,
    is_tile_raid: bool,
}

impl Planner<'_> {
    /// Normal-only post-raid pass (`allied_pinning`): lightweight 2–3 unit allied second-front
    /// pinning and safe flank retreat hysteresis.
    pub(crate) fn allied_second_front_pin(&mut self, army: &[&UnitView]) {
        if !self.normal_defense() {
            return;
        }
        let mode = self.decisions.allied_pinning;
        if mode == 0 {
            return;
        }
        let gen_enabled = (mode & 1) != 0;
        let safety_enabled = (mode & 2) != 0;

        let shared_enemies = self.allied_war_shared_enemies();
        if shared_enemies.is_empty() {
            return;
        }

        let home_danger_cities = self.allied_pin_home_danger_cities();

        // Part B (retreat hysteresis): release/withdraw free flank units immediately if home
        // defense needs them, exposure is unsafe, or superior enemy force arrived on that flank
        // (diversion already succeeded).
        if safety_enabled {
            self.allied_pin_retreat_hysteresis(army, &shared_enemies, &home_danger_cities);
        }

        if !gen_enabled {
            return;
        }

        // Part A (marginal 2–3 unit allied-flank target generation), coupled with Part B step
        // pricing when `safety_enabled` is on.
        let mut enemy_fronts: BTreeMap<TeamId, Vec<Hex>> = BTreeMap::new();
        for &(ally_team, e_team) in &shared_enemies {
            let fronts = self.ally_visible_fronts(ally_team, e_team);
            if !fronts.is_empty() {
                enemy_fronts.entry(e_team).or_default().extend(fronts);
            }
        }
        for fronts in enemy_fronts.values_mut() {
            fronts.sort();
            fronts.dedup();
        }
        if enemy_fronts.is_empty() {
            return;
        }

        for (e_team, ally_fronts) in enemy_fronts {
            if self.allied_aid_served == Some(e_team) {
                continue;
            }
            self.allied_pin_for_enemy(
                army,
                e_team,
                &ally_fronts,
                &home_danger_cities,
                safety_enabled,
            );
        }
    }

    /// Capture-hold front cities (resistance > 0 or damaged + contested) used by the pure
    /// read-only `allocation.rs` unit availability check.
    fn aid_capture_hold_cities(&self) -> Vec<Hex> {
        self.ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                let resistance = c.detail.as_ref().is_some_and(|d| d.resistance > 0);
                let contested = self.ctx.threat[*i] > 0
                    || self.ctx.enemy_units.iter().any(|e| {
                        e.military && !e.owner.is_barbarian() && e.pos.distance(c.pos) <= 6
                    })
                    || self
                        .ctx
                        .remembered_threats
                        .iter()
                        .any(|o| !o.owner.is_barbarian() && o.pos.distance(c.pos) <= 6);
                resistance || (c.hp < c.max_hp && contested)
            })
            .map(|(_, c)| c.pos)
            .collect()
    }

    /// Own cities with an at-war enemy military unit at the door (distance <= 1), matching
    /// `last_garrison_under_attack`.
    fn aid_threatened_own_cities_at_door(&self) -> Vec<Hex> {
        self.ctx
            .own_cities
            .iter()
            .filter(|c| {
                self.ctx.threat_units.iter().any(|e| {
                    e.military
                        && e.pos.distance(c.pos) <= 1
                        && self.view().at_war(self.view().me, e.owner)
                })
            })
            .map(|c| c.pos)
            .collect()
    }

    /// Own cities that must keep their garrison during peacetime Call-to-Arms readiness checks:
    /// any city with local threat from an enemy other than `exclude_target` (or lethal barbarian
    /// raid threat), damaged HP, or resistance.
    fn aid_unsafe_own_cities(&self, exclude_target: Option<TeamId>) -> Vec<Hex> {
        let v = self.view();
        self.ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                let cap_radius = if c.is_capital {
                    DEFEND_RADIUS + 2
                } else {
                    DEFEND_RADIUS
                };
                let active_non_target_threat = match exclude_target {
                    None => {
                        self.ctx.threat[i] > self.ctx.barbarian_threat[i]
                            || self.ctx.raid_threat(c) > 0
                    }
                    Some(target) => {
                        self.ctx.raid_threat(c) > 0
                            || self.ctx.enemy_units.iter().any(|e| {
                                e.military
                                    && !e.owner.is_barbarian()
                                    && v.at_war(v.me, e.owner)
                                    && v.team_of(e.owner) != target
                                    && e.pos.distance(c.pos) <= cap_radius
                            })
                            || self.ctx.remembered_threats.iter().any(|e| {
                                !e.owner.is_barbarian()
                                    && v.at_war(v.me, e.owner)
                                    && v.team_of(e.owner) != target
                                    && e.pos.distance(c.pos) <= cap_radius
                            })
                    }
                };
                active_non_target_threat
                    || c.hp < c.max_hp
                    || c.detail.as_ref().is_some_and(|d| d.resistance > 0)
            })
            .map(|(_, c)| c.pos)
            .collect()
    }

    /// Own cities currently needing defense against active threats other than `exclude_target`
    /// (used by `call_readiness_check` so peacetime border-watch threat from the prospective war
    /// target itself never marks our border army as unavailable to fight that target).
    fn aid_home_danger_cities_excluding(&self, target: TeamId) -> Vec<Hex> {
        let v = self.view();
        self.ctx
            .own_cities
            .iter()
            .filter(|c| {
                let other_war_threat: i32 = self
                    .ctx
                    .enemy_units
                    .iter()
                    .filter(|e| {
                        e.military
                            && !e.owner.is_barbarian()
                            && v.at_war(v.me, e.owner)
                            && v.team_of(e.owner) != target
                            && e.pos.distance(c.pos) <= crate::analysis::THREAT_RADIUS
                    })
                    .map(|e| e.strength.max(e.ranged) * e.hp / 100)
                    .sum();
                let total_threat = other_war_threat + self.ctx.raid_threat(c);
                total_threat > self.local_defense(c) || (c.hp < c.max_hp && total_threat > 0)
            })
            .map(|c| c.pos)
            .collect()
    }

    /// Pure read-only availability check over existing ownership (`allocation.rs`) for `u`.
    /// Never writes temporary aid into persisted `OperationAllocation`.
    #[cfg(test)]
    pub(crate) fn aid_unit_exclusion(&self, u: &UnitView) -> Option<AidExclusion> {
        let capture_holds = self.aid_capture_hold_cities();
        let home_danger = self.allied_pin_home_danger_cities();
        let own_cities: Vec<Hex> = self.ctx.own_cities.iter().map(|c| c.pos).collect();
        let at_door = self.aid_threatened_own_cities_at_door();
        let op_roster = self
            .operation()
            .filter(|op| self.operation_registers_allocation(op))
            .map(|op| op.roster.as_slice());
        let siege_committed = self
            .campaigns
            .active
            .as_ref()
            .map(|c| c.committed.as_slice());
        let ctx = UnitOwnershipContext {
            me: self.view().me,
            min_hp: self.march_min_hp(),
            acted: self.acted_units(),
            op_roster,
            op_released: &self.operation_released_units,
            siege_committed,
            retreats: &self.retreats,
            campaign_withdraw: &self.campaign_withdraw,
            settler_escorts: &self.campaigns.settler_escorts,
            rome_founders: &self.rome_founders_now,
            capture_hold_cities: &capture_holds,
            home_danger_cities: &home_danger,
            defend_radius: DEFEND_RADIUS,
            own_city_positions: &own_cities,
            threatened_own_cities_at_door: &at_door,
            allow_safe_rear_cities: false,
            unsafe_own_city_positions: &[],
        };
        self.allocation.aid_exclusion(u, &ctx)
    }

    /// Free own field combat units available for temporary allied relief (`allow_safe_rear = false`,
    /// preserving home-city garrisons) or voluntary Call-to-Arms force readiness
    /// (`allow_safe_rear = true`, `exclude_home_target = Some(target)`, so peacetime units parked
    /// in unthreatened cities or watching `target`'s own border count toward available war-fighting
    /// force), computed via `allocation.rs::OperationAllocation::aid_exclusion`.
    pub(crate) fn aid_available_units<'b>(
        &self,
        units: &[&'b UnitView],
        allow_safe_rear: bool,
    ) -> Vec<&'b UnitView> {
        self.aid_available_units_for(units, allow_safe_rear, None)
    }

    pub(crate) fn aid_available_units_for<'b>(
        &self,
        units: &[&'b UnitView],
        allow_safe_rear: bool,
        exclude_home_target: Option<TeamId>,
    ) -> Vec<&'b UnitView> {
        let capture_holds = self.aid_capture_hold_cities();
        let home_danger = match exclude_home_target {
            Some(target) => self.aid_home_danger_cities_excluding(target),
            None => self.allied_pin_home_danger_cities(),
        };
        let own_cities: Vec<Hex> = self.ctx.own_cities.iter().map(|c| c.pos).collect();
        let at_door = self.aid_threatened_own_cities_at_door();
        let unsafe_cities = if allow_safe_rear {
            self.aid_unsafe_own_cities(exclude_home_target)
        } else {
            Vec::new()
        };
        let op_roster = self
            .operation()
            .filter(|op| self.operation_registers_allocation(op))
            .map(|op| op.roster.as_slice());
        let siege_committed = self
            .campaigns
            .active
            .as_ref()
            .map(|c| c.committed.as_slice());
        let ctx = UnitOwnershipContext {
            me: self.view().me,
            min_hp: self.march_min_hp(),
            acted: self.acted_units(),
            op_roster,
            op_released: &self.operation_released_units,
            siege_committed,
            retreats: &self.retreats,
            campaign_withdraw: &self.campaign_withdraw,
            settler_escorts: &self.campaigns.settler_escorts,
            rome_founders: &self.rome_founders_now,
            capture_hold_cities: &capture_holds,
            home_danger_cities: &home_danger,
            defend_radius: DEFEND_RADIUS,
            own_city_positions: &own_cities,
            threatened_own_cities_at_door: &at_door,
            allow_safe_rear_cities: allow_safe_rear,
            unsafe_own_city_positions: &unsafe_cities,
        };
        units
            .iter()
            .copied()
            .filter(|u| self.allocation.unit_available_for_aid(u, &ctx))
            .collect()
    }

    /// True if `h` is a city belonging to a direct ally (never our own team).
    fn is_allied_city(&self, h: Hex) -> bool {
        let v = self.view();
        v.cities
            .iter()
            .any(|c| c.pos == h && !v.same_team(v.me, c.owner) && v.allied(v.me, c.owner))
    }

    /// R5 Part A: safe allied military relief dispatch (single supported ranged shot or a
    /// preflighted 2-unit relief / recent-join staging pair). Runs before an unfunded neutral
    /// `conquest_city()` muster or before `raid_enemy_resources`, overlapping the threatened
    /// allied front (without the 4-hex flank separation) and dispatching at most once per turn.
    pub(crate) fn allied_relief_dispatch(&mut self, army: &[&UnitView]) {
        if !self.normal_defense()
            || self.decisions.allied_pinning == 0
            || self.allied_aid_served.is_some()
        {
            return;
        }
        // Fast early exit before scanning city/unit ownership on ordinary turns with no shared war.
        let v = self.view();
        if v.diplomacy.legacy || v.diplomacy.relations.is_empty() {
            return;
        }
        let my_team = v.team;
        let has_shared_war = v.diplomacy.relations.iter().any(|r| {
            r.state == legatum_core::diplomacy::RelationState::Alliance
                && (r.a == my_team || r.b == my_team)
                && {
                    let ally = if r.a == my_team { r.b } else { r.a };
                    ally != my_team
                        && v.players.iter().any(|p| p.alive && p.team == ally)
                        && v.players.iter().any(|e| {
                            e.alive
                                && !e.id.is_barbarian()
                                && e.team != my_team
                                && e.team != ally
                                && v.teams_at_war(my_team, e.team)
                                && v.teams_at_war(ally, e.team)
                        })
                }
        });
        if !has_shared_war {
            return;
        }
        let available = self.aid_available_units(army, false);
        if available.is_empty() {
            return;
        }
        let Some(obj) = self.allied_aid_objective_for(&available) else {
            return;
        };

        // 1. Single-unit safe ranged attack from a supported position without requiring a second
        //    marcher, preserving existing ranged attack valuation.
        if self.try_single_allied_relief_shot(&available, obj.enemy, obj.anchor, Some(obj.ally)) {
            self.allied_aid_served = Some(obj.enemy);
            return;
        }

        let (is_relief, city_threatened) = match obj.kind {
            AlliedAidKind::Relief {
                city_threatened, ..
            } => (true, city_threatened),
            AlliedAidKind::RecentJoinStaging => (false, false),
        };
        let min_units = if available.len() < PIN_MIN_UNITS && is_relief {
            1
        } else {
            PIN_MIN_UNITS
        };
        let goals = self.gather_relief_goals(
            obj.enemy,
            obj.anchor,
            is_relief,
            city_threatened,
            &available,
            min_units,
        );
        if goals.is_empty() {
            return;
        }

        // If an own combat unit ALREADY acted near the relief front this turn (e.g., partner #1
        // arrived and fired/attacked in an earlier pass), allow a single remaining relief unit to
        // reinforce it safely instead of letting idle garrison passes march it back home.
        if available.len() < PIN_MIN_UNITS {
            if is_relief {
                let u = available[0];
                for goal in goals {
                    let partner_at_front = self.ctx.own_units.iter().any(|o| {
                        o.id != u.id
                            && o.military
                            && o.kind != UnitKind::Scout
                            && !data::is_aircraft(o.kind)
                            && self.has_acted(o.id)
                            && !self.retreats.contains(&o.id)
                            && o.pos.distance(goal) <= 4
                    });
                    if !partner_at_front
                        || u.pos.distance(goal) > RELIEF_MAX_DIST
                        || !self.ctx.reachable(u.pos, goal)
                    {
                        continue;
                    }
                    let empty = BTreeSet::new();
                    if let Some(step) =
                        self.pick_relief_step(u, goal, true, Some(obj.ally), &empty, &[])
                    {
                        if step == u.pos {
                            self.hold_or_upgrade(u);
                        } else {
                            self.go_to(u, step);
                        }
                        self.allied_aid_served = Some(obj.enemy);
                        return;
                    }
                }
            }
            return;
        }

        for goal in goals {
            let mut near: Vec<&UnitView> = available
                .iter()
                .copied()
                .filter(|u| {
                    u.pos.distance(goal) <= RELIEF_MAX_DIST && self.ctx.reachable(u.pos, goal)
                })
                .collect();
            if near.len() < PIN_MIN_UNITS {
                continue;
            }
            // Prefer units already closest to the objective on subsequent turns, then ranged/HP.
            near.sort_by_key(|u| {
                let tier = if u.ranged > 0 {
                    0
                } else if data::unit_class(u.kind) == Some(UnitClass::Mounted) {
                    1
                } else {
                    2
                };
                (u.pos.distance(goal), tier, Reverse(u.hp), u.id)
            });
            near.truncate(3);

            // Evaluate candidate pairs from the shortlisted 3 units, preferring ranged support
            // plus melee/cover and smaller remaining distance to the objective.
            type BestReliefPair = (
                i32,
                Reverse<UnitId>,
                Reverse<UnitId>,
                (UnitId, Hex),
                (UnitId, Hex),
            );
            let mut best_pair: Option<BestReliefPair> = None;
            for i in 0..near.len() {
                for j in (i + 1)..near.len() {
                    let u1 = near[i];
                    let u2 = near[j];
                    let Some((s1, s2)) =
                        self.preflight_relief_pair(u1, u2, goal, is_relief, Some(obj.ally))
                    else {
                        continue;
                    };
                    let has_ranged = u1.ranged > 0 || u2.ranged > 0;
                    let has_cover_or_melee = u1.ranged == 0 || u2.ranged == 0;
                    let mix_bonus = if has_ranged && has_cover_or_melee {
                        25
                    } else {
                        0
                    };
                    let rem_dist = s1.distance(goal) + s2.distance(goal);
                    let score = 200 + mix_bonus - rem_dist * 10 + (u1.hp + u2.hp) / 20;
                    let key = (score, Reverse(u1.id), Reverse(u2.id));
                    if best_pair
                        .as_ref()
                        .is_none_or(|(bs, bu1, bu2, _, _)| key > (*bs, *bu1, *bu2))
                    {
                        best_pair = Some((
                            score,
                            Reverse(u1.id),
                            Reverse(u2.id),
                            (u1.id, s1),
                            (u2.id, s2),
                        ));
                    }
                }
            }

            if let Some((_, _, _, (id1, s1), (id2, s2))) = best_pair {
                if let Some(&u1) = army.iter().find(|u| u.id == id1) {
                    if s1 == u1.pos {
                        self.hold_or_upgrade(u1);
                    } else {
                        self.go_to(u1, s1);
                    }
                }
                if let Some(&u2) = army.iter().find(|u| u.id == id2) {
                    if s2 == u2.pos {
                        self.hold_or_upgrade(u2);
                    } else {
                        self.go_to(u2, s2);
                    }
                }
                self.allied_aid_served = Some(obj.enemy);
                return;
            }
        }
    }

    /// Try a single-unit safe ranged attack against `enemy` near `anchor` from a supported
    /// position, preserving existing ranged attack valuation.
    fn try_single_allied_relief_shot(
        &mut self,
        available: &[&UnitView],
        enemy: TeamId,
        anchor: Hex,
        ally: Option<TeamId>,
    ) -> bool {
        let v = self.view();
        let committed = self.committed_fire();
        let mut shooters: Vec<&UnitView> = available
            .iter()
            .copied()
            .filter(|u| u.ranged > 0 && !self.is_allied_city(u.pos))
            .collect();
        shooters.sort_by_key(|u| (u.pos.distance(anchor), Reverse(u.ranged), u.id));

        for u in shooters {
            let Some(target) = self.best_shot(u, &committed) else {
                continue;
            };
            let target_belongs_to_enemy = self
                .ctx
                .enemy_units
                .iter()
                .any(|e| e.pos == target && v.team_of(e.owner) == enemy)
                || self
                    .ctx
                    .enemy_cities
                    .iter()
                    .any(|c| c.pos == target && v.team_of(c.owner) == enemy);
            if !target_belongs_to_enemy || target.distance(anchor) > 7 {
                continue;
            }
            if forecast_attack_mode_quiet(v, u.id, target, AttackMode::Ranged).is_none() {
                continue;
            }
            if self.decisions.ranged_survival_weight > 0 {
                let shot = self.ranged_action_value(u, target);
                if shot <= 0
                    || self.retreat_action_value(u) > shot
                    || self.rest_action_value(u) > shot
                {
                    continue;
                }
            }
            if !self.is_pin_step_safe_with_ally(u, u.pos, target, &[], ally) {
                continue;
            }
            self.mil_dest.insert(u.pos);
            self.unit_order(u.id, Order::RangedAttack { unit: u.id, target });
            return true;
        }
        false
    }

    /// Construct up to 2 unoccupied legal firing/cover approach hexes on the friendly approach
    /// toward `anchor` (overlapping the threatened allied front, never an allied city or occupied
    /// enemy city). When `city_threatened` is true and an enemy combatant `focus` is distinct from
    /// `anchor`, also considers friendly-side cover hexes in `ring(1..=2)` around `anchor`.
    fn gather_relief_goals(
        &self,
        enemy: TeamId,
        anchor: Hex,
        is_relief: bool,
        city_threatened: bool,
        available: &[&UnitView],
        min_units: usize,
    ) -> Vec<Hex> {
        let v = self.view();
        let focus = if is_relief {
            // Focus on the closest visible enemy combatant threatening `anchor`, else `anchor`.
            self.ctx
                .enemy_units
                .iter()
                .filter(|e| {
                    e.military
                        && e.kind != UnitKind::Scout
                        && v.team_of(e.owner) == enemy
                        && e.pos.distance(anchor) <= 7
                })
                .min_by_key(|e| (e.pos.distance(anchor), e.pos))
                .map_or(anchor, |e| e.pos)
        } else {
            anchor
        };

        let mut cand_hexes: Vec<(Hex, i32)> = Vec::new();
        let radii: &[i32] = if is_relief { &[2, 1, 3] } else { &[2, 3] };
        for &r in radii {
            for h in focus.ring(r) {
                cand_hexes.push((h, r));
            }
        }
        if is_relief && city_threatened && focus != anchor {
            for &r in &[1, 2] {
                for h in anchor.ring(r) {
                    cand_hexes.push((h, r));
                }
            }
        }
        let mut seen = BTreeSet::new();
        let mut scored: Vec<(i32, Hex)> = Vec::new();
        for (h, r) in cand_hexes {
            if !seen.insert(h) {
                continue;
            }
            let Some(idx) = v.index(h) else { continue };
            if self.ctx.move_costs[idx] == 0 || self.ctx.hostile_at[idx] || self.ctx.neutral_at[idx]
            {
                continue;
            }
            if self.is_allied_city(h) || v.cities.iter().any(|c| c.pos == h) {
                continue;
            }
            if self.ctx.friendly_military_at[idx] && !available.iter().any(|u| u.pos == h) {
                continue;
            }
            let mut dists: Vec<i32> = available
                .iter()
                .filter(|u| u.pos.distance(h) <= RELIEF_MAX_DIST && self.ctx.reachable(u.pos, h))
                .map(|u| u.pos.distance(h))
                .collect();
            if dists.len() < min_units {
                continue;
            }
            dists.sort_unstable();
            let second_dist = dists[min_units - 1];
            let cover_bonus = match v.tile(h).and_then(|t| t.terrain) {
                Some(Terrain::Hills | Terrain::Forest) => 20,
                _ => 0,
            };
            let standoff_bonus = if r == 2 { 15 } else { 0 };
            let exp_pen = self.exposure_at(h) / 2;
            let city_pen = if is_relief {
                0
            } else {
                self.city_exposure_grid
                    .get()
                    .and_then(|g| g.get(idx))
                    .map_or(0, |(d, _)| *d / 2)
            };
            let rank = cover_bonus + standoff_bonus - second_dist * 8 - exp_pen - city_pen;
            scored.push((rank, h));
        }
        scored.sort_by_key(|&(rank, h)| (Reverse(rank), h));
        scored.dedup_by_key(|(_, h)| *h);
        scored.truncate(2);
        scored.into_iter().map(|(_, h)| h).collect()
    }

    /// Preflight a two-unit relief or recent-join staging pair toward `goal`:
    /// - Distinct destinations, neither an allied city, neither blocked or reserved.
    /// - Real movement cost progress (`unit_step_cost_from` + `can_step`) or safe on-station relief.
    /// - Exposure and city fire each strictly below half HP, legal retreat, local parity or safe
    ///   ranged standoff.
    /// - Rechecked with BOTH actual endpoints before returning `Some((step1, step2))`.
    fn preflight_relief_pair(
        &self,
        u1: &UnitView,
        u2: &UnitView,
        goal: Hex,
        is_relief: bool,
        ally: Option<TeamId>,
    ) -> Option<(Hex, Hex)> {
        let mut local_reserved = BTreeSet::new();
        // Estimate `u2`'s prospective position near `goal` so `u1`'s individual parity check does
        // not reject a synchronized advance when `u2` is about to step beside `u1`; the exact
        // final check below re-validates BOTH units against their actual `(s1, s2)` endpoints.
        let est_u2 = u2
            .pos
            .within_iter(u2.max_moves.max(1))
            .filter(|&h| h == u2.pos || self.free_tile_for(u2, h))
            .min_by_key(|&h| (h.distance(goal), h))
            .unwrap_or(u2.pos);
        let prosp1 = [(u2.id, est_u2)];
        let s1 = self.pick_relief_step(u1, goal, is_relief, ally, &local_reserved, &prosp1)?;
        local_reserved.insert(s1);
        let prosp2 = [(u1.id, s1)];
        let s2 = self.pick_relief_step(u2, goal, is_relief, ally, &local_reserved, &prosp2)?;

        if s1 == s2 || self.is_allied_city(s1) || self.is_allied_city(s2) {
            return None;
        }
        // For recent-join staging (no visible fight), require strict forward movement from both.
        if !is_relief && (s1 == u1.pos || s2 == u2.pos) {
            return None;
        }
        if s1 != u1.pos && (!self.free_tile_for(u1, s1) || !self.reaches_this_turn(u1, s1)) {
            return None;
        }
        if s2 != u2.pos && (!self.free_tile_for(u2, s2) || !self.reaches_this_turn(u2, s2)) {
            return None;
        }
        let pair_steps = [(u1.id, s1), (u2.id, s2)];
        if !self.is_pin_step_safe_with_ally(u1, s1, goal, &pair_steps, ally)
            || !self.is_pin_step_safe_with_ally(u2, s2, goal, &pair_steps, ally)
        {
            return None;
        }
        Some((s1, s2))
    }

    /// Pick one safe step for `u` toward `goal`, consuming at most one memoized route query from
    /// the 6-query per-seat-turn budget.
    fn pick_relief_step(
        &self,
        u: &UnitView,
        goal: Hex,
        is_relief: bool,
        ally: Option<TeamId>,
        local_reserved: &BTreeSet<Hex>,
        prospective_partners: &[(UnitId, Hex)],
    ) -> Option<Hex> {
        let v = self.view();
        let cur_dist = u.pos.distance(goal);
        let step_ok = |h: Hex| -> bool {
            if local_reserved.contains(&h) || self.is_allied_city(h) {
                return false;
            }
            if h != u.pos && (!self.free_tile_for(u, h) || !self.reaches_this_turn(u, h)) {
                return false;
            }
            self.is_pin_step_safe_with_ally(u, h, goal, prospective_partners, ally)
        };

        // Already on-station at a safe relief cover/firing hex: allow hold only for live relief.
        if is_relief && cur_dist == 0 && step_ok(u.pos) {
            return Some(u.pos);
        }

        // Memoized path query under the 6-query per-seat-turn cap; fall back cleanly on exhaustion.
        let key = AlliedRouteKey {
            projected_enemy: None,
            unit: u.id,
            goal,
        };
        let path_res = self
            .allied_route_budget
            .borrow_mut()
            .query(key, || v.movement_path(v.me, u.kind, u.pos, goal));
        if let Ok(Some(path)) = path_res {
            let turn_moves = v.next_turn_moves(u, u.pos).max(u.max_moves).max(1);
            let mut moves = turn_moves;
            let mut prev = u.pos;
            let mut candidates: Vec<Hex> = Vec::new();
            for &h in &path {
                let Some(cost) = v
                    .unit_step_cost_from(u, prev, h)
                    .or_else(|| self.ctx.move_cost(h))
                else {
                    break;
                };
                if !can_step(moves, turn_moves, cost) {
                    break;
                }
                moves = (moves - cost).max(0);
                prev = h;
                candidates.push(h);
                if moves == 0 {
                    break;
                }
            }
            // Prefer the farthest legal safe step along this turn's leg (backing off if the
            // farthest tile is an allied city or reserved by our partner).
            for step in candidates.into_iter().rev() {
                if step != u.pos && step_ok(step) {
                    return Some(step);
                }
            }
        } else if path_res.is_err() {
            // Budget exhausted: fall back cleanly to baseline passes.
            return None;
        }

        // Fallback: safe reachable tile this turn that strictly reduces hex distance to `goal`.
        let max_r = v.next_turn_moves(u, u.pos).max(u.max_moves).max(1);
        let mut advances: Vec<Hex> = u
            .pos
            .within_iter(max_r)
            .filter(|&h| h != u.pos && h.distance(goal) < cur_dist && step_ok(h))
            .collect();
        advances.sort_by_key(|&h| (h.distance(goal), self.exposure_at(h), h));
        if let Some(step) = advances.into_iter().next() {
            return Some(step);
        }

        if is_relief && cur_dist <= 2 && step_ok(u.pos) {
            return Some(u.pos);
        }
        None
    }

    /// True if we already have an active `Campaign` plan or active city siege against `enemy_team`.
    /// Probe A caught self-siege interference (`-435 dCDmg`) when marginal pins pulled trailing
    /// units off our own siege of `enemy_team`.
    pub(crate) fn has_active_campaign_against(&self, enemy_team: TeamId) -> bool {
        let plan_campaign = matches!(
            self.campaigns.plan.active.as_ref().map(|p| &p.kind),
            Some(PlanKind::Campaign { against, .. }) if *against == enemy_team
        );
        let active_siege = self.campaigns.active.as_ref().is_some_and(|camp| {
            camp.target_owner
                .is_some_and(|o| self.view().team_of(o) == enemy_team)
                || self
                    .view()
                    .cities
                    .iter()
                    .any(|c| c.id == camp.target && self.view().team_of(c.owner) == enemy_team)
        });
        plan_campaign || active_siege
    }

    /// Sorted `(ally_team, enemy_team)` pairs where `ally_team` is a living direct ally at War
    /// with a living shared enemy `enemy_team` and we do NOT already have an active `Campaign`
    /// siege against `enemy_team`.
    fn allied_war_shared_enemies(&self) -> Vec<(TeamId, TeamId)> {
        let v = self.view();
        if v.diplomacy.legacy || v.diplomacy.relations.is_empty() {
            return Vec::new();
        }
        let my_team = v.team;
        let mut living_teams = BTreeSet::new();
        let mut ally_teams = BTreeSet::new();
        for p in &v.players {
            if !p.alive || p.id.is_barbarian() {
                continue;
            }
            let team = v.team_of(p.id);
            living_teams.insert(team);
            if team != my_team && v.allied(v.me, p.id) {
                ally_teams.insert(team);
            }
        }
        if ally_teams.is_empty() {
            return Vec::new();
        }
        let mut pairs = Vec::new();
        for &ally_team in &ally_teams {
            for &e_team in &living_teams {
                if e_team == my_team || e_team == ally_team || e_team == TeamId::BARBARIAN {
                    continue;
                }
                if v.teams_at_war(my_team, e_team)
                    && v.teams_at_war(ally_team, e_team)
                    && !self.has_active_campaign_against(e_team)
                {
                    pairs.push((ally_team, e_team));
                }
            }
        }
        pairs
    }

    /// Visible front hexes of `ally_team` currently threatened by `e_team` in our legal `PlayerView`
    /// (shared Alliance vision only).
    pub(crate) fn ally_visible_fronts(&self, ally_team: TeamId, e_team: TeamId) -> Vec<Hex> {
        let v = self.view();
        let e_combat: Vec<Hex> = self
            .ctx
            .enemy_units
            .iter()
            .filter(|e| e.military && e.kind != UnitKind::Scout && v.team_of(e.owner) == e_team)
            .map(|e| e.pos)
            .collect();
        if e_combat.is_empty() {
            return Vec::new();
        }
        let mut fronts = Vec::new();
        for c in &v.cities {
            if v.team_of(c.owner) != ally_team {
                continue;
            }
            let radius = if c.hp < c.max_hp { 7 } else { 5 };
            if e_combat.iter().any(|e| e.distance(c.pos) <= radius) {
                fronts.push(c.pos);
            }
        }
        for au in &v.units {
            if !au.military || au.kind == UnitKind::Scout || v.team_of(au.owner) != ally_team {
                continue;
            }
            if e_combat.iter().any(|e| e.distance(au.pos) <= 3) {
                fronts.push(au.pos);
            }
        }
        fronts
    }

    /// Own cities currently needing defense (`threat > local_defense` or damaged under threat),
    /// ignoring harmless lone-barbarian-only threat that cannot damage a healthy city.
    fn allied_pin_home_danger_cities(&self) -> Vec<Hex> {
        self.ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                let real_threat = (self.ctx.threat[i] - self.ctx.barbarian_threat[i]).max(0)
                    + self.ctx.raid_threat(c);
                real_threat > self.local_defense(c) || (c.hp < c.max_hp && real_threat > 0)
            })
            .map(|(_, c)| c.pos)
            .collect()
    }

    /// Common hard exclusions shared by both target generation and retreat hysteresis:
    /// never touch protected allocation units, occupation-locked units, active campaign roster,
    /// settler escorts, or last garrisons under attack.
    fn unit_locked_out_of_pinning(&self, u: &UnitView) -> bool {
        !u.military
            || u.kind == UnitKind::Scout
            || u.occupation_lock.is_some()
            || self.unit_protected_by_allocation(u.id)
            || self.last_garrison_under_attack(u)
            || self.retreats.contains(&u.id)
            || self
                .campaigns
                .settler_escorts
                .values()
                .any(|&id| id == u.id)
            || self
                .campaigns
                .active
                .as_ref()
                .is_some_and(|camp| camp.committed.contains(&u.id))
    }

    /// Visible hostile non-barbarian combat units within 3 hexes of `pos`.
    pub(crate) fn enemy_guards_near(&self, pos: Hex) -> usize {
        self.ctx
            .threat_units
            .iter()
            .filter(|e| {
                e.military
                    && e.kind != UnitKind::Scout
                    && !e.owner.is_barbarian()
                    && e.pos.distance(pos) <= 3
            })
            .count()
    }

    /// Own non-retreating combat units staying within 3 hexes of `pos`, counting `u` at `step`
    /// plus any squadmates whose planned `step` is within 3 hexes of `pos` (excluding own units
    /// already ordered to move farther than 3 hexes away).
    fn ours_near_with_squad(
        &self,
        pos: Hex,
        self_unit: UnitId,
        self_pos: Hex,
        squad_steps: &[(UnitId, Hex)],
    ) -> usize {
        let mut count = self
            .ctx
            .own_units
            .iter()
            .filter(|o| {
                o.military
                    && o.kind != UnitKind::Scout
                    && o.id != self_unit
                    && !self.retreats.contains(&o.id)
                    && !squad_steps.iter().any(|&(sid, _)| sid == o.id)
                    && o.pos.distance(pos) <= 3
                    && !self.orders.iter().any(|ord| {
                        matches!(
                            ord,
                            legatum_core::Order::MoveUnit { unit, to }
                                | legatum_core::Order::MoveUnitPath { unit, to, .. }
                                if *unit == o.id && to.distance(pos) > 3
                        )
                    })
            })
            .count();
        if self_pos.distance(pos) <= 3 {
            count += 1;
        }
        count += squad_steps
            .iter()
            .filter(|&&(sid, spos)| sid != self_unit && spos.distance(pos) <= 3)
            .count();
        count
    }

    /// True if any visible non-barbarian enemy melee unit can reach `pos` next turn.
    fn enemy_melee_threatens(&self, pos: Hex) -> bool {
        self.ctx.threat_units.iter().any(|e| {
            e.military
                && !e.owner.is_barbarian()
                && data::attacks_in_melee(e.kind)
                && e.pos.distance(pos) <= e.max_moves
                && self.ctx.enemy_reachable(e, pos)
        })
    }

    /// Part B retreat hysteresis: withdraw free flank units immediately when home defense calls,
    /// current exposure or city fire is unsafe, or superior enemy force arrives on that flank.
    fn allied_pin_retreat_hysteresis(
        &mut self,
        army: &[&UnitView],
        shared_enemies: &[(TeamId, TeamId)],
        home_danger_cities: &[Hex],
    ) {
        let v = self.view();
        let enemy_teams: BTreeSet<TeamId> = shared_enemies.iter().map(|&(_, e)| e).collect();
        for u in self.free(army) {
            if self.unit_locked_out_of_pinning(u)
                || self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
            {
                continue;
            }
            let on_enemy_flank = v
                .tile(u.pos)
                .and_then(|t| t.owner)
                .is_some_and(|o| enemy_teams.contains(&v.team_of(o)))
                || self.ctx.enemy_cities.iter().any(|c| {
                    enemy_teams.contains(&v.team_of(c.owner)) && c.pos.distance(u.pos) <= 3
                });
            if !on_enemy_flank {
                continue;
            }
            let home_call = home_danger_cities
                .iter()
                .filter(|h| h.distance(u.pos) <= DEFEND_RADIUS + 2)
                .min_by_key(|h| (h.distance(u.pos), **h))
                .copied();
            let exp = self.exposure_at(u.pos);
            let unsafe_exp = exp * 2 >= u.hp || self.max_city_damage_at(u, u.pos) * 2 >= u.hp;
            let enemy_near = self.enemy_guards_near(u.pos);
            let ours_near = self.ours_near_with_squad(u.pos, u.id, u.pos, &[]);
            let superior_arrived = exp > 0 && enemy_near > ours_near;
            if !unsafe_exp && !superior_arrived && home_call.is_none() {
                continue;
            }
            if exp > 0
                && let Some(safe) = self.safer_tile(u)
            {
                self.go_to(u, safe);
                self.retreats.insert(u.id);
                continue;
            }
            if let Some(home_pos) = home_call
                && self.ctx.reachable(u.pos, home_pos)
                && let Some(step) = self.safe_step_toward_home(u, home_pos)
            {
                self.go_to(u, step);
                self.retreats.insert(u.id);
            }
        }
    }

    fn safe_step_toward_home(&self, u: &UnitView, home_pos: Hex) -> Option<Hex> {
        let cur_dist = u.pos.distance(home_pos);
        let mut spots: Vec<Hex> = u
            .pos
            .within_iter(u.max_moves.max(1))
            .filter(|&h| {
                h != u.pos
                    && h.distance(home_pos) < cur_dist
                    && self.free_tile_for(u, h)
                    && self.exposure_at(h) * 2 < u.hp
                    && self.max_city_damage_at(u, h) * 2 < u.hp
            })
            .collect();
        spots.sort_by_key(|&h| (self.exposure_at(h), h.distance(home_pos), h));
        spots.into_iter().find(|&h| self.reaches_this_turn(u, h))
    }

    /// Part A + (optionally) Part B: choose up to one 2–3 unit second-front pin (or 1-unit
    /// unguarded mounted strategic/improvement raid) against `e_team`.
    fn allied_pin_for_enemy(
        &mut self,
        army: &[&UnitView],
        e_team: TeamId,
        ally_fronts: &[Hex],
        home_danger_cities: &[Hex],
        safety_enabled: bool,
    ) {
        let min_hp = self.march_min_hp();
        let eligible: Vec<&UnitView> = self
            .free(army)
            .into_iter()
            .filter(|u| {
                !self.unit_locked_out_of_pinning(u)
                    && u.hp >= min_hp
                    && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                    && !home_danger_cities
                        .iter()
                        .any(|h| h.distance(u.pos) <= DEFEND_RADIUS)
            })
            .collect();
        if eligible.is_empty() {
            return;
        }

        let candidates = self.gather_flank_candidates(e_team, ally_fronts, &eligible);
        if candidates.is_empty() {
            return;
        }

        // Best `(score, Reverse(target_hex), squad_moves)` across all flank candidates for `e_team`.
        type BestPin = (i32, Reverse<Hex>, Vec<(UnitId, Hex)>);
        let mut best: Option<BestPin> = None;

        for cand in candidates {
            let mut near_units: Vec<&UnitView> = eligible
                .iter()
                .copied()
                .filter(|u| {
                    let d = u.pos.distance(cand.hex);
                    d <= PIN_MAX_DIST && self.flank_reachable(u, cand)
                })
                .collect();
            if near_units.is_empty() {
                continue;
            }
            near_units.sort_by_key(|u| {
                let tier = if u.ranged > 0 {
                    0
                } else if data::unit_class(u.kind) == Some(UnitClass::Mounted) {
                    1
                } else {
                    2
                };
                (tier, u.pos.distance(cand.hex), Reverse(u.hp), u.id)
            });

            // Need at least 2 units for general/city pins; allow a lone mounted raider ONLY onto
            // an unguarded (`exposure == 0`) strategic/improved tile.
            let single_mounted_ok = cand.is_tile_raid
                && near_units.len() == 1
                && data::unit_class(near_units[0].kind) == Some(UnitClass::Mounted)
                && self.exposure_at(cand.hex) == 0
                && (!safety_enabled || self.enemy_guards_near(cand.hex) == 0);
            if near_units.len() < PIN_MIN_UNITS && !single_mounted_ok {
                continue;
            }

            let mut squad: Vec<(&UnitView, Hex)> = Vec::new();
            let mut squad_steps: Vec<(UnitId, Hex)> = Vec::new();
            let mut local_reserved = BTreeSet::new();

            // Pre-seed anticipated partner positions for the first unit's local-force parity check
            // so a 2-unit squad approaching 1 guard together is priced as a 2-unit force.
            for &u in &near_units {
                if squad.len() >= PIN_MAX_UNITS {
                    break;
                }
                let prospective_partners: Vec<(UnitId, Hex)> = near_units
                    .iter()
                    .take(PIN_MAX_UNITS)
                    .filter(|o| o.id != u.id)
                    .map(|o| {
                        let pos = squad_steps
                            .iter()
                            .find(|&&(sid, _)| sid == o.id)
                            .map_or(o.pos, |&(_, p)| p);
                        (o.id, pos)
                    })
                    .collect();
                if let Some(step) = self.pick_pin_step(
                    u,
                    cand,
                    safety_enabled,
                    &local_reserved,
                    &prospective_partners,
                ) {
                    local_reserved.insert(step);
                    squad.push((u, step));
                    squad_steps.push((u.id, step));
                }
            }

            // Re-validate final squad size after step-safety filtering!
            let valid_squad = if squad.len() >= PIN_MIN_UNITS {
                true
            } else if squad.len() == 1 {
                let (u, step) = squad[0];
                cand.is_tile_raid
                    && data::unit_class(u.kind) == Some(UnitClass::Mounted)
                    && self.exposure_at(cand.hex) == 0
                    && (!safety_enabled
                        || (self.exposure_at(step) == 0 && self.enemy_guards_near(cand.hex) == 0))
            } else {
                false
            };
            if !valid_squad {
                continue;
            }

            // When Part B is enabled, re-check local force safety against the ACTUAL committed
            // squad positions (not just prospective partners) so we never commit an under-strength
            // pin if a partner failed step safety.
            if safety_enabled
                && !squad
                    .iter()
                    .all(|&(u, step)| self.is_pin_step_safe(u, step, cand.hex, &squad_steps))
            {
                continue;
            }

            let min_dist = squad
                .iter()
                .map(|&(u, _)| u.pos.distance(cand.hex))
                .min()
                .unwrap_or(PIN_MAX_DIST);
            let mobile_or_ranged = squad
                .iter()
                .filter(|&&(u, _)| {
                    u.ranged > 0 || data::unit_class(u.kind) == Some(UnitClass::Mounted)
                })
                .count() as i32;
            let score =
                cand.base_score + (squad.len() as i32) * 20 - min_dist * 8 + mobile_or_ranged * 10;
            let key = (score, Reverse(cand.hex));
            if best
                .as_ref()
                .is_none_or(|(best_score, best_hex, _)| key > (*best_score, *best_hex))
            {
                best = Some((score, Reverse(cand.hex), squad_steps));
            }
        }

        let Some((_, _, moves)) = best else {
            return;
        };
        for (uid, step) in moves {
            if let Some(&u) = army.iter().find(|u| u.id == uid) {
                if step == u.pos {
                    self.hold_or_upgrade(u);
                } else {
                    self.go_to(u, step);
                }
            }
        }
    }

    fn gather_flank_candidates(
        &self,
        e_team: TeamId,
        ally_fronts: &[Hex],
        eligible: &[&UnitView],
    ) -> Vec<FlankCandidate> {
        let v = self.view();
        let mut out: Vec<(i32, FlankCandidate)> = Vec::new();

        // 1. Strategic deposits and unpillaged improvements owned by `e_team` on a distinct flank.
        for (i, t) in v.tiles.iter().enumerate() {
            if !t.explored || self.ctx.move_costs[i] == 0 {
                continue;
            }
            let Some(owner) = t.owner else { continue };
            if v.team_of(owner) != e_team {
                continue;
            }
            let strategic = t
                .resource
                .is_some_and(legatum_core::resources::is_strategic);
            let pillageable = t.improvement.is_some_and(|imp| !imp.pillaged);
            if !strategic && !pillageable {
                continue;
            }
            let hex = self.ctx.hex_at(i);
            if self.ctx.hostile_at[i] || self.ctx.neutral_at[i] {
                continue;
            }
            if v.cities.iter().any(|c| c.pos == hex) {
                continue;
            }
            // Allow an already-standing friendly unit on a strategic deposit, otherwise skip
            // tiles already held by another friendly military unit.
            if self.ctx.friendly_military_at[i]
                && !(strategic && eligible.iter().any(|u| u.pos == hex))
            {
                continue;
            }
            if ally_fronts
                .iter()
                .any(|f| hex.distance(*f) < DISTINCT_APPROACH_MIN_DIST)
            {
                continue;
            }
            let Some(min_d) = eligible
                .iter()
                .map(|u| u.pos.distance(hex))
                .filter(|&d| d <= PIN_MAX_DIST)
                .min()
            else {
                continue;
            };
            let base_score = match (strategic, pillageable) {
                (true, true) => 140,
                (true, false) => 115,
                (false, true) => 85,
                (false, false) => 0,
            };
            out.push((
                base_score - min_d * 8,
                FlankCandidate {
                    hex,
                    base_score,
                    is_tile_raid: true,
                },
            ));
        }

        // 2. Lightly guarded exposed flank cities of `e_team` on a distinct approach.
        for c in &self.ctx.enemy_cities {
            if v.team_of(c.owner) != e_team {
                continue;
            }
            if !c.visible && !v.tile(c.pos).is_some_and(|t| t.explored) {
                continue;
            }
            if ally_fronts
                .iter()
                .any(|f| c.pos.distance(*f) < DISTINCT_APPROACH_MIN_DIST)
            {
                continue;
            }
            let guards = self
                .ctx
                .enemy_units
                .iter()
                .filter(|e| {
                    e.military
                        && e.kind != UnitKind::Scout
                        && v.team_of(e.owner) == e_team
                        && e.pos.distance(c.pos) <= 2
                })
                .count() as i32;
            if guards > 2 {
                continue;
            }
            let Some(min_d) = eligible
                .iter()
                .map(|u| u.pos.distance(c.pos))
                .filter(|&d| (1..=PIN_MAX_DIST).contains(&d))
                .min()
            else {
                continue;
            };
            let base_score = (if legatum_core::city_fires(c) { 80 } else { 110 })
                + if c.hp < c.max_hp { 15 } else { 0 }
                - guards * 15;
            out.push((
                base_score - min_d * 8,
                FlankCandidate {
                    hex: c.pos,
                    base_score,
                    is_tile_raid: false,
                },
            ));
        }

        out.sort_by_key(|&(rank, cand)| (Reverse(rank), cand.hex));
        out.truncate(MAX_CANDIDATES_PER_ENEMY);
        out.into_iter().map(|(_, cand)| cand).collect()
    }

    fn flank_reachable(&self, u: &UnitView, cand: FlankCandidate) -> bool {
        if cand.is_tile_raid {
            self.ctx.reachable(u.pos, cand.hex)
        } else {
            self.ctx.reachable(u.pos, cand.hex)
                || cand
                    .hex
                    .ring(1)
                    .into_iter()
                    .any(|n| self.ctx.reachable(u.pos, n))
        }
    }

    /// Pick the exact this-turn arrival tile `step` for `u` advancing toward (or screening on)
    /// `cand`, pricing `step` directly under Part B when `safety_enabled` is true.
    fn pick_pin_step(
        &self,
        u: &UnitView,
        cand: FlankCandidate,
        safety_enabled: bool,
        local_reserved: &BTreeSet<Hex>,
        squad_steps: &[(UnitId, Hex)],
    ) -> Option<Hex> {
        let v = self.view();
        let cur_dist = u.pos.distance(cand.hex);
        let step_ok = |h: Hex| -> bool {
            if local_reserved.contains(&h) {
                return false;
            }
            if !cand.is_tile_raid && h == cand.hex {
                return false;
            }
            if h != u.pos && (!self.free_tile_for(u, h) || !self.reaches_this_turn(u, h)) {
                return false;
            }
            if safety_enabled {
                self.is_pin_step_safe(u, h, cand.hex, squad_steps)
            } else {
                // Part A only (no Part B): basic non-suicide check like `raid_enemy_resources`.
                self.exposure_at(h) < u.hp
            }
        };

        // Already standing on a strategic tile target: hold to keep supply cut.
        if cand.is_tile_raid && cur_dist == 0 {
            return step_ok(u.pos).then_some(u.pos);
        }

        // First try the actual path's this-turn endpoint toward `cand.hex`.
        if let Some(path) = v.movement_path(v.me, u.kind, u.pos, cand.hex) {
            let mut moves = u.max_moves;
            let mut endpoint: Option<Hex> = None;
            for &h in &path {
                if !cand.is_tile_raid && h == cand.hex {
                    break;
                }
                let Some(cost) = self.ctx.move_cost(h) else {
                    break;
                };
                if !can_step(moves, u.max_moves, cost) {
                    break;
                }
                moves = (moves - cost).max(0);
                endpoint = Some(h);
                if moves == 0 {
                    break;
                }
            }
            if let Some(step) = endpoint
                && step != u.pos
                && step_ok(step)
            {
                return Some(step);
            }
        }

        // Fallback: scan tiles reachable this turn that move closer to `cand.hex` safely.
        let mut advances: Vec<Hex> = u
            .pos
            .within_iter(u.max_moves.max(1))
            .filter(|&h| h != u.pos && h.distance(cand.hex) < cur_dist && step_ok(h))
            .collect();
        advances.sort_by_key(|&h| (h.distance(cand.hex), self.exposure_at(h), h));
        if let Some(step) = advances.into_iter().next() {
            return Some(step);
        }

        // If already on-station at safe standoff range (2–3 hexes from a flank city) and no safer
        // closer step exists, hold in place so late idle-garrison passes don't yank us home.
        if !cand.is_tile_raid && (2..=3).contains(&cur_dist) && step_ok(u.pos) {
            return Some(u.pos);
        }

        None
    }

    /// Part B safety predicate on the actual next reachable tile `step`:
    /// - `exposure_at(step) * 2 < u.hp` and `max_city_damage_at(u, step) * 2 < u.hp`
    /// - legal retreat step from `step` whenever `exposure_at(step) > 0`
    /// - local force parity (`ours_near >= enemy_guards_near`) OR safe ranged standoff tile.
    pub(crate) fn is_pin_step_safe(
        &self,
        u: &UnitView,
        step: Hex,
        target_hex: Hex,
        squad_steps: &[(UnitId, Hex)],
    ) -> bool {
        self.is_pin_step_safe_with_ally(u, step, target_hex, squad_steps, None)
    }

    fn is_pin_step_safe_with_ally(
        &self,
        u: &UnitView,
        step: Hex,
        target_hex: Hex,
        squad_steps: &[(UnitId, Hex)],
        ally: Option<TeamId>,
    ) -> bool {
        let exp = self.exposure_at(step);
        if exp * 2 >= u.hp {
            return false;
        }
        if self.max_city_damage_at(u, step) * 2 >= u.hp {
            return false;
        }
        let v = self.view();
        if exp > 0 {
            let has_retreat = step.ring(1).into_iter().any(|r| {
                r != target_hex
                    && v.index(r).is_some_and(|ri| {
                        self.ctx.move_costs[ri] != 0
                            && !self.ctx.hostile_at[ri]
                            && !self.ctx.neutral_at[ri]
                            && self.exposure_at_index(ri) < exp
                    })
            });
            if !has_retreat {
                return false;
            }
        }
        let enemy_near = self.enemy_guards_near(step);
        if enemy_near > 0 {
            let mut ours_near = self.ours_near_with_squad(step, u.id, step, squad_steps);
            if let Some(ally_team) = ally {
                // On direct relief overlapping the threatened allied front, count visible allied
                // combat units fighting within 3 hexes of `step` toward local force parity.
                ours_near += v
                    .units
                    .iter()
                    .filter(|au| {
                        au.military
                            && au.kind != UnitKind::Scout
                            && !data::is_aircraft(au.kind)
                            && v.team_of(au.owner) == ally_team
                            && au.pos.distance(step) <= 3
                    })
                    .count();
            }
            let safe_ranged_standoff = u.ranged > 0 && !self.enemy_melee_threatens(step);
            if ours_near < enemy_near && !safe_ranged_standoff {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::Brain;
    use crate::campaign::Campaign;
    use crate::fixture::{ViewBuilder, off};
    use crate::plan::{Plan, PlanKind};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::view::TileImprovement;
    use legatum_core::{
        AiDifficulty, CityId, Faction, Hex, ImprovementKind, Order, PlayerId, Resource, TeamId,
        UnitId, UnitKind,
    };

    const B_ME: PlayerId = PlayerId(0);
    const A_ALLY: PlayerId = PlayerId(1);
    const E_ENEMY: PlayerId = PlayerId(2);

    /// Build a 3-team diplomatic view:
    /// - P0 (B, team 0) allied with P1 (A, team 1)
    /// - Both team 0 and team 1 at War with P2 (E, team 2)
    /// - Ally A's city at `off(2, 2)` visibly threatened by E's Spearman at `off(4, 2)`
    /// - E's exposed flank city at `off(12, 8)` (distinct approach >= 4 hexes from A's front)
    fn allied_flank_view() -> ViewBuilder {
        let mut vb = ViewBuilder::new(20, 14);
        vb.view.diplomacy.legacy = false;
        vb.view.ai_alliances = true;
        // Put P1 on its own team (TeamId(1)) so it is a direct ally, not a same-team teammate.
        vb.view.players[1].team = TeamId(1);
        vb.view.diplomacy.relations = vec![
            Relation {
                a: TeamId(0),
                b: TeamId(1),
                state: RelationState::Alliance,
                effective_turn: 10,
                guarantee_until: 20,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 15,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            },
            Relation {
                a: TeamId(1),
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 15,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            },
        ];
        vb.city(1, B_ME, off(8, 12), 4)
            .city(2, A_ALLY, off(2, 2), 4)
            .unit(100, E_ENEMY, UnitKind::Spearman, off(4, 2))
            .city(3, E_ENEMY, off(12, 8), 3)
    }

    fn moved_to(orders: &[Order], uid: UnitId) -> Option<Hex> {
        orders.iter().find_map(|o| match *o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } if unit == uid => {
                Some(to)
            }
            _ => None,
        })
    }

    #[test]
    fn eligible_two_unit_allied_pin_moves_without_war_decl_or_operation_slot() {
        let view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();
        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);

        let m10 = moved_to(&p.orders, UnitId(10)).expect("archer should advance onto flank");
        let m11 = moved_to(&p.orders, UnitId(11)).expect("horseman should advance onto flank");
        let target = off(12, 8);
        assert!(m10.distance(target) < off(10, 11).distance(target));
        assert!(m11.distance(target) < off(11, 11).distance(target));
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. })),
            "must never declare a new war"
        );
        assert!(
            p.campaigns.operation.is_none(),
            "must never claim the exclusive operation slot"
        );
    }

    #[test]
    fn very_easy_easy_and_gene_off_do_nothing() {
        let view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();
        for (diff, gene) in [
            (AiDifficulty::VeryEasy, 3),
            (AiDifficulty::Easy, 3),
            (AiDifficulty::Normal, 0),
        ] {
            let mut p = crate::fixture::planner(&view, 7);
            p.difficulty = diff;
            p.decisions.allied_pinning = gene;
            let army = p.ctx.own_units.clone();
            p.allied_second_front_pin(&army);
            assert!(
                p.orders.is_empty(),
                "expected no orders for ({diff:?}, gene={gene}): {:?}",
                p.orders
            );
        }
    }

    #[test]
    fn single_unit_city_pin_rejected_but_unguarded_mounted_strategic_raid_allowed() {
        // 1 unit vs flank city -> rejected (Probe A proved 2–3 units needed for city pins).
        let view_city = allied_flank_view()
            .unit(10, B_ME, UnitKind::Horseman, off(10, 11))
            .build();
        let mut p = crate::fixture::planner(&view_city, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            p.orders.is_empty(),
            "lone unit must not start a city pin: {:?}",
            p.orders
        );

        // 1 mounted raider onto an unguarded (exposure == 0) enemy Iron tile -> allowed.
        let mut view_tile = allied_flank_view()
            .unit(10, B_ME, UnitKind::Horseman, off(10, 11))
            .build();
        let iron = off(11, 9);
        let idx = view_tile.index(iron).unwrap();
        view_tile.tiles[idx].owner = Some(E_ENEMY);
        view_tile.tiles[idx].resource = Some(Resource::Iron);
        view_tile.tiles[idx].improvement = Some(TileImprovement {
            fertilizer_food: 0,
            kind: ImprovementKind::Mine,
            upgraded: false,
            railways: false,
            pillaged: false,
        });
        let mut p2 = crate::fixture::planner(&view_tile, 7);
        p2.difficulty = AiDifficulty::Normal;
        p2.decisions.allied_pinning = 3;
        let army2 = p2.ctx.own_units.clone();
        p2.allied_second_front_pin(&army2);
        let step = moved_to(&p2.orders, UnitId(10))
            .expect("lone mounted raider should hit unguarded enemy Iron");
        assert!(step.distance(iron) < off(10, 11).distance(iron));
    }

    #[test]
    fn active_campaign_guard_prevents_cannibalizing_own_siege_against_same_enemy() {
        let view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();

        // Guard 1: routed PlanKind::Campaign against E (TeamId(2)).
        let mut p1 = crate::fixture::planner(&view, 7);
        p1.difficulty = AiDifficulty::Normal;
        p1.decisions.allied_pinning = 3;
        p1.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Campaign {
                against: TeamId(2),
                target: CityId(3),
            },
            start_turn: 18,
            review_turn: 18,
            reserve: 0,
            value: 500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        let army1 = p1.ctx.own_units.clone();
        p1.allied_second_front_pin(&army1);
        assert!(
            p1.orders.is_empty(),
            "active PlanKind::Campaign vs E must block marginal pin: {:?}",
            p1.orders
        );

        // Guard 2: active Campaign siege struct targeting E's city.
        let mut p2 = crate::fixture::planner(&view, 7);
        p2.difficulty = AiDifficulty::Normal;
        p2.decisions.allied_pinning = 3;
        p2.campaigns.active = Some(Campaign {
            target: CityId(3),
            start_turn: 18,
            committed: vec![UnitId(99)],
            deadline: None,
            expected_value: 300,
            target_was_unwalled: true,
            target_owner: Some(E_ENEMY),
        });
        let army2 = p2.ctx.own_units.clone();
        p2.allied_second_front_pin(&army2);
        assert!(
            p2.orders.is_empty(),
            "active Campaign struct vs E must block marginal pin: {:?}",
            p2.orders
        );
    }

    #[test]
    fn respects_protected_units_occupation_lock_escorts_and_home_garrisons() {
        let mut view = allied_flank_view()
            // Unit 10 is in our home city with an enemy within 5 hexes -> watched home garrison.
            .unit(10, B_ME, UnitKind::Archer, off(8, 12))
            .unit(101, E_ENEMY, UnitKind::Spearman, off(5, 12))
            // Unit 11 is occupation-locked.
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            // Unit 12 is protected by allocation.
            .unit(12, B_ME, UnitKind::Archer, off(10, 11))
            // Unit 13 is a settler escort.
            .unit(13, B_ME, UnitKind::Spearman, off(12, 11))
            .build();
        view.units
            .iter_mut()
            .find(|u| u.id == UnitId(11))
            .unwrap()
            .occupation_lock = Some(E_ENEMY);

        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        p.allocation.protected_units.insert(UnitId(12));
        p.campaigns.settler_escorts.insert(UnitId(200), UnitId(13));
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            p.orders.is_empty(),
            "none of the protected/garrison/locked/escort units may be pulled: {:?}",
            p.orders
        );
    }

    #[test]
    fn safety_guard_refuses_lethal_city_fire_and_withdraws_on_superior_enemy_arrival() {
        // Setup 1: walled enemy flank city + adjacent enemy defender -> stepping closer is unsafe
        // under Part B (`exposure * 2 >= hp` or city fire / outnumbered).
        let mut view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(12, 11))
            .unit(11, B_ME, UnitKind::Archer, off(13, 11))
            .unit(102, E_ENEMY, UnitKind::Pikeman, off(12, 9))
            .unit(103, E_ENEMY, UnitKind::Pikeman, off(13, 9))
            .build();
        // Give E's city at (12, 8) Walls so it fires at range 2.
        view.cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .walls = true;
        // Lower unit HP to 65 so stepping into city + Swordsman exposure clearly violates 2x margin.
        for u in &mut view.units {
            if u.owner == B_ME {
                u.hp = 65;
            }
        }
        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        // Both units at dist 3 are exposed to the two Pikemen at dist 2 (exp * 2 >= 65), so
        // Part B's retreat hysteresis pulls them to strictly lower exposure (and marks retreats)
        // instead of advancing into the walled city kill zone.
        for uid in [UnitId(10), UnitId(11)] {
            let start = view.units.iter().find(|u| u.id == uid).unwrap().pos;
            let to = moved_to(&p.orders, uid).expect("exposed flank unit should retreat");
            assert!(
                p.exposure_at(to) < p.exposure_at(start),
                "unit {uid:?} must retreat to lower exposure: {start:?} ({}) -> {to:?} ({})",
                p.exposure_at(start),
                p.exposure_at(to)
            );
            assert!(to.distance(off(12, 8)) >= start.distance(off(12, 8)));
            assert!(p.retreats.contains(&uid));
        }

        // Setup 2: flank unit already in E territory when 2 E combat units arrive nearby
        // -> Part B withdraws it immediately (`retreats.contains`) even in safety-only mode `2`.
        let mut retreat_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Horseman, off(12, 10))
            .unit(102, E_ENEMY, UnitKind::Spearman, off(12, 9))
            .unit(103, E_ENEMY, UnitKind::Spearman, off(11, 9))
            .build();
        let idx = retreat_view.index(off(12, 10)).unwrap();
        retreat_view.tiles[idx].owner = Some(E_ENEMY);
        let mut p_ret = crate::fixture::planner(&retreat_view, 7);
        p_ret.difficulty = AiDifficulty::Normal;
        p_ret.decisions.allied_pinning = 2; // Part B safety/retreat guard only
        let army_ret = p_ret.ctx.own_units.clone();
        p_ret.allied_second_front_pin(&army_ret);
        let retreat_to = moved_to(&p_ret.orders, UnitId(10))
            .expect("flank unit facing superior arriving enemies must retreat");
        assert!(
            p_ret.exposure_at(retreat_to) < p_ret.exposure_at(off(12, 10)),
            "retreat tile must reduce exposure"
        );
        assert!(p_ret.retreats.contains(&UnitId(10)));
    }

    #[test]
    fn determinism_and_save_reload_parity() {
        let view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();
        let mut b1 = crate::ScriptedBrain::with_difficulty(
            Faction::Switzerland,
            42,
            B_ME,
            AiDifficulty::Normal,
        );
        b1.decisions.allied_pinning = 3;
        let orders1 = b1.orders(&view);

        let saved = serde_json::to_value(b1.opponent_memory().unwrap()).unwrap();
        let mut b2 = crate::ScriptedBrain::with_difficulty(
            Faction::Switzerland,
            42,
            B_ME,
            AiDifficulty::Normal,
        );
        b2.decisions.allied_pinning = 3;
        b2.restore_opponent_memory(serde_json::from_value(saved).unwrap());
        let orders2 = b2.orders(&view);

        assert_eq!(orders1, orders2, "save/reload must be bit-identical");
    }

    #[test]
    fn rejects_flank_target_too_close_to_ally_front_and_separates_part_a_vs_coupled() {
        // E's city placed only 2 hexes from A's threatened front (off(2,2)) -> NOT a distinct
        // second front (< 4 hexes), so no pin should launch.
        let mut vb = ViewBuilder::new(20, 14);
        vb.view.diplomacy.legacy = false;
        vb.view.ai_alliances = true;
        vb.view.players[1].team = TeamId(1);
        vb.view.diplomacy.relations = vec![
            Relation {
                a: TeamId(0),
                b: TeamId(1),
                state: RelationState::Alliance,
                effective_turn: 10,
                guarantee_until: 20,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: TeamId(0),
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 15,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            },
            Relation {
                a: TeamId(1),
                b: TeamId(2),
                state: RelationState::War,
                effective_turn: 15,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: Some(1),
                declarers: vec![TeamId(2)],
            },
        ];
        let close_view = vb
            .city(1, B_ME, off(2, 10), 4)
            .city(2, A_ALLY, off(2, 2), 4)
            .unit(100, E_ENEMY, UnitKind::Spearman, off(3, 2))
            .city(3, E_ENEMY, off(4, 2), 3) // dist 2 from ally front at (2, 2)
            .unit(10, B_ME, UnitKind::Archer, off(4, 6))
            .unit(11, B_ME, UnitKind::Horseman, off(5, 6))
            .build();
        let mut p_close = crate::fixture::planner(&close_view, 7);
        p_close.difficulty = AiDifficulty::Normal;
        p_close.decisions.allied_pinning = 3;
        let army_close = p_close.ctx.own_units.clone();
        p_close.allied_second_front_pin(&army_close);
        assert!(
            p_close.orders.is_empty(),
            "target within <4 hexes of ally front must be rejected: {:?}",
            p_close.orders
        );

        // Part A only (`1`) vs Part A+B (`3`): a unit with 65 HP approaching a walled city
        // (exposure ~35..45, so exposure < hp but exposure * 2 >= hp) is blocked by Part B (`3`)
        // from stepping into city fire, whereas Part A alone (`1`) steps into range.
        let mut risk_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(12, 11))
            .unit(11, B_ME, UnitKind::Archer, off(13, 11))
            .unit(102, E_ENEMY, UnitKind::Pikeman, off(12, 9))
            .build();
        risk_view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .walls = true;
        for u in &mut risk_view.units {
            if u.owner == B_ME {
                u.hp = 65;
            }
        }
        let mut p_gen_only = crate::fixture::planner(&risk_view, 7);
        p_gen_only.difficulty = AiDifficulty::Normal;
        p_gen_only.decisions.allied_pinning = 1;
        let army_g = p_gen_only.ctx.own_units.clone();
        p_gen_only.allied_second_front_pin(&army_g);

        let mut p_coupled = crate::fixture::planner(&risk_view, 7);
        p_coupled.difficulty = AiDifficulty::Normal;
        p_coupled.decisions.allied_pinning = 3;
        let army_c = p_coupled.ctx.own_units.clone();
        p_coupled.allied_second_front_pin(&army_c);

        // Under coupled mode `3`, neither unit may step closer into the walled city + Pikeman
        // exposure (whereas Part A alone `1` DOES advance at least one unit closer).
        assert!(
            moved_to(&p_coupled.orders, UnitId(10)).is_none()
                && moved_to(&p_coupled.orders, UnitId(11)).is_none(),
            "coupled mode 3 must block stepping into walled city + Pikeman exposure: {:?}",
            p_coupled.orders
        );
        assert!(
            moved_to(&p_gen_only.orders, UnitId(10)).is_some()
                && moved_to(&p_gen_only.orders, UnitId(11)).is_some(),
            "Part A alone (1) should advance both units when Part B is off: {:?}",
            p_gen_only.orders
        );
    }

    #[test]
    fn guard_home_city_garrisons_never_pulled_in_full_plan_military() {
        // Reproduction of home-city garrison emptying: two own cities (capital + second city),
        // each held by a lone Spearman, with NO enemies near home. `plan_military` runs
        // `allied_second_front_pin` before `garrison_cities`, so neither Spearman may leave.
        let view = allied_flank_view()
            .city(4, B_ME, off(11, 12), 3)
            .unit(10, B_ME, UnitKind::Spearman, off(8, 12))
            .unit(11, B_ME, UnitKind::Spearman, off(11, 12))
            .build();
        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        p.plan_military();
        assert!(
            moved_to(&p.orders, UnitId(10)).is_none(),
            "sole garrison in first home city must not march out: {:?}",
            p.orders
        );
        assert!(
            moved_to(&p.orders, UnitId(11)).is_none(),
            "sole garrison in second home city must not march out: {:?}",
            p.orders
        );

        // Matched positive control: the exact same two Spearmen standing one hex outside our
        // cities DO advance onto E's exposed flank.
        let ctrl_view = allied_flank_view()
            .city(4, B_ME, off(11, 12), 3)
            .unit(10, B_ME, UnitKind::Spearman, off(9, 11))
            .unit(11, B_ME, UnitKind::Spearman, off(11, 11))
            .build();
        let mut p_ctrl = crate::fixture::planner(&ctrl_view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        assert!(
            moved_to(&p_ctrl.orders, UnitId(10)).is_some()
                && moved_to(&p_ctrl.orders, UnitId(11)).is_some(),
            "control field Spearmen should advance onto flank: {:?}",
            p_ctrl.orders
        );
    }

    #[test]
    fn guard_campaign_committed_roster_excluded() {
        // Active campaign against a *different* enemy (TeamId(3), city 99), so the same-enemy
        // active-campaign guard does NOT fire; only `camp.committed` protects unit 10.
        let view = allied_flank_view()
            .city(99, PlayerId(3), off(18, 2), 3)
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();

        // Positive control: campaign against TeamId(3) with empty `committed` -> both move.
        let mut p_ctrl = crate::fixture::planner(&view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        p_ctrl.campaigns.active = Some(Campaign {
            target: CityId(99),
            start_turn: 18,
            committed: Vec::new(),
            deadline: None,
            expected_value: 200,
            target_was_unwalled: true,
            target_owner: Some(PlayerId(3)),
        });
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        assert!(
            moved_to(&p_ctrl.orders, UnitId(10)).is_some()
                && moved_to(&p_ctrl.orders, UnitId(11)).is_some(),
            "control with uncommitted units must advance: {:?}",
            p_ctrl.orders
        );

        // Guarded case: unit 10 is in `camp.committed` -> leaves only 1 unit, blocking city pin.
        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        p.campaigns.active = Some(Campaign {
            target: CityId(99),
            start_turn: 18,
            committed: vec![UnitId(10)],
            deadline: None,
            expected_value: 200,
            target_was_unwalled: true,
            target_owner: Some(PlayerId(3)),
        });
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            p.orders.is_empty(),
            "committed campaign roster unit must not be pulled into allied pin: {:?}",
            p.orders
        );
    }

    #[test]
    fn guard_home_danger_radius_blocks_nearby_units() {
        // Positive control: no enemy threatening home city at off(8, 12) -> both units pin.
        let ctrl_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 11))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 11))
            .build();
        let mut p_ctrl = crate::fixture::planner(&ctrl_view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        assert!(
            moved_to(&p_ctrl.orders, UnitId(10)).is_some()
                && moved_to(&p_ctrl.orders, UnitId(11)).is_some(),
            "control without home danger must advance: {:?}",
            p_ctrl.orders
        );

        // Guarded case: 2 enemy Pikemen threaten our empty home city off(8, 12) (`threat > local_defense`),
        // while our 2 units at off(10, 12) and off(11, 12) are within DEFEND_RADIUS (6) of home
        // (and dist 4 from E's city off(12, 8), so Part B flank-retreat does not trigger, isolating
        // Part A's `home_danger_cities` exclusion!).
        let ctrl_view2 = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 12))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 12))
            .build();
        let mut p_ctrl2 = crate::fixture::planner(&ctrl_view2, 7);
        p_ctrl2.difficulty = AiDifficulty::Normal;
        p_ctrl2.decisions.allied_pinning = 3;
        let army_ctrl2 = p_ctrl2.ctx.own_units.clone();
        p_ctrl2.allied_second_front_pin(&army_ctrl2);
        assert!(
            moved_to(&p_ctrl2.orders, UnitId(10)).is_some()
                && moved_to(&p_ctrl2.orders, UnitId(11)).is_some(),
            "control units at dist 4 without home danger must advance: {:?}",
            p_ctrl2.orders
        );

        let danger_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(10, 12))
            .unit(11, B_ME, UnitKind::Horseman, off(11, 12))
            .unit(102, E_ENEMY, UnitKind::Pikeman, off(7, 12))
            .unit(103, E_ENEMY, UnitKind::Pikeman, off(8, 11))
            .build();
        let mut p = crate::fixture::planner(&danger_view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        assert!(
            p.ctx.threat[0] > p.local_defense(p.ctx.own_cities[0]),
            "setup must put home city in danger"
        );
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            p.orders.is_empty(),
            "units within DEFEND_RADIUS of threatened home city must stay free for home defense: {:?}",
            p.orders
        );
    }

    #[test]
    fn guard_part_b_exposure_twice_hp_blocks_unsafe_step() {
        // Unwalled flank city at off(12, 8) (`max_city_damage_at == 0`) with 1 Musketman inside
        // (so `enemy_guards_near == 1 <= ours_near == 2` passes force parity, and dist-3 south
        // neighbors have `exposure == 0` so retreat-step passes). Only `exposure * 2 < u.hp`
        // separates the positive control (hp=100) from the guarded case (hp = exp * 2).
        let base_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Spearman, off(12, 11))
            .unit(11, B_ME, UnitKind::Spearman, off(13, 11))
            .unit(102, E_ENEMY, UnitKind::Musketman, off(12, 8))
            .build();
        let probe = crate::fixture::planner(&base_view, 7);
        let step = off(12, 10);
        let exp = probe.exposure_at(step);
        assert!(
            exp >= 30 && exp * 2 < 100,
            "expected Musketman exposure in [30, 50), got {exp}"
        );
        assert_eq!(probe.max_city_damage_at(probe.ctx.own_units[0], step), 0);
        assert_eq!(probe.exposure_at(off(12, 11)), 0);

        // Positive control: hp = 100 -> `exp * 2 < 100` -> both Spearmen step to distance 2.
        let mut p_ctrl = crate::fixture::planner(&base_view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        let c10 = moved_to(&p_ctrl.orders, UnitId(10))
            .expect("control unit 10 must advance when exp * 2 < hp");
        let c11 = moved_to(&p_ctrl.orders, UnitId(11))
            .expect("control unit 11 must advance when exp * 2 < hp");
        assert_eq!(c10.distance(off(12, 8)), 2);
        assert_eq!(c11.distance(off(12, 8)), 2);

        // Guarded case: set hp = exp * 2 (>= MARCH_MIN_HP 60, and exp < hp) -> `exp * 2 >= hp`
        // blocks stepping into dist 2 (units hold safely at dist 3 instead of advancing).
        let low_hp = exp * 2;
        assert!(low_hp >= crate::military::MARCH_MIN_HP && exp < low_hp);
        let mut guarded_view = base_view;
        for u in &mut guarded_view.units {
            if u.owner == B_ME {
                u.hp = low_hp;
            }
        }
        let mut p = crate::fixture::planner(&guarded_view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            moved_to(&p.orders, UnitId(10)).is_none() && moved_to(&p.orders, UnitId(11)).is_none(),
            "units must NOT advance into tiles with exposure * 2 >= hp: {:?}",
            p.orders
        );
    }

    #[test]
    fn guard_part_b_city_damage_twice_hp_blocks_lethal_city_fire() {
        // Walled enemy flank city at off(12, 8) with ZERO enemy guards (`enemy_guards_near == 0`),
        // and our 2 Archers at dist 3 (`off(12, 11)`, `off(13, 11)` where `exposure == 0`, so
        // retreat-step passes). For a low-defense Archer, `max_city_damage_at` exceeds `exposure_at`,
        // isolating `max_city_damage_at(u, step) * 2 < u.hp` while `exposure_at(step) * 2 < u.hp` passes!
        let mut walled_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(12, 11))
            .unit(11, B_ME, UnitKind::Archer, off(13, 11))
            .build();
        walled_view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .walls = true;
        walled_view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .population = 6;
        let probe = crate::fixture::planner(&walled_view, 7);
        let step = off(12, 10);
        let exp = probe.exposure_at(step);
        let cdmg = probe.max_city_damage_at(probe.ctx.own_units[0], step);
        let test_hp = (exp * 2 + 2).max(crate::military::MARCH_MIN_HP);
        assert!(
            exp * 2 < test_hp && cdmg * 2 >= test_hp && test_hp <= 100,
            "expected exp*2 ({}) < test_hp ({test_hp}) <= cdmg*2 ({})",
            exp * 2,
            cdmg * 2
        );

        // Positive control: unwalled city at the exact same HP -> both Archers advance to dist 2.
        let mut unwalled_view = walled_view.clone();
        unwalled_view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .walls = false;
        for u in &mut unwalled_view.units {
            if u.owner == B_ME {
                u.hp = test_hp;
            }
        }
        let mut p_ctrl = crate::fixture::planner(&unwalled_view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        assert!(
            moved_to(&p_ctrl.orders, UnitId(10))
                .expect("control unit 10 advances vs unwalled city")
                .distance(off(12, 8))
                <= 2
        );
        assert!(
            moved_to(&p_ctrl.orders, UnitId(11))
                .expect("control unit 11 advances vs unwalled city")
                .distance(off(12, 8))
                <= 2
        );

        // Guarded case: walled city at `test_hp` where `exp * 2 < test_hp` passes but
        // `max_city_damage_at * 2 >= test_hp` triggers -> neither Archer advances into range 2!
        for u in &mut walled_view.units {
            if u.owner == B_ME {
                u.hp = test_hp;
            }
        }
        let mut p = crate::fixture::planner(&walled_view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            moved_to(&p.orders, UnitId(10)).is_none() && moved_to(&p.orders, UnitId(11)).is_none(),
            "Archers must NOT advance into walled city fire when max_city_damage * 2 >= hp: {:?}",
            p.orders
        );
    }

    #[test]
    fn guard_part_b_requires_safer_neighbor_retreat_step() {
        // Unwalled flank city at `city_pos = off(12, 8)`, 1 enemy Archer at `archer_pos = (q, r+1)`
        // (range 2, low exposure so `exp * 2 < 100` passes and `enemy_guards_near == 1 <= ours_near == 2`
        // passes). Put our 2 Spearmen at exact axial dist 2 from `archer_pos` and dist 3 from
        // `city_pos` (`start_a = (q-1, r+3)`, `start_b = (q, r+3)` — wait: `start_a.distance(archer) = 2`
        // and `start_b.distance(archer) = 2`!), and block every dist-3 escape hex adjacent to any
        // dist-2 advance tile with Mountains -> `has_retreat == false`, isolating the retreat-step guard!
        let city_pos = off(12, 8);
        let archer_pos = Hex::new(city_pos.q, city_pos.r + 1);
        let step_a = Hex::new(city_pos.q - 1, city_pos.r + 2);
        let step_b = Hex::new(city_pos.q, city_pos.r + 2);
        let start_a = Hex::new(city_pos.q - 1, city_pos.r + 3);
        let start_b = Hex::new(city_pos.q, city_pos.r + 3);
        assert_eq!(start_a.distance(city_pos), 3);
        assert_eq!(start_b.distance(city_pos), 3);
        assert_eq!(start_a.distance(archer_pos), 2);
        assert_eq!(start_b.distance(archer_pos), 2);
        assert_eq!(step_a.distance(city_pos), 2);
        assert_eq!(step_b.distance(city_pos), 2);

        let mut trapped_vb = allied_flank_view()
            .unit(10, B_ME, UnitKind::Spearman, start_a)
            .unit(11, B_ME, UnitKind::Spearman, start_b)
            .unit(102, E_ENEMY, UnitKind::Archer, archer_pos);
        // Restrict the approach to a clean 2-lane corridor (`step_a`, `step_b`) so those two
        // tiles are the only passable advancing tiles, and block every dist-3 neighbor of them
        // outside `start_a`/`start_b` with Mountains -> ZERO strictly safer neighbors exist.
        for step in city_pos.within_iter(2) {
            if step == city_pos || step == archer_pos {
                continue;
            }
            if step != step_a && step != step_b {
                trapped_vb = trapped_vb.terrain(step, legatum_core::Terrain::Mountains);
            } else {
                for r in step.ring(1) {
                    if r.distance(archer_pos) > 2 {
                        trapped_vb = trapped_vb.terrain(r, legatum_core::Terrain::Mountains);
                    }
                }
            }
        }
        let trapped_view = trapped_vb.build();
        let probe = crate::fixture::planner(&trapped_view, 7);
        let exp = probe.exposure_at(step_b);
        assert!(exp > 0 && exp * 2 < 100);
        for step in [step_a, step_b] {
            let any_safer = step.ring(1).into_iter().any(|r| {
                trapped_view.index(r).is_some_and(|ri| {
                    probe.ctx.move_costs[ri] != 0
                        && !probe.ctx.hostile_at[ri]
                        && !probe.ctx.neutral_at[ri]
                        && probe.exposure_at_index(ri) < probe.exposure_at(step)
                })
            });
            assert!(
                !any_safer,
                "setup must trap {step:?} with no safer neighbor"
            );
        }

        // Guarded case: neither Spearman steps into the trapped dist-2 tiles.
        let mut p = crate::fixture::planner(&trapped_view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            moved_to(&p.orders, UnitId(10)).is_none() && moved_to(&p.orders, UnitId(11)).is_none(),
            "Spearmen must NOT step onto exposed tiles with no safer retreat neighbor: {:?}",
            p.orders
        );

        // Positive control: move the Archer one hex north to `city_pos` (exact same exposure at
        // `step_a`/`step_b`, but `start_a`/`start_b` are now at distance 3 -> exposure == 0 ->
        // valid safer retreat neighbor!).
        let mut open_view = trapped_view;
        open_view
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(102))
            .unwrap()
            .pos = city_pos;
        let mut p_ctrl = crate::fixture::planner(&open_view, 7);
        p_ctrl.difficulty = AiDifficulty::Normal;
        p_ctrl.decisions.allied_pinning = 3;
        assert_eq!(p_ctrl.exposure_at(step_b), exp);
        assert_eq!(p_ctrl.exposure_at(start_b), 0);
        let army_ctrl = p_ctrl.ctx.own_units.clone();
        p_ctrl.allied_second_front_pin(&army_ctrl);
        assert!(
            moved_to(&p_ctrl.orders, UnitId(10)).is_some()
                && moved_to(&p_ctrl.orders, UnitId(11)).is_some(),
            "control Spearmen with a safer retreat neighbor must advance: {:?}",
            p_ctrl.orders
        );
    }

    #[test]
    fn guard_part_b_local_force_parity_and_ranged_standoff() {
        // Strategic enemy Iron tile at off(12, 9) (no city fire!), our 2 units at off(12, 11) and
        // off(13, 11), and 3 wounded enemy Spearmen at dist 3 of step off(12, 10) (so exposure at
        // step == 0, city damage == 0, retreat trivially ok, and !enemy_melee_threatens(step)).
        // Isolates `ours_near < enemy_near && !safe_ranged_standoff`!
        let make_view = |kind: UnitKind, three_enemies: bool| {
            let mut vb = allied_flank_view()
                .unit(10, B_ME, kind, off(12, 11))
                .unit(11, B_ME, kind, off(13, 11))
                .unit_hp(102, E_ENEMY, UnitKind::Spearman, off(11, 7), 20)
                .unit_hp(103, E_ENEMY, UnitKind::Spearman, off(12, 7), 20);
            if three_enemies {
                vb = vb.unit_hp(104, E_ENEMY, UnitKind::Spearman, off(13, 7), 20);
            }
            let mut v = vb.build();
            v.cities.retain(|c| c.id != CityId(3));
            let idx = v.index(off(12, 9)).unwrap();
            v.tiles[idx].owner = Some(E_ENEMY);
            v.tiles[idx].resource = Some(Resource::Iron);
            v.tiles[idx].improvement = Some(TileImprovement {
                fertilizer_food: 0,
                kind: ImprovementKind::Mine,
                upgraded: false,
                railways: false,
                pillaged: false,
            });
            v
        };

        // Guarded case: 2 melee Spearmen vs 3 enemy guards within 3 hexes -> blocked!
        let guarded = make_view(UnitKind::Spearman, true);
        let mut p = crate::fixture::planner(&guarded, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        assert_eq!(p.exposure_at(off(12, 10)), 0);
        assert_eq!(p.enemy_guards_near(off(12, 10)), 3);
        let army = p.ctx.own_units.clone();
        p.allied_second_front_pin(&army);
        assert!(
            p.orders.is_empty(),
            "2 melee Spearmen outnumbered by 3 guards must not advance: {:?}",
            p.orders
        );

        // Positive control 1 (parity restored): 2 melee Spearmen vs 2 enemy guards -> both advance!
        let parity_ok = make_view(UnitKind::Spearman, false);
        let mut p_par = crate::fixture::planner(&parity_ok, 7);
        p_par.difficulty = AiDifficulty::Normal;
        p_par.decisions.allied_pinning = 3;
        assert_eq!(p_par.enemy_guards_near(off(12, 10)), 2);
        let army_par = p_par.ctx.own_units.clone();
        p_par.allied_second_front_pin(&army_par);
        assert!(
            moved_to(&p_par.orders, UnitId(10)).is_some()
                && moved_to(&p_par.orders, UnitId(11)).is_some(),
            "2 melee Spearmen with force parity (2 vs 2) must advance: {:?}",
            p_par.orders
        );

        // Positive control 2 (ranged standoff): 2 Archers vs 3 enemy Spearmen out of melee reach
        // -> safe ranged standoff lets both advance!
        let ranged_ok = make_view(UnitKind::Archer, true);
        let mut p_rng = crate::fixture::planner(&ranged_ok, 7);
        p_rng.difficulty = AiDifficulty::Normal;
        p_rng.decisions.allied_pinning = 3;
        assert!(!p_rng.enemy_melee_threatens(off(12, 10)));
        let army_rng = p_rng.ctx.own_units.clone();
        p_rng.allied_second_front_pin(&army_rng);
        assert!(
            moved_to(&p_rng.orders, UnitId(10)).is_some()
                && moved_to(&p_rng.orders, UnitId(11)).is_some(),
            "2 Archers on safe ranged standoff tiles must advance: {:?}",
            p_rng.orders
        );
    }

    // -----------------------------------------------------------------------
    // R5 Lane 2 Mutation Family 1 & 2 tests
    // -----------------------------------------------------------------------

    /// Mutation Family 1: direct allied relief runs ahead of discretionary resource raids, does
    /// NOT require a 4-hex distinct flank (overlaps the threatened allied city directly), and is
    /// NOT canceled by an active `Peace` plan.
    #[test]
    fn r5_mut1_relief_runs_before_raids_overlaps_front_and_survives_peace_plan() {
        // Ally A's city at off(4, 4) is threatened by E's Spearman at off(6, 4).
        // Our two free healthy units (Archer + Spearman) stand at off(5, 8) and off(7, 8)
        // (distance 4 from off(6, 4), with disjoint advance corridors), while an unguarded enemy
        // Iron Mine sits right next to UnitId(11) at off(8, 8) (tempting `raid_enemy_resources`).
        let mut vb = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(5, 8))
            .unit(11, B_ME, UnitKind::Spearman, off(7, 8));
        // Move Ally A's city to off(4, 4) and E's Spearman to off(6, 4); remove far flank city so
        // only direct relief (overlapping Ally A's front < 4 hexes away) exists.
        vb.view.cities.retain(|c| c.id != CityId(3));
        vb.view
            .cities
            .iter_mut()
            .find(|c| c.owner == A_ALLY)
            .unwrap()
            .pos = off(4, 4);
        vb.view
            .units
            .iter_mut()
            .find(|u| u.owner == E_ENEMY)
            .unwrap()
            .pos = off(6, 4);
        let mut view = vb.build();
        // Add an unguarded enemy Iron Mine right beside our units so `raid_enemy_resources` would
        // steal them if relief were disabled or placed behind raids.
        let raid_hex = off(8, 8);
        let ridx = view.index(raid_hex).unwrap();
        view.tiles[ridx].owner = Some(E_ENEMY);
        view.tiles[ridx].resource = Some(Resource::Iron);
        view.tiles[ridx].improvement = Some(TileImprovement {
            fertilizer_food: 0,
            kind: ImprovementKind::Mine,
            upgraded: false,
            railways: false,
            pillaged: false,
        });

        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        // Set an active `Peace` plan against E — relief must NOT be canceled by a Peace plan.
        p.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Peace { with: TeamId(2) },
            start_turn: 1,
            review_turn: 10,
            reserve: 0,
            value: 50,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        let alloc_before = p.allocation.clone();
        p.plan_military();

        let m10 = moved_to(&p.orders, UnitId(10));
        let m11 = moved_to(&p.orders, UnitId(11));
        assert!(
            m10.is_some() && m11.is_some(),
            "both relief units must execute under a Peace plan: {:?}",
            p.orders
        );
        // Neither unit may be stolen by the adjacent discretionary raid tile at off(8, 8).
        assert_ne!(
            m10,
            Some(raid_hex),
            "relief must run ahead of discretionary raids"
        );
        assert_ne!(
            m11,
            Some(raid_hex),
            "relief must run ahead of discretionary raids"
        );
        // Both must advance closer to the threatened allied front (off(6, 4)) — overlapping < 4 hexes.
        assert!(
            m10.unwrap().distance(off(6, 4)) < off(5, 8).distance(off(6, 4))
                && m11.unwrap().distance(off(6, 4)) < off(7, 8).distance(off(6, 4)),
            "relief pair must advance toward threatened allied front (overlapping <4 hexes): m10={m10:?} m11={m11:?}"
        );
        // Persisted OperationAllocation must stay untouched by temporary allied relief.
        assert_eq!(p.allocation, alloc_before);

        // Easy difficulty (non-Normal) must NOT run Normal-only relief.
        let mut p_easy = crate::fixture::planner(&view, 7);
        p_easy.difficulty = AiDifficulty::Easy;
        p_easy.decisions.allied_pinning = 3;
        let army_easy = p_easy.ctx.own_units.clone();
        p_easy.allied_relief_dispatch(&army_easy);
        assert!(
            p_easy.orders.is_empty(),
            "Easy must not run Normal-only relief"
        );
    }

    /// Mutation Family 2: pure read-only `allocation.rs` ownership exclusions (occupation_lock,
    /// protected_units, settler_escorts, last_garrison / InOwnCity, op_roster, siege_committed),
    /// strict half-HP exposure/city-fire inequality (`* 2 == hp` rejected), retreat requirement,
    /// and atomic pair commit (no partial dispatch when partner #2 fails preflight).
    #[test]
    fn r5_mut2_ownership_exclusions_half_hp_equality_and_no_partial_dispatch() {
        use crate::allocation::AidExclusion;
        let vb = allied_flank_view()
            .unit(10, B_ME, UnitKind::Spearman, off(5, 6))
            .unit(11, B_ME, UnitKind::Spearman, off(6, 6))
            .unit(12, B_ME, UnitKind::Spearman, off(7, 6))
            .unit(13, B_ME, UnitKind::Spearman, off(8, 12)) // in own city at off(8, 12)
            .unit(14, B_ME, UnitKind::Spearman, off(9, 6))
            .unit(15, B_ME, UnitKind::Spearman, off(10, 6))
            .unit(20, B_ME, UnitKind::Settler, off(7, 7));
        let mut view = vb.build();
        // Set occupation_lock on unit 10.
        view.units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .occupation_lock = Some(E_ENEMY);

        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.allocation.protected_units.insert(UnitId(11));
        p.campaigns.settler_escorts.insert(UnitId(20), UnitId(12));
        p.campaigns.active = Some(Campaign {
            target: CityId(3),
            target_owner: Some(E_ENEMY),
            committed: vec![UnitId(14)],
            start_turn: 1,
            deadline: Some(20),
            expected_value: 100,
            target_was_unwalled: true,
        });
        let alloc_snapshot = p.allocation.clone();
        let find_u = |id: u32| -> &legatum_core::view::UnitView {
            p.ctx.own_units.iter().find(|u| u.id == UnitId(id)).unwrap()
        };
        assert_eq!(
            p.aid_unit_exclusion(find_u(10)),
            Some(AidExclusion::OccupationLock)
        );
        assert_eq!(
            p.aid_unit_exclusion(find_u(11)),
            Some(AidExclusion::ProtectedByAllocation)
        );
        assert_eq!(
            p.aid_unit_exclusion(find_u(12)),
            Some(AidExclusion::SettlerEscort)
        );
        assert_eq!(
            p.aid_unit_exclusion(find_u(13)),
            Some(AidExclusion::InOwnCity)
        );
        assert_eq!(
            p.aid_unit_exclusion(find_u(14)),
            Some(AidExclusion::ActiveSiegeRoster)
        );
        assert_eq!(p.aid_unit_exclusion(find_u(15)), None);
        assert_eq!(
            p.allocation, alloc_snapshot,
            "aid check must be strictly read-only"
        );

        // Strict half-HP equality check: if exposure * 2 == hp, `is_pin_step_safe` MUST reject.
        let mut eq_view = allied_flank_view()
            .unit(10, B_ME, UnitKind::Spearman, off(5, 5))
            .unit(11, B_ME, UnitKind::Spearman, off(6, 5))
            .unit(102, E_ENEMY, UnitKind::Archer, off(5, 2))
            .build();
        let mut p_probe = crate::fixture::planner(&eq_view, 7);
        p_probe.difficulty = AiDifficulty::Normal;
        let step_hex = off(5, 4);
        let exp = p_probe.exposure_at(step_hex);
        assert!(
            exp > 0,
            "precondition: Archer at off(5,2) must expose off(5,4)"
        );
        eq_view
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(10))
            .unwrap()
            .hp = exp * 2;
        let mut p_eq = crate::fixture::planner(&eq_view, 7);
        p_eq.difficulty = AiDifficulty::Normal;
        let u10 = p_eq
            .ctx
            .own_units
            .iter()
            .find(|u| u.id == UnitId(10))
            .unwrap();
        assert!(
            !p_eq.is_pin_step_safe(u10, step_hex, off(5, 2), &[]),
            "exact half-HP exposure (exp*2 == hp) must be rejected"
        );

        // Atomic pair commit (no partial dispatch): unit 10 (100 HP) has a safe advance step,
        // while unit 11 (62 HP >= MARCH_MIN_HP) IS reachable and passes `gather_relief_goals`
        // (`dists.len() == 2`), entering `preflight_relief_pair`, where every advance hex for
        // unit 11 has enemy Archer exposure `exp * 2 >= 62` so unit 11 fails safety -> NEITHER
        // unit may be dispatched!
        let mut box_vb = allied_flank_view()
            .unit(10, B_ME, UnitKind::Spearman, off(2, 6))
            .unit(11, B_ME, UnitKind::Spearman, off(9, 7))
            .unit(103, E_ENEMY, UnitKind::Archer, off(7, 6))
            .unit(104, E_ENEMY, UnitKind::Archer, off(8, 6))
            .unit(105, E_ENEMY, UnitKind::Archer, off(7, 7));
        box_vb.view.cities.retain(|c| c.id != CityId(3));
        box_vb
            .view
            .cities
            .iter_mut()
            .find(|c| c.owner == A_ALLY)
            .unwrap()
            .pos = off(4, 3);
        box_vb
            .view
            .units
            .iter_mut()
            .find(|u| u.owner == E_ENEMY && u.id == UnitId(100))
            .unwrap()
            .pos = off(5, 3);
        let mut box_view = box_vb.build();
        box_view
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(11))
            .unwrap()
            .hp = 62;
        let mut p_box = crate::fixture::planner(&box_view, 7);
        p_box.difficulty = AiDifficulty::Normal;
        p_box.decisions.allied_pinning = 3;
        let army_box = p_box.ctx.own_units.clone();
        let avail_box = p_box.aid_available_units(&army_box, false);
        assert_eq!(
            avail_box.len(),
            2,
            "precondition: both units must pass aid_available_units"
        );
        let obj_box = p_box
            .allied_aid_objective_for(&avail_box)
            .expect("precondition: allied aid objective must exist");
        let goals_box = p_box.gather_relief_goals(
            obj_box.enemy,
            obj_box.anchor,
            true,
            true,
            &avail_box,
            super::PIN_MIN_UNITS,
        );
        assert!(
            !goals_box.is_empty(),
            "precondition: reachable pair must pass gather_relief_goals and enter preflight_relief_pair"
        );
        let u10_box = avail_box
            .iter()
            .copied()
            .find(|u| u.id == UnitId(10))
            .unwrap();
        let empty_res = std::collections::BTreeSet::new();
        assert!(
            goals_box.iter().any(|&g| {
                p_box
                    .pick_relief_step(u10_box, g, true, Some(obj_box.ally), &empty_res, &[])
                    .is_some()
            }),
            "precondition: unit 10 alone must have a valid relief step so partial dispatch would fire"
        );
        p_box.allied_relief_dispatch(&army_box);
        assert!(
            p_box.orders.is_empty(),
            "when unit 2 fails preflight safety, unit 1 must NOT be partially dispatched: {:?}",
            p_box.orders
        );
    }

    /// Mutation #9 (`plan.rs:5646`) & Mutation #10 (`military.rs:326`):
    /// - `allied_aid_objective_for` excludes a shared enemy when we already have an active
    ///   `PlanKind::Campaign` against that same enemy.
    /// - In `plan_military()`, early `allied_relief_dispatch` runs ahead of an unfunded neutral
    ///   `conquest_city()` muster when no routed `Campaign`, active siege, `Contain`, or Sparta
    ///   priority march owns the campaign slot.
    #[test]
    fn r5_mut9_mut10_same_enemy_campaign_exclusion_and_early_relief_before_neutral_muster() {
        // 1. Mutation #9: active Campaign against E_ENEMY excludes E_ENEMY from allied aid.
        let view_excl = allied_flank_view()
            .unit(10, B_ME, UnitKind::Archer, off(5, 8))
            .unit(11, B_ME, UnitKind::Spearman, off(7, 8))
            .build();
        let mut p_free = crate::fixture::planner(&view_excl, 7);
        p_free.difficulty = AiDifficulty::Normal;
        let army_free = p_free.ctx.own_units.clone();
        let avail_free = p_free.aid_available_units(&army_free, false);
        assert!(
            p_free.allied_aid_objective_for(&avail_free).is_some(),
            "precondition: without same-enemy Campaign, allied aid objective exists"
        );

        let mut p_camp = crate::fixture::planner(&view_excl, 7);
        p_camp.difficulty = AiDifficulty::Normal;
        p_camp.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Campaign {
                against: TeamId(2),
                target: CityId(3),
            },
            start_turn: 1,
            review_turn: 10,
            reserve: 0,
            value: 500,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        let army_camp = p_camp.ctx.own_units.clone();
        let avail_camp = p_camp.aid_available_units(&army_camp, false);
        assert!(
            p_camp.allied_aid_objective_for(&avail_camp).is_none(),
            "active Campaign against the same enemy must exclude it from allied_aid_objective_for"
        );

        // 2. Mutation #10: unfunded neutral `conquest_city()` muster (PlayerId(3) / TeamId(3) at
        //    off(12, 10)) vs threatened allied city to the north (off(4, 4), E_ENEMY at off(6, 4)).
        //    With early relief at `military.rs:326`, our two free units march north toward E_ENEMY
        //    instead of letting `campaign(&army)` pull them southeast toward `conquest_city()`.
        let mut vb = allied_flank_view()
            .city(4, B_ME, off(2, 12), 4)
            .unit(10, B_ME, UnitKind::Archer, off(5, 8))
            .unit(11, B_ME, UnitKind::Spearman, off(7, 8));
        vb.view.cities.retain(|c| c.id != CityId(3));
        for t in &mut vb.view.tiles {
            if t.owner == Some(E_ENEMY) {
                t.owner = None;
            }
        }
        vb.view.players[3].team = TeamId(3);
        vb.view.diplomacy.relations.push(Relation {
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
        vb.view
            .cities
            .iter_mut()
            .find(|c| c.owner == A_ALLY)
            .unwrap()
            .pos = off(4, 4);
        vb.view
            .units
            .iter_mut()
            .find(|u| u.owner == E_ENEMY)
            .unwrap()
            .pos = off(6, 4);
        let mut view = vb.city(5, PlayerId(3), off(12, 10), 2).build();
        view.diplomacy
            .actions
            .push(legatum_core::diplomacy::DiplomaticAction {
                order: Order::DeclareWar {
                    against: TeamId(3),
                    breach: false,
                },
                effective_turn: 20,
                cost: 0,
                upkeep: 0,
                blocked_reason: None,
                betrayal: false,
                betrayed_teams: Vec::new(),
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
            });

        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.allied_pinning = 3;
        p.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Economy,
            start_turn: 1,
            review_turn: 10,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        let cc = p
            .conquest_city()
            .expect("precondition: unfunded neutral conquest_city() must be nominated");
        assert_eq!(cc.id, CityId(5));
        p.plan_military();

        let m10 = moved_to(&p.orders, UnitId(10)).expect("unit 10 must move");
        let m11 = moved_to(&p.orders, UnitId(11)).expect("unit 11 must move");
        assert!(
            m10.distance(off(6, 4)) < off(5, 8).distance(off(6, 4))
                && m11.distance(off(6, 4)) < off(7, 8).distance(off(6, 4)),
            "early allied relief must run before unfunded neutral conquest muster: m10={m10:?} m11={m11:?}"
        );
    }
}
